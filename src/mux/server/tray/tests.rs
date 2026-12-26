use super::*;

#[test]
fn the_menu_reopens_then_stops_all() {
    let menu = menu(Lang::EnUs);
    assert_eq!(
        menu,
        vec![
            MenuEntry {
                id: REOPEN_ID,
                action: Action::Reopen,
                label: "Reopen".into(),
            },
            MenuEntry {
                id: STOP_ALL_ID,
                action: Action::StopAll,
                label: "Stop all".into(),
            },
        ]
    );
    assert!(menu.iter().all(|entry| entry.id != 0));
    for entry in &menu {
        assert_eq!(action_of(entry.id), Some(entry.action));
    }
    assert_eq!(action_of(0), None);
    assert_eq!(action_of(3), None);
}

#[test]
fn the_menu_is_translated() {
    let labels: Vec<_> = menu(Lang::Fr).into_iter().map(|e| e.label).collect();
    assert_eq!(labels, ["Rouvrir", "Tout arrêter"]);
    assert_eq!(summary(Lang::EnUs, 1), "One window kept in the background");
    assert_eq!(summary(Lang::Fr, 2), "2 fenêtres gardées en arrière-plan");
}

#[test]
fn with_a_host_the_icon_shows_while_a_window_is_detached() {
    let mut presenter = Presenter::default();
    assert_eq!(presenter.update(0, true), []);
    assert_eq!(presenter.update(1, true), [Effect::ShowIcon(1)]);
    assert!(presenter.icon_shown());
    assert_eq!(presenter.update(1, true), []);
    assert_eq!(presenter.update(2, true), [Effect::UpdateIcon(2)]);
    assert_eq!(presenter.update(1, true), [Effect::UpdateIcon(1)]);
    assert_eq!(presenter.update(0, true), [Effect::HideIcon]);
    assert!(!presenter.icon_shown());
    assert_eq!(presenter.update(0, true), []);
}

#[test]
fn without_host_each_detached_window_is_notified() {
    let mut presenter = Presenter::default();
    assert_eq!(presenter.update(1, false), [Effect::Notify(1)]);
    assert!(!presenter.icon_shown());
    assert_eq!(presenter.update(2, false), [Effect::Notify(2)]);
    // A window taken back is no news.
    assert_eq!(presenter.update(1, false), []);
    assert_eq!(presenter.update(0, false), [Effect::CloseNotification]);
    assert_eq!(presenter.update(0, false), []);
}

#[test]
fn a_host_that_appears_replaces_the_notification_by_the_icon() {
    let mut presenter = Presenter::default();
    assert_eq!(presenter.update(1, false), [Effect::Notify(1)]);
    assert_eq!(
        presenter.update(2, true),
        [Effect::ShowIcon(2), Effect::CloseNotification]
    );
    // Once shown, the icon stays until no window is detached.
    assert_eq!(presenter.update(3, false), [Effect::UpdateIcon(3)]);
    assert_eq!(presenter.update(0, false), [Effect::HideIcon]);
}

#[test]
fn an_icon_that_fails_falls_back_to_the_notification() {
    let mut presenter = Presenter::default();
    assert_eq!(presenter.update(1, true), [Effect::ShowIcon(1)]);
    assert_eq!(presenter.icon_failed(), [Effect::Notify(1)]);
    assert!(!presenter.icon_shown());
    assert_eq!(presenter.update(0, true), [Effect::CloseNotification]);
}

#[test]
fn the_tray_sends_the_count_only_when_it_changes() {
    let (wake, notifier) = test_notifier();
    let (mut tray, _sender) = Tray::channel(notifier);
    let (updates, counts) = mpsc::channel();
    tray.updates = Some(updates);
    tray.update(0);
    tray.update(1);
    tray.update(1);
    tray.update(2);
    tray.update(0);
    assert_eq!(counts.try_iter().collect::<Vec<_>>(), [1, 2, 0]);
    drop(counts);
    // A stopped icon is forgotten, without error.
    tray.update(3);
    assert!(tray.updates.is_none());
    drop(wake);
}

#[test]
fn the_chosen_actions_wake_the_loop_up() {
    let (wake, notifier) = test_notifier();
    let (tray, sender) = Tray::channel(notifier);
    assert!(tray.actions().is_empty());
    sender.send(Action::StopAll);
    sender.clone().send(Action::Reopen);
    assert!(wake.drain().tray);
    assert_eq!(tray.actions(), [Action::StopAll, Action::Reopen]);
    assert!(tray.actions().is_empty());
}

#[test]
fn reopen_runs_the_binary_of_the_server_or_the_one_of_the_path() {
    let exe = std::env::current_exe().unwrap();
    assert_eq!(reopen_program(Some(exe.clone())), exe);
    let mut deleted = exe.clone().into_os_string();
    deleted.push(" (deleted)");
    assert_eq!(reopen_program(Some(deleted.into())), exe);
    assert_eq!(
        reopen_program(Some("/nonexistent/graphene".into())),
        PathBuf::from("graphene")
    );
    assert_eq!(reopen_program(None), PathBuf::from("graphene"));
}

#[test]
fn the_server_runs_in_place_without_icon_to_drive() {
    let thread = std::thread::current().id();
    let ran = run_server(move || {
        assert_eq!(std::thread::current().id(), thread);
        Err(io::Error::other("stopped"))
    });
    assert_eq!(ran.unwrap_err().to_string(), "stopped");
}

#[test]
fn reopen_starts_in_the_home_folder() {
    assert_eq!(
        reopen_dir(Some(Path::new("/home/me"))),
        PathBuf::from("/home/me")
    );
    assert_eq!(reopen_dir(Some(Path::new("relative"))), PathBuf::from("/"));
    assert_eq!(reopen_dir(None), PathBuf::from("/"));
}

fn test_notifier() -> (super::super::wake::Wake, Notifier) {
    let wake = super::super::wake::Wake::new().unwrap();
    let notifier = wake.notifier().unwrap();
    (wake, notifier)
}
