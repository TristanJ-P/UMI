#!/usr/bin/env bash
# Build the UMI Linux AppImage with the Tauri 2 CLI.
#
# Native tools only. This script does not use Docker and does not install
# system packages. It installs the Tauri CLI only when `cargo tauri` is
# missing or is not version 2.
#
# What this computer needs first (Ubuntu 22.04 package names, x86_64):
#
#   sudo apt-get install -y libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
#     librsvg2-dev patchelf libgtk-3-dev dpkg-dev
#
# Those are the packages CI installs, plus libgtk-3-dev (which also comes in
# as a dependency of libwebkit2gtk-4.1-dev) and dpkg-dev (which supplies
# dpkg-architecture; linuxdeploy's gtk plugin needs it). If dpkg-dev is
# missing, the script prints that apt line and uses a stand-in that reports
# the x86_64 triplet for this machine. It also needs Rust 1.90.0; see
# rust-toolchain.toml. If a build tool is missing, this script prints that
# apt line and stops.
#
# Where the file lands:
#
#   window/target/release/bundle/appimage/UMI_<version>_amd64.AppImage
#
# That folder is gitignored. Never commit the AppImage or `target/`.
#
# A release build for users must be made on ubuntu-22.04.
# The AppImage does not bundle glibc, the core C library. One built on
# Ubuntu 24.04 or newer will not start on older desktops. The release
# workflow (a later job) uses `runs-on: ubuntu-22.04`. A build on this
# computer is a smoke test only.
#
# Smoke checks to repeat after a build:
#
# 1. MCP initialize. This needs no display. It must print a serverInfo name
#    of "UMI":
#
#      printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"smoke","version":"0"}}}' \
#        | ./window/target/release/bundle/appimage/UMI_*.AppImage mcp
#
#    If FUSE 2 is missing, add --appimage-extract-and-run after the AppImage
#    path and before `mcp`.
#
# 2. Empty-home window launch. This creates the memory file and the key file.
#    The memory file must start with UMIENC1 and the key file must be 0600:
#
#      tmp="$(mktemp -d)"
#      mkdir -p "$tmp/home" "$tmp/data"
#      timeout 20 xvfb-run -a env HOME="$tmp/home" XDG_DATA_HOME="$tmp/data" \
#        ./window/target/release/bundle/appimage/UMI_*.AppImage
#      head -c 7 "$tmp/data/UMI/memory.sqlite"
#      stat -c '%a %n' "$tmp/data/UMI/memory.sqlite.key"
#      rm -rf "$tmp"
#
# 3. If the run stops with a FUSE error, FUSE 2 is not installed. Many
#    current distros (Arch, and Omarchy which is Arch-based) may not ship
#    FUSE 2 by default. The fallback is:
#
#      ./UMI_*.AppImage --appimage-extract-and-run
#
# linuxdeploy's strip step is known to fail on newer distros. If the first
# bundle fails, this script retries once with NO_STRIP=true. If NO_STRIP=true
# is already set when the script starts, the first attempt honours it.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${root}"

if [[ "$(uname -s)" != "Linux" ]]; then
  echo "This script builds the Linux AppImage. Run it on Linux." >&2
  exit 1
fi

if [[ "$(uname -m)" != "x86_64" ]]; then
  echo "This script builds the x86_64 AppImage. This computer reports $(uname -m)." >&2
  exit 1
fi

if ! command -v cargo >/dev/null 2>&1; then
  echo "cargo was not found. Install Rust 1.90.0; see rust-toolchain.toml." >&2
  exit 1
fi

apt_line="sudo apt-get install -y libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf libgtk-3-dev dpkg-dev"
missing=()
if ! command -v pkg-config >/dev/null 2>&1; then
  missing+=("pkg-config")
fi
if ! command -v patchelf >/dev/null 2>&1; then
  missing+=("patchelf")
fi
for pkg in webkit2gtk-4.1 gtk+-3.0 librsvg-2.0; do
  if ! pkg-config --exists "${pkg}" 2>/dev/null; then
    missing+=("${pkg}")
  fi
done
if [[ ${#missing[@]} -gt 0 ]]; then
  echo "A build package is missing: ${missing[*]}" >&2
  echo "Install the packages this script expects, then run it again:" >&2
  echo "  ${apt_line}" >&2
  exit 1
fi

# linuxdeploy's GTK plugin calls dpkg-architecture, which comes from dpkg-dev.
# When that package is not installed, use a small stand-in that reports the
# same values for this x86_64 machine, and print the apt line for the real one.
shim_dir=""
cleanup_shim() {
  if [[ -n "${shim_dir}" ]]; then
    rm -rf "${shim_dir}"
  fi
}
trap cleanup_shim EXIT
if ! command -v dpkg-architecture >/dev/null 2>&1; then
  echo "dpkg-architecture was not found. Install dpkg-dev:" >&2
  echo "  sudo apt-get install -y dpkg-dev" >&2
  echo "This run uses a stand-in that reports x86_64-linux-gnu, the value for this machine." >&2
  shim_dir="$(mktemp -d)"
  cat > "${shim_dir}/dpkg-architecture" <<'SHIM'
#!/usr/bin/env bash
case "$*" in
  *-qDEB_HOST_MULTIARCH*) echo "x86_64-linux-gnu" ;;
  *-qDEB_HOST_ARCH*) echo "amd64" ;;
  *) exit 1 ;;
esac
SHIM
  chmod +x "${shim_dir}/dpkg-architecture"
  export PATH="${shim_dir}:${PATH}"
fi

# The Tauri CLI must be version 2. The newest 2.x release may need a newer
# rustc than the 1.90.0 this repository pins, so an exact 2.x that supports
# 1.90.0 is the fallback when "^2" cannot be built.
tauri_ok=false
if tauri_version="$(cargo tauri --version 2>/dev/null)"; then
  tauri_number="${tauri_version##* }"
  if [[ "${tauri_number%%.*}" == "2" ]]; then
    tauri_ok=true
  fi
fi
if [[ "${tauri_ok}" != "true" ]]; then
  echo "Installing the Tauri 2 CLI. This compiles once and needs network."
  if ! cargo install tauri-cli --version "^2" --locked; then
    echo "The newest tauri-cli could not be built with this rustc." >&2
    echo "Trying tauri-cli 2.12.6, which supports Rust 1.90.0." >&2
    cargo install tauri-cli --version "2.12.6" --locked
  fi
  if ! tauri_version="$(cargo tauri --version 2>/dev/null)"; then
    echo "cargo tauri still does not run after the install." >&2
    echo "Make sure ~/.cargo/bin is on PATH, then run this script again." >&2
    exit 1
  fi
  if [[ "${tauri_version##* }" != 2* ]]; then
    echo "cargo tauri is not version 2: ${tauri_version}" >&2
    exit 1
  fi
fi

echo "Building the UMI AppImage with cargo tauri build."
echo "The first run downloads the AppImage helpers into a cache folder under your home."

bundle() {
  ( cd "${root}/window" && cargo tauri build )
}

if bundle; then
  :
elif [[ "${NO_STRIP:-}" == "true" ]]; then
  echo "The bundle failed with NO_STRIP=true already set. Not retrying." >&2
  exit 1
else
  echo "The first bundle failed. Retrying once with NO_STRIP=true." >&2
  if ! NO_STRIP=true bundle; then
    echo "The bundle failed again with NO_STRIP=true." >&2
    exit 1
  fi
fi

version="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1], encoding="utf-8"))["version"])' "${root}/window/tauri.conf.json")"
appimage="${root}/window/target/release/bundle/appimage/UMI_${version}_amd64.AppImage"
if [[ ! -f "${appimage}" ]]; then
  echo "No AppImage was produced at ${appimage}." >&2
  exit 1
fi

chmod +x "${appimage}"
echo "AppImage: ${appimage}"
echo "This build is a smoke test only. Release builds must run on ubuntu-22.04."
