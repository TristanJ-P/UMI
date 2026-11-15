# Project log

This is the dated log of what changed. Read it before a task. Write in plain words.

## 2026-11-15

The rules now live in the repo: `AGENTS.md`, `.cursor/rules/`, `docs/PRINCIPLES.md`, and this log. The eight principles are in force. Only Tristan's own words can change them.

No product code was added. There is no memory store and no pack generator. The crate is a place for the checks to live. `src/network` is the only module allowed to open a socket, and it does not call out. The approved address list is empty. The English and Japanese string catalogs are empty.

CI runs on Linux. The test script puts the suite inside a network namespace and fails if that namespace does not actually block the probe. Clippy fails the build if socket types are used outside `src/network`. A scan fails the build for address literals, an unspecified bind, a user-facing sentence with no catalog entry, a missing Japanese string, and a short list of secret patterns.

These checks are real today: network calls outside the network module, the approved address list, the blocked-network test run, Japanese strings, and secrets staying out of git.

These checks are placeholders: grant expiry, revoke, scope, listening only on 127.0.0.1, the Origin header, a token on every request, AI write approval, token hashes, the read log, pack format, and MCP Inspector. A placeholder does not prove the rule. The detail is in `docs/CHECKS.md`.

`docs/specs/M1.md` is the spec for the store and the three packs. It recommends a command-line tool first, with a desktop window later so revoke-all can be a real button when grants exist. Tristan has not chosen. This change does not decide it.

The checks were run here on Linux. Windows was not run. MCP Inspector was not run, because there is no server. No Japanese product copy was written, so a native speaker had nothing to check.

This change is a draft pull request. It is not merged.
