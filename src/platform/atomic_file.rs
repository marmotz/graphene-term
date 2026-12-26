//! Files replaced atomically: written next to their target, then renamed over it, so
//! a reader (another instance, the configuration watcher) never sees a partial file.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// The file `path` points to: `path` itself unless it is a symbolic link, whose chain
/// is followed to its end, existing or not.
pub fn resolve_links(path: &Path) -> io::Result<PathBuf> {
    /// The limit of Linux on the links followed to resolve a path.
    const MAX_LINKS: usize = 40;

    let mut resolved = path.to_path_buf();
    for _ in 0..=MAX_LINKS {
        match fs::symlink_metadata(&resolved) {
            Ok(metadata) if metadata.is_symlink() => {
                let target = fs::read_link(&resolved)?;
                // A relative target starts from the folder of the link.
                resolved.pop();
                resolved.push(target);
            }
            Ok(_) => return Ok(resolved),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(resolved),
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::other("too many levels of symbolic links"))
}

/// Writes a complete replacement next to the target and atomically renames it into place.
pub fn write_atomic(path: &Path, contents: impl AsRef<[u8]>) -> io::Result<()> {
    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    // A rename over a symbolic link would replace the link: write to its target.
    let target = resolve_links(path)?;
    let path = target.as_path();
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let metadata = match fs::metadata(path) {
        Ok(metadata) => Some(metadata),
        Err(error) => {
            // A missing file is a new one: it has no permissions to keep.
            if error.kind() != io::ErrorKind::NotFound {
                log::debug!("cannot keep the permissions of {}: {error}", path.display());
            }
            None
        }
    };
    let mut temp = None;

    for _ in 0..100 {
        let suffix = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".{name}.{}.{}.tmp", std::process::id(), suffix));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => {
                temp = Some((candidate, file));
                break;
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }

    let (temp_path, mut temp_file) = temp.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not allocate a temporary configuration file",
        )
    })?;
    let result = (|| {
        if let Some(metadata) = metadata {
            temp_file.set_permissions(metadata.permissions())?;
        }
        temp_file.write_all(contents.as_ref())?;
        temp_file.sync_all()?;
        drop(temp_file);
        fs::rename(&temp_path, path)?;
        // Persist the rename where the platform supports syncing directories.
        if let Ok(directory) = OpenOptions::new().read(true).open(parent)
            && let Err(error) = directory.sync_all()
        {
            log::debug!("cannot sync {}: {error}", parent.display());
        }
        Ok(())
    })();
    if result.is_err()
        && let Err(error) = fs::remove_file(&temp_path)
    {
        log::debug!("cannot remove {}: {error}", temp_path.display());
    }
    result
}

/// Reads the JSON `file`. A missing file gives `None` silently; an unreadable or
/// corrupt one gives `None` and is logged.
pub fn read_json<T: DeserializeOwned>(file: &Path) -> Option<T> {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        Err(error) => {
            log::warn!("cannot read {}: {error}", file.display());
            return None;
        }
    };
    serde_json::from_str(&text)
        .map_err(|error| log::warn!("ignoring corrupt {}: {error}", file.display()))
        .ok()
}

/// Writes `value` as JSON to `file`, creating its folder, with [`write_atomic`].
pub fn write_json<T: Serialize>(file: &Path, value: &T) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let text = serde_json::to_string_pretty(value).map_err(io::Error::other)?;
    write_atomic(file, &text)
}

#[cfg(test)]
mod tests;
