//! The memory store.
//!
//! The working copy is SQLite in memory. SQLite is a small database.
//! The file on disk is sealed with a cipher. The raw key is not next to it.
//! The signed-in operating-system user unlocks it. There is no password.
//! Delete removes a row. It does not scrub leftover bytes on the disk.
//!
//! The caller passes the file path. This library does not choose a home folder.
//! The window passes the path when it opens.
//!
//! These methods change memory only when the caller asks.
//! `suggest` stores a proposal. It does not add a memory item.
//! `approve_suggestion` is the only method that copies a proposal into items.
//! `reject_suggestion` removes the proposal and does not add a memory item.

mod disk;

use std::fs::{self, File};
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use zeroize::Zeroize;

use crate::error::{Error, ErrorKind};

/// Who an item is about.
///
/// `Me` is the person. `Work` is their work. An item has one tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tag {
    /// The person's own notes.
    Me,
    /// Notes about the person's work.
    Work,
}

impl Tag {
    pub(crate) fn as_stored(self) -> &'static str {
        match self {
            Tag::Me => "me",
            Tag::Work => "work",
        }
    }

    fn from_stored(text: &str) -> Result<Self, Error> {
        match text {
            "me" => Ok(Tag::Me),
            "work" => Ok(Tag::Work),
            _ => Err(Error::new(ErrorKind::Query, "bad_tag")),
        }
    }
}

/// One memory item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The row id. The database assigns it.
    pub id: i64,
    /// `Me` or `Work`.
    pub tag: Tag,
    /// The text the user wrote. UTF-8.
    pub body: String,
    /// When the user last updated it.
    ///
    /// Milliseconds since 1970-01-01 00:00 UTC. The caller supplies this.
    pub updated_unix_ms: i64,
}

/// A proposal that is not a memory item yet.
///
/// It stays out of packs until `approve_suggestion` copies it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    /// The row id. The database assigns it.
    pub id: i64,
    /// `Me` or `Work`. The tag the proposal would use if approved.
    pub tag: Tag,
    /// The proposed text. UTF-8.
    pub body: String,
    /// When the proposal was held.
    ///
    /// Milliseconds since 1970-01-01 00:00 UTC. The caller supplies this.
    pub created_unix_ms: i64,
}

/// The open database.
///
/// Use it from one thread. The window will own it.
/// Opening takes a path only. It does not take a password.
/// Only one process may hold a given memory file at a time.
/// The exclusive lock file next to it is held for this Store's life.
pub struct Store {
    conn: Connection,
    path: PathBuf,
    dek: Dek,
    wrapped: Vec<u8>,
    wrap_id: u8,
    plaintext_leftover: Option<PathBuf>,
    poisoned: bool,
    /// Sidecar lock. Dropping the Store releases it.
    _lock: File,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("store")
            .field("wrap_id", &self.wrap_id)
            .field("poisoned", &self.poisoned)
            .finish()
    }
}

struct Dek([u8; 32]);

impl Drop for Dek {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl Dek {
    fn random() -> Result<Self, Error> {
        let mut bytes = [0u8; 32];
        getrandom::getrandom(&mut bytes)
            .map_err(|err| Error::new(ErrorKind::Seal, err.to_string()))?;
        Ok(Self(bytes))
    }

    fn from_vec(mut bytes: Vec<u8>) -> Result<Self, Error> {
        if bytes.len() != 32 {
            bytes.zeroize();
            return Err(Error::new(ErrorKind::Seal, "dek_len"));
        }
        let mut dek = [0u8; 32];
        dek.copy_from_slice(&bytes);
        bytes.zeroize();
        Ok(Self(dek))
    }

    fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl Store {
    /// Open the memory file, or create it if it is missing.
    ///
    /// The parent folder is created when it is missing.
    /// The path is whatever the caller passes.
    /// An older unencrypted database is sealed in place.
    /// If that move fails, the older file is not deleted.
    /// A second open of the same path while this Store is alive fails with `in_use`.
    pub fn open(path: &Path) -> Result<Self, Error> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|err| Error::new(ErrorKind::Io, err.to_string()))?;
            }
        }
        let lock = disk::acquire_lock(path)?;
        if !path.exists() {
            if disk::sibling(path, "before-encrypt").exists() {
                return Err(Error::new(ErrorKind::Migrate, "migrate_leftover"));
            }
            return disk::create_new(path, lock);
        }
        disk::open_existing(path, lock)
    }

    pub(crate) fn wrap_name(&self) -> &'static str {
        match self.wrap_id {
            1 => "dpapi",
            3 => "file",
            _ => "session",
        }
    }

    pub(crate) fn plaintext_leftover(&self) -> Option<&Path> {
        self.plaintext_leftover.as_deref()
    }

    fn ready(&self) -> Result<(), Error> {
        if self.poisoned {
            Err(Error::new(ErrorKind::Seal, "poison"))
        } else {
            Ok(())
        }
    }

    fn write_disk(&self) -> Result<(), Error> {
        let mut plain = umi_seal::image_bytes(&self.conn)
            .map_err(|err| Error::new(ErrorKind::Seal, err.code()))?;
        let packed = disk::pack(self.dek.as_bytes(), &self.wrapped, self.wrap_id, &plain)?;
        plain.zeroize();
        disk::write_atomic(&self.path, &packed)
    }

    fn change<T>(&mut self, f: impl FnOnce(&Connection) -> Result<T, Error>) -> Result<T, Error> {
        self.ready()?;
        let mut before = umi_seal::image_bytes(&self.conn)
            .map_err(|err| Error::new(ErrorKind::Seal, err.code()))?;
        if let Err(err) = self.conn.execute_batch("begin") {
            before.zeroize();
            return Err(Error::new(ErrorKind::Query, err.to_string()));
        }
        let value = match f(&self.conn) {
            Ok(value) => value,
            Err(err) => {
                let _ = self.conn.execute_batch("rollback");
                before.zeroize();
                return Err(err);
            }
        };
        if let Err(err) = self.conn.execute_batch("commit") {
            let _ = self.conn.execute_batch("rollback");
            before.zeroize();
            return Err(Error::new(ErrorKind::Query, err.to_string()));
        }
        if let Err(err) = self.write_disk() {
            match umi_seal::image_connection(&before) {
                Ok(conn) => self.conn = conn,
                Err(_) => self.poisoned = true,
            }
            before.zeroize();
            return Err(err);
        }
        before.zeroize();
        Ok(value)
    }

    /// Every item, oldest update first.
    ///
    /// When two updates share a time, the smaller id comes first.
    pub fn list(&self) -> Result<Vec<Item>, Error> {
        self.ready()?;
        let mut statement = self
            .conn
            .prepare(include_str!("sql/list_items"))
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        let rows = statement
            .query_map([], map_item)
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row.map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?);
        }
        Ok(items)
    }

    /// One item, if that id exists.
    pub fn get(&self, id: i64) -> Result<Option<Item>, Error> {
        self.ready()?;
        self.conn
            .query_row(include_str!("sql/get_item"), params![id], map_item)
            .optional()
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))
    }

    /// Add an item and return it.
    ///
    /// `updated_unix_ms` is milliseconds since 1970-01-01 00:00 UTC.
    pub fn add(&mut self, tag: Tag, body: &str, updated_unix_ms: i64) -> Result<Item, Error> {
        let stored = tag.as_stored();
        let id = self.change(|conn| {
            conn.execute(
                include_str!("sql/insert_item"),
                params![stored, body, updated_unix_ms],
            )
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
            Ok(conn.last_insert_rowid())
        })?;
        self.get(id)?
            .ok_or_else(|| Error::new(ErrorKind::Query, "missing_after_add"))
    }

    /// Change the tag, the text, and the update time of one item.
    pub fn edit(
        &mut self,
        id: i64,
        tag: Tag,
        body: &str,
        updated_unix_ms: i64,
    ) -> Result<Item, Error> {
        let stored = tag.as_stored();
        self.change(|conn| {
            let changed = conn
                .execute(
                    include_str!("sql/update_item"),
                    params![stored, body, updated_unix_ms, id],
                )
                .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
            if changed == 0 {
                Err(Error::bare(ErrorKind::MissingItem))
            } else {
                Ok(())
            }
        })?;
        self.get(id)?
            .ok_or_else(|| Error::bare(ErrorKind::MissingItem))
    }

    /// Remove one item.
    ///
    /// The row is gone on the next read. Old bytes may still sit on disk
    /// until the computer reuses that space.
    pub fn delete(&mut self, id: i64) -> Result<(), Error> {
        self.change(|conn| {
            let changed = conn
                .execute(include_str!("sql/delete_item"), params![id])
                .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
            if changed == 0 {
                Err(Error::bare(ErrorKind::MissingItem))
            } else {
                Ok(())
            }
        })
    }

    /// Hold a proposal. This does not add a memory item.
    pub fn suggest(
        &mut self,
        tag: Tag,
        body: &str,
        created_unix_ms: i64,
    ) -> Result<Suggestion, Error> {
        let stored = tag.as_stored();
        let id = self.change(|conn| {
            conn.execute(
                include_str!("sql/insert_suggestion"),
                params![stored, body, created_unix_ms],
            )
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
            Ok(conn.last_insert_rowid())
        })?;
        self.get_suggestion(id)?
            .ok_or_else(|| Error::new(ErrorKind::Query, "missing_suggestion"))
    }

    /// Every proposal, oldest first.
    ///
    /// When two proposals share a time, the smaller id comes first.
    pub fn list_suggestions(&self) -> Result<Vec<Suggestion>, Error> {
        self.ready()?;
        let mut statement = self
            .conn
            .prepare(include_str!("sql/list_suggestions"))
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        let rows = statement
            .query_map([], map_suggestion)
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        let mut suggestions = Vec::new();
        for row in rows {
            suggestions.push(row.map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?);
        }
        Ok(suggestions)
    }

    /// Copy one proposal into memory and remove the proposal.
    ///
    /// A missing proposal adds nothing. The item and the removal commit together.
    pub fn approve_suggestion(&mut self, id: i64, updated_unix_ms: i64) -> Result<Item, Error> {
        let item_id = self.change(|conn| {
            let found = conn
                .query_row(
                    include_str!("sql/get_suggestion"),
                    params![id],
                    map_suggestion,
                )
                .optional()
                .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
            let Some(suggestion) = found else {
                return Err(Error::new(ErrorKind::Query, "missing_suggestion"));
            };
            let stored = suggestion.tag.as_stored();
            conn.execute(
                include_str!("sql/insert_item"),
                params![stored, suggestion.body, updated_unix_ms],
            )
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
            let item_id = conn.last_insert_rowid();
            let removed = conn
                .execute(include_str!("sql/delete_suggestion"), params![id])
                .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
            if removed != 1 {
                return Err(Error::new(ErrorKind::Query, "missing_suggestion"));
            }
            Ok(item_id)
        })?;
        self.get(item_id)?
            .ok_or_else(|| Error::new(ErrorKind::Query, "missing_after_add"))
    }

    /// Remove one proposal. Memory items stay as they were.
    pub fn reject_suggestion(&mut self, id: i64) -> Result<(), Error> {
        self.change(|conn| {
            let changed = conn
                .execute(include_str!("sql/delete_suggestion"), params![id])
                .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
            if changed == 0 {
                Err(Error::new(ErrorKind::Query, "missing_suggestion"))
            } else {
                Ok(())
            }
        })
    }

    fn get_suggestion(&self, id: i64) -> Result<Option<Suggestion>, Error> {
        self.ready()?;
        self.conn
            .query_row(
                include_str!("sql/get_suggestion"),
                params![id],
                map_suggestion,
            )
            .optional()
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))
    }

    /// Remove every item.
    ///
    /// The rows are gone on the next read. Old bytes may still sit on disk
    /// until the computer reuses that space.
    pub fn delete_all(&mut self) -> Result<(), Error> {
        self.change(|conn| {
            conn.execute(include_str!("sql/delete_all"), [])
                .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
            Ok(())
        })
    }

    /// Turn on one read-only grant. The caller picks the scope and the expiry time.
    pub fn create_grant(
        &mut self,
        name: &str,
        scope: &str,
        created_unix_ms: i64,
        expires_unix_ms: Option<i64>,
        token_hash: &str,
    ) -> Result<Grant, Error> {
        if name.trim().is_empty() || name.chars().any(|ch| ch == '\n' || ch == '\r') {
            return Err(Error::new(ErrorKind::Query, "blank_name"));
        }
        if !matches!(scope, "me" | "work" | "both") {
            return Err(Error::new(ErrorKind::Query, "bad_scope"));
        }
        let id = self.change(|conn| {
            conn.execute(
                include_str!("sql/insert_grant"),
                params![name, scope, created_unix_ms, expires_unix_ms, token_hash],
            )
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
            Ok(conn.last_insert_rowid())
        })?;
        self.get_grant(id)?
            .ok_or_else(|| Error::new(ErrorKind::Query, "missing_grant"))
    }

    pub fn get_grant_by_hash(&self, token_hash: &str) -> Result<Option<Grant>, Error> {
        self.ready()?;
        self.conn
            .query_row(
                include_str!("sql/get_grant_by_hash"),
                params![token_hash],
                map_grant,
            )
            .optional()
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))
    }

    pub fn list_grants(&self) -> Result<Vec<Grant>, Error> {
        self.ready()?;
        let mut statement = self
            .conn
            .prepare(include_str!("sql/list_grants"))
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        let rows = statement
            .query_map([], map_grant)
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        let mut grants = Vec::new();
        for row in rows {
            grants.push(row.map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?);
        }
        Ok(grants)
    }

    pub fn get_grant(&self, id: i64) -> Result<Option<Grant>, Error> {
        self.ready()?;
        self.conn
            .query_row(include_str!("sql/get_grant"), params![id], map_grant)
            .optional()
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))
    }

    /// Mark one grant revoked. A later read must refuse it.
    pub fn revoke_grant(&mut self, id: i64, revoked_unix_ms: i64) -> Result<(), Error> {
        self.change(|conn| {
            let changed = conn
                .execute(
                    include_str!("sql/revoke_grant"),
                    params![revoked_unix_ms, id],
                )
                .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
            if changed == 0 {
                let found = conn
                    .query_row(include_str!("sql/get_grant"), params![id], |row| {
                        row.get::<_, i64>(0)
                    })
                    .optional()
                    .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
                if found.is_none() {
                    return Err(Error::new(ErrorKind::Query, "missing_grant"));
                }
            }
            Ok(())
        })
    }

    /// Mark every grant that is still on as revoked.
    pub fn revoke_all_grants(&mut self, revoked_unix_ms: i64) -> Result<(), Error> {
        self.change(|conn| {
            conn.execute(
                include_str!("sql/revoke_all_grants"),
                params![revoked_unix_ms],
            )
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
            Ok(())
        })
    }

    /// Record that a grant read a pack. The row has no memory text.
    pub fn record_read(
        &mut self,
        grant_id: i64,
        pack: &str,
        read_unix_ms: i64,
    ) -> Result<(), Error> {
        self.change(|conn| {
            conn.execute(
                include_str!("sql/insert_read"),
                params![grant_id, pack, read_unix_ms],
            )
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
            conn.execute(
                include_str!("sql/touch_grant"),
                params![read_unix_ms, grant_id],
            )
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
            Ok(())
        })
    }

    pub fn list_reads(&self) -> Result<Vec<ReadLogEntry>, Error> {
        self.ready()?;
        let mut statement = self
            .conn
            .prepare(include_str!("sql/list_reads"))
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        let rows = statement
            .query_map([], map_read)
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        let mut reads = Vec::new();
        for row in rows {
            reads.push(row.map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?);
        }
        Ok(reads)
    }
}

/// One grant the user turned on. It can only read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    pub id: i64,
    pub name: String,
    pub scope: String,
    pub read_only: bool,
    pub created_unix_ms: i64,
    pub expires_unix_ms: Option<i64>,
    pub revoked_unix_ms: Option<i64>,
    pub last_used_unix_ms: Option<i64>,
}

/// One line in the read log. It names the grant, the pack, and the time.
/// It does not hold the memory text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadLogEntry {
    pub id: i64,
    pub grant_id: i64,
    pub grant_name: String,
    pub pack: String,
    pub read_unix_ms: i64,
}

fn ensure_schema(conn: &Connection) -> Result<bool, Error> {
    let suggestions_before: i64 = conn
        .query_row(
            include_str!("sql/table_count"),
            params!["suggestions"],
            |row| row.get(0),
        )
        .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
    conn.execute(include_str!("sql/create_table"), [])
        .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
    conn.execute(include_str!("sql/create_grants"), [])
        .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
    conn.execute(include_str!("sql/create_read_log"), [])
        .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
    conn.execute(include_str!("sql/create_suggestions"), [])
        .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
    let mut changed = suggestions_before == 0;
    let hash_column: i64 = conn
        .query_row(include_str!("sql/token_hash_column"), [], |row| row.get(0))
        .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
    if hash_column == 0 {
        conn.execute(include_str!("sql/add_token_hash"), [])
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        changed = true;
    }
    Ok(changed)
}

fn map_grant(row: &rusqlite::Row<'_>) -> rusqlite::Result<Grant> {
    let read_only: i64 = row.get(3)?;
    Ok(Grant {
        id: row.get(0)?,
        name: row.get(1)?,
        scope: row.get(2)?,
        read_only: read_only == 1,
        created_unix_ms: row.get(4)?,
        expires_unix_ms: row.get(5)?,
        revoked_unix_ms: row.get(6)?,
        last_used_unix_ms: row.get(7)?,
    })
}

fn map_suggestion(row: &rusqlite::Row<'_>) -> rusqlite::Result<Suggestion> {
    let id: i64 = row.get(0)?;
    let tag_text: String = row.get(1)?;
    let body: String = row.get(2)?;
    let created_unix_ms: i64 = row.get(3)?;
    let tag = Tag::from_stored(&tag_text).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(err))
    })?;
    Ok(Suggestion {
        id,
        tag,
        body,
        created_unix_ms,
    })
}

fn map_item(row: &rusqlite::Row<'_>) -> rusqlite::Result<Item> {
    let id: i64 = row.get(0)?;
    let tag_text: String = row.get(1)?;
    let body: String = row.get(2)?;
    let updated_unix_ms: i64 = row.get(3)?;
    let tag = Tag::from_stored(&tag_text).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(err))
    })?;
    Ok(Item {
        id,
        tag,
        body,
        updated_unix_ms,
    })
}

fn map_read(row: &rusqlite::Row<'_>) -> rusqlite::Result<ReadLogEntry> {
    Ok(ReadLogEntry {
        id: row.get(0)?,
        grant_id: row.get(1)?,
        grant_name: row.get(2)?,
        pack: row.get(3)?,
        read_unix_ms: row.get(4)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    use crate::error::ErrorKind;

    fn scratch(name: &str) -> PathBuf {
        static TICK: AtomicU64 = AtomicU64::new(1);
        let tick = TICK.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("umi-disk-{nanos}-{tick}"));
        fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    fn cleanup(path: &Path) {
        if let Some(dir) = path.parent() {
            let _ = fs::remove_dir_all(dir);
        }
    }

    fn must_fail(path: &Path) -> Error {
        match Store::open(path) {
            Ok(_) => panic!("opened"),
            Err(err) => err,
        }
    }

    #[test]
    fn file_is_ciphertext_and_reopen_needs_no_secret() {
        let path = scratch("memory.sqlite");
        let mut store = Store::open(&path).unwrap();
        store.add(Tag::Me, "Likes short answers.", 1).unwrap();
        let dek = store.dek.0;
        let wrapped = store.wrapped.clone();
        drop(store);
        let bytes = fs::read(&path).unwrap();
        assert_eq!(&bytes[..8], &super::disk::MAGIC);
        assert_ne!(wrapped.as_slice(), &dek);
        assert!(!bytes.windows(32).any(|window| window == dek));
        assert!(bytes
            .windows(wrapped.len())
            .any(|window| window == wrapped.as_slice()));
        assert!(!bytes
            .windows(b"Likes short answers.".len())
            .any(|window| window == b"Likes short answers."));
        let names: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        // Linux keeps a key file beside the memory file now, so the check is
        // no longer "no key anywhere": it must be exactly 32 bytes, mode 0600,
        // and hold neither the database key nor the memory text.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let key_name = std::ffi::OsString::from("memory.sqlite.key");
            assert!(names.iter().any(|name| name == &key_name));
            let key_path = path.with_file_name(&key_name);
            let meta = fs::metadata(&key_path).unwrap();
            assert_eq!(meta.permissions().mode() & 0o777, 0o600);
            assert_eq!(meta.len(), 32);
            let key_bytes = fs::read(&key_path).unwrap();
            assert!(!key_bytes.windows(32).any(|window| window == dek));
            assert!(!key_bytes
                .windows(b"Likes short answers.".len())
                .any(|window| window == b"Likes short answers."));
        }
        #[cfg(not(unix))]
        {
            assert!(names
                .iter()
                .all(|name| !name.to_string_lossy().to_ascii_lowercase().contains("key")));
        }
        let again = Store::open(&path).unwrap();
        assert_eq!(again.list().unwrap()[0].body, "Likes short answers.");
        assert_eq!(again.dek.0, dek);
        cleanup(&path);
    }

    #[test]
    fn legacy_sqlite_is_sealed_without_dropping_rows() {
        let path = scratch("memory.sqlite");
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(include_str!("sql/create_table"))
            .unwrap();
        conn.execute_batch(include_str!("sql/create_grants"))
            .unwrap();
        conn.execute_batch(include_str!("sql/create_read_log"))
            .unwrap();
        conn.execute(
            include_str!("sql/insert_item"),
            rusqlite::params!["me", "Likes short answers.", 5_i64],
        )
        .unwrap();
        conn.execute(
            include_str!("sql/insert_grant"),
            rusqlite::params!["Desk", "me", 1_i64, None::<i64>, "fixturehash"],
        )
        .unwrap();
        let grant_id = conn.last_insert_rowid();
        conn.execute(
            include_str!("sql/insert_read"),
            rusqlite::params![grant_id, "me", 9_i64],
        )
        .unwrap();
        drop(conn);

        let store = Store::open(&path).unwrap();
        assert_eq!(store.list().unwrap()[0].body, "Likes short answers.");
        let grant = store.get_grant_by_hash("fixturehash").unwrap().unwrap();
        assert_eq!(grant.name, "Desk");
        assert_eq!(store.list_reads().unwrap().len(), 1);
        drop(store);

        let bytes = fs::read(&path).unwrap();
        assert_eq!(&bytes[..8], &super::disk::MAGIC);
        assert!(!bytes.starts_with(b"SQLite format 3\0"));
        assert!(!bytes
            .windows(b"Likes short answers.".len())
            .any(|window| window == b"Likes short answers."));
        assert!(!bytes
            .windows(b"fixturehash".len())
            .any(|window| window == b"fixturehash"));
        assert!(!super::disk::sibling(&path, "before-encrypt").exists());
        let again = Store::open(&path).unwrap();
        assert_eq!(again.list().unwrap().len(), 1);
        cleanup(&path);
    }

    #[test]
    fn failed_migration_leaves_the_old_file() {
        let path = scratch("memory.sqlite");
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(include_str!("sql/create_table"))
            .unwrap();
        conn.execute(
            include_str!("sql/insert_item"),
            rusqlite::params!["me", "Likes short answers.", 1_i64],
        )
        .unwrap();
        drop(conn);
        let before = fs::read(&path).unwrap();
        fs::create_dir(super::disk::sibling(&path, "encrypting")).unwrap();
        let err = must_fail(&path);
        assert_eq!(err.kind, ErrorKind::Migrate);
        assert_eq!(fs::read(&path).unwrap(), before);
        assert!(super::disk::sibling(&path, "encrypting").is_dir());
        cleanup(&path);
    }

    #[test]
    fn sidecar_refuses_migration() {
        let path = scratch("memory.sqlite");
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(include_str!("sql/create_table"))
            .unwrap();
        conn.execute(
            include_str!("sql/insert_item"),
            rusqlite::params!["work", "Makes paper boats.", 2_i64],
        )
        .unwrap();
        drop(conn);
        let mut wal_name = path.file_name().unwrap().to_os_string();
        wal_name.push("-wal");
        let wal = path.with_file_name(wal_name);
        fs::write(&wal, b"wal-bytes").unwrap();
        let before = fs::read(&path).unwrap();
        let err = must_fail(&path);
        assert_eq!(err.kind, ErrorKind::Migrate);
        assert_eq!(err.detail(), "migrate_sidecar");
        assert_eq!(fs::read(&path).unwrap(), before);
        assert_eq!(fs::read(&wal).unwrap(), b"wal-bytes");
        cleanup(&path);
    }

    #[test]
    fn flipped_ciphertext_is_refused_and_kept() {
        let path = scratch("memory.sqlite");
        let mut store = Store::open(&path).unwrap();
        store.add(Tag::Work, "Makes paper boats.", 2).unwrap();
        drop(store);
        let mut bytes = fs::read(&path).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0xff;
        fs::write(&path, &bytes).unwrap();
        let err = must_fail(&path);
        assert_eq!(err.kind, ErrorKind::Seal);
        assert_eq!(fs::read(&path).unwrap(), bytes);
        cleanup(&path);
    }

    #[test]
    fn wrong_wrap_is_refused_and_kept() {
        let path = scratch("memory.sqlite");
        Store::open(&path).unwrap();
        let mut bytes = fs::read(&path).unwrap();
        // Wrap 2 is the old session format and has its own message, so flip
        // to a wrap this build does not use: 1 on Linux, 3 on Windows.
        bytes[9] = if umi_seal::wrap_kind() == 1 { 3 } else { 1 };
        fs::write(&path, &bytes).unwrap();
        let err = must_fail(&path);
        assert_eq!(err.kind, ErrorKind::Seal);
        assert_eq!(err.detail(), "wrap_mismatch");
        assert_eq!(fs::read(&path).unwrap(), bytes);
        cleanup(&path);
    }

    #[test]
    fn unknown_bytes_are_left_alone() {
        let path = scratch("memory.sqlite");
        fs::write(&path, b"not a database").unwrap();
        let err = must_fail(&path);
        assert_eq!(err.kind, ErrorKind::Open);
        assert_eq!(err.detail(), "bad_file");
        assert_eq!(fs::read(&path).unwrap(), b"not a database");
        cleanup(&path);
    }

    #[test]
    fn second_open_of_same_path_is_refused_while_first_lives() {
        let path = scratch("memory.sqlite");
        let first = Store::open(&path).unwrap();
        let err = must_fail(&path);
        assert_eq!(err.kind, ErrorKind::Open);
        assert_eq!(err.detail(), "in_use");
        drop(first);
        let again = Store::open(&path).unwrap();
        assert!(again.list().unwrap().is_empty());
        cleanup(&path);
    }
}
