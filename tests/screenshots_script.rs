//! Checks `scripts/screenshots.mjs` with a fake `cargo`, `graphene`, `xdotool` and
//! `import`: the languages, themes and scenes captured, the isolated environment of each
//! instance, the configuration written for it, the output, the cleanup, and that no image
//! is written when a capture fails. The real capture is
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

/// The folder of each language of the images, and its `language` in `config.toml`.
const LANGUAGES: [(&str, &str); 5] = [
    ("en", "en-US"),
    ("fr", "fr"),
    ("es", "es"),
    ("de", "de"),
    ("it", "it"),
];
const THEMES: [(&str, &str); 2] = [("dark", "graphene-night"), ("light", "graphene-day")];
const SCENES: [&str; 13] = [
    "overview",
    "structured",
    "palette",
    "settings",
    "command-blocks",
    "prompt-editor",
    "tabs-and-panes",
    "persistence",
    "ssh",
    "profiles-and-layouts",
    "tmux",
    "remote-control",
    "assistant",
];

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
                 echo \"$GRAPHENE_CHANNEL\" >> \"$log/channel\"\n\
                 echo \"$GRAPHENE_RELEASE_VERSION\" >> \"$log/release-version\"\n\
                 mkdir -p \"$CARGO_TARGET_DIR/release\"\n\
                 cp '{}' \"$CARGO_TARGET_DIR/release/graphene\"\n",
                self.path("bin").join("graphene").display()
            ),
        );
        // Runs the command written after `--`.
        self.executable(
            "bwrap",
            "echo \"$*\" >> \"$log/bwrap\"\n\
             while [ \"$1\" != -- ]; do shift; done\n\
             shift\n\
             exec \"$@\"\n",
        );
        // Both panes of the split, and what was typed in them.
        self.executable(
            "tmux",
            "case \"$1\" in\n\
             list-panes) printf '0\\n1\\n' ;;\n\
             capture-pane) echo '~/graphene ❯ fn main test result' ;;\n\
             esac\n",
        );
        // As a window: records its environment and configuration, leaves a detached
        // process behind, like the background server, then waits. As `ctl`: remembers
        // the last command typed in each pane and answers it is finished.
        self.executable(
            "graphene",
            r#"if [ "$1" != ctl ]; then
    theme=$(sed -n 's/^name = "\(.*\)"/\1/p' "$XDG_CONFIG_HOME/graphene/config.toml")
    language=$(sed -n 's/^language = "\(.*\)"/\1/p' "$XDG_CONFIG_HOME/graphene/config.toml")
    instance="$language-$theme"
    echo "$XDG_CONFIG_HOME" > "$log/config-home"
    cp "$XAUTHORITY" "$log/xauthority" 2>/dev/null
    echo "$*" >> "$log/launches"
    env > "$log/env-$instance"
    cp "$XDG_CONFIG_HOME/graphene/config.toml" "$log/config-$instance.toml"
    cp "$XDG_CONFIG_HOME/graphene/layouts/demo.toml" "$log/layout-$instance.toml"
    cp "$HOME/graphene/forecast.json" "$log/forecast.json"
    setsid sleep 60 > /dev/null 2>&1 &
    echo "$!" >> "$log/pids"
    echo "$$" >> "$log/pids"
    exec sleep 60
fi
shift
case "$1" in
    list)
        printf '{"windows":[{"tabs":[{"id":"tab-%s","panes":[{"id":"main"},{"id":"side"}]}]}]}\n' \
            "$(cat "$XDG_STATE_HOME/tab" 2>/dev/null)"
        ;;
    new-tab|open-layout)
        echo "$*" >> "$log/opened"
        echo "$(($(cat "$XDG_STATE_HOME/tab" 2>/dev/null || echo 0) + 1))" > "$XDG_STATE_HOME/tab"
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
            *) echo '~/graphene ❯ listening site ❯ fn main test result Finished development staging production done' ;;
        esac
        ;;
esac
"#,
        );
        self.executable(
            "xdotool",
            "echo \"$*\" >> \"$log/xdotool\"\n\
             if [ \"$1\" = key ]; then echo \"key $3\" >> \"$log/events\"; fi\n\
             case \"$1\" in\n\
             search) echo 4242; if [ -e \"$log/settings-open\" ]; then echo 4343; fi ;;\n\
             windowactivate) echo \"$3\" > \"$log/active\" ;;\n\
             getactivewindow) cat \"$log/active\" ;;\n\
             esac\n\
             if [ \"$3\" = ctrl+comma ]; then touch \"$log/settings-open\"; fi\n\
             if [ \"$3\" = ctrl+alt+w ]; then rm -f \"$log/settings-open\"; fi\n\
             if [ \"$3\" = ctrl+alt+f ]; then\n\
             url=$(sed -n 's/^base_url = \"\\(.*\\)\"/\\1/p' \"$(cat \"$log/config-home\")/graphene/config.toml\")\n\
             node -e 'fetch(process.argv[1], { method: \"POST\" })' \"$url\" > /dev/null 2>&1 &\n\
             fi\n",
        );
        // `$4` is `png:<file>`; fails for the file holding `FAIL_CAPTURE`.
        self.executable(
            "import",
            "echo \"$*\" >> \"$log/import\"\n\
             echo \"shot ${4##*/}\" >> \"$log/events\"\n\
             case \"$4\" in *\"${FAIL_CAPTURE:-nothing}\"*) exit 1 ;; esac\n\
             echo image > \"${4#png:}\"\n",
        );
    }

    fn command(&self, args: &[&str]) -> Command {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/screenshots.mjs");
        self.command_of(&script, args)
    }

    fn command_of(&self, script: &Path, args: &[&str]) -> Command {
        let mut command = Command::new("node");
        command
            .arg(script)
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
            .env("GRAPHENE_SCREENSHOTS_SETTLE_MS", "1")
            .env("GRAPHENE_PANE_ID", "pane-of-the-user")
            .env_remove("FAIL_CAPTURE")
            .env_remove("XAUTHORITY")
            .env_remove("GRAPHENE_RELEASE_VERSION")
            .stdin(Stdio::null());
        command
    }

    /// Runs the script writing to `out`, with more `args`.
    fn capture(&self, args: &[&str]) -> Output {
        let out = self.path("out");
        let mut all = vec!["--out", out.to_str().unwrap()];
        all.extend(args);
        self.command(&all).output().expect("run screenshots.mjs")
    }

    /// The files of `out`, relative to it, sorted.
    fn images(&self) -> Vec<String> {
        fn walk(root: &Path, folder: &Path, files: &mut Vec<String>) {
            for entry in fs::read_dir(folder).into_iter().flatten() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(root, &path, files);
                } else {
                    files.push(path.strip_prefix(root).unwrap().display().to_string());
                }
            }
        }
        let out = self.path("out");
        let mut files = Vec::new();
        walk(&out, &out, &mut files);
        files.sort();
        files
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

/// The images of `languages`, sorted as [`Sandbox::images`] lists them.
fn expected_images(languages: &[&str]) -> Vec<String> {
    let mut images = Vec::new();
    for language in languages {
        for scene in SCENES {
            for (appearance, _) in THEMES {
                images.push(format!("{language}/{scene}-{appearance}.png"));
            }
        }
    }
    images.sort();
    images
}

#[test]
fn builds_the_stable_release_and_writes_every_image() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let output = sandbox.capture(&["--languages", "en,fr,es,de,it"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        sandbox.log("cargo").trim(),
        format!(
            "{} build --release --bin graphene",
            env!("CARGO_MANIFEST_DIR")
        )
    );
    assert_eq!(sandbox.log("channel"), "stable\n");
    let images = sandbox.images();
    assert_eq!(
        images,
        expected_images(&LANGUAGES.map(|(folder, _)| folder))
    );
    assert_eq!(images.len(), 130);
    for name in images {
        assert_eq!(
            fs::read_to_string(sandbox.path("out").join(name)).unwrap(),
            "image\n"
        );
    }
    assert_eq!(sandbox.log("launches"), "--layout demo\n".repeat(10));
    assert!(String::from_utf8_lossy(&output.stdout).contains("captured 130 images in "));
    sandbox.assert_cleaned();
}

#[test]
fn captures_english_only_by_default() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let output = sandbox.capture(&[]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(sandbox.images(), expected_images(&["en"]));
}

#[test]
fn runs_each_window_under_the_demo_user_and_machine() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let output = sandbox.capture(&[]);
    assert!(output.status.success(), "{}", stderr(&output));
    let launches = sandbox.log("bwrap");
    assert_eq!(launches.lines().count(), THEMES.len(), "{launches}");
    for launch in launches.lines() {
        assert!(
            launch.contains("--unshare-uts --hostname demo "),
            "{launch}"
        );
        assert!(launch.contains("/passwd /etc/passwd "), "{launch}");
        assert!(launch.contains("/group /etc/group "), "{launch}");
    }
}

#[test]
fn gives_each_window_an_x_cookie_valid_on_the_demo_machine() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    // One entry of the local family: host "pc", display "0", a protocol and its cookie.
    let entry: &[u8] = b"\x01\x00\x00\x02pc\x00\x010\x00\x01p\x00\x01c";
    let authority = sandbox.path("user").join(".Xauthority");
    fs::write(&authority, entry).unwrap();
    let out = sandbox.path("out");
    let output = sandbox
        .command(&["--out", out.to_str().unwrap()])
        .output()
        .expect("run screenshots.mjs");
    assert!(output.status.success(), "{}", stderr(&output));
    let copy = fs::read(sandbox.path("log").join("xauthority")).expect("the copy");
    assert_eq!(copy[..2], [0xff, 0xff]);
    assert_eq!(copy[2..], entry[2..]);
    assert_eq!(fs::read(authority).unwrap(), entry);
}

#[test]
fn passes_the_version_being_released_to_the_build() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let out = sandbox.path("out");
    let output = sandbox
        .command(&["--out", out.to_str().unwrap(), "--languages", "en"])
        .env("GRAPHENE_RELEASE_VERSION", "1.2.3")
        .output()
        .expect("run screenshots.mjs");
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(sandbox.log("release-version"), "1.2.3\n");
}

#[test]
fn writes_to_the_assets_of_the_site_by_default() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    // A copy, so the images of the repository are not replaced.
    let repository = sandbox.path("repository");
    fs::create_dir_all(repository.join("scripts")).unwrap();
    let script = repository.join("scripts/screenshots.mjs");
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/screenshots.mjs"),
        &script,
    )
    .unwrap();
    let output = sandbox
        .command_of(&script, &["--languages", "en"])
        .output()
        .expect("run screenshots.mjs");
    assert!(output.status.success(), "{}", stderr(&output));
    let written = repository.join("site/src/assets/screenshots/en/overview-dark.png");
    assert!(written.is_file(), "{}", written.display());
}

#[test]
fn replaces_the_language_folders_of_the_output() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    for stale in ["en/removed-scene.png", "de/overview-dark.png", "kept.txt"] {
        let path = sandbox.path("out").join(stale);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "old").unwrap();
    }
    let output = sandbox.capture(&["--languages", "en,fr"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let mut expected = expected_images(&["en", "fr"]);
    expected.push("kept.txt".to_owned());
    expected.sort();
    assert_eq!(sandbox.images(), expected);
    assert_eq!(sandbox.log("launches").lines().count(), 4);
}

#[test]
fn refuses_a_wrong_list_of_languages_before_building() {
    if !node_available() {
        return;
    }
    for (languages, message) in [("en,pt", "unknown language \"pt\""), ("fr", "must hold en")] {
        let sandbox = Sandbox::new();
        let output = sandbox.capture(&["--languages", languages]);
        assert!(!output.status.success(), "{languages}");
        assert!(stderr(&output).contains(message), "{}", stderr(&output));
        assert!(sandbox.log("cargo").is_empty(), "{languages}");
        assert!(!sandbox.path("out").exists(), "{languages}");
    }
}

#[test]
fn captures_the_scenes_in_order_with_the_shortcuts_of_the_window() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let output = sandbox.capture(&["--languages", "en"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let instance = |appearance: &str| {
        [
            "key ctrl+shift+z".to_owned(),
            format!("shot overview-{appearance}.png"),
            "key ctrl+shift+j".to_owned(),
            format!("shot structured-{appearance}.png"),
            "key ctrl+shift+p".to_owned(),
            format!("shot palette-{appearance}.png"),
            "key Escape".to_owned(),
            "key ctrl+comma".to_owned(),
            format!("shot settings-{appearance}.png"),
            "key ctrl+alt+w".to_owned(),
            "key ctrl+shift+Prior".to_owned(),
            "key ctrl+shift+Prior".to_owned(),
            "key ctrl+shift+m".to_owned(),
            "key ctrl+shift+f".to_owned(),
            format!("shot command-blocks-{appearance}.png"),
            "key Escape".to_owned(),
            "key shift+Return".to_owned(),
            "key shift+Return".to_owned(),
            "key shift+Up".to_owned(),
            format!("shot prompt-editor-{appearance}.png"),
            format!("shot tabs-and-panes-{appearance}.png"),
            "key ctrl+shift+q".to_owned(),
            format!("shot persistence-{appearance}.png"),
            "key Escape".to_owned(),
            format!("shot ssh-{appearance}.png"),
            format!("shot profiles-and-layouts-{appearance}.png"),
            format!("shot remote-control-{appearance}.png"),
            format!("shot tmux-{appearance}.png"),
            "key ctrl+alt+f".to_owned(),
            format!("shot assistant-{appearance}.png"),
        ]
    };
    let expected: Vec<String> = THEMES
        .iter()
        .flat_map(|(appearance, _)| instance(appearance))
        .collect();
    assert_eq!(sandbox.log("events").lines().collect::<Vec<_>>(), expected);
}

#[test]
fn each_instance_is_isolated_from_the_user() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let output = sandbox.capture(&["--languages", "en"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let temporary = sandbox.path("tmp").display().to_string();
    let mut runtime_folders = Vec::new();
    for theme in ["graphene-night", "graphene-day"] {
        let env = sandbox.log(&format!("env-en-US-{theme}"));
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
        // HOME moved: without an authority file to copy, the path of the user's one stays.
        assert_eq!(
            value("XAUTHORITY"),
            sandbox.path("user/.Xauthority").display().to_string()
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
fn writes_the_configuration_and_files_of_the_demo() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let output = sandbox.capture(&["--languages", "en,fr,es,de,it"]);
    assert!(output.status.success(), "{}", stderr(&output));
    for (_, language) in LANGUAGES {
        for (_, theme) in THEMES {
            let instance = format!("{language}-{theme}");
            let config: toml::Table =
                toml::from_str(&sandbox.log(&format!("config-{instance}.toml")))
                    .expect("the configuration is TOML");
            assert_eq!(config["language"].as_str(), Some(language));
            assert_eq!(config["theme"]["name"].as_str(), Some(theme));
            assert_eq!(config["help"]["tips"].as_bool(), Some(false));
            assert_eq!(config["updates"]["check"].as_bool(), Some(false));
            assert_eq!(config["updates"]["whats_new"].as_bool(), Some(false));
            assert!(config["window"]["width"].as_integer().is_some());
            assert!(config["window"]["height"].as_integer().is_some());

            let layout: toml::Table =
                toml::from_str(&sandbox.log(&format!("layout-{instance}.toml")))
                    .expect("the layout is TOML");
            let tabs = layout["tab"].as_array().expect("tabs");
            assert_eq!(tabs.len(), 2);
            let split = tabs[0].get("split").expect("the first tab is split");
            for side in ["first", "second"] {
                assert!(split[side].get("cwd").is_some(), "{side} is a pane");
            }
        }
    }
    // The file of the structured view.
    serde_json::from_str::<serde_json::Value>(&sandbox.log("forecast.json"))
        .expect("the forecast is JSON");
}

#[test]
fn folds_the_first_block_with_the_keyboard_of_the_started_window() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let output = sandbox.capture(&["--languages", "en"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let typed = sandbox.log("typed");
    assert!(
        typed.starts_with("main ./build.sh\nmain ls\nmain ./test.sh\nside "),
        "{typed}"
    );
    assert!(typed.contains("\nmain cat forecast.json\n"), "{typed}");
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
fn captures_the_settings_in_their_own_window() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let output = sandbox.capture(&[]);
    assert!(output.status.success(), "{}", stderr(&output));
    let imports = sandbox.log("import");
    for line in imports.lines() {
        // The settings scene is taken from the second window, the others from the first.
        let window = if line.contains("/settings-") {
            "4343"
        } else {
            "4242"
        };
        assert!(line.starts_with(&format!("-window {window} ")), "{line}");
    }
}

#[test]
fn keeps_the_previous_images_when_a_capture_fails() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let previous = sandbox.path("out").join("en/overview-dark.png");
    fs::create_dir_all(previous.parent().unwrap()).unwrap();
    fs::write(&previous, "old").unwrap();
    let out = sandbox.path("out");
    let output = sandbox
        .command(&["--out", out.to_str().unwrap(), "--languages", "en,fr"])
        .env("FAIL_CAPTURE", "fr/palette-light")
        .output()
        .expect("run screenshots.mjs");
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("screenshots:"),
        "{}",
        stderr(&output)
    );
    assert_eq!(sandbox.images(), ["en/overview-dark.png"]);
    assert_eq!(fs::read_to_string(previous).unwrap(), "old");
    // What the failed window showed is kept, apart from the output.
    let failure = sandbox.path("tmp").join("graphene-screenshots-failure.png");
    assert!(
        stderr(&output).contains("graphene-screenshots-failure.png"),
        "{}",
        stderr(&output)
    );
    fs::remove_file(failure).expect("the capture of the failure");
    sandbox.assert_cleaned();
}

#[test]
fn refuses_to_run_without_a_display() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let out = sandbox.path("out");
    let output = sandbox
        .command(&["--out", out.to_str().unwrap()])
        .env_remove("DISPLAY")
        .output()
        .expect("run screenshots.mjs");
    assert!(!output.status.success());
    assert!(stderr(&output).contains("DISPLAY"), "{}", stderr(&output));
    assert!(sandbox.log("cargo").is_empty());
    assert!(!sandbox.path("out").exists());
}
