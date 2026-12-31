//! The icon a tab shows: the program its active pane runs, or the one the user picked,
//! as a glyph of the embedded icon font.

use serde::{Deserialize, Serialize};

use crate::terminal::context::RuleContext;

/// An icon of a tab. The serialized names are written in files and action ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabIcon {
    Shell,
    Editor,
    Ssh,
    Docker,
    Kubernetes,
    Git,
    Python,
    Rust,
    Javascript,
    Java,
    Database,
    Build,
    Packages,
    Files,
    Pager,
    Monitor,
    Network,
    Assistant,
    /// Any other program.
    Program,
}

/// The programs each icon stands for, by name without version number.
const PROGRAMS: &[(TabIcon, &[&str])] = &[
    (
        TabIcon::Shell,
        &[
            "sh",
            "bash",
            "zsh",
            "fish",
            "dash",
            "ksh",
            "mksh",
            "tcsh",
            "csh",
            "nu",
            "xonsh",
            "elvish",
            "pwsh",
            "powershell",
            "cmd",
        ],
    ),
    (
        TabIcon::Editor,
        &[
            "vi",
            "vim",
            "nvim",
            "view",
            "vimdiff",
            "nano",
            "pico",
            "emacs",
            "emacsclient",
            "hx",
            "helix",
            "micro",
            "kak",
            "ne",
            "joe",
        ],
    ),
    (
        TabIcon::Ssh,
        &["ssh", "mosh", "mosh-client", "sftp", "scp", "telnet"],
    ),
    (
        TabIcon::Docker,
        &[
            "docker",
            "docker-compose",
            "podman",
            "podman-compose",
            "lazydocker",
            "nerdctl",
        ],
    ),
    (
        TabIcon::Kubernetes,
        &["kubectl", "k9s", "helm", "minikube", "kind"],
    ),
    (
        TabIcon::Git,
        &["git", "tig", "lazygit", "gitui", "gh", "glab"],
    ),
    (
        TabIcon::Python,
        &[
            "python", "ipython", "bpython", "ptpython", "pip", "pytest", "poetry", "uv",
        ],
    ),
    (TabIcon::Rust, &["cargo", "rustc", "rustup"]),
    (
        TabIcon::Javascript,
        &[
            "node", "nodejs", "npm", "npx", "pnpm", "yarn", "bun", "deno",
        ],
    ),
    (TabIcon::Java, &["java", "javac", "mvn", "gradle"]),
    (
        TabIcon::Database,
        &[
            "psql",
            "pgcli",
            "mysql",
            "mycli",
            "mariadb",
            "sqlite",
            "litecli",
            "redis-cli",
            "mongosh",
        ],
    ),
    (
        TabIcon::Build,
        &["make", "gmake", "ninja", "cmake", "meson", "just"],
    ),
    (
        TabIcon::Packages,
        &[
            "pacman", "yay", "paru", "apt", "apt-get", "dnf", "yum", "zypper", "apk", "brew",
            "emerge", "nix", "flatpak", "snap",
        ],
    ),
    (
        TabIcon::Files,
        &["ranger", "yazi", "lf", "nnn", "mc", "vifm"],
    ),
    (
        TabIcon::Pager,
        &["less", "more", "man", "bat", "most", "info"],
    ),
    (
        TabIcon::Monitor,
        &[
            "top", "htop", "btop", "btm", "atop", "glances", "iotop", "nvtop",
        ],
    ),
    (
        TabIcon::Network,
        &["curl", "wget", "ping", "traceroute", "mtr", "nmap", "dig"],
    ),
    (
        TabIcon::Assistant,
        &["claude", "aider", "codex", "gemini", "opencode"],
    ),
];

impl TabIcon {
    /// Every icon, in the order the menus list them.
    pub const ALL: [Self; 19] = [
        Self::Shell,
        Self::Editor,
        Self::Ssh,
        Self::Docker,
        Self::Kubernetes,
        Self::Git,
        Self::Python,
        Self::Rust,
        Self::Javascript,
        Self::Java,
        Self::Database,
        Self::Build,
        Self::Packages,
        Self::Files,
        Self::Pager,
        Self::Monitor,
        Self::Network,
        Self::Assistant,
        Self::Program,
    ];

    /// The name written in files and action ids.
    pub fn name(self) -> &'static str {
        match self {
            Self::Shell => "shell",
            Self::Editor => "editor",
            Self::Ssh => "ssh",
            Self::Docker => "docker",
            Self::Kubernetes => "kubernetes",
            Self::Git => "git",
            Self::Python => "python",
            Self::Rust => "rust",
            Self::Javascript => "javascript",
            Self::Java => "java",
            Self::Database => "database",
            Self::Build => "build",
            Self::Packages => "packages",
            Self::Files => "files",
            Self::Pager => "pager",
            Self::Monitor => "monitor",
            Self::Network => "network",
            Self::Assistant => "assistant",
            Self::Program => "program",
        }
    }

    /// The character of the icon in the embedded icon font (see
    /// `scripts/subset-icon-font.py`).
    pub fn glyph(self) -> char {
        match self {
            Self::Shell => '\u{eae8}',      // terminal-window
            Self::Editor => '\u{e3b4}',     // pencil-simple
            Self::Ssh => '\u{e288}',        // globe
            Self::Docker => '\u{e78c}',     // shipping-container
            Self::Kubernetes => '\u{e1da}', // cube
            Self::Git => '\u{e278}',        // git-branch
            Self::Python => '\u{eb2c}',     // file-py
            Self::Rust => '\u{eb28}',       // file-rs
            Self::Javascript => '\u{eb24}', // file-js
            Self::Java => '\u{e1c2}',       // coffee
            Self::Database => '\u{e1de}',   // database
            Self::Build => '\u{e80e}',      // hammer
            Self::Packages => '\u{e390}',   // package
            Self::Files => '\u{e256}',      // folder-open
            Self::Pager => '\u{e0e6}',      // book-open
            Self::Monitor => '\u{e628}',    // gauge
            Self::Network => '\u{e4ea}',    // wifi-high
            Self::Assistant => '\u{f000}',  // robot, drawn by the script
            Self::Program => '\u{e270}',    // gear
        }
    }

    /// The icon of the program named `program`: a version number and a `.exe` suffix
    /// are ignored.
    pub fn of_program(program: &str) -> Self {
        let name = program.strip_suffix(".exe").unwrap_or(program);
        let find = |name: &str| {
            PROGRAMS
                .iter()
                .find(|(_, names)| names.contains(&name))
                .map(|(icon, _)| *icon)
        };
        find(name)
            // `python3.12`, `pip3`, `sqlite3`.
            .or_else(|| find(name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.')))
            .unwrap_or(Self::Program)
    }

    /// The icon of a pane from what runs in it: an ssh session at its prompt shows
    /// [`TabIcon::Ssh`]; a pane whose program is not known shows the shell.
    pub fn of_context(context: Option<&RuleContext>) -> Self {
        match context {
            Some(RuleContext {
                command: Some(command),
                ..
            }) => Self::of_program(command),
            Some(RuleContext { host: Some(_), .. }) => Self::Ssh,
            _ => Self::Shell,
        }
    }

    /// The icon a tab shows: the one the user gave it, else, when `automatic`, that of
    /// its active pane. A tmux tab has its own mark and only shows the manual one.
    pub fn shown(
        manual: Option<Self>,
        automatic: bool,
        tmux: bool,
        context: Option<&RuleContext>,
    ) -> Option<Self> {
        manual.or_else(|| (automatic && !tmux).then(|| Self::of_context(context)))
    }
}

#[cfg(test)]
mod tests;
