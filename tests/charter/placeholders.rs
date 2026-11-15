use crate::manifest::assert_placeholder;

/// PLACEHOLDER. This does not prove that an expired grant is refused.
#[test]
fn placeholder_grant_expiry() {
    assert_placeholder("grant-expiry");
}

/// PLACEHOLDER. This does not prove that a revoked grant is refused on the next read.
#[test]
fn placeholder_grant_revoke() {
    assert_placeholder("grant-revoke");
}

/// PLACEHOLDER. This does not prove that a Work grant cannot read Me.
#[test]
fn placeholder_scope_no_leak() {
    assert_placeholder("scope-no-leak");
}

/// PLACEHOLDER. This does not prove the server listens only on 127.0.0.1.
#[test]
fn placeholder_bind_loopback() {
    assert_placeholder("bind-loopback");
}

/// PLACEHOLDER. This does not prove a bad Origin header is rejected.
#[test]
fn placeholder_origin_check() {
    assert_placeholder("origin-check");
}

/// PLACEHOLDER. This does not prove a request without a token is refused.
#[test]
fn placeholder_token_on_every_request() {
    assert_placeholder("token-on-every-request");
}

/// PLACEHOLDER. This does not prove an AI write waits for the user.
#[test]
fn placeholder_ai_write_approval() {
    assert_placeholder("ai-write-approval");
}

/// PLACEHOLDER. This does not prove tokens are stored only as hashes.
#[test]
fn placeholder_token_hash() {
    assert_placeholder("token-hash");
}

/// PLACEHOLDER. This does not prove the read log records grant, pack, and time, and not the memory.
#[test]
fn placeholder_read_log() {
    assert_placeholder("read-log");
}

/// PLACEHOLDER. This does not prove pack sections, size limits, or a stable format.
#[test]
fn placeholder_pack_format() {
    assert_placeholder("pack-format");
}

/// PLACEHOLDER. This does not prove MCP Inspector was run against a local server.
#[test]
fn placeholder_mcp_inspector() {
    assert_placeholder("mcp-inspector");
}
