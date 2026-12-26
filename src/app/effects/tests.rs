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
        let dir =
            std::env::temp_dir().join(format!("graphene-effects-{name}-{}", std::process::id()));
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
