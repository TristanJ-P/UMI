#!/bin/sh
# Test the Linux installer on a fake home folder.
#
#   ./scripts/test-install-linux.sh
#
# Every run happens under a fresh folder made by mktemp. The real home
# folder is never read or written. Nothing here needs root, a display or
# network.
#
# It checks the promises in docs/specs/install-in-place.md:
#   1. an old app at the menu entry's path is replaced in place;
#   2. the menu entry keeps pointing at that same path;
#   3. the memory file and key are never touched;
#   4. a second run does the same;
#   5. --uninstall removes the app and menu entry, and keeps the memory;
#   6. with no menu entry, it installs to ~/.local/bin/umi and writes one;
#   7. a file that is not an AppImage is refused and changes nothing.

set -eu

repo=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
installer="$repo/scripts/install-linux.sh"
root=$(mktemp -d "${TMPDIR:-/tmp}/umi-install-test.XXXXXX")
trap 'rm -rf "$root"' EXIT HUP INT TERM

failures=0

say() { printf '%s\n' "$*"; }
pass() { say "PASS  $*"; }
fail() { failures=$((failures + 1)); say "FAIL  $*"; }

check() {
    # check "description" command...
    description=$1
    shift
    if "$@"; then pass "$description"; else fail "$description"; fi
}

# A tiny stand-in for an AppImage. The installer only checks the four-byte
# ELF signature; it never runs the file.
fake_app() {
    printf '\177ELF%s' "$2" > "$1"
    chmod 755 "$1"
}

make_home() {
    home=$1
    mkdir -p "$home/.local/share/applications" "$home/Applications" "$home/.local/share/UMI"
    fake_app "$home/Applications/UMI.AppImage" "old-app"
    printf 'memory-bytes\n' > "$home/.local/share/UMI/memory.sqlite"
    printf 'key-bytes\n' > "$home/.local/share/UMI/memory.sqlite.key"
    chmod 600 "$home/.local/share/UMI/memory.sqlite.key"
    cat > "$home/.local/share/applications/umi.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=UMI
Exec=$home/Applications/UMI.AppImage --appimage-extract-and-run
Icon=umi
EOF
}

# Run the installer with a clean environment so the real user's settings
# cannot leak into the test.
run_installer() {
    home=$1
    shift
    env -i HOME="$home" PATH="/usr/bin:/bin:/usr/sbin:/sbin" \
        sh "$installer" "$@"
}

memory_hash() {
    sha256sum "$1/.local/share/UMI/memory.sqlite" \
        "$1/.local/share/UMI/memory.sqlite.key"
}

desktop_exec() {
    sed -n 's/^Exec=\([^ ][^ ]*\).*/\1/p' "$1/.local/share/applications/umi.desktop"
}

say "Fake home: $root"

# --- 1 to 5: a home that already has an old app and a menu entry ----------
home="$root/home-with-entry"
make_home "$home"
make_home_app="$home/Applications/UMI.AppImage"
before=$(memory_hash "$home")
fake_app "$root/new.AppImage" "new-app-0.1.1"

if run_installer "$home" "$root/new.AppImage" >/dev/null; then
    pass "install exits 0"
else
    fail "install exits 0"
fi

check "menu entry still points at the old path" \
    [ "$(desktop_exec "$home")" = "$home/Applications/UMI.AppImage" ]
check "the old app file is now the new AppImage" \
    cmp -s "$home/Applications/UMI.AppImage" "$root/new.AppImage"
check "the app file is executable" \
    [ -x "$home/Applications/UMI.AppImage" ]
check "memory file and key hashes are unchanged" \
    [ "$(memory_hash "$home")" = "$before" ]
check "the key file is still mode 600" \
    [ "$(stat -c '%a' "$home/.local/share/UMI/memory.sqlite.key")" = "600" ]

# --- 4: a second run ------------------------------------------------------
before=$(memory_hash "$home")
if run_installer "$home" "$root/new.AppImage" >/dev/null; then
    pass "second install exits 0"
else
    fail "second install exits 0"
fi
check "second run keeps the same menu path" \
    [ "$(desktop_exec "$home")" = "$home/Applications/UMI.AppImage" ]
check "second run leaves memory unchanged" \
    [ "$(memory_hash "$home")" = "$before" ]

# --- 5: uninstall ---------------------------------------------------------
before=$(memory_hash "$home")
if run_installer "$home" --uninstall >/dev/null; then
    pass "uninstall exits 0"
else
    fail "uninstall exits 0"
fi
check "uninstall removed the app file" \
    [ ! -e "$home/Applications/UMI.AppImage" ]
check "uninstall removed the menu entry" \
    [ ! -e "$home/.local/share/applications/umi.desktop" ]
check "uninstall kept the memory and key" \
    [ "$(memory_hash "$home")" = "$before" ]

# --- 6: no menu entry -----------------------------------------------------
home="$root/home-no-entry"
mkdir -p "$home"
fake_app "$root/new.AppImage" "new-app-0.1.1"
if run_installer "$home" "$root/new.AppImage" >/dev/null; then
    pass "install without a menu entry exits 0"
else
    fail "install without a menu entry exits 0"
fi
check "it installed to ~/.local/bin/umi" \
    cmp -s "$home/.local/bin/umi" "$root/new.AppImage"
check "it wrote the menu entry for that path" \
    [ "$(desktop_exec "$home")" = "$home/.local/bin/umi" ]

# --- 7: a file that is not an AppImage ------------------------------------
home="$root/home-bad-file"
mkdir -p "$home"
printf 'not an app\n' > "$root/not-an-app"
if run_installer "$home" "$root/not-an-app" >/dev/null 2>&1; then
    fail "a non-AppImage is refused"
else
    pass "a non-AppImage is refused"
fi
check "the refusal wrote no app" \
    [ ! -e "$home/.local/bin/umi" ]
check "the refusal wrote no menu entry" \
    [ ! -e "$home/.local/share/applications/umi.desktop" ]

say
if [ "$failures" -eq 0 ]; then
    say "All installer checks passed."
    exit 0
fi
say "$failures installer check(s) failed."
exit 1
