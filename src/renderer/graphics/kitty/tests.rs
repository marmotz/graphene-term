use alacritty_terminal::event::VoidListener;
use alacritty_terminal::term::Config;
use alacritty_terminal::term::test::TermSize;
use base64::Engine as _;

use super::*;
use crate::renderer::graphics::placeholder::{ImageCell, row_cells};

/// A 10x5 terminal with 10x20 pixel cells.
struct Setup {
    term: Term<VoidListener>,
    store: ImageStore,
    kitty: Kitty,
}

impl Setup {
    fn new() -> Self {
        let mut kitty = Kitty::new();
        kitty.set_cell_size(10, 20);
        Self {
            term: Term::new(Config::default(), &TermSize::new(10, 5), VoidListener),
            store: ImageStore::new(),
            kitty,
        }
    }

    /// Runs `control;data`, returns the reply as text.
    fn run(&mut self, control: &str, data: &[u8]) -> Option<String> {
        let payload = format!("{control};{}", BASE64.encode(data));
        self.run_raw(&payload)
    }

    fn run_raw(&mut self, payload: &str) -> Option<String> {
        self.kitty
            .handle(&mut self.term, &mut self.store, payload.as_bytes())
            .map(|reply| String::from_utf8(reply).unwrap())
    }

    /// Image cells of the screen, by line.
    fn cells(&self) -> Vec<Vec<ImageCell>> {
        (0..5)
            .map(|line| {
                row_cells(&self.term.grid()[Line(line)])
                    .into_iter()
                    .flatten()
                    .collect()
            })
            .collect()
    }

    fn cell_count(&self) -> usize {
        self.cells().iter().map(Vec::len).sum()
    }

    fn cursor(&self) -> (i32, usize) {
        let point = self.term.grid().cursor.point;
        (point.line.0, point.column.0)
    }

    fn goto(&mut self, line: i32, column: usize) {
        self.term.grid_mut().cursor.point = Point::new(Line(line), Column(column));
    }
}

fn ok(keys: &str) -> Option<String> {
    Some(format!("\x1b_G{keys};OK\x1b\\"))
}

/// `width` x `height` RGBA pixels of value `fill`.
fn rgba(width: u32, height: u32, fill: u8) -> Vec<u8> {
    vec![fill; (width * height * 4) as usize]
}

#[test]
fn a_temporary_file_image_is_run_and_kept_in_line_when_asked() {
    let mut setup = Setup::new();
    setup.kitty.set_inline_media(true);
    let pixels = rgba(2, 1, 7);
    let (path, name) = crate::renderer::graphics::testing::temp_image_file("inline", &pixels);
    let reply = setup.run_raw(&format!("a=T,f=32,s=2,v=1,i=5,t=t,S=8,O=0;{name}"));
    assert_eq!(reply, ok("i=5"));
    assert!(!path.exists(), "deleted as the protocol requires");
    assert_eq!(setup.store.get(5).unwrap().frames[0].rgba, pixels);
    assert_eq!(setup.cell_count(), 1);

    let inline = String::from_utf8(setup.kitty.take_inline().unwrap()).unwrap();
    assert_eq!(
        inline,
        format!("a=T,f=32,s=2,v=1,i=5,t=d;{}", BASE64.encode(&pixels))
    );
    assert_eq!(setup.kitty.take_inline(), None);
    // Run in a fresh terminal, the in-line form gives the same image.
    let mut replayed = Setup::new();
    assert_eq!(replayed.run_raw(&inline), ok("i=5"));
    assert_eq!(replayed.store.get(5).unwrap().frames[0].rgba, pixels);
    assert_eq!(replayed.cells(), setup.cells());
}

#[test]
fn a_source_kept_for_another_reader_is_not_read() {
    let mut setup = Setup::new();
    setup.kitty.set_keep_sources(true);
    let pixels = rgba(1, 1, 3);
    let (path, name) = crate::renderer::graphics::testing::temp_image_file("kept-source", &pixels);
    setup.run_raw(&format!("a=T,f=32,s=1,v=1,i=5,t=t;{name}"));
    assert!(path.exists());
    assert!(setup.store.get(5).is_none());
    // One sent in line has no source to lose.
    assert_eq!(setup.run("a=t,f=32,s=1,v=1,i=1", &pixels), ok("i=1"));
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn only_images_read_from_a_source_that_disappears_are_kept_in_line() {
    let mut setup = Setup::new();
    setup.kitty.set_inline_media(true);
    let pixels = rgba(1, 1, 3);
    // In line already, or a file that stays: nothing to rewrite.
    setup.run("a=t,f=32,s=1,v=1,i=1", &pixels);
    assert_eq!(setup.kitty.take_inline(), None);
    let (path, name) = crate::renderer::graphics::testing::temp_image_file("kept", &pixels);
    let file = format!("a=t,f=32,s=1,v=1,i=2,t=f;{name}");
    assert_eq!(setup.run_raw(&file), ok("i=2"));
    assert_eq!(setup.kitty.take_inline(), None);
    // A query stores nothing.
    let query = format!("a=q,f=32,s=1,v=1,i=3,t=t;{name}");
    assert_eq!(setup.run_raw(&query), ok("i=3"));
    assert_eq!(setup.kitty.take_inline(), None);
    assert!(!path.exists());
    // A source already gone is an error, with nothing to keep.
    let gone = format!("a=t,f=32,s=1,v=1,i=4,t=t;{name}");
    assert!(setup.run_raw(&gone).unwrap().contains("EBADF"));
    assert_eq!(setup.kitty.take_inline(), None);

    // Without the multiplexing server, nothing is rewritten.
    let mut local = Setup::new();
    let (_, name) = crate::renderer::graphics::testing::temp_image_file("local", &pixels);
    assert_eq!(
        local.run_raw(&format!("a=t,f=32,s=1,v=1,i=5,t=t;{name}")),
        ok("i=5")
    );
    assert_eq!(local.kitty.take_inline(), None);
}

/// Every failure of a source, with and without the rewriting in line: the replies
/// are the same to the byte.
#[test]
fn a_source_that_cannot_be_used_always_gets_the_same_reply() {
    use std::os::unix::fs::PermissionsExt as _;

    let expected = Some("\x1b_Gi=1;EBADF:Failed to read image file\x1b\\".to_owned());
    for inline in [false, true] {
        let mut setup = Setup::new();
        setup.kitty.set_inline_media(inline);
        let file = |name: &str, bytes: &[u8]| {
            crate::renderer::graphics::testing::temp_image_file(&format!("{name}-{inline}"), bytes)
        };
        let (text, _) = file("text", b"not an image");
        let (locked, _) = file("locked", b"not an image");
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        let dir = std::env::temp_dir();
        let cases = [
            ("t=f,f=100", "/nonexistent/graphene"),
            ("t=f,f=100", locked.to_str().unwrap()),
            ("t=f,f=100", dir.to_str().unwrap()),
            ("t=f,f=100", "/proc/self/status"),
            ("t=f,f=100", "/nul\0byte"),
            ("t=f,f=100", text.to_str().unwrap()),
            ("t=f,f=24,s=10,v=10", text.to_str().unwrap()),
            ("t=f,f=24,s=100000,v=100000", text.to_str().unwrap()),
            ("t=f,f=24,s=1,v=1,o=z", text.to_str().unwrap()),
            ("t=f,f=24", text.to_str().unwrap()),
            ("t=f,f=42", text.to_str().unwrap()),
            ("t=t,f=100", "/nonexistent/graphene"),
            ("t=t,f=100", "/etc/passwd"),
            ("t=s,f=100", "/graphene-nonexistent"),
        ];
        for action in ["q", "t", "T"] {
            for (control, name) in cases {
                let reply = setup.run(&format!("a={action},i=1,{control}"), name.as_bytes());
                assert_eq!(reply, expected, "a={action},{control} {name:?}");
            }
            let (path, name) = file("bad", b"not an image");
            let reply = setup.run_raw(&format!("a={action},i=1,t=t,f=100;{name}"));
            assert_eq!(reply, expected);
            assert!(!path.exists());
        }
        assert_eq!(setup.kitty.take_inline(), None);
        assert!(setup.store.is_empty());
        std::fs::remove_file(text).unwrap();
        std::fs::remove_file(locked).unwrap();
    }
}

#[test]
fn a_command_refused_for_itself_does_not_touch_its_source() {
    for inline in [false, true] {
        let mut setup = Setup::new();
        setup.kitty.set_inline_media(inline);
        let (path, name) = crate::renderer::graphics::testing::temp_image_file(
            &format!("refused-{inline}"),
            &[0; 4],
        );
        for control in ["a=f,i=9", "a=t,i=1,I=2", "a=T,i=1,I=2"] {
            let command = format!("{control},t=t,f=32,s=1,v=1");
            let present = setup.run_raw(&format!("{command};{name}"));
            let absent = setup.run(&command, b"/nonexistent/graphene");
            assert!(present.is_some());
            assert_eq!(present, absent, "{command}");
            assert!(path.exists(), "{command}");
        }
        std::fs::remove_file(path).unwrap();
    }
}

#[test]
fn a_reply_holds_nothing_but_printable_ascii() {
    let mut setup = Setup::new();
    let mut replies = Vec::new();
    for medium in ["f", "t", "s"] {
        let name = "/x\necho injected\r\x03\x1b\\\u{9b}\u{e9}";
        replies.push(setup.run(&format!("a=q,i=1,t={medium}"), name.as_bytes()));
    }
    for byte in ['\n', '\r', '\x03', '\x7f'] {
        replies.push(setup.run_raw(&format!("a={byte},i=1")));
        replies.push(setup.run_raw(&format!("a=q,i=1,t={byte}")));
        replies.push(setup.run_raw(&format!("a=q,i=1,o={byte},f=24,s=1,v=1;AAAA")));
    }
    for reply in replies {
        let reply = reply.unwrap();
        let body = reply
            .strip_prefix("\x1b_G")
            .and_then(|reply| reply.strip_suffix("\x1b\\"))
            .unwrap();
        assert!(body.chars().all(|c| matches!(c, ' '..='~')), "{reply:?}");
        assert!(!body.contains("injected"), "{reply:?}");
    }
}

#[test]
fn transmit_stores_the_image_and_replies_ok() {
    let mut setup = Setup::new();
    let reply = setup.run("a=t,f=32,s=2,v=1,i=5", &rgba(2, 1, 1));
    assert_eq!(reply, ok("i=5"));
    let image = setup.store.get(5).unwrap();
    assert_eq!((image.frame().width, image.frame().height), (2, 1));
    assert_eq!(setup.cell_count(), 0);
}

#[test]
fn a_command_without_id_gets_no_reply_even_on_error() {
    let mut setup = Setup::new();
    assert_eq!(setup.run("a=t,f=32,s=1,v=1", &rgba(1, 1, 0)), None);
    assert_eq!(setup.store.len(), 1);
    assert_eq!(setup.run("a=t,f=32,s=1,v=9", &rgba(1, 1, 0)), None);
    assert_eq!(setup.store.len(), 1);
}

#[test]
fn image_numbers_get_terminal_ids_from_the_top_of_the_range() {
    let mut setup = Setup::new();
    let reply = setup.run("a=t,f=32,s=1,v=1,I=7", &rgba(1, 1, 0));
    assert_eq!(reply, ok(&format!("i={},I=7", u32::MAX)));
    let reply = setup.run("a=t,f=32,s=1,v=1,I=7", &rgba(1, 1, 0));
    assert_eq!(reply, ok(&format!("i={},I=7", u32::MAX - 1)));

    // A put by number shows the newest image of that number.
    let reply = setup.run_raw("a=p,I=7,p=2");
    assert_eq!(reply, ok(&format!("i={},I=7,p=2", u32::MAX - 1)));
    assert!(setup.store.placement(u32::MAX - 1, 2).is_some());

    let reply = setup.run("a=t,f=32,s=1,v=1,i=1,I=2", &rgba(1, 1, 0));
    assert_eq!(
        reply,
        Some("\x1b_Gi=1,I=2;EINVAL:i and I cannot be used together\x1b\\".to_owned())
    );
}

#[test]
fn quiet_modes_mute_ok_then_errors() {
    let mut setup = Setup::new();
    assert_eq!(setup.run("f=32,s=1,v=1,i=1,q=1", &rgba(1, 1, 0)), None);
    let reply = setup.run("f=32,s=1,v=2,i=1,q=1", &rgba(1, 1, 0)).unwrap();
    assert!(reply.starts_with("\x1b_Gi=1;ENODATA:"), "{reply:?}");
    assert_eq!(setup.run("f=32,s=1,v=2,i=1,q=2", &rgba(1, 1, 0)), None);
}

#[test]
fn error_replies_name_the_failure() {
    let mut setup = Setup::new();
    assert_eq!(
        setup.run_raw("a=p,i=3"),
        Some("\x1b_Gi=3;ENOENT:no image with id 3\x1b\\".to_owned())
    );
    assert_eq!(
        setup.run_raw("a=p,I=3"),
        Some("\x1b_GI=3;ENOENT:no image with number 3\x1b\\".to_owned())
    );
    assert_eq!(
        setup.run_raw("a=w,i=3"),
        Some("\x1b_Gi=3;EINVAL:unknown action: w\x1b\\".to_owned())
    );
    setup.run("i=3,f=32,s=1,v=1", &rgba(1, 1, 0));
    let reply = setup.run_raw("a=p,i=3,x=5").unwrap();
    assert!(reply.contains("EINVAL:the source rectangle"), "{reply:?}");
    let reply = setup.run_raw("a=p,i=3,p=16777216").unwrap();
    assert!(reply.contains("EINVAL:placement id"), "{reply:?}");
}

#[test]
fn query_checks_the_data_without_storing_it() {
    let mut setup = Setup::new();
    assert_eq!(setup.run("a=q,i=31,f=24,s=1,v=1", &[0, 0, 0]), ok("i=31"));
    assert!(setup.store.is_empty());
    let reply = setup.run("a=q,i=31,f=24,s=1,v=1", &[0]).unwrap();
    assert!(reply.contains("ENODATA"), "{reply:?}");
}

#[test]
fn chunked_transfer_is_reassembled_and_replied_once() {
    let mut setup = Setup::new();
    let data = BASE64.encode(rgba(3, 1, 7));
    let (first, rest) = data.split_at(4);
    let (second, third) = rest.split_at(8);
    assert_eq!(
        setup.run_raw(&format!("a=T,f=32,s=3,v=1,i=9,m=1;{first}")),
        None
    );
    assert_eq!(setup.run_raw(&format!("m=1;{second}")), None);
    assert!(setup.store.is_empty());
    assert_eq!(setup.run_raw(&format!("m=0;{third}")), ok("i=9"));
    assert_eq!(setup.store.get(9).unwrap().frame().rgba, rgba(3, 1, 7));
    assert_eq!(setup.cell_count(), 1);

    // The `q` of a later chunk applies to the reply.
    setup.run_raw(&format!("f=32,s=3,v=1,i=9,m=1;{first}"));
    assert_eq!(setup.run_raw(&format!("q=1;{second}{third}")), None);
}

#[test]
fn transmit_and_put_writes_cells_and_moves_the_cursor_after_the_image() {
    let mut setup = Setup::new();
    setup.goto(1, 2);
    // 25x30 pixels on 10x20 cells: 3 columns, 2 rows.
    let reply = setup.run("a=T,f=32,s=25,v=30,i=4", &rgba(25, 30, 0));
    assert_eq!(reply, ok("i=4"));
    let cells = setup.cells();
    assert_eq!(cells[1].len(), 3);
    assert_eq!(cells[2].len(), 3);
    let first = cells[1][0];
    assert_eq!((first.image, first.row, first.col), (4, 0, 0));
    assert_ne!(first.placement, 0);
    assert_eq!(setup.cursor(), (2, 5));
    let placement = setup.store.placement(4, first.placement).unwrap();
    assert_eq!((placement.cols, placement.rows), (3, 2));
    assert_eq!(placement.kind, PlacementKind::Internal);
}

#[test]
fn put_keeps_the_cursor_with_c1_and_sizes_from_c_or_r() {
    let mut setup = Setup::new();
    setup.run("f=32,s=40,v=20,i=4", &rgba(40, 20, 0));

    // `c=2`: 20 pixels wide, so 10 pixels high: 1 row.
    assert_eq!(setup.run_raw("a=p,i=4,p=1,c=2,C=1"), ok("i=4,p=1"));
    assert_eq!(setup.cursor(), (0, 0));
    let placement = setup.store.placement(4, 1).unwrap();
    assert_eq!((placement.cols, placement.rows), (2, 1));

    // `r=3`: 60 pixels high, so 120 pixels wide: 12 columns, clipped at the edge.
    setup.goto(1, 0);
    setup.run_raw("a=p,i=4,p=2,r=3");
    let placement = setup.store.placement(4, 2).unwrap();
    assert_eq!((placement.cols, placement.rows), (12, 3));
    assert_eq!(setup.cells()[1].len(), 10);

    // Source rectangle: 10x20 pixels from (30, 0): 1 cell.
    setup.goto(4, 0);
    setup.run_raw("a=p,i=4,p=3,x=30,w=15,C=1");
    let placement = setup.store.placement(4, 3).unwrap();
    assert_eq!((placement.cols, placement.rows), (1, 1));
    assert_eq!(
        placement.source,
        Some(SourceRect {
            x: 30,
            y: 0,
            width: 10,
            height: 20
        })
    );
}

#[test]
fn a_virtual_placement_writes_no_cell() {
    let mut setup = Setup::new();
    setup.run("f=32,s=10,v=20,i=4", &rgba(10, 20, 0));
    assert_eq!(setup.run_raw("a=p,i=4,U=1,c=3,r=2"), ok("i=4"));
    assert_eq!(setup.cell_count(), 0);
    assert_eq!(setup.cursor(), (0, 0));
    let placement = setup.store.placement(4, 0).unwrap();
    assert_eq!(placement.kind, PlacementKind::Virtual);
    assert_eq!((placement.cols, placement.rows), (3, 2));
}

#[test]
fn replacing_a_placement_or_an_image_erases_the_old_cells() {
    let mut setup = Setup::new();
    setup.run("f=32,s=10,v=20,i=4", &rgba(10, 20, 0));
    setup.run_raw("a=p,i=4,p=1,c=3");
    setup.goto(3, 0);
    setup.run_raw("a=p,i=4,p=1,c=2");
    let cells = setup.cells();
    assert!(cells[0].is_empty());
    assert_eq!(cells[3].len(), 2);

    // Unnamed puts get their own placement ids: both stay.
    setup.goto(0, 0);
    setup.run_raw("a=p,i=4");
    setup.run_raw("a=p,i=4");
    // 2 rows of 2 cells, then 2 single cells.
    assert_eq!(setup.cell_count(), 6);
    assert_eq!(setup.store.placements_of(4).count(), 3);

    setup.run("f=32,s=10,v=20,i=4", &rgba(10, 20, 1));
    assert_eq!(setup.cell_count(), 0);
    assert_eq!(setup.store.placements_of(4).count(), 0);
}

/// Image 1 placed at (0, 0) 2x1 with z=1, image 2 at (1, 3) 1x2, image 3 virtual.
fn deletion_setup() -> Setup {
    let mut setup = Setup::new();
    for id in 1..=3 {
        setup.run(&format!("f=32,s=1,v=1,i={id}"), &rgba(1, 1, 0));
    }
    setup.run_raw("a=p,i=1,p=1,c=2,r=1,z=1");
    setup.goto(1, 3);
    setup.run_raw("a=p,i=2,p=1,c=1,r=2");
    setup.run_raw("a=p,i=3,U=1,p=1,z=1");
    setup
}

fn placed(setup: &Setup) -> Vec<u32> {
    let mut ids: Vec<u32> = setup.store.placements().map(|((id, _), _)| id).collect();
    ids.dedup();
    ids
}

#[test]
fn delete_by_id_removes_placements_and_uppercase_frees_the_image() {
    let mut setup = deletion_setup();
    assert_eq!(setup.run_raw("a=d,d=i,i=1"), None);
    assert_eq!(placed(&setup), [2, 3]);
    assert!(setup.store.get(1).is_some());
    assert_eq!(setup.cell_count(), 2);

    setup.run_raw("a=d,d=I,i=2,p=7");
    assert_eq!(placed(&setup), [2, 3]);
    setup.run_raw("a=d,d=I,i=2,p=1");
    assert_eq!(placed(&setup), [3]);
    assert!(setup.store.get(2).is_none());
    assert_eq!(setup.cell_count(), 0);

    // Uppercase frees the image even without placement.
    setup.run_raw("a=d,d=I,i=1");
    assert!(setup.store.get(1).is_none());
}

#[test]
fn delete_by_number_uses_the_newest_image_of_the_number() {
    let mut setup = Setup::new();
    setup.run("a=T,f=32,s=1,v=1,I=5", &rgba(1, 1, 0));
    setup.run_raw("a=d,d=N,I=5");
    assert!(setup.store.is_empty());
    assert_eq!(setup.cell_count(), 0);
    assert_eq!(
        setup.run_raw("a=p,I=5"),
        Some("\x1b_GI=5;ENOENT:no image with number 5\x1b\\".to_owned())
    );
}

#[test]
fn delete_all_on_screen_spares_virtual_placements() {
    let mut setup = deletion_setup();
    setup.run_raw("a=d");
    assert_eq!(placed(&setup), [3]);
    assert_eq!(setup.store.len(), 3);
    assert_eq!(setup.cell_count(), 0);

    let mut setup = deletion_setup();
    setup.run_raw("a=d,d=A");
    assert_eq!(placed(&setup), [3]);
    assert_eq!(setup.store.len(), 1);
    assert!(setup.store.get(3).is_some());
}

#[test]
fn delete_by_position_hits_the_placements_covering_it() {
    let cases = [
        ("d=p,x=2,y=1", vec![2, 3]),
        ("d=p,x=3,y=1", vec![1, 2, 3]),
        ("d=q,x=1,y=1,z=0", vec![1, 2, 3]),
        ("d=q,x=1,y=1,z=1", vec![2, 3]),
        ("d=x,x=4", vec![1, 3]),
        ("d=y,y=3", vec![1, 3]),
        ("d=z,z=1", vec![2]),
        ("d=r,x=2,y=3", vec![1]),
    ];
    for (keys, left) in cases {
        let mut setup = deletion_setup();
        setup.run_raw(&format!("a=d,{keys}"));
        assert_eq!(placed(&setup), left, "{keys}");
        assert_eq!(setup.store.len(), 3, "{keys}");
    }

    let mut setup = deletion_setup();
    setup.run_raw("a=d,d=R,x=2,y=3");
    assert_eq!(setup.store.len(), 1);

    // At the cursor: it is right after image 2.
    let mut setup = deletion_setup();
    setup.goto(2, 3);
    setup.run_raw("a=d,d=C");
    assert_eq!(placed(&setup), [1, 3]);
    assert!(setup.store.get(2).is_none());
}

#[test]
fn reset_forgets_numbers_and_pending_transfers() {
    let mut setup = Setup::new();
    setup.run("f=32,s=1,v=1,I=5", &rgba(1, 1, 0));
    setup.run_raw("f=32,s=1,v=1,i=6,m=1;AAAA");
    setup.kitty.reset();
    setup.store.clear();
    // Not taken for the end of the transfer: a command of its own.
    assert_eq!(setup.run("f=32,s=1,v=1,i=7", &rgba(1, 1, 0)), ok("i=7"));
    assert!(setup.run_raw("a=p,I=5").unwrap().contains("ENOENT"));
}

/// Image 1: a 2x1 RGBA root frame of red pixels, placed.
fn animation_setup() -> Setup {
    let mut setup = Setup::new();
    setup.run(
        "a=T,f=32,s=2,v=1,i=1,q=1",
        &[255, 0, 0, 255, 255, 0, 0, 255],
    );
    setup
}

fn frame(setup: &Setup, number: usize) -> Vec<u8> {
    setup.store.get(1).unwrap().frames[number - 1].rgba.clone()
}

#[test]
fn a_frame_covers_the_whole_image_by_default_with_its_gap() {
    let mut setup = animation_setup();
    let green = [0, 255, 0, 255, 0, 255, 0, 255];
    assert_eq!(setup.run("a=f,f=32,i=1", &green), ok("i=1"));
    assert_eq!(setup.run("a=f,f=32,i=1,z=70,q=1", &green), None);
    assert_eq!(setup.run("a=f,f=32,i=1,z=-1,q=1", &green), None);
    let image = setup.store.get(1).unwrap();
    assert_eq!(image.frames.len(), 4);
    assert_eq!(image.gaps, [0, DEFAULT_GAP, 70, 0]);
    assert_eq!(frame(&setup, 2), green);
    // The shown frame does not change.
    assert_eq!(image.current, 0);
}

#[test]
fn a_frame_drawn_past_the_right_or_bottom_edge_changes_nothing() {
    let mut setup = animation_setup();
    let blue = [0, 0, 255, 255];
    for control in [
        "a=f,f=32,s=1,v=1,i=1,x=30",
        "a=f,f=32,s=1,v=1,i=1,x=4294967295",
        "a=f,f=32,s=1,v=1,i=1,y=30",
        "a=f,f=32,s=1,v=1,i=1,x=4294967295,y=4294967295",
    ] {
        assert_eq!(setup.run(control, &blue), ok("i=1"), "{control}");
    }
    let image = setup.store.get(1).unwrap();
    assert_eq!(image.frames.len(), 5);
    assert!(image.frames[1..].iter().all(|frame| frame.rgba == [0; 8]));
}

#[test]
fn a_partial_frame_is_drawn_over_its_base_or_background() {
    let mut setup = animation_setup();
    let blue = [0, 0, 255, 255];
    // Over a transparent background by default.
    setup.run("a=f,f=32,s=1,v=1,x=1,i=1", &blue);
    assert_eq!(frame(&setup, 2), [0, 0, 0, 0, 0, 0, 255, 255]);
    // Over a background color.
    setup.run("a=f,f=32,s=1,v=1,i=1,Y=4294967295", &blue);
    assert_eq!(frame(&setup, 3), [0, 0, 255, 255, 255, 255, 255, 255]);
    // Over frame 1, half transparent: blended.
    setup.run("a=f,f=32,s=1,v=1,x=1,c=1,i=1", &[0, 0, 255, 128]);
    assert_eq!(frame(&setup, 4), [255, 0, 0, 255, 127, 0, 128, 255]);
    // Overwriting.
    setup.run("a=f,f=32,s=1,v=1,c=1,X=1,i=1", &[0, 0, 255, 128]);
    assert_eq!(frame(&setup, 5), [0, 0, 255, 128, 255, 0, 0, 255]);
    // Clipped to the image.
    setup.run(
        "a=f,f=32,s=2,v=1,x=1,c=1,i=1",
        &[1, 1, 1, 255, 2, 2, 2, 255],
    );
    assert_eq!(frame(&setup, 6), [255, 0, 0, 255, 1, 1, 1, 255]);
}

#[test]
fn a_frame_can_be_edited_in_place() {
    let mut setup = animation_setup();
    setup.run("a=f,f=32,i=1,z=50", &[0; 8]);
    setup.run("a=f,f=32,s=1,v=1,r=2,i=1", &[9, 9, 9, 255]);
    let image = setup.store.get(1).unwrap();
    assert_eq!(image.frames.len(), 2);
    assert_eq!(image.gaps[1], 50);
    assert_eq!(frame(&setup, 2), [9, 9, 9, 255, 0, 0, 0, 0]);
    // The root frame too.
    setup.run("a=f,f=32,s=1,v=1,r=1,z=30,i=1", &[1, 2, 3, 255]);
    assert_eq!(frame(&setup, 1)[..4], [1, 2, 3, 255]);
    assert_eq!(setup.store.get(1).unwrap().gaps[0], 30);
}

#[test]
fn frame_errors_are_replied() {
    let mut setup = animation_setup();
    let reply = setup.run("a=f,f=32,i=2", &[0; 8]).unwrap();
    assert!(reply.contains("ENOENT"), "{reply}");
    let reply = setup.run("a=f,f=32,c=3,i=1", &[0; 8]).unwrap();
    assert!(reply.contains("ENOENT"), "{reply}");
    let reply = setup.run("a=f,f=32,r=2,i=1", &[0; 8]).unwrap();
    assert!(reply.contains("ENOENT"), "{reply}");
    assert_eq!(setup.store.get(1).unwrap().frames.len(), 1);
    // By image number.
    setup.run("a=t,f=32,s=1,v=1,I=4,q=2", &[0; 4]);
    let reply = setup.run("a=f,f=32,I=4", &[0; 4]).unwrap();
    assert!(
        reply.ends_with(";OK\x1b\\") && reply.contains("I=4"),
        "{reply}"
    );
}

#[test]
fn a_chunked_frame_is_reassembled() {
    let mut setup = animation_setup();
    let data = BASE64.encode([5u8; 8]);
    let (first, rest) = data.split_at(4);
    assert_eq!(setup.run_raw(&format!("a=f,f=32,i=1,m=1;{first}")), None);
    assert_eq!(setup.run_raw(&format!("a=f,m=0;{rest}")), ok("i=1"));
    assert_eq!(frame(&setup, 2), [5; 8]);
}

#[test]
fn control_sets_state_loops_gaps_and_the_shown_frame() {
    let mut setup = animation_setup();
    setup.run("a=f,f=32,i=1", &[0; 8]);
    assert_eq!(setup.run_raw("a=a,i=1,r=1,z=120"), None);
    assert_eq!(setup.run_raw("a=a,i=1,s=3,v=4"), None);
    let image = setup.store.get(1).unwrap();
    assert_eq!(image.gaps, [120, DEFAULT_GAP]);
    assert_eq!(image.animation.state, AnimationState::Running);
    assert_eq!(image.animation.max_loops, 3);

    setup.run_raw("a=a,i=1,c=2,s=1");
    let image = setup.store.get(1).unwrap();
    assert_eq!(image.current, 1);
    assert_eq!(image.animation.state, AnimationState::Stopped);
    setup.run_raw("a=a,i=1,s=2,v=1,r=2,z=-1");
    let image = setup.store.get(1).unwrap();
    assert_eq!(image.animation.state, AnimationState::Loading);
    assert_eq!(image.animation.max_loops, 0);
    assert_eq!(image.gaps[1], 0);

    // Only errors are replied.
    let reply = setup.run_raw("a=a,i=1,c=3").unwrap();
    assert!(reply.contains("ENOENT"), "{reply}");
    let reply = setup.run_raw("a=a,i=9,s=3").unwrap();
    assert!(reply.contains("ENOENT"), "{reply}");
}

#[test]
fn compose_copies_a_rectangle_between_frames() {
    let mut setup = animation_setup();
    setup.run("a=f,f=32,i=1", &[0, 0, 255, 255, 0, 255, 0, 255]);
    // Pixel 2 of frame 2 onto pixel 1 of frame 1, overwriting.
    assert_eq!(setup.run_raw("a=c,i=1,r=2,c=1,X=1,w=1,h=1,C=1"), ok("i=1"));
    assert_eq!(frame(&setup, 1), [0, 255, 0, 255, 255, 0, 0, 255]);
    // The whole frame by default.
    setup.run_raw("a=c,i=1,r=1,c=2,q=1");
    assert_eq!(frame(&setup, 2), frame(&setup, 1));
    // Within one frame, rectangles must not overlap.
    assert_eq!(setup.run_raw("a=c,i=1,r=1,c=1,x=1,w=1,h=1,q=1"), None);
    assert_eq!(frame(&setup, 1)[4..], [0, 255, 0, 255]);
    let reply = setup.run_raw("a=c,i=1,r=1,c=1,w=1,h=1").unwrap();
    assert!(reply.contains("EINVAL"), "{reply}");
    let reply = setup.run_raw("a=c,i=1,r=1,c=2,x=1").unwrap();
    assert!(reply.contains("EINVAL"), "{reply}");
    let reply = setup.run_raw("a=c,i=1,r=3,c=1").unwrap();
    assert!(reply.contains("ENOENT"), "{reply}");
    let reply = setup.run_raw("a=c,i=1,c=1").unwrap();
    assert!(reply.contains("ENOENT"), "{reply}");
}

#[test]
fn delete_frames_keeps_the_last_one() {
    let mut setup = animation_setup();
    setup.run("a=f,f=32,i=1,q=1", &[1; 8]);
    setup.run("a=f,f=32,i=1,q=1", &[2; 8]);
    setup.run_raw("a=d,d=f,i=1,r=9");
    assert_eq!(setup.store.get(1).unwrap().frames.len(), 2);
    assert_eq!(frame(&setup, 2), [1; 8]);
    // Frame 1 by default.
    setup.run_raw("a=d,d=f,i=1");
    assert_eq!(frame(&setup, 1), [1; 8]);
    setup.run_raw("a=d,d=F,i=1");
    assert_eq!(setup.store.get(1).unwrap().frames.len(), 1);
    // Still placed: not freed.
    setup.run_raw("a=d,d=F,i=1");
    assert!(setup.store.get(1).is_some());
    // Not placed any more: freed.
    setup.run_raw("a=d,d=i,i=1");
    setup.run("a=t,f=32,s=1,v=1,i=1,q=2", &[0; 4]);
    setup.run_raw("a=d,d=F,i=1");
    assert!(setup.store.get(1).is_none());
}

#[test]
fn blending_follows_straight_alpha() {
    let mut dst = [0, 0, 0, 0];
    blend(&mut dst, &[10, 20, 30, 0]);
    assert_eq!(dst, [0, 0, 0, 0]);
    blend(&mut dst, &[10, 20, 30, 200]);
    assert_eq!(dst, [10, 20, 30, 200]);
    let mut dst = [200, 100, 0, 255];
    blend(&mut dst, &[0, 0, 0, 255]);
    assert_eq!(dst, [0, 0, 0, 255]);
}
