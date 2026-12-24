#!/usr/bin/env bash
# Writes mall/, the project one starts from with only a repository and a host
# (docs/RAILWAY.md): what `vy-dev new min-sida` writes, with the SDK and the
# tools at <commit>. That commit has to be on GitHub: the host fetches it.
#
#   tools/mall.sh <commit>
#
# mall/README.md is not the scaffold's and stays as it is.
set -euo pipefail
cd "$(dirname "$0")/.."
commit=$(git rev-parse --verify "${1:?the commit to pin}^{commit}")
new=$(mktemp -d)
trap 'rm -rf "$new"' EXIT
VY_BUILD_COMMIT="$commit" cargo build --locked -q -p vy-dev
dev="${CARGO_TARGET_DIR:-target}/debug/vy-dev"
dev=$(realpath "$dev")
(cd "$new" && "$dev" new min-sida > /dev/null)
cp -R "$new/min-sida/." mall/
echo "mall/ is at $commit"
