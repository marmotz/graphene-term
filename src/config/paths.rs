//! Folders of the configuration and of the state files.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::CONFIG_FILE;
use crate::update::Channel;

/// `$XDG_CONFIG_HOME/graphene`, else the platform's default application config directory.
pub fn config_dir() -> Option<PathBuf> {
    config_dir_from(
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
    )
}

/// Path of the user's configuration file, if a config directory can be resolved.
pub(crate) fn config_file() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join(CONFIG_FILE))
}

pub(super) fn config_dir_from(
    xdg_config_home: Option<OsString>,
    home: Option<OsString>,
) -> Option<PathBuf> {
    // The XDG spec ignores an empty or relative `XDG_CONFIG_HOME`.
    let xdg = xdg_config_home
        .map(PathBuf::from)
        .filter(|path| path.is_absolute());
    let base = xdg.or_else(|| {
        home.filter(|home| !home.is_empty())
            .map(default_config_base)
    })?;
    Some(base.join("graphene"))
}

pub(super) fn default_config_base(home: OsString) -> PathBuf {
    #[cfg(target_os = "macos")]
    let base = PathBuf::from(home)
        .join("Library")
        .join("Application Support");
    #[cfg(not(target_os = "macos"))]
    let base = PathBuf::from(home).join(".config");
    base
}

/// `$XDG_STATE_HOME/graphene`, else the platform's default application state directory.
pub fn state_dir() -> Option<PathBuf> {
    state_dir_from(std::env::var_os("XDG_STATE_HOME"), std::env::var_os("HOME"))
}

pub(super) fn state_dir_from(
    xdg_state_home: Option<OsString>,
    home: Option<OsString>,
) -> Option<PathBuf> {
    // The XDG spec ignores an empty or relative `XDG_STATE_HOME`.
    let xdg = xdg_state_home
        .map(PathBuf::from)
        .filter(|path| path.is_absolute());
    let base = xdg.or_else(|| home.filter(|home| !home.is_empty()).map(default_state_base))?;
    Some(base.join("graphene"))
}

pub(super) fn default_state_base(home: OsString) -> PathBuf {
    #[cfg(target_os = "macos")]
    let base = PathBuf::from(home)
        .join("Library")
        .join("Application Support");
    #[cfg(not(target_os = "macos"))]
    let base = PathBuf::from(home).join(".local").join("state");
    base
}

/// Folder of the sockets, locks and shell integration scripts shared by the `graphene`
/// processes of the user, private to the user (see [`create_private_dir`]). Dev builds
/// have their own, so that they never share a server with an installed release.
pub fn runtime_dir() -> std::io::Result<PathBuf> {
    let dir = runtime_dir_of(Channel::current());
    create_private_dir(&dir)?;
    Ok(dir)
}

/// From a dev build, the runtime folder of an installed release, neither created nor
/// checked. `None` from a release, whose folder is [`runtime_dir`].
pub fn release_runtime_dir() -> Option<PathBuf> {
    (Channel::current() == Channel::Dev).then(|| runtime_dir_of(Channel::Stable))
}

fn runtime_dir_of(channel: Channel) -> PathBuf {
    runtime_dir_from(
        std::env::var_os("XDG_RUNTIME_DIR"),
        std::env::var_os("TMPDIR"),
        current_uid(),
        channel,
    )
}

/// Why [`runtime_dir`] refuses the folder, `None` when it accepts it or fails for another
/// reason.
pub fn runtime_dir_refusal() -> Option<NotPrivateDir> {
    NotPrivateDir::of(&runtime_dir().err()?).cloned()
}

fn current_uid() -> u32 {
    // SAFETY: `getuid` has no precondition and cannot fail.
    unsafe { libc::getuid() }
}

/// `$XDG_RUNTIME_DIR/graphene` on Linux, else `graphene-<uid>` in the temporary
/// directory (`$TMPDIR`, else `/tmp`), which is the case on macOS. `graphene` becomes
/// `graphene-dev` for a dev build.
pub(super) fn runtime_dir_from(
    xdg_runtime_dir: Option<OsString>,
    tmpdir: Option<OsString>,
    uid: u32,
    channel: Channel,
) -> PathBuf {
    let name = match channel {
        Channel::Dev => "graphene-dev",
        Channel::Stable => "graphene",
    };
    // The XDG spec ignores an empty or relative `XDG_RUNTIME_DIR`.
    let xdg = xdg_runtime_dir
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && cfg!(not(target_os = "macos")));
    if let Some(xdg) = xdg {
        return xdg.join(name);
    }
    let tmp = tmpdir
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    tmp.join(format!("{name}-{uid}"))
}

/// A folder refused by [`create_private_dir`]. Carried by its `io::Error`, see
/// [`NotPrivateDir::of`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotPrivateDir {
    pub dir: PathBuf,
    pub reason: NotPrivateReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotPrivateReason {
    Symlink,
    NotADirectory,
    OtherOwner,
}

impl NotPrivateDir {
    /// The refusal behind `error`, if that is its cause.
    pub fn of(error: &std::io::Error) -> Option<&Self> {
        error.get_ref()?.downcast_ref()
    }
}

impl std::fmt::Display for NotPrivateDir {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let reason = match self.reason {
            NotPrivateReason::Symlink => "is a symbolic link",
            NotPrivateReason::NotADirectory => "is not a folder",
            NotPrivateReason::OtherOwner => "belongs to another user",
        };
        write!(f, "{} {reason}", self.dir.display())
    }
}

impl std::error::Error for NotPrivateDir {}

/// Creates `dir` with mode `0700`, and its parents with the default mode. An existing
/// folder of the user is brought back to `0700`; a symbolic link, another kind of file or
/// a folder of another user is refused with a [`NotPrivateDir`].
pub(crate) fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};

    if let Some(parent) = dir.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match std::fs::DirBuilder::new().mode(0o700).create(dir) {
        Err(error) if error.kind() != ErrorKind::AlreadyExists => return Err(error),
        _ => {}
    }
    let refuse_if_not_private = |metadata: &std::fs::Metadata| match not_private(
        metadata.file_type(),
        std::os::unix::fs::MetadataExt::uid(metadata),
        current_uid(),
    ) {
        Some(reason) => Err(Error::new(
            ErrorKind::PermissionDenied,
            NotPrivateDir {
                dir: dir.to_owned(),
                reason,
            },
        )),
        None => Ok(()),
    };
    // The checks and the `chmod` apply to the open folder, not to its path, which another
    // user could replace by a link in between.
    let folder = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(dir)
        .or_else(|error| {
            // The error code does not tell the reason: Linux reports a link as "not a
            // directory", and a closed folder of another user as "permission denied".
            refuse_if_not_private(&std::fs::symlink_metadata(dir)?)?;
            Err(error)
        })?;
    let metadata = folder.metadata()?;
    refuse_if_not_private(&metadata)?;
    if metadata.permissions().mode() & 0o777 != 0o700 {
        folder.set_permissions(std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Why a file of type `kind` owned by `owner` is not a private folder of the user `uid`.
fn not_private(kind: std::fs::FileType, owner: u32, uid: u32) -> Option<NotPrivateReason> {
    if kind.is_symlink() {
        Some(NotPrivateReason::Symlink)
    } else if !kind.is_dir() {
        Some(NotPrivateReason::NotADirectory)
    } else if owner != uid {
        Some(NotPrivateReason::OtherOwner)
    } else {
        None
    }
}

#[cfg(test)]
mod tests;
