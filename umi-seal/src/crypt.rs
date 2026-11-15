//! AES-256-GCM. AES-GCM is a standard cipher that seals bytes.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};

use crate::SealError;

pub(crate) fn seal(
    key: &[u8],
    nonce: &[u8],
    aad: &[u8],
    plain: &[u8],
) -> Result<Vec<u8>, SealError> {
    let cipher = cipher(key, nonce)?;
    cipher
        .encrypt(Nonce::from_slice(nonce), Payload { msg: plain, aad })
        .map_err(|_| SealError::new("seal"))
}

pub(crate) fn open(
    key: &[u8],
    nonce: &[u8],
    aad: &[u8],
    cipher_bytes: &[u8],
) -> Result<Vec<u8>, SealError> {
    let cipher = cipher(key, nonce)?;
    cipher
        .decrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: cipher_bytes,
                aad,
            },
        )
        .map_err(|_| SealError::new("seal"))
}

fn cipher(key: &[u8], nonce: &[u8]) -> Result<Aes256Gcm, SealError> {
    if key.len() != 32 {
        return Err(SealError::new("dek_len"));
    }
    if nonce.len() != 12 {
        return Err(SealError::new("nonce"));
    }
    Aes256Gcm::new_from_slice(key).map_err(|_| SealError::new("seal"))
}
