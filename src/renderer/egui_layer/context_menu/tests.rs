use egui::{RawInput, Shape, pos2, vec2};

use super::*;
use crate::i18n::UiText;
use crate::input::Action;
use crate::renderer::chrome::context_menu::{Command, Item, MenuHit, MenuLevel};
use crate::theme::palette::Palette;

fn colors() -> UiColors {
    let rgb = |r| Rgb { r, g: 0, b: 0 };
    UiColors {
        palette_background: rgb(100),
        palette_selection_background: rgb(200),
        palette_text: rgb(1),
        tab_inactive_text: rgb(2),
        palette_match: rgb(3),
        pane_border: rgb(5),
        ..Palette::blank().ui
    }
}

fn red(r: u8) -> Color32 {
    Color32::from_rgb(r, 0, 0)
}

fn entry(label: &str, shortcut: Option<&str>, enabled: bool) -> Item {
    Item::Entry {
        label: UiText::user(label),
        shortcut: shortcut.map(str::to_owned),
        accelerator: None,
        enabled,
        command: Command::Action(Action::Copy),
    }
}

fn menu() -> ContextMenu {
    let theme = Item::Entry {
        label: UiText::user("nord"),
        shortcut: None,
        accelerator: None,
        enabled: true,
        command: Command::Theme("nord".to_owned()),
    };
    ContextMenu::new(
        (50.0, 40.0),
        vec![
            entry("Copy", Some("Ctrl+C"), true),
            Item::Separator,
            entry("Paste", None, false),
            Item::Submenu {
                label: UiText::user("Themes"),
                entries: vec![theme],
            },
        ],
    )
    .with_active_theme("nord")
}

struct Drawn {
    fills: Vec<(Rect, Color32)>,
    lines: Vec<Color32>,
    texts: Vec<(Rect, String, Color32)>,
}

impl Drawn {
    fn text(&self, text: &str) -> &(Rect, String, Color32) {
        self.texts
            .iter()
            .find(|drawn| drawn.1 == text)
            .unwrap_or_else(|| panic!("{text} is not drawn"))
    }
}

fn draw(menu: &mut ContextMenu) -> Drawn {
    let ctx = Context::default();
    let input = || RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 400.0))),
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input(), |ui| context_menu(ui.ctx(), menu, &colors()));
    output.textures_delta.clear();
    let mut drawn = Drawn {
        fills: Vec::new(),
        lines: Vec::new(),
        texts: Vec::new(),
    };
    for clipped in &output.shapes {
        match &clipped.shape {
            Shape::Rect(rect) => drawn.fills.push((rect.rect, rect.fill)),
            Shape::LineSegment { stroke, .. } => drawn.lines.push(stroke.color),
            Shape::Text(text) => drawn.texts.push((
                text.galley.rect.translate(text.pos.to_vec2()),
                text.galley.job.text.clone(),
                text.galley
                    .job
                    .sections
                    .first()
                    .map_or(text.fallback_color, |section| section.format.color),
            )),
            _ => {}
        }
    }
    drawn
}

#[test]
fn the_rows_are_drawn_in_the_colors_of_their_state() {
    let mut menu = menu();
    let drawn = draw(&mut menu);
    assert_eq!(drawn.text("Copy").2, red(1));
    assert_eq!(drawn.text("Ctrl+C").2, red(2));
    assert_eq!(drawn.text("Paste").2, red(2));
    assert_eq!(drawn.text("Themes").2, red(1));
    assert_eq!(drawn.text("\u{203a}").2, red(2));
    assert_eq!(drawn.lines, [red(5)]);
    // The box opens at the anchor, its texts inside it, the shortcut right of the label.
    let copy = drawn.text("Copy").0;
    let shortcut = drawn.text("Ctrl+C").0;
    assert!(copy.left() > 50.0 && copy.top() > 40.0);
    assert!(shortcut.left() > copy.right());
    assert_eq!(menu.hit_at(50.0, 40.0), MenuHit::Box);
    assert_eq!(
        menu.hit_at(copy.center().x, copy.center().y),
        MenuHit::Entry {
            level: MenuLevel(0),
            index: 0
        }
    );
}

#[test]
fn the_selected_row_is_highlighted_and_its_submenu_drawn_over_it() {
    let mut menu = menu();
    let themes = draw(&mut menu).text("Themes").0;
    menu.hover_at(themes.center().x, themes.center().y);
    let drawn = draw(&mut menu);
    let hovered = Color32::from_rgb(145, 0, 0);
    assert!(
        drawn
            .fills
            .iter()
            .any(|(rect, fill)| *fill == hovered && rect.contains(themes.center()))
    );
    let theme = drawn.text("nord");
    assert_eq!(theme.2, red(3), "the active theme");
    assert!(theme.0.left() > themes.right());
}

#[test]
fn the_reason_of_a_greyed_out_entry_shows_beside_the_menu_under_the_pointer() {
    let mut menu = ContextMenu::new(
        (50.0, 40.0),
        vec![Item::Unavailable {
            label: UiText::user("Rerun block"),
            shortcut: None,
            reason: UiText::user("Not at the prompt."),
        }],
    );
    let drawn = draw(&mut menu);
    let label = drawn.text("Rerun block").clone();
    assert_eq!(label.2, red(2));
    assert!(
        drawn
            .texts
            .iter()
            .all(|text| text.1 != "Not at the prompt.")
    );

    menu.hover_at(label.0.center().x, label.0.center().y);
    let drawn = draw(&mut menu);
    let reason = drawn.text("Not at the prompt.");
    assert!(reason.0.left() > label.0.right(), "{reason:?}");
    assert_eq!(reason.2, red(1));
}
