use alacritty_terminal::vte::ansi::Rgb;
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Shape, pos2, vec2};

use super::*;
use crate::renderer::egui_layer::fonts::{self, Faces};
use crate::snippets::{Origin, Param, Snippet};

fn snippet(command: &str, description: &str) -> Snippet {
    Snippet {
        name: "Checkout".into(),
        command: command.into(),
        description: description.into(),
        tags: Vec::new(),
        author: None,
        url: None,
        mail: None,
        updated: None,
        params: vec![Param {
            name: "branch".into(),
            default: "main".into(),
            description: "Where\nto".into(),
        }],
        origin: Origin::Global,
    }
}

struct Drawn {
    frame: SnippetFrame,
    /// The filled rectangles with their fill and border colors.
    rects: Vec<(Rect, Color32, Color32)>,
    texts: Vec<(Rect, String, Color32)>,
}

impl Drawn {
    fn text(&self, text: &str) -> (Rect, Color32) {
        let found = self.texts.iter().find(|t| t.1 == text);
        let (rect, _, color) = found.unwrap_or_else(|| panic!("{text}"));
        (*rect, *color)
    }

    fn filled(&self, fill: Color32) -> Vec<Rect> {
        self.rects
            .iter()
            .filter(|r| r.1 == fill)
            .map(|r| r.0)
            .collect()
    }
}

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    ctx.set_fonts(fonts::definitions(Faces::default()));
    ctx
}

/// A palette whose colors are all told apart.
fn palette() -> Palette {
    let gray = |value| Rgb {
        r: value,
        g: value,
        b: value,
    };
    let mut palette = Palette::blank();
    palette.background = gray(1);
    palette.foreground = gray(2);
    palette.selection_background = gray(3);
    palette.selection_foreground = Some(gray(4));
    palette.ui.palette_text = gray(5);
    palette.ui.palette_match = gray(6);
    palette.ui.palette_selection_background = gray(7);
    palette.ui.tab_inactive_text = gray(8);
    palette.ui.pane_border = gray(9);
    palette
}

fn draw(ctx: &egui::Context, fill: &SnippetFill, width: f32, events: Vec<Event>) -> Drawn {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 600.0))),
        events,
        ..RawInput::default()
    };
    let mut frame = None;
    let mut output = ctx.run_ui(input, |ui| {
        frame = Some(snippet_box(ui, fill, None, Lang::EnUs, &palette()));
    });
    output.textures_delta.clear();
    let (mut rects, mut texts) = (Vec::new(), Vec::new());
    for clipped in &output.shapes {
        match &clipped.shape {
            Shape::Rect(shape) => rects.push((shape.rect, shape.fill, shape.stroke.color)),
            Shape::Text(shape) => texts.push((
                shape.galley.rect.translate(shape.pos.to_vec2()),
                shape.galley.job.text.clone(),
                shape.galley.job.sections[0].format.color,
            )),
            _ => {}
        }
    }
    Drawn {
        frame: frame.unwrap(),
        rects,
        texts,
    }
}

#[test]
fn the_parts_are_stacked_in_the_colors_of_the_terminal_and_of_the_interface() {
    let fill = SnippetFill::new(&snippet("git checkout {{branch}}", "Switch\nbranch"));
    let drawn = draw(&context(), &fill, 700.0, Vec::new());
    let palette = palette();
    let ui = &palette.ui;
    let (title, title_color) = drawn.text("Checkout");
    assert_eq!(title_color, color(ui.palette_text));
    let (description, _) = drawn.text("Switch branch");
    let (command, command_color) = drawn.text("git checkout ");
    assert_eq!(command_color, color(palette.foreground));
    let (value, value_color) = drawn.text("main");
    assert_eq!(value_color, color(palette.selection_foreground.unwrap()));
    let (param, param_color) = drawn.text("branch");
    assert_eq!(param_color, color(ui.palette_match));
    let (position, _) = drawn.text("1/1");
    let (help, _) = drawn.text("Where to");
    let (keys, keys_color) = drawn.texts.last().map(|t| (t.0, t.2)).unwrap();
    assert_eq!(keys_color, color(ui.tab_inactive_text));
    for (above, below) in [
        (title, description),
        (description, command),
        (command, param),
        (param, help),
        (help, keys),
    ] {
        assert!(above.max.y <= below.min.y, "{above:?} {below:?}");
    }
    assert!(position.left() > param.right());
    assert_eq!(position.top(), param.top());

    // The command on the background of the terminal, its value on a framed tag and
    // selected.
    let [frame] = drawn.filled(color(palette.background))[..] else {
        panic!("{:?}", drawn.rects);
    };
    assert!(frame.contains_rect(command) && frame.contains_rect(value));
    let [tag] = drawn.filled(color(ui.palette_selection_background))[..] else {
        panic!("{:?}", drawn.rects);
    };
    assert!(
        drawn
            .rects
            .iter()
            .any(|r| r.0 == tag && r.2 == color(ui.palette_match))
    );
    assert_eq!(drawn.filled(color(palette.selection_background)), [tag]);
    assert_eq!(drawn.frame.ime_area.height(), tag.height());
    assert!(drawn.frame.clicked.is_none());
}

#[test]
fn a_click_on_a_value_gives_its_parameter_and_offset() {
    let fill = SnippetFill::new(&snippet("git checkout {{branch}}", ""));
    let ctx = context();
    let (value, _) = draw(&ctx, &fill, 700.0, Vec::new()).text("main");
    let click = |at: Pos2| {
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        draw(
            &ctx,
            &fill,
            700.0,
            vec![Event::PointerMoved(at), button(true)],
        );
        draw(&ctx, &fill, 700.0, vec![button(false)]).frame.clicked
    };
    assert_eq!(
        click(pos2(value.left() + 1.0, value.center().y)),
        Some((0, Some(0)))
    );
    assert_eq!(
        click(pos2(value.right() - 1.0, value.center().y)),
        Some((0, Some(4)))
    );
    assert_eq!(click(pos2(value.right() + 100.0, value.center().y)), None);
    // Egui does not take the keyboard.
    assert!(ctx.memory(|memory| memory.focused().is_none()));
}

#[test]
fn a_long_command_wraps_inside_its_frame() {
    let command = format!("{} {{{{branch}}}} {}", "x".repeat(80), "日".repeat(30));
    let fill = SnippetFill::new(&snippet(&command, ""));
    let drawn = draw(&context(), &fill, 300.0, Vec::new());
    let [frame] = drawn.filled(color(palette().background))[..] else {
        panic!("{:?}", drawn.rects);
    };
    let inside: Vec<_> = drawn
        .texts
        .iter()
        .filter(|t| t.1.starts_with('x') || t.1.starts_with('日'))
        .collect();
    assert!(inside.len() > 30);
    for (rect, text, _) in inside {
        assert!(frame.contains(rect.min), "{text}");
        // Half a point of rounding of the glyphs.
        assert!(text == "日" || rect.max.x <= frame.max.x + 0.5, "{text}");
    }
}

#[test]
fn the_variables_stand_out_on_every_built_in_theme() {
    use crate::theme::{BUILT_IN, HIDDEN};
    use std::path::Path;
    fn contrast(a: Rgb, b: Rgb) -> f64 {
        fn luminance(color: Rgb) -> f64 {
            let channel = |value: u8| {
                let c = f64::from(value) / 255.0;
                if c <= 0.039_28 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
        }
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    for (name, text) in BUILT_IN.iter().chain(HIDDEN) {
        let (palette, _) = crate::theme::parse(text, &Palette::blank(), Path::new(name));
        let ui = palette.ui;
        let colors = PopupColors::of(&palette);
        // The values read on their tag; some themes draw the tag in the very color of
        // the terminal, where the accent alone sets them apart from the text.
        let value = contrast(ui.palette_match, ui.palette_selection_background);
        assert!(value >= 3.0, "theme {name}: value on its tag {value:.2}");
        assert_ne!(
            ui.palette_match, colors.text,
            "theme {name}: values and text share a color"
        );
        let hint = contrast(ui.tab_inactive_text, ui.palette_selection_background);
        assert!(
            hint >= 1.5,
            "theme {name}: placeholder on its tag {hint:.2}"
        );
        // Selected, a value is drawn as the terminal draws selected text.
        let selected = contrast(colors.selected_text, colors.selection);
        assert!(
            selected >= 1.5,
            "theme {name}: selected value {selected:.2}"
        );
    }
}
