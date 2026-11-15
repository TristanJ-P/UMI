# UMI app

Local memory for one person. This is the app, not the landing site.

The rules are in `AGENTS.md` and `docs/PRINCIPLES.md`. The work log is `docs/PROJECT_LOG.md`. Milestone 1 is a Tauri desktop app for Windows. The spec is `docs/specs/M1.md`.

There is no memory store yet, and there are no packs yet. `docs/CHECKS.md` says which checks the build really enforces, and which are still placeholders.

Run the tests with the network blocked:

```bash
cargo fetch --locked
./scripts/test-offline.sh
```
