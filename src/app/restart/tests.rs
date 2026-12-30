use super::*;
use crate::app::quick::QuickState;

fn quick(shown: bool) -> WindowMode {
    WindowMode::Quick(QuickState {
        shown,
        ..QuickState::new(true)
    })
}

fn args(mode: &WindowMode, reopen: Reopen) -> Vec<String> {
    Plan::new(mode, reopen)
        .args()
        .into_iter()
        .map(|arg| arg.into_string().unwrap())
        .collect()
}

#[test]
fn only_a_window_whose_programs_stop_leaves_its_tmux_sessions() {
    let attach = Reopen::Attach(ServerWindowId(7));
    let restore = Reopen::Restore("/s.json".into());
    assert!(stops_programs(None, false));
    assert!(!stops_programs(None, true));
    assert!(!stops_programs(Some(&attach), false));
    assert!(stops_programs(Some(&restore), false));
}

/// How to build a `Reopen`, and the arguments it gives.
type ReopenCase = (fn() -> Reopen, [&'static str; 2]);

#[test]
fn the_new_process_takes_back_the_window_as_it_was() {
    let file = "/state/sessions/pending-0.json";
    let cases: [ReopenCase; 2] = [
        // A window of the server is attached.
        (|| Reopen::Attach(ServerWindowId(7)), ["--attach", "7"]),
        // One with local programs is restored.
        (
            || Reopen::Restore("/state/sessions/pending-0.json".into()),
            ["--restore-session", file],
        ),
    ];
    for (reopen, [option, value]) in cases {
        assert_eq!(args(&WindowMode::Normal, reopen()), [option, value]);
        assert_eq!(args(&quick(true), reopen()), ["--quick", option, value]);
        assert_eq!(
            args(&quick(false), reopen()),
            ["--quick", "--hidden", option, value]
        );
    }
}

#[test]
fn a_window_follows_only_a_server_that_goes_on() {
    // In a newer version.
    assert!(moved(|| true, || true, || unreachable!()));
    // Handed over at the same version.
    assert!(moved(|| true, || false, || true));
    // Closed for another reason: no newer version is installed, another server,
    // for instance one started again after a crash.
    assert!(!moved(|| true, || false, || false));
    // Crashed: neither the installed version nor the socket is looked at.
    assert!(!moved(|| false, || unreachable!(), || unreachable!()));
    assert!(!moved(|| false, || false, || unreachable!()));
}

#[test]
fn the_saved_tabs_are_kept_when_the_new_process_cannot_start() {
    let dir = std::env::temp_dir().join(format!("graphene-restart-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("pending-0.json");
    std::fs::write(&file, "{}").unwrap();
    let plan = || Plan::new(&WindowMode::Normal, Reopen::Restore(file.clone()));
    plan().launch_with(|_| Ok(()));
    assert!(file.exists());
    plan().launch_with(|_| Err(io::ErrorKind::NotFound.into()));
    assert!(!file.exists());
    let kept = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|entry| entry.unwrap().path().extension().map(ToOwned::to_owned))
        .filter(|extension| extension == "json")
        .count();
    assert_eq!(kept, 1);
    std::fs::remove_dir_all(&dir).unwrap();
}
