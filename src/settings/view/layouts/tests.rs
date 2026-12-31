use std::path::{Path, PathBuf};

use super::*;
use crate::config::Config;
use crate::config::layouts::LayoutNode;
use crate::i18n::{SettingsMsg, SettingsSection};
use crate::renderer::egui_layer::fonts;
use crate::settings::model::LoadErrors;
use crate::theme::appearance::Appearance;

const DEV: &str = "[[tab]]\ntitle = \"api\"\n[tab.split]\ndirection = \"right\"\n\
                       ratio = 0.5\n[tab.split.first]\ncommand = [\"npm\", \"test\"]\n\
                       [tab.split.second]\ncwd = \"/tmp\"\n[[tab]]\ntitle = \"notes\"\n[tab.pane]\n";

fn directory(name: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "graphene-view-layouts-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("layouts")).unwrap();
    std::fs::write(dir.join("layouts/dev.toml"), text).unwrap();
    dir
}

/// The window the section is drawn in, run frame by frame.
struct Window {
    ctx: egui::Context,
    view: View,
    model: SettingsModel,
    texts: Vec<(String, Rect)>,
    rects: Vec<Rect>,
}

impl Window {
    fn open(dir: &Path) -> Self {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts::definitions(fonts::Faces::default()));
        let model = SettingsModel::new(
            &Config::default(),
            &LoadErrors::default(),
            Some(dir.to_owned()),
            Appearance::DARK,
        );
        let view = View {
            section: SettingsSection::Layouts,
            ..View::default()
        };
        let mut window = Self {
            ctx,
            view,
            model,
            texts: Vec::new(),
            rects: Vec::new(),
        };
        // The first frame measures, the second one places.
        window.frame(Vec::new());
        window.frame(Vec::new());
        window
    }

    fn frame(&mut self, events: Vec<egui::Event>) -> Edits {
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
        self.texts.clear();
        self.rects.clear();
        for clipped in &output.shapes {
            match &clipped.shape {
                egui::Shape::Text(text) => self.texts.push((
                    text.galley.text().to_owned(),
                    text.galley.rect.translate(text.pos.to_vec2()),
                )),
                egui::Shape::Rect(shape) => self.rects.push(shape.rect),
                _ => {}
            }
        }
        edits
    }

    fn rect(&self, wanted: &str) -> Rect {
        self.texts
            .iter()
            .find(|(text, _)| text == wanted)
            .map(|(_, rect)| *rect)
            .unwrap_or_else(|| panic!("no {wanted:?} text in {:?}", self.texts))
    }

    fn label(&self, msg: LayoutMsg) -> Rect {
        self.rect(
            &i18n::text(Lang::EnUs, &Msg::Settings(SettingsMsg::LayoutEditor(msg))).into_string(),
        )
    }

    /// The rectangle of the preview pane holding the text `wanted`.
    fn pane(&self, wanted: &str) -> Rect {
        let text = self.rect(wanted);
        self.rects
            .iter()
            .filter(|rect| rect.contains_rect(text))
            .copied()
            .min_by(|a, b| a.area().total_cmp(&b.area()))
            .unwrap()
    }

    fn click_at(&mut self, pos: Pos2) -> Vec<LayoutOp> {
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let mut ops = self
            .frame(vec![egui::Event::PointerMoved(pos), button(true)])
            .layout_ops;
        ops.extend(self.frame(vec![button(false)]).layout_ops);
        if ops.is_empty() {
            ops.extend(self.frame(Vec::new()).layout_ops);
        }
        ops
    }

    fn click(&mut self, msg: LayoutMsg) -> Vec<LayoutOp> {
        self.click_at(self.label(msg).center())
    }
}

fn written(ops: &[LayoutOp]) -> &LayoutDraft {
    match ops {
        [LayoutOp::Write { draft, .. }] => draft,
        other => panic!("one write expected: {other:?}"),
    }
}

#[test]
fn the_preview_shows_the_panes_at_scale_under_the_default_layout() {
    let dir = directory("preview", DEV);
    let window = Window::open(&dir);
    let default = i18n::text(
        Lang::EnUs,
        &Msg::Settings(SettingsMsg::Field(
            crate::i18n::SettingsField::DefaultLayout,
        )),
    )
    .into_string();
    assert!(window.rect(&default).max.y < window.rect("dev").min.y);
    let (left, right) = (window.pane("npm test"), window.pane("/tmp"));
    assert!(left.max.x <= right.min.x, "{left:?} {right:?}");
    assert_eq!((left.min.y, left.height()), (right.min.y, PREVIEW.y));
    assert!((left.width() - right.width()).abs() <= PREVIEW_CELL.width);
    assert!((right.max.x - left.min.x - PREVIEW.x).abs() < 1.0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_selected_pane_is_split_and_removed() {
    let dir = directory("split", DEV);
    let mut window = Window::open(&dir);
    assert_eq!(window.click_at(window.pane("/tmp").center()), []);
    let ops = window.click(LayoutMsg::SplitDown);
    let tree = &written(&ops).layout.tabs[0].tree;
    assert_eq!(edit::leaves(tree).len(), 3);
    let ops = window.click(LayoutMsg::RemovePane);
    let tree = &written(&ops).layout.tabs[0].tree;
    // The model still holds two panes: the second one was removed.
    assert_eq!(edit::leaves(tree).len(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn dragging_a_border_changes_the_ratio() {
    let dir = directory("drag", DEV);
    let mut window = Window::open(&dir);
    let (left, right) = (window.pane("npm test"), window.pane("/tmp"));
    let start = Pos2::new((left.max.x + right.min.x) / 2.0, left.center().y);
    let end = start + Vec2::new(100.0, 0.0);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    window.frame(vec![egui::Event::PointerMoved(start), button(start, true)]);
    window.frame(vec![egui::Event::PointerMoved(end)]);
    window.frame(Vec::new());
    let mut ops = window.frame(vec![button(end, false)]).layout_ops;
    ops.extend(window.frame(Vec::new()).layout_ops);
    let LayoutNode::Split { ratio, .. } = written(&ops).layout.tabs[0].tree else {
        panic!("a split");
    };
    assert!(ratio > 0.65 && ratio < 0.75, "{ratio}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn tabs_are_added_and_the_list_names_the_new_layout() {
    let dir = directory("tabs", DEV);
    let mut window = Window::open(&dir);
    let ops = window.click(LayoutMsg::AddTab);
    assert_eq!(written(&ops).layout.tabs.len(), 3);
    window.click(LayoutMsg::New);
    assert!(window.view.layouts.naming.is_some());
    window.view.layouts.naming.as_mut().unwrap().text = "dev".to_owned();
    window.click_at(window.rect("Confirm").center());
    window.frame(Vec::new());
    window.label(LayoutMsg::NameTaken);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn saving_the_window_asks_its_name() {
    let dir = directory("save", DEV);
    let mut window = Window::open(&dir);
    window.click(LayoutMsg::SaveWindow);
    window.view.layouts.naming.as_mut().unwrap().text = "work".to_owned();
    let confirm = window.rect("Confirm").center();
    let button = |pressed| egui::Event::PointerButton {
        pos: confirm,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let mut asked = window
        .frame(vec![egui::Event::PointerMoved(confirm), button(true)])
        .save_layout;
    asked = asked.or(window.frame(vec![button(false)]).save_layout);
    asked = asked.or(window.frame(Vec::new()).save_layout);
    assert_eq!(asked.as_deref(), Some("work"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_file_with_errors_is_shown_and_not_edited() {
    let dir = directory("broken", "[[tab]]\ncolour = 1\n[tab.pane]\n");
    let mut window = Window::open(&dir);
    window.label(LayoutMsg::Broken);
    assert_eq!(window.click(LayoutMsg::AddTab), []);
    std::fs::remove_dir_all(&dir).unwrap();
}

fn action_text(msg: ActionMsg) -> String {
    i18n::text(Lang::EnUs, &Msg::Action(msg)).into_string()
}

#[test]
fn the_color_icon_and_group_of_a_tab_are_picked() {
    let dir = directory("appearance", DEV);
    let mut window = Window::open(&dir);
    let open_list = |window: &mut Window, label: ActionMsg, shown: &str| {
        let row = window.rect(&action_text(label)).center().y;
        let at = window
            .texts
            .iter()
            .find(|(text, rect)| text == shown && (rect.center().y - row).abs() < 8.0)
            .map(|(_, rect)| rect.center())
            .unwrap_or_else(|| panic!("no {shown:?} list"));
        assert_eq!(window.click_at(at), []);
        // The popup is measured first, then drawn.
        window.frame(Vec::new());
        window.frame(Vec::new());
    };
    let default = action_text(ActionMsg::TabColorName(TabColorChoice::Default));
    open_list(&mut window, ActionMsg::TabColorMenu, &default);
    let blue = TabColorChoice::Named(NamedTabColor::Blue);
    let at = window
        .rect(&action_text(ActionMsg::TabColorName(blue)))
        .center();
    let ops = window.click_at(at);
    assert_eq!(
        written(&ops).layout.tabs[0].color,
        Some(TabColor::Named(NamedTabColor::Blue))
    );
    // The color list closes.
    window.frame(Vec::new());
    window.frame(Vec::new());
    let automatic = action_text(ActionMsg::TabIconName(None));
    open_list(&mut window, ActionMsg::TabIconMenu, &automatic);
    let editor = action_text(ActionMsg::TabIconName(Some(TabIcon::Editor)));
    let at = window.rect(&editor).center();
    let ops = window.click_at(at);
    assert_eq!(written(&ops).layout.tabs[0].icon, Some(TabIcon::Editor));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_group_is_shown_with_its_settings_under_the_tab() {
    let text = "[[group]]\nname = \"back\"\n[[tab]]\ngroup = \"back\"\ncolor = \"#112233\"\n\
                [tab.pane]\n";
    let dir = directory("groups", text);
    let mut window = Window::open(&dir);
    window.rect("1 [back]");
    // A free color has its field.
    window.rect("#112233");
    assert!(window.label(LayoutMsg::GroupName).top() < window.label(LayoutMsg::Hint).top());
    let ops = window.click(LayoutMsg::GroupCollapsed);
    assert!(written(&ops).layout.groups[0].collapsed);
    let at = window.rect(&action_text(ActionMsg::UngroupTabs)).center();
    let ops = window.click_at(at);
    assert_eq!(written(&ops).layout.groups, []);
    assert_eq!(written(&ops).layout.tabs[0].group, None);
    std::fs::remove_dir_all(&dir).unwrap();
}
