#!/usr/bin/env bash
# Build Vy.app, the client as a macOS application, from one vy-shell binary or
# from two of different architectures, which become one universal binary:
#
#   tools/macos_app.sh <out-dir> <version> <vy-shell> [<vy-shell of the other architecture>]
#
# <version> is the release's, as 0.3.0 or 0.4.0-rc.1. <out-dir>/Vy.app is replaced. The bundle is the client alone: the binary
# (it starts itself as each tab's process), tools/macos/Info.plist with the
# version written in, and the icon made from tools/macos/icon-1024.png.
#
# Signing. Without MACOS_SIGN_IDENTITY the bundle gets an ad hoc signature,
# which is what an Apple Silicon Mac needs to run it at all and what seals
# the bundle's files. It is not a Developer ID: on a Mac that downloaded the
# app, Gatekeeper asks before the first start (docs/MAC.md). With
# MACOS_SIGN_IDENTITY (and MACOS_KEYCHAIN for the keychain that
# holds it) the bundle is signed with that identity, the hardened runtime
# and tools/macos-entitlements.plist, ready for notarization.
#
# Runs on macOS only: lipo, sips, iconutil, plutil and codesign are Apple's.
set -euo pipefail

usage() {
  echo "usage: tools/macos_app.sh <out-dir> <version> <vy-shell> [<vy-shell of the other architecture>]" >&2
  exit 2
}
[ $# -ge 3 ] && [ $# -le 4 ] || usage
if [ "$(uname -s)" != Darwin ]; then
  echo "error: tools/macos_app.sh runs on macOS (it needs lipo, iconutil and codesign)" >&2
  exit 1
fi
out=$1
version=$2
given=$2
shift 2
# A bundle's version is digits and dots; of a pre-release such as 0.4.0-rc.1
# the app carries what is before the hyphen.
version=${version%%-*}
case "$version" in
  '' | *[!0-9.]*)
    echo "error: version '$given': digits and dots, and at most a suffix after a hyphen" >&2
    exit 1
    ;;
esac
for bin in "$@"; do
  [ -f "$bin" ] || { echo "error: $bin: no such file" >&2; exit 1; }
done
root=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$out"
out=$(cd "$out" && pwd)
app=$out/Vy.app
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
if [ $# -eq 2 ]; then
  lipo -create -output "$app/Contents/MacOS/vy-shell" "$1" "$2"
else
  cp "$1" "$app/Contents/MacOS/vy-shell"
fi
chmod 755 "$app/Contents/MacOS/vy-shell"
# The licence of the measured ear in vy-audio goes with the binary.
cp "$root/crates/vy-audio/LICENSE-SADIE-II" "$app/Contents/Resources/"

sed "s/@VERSION@/$version/g" "$root/tools/macos/Info.plist" > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist" > /dev/null

# The sizes an .icns holds, each at 1x and 2x.
iconset=$tmp/Vy.iconset
mkdir "$iconset"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$root/tools/macos/icon-1024.png" \
    --out "$iconset/icon_${size}x${size}.png" > /dev/null
  double=$((size * 2))
  sips -z "$double" "$double" "$root/tools/macos/icon-1024.png" \
    --out "$iconset/icon_${size}x${size}@2x.png" > /dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/Vy.icns"

identity=${MACOS_SIGN_IDENTITY:-}
if [ -z "$identity" ]; then
  codesign --force --sign - "$app"
  signed="ad hoc"
else
  keychain=()
  if [ -n "${MACOS_KEYCHAIN:-}" ]; then
    keychain=(--keychain "$MACOS_KEYCHAIN")
  fi
  codesign --force --timestamp --options runtime \
    --entitlements "$root/tools/macos-entitlements.plist" \
    ${keychain[@]+"${keychain[@]}"} --sign "$identity" "$app"
  signed=$identity
fi
codesign --verify --strict --verbose=2 "$app"

echo "$app: version $version, $(lipo -archs "$app/Contents/MacOS/vy-shell"), signed: $signed"
