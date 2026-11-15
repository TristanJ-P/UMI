//! Wrap the data key for the signed-in user.
//!
//! The wrap is not a password and not a key file next to the database.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(crate) use linux::{protect_key, unprotect_key, wrap_kind};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(crate) use windows::{protect_key, unprotect_key, wrap_kind};

#[cfg(not(any(windows, target_os = "linux")))]
pub(crate) fn wrap_kind() -> u8 {
    2
}

#[cfg(not(any(windows, target_os = "linux")))]
pub(crate) fn protect_key(_dek: &[u8]) -> Result<Vec<u8>, crate::SealError> {
    Err(crate::SealError::new("session_key"))
}

#[cfg(not(any(windows, target_os = "linux")))]
pub(crate) fn unprotect_key(_blob: &[u8]) -> Result<Vec<u8>, crate::SealError> {
    Err(crate::SealError::new("session_key"))
}
