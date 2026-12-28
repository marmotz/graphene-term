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

#[test]
fn a_window_of_the_server_is_attached_by_the_new_process() {
    let attach = || Reopen::Attach(ServerWindowId(7));
    assert_eq!(args(&WindowMode::Normal, attach()), ["--attach", "7"]);
    assert_eq!(args(&quick(true), attach()), ["--quick", "--attach", "7"]);
    assert_eq!(
        args(&quick(false), attach()),
        ["--quick", "--hidden", "--attach", "7"]
    );
}

#[test]
fn a_window_with_local_programs_is_restored_by_the_new_process() {
    let file = "/state/sessions/pending-0.json";
    let restore = || Reopen::Restore(file.into());
    assert_eq!(
        args(&WindowMode::Normal, restore()),
        ["--restore-session", file]
    );
    assert_eq!(
        args(&quick(true), restore()),
        ["--quick", "--restore-session", file]
    );
    assert_eq!(
        args(&quick(false), restore()),
        ["--quick", "--hidden", "--restore-session", file]
    );
}

#[test]
fn a_window_follows_a_server_that_goes_on_in_a_newer_version() {
    assert!(moved(|| true, || true, || unreachable!()));
    // Closed for another reason: no newer version is installed, another server.
    assert!(!moved(|| true, || false, || false));
    // Crashed: neither the installed version nor the socket is looked at.
    assert!(!moved(|| false, || unreachable!(), || unreachable!()));
}

#[test]
fn a_window_follows_a_server_that_handed_over_at_the_same_version() {
    assert!(moved(|| true, || false, || true));
    // A server started again after a crash listens, but is not the same.
    assert!(!moved(|| true, || false, || false));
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
