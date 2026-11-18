//! Approval before a suggestion becomes memory.
//!
//! The database file is under the system temp directory.
//! These tests do not open a web view.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use umi::network::{McpCall, McpDone, ReadInfo};
use umi::Session;

const KEPT: &str = "Likes short answers.";
const HELD: &str = "Keeps paper cranes.";
const PROPOSED: &str = "Folds paper frogs.";

#[test]
fn suggestion_is_not_memory_until_approve() {
    let temp = TempDb::new();
    let path = temp.db();
    let mut session = open(&temp);
    session.add("me", KEPT).unwrap();
    let kept_items = json_array(&session.snapshot_json().unwrap(), "items");
    assert!(kept_items.contains(KEPT));
    assert!(!kept_items.contains(HELD));

    let held = session.suggest_json("me", HELD);
    assert!(held.contains("\"ok\":true"));
    assert_eq!(json_array(&held, "items"), kept_items);
    let pending = json_array(&held, "suggestions");
    assert!(pending.contains(HELD));
    assert!(!json_array(&held, "items").contains(HELD));
    assert_eq!(pending.matches(HELD).count(), 1);
    let suggestion_id = first_id(&pending);
    assert!(!session.pack("me").unwrap().contains(HELD));
    assert!(!session.pack("work").unwrap().contains(HELD));
    assert!(!session.pack("both").unwrap().contains(HELD));
    assert!(session.pack("both").unwrap().contains(KEPT));
    let export = fs::read_to_string(session.export_all().unwrap()).unwrap();
    assert!(export.contains(KEPT));
    assert!(!export.contains(HELD));
    assert!(session.list_reads().unwrap().is_empty());

    drop(session);
    assert_sealed(&path);
    let mut session = open(&temp);
    let reopened = session.snapshot_json().unwrap();
    assert_eq!(json_array(&reopened, "items"), kept_items);
    assert!(json_array(&reopened, "suggestions").contains(HELD));
    assert_eq!(
        first_id(&json_array(&reopened, "suggestions")),
        suggestion_id
    );

    let (grant, token) = session.create_grant("Desk", "both", "never", 10).unwrap();
    let pack = session.read_with_token_at(&token, "both", 20).unwrap();
    assert!(pack.contains(KEPT));
    assert!(!pack.contains(HELD));
    assert_eq!(session.list_reads().unwrap().len(), 1);

    let rejected = session.reject_json(suggestion_id);
    assert!(rejected.contains("\"ok\":true"));
    assert_eq!(json_array(&rejected, "items"), kept_items);
    assert!(!json_array(&rejected, "suggestions").contains(HELD));
    assert!(!session.pack("both").unwrap().contains(HELD));
    assert!(session.pack("both").unwrap().contains(KEPT));
    let export = fs::read_to_string(session.export_all().unwrap()).unwrap();
    assert!(!export.contains(HELD));
    let missing = session.reject_json(suggestion_id);
    assert!(missing.contains("\"ok\":false"));
    assert!(missing.contains("missing_suggestion"));
    assert_eq!(
        json_array(&session.snapshot_json().unwrap(), "items"),
        kept_items
    );
    assert_eq!(session.list_reads().unwrap().len(), 1);

    let bad = session.suggest_json("other", HELD);
    assert!(bad.contains("\"ok\":false"));
    let after_bad = session.snapshot_json().unwrap();
    assert_eq!(json_array(&after_bad, "items"), kept_items);
    assert!(!json_array(&after_bad, "suggestions").contains(HELD));

    let held_again = session.suggest_json("work", HELD);
    assert!(held_again.contains("\"ok\":true"));
    assert_eq!(json_array(&held_again, "items"), kept_items);
    let pending = json_array(&held_again, "suggestions");
    assert!(pending.contains(HELD));
    assert!(pending.contains("\"tag\":\"work\""));
    let suggestion_id = first_id(&pending);
    let items_before_write = json_array(&session.snapshot_json().unwrap(), "items");

    let origin = catalog_origin();
    let description = "Reads one pack.";
    let info = ReadInfo {
        origin: &origin,
        description,
        propose: "Holds one proposal.",
        version: "0.0.0",
    };
    let mut called = false;
    let reply = umi::network::answer_mcp(
        "{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"tools/call\",\"params\":{\"name\":\"add_memory\",\"arguments\":{\"body\":\"Keeps paper cranes.\"}}}",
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
    assert!(reply.contains("\"isError\":true"));
    assert!(reply.contains("\"text\":\"tool\""));
    assert!(!reply.contains(HELD));
    let after_tool = session.snapshot_json().unwrap();
    assert_eq!(json_array(&after_tool, "items"), items_before_write);
    assert!(json_array(&after_tool, "suggestions").contains(HELD));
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
    assert!(listed.contains("read_pack"));
    assert!(listed.contains("propose_addition"));
    assert!(!listed.contains("approve"));
    assert!(!listed.contains("reject"));
    assert!(!listed.contains(HELD));

    let mut read_called = false;
    let proposed = umi::network::answer_mcp(
        &format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":11,\"method\":\"tools/call\",\"params\":{{\"name\":\"propose_addition\",\"arguments\":{{\"origin\":{},\"token\":{},\"tag\":\"work\",\"body\":{},\"approve\":true}}}}}}",
            json_string(&origin),
            json_string(&token),
            json_string(PROPOSED)
        ),
        &info,
        |call| match call {
            McpCall::Read { .. } => {
                read_called = true;
                Ok(McpDone::Pack(KEPT.to_string()))
            }
            McpCall::Propose { token, tag, body } => session
                .propose_with_token_at(&token, &tag, &body, 25)
                .map(|()| McpDone::Held),
        },
    )
    .unwrap();
    assert!(!read_called);
    assert!(proposed.contains("\"text\":\"held\""));
    assert!(proposed.contains("\"isError\":false"));
    assert!(!proposed.contains(PROPOSED));
    assert!(!proposed.contains(KEPT));
    assert!(!proposed.contains(HELD));
    let after_propose = session.snapshot_json().unwrap();
    assert_eq!(json_array(&after_propose, "items"), items_before_write);
    let pending = json_array(&after_propose, "suggestions");
    assert!(pending.contains(HELD));
    assert!(pending.contains(PROPOSED));
    assert_eq!(pending.matches(PROPOSED).count(), 1);
    assert!(pending.contains("\"tag\":\"work\""));
    assert!(!session.pack("work").unwrap().contains(PROPOSED));
    assert!(!session.pack("both").unwrap().contains(PROPOSED));
    let export = fs::read_to_string(session.export_all().unwrap()).unwrap();
    assert!(!export.contains(PROPOSED));
    assert_eq!(session.list_reads().unwrap().len(), 1);
    let proposed_id = id_for_body(&pending, PROPOSED);

    for (id, name) in [
        (12, "approve_suggestion"),
        (13, "reject_suggestion"),
        (14, "add_item"),
        (15, "write_item"),
    ] {
        let mut called = false;
        let name_json = json_string(name);
        let body_json = json_string(PROPOSED);
        let blocked = umi::network::answer_mcp(
            &format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"tools/call\",\"params\":{{\"name\":{name_json},\"arguments\":{{\"id\":{proposed_id},\"tag\":\"work\",\"body\":{body_json}}}}}}}"
            ),
            &info,
            |call| {
                called = true;
                match call {
                    McpCall::Read { .. } => Ok(McpDone::Pack(KEPT.to_string())),
                    McpCall::Propose { .. } => Ok(McpDone::Held),
                }
            },
        )
        .unwrap();
        assert!(!called, "{name}");
        assert!(blocked.contains("\"text\":\"tool\""), "{name}");
        assert!(blocked.contains("\"isError\":true"), "{name}");
        assert!(!blocked.contains(PROPOSED), "{name}");
        assert!(!blocked.contains(KEPT), "{name}");
    }
    let still = session.snapshot_json().unwrap();
    assert_eq!(json_array(&still, "items"), items_before_write);
    assert!(json_array(&still, "suggestions").contains(PROPOSED));
    assert!(json_array(&still, "suggestions").contains(HELD));

    let approved = session.approve_json(suggestion_id);
    assert!(approved.contains("\"ok\":true"));
    let items = json_array(&approved, "items");
    assert!(items.contains(KEPT));
    assert_eq!(items.matches(HELD).count(), 1);
    assert!(items.contains("\"tag\":\"work\""));
    assert!(!json_array(&approved, "suggestions").contains(HELD));
    assert!(session.pack("work").unwrap().contains(HELD));
    assert!(!session.pack("me").unwrap().contains(HELD));
    let export = fs::read_to_string(session.export_all().unwrap()).unwrap();
    assert!(export.contains(HELD));
    let second = session.approve_json(suggestion_id);
    assert!(second.contains("\"ok\":false"));
    assert!(second.contains("missing_suggestion"));
    let once = session.snapshot_json().unwrap();
    assert_eq!(json_array(&once, "items").matches(HELD).count(), 1);
    assert!(!json_array(&once, "suggestions").contains(HELD));

    let from_mcp = session.approve_json(proposed_id);
    assert!(from_mcp.contains("\"ok\":true"));
    let items = json_array(&from_mcp, "items");
    assert_eq!(items.matches(PROPOSED).count(), 1);
    assert!(items.contains("\"tag\":\"work\""));
    assert!(!json_array(&from_mcp, "suggestions").contains(PROPOSED));
    assert!(session.pack("work").unwrap().contains(PROPOSED));
    assert!(!session.pack("me").unwrap().contains(PROPOSED));
    let export = fs::read_to_string(session.export_all().unwrap()).unwrap();
    assert!(export.contains(PROPOSED));
    let second_mcp = session.approve_json(proposed_id);
    assert!(second_mcp.contains("missing_suggestion"));
    assert_eq!(
        json_array(&session.snapshot_json().unwrap(), "items")
            .matches(PROPOSED)
            .count(),
        1
    );

    let pack = session.read_with_token_at(&token, "both", 30).unwrap();
    assert!(pack.contains(HELD));
    assert!(pack.contains(KEPT));
    assert!(pack.contains(PROPOSED));
    session.revoke_grant(grant.id, 40).unwrap();
    let err = session.read_with_token_at(&token, "both", 50).unwrap_err();
    assert_eq!(err.detail(), "revoked");
    let mut called = false;
    let blocked = umi::network::answer_mcp(
        &format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":16,\"method\":\"tools/call\",\"params\":{{\"name\":\"propose_addition\",\"arguments\":{{\"origin\":{},\"token\":{},\"tag\":\"me\",\"body\":{}}}}}}}",
            json_string(&origin),
            json_string(&token),
            json_string(PROPOSED)
        ),
        &info,
        |call| {
            called = true;
            match call {
                McpCall::Read { token, pack } => session
                    .read_with_token_at(&token, &pack, 51)
                    .map(McpDone::Pack),
                McpCall::Propose { token, tag, body } => session
                    .propose_with_token_at(&token, &tag, &body, 51)
                    .map(|()| McpDone::Held),
            }
        },
    )
    .unwrap();
    assert!(called);
    assert!(blocked.contains("\"text\":\"revoked\""));
    assert!(blocked.contains("\"isError\":true"));
    assert!(!blocked.contains(PROPOSED));
    assert_eq!(
        json_array(&session.snapshot_json().unwrap(), "items")
            .matches(PROPOSED)
            .count(),
        1
    );
    assert!(!json_array(&session.snapshot_json().unwrap(), "suggestions").contains(PROPOSED));
    assert_eq!(session.list_reads().unwrap().len(), 2);
    let reads = json_array(&session.snapshot_json().unwrap(), "reads");
    assert!(!reads.contains(HELD));
    assert!(!reads.contains(KEPT));
    drop(session);
    assert_sealed(&path);

    let root = root();
    let store_src = fs::read_to_string(root.join("src/store/mod.rs")).unwrap();
    let suggest = region(&store_src, "fn suggest(");
    assert!(suggest.contains("include_str!(\"sql/insert_suggestion\")"));
    assert!(!suggest.contains("include_str!(\"sql/insert_item\")"));
    assert!(!suggest.contains("approve_suggestion"));
    let approve = region(&store_src, "fn approve_suggestion(");
    assert!(approve.contains("include_str!(\"sql/get_suggestion\")"));
    assert!(approve.contains("include_str!(\"sql/insert_item\")"));
    assert!(approve.contains("include_str!(\"sql/delete_suggestion\")"));
    let reject = region(&store_src, "fn reject_suggestion(");
    assert!(reject.contains("include_str!(\"sql/delete_suggestion\")"));
    assert!(!reject.contains("include_str!(\"sql/insert_item\")"));
    let add = region(&store_src, "fn add(");
    assert!(add.contains("include_str!(\"sql/insert_item\")"));
    assert!(!add.contains("suggestion"));
    let product = store_src.split("mod tests").next().unwrap();
    assert_eq!(
        product.matches("include_str!(\"sql/insert_item\")").count(),
        2
    );
    assert_eq!(
        product
            .matches("include_str!(\"sql/insert_suggestion\")")
            .count(),
        1
    );

    let session_src = fs::read_to_string(root.join("src/session.rs")).unwrap();
    let suggest = region(&session_src, "fn suggest(");
    assert!(suggest.contains(".suggest("));
    assert!(!suggest.contains(".add("));
    assert!(!suggest.contains("approve_suggestion"));
    let propose = region(&session_src, "fn propose_with_token_at(");
    assert!(propose.contains(".suggest("));
    assert!(!propose.contains(".add("));
    assert!(!propose.contains("approve_suggestion"));
    assert!(!propose.contains("reject_suggestion"));
    assert!(!propose.contains("insert_item"));
    assert!(!propose.contains("record_read"));
    let approve = region(&session_src, "fn approve_suggestion(");
    assert!(approve.contains(".approve_suggestion("));
    assert!(!approve.contains(".add("));
    let reject = region(&session_src, "fn reject_suggestion(");
    assert!(reject.contains(".reject_suggestion("));
    assert!(!reject.contains(".add("));
    assert!(!reject.contains("insert_item"));

    let mcp = fs::read_to_string(root.join("src/network/mcp.rs")).unwrap();
    assert!(mcp.contains("read_pack"));
    assert!(mcp.contains("propose_addition"));
    assert!(!mcp.contains("suggest"));
    assert!(!mcp.contains("approve"));
    assert!(!mcp.contains("reject"));
    assert!(!mcp.contains("insert_item"));
    let call_tool = region(&mcp, "fn call_tool");
    assert!(call_tool.contains("propose_addition"));
    assert!(call_tool.contains("read_pack"));
    assert!(!call_tool.contains("insert_item"));

    let shell = fs::read_to_string(root.join("window/src/main.rs")).unwrap();
    assert!(shell.contains("suggest_addition"));
    assert!(shell.contains("approve_suggestion"));
    assert!(shell.contains("reject_suggestion"));
    let run_mcp = region(&shell, "fn run_mcp(");
    assert!(run_mcp.contains("propose_with_token"));
    assert!(run_mcp.contains("read_with_token"));
    assert!(!run_mcp.contains("suggest"));
    assert!(!run_mcp.contains("approve"));
    assert!(!run_mcp.contains("reject"));
    assert!(!run_mcp.contains(".add("));
    assert!(!run_mcp.contains("insert_item"));
    let window_mcp = region(&shell, "fn start_window_mcp(");
    assert!(window_mcp.contains("propose_with_token"));
    assert!(window_mcp.contains("read_with_token"));
    assert!(!window_mcp.contains("suggest"));
    assert!(!window_mcp.contains("approve"));
    assert!(!window_mcp.contains("reject"));
    assert!(!window_mcp.contains(".add("));
    assert!(!window_mcp.contains("insert_item"));
    let build = fs::read_to_string(root.join("window/build.rs")).unwrap();
    let caps = fs::read_to_string(root.join("window/capabilities/default.json")).unwrap();
    for name in [
        "suggest_addition",
        "propose_with_grant",
        "approve_suggestion",
        "reject_suggestion",
    ] {
        assert!(build.contains(name), "{name}");
    }
    for name in [
        "allow-suggest-addition",
        "allow-propose-with-grant",
        "allow-approve-suggestion",
        "allow-reject-suggestion",
    ] {
        assert!(caps.contains(name), "{name}");
    }

    let js = fs::read_to_string(root.join("window/ui/app.js")).unwrap();
    let html = fs::read_to_string(root.join("window/ui/index.html")).unwrap();
    assert!(html.contains("id=\"suggestions\""));
    assert!(html.contains("id=\"suggest-form\""));
    assert!(html.contains("id=\"items\""));
    assert!(!js.contains("writeFile"));
    assert!(!js.contains("mcp.json"));
    assert!(!js.contains("innerHTML"));
    let apply = js_region(&js, "function apply");
    assert!(apply.contains("paintItems(page.items || [])"));
    assert!(apply.contains("paintSuggestions(page.suggestions || [])"));
    assert!(!apply.contains("paintItems(page.suggestions"));
    let paint_items = js_region(&js, "function paintItems");
    assert!(!paint_items.contains("suggestion"));
    assert!(paint_items.contains("addEventListener"));
    let paint = js_region(&js, "function paintSuggestions");
    assert!(paint.contains("className = \"suggestion\""));
    assert!(paint.contains("suggest_pending"));
    assert!(paint.contains("approveSuggestion"));
    assert!(paint.contains("rejectSuggestion"));
    assert!(!paint.contains("add_item"));
    assert!(!paint.contains("suggest_addition"));
    let hold = js_region(&js, "async function holdSuggestion");
    assert!(hold.contains("suggest_addition"));
    assert!(!hold.contains("add_item"));
    assert!(!hold.contains("approve_suggestion"));
    let approve_js = js_region(&js, "async function approveSuggestion");
    assert!(approve_js.contains("approve_suggestion"));
    assert!(!approve_js.contains("add_item"));
    assert!(!approve_js.contains("suggest_addition"));
    assert!(approve_js.find("approve_suggestion").unwrap() < approve_js.find("apply(").unwrap());
    let reject_js = js_region(&js, "async function rejectSuggestion");
    assert!(reject_js.contains("reject_suggestion"));
    assert!(!reject_js.contains("add_item"));
    assert!(!reject_js.contains("delete_item"));
    assert!(!reject_js.contains("approve_suggestion"));
    assert!(js.contains("call(\"add_item\""));

    let mut sql = String::new();
    for entry in fs::read_dir(root.join("src/store/sql")).unwrap() {
        sql.push_str(&fs::read_to_string(entry.unwrap().path()).unwrap());
        sql.push('\n');
    }
    assert_eq!(sql.matches("insert into items").count(), 2);
    assert_eq!(sql.matches("insert into suggestions").count(), 1);
    assert_eq!(sql.matches("delete from suggestions").count(), 1);
    assert_eq!(sql.matches("delete from items").count(), 2);

    let ja = fs::read_to_string(root.join("i18n/ja.json")).unwrap();
    let en = fs::read_to_string(root.join("i18n/en.json")).unwrap();
    assert!(!ja.contains("\"checked\""));
    for key in [
        "suggest_note",
        "suggest_pending",
        "suggest_approve",
        "suggest_reject",
        "suggest_add",
        "could_not_approve",
        "could_not_reject",
        "could_not_suggest",
        "could_not_propose",
        "grant_propose",
        "grant_propose_note",
        "grant_propose_token",
        "grant_propose_refused_expired",
        "grant_propose_refused_revoked",
        "grant_propose_refused_scope",
        "mcp_propose",
    ] {
        assert!(en.contains(&format!("\"{key}\"")), "{key}");
        let at = ja
            .find(&format!("\"{key}\""))
            .unwrap_or_else(|| panic!("{key}"));
        let rest = &ja[at..];
        let end = rest.find("},").unwrap_or_else(|| panic!("{key}"));
        assert!(
            rest[..end].contains("\"native_speaker_check\": \"pending\""),
            "{key}"
        );
    }
    let spec = fs::read_to_string(root.join("docs/specs/M1.md")).unwrap();
    assert!(spec.contains("That check is real."));
    assert!(!spec.contains("That rule is already a placeholder check."));
    let principles = fs::read_to_string(root.join("docs/PRINCIPLES.md")).unwrap();
    assert!(principles.contains("AIs can't write to memory directly."));
    assert!(
        principles.contains("They can only suggest additions, which the user approves or rejects.")
    );
}

#[test]
fn live_grant_propose_then_window_approve() {
    let temp = TempDb::new();
    let path = temp.db();
    let mut session = open(&temp);
    session.add("me", KEPT).unwrap();
    let kept = json_array(&session.snapshot_json().unwrap(), "items");
    assert_eq!(kept.matches(KEPT).count(), 1);

    for token in ["", "not-the-token"] {
        let refused = session.propose_json(token, "me", HELD);
        assert!(refused.contains("\"ok\":false"), "{refused}");
        assert!(refused.contains("token"), "{refused}");
        assert!(!refused.contains(HELD), "{refused}");
    }
    assert_eq!(json_array(&session.snapshot_json().unwrap(), "items"), kept);
    assert!(!json_array(&session.snapshot_json().unwrap(), "suggestions").contains(HELD));

    let created = session.create_grant_json("Desk", "both", "never");
    assert!(created.contains("\"ok\":true"), "{created}");
    let token = json_string_field(&created, "token");
    assert_eq!(token.len(), 64);
    assert!(!json_array(&created, "items").contains(&token));
    assert!(!json_array(&created, "grants").contains(&token));
    let grant_id = first_id(&json_array(&created, "grants"));

    let held = session.propose_json(&token, "work", HELD);
    assert!(held.contains("\"ok\":true"), "{held}");
    assert!(!held.contains(&token));
    assert_eq!(json_array(&held, "items"), kept);
    let pending = json_array(&held, "suggestions");
    assert_eq!(pending.matches(HELD).count(), 1);
    assert!(pending.contains("\"tag\":\"work\""));
    assert!(!session.pack("me").unwrap().contains(HELD));
    assert!(!session.pack("work").unwrap().contains(HELD));
    assert!(!session.pack("both").unwrap().contains(HELD));
    let export = fs::read_to_string(session.export_all().unwrap()).unwrap();
    assert!(export.contains(KEPT));
    assert!(!export.contains(HELD));
    assert!(session.list_reads().unwrap().is_empty());
    let suggestion_id = id_for_body(&pending, HELD);

    drop(session);
    assert_sealed(&path);
    let bytes = fs::read(&path).unwrap();
    assert!(!bytes
        .windows(token.len())
        .any(|window| window == token.as_bytes()));
    let mut session = open(&temp);
    let reopened = session.snapshot_json().unwrap();
    assert_eq!(json_array(&reopened, "items"), kept);
    assert_eq!(
        id_for_body(&json_array(&reopened, "suggestions"), HELD),
        suggestion_id
    );

    let rejected = session.reject_json(suggestion_id);
    assert!(rejected.contains("\"ok\":true"), "{rejected}");
    assert_eq!(json_array(&rejected, "items"), kept);
    assert!(!json_array(&rejected, "suggestions").contains(HELD));
    assert!(!session.pack("both").unwrap().contains(HELD));
    let export = fs::read_to_string(session.export_all().unwrap()).unwrap();
    assert!(!export.contains(HELD));
    let missing = session.reject_json(suggestion_id);
    assert!(missing.contains("missing_suggestion"));
    assert_eq!(json_array(&session.snapshot_json().unwrap(), "items"), kept);

    let proposed = session.propose_json(&token, "me", PROPOSED);
    assert!(proposed.contains("\"ok\":true"), "{proposed}");
    assert_eq!(json_array(&proposed, "items"), kept);
    let pending = json_array(&proposed, "suggestions");
    assert_eq!(pending.matches(PROPOSED).count(), 1);
    assert!(pending.contains("\"tag\":\"me\""));
    assert!(!session.pack("me").unwrap().contains(PROPOSED));
    assert!(!session.pack("both").unwrap().contains(PROPOSED));
    let export = fs::read_to_string(session.export_all().unwrap()).unwrap();
    assert!(!export.contains(PROPOSED));
    assert!(session.list_reads().unwrap().is_empty());
    let proposed_id = id_for_body(&pending, PROPOSED);
    let grants = json_array(&proposed, "grants");
    assert_eq!(
        grants.matches("\"last_used_unix_ms\":null").count(),
        grants.matches("\"id\":").count()
    );

    let origin = catalog_origin();
    let info = ReadInfo {
        origin: &origin,
        description: "Reads one pack.",
        propose: "Holds one proposal.",
        version: "0.0.0",
    };
    for (id, name) in [
        (21, "approve_suggestion"),
        (22, "reject_suggestion"),
        (23, "add_item"),
        (24, "write_item"),
        (25, "propose_with_grant"),
    ] {
        let mut called = false;
        let blocked = umi::network::answer_mcp(
            &format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"tools/call\",\"params\":{{\"name\":{},\"arguments\":{{\"id\":{proposed_id},\"origin\":{},\"token\":{},\"tag\":\"me\",\"body\":{}}}}}}}",
                json_string(name),
                json_string(&origin),
                json_string(&token),
                json_string(PROPOSED)
            ),
            &info,
            |call| {
                called = true;
                match call {
                    McpCall::Read { .. } => Ok(McpDone::Pack(KEPT.to_string())),
                    McpCall::Propose { .. } => Ok(McpDone::Held),
                }
            },
        )
        .unwrap();
        assert!(!called, "{name}");
        assert!(blocked.contains("\"isError\":true"), "{name} {blocked}");
        assert!(!blocked.contains(PROPOSED), "{name}");
        assert_eq!(
            json_array(&session.snapshot_json().unwrap(), "items"),
            kept,
            "{name}"
        );
        assert!(json_array(&session.snapshot_json().unwrap(), "suggestions").contains(PROPOSED));
    }

    let mut read_called = false;
    let moons = "Paints paper moons.";
    let extra = umi::network::answer_mcp(
        &format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":26,\"method\":\"tools/call\",\"params\":{{\"name\":\"propose_addition\",\"arguments\":{{\"origin\":{},\"token\":{},\"tag\":\"work\",\"body\":{},\"approve\":true,\"reject\":true}}}}}}",
            json_string(&origin),
            json_string(&token),
            json_string(moons)
        ),
        &info,
        |call| match call {
            McpCall::Read { .. } => {
                read_called = true;
                Ok(McpDone::Pack(KEPT.to_string()))
            }
            McpCall::Propose { token, tag, body } => session
                .propose_with_token(&token, &tag, &body)
                .map(|()| McpDone::Held),
        },
    )
    .unwrap();
    assert!(!read_called);
    assert!(extra.contains("\"text\":\"held\""));
    assert!(extra.contains("\"isError\":false"));
    assert!(!extra.contains(moons));
    assert!(!extra.contains(PROPOSED));
    assert!(!extra.contains(KEPT));
    let after_mcp = session.snapshot_json().unwrap();
    assert_eq!(json_array(&after_mcp, "items"), kept);
    let pending = json_array(&after_mcp, "suggestions");
    assert!(pending.contains(PROPOSED));
    assert_eq!(pending.matches(moons).count(), 1);
    assert!(!session.pack("work").unwrap().contains(moons));
    let export = fs::read_to_string(session.export_all().unwrap()).unwrap();
    assert!(!export.contains(moons));
    assert!(session.list_reads().unwrap().is_empty());
    let moon_id = id_for_body(&pending, moons);
    let dropped = session.reject_json(moon_id);
    assert!(dropped.contains("\"ok\":true"));
    assert_eq!(json_array(&dropped, "items"), kept);
    assert!(!json_array(&dropped, "suggestions").contains(moons));
    assert!(json_array(&dropped, "suggestions").contains(PROPOSED));
    assert!(!session.pack("both").unwrap().contains(moons));

    let approved = session.approve_json(proposed_id);
    assert!(approved.contains("\"ok\":true"), "{approved}");
    let items = json_array(&approved, "items");
    assert_eq!(items.matches(KEPT).count(), 1);
    assert_eq!(items.matches(PROPOSED).count(), 1);
    assert!(items.contains("\"tag\":\"me\""));
    assert!(!json_array(&approved, "suggestions").contains(PROPOSED));
    assert!(session.pack("me").unwrap().contains(PROPOSED));
    assert!(!session.pack("work").unwrap().contains(PROPOSED));
    assert_eq!(session.pack("both").unwrap().matches(PROPOSED).count(), 1);
    let export = fs::read_to_string(session.export_all().unwrap()).unwrap();
    assert_eq!(export.matches(PROPOSED).count(), 1);
    assert!(!export.contains(HELD));
    assert!(!export.contains(moons));
    let second = session.approve_json(proposed_id);
    assert!(second.contains("\"ok\":false"));
    assert!(second.contains("missing_suggestion"));
    assert_eq!(
        json_array(&session.snapshot_json().unwrap(), "items")
            .matches(PROPOSED)
            .count(),
        1
    );
    assert!(session.list_reads().unwrap().is_empty());

    let again = session.propose_json(&token, "me", HELD);
    assert!(again.contains("\"ok\":true"), "{again}");
    let again_id = id_for_body(&json_array(&again, "suggestions"), HELD);
    session.revoke_grant_json(grant_id);
    let revoked = session.propose_json(&token, "me", moons);
    assert!(revoked.contains("\"ok\":false"));
    assert!(revoked.contains("revoked"));
    assert!(!revoked.contains(moons));
    assert!(!json_array(&session.snapshot_json().unwrap(), "suggestions").contains(moons));
    assert_eq!(
        json_array(&session.snapshot_json().unwrap(), "items")
            .matches(PROPOSED)
            .count(),
        1
    );
    let still = session.reject_json(again_id);
    assert!(still.contains("\"ok\":true"));
    assert!(!json_array(&still, "suggestions").contains(HELD));
    assert!(!json_array(&still, "items").contains(HELD));

    let (old, old_token) = session.create_grant("Cup", "me", "hour", 10).unwrap();
    assert!(old.expires_unix_ms.is_some());
    let expired = session.propose_json(&old_token, "me", HELD);
    assert!(expired.contains("\"ok\":false"), "{expired}");
    assert!(expired.contains("expired"));
    assert!(!json_array(&session.snapshot_json().unwrap(), "suggestions").contains(HELD));
    assert!(!json_array(&session.snapshot_json().unwrap(), "items").contains(HELD));

    let scoped = session.create_grant_json("Lamp", "work", "never");
    assert!(scoped.contains("\"ok\":true"), "{scoped}");
    let work_token = json_string_field(&scoped, "token");
    let wrong_tag = session.propose_json(&work_token, "me", HELD);
    assert!(wrong_tag.contains("scope"), "{wrong_tag}");
    assert!(!json_array(&session.snapshot_json().unwrap(), "suggestions").contains(HELD));
    let cups = "Stacks paper cups.";
    let allowed = session.propose_json(&work_token, "work", cups);
    assert!(allowed.contains("\"ok\":true"), "{allowed}");
    assert!(!json_array(&allowed, "items").contains(cups));
    assert_eq!(json_array(&allowed, "suggestions").matches(cups).count(), 1);
    let cup_id = id_for_body(&json_array(&allowed, "suggestions"), cups);
    let dropped = session.reject_json(cup_id);
    assert!(dropped.contains("\"ok\":true"));
    assert!(!json_array(&dropped, "items").contains(cups));
    assert!(!json_array(&dropped, "suggestions").contains(cups));
    assert!(!session.pack("work").unwrap().contains(cups));
    let export = fs::read_to_string(session.export_all().unwrap()).unwrap();
    assert!(!export.contains(cups));
    assert!(!export.contains(HELD));
    assert_eq!(export.matches(PROPOSED).count(), 1);
    assert!(session.list_reads().unwrap().is_empty());

    drop(session);
    assert_sealed(&path);
    let bytes = fs::read(&path).unwrap();
    for phrase in [
        KEPT,
        HELD,
        PROPOSED,
        moons,
        cups,
        token.as_str(),
        work_token.as_str(),
    ] {
        let raw = phrase.as_bytes();
        assert!(
            !bytes.windows(raw.len()).any(|window| window == raw),
            "{phrase} was in the memory file bytes"
        );
    }

    let root = root();
    let session_src = fs::read_to_string(root.join("src/session.rs")).unwrap();
    let propose_json = region(&session_src, "fn propose_json(");
    assert!(propose_json.contains("propose_with_token"));
    assert!(!propose_json.contains("propose_with_token_at"));
    assert!(!propose_json.contains("approve"));
    assert!(!propose_json.contains("reject"));
    assert!(!propose_json.contains(".add("));
    assert!(!propose_json.contains("insert_item"));
    let propose = region(&session_src, "fn propose_with_token(");
    assert!(propose.contains("propose_with_token_at"));
    assert!(!propose.contains("approve"));
    assert!(!propose.contains(".add("));

    let shell = fs::read_to_string(root.join("window/src/main.rs")).unwrap();
    let command = region(&shell, "fn propose_with_grant(");
    assert!(command.contains("propose_json"));
    assert!(!command.contains("approve"));
    assert!(!command.contains("reject"));
    assert!(!command.contains("suggest_json"));
    assert!(!command.contains("add_json"));
    assert!(!command.contains(".add("));
    let run_mcp = region(&shell, "fn run_mcp(");
    assert!(run_mcp.contains("propose_with_token"));
    assert!(!run_mcp.contains("propose_json"));
    assert!(!run_mcp.contains("propose_with_grant"));
    assert!(!run_mcp.contains("approve"));
    assert!(!run_mcp.contains("reject"));
    let window_mcp = region(&shell, "fn start_window_mcp(");
    assert!(window_mcp.contains("propose_with_token"));
    assert!(!window_mcp.contains("propose_json"));
    assert!(!window_mcp.contains("propose_with_grant"));
    assert!(!window_mcp.contains("approve"));
    assert!(!window_mcp.contains("reject"));
    let mcp = fs::read_to_string(root.join("src/network/mcp.rs")).unwrap();
    assert!(!mcp.contains("propose_with_grant"));
    assert!(!mcp.contains("approve"));
    assert!(!mcp.contains("propose_json"));

    let js = fs::read_to_string(root.join("window/ui/app.js")).unwrap();
    let html = fs::read_to_string(root.join("window/ui/index.html")).unwrap();
    assert!(html.contains("id=\"grant-propose-form\""));
    assert!(html.contains("id=\"grant-propose-token\""));
    assert!(html.contains("id=\"suggestions\""));
    let propose_js = js_region(&js, "async function proposeWithGrant");
    assert!(propose_js.contains("propose_with_grant"));
    assert!(!propose_js.contains("approve_suggestion"));
    assert!(!propose_js.contains("reject_suggestion"));
    assert!(!propose_js.contains("add_item"));
    assert!(!propose_js.contains("suggest_addition"));
    assert!(!propose_js.contains("localStorage"));
    assert!(propose_js.find("propose_with_grant").unwrap() < propose_js.find("apply(").unwrap());
    let paint = js_region(&js, "function paintSuggestions");
    assert!(paint.contains("approveSuggestion"));
    assert!(paint.contains("rejectSuggestion"));
    assert!(!paint.contains("propose_with_grant"));
    assert!(!paint.contains("add_item"));
    let create = js_region(&js, "async function createGrant");
    assert!(create.contains("create_grant"));
    assert!(create.contains("grant-propose-token"));
    assert!(!create.contains("propose_with_grant"));
    assert!(!create.contains("approve_suggestion"));
    assert!(js.contains("grant_propose_refused_revoked"));
    assert!(js.contains("grant_propose_refused_expired"));
    assert!(js.contains("grant_propose_refused_scope"));
    assert!(js.contains("could_not_propose"));
    // Language preference only — never grant tokens or packs.
    assert!(js.contains("umi-lang"));
    assert!(js.contains("localStorage.getItem(LANG_KEY)"));
    assert!(js.contains("localStorage.setItem(LANG_KEY, lang)"));
    assert!(!js.contains("localStorage.setItem(\"token"));
    assert!(!js.contains("localStorage.setItem('token"));
    assert!(!js.contains("writeFile"));
}

fn json_string_field(page: &str, key: &str) -> String {
    let marker = format!("\"{key}\":\"");
    let start = page.rfind(&marker).unwrap_or_else(|| panic!("{key}")) + marker.len();
    let mut out = String::new();
    let mut chars = page[start..].chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => match chars.next() {
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => break,
            },
            '"' => break,
            _ => out.push(ch),
        }
    }
    assert!(!out.is_empty(), "{key}");
    out
}

fn assert_sealed(path: &Path) {
    let bytes = fs::read(path).unwrap();
    assert!(bytes.len() > 16, "{}", path.display());
    assert!(!bytes.starts_with(b"SQLite format 3\0"));
    for phrase in [KEPT, HELD] {
        let raw = phrase.as_bytes();
        assert!(
            !bytes.windows(raw.len()).any(|window| window == raw),
            "{phrase} was in the memory file bytes"
        );
    }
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
    panic!("unclosed {key}");
}

fn first_id(array: &str) -> i64 {
    let marker = "\"id\":";
    let start = array.find(marker).expect("id") + marker.len();
    let end = array[start..]
        .find(|ch: char| !ch.is_ascii_digit())
        .map(|index| start + index)
        .unwrap_or(array.len());
    array[start..end].parse().unwrap()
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

fn region<'a>(source: &'a str, needle: &str) -> &'a str {
    assert_eq!(source.matches(needle).count(), 1, "{needle}");
    let start = source.find(needle).unwrap();
    let open = source[start..].find('{').unwrap() + start;
    let mut depth = 0;
    for (offset, ch) in source[open..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &source[start..=open + offset];
                }
            }
            _ => {}
        }
    }
    panic!("unclosed {needle}");
}

fn js_region<'a>(source: &'a str, name: &str) -> &'a str {
    let start = source
        .find(name)
        .unwrap_or_else(|| panic!("missing {name}"));
    assert_eq!(source.matches(name).count(), 1, "{name}");
    let rest = &source[start..];
    let async_at = rest[1..].find("\nasync function").map(|index| index + 1);
    let plain_at = rest[1..].find("\nfunction ").map(|index| index + 1);
    let end = match (async_at, plain_at) {
        (Some(async_fn), Some(plain_fn)) => async_fn.min(plain_fn),
        (Some(async_fn), None) => async_fn,
        (None, Some(plain_fn)) => plain_fn,
        (None, None) => rest.len(),
    };
    &rest[..end]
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
            "umi-approval-{}-{}-{}",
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
