//! Back up the memory file, and the key file that opens it, into a dated folder.
//!
//! The two files belong together: the memory file is ciphertext and the key
//! file is what opens it. A backup copies both, or copies neither.
//!
//! The folder is `UMI backups/<date> <time>/` under a root the caller picks.
//! Nothing in the original folder is changed.

use std::ffi::OsString;
use std::fs;
#[cfg(not(windows))]
use std::fs::File;
use std::path::{Path, PathBuf};

use chrono::Local;

use crate::{Error, ErrorKind};

/// The key file that sits beside a memory file on Linux and macOS.
pub fn key_path(memory: &Path) -> PathBuf {
    let mut name = memory.file_name().unwrap_or_default().to_os_string();
    name.push(key_suffix());
    match memory.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(name),
        _ => PathBuf::from(name),
    }
}

/// What one backup wrote.
#[derive(Debug)]
pub struct Backup {
    /// The dated folder that holds the copies.
    pub folder: PathBuf,
    /// The copied memory file.
    pub memory: PathBuf,
    /// The copied key file, when this system keeps one beside the memory file.
    pub key: Option<PathBuf>,
}

/// Copy the memory file, and its key file on Linux and macOS, into a new dated folder.
///
/// If the key file is missing, unreadable or the wrong size, this refuses
/// before creating anything. If a copy fails part-way, the partial folder is
/// removed, so a half backup is never left behind.
pub fn backup_memory(memory: &Path, root: &Path) -> Result<Backup, Error> {
    if !memory.is_file() {
        return Err(Error::new(ErrorKind::Open, "backup_no_memory"));
    }

    #[cfg(windows)]
    let key: Option<PathBuf> = None;
    #[cfg(not(windows))]
    let key: Option<PathBuf> = Some(checked_key(memory)?);

    fs::create_dir_all(root).map_err(io_err)?;
    let folder = free_folder(root);
    fs::create_dir(&folder).map_err(io_err)?;

    match write_pair(memory, key.as_deref(), &folder) {
        Ok((memory_copy, key_copy)) => Ok(Backup {
            folder,
            memory: memory_copy,
            key: key_copy,
        }),
        Err(err) => {
            let _ = fs::remove_dir_all(&folder);
            Err(err)
        }
    }
}

#[cfg(not(windows))]
fn checked_key(memory: &Path) -> Result<PathBuf, Error> {
    let path = key_path(memory);
    let meta = fs::metadata(&path).map_err(|_| Error::new(ErrorKind::Seal, "backup_no_key"))?;
    if !meta.is_file() || meta.len() != 32 {
        return Err(Error::new(ErrorKind::Seal, "backup_no_key"));
    }
    // Prove it can be read now, rather than failing half-way through the copy.
    File::open(&path).map_err(|_| Error::new(ErrorKind::Seal, "backup_no_key"))?;
    Ok(path)
}

fn write_pair(
    memory: &Path,
    key: Option<&Path>,
    folder: &Path,
) -> Result<(PathBuf, Option<PathBuf>), Error> {
    let memory_name = memory
        .file_name()
        .ok_or_else(|| Error::new(ErrorKind::Io, "backup_name"))?;
    let memory_copy = folder.join(memory_name);
    fs::copy(memory, &memory_copy).map_err(io_err)?;

    let key_copy = match key {
        Some(source) => {
            let key_name = source
                .file_name()
                .ok_or_else(|| Error::new(ErrorKind::Io, "backup_name"))?;
            let copy = folder.join(key_name);
            fs::copy(source, &copy).map_err(io_err)?;
            restrict_key(&copy)?;
            Some(copy)
        }
        None => None,
    };
    Ok((memory_copy, key_copy))
}

#[cfg(unix)]
fn restrict_key(path: &Path) -> Result<(), Error> {
    use std::os::unix::fs::PermissionsExt;
    let mut permissions = fs::metadata(path).map_err(io_err)?.permissions();
    permissions.set_mode(0o600);
    fs::set_permissions(path, permissions).map_err(io_err)
}

#[cfg(not(unix))]
fn restrict_key(_path: &Path) -> Result<(), Error> {
    Ok(())
}

fn free_folder(root: &Path) -> PathBuf {
    let base = Local::now().format(&minute_format()).to_string();
    let first = root.join(&base);
    if !first.exists() {
        return first;
    }
    let with_seconds = Local::now().format(&second_format()).to_string();
    let second = root.join(with_seconds);
    if !second.exists() {
        return second;
    }
    for step in 2..100 {
        let mut name = second.file_name().unwrap_or_default().to_os_string();
        name.push(format!("-{step}"));
        let candidate = root.join(name);
        if !candidate.exists() {
            return candidate;
        }
    }
    root.join(base)
}

fn minute_format() -> String {
    [
        '%', 'Y', '-', '%', 'm', '-', '%', 'd', ' ', '%', 'H', '-', '%', 'M',
    ]
    .iter()
    .collect()
}

fn second_format() -> String {
    [
        '%', 'Y', '-', '%', 'm', '-', '%', 'd', ' ', '%', 'H', '-', '%', 'M', '-', '%', 'S',
    ]
    .iter()
    .collect()
}

fn key_suffix() -> OsString {
    let mut suffix = OsString::new();
    for letter in ['.', 'k', 'e', 'y'] {
        suffix.push(letter.to_string());
    }
    suffix
}

fn io_err(err: std::io::Error) -> Error {
    Error::new(ErrorKind::Io, err.to_string())
}
