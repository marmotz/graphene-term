use std::path::PathBuf;
use std::time::Duration;

use super::*;

/// A pane known by the server as `id`, with its title.
struct Fake {
    id: Option<u128>,
    title: &'static str,
    command: Option<&'static str>,
}

impl TitleSource for Fake {
    fn osc_title(&self) -> Option<&str> {
        Some(self.title)
    }
    fn current_dir(&self) -> Option<PathBuf> {
        None
    }
    fn shell_name(&self) -> Option<String> {
        None
    }
}

fn described(workspace: &Workspace<Fake>) -> Vec<TabInfo> {
    tabs(workspace, |pane| {
        Some((Uuid::from_u128(pane.id?), pane.command.map(str::to_owned)))
    })
}

#[test]
fn the_tabs_and_panes_are_described_with_their_ids_and_titles() {
    let mut workspace = Workspace::new();
    for (id, title, command) in [(1, "vim", Some("vim a.rs")), (2, "~", None)] {
        let pane = workspace.allocate_id();
        workspace.new_tab(
            pane,
            Fake {
                id: Some(id),
                title,
                command,
            },
        );
    }
    workspace.select(0);
    let tabs = described(&workspace);
    assert_eq!(tabs.len(), 2);
    assert_eq!(tabs[0].id, workspace.tabs()[0].id);
    assert_eq!(tabs[0].title, "vim");
    assert!(tabs[0].active && !tabs[1].active);
    assert_eq!(
        tabs[0].panes,
        [PaneInfo {
            id: Uuid::from_u128(1),
            title: "vim".into(),
            cwd: None,
            command: Some("vim a.rs".into()),
            active: true,
        }]
    );
    assert_eq!(tabs[1].panes[0].command, None);
}

#[test]
fn a_target_is_found_by_the_ids_of_the_server() {
    let mut workspace = Workspace::new();
    let mut open = |id| {
        let pane = workspace.allocate_id();
        let fake = Fake {
            id: Some(id),
            title: "",
            command: None,
        };
        workspace.new_tab(pane, fake);
        pane
    };
    let (_, second) = (open(1), open(2));
    let find = |target: Target| {
        place(&workspace, &target, |pane: &Fake| {
            pane.id.map(Uuid::from_u128)
        })
    };
    let by_pane = |id| Target {
        pane: Some(Uuid::from_u128(id)),
        ..Target::default()
    };
    let by_tab = |tab| Target {
        tab: Some(tab),
        ..Target::default()
    };
    assert_eq!(find(by_pane(2)), Ok(Place::Pane(second)));
    assert_eq!(find(by_pane(3)), Err(ControlError::NotFound));
    assert_eq!(find(by_tab(workspace.tabs()[1].id)), Ok(Place::Tab(1)));
    assert_eq!(find(by_tab(Uuid::nil())), Err(ControlError::NotFound));
    assert_eq!(find(Target::default()), Ok(Place::Window));
}

#[test]
fn the_shape_holds_the_ids_and_the_pane_with_the_keyboard_focus() {
    let mut workspace = Workspace::new();
    let mut open = |id| {
        let pane = workspace.allocate_id();
        let fake = Fake {
            id,
            title: "",
            command: None,
        };
        workspace.new_tab(pane, fake);
    };
    open(Some(1));
    open(Some(2));
    // A pane that the server does not know yet.
    open(None);
    let id = Uuid::from_u128;
    let tabs: Vec<_> = workspace.tabs().iter().map(|tab| tab.id).collect();
    let shape_of =
        |workspace: &Workspace<Fake>, focused| shape(workspace, focused, |pane| pane.id.map(id));
    let shown = shape_of(&workspace, true);
    assert_eq!(
        shown.tabs,
        [
            (tabs[0], vec![id(1)]),
            (tabs[1], vec![id(2)]),
            (tabs[2], vec![])
        ]
    );
    assert_eq!(shown.focus, None);
    workspace.select(1);
    assert_eq!(shape_of(&workspace, true).focus, Some((tabs[1], id(2))));
    assert_eq!(shape_of(&workspace, false).focus, None);
}

#[test]
fn the_exit_code_of_a_command_is_told_when_known() {
    assert_eq!(exit_code(Status::Success), Some(0));
    assert_eq!(exit_code(Status::Failure(2)), Some(2));
    assert_eq!(exit_code(Status::Unknown), None);
}

#[test]
fn a_new_pane_starts_in_a_directory_that_exists() {
    let launch = PaneLaunch {
        cwd: Some("/work".into()),
        command: Some(vec!["top".into()]),
        ..PaneLaunch::default()
    };
    let start = pane_start(&launch, |_| true).unwrap();
    assert_eq!(start.cwd, Some(PathBuf::from("/work")));
    assert_eq!(start.program, Some(vec!["top".to_owned()]));
    assert_eq!(
        pane_start(&launch, |_| false).unwrap_err(),
        ControlError::NoDirectory {
            path: "/work".into()
        }
    );
    let launch = PaneLaunch::default();
    let start = pane_start(&launch, |_| false).unwrap();
    assert_eq!((start.cwd, start.program), (None, None));
}

#[test]
fn a_layout_is_known_by_the_ids_of_its_tabs_and_panes() {
    let mut workspace = Workspace::new();
    for id in 1..=3 {
        let pane = workspace.allocate_id();
        let fake = Fake {
            id: Some(id),
            title: "",
            command: None,
        };
        workspace.new_tab(pane, fake);
    }
    workspace.select(1);
    let tabs: Vec<_> = workspace.tabs().iter().map(|tab| tab.id).collect();
    let created =
        |opened: &[Uuid]| created_tabs(&workspace, opened, |pane| pane.id.map(Uuid::from_u128));
    let tab = |index: usize, pane| CreatedTab {
        tab: tabs[index],
        panes: vec![Uuid::from_u128(pane)],
    };
    assert_eq!(
        created(&tabs[1..]),
        Some(Created {
            window: Uuid::nil(),
            tab: tabs[1],
            pane: Uuid::from_u128(2),
            tabs: vec![tab(1, 2), tab(2, 3)],
        })
    );
    assert_eq!(created(&[]), None);
}

#[test]
fn a_window_closed_remotely_keeps_its_programs_only_when_the_setting_says_so() {
    assert!(keeps_programs(OnClose::Keep, true));
    assert!(!keeps_programs(OnClose::Keep, false));
    // No one is there to answer.
    assert!(!keeps_programs(OnClose::Ask, true));
    assert!(!keeps_programs(OnClose::Stop, true));
}

#[test]
fn a_pane_unknown_to_the_server_is_left_out() {
    let mut workspace = Workspace::new();
    let pane = workspace.allocate_id();
    workspace.new_tab(
        pane,
        Fake {
            id: None,
            title: "local",
            command: None,
        },
    );
    assert!(described(&workspace)[0].panes.is_empty());
}

#[test]
fn times_count_from_the_epoch() {
    assert_eq!(unix_ms(UNIX_EPOCH + Duration::from_millis(1500)), 1500);
    assert_eq!(unix_ms(UNIX_EPOCH - Duration::from_secs(1)), 0);
}

#[test]
fn only_what_shows_or_hides_the_quick_terminal_does() {
    assert_eq!(quick_command(&Action::Focus), Some(QuickCommand::Show));
    assert_eq!(quick_command(&Action::Show), Some(QuickCommand::Show));
    assert_eq!(quick_command(&Action::Hide), Some(QuickCommand::Hide));
    assert_eq!(quick_command(&Action::Close), None);
    assert_eq!(quick_command(&Action::Describe), None);
}
