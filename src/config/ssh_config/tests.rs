use std::fs;
use std::path::{Path, PathBuf};

use super::hosts;

/// A home directory with an `.ssh` folder, removed on drop. Its name holds glob
/// characters, which `Include` must not read as a pattern.
struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "graphene-ssh-config-[{name}]-{}",
            std::process::id()
        ));
        fs::create_dir_all(path.join(".ssh")).expect("create the test home");
        Self(path)
    }

    fn write(&self, path: &str, content: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().expect("a parent")).expect("create the folder");
        fs::write(path, content).expect("write the file");
    }

    fn hosts(&self) -> Vec<String> {
        hosts(&self.0)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        #[expect(
            clippy::let_underscore_must_use,
            reason = "a leftover in the temporary folder is harmless"
        )]
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_missing_file_gives_no_host() {
    let home = Home::new("missing");
    assert!(home.hosts().is_empty());
    assert!(hosts(Path::new("/nonexistent")).is_empty());
}

#[test]
fn the_names_of_the_host_lines_are_read_in_order_without_duplicate() {
    let home = Home::new("names");
    home.write(
        ".ssh/config",
        "# Host commented\n\
         Host web db\n\
         \x20   HostName 10.0.0.1\n\
         \x20   User admin\r\n\
         host=cache\n\
         HOST = \"queue\" mail # the relay\n\
         Match host web\n\
         \x20   User other\n\
         Host web\n\
         Host \"unclosed\n\
         Host\n",
    );
    assert_eq!(home.hosts(), ["web", "db", "cache", "queue", "mail"]);
}

#[test]
fn patterns_options_and_control_characters_are_skipped() {
    let home = Home::new("patterns");
    home.write(
        ".ssh/config",
        "Host *\nHost prod-* node? !bastion -oProxyCommand=x \"\" \"a\tb\" kept\n",
    );
    assert_eq!(home.hosts(), ["kept"]);
}

#[test]
fn includes_are_followed_where_they_appear() {
    let home = Home::new("include");
    let absolute = home.0.join("absolute.conf");
    // The test home holds glob characters, and `Include` takes a pattern.
    let absolute = glob::Pattern::escape(absolute.to_str().expect("a UTF-8 path"));
    home.write("absolute.conf", "Host absolute\n");
    home.write("tilde.conf", "Host tilde\n");
    home.write(".ssh/relative", "Host relative\n");
    home.write(".ssh/nested", "Host nested\nInclude relative\n");
    home.write(
        ".ssh/config",
        &format!(
            "Host first\n  Include nested ~/tilde.conf\n\
             Include \"{}\" absent\nHost last\n",
            absolute
        ),
    );
    assert_eq!(
        home.hosts(),
        ["first", "nested", "relative", "tilde", "absolute", "last"]
    );
}

#[test]
fn include_globs_are_read_in_alphabetical_order_without_hidden_files() {
    let home = Home::new("glob");
    home.write(".ssh/conf.d/b.conf", "Host b\n");
    home.write(".ssh/conf.d/a.conf", "Host a\n");
    home.write(".ssh/conf.d/.hidden.conf", "Host hidden\n");
    home.write(".ssh/conf.d/other.txt", "Host other\n");
    home.write(".ssh/conf.d/sub/c.conf", "Host sub\n");
    home.write(".ssh/config", "Include conf.d/*.conf\n");
    assert_eq!(home.hosts(), ["a", "b"]);
}

#[test]
fn an_unreadable_file_does_not_stop_the_reading() {
    let home = Home::new("unreadable");
    // A directory cannot be read as a file.
    home.write(".ssh/folder/inner", "Host inner\n");
    home.write(".ssh/config", "Include folder\nHost after\n");
    assert_eq!(home.hosts(), ["after"]);
}

#[test]
fn includes_stop_at_the_depth_of_openssh() {
    let home = Home::new("depth");
    home.write(".ssh/config", "Host h0\nInclude f1\n");
    for depth in 1..=20 {
        home.write(
            &format!(".ssh/f{depth}"),
            &format!("Host h{depth}\nInclude f{}\n", depth + 1),
        );
    }
    let expected: Vec<String> = (0..=16).map(|depth| format!("h{depth}")).collect();
    assert_eq!(home.hosts(), expected);
}

#[test]
fn a_file_including_itself_is_read_once() {
    let home = Home::new("cycle");
    home.write(".ssh/config", "Include * *\nHost root\n");
    home.write(".ssh/other", "Include config other\nHost other\n");
    assert_eq!(home.hosts(), ["other", "root"]);
}
