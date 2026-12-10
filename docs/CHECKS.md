# Checks

Real means the build fails today if the rule is broken. Placeholder means the test does not prove the rule. A placeholder keeps the gap on the list so it cannot disappear quietly. Do not describe a placeholder as done.

The machine-readable list is `ci/checks.toml`. This page is the one to read.

## How to run

```bash
cargo fetch --locked
./scripts/test-offline.sh
```

`cargo fetch` downloads crates that are already locked. The tests themselves run with the network blocked. Plain `cargo test` is not enough.

Formatting (`cargo fmt`) also runs in CI. That keeps Rust layout stable. It is not one of the safety checks below.

## network-outside-module

Status: real

Clippy denies `std::net` socket types and the methods that open them, outside `src/network`. The only `allow` for that lint is in `src/network/mod.rs`. Unsafe code is forbidden in this crate, so our own code cannot call a raw system socket either. A scan also rejects known network crates in `Cargo.toml`, and known network paths in product code outside that module.

`#[cfg(test)]` code is skipped by the source scan so test text is not treated as product copy. Clippy still lints those tests. The network module's own test is the one place a socket is allowed, and that socket is the offline probe.

## approved-addresses

Status: real

`src/network/allowlist.txt` has no addresses. The user has not turned on an outbound call. A URL or IP written as a literal fails the build. Inside the network module, a literal would have to be on the list. `0.0.0.0`, `Ipv4Addr::UNSPECIFIED`, and `Ipv4Addr::new(0, 0, 0, 0)` fail even if someone adds them to the list. An address outside the network module fails even if it is on the list.

## tests-network-blocked

Status: real

`scripts/test-offline.sh` opens a listener on 127.0.0.1, proves this computer can reach it, then runs `cargo test` inside a Linux network namespace. The probe in `src/network` must fail with "network unreachable". If the namespace did not work, the probe connects and the build fails. A mere "connection refused" does not pass: that only means nothing was listening. If `unshare` cannot open a namespace, the script stops and does not run the tests on the open network. Setting the probe variables by hand is not the suite. Linux CI runs the script.

This is a Linux network namespace. It is not a Windows firewall test. On Windows the same test prints `not proven on this OS` and passes without claiming the block. That keeps `cargo test` honest on Windows CI. On macOS, as on Windows, the probe prints `not proven on this OS`.

## japanese-strings

Status: real

`i18n/en.json` and `i18n/ja.json` are the only home for user-facing copy. Keys must match. Japanese text must be non-empty and carry `native_speaker_check` set to `pending` or `checked`. The catalogs hold the pack strings. Japanese stays `pending` until a native speaker checks it.

The same test rejects a sentence, a capitalised label, or Japanese text written as a Rust string in non-test product code, including strings hidden inside macros. A `#[cfg(test)]` module is skipped here. Clippy still covers it for sockets.

The build can see the native-speaker mark. It cannot tell whether a native speaker really looked. Leave the mark as `pending` unless a native speaker checked it, and say who in `docs/PROJECT_LOG.md`.

## secrets-not-in-git

Status: real

`.env` and `.env.*` are gitignored. The tree is scanned for a short list of obvious private-key and token patterns. This is not a full secret review. The window icon in `window/icons` is a picture, not text, and the scan skips that folder.

## grant-expiry

Status: real

An expired grant is refused on the next read. That refused read is not added to the log.

## grant-revoke

Status: real

A revoked grant is refused on the next read. Revoke all does the same for every grant that is still on. Revoking stops future reads. It cannot make an AI forget what it already read. This test proves the refusal. It does not prove what an outside AI remembers.

## scope-no-leak

Status: real

A Work grant cannot read Me or Both. A Work grant can read Work. The log of that read does not contain the memory text.

## bind-loopback

Status: real

The read server binds 127.0.0.1 only. The test reads the bound address. It does not bind every interface, and it does not add an outbound allowlist entry. The offline suite blocks every connect, including a connect to that listener, so the Origin and token fixtures call the same decision function the listener writes back. CI compiles the window but does not start it or open WebView2.

## origin-check

Status: real

A read whose Origin header is not the catalog value is refused. Origin is the site label on the request. The refused read is not added to the log, and the memory text is not returned.

## token-on-every-request

Status: real

A read with no token, or the wrong token, is refused. The refused read is not added to the log. The stdio path uses the same check.

## ai-write-approval

Status: real

An AI suggestion is not a memory item. Holding one does not add it to memory, does not put it in a pack, and does not put it in an export. The user approves or rejects it in the window. Approve adds the item and removes the suggestion. A second approve of the same suggestion adds nothing. Reject removes the suggestion and leaves memory unchanged. Approving a missing suggestion adds nothing. A headless or MCP propose lands only in the suggestions table. The window can hold a suggestion with a live grant token on that same path. A revoked, expired, wrong, or out-of-scope token adds nothing. Items stay unchanged until a window approve. MCP cannot approve, reject, or write an item. The test also checks that the window source paints the suggestion apart from the item list, sends a grant propose only from the propose control, and sends an approve only from the approve button. Linux CI does not open the window. This test does not prove a person clicked that button on Windows. It does not prove Windows DPAPI.

## token-hash

Status: real

The grant token is shown once. The database stores a hash of it. A hash is a one-way fingerprint. The test checks that the token text is not in the snapshot and not in the database file. A different token is refused.

## read-log

Status: real

A read by a grant goes into a local log the user can see. The log records which grant, which pack, and when. It does not record the memory content.

## pack-format

Status: placeholder

The library builds the three packs. Tests check the sections, the header, the size count, and the line endings. A size limit is not set, so this placeholder does not prove a cap. See `docs/specs/M1.md`.

## mcp-inspector

Status: placeholder

MCP Inspector is the official test client for a local MCP server. MCP (Model Context Protocol) is the JSON-RPC conversation a desktop client uses to call a local tool. The headless command speaks that conversation on stdio and on 127.0.0.1. A tool read still needs a live grant, the Origin, and the token. This placeholder does not prove Inspector was run in CI. CI does not run Inspector. A separate Windows poke on 16 Nov 2026 ran Inspector CLI locally (see `docs/PROJECT_LOG.md`); that does not change this placeholder.

## Known gaps

These are real limits of the checks above. They are not extra guarantees.

- An address built by joining strings, or written as a list of numbers such as `[0, 0, 0, 0]`, is not seen by the address scan.
- A one-word lowercase label with no punctuation is not treated as a user-facing sentence. Put UI copy in the catalogs anyway.
- Comments are not treated as network calls.
- A dependency whose name is not on the denylist could still make a network call. `windows-sys` is one of those names, because the same crate can also set the Windows console to UTF-8. Unsafe is forbidden in our crate, which blocks a hand-written socket, not a safe wrapper we have not named.
- The secret scan looks for a short list of patterns only.
- The native-speaker field does not prove a person checked the Japanese.
- Placeholders do not prove a pack size cap, or that MCP Inspector was run. Library tests check grant expiry, revoke, scope, the read log, the loopback bind, Origin, the token, the token hash, and that a suggestion is not memory until the user approves it. An MCP propose lands only in suggestions, and MCP cannot approve, reject, or write an item. The window can hold a suggestion with a live grant token. Approve adds that item once. Reject adds nothing. A second approve adds nothing. They also speak the MCP tool messages. A size limit is not set. CI does not run Inspector. Linux CI does not start the window process.
- The offline suite uses a Linux network namespace. Windows CI runs the other library tests and builds the three parts; the network-blocked probe says not proven on this OS there. macOS runs the library tests without the network-blocked probe, so macOS CI does not prove the network block.
- Linux and Windows CI both compile the library, the encryption crate, and the window. Neither opens the desktop window or uses WebView2 to draw. Library tests prove the store and pack calls the window makes, on a temporary file. They do not prove the window draws on Windows.
- Linux CI seals the memory file with AES-GCM, a standard cipher. It checks that the file does not start with the SQLite header, that a fixture sentence and the raw key are absent, that reopen takes no password, and that a failed migration leaves the old file. Windows CI builds the encryption crate and runs the library tests, so the Windows DPAPI wrap path compiles and the store reopen path runs there. A separate Windows poke on 16 Nov 2026 also ran that path locally (see `docs/PROJECT_LOG.md` and `cargo run --example dpapi_windows_poke`). The Linux key lives in the kernel until restart. This CI does not prove the key is still there after a restart.
