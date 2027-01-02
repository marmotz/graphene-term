//! Keeping a session up to date: configuration, font size, animations, cursor blink and title.

use std::time::Instant;

use crate::config::{Config, MAX_FONT_SIZE, MIN_FONT_SIZE};
use crate::easter_eggs::special_days;
use crate::i18n::Lang;
use crate::input::keybindings::Keybindings;
use crate::renderer::banner::Banner;
use crate::renderer::chrome::pane_bar;
use crate::renderer::{self, FaceSetId, UiFont, graphics};
use crate::state::history::writer::History;
use crate::terminal::PaneId;
use crate::terminal::layout::GridLayout;
use crate::terminal::pane;
use crate::terminal::progress::{self, Progress, ProgressState, ProgressView};
use crate::theme::palette::Palette;
use crate::timeline::shell_integration;
use crate::workspace::ProgressSource;

#[cfg(target_os = "macos")]
use super::application::window_transparent;
use super::application::{earliest, font_changed, font_options};
use super::{DEFAULT_TITLE, Session};

impl Session {
    /// Lays out every tab, hidden ones included, so each shell keeps a correct size;
    /// only panes whose cell count or cell size changed resize their shell. Each grid
    /// fills the pane under its title bar, with the cells of the pane's own font size;
    /// the space is shared between the panes in cells of the configured size. The hidden
    /// panes of a zoomed tab keep their last size. tmux sizes its own panes: it is told
    /// the room there is.
    pub(super) fn relayout(&mut self) {
        let geometry = self.geometry();
        let metrics = self.ui_metrics(UiFont::Chrome);
        let padding = self.padding * self.window.scale_factor() as f32;
        self.measure_tmux_cells();
        for index in 0..self.workspace.tabs().len() {
            let layout = self.workspace.layout(index, self.tab_geometry(index));
            let height = pane_bar::height_in(&layout, metrics);
            for (id, rect) in layout.panes {
                let (_, content) = pane_bar::split(rect, height);
                let imposed = self.workspace.tabs()[index].tmux_size(id);
                let Some(font) = self.pane_font(id) else {
                    continue;
                };
                let cell = self.renderer.cell_size_at(font);
                if let Some(pane) = self.workspace.pane_mut(id) {
                    pane.resize(match imposed {
                        Some((columns, lines)) => GridLayout::exact(content, cell, columns, lines),
                        None => GridLayout::new(content, cell, padding),
                    });
                }
            }
        }
        self.want_tmux_size(geometry);
        self.window.request_redraw();
    }

    /// Grid font of the pane `id`: the font of its profile, its zoom on top,
    /// at the scale of the window. The panes of tmux share the one of their session: their
    /// sizes are in cells of the same size.
    pub(super) fn pane_font(&mut self, id: PaneId) -> Option<renderer::GridFont> {
        let pane = self.workspace.pane(id)?;
        if pane.terminal.tmux_pane().is_some() {
            return Some(self.tmux_font(pane.font_offset));
        }
        let font = self
            .appearances
            .of_layers(&pane.rule_profiles, pane.profile.as_deref())
            .font;
        let enlargement = self.text_enlargement();
        Some(renderer::GridFont {
            faces: self.renderer.face_set(font.faces()),
            size: grid_size(
                font.base_size(self.font_size),
                pane.font_offset,
                enlargement,
                self.window.scale_factor() as f32,
            ),
        })
    }

    /// Grid font of the panes of a tmux session, `offset` points from the configured size.
    fn tmux_font(&self, offset: f32) -> renderer::GridFont {
        renderer::GridFont {
            faces: FaceSetId::CONFIGURED,
            size: grid_size(
                self.font_size,
                offset,
                self.text_enlargement(),
                self.window.scale_factor() as f32,
            ),
        }
    }

    /// Measures the cells the tabs of each tmux session are laid out with.
    pub(super) fn measure_tmux_cells(&mut self) {
        let offsets: Vec<_> = self
            .workspace
            .panes()
            .filter_map(|(id, pane)| Some((id, pane.tmux.as_ref()?.font_offset)))
            .collect();
        for (id, offset) in offsets {
            let font = self.tmux_font(offset);
            let cell = self.renderer.cell_size_at(font);
            if let Some(session) = self
                .workspace
                .pane_mut(id)
                .and_then(|pane| pane.tmux.as_mut())
            {
                session.cell = Some(cell);
            }
        }
    }

    /// Size in points of the pane `id` before its zoom: that of its profile, else
    /// `font.size`.
    pub(super) fn base_font_size(&self, id: PaneId) -> f32 {
        if self.workspace.is_tmux_pane(id) {
            return self.font_size;
        }
        let (rules, profile) = self.workspace.pane(id).map_or((&[][..], None), |pane| {
            (&pane.rule_profiles[..], pane.profile.as_deref())
        });
        self.appearances
            .of_layers(rules, profile)
            .font
            .base_size(self.font_size)
    }

    /// Sets the font offset of the pane `id` and lays the panes out again for it. It is the
    /// one of every pane of its session when it is one of tmux, which is then told the room
    /// there is in cells of the new size.
    pub(super) fn set_pane_font_offset(&mut self, id: PaneId, offset: f32) {
        if let Some(control) = self.workspace.tmux_control_of(id) {
            if self.set_tmux_font_offset(control, offset) {
                self.relayout();
            }
            return;
        }
        let Some(pane) = self.workspace.pane_mut(id) else {
            return;
        };
        if pane.font_offset == offset {
            return;
        }
        pane.font_offset = offset;
        self.relayout();
    }

    /// Gives every pane, in every tab, the configured font size.
    pub(super) fn reset_all_pane_fonts(&mut self) {
        let changed: Vec<PaneId> = self
            .workspace
            .panes()
            .filter(|(_, pane)| {
                let session = pane.tmux.as_ref();
                pane.font_offset != 0.0 || session.is_some_and(|session| session.font_offset != 0.0)
            })
            .map(|(id, _)| id)
            .collect();
        if changed.is_empty() {
            return;
        }
        for id in changed {
            if let Some(pane) = self.workspace.pane_mut(id) {
                pane.font_offset = 0.0;
                if let Some(session) = &mut pane.tmux {
                    session.font_offset = 0.0;
                }
            }
        }
        self.relayout();
    }

    /// Moves the font size of the active pane by `steps` points.
    pub(super) fn step_active_pane_font(&mut self, steps: f32) {
        if let Some(id) = self.workspace.active_pane_id() {
            self.step_pane_font(id, steps);
        }
    }

    /// Moves the font size of the pane `id` by `steps` points, within the allowed sizes.
    pub(super) fn step_pane_font(&mut self, id: PaneId, steps: f32) {
        let Some(offset) = self.workspace.pane(id).map(|pane| pane.font_offset) else {
            return;
        };
        let offset = pane::stepped_font_offset(self.base_font_size(id), offset, steps);
        self.set_pane_font_offset(id, offset);
    }

    /// Shows `palette` until the next reload: the live preview of the theme being
    /// edited in the settings window.
    pub(super) fn preview_palette(&mut self, palette: &Palette) {
        palette.clone_into(&mut self.palette);
        self.appearances.reset(palette.clone());
        if let Some(layer) = &self.egui {
            layer.recolor(palette);
        }
        self.window.request_redraw();
    }

    /// Gives the triggers to the panes that do not have the current set, the new ones
    /// included.
    pub(super) fn sync_triggers(&self) {
        let generation = self.triggers.generation();
        for (_, pane) in self.workspace.panes() {
            if pane.trigger_generation.replace(generation) != generation {
                pane::lock(&pane.terminal.timeline).set_triggers(self.triggers.clone());
            }
        }
    }

    /// Gives the panes which do not have it where to record their blocks, the new ones
    /// included.
    pub(super) fn sync_history(&self, history: &History) {
        for (_, pane) in self.workspace.panes() {
            if !pane.records_history.replace(true) {
                pane::lock(&pane.terminal.timeline).set_history(history.sink());
            }
        }
    }

    /// Gives what the header bars show, the failure explanations and whether standard
    /// marks cut blocks to the panes which
    /// do not have them, the new ones included. Returns whether one changed.
    pub(super) fn sync_bars(&self) -> bool {
        let mut changed = false;
        let explanations = self.tips.enabled().then_some(self.lang);
        for (_, pane) in self.workspace.panes() {
            if pane.explanations.replace(explanations) != explanations {
                pane::lock(&pane.terminal.timeline).set_explanations(explanations);
                changed = true;
            }
            if pane.standard_marks.replace(self.standard_marks) != self.standard_marks {
                pane::lock(&pane.terminal.timeline).set_standard_marks(self.standard_marks);
            }
            if pane.bar.replace(self.blocks) != self.blocks {
                pane::lock(&pane.terminal.timeline).set_bar(self.blocks);
                changed = true;
            }
        }
        changed
    }

    /// Applies a reloaded configuration, `old` being the one applied so far. The window
    /// size and startup mode only affect the windows created afterwards.
    pub(super) fn apply_config(
        &mut self,
        old: &Config,
        new: &Config,
        palette: &Palette,
        banner: Option<Banner>,
    ) {
        let term_config = new.term_config();
        for (_, pane) in self.workspace.panes_mut() {
            // Lock order: `term`, then `timeline`.
            let mut term = pane.terminal.term.lock();
            term.set_options(term_config.clone());
            pane::lock(&pane.terminal.timeline).set_scrollback(new.scrollback_lines);
            drop(term);
            pane.terminal.sync_keep();
        }
        self.term_config = term_config;

        // Each pane keeps its offset from the configured size.
        let font_size = new.font.size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
        if font_changed(&old.font, &new.font) {
            self.font_size = font_size;
            let scale = self.window.scale_factor() as f32;
            self.renderer
                .set_font(&font_options(&new.font), self.font_size * scale);
            if let Some(layer) = &self.egui {
                layer.set_fonts(self.renderer.font_database(), self.renderer.grid_family());
            }
        } else if font_size != self.font_size {
            self.apply_font_size(font_size);
        }
        self.padding = new.window.padding;
        self.renderer
            .set_background_opacity(new.window.background_opacity);
        #[cfg(target_os = "macos")]
        self.window
            .set_transparent(window_transparent(new.window.background_opacity, true));
        self.palette = palette.clone();
        // Profiles and theme files are read again too.
        self.appearances.reset(palette.clone());
        if let Some(layer) = &self.egui {
            layer.recolor(palette);
        }
        // A menu still pointing at a theme previews it again over the new colors.
        self.menu_theme = None;
        self.theme = new.theme.clone();
        // The ids of the modes follow the table: the active one is found again by name.
        let keybindings = Keybindings::for_window(new);
        if self.keys.reload(&self.keybindings, &keybindings) {
            self.window.request_redraw();
        }
        self.keybindings = keybindings;
        self.sequence_timeout_ms = new.keyboard.sequence_timeout_ms;
        self.key_hints_delay_ms = new.keyboard.key_hints_delay_ms;
        self.snippets = new.snippets.clone();
        self.lang = new.language.resolve(Lang::detect);
        self.apply_assistant_config(&new.ai);
        self.triggers = self.triggers.updated(&new.triggers, self.lang);
        self.sync_triggers();
        self.blocks = new.blocks;
        self.standard_marks = new.standard_marks;
        shell_integration::set_subshells(new.subshell_integration);
        self.sync_bars();
        self.notifications = new.notifications.clone();
        self.presentation_config = new.presentation;
        self.apply_masking(old.secrets != new.secrets);
        self.apply_notification_mute();
        self.tab_position = new.tab_position.into();
        self.tab_icons = new.tab_icons;
        self.default_profile.clone_from(&new.profiles.default);
        self.rules.clone_from(&new.profiles.rules);
        self.reapply_rules();
        if old.keyboard.ime != new.keyboard.ime {
            self.set_ime_allowed(new.keyboard.ime);
        }
        self.workspace.set_progress_shown(new.window.progress);
        self.on_close = new.window.on_close;
        self.program_write = new.clipboard.program_write;
        self.confirm_paste = new.clipboard.confirm_paste;
        self.ssh = new.ssh.clone();
        self.tips.set_enabled(new.help.tips);
        self.links.clone_from(&new.links);
        self.hints.config.clone_from(&new.hints);
        self.update_hover(true);
        self.banners.config = banner;
        // A changed cursor style shows at once, visible.
        self.reset_blink();
        self.relayout();
    }

    /// Sets the configured font size (each pane keeps its offset from it) and the UI
    /// scale, then lays the panes out again.
    pub(super) fn apply_font_size(&mut self, font_size: f32) {
        self.font_size = font_size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
        let scale = self.window.scale_factor() as f32;
        self.renderer.set_font_size(self.font_size * scale);
        self.renderer.set_ui_scale(scale);
        self.relayout();
    }

    /// Applies what the panes asked for since the last call: a redraw when one of the
    /// visible ones changed, their text for the primary selection.
    /// Shows the due frames of the animated images of the shown panes, and requests a
    /// redraw when one changed. Returns when the next frame is due, `None` when no
    /// shown pane plays an animation.
    pub(super) fn animate(&mut self, now: Instant) -> Option<Instant> {
        let shown = self.workspace.active_tab().cloned();
        let mut advanced = Vec::new();
        let mut deadline = None;
        for (id, pane) in self.workspace.panes() {
            if !shown.as_ref().is_some_and(|tab| tab.shows(id)) {
                continue;
            }
            let mut images = graphics::lock(&pane.terminal.images);
            if images.advance(now) {
                advanced.push(id);
            }
            deadline = earliest(deadline, images.next_frame_deadline(now));
        }
        if !advanced.is_empty() {
            for id in advanced {
                self.workspace.touch(id);
            }
            self.window.request_redraw();
        }
        deadline
    }

    /// Requests a redraw while a fold chevron of a shown pane is animated. Returns when
    /// its next frame is due, `None` when no chevron is animated.
    pub(super) fn fold_animate(&mut self, now: Instant) -> Option<Instant> {
        let shown = self.workspace.active_tab().cloned();
        let deadline = self
            .workspace
            .panes()
            .filter(|(id, _)| shown.as_ref().is_some_and(|tab| tab.shows(*id)))
            .filter_map(|(_, pane)| pane.fold_animations.borrow().deadline(now))
            .min();
        if deadline.is_some() {
            self.window.request_redraw();
        }
        deadline
    }

    /// Drops the progress of the panes that reported none for too long, and requests a
    /// redraw for them, then for every frame while an indeterminate progress is on
    /// screen. Returns the earliest of the next expiry and the next animation frame,
    /// `None` without any progress.
    pub(super) fn progress_tick(&mut self, now: Instant) -> Option<Instant> {
        let mut expired = Vec::new();
        let mut deadline = None;
        let mut animated = false;
        for (id, pane) in self.workspace.panes_mut() {
            if pane.expire_progress(now) {
                expired.push(id);
            }
        }
        for (id, pane) in self.workspace.panes() {
            let Some(progress) = pane.progress() else {
                continue;
            };
            deadline = earliest(deadline, Some(progress.expires_at()));
            animated |= progress.state == ProgressState::Indeterminate
                && self.workspace.progress_on_screen(id);
        }
        let redraw = expired
            .iter()
            .any(|&id| self.workspace.progress_on_screen(id));
        for id in expired {
            self.workspace.touch(id);
        }
        if animated {
            deadline = earliest(deadline, Some(now + progress::INDETERMINATE_FRAME));
        }
        if redraw || animated {
            self.window.request_redraw();
        }
        deadline
    }

    /// Hands the progress of the active tab to the taskbar, after each round of events:
    /// a report, an expiry, a change of tab or of active pane, or the `[window]
    /// progress` setting turned off. Only a change reaches the desktop.
    pub(super) fn sync_taskbar(&mut self) {
        let progress = self.workspace.tab_progress(self.workspace.active_index());
        // Colors first: a backend drawing its own bar needs them for the first progress.
        self.taskbar.set_colors(self.progress_colors());
        self.taskbar.set_progress(progress);
    }

    /// `progress` as drawn in the frame at `now`.
    pub(super) fn progress_view(&self, progress: Progress, now: Instant) -> ProgressView {
        ProgressView::new(progress, now.saturating_duration_since(self.progress_epoch))
    }

    /// At the next local midnight, computes the special day again, updates the window
    /// title and redraws, as the start times of the header bars gain their date. Returns the next midnight, `None` if the local time is unknown.
    pub(super) fn special_day_tick(&mut self, now: Instant) -> Option<Instant> {
        let midnight = self.midnight?;
        if now < midnight {
            return Some(midnight);
        }
        self.today = special_days::today();
        self.refresh_title();
        self.window.request_redraw();
        self.midnight = special_days::until_midnight().map(|left| now + left);
        self.midnight
    }

    /// Requests a redraw when the live duration of a header bar on screen reaches its
    /// next second. Returns when the one after is due, `None` while no such bar is
    /// shown.
    pub(super) fn stopwatch_tick(&mut self, now: Instant) -> Option<Instant> {
        // Nothing to refresh in a hidden window.
        if self.window.is_visible() == Some(false) {
            return None;
        }
        let shown = self.workspace.active_tab()?;
        let mut due = false;
        let mut deadline = None;
        for (id, pane) in self.workspace.panes() {
            let Some(watch) = pane.stopwatch.get().filter(|_| shown.shows(id)) else {
                continue;
            };
            due |= watch.is_due(now);
            deadline = earliest(deadline, Some(watch.next_second(now)));
        }
        if due {
            self.window.request_redraw();
        }
        deadline
    }

    /// Requests a redraw while the honeycomb is shown, and once more when it ends to
    /// clear it. Returns when its next frame is due, `None` when it is not shown.
    pub(super) fn honeycomb_tick(&mut self, now: Instant) -> Option<Instant> {
        let deadline = self.honeycomb?.deadline(now);
        if deadline.is_none() {
            self.honeycomb = None;
        }
        self.window.request_redraw();
        deadline
    }

    /// Updates the blink phase of the active pane's cursor, and requests a redraw when
    /// it toggled. Returns when the next toggle is due, `None` while the cursor does not
    /// blink: its style does not ask for it, or the window does not have the focus.
    pub(super) fn blink(&mut self, now: Instant) -> Option<Instant> {
        let blinking = self.focused
            && self.workspace.active_pane().is_some_and(|pane| {
                // `fade` is a blink: it makes a steady cursor blink too.
                self.effects.fades(self.focused)
                    || pane.terminal.term.lock().cursor_style().blinking
            });
        let (changed, deadline) = self.cursor_blink.update(now, blinking);
        if changed {
            self.window.request_redraw();
        }
        deadline
    }

    /// Shows the cursor for a full blink interval: typing or pasting never hides it.
    pub(super) fn reset_blink(&mut self) {
        let now = Instant::now();
        let animates = self.effects.typed(now);
        if self.cursor_blink.reset(now) || animates {
            self.window.request_redraw();
        }
    }

    /// Requests a redraw for each frame of the cursor effect's animation. Returns when
    /// the next one is due, `None` at rest.
    pub(super) fn effects_tick(&mut self, now: Instant) -> Option<Instant> {
        let interval = self.renderer.frame_interval();
        let (redraw, deadline) = self.effects.tick(now, self.focused, interval);
        if redraw {
            self.window.request_redraw();
        }
        deadline
    }

    pub(super) fn flush_panes(&mut self) {
        let shown = self.workspace.active_tab().cloned();
        let mut redraw = false;
        let mut changed = Vec::new();
        let mut primary = Vec::new();
        for (id, pane) in self.workspace.panes() {
            if pane.take_redraw() {
                changed.push(id);
                redraw |= shown.as_ref().is_some_and(|tab| tab.shows(id));
            }
            if pane.has_primary() {
                primary.push(id);
            }
        }
        for id in changed {
            self.workspace.touch(id);
        }
        let primary = primary
            .into_iter()
            .filter_map(|id| self.workspace.pane_mut(id)?.take_primary())
            .last();
        if redraw {
            self.window.request_redraw();
        }
        if let Some(text) = primary {
            self.set_primary(text);
        }
    }

    /// Gives up the wait of every `SelectAll` whose cursor did not move in time (it was
    /// already at the start of the command). Returns the next such deadline.
    pub(super) fn select_all_tick(&mut self, now: Instant) -> Option<Instant> {
        let waiting: Vec<_> = self
            .workspace
            .panes()
            .filter_map(|(id, pane)| Some((id, pane.select_all_deadline()?)))
            .collect();
        let mut next = None;
        for (id, deadline) in waiting {
            if deadline > now {
                next = earliest(next, Some(deadline));
            } else if let Some(pane) = self.workspace.pane_mut(id) {
                next = earliest(next, pane.advance_select_all(now));
            }
        }
        next
    }

    /// Sets the window title to the shown tab's title, when it changed.
    pub(super) fn refresh_title(&mut self) {
        let title = self
            .workspace
            .tab_title(self.workspace.active_index())
            .unwrap_or_else(|| DEFAULT_TITLE.to_owned());
        let title = special_days::titled(self.today.as_ref(), &self.masked(&title));
        if title != self.window_title {
            self.window.set_title(&title);
            self.window_title = title;
        }
    }
}

/// Physical font size of the grid of a pane `offset` points away from the configured
/// size `base`, `enlargement` times as large (1.0 outside the presentation mode) within
/// the largest size, at the UI `scale`.
pub(super) fn grid_size(
    base: f32,
    offset: f32,
    enlargement: f32,
    scale: f32,
) -> renderer::GridSize {
    let size = (pane::pane_font_size(base, offset) * enlargement).min(MAX_FONT_SIZE);
    renderer::GridSize::new(size * scale)
}

#[cfg(test)]
mod tests;
