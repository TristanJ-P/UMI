<p align="center">
  <a href="docs/brand/banner.svg"><img src="docs/brand/banner.svg" alt="UMI: Universal Memory Injector. One memory, every model." width="100%"></a>
</p>

<h3 align="center">Your notes, in one encrypted file on your own computer. Any chat gets them by paste; a tool that speaks MCP gets them through a key you can revoke.</h3>

<p align="center">
  <a href="#-install">Install</a> •
  <a href="#-the-three-packs">The three packs</a> •
  <a href="#-how-it-works">How it works</a> •
  <a href="#-honest-limits">Honest limits</a> •
  <a href="#-build-from-source">Build</a> •
  <a href="docs/shots/homepage-desktop.png">Homepage</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux-2f6199?style=flat-square" alt="Windows and Linux">
  <img src="https://img.shields.io/badge/licence-AGPL--3.0--or--later-663399?style=flat-square" alt="AGPL-3.0-or-later">
  <img src="https://img.shields.io/badge/cloud-none-5a5a64?style=flat-square" alt="No cloud">
  <img src="https://img.shields.io/badge/telemetry-none-5a5a64?style=flat-square" alt="No telemetry">
</p>

> **New · December 2026.**
> - **Copy gives you the notes, not the envelope.** Copy About me, Copy About my work and Copy for every AI put the section text on the clipboard. The paste warning and the Pack, Date, version and Size header stay in the saved `.md` file, where they still make sense.
> - **A build number in the corner.** A dim `v<version>` sits in the bottom right, so you can tell one build from the next.
> - **Copy and Save, side by side.** Copy puts only the notes on the clipboard. Save writes the pack to a `.md` file, warning and header included, because a saved file has to explain itself.

UMI is a free app for your own memory. Your notes live in one encrypted file on your
computer. It builds three packs out of them, and you paste a pack into any AI chat,
or let an MCP tool read one for a short time through a key you can turn off.

No account. No cloud. No telemetry. The list of addresses the app may contact is
empty, and a test fails if that changes.

## ✨ Highlights

- **One file, encrypted.** `memory.sqlite`, encrypted on disk. On Windows the key
  comes from your sign-in, so there is no password to type. On Linux it is a key
  file beside the memory file, kept private to you.
- **Three packs, one click.** About me, About my work, and For every AI, built from
  the same notes with the same headings every time.
- **Copy, don't retype.** A pack goes onto the clipboard as plain text, ready to
  paste into any chat.
- **Revocable reads.** A tool that speaks MCP reads a pack only through a grant you
  create: a name, a scope and an expiry. Turn it off and the next read is refused.
- **Every read is logged.** The app records which grant, which pack and when. Never
  what the notes said.
- **AI writes wait for you.** An AI can only suggest an addition. Nothing enters
  your memory until you approve it in the window.
- **Yours to take away.** Export everything, back up the memory file (and on Linux
  its key file), or delete it all.

## 📦 The three packs

| Pack | Made of | For |
| --- | --- | --- |
| **About me** | notes tagged `me` | introducing you to a chat |
| **About my work** | notes tagged `work` | briefing a tool on your project |
| **For every AI** | both, About me first | a fresh chat with no setup |

A pack is text:

```text
## About me

I am going to a business convention about AI engineering in Japan.

## About my work

I am building an app that gives every AI the same memory of me.
```

That is the whole of what Copy puts on your clipboard: the headings and the notes.
No warnings, no header, nothing to delete before you paste.

## 📥 Install

UMI comes as one file. You do not need Rust to run it, and you do not build it
yourself.

**Windows (first).** Download the one UMI `.exe` from
<https://universalmemoryinjector.com/download>. This code repository is private, so
there is no download page on GitHub.

1. Check the file against the SHA-256 on the download page:
   `certutil -hashfile <file> SHA256`.
2. The file is not code-signed, so Windows SmartScreen may say *"Windows protected
   your PC"*. That is normal for an unsigned file. Run it only if you got it from
   the site and the checksum matches.
3. Double-click it. Your memory is `%LOCALAPPDATA%\UMI\memory.sqlite`, encrypted on
   disk, unlocked by your Windows sign-in.

**Linux.** Download `UMI_<version>_linux.zip`, unpack it, and run
`./install-linux.sh`. It puts UMI in your applications menu, needs no root, and
replaces an older copy in place. Your memory lives in `$XDG_DATA_HOME/UMI/`
(usually `~/.local/share/UMI/`), with `memory.sqlite.key` beside it.

<details>
<summary>Linux AppImage notes, and how to remove it</summary>

The AppImage needs FUSE 2. Many current distros do not ship it, including Arch and
Omarchy. If the app does not start:

```bash
./UMI_*.AppImage --appimage-extract-and-run
```

That unpacks into a temporary folder and runs from there. The AppImage has been
smoke-tested on Debian 13 only; it has not been run on Arch or Omarchy.

To remove the app, run `./install-linux.sh --uninstall`. Your memory and its key
stay where they are.
</details>

## 🔑 First run

1. **Add a note.** Tag it `me` or `work`.
2. **Copy a pack.** Copy About me, Copy About my work, or Copy for every AI, then
   paste it where you want it.
3. **Give an MCP tool a key.** Turn on a grant with a name, a scope and an expiry. The
   app shows the one-time key once. Give the tool the key, the origin and the pack name.
4. **Turn it off when you are done.** Future reads are refused. Reads that already
   happened are not undone, and a pack already pasted can be kept.

## 🌊 How it works

```text
  your notes ──► memory.sqlite (encrypted, on your disk)
                        │
                        ├── About me ──────┐
                        ├── About my work ─┼──► Copy ──► paste into any chat
                        └── For every AI ──┘
                        │
                        └── grant (name, scope, expiry) ──► an AI reads one pack
                                     │
                                     └── every read is logged: grant, pack, time
```

Two ways out, and only two. You copy text and paste it yourself, or you hand an MCP
tool a temporary key. There is no third path, and no cloud server in the middle.

## 🛟 Back up your memory

Back up the memory file, and on Linux its key file with it. Losing the key means the
notes cannot be opened.

- **Windows:** back up the memory file. Its key is inside it.
- **Linux:** back up `memory.sqlite` *and* `memory.sqlite.key`. The memory file alone
  does not open.
- The **Back up memory** button copies them into a dated folder under
  `~/UMI backups/`. If the key is missing or unreadable, the backup refuses and
  writes nothing.
- **Export everything** writes your notes as readable text, for portability.

## 🧭 Honest limits

- No cloud, no account, no telemetry. The approved address list is empty.
- An encrypted file from the older build, which kept its key for one session only, is
  refused and left untouched. A plain SQLite file from the very first build is migrated
  when it is opened.
- Deleting an item removes the row. It does not wipe old bytes from the disk.
- A pasted pack can be kept by whoever receives it. UMI cannot revoke a pasted pack.
- Revoking a grant stops future reads. It cannot make an AI forget what it already
  read.
- CI builds and tests the code on Linux and Windows, but it does not open or draw the
  desktop window. A person must run the real window before anyone says it works
  there.
- Japanese text is pending a native-speaker check.
- No pack size limit is set yet.

## 🔧 Build from source

For developers. A normal user installs the file above and never needs this.

<details>
<summary>Windows and Linux builds</summary>

You need Rust 1.90.0 (see `rust-toolchain.toml`). The first build downloads crates;
that download belongs to the build, not to the app.

**Windows:** install Rust 1.90.0 and the Microsoft C++ build tools with the
"Desktop development with C++" workload, clone this private repository, then from
`window/`:

```bash
cargo fetch --locked
cargo run
```

**Linux:** install Rust 1.90.0 and the window packages (Ubuntu names):

```bash
sudo apt-get install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf libgtk-3-dev
```

Then, from `window/`: `cargo fetch --locked` and `cargo run`.

**Checks**

```bash
./scripts/test-offline.sh        # the test suite, network blocked
./scripts/test-install-linux.sh  # the installer, on a throwaway home folder
```

**The Linux AppImage**

```bash
./scripts/build-linux-appimage.sh
```

Build it on `ubuntu-22.04`. The AppImage does not bundle glibc, so one built on a
newer Ubuntu will not start on older desktops. It needs no Docker.
</details>

## 🤖 For AI agents

Read `AGENTS.md`, `docs/PRINCIPLES.md` and `docs/CHECKS.md` before doing work.

- No network calls in the core. All network code lives in `src/network`, and the
  approved address list is empty.
- The user approves every write. An AI can only suggest.
- One branch and one pull request per change.
- Never merge, force-push, rebase or delete without Tristan's own words.
- Secrets never go in git or in chat.

## 📄 Licence

**AGPL-3.0-or-later**

[GNU Affero General Public License, version 3 or later](LICENSE).

Copyright (c) 2026 Tristan Jenner-Parson.

The full licence text is in [LICENSE](LICENSE).

## What is not proven yet

- The real window has not been drawn on Windows in CI. DPAPI was poked on one
  Windows machine in November 2026.
- MCP Inspector is not run in CI.
- The backup folder path comes from the source, not from a run.
