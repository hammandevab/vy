#!/usr/bin/env bash
# W0 of docs/webb: build the core module (the client's rules, the fuel rewrite and vy-render
# for wasm32) and the pages the tests run.
#
#   tools/webb-prov/build.sh [module...]     (hello text dashboard)
#
# The core lands in $CARGO_TARGET_DIR (or tools/webb-prov/target)/wasm32-unknown-unknown/
# release/vy_webb_prov.wasm, the pages in target/wasm/ as tools/build_modules.sh builds them.
# Then:
#   node tools/webb-prov/test/fuel.mjs       fuel and images in Node, against vy-cli
#   node tools/webb-prov/test/browser.mjs    images on a canvas in Chrome without a window
#   node tools/webb-prov/test/serve.mjs      the web view at http://127.0.0.1:8080/?page=hello
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
if [ $# -eq 0 ]; then
  set -- hello text dashboard
fi
(cd "$here" && cargo build --release --locked --target wasm32-unknown-unknown)
# tools/build_modules.sh builds each page in its own target dir and copies it to target/wasm.
(cd "$root" && env -u CARGO_TARGET_DIR tools/build_modules.sh "$@")
