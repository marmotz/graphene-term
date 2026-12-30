use std::path::{Path, PathBuf};

use super::*;
use crate::timeline::Block;
use crate::timeline::testing::{Session, enter, prompt, start};

/// Real outputs of bash, zsh, fish, coreutils and a few servers, recorded in each
/// language: `@@ <shell> <exit code>`, `$ <command>`, then what the command wrote. The
/// shells run interactive (fish with `-c`), in a scratch directory; `/dev/full` stands
/// for a full disk. The line `listen 127.0.0.1:…` of the localized port is built by a
/// Perl one-liner around the message of the C library.
const FIXTURES: [(&str, &str); 5] = [
    ("en", include_str!("fixtures/en.txt")),
    ("fr", include_str!("fixtures/fr.txt")),
    ("es", include_str!("fixtures/es.txt")),
    ("de", include_str!("fixtures/de.txt")),
    ("it", include_str!("fixtures/it.txt")),
];

struct Recorded {
    shell: &'static str,
    code: i32,
    command: &'static str,
    output: Vec<&'static str>,
}

fn recorded(fixtures: &'static str) -> Vec<Recorded> {
    fixtures
        .split("@@ ")
        .skip(1)
        .map(|entry| {
            let mut lines = entry.lines();
            let (shell, code) = lines.next().unwrap().split_once(' ').unwrap();
            Recorded {
                shell,
                code: code.parse().unwrap(),
                command: lines.next().unwrap().strip_prefix("$ ").unwrap(),
                output: lines.collect(),
            }
        })
        .collect()
}

/// The block of `command` ending with `code`, run in a terminal `columns` wide.
fn run(columns: usize, command: &str, output: &[&str], code: i32) -> Option<Diagnosis> {
    let mut session = Session::sized(columns, 10, 1000);
    session.command(command, output, code);
    last(&session).diagnosis.clone()
}

fn last(session: &Session) -> &Block {
    session.timeline.blocks().back().unwrap()
}

fn found(name: &str) -> Problem {
    Problem::CommandNotFound {
        name: Some(name.to_owned()),
    }
}

fn denied(path: &str, script: bool) -> Problem {
    Problem::PermissionDenied {
        path: Some(path.to_owned()),
        script,
    }
}

fn missing(path: &str) -> Problem {
    Problem::NoSuchFile {
        path: Some(path.to_owned()),
    }
}

/// What the recorded command must give, whatever the language.
fn expected(recorded: &Recorded) -> Option<Problem> {
    if recorded.code == 0 {
        return None;
    }
    let command = recorded.command;
    if command.starts_with("perl ") {
        let port = command
            .split("LocalPort => ")
            .nth(1)?
            .split(',')
            .next()?
            .parse()
            .ok()?;
        return Some(Problem::PortInUse { port: Some(port) });
    }
    if command.starts_with("socat ") {
        let port = command
            .split("LISTEN:")
            .nth(1)?
            .split(',')
            .next()?
            .parse()
            .ok()?;
        return Some(Problem::PortInUse { port: Some(port) });
    }
    if command.starts_with("ruby ") || command.starts_with("node -e 'require(\"net\")") {
        let port = command
            .split(&[' ', '(', ')', ','][..])
            .find_map(|word| word.parse::<u16>().ok().filter(|port| *port > 1024))?;
        return Some(Problem::PortInUse { port: Some(port) });
    }
    if command.starts_with("python3 -m http.server") {
        return Some(Problem::PortInUse { port: None });
    }
    Some(match command {
        "nosuchcmd" | "env nosuchcmd" => found("nosuchcmd"),
        "./missing.sh" => missing("./missing.sh"),
        "./deploy.sh" => denied("./deploy.sh", true),
        // zsh says of a directory what it says of a file.
        "./folder" if recorded.shell == "zsh" => denied("./folder", true),
        "./folder" | "./bad-interpreter.sh" => return None,
        "./garbage.bin" => Problem::CommandNotFound { name: None },
        "cat secret.txt" => denied("secret.txt", false),
        "cat missing.txt"
        | "ls -l missing.txt"
        | "rm missing.txt"
        | "cp missing.txt copy.txt"
        | "head missing.txt"
        | "python3 -c 'open(\"missing.txt\")'"
        | "node -e 'require(\"fs\").readFileSync(\"missing.txt\")'" => missing("missing.txt"),
        "cd missing-dir" => missing("missing-dir"),
        "ls missing-dir/file.txt" => missing("missing-dir/file.txt"),
        "echo hi > /dev/full"
        | "cp data.txt /dev/full"
        | "dd if=data.txt of=/dev/full status=none" => Problem::DiskFull,
        "echo hi > locked/new.txt" | "touch locked/new.txt" => denied("locked/new.txt", false),
        "mkdir locked/sub" => denied("locked/sub", false),
        "mv data.txt locked/data.txt" => denied("locked/data.txt", false),
        other => panic!("no expectation for {other}"),
    })
}

#[test]
fn the_recorded_outputs_are_diagnosed_in_every_language() {
    for (language, fixtures) in FIXTURES {
        let recorded = recorded(fixtures);
        assert!(recorded.len() > 30, "{language}");
        for entry in &recorded {
            let diagnosis = run(200, entry.command, &entry.output, entry.code);
            assert_eq!(
                diagnosis.map(|diagnosis| diagnosis.problem),
                expected(entry),
                "{language} {} `{}`",
                entry.shell,
                entry.command
            );
        }
    }
}

#[test]
fn a_wrapped_message_is_read_whole() {
    let diagnosis = run(
        12,
        "cat some/long/missing-file.txt",
        &["cat: some/long/missing-file.txt: No such file or directory"],
        1,
    )
    .unwrap();
    assert_eq!(diagnosis.problem, missing("some/long/missing-file.txt"));
}

#[test]
fn only_a_failed_command_is_diagnosed() {
    let output = ["cat: x: No such file or directory"];
    assert_eq!(run(80, "cat x", &output, 0), None);
    assert!(run(80, "cat x", &output, 1).is_some());
}

#[test]
fn an_output_telling_nothing_gives_no_diagnosis() {
    assert_eq!(run(80, "false", &[], 1), None);
    assert_eq!(run(80, "make", &["error: expected `;`"], 2), None);
    assert_eq!(
        run(
            80,
            "ssh host",
            &["me@host: Permission denied (publickey)."],
            255
        ),
        None
    );
}

#[test]
fn the_exit_codes_of_the_shells_tell_without_a_known_message() {
    let diagnosis = run(80, "nope", &["?"], 127).unwrap();
    assert_eq!(diagnosis.problem, Problem::CommandNotFound { name: None });
    let diagnosis = run(80, "cd x && './my run.sh' -v", &["?"], 126).unwrap();
    assert_eq!(diagnosis.problem, denied("./my run.sh", true));
    let diagnosis = run(80, "nope", &["?"], 126).unwrap();
    assert_eq!(
        diagnosis.problem,
        Problem::PermissionDenied {
            path: None,
            script: false
        }
    );
}

#[test]
fn a_file_which_cannot_run_for_another_reason_is_not_diagnosed() {
    for reason in CANNOT_RUN {
        let line = format!("bash: ./run: {reason}");
        assert_eq!(run(200, "./run", &[&line], 126), None, "{reason}");
    }
}

#[test]
fn the_last_message_wins() {
    let diagnosis = run(
        80,
        "make",
        &[
            "cat: a: No such file or directory",
            "cp: error writing 'b': No space left on device",
            "make: *** [all] Error 1",
        ],
        2,
    )
    .unwrap();
    assert_eq!(diagnosis.problem, Problem::DiskFull);
}

#[test]
fn a_block_of_a_remote_shell_is_marked_remote() {
    let mut session = Session::sized(80, 10, 100);
    session.feed(&format!("$ ssh host\r\n{}", start("ssh host")));
    session.feed(&format!("{}{}$ ", enter(1, "me@host"), prompt()));
    session.command("nope", &["bash: nope: command not found"], 127);
    let diagnosis = last(&session).diagnosis.clone().unwrap();
    assert!(diagnosis.remote);
}

#[test]
fn a_name_read_in_the_output_is_only_kept_when_harmless() {
    for hostile in [
        "-rf",
        "a b",
        "a;reboot",
        "$(reboot)",
        "`reboot`",
        "a'b",
        "a\"b",
        "a|b",
        "a&b",
        "a>b",
        "a\\nb",
        "a\u{202e}b",
        "a\u{7}b",
        "é",
    ] {
        assert_eq!(command_name(hostile), None, "{hostile:?}");
        let line = format!("zsh: command not found: {hostile}");
        let diagnosis = Diagnosis::of(127, "x", &line, false).unwrap();
        assert_eq!(
            diagnosis.problem,
            Problem::CommandNotFound { name: None },
            "{hostile:?}"
        );
    }
    assert_eq!(command_name(&"a".repeat(MAX_NAME + 1)), None);
    for harmless in ["g++", "python3.14", "apt-get", "x_y"] {
        assert_eq!(command_name(harmless).as_deref(), Some(harmless));
    }
}

#[test]
fn a_path_read_in_the_output_is_refused_when_it_could_do_more_than_name_a_file() {
    for hostile in [
        "",
        "-rf",
        "--help",
        "a\\'b",
        "a\nb",
        "a\rb",
        "a\tb",
        "a\x1b[31mb",
        "a\0b",
    ] {
        assert_eq!(safe_path(hostile), None, "{hostile:?}");
    }
    assert_eq!(safe_path(&"a".repeat(MAX_PATH + 1)), None);
    let diagnosis = Diagnosis::of(1, "x", "cat: -rf: No such file or directory", false).unwrap();
    assert_eq!(diagnosis.problem, Problem::NoSuchFile { path: None });
}

#[test]
fn a_quote_in_a_path_stays_inside_the_quoted_word() {
    let diagnosis = Diagnosis {
        problem: missing("it's; reboot/$(x)/f"),
        remote: false,
    };
    assert_eq!(
        diagnosis.suggestion(linux()).as_deref(),
        Some(r"ls -la 'it'\''s; reboot/$(x)'")
    );
}

/// Every suggestion, run by a shell with the commands replaced, gets the hostile path
/// back as one argument.
#[cfg(unix)]
#[test]
fn a_shell_reads_a_suggested_path_as_one_word() {
    let path = "a b'; echo pwned; '$(echo pwned)`echo pwned`/f";
    let diagnosis = Diagnosis {
        problem: denied(path, false),
        remote: false,
    };
    let line = diagnosis.suggestion(linux()).unwrap();
    let script = format!("ls() {{ printf '%s\\n' \"$@\"; }}\n{line}");
    let output = std::process::Command::new("sh")
        .args(["-c", &script])
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("-l\n{path}\n")
    );
}

fn linux() -> System {
    System {
        packages: Some(PackageManager::Pacman),
        ports: Some(Ports::Ss),
    }
}

fn suggestion(problem: Problem, remote: bool, system: System) -> Option<String> {
    Diagnosis { problem, remote }.suggestion(system)
}

#[test]
fn each_problem_suggests_its_command() {
    let unnamed = Problem::PermissionDenied {
        path: None,
        script: false,
    };
    for (problem, command) in [
        (found("htop"), Some("pacman -F htop")),
        (Problem::CommandNotFound { name: None }, None),
        (denied("./run", true), Some("chmod +x './run'")),
        (denied("/etc/shadow", false), Some("ls -l '/etc/shadow'")),
        (unnamed, None),
        (missing("a/b/c"), Some("ls -la 'a/b'")),
        (missing("c"), Some("ls -la '.'")),
        (missing("/c"), Some("ls -la '/'")),
        (missing("/"), Some("ls -la '/'")),
        (missing("a/b/"), Some("ls -la 'a'")),
        (Problem::NoSuchFile { path: None }, None),
        (
            Problem::PortInUse { port: Some(80) },
            Some("ss -ltnp 'sport = :80'"),
        ),
        (Problem::PortInUse { port: None }, None),
        (Problem::DiskFull, Some("df -h")),
    ] {
        assert_eq!(
            suggestion(problem.clone(), false, linux()).as_deref(),
            command,
            "{problem:?}"
        );
    }
    let macos = System {
        packages: Some(PackageManager::Brew),
        ports: Some(Ports::Lsof),
    };
    assert_eq!(
        suggestion(Problem::PortInUse { port: Some(80) }, false, macos).as_deref(),
        Some("lsof -nP -iTCP:80 -sTCP:LISTEN")
    );
}

#[test]
fn a_remote_block_is_offered_no_package_search_and_no_port_command() {
    assert_eq!(suggestion(found("htop"), true, linux()), None);
    assert_eq!(
        suggestion(Problem::PortInUse { port: Some(80) }, true, linux()),
        None
    );
    assert_eq!(
        suggestion(Problem::DiskFull, true, linux()).as_deref(),
        Some("df -h")
    );
    assert!(suggestion(missing("a"), true, linux()).is_some());
    assert!(suggestion(denied("a", false), true, linux()).is_some());
}

#[test]
fn each_package_manager_has_its_search() {
    for (manager, command) in [
        (PackageManager::Apt, "apt search jq"),
        (PackageManager::Dnf, "dnf provides jq"),
        (PackageManager::Pacman, "pacman -F jq"),
        (PackageManager::Zypper, "zypper search jq"),
        (PackageManager::Brew, "brew search jq"),
    ] {
        assert_eq!(manager.search("jq"), command);
    }
}

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_package_manager_is_found_in_the_path() {
    let directory = TempDir(
        std::env::temp_dir().join(format!("graphene-diagnosis-test-{}", std::process::id())),
    );
    std::fs::create_dir_all(&directory.0).unwrap();
    let path = std::env::join_paths([Path::new("relative"), directory.0.as_path()]).unwrap();
    assert_eq!(System::detect(Some(&path)).packages, None);
    std::fs::write(directory.0.join("pacman"), "").unwrap();
    assert_eq!(
        System::detect(Some(&path)).packages,
        Some(PackageManager::Pacman)
    );
    // The game of Debian does not hide its package manager.
    std::fs::write(directory.0.join("apt"), "").unwrap();
    assert_eq!(
        System::detect(Some(&path)).packages,
        Some(PackageManager::Apt)
    );
    assert_eq!(System::detect(None).packages, None);
}

#[test]
fn a_port_is_read_from_an_address_and_not_from_a_time() {
    for (line, port) in [
        (
            "listen EADDRINUSE: address already in use :::3000",
            Some(3000),
        ),
        (
            "bind() to 0.0.0.0:80 failed (98: Address already in use)",
            Some(80),
        ),
        ("make_sock: could not bind to address [::]:8080", Some(8080)),
        ("listen tcp :8080: bind: address already in use", Some(8080)),
        ("cannot listen on localhost:5000.", Some(5000)),
        (
            "bind(2) for \"127.0.0.1\" port 4000 (Errno::EADDRINUSE)",
            Some(4000),
        ),
        ("2026/01/02 12:34:56 [emerg] 1#1: failed", None),
        ("server.js:12:7", None),
        ("port 70000", None),
        ("port 0", None),
        ("port -1", None),
    ] {
        assert_eq!(port_of(line), port, "{line}");
    }
}

#[test]
fn an_os_error_number_after_the_message_keeps_the_diagnosis() {
    for line in [
        "[bat error]: '/etc/shadow': Permission denied (os error 13)",
        "rg: /etc/shadow: Permission denied (os error 13)",
    ] {
        assert_eq!(
            Diagnosis::of(1, "cat /etc/shadow", line, false).map(|found| found.problem),
            Some(Problem::PermissionDenied {
                path: Some("/etc/shadow".to_owned()),
                script: false,
            }),
            "{line}"
        );
    }
}
