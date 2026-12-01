#!/usr/bin/env bash
# Writes world.json: Hopp's first course as the page sees it in one frame, from a copy of
# modules/hopp in a temporary folder. modules/hopp is not touched (CLAUDE.md: Hopp is the
# owner's game).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cp -r "$root/modules/hopp" "$work/hopp"
cd "$work/hopp"
rm -rf target
# The library as an rlib with its modules visible, and the SDK from the repository.
sed -i 's#crate-type = \["cdylib"\]#crate-type = ["rlib"]#' Cargo.toml
sed -i "s#path = \"../../crates/vy-sdk\"#path = \"$root/crates/vy-sdk\"#" Cargo.toml
sed -i 's/^mod \([a-z]*\);/pub mod \1;/' src/lib.rs
sed -i 's/^const \(EYE_BACK\|EYE_UP\|LOOK_UP\|LOOK_AHEAD\):/pub const \1:/' src/lib.rs
sed -i 's/^fn grid(/pub fn grid(/; s/^fn part(/pub fn part(/' src/scene.rs
mkdir -p examples
cp "$here/dump.rs" examples/dump.rs
CARGO_TARGET_DIR="$work/target" cargo run -q --example dump > "$here/world.json"
echo "wrote $here/world.json"
