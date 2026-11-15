//! Grant tokens.
//!
//! The plain token is shown once. The database keeps only a hash.
//! A hash is a one-way fingerprint.

use sha2::{Digest, Sha256};

use crate::error::{Error, ErrorKind};

pub(crate) fn new_token() -> Result<String, Error> {
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).map_err(|err| Error::new(ErrorKind::Io, err.to_string()))?;
    Ok(hex_encode(&bytes))
}

pub(crate) fn hash_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    hex_encode(&digest)
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0xf) as usize] as char);
    }
    out
}
