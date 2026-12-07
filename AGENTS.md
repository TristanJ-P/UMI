# UMI app

This repository is the UMI app: a free, local memory layer that carries the user's context to any AI. It is not the landing site. Do not edit the landing site repository.

Read `docs/PRINCIPLES.md` and `docs/PROJECT_LOG.md` before every task. Read `docs/CHECKS.md` before you claim a check is enforced.

## Core principles

These principles are non-negotiable. Only the project owner's own words can change them. An agent's approval is not a change.

1. **No cloud servers for memory.** Memory is stored only on the user's device. No telemetry, analytics, crash uploads or accounts. No network calls at all in the core, except ones the user turns on. All network code lives in one module; a lint rule blocks network calls anywhere else, and the test suite runs with the network blocked.

2. **Revocable by the user at any time.** Every way an app or AI reads memory goes through a grant that the user can revoke or let expire. Revoking takes effect on the very next read. Tell users plainly that revoking stops future reads but can't make an AI forget what it already read.

3. **The user approves every write.** AIs can't write to memory directly. They can only suggest additions, which the user approves or rejects.

4. **Everything is visible.** Every read by a grant goes into a local log the user can see. The log records which grant, which pack and when, never the memory content itself. There is a "revoke all" button. The user can see, edit, export and delete all their memory.

5. **Free for everyone.** Everything reaches the free tier within 30 days, with no credits or usage limits.

6. **Native, no Docker.** Use native tools for build, run and tests. It must work on Windows first.

7. **Honest copy.** Anything shown to users says only what the code really does. Don't claim privacy, legal or "off the cloud" things that aren't verified. Every user-facing string comes in English and Japanese, and the Japanese is marked for a native speaker to check.

8. **Fake data only in cloud agents and the repo.** Cloud agents never use or ask for the project owner's real memory, and nothing real is committed. Tests and demos use made-up fixtures. (The project owner's own laptop use is their business.)

## How we work

The project owner has the final say. Every spec and every commit SHA is checked. Teammates and their backups can send work and checks. They do not approve merges. An agent's approval never counts.

Spec first. One branch and one pull request per change. Keep the pull request a draft until it is checked.

Never merge, force-push, rebase or delete anything without the project owner's own words.

Read docs/PRINCIPLES.md and docs/PROJECT_LOG.md before every task. Write in plain words. Short sentences. If you use a technical word, explain it in one line.

Secrets never go in git or in chat. `.env` stays out of git. No Docker. Windows first. Fake data only.

## Where things go

- Principles: `docs/PRINCIPLES.md` and `.cursor/rules/core-principles.mdc`
- How we work: `.cursor/rules/how-we-work.mdc`
- Dated log: `docs/PROJECT_LOG.md`
- What the build really checks: `docs/CHECKS.md`
- Milestone 1 spec: `docs/specs/M1.md` (The project owner locked a Tauri desktop app, Windows first. The memory file on disk is encrypted. Linux CI does not prove Windows DPAPI.)
- The only network module: `src/network`
- Approved outbound addresses: `src/network/allowlist.txt` (none yet)
- User-facing strings: `i18n/en.json` and `i18n/ja.json`

All network code lives in `src/network`. Do not open a socket anywhere else. The allowlist is empty until the user turns a call on.

User-facing strings go in the catalogs, in English and Japanese. Set `native_speaker_check` to `pending`. A native speaker sets `checked`, and the project log says who. Do not invent that approval.

Run the tests with the network blocked:

```bash
cargo fetch --locked
./scripts/test-offline.sh
```

The memory store, the three packs, a desktop window, a local grant, and a headless MCP read path are in this repo. The window calls the library and shows the memory file it opened. The file on disk is encrypted. The raw key is not stored next to it. Linux CI proves the ciphertext and that a failed migration leaves the old file. It does not call Windows DPAPI. A tool read still needs a live grant. A headless or MCP caller may only propose a suggestion. The window can hold a suggestion with a live grant token. Approve and reject stay in the window. CI does not run MCP Inspector, so that check stays a placeholder. Do not claim the app works on Windows until someone has run it there. Linux CI does not open the window. Japanese strings are pending a native-speaker check.
