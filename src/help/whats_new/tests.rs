use egui::{Event, PointerButton, RawInput};

use super::*;
use crate::help::theme::{DARK, LIGHT};

/// One point of the summary of a test journal, with the same text in the five languages.
fn entry(kind: &str, text: &str, guide: Option<&str>) -> String {
    let guide = guide.map_or(String::new(), |guide| format!("guide = \"{guide}\"\n"));
    format!(
        "[[versions.summary]]\ntype = \"{kind}\"\n{guide}en = \"{text}\"\nfr = \"{text}\"\n\
             es = \"{text}\"\nde = \"{text}\"\nit = \"{text}\"\n"
    )
}

/// An entry of a test journal: its kind, its text and its guide.
type Spec<'a> = (&'a str, &'a str, Option<&'a str>);

/// A journal from `(version, entries)`.
fn journal(versions: &[(&str, &[Spec])]) -> Vec<Version> {
    let mut source = String::new();
    for (number, entries) in versions {
        source.push_str(&format!(
            "[[versions]]\nversion = \"{number}\"\ndate = \"2026-12-01\"\n"
        ));
        for (kind, text, guide) in *entries {
            source.push_str(&entry(kind, text, *guide));
        }
    }
    changelog::parse(&source).expect("a test journal parses")
}

fn semver(text: &str) -> SemVer {
    SemVer::parse(text).unwrap()
}

const ALL_KINDS: [ChangeType; 8] = ChangeType::ALL;

#[test]
fn every_icon_is_drawn_inside_its_badge_in_the_color_given() {
    let rect = Rect::from_center_size(pos2(40.0, 30.0), Vec2::splat(22.0));
    let color = Color32::from_rgb(1, 2, 3);
    let mut seen = Vec::new();
    for kind in ALL_KINDS {
        let shapes = icon_shapes(kind, rect, color);
        assert!(!shapes.is_empty(), "{kind:?}");
        for shape in &shapes {
            let bounds = shape.visual_bounding_rect();
            assert!(
                rect.expand(0.5).contains_rect(bounds),
                "{kind:?}: {bounds:?} out of {rect:?}"
            );
            assert!(colors_of(shape).iter().all(|used| *used == color));
        }
        assert!(!seen.contains(&shapes), "{kind:?} looks like another icon");
        seen.push(shapes);
    }
}

/// The colors a shape is filled or stroked with.
fn colors_of(shape: &Shape) -> Vec<Color32> {
    match shape {
        Shape::Path(path) => {
            let stroke = match path.stroke.color {
                egui::epaint::ColorMode::Solid(color) => color,
                egui::epaint::ColorMode::UV(_) => Color32::TRANSPARENT,
            };
            [path.fill, stroke]
                .into_iter()
                .filter(|color| *color != Color32::TRANSPARENT)
                .collect()
        }
        Shape::Circle(circle) => [circle.fill, circle.stroke.color]
            .into_iter()
            .filter(|color| *color != Color32::TRANSPARENT)
            .collect(),
        Shape::LineSegment { stroke, .. } => vec![stroke.color],
        other => panic!("unexpected shape {other:?}"),
    }
}

#[test]
fn each_icon_is_made_of_the_shapes_its_name_says() {
    let rect = Rect::from_center_size(pos2(0.0, 0.0), Vec2::splat(22.0));
    let color = Color32::WHITE;
    let count = |kind| icon_shapes(kind, rect, color);
    let polygons = |shapes: &[Shape]| {
        shapes
                .iter()
                .filter(|shape| matches!(shape, Shape::Path(path) if path.closed && path.fill != Color32::TRANSPARENT))
                .count()
    };
    // A star: two crossed diamonds.
    let star = count(ChangeType::Feature);
    assert_eq!((star.len(), polygons(&star)), (2, 2));
    // A triangle, the stem of the exclamation mark and its dot.
    let alert = count(ChangeType::Breaking);
    assert!(matches!(&alert[0], Shape::Path(path) if path.closed && path.points.len() == 3));
    assert!(matches!(alert[1], Shape::LineSegment { .. }));
    assert!(matches!(alert[2], Shape::Circle(_)));
    // A circle barred by a stroke.
    let barred = count(ChangeType::Removed);
    assert!(matches!(&barred[0], Shape::Circle(circle) if circle.fill == Color32::TRANSPARENT));
    assert!(matches!(barred[1], Shape::LineSegment { .. }));
    // An hourglass: two triangles and two bars.
    let hourglass = count(ChangeType::Deprecated);
    assert_eq!((hourglass.len(), polygons(&hourglass)), (4, 2));
    // Two arcs, each with the head of its arrow.
    let arrows = count(ChangeType::Change);
    assert_eq!((arrows.len(), polygons(&arrows)), (4, 2));
    // A bolt: one zigzag of four points.
    let bolt = count(ChangeType::Performance);
    assert!(matches!(&bolt[0], Shape::Path(path) if !path.closed && path.points.len() == 4));
    // A shield: a closed shape of six points.
    let shield = count(ChangeType::Security);
    assert!(matches!(&shield[0], Shape::Path(path) if path.closed && path.points.len() == 6));
    // A check mark: a line of three points.
    let check = count(ChangeType::Fix);
    assert!(matches!(&check[0], Shape::Path(path) if !path.closed && path.points.len() == 3));
}

#[test]
fn the_icons_scale_with_their_badge() {
    let small = Rect::from_center_size(pos2(0.0, 0.0), Vec2::splat(18.0));
    let big = Rect::from_center_size(pos2(0.0, 0.0), Vec2::splat(22.0));
    for kind in ALL_KINDS {
        let width = |rect| {
            icon_shapes(kind, rect, Color32::WHITE)
                .iter()
                .map(|shape| shape.visual_bounding_rect())
                .fold(Rect::NOTHING, Rect::union)
                .width()
        };
        assert!(width(big) > width(small), "{kind:?}");
    }
}

#[test]
fn every_kind_has_its_own_color_in_both_shades() {
    for theme in [&LIGHT, &DARK] {
        let colors: Vec<Color32> = ALL_KINDS
            .iter()
            .map(|kind| kind_color(*kind, theme))
            .collect();
        for (index, color) in colors.iter().enumerate() {
            assert!(!colors[index + 1..].contains(color));
        }
    }
}

#[test]
fn the_current_version_is_the_newest_not_above_the_running_one() {
    let journal = journal(&[("0.7.0", &[]), ("0.6.1", &[]), ("0.6.0", &[])]);
    let name =
        |current: &str| current_version(&journal, &semver(current)).map(|v| v.version.as_str());
    assert_eq!(name("0.6.1"), Some("0.6.1"));
    // A dev build of 0.6.2 is the version 0.6.2, whose journal has no entry yet.
    assert_eq!(name("0.6.2-dev.20261201"), Some("0.6.1"));
    assert_eq!(name("0.7.0"), Some("0.7.0"));
    // Older than the whole journal: the newest.
    assert_eq!(name("0.5.0"), Some("0.7.0"));
    assert_eq!(current_version(&[], &semver("0.6.1")), None);
}

#[test]
fn after_an_update_the_new_versions_are_unfolded_and_the_history_shows_the_current_one() {
    let journal = journal(&[("0.7.0", &[]), ("0.6.1", &[]), ("0.6.0", &[])]);
    let mut page = WhatsNewPage::default();
    let range = Range {
        seen: semver("0.6.0"),
        current: semver("0.7.0"),
    };
    page.open(&journal, Some(range), &semver("0.7.0"));
    assert_eq!(page.versions(&journal).len(), 2);
    assert_eq!(
        page.unfolded.iter().cloned().collect::<Vec<_>>(),
        ["0.6.1", "0.7.0"]
    );
    page.open(&journal, None, &semver("0.7.0"));
    assert_eq!(page.versions(&journal).len(), 3);
    assert_eq!(page.unfolded.iter().cloned().collect::<Vec<_>>(), ["0.7.0"]);
}

/// A page of a test journal, drawn frame by frame in a window `width` points wide.
struct Bench {
    ctx: egui::Context,
    page: WhatsNewPage,
    journal: Vec<Version>,
    current: SemVer,
    width: f32,
    lang: Lang,
}

impl Bench {
    fn new(journal: Vec<Version>, width: f32) -> Self {
        Self {
            ctx: egui::Context::default(),
            page: WhatsNewPage::default(),
            journal,
            current: semver("0.7.0"),
            width,
            lang: Lang::EnUs,
        }
    }

    /// Draws a frame with `events`: what the page gave, and the shapes drawn.
    fn frame(&mut self, events: Vec<Event>) -> (Outcome, Vec<Shape>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(self.width, 2000.0))),
            events,
            ..Default::default()
        };
        let mut outcome = Outcome::default();
        let mut output = self.ctx.run_ui(input, |ui| {
            let faces = Faces::of(ui.ctx());
            outcome = self
                .page
                .show(ui, &self.journal, &self.current, self.lang, &LIGHT, &faces);
        });
        output.textures_delta.clear();
        (
            outcome,
            output
                .shapes
                .into_iter()
                .map(|clipped| clipped.shape)
                .collect(),
        )
    }

    /// A click on the middle of `rect`, over three frames.
    fn click(&mut self, rect: Rect) -> Outcome {
        let pos = rect.center();
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(pos)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]).0
    }

    fn parts(&self, part: Part) -> Vec<Rect> {
        self.page
            .drawn
            .iter()
            .filter(|(drawn, _)| *drawn == part)
            .map(|(_, rect)| *rect)
            .collect()
    }
}

/// Every text drawn in `shapes`.
fn texts(shapes: &[Shape]) -> Vec<String> {
    let mut found = Vec::new();
    for shape in shapes {
        match shape {
            Shape::Text(text) => found.push(text.galley.text().to_owned()),
            Shape::Vec(inner) => found.extend(texts(inner)),
            _ => {}
        }
    }
    found
}

const SEVEN: &[(&str, &str, Option<&str>)] = &[
    ("fix", "Fixed the first thing", None),
    (
        "feature",
        "Added **a feature** with `code`",
        Some("tabs.md#zoom"),
    ),
    ("breaking", "Changed an option", None),
    ("change", "Changed the look", None),
    ("fix", "Fixed the second thing", None),
];

#[test]
fn the_groups_of_a_version_come_in_the_reading_order_each_with_its_badge_and_title() {
    let mut bench = Bench::new(journal(&[("0.7.0", SEVEN)]), 560.0);
    bench.page.open(&bench.journal, None, &bench.current);
    let (_, shapes) = bench.frame(Vec::new());
    // New features, breaking changes, changes, then fixes.
    let titles: Vec<String> = texts(&shapes)
        .into_iter()
        .filter(|text| {
            ["Features", "Breaking changes", "Changes", "Fixes"].contains(&text.as_str())
        })
        .collect();
    assert_eq!(titles, ["Features", "Breaking changes", "Changes", "Fixes"]);
    let badges = bench.parts(Part::Badge);
    let groups = bench.parts(Part::Group);
    assert_eq!((badges.len(), groups.len()), (4, 4));
    assert!(
        groups
            .windows(2)
            .all(|pair| pair[0].bottom() <= pair[1].top())
    );
    // The title is beside its badge, never under it.
    for (badge, title) in badges.iter().zip(bench.parts(Part::GroupTitle)) {
        assert!(title.left() >= badge.right(), "{badge:?} {title:?}");
        assert!((title.center().y - badge.center().y).abs() < 2.0);
    }
    // Each badge is inside its group.
    for (badge, group) in badges.iter().zip(&groups) {
        assert!(group.contains_rect(*badge));
    }
}

#[test]
fn the_new_features_read_larger_than_the_rest() {
    const _: () = assert!(SECONDARY.size < BODY.size && SECONDARY.line < BODY.line);
    let mut bench = Bench::new(
        journal(&[(
            "0.7.0",
            &[
                ("feature", "Same text", None),
                ("change", "Same text", None),
            ],
        )]),
        560.0,
    );
    bench.page.open(&bench.journal, None, &bench.current);
    bench.frame(Vec::new());
    let entries = bench.parts(Part::Entry);
    assert_eq!(entries.len(), 2);
    assert!(entries[0].height() > entries[1].height());
}

#[test]
fn the_breaking_changes_sit_on_a_tinted_banner_with_a_solid_edge() {
    let mut bench = Bench::new(journal(&[("0.7.0", SEVEN)]), 560.0);
    bench.page.open(&bench.journal, None, &bench.current);
    let (_, shapes) = bench.frame(Vec::new());
    // The second group is the breaking one.
    let banner = bench.parts(Part::Group)[1];
    let red = kind_color(ChangeType::Breaking, &LIGHT);
    let rects: Vec<_> = shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Rect(rect) => Some((rect.rect, rect.fill)),
            _ => None,
        })
        .collect();
    let tint = rects.iter().find(|(rect, _)| *rect == banner);
    assert!(
        tint.is_some_and(|(_, fill)| *fill != Color32::TRANSPARENT && *fill != red),
        "{rects:?}"
    );
    let edge = rects.iter().find(|(rect, fill)| {
        *fill == red && (rect.width() - EDGE).abs() < 0.01 && rect.top() == banner.top()
    });
    assert!(edge.is_some_and(|(rect, _)| rect.bottom() == banner.bottom()));
    assert_eq!(edge.map(|(rect, _)| rect.left()), Some(banner.left()));
    // The other groups have neither.
    let plain = bench.parts(Part::Group)[0];
    assert!(
        rects
            .iter()
            .all(|(rect, fill)| *rect != plain || *fill == Color32::TRANSPARENT)
    );
}

/// A version with `fixes` fixes and a change.
fn with_fixes(fixes: usize) -> Vec<Version> {
    let mut entries = vec![("change", "A change", None)];
    entries.extend((0..fixes).map(|_| ("fix", "A fix", None)));
    journal(&[("0.7.0", &entries)])
}

#[test]
fn up_to_five_fixes_are_listed_and_more_are_folded_to_their_count() {
    let mut five = Bench::new(with_fixes(5), 560.0);
    five.page.open(&five.journal, None, &five.current);
    five.frame(Vec::new());
    assert_eq!(five.parts(Part::Entry).len(), 6);

    let mut twelve = Bench::new(with_fixes(12), 560.0);
    twelve.page.open(&twelve.journal, None, &twelve.current);
    let (_, shapes) = twelve.frame(Vec::new());
    // The change is listed, the fixes are only counted.
    assert_eq!(twelve.parts(Part::Entry).len(), 1);
    assert!(texts(&shapes).contains(&"12 fixes".to_owned()));
    assert!(!texts(&shapes).contains(&"A fix".to_owned()));
}

#[test]
fn a_click_unfolds_the_fixes_and_another_folds_them_again() {
    let mut bench = Bench::new(with_fixes(12), 560.0);
    bench.page.open(&bench.journal, None, &bench.current);
    bench.frame(Vec::new());
    let header = bench.parts(Part::Group)[1];
    let header = Rect::from_min_size(header.min, vec2(header.width(), BADGE));
    bench.click(header);
    let (_, shapes) = bench.frame(Vec::new());
    assert_eq!(bench.parts(Part::Entry).len(), 13);
    assert!(texts(&shapes).contains(&"Fixes".to_owned()));
    let header = bench.parts(Part::Group)[1];
    bench.click(Rect::from_min_size(header.min, vec2(header.width(), BADGE)));
    bench.frame(Vec::new());
    assert_eq!(bench.parts(Part::Entry).len(), 1);
}

#[test]
fn on_demand_only_the_current_version_is_unfolded_and_a_click_unfolds_another() {
    let mut bench = Bench::new(
        journal(&[
            ("0.7.0", &[("feature", "New", None), ("fix", "Fixed", None)]),
            (
                "0.6.1",
                &[("feature", "Old", None), ("fix", "Fixed old", None)],
            ),
        ]),
        560.0,
    );
    bench.page.open(&bench.journal, None, &bench.current);
    let (_, shapes) = bench.frame(Vec::new());
    assert_eq!(bench.parts(Part::Version).len(), 2);
    let all = texts(&shapes);
    assert!(all.contains(&"New".to_owned()) && !all.contains(&"Old".to_owned()));
    // The folded line tells the date and the number of each kind, in small badges.
    assert!(all.contains(&"Dec 1, 2026".to_owned()));
    let folded = bench.parts(Part::Version)[1];
    assert!(all.iter().any(|text| text == "1"));
    assert!(
        !bench
            .parts(Part::Entry)
            .iter()
            .any(|rect| folded.intersects(*rect))
    );
    bench.click(folded);
    let (_, shapes) = bench.frame(Vec::new());
    assert!(texts(&shapes).contains(&"Old".to_owned()));
    // Clicking its line again folds it.
    bench.click(bench.parts(Part::Version)[1]);
    let (_, shapes) = bench.frame(Vec::new());
    assert!(!texts(&shapes).contains(&"Old".to_owned()));
}

#[test]
fn after_an_update_the_title_names_the_version_and_a_link_opens_the_whole_history() {
    let mut bench = Bench::new(
        journal(&[
            ("0.7.0", &[("feature", "New", None)]),
            ("0.6.1", &[("feature", "Old", None)]),
            ("0.6.0", &[("feature", "Older", None)]),
        ]),
        560.0,
    );
    let range = Range {
        seen: semver("0.6.0"),
        current: semver("0.7.0"),
    };
    bench.page.open(&bench.journal, Some(range), &bench.current);
    let (_, shapes) = bench.frame(Vec::new());
    let all = texts(&shapes);
    assert!(all.contains(&"What's new since version 0.6.0".to_owned()));
    assert!(all.contains(&"New".to_owned()) && all.contains(&"Old".to_owned()));
    assert!(!all.contains(&"Older".to_owned()));
    let link = bench.parts(Part::All);
    assert_eq!(link.len(), 1);
    // Under the last version, at the left of the column.
    assert!(link[0].top() > bench.parts(Part::Group).last().unwrap().bottom());
    bench.click(link[0]);
    let (_, shapes) = bench.frame(Vec::new());
    assert!(bench.page.since.is_none());
    assert!(texts(&shapes).contains(&"Version log".to_owned()));
    assert_eq!(bench.parts(Part::Version).len(), 3);
    assert!(bench.parts(Part::All).is_empty());
}

#[test]
fn each_unfolded_version_links_to_its_release_on_github() {
    let mut bench = Bench::new(
        journal(&[
            ("0.7.0", &[("feature", "New", None), ("fix", "Fixed", None)]),
            ("0.6.1", &[("feature", "Old", None)]),
        ]),
        560.0,
    );
    bench.page.open(&bench.journal, None, &bench.current);
    let (_, shapes) = bench.frame(Vec::new());
    // Only the unfolded version has its link.
    let links = bench.parts(Part::Release);
    assert_eq!(links.len(), 1);
    assert!(texts(&shapes).contains(&"All changes on GitHub".to_owned()));
    // Under its last group, aligned with the badges, above the next version.
    let groups = bench.parts(Part::Group);
    assert!(links[0].top() >= groups.last().unwrap().bottom());
    assert_eq!(links[0].left(), bench.parts(Part::Badge)[0].left());
    assert!(links[0].bottom() <= bench.parts(Part::Version)[1].top());
    assert_eq!(
        bench.click(links[0]).link.as_deref(),
        Some("https://github.com/marmotz/graphene-term/releases/tag/v0.7.0")
    );
    // Unfolding another version gives it its own link.
    bench.click(bench.parts(Part::Version)[1]);
    bench.frame(Vec::new());
    let links = bench.parts(Part::Release);
    assert_eq!(links.len(), 2);
    assert_eq!(
        bench.click(links[1]).link.as_deref(),
        Some("https://github.com/marmotz/graphene-term/releases/tag/v0.6.1")
    );
}

#[test]
fn a_version_without_a_summary_still_links_to_its_release() {
    let mut bench = Bench::new(journal(&[("0.7.0", &[])]), 560.0);
    bench.page.open(&bench.journal, None, &bench.current);
    bench.frame(Vec::new());
    assert!(bench.parts(Part::Group).is_empty());
    let line = bench.parts(Part::Version)[0];
    let link = bench.parts(Part::Release);
    assert_eq!(link.len(), 1);
    assert!(link[0].top() >= line.bottom());
}

#[test]
fn the_release_link_fits_a_narrow_column_in_every_language() {
    for lang in [Lang::EnUs, Lang::Fr, Lang::Es, Lang::De, Lang::It] {
        let mut bench = Bench::new(journal(&[("0.7.0", SEVEN)]), 232.0);
        bench.lang = lang;
        bench.page.open(&bench.journal, None, &bench.current);
        bench.frame(Vec::new());
        let link = bench.parts(Part::Release)[0];
        assert!(link.right() <= 232.0, "{lang:?}: {link:?}");
    }
}

#[test]
fn learn_more_follows_the_page_of_the_guide_of_the_entry() {
    let mut bench = Bench::new(journal(&[("0.7.0", SEVEN)]), 560.0);
    bench.page.open(&bench.journal, None, &bench.current);
    bench.frame(Vec::new());
    let learn = bench.parts(Part::Learn);
    // Only the entry with a guide has the link, under its text.
    assert_eq!(learn.len(), 1);
    let entry = bench.parts(Part::Entry)[0];
    assert!(learn[0].top() >= entry.bottom());
    assert_eq!(learn[0].left(), entry.left());
    let outcome = bench.click(learn[0]);
    assert_eq!(outcome.link.as_deref(), Some("tabs.md#zoom"));
}

#[test]
fn the_text_of_an_entry_is_inline_markdown_with_its_links() {
    let mut bench = Bench::new(
        journal(&[(
            "0.7.0",
            &[("feature", "See [the site](https://example.com) now", None)],
        )]),
        560.0,
    );
    bench.page.open(&bench.journal, None, &bench.current);
    let (_, shapes) = bench.frame(Vec::new());
    // The markup is drawn as text, not shown.
    let drawn = texts(&shapes).join("");
    assert!(drawn.contains("See the site now"), "{drawn}");
    assert!(!drawn.contains("]("));
    // The link is clickable: the entry is as high as one line.
    let entry = bench.parts(Part::Entry)[0];
    let on_link = pos2(entry.left() + 50.0, entry.center().y);
    let outcome = bench.click(Rect::from_center_size(on_link, vec2(2.0, 2.0)));
    assert_eq!(outcome.link.as_deref(), Some("https://example.com"));
}

#[test]
fn nothing_is_drawn_outside_the_column_at_any_width() {
    for width in [200.0, 232.0, 420.0, 560.0, 900.0] {
        let mut bench = Bench::new(journal(&[("0.7.0", SEVEN), ("0.6.1", SEVEN)]), width);
        let range = Range {
            seen: semver("0.5.0"),
            current: semver("0.7.0"),
        };
        bench.page.open(&bench.journal, Some(range), &bench.current);
        let (_, shapes) = bench.frame(Vec::new());
        assert!(!bench.page.drawn.is_empty());
        for (part, rect) in &bench.page.drawn {
            assert!(
                rect.left() >= -0.5 && rect.right() <= width + 0.5,
                "{width}: {part:?} {rect:?}"
            );
            assert!(rect.is_positive(), "{width}: {part:?} {rect:?}");
        }
        for shape in &shapes {
            let bounds = shape.visual_bounding_rect();
            assert!(
                !bounds.is_positive() || (bounds.left() >= -1.0 && bounds.right() <= width + 1.0),
                "{width}: {bounds:?}"
            );
        }
        // The text of an entry wraps inside what is left of its indent.
        for entry in bench.parts(Part::Entry) {
            assert!(entry.width() <= width, "{width}");
        }
    }
}

#[test]
fn the_counts_of_a_folded_line_never_cross_its_date() {
    let kinds: Vec<(&str, &str, Option<&str>)> = ALL_KINDS
        .iter()
        .map(|kind| (key(*kind), "Text", None))
        .collect();
    for width in [150.0, 232.0, 560.0] {
        let mut bench = Bench::new(journal(&[("0.7.0", &[]), ("0.6.1", &kinds)]), width);
        bench.page.open(&bench.journal, None, &bench.current);
        bench.frame(Vec::new());
        let line = bench.parts(Part::Version)[1];
        let counts = bench.parts(Part::Count);
        // The line is folded: its counts are small badges, inside it, in order.
        for count in &counts {
            assert!(line.contains_rect(*count), "{width}: {count:?} {line:?}");
            assert!(count.width() < BADGE, "{width}");
        }
        assert!(
            counts
                .windows(2)
                .all(|pair| pair[0].right() <= pair[1].left())
        );
        // They fit beside the date, as many as there is room for.
        let date = bench
            .parts(Part::Date)
            .into_iter()
            .find(|date| line.contains_rect(*date))
            .expect("the line has its date");
        assert!(counts.iter().all(|count| count.left() > date.right()));
        if width >= 560.0 {
            assert_eq!(counts.len(), 8);
        }
        if width <= 150.0 {
            assert!(counts.len() < 8);
        }
    }
}

#[test]
fn the_page_is_drawn_in_every_language_and_in_both_shades() {
    for lang in [Lang::EnUs, Lang::Fr, Lang::Es, Lang::De, Lang::It] {
        let mut bench = Bench::new(journal(&[("0.7.0", SEVEN)]), 420.0);
        bench.lang = lang;
        bench.page.open(&bench.journal, None, &bench.current);
        bench.frame(Vec::new());
        assert_eq!(bench.parts(Part::Group).len(), 4, "{lang:?}");
    }
}

#[test]
fn the_embedded_journal_reads_as_one_paragraph_per_entry() {
    for version in changelog::versions() {
        for entry in &version.summary {
            for lang in [Lang::EnUs, Lang::Fr, Lang::Es, Lang::De, Lang::It] {
                let document = Document::parse(entry.text(lang));
                assert_eq!(
                    document.blocks.len(),
                    1,
                    "{} {lang:?}: {}",
                    version.version,
                    entry.text(lang)
                );
                assert!(matches!(
                    document.blocks[0],
                    crate::help::markdown::Block::Paragraph(_)
                ));
            }
        }
    }
}

#[test]
fn the_guide_links_of_the_embedded_journal_lead_to_a_page_in_every_language() {
    use crate::help::guide::{GuideLang, LinkTarget, resolve};
    for version in changelog::versions() {
        for entry in &version.summary {
            let Some(guide) = &entry.guide else {
                continue;
            };
            for lang in GuideLang::ALL {
                assert!(
                    matches!(
                        resolve(lang, super::super::WHATS_NEW, guide),
                        LinkTarget::Page { .. }
                    ),
                    "{} {lang:?}: {guide}",
                    version.version
                );
            }
        }
    }
}

/// The key of `kind` in a changeset.
pub(super) fn key(kind: ChangeType) -> &'static str {
    match kind {
        ChangeType::Feature => "feature",
        ChangeType::Breaking => "breaking",
        ChangeType::Removed => "removed",
        ChangeType::Deprecated => "deprecated",
        ChangeType::Change => "change",
        ChangeType::Performance => "performance",
        ChangeType::Security => "security",
        ChangeType::Fix => "fix",
    }
}
