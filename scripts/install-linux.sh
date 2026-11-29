#!/bin/sh
# UMI Linux installer. Replaces the app the menu already opens.
#
#   ./install-linux.sh [path/to/UMI_x.y.z_amd64.AppImage]
#   ./install-linux.sh --uninstall
#
# The memory is never touched. It lives in $XDG_DATA_HOME/UMI (usually
# ~/.local/share/UMI). This script writes only the app file, the menu entry
# and the icon.

set -eu

SELF_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
APPS_DIR="$DATA_HOME/applications"
ICON_DIR="$DATA_HOME/icons/hicolor/512x512/apps"
DESKTOP="$APPS_DIR/umi.desktop"
ICON="$ICON_DIR/umi.png"
MEMORY_DIR="$DATA_HOME/UMI"
DEFAULT_TARGET="${XDG_BIN_HOME:-$HOME/.local/bin}/umi"

say() { printf '%s\n' "$*"; }
die() { printf '%s\n' "$*" >&2; exit 1; }

is_appimage() {
    [ -f "$1" ] || return 1
    [ "$(dd if="$1" bs=1 count=4 2>/dev/null)" = "$(printf '\177ELF')" ]
}

launcher_target() {
    [ -f "$DESKTOP" ] || return 1
    sed -n 's/^Exec=\([^ ][^ ]*\).*/\1/p' "$DESKTOP" | head -n 1
}

choose_target() {
    existing=$(launcher_target || true)
    if [ -n "${existing:-}" ] && is_appimage "$existing" && [ -w "$(dirname "$existing")" ]; then
        printf '%s\n' "$existing"
        return 0
    fi
    printf '%s\n' "$DEFAULT_TARGET"
}

find_appimage() {
    if [ -n "${1:-}" ]; then
        printf '%s\n' "$1"
        return 0
    fi
    found=$(find "$SELF_DIR" -maxdepth 1 -name 'UMI_*.AppImage' -type f | head -n 1)
    [ -n "${found:-}" ] || die "No UMI AppImage found next to this script. Pass its path as the first argument."
    printf '%s\n' "$found"
}

write_desktop() {
    target=$1
    mkdir -p "$APPS_DIR"
    cat > "$DESKTOP" <<EOF
[Desktop Entry]
Type=Application
Name=UMI
GenericName=Personal Memory
Comment=Your memory for any AI, kept on this PC
Exec=$target --appimage-extract-and-run
Icon=umi
Terminal=false
Categories=Utility;
Keywords=UMI;memory;AI;notes;personal;assistant;
StartupWMClass=umi-window
StartupNotify=true
EOF
    chmod 644 "$DESKTOP"
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
    fi
}

install_app() {
    src=$(find_appimage "${1:-}")
    is_appimage "$src" || die "That is not an AppImage: $src"

    target=$(choose_target)
    dir=$(dirname "$target")
    mkdir -p "$dir"

    # Write beside the old file, then rename over it. A failure leaves the
    # old app in place.
    tmp="$target.new.$$"
    trap 'rm -f "$tmp"' EXIT HUP INT TERM
    cp -f "$src" "$tmp"
    chmod 755 "$tmp"
    mv -f "$tmp" "$target"
    trap - EXIT HUP INT TERM

    if [ -f "$SELF_DIR/umi.png" ]; then
        mkdir -p "$ICON_DIR"
        cp -f "$SELF_DIR/umi.png" "$ICON"
        chmod 644 "$ICON"
    fi

    write_desktop "$target"

    say "Installed: $target"
    say "Menu entry: $DESKTOP"
    say "Memory left untouched: $MEMORY_DIR"
}

uninstall_app() {
    target=$(launcher_target || true)
    case "${target:-}" in
        "$HOME"/*) rm -f "$target" ;;
    esac
    rm -f "$DESKTOP" "$ICON"
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
    fi
    say "UMI removed. Your memory and its key file were left in: $MEMORY_DIR"
}

case "${1:-}" in
    --uninstall)
        uninstall_app
        ;;
    --help|-h)
        say "Usage: $0 [path/to/UMI_x.y.z_amd64.AppImage]"
        say "       $0 --uninstall"
        ;;
    *)
        install_app "${1:-}"
        ;;
esac
