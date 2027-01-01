use alacritty_terminal::term::color::Colors;

use super::*;
use crate::i18n::TerminalMsg;
use crate::renderer::GridSize;
use crate::timeline::export::testing::document;
use crate::timeline::testing::{Session as Shell, TOKEN_A, base64, enter, prompt, signal, start};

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
        let saved = window.save(id, Some(&path), Lang::EnUs);
        assert_eq!(saved.map(|state| state.format), Some(format));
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

    window.redaction.added = ["red".to_owned()].into();
    window.redact(Lang::EnUs);

    assert!(window.picture.is_none());
    assert_ne!(window.frame, plain);
}

const TOKEN: &str = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";

fn secret_shell() -> Shell {
    let mut session = Shell::new(1000);
    session.command("cat token", &[TOKEN], 0);
    session
}

/// What each text format copies, the plain text of the rich one included.
fn copies(window: &mut ExportWindow) -> Vec<String> {
    let mut copies = Vec::new();
    for format in [Format::Markdown, Format::Html, Format::Ansi] {
        window.select(format, Lang::EnUs, |_, _| panic!("no picture asked"));
        match window.payload().unwrap() {
            Payload::Text(text) => copies.push(text),
            Payload::Html { html, text } => copies.extend([html, text]),
            Payload::Picture(_) => panic!("text expected"),
        }
    }
    copies
}

#[test]
fn secrets_are_hidden_by_default_in_every_text_format() {
    let mut window = window(&mut secret_shell(), true);
    for copy in copies(&mut window) {
        assert!(
            !copy.contains(TOKEN) && copy.contains("[secret 1]"),
            "{copy}"
        );
    }
    let Preview::Colored { lines, .. } = &window.preview else {
        panic!("colors expected");
    };
    assert_eq!(lines[1][0].text, "[secret 1]");

    window.mask(false, false, Lang::EnUs);
    assert!(copies(&mut window).iter().all(|copy| copy.contains(TOKEN)));
    window.mask(true, false, Lang::EnUs);
    assert!(copies(&mut window).iter().all(|copy| !copy.contains(TOKEN)));
}

#[test]
fn the_picture_follows_the_masking() {
    let mut window = window(&mut secret_shell(), true);
    let masked = window.frame.clone();
    window.select(Format::Png, Lang::EnUs, |_, _| Ok(png()));
    window.mask(true, false, Lang::EnUs);
    assert!(window.picture.is_some(), "nothing changed");

    window.mask(false, false, Lang::EnUs);
    assert!(window.picture.is_none());
    assert_ne!(window.frame, masked);
    let mut draws = 0;
    window.select(Format::Png, Lang::EnUs, |_, _| {
        draws += 1;
        Ok(png())
    });
    assert_eq!(draws, 1);
}

#[test]
fn a_save_writes_what_was_shown_and_remembers_its_choices() {
    let dir = temp_dir("masked");
    let path = dir.join("out.png");
    let mut window = window(&mut secret_shell(), true);
    window.select(Format::Png, Lang::EnUs, |_, _| Ok(png()));
    assert_eq!(window.start_saving(), Some(Format::Png));
    // Unticked while the dialog is open: the file is the one asked for.
    window.mask(false, false, Lang::EnUs);
    window.select(Format::Markdown, Lang::EnUs, |_, _| {
        panic!("no picture asked")
    });
    let id = window.id;
    let state = window.save(id, Some(&path), Lang::EnUs);
    assert_eq!(
        state,
        Some(ExportState {
            format: Format::Png,
            mask_secrets: true,
            mask_identity: false,
        })
    );
    assert_eq!(std::fs::read(&path).unwrap(), png());
    assert!(!window.state().mask_secrets);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_identity_is_hidden_once_asked_in_every_format() {
    let mut session = Shell::new(1000);
    session.command("ls /home/alice", &["alice@laptop:/home/alice/notes"], 0);
    let mut window = window(&mut session, true);
    window.identity = Identity {
        users: ["alice".to_owned()].into(),
        hosts: ["laptop".to_owned()].into(),
        homes: ["/home/alice".to_owned()].into(),
    };
    let clear = window.frame.clone();
    assert!(
        copies(&mut window)
            .iter()
            .all(|copy| copy.contains("alice"))
    );

    window.mask(true, true, Lang::EnUs);

    for copy in copies(&mut window) {
        assert!(
            !copy.contains("alice") && !copy.contains("laptop"),
            "{copy}"
        );
        assert!(copy.contains("[user]@[host]:~/notes"), "{copy}");
        assert!(copy.contains("ls ~"), "{copy}");
    }
    assert_ne!(window.frame, clear);
    assert!(window.state().mask_identity);
    window.mask(true, false, Lang::EnUs);
    assert_eq!(window.frame, clear);
    assert!(!window.state().mask_identity);
}

#[test]
fn the_identity_of_remote_blocks_joins_the_local_one() {
    let mut session = Shell::new(1000);
    session.feed(&format!("$ ssh prod\r\n{}", start("ssh prod")));
    let announce = format!("ssh-mode;1;{};{TOKEN_A}", base64(b"deploy@web-1.lan"));
    session.feed(&signal(&announce));
    session.feed(&format!("{}{}$ ", enter(1, "deploy@web-1.lan"), prompt()));
    session.command("pwd", &["/home/me"], 0);
    let document = document(&session);

    let identity = identity_of(&session.timeline, &document);
    let local = local_identity();

    assert!(identity.users.contains("deploy"));
    assert!(identity.hosts.contains("web-1.lan"));
    assert!(identity.homes.contains("/home/me"));
    assert!(identity.users.is_superset(&local.users) && !local.users.is_empty());
    assert!(identity.hosts.is_superset(&local.hosts) && !local.hosts.is_empty());
    assert!(identity.homes.is_superset(&local.homes));
}

#[test]
fn a_remote_host_without_a_user_is_a_machine_name() {
    let mut identity = Identity::default();
    add_remote(&mut identity, "web-1");
    assert!(identity.users.is_empty());
    assert!(identity.hosts.contains("web-1"));
    // A user name may hold an `@` itself.
    add_remote(&mut identity, "me@corp.example@db");
    assert!(identity.users.contains("me@corp.example"));
    assert!(identity.hosts.contains("db"));
}

#[test]
fn a_picture_is_worth_capturing_when_it_fits_once_masked() {
    let mut session = Shell::new(1000);
    session.command(
        "cat key",
        &[
            "-----BEGIN PRIVATE KEY-----",
            "MIIEvQIBADANBgkqhkiG9w0BAQ",
            "EFAASCBKcwggSjAgEAAoIBAQ",
            "MIIEvQIBADANBgkqhkiG9w0BAQ",
            "EFAASCBKcwggSjAgEAAoIBAQ",
            "MIIEvQIBADANBgkqhkiG9w0BAQ",
            "EFAASCBKcwggSjAgEAAoIBAQ",
            "-----END PRIVATE KEY-----",
        ],
        0,
    );
    let long = document(&session);
    let masked = redact(
        &long,
        &Identity::default(),
        &Redaction {
            secrets: true,
            ..Redaction::default()
        },
    )
    .document
    .line_count();
    assert!(masked * 4 < long.line_count());
    assert!(may_fit_a_picture(&long, 10.0, masked as u32 * 10));
    assert!(!may_fit_a_picture(&long, 10.0, masked as u32 * 10 - 1));
}

#[test]
fn a_picture_a_few_times_too_long_waits_for_what_is_hidden_by_hand() {
    let mut session = Shell::new(1000);
    session.command("seq 7", &["1", "2", "3", "4", "5", "6", "7"], 0);
    let long = document(&session);

    assert!(may_fit_a_picture(&long, 10.0, 20));
    assert!(!may_fit_a_picture(&long, 10.0, 19));
}

#[test]
fn a_restored_value_shows_everywhere_until_hidden_again() {
    let mut window = window(&mut secret_shell(), true);
    let masked = window.frame.clone();

    window.restore(TOKEN.to_owned(), Lang::EnUs);

    assert!(copies(&mut window).iter().all(|copy| copy.contains(TOKEN)));
    assert_ne!(window.frame, masked);
    window.hide_again(TOKEN, Lang::EnUs);
    assert!(copies(&mut window).iter().all(|copy| !copy.contains(TOKEN)));
    assert_eq!(window.frame, masked);
}

#[test]
fn a_selection_of_the_preview_is_hidden_everywhere() {
    let mut session = Shell::new(1000);
    session.command("cat acme", &["client: acme", "ACME acme"], 0);
    let mut window = window(&mut session, true);
    window.mask(false, false, Lang::EnUs);
    window.select(Format::Markdown, Lang::EnUs, |_, _| {
        panic!("no picture asked")
    });
    let at = |line, column| Position { line, column };
    let clear = window.frame.clone();

    window.mask_selected(at(2, 8), at(2, 12), Lang::EnUs);

    for copy in copies(&mut window) {
        assert!(!copy.contains("acme"), "{copy}");
        assert!(copy.contains("ACME [secret 1]"), "{copy}");
    }
    assert_ne!(window.frame, clear);
    // Hiding a restored value again by selecting it.
    window.restore("acme".to_owned(), Lang::EnUs);
    assert!(copies(&mut window).iter().all(|copy| copy.contains("acme")));
    window.select(Format::Html, Lang::EnUs, |_, _| panic!("no picture asked"));
    window.mask_selected(at(1, 8), at(1, 12), Lang::EnUs);
    assert!(
        copies(&mut window)
            .iter()
            .all(|copy| !copy.contains("acme"))
    );
}
