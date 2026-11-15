//! Local grant checks.
//!
//! The database file is under the system temp directory.
//! These tests do not open a web view.

#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use umi::Session;

const SECRET: &str = "ZZSECRETZZ";

#[test]
fn expired_grant_is_refused_on_the_next_read() {
    let temp = TempDb::new();
    let mut session = open(&temp);
    session.add("me", SECRET).unwrap();
    let (grant, _token) = session.create_grant("Desk", "me", "hour", 1_000).unwrap();
    let pack = session.read_grant_at(grant.id, "me", 3_600_999).unwrap();
    assert!(pack.contains(SECRET));
    let err = session
        .read_grant_at(grant.id, "me", 3_601_000)
        .unwrap_err();
    assert_eq!(err.detail(), "expired");
    let page = session.snapshot_json().unwrap();
    let reads = reads_section(&page);
    assert_eq!(reads.matches("\"pack\":\"me\"").count(), 1);
    assert!(!reads.contains(SECRET));
}

#[test]
fn revoked_grant_is_refused_on_the_next_read() {
    let temp = TempDb::new();
    let mut session = open(&temp);
    session.add("me", SECRET).unwrap();
    let (first, _token) = session.create_grant("Desk", "me", "never", 50).unwrap();
    let (second, _other) = session.create_grant("Lamp", "work", "never", 60).unwrap();
    session.read_grant_at(first.id, "me", 70).unwrap();
    session.revoke_grant(first.id, 80).unwrap();
    let err = session.read_grant_at(first.id, "me", 90).unwrap_err();
    assert_eq!(err.detail(), "revoked");
    let page = session.snapshot_json().unwrap();
    let reads = reads_section(&page);
    assert_eq!(reads.matches("\"pack\":\"me\"").count(), 1);
    assert!(!reads.contains(SECRET));

    session.revoke_all_grants(100).unwrap();
    let err = session.read_grant_at(second.id, "work", 110).unwrap_err();
    assert_eq!(err.detail(), "revoked");
    let page = session.snapshot_json().unwrap();
    assert_eq!(reads_section(&page).matches("\"pack\":").count(), 1);
}

#[test]
fn work_grant_cannot_read_me() {
    let temp = TempDb::new();
    let mut session = open(&temp);
    session.add("me", SECRET).unwrap();
    session.add("work", "Makes paper boats.").unwrap();
    let (grant, _token) = session.create_grant("Desk", "work", "never", 10).unwrap();
    let err = session.read_grant_at(grant.id, "me", 20).unwrap_err();
    assert_eq!(err.detail(), "scope");
    let err = session.read_grant_at(grant.id, "both", 20).unwrap_err();
    assert_eq!(err.detail(), "scope");
    let page = session.snapshot_json().unwrap();
    assert!(reads_section(&page).contains("[]"));
    let pack = session.read_grant_at(grant.id, "work", 30).unwrap();
    assert!(pack.contains("Makes paper boats."));
    assert!(!pack.contains(SECRET));
    let page = session.snapshot_json().unwrap();
    let reads = reads_section(&page);
    assert!(reads.contains("\"pack\":\"work\""));
    assert!(!reads.contains(SECRET));
    assert!(!reads.contains("Makes paper boats."));
    assert!(page.contains("\"read_only\":true"));
}

#[test]
fn grant_read_log_omits_memory_text() {
    let temp = TempDb::new();
    let mut session = open(&temp);
    session.add("me", SECRET).unwrap();
    let (grant, token) = session.create_grant("Desk", "both", "day", 5).unwrap();
    assert!(grant.read_only);
    assert_eq!(grant.last_used_unix_ms, None);
    assert!(!session.snapshot_json().unwrap().contains(&token));
    session.read_grant_at(grant.id, "both", 15).unwrap();
    let page = session.snapshot_json().unwrap();
    let reads = reads_section(&page);
    assert!(reads.contains("\"grant_name\":\"Desk\""));
    assert!(reads.contains("\"pack\":\"both\""));
    assert!(reads.contains("\"read_unix_ms\":15"));
    assert!(!reads.contains(SECRET));
    assert!(page.contains("\"last_used_unix_ms\":15"));
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let sql = fs::read_to_string(root.join("src/store/sql/create_read_log")).unwrap();
    assert!(!sql.contains("body"));
    let js = fs::read_to_string(root.join("window/ui/app.js")).unwrap();
    assert!(js.contains("grant_paste_manual"));
    assert!(js.contains("revoke_all_grants"));
    let start = js.find("async function revokeAllGrants").unwrap();
    let fun = &js[start..];
    let end = fun[1..]
        .find("async function")
        .map(|index| index + 1)
        .unwrap_or(fun.len());
    let fun = &fun[..end];
    assert!(fun.find("confirm").unwrap() < fun.find("\"revoke_all_grants\"").unwrap());
}

fn reads_section(page: &str) -> &str {
    page.split("\"reads\":").nth(1).unwrap()
}

fn open(temp: &TempDb) -> Session {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let en = fs::read_to_string(root.join("i18n/en.json")).unwrap();
    let ja = fs::read_to_string(root.join("i18n/ja.json")).unwrap();
    Session::open(&temp.db(), &en, &ja, env!("CARGO_PKG_VERSION")).unwrap()
}

struct TempDb {
    dir: PathBuf,
}

impl TempDb {
    fn new() -> Self {
        let temp = std::env::temp_dir().canonicalize().expect("temp directory");
        assert!(std::env::var_os("HOME")
            .map(|home| !temp.starts_with(PathBuf::from(home)))
            .unwrap_or(true));
        let ticket = TICKET.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir = temp.join(format!(
            "umi-grant-{}-{}-{}",
            std::process::id(),
            nanos,
            ticket
        ));
        fs::create_dir_all(&dir).unwrap();
        Self {
            dir: dir.canonicalize().unwrap(),
        }
    }

    fn db(&self) -> PathBuf {
        self.dir.join("memory.sqlite")
    }
}

impl Drop for TempDb {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

static TICKET: AtomicU64 = AtomicU64::new(1);
