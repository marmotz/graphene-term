use alacritty_terminal::term::color::Colors;

use super::*;
use crate::i18n::TerminalMsg;
use crate::renderer::GridSize;
use crate::timeline::export::redact::{Identity, Redaction, redact};
use crate::timeline::export::testing::document;
use crate::timeline::testing::Session as Shell;

fn window(session: &mut Shell, fits: bool) -> ExportWindow {
    let document = document(session);
    let source = fits.then(|| PictureSource {
        blocks: CapturedBlocks::capture(&mut session.timeline, &document, 40),
        images: Arc::default(),
        failure_dashes: false,
    });
    ExportWindow::new(
        document,
        Arc::new(Palette::default()),
        Colors::default(),
        source,
        GridSize::new(14.0).into(),
        8192,
        Lang::EnUs,
    )
}

fn shell() -> Shell {
    let mut session = Shell::new(1000);
    session.command("ls", &["\x1b[31mred\x1b[0m & <b>"], 0);
    session
}

fn png() -> Vec<u8> {
    let pixels = graphics::Pixels::new(2, 1, vec![255; 8]).unwrap();
    crate::platform::clipboard::encode_png(&pixels, None).unwrap()
}

#[test]
fn each_text_format_copies_its_rendering() {
    let mut window = window(&mut shell(), true);
    let mut copy = |format| {
        window.select(format, Lang::EnUs, |_, _| panic!("no picture asked"));
        window.payload().unwrap()
    };
    let Payload::Text(markdown) = copy(Format::Markdown) else {
        panic!("text expected");
    };
    assert!(markdown.contains("$ ls"));
    let Payload::Text(ansi) = copy(Format::Ansi) else {
        panic!("text expected");
    };
    assert!(ansi.contains("\x1b[31mred"));
    let Payload::Html { html, text } = copy(Format::Html) else {
        panic!("rich text expected");
    };
    assert!(html.contains("&lt;b&gt;"));
    assert!(text.contains("red & <b>") && !text.contains('\x1b'));
}

#[test]
fn the_preview_of_the_colored_formats_hides_the_sequences() {
    let mut window = window(&mut shell(), true);
    window.select(Format::Ansi, Lang::EnUs, |_, _| panic!("no picture asked"));
    let Preview::Colored { lines, .. } = &window.preview else {
        panic!("colors expected");
    };
    assert_eq!(lines[0][0].text, "$ ls");
    assert_eq!(lines[1][0].text, "red");
    assert_ne!(lines[1][0].fg, lines[1][1].fg);
    assert!(lines.iter().flatten().all(|p| !p.text.contains('\x1b')));
}

#[test]
fn the_picture_is_drawn_once_when_first_selected() {
    let mut window = window(&mut shell(), true);
    let mut draws = 0;
    let bytes = png();
    for format in [Format::Markdown, Format::Png, Format::Html, Format::Png] {
        window.select(format, Lang::EnUs, |_, _| {
            draws += 1;
            Ok(bytes.clone())
        });
    }
    assert_eq!(draws, 1);
    assert!(matches!(window.preview, Preview::Picture { .. }));
    assert_eq!(window.payload(), Some(Payload::Picture(bytes)));
}

#[test]
fn a_picture_too_large_is_explained_and_not_copied() {
    for fits in [false, true] {
        let mut window = window(&mut shell(), fits);
        window.select(Format::Png, Lang::EnUs, |_, _| {
            Err(ExportError::TooLarge {
                width: 1,
                height: 9000,
                max: 8192,
            })
        });
        let Preview::Unavailable(why) = &window.preview else {
            panic!("a message expected");
        };
        assert_eq!(
            *why,
            i18n::text(
                Lang::EnUs,
                &Msg::Terminal(TerminalMsg::ExportTooLarge { max: 8192 })
            )
        );
        assert_eq!(window.payload(), None);
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("graphene-export-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_proposed_name_follows_the_format() {
    assert_eq!(
        Format::ALL.map(file_name),
        [
            "graphene-export.md",
            "graphene-export.html",
            "graphene-export.ansi",
            "graphene-export.png",
        ]
    );
}

#[test]
fn a_save_writes_the_format_asked_for() {
    let dir = temp_dir("write");
    let mut window = window(&mut shell(), true);
    let bytes = png();
    for format in Format::ALL {
        window.select(format, Lang::EnUs, |_, _| Ok(bytes.clone()));
        assert_eq!(window.start_saving(), Some(format));
        // Another format shown while the dialog is open does not change the file.
        window.select(Format::Markdown, Lang::EnUs, |_, _| Ok(bytes.clone()));
        let path = dir.join(file_name(format));
        let id = window.id;
        assert_eq!(window.save(id, Some(&path), Lang::EnUs), Some(format));
        assert_eq!(Some(std::fs::read(&path).unwrap()), window.contents(format));
    }
    assert_eq!(
        std::fs::read(dir.join("graphene-export.png")).unwrap(),
        bytes
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_dismissed_dialog_or_another_window_writes_nothing() {
    let dir = temp_dir("ignored");
    let path = dir.join("out.md");
    let mut window = window(&mut shell(), true);
    window.select(Format::Markdown, Lang::EnUs, |_, _| {
        panic!("no picture asked")
    });
    assert_eq!(window.start_saving(), Some(Format::Markdown));
    assert_eq!(window.start_saving(), None, "one dialog at a time");
    let id = window.id;
    assert_eq!(window.save(id + 1, Some(&path), Lang::EnUs), None);
    assert_eq!(window.save(id, None, Lang::EnUs), None);
    assert!(window.error.is_none());
    assert_eq!(window.save(id, Some(&path), Lang::EnUs), None, "answered");
    assert!(!path.exists());
    assert_eq!(window.start_saving(), Some(Format::Markdown));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_failed_write_shows_in_the_window() {
    let dir = temp_dir("failed");
    let mut window = window(&mut shell(), true);
    window.select(Format::Markdown, Lang::EnUs, |_, _| {
        panic!("no picture asked")
    });
    window.start_saving();
    let id = window.id;
    let path = dir.join("missing").join("out.md");
    assert_eq!(window.save(id, Some(&path), Lang::EnUs), None);
    assert!(window.error.is_some());
    assert_eq!(window.start_saving(), Some(Format::Markdown));
    assert!(window.error.is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn building_the_frame_again_forgets_the_picture() {
    let mut window = window(&mut shell(), true);
    window.select(Format::Png, Lang::EnUs, |_, _| Ok(png()));
    assert!(window.picture.is_some());
    let plain = window.frame.clone();

    let redaction = Redaction {
        added: ["red".to_owned()].into(),
        ..Redaction::default()
    };
    let marks = redact(&window.document, &Identity::default(), &redaction).marks;
    window.build_frame(&marks, Lang::EnUs);

    assert!(window.picture.is_none());
    assert_ne!(window.frame, plain);
}
