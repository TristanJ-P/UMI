# Project log

This is the dated log of what changed. Read it before a task. Write in plain words.

## 2026-11-18, desk strip lock + text viewer

A live check after look-plan: desktop Packs strip width locked at 22rem so pack text no longer reflows on resize the way the top-right controls stay put; topbar Text viewer / Show packs button shifts the strip aside for a memory-only text view (preference umi-strip). PRINCIPLES.md / M1.md / CHECKS.md untouched. New EN/JA strings pending native-speaker.

## 2026-11-18, desk look-plan P1

Original look/UX plan on main `27437fd`: Add form moved above the list with a first-run intro; Packs sit first below 960px and sticky on the right at desktop; Copy confirmation uses the copied popup; grant panel order is create → one-time key → list, with Advanced fold for MCP jargon and propose; pack paste lines follow grant scope; focus-visible, item overflow-wrap, and unlock failures disable edit/pack/delete with one error banner. Review extras: suggestion badge fold, pack item counts, quiet Edit/Delete, honest clipboard-history copy text. PRINCIPLES.md / M1.md / CHECKS.md untouched. New EN/JA strings pending native-speaker.

## 2026-11-18, desk five-polish check

A live check after quiet desk: (1) pack preview follows `umi-lang` so EN hides the Japanese paste-warning line on the desk (clipboard/file packs stay bilingual per charter); (2) Edit opens that item’s own fields in place, not the Add form below; (3) Copied popup hides after 10 seconds; (4) tags read About me / About my work (JA 私について / 自分の仕事について, pending native-speaker); (5) topbar uses the landing WaveKanjiLogo ink mark (`window/ui/logo.js`) beside the UMI wordmark, local Shippori only, no wave texture, no https. PRINCIPLES.md / M1.md / CHECKS.md untouched.

## 2026-11-18, desk quiet locale 9/10 pass

Desktop chrome now shows one locale at a time with a compact EN/JP toggle that persists as `umi-lang` (saved preference, else browser `ja*` → Japanese, else English). Help walls, path/file notes, pack notes, and MCP explainers sit behind collapsed “How this works” / section details. Grants and the grant log start collapsed; Packs stay primary with Copy first and Download quiet. Look C foam Memory + dark umi strip kept; local Manrope/Shippori woff2 only; no wave physics; no https fonts. New EN/JA strings: `how_this_works`, `mcp_help`, `packs_help`, `suggest_help`, `suggest_compose`, `status_ready_dpapi`, `status_ready_session` (JA pending native-speaker). PRINCIPLES.md / M1.md / CHECKS.md untouched.

## 2026-11-17, look C desk paint

Desktop window look C: foam Memory editor canvas plus a dark umi pack/grant/copy strip. Landing tokens (umi, foam, vermilion, sumi) and Manrope body type; Shippori Mincho only on the UMI wordmark. Fonts ship as local woff2 under `window/ui/fonts` so the desk stays offline and CI-safe. No wave or marketing physics. Product paths unchanged. New EN/JA strings `memory_heading` and `packs_heading` (JA pending native-speaker).

## 2026-11-17, CI builds all three parts plus Windows

Charter CI now builds the library, the encryption crate (`umi-seal`), and the window on Linux, and adds a Windows run that does the same builds plus `cargo test`. The network-blocked probe stays Linux-only via `scripts/test-offline.sh`; on Windows that test prints `not proven on this OS` and does not fail. Product UI is unchanged. Stacked on the single-store change.

## 2026-11-17, one memory-file owner

Only one process may hold a memory file at a time. Opening takes an exclusive lock beside the file; a second open gets `in_use`. The desktop window runs the MCP read server on that same open Session, so revoke in the window sticks for MCP. The no-window `mcp` command is for when the window is closed. Tests cover second-open refuse and shared-session revoke. Clippy rework: lock open sets `truncate(false)` so contents stay, and the MCP example matches the init writeln style. Stacked on the rustfmt change. Japanese for the new and changed strings is pending a native-speaker check.

## 2026-11-17, CI formatting on example checks

`cargo fmt --check` was failing on long lines in `examples/dpapi_windows_poke.rs` and `examples/mcp_windows_poke.rs`, so Charter CI stopped at formatting and never ran lint or tests on main. Product code is unchanged. This change only wraps those lines so formatting passes.

## 2026-11-17, clipboard + grants pack path

Copy is the normal pack path. Everyday Download is demoted to Save as a file. Export all stays for intentional backup. Grants are reworded in plain language (MCP allowed). Add or Save auto-copies the matching Me or Work pack and shows a copied popup; clipboard failure stays honest. `docs/specs/M1.md` matches. Japanese for the new and changed strings is pending a native-speaker check.

## 2026-11-16

Added the PolyForm Noncommercial License 1.0.0 and a commercial side-door: noncommercial use under that licence; commercial use needed a separate deal with the project owner. `LICENSE` at the repo root; `license-file` on the three crates; README side-door line. No product code changed.

The licence moved to AGPL-3.0-or-later with 0.1.5 on 2026-12-05, so the noncommercial restriction and the commercial side-door no longer apply.

This change is a draft pull request. It is not merged.

## 2026-11-15

The rules now live in the repo: `AGENTS.md`, `.cursor/rules/`, `docs/PRINCIPLES.md`, and this log. The eight principles are in force. Only the project owner's own words can change them.

No product code was added. There is no memory store and no pack generator. The crate is a place for the checks to live. `src/network` is the only module allowed to open a socket, and it does not call out. The approved address list is empty. The English and Japanese string catalogs are empty.

CI runs on Linux. The test script puts the suite inside a network namespace and fails if that namespace does not actually block the probe. Clippy fails the build if socket types are used outside `src/network`. A scan fails the build for address literals, an unspecified bind, a user-facing sentence with no catalog entry, a missing Japanese string, and a short list of secret patterns.

These checks are real today: network calls outside the network module, the approved address list, the blocked-network test run, Japanese strings, and secrets staying out of git.

These checks are placeholders: grant expiry, revoke, scope, listening only on 127.0.0.1, the Origin header, a token on every request, AI write approval, token hashes, the read log, pack format, and MCP Inspector. A placeholder does not prove the rule. The detail is in `docs/CHECKS.md`.

The first draft of `docs/specs/M1.md` recommended a command-line tool and left the shell open. That draft is replaced by the entry below.

The checks were run here on Linux. Windows was not run. MCP Inspector was not run, because there is no server. No Japanese product copy was written, so a native speaker had nothing to check.

This change is a draft pull request. It is not merged.

## 2026-11-15, later

The project owner locked milestone 1 as a Tauri desktop app, Windows first. That is allowed by the charter: native tools, no Docker, Windows first. `docs/specs/M1.md` now describes that window, the store, and the three packs.

A command-line tool was not chosen. It has no window. Copy, download, and the later revoke-all control need a real button. A command is not a button.

Encrypting the file on disk stays after milestone 1. The milestone 1 file is ordinary SQLite, and the window must say it is not encrypted.

Still no product code. No window was built. The checks are unchanged: the same ones are real, and the same ones are placeholders. Windows was still not run.

## 2026-11-15, store and packs

The library now keeps memory in one ordinary SQLite file and builds the three packs; the paste warning is in English and in Japanese that is still pending a native-speaker check, tests use a temporary database file, the file is not encrypted, and there is no window and no AI write path.

## 2026-11-15, window

The desktop window is a thin shell that calls the existing store and pack library; Linux CI still does not open that window or use WebView2, Japanese window strings are pending a native-speaker check, and the file stays ordinary SQLite.

## 2026-11-15, export and delete all

The window can export every item to a text file and, after one confirmation, delete every row; delete removes the rows and does not wipe old bytes, Japanese for the new words is pending a native-speaker check, and the file stays ordinary SQLite.

## 2026-11-15, local grant

The window can turn on a read-only local grant, revoke it, revoke all of them, and show a read log of the grant, the pack, and the time; copy and paste of packs stay manual, Japanese for the new words is pending a native-speaker check, and there is still no MCP server.

## 2026-11-15, headless read

The same library can read a pack on stdio or on 127.0.0.1 when a live grant token and the Origin label match; revoke refuses the next read, the token is stored only as a hash, the window stays the place to grant and revoke, MCP Inspector was not run, Japanese for the new words is pending a native-speaker check, and the file stays ordinary SQLite.

## 2026-11-15, MCP tool

The headless command speaks MCP on stdio and on 127.0.0.1; a tool read still needs a live grant, the Origin, and the token, revoke refuses the next read, the Inspector check stays a placeholder, Japanese for the new words is pending a native-speaker check, and the file stays ordinary SQLite.

## 2026-11-15, Windows check notes

The window shows the memory file it opened, cargo run -- mcp uses that same path rule, the Windows icon file is already in the repo, Japanese for the new words is pending a native-speaker check, and this was not run on Windows.

## 2026-11-15, Japanese pass

Every Japanese string in the catalog was rewritten in this change so it says the same thing as the English, and the pending mark was cleared; a separate human native speaker has not signed the file, and the product name and the origin address stay the same characters in both languages because that is what they are.

## 2026-11-15, native-check review FAIL

A review failed change abcd7688e00911f3001a5830b5afd68593c1a707 because the marks said native-checked and no named human had signed; this change puts every native_speaker_check back to pending, and checked still means a named person looked and is named in this log.

## 2026-11-15, paste only

The window can copy pack text or the grant lines onto the clipboard so the user can paste them into another app; UMI does not write that app's files, the new Japanese is pending a native-speaker check, and the file stays ordinary SQLite.

## 2026-11-15, encrypted file

The memory file is now sealed on disk with AES-GCM, and the key is wrapped for the signed-in user (Windows DPAPI, or the kernel user key on Linux) with no typed password; Linux CI proves the file is ciphertext and that a failed migration leaves the old file, and it does not prove DPAPI. The new Japanese is pending a native-speaker check.

## 2026-11-15, AI write approval

An AI suggestion is held apart from memory items. The window shows it, and a memory row is added only when the user approves it. Reject adds nothing to memory. The new Japanese is pending a native-speaker check. Grants, revoke, Origin, the token, paste-only copy, and the encrypted file stay as they were.

## 2026-11-15, MCP suggest only

A headless or MCP caller can propose an addition into the suggestions table only. The window still approves or rejects it. MCP cannot write an item, approve, reject, or skip that step. The new Japanese is pending a native-speaker check. Revoke, Origin, the token, paste-only copy, and the encrypted file stay as they were.

## 2026-11-16

The window can hold a suggestion with a live grant token, and that call uses the same grant check as a headless proposal. The suggestion stays out of memory until the person approves it in the window. Approve adds the item once, a second approve adds nothing, and reject adds nothing. The headless command still cannot approve, reject, or write an item. The new Japanese is pending a native-speaker check. Revoke, paste-only copy, the encrypted file, Origin, and the token stay as they were. Linux CI does not open the window and does not prove Windows DPAPI.

## 2026-11-16, Windows plain-text backup proof

Desk and memory temp-path asserts now compare without the Windows `\\?\` prefix, and the desk path reader unescapes JSON, so export-all, pack copy/download, and the shown memory path prove on Windows; product code is unchanged. MCP library tests already pass on this machine. The offline network probe still needs the Linux script.

## 2026-11-16, Windows MCP check

On this Windows machine, `umi-window mcp` was run: stdio initialize → tools/list → read_pack with a live grant returned the pack, then after revoke the next read_pack was refused. The same grant → read_pack → revoke → refuse path was also run through MCP Inspector CLI (`npx @modelcontextprotocol/inspector --cli`) against `window/target/debug/umi-window.exe mcp`. Helper: `cargo run --example mcp_windows_poke` (Windows only; needs that built exe). Product code is unchanged. The mcp-inspector check stays a placeholder because CI does not run Inspector. The desktop window UI was not clicked in this change.

## 2026-11-16, Windows DPAPI check

On this Windows machine, the sealed memory path was checked: DPAPI protect/unprotect round-trip, store seal writes a file that starts with `UMIENC1` and wrap id 1, the fixture sentence is absent from the file bytes, and reopen with no typed password returns that sentence. Helper: `cargo run --example dpapi_windows_poke` (Windows only). Product code is unchanged. Linux CI still does not call DPAPI and still does not prove it. The desktop window UI was not clicked in this change.

## 2026-11-27, Linux AppImage

The window now picks its memory file on Linux as well as Windows: `UMI_MEMORY_FILE` still wins, then `$XDG_DATA_HOME/UMI/memory.sqlite`, then `$HOME/.local/share/UMI/memory.sqlite`; Windows still uses `%LOCALAPPDATA%\UMI\memory.sqlite`. Bundling is on with the AppImage target, so a Linux user can run the app without a terminal and without naming a file. The `no_data_dir` message no longer says Windows: "The memory data folder was not found, so the memory file was not created." The new Japanese is pending a native-speaker check. A release AppImage was built and launched from empty `HOME` and `XDG_DATA_HOME` folders with no `UMI_MEMORY_FILE`; it wrote `UMIENC1` ciphertext at the XDG path. Linux CI still does not open the window and does not prove Windows DPAPI.

## 2026-11-27, key file that survives a restart

On Linux the memory file now opens again after a restart with no password. The database key is wrapped with a key-encryption key kept in a file beside the memory file (`memory.sqlite.key`), mode 0600, owned by the user, and the header records wrap id 3. Windows still uses DPAPI and wrap id 1. Copying the memory file alone does not unlock it; copying the key file beside it does, so the two files belong together. A file from the older build (wrap id 2, key held by the kernel for one session) is refused with its own message and is neither deleted nor replaced, because that key is gone. The new English and Japanese strings are marked for a native-speaker check. A release AppImage was built and run once to create the file, then closed, given one "About me" item and one "About my work" item through the same store call the Add button uses, and launched again: it opened with no prompt, listed both items, and its packs held them (1, 1, 2); the memory file stayed ciphertext and the key file stayed 0600.

## 2026-11-27, one window

UMI is now single-instance. A second launch hands its request to the copy that is already running and exits with code 0; the first window is unminimized, shown and focused. The file lock stays as the safety net for the case where the no-window MCP command holds the memory file, and its message now says "UMI is already open" in English and Japanese instead of the generic open failure. The memory file is still single-writer on purpose: the sealed file is rewritten whole, so two writers would lose notes. The new Japanese is pending a native-speaker check.

## 2026-11-27, memory backup

The window has a "Back up memory" button. It copies the memory file and the key file that opens it into a dated folder under `~/UMI backups/`, keeps the key copy at mode 0600, and says where it went with the reminder to keep the two files together. If the key file is missing, unreadable or the wrong size, it refuses before creating anything; a failed copy removes the partial folder. The original files are only read. The new Japanese is pending a native-speaker check. On Windows the DPAPI key is inside the memory file, so the backup is the memory file alone.

## 2026-11-29, download docs and version 0.1.1

The version is 0.1.1 in `Cargo.toml`, `umi-seal/Cargo.toml`, `window/Cargo.toml`, and `window/tauri.conf.json`. The version guard in `tests/desk.rs` now expects `0.1.1` instead of `0.0.0`, so the check still reads the two manifests and the test run passes. The two lockfiles were refreshed so only `umi`, `umi-seal`, and `umi-window` change; no third-party crate version moved. The README Install section now says a user downloads one Windows `.exe` from https://universalmemoryinjector.com/download, checks its SHA-256 checksum, and is warned that the file is unsigned. The one-file Linux AppImage is named as coming in the next release and is not built here. "Build from source" is now a separate developer section and lists the Ubuntu packages CI installs. `window/capabilities/default.json` now allows `allow-backup-memory`, which matches the command already registered in `window/build.rs`. Windows was not run for this job; the capability entry is the Linux-checkable fix. A release AppImage is not built in this change.

## 2026-11-29, Linux AppImage build script

`scripts/build-linux-appimage.sh` now builds the Linux AppImage with the Tauri 2 CLI (`cargo tauri build`), native tools only, no Docker. It installs nothing except `tauri-cli` when `cargo tauri` is missing or is not version 2. The newest `tauri-cli` needs rustc 1.92 and this repo pins 1.90.0, so the install falls back to 2.12.6. The script prints the `apt` line it expects when a build package is missing and retries the bundle once with `NO_STRIP=true` when linuxdeploy fails. linuxdeploy's GTK plugin needs `dpkg-architecture` from `dpkg-dev`; when that is absent the script prints the apt line and uses a small stand-in that reports `x86_64-linux-gnu`. The README now says a release AppImage must be built on `ubuntu-22.04` because glibc is not bundled, that the AppImage needs FUSE 2, and that Arch and Omarchy users can fall back to `--appimage-extract-and-run`. A local AppImage was built on this Debian 13 computer; MCP `initialize` returned `serverInfo.name = "UMI"` both directly and with `--appimage-extract-and-run`, and the empty-home launch created `UMIENC1` ciphertext with `memory.sqlite.key` at 0600. That is a smoke test only. No public Linux download exists yet. Arch/Omarchy, Ubuntu, and Windows were not run.

## 2026-11-29, release workflow

Added `.github/workflows/release.yml` and `docs/SIGNING_AND_RELEASES.md`. A `v*` tag builds the Windows exe and the Linux AppImage on `ubuntu-22.04`, writes SHA-256 sidecars and `SHA256SUMS`, and creates or updates a GitHub Release. Manual runs and pull requests build and upload Actions artifacts only, never a release. Windows signing is skipped unless the Azure settings are present, and the unsigned exe still uploads. The repo stays private. No tag was pushed and no release was created. Merge waits on review.

## 2026-11-29, install replaces the app, not the memory

`scripts/install-linux.sh` installs the AppImage over the exact file the menu entry already opens, so a newer version replaces the old one instead of sitting beside it. If there is no menu entry it installs to `~/.local/bin/umi` and writes one. The replace is atomic: the new file is written beside the old one and renamed over it, so a failed copy leaves the old app working. The installer writes only the app file, the menu entry and the icon. The memory folder (`$XDG_DATA_HOME/UMI`) is never written, and `--uninstall` leaves it alone. The Linux release now ships a zip holding the AppImage, the installer and the icon; the plain AppImage is still attached. Tested on a fake home folder: an old app at the menu entry's path was replaced by the new file, the memory file hash did not change, a second run did the same, and uninstall removed the app and menu entry while keeping the memory. The same checks are now a script, `scripts/test-install-linux.sh`, with 19 checks including the no-menu-entry path and a refused non-AppImage; it passed on this Debian 13 computer and CI runs it on Linux. The release YAML parses, and the combined-checksums step was reproduced on three stand-in files (exe, AppImage, zip) to confirm it still expects one of each. Not tested on Windows; the Windows installer is a separate change.

## 2026-11-29, save actions renamed

The three save-ish actions no longer read alike. Each pack's secondary button is now "Save this pack as text…", the backup button is "Back up encrypted memory…", and "Export all" is "Export all notes as text…". The backup and the text export now sit together at the bottom of the memory column under a "Keep a copy" heading, backup first, with the plain-text warning visible under the export. Handlers and file contents are unchanged; only the words and the placement moved. The new Japanese is pending a native-speaker check. This also takes the backup button out of the sticky packs panel, which removes one cause of it being pushed off-screen in a short window. Not run in the desktop window; the string and markup checks are in CI.

## 2026-11-29, the Both pack is now For every AI

The third pack is now called "For every AI" instead of "Both" in the pack heading, the pack counts, the copy button ("Copy for every AI") and the grant scope ("Read every pack"). The contents and behaviour are unchanged: every About me note, then every About my work note, under the same internal name `both`. The new Japanese is pending a native-speaker check. The pack-text tests now expect the new heading; the full suite runs in CI.

## 2026-11-30, version 0.1.2

The version is 0.1.2 in `Cargo.toml`, `umi-seal/Cargo.toml`, `window/Cargo.toml`, `window/tauri.conf.json`, and the guard in `tests/desk.rs`. The two lockfiles are updated so only `umi`, `umi-seal`, and `umi-window` change; no third-party crate moved. This release carries the Linux installer that replaces the app in place and leaves the memory folder alone, the three renamed save actions, and the "For every AI" pack name. A `v0.1.2` tag builds the Windows exe and the Linux zip holding the AppImage, `install-linux.sh` and the icon on `ubuntu-22.04`. The Windows installer is not in this release.

## 2026-11-30, fix the release publish job

The v0.1.2 tag built every file, then failed at "Create or update the GitHub Release": the publish job never checked the repository out, and `gh release create --target` calls git, so it stopped with "fatal: not a git repository". The release itself was published by hand from that run's own checksum-verified artifacts. This adds a checkout to the publish job so the next tag publishes itself. No change to any built file.

## 2026-12-02, copy only the notes

The Copy About me, Copy About my work and Copy for every AI buttons now put only the section text on the clipboard: the `## About me` and/or `## About my work` heading and its notes. The bilingual paste warning and the Pack, Date, UMI version and Size header stay in the saved pack file and in a pack read through MCP, and the warning stays on screen next to the buttons. Saving an item copies the same notes text. The pack preview now shows the same notes that were copied. A new `render_pack_body` function builds this text from the same generator, and `tests/memory.rs` checks that the warning and header are absent. No user-facing string changed. The desktop window was not clicked; the offline suite runs in CI.

## 2026-12-03, version 0.1.3

Version 0.1.3, so the next build carries the copy-only-the-notes change. The 0.1.2 tag and release went out on 30 Nov, before that change reached main, so it cannot go in 0.1.2. The number is bumped in `Cargo.toml`, `umi-seal/Cargo.toml`, `window/Cargo.toml`, `window/tauri.conf.json`, the version guard in `tests/desk.rs`, and the `umi`, `umi-seal` and `umi-window` entries in both lockfiles. No third-party crate moved. No user-facing string changed, so no Japanese was needed. Nothing is tagged or published by this entry; the build is made by hand and the files are handed over.

## 2026-12-03, new front door: banner, README and homepage

A new public face for the app, modelled on the shape of the sous-labs/songe README.

`docs/brand/banner.svg` is the banner: Hokusai's *The Great Wave off Kanagawa* (public domain, Wikimedia Commons) at the left, recoloured to the app's navy on cream with its right edge feathered, then a coral sun, the wordmark and a gold rule on the right. The print is embedded in the SVG as a 660-pixel PNG, so the file is about 281 KB and the wave is raster, not vector; it stays sharp at banner width and on a phone, not at any size. The motion is CSS keyframes inside the SVG (sun glow, sun breathe, wave bob, rule width) and the SVG carries its own `prefers-reduced-motion` guard, so the banner goes still even when it is loaded as an image. The print is credited in the file's description, in the homepage footer and here.

`README.md` is rewritten around the banner: centred banner, a one-line promise, a short navigation row, four plain badges, a dated New block, Highlights, the three packs with a real example of what Copy puts on the clipboard, install for Windows and Linux, first run, a diagram, backup, honest limits, a folded build section, the rules for agents, and the licence. Every claim comes from the old README or the code. Checked against the code after a first draft overstated two things: Copy puts only the notes on the clipboard, but Save writes the full pack, warning and header included, to a `.md` file and never touches the clipboard; and a key lets an MCP client read a pack, not any AI, because a read needs a client that sends the origin and the token. The passage about the older build's one-session key file, which is refused and left untouched, is kept from the old README.

`docs/homepage/index.html` is a single landing page that loads nothing from the network: no fonts, no scripts, no remote images. It points at `../brand/banner.svg` rather than keeping its own copy, and its only external references are the download links. It has a drifting paper-and-ink background, three pack cards, a clipboard sample, three steps, a privacy strip and the honest limits. The scroll-reveal was removed during the build because it left the page blank without script; the ambient CSS animation stays, and a reduced-motion preference turns it off. Screenshots at `docs/shots/homepage-desktop.png`, `docs/shots/homepage-mobile.png` and `docs/shots/banner.png`.

No user-facing string in the app changed, so the app's Japanese catalogues are untouched; the README and homepage are repo material, not app strings.

## 2026-12-03, build number in the window

A quiet build number sits in the bottom right corner of the window, for example `v0.1.4`. It is 10px, dim, not focusable and not part of the page flow, so a user never has to notice it, but an update can be told apart from the build before it. The number comes from the app's own compiled version through a new `build_version` command, so it cannot drift from the build; if the number cannot be read the line stays hidden. It is a plain number, with no words, so there is no Japanese version to write. Version is 0.1.4, bumped in the same places as before: `Cargo.toml`, `umi-seal/Cargo.toml`, `window/Cargo.toml`, `window/tauri.conf.json`, the guard in `tests/desk.rs`, and the `umi`, `umi-seal` and `umi-window` entries in both lockfiles.

## 2026-12-04, make the build number actually show

The quiet build number added on 3 Dec never appeared in the window. `window/build.rs` defines an app manifest, so Tauri refuses any command that is not named there and allowed in `window/capabilities/default.json`; `build_version` was in neither, so the page's call failed and the line stayed hidden. It is now in both. Checked by running the window under a virtual display: before the change nothing shows in the bottom right corner, after it `v0.1.4` shows. A new test in `tests/desk.rs` reads every `#[tauri::command]` in `window/src/main.rs` and fails if one is missing from `build.rs` or the capability file, so the next command cannot repeat this. The version stays 0.1.4, which has not been tagged.

## 2026-12-04, release smoke test on Windows and Linux

A release is now proved on Windows and Linux before anyone can download it. The rule is the same app behaviour on both, with a native install on each: the Windows portable exe (the installer from #30 comes later) and the Linux AppImage. Packaging is not made uniform.

`umi-window --smoke` is a self-test with no window and no clicks. It makes a new folder under the system temp folder, creates an encrypted memory file, adds a made-up note through the same call the Save button uses, builds the "Copy for every AI" pack through the call the Copy button uses and checks the note is in it, checks the file on disk does not hold the note as plain text, closes and reopens the file, and checks the window's `build_version` matches the compiled version and the pack header. One `PASS` or `FAIL` line per step, the folder is deleted, exit 0 or 1. It runs before the real memory file or a window is opened, and never reads `UMI_MEMORY_FILE` or the data folder. The steps live in the library (`src/smoke.rs`) so `tests/smoke.rs` runs them in the offline suite, including a wrong version and a file already in use. The release exe is a Windows GUI program with no console, so a new tiny crate, `umi-console`, joins the console that started it when output goes nowhere; it is the only `unsafe` the window build needs, two Windows calls (`GetStdHandle` and `AttachConsole`), and the window keeps `forbid(unsafe_code)`. Step names are machine words, not user-facing copy, so no Japanese was needed.

`.github/workflows/release-smoke.yml` runs on `windows-latest` and `ubuntu-latest`. It downloads a release's files (a draft works) or a Release run's artifacts, checks them against `SHA256SUMS`, runs `--smoke`, then opens the real window with a throwaway memory file, checks after 15 seconds that it is still running with a window titled UMI, and screenshots the screen (Xvfb on Linux). Screenshots and logs upload as `smoke-windows` and `smoke-linux`, and the run summary has PASS or FAIL per step. `--smoke` can be turned off to check builds older than this change.

`release.yml` now creates a new release as a draft, runs the smoke workflow on the same files it attached, checks the draft's files against `SHA256SUMS`, and only publishes when both sides pass. A failure leaves the draft unpublished. If the tag's release already exists and is published, it is turned back into a draft before its files are replaced, so every path goes through the gate. Before publishing, this run's `SHA256SUMS` (the files the smoke tests ran on) must match the draft's copy byte for byte. Re-running a tag means the live release is a draft for a few minutes, so `/releases/latest` and the QR/download link miss it until it is published again. Files with old names from an earlier build stay on the release, outside the check. The smoke workflow is read-only; only the publish jobs can write. The optional copy to a releases repo moved after the publish. Manual runs and pull requests run the same smoke on the artifacts they built. No new secrets.

Checked on GitHub against the real published v0.1.4 files, window check only: on Windows the exe stayed open with the title UMI and the screenshot shows the window; on Linux the AppImage first failed with `libEGL.so.1` missing, because the bare runner lacks the desktop graphics libraries the AppImage expects every desktop to have, so the job installs them. Limits: the Windows runner already has WebView2, SmartScreen does not appear there, and nothing is clicked inside the window. One run on a real Windows PC before the public launch is still worth doing. The v0.1.4 release was not changed.

## 2026-12-05, AGPL-3.0-or-later licence and Linux-correct copy message

UMI is now under the GNU Affero General Public License, version 3 or later, not PolyForm Noncommercial 1.0.0. The noncommercial restriction and the commercial side-door are gone, because the AGPL already allows commercial use. `LICENSE` is the unedited AGPL text from gnu.org; the copyright line moved to the README. All four crate manifests say `license = "AGPL-3.0-or-later"`, and the README badge, README licence section and homepage footer say the same. The 2026-11-16 log entry stays as the record of what was true then.

The "Copied" message no longer names Windows: "Copied. Clipboard history may keep it." and "コピーしました。クリップボード履歴に残ることがあります。" (Japanese still pending a native-speaker check). The desk test asserts the new English line.

Checked: `cargo fmt --all -- --check` clean. `cargo test --test desk` 7 passed. `./scripts/test-offline.sh` 57 passed, 0 failed. Not checked: the real window and Windows DPAPI, as before.

## 2026-12-05, release notes come from the repo

The release body now names the release first, then says what changed from `docs/releases/<version>.md` when that file exists, then the install and warning block, so a release can say what changed and not only how to install it. The workflow looks the file up by the tag without the `v`, so `v0.1.5` reads `docs/releases/0.1.5.md`. When there is no file the body is exactly what it was before. The generated block still carries the unsigned-build warning, the Linux install steps and the hash commands, and now ends with one licence line: AGPL-3.0-or-later, with the source address built from `GITHUB_REPOSITORY` so a rename does not leave a stale link. The first file is `docs/releases/0.1.5.md`, covering the AGPL switch and the clipboard wording. No version changed and nothing was tagged or released.

Checked: the notes step run locally with `TAG=v0.1.5`, once with the file and once without; the without-file body matched the old body plus the new licence line. The workflow YAML parses. The workflow itself was not run and nothing was tagged.

## 2026-12-05, version 0.1.5

Version 0.1.5, so the next build carries the AGPL licence and the clipboard message that is true on Linux, and the release notes file added for 0.1.5 can name the release it belongs to. The number is bumped in `Cargo.toml`, `umi-console/Cargo.toml`, `umi-seal/Cargo.toml`, `window/Cargo.toml`, `window/tauri.conf.json`, the version guard in `tests/desk.rs`, and the `umi`, `umi-console`, `umi-seal` and `umi-window` entries in the two lockfiles. No third-party crate moved: `inout` stays at 0.1.4 and `tao-macros` stays at 0.1.4 in the window lockfile. The older 0.1.4 mentions in `.github/workflows/release-smoke.yml` stay because they set the boundary for builds that have no `--smoke` mode, and the 0.1.4 lines in this log and the other docs are the record of what was true then. No user-facing string changed, so no Japanese was needed. Nothing is tagged or released by this entry.

Checked: this computer has no Rust toolchain installed, so `cargo fmt --all -- --check`, `cargo test --test desk` and `./scripts/test-offline.sh` run in the pull request's CI job instead. The pass counts are in the pull request.

## 2026-12-07, repo text audit

Removed the personal email address from the licence note. Replaced personal names with "the project owner" and removed agent and colleague names from the repo text. Scrubbed informal and process wording from this log while keeping the dated technical entries. The commit rule now says that commits are authored under the project owner's name and email only, with no agent or bot co-author trailers. README now leads with what the reader gets, shows the clipboard example before the machinery, uses the short linked licence name with one plain sentence, and frames the unsigned Windows warning as care. The homepage pack tag now matches "For every AI". Charter test strings were updated to match. The test suite runs in CI.

## 2026-12-07, a note on attribution

Two commits made in December 2026 carried the address `zeldris@users.noreply.github.com`. That address belongs to an unrelated GitHub user who happens to use the same name, so GitHub credited him with two commits he had nothing to do with. He has never contributed to UMI and has never had access to this repository.

The commits were made by AI agents; Zeldris and Backup Zeldris are agent names, not people. On 7 December 2026 the history was rewritten: every commit on every branch and tag now carries the project owner's name and address. The commits that agents had made before the rewrite now carry an `Agent: Cursor Agent` line instead of a person's name, and some of their original messages also carry their own co-author lines, left as they were written. No file contents were changed by the rewrite. The only content change was this note.

The old commits still exist in the repository's pull-request history. They were removed from the branches and tags, not from the repository. Some older branches and tags still contain earlier versions of these files, including an old contact address that has since been removed from the current files. The README carries the same note under "A note on attribution".

## 2026-12-07, hero line and em dashes

The README hero line now asks the question directly. Replaced every em dash in the repository with a comma. The en dash in `window/ui/app.css` that draws the fold arrow stays as it was.

## 2026-12-10, version 0.1.6

Version 0.1.6: the first release with a macOS preview app and the new UMI kanji icon on every platform. The release workflow now also builds `UMI_<version>_macos.zip` on `macos-15`, smoke-tests both chips (`macos-15` and `macos-15-intel`), and attaches the zip after the release goes live, so a Mac problem cannot hold back the Windows and Linux files. Release notes are in `docs/releases/0.1.6.md`.
