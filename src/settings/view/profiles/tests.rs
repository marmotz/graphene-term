use std::path::{Path, PathBuf};

use egui::{Pos2, Rect, Vec2};

use super::*;
use crate::config::Config;
use crate::i18n::{SettingsMsg, SettingsSection};
use crate::renderer::egui_layer::fonts;
use crate::settings::model::LoadErrors;
use crate::settings::view::SIDEBAR_WIDTH;
use crate::theme::appearance::Appearance;

/// A config directory with the profiles `prod` and `work` and two rules, the second
/// one faulty.
fn directory(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "graphene-view-profiles-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("profiles")).unwrap();
    std::fs::write(
        dir.join("profiles/prod.toml"),
        "command = [\"ssh\", \"prod\"]\ncwd = \"~/api\"\n[env]\nAWS_PROFILE = \"live\"\n\
             [font]\nsize = \"+2\"\n[colors]\nbackground = \"#3b0000\"\n",
    )
    .unwrap();
    std::fs::write(dir.join("profiles/work.toml"), "").unwrap();
    std::fs::write(
        dir.join("config.toml"),
        "[[profiles.rules]]\nprofile = \"prod\"\nwhen = 'host ~ \"prod*\"'\n\n\
             [[profiles.rules]]\nprofile = \"work\"\nwhen = \"dir ~\"\n",
    )
    .unwrap();
    dir
}

fn model(dir: &Path) -> SettingsModel {
    SettingsModel::new(
        &Config::default(),
        &LoadErrors::default(),
        Some(dir.to_owned()),
        Appearance::DARK,
    )
}

/// The window the section is drawn in, run frame by frame.
struct Window {
    ctx: egui::Context,
    view: View,
    model: SettingsModel,
    texts: Vec<(String, Rect)>,
    /// The middles of the move buttons, `true` for those pointing up.
    arrows: Vec<(bool, Pos2)>,
}

impl Window {
    fn open(model: SettingsModel) -> Self {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts::definitions(fonts::Faces::default()));
        let view = View {
            section: SettingsSection::Profiles,
            ..View::default()
        };
        let mut window = Self {
            ctx,
            view,
            model,
            texts: Vec::new(),
            arrows: Vec::new(),
        };
        // The first frame measures, the second one places.
        window.frame(Vec::new());
        window.frame(Vec::new());
        window
    }

    fn frame(&mut self, events: Vec<egui::Event>) -> Vec<ProfileOp> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 2000.0))),
            events,
            ..egui::RawInput::default()
        };
        let mut edits = Edits::default();
        let mut output = self.ctx.run_ui(input, |ui| {
            edits = self.view.show(ui, Lang::EnUs, &self.model);
        });
        output.textures_delta.clear();
        self.texts = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                Shape::Text(text) => Some((
                    text.galley.text().to_owned(),
                    text.galley.rect.translate(text.pos.to_vec2()),
                )),
                _ => None,
            })
            .collect();
        self.arrows = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                Shape::Path(path)
                    if path.points.len() == 3
                            // The combo boxes draw triangles of their own.
                            && (path.points[1].x - path.points[2].x - 2.0 * ARROW.0).abs()
                                < 0.1 =>
                {
                    let [tip, a, _] = [path.points[0], path.points[1], path.points[2]];
                    Some((tip.y < a.y, Pos2::new(tip.x, (tip.y + a.y) / 2.0)))
                }
                _ => None,
            })
            .collect();
        edits.profile_ops
    }

    fn rect(&self, wanted: &str) -> Rect {
        self.texts
            .iter()
            .find(|(text, _)| text == wanted)
            .map(|(_, rect)| *rect)
            .unwrap_or_else(|| panic!("no {wanted:?} text in {:?}", self.texts))
    }

    /// The label `msg` of the section, not the sidebar name that reads the same.
    fn label(&self, msg: ProfileMsg) -> Rect {
        let wanted =
            i18n::text(Lang::EnUs, &Msg::Settings(SettingsMsg::ProfileEditor(msg))).into_string();
        self.texts
            .iter()
            .find(|(text, rect)| *text == wanted && rect.left() > SIDEBAR_WIDTH)
            .map(|(_, rect)| *rect)
            .unwrap_or_else(|| panic!("no {wanted:?} text in {:?}", self.texts))
    }

    /// Clicks the middle of the first text `wanted`.
    fn click(&mut self, wanted: &str) -> Vec<ProfileOp> {
        self.click_at(self.rect(wanted).center())
    }

    fn click_at(&mut self, pos: Pos2) -> Vec<ProfileOp> {
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let mut ops = self.frame(vec![egui::Event::PointerMoved(pos), button(true)]);
        ops.extend(self.frame(vec![button(false)]));
        // The window writes the operations before the next frame.
        if ops.is_empty() {
            ops.extend(self.frame(Vec::new()));
        }
        ops
    }

    /// The middle of the first move button pointing `up` or down.
    fn arrow(&self, up: bool) -> Pos2 {
        self.arrows
            .iter()
            .find(|(pointing, _)| *pointing == up)
            .expect("a move button")
            .1
    }
}

#[test]
fn the_section_shows_the_default_profile_the_list_the_fields_and_the_rules() {
    let dir = directory("layout");
    let window = Window::open(model(&dir));
    let default = window.rect("Default profile");
    let list = window.rect("work");
    let command = window.label(ProfileMsg::Command);
    let value = window.rect("ssh prod");
    // The default profile governs the others: above the list.
    assert!(default.bottom() < list.top(), "{default:?} vs {list:?}");
    // The list is left of the fields, each value right of its label.
    assert!(list.right() < command.left(), "{list:?} vs {command:?}");
    assert!(command.right() < value.left(), "{command:?} vs {value:?}");
    for text in ["~/api", "AWS_PROFILE", "live", "+2", "#3b0000"] {
        assert!(window.rect(text).right() < 1000.0, "{text}");
    }
    // The fields of the first profile are stacked in the order of the file keys.
    let tops: Vec<f32> = [
        ProfileMsg::Command,
        ProfileMsg::Directory,
        ProfileMsg::Environment,
        ProfileMsg::Theme,
        ProfileMsg::TabColor,
        ProfileMsg::FontFamily,
        ProfileMsg::FontSize,
        ProfileMsg::Colors,
    ]
    .into_iter()
    .map(|msg| window.label(msg).top())
    .collect();
    assert!(tops.is_sorted(), "{tops:?}");
    // The rules are below, in their order, the faulty one with its error under it.
    let first = window.rect("host ~ \"prod*\"");
    let second = window.rect("dir ~");
    let error = window
        .texts
        .iter()
        .find(|(text, _)| text.starts_with("profiles.rules[1].when"))
        .map(|(_, rect)| *rect)
        .expect("an error under the condition");
    assert!(window.label(ProfileMsg::Colors).bottom() < first.top());
    assert!(first.bottom() < second.top(), "{first:?} vs {second:?}");
    assert!(second.bottom() <= error.top(), "{second:?} vs {error:?}");
    assert!(error.bottom() < window.label(ProfileMsg::NewRule).top());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_empty_directory_of_profiles_says_so_and_adds_no_rule() {
    let dir = directory("empty");
    std::fs::remove_dir_all(dir.join("profiles")).unwrap();
    std::fs::remove_file(dir.join("config.toml")).unwrap();
    let mut window = Window::open(model(&dir));
    window.label(ProfileMsg::NoProfiles);
    window.label(ProfileMsg::NoRules);
    window.view.profiles.new_rule.when = "user == \"root\"".to_owned();
    assert_eq!(window.click("Add"), []);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_profile_is_created_selected_and_deleted_after_confirmation() {
    let dir = directory("actions");
    let mut window = Window::open(model(&dir));
    assert_eq!(window.click("work"), []);
    assert_eq!(window.view.profiles.selected.as_deref(), Some("work"));
    assert_eq!(window.click("Delete"), []);
    let question = "Delete the profile \"work\"?";
    window.rect(question);
    // The second "Delete" is the confirmation, right of the list.
    let confirm = window
        .texts
        .iter()
        .filter(|(text, _)| text == "Delete")
        .map(|(_, rect)| *rect)
        .max_by(|a, b| a.left().total_cmp(&b.left()))
        .unwrap()
        .center();
    let ops = window.click_at(confirm);
    assert_eq!(ops, [ProfileOp::Delete("work".into())]);

    assert_eq!(window.click("New profile"), []);
    window.view.profiles.naming.as_mut().unwrap().text = "prod".into();
    assert_eq!(window.click("Confirm"), []);
    window.rect("A profile with this name already exists");
    window.view.profiles.naming.as_mut().unwrap().text = "demo".into();
    assert_eq!(window.click("Confirm"), [ProfileOp::Create("demo".into())]);
    assert_eq!(window.view.profiles.selected.as_deref(), Some("demo"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rules_are_reordered_added_and_removed_from_their_rows() {
    let dir = directory("rules");
    let mut window = Window::open(model(&dir));
    // Two rules, one row of buttons each.
    assert_eq!(window.arrows.len(), 4);
    assert_eq!(
        window.click_at(window.arrow(false)),
        [ProfileOp::MoveRule {
            index: 0,
            up: false
        }]
    );
    // The first rule cannot go up: the first button pointing up is disabled.
    assert_eq!(window.click_at(window.arrow(true)), []);
    window.view.profiles.new_rule.when = "user == \"root\"".to_owned();
    window.frame(Vec::new());
    // The last "Add" adds the rule; the other one adds a variable.
    let add = window
        .texts
        .iter()
        .rfind(|(text, _)| text == "Add")
        .unwrap()
        .1
        .center();
    let ops = window.click_at(add);
    assert_eq!(
        ops,
        [ProfileOp::AddRule(RuleEntry {
            profile: "prod".into(),
            when: "user == \"root\"".into(),
        })]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_color_picker_left_open_is_written() {
    let dir = directory("color");
    let mut window = Window::open(model(&dir));
    let red = Rgb { r: 255, g: 0, b: 0 };
    window.view.profiles.picking =
        Some(("prod".into(), ColorTarget::Theme(ColorKey::Background), red));
    window.view.section = SettingsSection::Font;
    assert_eq!(
        window.frame(Vec::new()),
        [ColorTarget::Theme(ColorKey::Background).op("prod".into(), Some(red))]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

#[test]
fn command_lines_split_and_join_back() {
    assert_eq!(
        split_command("  ssh   prod "),
        Some(words(&["ssh", "prod"]))
    );
    assert_eq!(
        split_command(r#"sh -c 'a b' "c \"d\"" C:\tools\x.exe e\ f"#),
        Some(words(&[
            "sh",
            "-c",
            "a b",
            "c \"d\"",
            r"C:\tools\x.exe",
            "e f"
        ]))
    );
    assert_eq!(split_command(""), Some(Vec::new()));
    assert_eq!(split_command("''"), Some(words(&[""])));
    assert_eq!(split_command("a 'b"), None);
    for command in [
        words(&["ssh", "prod"]),
        words(&["sh", "-c", "echo \"a\"", "it's", "", r"C:\x"]),
    ] {
        assert_eq!(split_command(&join_command(&command)), Some(command));
    }
}

#[test]
fn font_sizes_are_written_as_points_or_as_a_change() {
    assert_eq!(size_value("14", false), Some(ProfileValue::Float(14.0)));
    assert_eq!(size_value("12,5", false), Some(ProfileValue::Float(12.5)));
    assert_eq!(size_value("2", false), None);
    assert_eq!(size_value("2", true), Some(ProfileValue::Text("+2".into())));
    assert_eq!(
        size_value("-1", true),
        Some(ProfileValue::Text("-1".into()))
    );
    assert_eq!(size_value("big", true), None);
}

#[test]
fn line_height_and_letter_spacing_are_read_from_the_typed_text() {
    let line = FontNumber::LineHeight;
    assert_eq!(line.value("1,4"), Some(ProfileValue::Float(1.4)));
    assert_eq!(line.value("3"), None);
    let spacing = FontNumber::LetterSpacing;
    assert_eq!(spacing.value("-1.5"), Some(ProfileValue::Float(-1.5)));
    assert_eq!(spacing.value("11"), None);
    assert_eq!(spacing.value("wide"), None);
}

#[test]
fn the_profile_editor_shows_the_spacing_of_the_profile() {
    let dir = directory("spacing");
    std::fs::write(
        dir.join("profiles/prod.toml"),
        "[font]\nline_height = 1.6\n",
    )
    .unwrap();
    let mut window = Window::open(model(&dir));
    window.click("prod");
    let texts: Vec<&str> = window.texts.iter().map(|(text, _)| text.as_str()).collect();
    for expected in [
        "Line height",
        "Letter spacing",
        "Custom",
        "1.6",
        "Value of the settings",
    ] {
        assert!(texts.contains(&expected), "{expected} not in {texts:?}");
    }
}

#[test]
fn a_profile_edits_its_own_fallback_list() {
    let dir = directory("fallback");
    std::fs::write(
        dir.join("profiles/prod.toml"),
        "[font]\nfallback = [\"Alpha\", \"Beta\"]\n",
    )
    .unwrap();
    let mut model = model(&dir);
    model.set_installed_families(vec!["Alpha".to_owned(), "Beta".to_owned()]);
    let mut window = Window::open(model);
    let label = window.label(ProfileMsg::FallbackFonts);
    let (alpha, beta) = (window.rect("Alpha"), window.rect("Beta"));
    assert!(label.right() < alpha.left(), "{label:?} vs {alpha:?}");
    assert!(alpha.bottom() < beta.top());
    assert!(beta.bottom() < window.label(ProfileMsg::Colors).top());
    let down = window.arrow(false);
    let list = vec!["Beta".to_owned(), "Alpha".to_owned()];
    assert_eq!(
        window.click_at(down),
        [set(
            "prod",
            &["font", "fallback"],
            Some(ProfileValue::List(list))
        )]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_bold_and_italic_lists_follow_the_spacing_and_write_their_key() {
    let dir = directory("faces");
    let mut model = model(&dir);
    model.set_font_families(vec!["Alpha".into()]);
    let mut window = Window::open(model);
    let labels: Vec<Rect> = model::FACE_FIELDS
        .into_iter()
        .map(|field| {
            let wanted =
                i18n::text(Lang::EnUs, &Msg::Settings(SettingsMsg::Field(field))).into_string();
            window.rect(&wanted)
        })
        .collect();
    let spacing = window.label(ProfileMsg::LetterSpacing);
    let fallback = window.label(ProfileMsg::FallbackFonts);
    let tops: Vec<f32> = std::iter::once(spacing)
        .chain(labels.iter().copied())
        .chain(std::iter::once(fallback))
        .map(|rect| rect.top())
        .collect();
    assert!(tops.is_sorted(), "{tops:?}");
    assert!(labels.iter().all(|label| label.left() == spacing.left()));
    // The first list under the labels is that of the bold family.
    let value = i18n::text(
        Lang::EnUs,
        &Msg::Settings(SettingsMsg::ProfileEditor(ProfileMsg::GlobalValue)),
    )
    .into_string();
    let closed = window
        .texts
        .iter()
        .find(|(text, rect)| *text == value && (rect.center().y - labels[0].center().y).abs() < 4.0)
        .map(|(_, rect)| *rect)
        .expect("the bold family list beside its label");
    assert!(labels[0].right() < closed.left());
    assert_eq!(window.click_at(closed.center()), []);
    assert_eq!(
        window.click("Alpha"),
        [set_text("prod", &["font", "bold_family"], "Alpha")]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

fn set_text(name: &str, path: &[&str], value: &str) -> ProfileOp {
    set(name, path, Some(ProfileValue::Text(value.to_owned())))
}

#[test]
fn the_tab_color_of_a_profile_is_picked_from_a_list_with_its_hint_below() {
    let dir = directory("tab-color");
    let mut window = Window::open(model(&dir));
    let label = window.label(ProfileMsg::TabColor);
    let field = window.rect("No color");
    let hint = i18n::text(
        Lang::EnUs,
        &Msg::Settings(SettingsMsg::ProfileEditor(ProfileMsg::TabColorHint)),
    )
    .into_string();
    let hint = window
        .texts
        .iter()
        .find(|(text, _)| text.replace('\n', " ").starts_with(&hint[..20]))
        .map(|(_, rect)| *rect)
        .expect("the hint");
    assert!(label.right() < field.left(), "{label:?} vs {field:?}");
    assert!(
        (label.center().y - field.center().y).abs() <= 2.0,
        "{label:?} vs {field:?}"
    );
    assert!(field.bottom() <= hint.top(), "{field:?} vs {hint:?}");
    assert!(hint.bottom() < window.label(ProfileMsg::FontFamily).top());
    // A long hint must wrap instead of widening its column past the window.
    assert!(hint.width() <= FIELD_WIDTH, "{hint:?}");

    window.click("No color");
    let ops = window.click("Green");
    assert_eq!(
        ops,
        [set(
            "prod",
            &["tab_color"],
            Some(ProfileValue::Text("green".into()))
        )]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_free_tab_color_shows_its_code_and_is_written_by_its_picker() {
    let dir = directory("tab-color-custom");
    std::fs::write(dir.join("profiles/prod.toml"), "tab_color = \"#102030\"\n").unwrap();
    let mut window = Window::open(model(&dir));
    let field = window.rect("Other...");
    let code = window.rect("#102030");
    assert!(field.right() < code.left(), "{field:?} vs {code:?}");

    let red = Rgb { r: 255, g: 0, b: 0 };
    window.view.profiles.picking = Some(("prod".into(), ColorTarget::TabColor, red));
    window.view.section = SettingsSection::Font;
    assert_eq!(
        window.frame(Vec::new()),
        [set(
            "prod",
            &["tab_color"],
            Some(ProfileValue::Text("#ff0000".into()))
        )]
    );
    std::fs::remove_dir_all(dir).unwrap();
}
