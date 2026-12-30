#!/usr/bin/env bash
# Writes mall/ and mall-spel/, the projects one starts from with only a repository
# and a host (docs/RAILWAY.md): what `vy-dev new min-sida` and `vy-dev new mitt-spel
# --game` write, with the SDK and the tools at <commit>. That commit has to be on
# GitHub: the host fetches it.
#
#   tools/mall.sh <commit>
#
# Their README.md are not the scaffold's and stay as they are.
set -euo pipefail
cd "$(dirname "$0")/.."
commit=$(git rev-parse --verify "${1:?the commit to pin}^{commit}")
# vy-dev gathers the SDK from the working tree: it has to be that commit's.
if ! git diff --quiet "$commit" -- crates/vy-sdk crates/vy-abi crates/vy-rules crates/vy-dev LICENSE; then
  echo "the SDK or vy-dev here is not that of $commit: commit, push and run it with the new one" >&2
  exit 1
fi
new=$(mktemp -d)
trap 'rm -rf "$new"' EXIT
VY_BUILD_COMMIT="$commit" cargo build --locked -q -p vy-dev
dev="${CARGO_TARGET_DIR:-target}/debug/vy-dev"
dev=$(realpath "$dev")
(cd "$new" && "$dev" new min-sida > /dev/null && "$dev" new mitt-spel --game > /dev/null)
mkdir -p mall mall-spel
# The SDK they carry (vy/) is this commit's, with nothing left of the last.
rm -rf mall/vy mall-spel/vy
cp -R "$new/min-sida/." mall/
cp -R "$new/mitt-spel/." mall-spel/
echo "mall/ and mall-spel/ are at $commit"
