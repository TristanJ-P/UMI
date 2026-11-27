//! Wrap the data key for the signed-in user.
//!
//! Windows wraps it with DPAPI. Linux wraps it with a key file beside the
//! memory file, mode 0600. Neither path asks for a password.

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
pub(crate) fn protect_key(
    _dek: &[u8],
    _memory: &std::path::Path,
) -> Result<Vec<u8>, crate::SealError> {
    Err(crate::SealError::new("session_key"))
}

#[cfg(not(any(windows, target_os = "linux")))]
pub(crate) fn unprotect_key(
    _blob: &[u8],
    _memory: &std::path::Path,
) -> Result<Vec<u8>, crate::SealError> {
    Err(crate::SealError::new("session_key"))
}
