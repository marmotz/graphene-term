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
    cp "$XDG_STATE_HOME/graphene/help.json" "$log/help-$instance.json"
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
        // Writes its last argument, `png:<file>`.
        self.executable(
            "montage",
            "echo \"$*\" >> \"$log/montage\"\n\
             for last; do :; done\n\
             echo image > \"${last#png:}\"\n",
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
        Self::images_of(&self.path("out"))
    }

    /// The files of `out`, relative to it, sorted.
    fn images_of(out: &Path) -> Vec<String> {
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
        let mut files = Vec::new();
        walk(out, out, &mut files);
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

/// The built-in themes, as the application declares them.
fn built_in_themes() -> Vec<String> {
    let source =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/theme/mod.rs")).unwrap();
    let list = source.split("const BUILT_IN").nth(1).unwrap();
    let list = list.split("\n];").next().unwrap();
    list.split("themes/")
        .skip(1)
        .map(|rest| rest.split(".toml").next().unwrap().to_owned())
        .collect()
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
    images.push("themes.png".to_owned());
    images.sort();
    images
}

/// The configuration, the layout and the files written for every instance.
fn assert_demo_files(sandbox: &Sandbox) {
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

            let help: serde_json::Value =
                serde_json::from_str(&sandbox.log(&format!("help-{instance}.json")))
                    .expect("help.json is JSON");
            assert_eq!(help["onboarding_seen"].as_bool(), Some(true));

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

/// Each window runs under the demo user and machine.
fn assert_demo_user_and_machine(sandbox: &Sandbox) {
    let launches = sandbox.log("bwrap");
    assert_eq!(launches.lines().count(), THEMES.len() + 1, "{launches}");
    for launch in launches.lines() {
        assert!(
            launch.contains("--unshare-uts --hostname demo "),
            "{launch}"
        );
        assert!(launch.contains("/passwd /etc/passwd "), "{launch}");
        assert!(launch.contains("/group /etc/group "), "{launch}");
    }
}

/// The scenes, in order, with the shortcuts of the window.
fn assert_scenes_in_order(sandbox: &Sandbox) {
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
    let mut expected: Vec<String> = THEMES
        .iter()
        .flat_map(|(appearance, _)| instance(appearance))
        .collect();
    expected.extend(
        built_in_themes()
            .iter()
            .map(|name| format!("shot {name}.png")),
    );
    assert_eq!(sandbox.log("events").lines().collect::<Vec<_>>(), expected);
}

/// Nothing of the user reaches an instance.
fn assert_isolated_instances(sandbox: &Sandbox) {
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

/// The first block is folded with the keyboard of the started window.
fn assert_fold_in_the_started_window(sandbox: &Sandbox) {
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

/// The settings are captured in their own window.
fn assert_settings_window(sandbox: &Sandbox) {
    let imports = sandbox.log("import");
    for line in imports.lines() {
        // The settings scene is taken from the second window, the others from the first.
        // The window of the themes image is another instance, with its only window.
        let window = if line.contains("/settings-") {
            "4343"
        } else {
            "4242"
        };
        assert!(line.starts_with(&format!("-window {window} ")), "{line}");
    }
}

/// One capture of every language: what is built, the images and the configuration of each
/// instance.
#[test]
fn builds_the_stable_release_and_writes_every_image_and_configuration() {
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
    assert_eq!(images.len(), 131);
    for name in images {
        assert_eq!(
            fs::read_to_string(sandbox.path("out").join(name)).unwrap(),
            "image\n"
        );
    }
    assert_eq!(
        sandbox.log("launches"),
        "--layout demo\n".repeat(10) + "--layout themes\n"
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("captured 131 images in "));
    sandbox.assert_cleaned();
    assert_demo_files(&sandbox);
}

/// One capture without any option, from a copy of the script so the images of the
/// repository are not replaced: English only, to the assets of the site.
#[test]
fn captures_english_to_the_assets_of_the_site_by_default() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let repository = sandbox.path("repository");
    fs::create_dir_all(repository.join("scripts")).unwrap();
    let script = repository.join("scripts/screenshots.mjs");
    fs::create_dir_all(repository.join("src/theme")).unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/theme/mod.rs"),
        repository.join("src/theme/mod.rs"),
    )
    .unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/screenshots.mjs"),
        &script,
    )
    .unwrap();
    // The language folders are replaced, the other files stay.
    let out = repository.join("site/src/assets/screenshots");
    for stale in ["en/removed-scene.png", "de/overview-dark.png", "kept.txt"] {
        let path = out.join(stale);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "old").unwrap();
    }
    let output = sandbox
        .command_of(&script, &[])
        .output()
        .expect("run screenshots.mjs");
    assert!(output.status.success(), "{}", stderr(&output));
    let mut expected = expected_images(&["en"]);
    expected.push("kept.txt".to_owned());
    expected.sort();
    assert_eq!(Sandbox::images_of(&out), expected);
    assert_eq!(sandbox.log("launches").lines().count(), THEMES.len() + 1);
    assert_demo_user_and_machine(&sandbox);
    assert_isolated_instances(&sandbox);
    assert_fold_in_the_started_window(&sandbox);
    assert_scenes_in_order(&sandbox);
    assert_settings_window(&sandbox);
}

#[test]
fn captures_the_themes_alone_without_touching_the_other_images() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let previous = sandbox.path("out").join("en/overview-dark.png");
    fs::create_dir_all(previous.parent().unwrap()).unwrap();
    fs::write(&previous, "old").unwrap();
    let output = sandbox.capture(&["--themes-only"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(sandbox.images(), ["en/overview-dark.png", "themes.png"]);
    assert_eq!(fs::read_to_string(previous).unwrap(), "old");
    assert_eq!(sandbox.log("launches"), "--layout themes\n");
    let themes = built_in_themes();
    assert_eq!(themes.len(), 20);
    let montage = sandbox.log("montage");
    let mut at = 0;
    for name in themes {
        let label = format!("-label {name} ");
        at += montage[at..]
            .find(&label)
            .expect("a label per theme, in order");
    }
    sandbox.assert_cleaned();
}

#[test]
fn passes_the_release_version_and_the_x_cookie_of_the_user_on() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    // One entry of the local family: host "pc", display "0", a protocol and its cookie.
    let entry: &[u8] = b"\x01\x00\x00\x02pc\x00\x010\x00\x01p\x00\x01c";
    let authority = sandbox.path("user").join(".Xauthority");
    fs::write(&authority, entry).unwrap();
    let out = sandbox.path("out");
    // Stopped at the first image: everything checked here happens before.
    let output = sandbox
        .command(&["--out", out.to_str().unwrap(), "--languages", "en"])
        .env("GRAPHENE_RELEASE_VERSION", "1.2.3")
        .env("FAIL_CAPTURE", "overview")
        .output()
        .expect("run screenshots.mjs");
    assert!(
        sandbox.log("events").contains("shot overview-dark.png"),
        "{}",
        stderr(&output)
    );
    assert_eq!(sandbox.log("release-version"), "1.2.3\n");
    let copy = fs::read(sandbox.path("log").join("xauthority")).expect("the copy");
    assert_eq!(copy[..2], [0xff, 0xff]);
    assert_eq!(copy[2..], entry[2..]);
    assert_eq!(fs::read(authority).unwrap(), entry);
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
        .command(&["--out", out.to_str().unwrap(), "--languages", "en"])
        .env("FAIL_CAPTURE", "en/palette-light")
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
fn refuses_to_run_before_building() {
    if !node_available() {
        return;
    }
    for (languages, display, message) in [
        ("en,pt", true, "unknown language \"pt\""),
        ("fr", true, "must hold en"),
        ("en", false, "DISPLAY"),
    ] {
        let sandbox = Sandbox::new();
        let out = sandbox.path("out");
        let mut command =
            sandbox.command(&["--out", out.to_str().unwrap(), "--languages", languages]);
        if !display {
            command.env_remove("DISPLAY");
        }
        let output = command.output().expect("run screenshots.mjs");
        assert!(!output.status.success(), "{message}");
        assert!(stderr(&output).contains(message), "{}", stderr(&output));
        assert!(sandbox.log("cargo").is_empty(), "{message}");
        assert!(!out.exists(), "{message}");
    }
}
