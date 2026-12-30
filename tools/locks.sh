#!/usr/bin/env bash
# Every Cargo.lock in the repository says what its Cargo.toml asks for. The
# modules and the side tools have their own, outside the workspace, and a new
# crate in the client reaches them without anybody's build saying so.
set -euo pipefail
cd "$(dirname "$0")/.."
locks=$(git ls-files "*Cargo.lock")
[ -n "$locks" ] || { echo "no lock files found" >&2; exit 1; }
stale=0
while read -r lock; do
  if ! (cd "$(dirname "$lock")" && cargo metadata --locked --format-version 1 > /dev/null); then
    echo "$lock: see above; if it is stale, run cargo metadata in its directory, without --locked" >&2
    stale=1
  fi
done <<< "$locks"
exit "$stale"
