#!/usr/bin/env bash
# Build the UMI macOS app bundle and a zip for test machines.
#
# What this script does:
#
#   1. Builds the window binary for Apple Silicon (aarch64-apple-darwin) and
#      Intel (x86_64-apple-darwin) with `cargo build --release`.
#   2. Joins the two slices into one universal file with lipo.
#   3. Wraps that file in a plain UMI.app folder: a Contents folder, an
#      Info.plist, the binary, and an icon. No Tauri command is used.
#   4. Signs the app ad hoc with `codesign --sign -`. An ad hoc signature is a
#      free local mark. It is not an Apple certificate.
#   5. Zips the app with a short READ ME FIRST.txt and writes a SHA-256 file.
#
# What this script does not do:
#
#   - It does not notarize the app. Apple has not checked this build, so
#     macOS blocks the first launch and the read-me explains how to open it.
#   - It does not use a certificate, a keychain, a secret or an Apple account.
#   - It does not publish, upload or release anything.
#   - It does not prove the app works on Windows or Linux.
#
# Output, under window/target/macos-release/ (a gitignored folder):
#
#   UMI_<version>_macos.zip
#   UMI_<version>_macos.zip.sha256
#
# This script writes only inside window/target/. Run it on a Mac.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${root}"

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "This script builds the macOS app and must run on a Mac." >&2
  exit 1
fi

version="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1], encoding="utf-8"))["version"])' "${root}/window/tauri.conf.json")"
if [[ ! "${version}" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "The version in window/tauri.conf.json is empty or not X.Y.Z: '${version}'" >&2
  exit 1
fi
echo "Version: ${version}"

# macOS 11 is the oldest system this app claims. Both slices use the same one.
export MACOSX_DEPLOYMENT_TARGET=11.0

rustup target add aarch64-apple-darwin x86_64-apple-darwin

echo "Building the Apple Silicon slice."
( cd "${root}/window" && cargo build --release --locked --target aarch64-apple-darwin )

echo "Building the Intel slice."
( cd "${root}/window" && cargo build --release --locked --target x86_64-apple-darwin )

out="${root}/window/target/macos-release"
rm -rf "${out}"
mkdir -p "${out}"

arm_bin="${root}/window/target/aarch64-apple-darwin/release/umi-window"
intel_bin="${root}/window/target/x86_64-apple-darwin/release/umi-window"
if [[ ! -f "${arm_bin}" ]]; then
  echo "No Apple Silicon binary at ${arm_bin}." >&2
  exit 1
fi
if [[ ! -f "${intel_bin}" ]]; then
  echo "No Intel binary at ${intel_bin}." >&2
  exit 1
fi

universal="${out}/umi-window-universal"
lipo -create "${arm_bin}" "${intel_bin}" -output "${universal}"

archs="$(lipo -archs "${universal}")"
echo "lipo -archs: ${archs}"
case "${archs}" in
  *arm64*) ;;
  *)
    echo "The universal binary has no arm64 slice." >&2
    exit 1
    ;;
esac
case "${archs}" in
  *x86_64*) ;;
  *)
    echo "The universal binary has no x86_64 slice." >&2
    exit 1
    ;;
esac

stage="${out}/UMI_${version}_macos"
app="${stage}/UMI.app"
mkdir -p "${app}/Contents/MacOS" "${app}/Contents/Resources"

cp "${universal}" "${app}/Contents/MacOS/umi-window"
chmod 755 "${app}/Contents/MacOS/umi-window"

cat > "${app}/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key>
  <string>umi-window</string>
  <key>CFBundleIdentifier</key>
  <string>local.umi.window</string>
  <key>CFBundleName</key>
  <string>UMI</string>
  <key>CFBundleDisplayName</key>
  <string>UMI</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleIconFile</key>
  <string>icon</string>
  <key>CFBundleShortVersionString</key>
  <string>${version}</string>
  <key>CFBundleVersion</key>
  <string>${version}</string>
  <key>LSMinimumSystemVersion</key>
  <string>11.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSPrincipalClass</key>
  <string>NSApplication</string>
</dict>
</plist>
PLIST

# The source picture is 512 by 512 pixels. Every size below is that small or
# smaller, so the picture is never enlarged.
iconset="${out}/icon.iconset"
rm -rf "${iconset}"
mkdir -p "${iconset}"
source_icon="${root}/window/icons/icon.png"
sips -z 16 16 "${source_icon}" --out "${iconset}/icon_16x16.png" >/dev/null
sips -z 32 32 "${source_icon}" --out "${iconset}/icon_16x16@2x.png" >/dev/null
sips -z 32 32 "${source_icon}" --out "${iconset}/icon_32x32.png" >/dev/null
sips -z 64 64 "${source_icon}" --out "${iconset}/icon_32x32@2x.png" >/dev/null
sips -z 128 128 "${source_icon}" --out "${iconset}/icon_128x128.png" >/dev/null
sips -z 256 256 "${source_icon}" --out "${iconset}/icon_128x128@2x.png" >/dev/null
sips -z 256 256 "${source_icon}" --out "${iconset}/icon_256x256.png" >/dev/null
sips -z 512 512 "${source_icon}" --out "${iconset}/icon_256x256@2x.png" >/dev/null
sips -z 512 512 "${source_icon}" --out "${iconset}/icon_512x512.png" >/dev/null
iconutil -c icns "${iconset}" -o "${app}/Contents/Resources/icon.icns"
rm -rf "${iconset}"

codesign --force --deep --sign - "${app}"
codesign --verify --deep --strict --verbose=2 "${app}"

cat > "${stage}/READ ME FIRST.txt" <<'README'
UMI for macOS
=============

What this is

UMI keeps your notes in one encrypted file on your own Mac. It hands them to
your AI when you press Copy. Nothing is sent anywhere by UMI.


Why macOS shows a warning

This build is not notarized by Apple, so macOS blocks the first launch. It
carries only a free ad hoc signature. An ad hoc signature is a local mark that
says the app was not changed after it was built. It is not an Apple check.


How to open it

1. Unzip the download, then drag UMI.app into the Applications folder.
2. Double-click UMI. macOS blocks it. Close the message.
3. Open System Settings, then Privacy & Security, scroll down, and press
   "Open Anyway" next to the UMI message. Enter your Mac password if asked.
   On macOS 14 and older, right-click UMI.app, choose Open, then Open, also
   works. On macOS 15 and newer it does not.
4. Or, in Terminal, run this one line:
   xattr -dr com.apple.quarantine /Applications/UMI.app


Where your memory lives

The folder is ~/Library/Application Support/UMI/. It holds memory.sqlite and
memory.sqlite.key. The key file sits beside the memory file. Back up both
together. The memory file alone cannot be opened. A copy of both files
together can be.


About this build

This Mac build is a preview. It has been tested only on test machines, not yet
on many Macs. Tell the person who gave it to you if something breaks.


日本語
======

これは何か

UMI は、あなたのメモを、あなたの Mac の中の一つの暗号化されたファイルに
保存します。「コピー」を押すと、その内容をあなたの AI に渡します。UMI がどこかへ
送ることはありません。


macOS が警告を出す理由

このビルドは Apple の公証を受けていないため、macOS は最初の起動を止めます。
このビルドにあるのは無料のアドホック署名だけです。アドホック署名は、ビルドした
後にアプリが変更されていないことを Mac の中で示す印です。Apple による確認では
ありません。


開き方

1. ダウンロードした zip を展開し、UMI.app を Applications フォルダに
   ドラッグします。
2. UMI をダブルクリックします。macOS が止めるので、メッセージを閉じます。
3. システム設定を開き、プライバシーとセキュリティを選び、下にスクロールして、
   UMI のメッセージの横にある「このまま開く」を押します。パスワードを求められた
   ら入力します。macOS 14 以前では、UMI.app を右クリックして「開く」を選び、
   もう一度「開く」を押しても開けます。macOS 15 以降ではこの方法は使えません。
4. または、ターミナルで次の 1 行を実行します。
   xattr -dr com.apple.quarantine /Applications/UMI.app


メモリの保存場所

保存場所は ~/Library/Application Support/UMI/ です。この中に memory.sqlite と
memory.sqlite.key があります。キーのファイルはメモリのファイルの隣にあります。
2 つを一緒にバックアップしてください。メモリのファイルだけでは開けません。
2 つを一緒にコピーしたものは開けます。


このビルドについて

この Mac 版はプレビューです。テスト用の機械でだけ確認していて、まだ多くの Mac
では試していません。不具合があれば、このアプリを渡した人に知らせてください。

日本語は母語話者の確認がまだです。
README

(
  cd "${out}"
  ditto -c -k --sequesterRsrc --keepParent "UMI_${version}_macos" "UMI_${version}_macos.zip"
)

(
  cd "${out}"
  shasum -a 256 "UMI_${version}_macos.zip" > "UMI_${version}_macos.zip.sha256"
)

zip_path="${out}/UMI_${version}_macos.zip"
sha_path="${zip_path}.sha256"
if [[ ! -f "${zip_path}" ]]; then
  echo "No zip was produced at ${zip_path}." >&2
  exit 1
fi
if [[ ! -f "${sha_path}" ]]; then
  echo "No checksum file was produced at ${sha_path}." >&2
  exit 1
fi

echo
echo "Zip: ${zip_path}"
echo "SHA-256 file: ${sha_path}"
echo "lipo -archs: ${archs}"
echo "Checksum: $(cat "${sha_path}")"
echo
echo "This build is not notarized by Apple. The read-me in the zip explains the first launch."
