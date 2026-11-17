//! Headless read checks.
//!
//! The database file is under the system temp directory.
//! These tests talk to the loopback reader. They do not open a web view.

#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use umi::network::{Loopback, McpCall, McpDone};
use umi::{ErrorKind, Session};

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
fn second_process_open_is_refused_while_first_holds_file() {
    let temp = TempDb::new();
    let first = open(&temp);
    let err = match Session::open(
        &temp.db(),
        &fs::read_to_string(root().join("i18n/en.json")).unwrap(),
        &fs::read_to_string(root().join("i18n/ja.json")).unwrap(),
        env!("CARGO_PKG_VERSION"),
    ) {
        Ok(_) => panic!("second open must fail"),
        Err(err) => err,
    };
    assert_eq!(err.kind, ErrorKind::Open);
    assert_eq!(err.detail(), "in_use");
    drop(first);
    let _again = open(&temp);
}

#[test]
fn shared_session_revoke_blocks_mcp_while_both_run() {
    let temp = TempDb::new();
    let mut session = open(&temp);
    session.add("me", SECRET).unwrap();
    let (grant, token) = session.create_grant("Desk", "me", "never", 10).unwrap();
    let grant_id = grant.id;
    let shared = Arc::new(Mutex::new(session));
    let origin = catalog_origin();
    let token_live = token.clone();
    let shared_read = Arc::clone(&shared);
    let first = exchange(
        &request(&origin, &token_live, "me", &origin),
        &origin,
        |tok, pack| {
            let mut session = shared_read.lock().unwrap_or_else(|p| p.into_inner());
            session.read_with_token_at(tok, pack, 10)
        },
    );
    assert!(first.contains(SECRET), "{first}");
    {
        let mut session = shared.lock().unwrap_or_else(|p| p.into_inner());
        session.revoke_grant(grant_id, 20).unwrap();
    }
    let shared_again = Arc::clone(&shared);
    let second = exchange(
        &request(&origin, &token, "me", &origin),
        &origin,
        |tok, pack| {
            let mut session = shared_again.lock().unwrap_or_else(|p| p.into_inner());
            session.read_with_token_at(tok, pack, 20)
        },
    );
    assert!(second.contains("revoked"), "{second}");
    assert!(second.contains("\"isError\":true"), "{second}");
    assert!(!second.contains(SECRET), "{second}");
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
    let stdio =
        umi::network::answer_mcp(&tool_call(4, &origin, "", "me"), &info, |call| match call {
            McpCall::Read { token, pack } => session
                .read_with_token_at(&token, &pack, 10)
                .map(McpDone::Pack),
            McpCall::Propose { .. } => Ok(McpDone::Held),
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
        umi::network::answer_mcp(
            &tool_call(7, &origin, &token, "me"),
            &info,
            |call| match call {
                McpCall::Read { token, pack } => session
                    .read_with_token_at(&token, &pack, 22)
                    .map(McpDone::Pack),
                McpCall::Propose { .. } => Ok(McpDone::Held),
            },
        )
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
    assert!(en.contains("UMI does not paste for you and does not put packs in the cloud."));
    assert!(ja.contains("UMIは代わりに貼り付けず、パックをクラウドにも置きません。"));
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
        propose: "Holds one proposal.",
        version: "0.0.0",
    };
    let mut called = false;
    let init = umi::network::answer_mcp(
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2024-11-05\",\"capabilities\":{},\"clientInfo\":{\"name\":\"probe\",\"version\":\"0\"}}}",
        &info,
        |call| {
            called = true;
            match call {
                McpCall::Read { .. } => Ok(McpDone::Pack(String::new())),
                McpCall::Propose { .. } => Ok(McpDone::Held),
            }
        },
    )
    .unwrap();
    assert!(!called);
    assert!(init.contains("2024-11-05"));
    assert!(!init.contains(SECRET));
    let listed = umi::network::answer_mcp(
        "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}",
        &info,
        |call| {
            called = true;
            match call {
                McpCall::Read { .. } => Ok(McpDone::Pack(String::new())),
                McpCall::Propose { .. } => Ok(McpDone::Held),
            }
        },
    )
    .unwrap();
    assert!(!called);
    assert!(listed.starts_with('{') && listed.ends_with('}'));
    assert!(listed.contains("read_pack"));
    assert!(listed.contains("propose_addition"));
    assert!(listed.contains("Reads one pack."));
    assert!(listed.contains("Holds one proposal."));
    assert!(listed.contains("\"origin\""));
    assert!(listed.contains("\"token\""));
    assert!(listed.contains("\"pack\""));
    assert!(listed.contains("\"tag\""));
    assert!(listed.contains("\"body\""));
    assert!(!listed.contains("approve"));
    assert!(!listed.contains("reject"));
    assert!(!listed.contains(SECRET));
    let note = umi::network::answer_mcp(
        "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}",
        &info,
        |call| {
            called = true;
            match call {
                McpCall::Read { .. } => Ok(McpDone::Pack(String::new())),
                McpCall::Propose { .. } => Ok(McpDone::Held),
            }
        },
    );
    assert!(note.is_none());
    assert!(!called);
    assert!(session.list_reads().unwrap().is_empty());
    let shell = fs::read_to_string(root().join("window/src/main.rs")).unwrap();
    assert!(shell.contains("answer_mcp"));
    assert!(shell.contains("mcp_tool"));
    assert!(shell.contains("mcp_propose"));
    assert!(shell.contains("propose_with_token"));
}

#[test]
fn mcp_propose_lands_only_in_suggestions() {
    let temp = TempDb::new();
    let path = temp.db();
    let mut session = open(&temp);
    session.add("me", SECRET).unwrap();
    session.add("work", "Makes paper boats.").unwrap();
    let (grant, token) = session.create_grant("Desk", "both", "never", 10).unwrap();
    let (_work, work_token) = session.create_grant("Lamp", "work", "hour", 10).unwrap();
    let origin = catalog_origin();
    let info = read_info(&origin);
    let items_before = json_array(&session.snapshot_json().unwrap(), "items");
    let proposed = "Folds paper frogs.";
    let mut read_called = false;
    let reply = umi::network::answer_mcp(
        &propose_call(3, &origin, &token, "work", proposed, true),
        &info,
        |call| match call {
            McpCall::Read { .. } => {
                read_called = true;
                Ok(McpDone::Pack(SECRET.to_string()))
            }
            McpCall::Propose { token, tag, body } => session
                .propose_with_token_at(&token, &tag, &body, 20)
                .map(|()| McpDone::Held),
        },
    )
    .unwrap();
    assert!(!read_called);
    assert!(reply.contains("\"text\":\"held\""));
    assert!(reply.contains("\"isError\":false"));
    assert!(!reply.contains(proposed));
    assert!(!reply.contains(SECRET));
    assert!(!reply.contains("Makes paper boats."));
    let held = session.snapshot_json().unwrap();
    assert_eq!(json_array(&held, "items"), items_before);
    let suggestions = json_array(&held, "suggestions");
    assert!(suggestions.contains(proposed));
    assert_eq!(suggestions.matches(proposed).count(), 1);
    assert!(suggestions.contains("\"tag\":\"work\""));
    assert!(!session.pack("me").unwrap().contains(proposed));
    assert!(!session.pack("work").unwrap().contains(proposed));
    assert!(!session.pack("both").unwrap().contains(proposed));
    assert!(session.pack("both").unwrap().contains(SECRET));
    let export = fs::read_to_string(session.export_all().unwrap()).unwrap();
    assert!(export.contains(SECRET));
    assert!(!export.contains(proposed));
    assert!(session.list_reads().unwrap().is_empty());
    let suggestion_id = id_for_body(&suggestions, proposed);

    let http = exchange_propose(
        &origin,
        &propose_call(4, &origin, &token, "me", "Paints paper moons.", false),
        |call| match call {
            McpCall::Read { .. } => Ok(McpDone::Pack(SECRET.to_string())),
            McpCall::Propose { token, tag, body } => session
                .propose_with_token_at(&token, &tag, &body, 21)
                .map(|()| McpDone::Held),
        },
    );
    assert!(http.contains("200"));
    assert!(http.contains("\"text\":\"held\""));
    assert!(!http.contains("Paints paper moons."));
    assert!(!http.contains(SECRET));
    let two = json_array(&session.snapshot_json().unwrap(), "suggestions");
    assert!(two.contains("Paints paper moons."));
    assert_eq!(
        json_array(&session.snapshot_json().unwrap(), "items"),
        items_before
    );

    let bad_origin = exchange_propose(
        "nope",
        &propose_call(5, &origin, &token, "me", proposed, false),
        |call| match call {
            McpCall::Read { .. } | McpCall::Propose { .. } => {
                read_called = true;
                Ok(McpDone::Held)
            }
        },
    );
    assert!(!read_called);
    assert!(bad_origin.contains("403"));
    assert!(bad_origin.contains("\"message\":\"origin\""));
    assert!(!bad_origin.contains(proposed));
    assert!(!bad_origin.contains(SECRET));

    let mut called = false;
    let missing = umi::network::answer_mcp(
        &propose_call(6, &origin, "", "me", proposed, false),
        &info,
        |call| {
            called = true;
            match call {
                McpCall::Read { .. } => Ok(McpDone::Pack(String::new())),
                McpCall::Propose { .. } => Ok(McpDone::Held),
            }
        },
    )
    .unwrap();
    assert!(!called);
    assert!(missing.contains("\"text\":\"token\""));
    assert!(missing.contains("\"isError\":true"));
    let wrong = umi::network::answer_mcp(
        &propose_call(7, &origin, "not-the-token", "me", proposed, false),
        &info,
        |call| match call {
            McpCall::Read { .. } => Ok(McpDone::Pack(String::new())),
            McpCall::Propose { token, tag, body } => session
                .propose_with_token_at(&token, &tag, &body, 22)
                .map(|()| McpDone::Held),
        },
    )
    .unwrap();
    assert!(wrong.contains("\"text\":\"token\""));
    assert!(!wrong.contains(&token));
    assert_eq!(
        json_array(&session.snapshot_json().unwrap(), "suggestions")
            .matches(proposed)
            .count(),
        1
    );

    let scope = umi::network::answer_mcp(
        &propose_call(8, &origin, &work_token, "me", SECRET, false),
        &info,
        |call| match call {
            McpCall::Read { .. } => Ok(McpDone::Pack(SECRET.to_string())),
            McpCall::Propose { token, tag, body } => session
                .propose_with_token_at(&token, &tag, &body, 30)
                .map(|()| McpDone::Held),
        },
    )
    .unwrap();
    assert!(scope.contains("\"text\":\"scope\""));
    assert!(scope.contains("\"isError\":true"));
    assert!(!scope.contains(SECRET));
    assert!(!json_array(&session.snapshot_json().unwrap(), "suggestions").contains(SECRET));

    let expired = umi::network::answer_mcp(
        &propose_call(9, &origin, &work_token, "work", "Stacks paper cups.", false),
        &info,
        |call| match call {
            McpCall::Read { .. } => Ok(McpDone::Held),
            McpCall::Propose { token, tag, body } => session
                .propose_with_token_at(&token, &tag, &body, 3_600_010)
                .map(|()| McpDone::Held),
        },
    )
    .unwrap();
    assert!(expired.contains("\"text\":\"expired\""));
    assert!(
        !json_array(&session.snapshot_json().unwrap(), "suggestions")
            .contains("Stacks paper cups.")
    );

    let before_block = session.snapshot_json().unwrap();
    for (id, name) in [
        (11, "approve_suggestion"),
        (12, "reject_suggestion"),
        (13, "add_item"),
        (14, "add_memory"),
        (15, "write_item"),
    ] {
        let mut called = false;
        let blocked = umi::network::answer_mcp(&named_call(id, name, proposed), &info, |call| {
            called = true;
            match call {
                McpCall::Read { .. } => Ok(McpDone::Pack(SECRET.to_string())),
                McpCall::Propose { .. } => Ok(McpDone::Held),
            }
        })
        .unwrap();
        assert!(!called, "{name}");
        assert!(blocked.contains("\"text\":\"tool\""), "{name}");
        assert!(blocked.contains("\"isError\":true"), "{name}");
        assert!(!blocked.contains(proposed), "{name}");
        assert!(!blocked.contains(SECRET), "{name}");
    }
    assert_eq!(session.snapshot_json().unwrap(), before_block);

    session.revoke_grant(grant.id, 40).unwrap();
    let after_revoke = umi::network::answer_mcp(
        &propose_call(16, &origin, &token, "work", "Glues paper stars.", false),
        &info,
        |call| match call {
            McpCall::Read { .. } => Ok(McpDone::Pack(SECRET.to_string())),
            McpCall::Propose { token, tag, body } => session
                .propose_with_token_at(&token, &tag, &body, 41)
                .map(|()| McpDone::Held),
        },
    )
    .unwrap();
    assert!(after_revoke.contains("\"text\":\"revoked\""));
    assert!(after_revoke.contains("\"isError\":true"));
    assert!(!after_revoke.contains(SECRET));
    assert!(
        !json_array(&session.snapshot_json().unwrap(), "suggestions")
            .contains("Glues paper stars.")
    );
    assert!(session.list_reads().unwrap().is_empty());

    let approved = session.approve_json(suggestion_id);
    assert!(approved.contains("\"ok\":true"));
    let items = json_array(&approved, "items");
    assert_eq!(items.matches(proposed).count(), 1);
    assert!(items.contains("\"tag\":\"work\""));
    assert!(items.contains(SECRET));
    assert!(!json_array(&approved, "suggestions").contains(proposed));
    assert!(json_array(&approved, "suggestions").contains("Paints paper moons."));
    assert!(session.pack("work").unwrap().contains(proposed));
    assert!(!session.pack("me").unwrap().contains(proposed));
    let export = fs::read_to_string(session.export_all().unwrap()).unwrap();
    assert!(export.contains(proposed));
    let second = session.approve_json(suggestion_id);
    assert!(second.contains("missing_suggestion"));
    assert_eq!(
        json_array(&session.snapshot_json().unwrap(), "items")
            .matches(proposed)
            .count(),
        1
    );
    drop(session);
    let bytes = fs::read(&path).unwrap();
    assert!(!bytes.starts_with(b"SQLite format 3\0"));
    for phrase in [SECRET, proposed, "Paints paper moons."] {
        let raw = phrase.as_bytes();
        assert!(!bytes.windows(raw.len()).any(|window| window == raw));
    }
}

fn exchange<F>(request: &str, origin: &str, gate: F) -> String
where
    F: FnOnce(&str, &str) -> Result<String, umi::Error>,
{
    let info = read_info(origin);
    let wrapped = |call: McpCall| match call {
        McpCall::Read { token, pack } => gate(&token, &pack).map(McpDone::Pack),
        McpCall::Propose { .. } => Ok(McpDone::Held),
    };
    if std::env::var("UMI_NET_ISOLATION").ok().as_deref() == Some("1") {
        return umi::network::answer_http(request, &info, wrapped);
    }
    Loopback::bind()
        .unwrap()
        .roundtrip(request, &info, wrapped)
        .unwrap()
}

fn exchange_propose<F>(header_origin: &str, body: &str, gate: F) -> String
where
    F: FnOnce(McpCall) -> Result<McpDone, umi::Error>,
{
    let catalog = catalog_origin();
    let info = read_info(&catalog);
    let request = format!("POST /mcp HTTP/1.1\r\norigin: {header_origin}\r\n\r\n{body}");
    if std::env::var("UMI_NET_ISOLATION").ok().as_deref() == Some("1") {
        return umi::network::answer_http(&request, &info, gate);
    }
    Loopback::bind()
        .unwrap()
        .roundtrip(&request, &info, gate)
        .unwrap()
}

fn read_info(origin: &str) -> umi::network::ReadInfo<'_> {
    umi::network::ReadInfo {
        origin,
        description: "Reads one pack.",
        propose: "Holds one proposal.",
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

fn propose_call(id: i64, origin: &str, token: &str, tag: &str, body: &str, mark: bool) -> String {
    let extra = if mark {
        ",\"approve\":true,\"reject\":true"
    } else {
        ""
    };
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"tools/call\",\"params\":{{\"name\":\"propose_addition\",\"arguments\":{{\"origin\":{},\"token\":{},\"tag\":{},\"body\":{}{extra}}}}}}}",
        json_string(origin),
        json_string(token),
        json_string(tag),
        json_string(body)
    )
}

fn named_call(id: i64, name: &str, body: &str) -> String {
    format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"tools/call\",\"params\":{{\"name\":{},\"arguments\":{{\"body\":{}}}}}}}",
        json_string(name),
        json_string(body)
    )
}

fn json_array(page: &str, key: &str) -> String {
    let marker = format!("\"{key}\":");
    let start = page
        .find(&marker)
        .unwrap_or_else(|| panic!("missing {key}"));
    let rest = &page[start + marker.len()..];
    assert!(rest.starts_with('['), "{key}");
    let mut depth = 0;
    for (index, ch) in rest.char_indices() {
        match ch {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return rest[..=index].to_string();
                }
            }
            _ => {}
        }
    }
    panic!("unclosed {key}")
}

fn id_for_body(array: &str, body: &str) -> i64 {
    let at = array.find(body).expect("body");
    let head = &array[..at];
    let marker = "\"id\":";
    let start = head.rfind(marker).expect("id") + marker.len();
    let end = head[start..]
        .find(|ch: char| !ch.is_ascii_digit())
        .map(|index| start + index)
        .unwrap_or(head.len());
    head[start..end].parse().unwrap()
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
