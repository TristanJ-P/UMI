//! Load and save the SQLite image in memory.
//!
//! SQLite is the small database the program uses while it is open.
//! The bytes below are that database. The caller seals them before disk.

use std::ptr::NonNull;

use rusqlite::{Connection, DatabaseName};

use crate::SealError;

pub(crate) fn image_bytes(conn: &Connection) -> Result<Vec<u8>, SealError> {
    let data = conn
        .serialize(DatabaseName::Main)
        .map_err(|_| SealError::new("image"))?;
    Ok(data.to_vec())
}

pub(crate) fn image_connection(bytes: &[u8]) -> Result<Connection, SealError> {
    if bytes.len() < 16 || &bytes[..16] != SQLITE_HEADER {
        return Err(SealError::new("image"));
    }
    let mut conn = Connection::open_in_memory().map_err(|_| SealError::new("image"))?;
    let len = i32::try_from(bytes.len()).map_err(|_| SealError::new("image"))?;
    unsafe {
        let raw = rusqlite::ffi::sqlite3_malloc(len);
        if raw.is_null() {
            return Err(SealError::new("image"));
        }
        let ptr = raw.cast::<u8>();
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
        let owned = rusqlite::serialize::OwnedData::from_raw_nonnull(
            NonNull::new_unchecked(ptr),
            bytes.len(),
        );
        if conn.deserialize(DatabaseName::Main, owned, false).is_err() {
            rusqlite::ffi::sqlite3_free(raw);
            return Err(SealError::new("image"));
        }
    }
    Ok(conn)
}

const SQLITE_HEADER: &[u8; 16] = b"SQLite format 3\0";
