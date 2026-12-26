//! Checks `scripts/screenshots.mjs` with a fake `cargo`, `graphene`, `xdotool` and
//! `import`: the isolated environment of each instance, the configuration written for it,
//! the cleanup, and that no image is written when a capture fails. The real capture is
//! checked by eye. Skipped when `node` is missing.
#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::let_underscore_must_use
)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A folder holding the fakes (`bin`), what they recorded (`log`), the temporary folder
/// of the script (`tmp`) and its output (`out`).
struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "graphene-screenshots-script-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        for folder in ["bin", "log", "tmp", "user"] {
            fs::create_dir_all(dir.join(folder)).unwrap();
        }
        let sandbox = Self(dir);
        sandbox.fakes();
        sandbox
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn log(&self, name: &str) -> String {
        fs::read_to_string(self.path("log").join(name)).unwrap_or_default()
    }

    fn executable(&self, name: &str, body: &str) {
        let path = self.path("bin").join(name);
        let log = self.path("log").display().to_string();
        fs::write(&path, format!("#!/bin/sh\nlog='{log}'\n{body}")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn fakes(&self) {
        // The build puts the fake graphene where the real one would be.
        self.executable(
            "cargo",
            &format!(
                "echo \"$PWD $*\" >> \"$log/cargo\"\n\
                 mkdir -p \"$CARGO_TARGET_DIR/release\"\n\
                 cp '{}' \"$CARGO_TARGET_DIR/release/graphene\"\n",
                self.path("bin").join("graphene").display()
            ),
        );
        // As a window: records its environment and configuration, leaves a detached
        // process behind, like the background server, then waits. As `ctl`: remembers
        // the last command typed in each pane and answers it is finished.
        self.executable(
            "graphene",
            r#"if [ "$1" != ctl ]; then
    theme=$(sed -n 's/^name = "\(.*\)"/\1/p' "$XDG_CONFIG_HOME/graphene/config.toml")
    echo "$*" >> "$log/launches"
    env > "$log/env-$theme"
    cp "$XDG_CONFIG_HOME/graphene/config.toml" "$log/config-$theme.toml"
    cp "$XDG_CONFIG_HOME/graphene/layouts/demo.toml" "$log/layout-$theme.toml"
    setsid sleep 60 > /dev/null 2>&1 &
    echo "$!" >> "$log/pids"
    echo "$$" >> "$log/pids"
    exec sleep 60
fi
shift
case "$1" in
    list)
        echo '{"windows":[{"tabs":[{"panes":[{"id":"main"},{"id":"side"}]}]}]}'
        ;;
    send-text)
        printf '%s' "$4" > "$XDG_STATE_HOME/typed-$3"
        printf '%s %s' "$3" "$4" >> "$log/typed"
        ;;
    get-text)
        case "$*" in
            *--block*)
                printf '{"command":"%s"}\n' "$(cat "$XDG_STATE_HOME/typed-$3")"
                ;;
            *) echo '~/aurora ❯' ;;
        esac
        ;;
esac
"#,
        );
        self.executable(
            "xdotool",
            "echo \"$*\" >> \"$log/xdotool\"\n\
             case \"$1\" in search|getactivewindow) echo 4242 ;; esac\n",
        );
        // `$4` is `png:<file>`; fails for the theme named by `FAIL_CAPTURE`.
        self.executable(
            "import",
            "echo \"$*\" >> \"$log/import\"\n\
             case \"$4\" in *\"${FAIL_CAPTURE:-nothing}\"*) exit 1 ;; esac\n\
             echo image > \"${4#png:}\"\n",
        );
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new("node");
        command
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/screenshots.mjs"))
            .args(args)
            .env(
                "PATH",
                format!(
                    "{}:{}",
                    self.path("bin").display(),
                    std::env::var("PATH").unwrap_or_default()
                ),
            )
            .env("CARGO_TARGET_DIR", self.path("target"))
            .env("TMPDIR", self.path("tmp"))
            .env("HOME", self.path("user"))
            .env("DISPLAY", ":99")
            .env("GRAPHENE_PANE_ID", "pane-of-the-user")
            .env_remove("FAIL_CAPTURE")
            .stdin(Stdio::null());
        command
    }

    fn capture(&self) -> Output {
        self.command(&["--out", self.path("out").to_str().unwrap()])
            .output()
            .expect("run screenshots.mjs")
    }

    /// Nothing left behind: no temporary folder, no process of an instance.
    fn assert_cleaned(&self) {
        let left: Vec<_> = fs::read_dir(self.path("tmp")).unwrap().collect();
        assert!(left.is_empty(), "temporary folders left: {left:?}");
        let pids = self.log("pids");
        assert!(!pids.is_empty(), "no instance was started");
        for pid in pids.lines() {
            // A zombie waiting for `init` has no environment left and runs nothing.
            let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
            assert!(
                stat.is_empty() || stat.contains(") Z "),
                "process {pid} still runs: {stat}"
            );
        }
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn node_available() -> bool {
    let found = Command::new("node")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success());
    if !found {
        eprintln!("skipping: node is not available");
    }
    found
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn builds_the_release_and_writes_both_screenshots() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let output = sandbox.capture();
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        sandbox.log("cargo").trim(),
        format!(
            "{} build --release --bin graphene",
            env!("CARGO_MANIFEST_DIR")
        )
    );
    for name in ["screenshot-dark.png", "screenshot-light.png"] {
        assert_eq!(
            fs::read_to_string(sandbox.path("out").join(name)).unwrap(),
            "image\n"
        );
    }
    assert_eq!(sandbox.log("launches"), "--layout demo\n--layout demo\n");
    sandbox.assert_cleaned();
}

#[test]
fn each_instance_is_isolated_from_the_user() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let output = sandbox.capture();
    assert!(output.status.success(), "{}", stderr(&output));
    let temporary = sandbox.path("tmp").display().to_string();
    let mut runtime_folders = Vec::new();
    for theme in ["graphene-night", "graphene-day"] {
        let env = sandbox.log(&format!("env-{theme}"));
        let value = |name: &str| {
            env.lines()
                .find_map(|line| line.strip_prefix(&format!("{name}=")))
                .unwrap_or_else(|| panic!("{name} is not set:\n{env}"))
                .to_owned()
        };
        for name in [
            "HOME",
            "XDG_CONFIG_HOME",
            "XDG_STATE_HOME",
            "XDG_RUNTIME_DIR",
            "XDG_DATA_HOME",
            "XDG_CACHE_HOME",
        ] {
            assert!(
                value(name).starts_with(&temporary),
                "{name}: {}",
                value(name)
            );
        }
        // HOME moved: the authority file of the display is still the user's.
        assert_eq!(
            value("XAUTHORITY"),
            std::env::var("XAUTHORITY")
                .unwrap_or_else(|_| sandbox.path("user/.Xauthority").display().to_string())
        );
        assert_eq!(value("SHELL"), "/bin/bash");
        assert_eq!(value("USER"), "demo");
        assert!(value("DBUS_SESSION_BUS_ADDRESS").contains(&temporary));
        assert!(!env.contains("GRAPHENE_PANE_ID"), "{env}");
        runtime_folders.push(value("XDG_RUNTIME_DIR"));
    }
    assert_ne!(runtime_folders[0], runtime_folders[1]);
}

#[test]
fn writes_the_configuration_and_layout_of_the_demo() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let output = sandbox.capture();
    assert!(output.status.success(), "{}", stderr(&output));
    for theme in ["graphene-night", "graphene-day"] {
        let config: toml::Table = toml::from_str(&sandbox.log(&format!("config-{theme}.toml")))
            .expect("the configuration is TOML");
        assert_eq!(config["theme"]["name"].as_str(), Some(theme));
        assert_eq!(config["help"]["tips"].as_bool(), Some(false));
        assert_eq!(config["updates"]["check"].as_bool(), Some(false));
        assert_eq!(config["updates"]["whats_new"].as_bool(), Some(false));
        assert!(config["window"]["width"].as_integer().is_some());
        assert!(config["window"]["height"].as_integer().is_some());

        let layout: toml::Table = toml::from_str(&sandbox.log(&format!("layout-{theme}.toml")))
            .expect("the layout is TOML");
        let tabs = layout["tab"].as_array().expect("tabs");
        assert_eq!(tabs.len(), 2);
        let split = tabs[0].get("split").expect("the first tab is split");
        for side in ["first", "second"] {
            assert!(split[side].get("cwd").is_some(), "{side} is a pane");
        }
    }
}

#[test]
fn folds_the_first_block_with_the_keyboard_of_the_started_window() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let output = sandbox.capture();
    assert!(output.status.success(), "{}", stderr(&output));
    let typed = sandbox.log("typed");
    assert!(
        typed.starts_with("main ./build.sh\nmain ls\nmain ./test.sh\nside "),
        "{typed}"
    );
    let xdotool = sandbox.log("xdotool");
    let lines: Vec<&str> = xdotool.lines().collect();
    assert!(
        lines[0].starts_with("search --onlyvisible --pid "),
        "{xdotool}"
    );
    let key = lines
        .iter()
        .position(|line| *line == "key --clearmodifiers ctrl+shift+z")
        .expect("the fold shortcut");
    assert_eq!(lines[key - 1], "getactivewindow");
    assert!(lines.contains(&"windowactivate --sync 4242"));
}

#[test]
fn writes_no_image_when_a_capture_fails() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let output = sandbox
        .command(&["--out", sandbox.path("out").to_str().unwrap()])
        .env("FAIL_CAPTURE", "screenshot-light")
        .output()
        .expect("run screenshots.mjs");
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("screenshots:"),
        "{}",
        stderr(&output)
    );
    assert_eq!(sandbox.log("import").lines().count(), 2);
    assert!(!sandbox.path("out").exists());
    sandbox.assert_cleaned();
}

#[test]
fn refuses_to_run_without_a_display() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let output = sandbox
        .command(&["--out", sandbox.path("out").to_str().unwrap()])
        .env_remove("DISPLAY")
        .output()
        .expect("run screenshots.mjs");
    assert!(!output.status.success());
    assert!(stderr(&output).contains("DISPLAY"), "{}", stderr(&output));
    assert!(sandbox.log("cargo").is_empty());
    assert!(!sandbox.path("out").exists());
}
