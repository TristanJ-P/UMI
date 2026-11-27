//! The on-disk memory file.
//!
//! The working database is SQLite in memory. SQLite is a small database.
//! The file on disk is ciphertext sealed with AES-GCM, a standard cipher.
//! The raw key is not stored in the file.
//! Windows wraps the key with DPAPI for the signed-in user.
//! Linux wraps it with a key-encryption key in a 0600 file beside the memory
//! file, so the file opens again after a restart.
//! Neither asks for a password.
//!
//! An older ordinary SQLite file is copied into the sealed form.
//! The old file is deleted only after the sealed copy reads back the same rows.
//! A failure leaves the old file on disk.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::Write;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OpenFlags};
use zeroize::Zeroize;

use super::{
    map_grant, map_item, map_read, Dek, Error, ErrorKind, Grant, Item, ReadLogEntry, Store,
};

pub(super) const MAGIC: [u8; 8] = [b'U', b'M', b'I', b'E', b'N', b'C', b'1', 0];
const VERSION: u8 = 1;
const MAX_BYTES: u64 = 32 * 1024 * 1024;
const MAX_WRAPPED: usize = 65_536;

const LEGACY: [u8; 16] = [
    b'S', b'Q', b'L', b'i', b't', b'e', b' ', b'f', b'o', b'r', b'm', b'a', b't', b' ', b'3', 0,
];

/// Hold an exclusive lock beside the memory file for one open Store.
///
/// A second process that opens the same path gets `in_use` and does not load a
/// second in-memory copy. Dropping the File unlocks.
pub(super) fn acquire_lock(path: &Path) -> Result<File, Error> {
    let lock_path = sibling(path, "lock");
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&lock_path)
        .map_err(io_err)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(Error::new(ErrorKind::Open, "in_use")),
        Err(TryLockError::Error(err)) => Err(io_err(err)),
    }
}

pub(super) fn create_new(path: &Path, lock: File) -> Result<Store, Error> {
    if kept_path(path).exists() {
        return Err(Error::new(ErrorKind::Migrate, "migrate_leftover"));
    }
    let conn = Connection::open_in_memory().map_err(query)?;
    super::ensure_schema(&conn)?;
    let dek = Dek::random()?;
    let wrapped = umi_seal::protect_key(dek.as_bytes(), path).map_err(seal_err)?;
    let store = Store {
        conn,
        path: path.to_path_buf(),
        dek,
        wrapped,
        wrap_id: umi_seal::wrap_kind(),
        plaintext_leftover: None,
        poisoned: false,
        _lock: lock,
    };
    store.write_disk()?;
    Ok(store)
}

pub(super) fn open_existing(path: &Path, lock: File) -> Result<Store, Error> {
    if !path.is_file() {
        return Err(Error::new(ErrorKind::Open, "bad_file"));
    }
    let bytes = read_capped(path)?;
    if bytes.starts_with(&LEGACY) {
        return migrate(path, lock);
    }
    if bytes.starts_with(&MAGIC) {
        let mut store = store_from_bytes(path, &bytes, lock, path)?;
        note_leftover(&mut store);
        return Ok(store);
    }
    Err(Error::new(ErrorKind::Open, "bad_file"))
}

pub(super) fn pack(
    dek: &[u8],
    wrapped: &[u8],
    wrap_id: u8,
    plain: &[u8],
) -> Result<Vec<u8>, Error> {
    if wrapped.len() > MAX_WRAPPED {
        return Err(Error::new(ErrorKind::Seal, "wrapped_len"));
    }
    let mut header = Vec::with_capacity(14 + wrapped.len());
    header.extend_from_slice(&MAGIC);
    header.push(VERSION);
    header.push(wrap_id);
    let len =
        u32::try_from(wrapped.len()).map_err(|_| Error::new(ErrorKind::Seal, "wrapped_len"))?;
    header.extend_from_slice(&len.to_le_bytes());
    header.extend_from_slice(wrapped);
    let mut nonce = [0u8; 12];
    getrandom::getrandom(&mut nonce).map_err(|err| Error::new(ErrorKind::Seal, err.to_string()))?;
    let cipher = umi_seal::seal_bytes(dek, &nonce, &header, plain).map_err(seal_err)?;
    header.extend_from_slice(&nonce);
    header.extend_from_slice(&cipher);
    Ok(header)
}

fn migrate(path: &Path, lock: File) -> Result<Store, Error> {
    let kept = kept_path(path);
    if kept.exists() {
        return Err(Error::new(ErrorKind::Migrate, "migrate_leftover"));
    }
    refuse_sidecars(path)?;
    let snap = read_legacy(path)?;
    let tmp = sibling(path, "encrypting");
    if tmp.exists() && fs::remove_file(&tmp).is_err() {
        return Err(Error::new(ErrorKind::Migrate, "migrate_temp"));
    }
    if let Err(err) = stage(&tmp, &snap, path) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    if let Err(err) = swap_in(path, &tmp, &kept) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    let bytes = read_capped(path)?;
    let store = store_from_bytes(path, &bytes, lock, path)?;
    if snap_of(&store.conn)? != snap {
        return Err(Error::new(ErrorKind::Migrate, "migrate_verify"));
    }
    finish_kept(store, &kept)
}

fn stage(tmp: &Path, snap: &Snap, key_at: &Path) -> Result<(), Error> {
    let conn = Connection::open_in_memory().map_err(query)?;
    super::ensure_schema(&conn)?;
    write_snap(&conn, snap)?;
    if snap_of(&conn)? != *snap {
        return Err(Error::new(ErrorKind::Migrate, "migrate_mismatch"));
    }
    let dek = Dek::random()?;
    let wrapped = umi_seal::protect_key(dek.as_bytes(), key_at).map_err(seal_err)?;
    let mut plain = umi_seal::image_bytes(&conn).map_err(seal_err)?;
    let packed = pack(dek.as_bytes(), &wrapped, umi_seal::wrap_kind(), &plain)?;
    plain.zeroize();
    write_new(tmp, &packed)?;
    let check_bytes = read_capped(tmp)?;
    let check_lock = acquire_lock(tmp)?;
    let check = store_from_bytes(tmp, &check_bytes, check_lock, key_at)?;
    if snap_of(&check.conn)? != *snap {
        return Err(Error::new(ErrorKind::Migrate, "migrate_mismatch"));
    }
    Ok(())
}

fn finish_kept(mut store: Store, kept: &Path) -> Result<Store, Error> {
    if fs::remove_file(kept).is_err() {
        store.plaintext_leftover = Some(kept.to_path_buf());
    }
    Ok(store)
}

fn note_leftover(store: &mut Store) {
    let kept = kept_path(&store.path);
    if !kept.exists() {
        return;
    }
    if fs::remove_file(&kept).is_err() {
        store.plaintext_leftover = Some(kept);
    }
}

fn store_from_bytes(
    path: &Path,
    bytes: &[u8],
    lock: File,
    key_at: &Path,
) -> Result<Store, Error> {
    let mut opened = unpack(bytes, key_at)?;
    let conn = match umi_seal::image_connection(&opened.plain) {
        Ok(conn) => conn,
        Err(err) => {
            opened.plain.zeroize();
            return Err(seal_err(err));
        }
    };
    opened.plain.zeroize();
    let changed = super::ensure_schema(&conn)?;
    let store = Store {
        conn,
        path: path.to_path_buf(),
        dek: opened.dek,
        wrapped: opened.wrapped,
        wrap_id: opened.wrap_id,
        plaintext_leftover: None,
        poisoned: false,
        _lock: lock,
    };
    if changed {
        store.write_disk()?;
    }
    Ok(store)
}

struct Opened {
    plain: Vec<u8>,
    dek: Dek,
    wrapped: Vec<u8>,
    wrap_id: u8,
}

fn unpack(bytes: &[u8], key_at: &Path) -> Result<Opened, Error> {
    if bytes.len() < 8 + 2 + 4 + 12 + 16 || bytes[..8] != MAGIC {
        return Err(Error::new(ErrorKind::Seal, "short"));
    }
    if bytes[8] != VERSION {
        return Err(Error::new(ErrorKind::Seal, "version"));
    }
    let wrap_id = bytes[9];
    // Wrap 2 tied the key to one session. That key is gone after a restart, so
    // say so and leave the file alone rather than minting a new key over it.
    if wrap_id == 2 {
        return Err(Error::new(ErrorKind::Seal, "old_wrap"));
    }
    if wrap_id != umi_seal::wrap_kind() {
        return Err(Error::new(ErrorKind::Seal, "wrap_mismatch"));
    }
    let mut len_bytes = [0u8; 4];
    len_bytes.copy_from_slice(&bytes[10..14]);
    let wrapped_len = u32::from_le_bytes(len_bytes) as usize;
    if wrapped_len > MAX_WRAPPED {
        return Err(Error::new(ErrorKind::Seal, "wrapped_len"));
    }
    let wrapped_end = 14usize
        .checked_add(wrapped_len)
        .ok_or_else(|| Error::new(ErrorKind::Seal, "short"))?;
    let nonce_end = wrapped_end
        .checked_add(12)
        .ok_or_else(|| Error::new(ErrorKind::Seal, "short"))?;
    if bytes.len() < nonce_end + 16 {
        return Err(Error::new(ErrorKind::Seal, "short"));
    }
    let wrapped = bytes[14..wrapped_end].to_vec();
    let mut dek_bytes =
        umi_seal::unprotect_key(&wrapped, key_at).map_err(seal_err)?;
    let plain = match umi_seal::open_bytes(
        &dek_bytes,
        &bytes[wrapped_end..nonce_end],
        &bytes[..wrapped_end],
        &bytes[nonce_end..],
    ) {
        Ok(plain) => plain,
        Err(err) => {
            dek_bytes.zeroize();
            return Err(seal_err(err));
        }
    };
    let dek = Dek::from_vec(dek_bytes)?;
    Ok(Opened {
        plain,
        dek,
        wrapped,
        wrap_id,
    })
}

fn read_legacy(path: &Path) -> Result<Snap, Error> {
    let conn =
        Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(query)?;
    if !table_exists(&conn, "items")? {
        return Err(Error::new(ErrorKind::Migrate, "migrate_shape"));
    }
    let items = rows(&conn, include_str!("sql/list_items"), map_item)?;
    let (grants, hashes) = if table_exists(&conn, "grants")? {
        let grants = rows(&conn, include_str!("sql/list_grants"), map_grant)?;
        let hashes = if hash_column(&conn)? {
            hash_rows(&conn)?
        } else {
            grants.iter().map(|grant| (grant.id, None)).collect()
        };
        (grants, hashes)
    } else {
        (Vec::new(), Vec::new())
    };
    let reads = if table_exists(&conn, "read_log")? && table_exists(&conn, "grants")? {
        rows(&conn, include_str!("sql/list_reads"), map_read)?
    } else {
        Vec::new()
    };
    Ok(Snap {
        items,
        grants,
        hashes,
        reads,
    })
}

fn write_snap(conn: &Connection, snap: &Snap) -> Result<(), Error> {
    for item in &snap.items {
        conn.execute(
            include_str!("sql/insert_item_id"),
            params![
                item.id,
                item.tag.as_stored(),
                item.body,
                item.updated_unix_ms
            ],
        )
        .map_err(query)?;
    }
    if snap.hashes.len() != snap.grants.len() {
        return Err(Error::new(ErrorKind::Migrate, "migrate_shape"));
    }
    for (grant, (_id, hash)) in snap.grants.iter().zip(snap.hashes.iter()) {
        if !grant.read_only {
            return Err(Error::new(ErrorKind::Migrate, "migrate_shape"));
        }
        conn.execute(
            include_str!("sql/insert_grant_id"),
            params![
                grant.id,
                grant.name,
                grant.scope,
                1,
                grant.created_unix_ms,
                grant.expires_unix_ms,
                grant.revoked_unix_ms,
                grant.last_used_unix_ms,
                hash,
            ],
        )
        .map_err(query)?;
    }
    for read in &snap.reads {
        conn.execute(
            include_str!("sql/insert_read_id"),
            params![read.id, read.grant_id, read.pack, read.read_unix_ms],
        )
        .map_err(query)?;
    }
    Ok(())
}

fn snap_of(conn: &Connection) -> Result<Snap, Error> {
    Ok(Snap {
        items: rows(conn, include_str!("sql/list_items"), map_item)?,
        grants: rows(conn, include_str!("sql/list_grants"), map_grant)?,
        hashes: hash_rows(conn)?,
        reads: rows(conn, include_str!("sql/list_reads"), map_read)?,
    })
}

#[derive(Clone, PartialEq, Eq)]
struct Snap {
    items: Vec<Item>,
    grants: Vec<Grant>,
    hashes: Vec<(i64, Option<String>)>,
    reads: Vec<ReadLogEntry>,
}

fn rows<T, F>(conn: &Connection, sql: &str, map: F) -> Result<Vec<T>, Error>
where
    F: FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
{
    let mut statement = conn.prepare(sql).map_err(query)?;
    let mapped = statement.query_map([], map).map_err(query)?;
    let mut out = Vec::new();
    for row in mapped {
        out.push(row.map_err(query)?);
    }
    Ok(out)
}

fn hash_rows(conn: &Connection) -> Result<Vec<(i64, Option<String>)>, Error> {
    rows(conn, include_str!("sql/list_grant_hashes"), |row| {
        Ok((row.get(0)?, row.get(1)?))
    })
}

fn hash_column(conn: &Connection) -> Result<bool, Error> {
    let count: i64 = conn
        .query_row(include_str!("sql/token_hash_column"), [], |row| row.get(0))
        .map_err(query)?;
    Ok(count != 0)
}

fn table_exists(conn: &Connection, name: &str) -> Result<bool, Error> {
    let count: i64 = conn
        .query_row(include_str!("sql/table_count"), params![name], |row| {
            row.get(0)
        })
        .map_err(query)?;
    Ok(count != 0)
}

fn refuse_sidecars(path: &Path) -> Result<(), Error> {
    for tail in ["-wal", "-shm", "-journal"] {
        if appended(path, tail).exists() {
            return Err(Error::new(ErrorKind::Migrate, "migrate_sidecar"));
        }
    }
    Ok(())
}

fn swap_in(path: &Path, tmp: &Path, kept: &Path) -> Result<(), Error> {
    fs::rename(path, kept).map_err(io_err)?;
    if let Err(err) = fs::rename(tmp, path) {
        if fs::rename(kept, path).is_err() {
            return Err(Error::new(ErrorKind::Migrate, "migrate_restore"));
        }
        return Err(io_err(err));
    }
    Ok(())
}

pub(super) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let tmp = sibling(path, "writing");
    if tmp.exists() && fs::remove_file(&tmp).is_err() {
        return Err(Error::new(ErrorKind::Io, "writing_temp"));
    }
    if let Err(err) = write_new(&tmp, bytes) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    if !path.exists() {
        return fs::rename(&tmp, path).map_err(io_err);
    }
    let previous = sibling(path, "previous");
    if previous.exists() && fs::remove_file(&previous).is_err() {
        let _ = fs::remove_file(&tmp);
        return Err(Error::new(ErrorKind::Io, "previous_file"));
    }
    if let Err(err) = fs::rename(path, &previous) {
        let _ = fs::remove_file(&tmp);
        return Err(io_err(err));
    }
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::rename(&previous, path);
        return Err(io_err(err));
    }
    let _ = fs::remove_file(&previous);
    Ok(())
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let mut file = File::create(path).map_err(io_err)?;
    file.write_all(bytes).map_err(io_err)?;
    file.sync_all().map_err(io_err)?;
    Ok(())
}

fn read_capped(path: &Path) -> Result<Vec<u8>, Error> {
    let meta = fs::metadata(path).map_err(io_err)?;
    if !meta.is_file() {
        return Err(Error::new(ErrorKind::Open, "bad_file"));
    }
    if meta.len() > MAX_BYTES {
        return Err(Error::new(ErrorKind::Open, "too_large"));
    }
    fs::read(path).map_err(io_err)
}

fn kept_path(path: &Path) -> PathBuf {
    sibling(path, "before-encrypt")
}

pub(super) fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut tail = String::from(".");
    tail.push_str(suffix);
    appended(path, &tail)
}

fn appended(path: &Path, tail: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(tail);
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(name),
        _ => PathBuf::from(name),
    }
}

fn seal_err(err: umi_seal::SealError) -> Error {
    Error::new(ErrorKind::Seal, err.code())
}

fn query(err: impl ToString) -> Error {
    Error::new(ErrorKind::Query, err.to_string())
}

fn io_err(err: std::io::Error) -> Error {
    Error::new(ErrorKind::Io, err.to_string())
}
