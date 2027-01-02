//! Shell integration: makes zsh, bash and fish tell Graphene when a command starts and
//! ends (the block signals of [`crate::timeline::signals`]) without touching the user's dotfiles.
//!
//! The scripts of `shell-integration/` are embedded in the binary, written at startup
//! to a private runtime folder, and injected into the spawned shell through its startup
//! mechanism: `ZDOTDIR` for zsh, `--posix` + `ENV` for bash (`--rcfile` on macOS), `XDG_DATA_DIRS`
//! for fish. On macOS the shell starts as a login shell, like in Terminal.app.
//! Each script restores the variable it came through before loading the user's files,
//! and moves the session token from [`TOKEN_VAR`] into a shell variable.

use std::ffi::OsStr;
use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::sync::OnceLock;

use log::warn;

/// Opt-out variable: `0` starts the shell without integration.
pub const OPT_OUT_VAR: &str = "GRAPHENE_SHELL_INTEGRATION";

/// Variable carrying the session token to the hooks, which unset it.
pub const TOKEN_VAR: &str = "GRAPHENE_BLOCK_TOKEN";

/// zsh entry point, relative to the integration root.
const ZSH_DIR: &str = "zsh";
/// Variable carrying the folder of the scripts to the hooks, for their `ssh` function.
/// They unset it like [`TOKEN_VAR`].
const DIR_VAR: &str = "GRAPHENE_INTEGRATION_DIR";

/// File of the integration root holding the fingerprint of the scripts: it names the
/// cache folder on a remote host.
const VERSION_FILE: &str = "version";

/// Tells the bash script to load the login files, for a bash that cannot be a login
/// shell because it starts with --rcfile (macOS).
const BASH_LOGIN_VAR: &str = "GRAPHENE_BASH_LOGIN";
/// bash entry point, relative to the integration root.
const BASH_SCRIPT: &str = "bash/graphene.bash";

/// Embedded scripts, by path relative to the integration root.
const SCRIPTS: [(&str, &str); 11] = [
    (
        "zsh/.zshenv",
        include_str!("../../shell-integration/zsh/.zshenv"),
    ),
    (
        BASH_SCRIPT,
        include_str!("../../shell-integration/bash/graphene.bash"),
    ),
    (
        "fish/vendor_conf.d/graphene.fish",
        include_str!("../../shell-integration/fish/vendor_conf.d/graphene.fish"),
    ),
    // `sub/common.sh` lists these files, and `version`, in the package the wrappers
    // send.
    (
        "ssh/graphene-ssh",
        include_str!("../../shell-integration/ssh/graphene-ssh"),
    ),
    (
        "ssh/bootstrap.sh",
        include_str!("../../shell-integration/ssh/bootstrap.sh"),
    ),
    (
        "sub/common.sh",
        include_str!("../../shell-integration/sub/common.sh"),
    ),
    (
        "sub/inject.sh",
        include_str!("../../shell-integration/sub/inject.sh"),
    ),
    (
        "sub/graphene-shell",
        include_str!("../../shell-integration/sub/graphene-shell"),
    ),
    (
        "sub/graphene-sudo",
        include_str!("../../shell-integration/sub/graphene-sudo"),
    ),
    (
        "sub/graphene-su",
        include_str!("../../shell-integration/sub/graphene-su"),
    ),
    (
        "sub/graphene-docker",
        include_str!("../../shell-integration/sub/graphene-docker"),
    ),
];

/// `XDG_DATA_DIRS` value when the variable is unset or empty (XDG base directory spec).
const DEFAULT_XDG_DATA_DIRS: &str = "/usr/local/share:/usr/share";

/// How to start a supported shell with the integration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Injection {
    pub program: String,
    pub args: Vec<String>,
    /// Variables to set in the shell's environment.
    pub env: Vec<(String, String)>,
}

/// Returns how to start the user's shell with the integration, or `None` to start it as
/// usual: opted out, `$SHELL` unset or not zsh / bash / fish, or scripts not writable.
/// `token` is the session token the hooks put in their signals.
pub fn prepare(token: &str) -> Option<Injection> {
    let var = |name: &str| std::env::var(name).ok();
    if !enabled(var(OPT_OUT_VAR).as_deref()) {
        return None;
    }
    let shell = var("SHELL")?;
    let root = match crate::config::runtime_dir() {
        Ok(dir) => dir.join("shell-integration"),
        Err(err) => {
            warn!("shell integration disabled, no runtime folder: {err}");
            return None;
        }
    };
    let injection = injection(&shell, &root, token, var)?;
    // Written once per process: every shell spawned afterwards reuses the folder.
    static INSTALLED: OnceLock<bool> = OnceLock::new();
    let installed = *INSTALLED.get_or_init(|| match install(&root) {
        Ok(()) => true,
        Err(err) => {
            warn!(
                "shell integration disabled, cannot write {}: {err}",
                root.display()
            );
            false
        }
    });
    installed.then_some(injection)
}

/// File of the integration root whose presence tells the sub-shell wrappers to stay out
/// (`scrollback.subshell_integration` off). Read at each command, so that open shells
/// follow the setting.
const SUBSHELLS_OFF_FILE: &str = "subshells-off";

/// Turns the sub-shell wrappers of the shells on or off.
pub fn set_subshells(enabled: bool) {
    let result = crate::config::runtime_dir()
        .and_then(|dir| write_subshells(&dir.join("shell-integration"), enabled));
    if let Err(err) = result {
        warn!("cannot apply scrollback.subshell_integration: {err}");
    }
}

fn write_subshells(root: &Path, enabled: bool) -> io::Result<()> {
    if !enabled {
        return write(root, SUBSHELLS_OFF_FILE, "");
    }
    match fs::remove_file(root.join(SUBSHELLS_OFF_FILE)) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
        _ => Ok(()),
    }
}

/// Whether the integration is on, from the value of [`OPT_OUT_VAR`].
fn enabled(opt_out: Option<&str>) -> bool {
    opt_out != Some("0")
}

/// Injection for `shell` (a path or a name) with the session `token`, reading the
/// current environment through `var`. `None` for a shell without integration.
fn injection(
    shell: &str,
    root: &Path,
    token: &str,
    var: impl Fn(&str) -> Option<String>,
) -> Option<Injection> {
    injection_for(shell, root, token, var, cfg!(target_os = "macos"))
}

/// [`injection`] for macOS when `macos` is set. There, like Terminal.app, the shell
/// starts as a login shell: an app launched from Finder gets a minimal environment, and
/// the login files (`/etc/zprofile`, `~/.zprofile`, `~/.bash_profile`...) set `PATH`
/// up, Homebrew included.
fn injection_for(
    shell: &str,
    root: &Path,
    token: &str,
    var: impl Fn(&str) -> Option<String>,
    macos: bool,
) -> Option<Injection> {
    let name = Path::new(shell).file_name().and_then(OsStr::to_str)?;
    let path = |relative: &str| root.join(relative).to_string_lossy().into_owned();
    let mut args = Vec::new();
    let mut env = Vec::new();
    // The original value travels in a GRAPHENE_* variable, absent when it was unset.
    let mut save = |name: &str, saved: &str| {
        if let Some(value) = var(name) {
            env.push((saved.to_owned(), value));
        }
    };
    match name {
        "zsh" => {
            save("ZDOTDIR", "GRAPHENE_ZDOTDIR");
            env.push(("ZDOTDIR".to_owned(), path(ZSH_DIR)));
            if macos {
                args.push("-l".to_owned());
            }
        }
        // A login bash ignores --rcfile: the script sources the login files itself.
        "bash" if macos => {
            args.extend(["--rcfile".to_owned(), path(BASH_SCRIPT)]);
            env.push((BASH_LOGIN_VAR.to_owned(), "1".to_owned()));
        }
        "bash" => {
            save("ENV", "GRAPHENE_BASH_ENV");
            args.push("--posix".to_owned());
            env.push(("ENV".to_owned(), path(BASH_SCRIPT)));
        }
        "fish" => {
            save("XDG_DATA_DIRS", "GRAPHENE_XDG_DATA_DIRS");
            let rest = var("XDG_DATA_DIRS")
                .filter(|dirs| !dirs.is_empty())
                .unwrap_or_else(|| DEFAULT_XDG_DATA_DIRS.to_owned());
            env.push((
                "XDG_DATA_DIRS".to_owned(),
                format!("{}:{rest}", root.to_string_lossy()),
            ));
            if macos {
                args.push("-l".to_owned());
            }
        }
        _ => return None,
    }
    env.push((TOKEN_VAR.to_owned(), token.to_owned()));
    env.push((DIR_VAR.to_owned(), root.to_string_lossy().into_owned()));
    Some(Injection {
        program: shell.to_owned(),
        args,
        env,
    })
}

/// Writes the scripts and their fingerprint under `root`, in the runtime folder. The
/// shell sources these files: that folder is private to the user, so nobody else can
/// plant them.
fn install(root: &Path) -> io::Result<()> {
    for (relative, content) in SCRIPTS {
        write(root, relative, &without_comments(content))?;
    }
    write(root, VERSION_FILE, &fingerprint(&SCRIPTS))
}

/// `script` without its comment lines, which are a third of it: the scripts sent to a
/// host or a container travel in one argument of a command, which Linux limits to
/// 128 KiB. No script holds such a line inside a string.
fn without_comments(script: &str) -> String {
    script
        .split_inclusive('\n')
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect()
}

fn write(root: &Path, relative: &str, content: &str) -> io::Result<()> {
    let path = root.join(relative);
    #[expect(
        clippy::expect_used,
        reason = "`path` is a relative path joined to `root`"
    )]
    let dir = path.parent().expect("script paths have a folder");
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    // Write then rename, so a shell started by another Graphene never reads half a
    // script.
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    fs::write(&tmp, content)?;
    fs::rename(&tmp, &path)
}

/// FNV-1a 64 bits of the paths and contents of `scripts`, in hexadecimal: it changes
/// with any script, even within one version of Graphene.
fn fingerprint(scripts: &[(&str, &str)]) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for (path, content) in scripts {
        for byte in path.bytes().chain([0]).chain(content.bytes()).chain([0]) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod ssh_tests;

#[cfg(test)]
mod sub_tests;

#[cfg(test)]
mod tests;
