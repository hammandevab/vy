#!/usr/bin/env bash
# What Kullen's dearest frame costs: four heroes and three guards close together where the grass is
# thickest, the eye going round them, in ten places (modules/kullen/src/crowd.rs).
#
#   tools/crowd_fuel.sh [MOST]
#
# Builds that page beside the ordinary one (target/crowd, nothing else is touched), runs it with
# `vy-cli conformance --frames` and says what the dearest frame of each place cost and what for.
# It fails when one costs more than MOST: 7 300 000 when nothing else is said. A client gives a
# frame 8 000 000 on average and stops a page that goes on past that (SPEC-5.3.3).
# VY_CLI is the client to run, when it is built already.
set -euo pipefail
cd "$(dirname "$0")/.."
most=${1:-7300000}
at=$PWD/target/crowd
mkdir -p "$at/conformance/golden" "$at/target/wasm"
(cd modules/kullen && CARGO_TARGET_DIR="$at/build" cargo build --release --locked --quiet \
  --target wasm32-unknown-unknown --features crowd,spans)
cp "$at/build/wasm32-unknown-unknown/release/kullen.wasm" "$at/target/wasm/kullen.wasm"
ln -sfn "$PWD/modules" "$at/modules"
ln -sfn "$PWD/conformance/manifests" "$at/conformance/manifests"
if [ -z "${VY_CLI:-}" ]; then
  cargo build --release --locked --quiet -p vy-cli
  VY_CLI=target/release/vy-cli
fi
python3 - conformance/cases.toml "$at/conformance/cases.toml" <<'P'
import re, sys
case = next(c for c in open(sys.argv[1]).read().split('[[case]]') if 'name = "kullen-1280x800@1"' in c)
case = case[:case.index('\n]\n', case.index('events = [')) + 3]
case = re.sub(r'(?m)^frames = \d+', 'frames = 1700', re.sub(r'(?m)^semantic = .*\n', '', case))
# Into the game, and nobody touches a key.
case = re.sub(r'(?m)^  \{kind = "key_.*\n', '', case)
open(sys.argv[2], 'w').write('[[case]]' + case)
P
# There is no golden picture of it: what it says of that is not what is asked here.
"$VY_CLI" conformance --root "$at" --frames "$at/frames.jsonl" kullen > "$at/said.txt" 2>&1 || true
python3 - "$at/frames.jsonl" "$most" <<'P'
import json, sys
rows, most = [json.loads(line) for line in open(sys.argv[1])], int(sys.argv[2])
if len(rows) < 1700:
    sys.exit(f'only {len(rows)} frames: the page was stopped, see target/crowd/said.txt')
game = rows[200:]
for k in range(0, len(game), 150):
    row = max(game[k:k + 150], key=lambda r: r['fuel'])
    parts = sorted(((v, n) for n, v in row.get('parts', {}).items()), reverse=True)[:6]
    print(f"frame {row['frame']:5}: {row['fuel'] / 1e6:.2f}  " + ', '.join(f'{n} {v / 1e6:.2f}' for v, n in parts))
worst = max(game, key=lambda r: r['fuel'])
print(f"dearest {worst['fuel'] / 1e6:.2f} million of {most / 1e6:.2f}, half of them under {sorted(r['fuel'] for r in game)[len(game) // 2] / 1e6:.2f}")
sys.exit(worst['fuel'] > most)
P
