#!/usr/bin/env bash
# The release of one target, as .github/workflows/release.yml builds it and as anyone can
# build it again from the same commit (SPEC-9.7.1, docs/RELEASING.md):
#
#   tools/build_release.sh <target> <stage-dir> [client]
#
# builds vy-cli, vy-dev, vy-publish and vy-serve in one cargo call and vy-shell in a second
# (features unify within a call, and vy-cli's vy-shell has no window), --release --locked
# --target <target>, and puts the five binaries, studio.vyp (tools/build_studio.sh) and
# LICENSE in <stage-dir>, which must be empty or not exist. tools/repro_env.sh makes the
# bytes independent of the checkout's path, the user and the time; two builds of the same
# commit on the same class of machine give the same binaries. studio.vyp is signed with a
# throwaway key, so it is the same package identity (`vy-publish inspect`), not the same
# bytes.
#
# With `client` as a third argument only vy-shell is built, the same way, and it alone is
# put in <stage-dir>: the other architecture's half of the universal Vy.app
# (tools/macos_app.sh).
set -euo pipefail
case "$#:${3:-}" in
  2: | 3:client) ;;
  *) echo "usage: tools/build_release.sh <target> <stage-dir> [client]" >&2; exit 2 ;;
esac
only_client=${3:-}
target=$1
mkdir -p "$2"
stage=$(cd "$2" && pwd)
cd "$(dirname "$0")/.."
. tools/repro_env.sh
if [ -n "$(ls -A "$stage")" ]; then
  echo "error: $stage is not empty" >&2
  exit 1
fi

ext=""
case "$target" in *windows*) ext=.exe ;; esac
# MSVC's linker stamps the PE header with the time; /Brepro puts a hash of the
# image there instead. On macOS two checkouts gave binaries that differed only in
# LC_UUID and in the signature hash over it (CI's repro job). Apple's linker makes
# the UUID from what it links, and the one thing there that names the checkout is
# the debug map (object paths under target/, file times), which the release profile
# strips afterwards: -S links without the map and ZERO_AR_DATE zeroes the times.
# Only the two native builds get these flags: exported, they would reach the wasm
# link of studio below, and rust-lld takes /Brepro for a file.
native_flags=$CARGO_ENCODED_RUSTFLAGS
case "$target" in
  *-windows-msvc) native_flags="$native_flags$repro_sep-Clink-arg=/Brepro" ;;
  *-apple-darwin)
    native_flags="$native_flags$repro_sep-Clink-arg=-Wl,-S"
    export ZERO_AR_DATE=1
    ;;
esac
out=${CARGO_TARGET_DIR:-target}/$target/release
if [ -n "$only_client" ]; then
  CARGO_ENCODED_RUSTFLAGS=$native_flags \
    cargo build --release --locked --target "$target" -p vy-shell
  cp "$out/vy-shell$ext" "$stage/"
  ls -l "$stage"
  exit 0
fi
CARGO_ENCODED_RUSTFLAGS=$native_flags \
  cargo build --release --locked --target "$target" -p vy-cli -p vy-dev -p vy-publish -p vy-serve
CARGO_ENCODED_RUSTFLAGS=$native_flags \
  cargo build --release --locked --target "$target" -p vy-shell
for bin in vy-cli vy-dev vy-publish vy-serve vy-shell; do
  cp "$out/$bin$ext" "$stage/"
done
VY_PUBLISH="$out/vy-publish$ext" tools/build_studio.sh "$stage/studio.vyp" > /dev/null
cp LICENSE "$stage/"
# The measured ear in vy-shell and vy-cli is someone else's work, under Apache 2.0.
cp crates/vy-audio/LICENSE-SADIE-II "$stage/"
ls -l "$stage"
