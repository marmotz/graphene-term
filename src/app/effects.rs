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
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);
    const FRAME: Duration = Duration::from_millis(16);

    fn config(reduced_motion: bool) -> EffectsConfig {
        EffectsConfig {
            cursor: EffectSource::Builtin(BuiltinEffect::Glide),
            reduced_motion,
            ..EffectsConfig::default()
        }
    }

    fn configured(config: &EffectsConfig, now: Instant) -> Effects {
        let mut effects = Effects::new(now);
        let (cursor, window) = effects.configure(config, (None, None), now);
        cursor.unwrap();
        window.unwrap();
        effects
    }

    /// A temporary configuration directory, removed on drop.
    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("graphene-effects-{name}-{}", std::process::id()));
            std::fs::create_dir_all(dir.join("shaders")).unwrap();
            Self(dir)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            #[expect(clippy::let_underscore_must_use, reason = "cleanup of a test")]
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn user_config(animated: bool) -> EffectsConfig {
        EffectsConfig {
            cursor: EffectSource::File(PathBuf::from("shaders/glow.wgsl")),
            animated,
            ..EffectsConfig::default()
        }
    }

    fn load_ok(effects: &mut Effects, config: &EffectsConfig, dir: &Dir) -> Option<ConfigError> {
        load(effects, config, Some(&dir.0), Instant::now(), |_, _| Ok(()))
            .into_iter()
            .next()
    }

    #[test]
    fn only_the_effects_drawing_the_cursor_take_it_over() {
        let now = Instant::now();
        for (effect, draws) in [
            (BuiltinEffect::Glide, true),
            (BuiltinEffect::Fade, true),
            (BuiltinEffect::Crt, false),
        ] {
            let config = EffectsConfig {
                cursor: EffectSource::Builtin(effect),
                ..EffectsConfig::default()
            };
            assert_eq!(configured(&config, now).draws_cursor(), draws, "{effect:?}");
        }
        assert!(!configured(&EffectsConfig::default(), now).draws_cursor());
    }

    #[test]
    fn a_cursor_in_a_popup_is_painted_like_one_in_a_pane() {
        let now = Instant::now();
        let mut effects = configured(&config(false), now);
        let popup = |x: f32| EffectCursor {
            zone: Rect {
                x: 100.0,
                y: 80.0,
                width: 400.0,
                height: 200.0,
            },
            rect: [x, 150.0, 2.0, 16.0],
            color: [1.0; 4],
            block: None,
            shape: CursorShape::Beam,
            visible: true,
        };
        assert!(effects.frame(now, true, Some(popup(120.0))).is_some());
        // Typing in the popup is an activity of the effects.
        let later = now + MS * 10;
        effects.typed(later);
        let frame = effects.frame(later, true, Some(popup(130.0))).unwrap();
        assert_eq!(frame.zone, popup(0.0).zone);
        assert_eq!(frame.cursor, [130.0, 150.0, 2.0, 16.0]);
        assert_eq!(frame.previous_cursor, [120.0, 150.0, 2.0, 16.0]);
        // With the animations off, nothing is painted and the popup keeps its caret.
        let still = configured(&config(true), now).frame(now, true, Some(popup(120.0)));
        assert!(still.is_none());
    }

    #[test]
    fn shader_files_are_relative_to_the_configuration_directory() {
        let dir = Some(Path::new("/config"));
        let home = Some(Path::new("/home/user"));
        let file = |path: &str| shader_file(Path::new(path), dir, home);
        assert_eq!(file("shaders/a.wgsl"), Path::new("/config/shaders/a.wgsl"));
        assert_eq!(file("~/a.wgsl"), Path::new("/home/user/a.wgsl"));
        assert_eq!(file("/opt/a.wgsl"), Path::new("/opt/a.wgsl"));
    }

    #[test]
    fn a_missing_file_is_an_error_and_leaves_no_effect() {
        let dir = Dir::new("missing");
        let mut effects = Effects::new(Instant::now());
        let error = load_ok(&mut effects, &user_config(false), &dir).unwrap();
        assert_eq!(error.file, dir.0.join("shaders/glow.wgsl"));
        assert_eq!(error.key.as_deref(), Some("effects.cursor"));
        assert_eq!(error.kind, ConfigErrorKind::Read);
        assert_eq!(effects.effect(Slot::Cursor), None);
    }

    #[test]
    fn a_shader_error_is_reported_with_its_line_and_leaves_no_effect() {
        let dir = Dir::new("invalid");
        std::fs::write(dir.0.join("shaders/glow.wgsl"), "broken").unwrap();
        let mut effects = Effects::new(Instant::now());
        let error = load(
            &mut effects,
            &user_config(false),
            Some(&dir.0),
            Instant::now(),
            |slot, _| match slot {
                Slot::Cursor => Err(ShaderError {
                    line: Some(3),
                    message: "unexpected token".to_owned(),
                    details: String::new(),
                }),
                Slot::Window => Ok(()),
            },
        )
        .remove(0);
        assert_eq!(
            error.text(Lang::EnUs),
            "glow.wgsl:3: `effects.cursor`: invalid shader: unexpected token; no effect is used"
        );
        assert_eq!(effects.effect(Slot::Cursor), None);
    }

    #[test]
    fn a_changed_file_is_read_again() {
        let dir = Dir::new("reload");
        let file = dir.0.join("shaders/glow.wgsl");
        let mut effects = Effects::new(Instant::now());
        for source in ["first", "second"] {
            std::fs::write(&file, source).unwrap();
            assert_eq!(load_ok(&mut effects, &user_config(false), &dir), None);
            assert_eq!(
                effects.effect(Slot::Cursor),
                Some(&ShaderEffect::User(source.to_owned()))
            );
        }
    }

    #[test]
    fn a_user_shader_is_redrawn_with_the_activity_or_continuously() {
        let dir = Dir::new("animated");
        std::fs::write(dir.0.join("shaders/glow.wgsl"), "source").unwrap();
        let now = Instant::now();
        for animated in [false, true] {
            let mut effects = Effects::new(now);
            assert_eq!(load_ok(&mut effects, &user_config(animated), &dir), None);
            assert!(effects.typed(now));
            assert!(effects.frame(now, true, cursor(0.0)).is_some());
            let expected = if animated {
                (true, Some(now + FRAME))
            } else {
                (false, None)
            };
            assert_eq!(effects.tick(now, true, FRAME), expected);
            // Without focus, nothing is painted and nothing wakes up.
            let later = now + 20 * MS;
            assert_eq!(effects.frame(later, false, cursor(0.0)), None);
            assert_eq!(effects.tick(later, false, FRAME).1, None);
        }
    }

    fn window_config(window: EffectSource, animated: bool) -> EffectsConfig {
        EffectsConfig {
            window,
            animated,
            ..EffectsConfig::default()
        }
    }

    #[test]
    fn a_missing_window_shader_is_an_error_of_the_window_key() {
        let dir = Dir::new("window-missing");
        let mut effects = Effects::new(Instant::now());
        let file = EffectSource::File(PathBuf::from("shaders/none.wgsl"));
        let error = load_ok(&mut effects, &window_config(file, false), &dir).unwrap();
        assert_eq!(error.key.as_deref(), Some("effects.window"));
        assert_eq!(error.kind, ConfigErrorKind::Read);
        assert_eq!(effects.effect(Slot::Window), None);
    }

    #[test]
    fn an_animated_user_window_shader_runs_with_the_focus_only() {
        let dir = Dir::new("window-animated");
        std::fs::write(dir.0.join("shaders/glow.wgsl"), "source").unwrap();
        let file = EffectSource::File(PathBuf::from("shaders/glow.wgsl"));
        let now = Instant::now();
        for reduced_motion in [false, true] {
            let mut effects = Effects::new(now);
            let config = EffectsConfig {
                reduced_motion,
                ..window_config(file.clone(), true)
            };
            assert_eq!(load_ok(&mut effects, &config, &dir), None);
            let (frame, reduced) = effects.window_frame(now, true, cursor(80.0)).unwrap();
            assert_eq!((frame.cursor[0], reduced), (80.0, reduced_motion));
            assert_eq!(effects.tick(now, true, FRAME).0, !reduced_motion);
            let later = now + 20 * MS;
            assert_eq!(effects.tick(later, false, FRAME).1, None);
        }
    }

    #[test]
    fn crt_never_wakes_up() {
        let now = Instant::now();
        let crt = EffectSource::Builtin(BuiltinEffect::Crt);
        let mut effects = configured(&window_config(crt, true), now);
        assert_eq!(effects.window_frame(now, true, cursor(0.0)), None);
        assert_eq!(effects.tick(now, true, FRAME), (false, None));
        assert!(!effects.typed(now));
    }

    fn cursor(x: f32) -> Option<EffectCursor> {
        Some(EffectCursor {
            zone: Rect::from_size(800, 600),
            rect: [x, 0.0, 8.0, 16.0],
            color: [1.0; 4],
            block: None,
            shape: CursorShape::Block,
            visible: true,
        })
    }

    #[test]
    fn no_effect_paints_nothing_and_never_wakes() {
        let now = Instant::now();
        let mut effects = configured(&EffectsConfig::default(), now);
        assert_eq!(effects.frame(now, true, cursor(0.0)), None);
        assert_eq!(effects.frame(now, true, cursor(80.0)), None);
        assert_eq!(effects.tick(now, true, FRAME), (false, None));
        assert!(!effects.typed(now));
    }

    #[test]
    fn a_movement_animates_frame_by_frame_then_rests() {
        let now = Instant::now();
        let mut effects = configured(&config(false), now);
        assert!(effects.frame(now, true, cursor(0.0)).is_some());
        assert_eq!(effects.tick(now, true, FRAME), (false, None));

        let frame = effects.frame(now, true, cursor(80.0)).unwrap();
        assert_eq!(frame.previous_cursor[0], 0.0);
        assert_eq!(frame.cursor[0], 80.0);
        assert_eq!(effects.tick(now, true, FRAME), (true, Some(now + FRAME)));
        // Woken by something else before the frame is due.
        assert_eq!(
            effects.tick(now + MS, true, FRAME),
            (false, Some(now + FRAME))
        );

        // Over: one last frame, then nothing wakes the window.
        let end = now + 450 * MS;
        assert_eq!(effects.tick(end, true, FRAME), (true, None));
        assert!(effects.frame(end, true, cursor(80.0)).is_some());
        assert_eq!(effects.tick(end, true, FRAME), (false, None));
    }

    #[test]
    fn without_focus_or_with_reduced_motion_nothing_animates() {
        let now = Instant::now();
        for (focused, reduced) in [(false, false), (true, true)] {
            let mut effects = configured(&config(reduced), now);
            assert_eq!(effects.frame(now, focused, cursor(0.0)), None);
            assert_eq!(effects.frame(now, focused, cursor(80.0)), None);
            assert_eq!(effects.tick(now, focused, FRAME), (false, None));
        }
    }

    fn with_effect(effect: BuiltinEffect, now: Instant) -> Effects {
        let config = EffectsConfig {
            cursor: EffectSource::Builtin(effect),
            ..EffectsConfig::default()
        };
        configured(&config, now)
    }

    #[test]
    fn an_effect_drawing_the_cursor_paints_at_rest_without_waking() {
        let now = Instant::now();
        for effect in [BuiltinEffect::Glide, BuiltinEffect::Fade] {
            let mut effects = with_effect(effect, now);
            assert!(effects.frame(now, true, cursor(0.0)).is_some());
            assert_eq!(effects.tick(now, true, FRAME), (false, None));
            // Without focus the cursor is drawn by the scene.
            assert_eq!(effects.frame(now, false, cursor(0.0)), None);
        }
    }

    #[test]
    fn fade_animates_each_blink() {
        let now = Instant::now();
        let mut effects = with_effect(BuiltinEffect::Fade, now);
        assert!(effects.fades(true));
        assert!(!effects.fades(false));
        effects.frame(now, true, cursor(0.0));
        let hidden = cursor(0.0).map(|cursor| EffectCursor {
            visible: false,
            ..cursor
        });
        assert_eq!(effects.frame(now, true, hidden).unwrap().opacity, 1.0);
        assert_eq!(effects.tick(now, true, FRAME), (true, Some(now + FRAME)));
        let end = now + 450 * MS;
        assert_eq!(effects.frame(end, true, hidden).unwrap().opacity, 0.0);
    }

    #[test]
    fn a_hidden_cursor_paints_nothing() {
        let now = Instant::now();
        let mut effects = configured(&config(false), now);
        assert_eq!(effects.frame(now, true, None), None);
    }
}
