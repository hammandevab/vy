#!/usr/bin/env bash
# The web view's files into <out-dir>/webb/, where vy-serve serves them under /webb/<page>
# (docs/webb/W2.md, docs/webb/W3.md): the core, tools/webb-prov built for wasm32, and the
# seven files around it, each with its gzip beside it (`gzip -9 -n`, no name or time in it).
# tools/publish_site.sh runs it for the public site, after it has seen that the core is
# current; a project's own Dockerfile (`vy-dev new`, docs/RAILWAY.md) runs it with the core
# it has just built.
#
#   tools/webb_site.sh <core.wasm> <out-dir>
set -euo pipefail
if [ $# -ne 2 ]; then
  echo "usage: tools/webb_site.sh <core.wasm> <out-dir>" >&2
  exit 2
fi
core=$1
out=$2
web="$(cd "$(dirname "$0")" && pwd)/webb-prov/web"
if [ ! -s "$core" ]; then
  echo "error: $core: no core (tools/webb-prov/build.sh)" >&2
  exit 1
fi
mkdir -p "$out/webb"
for f in viewer.mjs vy-webb.mjs vy-webb-worker.mjs vy-webb-gl.mjs webb.css konto.mjs konto.css bygg.mjs; do
  cp "$web/$f" "$out/webb/$f"
done
cp "$core" "$out/webb/vy-webb.wasm"
# The licence of the measured ear in the core goes with it.
cp "$web/../../../crates/vy-audio/LICENSE-SADIE-II" "$out/webb/LICENSE-SADIE-II.txt"
for f in viewer.mjs vy-webb.mjs vy-webb-worker.mjs vy-webb-gl.mjs webb.css konto.mjs konto.css bygg.mjs vy-webb.wasm LICENSE-SADIE-II.txt; do
  gzip -9 -n -c "$out/webb/$f" > "$out/webb/$f.gz"
done
