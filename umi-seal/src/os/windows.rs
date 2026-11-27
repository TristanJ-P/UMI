//! Windows key wrap.
//!
//! DPAPI (CryptProtectData) wraps the database key for the signed-in user.
//! The call uses CRYPTPROTECT_UI_FORBIDDEN, so Windows does not show a dialog
//! and the program does not ask for a password. The wrapped bytes are not the
//! raw key. Copying them to another Windows account does not unwrap them.

use std::path::Path;
use std::ptr;

use zeroize::Zeroize;

use crate::SealError;

const WRAP_DPAPI: u8 = 1;

pub(crate) fn wrap_kind() -> u8 {
    WRAP_DPAPI
}

pub(crate) fn protect_key(dek: &[u8], _memory: &Path) -> Result<Vec<u8>, SealError> {
    if dek.len() != 32 {
        return Err(SealError::new("dek_len"));
    }
    let mut copy = dek.to_vec();
    let result = protect_blob(&copy);
    copy.zeroize();
    result
}

pub(crate) fn unprotect_key(blob: &[u8], _memory: &Path) -> Result<Vec<u8>, SealError> {
    let plain = unprotect_blob(blob)?;
    if plain.len() != 32 {
        return Err(SealError::new("dek_len"));
    }
    Ok(plain)
}

fn protect_blob(plain: &[u8]) -> Result<Vec<u8>, SealError> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let mut input: CRYPT_INTEGER_BLOB = blob(plain);
    let mut output = empty_blob();
    let ok = unsafe {
        CryptProtectData(
            &mut input,
            ptr::null(),
            ptr::null(),
            ptr::null::<core::ffi::c_void>(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 || output.pbData.is_null() || output.cbData == 0 {
        free_blob(&output);
        return Err(SealError::new("dpapi"));
    }
    let sealed =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
    unsafe {
        LocalFree(output.pbData.cast());
    }
    if sealed == plain {
        return Err(SealError::new("dpapi"));
    }
    Ok(sealed)
}

fn unprotect_blob(sealed: &[u8]) -> Result<Vec<u8>, SealError> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let mut input: CRYPT_INTEGER_BLOB = blob(sealed);
    let mut output = empty_blob();
    let ok = unsafe {
        CryptUnprotectData(
            &mut input,
            ptr::null_mut(),
            ptr::null(),
            ptr::null::<core::ffi::c_void>(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 || output.pbData.is_null() || output.cbData == 0 {
        free_blob(&output);
        return Err(SealError::new("dpapi"));
    }
    let plain =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
    unsafe {
        LocalFree(output.pbData.cast());
    }
    Ok(plain)
}

fn blob(bytes: &[u8]) -> windows_sys::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB {
    windows_sys::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as *mut u8,
    }
}

fn empty_blob() -> windows_sys::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB {
    windows_sys::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    }
}

fn free_blob(blob: &windows_sys::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB) {
    use windows_sys::Win32::Foundation::LocalFree;
    if !blob.pbData.is_null() {
        unsafe {
            LocalFree(blob.pbData.cast());
        }
    }
}
