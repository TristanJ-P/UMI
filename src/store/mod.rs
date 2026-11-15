//! The memory store.
//!
//! One SQLite file. SQLite is a small database kept in one file on the computer.
//! The file is ordinary SQLite. It is not encrypted.
//! Delete removes a row. It does not scrub leftover bytes on the disk.
//!
//! The caller passes the file path. This library does not choose a home folder.
//! The window passes the path when it opens.
//!
//! These methods change memory only when the caller asks.
//! An AI must not call them. The user writes the text, and the window calls
//! these methods for that person. There is no other write path.

use std::fs;
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};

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

/// The open database.
///
/// Use it from one thread. The window will own it.
pub struct Store {
    conn: Connection,
}

impl Store {
    /// Open the database file, or create it if it is missing.
    ///
    /// The parent folder is created when it is missing.
    /// The path is whatever the caller passes.
    pub fn open(path: &Path) -> Result<Self, Error> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|err| Error::new(ErrorKind::Io, err.to_string()))?;
            }
        }
        let conn =
            Connection::open(path).map_err(|err| Error::new(ErrorKind::Open, err.to_string()))?;
        conn.execute(include_str!("sql/create_table"), [])
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        conn.execute(include_str!("sql/create_grants"), [])
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        conn.execute(include_str!("sql/create_read_log"), [])
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        let hash_column: i64 = conn
            .query_row(include_str!("sql/token_hash_column"), [], |row| row.get(0))
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        if hash_column == 0 {
            conn.execute(include_str!("sql/add_token_hash"), [])
                .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        }
        Ok(Self { conn })
    }

    /// Every item, oldest update first.
    ///
    /// When two updates share a time, the smaller id comes first.
    pub fn list(&self) -> Result<Vec<Item>, Error> {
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
        self.conn
            .query_row(include_str!("sql/get_item"), params![id], map_item)
            .optional()
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))
    }

    /// Add an item and return it.
    ///
    /// `updated_unix_ms` is milliseconds since 1970-01-01 00:00 UTC.
    pub fn add(&self, tag: Tag, body: &str, updated_unix_ms: i64) -> Result<Item, Error> {
        self.conn
            .execute(
                include_str!("sql/insert_item"),
                params![tag.as_stored(), body, updated_unix_ms],
            )
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        let id = self.conn.last_insert_rowid();
        self.get(id)?
            .ok_or_else(|| Error::new(ErrorKind::Query, "missing_after_add"))
    }

    /// Change the tag, the text, and the update time of one item.
    pub fn edit(&self, id: i64, tag: Tag, body: &str, updated_unix_ms: i64) -> Result<Item, Error> {
        let changed = self
            .conn
            .execute(
                include_str!("sql/update_item"),
                params![tag.as_stored(), body, updated_unix_ms, id],
            )
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        if changed == 0 {
            return Err(Error::bare(ErrorKind::MissingItem));
        }
        self.get(id)?
            .ok_or_else(|| Error::bare(ErrorKind::MissingItem))
    }

    /// Remove one item.
    ///
    /// The row is gone on the next read. Old bytes may still sit on disk
    /// until the computer reuses that space.
    pub fn delete(&self, id: i64) -> Result<(), Error> {
        let changed = self
            .conn
            .execute(include_str!("sql/delete_item"), params![id])
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        if changed == 0 {
            return Err(Error::bare(ErrorKind::MissingItem));
        }
        Ok(())
    }

    /// Remove every item.
    ///
    /// The rows are gone on the next read. Old bytes may still sit on disk
    /// until the computer reuses that space.
    pub fn delete_all(&self) -> Result<(), Error> {
        self.conn
            .execute(include_str!("sql/delete_all"), [])
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        Ok(())
    }

    /// Turn on one read-only grant. The caller picks the scope and the expiry time.
    pub fn create_grant(
        &self,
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
        self.conn
            .execute(
                include_str!("sql/insert_grant"),
                params![name, scope, created_unix_ms, expires_unix_ms, token_hash],
            )
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        let id = self.conn.last_insert_rowid();
        self.get_grant(id)?
            .ok_or_else(|| Error::new(ErrorKind::Query, "missing_grant"))
    }

    pub fn get_grant_by_hash(&self, token_hash: &str) -> Result<Option<Grant>, Error> {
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
        self.conn
            .query_row(include_str!("sql/get_grant"), params![id], map_grant)
            .optional()
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))
    }

    /// Mark one grant revoked. A later read must refuse it.
    pub fn revoke_grant(&self, id: i64, revoked_unix_ms: i64) -> Result<(), Error> {
        let changed = self
            .conn
            .execute(
                include_str!("sql/revoke_grant"),
                params![revoked_unix_ms, id],
            )
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        if changed == 0 {
            let exists = self.get_grant(id)?;
            if exists.is_none() {
                return Err(Error::new(ErrorKind::Query, "missing_grant"));
            }
        }
        Ok(())
    }

    /// Mark every grant that is still on as revoked.
    pub fn revoke_all_grants(&self, revoked_unix_ms: i64) -> Result<(), Error> {
        self.conn
            .execute(
                include_str!("sql/revoke_all_grants"),
                params![revoked_unix_ms],
            )
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        Ok(())
    }

    /// Record that a grant read a pack. The row has no memory text.
    pub fn record_read(&self, grant_id: i64, pack: &str, read_unix_ms: i64) -> Result<(), Error> {
        self.conn
            .execute(
                include_str!("sql/insert_read"),
                params![grant_id, pack, read_unix_ms],
            )
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        self.conn
            .execute(
                include_str!("sql/touch_grant"),
                params![read_unix_ms, grant_id],
            )
            .map_err(|err| Error::new(ErrorKind::Query, err.to_string()))?;
        Ok(())
    }

    pub fn list_reads(&self) -> Result<Vec<ReadLogEntry>, Error> {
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

fn map_read(row: &rusqlite::Row<'_>) -> rusqlite::Result<ReadLogEntry> {
    Ok(ReadLogEntry {
        id: row.get(0)?,
        grant_id: row.get(1)?,
        grant_name: row.get(2)?,
        pack: row.get(3)?,
        read_unix_ms: row.get(4)?,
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
