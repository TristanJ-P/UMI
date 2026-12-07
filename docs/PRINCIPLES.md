# Principles

These are the core principles for the UMI app. They are in force. These principles are non-negotiable. Only the project owner's own words can change them. An agent's approval is not a change.

1. **No cloud servers for memory.** Memory is stored only on the user's device. No telemetry, analytics, crash uploads or accounts. No network calls at all in the core, except ones the user turns on. All network code lives in one module; a lint rule blocks network calls anywhere else, and the test suite runs with the network blocked.

2. **Revocable by the user at any time.** Every way an app or AI reads memory goes through a grant that the user can revoke or let expire. Revoking takes effect on the very next read. Tell users plainly that revoking stops future reads but can't make an AI forget what it already read.

3. **The user approves every write.** AIs can't write to memory directly. They can only suggest additions, which the user approves or rejects.

4. **Everything is visible.** Every read by a grant goes into a local log the user can see. The log records which grant, which pack and when, never the memory content itself. There is a "revoke all" button. The user can see, edit, export and delete all their memory.

5. **Free for everyone.** Everything reaches the free tier within 30 days, with no credits or usage limits.

6. **Native, no Docker.** Use native tools for build, run and tests. It must work on Windows first.

7. **Honest copy.** Anything shown to users says only what the code really does. Don't claim privacy, legal or "off the cloud" things that aren't verified. Every user-facing string comes in English and Japanese, and the Japanese is marked for a native speaker to check.

8. **Fake data only in cloud agents and the repo.** Cloud agents never use or ask for the project owner's real memory, and nothing real is committed. Tests and demos use made-up fixtures. (The project owner's own laptop use is their business.)

How we work is in `AGENTS.md`. What the build actually checks today is in `docs/CHECKS.md`.
