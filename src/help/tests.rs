use super::*;
use crate::workspace::TabBarPosition;

#[test]
fn the_moon_is_one_crescent_in_its_own_color_with_nothing_painted_over_its_bite() {
    let center = pos2(50.0, 50.0);
    let color = Color32::from_rgb(10, 20, 30);
    let (offset, bite_radius) = MOON_BITE;
    let bite = center + offset;
    let mut points = Vec::new();
    for shape in icon_shapes(Icon::Moon, center, color) {
        match shape {
            Shape::Mesh(mesh) => {
                assert!(mesh.vertices.iter().all(|vertex| vertex.color == color));
                points.extend(mesh.vertices.iter().map(|vertex| vertex.pos));
            }
            Shape::Path(path) => {
                assert!(path.closed);
                points.extend(path.points.iter().copied());
            }
            other => panic!("unexpected shape in the moon: {other:?}"),
        }
    }
    assert!(!points.is_empty());
    for point in points {
        assert!(
            point.distance(center) <= MOON_RADIUS + 0.01,
            "{point:?} outside the disc"
        );
        assert!(
            point.distance(bite) >= bite_radius - 0.01,
            "{point:?} inside the bite"
        );
    }
}

fn overlap(a: Area, b: Area) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

#[test]
fn the_panel_and_the_panes_never_overlap_wherever_the_tab_bar_is() {
    let area = Area {
        x: 0.0,
        y: 40.0,
        width: 1600.0,
        height: 900.0,
    };
    let (left, panel) = beside_panel(area, 420.0);
    assert_eq!(panel.x, 1180.0);
    assert_eq!(panel.width, 420.0);
    assert_eq!((panel.y, panel.height), (area.y, area.height));
    assert_eq!(left.width + panel.width, area.width);
    for position in [
        TabBarPosition::Top,
        TabBarPosition::Bottom,
        TabBarPosition::Left,
        TabBarPosition::Right,
    ] {
        let panes = position.content_area(left, 60.0);
        assert!(!overlap(panes, panel), "{position:?}");
        assert!(panes.x + panes.width <= panel.x, "{position:?}");
    }
}

#[test]
fn a_closed_panel_leaves_the_whole_area() {
    let area = Area {
        x: 0.0,
        y: 0.0,
        width: 800.0,
        height: 600.0,
    };
    let (left, panel) = beside_panel(area, 0.0);
    assert_eq!(left, area);
    assert_eq!(panel.width, 0.0);
}

fn page(page: &'static str) -> HelpTopic {
    HelpTopic::Page { page, anchor: None }
}

#[test]
fn every_setting_opens_on_a_heading_of_the_configuration_page_in_every_language() {
    for field in SettingsField::ALL {
        let location = HelpTopic::Setting(field).location();
        assert_eq!(location.page, CONFIGURATION);
        for lang in GuideLang::ALL {
            let anchor = location
                .anchor(lang)
                .unwrap_or_else(|| panic!("{field:?} {lang:?}: no heading"));
            let (_, markdown) = lang.page(CONFIGURATION).unwrap();
            assert!(
                guide::with_anchors(markdown).contains(&format!("{{#{anchor}}}")),
                "{field:?} {lang:?}: {anchor}"
            );
        }
    }
}

#[test]
fn every_action_opens_on_a_heading_of_its_page_in_every_language() {
    let actions = Action::ALL.into_iter().chain([
        Action::GoToTab(1),
        Action::CommandPalette,
        Action::Snippets,
    ]);
    for action in actions {
        let location = HelpTopic::Action(action).location();
        for lang in GuideLang::ALL {
            let (_, markdown) = lang
                .page(location.page)
                .unwrap_or_else(|| panic!("{action:?} {lang:?}: no page {}", location.page));
            let anchor = location
                .anchor(lang)
                .unwrap_or_else(|| panic!("{action:?} {lang:?}: no heading"));
            assert!(
                guide::with_anchors(markdown).contains(&format!("{{#{anchor}}}")),
                "{action:?} {lang:?}: {anchor}"
            );
        }
    }
}

#[test]
fn every_tip_learns_more_on_a_page_or_a_heading_in_every_language() {
    for tip in tips::Tip::ALL {
        let location = tip.topic().location();
        for lang in GuideLang::ALL {
            let (_, markdown) = lang
                .page(location.page)
                .unwrap_or_else(|| panic!("{tip:?} {lang:?}: no page {}", location.page));
            if location.anchor.is_none() {
                continue;
            }
            let anchor = location
                .anchor(lang)
                .unwrap_or_else(|| panic!("{tip:?} {lang:?}: no heading"));
            assert!(
                guide::with_anchors(markdown).contains(&format!("{{#{anchor}}}")),
                "{tip:?} {lang:?}: {anchor}"
            );
        }
    }
}

#[test]
fn an_action_opens_on_the_translated_heading_of_its_section() {
    let zoom = HelpTopic::Action(Action::ToggleZoom).location();
    assert_eq!(zoom.page, "tabs-and-panes.md");
    assert_eq!(zoom.anchor(GuideLang::En).as_deref(), Some("zoom"));
    let panes = HelpTopic::Action(Action::SplitRight).location();
    assert_eq!(panes.anchor(GuideLang::Fr).as_deref(), Some("panneaux"));
    let search = HelpTopic::Action(Action::OpenSearch).location();
    assert_eq!(
        search.anchor(GuideLang::De).as_deref(),
        Some("im-verlauf-suchen")
    );
    let mut panel = HelpPanel::default();
    panel.show_topic(&HelpTopic::Action(Action::ToggleZoom));
    assert_eq!(panel.location(), &zoom);
}

#[test]
fn the_snippet_editor_sections_open_on_a_heading_in_every_language() {
    for anchor in ["snippet-editor", "the-snippet-form"] {
        let topic = HelpTopic::Section {
            page: "snippet-editor.md",
            anchor,
        };
        let location = topic.location();
        for lang in GuideLang::ALL {
            let (_, markdown) = lang
                .page(location.page)
                .unwrap_or_else(|| panic!("{lang:?}: no page {}", location.page));
            let found = location
                .anchor(lang)
                .unwrap_or_else(|| panic!("{lang:?} {anchor}: no heading"));
            assert!(
                guide::with_anchors(markdown).contains(&format!("{{#{found}}}")),
                "{lang:?} {anchor}: {found}"
            );
        }
    }
    let mut panel = HelpPanel::default();
    let topic = HelpTopic::Section {
        page: "snippet-editor.md",
        anchor: "the-snippet-form",
    };
    panel.show_topic(&topic);
    assert_eq!(panel.location(), &topic.location());
}

#[test]
fn a_setting_opens_on_the_heading_of_its_section_in_the_language_of_the_guide() {
    let font = HelpTopic::Setting(SettingsField::FontSize).location();
    let language = HelpTopic::Setting(SettingsField::Language).location();
    let follow = HelpTopic::Setting(SettingsField::ThemeFollow).location();
    let rate = HelpTopic::Setting(SettingsField::NotificationsPerSecond).location();
    for lang in GuideLang::ALL {
        assert_eq!(font.anchor(lang).as_deref(), Some("font"), "{lang:?}");
        assert_eq!(follow.anchor(lang).as_deref(), Some("theme"), "{lang:?}");
        assert_eq!(
            rate.anchor(lang).as_deref(),
            Some("notificationsrate_limit"),
            "{lang:?}"
        );
    }
    assert_eq!(language.anchor(GuideLang::En).as_deref(), Some("general"));
    assert_eq!(language.anchor(GuideLang::De).as_deref(), Some("allgemein"));
    assert_eq!(language.anchor(GuideLang::It).as_deref(), Some("generale"));
    let mut panel = HelpPanel::default();
    panel.show_topic(&HelpTopic::Setting(SettingsField::FontSize));
    assert_eq!(panel.location(), &font);
}

#[test]
fn the_panel_opens_on_the_index_then_on_the_page_seen_last() {
    let mut panel = HelpPanel::default();
    panel.open(DEFAULT_WIDTH);
    assert!(panel.is_open());
    assert_eq!(panel.location().page, guide::INDEX);
    panel.show_topic(&page("themes.md"));
    panel.close();
    assert!(!panel.is_open());
    panel.open(DEFAULT_WIDTH);
    assert_eq!(panel.location().page, "themes.md");
}

#[test]
fn back_and_forward_walk_the_history() {
    let mut panel = HelpPanel::default();
    panel.show_topic(&page("installation.md"));
    panel.show_topic(&page("themes.md"));
    panel.back();
    assert_eq!(panel.location().page, "installation.md");
    panel.back();
    assert_eq!(panel.location().page, guide::INDEX);
    panel.back();
    assert_eq!(panel.location().page, guide::INDEX);
    panel.forward();
    panel.forward();
    assert_eq!(panel.location().page, "themes.md");
    panel.forward();
    assert_eq!(panel.location().page, "themes.md");
}

#[test]
fn a_new_page_drops_the_pages_ahead() {
    let mut panel = HelpPanel::default();
    panel.show_topic(&page("installation.md"));
    panel.show_topic(&page("themes.md"));
    panel.back();
    panel.show_topic(&page("keybindings.md"));
    panel.forward();
    assert_eq!(panel.location().page, "keybindings.md");
    panel.back();
    assert_eq!(panel.location().page, "installation.md");
}

#[test]
fn links_of_the_guide_navigate_and_the_others_go_to_the_browser() {
    let mut panel = HelpPanel::default();
    assert_eq!(panel.follow(Lang::EnUs, "configuration.md#font"), None);
    assert_eq!(
        panel.location(),
        &Location {
            page: "configuration.md",
            anchor: Some(Anchor::Heading("font".to_owned()))
        }
    );
    assert_eq!(
        panel.follow(Lang::Fr, "https://toml.io").as_deref(),
        Some("https://toml.io")
    );
    assert_eq!(panel.location().page, "configuration.md");
    assert_eq!(
        panel.follow(Lang::Fr, "../en/configuration.md"),
        Some(format!("{}/docs/en/configuration.md", guide::ONLINE))
    );
}

/// Every text the panel draws in a frame, in `lang`.
fn drawn_texts(panel: &mut HelpPanel, lang: Lang) -> Vec<String> {
    fn collect(shapes: &[Shape], found: &mut Vec<String>) {
        for shape in shapes {
            match shape {
                Shape::Text(text) => found.push(text.galley.text().to_owned()),
                Shape::Vec(inner) => collect(inner, found),
                _ => {}
            }
        }
    }
    let ctx = egui::Context::default();
    let rect = Rect::from_min_max(egui::pos2(500.0, 20.0), egui::pos2(1000.0, 700.0));
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1000.0, 700.0),
        )),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        panel.show(ui, rect, lang, &Keybindings::default());
    });
    output.textures_delta.clear();
    let shapes: Vec<Shape> = output
        .shapes
        .into_iter()
        .map(|clipped| clipped.shape)
        .collect();
    let mut found = Vec::new();
    collect(&shapes, &mut found);
    found
}

#[test]
fn the_version_log_is_a_page_of_the_history_like_the_others() {
    let mut panel = HelpPanel::default();
    panel.open(DEFAULT_WIDTH);
    panel.show_topic(&page("installation.md"));
    panel.show_topic(&HelpTopic::WhatsNew(None));
    assert_eq!(panel.location().page, WHATS_NEW);
    assert!(panel.location().anchor.is_none());
    assert!(drawn_texts(&mut panel, Lang::EnUs).contains(&"Version log".to_owned()));
    panel.back();
    assert_eq!(panel.location().page, "installation.md");
    panel.forward();
    assert_eq!(panel.location().page, WHATS_NEW);
}

#[test]
fn the_version_log_shows_the_changes_after_an_update_or_the_whole_history() {
    let mut panel = HelpPanel::default();
    panel.open(DEFAULT_WIDTH);
    let first = changelog::versions().last().unwrap();
    let range = update::Range {
        seen: semver::Version::parse(&first.version).unwrap(),
        current: update::current_version(),
    };
    panel.show_topic(&HelpTopic::WhatsNew(Some(Box::new(range))));
    let texts = drawn_texts(&mut panel, Lang::EnUs);
    assert!(
        texts
            .iter()
            .any(|text| text == &format!("What's new since version {}", first.version)),
        "{texts:?}"
    );
    // The menu of the pages (the Version log entry is in the closed combo box).
    panel.show_topic(&HelpTopic::WhatsNew(None));
    let texts = drawn_texts(&mut panel, Lang::Fr);
    assert!(
        texts.contains(&"Journal des versions".to_owned()),
        "{texts:?}"
    );
}

#[test]
fn a_link_of_the_version_log_follows_a_page_of_the_guide_whatever_the_page_shown() {
    let mut panel = HelpPanel::default();
    panel.show_topic(&HelpTopic::WhatsNew(None));
    assert_eq!(panel.follow(Lang::Fr, "keybindings.md#cheat-sheet"), None);
    assert_eq!(panel.location().page, KEYBINDINGS);
    panel.show_topic(&HelpTopic::WhatsNew(None));
    assert_eq!(
        panel.follow(Lang::EnUs, "https://example.com").as_deref(),
        Some("https://example.com")
    );
    assert_eq!(panel.location().page, WHATS_NEW);
}

#[test]
fn the_panel_keeps_its_width_between_the_bounds_of_the_window() {
    // 420 points at scale 1 in a 1600 pixel window.
    assert_eq!(panel_width(420.0, 1.0, 1600.0, 200.0), 420.0);
    // Points become pixels.
    assert_eq!(panel_width(420.0, 2.0, 3200.0, 400.0), 840.0);
    // At least 280 points.
    assert_eq!(panel_width(100.0, 1.0, 1600.0, 200.0), 280.0);
    // At most 60 % of the window.
    assert_eq!(panel_width(1200.0, 1.0, 1600.0, 200.0), 960.0);
    // Never over the columns kept by the terminal, even under 280 points.
    assert_eq!(panel_width(420.0, 1.0, 500.0, 300.0), 200.0);
    assert_eq!(panel_width(420.0, 1.0, 200.0, 300.0), 0.0);
}

#[test]
fn the_grip_asks_for_the_width_up_to_the_pointer() {
    assert_eq!(dragged_width(1600.0, 1100.0), 500.0);
    assert_eq!(dragged_width(1600.0, 1500.0), MIN_WIDTH);
}

#[test]
fn the_chevrons_point_to_their_side() {
    let center = egui::pos2(10.0, 10.0);
    let left = chevron(center, 4.0, Side::Left);
    assert!(left[1].x < left[0].x && left[1].x < left[2].x);
    let right = chevron(center, 4.0, Side::Right);
    assert!(right[1].x > right[0].x && right[1].x > right[2].x);
    assert_eq!(left[1].y, center.y);
}

#[test]
fn the_grip_runs_along_the_left_edge() {
    let rect = Rect::from_min_max(egui::pos2(1000.0, 30.0), egui::pos2(1400.0, 900.0));
    let grip = grip_rect(rect);
    assert_eq!(grip.left(), 1000.0);
    assert_eq!(grip.width(), GRIP_WIDTH);
    assert_eq!(grip.y_range(), rect.y_range());
}

/// Lays `panel` out in `rect` of a 1000×700 window; the bounds of the shapes drawn.
fn lay_out(panel: &mut HelpPanel, rect: Rect) -> Vec<Rect> {
    let ctx = egui::Context::default();
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1000.0, 700.0),
        )),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        panel.show(ui, rect, Lang::EnUs, &Keybindings::default());
    });
    output.textures_delta.clear();
    output
        .shapes
        .iter()
        .map(|shape| shape.shape.visual_bounding_rect())
        .filter(|bounds| bounds.is_positive())
        .collect()
}

#[test]
fn the_panel_lays_out_in_its_area() {
    let rect = Rect::from_min_max(egui::pos2(600.0, 20.0), egui::pos2(1000.0, 700.0));
    let mut panel = HelpPanel::default();
    panel.open(DEFAULT_WIDTH);
    // Nothing drawn left of the area: the panes stay visible.
    for bounds in lay_out(&mut panel, rect) {
        assert!(bounds.left() >= rect.left() - 1.0, "{bounds:?}");
    }
    assert_eq!(panel.take_requests(), PanelRequests::default());
}

/// `panel` with `query` typed in its search field, in English.
fn searched(query: &str) -> HelpPanel {
    let mut panel = HelpPanel::default();
    panel.open(DEFAULT_WIDTH);
    query.clone_into(&mut panel.query);
    panel.run_search(GuideLang::En);
    panel
}

#[test]
fn a_search_lists_its_sections_in_place_of_the_page() {
    let panel = searched("Quick Terminal");
    assert!(panel.show_hits);
    assert!(!panel.hits.is_empty());
    assert!(panel.hits.iter().all(|hit| !hit.ranges.is_empty()));
    let blank = searched("  ");
    assert!(!blank.show_hits);
    assert!(blank.hits.is_empty());
}

#[test]
fn a_hit_opens_its_section_with_the_matches_highlighted() {
    let mut panel = searched("font");
    let hit = panel.hits[1].clone();
    let on_page = panel
        .hits
        .iter()
        .filter(|other| other.page == hit.page)
        .map(|other| other.ranges.len())
        .sum::<usize>();
    panel.open_hit(GuideLang::En, 1);
    assert!(!panel.show_hits);
    assert_eq!(
        panel.location(),
        &Location {
            page: hit.page,
            anchor: hit.anchor.clone().map(Anchor::Heading)
        }
    );
    let found = panel.found.clone().unwrap();
    assert_eq!((found.lang, found.page), (GuideLang::En, hit.page));
    assert_eq!(found.ranges.len(), on_page);
    assert_eq!(found.ranges[found.active.unwrap()], hit.ranges[0]);
    assert_eq!(panel.scroll, Scroll::Match);
    // A new search removes the highlight.
    panel.query.clear();
    panel.run_search(GuideLang::En);
    assert_eq!(panel.found, None);
}

#[test]
fn the_sections_found_lay_out_in_the_area() {
    let rect = Rect::from_min_max(egui::pos2(600.0, 20.0), egui::pos2(1000.0, 700.0));
    for query in ["font", "no such text anywhere"] {
        let mut panel = searched(query);
        let shapes = lay_out(&mut panel, rect);
        assert!(!shapes.is_empty());
        for bounds in shapes {
            assert!(bounds.left() >= rect.left() - 1.0, "{query}: {bounds:?}");
            assert!(bounds.right() <= rect.right() + 1.0, "{query}: {bounds:?}");
        }
        assert!(panel.show_hits, "{query}");
    }
}

/// Most space between a name and the keys under it.
const ROW_GAP_TEST: f32 = 7.0;

/// `panel` open on the cheat sheet, every group unfolded.
fn on_the_sheet() -> HelpPanel {
    use self::shortcuts::{FixedGroup, SheetGroup};
    let mut panel = HelpPanel::default();
    panel.open(DEFAULT_WIDTH);
    panel.show_topic(&HelpTopic::Shortcuts);
    let mut groups: Vec<SheetGroup> = crate::input::ActionGroup::ALL
        .map(SheetGroup::Actions)
        .into();
    groups.extend(FixedGroup::ALL.map(SheetGroup::Fixed));
    panel.sheet.unfold_all(groups);
    panel
}

#[test]
fn the_cheat_sheet_opens_folded_and_is_shown_in_place_of_a_page() {
    let mut panel = on_the_sheet();
    assert!(panel.showing_shortcuts());
    panel.sheet.filter = "tab".to_owned();
    panel.show_topic(&page("themes.md"));
    assert!(!panel.showing_shortcuts());
    panel.back();
    assert!(panel.showing_shortcuts());
    assert!(panel.sheet.filter.is_empty());
    assert!(!panel.sheet.is_unfolded(shortcuts::SheetGroup::Actions(
        crate::input::ActionGroup::Tabs
    )));
    panel.close();
    assert!(!panel.showing_shortcuts());
}

#[test]
fn the_cheat_sheet_lays_out_in_its_column_without_overlap_at_every_width() {
    use self::shortcuts::Part;
    for width in [MIN_WIDTH, DEFAULT_WIDTH, 760.0] {
        let rect = Rect::from_min_max(egui::pos2(1000.0 - width, 20.0), egui::pos2(1000.0, 700.0));
        let mut panel = on_the_sheet();
        lay_out(&mut panel, rect);
        let drawn = panel.sheet.drawn.clone();
        assert!(drawn.iter().filter(|(part, _)| *part == Part::Cap).count() > 60);
        for (part, bounds) in &drawn {
            assert!(
                bounds.left() >= rect.left() + theme::PAGE_MARGIN - 1.0
                    && bounds.right() <= rect.right() - theme::PAGE_MARGIN + 1.0,
                "{width}: {part:?} {bounds:?}"
            );
        }
        let text = |part: &Part| matches!(part, Part::Name | Part::Cap | Part::Join);
        for (i, (a, ra)) in drawn.iter().enumerate() {
            for (b, rb) in &drawn[i + 1..] {
                let both = (text(a) && text(b)) || (*a == Part::Control && *b == Part::Control);
                if both {
                    assert!(
                        !ra.shrink(0.5).intersects(rb.shrink(0.5)),
                        "{width}: {a:?} {ra:?} over {b:?} {rb:?}"
                    );
                }
            }
        }
        // Wide enough, a name and its keys share a line; narrow, a long one does not.
        let same_line = drawn.iter().any(|(a, ra)| {
            *a == Part::Name
                && drawn
                    .iter()
                    .any(|(b, rb)| *b == Part::Cap && rb.y_range().contains(ra.center().y))
        });
        assert!(same_line, "{width}");
        let stacked = drawn.iter().any(|(a, ra)| {
            *a == Part::Name
                && drawn.iter().any(|(b, rb)| {
                    *b == Part::Cap
                        && rb.top() >= ra.bottom()
                        && rb.top() - ra.bottom() < 2.0 * ROW_GAP_TEST
                })
        });
        if width != DEFAULT_WIDTH {
            assert_eq!(stacked, width == MIN_WIDTH, "{width}");
        }
    }
}

#[test]
fn edit_on_the_cheat_sheet_asks_for_the_settings() {
    use self::shortcuts::Part;
    let rect = Rect::from_min_max(egui::pos2(500.0, 20.0), egui::pos2(1000.0, 700.0));
    let mut panel = on_the_sheet();
    let ctx = egui::Context::default();
    let keys = Keybindings::default();
    let frame = |panel: &mut HelpPanel, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1000.0, 700.0),
            )),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| panel.show(ui, rect, Lang::EnUs, &keys));
        output.textures_delta.clear();
    };
    frame(&mut panel, Vec::new());
    // The filter, "Unfold all", "Fold all", then "Edit".
    let controls: Vec<Rect> = panel
        .sheet
        .drawn
        .iter()
        .filter(|(part, _)| *part == Part::Control)
        .map(|(_, rect)| *rect)
        .collect();
    let edit = controls[3].center();
    let press = |pressed| egui::Event::PointerButton {
        pos: edit,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(&mut panel, vec![egui::Event::PointerMoved(edit)]);
    frame(&mut panel, vec![press(true)]);
    frame(&mut panel, vec![press(false)]);
    assert!(panel.take_requests().edit_shortcuts);
}

#[test]
fn a_hit_is_listed_under_its_section_or_its_page() {
    let mut hit = searched("font").hits[0].clone();
    hit.section = "Size".to_owned();
    assert_eq!(hit_title(&hit), "Size");
    hit.section.clear();
    assert_eq!(hit_title(&hit), hit.page_title);
}
