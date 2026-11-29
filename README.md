# UMI

Your memory, on your computer. One encrypted file, and when an AI reads a pack it uses a key you can revoke.

## What it is

UMI is a free app for your own memory. Your notes live in one encrypted file on your computer. An AI reads them only through a temporary key you can revoke.

## What it does

- Keeps your notes in one encrypted file on your computer.
- Builds three packs from them: About me, About my work, and Both.
- Lets you copy a pack and paste it into any AI chat.
- Lets an AI read one pack for a short time through a temporary key you can turn off.
- Opening UMI again brings the same window forward; only one copy can hold the memory file.

## Install

UMI comes as one file. You do not need Rust to run it, and you do not build it yourself.

Windows (first):

1. Download `UMI_<version>_x64-setup.exe` from https://universalmemoryinjector.com/download. The public Windows file is given out from that site. This code repository is private, so there is no public download page on GitHub.
2. Check the file before you run it. The download page gives a SHA-256 checksum. Compare it with the file you saved. On Windows, open a terminal and run `certutil -hashfile UMI_<version>_x64-setup.exe SHA256`.
3. The file is not code-signed. Windows SmartScreen may say "Windows protected your PC". That warning is normal for an unsigned file. Run the file only if you got it from the site and the checksum matches.
4. Double-click the installer. It installs UMI for your Windows account only, so it needs no administrator. The program goes in `%LOCALAPPDATA%\Programs\UMI`, and the Start menu gets a UMI entry.
5. A newer installer replaces the older UMI in the same folder. Your memory is in `%LOCALAPPDATA%\UMI\memory.sqlite` and the installer never writes there. Windows unlocks its key from your sign-in, so you type no password.
6. If you would rather not use an installer, the loose `umi-window-<version>.exe` is still on the release page. It is one file with no setup.

Windows 11 already includes WebView2, the part that draws the window.

Linux:

1. Download `UMI_<version>_linux.zip` and unpack it. It holds the AppImage, `install-linux.sh` and the icon.
2. Run `./install-linux.sh`. It puts UMI in your applications menu. It needs no root and no system packages.
3. The first time, it installs to `~/.local/bin/umi`. After that, it replaces the file your menu already opens, so a newer version takes the old one's place.
4. Running the installer never touches your memory. It lives in `$XDG_DATA_HOME/UMI/memory.sqlite` (usually `~/.local/share/UMI/`), with `memory.sqlite.key` beside it.

To remove the app, run `./install-linux.sh --uninstall`. Your memory and its key stay where they are.

### Linux AppImage notes

The AppImage needs FUSE 2 to start. Many current distros may not ship FUSE 2 by default, including Arch and Omarchy (which is Arch-based). If the app does not start, use the fallback:

```bash
./UMI_*.AppImage --appimage-extract-and-run
```

That fallback unpacks the AppImage into a temporary folder and runs it, so FUSE 2 is not needed. The AppImage was only smoke-tested on Debian 13 so far. It has not been run on Arch or Omarchy.

## First run

1. Add a note. Tag it "me" or "work".
2. Copy a pack: click Copy About me, Copy About my work, or Copy Both, then paste it where you want.
3. Give an AI a key: turn on a grant with a name, a scope (which pack), and an expiry. The app shows a one-time key once. Copy it, then give it to the AI with the origin and pack name.
4. Revoke it: click Turn off. Future reads are refused. Reads that already happened are not undone.

## Back up your memory

Back up both files together. Losing the key file means the notes cannot be opened.

- On Windows, back up the memory file. Its key is inside it.
- On Linux, back up both files: `memory.sqlite` and `memory.sqlite.key`. The memory file alone does not open.
- The "Back up memory" button copies both files (on Linux) or the memory file (on Windows) into a dated folder under `~/UMI backups/`.
- If the key file is missing or unreadable, the backup refuses and writes nothing.

## Honest limits

- No cloud, no account, no telemetry. The approved address list is empty.
- An encrypted file from the older build that kept its key only for one session is refused and left untouched. A plain SQLite file from the very first build is migrated when it is opened.
- CI builds and tests the code on Linux and Windows, but it does not open or draw the desktop window. A person must run the real window on Windows before anyone says it works there. The Windows installer is built on a Windows runner in CI; it has not been installed on a real Windows PC yet.
- Japanese text is pending a native-speaker check.
- Deleting an item removes the row. It does not wipe old bytes on disk.
- A pasted pack can be kept by whoever receives it. UMI cannot revoke a pasted pack.

## Build from source

For developers only. A normal user installs with the one file above and does not need this section or Rust.

You need Rust 1.90.0 (see `rust-toolchain.toml`). The first build downloads Rust crates. That download is for the build, not a call the app makes.

Windows:

1. Install Rust 1.90.0 and the Microsoft C++ build tools (the "Desktop development with C++" workload).
2. Clone this private repository.
3. From the `window` folder, run `cargo fetch --locked`, then `cargo run`.
4. The memory file is `%LOCALAPPDATA%\UMI\memory.sqlite`.

Linux:

1. Install Rust 1.90.0.
2. Install the system packages the window build needs (Ubuntu package names):
   ```bash
   sudo apt-get install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf libgtk-3-dev
   ```
   CI installs the first four on Ubuntu. `libgtk-3-dev` is needed to build the window and also comes in as a dependency of `libwebkit2gtk-4.1-dev`.
3. Clone this private repository.
4. From the `window` folder, run `cargo fetch --locked`, then `cargo run`.
5. The app creates two files under `$XDG_DATA_HOME/UMI/`, or `$HOME/.local/share/UMI/` if that is unset: `memory.sqlite` and `memory.sqlite.key`. Keep both files together.

### Build the Linux AppImage

The script `scripts/build-linux-appimage.sh` builds one Linux AppImage with the Tauri 2 CLI (`cargo tauri build`). It does not use Docker. It installs nothing except the Tauri 2 CLI, and only when that is missing or is not version 2. It needs the Ubuntu packages listed above, plus `dpkg-dev` (which supplies `dpkg-architecture`, needed by the bundler's GTK plugin), Rust 1.90.0, and network the first time the bundler downloads its helpers.

```bash
./scripts/build-linux-appimage.sh
```

The file lands at `window/target/release/bundle/appimage/UMI_0.1.1_amd64.AppImage`. That folder is gitignored.

Build the release AppImage on `ubuntu-22.04`. The AppImage does not bundle glibc, so one built on Ubuntu 24.04 or newer will not start on older desktops. A build on another Linux computer is a smoke test only.

The bundler's strip step can fail on newer distros. The script retries once with `NO_STRIP=true`.

Checks:

- Run `cargo fetch --locked`, then `./scripts/test-offline.sh` from the repo root. That script runs the tests with the network blocked. Plain `cargo test` needs the probe port that the script sets.
- Run `./scripts/test-install-linux.sh` to test the installer on a throwaway home folder. It never reads or writes the real home folder.
- Library tests use a temp file, not a real person's home folder.
- CI builds the library, the encryption crate (`umi-seal`), and the window on Linux and Windows.

## For AI agents

Read `AGENTS.md`, `docs/PRINCIPLES.md`, and `docs/CHECKS.md` before doing work.

Rules:

- No network calls in the core. All network code lives in `src/network`, and the approved address list is empty.
- The user approves every write. An AI can only suggest additions.
- One branch and one pull request per change.
- Never merge, force-push, rebase, or delete without Tristan's own words.
- Secrets never go in git or chat.

## Licence

Licensed under the PolyForm Noncommercial License 1.0.0. Noncommercial use is allowed.

Commercial use needs a separate licence from Tristan Jenner-Parson: tjparson1000@gmail.com.

## What is not proven yet

- The real window has not been drawn on Windows in CI. DPAPI was poked on one Windows machine in November 2026.
- MCP Inspector is not run in CI.
- No pack size limit is set.
- The backup folder path comes from the source, not from a run.
