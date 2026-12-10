<p align="center">
  <a href="docs/brand/banner.svg"><img src="docs/brand/banner.svg" alt="UMI: Universal Memory Injector. One memory, every model." width="100%"></a>
</p>

<p align="center">
  <strong>English</strong> · <a href="README.ja.md"><strong>日本語 (Japanese)</strong></a>
</p>

<h3 align="center">Tired of telling every AI who you are? Write it once, paste it into any chat, or let a tool read it over MCP when you want.</h3>

<p align="center">
  <a href="#-install">Install</a> •
  <a href="#-the-three-packs">The three packs</a> •
  <a href="#-how-it-works">How it works</a> •
  <a href="#-honest-limits">Honest limits</a> •
  <a href="#-build-from-source">Build</a> •
  <a href="docs/shots/homepage-desktop.png">Homepage</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-2f6199?style=flat-square" alt="Windows, Linux, and macOS">
  <img src="https://img.shields.io/badge/licence-AGPL--3.0--or--later-663399?style=flat-square" alt="AGPL-3.0-or-later">
  <img src="https://img.shields.io/badge/cloud-none-5a5a64?style=flat-square" alt="No cloud">
  <img src="https://img.shields.io/badge/telemetry-none-5a5a64?style=flat-square" alt="No telemetry">
</p>

UMI is a free app for your own memory. It runs on **Windows**, **Linux**, and **macOS**.
Your notes stay in one locked file on your
computer. It turns them into three packs, so you can give any AI the context it needs
without retyping it, or let a compatible AI tool read a pack over MCP, through a key
you can switch off.

No account. No cloud. No telemetry. The list of addresses the app may contact is
empty, and a test fails if that changes.

Here is the whole of what Copy puts on your clipboard. Your notes stay in the app;
this is what you paste:

```text
## About me

I am going to a business convention about AI engineering in Japan.

## About my work

I am building an app that gives every AI the same memory of me.
```

No header, no warning, nothing to delete before you paste.

## ✨ Highlights

- **One file, encrypted.** `memory.sqlite`, encrypted on disk. On Windows the key
  comes from your sign-in, so there is no password to type. On Linux and macOS it is a key
  file beside the memory file, kept private to you.
- **Three packs, one click.** About me, About my work, and For every AI, built from
  the same notes with the same headings every time.
- **Copy, don't retype.** A pack goes onto the clipboard as plain text, ready to
  paste into any chat.
- **Revocable reads.** A compatible AI tool reads a pack only through a grant you
  create: a name, a scope and an expiry. Turn it off and the next read is refused.
- **Every read is logged.** The app records which grant, which pack and when. Never
  what the notes said.
- **AI writes wait for you.** An AI can only suggest an addition. Nothing enters
  your memory until you approve it in the window.
- **Yours to take away.** Export everything, back up the memory file (and on Linux and macOS
  its key file), or delete it all.

## 📦 The three packs

| Pack | Made of | For |
| --- | --- | --- |
| **About me** | notes tagged `me` | introducing you to a chat |
| **About my work** | notes tagged `work` | briefing a tool on your project |
| **For every AI** | both, About me first | a fresh chat with no setup |

Each pack is text: the section heading and the notes in that section.

## 📥 Install

UMI comes as one file. You do not need Rust to run it, and you do not build it
yourself.

**Windows.** Download the one UMI `.exe` from
<https://universalmemoryinjector.com/download>. To build it yourself, clone this
repository.

1. Check the file against the SHA-256 on the download page:
   `certutil -hashfile <file> SHA256`.
2. UMI is a one-person project, and the Windows build is not code-signed yet, so
   Windows may show *"Windows protected your PC"*. That is expected. Check the
   fingerprint against the download page, then choose "More info" and "Run anyway"
   only if it matches.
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

**macOS.** Download `UMI_<version>_macos.zip` from
<https://universalmemoryinjector.com/download> or from the GitHub Releases page. It is one
app for Apple Silicon and Intel Macs, on macOS 11 or newer.

1. Check the file: `shasum -a 256 UMI_<version>_macos.zip`. Compare it with the
   `.sha256` file next to it, or with the SHA-256 on the download page.
2. Unzip it, then drag `UMI.app` into `Applications`.
3. The first time you open it, macOS blocks it. UMI is ad hoc signed and not notarized
   by Apple yet. Close the message, open **System Settings → Privacy & Security**,
   scroll down, and press **Open Anyway**. On macOS 14 or older, right-click → Open
   also works. `READ ME FIRST.txt` in the zip has the same steps, plus a Terminal
   command.
4. Your memory is `~/Library/Application Support/UMI/memory.sqlite`, with
   `memory.sqlite.key` beside it.

The Mac build is a preview. It has been tested on GitHub's test Macs, not yet on many
real ones.

> **New · December 2026.**
> - **Copy gives you the notes, not the envelope.** Copy About me, Copy About my work and Copy for every AI put the section text on the clipboard. The paste warning and the Pack, Date, version and Size header stay in the saved `.md` file, where they still make sense.
> - **A build number in the corner.** A dim `v<version>` sits in the bottom right, so you can tell one build from the next.
> - **Copy and Save, side by side.** Copy puts only the notes on the clipboard. Save writes the pack to a `.md` file, warning and header included, because a saved file has to explain itself.

## 🔑 First run

1. **Add a note.** Tag it `me` or `work`.
2. **Copy a pack.** Copy About me, Copy About my work, or Copy for every AI, then
   paste it where you want it.
3. **Give a compatible tool a key.** Turn on a grant with a name, a scope and an expiry. The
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

Two ways out, and only two. You copy text and paste it yourself, or you hand a
compatible AI tool a temporary key. There is no third path, and no cloud server in the
middle. (MCP is the open protocol those tools use.)

## 🛟 Back up your memory

Back up the memory file, and on Linux and macOS its key file with it. Losing the key
means the notes cannot be opened.

- **Windows:** back up the memory file. Its key is inside it.
- **Linux:** back up `memory.sqlite` *and* `memory.sqlite.key`. The memory file alone
  does not open.
- **macOS:** back up `memory.sqlite` *and* `memory.sqlite.key` from
  `~/Library/Application Support/UMI/`. The memory file alone does not open.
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
- CI builds and tests the code on Windows, Linux and macOS (Apple Silicon and Intel),
  and the release smoke check opens the real window on Windows and Linux and takes a
  screenshot. On Macs it takes a screenshot too, but a runner has nobody at the screen,
  so that proves little. What none of this can prove is SmartScreen or Gatekeeper, or
  that the file runs on a particular person's machine. The Mac app is not notarized by Apple yet, so
  macOS blocks it on first launch until you allow it.
- Japanese text is pending a native-speaker check.
- No pack size limit is set yet.

## 🔧 Build from source

For developers. A normal user installs the file above and never needs this.

<details>
<summary>Windows, Linux, and macOS builds</summary>

You need Rust 1.90.0 (see `rust-toolchain.toml`). The first build downloads crates;
that download belongs to the build, not to the app.

**Windows:** install Rust 1.90.0 and the Microsoft C++ build tools with the
"Desktop development with C++" workload, clone this repository, then from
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

**macOS**

Build the app on a Mac with the Xcode command line tools:

```bash
./scripts/build-macos-app.sh
```

It builds Apple Silicon and Intel slices, joins them into one universal app with
`lipo`, signs it ad hoc, and writes `UMI_<version>_macos.zip` and its `.sha256` under
`window/target/macos-release/`. The `.github/workflows/macos.yml` workflow runs the
same script on GitHub's Mac runners.
</details>

## 🤖 For AI agents

Read `AGENTS.md`, `docs/PRINCIPLES.md` and `docs/CHECKS.md` before doing work.

- No network calls in the core. All network code lives in `src/network`, and the
  approved address list is empty.
- The user approves every write. An AI can only suggest.
- One branch and one pull request per change.
- Never merge, force-push, rebase or delete without the project owner's own words.
- Secrets never go in git or in chat.

## 📄 Licence

**[AGPL-3.0-or-later](LICENSE)**

This is free software: you can use it, share it and change it. If you run a changed
version for other people over a network, you share your changes too.

Copyright (c) 2026 Tristan Jenner-Parson.

## What is not proven yet

- The real window has not been drawn on Windows in CI. DPAPI was poked on one
  Windows machine in November 2026.
- The official inspector client is not run in CI.
- The backup folder path comes from the source, not from a run.

## A note on attribution

Until December 2026, I built this repository by working with AI agents. Two of
those agents were called Zeldris and Backup Zeldris. They are agent names, not
people.

In December 2026, two commits carried the address
`zeldris@users.noreply.github.com`. That address belongs to an unrelated GitHub
user who happens to use the same name. GitHub credited him with two commits he
had nothing to do with. He has never contributed to UMI. He has never had access
to this repository. I'm sorry about that.

On 7 December 2026, I rewrote the history. Every commit on every branch and tag
now carries my name and address. Commits the agents made before the rewrite now
carry an `Agent: Cursor Agent` line instead of a person's name. Some of their
original messages also carry their own co-author lines, left as they were
written. No file contents changed in the rewrite. The only content change was
this note.

The old commits still exist in the repository's pull-request history. The
rewrite removed them from the branches and tags, not from the repository. Some
older branches and tags still contain earlier versions of these files, including
an old contact address that has since been removed from the current files.
