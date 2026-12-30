use egui::{Pos2, Rect, Shape, Vec2};

use super::*;
use crate::config::Config;
use crate::i18n::SettingsSection;
use crate::renderer::egui_layer::fonts;
use crate::settings::model::{LoadErrors, Value};
use crate::theme::appearance::Appearance;

fn model(text: &str) -> SettingsModel {
    let file = std::path::PathBuf::from("/tmp/config.toml");
    let (config, errors) = Config::parse(text, &Config::default(), &file);
    assert!(errors.is_empty(), "{errors:?}");
    let mut model = SettingsModel::new(&config, &LoadErrors::default(), None, Appearance::DARK);
    model.set_installed_families(["Alpha", "Beta", "Gamma"].map(str::to_owned).to_vec());
    model
}

const THREE: &str = "[font]\nfallback = [\"Alpha\", \"Beta\", \"Gamma\"]\n";

fn text(msg: SettingsMsg) -> String {
    i18n::text(Lang::EnUs, &Msg::Settings(msg)).into_string()
}

/// The font section on a screen.
struct Screen {
    ctx: egui::Context,
    view: View,
    model: SettingsModel,
    texts: Vec<(String, Rect)>,
    /// The middles of the move buttons, `true` for those pointing up.
    arrows: Vec<(bool, Pos2)>,
}

impl Screen {
    fn open(model: SettingsModel) -> Self {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts::definitions(fonts::Faces::default()));
        let mut view = View::default();
        view.show_section(SettingsSection::Font);
        let mut screen = Self {
            ctx,
            view,
            model,
            texts: Vec::new(),
            arrows: Vec::new(),
        };
        screen.frame(Vec::new());
        screen.frame(Vec::new());
        screen
    }

    fn frame(&mut self, events: Vec<egui::Event>) -> Vec<Change> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 1200.0))),
            events,
            ..egui::RawInput::default()
        };
        let mut changes = Vec::new();
        let mut output = self.ctx.run_ui(input, |ui| {
            changes = self.view.show(ui, Lang::EnUs, &self.model).changes;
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
        // The triangles of the move buttons are 10 points wide, unlike those of the
        // combo boxes.
        self.arrows = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                Shape::Path(path)
                    if path.points.len() == 3
                        && (path.points[1].x - path.points[2].x - 10.0).abs() < 0.1 =>
                {
                    let (tip, base) = (path.points[0], path.points[1]);
                    Some((tip.y < base.y, Pos2::new(tip.x, (tip.y + base.y) / 2.0)))
                }
                _ => None,
            })
            .collect();
        changes
    }

    fn rects(&self, wanted: &str) -> Vec<Rect> {
        self.texts
            .iter()
            .filter(|(text, _)| text == wanted)
            .map(|(_, rect)| *rect)
            .collect()
    }

    fn rect(&self, wanted: &str) -> Rect {
        *self
            .rects(wanted)
            .last()
            .unwrap_or_else(|| panic!("no {wanted:?} text in {:?}", self.texts))
    }

    fn click(&mut self, pos: Pos2) -> Vec<Change> {
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(vec![egui::Event::PointerMoved(pos), button(true)]);
        let changes = self.frame(vec![button(false)]);
        self.frame(Vec::new());
        changes
    }

    fn arrow(&self, row: usize, up: bool) -> Pos2 {
        self.arrows
            .iter()
            .filter(|(points_up, _)| *points_up == up)
            .nth(row)
            .map(|&(_, pos)| pos)
            .expect("a move button")
    }
}

fn written(list: &[&str]) -> Vec<Change> {
    vec![Change::Set(
        vec!["font".to_owned(), "fallback".to_owned()],
        Value::List(list.iter().map(|name| (*name).to_owned()).collect()),
    )]
}

#[test]
fn the_rows_are_numbered_and_aligned_under_the_fields() {
    let screen = Screen::open(model(THREE));
    let title = screen.rect(&text(SettingsMsg::SettingsGroup(
        SettingsGroup::FontFallback,
    )));
    let hint = screen.rect(&text(SettingsMsg::FontFallbackHint));
    assert!(title.bottom() <= hint.top(), "{title:?} vs {hint:?}");
    let rows: Vec<(Rect, Rect)> = ["1.", "2.", "3."]
        .into_iter()
        .zip(["Alpha", "Beta", "Gamma"])
        .map(|(number, name)| (screen.rect(number), screen.rect(name)))
        .collect();
    assert_eq!(screen.arrows.len(), 6);
    let removes = screen.rects("\u{00d7}");
    assert_eq!(removes.len(), 3);
    for (index, (number, name)) in rows.iter().enumerate() {
        assert!(number.right() < name.left(), "{number:?} vs {name:?}");
        let middle = name.center().y;
        for (other, what) in [
            (number.center().y, "number"),
            (screen.arrow(index, true).y, "up"),
            (screen.arrow(index, false).y, "down"),
            (removes[index].center().y, "remove"),
        ] {
            assert!((other - middle).abs() < 2.0, "{what}: {other} vs {middle}");
        }
        assert_eq!(number.left(), rows[0].0.left());
        assert_eq!(screen.arrow(index, true).x, screen.arrow(0, true).x);
        assert!((removes[index].center().x - removes[0].center().x).abs() < 0.5);
        assert!(name.right() < screen.arrow(index, true).x);
    }
    assert!(hint.bottom() < rows[0].1.top());
    assert!(rows[0].1.bottom() < rows[1].1.top());
    assert!(rows[2].1.bottom() < screen.rect(&text(SettingsMsg::FontFallbackAdd)).top());
}

#[test]
fn a_long_name_keeps_the_buttons_of_every_row_in_a_column() {
    let long = "An Extremely Long Monospace Family Name Nerd Font Propo";
    let screen = Screen::open(model(&format!(
        "[font]\nfallback = [\"Alpha\", \"{long}\"]\n"
    )));
    let removes = screen.rects("\u{00d7}");
    assert_eq!(removes.len(), 2);
    assert_eq!(screen.arrow(0, true).x, screen.arrow(1, true).x);
    assert_eq!(screen.arrow(0, false).x, screen.arrow(1, false).x);
    assert!((removes[0].center().x - removes[1].center().x).abs() < 0.5);
    assert!(screen.rect(long).right() < screen.arrow(1, true).x);
}

#[test]
fn a_row_is_moved_and_removed() {
    let mut screen = Screen::open(model(THREE));
    let down = screen.arrow(0, false);
    assert_eq!(screen.click(down), written(&["Beta", "Alpha", "Gamma"]));
    let up = screen.arrow(2, true);
    assert_eq!(screen.click(up), written(&["Alpha", "Gamma", "Beta"]));
    // The first row has nothing above, the last one nothing below.
    let (first, last) = (screen.arrow(0, true), screen.arrow(2, false));
    assert_eq!(screen.click(first), []);
    assert_eq!(screen.click(last), []);
    let remove = screen.rects("\u{00d7}")[1].center();
    assert_eq!(screen.click(remove), written(&["Alpha", "Gamma"]));
}

#[test]
fn the_add_list_offers_the_families_not_listed_yet() {
    let mut screen = Screen::open(model("[font]\nfallback = [\"Beta\"]\n"));
    let add = screen.rect(&text(SettingsMsg::FontFallbackAdd)).center();
    screen.click(add);
    assert_eq!(screen.rects("Beta").len(), 1);
    let gamma = screen.rect("Gamma").center();
    assert_eq!(screen.click(gamma), written(&["Beta", "Gamma"]));
}

#[test]
fn an_empty_list_says_so_and_removing_the_last_family_removes_the_key() {
    let screen = Screen::open(model(""));
    screen.rect(&text(SettingsMsg::FontFallbackEmpty));
    assert!(screen.arrows.is_empty());
    let mut screen = Screen::open(model("[font]\nfallback = [\"Alpha\"]\n"));
    let remove = screen.rect("\u{00d7}").center();
    assert_eq!(
        screen.click(remove),
        [Change::Remove(vec![
            "font".to_owned(),
            "fallback".to_owned()
        ])]
    );
}
