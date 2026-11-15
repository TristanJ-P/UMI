# UMI app

Local memory for one person. This is the app, not the landing site.

The rules are in `AGENTS.md` and `docs/PRINCIPLES.md`. The work log is `docs/PROJECT_LOG.md`. Milestone 1 is a Tauri desktop app for Windows. The spec is `docs/specs/M1.md`.

The library keeps memory in one ordinary SQLite file (a small database in one file on the computer) and builds three packs: About Me, About my work, and Both. The window is not built yet. The file is not encrypted. `docs/CHECKS.md` says which checks the build really enforces, and which are still placeholders.

Run the tests with the network blocked:

```bash
cargo fetch --locked
./scripts/test-offline.sh
```
