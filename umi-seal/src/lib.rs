//! Seal the memory database for the signed-in operating-system user.
//!
//! AES-GCM is the cipher. It seals bytes so they cannot be read or quietly
//! changed without the key. The raw key is not written next to the file.
//! Windows wraps it with DPAPI, the Windows function that ties a key to the
//! signed-in user. Linux wraps it with a key-encryption key kept in a file
//! beside the memory file, mode 0600. Neither path asks for a password, and
//! both survive a restart.

#![deny(unsafe_code)]

use std::path::Path;

mod crypt;
#[allow(unsafe_code)]
mod image;
#[allow(unsafe_code)]
mod os;

/// A seal failure. `code` is a machine word, not a sentence for the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SealError {
    code: &'static str,
}

impl SealError {
    fn new(code: &'static str) -> Self {
        Self { code }
    }

    /// A machine word for logs and tests.
    pub fn code(self) -> &'static str {
        self.code
    }
}

/// Which operating-system wrap this build uses.
///
/// `1` is Windows DPAPI. `3` is the Linux key file beside the memory file.
pub fn wrap_kind() -> u8 {
    os::wrap_kind()
}

/// Wrap a 32-byte data key for this signed-in user.
pub fn protect_key(dek: &[u8], memory: &Path) -> Result<Vec<u8>, SealError> {
    os::protect_key(dek, memory)
}

/// Unwrap a data key for this signed-in user. No password is taken.
pub fn unprotect_key(blob: &[u8], memory: &Path) -> Result<Vec<u8>, SealError> {
    os::unprotect_key(blob, memory)
}

/// Seal bytes with AES-GCM. `key` is 32 bytes and `nonce` is 12 bytes.
pub fn seal_bytes(
    key: &[u8],
    nonce: &[u8],
    aad: &[u8],
    plain: &[u8],
) -> Result<Vec<u8>, SealError> {
    crypt::seal(key, nonce, aad, plain)
}

/// Open bytes sealed with AES-GCM.
pub fn open_bytes(
    key: &[u8],
    nonce: &[u8],
    aad: &[u8],
    cipher: &[u8],
) -> Result<Vec<u8>, SealError> {
    crypt::open(key, nonce, aad, cipher)
}

/// Copy the in-memory database into bytes.
pub fn image_bytes(conn: &rusqlite::Connection) -> Result<Vec<u8>, SealError> {
    image::image_bytes(conn)
}

/// Open an in-memory database from bytes previously returned by `image_bytes`.
pub fn image_connection(bytes: &[u8]) -> Result<rusqlite::Connection, SealError> {
    image::image_connection(bytes)
}
