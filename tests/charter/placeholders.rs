use crate::manifest::assert_placeholder;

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

/// PLACEHOLDER. A size limit is not set, so this does not prove a cap.
#[test]
fn placeholder_pack_format() {
    assert_placeholder("pack-format");
}

/// PLACEHOLDER. This does not prove MCP Inspector was run against a local server.
#[test]
fn placeholder_mcp_inspector() {
    assert_placeholder("mcp-inspector");
}
