# Spec: a Windows installer that upgrades in place and leaves memory alone

Status: proposed, 29 November 2026. For review before merge.

## Problem

Windows has only a loose `umi-window-<version>.exe`. To update, a person has to
find the old file and replace it by hand. There is no Start menu entry and no
uninstall entry in Windows Settings. A person who keeps the old and new files
side by side can open the wrong one, the same mix-up the Linux installer fixed.

The memory is not part of this problem. It lives in its own folder:

- Windows: `%LOCALAPPDATA%\UMI\memory.sqlite`.

## What changes

1. **One installer, built by Tauri's NSIS bundler on the Windows runner.** The
   release gains `UMI_<version>_x64-setup.exe` beside the loose exe.
2. **Per user, no administrator.** `installMode` is `currentUser`. The program
   goes in `%LOCALAPPDATA%\Programs\UMI`, not in `%LOCALAPPDATA%\UMI`, so the
   program never shares a folder with the memory file.
3. **Upgrades in place.** A newer installer writes over the same program folder
   and keeps one Start menu entry. It does not create a second copy.
4. **The memory folder is never written.** The installer writes the program,
   the Start menu entry, the uninstall entry and the WebView2 files if needed.
   It does not write `%LOCALAPPDATA%\UMI`.
5. **Uninstall keeps memory.** Uninstall removes the program and its shortcuts.
   The memory file stays. The optional "Delete app data" tick removes
   `%LOCALAPPDATA%\local.umi.window` (the bundle identifier), not
   `%LOCALAPPDATA%\UMI`.
6. **The loose exe stays.** It is still attached for anyone who wants one file
   with no installer.
7. **Checksums and notes cover both files.** Each gets a `.sha256` sidecar, and
   `SHA256SUMS` covers the exe, the installer, the AppImage and the Linux zip.

## Why a custom template

Tauri's NSIS default for a per-user install is `%LOCALAPPDATA%\<product name>`,
which for UMI is exactly the memory folder. Tauri has no setting for the
install folder, so `window/nsis/installer.nsi` is Tauri's own template from
`tauri-cli` v2.12.6 with one line changed: the per-user folder is
`%LOCALAPPDATA%\Programs\UMI`. The workflow pins the Tauri CLI to 2.12.6 so the
template and the bundler stay in step. When the CLI is upgraded, copy the new
template and repeat that one line.

## What does not change

- No auto-update, no background check, no network call.
- The memory format, the memory path and the app's code.
- The Linux installer and AppImage.
- Code signing stays optional, as it is for the loose exe.

## How it is checked

- The release workflow builds the installer on `windows-latest` with
  `tauri build --bundles nsis`, and fails if no `*setup.exe` appears.
- The workflow checks the staged installer exists, writes its sidecar, and the
  combined-checksums job fails unless it finds one exe, one installer, one
  AppImage and one Linux zip.
- `window/tauri.conf.json` is parsed as JSON, and the workflow YAML is parsed,
  before pushing.

## Not checked

- The installer has not been run on a real Windows PC. CI builds it; it cannot
  click through setup or prove that Windows shows the Start menu entry.
- The upgrade path is not proven on a machine with an older UMI installed.
- The custom template comes from Tauri and is only as good as that version.
  A real install and an upgrade test on Windows are the next check.
