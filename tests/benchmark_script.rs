//! Checks the Markdown rendering of `scripts/benchmark-terminals.py` on a fixture and
//! that its payloads write a measurement and their grid, that every terminal is launched
//! with the same grid, that the startup steps of Graphene are read and recorded, that
//! `compare` shows the changes between two results, and that `run` builds Graphene in
//! release mode.
//! Skipped when `python3` is missing.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::let_underscore_must_use
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "graphene-benchmark-script-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn manifest_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn python_available() -> bool {
    let found = Command::new("python3")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success());
    if !found {
        eprintln!("skipping: python3 is not available");
    }
    found
}

fn script(args: &[&str]) -> Output {
    Command::new("python3")
        .arg(manifest_dir().join("scripts/benchmark-terminals.py"))
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("run benchmark-terminals.py")
}

fn render_fixture() -> String {
    let fixture = manifest_dir().join("tests/fixtures/benchmark-results.json");
    let output = script(&["render", fixture.to_str().unwrap()]);
    assert!(
        output.status.success(),
        "render failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

/// The measurement and the grid line a payload wrote.
fn read_result(path: &Path) -> (f64, String) {
    let text = fs::read_to_string(path).expect("result file written");
    let mut lines = text.lines();
    let value = lines
        .next()
        .expect("measurement line")
        .parse()
        .expect("result is a number");
    (value, lines.next().expect("grid line").to_owned())
}

/// Runs `code` with the script imported as `bt`, and returns its stdout.
fn python(code: &str, env: &[(&str, &Path)]) -> String {
    let prelude = format!(
        "import importlib.util, json, sys\n\
         spec = importlib.util.spec_from_file_location('bt', {:?})\n\
         bt = importlib.util.module_from_spec(spec)\n\
         spec.loader.exec_module(bt)\n",
        manifest_dir().join("scripts/benchmark-terminals.py")
    );
    let mut command = Command::new("python3");
    command.arg("-c").arg(prelude + code).stdin(Stdio::null());
    for (name, value) in env {
        command.env(name, value);
    }
    let output = command.output().expect("run python3");
    assert!(
        output.status.success(),
        "python failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn renders_the_table_header() {
    if !python_available() {
        return;
    }
    let table = render_fixture();
    let mut lines = table.lines();
    assert_eq!(
        lines.next(),
        Some(
            "| Terminal | Throughput (s) | Refresh rate (fps) | Startup (ms) \
             | Memory idle (MiB) | Memory under load (MiB) |"
        )
    );
    assert_eq!(lines.next(), Some("|---|---|---|---|---|---|"));
}

#[test]
fn puts_graphene_first_in_bold_with_medians_and_best_values() {
    if !python_available() {
        return;
    }
    let table = render_fixture();
    let rows: Vec<&str> = table.lines().skip(2).take(3).collect();
    assert_eq!(
        rows,
        [
            "| **Graphene** | 1.50 | **120.0** | 85 | **60.0** | **92.0** |",
            "| Alacritty | **1.00** | 100.0 | **72** | 80.0 | 111.0 |",
            "| GNOME Terminal | n/a | 61.0 | 205 | 101.0 | n/a |",
        ]
    );
}

#[test]
fn prints_the_machine_block() {
    if !python_available() {
        return;
    }
    let table = render_fixture();
    for line in [
        "Machine:",
        "- CPU: Test CPU 9000",
        "- GPU: Test GPU",
        "- Kernel: 6.0.0-test",
        "- Session: x11",
        "- Resolution: 1920x1080",
        "- Runs: median of 3",
        "- Versions: graphene 0.1.3, alacritty 0.17.0, GNOME Terminal 3.60.0",
        "- Grid: 100x30 cells",
        "- Grid mismatch: GNOME Terminal ran at 98x30",
    ] {
        assert!(table.contains(line), "missing {line:?} in:\n{table}");
    }
    assert_eq!(table.matches("Grid mismatch").count(), 1, "{table}");
}

#[test]
fn details_the_memory_of_the_window_and_the_server() {
    if !python_available() {
        return;
    }
    let table = render_fixture();
    let detail: Vec<&str> = table
        .lines()
        .skip_while(|line| *line != "Memory detail:")
        .skip(2)
        .take_while(|line| !line.is_empty())
        .collect();
    assert_eq!(
        detail,
        [
            "| Terminal | Idle: window (MiB) | Idle: server (MiB) \
             | Under load: window (MiB) | Under load: server (MiB) |",
            "|---|---|---|---|---|",
            "| Graphene | 45.0 | 15.0 | 60.0 | 32.0 |",
        ]
    );
}

#[test]
fn renders_older_results_without_the_memory_detail() {
    if !python_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let old = sandbox.0.join("old.json");
    fs::write(
        &old,
        r#"{"terminals": [{"name": "Graphene", "runs": {"memory_idle": [60.0]}}]}"#,
    )
    .unwrap();
    let output = script(&["render", old.to_str().unwrap()]);
    assert!(
        output.status.success(),
        "render failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let table = String::from_utf8(output.stdout).unwrap();
    assert!(table.contains("| **60.0** |"), "{table}");
    assert!(!table.contains("Memory detail"), "{table}");
    assert!(!table.contains("Startup steps"), "{table}");
}

#[test]
fn adds_the_server_memory_without_the_payload() {
    if !python_available() {
        return;
    }
    // Window 10 with a child 11; server 20 with the payload 21 and a shell 22.
    let out = python(
        "table = {10: (1, 'w'), 11: (10, 'x'), 20: (1, 's'), 21: (20, 'p'), 22: (20, 'sh')}\n\
         bt.is_payload = lambda pid: pid == 21\n\
         bt.pss_mib = lambda pids: float(sum(pids))\n\
         both = bt.sample_memory(10, 20, table)\n\
         alone = bt.sample_memory(10, None, table)\n\
         print(json.dumps([both.window, both.server, both.total, alone.server, alone.total]))",
        &[],
    );
    assert_eq!(out.trim(), "[21.0, 42.0, 63.0, null, 21.0]");
}

#[test]
#[cfg(target_os = "linux")]
fn finds_the_server_of_the_measured_binary_and_refuses_a_running_one() {
    if !python_available() {
        return;
    }
    let sandbox = Sandbox::new();
    // The server leaves on its own when no window connects, and is killed before that.
    let out = python(
        &format!(
            "import os, subprocess, time\n\
             binary = {binary:?}\n\
             bt.refuse_running_server()\n\
             server = subprocess.Popen([binary, '--mux'], stdin=subprocess.DEVNULL)\n\
             try:\n\
             \x20   deadline = time.monotonic() + 5\n\
             \x20   while not bt.dev_server_socket().exists() and time.monotonic() < deadline:\n\
             \x20       time.sleep(0.05)\n\
             \x20   found = [server.pid in bt.mux_servers(binary),\n\
             \x20            server.pid in bt.mux_servers(binary, {{server.pid}}),\n\
             \x20            server.pid in bt.mux_servers('/bin/sh')]\n\
             \x20   try:\n\
             \x20       bt.refuse_running_server()\n\
             \x20       found.append('accepted')\n\
             \x20   except SystemExit as error:\n\
             \x20       found.append('already listening' in str(error))\n\
             finally:\n\
             \x20   server.kill()\n\
             \x20   server.wait()\n\
             print(json.dumps(found))",
            binary = env!("CARGO_BIN_EXE_graphene")
        ),
        &[
            ("XDG_RUNTIME_DIR", &sandbox.0),
            ("XDG_CONFIG_HOME", &sandbox.0),
            ("XDG_STATE_HOME", &sandbox.0),
        ],
    );
    assert_eq!(out.trim(), "[true, false, false, true]");
}

#[test]
#[cfg(target_os = "linux")]
fn a_launch_counts_its_server_and_waits_for_its_end() {
    if !python_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let pid_file = sandbox.0.join("server.pid");
    // The "window" leaves a detached "server" behind, which outlives it.
    let out = python(
        &format!(
            "import os\n\
             pid_file = {pid_file:?}\n\
             def servers(binary, exclude=()):\n\
             \x20   try:\n\
             \x20       pid = int(open(pid_file).read())\n\
             \x20   except (OSError, ValueError):\n\
             \x20       return []\n\
             \x20   return [pid] if os.path.exists(f'/proc/{{pid}}') else []\n\
             bt.mux_servers = servers\n\
             t = bt.Terminal({{'name': 'Fake', 'version': ['-c', ':'], 'prefix': ['-c'], 'mux': True}}, '/bin/sh')\n\
             elapsed, peak, sampled = t.launch(\n\
             \x20   [f'(sleep 2 & echo $! > {{pid_file}}); sleep 0.6'], sample_at=0.3)\n\
             print(json.dumps([elapsed < 1.5, peak.server > 0, sampled.server > 0,\n\
             \x20                 sampled.total > sampled.window, bool(servers(''))]))",
            pid_file = pid_file.display().to_string()
        ),
        &[("XDG_RUNTIME_DIR", &sandbox.0)],
    );
    assert_eq!(out.trim(), "[true, true, true, true, false]");
}

#[test]
fn lists_the_startup_steps_in_the_order_they_happen() {
    if !python_available() {
        return;
    }
    let table = render_fixture();
    let detail: Vec<&str> = table
        .lines()
        .skip_while(|line| !line.starts_with("Startup steps of"))
        .take_while(|line| *line != "Machine:")
        .filter(|line| !line.is_empty())
        .collect();
    assert_eq!(
        detail,
        [
            "Startup steps of Graphene (ms since the start of `main`):",
            "| Step | Time (ms) |",
            "|---|---|",
            "| window created | 21.0 |",
            "| first PTY output | 51.0 |",
            "| first frame drawn after PTY output | 66.0 |",
        ]
    );
}

#[test]
fn reads_the_startup_marks_of_a_log() {
    if !python_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let log = sandbox.0.join("perf.log");
    let line = |level: &str, target: &str, text: &str| {
        format!("[2026-01-01T00:00:00Z {level} {target}] {text}\n")
    };
    let perf = |text: &str| line("DEBUG", "graphene::perf", text);
    fs::write(
        &log,
        [
            perf("window created: 20.5 ms"),
            line("WARN ", "graphene::app", "retrying: 3 ms"),
            perf("120 redraws: mean 1.20 ms, longest 3.40 ms"),
            perf("first frame drawn after PTY output: 66.0 ms"),
            perf("window created: 900.0 ms"),
        ]
        .concat(),
    )
    .unwrap();
    let out = python(
        &format!(
            "print(json.dumps([bt.read_perf_marks({log:?}), bt.read_perf_marks({log:?} + '.no')]))",
            log = log.display().to_string()
        ),
        &[],
    );
    assert_eq!(
        out.trim(),
        "[{\"window created\": 20.5, \"first frame drawn after PTY output\": 66.0}, {}]"
    );
}

#[test]
#[cfg(target_os = "linux")]
fn a_launch_with_a_perf_log_enables_the_marks_and_keeps_stderr() {
    if !python_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let log = sandbox.0.join("perf.log");
    let out = python(
        &format!(
            "t = bt.Terminal({{'name': 'Fake', 'version': ['-c', ':'], 'prefix': ['-c']}}, '/bin/sh')\n\
             t.launch(['echo \"$RUST_LOG $RUST_LOG_STYLE\" >&2'], perf_log={log:?})\n\
             print(open({log:?}).read())",
            log = log.display().to_string()
        ),
        &[],
    );
    assert_eq!(out.trim(), "graphene::perf=debug never");
}

#[test]
fn records_the_startup_steps_of_each_run() {
    if !python_available() {
        return;
    }
    // The second run misses the followed mark, and the file of the first is not reused.
    let out = python(
        "class Fake:\n\
         \x20   name, mux, pixels, runs = 'Fake', True, False, 0\n\
         \x20   def prepare(self, workdir): pass\n\
         \x20   def set_grid(self, columns, lines): pass\n\
         \x20   def launch(self, command, sample_at=None, perf_log=None):\n\
         \x20       if perf_log is None:\n\
         \x20           return None, None, None\n\
         \x20       assert command == bt.STARTUP_COMMAND\n\
         \x20       self.runs += 1\n\
         \x20       steps = ['window created: 10.0 ms']\n\
         \x20       if self.runs == 1:\n\
         \x20           steps.append(bt.FIRST_FRAME + ': 40.0 ms')\n\
         \x20       with open(perf_log, 'w') as log:\n\
         \x20           log.writelines(f'[t DEBUG graphene::perf] {s}\\n' for s in steps)\n\
         \x20       return 2.0, None, None\n\
         data, _, steps = bt.measure(Fake(), 'unused', 2, [100, 30])\n\
         print(json.dumps([data['startup_first_frame'], steps]))",
        &[],
    );
    assert_eq!(
        out.trim(),
        "[[40.0, null], {\"window created\": [10.0, 10.0], \
         \"first frame drawn after PTY output\": [40.0, null]}]"
    );
}

/// Writes two results files and runs `compare` on them: (success, stdout, stderr).
fn compare(old: &str, new: &str) -> (bool, String, String) {
    let sandbox = Sandbox::new();
    let paths = [sandbox.0.join("old.json"), sandbox.0.join("new.json")];
    fs::write(&paths[0], old).unwrap();
    fs::write(&paths[1], new).unwrap();
    let output = script(&[
        "compare",
        paths[0].to_str().unwrap(),
        paths[1].to_str().unwrap(),
    ]);
    (
        output.status.success(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn compare_shows_the_changes_in_percent() {
    if !python_available() {
        return;
    }
    let old = r#"{"machine": {"cpu": "A"}, "grid": [100, 30], "terminals": [{
        "name": "Graphene", "version": "graphene 1.0.0",
        "runs": {"throughput": [2.0], "fps": [100.0, 120.0, 80.0], "startup": [null],
                 "memory_idle": [80.0], "memory_idle_server": [20.0],
                 "startup_first_frame": [50.0]},
        "startup_steps": {"window created": [20.0], "gone": [5.0]}}]}"#;
    let new = r#"{"machine": {"cpu": "A"}, "grid": [100, 30], "terminals": [{
        "name": "Graphene", "version": "graphene 1.1.0",
        "runs": {"throughput": [1.5], "fps": [100.0], "startup": [70.0],
                 "memory_idle": [88.0], "memory_idle_server": [20.0],
                 "startup_first_frame": [null]},
        "startup_steps": {"first PTY output": [40.0], "window created": [25.0]}}]}"#;
    let (success, stdout, stderr) = compare(old, new);
    assert!(success, "{stderr}");
    assert_eq!(stderr, "");
    assert_eq!(
        stdout.lines().collect::<Vec<_>>(),
        [
            "Graphene:",
            "",
            "| Metric | graphene 1.0.0 | graphene 1.1.0 | Change |",
            "|---|---|---|---|",
            "| Throughput (s) | 2.00 | 1.50 | -25.0% |",
            "| Refresh rate (fps) | 100.0 | 100.0 | 0.0% |",
            "| Startup (ms) | n/a | 70 | n/a |",
            "| Memory idle (MiB) | 80.0 | 88.0 | +10.0% |",
            "| Idle: server (MiB) | 20.0 | 20.0 | 0.0% |",
            "| First frame (ms) | 50.0 | n/a | n/a |",
            "",
            "Startup steps of Graphene (ms since the start of `main`):",
            "",
            "| Step | graphene 1.0.0 | graphene 1.1.0 | Change |",
            "|---|---|---|---|",
            "| window created | 20.0 | 25.0 | +25.0% |",
            "| first PTY output | n/a | 40.0 | n/a |",
            "| gone | 5.0 | n/a | n/a |",
        ]
    );
}

#[test]
fn compare_warns_without_failing_when_results_do_not_compare() {
    if !python_available() {
        return;
    }
    let old = r#"{"machine": {"cpu": "A", "gpu": "G"}, "grid": [100, 30], "terminals": [
        {"name": "Graphene", "runs": {"memory_idle": [60.0]}},
        {"name": "Kitty", "runs": {"memory_idle": [60.0]}}]}"#;
    let new = r#"{"machine": {"cpu": "B", "gpu": "G"}, "grid": [120, 40], "terminals": [
        {"name": "Graphene", "runs": {"memory_idle": [600.0], "memory_idle_server": [9.0]}}]}"#;
    let (success, stdout, stderr) = compare(old, new);
    assert!(success, "{stderr}");
    assert!(
        stdout.contains("| Memory idle (MiB) | 60.0 | 600.0 | +900.0% |"),
        "{stdout}"
    );
    assert_eq!(
        stderr.lines().collect::<Vec<_>>(),
        [
            "warning: the machine differs: cpu was 'A', is 'B'",
            "warning: the grid differs: [100, 30] then [120, 40]",
            "warning: Kitty is in one result only: not compared",
            "warning: the memory of Graphene counts its server in one result only: \
             the memory figures do not compare",
        ]
    );
}

#[test]
fn compare_fails_without_a_common_terminal() {
    if !python_available() {
        return;
    }
    let (success, stdout, stderr) = compare(
        r#"{"terminals": [{"name": "Kitty"}]}"#,
        r#"{"terminals": [{"name": "Graphene"}]}"#,
    );
    assert!(!success);
    assert_eq!(stdout, "");
    assert!(
        stderr.contains("no terminal is in both results"),
        "{stderr}"
    );
}

#[test]
fn run_creates_the_folder_of_the_results() {
    if !python_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let out = sandbox.0.join("benchmarks/1.0.0.json");
    // Nothing is built nor launched: only what `run` does with the measures.
    python(
        &format!(
            "import argparse, contextlib, io\n\
             bt.sys.platform = 'linux'\n\
             bt.refuse_running_server = lambda: None\n\
             bt.graphene_binary = lambda: 'graphene'\n\
             bt.shakespeare_file = lambda: 'unused'\n\
             bt.machine_info = lambda: {{}}\n\
             bt.Terminal.read_version = lambda self, args: 'graphene 1.0.0'\n\
             bt.measure = lambda *args: ({{}}, [], {{}})\n\
             args = argparse.Namespace(terminals='graphene', runs=1, out={out:?}, columns=100, lines=30)\n\
             with contextlib.redirect_stdout(io.StringIO()):\n\
             \x20   bt.command_run(args)",
            out = out.display().to_string()
        ),
        &[],
    );
    let text = fs::read_to_string(&out).expect("results written");
    assert!(text.contains("graphene 1.0.0"), "{text}");
}

#[test]
fn every_terminal_is_launched_with_the_grid() {
    if !python_available() {
        return;
    }
    let commands = python(
        "out = {}\n\
         for spec in bt.TERMINALS:\n\
         \x20   t = bt.Terminal(spec, spec['binary'])\n\
         \x20   t.extra = {'config': 'CONFIG'}\n\
         \x20   t.set_grid(123, 45, 999, 777)\n\
         \x20   out[spec['name']] = ' '.join(t.command(['prog']))\n\
         print(json.dumps(out))",
        &[],
    );
    let expected = [
        ("Graphene", "graphene --columns 123 --lines 45 -e prog"),
        (
            "Alacritty",
            "alacritty -o window.dimensions.columns=123 -o window.dimensions.lines=45 -e prog",
        ),
        (
            "Kitty",
            "kitty -o remember_window_size=no -o initial_window_width=123c \
             -o initial_window_height=45c prog",
        ),
        (
            "WezTerm",
            "wezterm --config initial_cols=123 --config initial_rows=45 start \
             --always-new-process -- prog",
        ),
        (
            "Terminator",
            "terminator -u -g CONFIG --geometry=999x777 -x prog",
        ),
        (
            "GNOME Terminal",
            "gnome-terminal --wait --geometry=123x45 -- prog",
        ),
    ];
    for (name, command) in expected {
        assert!(
            commands.contains(&format!("{name:?}: {command:?}")),
            "{name} not launched with {command:?}: {commands}"
        );
    }
    for dropped in ["foot", "Konsole"] {
        assert!(
            !commands.contains(&format!("{dropped:?}:")),
            "{dropped} should not be benchmarked: {commands}"
        );
    }
}

#[test]
fn terminator_config_copies_the_user_config_unmaximized() {
    if !python_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let home = sandbox.0.join("config");
    fs::create_dir_all(home.join("terminator")).unwrap();
    fs::write(
        home.join("terminator/config"),
        "[global_config]\n  window_state = maximise\n  borderless = True\n[profiles]\n",
    )
    .unwrap();
    let path = python(
        &format!(
            "print(bt.terminator_config({:?})['config'])",
            sandbox.0.display().to_string()
        ),
        &[("XDG_CONFIG_HOME", &home)],
    );
    assert_eq!(
        fs::read_to_string(path.trim()).unwrap(),
        "[global_config]\n  window_state = normal\n  borderless = True\n[profiles]\n"
    );

    let empty = sandbox.0.join("empty");
    let path = python(
        &format!(
            "print(bt.terminator_config({:?})['config'])",
            sandbox.0.display().to_string()
        ),
        &[("XDG_CONFIG_HOME", &empty)],
    );
    assert_eq!(
        fs::read_to_string(path.trim()).unwrap(),
        "[global_config]\n  window_state = normal\n"
    );
}

#[test]
fn fire_payload_writes_a_positive_frame_rate() {
    if !python_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let result = sandbox.0.join("fire");
    let output = script(&[
        "payload",
        "fire",
        "--duration",
        "0.2",
        "--result",
        result.to_str().unwrap(),
    ]);
    assert!(
        output.status.success(),
        "fire payload failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!output.stdout.is_empty());
    // Not a terminal: the payload falls back to 80x24.
    let (fps, grid) = read_result(&result);
    assert!(fps > 0.0);
    assert_eq!(grid, "80 24");
}

#[test]
fn throughput_payload_writes_a_positive_duration() {
    if !python_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let text = sandbox.0.join("text.txt");
    fs::write(
        &text,
        "To be, or not to be, that is the question.\n".repeat(2000),
    )
    .unwrap();
    let result = sandbox.0.join("throughput");
    let output = script(&[
        "payload",
        "throughput",
        "--file",
        text.to_str().unwrap(),
        "--result",
        result.to_str().unwrap(),
    ]);
    assert!(
        output.status.success(),
        "throughput payload failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        output.stdout.len(),
        fs::metadata(&text).unwrap().len() as usize
    );
    let (duration, grid) = read_result(&result);
    assert!(duration > 0.0);
    assert_eq!(grid, "80 24");
}

/// Runs `run --terminals graphene` with a fake `cargo` first on `PATH`. `run` measures
/// Linux processes only: on other systems it stops before building. The fake records
/// its arguments and working directory, then exits with `exit_code`.
#[cfg(target_os = "linux")]
fn run_with_fake_cargo(sandbox: &Sandbox, exit_code: i32) -> (Output, String) {
    use std::os::unix::fs::PermissionsExt;

    let bin = sandbox.0.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let log = sandbox.0.join("cargo.log");
    let cargo = bin.join("cargo");
    fs::write(
        &cargo,
        format!(
            "#!/bin/sh\necho \"$PWD $*\" > '{}'\nexit {exit_code}\n",
            log.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let output = Command::new("python3")
        .arg(manifest_dir().join("scripts/benchmark-terminals.py"))
        .args(["run", "--terminals", "graphene", "--runs", "1"])
        .arg("--out")
        .arg(sandbox.0.join("results.json"))
        .env("PATH", path)
        .env("CARGO_TARGET_DIR", sandbox.0.join("target"))
        // A dev server of the developer must not stop the run.
        .env("XDG_RUNTIME_DIR", &sandbox.0)
        .stdin(Stdio::null())
        .output()
        .expect("run benchmark-terminals.py");
    let logged = fs::read_to_string(&log).unwrap_or_default();
    (output, logged)
}

#[test]
#[cfg(target_os = "linux")]
fn run_builds_graphene_in_release_mode_from_the_checkout() {
    if !python_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let (_, logged) = run_with_fake_cargo(&sandbox, 1);
    assert_eq!(
        logged.trim(),
        format!(
            "{} build --release --bin graphene",
            manifest_dir().display()
        )
    );
}

#[test]
#[cfg(target_os = "linux")]
fn run_aborts_when_the_release_build_fails() {
    if !python_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let (output, _) = run_with_fake_cargo(&sandbox, 3);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("cargo build --release failed (exit code 3)"),
        "unexpected stderr: {stderr}"
    );
    assert!(!sandbox.0.join("results.json").exists());
}

#[test]
#[cfg(target_os = "linux")]
fn run_aborts_when_the_built_binary_is_missing() {
    if !python_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let (output, _) = run_with_fake_cargo(&sandbox, 0);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    let expected = sandbox.0.join("target/release/graphene");
    assert!(
        stderr.contains(&format!("{} not found after the build", expected.display())),
        "unexpected stderr: {stderr}"
    );
}

#[test]
#[cfg(not(target_os = "linux"))]
fn run_refuses_other_systems_than_linux() {
    if !python_available() {
        return;
    }
    let sandbox = Sandbox::new();
    let output = script(&[
        "run",
        "--terminals",
        "graphene",
        "--runs",
        "1",
        "--out",
        sandbox.0.join("results.json").to_str().unwrap(),
    ]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("the benchmark runs on Linux only"),
        "unexpected stderr: {stderr}"
    );
    assert!(!sandbox.0.join("results.json").exists());
}
