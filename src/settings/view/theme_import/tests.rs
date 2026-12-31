use std::path::PathBuf;

use egui::{Pos2, Rect, Shape, Vec2};

use super::*;
use crate::config::Config;
use crate::i18n::{self, SettingsField, SettingsSection};
use crate::renderer::egui_layer::fonts;
use crate::settings::model::{LoadErrors, ThemeOp};
use crate::theme::ColorKey;
use crate::theme::appearance::Appearance;

/// A settings window showing the theme section of a config directory which holds the
/// user theme `mine` and a Kitty file `ocean.conf`.
struct Window {
    dir: PathBuf,
    ctx: egui::Context,
    view: View,
    model: SettingsModel,
    lang: Lang,
    size: Vec2,
}

impl Window {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("graphene-import-ui-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("themes")).unwrap();
        std::fs::write(dir.join("themes/mine.toml"), "").unwrap();
        std::fs::write(
            dir.join("ocean.conf"),
            "background #123456\nforeground #eeeeee\ncolor1 red\ninclude base.conf\n",
        )
        .unwrap();
        let model = SettingsModel::new(
            &Config::default(),
            &LoadErrors::default(),
            Some(dir.clone()),
            Appearance::DARK,
        );
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts::definitions(fonts::Faces::default()));
        Window {
            dir,
            ctx,
            view: View {
                section: SettingsSection::Theme,
                ..View::default()
            },
            model,
            lang: Lang::EnUs,
            size: Vec2::new(1000.0, 3000.0),
        }
    }

    /// Imports `ocean.conf` as the dialog answer does.
    fn import(&mut self) {
        let name = self
            .model
            .import_theme(&self.dir.join("ocean.conf"))
            .unwrap();
        self.view.start_import(name);
    }

    fn frame(&mut self, events: Vec<egui::Event>) -> (egui::FullOutput, Vec<ImportRequest>) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            events,
            ..egui::RawInput::default()
        };
        let mut requests = Vec::new();
        let mut output = self.ctx.run_ui(input, |ui| {
            requests.extend(self.view.show(ui, self.lang, &self.model).theme_import);
        });
        output.textures_delta.clear();
        (output, requests)
    }

    fn texts(&mut self) -> Vec<(String, Rect)> {
        self.frame(Vec::new());
        let (output, _) = self.frame(Vec::new());
        output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                Shape::Text(text) => Some((
                    text.galley.text().to_owned(),
                    text.galley.rect.translate(text.pos.to_vec2()),
                )),
                _ => None,
            })
            .collect()
    }

    fn label(&self, msg: SettingsMsg) -> String {
        i18n::text(self.lang, &Msg::Settings(msg)).into_string()
    }

    /// Clicks on the text `msg`; returns what it asked.
    fn click(&mut self, msg: SettingsMsg) -> Vec<ImportRequest> {
        let wanted = self.label(msg);
        let pos = rect(&self.texts(), &wanted).center();
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let mut requests = Vec::new();
        for event in [egui::Event::PointerMoved(pos), button(true), button(false)] {
            requests.extend(self.frame(vec![event]).1);
        }
        requests
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn rect(texts: &[(String, Rect)], wanted: &str) -> Rect {
    texts
        .iter()
        .find(|(text, _)| text == wanted)
        .map_or_else(|| panic!("no {wanted:?} in {texts:?}"), |(_, rect)| *rect)
}

fn has(texts: &[(String, Rect)], wanted: &str) -> bool {
    texts.iter().any(|(text, _)| text == wanted)
}

#[test]
fn the_import_button_asks_for_a_file_once() {
    let mut window = Window::new("button");
    assert_eq!(
        window.click(SettingsMsg::ImportTheme),
        [ImportRequest::Choose]
    );
    // Disabled while the dialog is open.
    assert_eq!(window.click(SettingsMsg::ImportTheme), []);
    window.view.file_dialog_closed();
    assert_eq!(
        window.click(SettingsMsg::ImportTheme),
        [ImportRequest::Choose]
    );
}

#[test]
fn the_import_section_sits_between_the_theme_fields_and_the_editor() {
    let mut window = Window::new("place");
    let texts = window.texts();
    let button = rect(&texts, &window.label(SettingsMsg::ImportTheme));
    let field = rect(
        &texts,
        &window.label(SettingsMsg::Field(SettingsField::ThemeMinimumContrast)),
    );
    let editor = rect(&texts, &window.label(SettingsMsg::ThemeEditor));
    let heading = rect(&texts, &window.label(SettingsMsg::ThemeImport));
    let intro = rect(&texts, &window.label(SettingsMsg::ThemeImportIntro));
    assert!(field.bottom() < heading.top(), "{field:?} {heading:?}");
    assert!(heading.bottom() < intro.top(), "{heading:?} {intro:?}");
    assert!(intro.bottom() < button.top(), "{intro:?} {button:?}");
    assert!(button.bottom() < editor.top(), "{button:?} {editor:?}");
}

#[test]
fn an_imported_theme_hides_the_other_actions_and_offers_save_and_cancel() {
    let mut window = Window::new("draft");
    window.import();
    let texts = window.texts();
    for msg in [
        SettingsMsg::ThemeImportPreview,
        SettingsMsg::ThemeImportName,
        SettingsMsg::ThemeImportSave,
        SettingsMsg::ThemeImportColorsHint,
        SettingsMsg::ThemeImportInclude {
            file: "base.conf".into(),
        },
        SettingsMsg::ThemeImportUnsupportedColor {
            key: "color1".into(),
            value: "red".into(),
        },
    ] {
        let wanted = window.label(msg);
        assert!(has(&texts, &wanted), "{wanted:?} in {texts:?}");
    }
    for msg in [
        SettingsMsg::Duplicate,
        SettingsMsg::Rename,
        SettingsMsg::Delete,
        SettingsMsg::OpenThemesFolder,
        SettingsMsg::ThemeColorsHint,
        SettingsMsg::BuiltInTheme,
    ] {
        let hidden = window.label(msg);
        assert!(!has(&texts, &hidden), "{hidden:?}");
    }
    // Kept in place, but disabled until the draft is saved or dropped.
    assert_eq!(window.click(SettingsMsg::ImportTheme), []);
    assert_eq!(
        window.click(SettingsMsg::ThemeImportSave),
        [ImportRequest::Save {
            name: "ocean".into(),
            replace: false
        }]
    );
    assert_eq!(
        rect_count(&window.texts(), "Cancel"),
        1,
        "one way to drop the draft"
    );
}

fn rect_count(texts: &[(String, Rect)], wanted: &str) -> usize {
    texts.iter().filter(|(text, _)| text == wanted).count()
}

#[test]
fn a_taken_name_offers_to_replace_a_user_theme_only() {
    let mut window = Window::new("taken");
    window.import();
    window.view.import.name = "mine".into();
    window.view.import_refused(Refusal::Taken(Conflict::User));
    assert_eq!(
        window.click(SettingsMsg::ThemeImportReplace),
        [ImportRequest::Save {
            name: "mine".into(),
            replace: true
        }]
    );
    // Escape withdraws the question, not the window.
    assert!(window.view.escape());
    let replace = window.label(SettingsMsg::ThemeImportReplace);
    assert!(!has(&window.texts(), &replace));
    assert!(!window.view.escape());

    window.view.import.name = "graphene-day".into();
    window
        .view
        .import_refused(Refusal::Taken(Conflict::BuiltIn));
    let texts = window.texts();
    let built_in = window.label(SettingsMsg::ThemeImportBuiltIn {
        name: "graphene-day".into(),
    });
    assert!(has(&texts, &built_in));
    assert!(!has(&texts, &replace));

    window.view.import_refused(Refusal::Name(NameError::Empty));
    let empty = window.label(SettingsMsg::ThemeNameError(NameError::Empty));
    assert!(has(&window.texts(), &empty));
}

#[test]
fn a_refused_file_says_why_below_the_button() {
    let mut window = Window::new("failure");
    window.view.import_failed(&ImportError::NoColors);
    let texts = window.texts();
    let why = window.label(SettingsMsg::ThemeImportNoColors);
    let button = window.label(SettingsMsg::ImportTheme);
    let editor = window.label(SettingsMsg::ThemeEditor);
    assert!(rect(&texts, &why).top() > rect(&texts, &button).bottom());
    assert!(rect(&texts, &why).bottom() < rect(&texts, &editor).top());
}

#[test]
fn ending_an_import_leaves_no_picker_to_write() {
    let mut window = Window::new("picker");
    window.import();
    let color = window.model.edited_palette().cursor;
    window
        .view
        .picker_frame(ColorKey::Cursor, None, color, true);
    window.model.cancel_draft();
    window.view.end_import();
    let none: Option<ThemeOp> = window.view.finish_picking();
    assert_eq!(none, None);
}

#[test]
fn many_warnings_are_counted() {
    let mut window = Window::new("warnings");
    let file = window.dir.join("ocean.conf");
    let colors: String = (1..8).map(|index| format!("color{index} red\n")).collect();
    std::fs::write(&file, format!("background #000000\n{colors}")).unwrap();
    window.import();
    let more = window.label(SettingsMsg::ThemeImportMoreWarnings { count: 3 });
    assert!(has(&window.texts(), &more));
    assert_eq!(
        quoted(&"é".repeat(60)),
        format!("{}\u{2026}", "é".repeat(40))
    );
    assert_eq!(quoted("red"), "red");
}

#[test]
fn the_import_rows_fit_the_default_window_in_every_language() {
    let mut window = Window::new("fit");
    let size = Config::default().window;
    window.size = Vec2::new(size.width as f32, 3000.0);
    for lang in i18n::LANGS {
        window.lang = lang;
        window
            .ctx
            .memory_mut(|memory| *memory = egui::Memory::default());
        window.model.cancel_draft();
        window.view.end_import();
        let button = window.label(SettingsMsg::ImportTheme);
        let right = rect(&window.texts(), &button).right();
        assert!(right < window.size.x, "{lang:?}: {right}");

        window.import();
        window.view.import_refused(Refusal::Taken(Conflict::User));
        let texts = window.texts();
        for msg in [
            SettingsMsg::ThemeImportPreview,
            SettingsMsg::ThemeImportSave,
            SettingsMsg::ThemeImportReplace,
        ] {
            let wanted = window.label(msg);
            let right = rect(&texts, &wanted).right();
            assert!(right < window.size.x, "{lang:?} {wanted:?}: {right}");
        }
        let cancel = i18n::text(lang, &Msg::Terminal(TerminalMsg::Cancel)).into_string();
        assert!(rect(&texts, &cancel).right() < window.size.x, "{lang:?}");
    }
}
