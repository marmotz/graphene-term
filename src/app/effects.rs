//! Effects of a window: where their shaders come from, when they paint, and when they
//! need their next frame.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use alacritty_terminal::vte::ansi::CursorShape;

use crate::config::{BuiltinEffect, ConfigError, ConfigErrorKind, EffectSource, EffectsConfig};
use crate::i18n::{ConfigMsg, Lang};
use crate::renderer::Renderer;
use crate::renderer::effects::{Animation, EffectClock, EffectFrame, ShaderEffect, ShaderError};
use crate::snippets::discovery::expand_home;
use crate::terminal::layout::Rect;

/// The cursor of the active pane, as an effect sees it.
#[derive(Debug, Clone, Copy)]
pub(super) struct EffectCursor {
    /// Rectangle of the pane, in window pixels.
    pub zone: Rect,
    /// Cell of the cursor, in window pixels.
    pub rect: [f32; 4],
    pub color: [f32; 4],
    /// Card of the live block, `None` outside any block.
    pub block: Option<[f32; 4]>,
    pub shape: CursorShape,
    /// Whether the cursor blink is in its shown phase.
    pub visible: bool,
}

/// One of the two places an effect goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Slot {
    Cursor,
    Window,
}

impl Slot {
    /// Configuration key of the slot, for the errors about it.
    fn key(self) -> &'static str {
        match self {
            Self::Cursor => "effects.cursor",
            Self::Window => "effects.window",
        }
    }
}

/// Gives `renderer` the effect of `slot` read from `config`.
pub(super) fn apply(
    renderer: &mut Renderer,
    config: &EffectsConfig,
    slot: Slot,
    effect: Option<&ShaderEffect>,
) -> Result<(), ShaderError> {
    match slot {
        Slot::Cursor => renderer.set_cursor_effect(effect),
        Slot::Window => {
            renderer.set_window_scope(config.window_scope);
            renderer.set_window_effect(effect, config.window != EffectSource::Off)
        }
    }
}

/// The file of a user shader: `path` as written, relative to the configuration
/// directory `dir`, a leading `~` standing for `home`.
fn shader_file(path: &Path, dir: Option<&Path>, home: Option<&Path>) -> PathBuf {
    let path = expand_home(path, home);
    match dir {
        // Joining an absolute path replaces the directory.
        Some(dir) => dir.join(path),
        None => path,
    }
}

/// Configures `effects` and builds the shader of each slot with `compile`. A file that
/// cannot be read or compiled leaves its slot without effect, and the returned errors
/// are logged.
pub(super) fn load(
    effects: &mut Effects,
    config: &EffectsConfig,
    dir: Option<&Path>,
    now: Instant,
    mut compile: impl FnMut(Slot, Option<&ShaderEffect>) -> Result<(), ShaderError>,
) -> Vec<ConfigError> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let file = |source: &EffectSource| match source {
        EffectSource::File(path) => Some(shader_file(path, dir, home.as_deref())),
        EffectSource::Off | EffectSource::Builtin(_) => None,
    };
    let files = (file(&config.cursor), file(&config.window));
    let read = effects.configure(config, (files.0.as_deref(), files.1.as_deref()), now);
    let slots = [
        (Slot::Cursor, files.0, read.0),
        (Slot::Window, files.1, read.1),
    ];
    let mut errors = Vec::new();
    for (slot, file, read) in slots {
        let key = slot.key();
        let compiled = compile(slot, effects.effect(slot));
        let error = match (read, compiled) {
            (Err(error), _) => ConfigError {
                // Only a file is read.
                file: file.unwrap_or_default(),
                line: None,
                key: Some(key.to_owned()),
                kind: ConfigErrorKind::Read,
                detail: Box::new(ConfigMsg::CannotRead(error.to_string())),
            },
            (Ok(()), Err(error)) => {
                effects.disable(slot);
                log::debug!("{key}: {}", error.details);
                ConfigError {
                    // A built-in effect has no file of its own.
                    file: file.unwrap_or_else(|| PathBuf::from("built-in effect")),
                    line: error.line,
                    key: Some(key.to_owned()),
                    kind: ConfigErrorKind::InvalidValue,
                    detail: Box::new(ConfigMsg::EffectShader {
                        path: key.to_owned(),
                        message: error.message,
                    }),
                }
            }
            (Ok(()), Ok(())) => continue,
        };
        log::warn!("{}", error.text(Lang::EnUs));
        errors.push(error);
    }
    errors
}

/// The effect of `source`, reading a user shader from `file`.
fn source_effect(
    source: &EffectSource,
    file: Option<&Path>,
) -> (Option<ShaderEffect>, std::io::Result<()>) {
    match (source, file) {
        (EffectSource::Builtin(effect), _) => (Some(ShaderEffect::Builtin(*effect)), Ok(())),
        (EffectSource::File(_), Some(file)) => match std::fs::read_to_string(file) {
            Ok(source) => (Some(ShaderEffect::User(source)), Ok(())),
            Err(error) => (None, Err(error)),
        },
        (EffectSource::Off | EffectSource::File(_), _) => (None, Ok(())),
    }
}

pub(super) struct Effects {
    effect: Option<ShaderEffect>,
    window: Option<ShaderEffect>,
    /// Whether the last frame had a user window effect.
    painting_window: bool,
    /// Whether a user shader is redrawn continuously.
    animated: bool,
    /// Whether the last frame had the effect.
    painting: bool,
    reduced_motion: bool,
    clock: EffectClock,
    /// When the next frame of the running animation is due.
    next_frame: Option<Instant>,
}

impl Effects {
    /// Whether `effects.reduced_motion` is on.
    pub(super) fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    /// No effect, until [`load`] applies the configuration.
    pub(super) fn new(now: Instant) -> Self {
        Self {
            effect: None,
            window: None,
            painting_window: false,
            animated: false,
            painting: false,
            reduced_motion: false,
            clock: EffectClock::new(now),
            next_frame: None,
        }
    }

    /// Applies the configuration, reading the user shaders from `files`, those of the
    /// cursor and of the window. Another effect, or another source of its shader, starts
    /// from a fresh state.
    fn configure(
        &mut self,
        config: &EffectsConfig,
        files: (Option<&Path>, Option<&Path>),
        now: Instant,
    ) -> (std::io::Result<()>, std::io::Result<()>) {
        let (effect, read) = source_effect(&config.cursor, files.0);
        let (window, window_read) = source_effect(&config.window, files.1);
        if effect != self.effect || window != self.window {
            self.effect = effect;
            self.window = window;
            self.clock = EffectClock::new(now);
        }
        self.animated = config.animated;
        self.reduced_motion = config.reduced_motion;
        (read, window_read)
    }

    /// Drops an effect that does not compile.
    fn disable(&mut self, slot: Slot) {
        match slot {
            Slot::Cursor => self.effect = None,
            Slot::Window => self.window = None,
        }
    }

    /// Effect the renderer paints `slot` with.
    pub(super) fn effect(&self, slot: Slot) -> Option<&ShaderEffect> {
        match slot {
            Slot::Cursor => self.effect.as_ref(),
            Slot::Window => self.window.as_ref(),
        }
    }

    /// Whether the window slot holds a user shader, the only one that reads the clock
    /// and may be animated.
    fn user_window(&self) -> bool {
        matches!(self.window, Some(ShaderEffect::User(_)))
    }

    /// What a user window shader is told in the frame drawn at `now`, with whether
    /// animations are off; `None` without one.
    pub(super) fn window_frame(
        &mut self,
        now: Instant,
        focused: bool,
        cursor: Option<EffectCursor>,
    ) -> Option<(EffectFrame, bool)> {
        self.painting_window = self.user_window();
        if !self.painting_window {
            return None;
        }
        if let Some(cursor) = cursor {
            let animate = focused && !self.reduced_motion;
            let zone = cursor.zone;
            let area = [zone.x, zone.y, zone.width, zone.height];
            self.clock.observe(now, area, cursor.rect, animate);
        }
        let (time, cursor_changed, last_key) = self.clock.ages(now);
        let mut frame = EffectFrame {
            time,
            cursor_changed,
            last_key,
            opacity: 1.0,
            ..EffectFrame::default()
        };
        if let (Some(cursor), Some((rect, previous))) = (cursor, self.clock.cursor()) {
            let zone = cursor.zone;
            frame.zone = zone;
            frame.cursor = rect;
            frame.previous_cursor = previous;
            frame.color = cursor.color;
            frame.block = cursor
                .block
                .unwrap_or([zone.x, zone.y, zone.width, zone.height]);
            frame.shape = cursor.shape;
        }
        Some((frame, self.reduced_motion))
    }

    fn animation(&self) -> Option<Animation> {
        self.effect.as_ref().and_then(ShaderEffect::animation)
    }

    /// Whether the effect fades the cursor itself: its block then stays baked in the
    /// frame while the blink hides it.
    pub(super) fn fades(&self, focused: bool) -> bool {
        focused
            && !self.reduced_motion
            && self.effect == Some(ShaderEffect::Builtin(BuiltinEffect::Fade))
    }

    /// Whether the cursor effect draws the cursor itself, in place of the pane.
    #[cfg(test)]
    pub(super) fn draws_cursor(&self) -> bool {
        self.effect.as_ref().is_some_and(ShaderEffect::draws_cursor)
    }

    /// A key was typed or text pasted. Returns whether the effect reacts to it.
    pub(super) fn typed(&mut self, now: Instant) -> bool {
        self.clock.typed(now);
        // A key is an activity a user shader is redrawn for.
        !self.reduced_motion
            && (self.user_window() || matches!(self.effect, Some(ShaderEffect::User(_))))
    }

    /// What to paint over the frame drawn at `now`, `None` when nothing: no effect,
    /// no cursor shown, no focus or reduced motion.
    pub(super) fn frame(
        &mut self,
        now: Instant,
        focused: bool,
        cursor: Option<EffectCursor>,
    ) -> Option<EffectFrame> {
        self.painting = false;
        let effect = self.effect.as_ref()?;
        let animation = effect.animation()?;
        let cursor = cursor?;
        let zone = cursor.zone;
        let area = [zone.x, zone.y, zone.width, zone.height];
        let animate = focused && !self.reduced_motion;
        self.clock.observe(now, area, cursor.rect, animate);
        self.clock.blink(now, cursor.visible, animate);
        if !animate {
            return None;
        }
        let (rect, previous) = self.clock.cursor()?;
        let (time, cursor_changed, last_key) = self.clock.ages(now);
        self.painting = true;
        Some(EffectFrame {
            zone,
            cursor: rect,
            previous_cursor: previous,
            color: cursor.color,
            block: cursor.block.unwrap_or(area),
            shape: cursor.shape,
            opacity: self.clock.opacity(now, animation),
            time,
            cursor_changed,
            last_key,
        })
    }

    /// Returns whether a frame of the animation is due now, and when to wake up for the
    /// next one: every `interval` while it runs, once more to clear it when it ends,
    /// never at rest. An `animated` user shader runs as long as it is painted; a built-in
    /// window effect never does.
    pub(super) fn tick(
        &mut self,
        now: Instant,
        focused: bool,
        interval: Duration,
    ) -> (bool, Option<Instant>) {
        let running = focused
            && !self.reduced_motion
            && (self
                .animation()
                .is_some_and(|animation| self.clock.running(now, animation))
                || (self.animated
                    && ((self.painting && matches!(self.effect, Some(ShaderEffect::User(_))))
                        || self.painting_window)));
        match self.next_frame {
            Some(due) if now < due => (false, Some(due)),
            previous => {
                self.next_frame = running.then(|| now + interval);
                (running || previous.is_some(), self.next_frame)
            }
        }
    }
}

#[cfg(test)]
mod tests;
