use crate::manifest::assert_placeholder;

/// PLACEHOLDER. This does not prove an AI write waits for the user.
#[test]
fn placeholder_ai_write_approval() {
    assert_placeholder("ai-write-approval");
}

/// PLACEHOLDER. A size limit is not set, so this does not prove a cap.
#[test]
fn placeholder_pack_format() {
    assert_placeholder("pack-format");
}

/// PLACEHOLDER. The headless command speaks MCP. This does not prove Inspector was run.
#[test]
fn placeholder_mcp_inspector() {
    assert_placeholder("mcp-inspector");
}
