use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Shape, pos2, vec2};

use super::*;
use crate::i18n::UiText;
use crate::input::{Action, ActionGroup};
use crate::renderer::chrome::command_palette::{Command, Entry, PaletteGroup};
use crate::renderer::chrome::context_menu::{Command as MenuCommand, ContextMenu, Item, MenuHit};
use crate::renderer::chrome::dialog::RerunDirectory;
use crate::renderer::chrome::dialog::{Answer, ConfirmClose, GuardRequest, SshModeRequest, Target};
use crate::renderer::egui_layer::fonts::{self, Faces};
use crate::renderer::frame::redact::ScreenMask;
use crate::terminal::PaneId;
use crate::theme::palette::Palette;
use crate::timeline::BlockId;
use crate::timeline::rerun::Directories;

fn screen() -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(900.0, 600.0))
}

/// The shapes of a frame showing `overlay`.
fn shapes(ctx: &egui::Context, overlay: &mut Overlay) -> (OverlayFrame, Vec<Shape>) {
    let input = RawInput {
        screen_rect: Some(screen()),
        ..RawInput::default()
    };
    let mut shown = OverlayFrame::default();
    let mut output = ctx.run_ui(input, |ui| {
        shown = show(
            ui,
            overlay,
            Lang::EnUs,
            None,
            &Palette::blank(),
            ScreenMask::default(),
        );
    });
    output.textures_delta.clear();
    let shapes = output.shapes.into_iter().map(|c| c.shape).collect();
    (shown, shapes)
}

/// Runs a frame showing `overlay`: what it gave and the texts drawn.
fn frame(
    ctx: &egui::Context,
    overlay: &mut Overlay,
    preedit: Option<&str>,
    events: Vec<Event>,
) -> (OverlayFrame, Vec<(Rect, String)>) {
    let input = RawInput {
        screen_rect: Some(screen()),
        events,
        ..RawInput::default()
    };
    let mut shown = OverlayFrame::default();
    let mut output = ctx.run_ui(input, |ui| {
        shown = show(
            ui,
            overlay,
            Lang::EnUs,
            preedit,
            &Palette::blank(),
            ScreenMask::default(),
        );
    });
    output.textures_delta.clear();
    let texts = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => Some((
                text.galley.rect.translate(text.pos.to_vec2()),
                text.galley.job.text.clone(),
            )),
            _ => None,
        })
        .collect();
    (shown, texts)
}

fn settle(ctx: &egui::Context, overlay: &mut Overlay) -> Vec<(Rect, String)> {
    frame(ctx, overlay, None, Vec::new());
    frame(ctx, overlay, None, Vec::new());
    frame(ctx, overlay, None, Vec::new()).1
}

fn click(ctx: &egui::Context, overlay: &mut Overlay, at: Pos2) -> Option<OverlayAsked> {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(
        ctx,
        overlay,
        None,
        vec![Event::PointerMoved(at), button(true)],
    );
    frame(ctx, overlay, None, vec![button(false)]).0.asked
}

fn name_overlay() -> Overlay {
    Overlay::Name(NameBox::new(PaneId(0), "dev"))
}

#[test]
fn the_name_box_shows_its_heading_above_its_field_then_the_composition() {
    let ctx = egui::Context::default();
    let mut overlay = name_overlay();
    let texts = settle(&ctx, &mut overlay);
    let [(heading, first), (field, second)] = &texts[..] else {
        panic!("{texts:?}");
    };
    assert_eq!(first, "Rename the tab");
    assert_eq!(second, "dev");
    assert!(heading.bottom() < field.top());
    assert_eq!(heading.left(), field.left());
    let (shown, _) = frame(&ctx, &mut overlay, None, Vec::new());
    assert_eq!(shown.asked, None);
    assert!(
        shown
            .ime_area
            .is_some_and(|area| screen().contains_rect(area))
    );
    let (_, texts) = frame(&ctx, &mut overlay, Some("é"), Vec::new());
    assert_eq!(texts[1].1, "é");
}

#[test]
fn a_click_in_the_name_box_places_the_caret_and_one_beside_it_cancels() {
    let ctx = egui::Context::default();
    let mut overlay = name_overlay();
    let texts = settle(&ctx, &mut overlay);
    let field = texts[1].0;
    assert_eq!(
        click(&ctx, &mut overlay, pos2(field.left(), field.center().y)),
        Some(OverlayAsked::Name(NameAsked::Caret(0)))
    );
    assert_eq!(
        click(&ctx, &mut overlay, pos2(10.0, 550.0)),
        Some(OverlayAsked::Name(NameAsked::Cancel))
    );
}

#[test]
fn the_context_menu_is_painted_without_dimming_nor_asking_anything() {
    let ctx = context();
    let mut overlay = Overlay::Menu(ContextMenu::new(
        (100.0, 50.0),
        vec![Item::Entry {
            label: UiText::user("Copy"),
            shortcut: None,
            accelerator: None,
            enabled: true,
            command: MenuCommand::Action(Action::Copy),
        }],
    ));
    let texts = settle(&ctx, &mut overlay);
    let drawn: Vec<&str> = texts.iter().map(|text| text.1.as_str()).collect();
    assert_eq!(drawn, ["Copy"]);
    let (shown, _) = frame(&ctx, &mut overlay, None, Vec::new());
    assert!(shown.ime_area.is_none());
    assert_eq!(click(&ctx, &mut overlay, pos2(5.0, 5.0)), None);
    assert!(!overlay.is_modal());
    assert!(name_overlay().is_modal());
    let Overlay::Menu(menu) = &overlay else {
        unreachable!();
    };
    assert_eq!(menu.hit_at(5.0, 5.0), MenuHit::Outside);
}

#[test]
fn a_dialog_reports_its_buttons_and_ignores_a_click_beside_it() {
    let mut overlay = Overlay::ReplaceLayout("dev".to_owned());
    assert!(overlay.is_modal());
    let ctx = context();
    let texts = settle(&ctx, &mut overlay);
    let replace = texts.iter().find(|t| t.1 == "Replace").expect("button").0;
    assert_eq!(
        click(&ctx, &mut overlay, replace.center()),
        Some(OverlayAsked::Dialog(DialogClick::Button(Answer::Replace)))
    );
    assert_eq!(click(&ctx, &mut overlay, pos2(5.0, 5.0)), None);
}

#[test]
fn every_dialog_shows_its_title() {
    let confirm = ConfirmClose {
        target: Target::Window,
        programs: vec!["vim".to_owned()],
        background: false,
        dont_ask: false,
    };
    let ssh = SshModeRequest {
        pane: PaneId(0),
        id: 1,
        host: "me@db".to_owned(),
        from: None,
    };
    let guard = GuardRequest::paste("ls\n".to_owned(), vec![PaneId(0)]);
    let rerun = RerunDirectory {
        pane: PaneId(0),
        block: BlockId(0),
        directories: Directories {
            original: "/work".into(),
            current: "/home".into(),
            enterable: true,
        },
    };
    for (mut overlay, title) in [
        (
            Overlay::RerunDirectory(rerun),
            "Run in the directory of the block?",
        ),
        (Overlay::Confirm(confirm), "Close the window?"),
        (Overlay::SshMode(ssh), "Shell integration on me@db"),
        (Overlay::Guard(guard), "Paste 1 line?"),
    ] {
        assert!(overlay.is_modal());
        let ctx = context();
        let texts = settle(&ctx, &mut overlay);
        assert_eq!(texts[0].1, title);
    }
}

#[test]
fn any_press_closes_the_ascii_drawing() {
    let mut overlay = Overlay::Art;
    assert!(overlay.is_modal());
    for at in [pos2(450.0, 300.0), pos2(5.0, 5.0)] {
        let ctx = context();
        settle(&ctx, &mut overlay);
        let press = vec![
            Event::PointerMoved(at),
            Event::PointerButton {
                pos: at,
                button: PointerButton::Secondary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ];
        let (shown, _) = frame(&ctx, &mut overlay, None, press);
        assert_eq!(shown.asked, Some(OverlayAsked::CloseArt));
    }
}

/// An egui context with the fonts of the layer, the palette drawing its icons.
fn context() -> egui::Context {
    let ctx = egui::Context::default();
    ctx.set_fonts(fonts::definitions(Faces::default()));
    ctx
}

fn palette_overlay() -> Overlay {
    let entry = Entry {
        command: Command::Action(Action::Copy),
        group: PaletteGroup::Actions(ActionGroup::Clipboard),
        label: crate::i18n::UiText::user("Copy"),
        shortcut: None,
        keywords: String::new(),
        description: None,
        topic: None,
    };
    Overlay::Palette {
        palette: Box::new(CommandPalette::new(Lang::EnUs, vec![entry], Vec::new())),
        picker: None,
        snippets: Vec::new(),
    }
}

#[test]
fn the_palette_reports_the_clicked_row_and_closes_on_a_click_beside_it() {
    let ctx = context();
    let mut overlay = palette_overlay();
    let texts = settle(&ctx, &mut overlay);
    let row = texts
        .iter()
        .find(|(_, text)| text == "Copy")
        .expect("row")
        .0;
    let (shown, _) = frame(&ctx, &mut overlay, None, Vec::new());
    assert_eq!(shown.asked, None);
    assert!(shown.ime_area.is_some());
    assert_eq!(
        click(&ctx, &mut overlay, row.center()),
        Some(OverlayAsked::Palette(PaletteAsked::Click(
            PaletteClick::Row(0)
        )))
    );
    assert!(overlay.is_modal());
    assert_eq!(
        click(&ctx, &mut overlay, pos2(10.0, 550.0)),
        Some(OverlayAsked::Palette(PaletteAsked::Close))
    );
}

#[test]
fn the_wheel_over_the_window_scrolls_the_palette() {
    let ctx = context();
    let mut overlay = palette_overlay();
    settle(&ctx, &mut overlay);
    let wheel = Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, -2.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    };
    let (shown, _) = frame(&ctx, &mut overlay, None, vec![wheel]);
    assert_eq!(
        shown.asked,
        Some(OverlayAsked::Palette(PaletteAsked::Scroll(2)))
    );
}

#[test]
fn the_snippet_box_is_drawn_near_the_top_and_closed_beside_it() {
    let snippet = crate::snippets::Snippet {
        name: "Checkout".into(),
        command: "git checkout {{branch}}".into(),
        description: String::new(),
        tags: Vec::new(),
        author: None,
        url: None,
        mail: None,
        updated: None,
        params: Vec::new(),
        origin: crate::snippets::Origin::Global,
    };
    let mut overlay = Overlay::SnippetPopup(SnippetFill::new(&snippet));
    assert!(overlay.is_modal());
    let ctx = egui::Context::default();
    ctx.set_fonts(fonts::definitions(Faces::default()));
    let texts = settle(&ctx, &mut overlay);
    let (title, _) = texts.iter().find(|t| t.1 == "Checkout").unwrap();
    assert!(title.top() < screen().center().y);
    let (value, _) = texts.iter().find(|t| t.1 == "{{branch}}").unwrap();
    assert!(matches!(
        click(&ctx, &mut overlay, value.center()),
        Some(OverlayAsked::Snippet(SnippetAsked::Value { param: 0, .. }))
    ));
    assert_eq!(
        click(&ctx, &mut overlay, pos2(5.0, 5.0)),
        Some(OverlayAsked::Snippet(SnippetAsked::Cancel))
    );
}

#[test]
fn the_directory_dialog_lines_up_its_directories_and_buttons() {
    let mut overlay = Overlay::RerunDirectory(RerunDirectory {
        pane: PaneId(0),
        block: BlockId(0),
        directories: Directories {
            original: "/work/project".into(),
            current: "/home/me".into(),
            enterable: true,
        },
    });
    let ctx = context();
    let texts = settle(&ctx, &mut overlay);
    let at = |text: &str| {
        let found = texts.iter().find(|t| t.1 == text);
        found.unwrap_or_else(|| panic!("{text} in {texts:?}")).0
    };
    let (block, prompt) = (at("Block:  /work/project"), at("Prompt: /home/me"));
    assert_eq!(block.left(), prompt.left());
    assert!(block.bottom() <= prompt.top() + 0.5);
    let buttons = ["Cancel", "Run here", "Original directory"].map(at);
    for pair in buttons.windows(2) {
        assert!(pair[0].right() < pair[1].left(), "{buttons:?}");
        assert!((pair[0].top() - pair[1].top()).abs() < 0.5, "{buttons:?}");
    }
    assert!(prompt.bottom() < buttons[0].top());
    assert_eq!(
        click(&ctx, &mut overlay, buttons[2].center()),
        Some(OverlayAsked::Dialog(DialogClick::Button(
            Answer::RunOriginal
        )))
    );
}

#[test]
fn the_watch_box_stacks_its_labelled_fields_and_a_click_picks_one() {
    let mut overlay = Overlay::Watch(Box::new(WatchBox::new(
        PaneId(0),
        BlockId(0),
        Some("/work/project".into()),
        None,
    )));
    assert!(overlay.is_modal());
    let ctx = context();
    let texts = settle(&ctx, &mut overlay);
    let at = |start: &str| {
        let found = texts.iter().find(|t| t.1.starts_with(start));
        found.unwrap_or_else(|| panic!("{start} in {texts:?}")).0
    };
    let rows = [
        "Rerun on each file change",
        "Watched directory",
        "/work/project",
        "Also ignore",
        "Patterns as in",
        if cfg!(target_os = "macos") {
            "Cmd+Enter: start"
        } else {
            "Ctrl+Enter: start"
        },
    ]
    .map(at);
    for pair in rows.windows(2) {
        assert!(pair[0].bottom() <= pair[1].top() + 0.5, "{rows:?}");
        assert!((pair[0].left() - pair[1].left()).abs() < 0.5, "{rows:?}");
    }
    // The empty field of the patterns, under its label.
    let patterns = pos2(
        rows[3].left() + 2.0,
        (rows[3].bottom() + rows[4].top()) / 2.0,
    );
    assert_eq!(
        click(&ctx, &mut overlay, patterns),
        Some(OverlayAsked::Watch(WatchAsked::Caret(
            WatchField::Patterns,
            0
        )))
    );
    assert_eq!(
        click(&ctx, &mut overlay, pos2(5.0, 5.0)),
        Some(OverlayAsked::Watch(WatchAsked::Cancel))
    );

    // Each pattern has its own row, and a click picks the row under it.
    let Overlay::Watch(watch) = &mut overlay else {
        unreachable!()
    };
    watch.click(WatchField::Patterns, 0);
    watch.edit(|field| field.insert("*.md\ndist/"));
    let texts = settle(&ctx, &mut overlay);
    let row = |text: &str| texts.iter().find(|t| t.1 == text).expect("a row").0;
    let (first, second) = (row("*.md"), row("dist/"));
    assert!(first.bottom() <= second.top() + 0.5);
    assert_eq!(
        click(&ctx, &mut overlay, pos2(second.left(), second.center().y)),
        Some(OverlayAsked::Watch(WatchAsked::Caret(
            WatchField::Patterns,
            "*.md\n".len()
        )))
    );
}

#[test]
fn the_ignored_patterns_scroll_past_twelve_rows() {
    let mut overlay = Overlay::Watch(Box::new(WatchBox::new(
        PaneId(0),
        BlockId(0),
        Some("/work/project".into()),
        None,
    )));
    let ctx = context();
    // Twelve rows are shown at most, scrolled to the line of the caret.
    let Overlay::Watch(watch) = &mut overlay else {
        unreachable!()
    };
    watch.click(WatchField::Patterns, 0);
    watch.edit(|field| {
        field.select_all();
        let lines: Vec<String> = (0..20).map(|n| format!("p{n:02}")).collect();
        field.insert(&lines.join("\n"))
    });
    let shown = settle(&ctx, &mut overlay)
        .into_iter()
        .filter(|t| t.1.starts_with('p'))
        .map(|t| t.1)
        .collect::<Vec<_>>();
    assert_eq!(shown.len(), 12, "{shown:?}");
    assert_eq!(shown.last().map(String::as_str), Some("p19"));

    // The wheel over the area scrolls it, and a move of the caret brings its line back.
    let first_row = |texts: &[(Rect, String)]| {
        let row = texts.iter().find(|t| t.1.starts_with('p'));
        row.map(|t| (t.0.center(), t.1.clone())).expect("a row")
    };
    let (over, _) = first_row(&settle(&ctx, &mut overlay));
    let wheel = |y| Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, y),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    };
    frame(&ctx, &mut overlay, None, vec![Event::PointerMoved(over)]);
    frame(&ctx, &mut overlay, None, vec![wheel(3.0)]);
    assert_eq!(first_row(&settle(&ctx, &mut overlay)).1, "p05");
    frame(&ctx, &mut overlay, None, vec![wheel(100.0)]);
    assert_eq!(first_row(&settle(&ctx, &mut overlay)).1, "p00");
    let Overlay::Watch(watch) = &mut overlay else {
        unreachable!()
    };
    watch.edit(|field| field.insert("x"));
    assert_eq!(first_row(&settle(&ctx, &mut overlay)).1, "p08");

    // The scrollbar on the right shows where the text stands and drags it, without
    // moving the caret.
    let bar = |ctx: &egui::Context, overlay: &mut Overlay| {
        let (_, output) = shapes(ctx, overlay);
        output
            .into_iter()
            .find_map(|shape| match shape {
                Shape::Rect(rect) if rect.rect.width() == 6.0 => Some(rect.rect),
                _ => None,
            })
            .expect("a scrollbar")
    };
    settle(&ctx, &mut overlay);
    let bottom = bar(&ctx, &mut overlay);
    let press = |at, pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let up = pos2(bottom.center().x, bottom.top() - 500.0);
    let grab = bottom.center();
    frame(
        &ctx,
        &mut overlay,
        None,
        vec![Event::PointerMoved(grab), press(grab, true)],
    );
    let dragged = frame(&ctx, &mut overlay, None, vec![Event::PointerMoved(up)]).0;
    assert_eq!(dragged.asked, None);
    let released = frame(&ctx, &mut overlay, None, vec![press(up, false)]).0;
    assert_eq!(released.asked, None);
    assert_eq!(first_row(&settle(&ctx, &mut overlay)).1, "p00");
    assert!(bar(&ctx, &mut overlay).top() < bottom.top());
}
