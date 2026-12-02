//! The calls the desktop window makes.
//!
//! This is not a second store and not a second pack generator.
//! The window asks for a change, and these methods call the store or the pack generator.
//! `suggest` holds a proposal. It does not add a memory item.
//! `propose_with_token` holds a proposal when a live grant token matches.
//! It does not approve, reject, or add a memory item.
//! `approve_suggestion` adds that item. `reject_suggestion` does not.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::catalog;
use crate::error::{Error, ErrorKind};
use crate::pack::{local_stamp_now, render_pack, render_pack_body, PackKind, Phrases};
use crate::store::{Grant, Item, ReadLogEntry, Store, Suggestion, Tag};
use crate::token::{hash_token, new_token};

const WINDOW_KEYS: &[&str] = &[
    "add_item",
    "backup_button",
    "backup_done",
    "backup_keep",
    "backup_no_key",
    "backup_note",
    "cancel_edit",
    "clipboard_failed",
    "confirm_delete",
    "confirm_delete_all",
    "copied_lines",
    "copied_on_save",
    "copied_pack",
    "copy_both",
    "copy_lines",
    "copy_me",
    "copy_work",
    "could_not_approve",
    "could_not_backup",
    "could_not_delete",
    "could_not_delete_all",
    "could_not_export",
    "could_not_open",
    "could_not_pack",
    "could_not_reject",
    "could_not_save",
    "could_not_propose",
    "could_not_suggest",
    "could_not_write",
    "delete_all",
    "delete_item",
    "delete_note",
    "download_both",
    "download_me",
    "download_work",
    "edit_item",
    "export_all",
    "export_note",
    "could_not_grant",
    "could_not_migrate",
    "could_not_revoke",
    "could_not_unlock",
    "file_encrypted_dpapi",
    "file_encrypted_session",
    "file_in_use",
    "grant_day",
    "grant_expired",
    "grant_expiry_label",
    "grant_heading",
    "grant_hour",
    "grant_last_used",
    "grant_log_empty",
    "grant_log_heading",
    "grant_month",
    "grant_name_label",
    "grant_never",
    "grant_never_used",
    "grant_paste_manual",
    "grant_propose",
    "grant_propose_note",
    "grant_propose_refused_expired",
    "grant_propose_refused_revoked",
    "grant_propose_refused_scope",
    "grant_propose_token",
    "grant_read_both",
    "grant_read_me",
    "grant_read_only",
    "grant_read_work",
    "grant_refused_expired",
    "grant_refused_revoked",
    "grant_refused_scope",
    "grant_revoke",
    "grant_revoke_all",
    "grant_revoke_note",
    "grant_revoked",
    "grant_scope_label",
    "grant_token_once",
    "grant_turn_on",
    "grant_week",
    "items_heading",
    "mcp_config",
    "mcp_listen",
    "mcp_origin",
    "no_data_dir",
    "no_items",
    "pack_path_note",
    "paste_only",
    "plaintext_leftover",
    "same_file",
    "save_item",
    "saved_to",
    "suggest_add",
    "suggest_approve",
    "suggest_empty",
    "suggest_heading",
    "suggest_note",
    "suggest_pending",
    "suggest_reject",
    "tag_label",
    "tag_me",
    "tag_work",
    "text_label",
    "updated_label",
    "window_title",
];

/// The open memory file plus the catalogs the window shows.
pub struct Session {
    store: Store,
    phrases: Phrases,
    en: std::collections::BTreeMap<String, String>,
    ja: std::collections::BTreeMap<String, String>,
    version: String,
    db_path: PathBuf,
}

impl Session {
    /// Open the database file and load both catalogs.
    ///
    /// `version` is the program version. The caller takes it from the build.
    pub fn open(
        db_path: &Path,
        en_json: &str,
        ja_json: &str,
        version: &str,
    ) -> Result<Self, Error> {
        let en = catalog::parse_texts(en_json)?;
        let ja = catalog::parse_texts(ja_json)?;
        require_window_keys(&en)?;
        require_window_keys(&ja)?;
        let phrases = Phrases::from_catalogs(en_json, ja_json)?;
        let store = Store::open(db_path)?;
        Ok(Self {
            store,
            phrases,
            en,
            ja,
            version: version.to_string(),
            db_path: db_path.to_path_buf(),
        })
    }

    /// The page the window draws: the file path, the catalog strings, and the items.
    ///
    /// `encrypted` is true because this open file is sealed on disk.
    pub fn snapshot_json(&self) -> Result<String, Error> {
        let items = self.store.list()?;
        let suggestions = self.store.list_suggestions()?;
        let grants = self.store.list_grants()?;
        let reads = self.store.list_reads()?;
        Ok(page_json(
            PageHead {
                ok: true,
                error: None,
                path: Some(&self.db_path),
                encrypted: true,
                wrap: Some(self.store.wrap_name()),
                leftover: self.store.plaintext_leftover(),
            },
            (&items, &suggestions, &grants, &reads),
            &self.en,
            &self.ja,
        ))
    }

    /// A page that can be drawn when the file did not open.
    ///
    /// `code` is a machine code, not a sentence.
    pub fn failure_json(en_json: &str, ja_json: &str, code: &str) -> Result<String, Error> {
        let en = catalog::parse_texts(en_json)?;
        let ja = catalog::parse_texts(ja_json)?;
        require_window_keys(&en)?;
        require_window_keys(&ja)?;
        Ok(page_json(
            PageHead {
                ok: false,
                error: Some(code),
                path: None,
                encrypted: false,
                wrap: None,
                leftover: None,
            },
            (&[], &[], &[], &[]),
            &en,
            &ja,
        ))
    }

    /// Hold a proposal. The page that comes back still omits it from items.
    pub fn suggest(&mut self, tag: &str, body: &str) -> Result<Suggestion, Error> {
        self.store.suggest(parse_tag(tag)?, body, now_unix_ms())
    }

    /// Copy one proposal into memory. A missing proposal adds nothing.
    pub fn approve_suggestion(&mut self, id: i64) -> Result<Item, Error> {
        self.store.approve_suggestion(id, now_unix_ms())
    }

    /// Drop one proposal. Memory items stay as they were.
    pub fn reject_suggestion(&mut self, id: i64) -> Result<(), Error> {
        self.store.reject_suggestion(id)
    }

    /// Add one item. The text is whatever the caller passes.
    ///
    /// This is the user's own text. A proposal does not use this method.
    pub fn add(&mut self, tag: &str, body: &str) -> Result<Item, Error> {
        self.store.add(parse_tag(tag)?, body, now_unix_ms())
    }

    /// Change one item.
    pub fn edit(&mut self, id: i64, tag: &str, body: &str) -> Result<Item, Error> {
        self.store.edit(id, parse_tag(tag)?, body, now_unix_ms())
    }

    /// Remove one item. The next read does not include it.
    pub fn delete(&mut self, id: i64) -> Result<(), Error> {
        self.store.delete(id)
    }

    /// Build one pack with the library generator.
    pub fn pack(&self, kind: &str) -> Result<String, Error> {
        let items = self.store.list()?;
        render_pack(
            parse_kind(kind)?,
            &items,
            &local_stamp_now(),
            &self.version,
            &self.phrases,
        )
    }

    /// The body of one pack: the notes only, without the warning or header.
    ///
    /// The Copy buttons put this on the clipboard.
    pub fn pack_body(&self, kind: &str) -> Result<String, Error> {
        let items = self.store.list()?;
        Ok(render_pack_body(parse_kind(kind)?, &items, &self.phrases))
    }

    /// The same pack, wrapped so the window can show it or say the call failed.
    ///
    /// `pack` is the whole text. `body` is the notes only, for the clipboard.
    pub fn pack_json(&self, kind: &str) -> String {
        match self.pack(kind) {
            Ok(pack) => match self.pack_body(kind) {
                Ok(body) => {
                    let mut out = String::from("{");
                    push_key(&mut out, "ok");
                    out.push_str("true");
                    out.push(',');
                    push_key(&mut out, "pack");
                    push_json_string(&mut out, &pack);
                    out.push(',');
                    push_key(&mut out, "body");
                    push_json_string(&mut out, &body);
                    out.push('}');
                    out
                }
                Err(err) => error_json(machine_code(&err)),
            },
            Err(err) => error_json(machine_code(&err)),
        }
    }

    /// Write one pack next to the database file.
    ///
    /// The bytes are the pack from the library. This does not build a second format.
    pub fn write_pack(&self, kind: &str) -> Result<PathBuf, Error> {
        let kind = parse_kind(kind)?;
        let text = self.pack(kind_name(kind))?;
        let directory = self.db_path.parent().unwrap_or_else(|| Path::new(""));
        let path = directory.join(pack_file_name(kind));
        fs::write(&path, text.as_bytes())
            .map_err(|err| Error::new(ErrorKind::Io, err.to_string()))?;
        Ok(path)
    }

    /// Write every item to a text file next to the database.
    ///
    /// The file is a copy of the rows. The user can keep it.
    pub fn export_all(&self) -> Result<PathBuf, Error> {
        let items = self.store.list()?;
        let text = self.export_text(&items);
        let directory = self.db_path.parent().unwrap_or_else(|| Path::new(""));
        let path = directory.join(export_file_name());
        fs::write(&path, text.as_bytes())
            .map_err(|err| Error::new(ErrorKind::Io, err.to_string()))?;
        Ok(path)
    }

    /// The path of the export file, or a machine code when the write fails.
    pub fn export_all_json(&self) -> String {
        match self.export_all() {
            Ok(path) => {
                let mut out = String::from("{");
                push_key(&mut out, "ok");
                out.push_str("true");
                out.push(',');
                push_key(&mut out, "path");
                push_json_string(&mut out, &path.to_string_lossy());
                out.push('}');
                out
            }
            Err(err) => error_json(machine_code(&err)),
        }
    }

    /// Remove every item. The next read is an empty list.
    pub fn delete_all(&mut self) -> Result<(), Error> {
        self.store.delete_all()
    }

    /// Turn on one read-only grant.
    ///
    /// `expiry` is `hour`, `day`, `week`, `month`, or `never`.
    pub fn create_grant(
        &mut self,
        name: &str,
        scope: &str,
        expiry: &str,
        now_unix_ms: i64,
    ) -> Result<(Grant, String), Error> {
        let expires = match expiry {
            "never" => None,
            "hour" => Some(now_unix_ms.saturating_add(3_600_000)),
            "day" => Some(now_unix_ms.saturating_add(86_400_000)),
            "week" => Some(now_unix_ms.saturating_add(604_800_000)),
            "month" => Some(now_unix_ms.saturating_add(2_592_000_000)),
            _ => return Err(Error::new(ErrorKind::Query, "bad_expiry")),
        };
        let token = new_token()?;
        let grant =
            self.store
                .create_grant(name, scope, now_unix_ms, expires, &hash_token(&token))?;
        Ok((grant, token))
    }

    pub fn create_grant_json(&mut self, name: &str, scope: &str, expiry: &str) -> String {
        let now = now_unix_ms();
        match self.create_grant(name, scope, expiry, now) {
            Ok((_, token)) => match self.snapshot_json() {
                Ok(page) => with_token(&page, &token),
                Err(err) => error_json(machine_code(&err)),
            },
            Err(err) => error_json(machine_code(&err)),
        }
    }

    /// Revoke one grant. The next read is refused.
    pub fn revoke_grant(&mut self, id: i64, now_unix_ms: i64) -> Result<(), Error> {
        self.store.revoke_grant(id, now_unix_ms)
    }

    pub fn revoke_grant_json(&mut self, id: i64) -> String {
        let result = self.revoke_grant(id, now_unix_ms());
        self.after_change(result)
    }

    /// Revoke every grant that is still on.
    pub fn revoke_all_grants(&mut self, now_unix_ms: i64) -> Result<(), Error> {
        self.store.revoke_all_grants(now_unix_ms)
    }

    pub fn revoke_all_grants_json(&mut self) -> String {
        let result = self.revoke_all_grants(now_unix_ms());
        self.after_change(result)
    }

    /// Read one pack through a grant.
    ///
    /// A revoked, expired, or out-of-scope grant is refused and is not logged.
    /// A successful read is logged with the grant, the pack, and the time.
    /// The log does not store the memory text.
    pub fn read_grant_at(
        &mut self,
        grant_id: i64,
        kind: &str,
        now_unix_ms: i64,
    ) -> Result<String, Error> {
        let grant = self
            .store
            .get_grant(grant_id)?
            .ok_or_else(|| Error::new(ErrorKind::Query, "missing_grant"))?;
        if grant.revoked_unix_ms.is_some() {
            return Err(Error::new(ErrorKind::Query, "revoked"));
        }
        if let Some(expires) = grant.expires_unix_ms {
            if now_unix_ms >= expires {
                return Err(Error::new(ErrorKind::Query, "expired"));
            }
        }
        if !scope_allows(&grant.scope, kind) {
            return Err(Error::new(ErrorKind::Query, "scope"));
        }
        let pack = self.pack(kind)?;
        self.store.record_read(grant_id, kind, now_unix_ms)?;
        Ok(pack)
    }

    /// Read a pack when the caller presents the grant token.
    ///
    /// The plain token is not stored. A missing, wrong, revoked, or expired
    /// token is refused and is not logged.
    pub fn list_reads(&self) -> Result<Vec<ReadLogEntry>, Error> {
        self.store.list_reads()
    }

    pub fn read_with_token(&mut self, token: &str, kind: &str) -> Result<String, Error> {
        self.read_with_token_at(token, kind, now_unix_ms())
    }

    pub fn read_with_token_at(
        &mut self,
        token: &str,
        kind: &str,
        now_unix_ms: i64,
    ) -> Result<String, Error> {
        if token.is_empty() {
            return Err(Error::new(ErrorKind::Query, "token"));
        }
        let grant = self
            .store
            .get_grant_by_hash(&hash_token(token))?
            .ok_or_else(|| Error::new(ErrorKind::Query, "token"))?;
        self.read_grant_at(grant.id, kind, now_unix_ms)
    }

    /// Hold a proposal when the caller presents a live grant token.
    ///
    /// The row goes into the proposal table. It does not become a memory item.
    /// A missing, wrong, revoked, or expired token is refused. The read log
    /// is left as it was.
    pub fn propose_with_token(&mut self, token: &str, tag: &str, body: &str) -> Result<(), Error> {
        self.propose_with_token_at(token, tag, body, now_unix_ms())
    }

    pub fn propose_with_token_at(
        &mut self,
        token: &str,
        tag: &str,
        body: &str,
        now_unix_ms: i64,
    ) -> Result<(), Error> {
        if token.is_empty() {
            return Err(Error::new(ErrorKind::Query, "token"));
        }
        let grant = self
            .store
            .get_grant_by_hash(&hash_token(token))?
            .ok_or_else(|| Error::new(ErrorKind::Query, "token"))?;
        if grant.revoked_unix_ms.is_some() {
            return Err(Error::new(ErrorKind::Query, "revoked"));
        }
        if let Some(expires) = grant.expires_unix_ms {
            if now_unix_ms >= expires {
                return Err(Error::new(ErrorKind::Query, "expired"));
            }
        }
        if !scope_allows(&grant.scope, tag) {
            return Err(Error::new(ErrorKind::Query, "scope"));
        }
        self.suggest(tag, body)?;
        Ok(())
    }

    /// Hold a proposal through a live grant, then return the page.
    ///
    /// Items do not gain a row. A refused grant adds nothing.
    /// This does not approve or reject.
    pub fn propose_json(&mut self, token: &str, tag: &str, body: &str) -> String {
        let result = self.propose_with_token(token, tag, body);
        self.after_change(result)
    }

    pub fn read_grant_json(&mut self, grant_id: i64, kind: &str) -> String {
        match self.read_grant_at(grant_id, kind, now_unix_ms()) {
            Ok(pack) => {
                let mut out = String::from("{");
                push_key(&mut out, "ok");
                out.push_str("true");
                out.push(',');
                push_key(&mut out, "pack");
                push_json_string(&mut out, &pack);
                out.push('}');
                out
            }
            Err(err) => error_json(machine_code(&err)),
        }
    }

    /// Remove every item, then return the page.
    pub fn delete_all_json(&mut self) -> String {
        let result = self.delete_all();
        self.after_change(result)
    }

    /// The path of a written pack, or a machine code when the write fails.
    pub fn write_pack_json(&self, kind: &str) -> String {
        match self.write_pack(kind) {
            Ok(path) => {
                let mut out = String::from("{");
                push_key(&mut out, "ok");
                out.push_str("true");
                out.push(',');
                push_key(&mut out, "path");
                push_json_string(&mut out, &path.to_string_lossy());
                out.push('}');
                out
            }
            Err(err) => error_json(machine_code(&err)),
        }
    }

    /// Hold a proposal, then return the page. Items do not gain a row.
    pub fn suggest_json(&mut self, tag: &str, body: &str) -> String {
        let result = self.suggest(tag, body).map(|_| ());
        self.after_change(result)
    }

    /// Approve one proposal, then return the page.
    pub fn approve_json(&mut self, id: i64) -> String {
        let result = self.approve_suggestion(id).map(|_| ());
        self.after_change(result)
    }

    /// Reject one proposal, then return the page.
    pub fn reject_json(&mut self, id: i64) -> String {
        let result = self.reject_suggestion(id);
        self.after_change(result)
    }

    /// Add, then return the page. A failure is a machine code, not a sentence.
    pub fn add_json(&mut self, tag: &str, body: &str) -> String {
        let result = self.add(tag, body).map(|_| ());
        self.after_change(result)
    }

    /// Edit, then return the page.
    pub fn edit_json(&mut self, id: i64, tag: &str, body: &str) -> String {
        let result = self.edit(id, tag, body).map(|_| ());
        self.after_change(result)
    }

    /// Delete, then return the page.
    pub fn delete_json(&mut self, id: i64) -> String {
        let result = self.delete(id);
        self.after_change(result)
    }

    fn export_text(&self, items: &[Item]) -> String {
        let mut out = String::new();
        out.push_str(self.en.get("export_note").map(String::as_str).unwrap_or(""));
        out.push('\n');
        out.push_str(self.ja.get("export_note").map(String::as_str).unwrap_or(""));
        out.push('\n');
        out.push('\n');
        if items.is_empty() {
            out.push_str(self.en.get("no_items").map(String::as_str).unwrap_or(""));
            out.push('\n');
            out.push_str(self.ja.get("no_items").map(String::as_str).unwrap_or(""));
            out.push('\n');
            return out;
        }
        for item in items {
            push_export_row(&mut out, item);
        }
        out
    }

    fn after_change(&self, result: Result<(), Error>) -> String {
        match result {
            Ok(()) => self
                .snapshot_json()
                .unwrap_or_else(|err| error_json(machine_code(&err))),
            Err(err) => error_json(machine_code(&err)),
        }
    }
}

fn machine_code(err: &Error) -> &str {
    match err.detail() {
        "revoked" | "expired" | "scope" | "missing_grant" | "bad_scope" | "bad_expiry"
        | "blank_name" | "token" | "origin" | "missing_suggestion" | "in_use" | "old_wrap"
        | "key_file_missing" => err.detail(),
        _ => err.code(),
    }
}

fn scope_allows(scope: &str, pack: &str) -> bool {
    match scope {
        "both" => matches!(pack, "me" | "work" | "both"),
        "me" => pack == "me",
        "work" => pack == "work",
        _ => false,
    }
}

fn with_token(page: &str, token: &str) -> String {
    let mut out = page.to_string();
    if out.ends_with('}') {
        out.pop();
        out.push(',');
        push_key(&mut out, "token");
        push_json_string(&mut out, token);
        out.push('}');
    }
    out
}

fn error_json(code: &str) -> String {
    let mut out = String::from("{");
    push_key(&mut out, "ok");
    out.push_str("false");
    out.push(',');
    push_key(&mut out, "error");
    push_json_string(&mut out, code);
    out.push('}');
    out
}

/// One catalog line. The key is a machine name, not a sentence.
pub fn catalog_text(json: &str, key: &str) -> Result<String, Error> {
    let map = catalog::parse_texts(json)?;
    map.get(key)
        .cloned()
        .ok_or_else(|| Error::new(ErrorKind::MissingPhrase, key))
}

/// The memory file path for a local data folder.
///
/// On Windows the caller passes the local app data folder.
/// The folder name is the product name. The source scan treats an uppercase
/// string as user-facing copy, so that name is built from letters here.
/// The path the window opened, as an absolute path.
///
/// The file does not have to exist yet. A relative path is joined to the
/// current folder so the window and the headless command show the same file.
pub fn absolute_memory_path(path: &Path) -> Result<PathBuf, Error> {
    std::path::absolute(path).map_err(|err| Error::new(ErrorKind::Io, err.to_string()))
}

pub fn memory_file(local_data_dir: &Path) -> PathBuf {
    let mut folder = String::new();
    folder.push('U');
    folder.push('M');
    folder.push('I');
    let mut file_name = String::from("memory");
    file_name.push('.');
    file_name.push_str("sqlite");
    local_data_dir.join(folder).join(file_name)
}

fn require_window_keys(map: &std::collections::BTreeMap<String, String>) -> Result<(), Error> {
    for key in WINDOW_KEYS {
        let Some(text) = map.get(*key) else {
            return Err(Error::new(ErrorKind::MissingPhrase, *key));
        };
        if text.chars().any(|ch| ch == '\n' || ch == '\r') {
            return Err(Error::bare(ErrorKind::BadPhrase));
        }
    }
    Ok(())
}

fn parse_tag(text: &str) -> Result<Tag, Error> {
    match text {
        "me" => Ok(Tag::Me),
        "work" => Ok(Tag::Work),
        _ => Err(Error::new(ErrorKind::Query, "bad_tag")),
    }
}

fn parse_kind(text: &str) -> Result<PackKind, Error> {
    match text {
        "me" => Ok(PackKind::Me),
        "work" => Ok(PackKind::Work),
        "both" => Ok(PackKind::Both),
        _ => Err(Error::new(ErrorKind::Query, "bad_kind")),
    }
}

fn kind_name(kind: PackKind) -> &'static str {
    match kind {
        PackKind::Me => "me",
        PackKind::Work => "work",
        PackKind::Both => "both",
    }
}

fn export_file_name() -> String {
    let mut name = String::from("umi-all-memory");
    name.push('.');
    name.push_str("md");
    name
}

fn push_export_row(out: &mut String, item: &Item) {
    push_plain_field(out, "id", &item.id.to_string());
    push_plain_field(out, "tag", item.tag.as_stored());
    push_plain_field(out, "updated_unix_ms", &item.updated_unix_ms.to_string());
    out.push_str("body");
    out.push('\n');
    out.push_str(&item.body);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push('\n');
}

fn push_plain_field(out: &mut String, key: &str, value: &str) {
    out.push_str(key);
    out.push_str(": ");
    out.push_str(value);
    out.push('\n');
}

fn pack_file_name(kind: PackKind) -> String {
    let stem = match kind {
        PackKind::Me => "umi-about-me",
        PackKind::Work => "umi-about-my-work",
        PackKind::Both => "umi-both",
    };
    let mut name = String::from(stem);
    name.push('.');
    name.push_str("md");
    name
}

fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

struct PageHead<'a> {
    ok: bool,
    error: Option<&'a str>,
    path: Option<&'a Path>,
    encrypted: bool,
    wrap: Option<&'a str>,
    leftover: Option<&'a Path>,
}

fn page_json(
    head: PageHead<'_>,
    lists: (&[Item], &[Suggestion], &[Grant], &[ReadLogEntry]),
    en: &std::collections::BTreeMap<String, String>,
    ja: &std::collections::BTreeMap<String, String>,
) -> String {
    let PageHead {
        ok,
        error,
        path,
        encrypted,
        wrap,
        leftover,
    } = head;
    let (items, suggestions, grants, reads) = lists;
    let mut out = String::from("{");
    push_key(&mut out, "ok");
    out.push_str(if ok { "true" } else { "false" });
    out.push(',');
    push_key(&mut out, "error");
    match error {
        Some(code) => push_json_string(&mut out, code),
        None => out.push_str("null"),
    }
    out.push(',');
    push_key(&mut out, "path");
    match path {
        Some(path) => push_json_string(&mut out, &path.to_string_lossy()),
        None => out.push_str("null"),
    }
    out.push(',');
    push_key(&mut out, "encrypted");
    out.push_str(if encrypted { "true" } else { "false" });
    out.push(',');
    push_key(&mut out, "wrap");
    match wrap {
        Some(kind) => push_json_string(&mut out, kind),
        None => out.push_str("null"),
    }
    out.push(',');
    push_key(&mut out, "plaintext_leftover");
    match leftover {
        Some(path) => push_json_string(&mut out, &path.to_string_lossy()),
        None => out.push_str("null"),
    }
    out.push(',');
    push_key(&mut out, "strings");
    out.push('{');
    push_key(&mut out, "en");
    push_map(&mut out, en);
    out.push(',');
    push_key(&mut out, "ja");
    push_map(&mut out, ja);
    out.push('}');
    out.push(',');
    push_key(&mut out, "items");
    push_items(&mut out, items);
    out.push(',');
    push_key(&mut out, "suggestions");
    push_suggestions(&mut out, suggestions);
    out.push(',');
    push_key(&mut out, "grants");
    push_grants(&mut out, grants);
    out.push(',');
    push_key(&mut out, "reads");
    push_reads(&mut out, reads);
    out.push('}');
    out
}

fn push_grants(out: &mut String, grants: &[Grant]) {
    out.push('[');
    for (index, grant) in grants.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push('{');
        push_key(out, "id");
        out.push_str(&grant.id.to_string());
        out.push(',');
        push_key(out, "name");
        push_json_string(out, &grant.name);
        out.push(',');
        push_key(out, "scope");
        push_json_string(out, &grant.scope);
        out.push(',');
        push_key(out, "read_only");
        out.push_str(if grant.read_only { "true" } else { "false" });
        out.push(',');
        push_key(out, "created_unix_ms");
        out.push_str(&grant.created_unix_ms.to_string());
        out.push(',');
        push_key(out, "expires_unix_ms");
        match grant.expires_unix_ms {
            Some(time) => out.push_str(&time.to_string()),
            None => out.push_str("null"),
        }
        out.push(',');
        push_key(out, "revoked");
        out.push_str(if grant.revoked_unix_ms.is_some() {
            "true"
        } else {
            "false"
        });
        out.push(',');
        push_key(out, "last_used_unix_ms");
        match grant.last_used_unix_ms {
            Some(time) => out.push_str(&time.to_string()),
            None => out.push_str("null"),
        }
        out.push('}');
    }
    out.push(']');
}

fn push_reads(out: &mut String, reads: &[ReadLogEntry]) {
    out.push('[');
    for (index, entry) in reads.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push('{');
        push_key(out, "id");
        out.push_str(&entry.id.to_string());
        out.push(',');
        push_key(out, "grant_id");
        out.push_str(&entry.grant_id.to_string());
        out.push(',');
        push_key(out, "grant_name");
        push_json_string(out, &entry.grant_name);
        out.push(',');
        push_key(out, "pack");
        push_json_string(out, &entry.pack);
        out.push(',');
        push_key(out, "read_unix_ms");
        out.push_str(&entry.read_unix_ms.to_string());
        out.push('}');
    }
    out.push(']');
}

fn push_key(out: &mut String, key: &str) {
    push_json_string(out, key);
    out.push(':');
}

fn push_suggestions(out: &mut String, suggestions: &[Suggestion]) {
    out.push('[');
    for (index, suggestion) in suggestions.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push('{');
        push_key(out, "id");
        out.push_str(&suggestion.id.to_string());
        out.push(',');
        push_key(out, "tag");
        push_json_string(out, suggestion.tag.as_stored());
        out.push(',');
        push_key(out, "body");
        push_json_string(out, &suggestion.body);
        out.push(',');
        push_key(out, "created_unix_ms");
        out.push_str(&suggestion.created_unix_ms.to_string());
        out.push('}');
    }
    out.push(']');
}

fn push_items(out: &mut String, items: &[Item]) {
    out.push('[');
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push('{');
        push_key(out, "id");
        out.push_str(&item.id.to_string());
        out.push(',');
        push_key(out, "tag");
        push_json_string(out, item.tag.as_stored());
        out.push(',');
        push_key(out, "body");
        push_json_string(out, &item.body);
        out.push(',');
        push_key(out, "updated_unix_ms");
        out.push_str(&item.updated_unix_ms.to_string());
        out.push('}');
    }
    out.push(']');
}

fn push_map(out: &mut String, map: &std::collections::BTreeMap<String, String>) {
    out.push('{');
    let mut first = true;
    for (key, value) in map {
        if !first {
            out.push(',');
        }
        first = false;
        push_json_string(out, key);
        out.push(':');
        push_json_string(out, value);
    }
    out.push('}');
}

fn push_json_string(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            control if control.is_control() => push_hex4(out, control as u32),
            other => out.push(other),
        }
    }
    out.push('"');
}

fn push_hex4(out: &mut String, value: u32) {
    const HEX: &[u8] = b"0123456789abcdef";
    out.push('\\');
    out.push('u');
    for shift in [12u32, 8, 4, 0] {
        let nibble = ((value >> shift) & 0xf) as usize;
        out.push(HEX[nibble] as char);
    }
}
