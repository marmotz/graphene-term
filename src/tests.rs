use super::*;

#[test]
fn toggle_fails_with_the_activation_message_when_disabled() {
    let mut quick = config::Config::default().quick_terminal;
    quick.enabled = false;
    assert_eq!(
        toggle_gate(&quick),
        Err(quick_terminal::control::ToggleError::Disabled.to_string())
    );
    quick.enabled = true;
    assert_eq!(toggle_gate(&quick), Ok(()));
}

#[test]
fn only_the_disabled_exit_code_has_a_message() {
    assert_eq!(
        quick_exit_message(quick_terminal::control::DISABLED_EXIT_CODE),
        Some(quick_terminal::control::ToggleError::Disabled.to_string())
    );
    assert_eq!(quick_exit_message(0), None);
    assert_eq!(
        quick_exit_message(quick_terminal::control::WAYLAND_EXIT_CODE),
        None
    );
}

/// An entry point of `fuzzing`.
type Target = fn(&[u8]);

/// The seeds of the fuzz targets, among them the inputs that once failed, still pass:
/// this covers them without a fuzzer.
#[test]
fn fuzz_seeds_replay() {
    let targets: [(&str, Target); 5] = [
        ("images", fuzzing::images),
        ("sixel", fuzzing::sixel),
        ("kitty", fuzzing::kitty),
        ("signals", fuzzing::signals),
        ("tmux", fuzzing::tmux),
    ];
    let seeds = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/seeds");
    for (target, run) in targets {
        let entries: Vec<_> = std::fs::read_dir(seeds.join(target))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert!(!entries.is_empty(), "no seed for {target}");
        for path in entries {
            println!("{}", path.display());
            run(&std::fs::read(path).unwrap());
        }
    }
}
