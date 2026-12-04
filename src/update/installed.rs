//! The installed executable of Graphene: its path, remembered at startup. On Linux, once
//! an update replaced the file, `current_exe()` names the old one (` (deleted)`), which
//! cannot be launched any more.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static EXECUTABLE: OnceLock<PathBuf> = OnceLock::new();

/// The path to launch Graphene again, the same for the whole life of the process: it
/// runs the new version once an update replaced the file.
pub fn executable() -> io::Result<&'static Path> {
    if let Some(path) = EXECUTABLE.get() {
        return Ok(path);
    }
    let path = executable_from(
        std::env::var_os("APPIMAGE"),
        std::env::var_os("APPDIR"),
        std::env::current_exe(),
    )?;
    Ok(EXECUTABLE.get_or_init(|| path))
}

/// Remembers the executable while its file is still the one this process runs. To call
/// before anything else in a process that stays.
pub fn remember() {
    if let Err(error) = executable() {
        log::warn!("no path to this binary: {error}");
    }
}

/// The stable path of the running executable: the `.AppImage` file when running from
/// one (`current` is then in its temporary mount point, `appdir`), else `current`. The
/// programs run from an AppImage inherit both variables: they only count for an
/// executable inside the mount point.
fn executable_from(
    appimage: Option<OsString>,
    appdir: Option<OsString>,
    current: io::Result<PathBuf>,
) -> io::Result<PathBuf> {
    let current = current?;
    let mounted = appdir
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        // `current_exe()` has no symbolic link left.
        .map(|dir| dir.canonicalize().unwrap_or(dir))
        .is_some_and(|dir| current.starts_with(dir));
    Ok(appimage
        .map(PathBuf::from)
        .filter(|path| mounted && path.is_file())
        .unwrap_or(current))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A fresh folder for one test.
    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("graphene-installed-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    #[test]
    fn executable_is_the_appimage_it_is_mounted_from() {
        let dir = temp_dir("appimage");
        let appimage = dir.join("Graphene.AppImage");
        fs::write(&appimage, "").unwrap();
        let mount = dir.join("mount");
        let current = mount.join("usr/bin/graphene");
        let found = |appimage: &Path, appdir: Option<&Path>| {
            executable_from(
                Some(appimage.into()),
                appdir.map(Into::into),
                Ok(current.clone()),
            )
            .unwrap()
        };
        assert_eq!(found(&appimage, Some(&mount)), appimage);
        assert_eq!(found(&dir.join("missing"), Some(&mount)), current);
        // Variables inherited from the AppImage of another program.
        assert_eq!(found(&appimage, Some(&dir.join("other"))), current);
        assert_eq!(found(&appimage, Some(Path::new(""))), current);
        assert_eq!(found(&appimage, None), current);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn executable_falls_back_to_the_current_exe() {
        let current = PathBuf::from("/usr/bin/graphene");
        assert_eq!(
            executable_from(None, None, Ok(current.clone())).unwrap(),
            current
        );
        assert!(executable_from(None, None, Err(io::ErrorKind::NotFound.into())).is_err());
    }

    #[test]
    fn the_executable_is_remembered() {
        let path = executable().unwrap();
        assert_eq!(path, std::env::current_exe().unwrap());
        assert!(std::ptr::eq(path, executable().unwrap()));
    }
}
