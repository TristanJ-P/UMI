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
    let response = exchange(
        &request("nope", &token, "me", &origin),
        &origin,
        |token, pack| {
            called = true;
            session.read_with_token_at(token, pack, 10)
        },
    );
    assert!(!called);
    assert!(response.contains("403"));
    assert!(response.contains("\"message\":\"origin\""));
    assert!(response.contains("\"jsonrpc\""));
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
    let response = exchange(
        &request(&origin, "", "me", &origin),
        &origin,
        |token, pack| {
            called = true;
            session.read_with_token_at(token, pack, 10)
        },
    );
    assert!(!called);
    assert!(response.contains("\"text\":\"token\""));
    assert!(response.contains("\"isError\":true"));
    assert!(!response.contains(SECRET));
    let wrong = exchange(
        &request(&origin, "not-the-token", "me", &origin),
        &origin,
        |got, pack| session.read_with_token_at(got, pack, 10),
    );
    assert!(wrong.contains("\"text\":\"token\""));
    assert!(!wrong.contains(&token));
    assert!(session.list_reads().unwrap().is_empty());
    let info = read_info(&origin);
    let stdio = umi::network::answer_mcp(&tool_call(4, &origin, "", "me"), &info, |got, pack| {
        session.read_with_token_at(got, pack, 10)
    })
    .unwrap();
    assert!(stdio.contains("\"text\":\"token\""));
    assert!(stdio.contains("\"jsonrpc\""));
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
    let first = exchange(
        &request(&origin, &token, "me", &origin),
        &origin,
        |got, pack| session.read_with_token_at(got, pack, 20),
    );
    assert!(first.contains("200"));
    assert!(first.contains("\"isError\":false"));
    assert!(first.contains(SECRET));
    session.revoke_grant(grant.id, 21).unwrap();
    let info = read_info(&origin);
    let next =
        umi::network::answer_mcp(&tool_call(7, &origin, &token, "me"), &info, |got, pack| {
            session.read_with_token_at(got, pack, 22)
        })
        .unwrap();
    assert!(next.contains("\"text\":\"revoked\""));
    assert!(next.contains("\"isError\":true"));
    assert!(!next.contains(SECRET));
    session.revoke_all_grants(23).unwrap();
    let after_all = exchange(
        &request(&origin, &other, "work", &origin),
        &origin,
        |got, pack| session.read_with_token_at(got, pack, 24),
    );
    assert!(after_all.contains("\"text\":\"revoked\""));
    assert!(!after_all.contains("Makes paper boats."));
    let reads = session.list_reads().unwrap();
    assert_eq!(reads.len(), 1);
    assert_eq!(reads[0].pack, "me");
    let en = fs::read_to_string(root().join("i18n/en.json")).unwrap();
    let ja = fs::read_to_string(root().join("i18n/ja.json")).unwrap();
    assert!(!en.contains("until a grant is on"));
    assert!(!ja.contains("オンになるまで"));
    assert!(en.contains("A grant does not paste a pack for you."));
    assert!(ja.contains("許可がパックを貼り付けることはありません。"));
}

#[test]
fn mcp_list_does_not_read_memory() {
    let temp = TempDb::new();
    let mut session = open(&temp);
    session.add("me", SECRET).unwrap();
    let origin = catalog_origin();
    let info = umi::network::ReadInfo {
        origin: &origin,
        description: "Reads one pack.",
        version: "0.0.0",
    };
    let mut called = false;
    let init = umi::network::answer_mcp(
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2024-11-05\",\"capabilities\":{},\"clientInfo\":{\"name\":\"probe\",\"version\":\"0\"}}}",
        &info,
        |_, _| {
            called = true;
            Ok(String::new())
        },
    )
    .unwrap();
    assert!(!called);
    assert!(init.contains("2024-11-05"));
    assert!(!init.contains(SECRET));
    let listed = umi::network::answer_mcp(
        "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}",
        &info,
        |_, _| {
            called = true;
            Ok(String::new())
        },
    )
    .unwrap();
    assert!(!called);
    assert!(listed.starts_with('{') && listed.ends_with('}'));
    assert!(listed.contains("read_pack"));
    assert!(listed.contains("Reads one pack."));
    assert!(listed.contains("\"origin\""));
    assert!(listed.contains("\"token\""));
    assert!(listed.contains("\"pack\""));
    assert!(!listed.contains(SECRET));
    let note = umi::network::answer_mcp(
        "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}",
        &info,
        |_, _| {
            called = true;
            Ok(String::new())
        },
    );
    assert!(note.is_none());
    assert!(!called);
    assert!(session.list_reads().unwrap().is_empty());
    let shell = fs::read_to_string(root().join("window/src/main.rs")).unwrap();
    assert!(shell.contains("answer_mcp"));
    assert!(shell.contains("mcp_tool"));
}

fn exchange<F>(request: &str, origin: &str, gate: F) -> String
where
    F: FnOnce(&str, &str) -> Result<String, umi::Error>,
{
    let info = read_info(origin);
    if std::env::var("UMI_NET_ISOLATION").ok().as_deref() == Some("1") {
        return umi::network::answer_http(request, &info, gate);
    }
    Loopback::bind()
        .unwrap()
        .roundtrip(request, &info, gate)
        .unwrap()
}

fn read_info(origin: &str) -> umi::network::ReadInfo<'_> {
    umi::network::ReadInfo {
        origin,
        description: "Reads one pack.",
        version: "0.0.0",
    }
}

fn request(header_origin: &str, token: &str, pack: &str, arg_origin: &str) -> String {
    let body = tool_call(1, arg_origin, token, pack);
    format!("POST /mcp HTTP/1.1\r\norigin: {header_origin}\r\n\r\n{body}")
}

fn tool_call(id: i64, origin: &str, token: &str, pack: &str) -> String {
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"tools/call\",\"params\":{{\"name\":\"read_pack\",\"arguments\":{{\"origin\":{},\"token\":{},\"pack\":{}}}}}}}",
        json_string(origin),
        json_string(token),
        json_string(pack)
    )
}

fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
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
