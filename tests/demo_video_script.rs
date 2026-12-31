//! Checks `scripts/demo-video.mjs` with a fake `cargo`, `graphene`, `xdotool`, `ffmpeg` and
//! `loginctl`: the scenes recorded and their titles, the outputs, the options, the locked
//! screen and the cleanup. The real video is checked by eye. Skipped when `node` is missing.
#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stderr,
    clippy::let_underscore_must_use
)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

const SCENES: [&str; 9] = [
    "blocks",
    "failures",
    "filter",
    "structured",
    "search",
    "palette",
    "panes",
    "persistence",
    "ssh",
];

/// A folder holding the fakes (`bin`), what they recorded (`log`), the temporary folder
/// of the script (`tmp`) and its output (`out`).
struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "graphene-demo-script-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        for folder in ["bin", "log", "tmp", "user", "target/release"] {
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

    fn executable(&self, path: &str, body: &str) {
        let path = self.path(path);
        let log = self.path("log").display().to_string();
        fs::write(&path, format!("#!/bin/sh\nlog='{log}'\n{body}")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn fakes(&self) {
        self.executable("bin/cargo", "echo \"$*\" >> \"$log/cargo\"\n");
        self.executable(
            "bin/bwrap",
            "while [ \"$1\" != -- ]; do shift; done\nshift\nexec \"$@\"\n",
        );
        self.executable("bin/tmux", "");
        self.executable("bin/ffprobe", "echo 2.5\n");
        self.executable("bin/loginctl", "echo \"LockedHint=${FAKE_LOCKED:-no}\"\n");
        self.executable(
            "target/release/graphene",
            r#"if [ "$1" != ctl ]; then
    echo "$XDG_CONFIG_HOME" > "$log/config-home"
    echo "$$" >> "$log/pids"
    exec sleep 60
fi
shift
case "$1" in
    list)
        printf '{"windows":[{"tabs":[{"id":"tab-%s","panes":[{"id":"main"}]}]}]}\n' \
            "$(cat "$log/tab" 2>/dev/null)"
        ;;
    new-tab) echo "$(($(cat "$log/tab" 2>/dev/null || echo 0) + 1))" > "$log/tab" ;;
    get-text)
        case "$*" in
            *--block*) printf '{"command":"%s"}\n' "$(cat "$log/line")" ;;
            *) echo '~/graphene ❯ listening site ❯' ;;
        esac
        ;;
esac
"#,
        );
        self.executable(
            "bin/xdotool",
            "case \"$1\" in\n\
             search) echo 4242 ;;\n\
             getactivewindow) echo 4242 ;;\n\
             type) printf '%s' \"$6\" > \"$log/line\"; echo \"type $6\" >> \"$log/events\" ;;\n\
             key) echo \"key $3\" >> \"$log/events\" ;;\n\
             esac\n",
        );
        // Recording: says it started, then waits for `q`. Otherwise writes its last
        // argument, keeping the titles and the list it was given.
        self.executable(
            "bin/ffmpeg",
            "for last; do :; done\n\
             echo \"$*\" >> \"$log/ffmpeg\"\n\
             case \"$*\" in\n\
             *x11grab*)\n\
               name=${last##*/}; name=${name%.mkv}\n\
               echo \"record $name\" >> \"$log/events\"\n\
               cp \"$(cat \"$log/config-home\")/graphene/config.toml\" \"$log/config-$name\"\n\
               echo frame=1\n\
               head -c 1 > /dev/null\n\
               [ \"$name\" = \"$FAIL_SCENE\" ] && exit 1 ;;\n\
             *)\n\
               cp ./*.ass parts.txt music.wav \"$log\" 2>/dev/null ;;\n\
             esac\n\
             echo video > \"$last\"\n",
        );
    }

    fn run(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/demo-video.mjs");
        let mut command = Command::new("node");
        command
            .arg(script)
            .arg("--out")
            .arg(self.path("out"))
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
            .env("XDG_SESSION_ID", "1")
            .env("GRAPHENE_DEMO_PACE", "0.001")
            .env_remove("XAUTHORITY")
            .env_remove("FAKE_LOCKED")
            .env_remove("FAIL_SCENE")
            .envs(env.iter().copied())
            .stdin(Stdio::null());
        command.output().expect("run demo-video.mjs")
    }

    fn outputs(&self) -> Vec<String> {
        let mut files: Vec<String> = fs::read_dir(self.path("out"))
            .into_iter()
            .flatten()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        files.sort();
        files
    }

    fn assert_cleaned(&self) {
        let left: Vec<_> = fs::read_dir(self.path("tmp")).unwrap().collect();
        assert!(left.is_empty(), "temporary folders left: {left:?}");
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
fn records_every_scene_and_writes_the_three_outputs() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let output = sandbox.run(&[], &[]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        sandbox.log("cargo").trim(),
        "build --release --bin graphene"
    );
    let events = sandbox.log("events");
    let recorded: Vec<&str> = events
        .lines()
        .filter_map(|line| line.strip_prefix("record "))
        .collect();
    assert_eq!(recorded, SCENES);
    // A command is typed, then run with the `Return` key.
    assert!(events.contains("type ls\nkey Return\n"), "{events}");
    for scene in SCENES {
        // The explanations are on for their scene only.
        let tips = format!("tips = {}", scene == "failures");
        assert!(
            sandbox.log(&format!("config-{scene}")).contains(&tips),
            "{scene}"
        );
        // Written on the plain band, without a box around it.
        let ass = sandbox.log(&format!("{scene}.ass"));
        assert!(ass.contains("Style: Banner,"), "{ass}");
        assert!(ass.contains(",1,1,0,0,2,40,40,24\n"), "{ass}");
    }
    let parts: Vec<String> = ["intro"]
        .iter()
        .chain(&SCENES)
        .chain(&["outro"])
        .map(|name| format!("file '{name}.mp4'"))
        .collect();
    assert_eq!(sandbox.log("parts.txt").lines().collect::<Vec<_>>(), parts);
    // The first card lasts as long as the introduction of the music, the last one fades out.
    let ffmpeg = sandbox.log("ffmpeg");
    assert!(ffmpeg.contains(":d=6.83:"), "{ffmpeg}");
    assert!(ffmpeg.contains("fade=t=out:st=1:d=5"), "{ffmpeg}");
    // Both cards show the icon, and the music starts at its full volume.
    assert_eq!(
        ffmpeg.matches("packaging/graphene.png").count(),
        2,
        "{ffmpeg}"
    );
    assert!(!ffmpeg.contains("afade=t=in"), "{ffmpeg}");
    let music = fs::read(sandbox.path("log/music.wav")).unwrap();
    assert_eq!(&music[..4], b"RIFF");
    assert!(music[44..].iter().any(|byte| *byte != 0));
    assert_eq!(
        sandbox.outputs(),
        [
            "demo-silent.mp4",
            "demo-x.mp4",
            "demo.gif",
            "demo.mp4",
            "timeline.txt"
        ]
    );
    let timeline = fs::read_to_string(sandbox.path("out/timeline.txt")).unwrap();
    assert!(
        timeline.starts_with(
            "0:00.0  intro
0:02.5  blocks
"
        ),
        "{timeline}"
    );
    assert!(
        timeline.ends_with(
            "0:27.5  end
"
        ),
        "{timeline}"
    );
    sandbox.assert_cleaned();
}

#[test]
fn records_the_chosen_scenes_in_french_without_music() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    fs::create_dir_all(sandbox.path("out")).unwrap();
    fs::write(sandbox.path("out/demo.mp4"), "stale").unwrap();
    let args = [
        "--scenes",
        "ssh,blocks",
        "--language",
        "fr",
        "--music",
        "none",
        "--no-build",
    ];
    let output = sandbox.run(&args, &[]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(sandbox.log("cargo").is_empty());
    assert!(
        sandbox
            .log("blocks.ass")
            .contains("Chaque commande est un bloc")
    );
    // In the order of the script, not of the option.
    let parts = "file 'intro.mp4'\nfile 'blocks.mp4'\nfile 'ssh.mp4'\nfile 'outro.mp4'\n";
    assert_eq!(sandbox.log("parts.txt"), parts);
    assert_eq!(
        sandbox.outputs(),
        ["demo-silent.mp4", "demo.gif", "timeline.txt"]
    );
}

#[test]
fn types_nothing_on_a_locked_screen() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let output = sandbox.run(&[], &[("FAKE_LOCKED", "yes")]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("locked"), "{}", stderr(&output));
    assert!(sandbox.log("events").is_empty());
    assert!(sandbox.log("cargo").is_empty());
}

#[test]
fn writes_nothing_when_a_recording_fails() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let output = sandbox.run(&[], &[("FAIL_SCENE", "filter")]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("failed to record"),
        "{}",
        stderr(&output)
    );
    assert!(sandbox.outputs().is_empty());
    sandbox.assert_cleaned();
}

#[test]
fn refuses_unknown_choices_before_building() {
    if !node_available() {
        return;
    }
    for (option, value) in [
        ("--scenes", "nope"),
        ("--language", "pt"),
        ("--theme", "blue"),
    ] {
        let sandbox = Sandbox::new();
        let output = sandbox.run(&[option, value], &[]);
        assert!(!output.status.success(), "{option}");
        assert!(stderr(&output).contains(value), "{}", stderr(&output));
        assert!(sandbox.log("cargo").is_empty(), "{option}");
    }
}

#[test]
fn puts_a_music_on_the_recorded_video_without_recording() {
    if !node_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let track = sandbox.path("my track.mp3");
    fs::write(&track, "music").unwrap();
    let args = ["--music-only", "--music", track.to_str().unwrap()];
    let missing = sandbox.run(&args, &[]);
    assert!(!missing.status.success());
    assert!(stderr(&missing).contains("record the video first"));

    fs::create_dir_all(sandbox.path("out")).unwrap();
    fs::write(sandbox.path("out/demo-silent.mp4"), "video").unwrap();
    let output = sandbox.run(&args, &[]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        sandbox.outputs(),
        ["demo-silent.mp4", "demo-x.mp4", "demo.mp4"]
    );
    let ffmpeg = sandbox.log("ffmpeg");
    assert!(ffmpeg.contains("my track.mp3"), "{ffmpeg}");
    // The version for a post skips the start of the first card, music included.
    assert!(ffmpeg.contains("-ss 5.33 -i demo.mp4"), "{ffmpeg}");
    assert!(ffmpeg.contains("afade=t=out:st=0:d=5"), "{ffmpeg}");
    assert!(sandbox.log("events").is_empty());
    assert!(sandbox.log("cargo").is_empty());
    sandbox.assert_cleaned();
}
