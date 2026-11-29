# Spec: installing an update replaces the app, not the memory

Status: proposed, 29 November 2026. For review before merge.

## Problem

The menu entry pointed at one file (`~/Applications/UMI.AppImage`, the old 0.0.0 build). A new install wrote the app to a different path (`~/.local/bin/umi`). Both copies stayed on the machine, the menu kept opening the old one, and UMI's single-window rule turned the mix-up into a confusing "UMI is already open" message.

The memory was never in danger. It lives in its own folder, separate from the program:

- Linux: `$XDG_DATA_HOME/UMI/memory.sqlite` (usually `~/.local/share/UMI/`), with `memory.sqlite.key` beside it.
- Windows: `%LOCALAPPDATA%\UMI\memory.sqlite`.

Replacing the program file cannot touch that folder. The bug was two program files, not the data.

## What changes

1. **One installer, `scripts/install-linux.sh`.** It installs the AppImage over the exact file the menu entry already opens. If there is no menu entry yet, it installs to `~/.local/bin/umi` and writes one.
2. **The replace is atomic.** The new file is written beside the old one and then renamed over it. A failed copy leaves the old app working.
3. **The memory folder is never written.** The installer writes only the app file, the menu entry and the icon.
4. **Uninstall leaves memory alone.** It removes the app, the menu entry and the icon. It says where the memory is.
5. **The Linux release ships the installer with it.** The download is one zip holding the AppImage, `install-linux.sh` and `umi.png`.

## What does not change

- No auto-update, no background check, no network call. The user downloads and runs the installer.
- No change to the memory format, the key file, the app's code or the Windows exe.
- Windows gets the same property from its own NSIS installer, in
  `docs/specs/install-windows.md`. This change does not add it.

## How it is checked

`./scripts/test-install-linux.sh` does the steps below under a fresh folder from `mktemp`, with a clean `HOME`. CI runs it on Linux. It never reads or writes the real home folder.

On a fake home folder:

1. Put an old app file at the path a menu entry points at, and a memory file with a known hash.
2. Run the installer with the new AppImage.
3. Check: the menu entry still points at the same path; that file is now the new AppImage; the memory file hash has not changed.
4. Run the installer a second time. Same result.
5. Run `--uninstall`. The app and menu entry are gone; the memory file is still there with the same hash.
