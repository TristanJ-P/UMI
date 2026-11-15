//! Linux key wrap.
//!
//! The kernel persistent keyring holds one key-encryption key for this user
//! until the computer restarts. A key-encryption key is a key that only wraps
//! the database key. It is not stored in a file. The database key is sealed
//! with AES-GCM under that key. AES-GCM is a standard cipher.
//!
//! This is not Windows DPAPI. A restart drops the kernel key. The file is
//! left on disk and will not open until that key exists again. This module
//! does not delete the file.

use std::fs::OpenOptions;
use std::io::Error as IoError;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::Mutex;

use zeroize::Zeroize;

use crate::crypt;
use crate::SealError;

const WRAP_SESSION: u8 = 2;
const KEYCTL_SETPERM: libc::c_long = 5;
const KEYCTL_SEARCH: libc::c_long = 10;
const KEYCTL_READ: libc::c_long = 11;
const KEYCTL_GET_PERSISTENT: libc::c_long = 22;
const KEY_SPEC_SESSION_KEYRING: libc::c_long = -3;
const USER_PERM: libc::c_long = 0x3f3f0000;
const AAD: &[u8] = b"umi-dek-1";

static CREATE: Mutex<()> = Mutex::new(());

pub(crate) fn wrap_kind() -> u8 {
    WRAP_SESSION
}

pub(crate) fn protect_key(dek: &[u8]) -> Result<Vec<u8>, SealError> {
    if dek.len() != 32 {
        return Err(SealError::new("dek_len"));
    }
    let kek = load_kek()?;
    let mut nonce = [0u8; 12];
    getrandom::getrandom(&mut nonce).map_err(|_| SealError::new("session_key"))?;
    let cipher = crypt::seal(&kek.0, &nonce, AAD, dek)?;
    let mut out = Vec::with_capacity(12 + cipher.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&cipher);
    Ok(out)
}

pub(crate) fn unprotect_key(blob: &[u8]) -> Result<Vec<u8>, SealError> {
    if blob.len() < 12 + 16 {
        return Err(SealError::new("session_key"));
    }
    let kek = load_kek()?;
    let plain = crypt::open(&kek.0, &blob[..12], AAD, &blob[12..])?;
    if plain.len() != 32 {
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

fn load_kek() -> Result<Kek, SealError> {
    let ring = persistent_ring()?;
    if let Some(id) = search(ring)? {
        return read_kek(id);
    }
    let _guard = CREATE.lock().unwrap_or_else(|poison| poison.into_inner());
    let _file = lock_file()?;
    let ring = persistent_ring()?;
    if let Some(id) = search(ring)? {
        return read_kek(id);
    }
    let mut raw = [0u8; 32];
    getrandom::getrandom(&mut raw).map_err(|_| SealError::new("session_key"))?;
    let id = add_key(ring, &raw)?;
    raw.zeroize();
    set_perm(id)?;
    read_kek(id)
}

fn persistent_ring() -> Result<libc::c_long, SealError> {
    let uid = unsafe { libc::getuid() } as libc::c_long;
    let ring = unsafe {
        libc::syscall(
            libc::SYS_keyctl,
            KEYCTL_GET_PERSISTENT,
            uid,
            KEY_SPEC_SESSION_KEYRING,
        )
    };
    if ring < 0 {
        return Err(SealError::new("session_key"));
    }
    Ok(ring)
}

fn search(ring: libc::c_long) -> Result<Option<libc::c_long>, SealError> {
    let id = unsafe {
        libc::syscall(
            libc::SYS_keyctl,
            KEYCTL_SEARCH,
            ring,
            c"user".as_ptr(),
            c"umi-at-rest-kek".as_ptr(),
            0 as libc::c_long,
        )
    };
    if id >= 0 {
        return Ok(Some(id));
    }
    let err = IoError::last_os_error().raw_os_error().unwrap_or(0);
    if err == libc::ENOKEY {
        Ok(None)
    } else {
        Err(SealError::new("session_key"))
    }
}

fn add_key(ring: libc::c_long, payload: &[u8; 32]) -> Result<libc::c_long, SealError> {
    let id = unsafe {
        libc::syscall(
            libc::SYS_add_key,
            c"user".as_ptr(),
            c"umi-at-rest-kek".as_ptr(),
            payload.as_ptr().cast::<libc::c_void>(),
            payload.len() as libc::size_t,
            ring,
        )
    };
    if id < 0 {
        Err(SealError::new("session_key"))
    } else {
        Ok(id)
    }
}

fn set_perm(id: libc::c_long) -> Result<(), SealError> {
    let rc = unsafe { libc::syscall(libc::SYS_keyctl, KEYCTL_SETPERM, id, USER_PERM) };
    if rc < 0 {
        Err(SealError::new("session_key"))
    } else {
        Ok(())
    }
}

fn read_kek(id: libc::c_long) -> Result<Kek, SealError> {
    if set_perm(id).is_err() {
        return Err(SealError::new("session_key"));
    }
    let mut buf = [0u8; 32];
    let n = unsafe {
        libc::syscall(
            libc::SYS_keyctl,
            KEYCTL_READ,
            id,
            buf.as_mut_ptr().cast::<libc::c_char>(),
            buf.len() as libc::size_t,
        )
    };
    if n != 32 {
        buf.zeroize();
        return Err(SealError::new("session_key"));
    }
    Ok(Kek(buf))
}

fn lock_file() -> Result<std::fs::File, SealError> {
    let path = lock_path();
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|_| SealError::new("session_key"))?;
        }
    }
    let file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .mode(0o600)
        .open(&path)
        .map_err(|_| SealError::new("session_key"))?;
    file.lock().map_err(|_| SealError::new("session_key"))?;
    Ok(file)
}

fn lock_path() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir).join("umi-at-rest.lock");
        }
    }
    let mut name = String::from("umi-at-rest-");
    name.push_str(&unsafe { libc::getuid() }.to_string());
    name.push_str(".lock");
    std::env::temp_dir().join(name)
}
