//! The version log page of the help panel: what each version of Graphene added or
//! changed, from the journal embedded in the binary ([`crate::update::changelog`]).
//!
//! The page is drawn by code rather than read from the guide. It has two modes: after an
//! update, the versions the user has not seen, unfolded, with a link to the whole
//! history; on demand, every version, the current one unfolded and the others folded to
//! a line with their date and the number of changes of each kind.
//!
//! A version shows the summary of its changes, not every one of them: under it, a link to
//! its release on GitHub gives the whole list.
//!
//! In a version the changes are grouped by kind, the new features first. A group has a
//! round badge in the color of its kind with a small icon drawn by [`icon_shapes`]; the
//! breaking changes sit on a tinted banner with a solid edge so that they are not
//! missed, and a long list of fixes is folded to its count. The text of an entry is
//! inline Markdown, drawn by the engine of the guide ([`View::paragraph`]).

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use egui::{
    Color32, CornerRadius, CursorIcon, Frame, Margin, Pos2, Rect, Sense, Shape, Stroke, Ui,
    UiBuilder, Vec2, pos2, vec2,
};
use semver::Version as SemVer;

use super::markdown::Document;
use super::shortcuts::chevron_down;
use super::theme::{self, BODY, Faces, RADIUS, TextSize, Theme};
use super::view::{Outcome as ViewOutcome, View, check_mark};
use super::{Side, chevron};
use crate::i18n::{self, Lang, Msg, TerminalMsg};
use crate::update::Range;
use crate::update::changelog::{self, ChangeType, Entry, Version};

/// Diameter of the badge of a group, in points.
const BADGE: f32 = 22.0;
/// Diameter of the badge on the line of a folded version.
const SMALL_BADGE: f32 = 18.0;
/// Height of the line of a version.
const VERSION_HEIGHT: f32 = 44.0;
/// Space between two groups of a version.
const GROUP_GAP: f32 = 14.0;
/// Space between two entries of a group.
const ENTRY_GAP: f32 = 8.0;
/// Left margin of a group.
const GROUP_MARGIN: i8 = 14;
/// Where the badges of the groups start.
const GROUP_INDENT: f32 = GROUP_MARGIN as f32;
/// Width of the solid edge of the breaking changes.
const EDGE: f32 = 3.0;
/// A list of fixes longer than this is folded to its count.
const FOLD_AFTER: usize = 5;
/// Space between the badge of a group and its title, and the indent of its entries.
const BADGE_GAP: f32 = 10.0;
/// The text of the entries that are not new features: a little smaller.
const SECONDARY: TextSize = TextSize {
    size: 13.5,
    line: 20.0,
};

/// The color of the badge of `kind` in `theme`.
pub fn kind_color(kind: ChangeType, theme: &Theme) -> Color32 {
    let hues = &theme.hues;
    match kind {
        ChangeType::Feature => hues.feature,
        ChangeType::Breaking => hues.breaking,
        ChangeType::Removed => hues.removed,
        ChangeType::Deprecated => hues.deprecated,
        ChangeType::Change => hues.change,
        ChangeType::Performance => hues.performance,
        ChangeType::Security => hues.security,
        ChangeType::Fix => hues.fix,
    }
}

/// The icon of `kind` drawn in `color` at the middle of `rect`, as shapes: a star for a
/// new feature, a triangle with an exclamation mark for a breaking change, a barred
/// circle for a removal, an hourglass for a deprecation, two arrows in a loop for a
/// change, a bolt for performance, a shield for security and a check mark for a fix.
pub fn icon_shapes(kind: ChangeType, rect: Rect, color: Color32) -> Vec<Shape> {
    let side = rect.width().min(rect.height()) * 0.56;
    let area = Rect::from_center_size(rect.center(), Vec2::splat(side));
    // A point of the icon, from its coordinates in a unit square.
    let at = |x: f32, y: f32| pos2(area.left() + x * side, area.top() + y * side);
    let stroke = Stroke::new((side / 7.0).max(1.2), color);
    let fill = |points: Vec<Pos2>| Shape::convex_polygon(points, color, Stroke::NONE);
    match kind {
        // Two crossed diamonds: a star with four points.
        ChangeType::Feature => vec![
            fill(vec![
                at(0.5, 0.0),
                at(0.66, 0.5),
                at(0.5, 1.0),
                at(0.34, 0.5),
            ]),
            fill(vec![
                at(0.0, 0.5),
                at(0.5, 0.34),
                at(1.0, 0.5),
                at(0.5, 0.66),
            ]),
        ],
        ChangeType::Breaking => vec![
            Shape::closed_line(vec![at(0.5, 0.02), at(1.0, 0.96), at(0.0, 0.96)], stroke),
            Shape::line_segment([at(0.5, 0.38), at(0.5, 0.66)], stroke),
            Shape::circle_filled(at(0.5, 0.82), stroke.width * 0.6, color),
        ],
        ChangeType::Removed => vec![
            Shape::circle_stroke(area.center(), side / 2.0, stroke),
            Shape::line_segment([at(0.18, 0.82), at(0.82, 0.18)], stroke),
        ],
        // Two triangles meeting at their points, between two bars.
        ChangeType::Deprecated => vec![
            fill(vec![at(0.18, 0.08), at(0.82, 0.08), at(0.5, 0.5)]),
            fill(vec![at(0.18, 0.92), at(0.82, 0.92), at(0.5, 0.5)]),
            Shape::line_segment([at(0.08, 0.04), at(0.92, 0.04)], stroke),
            Shape::line_segment([at(0.08, 0.96), at(0.92, 0.96)], stroke),
        ],
        // The upper half of a circle going right, the lower one coming back.
        ChangeType::Change => {
            let arc = |from: f32, flip: f32| -> Vec<Pos2> {
                (0..=8)
                    .map(|step| {
                        let angle = from + flip * std::f32::consts::PI * step as f32 / 8.0;
                        at(0.5 + 0.42 * angle.cos(), 0.5 + 0.42 * angle.sin())
                    })
                    .collect()
            };
            // Up and over from the left (angles of the screen grow downwards).
            let upper = arc(std::f32::consts::PI, 1.0);
            let lower = arc(0.0, 1.0);
            vec![
                Shape::line(upper, stroke),
                Shape::line(lower, stroke),
                fill(vec![at(0.74, 0.1), at(1.0, 0.36), at(0.48, 0.36)]),
                fill(vec![at(0.26, 0.9), at(0.0, 0.64), at(0.52, 0.64)]),
            ]
        }
        ChangeType::Performance => vec![Shape::line(
            vec![at(0.64, 0.0), at(0.28, 0.54), at(0.72, 0.46), at(0.36, 1.0)],
            stroke,
        )],
        ChangeType::Security => vec![fill(vec![
            at(0.5, 0.0),
            at(0.92, 0.14),
            at(0.92, 0.52),
            at(0.5, 1.0),
            at(0.08, 0.52),
            at(0.08, 0.14),
        ])],
        ChangeType::Fix => vec![Shape::line(
            check_mark(area.center(), side * 0.42),
            Stroke::new(stroke.width * 1.2, color),
        )],
    }
}

/// A round badge of `kind` centered on `center`: its icon in the background color on
/// the color of the kind.
fn badge(ui: &Ui, center: Pos2, diameter: f32, kind: ChangeType, theme: &Theme) {
    let painter = ui.painter();
    painter.circle_filled(center, diameter / 2.0, kind_color(kind, theme));
    let rect = Rect::from_center_size(center, Vec2::splat(diameter));
    for shape in icon_shapes(kind, rect, theme.background) {
        painter.add(shape);
    }
}

/// A part of the page drawn, for the tests of its layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Title,
    /// The line of a version.
    Version,
    /// The banner of a group of changes, its edge and its badge included.
    Group,
    Badge,
    GroupTitle,
    /// The date of a version, on its line.
    Date,
    /// A small badge with a number of changes, on the line of a folded version.
    Count,
    /// The text of an entry.
    Entry,
    /// "Learn more" under an entry.
    Learn,
    /// "All changes on GitHub" under an unfolded version.
    Release,
    /// "See the full history".
    All,
}

/// What a frame of the page gave.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// A link followed: the page of the guide of an entry, or a link of its text.
    pub link: Option<String>,
}

/// The state of the page: what it shows, the versions and the lists of fixes unfolded.
#[derive(Default)]
pub struct WhatsNewPage {
    /// The changes after an update; `None` for the whole history.
    since: Option<Range>,
    /// The versions unfolded, by number.
    unfolded: BTreeSet<String>,
    /// The versions whose long list of fixes is unfolded.
    fixes: BTreeSet<String>,
    /// The text of every entry drawn, read once.
    documents: HashMap<String, Arc<Document>>,
    /// The link under the mouse in the last frame: the text of its entry, and its index.
    hovered: Option<(String, usize)>,
    /// Where each part was drawn in the last frame.
    #[cfg(test)]
    pub drawn: Vec<(Part, Rect)>,
}

impl WhatsNewPage {
    /// Opens the page on the changes `since` an update, or on the whole history for
    /// `None`, in `journal`, `current` being the running version: the versions of the
    /// update are unfolded, or only the current one.
    pub fn open(&mut self, journal: &[Version], since: Option<Range>, current: &SemVer) {
        self.unfolded.clear();
        self.fixes.clear();
        self.hovered = None;
        self.since = since;
        let shown = self.versions(journal);
        let unfolded: Vec<String> = if self.since.is_some() {
            shown
                .iter()
                .map(|version| version.version.clone())
                .collect()
        } else {
            current_version(journal, current)
                .map(|version| version.version.clone())
                .into_iter()
                .collect()
        };
        self.unfolded.extend(unfolded);
    }

    /// The versions of `journal` the page shows, newest first.
    fn versions<'a>(&self, journal: &'a [Version]) -> Vec<&'a Version> {
        match &self.since {
            Some(range) => changelog::between(journal, &range.seen, &range.current),
            None => journal.iter().collect(),
        }
    }

    /// Notes where a part was drawn, for the tests.
    #[cfg_attr(
        not(test),
        expect(clippy::unused_self, reason = "notes only in the tests")
    )]
    fn note(&mut self, part: Part, rect: Rect) {
        #[cfg(test)]
        self.drawn.push((part, rect));
        #[cfg(not(test))]
        let _ = (part, rect);
    }

    /// Draws the page in `ui`, down from its cursor, as wide as it is: `journal` in
    /// `lang`, `current` being the running version.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        journal: &[Version],
        current: &SemVer,
        lang: Lang,
        theme: &Theme,
        faces: &Faces,
    ) -> Outcome {
        #[cfg(test)]
        self.drawn.clear();
        let mut outcome = Outcome::default();
        let mut hovered = None;
        let width = ui.available_width();
        ui.spacing_mut().item_spacing = Vec2::ZERO;

        let title = match &self.since {
            Some(range) => Msg::Terminal(TerminalMsg::WhatsNewSince {
                version: changelog::release_part(&range.seen).to_string(),
            }),
            None => Msg::Terminal(TerminalMsg::WhatsNewTitle),
        };
        let h1 = theme::heading(1).text;
        let galley = ui.painter().layout(
            i18n::text(lang, &title).into(),
            faces.font(h1.size, true, false),
            theme.heading,
            width,
        );
        let (rect, _) = ui.allocate_exact_size(vec2(width, galley.size().y), Sense::hover());
        self.note(Part::Title, rect);
        ui.painter().galley(rect.min, galley, theme.heading);
        ui.add_space(10.0);

        let shown = self.versions(journal);
        for (index, version) in shown.iter().enumerate() {
            if index > 0 {
                ui.add_space(6.0);
                let (line, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
                ui.painter().hline(
                    line.x_range(),
                    line.center().y,
                    Stroke::new(1.0, theme.border),
                );
                ui.add_space(6.0);
            }
            let open = self.unfolded.contains(&version.version);
            if self.version_line(ui, version, open, lang, theme, faces)
                && !self.unfolded.remove(&version.version)
            {
                self.unfolded.insert(version.version.clone());
            }
            if !self.unfolded.contains(&version.version) {
                continue;
            }
            let mut first = true;
            for kind in ChangeType::ALL {
                let entries: Vec<&Entry> = version.of_type(kind).collect();
                if entries.is_empty() {
                    continue;
                }
                ui.add_space(if first { 4.0 } else { GROUP_GAP });
                first = false;
                self.group(
                    ui,
                    version,
                    kind,
                    &entries,
                    lang,
                    theme,
                    faces,
                    &mut hovered,
                    &mut outcome,
                );
            }
            ui.add_space(if first { 4.0 } else { GROUP_GAP });
            self.release(ui, version, lang, theme, &mut outcome);
            ui.add_space(8.0);
        }

        if self.since.is_some() {
            ui.add_space(18.0);
            let label: String = i18n::text(lang, &Msg::Terminal(TerminalMsg::WhatsNewAll)).into();
            let (rect, response) = text_link(ui, &label, BODY, theme);
            self.note(Part::All, rect);
            if response.clicked() {
                self.open(journal, None, current);
            }
        }
        self.hovered = hovered;
        outcome
    }

    /// The link to the release of `version` on GitHub, which lists all its changes,
    /// aligned with the badges of its groups.
    fn release(
        &mut self,
        ui: &mut Ui,
        version: &Version,
        lang: Lang,
        theme: &Theme,
        outcome: &mut Outcome,
    ) {
        let label: String =
            i18n::text(lang, &Msg::Terminal(TerminalMsg::WhatsNewAllChanges)).into();
        let (rect, response) = ui
            .horizontal(|ui| {
                ui.add_space(GROUP_INDENT);
                text_link(ui, &label, SECONDARY, theme)
            })
            .inner;
        self.note(Part::Release, rect);
        if response.clicked() {
            outcome.link = Some(release_url(&version.version));
        }
    }

    /// The line of `version`: a chevron, its number and its date, and when it is folded
    /// the number of changes of each kind. Whether it was clicked.
    fn version_line(
        &mut self,
        ui: &mut Ui,
        version: &Version,
        open: bool,
        lang: Lang,
        theme: &Theme,
        faces: &Faces,
    ) -> bool {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), VERSION_HEIGHT), Sense::click());
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        self.note(Part::Version, rect);
        let painter = ui.painter();
        if response.hovered() {
            painter.rect_filled(
                rect.shrink2(vec2(0.0, 3.0)),
                CornerRadius::same(RADIUS),
                theme.hover,
            );
        }
        let center = pos2(rect.left() + 15.0, rect.center().y);
        let points = if open {
            chevron_down(center, 4.0)
        } else {
            chevron(center, 4.0, Side::Right)
        };
        painter.add(Shape::line(points, Stroke::new(1.6, theme.muted)));

        let size = theme::heading(3).text;
        let name = painter.layout_no_wrap(
            version.version.clone(),
            faces.font(size.size, true, false),
            theme.heading,
        );
        let name_pos = pos2(rect.left() + 32.0, rect.center().y - name.size().y / 2.0);
        let date = painter.layout_no_wrap(
            i18n::format_date(lang, &version.date),
            egui::FontId::proportional(theme::SMALL.size),
            theme.muted,
        );
        let date_pos = pos2(
            name_pos.x + name.size().x + 12.0,
            rect.center().y - date.size().y / 2.0,
        );
        let text_end = date_pos.x + date.size().x;
        self.note(Part::Date, Rect::from_min_size(date_pos, date.size()));
        painter.galley(name_pos, name, theme.heading);
        painter.galley(date_pos, date, theme.muted);

        if !open {
            self.counts(ui, version, rect, text_end + 12.0, theme, faces);
        }
        response.clicked()
    }

    /// On the right of the folded line `rect` of `version`, from `left`: a small badge
    /// and the number of changes for each kind it has, as many as fit.
    fn counts(
        &mut self,
        ui: &Ui,
        version: &Version,
        rect: Rect,
        left: f32,
        theme: &Theme,
        faces: &Faces,
    ) {
        let painter = ui.painter();
        let mut items: Vec<(ChangeType, Arc<egui::Galley>)> = ChangeType::ALL
            .into_iter()
            .filter_map(|kind| {
                let count = version.of_type(kind).count();
                (count > 0).then(|| {
                    let galley = painter.layout_no_wrap(
                        count.to_string(),
                        faces.font(theme::SMALL.size, true, false),
                        theme.muted,
                    );
                    (kind, galley)
                })
            })
            .collect();
        let width = |items: &[(ChangeType, Arc<egui::Galley>)]| -> f32 {
            items
                .iter()
                .map(|(_, galley)| SMALL_BADGE + 4.0 + galley.size().x)
                .sum::<f32>()
                + 12.0 * items.len().saturating_sub(1) as f32
        };
        let right = rect.right() - 12.0;
        while !items.is_empty() && right - width(&items) < left {
            items.pop();
        }
        let mut x = right - width(&items);
        for (kind, galley) in items {
            let center = pos2(x + SMALL_BADGE / 2.0, rect.center().y);
            self.note(
                Part::Count,
                Rect::from_center_size(center, Vec2::splat(SMALL_BADGE)),
            );
            badge(ui, center, SMALL_BADGE, kind, theme);
            x += SMALL_BADGE + 4.0;
            let pos = pos2(x, rect.center().y - galley.size().y / 2.0);
            x += galley.size().x + 12.0;
            painter.galley(pos, galley, theme.muted);
        }
    }

    /// The group of the `entries` of `version` of `kind`: its badge and title, then the
    /// entries; the breaking changes on a tinted banner with a solid edge, a long list
    /// of fixes folded to its count.
    #[expect(
        clippy::too_many_arguments,
        reason = "the parts of one group, kept apart to be borrowed"
    )]
    fn group(
        &mut self,
        ui: &mut Ui,
        version: &Version,
        kind: ChangeType,
        entries: &[&Entry],
        lang: Lang,
        theme: &Theme,
        faces: &Faces,
        hovered: &mut Option<(String, usize)>,
        outcome: &mut Outcome,
    ) {
        let hue = kind_color(kind, theme);
        let breaking = kind == ChangeType::Breaking;
        let foldable = kind == ChangeType::Fix && entries.len() > FOLD_AFTER;
        let folded = foldable && !self.fixes.contains(&version.version);
        let fill = if breaking {
            hue.gamma_multiply(0.12)
        } else {
            Color32::TRANSPARENT
        };
        let margin = if breaking {
            Margin {
                left: GROUP_MARGIN,
                right: 12,
                top: 10,
                bottom: 12,
            }
        } else {
            Margin {
                left: GROUP_MARGIN,
                right: 12,
                top: 0,
                bottom: 0,
            }
        };
        let framed = Frame::new()
            .fill(fill)
            .corner_radius(CornerRadius::same(RADIUS))
            .inner_margin(margin)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let toggled = self.group_header(
                    ui,
                    kind,
                    entries.len(),
                    foldable.then_some(folded),
                    lang,
                    theme,
                    faces,
                );
                if toggled && !self.fixes.remove(&version.version) {
                    self.fixes.insert(version.version.clone());
                }
                if folded {
                    return;
                }
                let (size, color) = if kind == ChangeType::Feature {
                    (BODY, theme.text)
                } else {
                    (SECONDARY, theme.text)
                };
                for entry in entries {
                    ui.add_space(ENTRY_GAP);
                    self.entry(
                        ui, entry, kind, size, color, lang, theme, faces, hovered, outcome,
                    );
                }
            });
        let rect = framed.response.rect;
        self.note(Part::Group, rect);
        if breaking {
            let radius = CornerRadius {
                nw: RADIUS,
                sw: RADIUS,
                ne: 0,
                se: 0,
            };
            let edge = Rect::from_min_max(rect.min, pos2(rect.left() + EDGE, rect.bottom()));
            ui.painter().rect_filled(edge, radius, hue);
        }
    }

    /// The header of a group: its badge, its title and, for a group that folds, a chevron
    /// on its right (`Some(folded)`). Whether the header of a group that folds was
    /// clicked.
    #[expect(
        clippy::too_many_arguments,
        reason = "the parts of one header, kept apart to be borrowed"
    )]
    fn group_header(
        &mut self,
        ui: &mut Ui,
        kind: ChangeType,
        count: usize,
        folded: Option<bool>,
        lang: Lang,
        theme: &Theme,
        faces: &Faces,
    ) -> bool {
        let width = ui.available_width();
        let height = BADGE + 6.0;
        let (rect, response) = ui.allocate_exact_size(
            vec2(width, height),
            if folded.is_some() {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let response = if folded.is_some() {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        };
        let painter = ui.painter();
        if folded.is_some() && response.hovered() {
            painter.rect_filled(rect, CornerRadius::same(RADIUS), theme.hover);
        }
        let center = pos2(rect.left() + BADGE / 2.0, rect.center().y);
        self.note(
            Part::Badge,
            Rect::from_center_size(center, Vec2::splat(BADGE)),
        );
        badge(ui, center, BADGE, kind, theme);
        let msg = match folded {
            Some(true) => Msg::Terminal(TerminalMsg::FixesCount { count }),
            _ => Msg::Terminal(TerminalMsg::ChangeGroup(kind)),
        };
        let room = (width - BADGE - BADGE_GAP - if folded.is_some() { 28.0 } else { 0.0 }).max(0.0);
        let galley = ui.painter().layout(
            i18n::text(lang, &msg).into(),
            faces.font(BODY.size, true, false),
            theme.heading,
            room,
        );
        let pos = pos2(
            rect.left() + BADGE + BADGE_GAP,
            rect.center().y - galley.size().y / 2.0,
        );
        self.note(Part::GroupTitle, Rect::from_min_size(pos, galley.size()));
        ui.painter().galley(pos, galley, theme.heading);
        if let Some(folded) = folded {
            let mark = pos2(rect.right() - 14.0, rect.center().y);
            let points = if folded {
                chevron(mark, 4.0, Side::Right)
            } else {
                chevron_down(mark, 4.0)
            };
            ui.painter()
                .add(Shape::line(points, Stroke::new(1.6, theme.muted)));
        }
        folded.is_some() && response.clicked()
    }

    /// An entry of a group: a dot under the badge, its text, and "Learn more" under it
    /// when it has a page of the guide.
    #[expect(
        clippy::too_many_arguments,
        reason = "the parts of one entry, kept apart to be borrowed"
    )]
    fn entry(
        &mut self,
        ui: &mut Ui,
        entry: &Entry,
        kind: ChangeType,
        size: TextSize,
        color: Color32,
        lang: Lang,
        theme: &Theme,
        faces: &Faces,
        hovered: &mut Option<(String, usize)>,
        outcome: &mut Outcome,
    ) {
        let text = entry.text(lang);
        let document = self
            .documents
            .entry(text.to_owned())
            .or_insert_with(|| Arc::new(Document::parse(text)))
            .clone();
        let under_mouse = self
            .hovered
            .as_ref()
            .filter(|(entry_text, _)| entry_text == text)
            .map(|(_, link)| *link);
        let view = View {
            doc: &document,
            theme,
            faces,
            found: &[],
            active: None,
            hovered: under_mouse,
            copy: "",
        };
        let indent = BADGE + BADGE_GAP;
        let column = Rect::from_min_size(
            ui.cursor().min + vec2(indent, 0.0),
            vec2((ui.available_width() - indent).max(0.0), f32::INFINITY),
        );
        let top = ui.cursor().min;
        let mut drawn = ViewOutcome::default();
        let mut learn = None;
        let inner = ui.scope_builder(UiBuilder::new().max_rect(column), |ui| {
            let text_rect = view.paragraph(ui, size, color, &mut drawn);
            if let Some(guide) = &entry.guide {
                ui.add_space(3.0);
                let label: String =
                    i18n::text(lang, &Msg::Terminal(TerminalMsg::HelpLearnMore)).into();
                let (rect, response) = text_link(ui, &label, size, theme);
                learn = Some((rect, response.clicked().then(|| guide.clone())));
            }
            text_rect
        });
        if let Some(rect) = inner.inner {
            self.note(Part::Entry, rect);
        }
        if let Some((rect, clicked)) = learn {
            self.note(Part::Learn, rect);
            if let Some(guide) = clicked {
                outcome.link = Some(guide);
            }
        }
        // The dot sits under the badge, on the middle of the first line.
        ui.painter().circle_filled(
            pos2(top.x + BADGE / 2.0, top.y + size.line / 2.0),
            2.0,
            kind_color(kind, theme),
        );
        if let Some(url) = drawn.clicked {
            outcome.link = Some(url);
        }
        if let Some(link) = drawn.hovered {
            *hovered = Some((text.to_owned(), link));
        }
    }
}

/// The version of `journal` the running `current` version is: the newest not above it,
/// or the newest of all when `current` is older than the whole journal.
fn current_version<'a>(journal: &'a [Version], current: &SemVer) -> Option<&'a Version> {
    let current = changelog::release_part(current);
    journal
        .iter()
        .find(|version| version.number().is_some_and(|number| number <= current))
        .or_else(|| journal.first())
}

/// The page of the release of `version` on GitHub.
fn release_url(version: &str) -> String {
    format!(
        "{}/releases/tag/v{version}",
        env!("CARGO_PKG_REPOSITORY").trim_end_matches('/')
    )
}

/// A link written `text` at `size`, in the accent color, underlined under the mouse, with
/// a chevron after it; its rectangle and its response.
fn text_link(ui: &mut Ui, text: &str, size: TextSize, theme: &Theme) -> (Rect, egui::Response) {
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        egui::FontId::proportional(size.size),
        theme.accent,
    );
    let chevron_room = 14.0;
    let (rect, response) = ui.allocate_exact_size(
        vec2(galley.size().x + chevron_room, size.line),
        Sense::click(),
    );
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let color = if response.hovered() {
        theme.accent_hover
    } else {
        theme.accent
    };
    let pos = pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
    if response.hovered() {
        ui.painter().hline(
            rect.left()..=(rect.left() + galley.size().x),
            pos.y + galley.size().y,
            Stroke::new(1.0, color),
        );
    }
    let end = rect.left() + galley.size().x;
    ui.painter()
        .galley_with_override_text_color(pos, galley, color);
    ui.painter().add(Shape::line(
        chevron(pos2(end + 8.0, rect.center().y), 3.5, Side::Right),
        Stroke::new(1.4, color),
    ));
    (rect, response)
}

#[cfg(test)]
mod tests;
