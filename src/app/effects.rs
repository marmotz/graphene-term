//! Cursor effect of a window: where its shader comes from, when it paints, and when it
//! needs its next frame.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use alacritty_terminal::vte::ansi::CursorShape;

use crate::config::{BuiltinEffect, ConfigError, ConfigErrorKind, EffectSource, EffectsConfig};
use crate::i18n::{ConfigMsg, Lang};
use crate::renderer::effects::{Animation, CursorEffect, EffectClock, EffectFrame, ShaderError};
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

/// Key of the cursor effect, for the errors about it.
const CURSOR_KEY: &str = "effects.cursor";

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

/// Configures `effects` and builds its shader with `compile`. A file that cannot be
/// read or compiled leaves no effect, and the returned error is logged.
pub(super) fn load(
    effects: &mut Effects,
    config: &EffectsConfig,
    dir: Option<&Path>,
    now: Instant,
    compile: impl FnOnce(Option<&CursorEffect>) -> Result<(), ShaderError>,
) -> Option<ConfigError> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let file = match &config.cursor {
        EffectSource::File(path) => Some(shader_file(path, dir, home.as_deref())),
        EffectSource::Off | EffectSource::Builtin(_) => None,
    };
    let read = effects.configure(config, file.as_deref(), now);
    let compiled = compile(effects.effect());
    let error = match (read, compiled) {
        (Err(error), _) => ConfigError {
            file: file?,
            line: None,
            key: Some(CURSOR_KEY.to_owned()),
            kind: ConfigErrorKind::Read,
            detail: Box::new(ConfigMsg::CannotRead(error.to_string())),
        },
        (Ok(()), Err(error)) => {
            effects.disable();
            log::debug!("{CURSOR_KEY}: {}", error.details);
            ConfigError {
                // A built-in effect has no file of its own.
                file: file.unwrap_or_else(|| PathBuf::from("built-in effect")),
                line: error.line,
                key: Some(CURSOR_KEY.to_owned()),
                kind: ConfigErrorKind::InvalidValue,
                detail: Box::new(ConfigMsg::EffectShader {
                    path: CURSOR_KEY.to_owned(),
                    message: error.message,
                }),
            }
        }
        (Ok(()), Ok(())) => return None,
    };
    log::warn!("{}", error.text(Lang::EnUs));
    Some(error)
}

pub(super) struct Effects {
    effect: Option<CursorEffect>,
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
    /// No effect, until [`load`] applies the configuration.
    pub(super) fn new(now: Instant) -> Self {
        Self {
            effect: None,
            animated: false,
            painting: false,
            reduced_motion: false,
            clock: EffectClock::new(now),
            next_frame: None,
        }
    }

    /// Applies the configuration, reading the user shader from `file`. Another effect,
    /// or another source of the shader, starts from a fresh state.
    fn configure(
        &mut self,
        config: &EffectsConfig,
        file: Option<&Path>,
        now: Instant,
    ) -> std::io::Result<()> {
        let mut read = Ok(());
        let effect = match (&config.cursor, file) {
            (EffectSource::Builtin(effect), _) => Some(CursorEffect::Builtin(*effect)),
            (EffectSource::File(_), Some(file)) => match std::fs::read_to_string(file) {
                Ok(source) => Some(CursorEffect::User(source)),
                Err(error) => {
                    read = Err(error);
                    None
                }
            },
            (EffectSource::Off | EffectSource::File(_), _) => None,
        };
        if effect != self.effect {
            self.effect = effect;
            self.clock = EffectClock::new(now);
        }
        self.animated = config.animated;
        self.reduced_motion = config.reduced_motion;
        read
    }

    /// Drops an effect that does not compile.
    fn disable(&mut self) {
        self.effect = None;
    }

    /// Effect the renderer paints the cursor with.
    pub(super) fn effect(&self) -> Option<&CursorEffect> {
        self.effect.as_ref()
    }

    fn animation(&self) -> Option<Animation> {
        self.effect.as_ref().and_then(CursorEffect::animation)
    }

    /// Whether the effect fades the cursor itself: its block then stays baked in the
    /// frame while the blink hides it.
    pub(super) fn fades(&self, focused: bool) -> bool {
        focused
            && !self.reduced_motion
            && self.effect == Some(CursorEffect::Builtin(BuiltinEffect::Fade))
    }

    /// A key was typed or text pasted. Returns whether the effect reacts to it.
    pub(super) fn typed(&mut self, now: Instant) -> bool {
        self.clock.typed(now);
        // A key is an activity a user shader is redrawn for.
        !self.reduced_motion
            && (matches!(self.effect, Some(CursorEffect::User(_)))
                || self
                    .animation()
                    .is_some_and(|animation| animation.on_key.is_some()))
    }

    /// What to paint over the frame drawn at `now`, `None` when nothing: no effect,
    /// no cursor shown, no focus, reduced motion, or nothing animating for a built-in
    /// effect that does not draw the cursor itself.
    pub(super) fn frame(
        &mut self,
        now: Instant,
        focused: bool,
        cursor: Option<EffectCursor>,
    ) -> Option<EffectFrame> {
        self.painting = false;
        let effect = self.effect.as_ref()?;
        let animation = effect.animation()?;
        let at_rest = effect.paints_at_rest();
        let cursor = cursor?;
        let zone = cursor.zone;
        let area = [zone.x, zone.y, zone.width, zone.height];
        let animate = focused && !self.reduced_motion;
        self.clock.observe(now, area, cursor.rect, animate);
        self.clock.blink(now, cursor.visible, animate);
        if !animate || !(at_rest || self.clock.running(now, animation)) {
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
    /// never at rest. An `animated` user shader runs as long as it is painted.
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
                    && self.painting
                    && matches!(self.effect, Some(CursorEffect::User(_)))));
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
            cursor: EffectSource::Builtin(BuiltinEffect::Trail),
            reduced_motion,
            ..EffectsConfig::default()
        }
    }

    fn configured(config: &EffectsConfig, now: Instant) -> Effects {
        let mut effects = Effects::new(now);
        effects.configure(config, None, now).unwrap();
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
        load(effects, config, Some(&dir.0), Instant::now(), |_| Ok(()))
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
        assert_eq!(effects.effect(), None);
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
            |_| {
                Err(ShaderError {
                    line: Some(3),
                    message: "unexpected token".to_owned(),
                    details: String::new(),
                })
            },
        )
        .unwrap();
        assert_eq!(
            error.text(Lang::EnUs),
            "glow.wgsl:3: `effects.cursor`: invalid shader: unexpected token; no effect is used"
        );
        assert_eq!(effects.effect(), None);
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
                effects.effect(),
                Some(&CursorEffect::User(source.to_owned()))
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
        assert_eq!(effects.frame(now, true, cursor(0.0)), None);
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

        // Over: one frame to clear the effect, then nothing.
        let end = now + 300 * MS;
        assert_eq!(effects.tick(end, true, FRAME), (true, None));
        assert_eq!(effects.frame(end, true, cursor(80.0)), None);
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
        let end = now + 300 * MS;
        assert_eq!(effects.frame(end, true, hidden).unwrap().opacity, 0.0);
    }

    #[test]
    fn a_key_effect_paints_after_a_key_only() {
        let now = Instant::now();
        for effect in [BuiltinEffect::Laser, BuiltinEffect::Lightning] {
            let mut effects = with_effect(effect, now);
            assert_eq!(effects.frame(now, true, cursor(0.0)), None);
            assert_eq!(effects.frame(now, true, cursor(80.0)), None);
            assert!(effects.typed(now));
            let frame = effects.frame(now, true, cursor(80.0)).unwrap();
            assert_eq!(frame.last_key, 0.0);
            // The whole pane outside any block.
            assert_eq!(frame.block, [0.0, 0.0, 800.0, 600.0]);
            assert_eq!(effects.tick(now, true, FRAME), (true, Some(now + FRAME)));
            let in_block = cursor(80.0).map(|cursor| EffectCursor {
                block: Some([4.0, 0.0, 700.0, 32.0]),
                ..cursor
            });
            let frame = effects.frame(now + 20 * MS, true, in_block).unwrap();
            assert_eq!(frame.block, [4.0, 0.0, 700.0, 32.0]);
            let end = now + 400 * MS;
            assert_eq!(effects.frame(end, true, cursor(80.0)), None);
        }
    }

    #[test]
    fn reduced_motion_paints_no_key_effect() {
        let now = Instant::now();
        for effect in [BuiltinEffect::Laser, BuiltinEffect::Lightning] {
            let config = EffectsConfig {
                cursor: EffectSource::Builtin(effect),
                reduced_motion: true,
                ..EffectsConfig::default()
            };
            let mut effects = configured(&config, now);
            assert!(!effects.typed(now));
            assert_eq!(effects.frame(now, true, cursor(0.0)), None);
            assert_eq!(effects.tick(now, true, FRAME), (false, None));
        }
    }

    #[test]
    fn a_hidden_cursor_paints_nothing() {
        let now = Instant::now();
        let mut effects = configured(&config(false), now);
        assert_eq!(effects.frame(now, true, None), None);
    }
}
