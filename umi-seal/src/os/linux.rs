//! Linux key wrap.
//!
//! The database key is wrapped with a key-encryption key kept in a small file
//! beside the memory file. The key file is mode 0600 and owned by the user, so
//! no password is asked for and the file opens again after a restart.
//! A key-encryption key only wraps the database key. It is not the database
//! key, and it is not stored inside the memory file.
//!
//! Copying the memory file alone does not open it. Copying the key file beside
//! it does, so the two files belong together. This is not Windows DPAPI: it
//! protects nothing against a program running as the same user, and it is not
//! tied to the operating-system sign-in.

use std::fs::OpenOptions;
use std::io::{ErrorKind as IoErrorKind, Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use zeroize::Zeroize;

use crate::crypt;
use crate::SealError;

const WRAP_FILE: u8 = 3;
const AAD: &[u8] = b"umi-dek-1";
const KEY_LEN: usize = 32;

pub(crate) fn wrap_kind() -> u8 {
    WRAP_FILE
}

pub(crate) fn protect_key(dek: &[u8], memory: &Path) -> Result<Vec<u8>, SealError> {
    if dek.len() != KEY_LEN {
        return Err(SealError::new("dek_len"));
    }
    let kek = load_or_create_kek(memory)?;
    let mut nonce = [0u8; 12];
    getrandom::getrandom(&mut nonce).map_err(|_| SealError::new("key_file"))?;
    let cipher = crypt::seal(&kek.0, &nonce, AAD, dek)?;
    let mut out = Vec::with_capacity(12 + cipher.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&cipher);
    Ok(out)
}

pub(crate) fn unprotect_key(blob: &[u8], memory: &Path) -> Result<Vec<u8>, SealError> {
    if blob.len() < 12 + 16 {
        return Err(SealError::new("key_file"));
    }
    // Opening never creates a key. A missing key file must not be replaced
    // with a fresh one: that would lock the saved memory away for good.
    let kek = read_kek(memory)?.ok_or_else(|| SealError::new("key_file_missing"))?;
    let plain = crypt::open(&kek.0, &blob[..12], AAD, &blob[12..])?;
    if plain.len() != KEY_LEN {
        return Err(SealError::new("dek_len"));
    }
    Ok(plain)
}

struct Kek([u8; 32]);

impl Drop for Kek {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

/// The key file sits beside the memory file: `memory.sqlite` -> `memory.sqlite.key`.
fn key_path(memory: &Path) -> PathBuf {
    let mut name = memory.file_name().unwrap_or_default().to_os_string();
    name.push(".key");
    match memory.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(name),
        _ => PathBuf::from(name),
    }
}

fn load_or_create_kek(memory: &Path) -> Result<Kek, SealError> {
    if let Some(kek) = read_kek(memory)? {
        return Ok(kek);
    }
    let path = key_path(memory);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|_| SealError::new("key_file"))?;
        }
    }
    let mut raw = [0u8; KEY_LEN];
    getrandom::getrandom(&mut raw).map_err(|_| SealError::new("key_file"))?;
    let created = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .and_then(|mut file| {
            file.write_all(&raw)?;
            file.sync_all()
        });
    raw.zeroize();
    match created {
        Ok(()) => read_kek(memory)?.ok_or_else(|| SealError::new("key_file")),
        // Another process won the race. Use its key.
        Err(err) if err.kind() == IoErrorKind::AlreadyExists => {
            read_kek(memory)?.ok_or_else(|| SealError::new("key_file"))
        }
        Err(_) => Err(SealError::new("key_file")),
    }
}

fn read_kek(memory: &Path) -> Result<Option<Kek>, SealError> {
    let path = key_path(memory);
    let mut file = match std::fs::File::open(&path) {
        Ok(file) => file,
        Err(err) if err.kind() == IoErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(SealError::new("key_file")),
    };
    let mut raw = [0u8; KEY_LEN];
    let read = file.read_exact(&mut raw);
    if read.is_err() {
        raw.zeroize();
        return Err(SealError::new("key_file_bad"));
    }
    // A key file that drifted to wider permissions is tightened, not trusted.
    if let Ok(meta) = file.metadata() {
        if meta.permissions().mode() & 0o077 != 0 {
            let mut perms = meta.permissions();
            perms.set_mode(0o600);
            std::fs::set_permissions(&path, perms).map_err(|_| SealError::new("key_file"))?;
        }
        if meta.len() != KEY_LEN as u64 {
            raw.zeroize();
            return Err(SealError::new("key_file_bad"));
        }
    }
    let kek = Kek(raw);
    Ok(Some(kek))
}
