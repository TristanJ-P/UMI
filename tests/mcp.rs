//! Headless read checks.
//!
//! The database file is under the system temp directory.
//! These tests talk to the loopback reader. They do not open a web view.

#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use umi::network::Loopback;
use umi::Session;

const SECRET: &str = "ZZSECRETZZ";

#[test]
fn loopback_bind_is_ipv4_loopback() {
    let bound = Loopback::bind().unwrap();
    assert!(bound.is_loopback_v4().unwrap());
    let shown = format!("127.0.0.1:{}", bound.port().unwrap());
    assert!(shown.starts_with("127.0.0.1:"));
    assert!(!shown.contains("0.0.0.0"));
    let allow = fs::read_to_string(root().join("src/network/allowlist.txt")).unwrap();
    assert!(!allow.lines().any(|line| {
        let line = line.trim();
        !line.is_empty() && !line.starts_with('#')
    }));
    let shell = fs::read_to_string(root().join("window/src/main.rs")).unwrap();
    let mcp = shell.find("\"mcp\"").unwrap();
    let window = shell.find("tauri::Builder").unwrap();
    assert!(mcp < window);
}

#[test]
fn bad_origin_is_refused() {
    let temp = TempDb::new();
    let mut session = open(&temp);
    session.add("me", SECRET).unwrap();
    let (_grant, token) = session.create_grant("Desk", "me", "never", 10).unwrap();
    let origin = catalog_origin();
    let mut called = false;
    let response = exchange(&request("nope", &token, "me"), &origin, |token, pack| {
        called = true;
        session.read_with_token_at(token, pack, 10)
    });
    assert!(!called);
    assert!(response.contains("403"));
    assert!(response.contains("\"error\":\"origin\""));
    assert!(!response.contains(SECRET));
    assert!(session.list_reads().unwrap().is_empty());
}

#[test]
fn missing_token_is_refused() {
    let temp = TempDb::new();
    let mut session = open(&temp);
    session.add("me", SECRET).unwrap();
    let (_grant, token) = session.create_grant("Desk", "me", "never", 10).unwrap();
    let origin = catalog_origin();
    let mut called = false;
    let response = exchange(&request(&origin, "", "me"), &origin, |token, pack| {
        called = true;
        session.read_with_token_at(token, pack, 10)
    });
    assert!(!called);
    assert!(response.contains("\"error\":\"token\""));
    assert!(!response.contains(SECRET));
    let wrong = exchange(
        &request(&origin, "not-the-token", "me"),
        &origin,
        |got, pack| session.read_with_token_at(got, pack, 10),
    );
    assert!(wrong.contains("\"error\":\"token\""));
    assert!(!wrong.contains(&token));
    assert!(session.list_reads().unwrap().is_empty());
    let stdio = umi::network::answer_block(&request(&origin, "", "me"), &origin, |got, pack| {
        session.read_with_token_at(got, pack, 10)
    });
    assert!(stdio.contains("\"error\":\"token\""));
}

#[test]
fn grant_token_is_stored_only_as_a_hash() {
    let temp = TempDb::new();
    let mut session = open(&temp);
    session.add("me", SECRET).unwrap();
    let (grant, token) = session.create_grant("Desk", "me", "never", 10).unwrap();
    assert!(!token.is_empty());
    let page = session.snapshot_json().unwrap();
    assert!(!page.contains(&token));
    let bytes = fs::read(temp.db()).unwrap();
    assert!(!bytes
        .windows(token.len())
        .any(|window| window == token.as_bytes()));
    let sql = fs::read_to_string(root().join("src/store/sql/insert_grant")).unwrap();
    assert!(sql.contains("token_hash"));
    let pack = session.read_with_token_at(&token, "me", 10).unwrap();
    assert!(pack.contains(SECRET));
    let again = session
        .read_with_token_at("not-the-token", "me", 11)
        .unwrap_err();
    assert_eq!(again.detail(), "token");
    assert_eq!(session.list_reads().unwrap().len(), 1);
    assert!(grant.read_only);
}

#[test]
fn revoked_token_is_refused_on_the_next_stdio_read() {
    let temp = TempDb::new();
    let mut session = open(&temp);
    session.add("me", SECRET).unwrap();
    session.add("work", "Makes paper boats.").unwrap();
    let (grant, token) = session.create_grant("Desk", "me", "never", 10).unwrap();
    let (_other, other) = session.create_grant("Lamp", "work", "never", 11).unwrap();
    let origin = catalog_origin();
    let first = exchange(&request(&origin, &token, "me"), &origin, |got, pack| {
        session.read_with_token_at(got, pack, 20)
    });
    assert!(first.contains("200"));
    assert!(first.contains("\"ok\":true"));
    assert!(first.contains(SECRET));
    session.revoke_grant(grant.id, 21).unwrap();
    let next = umi::network::answer_block(&request(&origin, &token, "me"), &origin, |got, pack| {
        session.read_with_token_at(got, pack, 22)
    });
    assert!(next.contains("\"error\":\"revoked\""));
    assert!(!next.contains(SECRET));
    session.revoke_all_grants(23).unwrap();
    let after_all = exchange(&request(&origin, &other, "work"), &origin, |got, pack| {
        session.read_with_token_at(got, pack, 24)
    });
    assert!(after_all.contains("\"error\":\"revoked\""));
    assert!(!after_all.contains("Makes paper boats."));
    let reads = session.list_reads().unwrap();
    assert_eq!(reads.len(), 1);
    assert_eq!(reads[0].pack, "me");
    let en = fs::read_to_string(root().join("i18n/en.json")).unwrap();
    let ja = fs::read_to_string(root().join("i18n/ja.json")).unwrap();
    assert!(!en.contains("until a grant is on"));
    assert!(!ja.contains("オンになるまで"));
    assert!(en.contains("A grant does not paste a pack for you."));
    assert!(ja.contains("グラントはパックを代わりに貼り付けません。"));
}

fn exchange<F>(request: &str, origin: &str, gate: F) -> String
where
    F: FnOnce(&str, &str) -> Result<String, umi::Error>,
{
    if std::env::var("UMI_NET_ISOLATION").ok().as_deref() == Some("1") {
        return umi::network::answer_http(request, origin, gate);
    }
    Loopback::bind()
        .unwrap()
        .roundtrip(request, origin, gate)
        .unwrap()
}

fn request(origin: &str, token: &str, pack: &str) -> String {
    format!("GET /read HTTP/1.1\r\norigin: {origin}\r\ntoken: {token}\r\npack: {pack}\r\n\r\n")
}

fn catalog_origin() -> String {
    let en = fs::read_to_string(root().join("i18n/en.json")).unwrap();
    umi::catalog_text(&en, "mcp_origin").unwrap()
}

fn open(temp: &TempDb) -> Session {
    let en = fs::read_to_string(root().join("i18n/en.json")).unwrap();
    let ja = fs::read_to_string(root().join("i18n/ja.json")).unwrap();
    Session::open(&temp.db(), &en, &ja, env!("CARGO_PKG_VERSION")).unwrap()
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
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
            "umi-mcp-{}-{}-{}",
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
