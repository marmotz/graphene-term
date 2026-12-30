use std::os::unix::fs::MetadataExt;

use super::*;

fn temp_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("graphene-autostart-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn desktop_entry_launches_the_hidden_quick_terminal_from_an_escaped_path() {
    let entry = desktop_entry(Path::new("/usr/bin/graphene"));
    assert_eq!(
        entry,
        "[Desktop Entry]\n\
             Type=Application\n\
             Name=Graphene Quick Terminal\n\
             Exec=\"/usr/bin/graphene\" --quick --hidden\n\
             Terminal=false\n\
             NoDisplay=true\n\
             X-GNOME-Autostart-enabled=true\n"
    );
    let escaped = desktop_entry(Path::new("/opt/a \"b\" `c` $d \\e 100%/graphene"));
    assert!(escaped.contains(
        "Exec=\"/opt/a \\\"b\\\" \\`c\\` \\$d \\\\e 100%%/graphene\" --quick --hidden\n"
    ));
}

#[test]
fn launch_agent_runs_at_load_without_keep_alive() {
    let plist = launch_agent_plist(Path::new("/Applications/Graphene.app/graphene"));
    assert!(plist.contains("<string>dev.marmotz.graphene.quick-terminal</string>"));
    assert!(plist.contains(
        "<array>\n        <string>/Applications/Graphene.app/graphene</string>\n        \
             <string>--quick</string>\n        <string>--hidden</string>\n    </array>"
    ));
    assert!(plist.contains("<key>RunAtLoad</key>\n    <true/>"));
    assert!(plist.contains("<key>ProcessType</key>\n    <string>Interactive</string>"));
    assert!(!plist.contains("KeepAlive"));

    // XML is escaped in the executable path.
    let plist = launch_agent_plist(Path::new("/opt/a&b<c>/graphene"));
    assert!(plist.contains("<string>/opt/a&amp;b&lt;c&gt;/graphene</string>"));
}

#[test]
fn launch_agent_path_is_in_the_user_launch_agents() {
    assert_eq!(
        launch_agent_path(Path::new("/Users/me")),
        PathBuf::from("/Users/me/Library/LaunchAgents/dev.marmotz.graphene.quick-terminal.plist")
    );
}

#[test]
fn autostart_dir_is_under_an_absolute_xdg_config_home_or_the_home() {
    assert_eq!(
        autostart_dir_from(Some("/xdg".into()), Some("/home/me".into())),
        Some(PathBuf::from("/xdg/autostart"))
    );
    // Without it, or with an empty or relative one, under the home.
    for xdg in [None, Some(""), Some("relative/config")] {
        assert_eq!(
            autostart_dir_from(xdg.map(Into::into), Some("/home/me".into())),
            Some(PathBuf::from("/home/me/.config/autostart")),
            "{xdg:?}"
        );
    }
    assert_eq!(autostart_dir_from(None, None), None);
    assert_eq!(autostart_dir_from(None, Some("".into())), None);
}

#[test]
fn sync_creates_the_entry_and_its_folder_and_does_not_rewrite_it() {
    let dir = temp_dir("create");
    let path = dir.join("autostart").join(DESKTOP_FILE);
    sync_at(&path, Some("entry\n")).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "entry\n");
    let inode = fs::metadata(&path).unwrap().ino();
    sync_at(&path, Some("entry\n")).unwrap();
    // An atomic rewrite renames a new file into place, which changes the inode.
    assert_eq!(fs::metadata(&path).unwrap().ino(), inode);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn sync_rewrites_an_entry_whose_executable_changed() {
    let dir = temp_dir("rewrite");
    let path = dir.join(DESKTOP_FILE);
    sync_at(&path, Some(&desktop_entry(Path::new("/old/graphene")))).unwrap();
    let updated = desktop_entry(Path::new("/new/graphene"));
    sync_at(&path, Some(&updated)).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), updated);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn sync_removes_the_entry_when_disabled_and_ignores_a_missing_one() {
    let dir = temp_dir("remove");
    let path = dir.join(DESKTOP_FILE);
    sync_at(&path, Some("entry\n")).unwrap();
    sync_at(&path, None).unwrap();
    assert!(!path.exists());
    sync_at(&path, None).unwrap();
}
