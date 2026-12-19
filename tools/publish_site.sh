#!/usr/bin/env bash
# Publish the reference site: build every module, sign the drafts in
# conformance/manifests/ into <out-dir>/<name>.vyp, render a preview of each
# page into <out-dir>/previews/<name>.png and write the publisher key file to
# <out-dir>/dev.key.pub. The Dockerfile runs this script; so can you:
#
#   tools/publish_site.sh <out-dir> [key]
#
# <key> is the file `vy-publish keygen --out <key>` writes (a 32-byte seed) or
# that seed as 64 hex characters, which is what a build-system variable can
# hold. Without a key a temporary one is generated and discarded, so every run
# signs with a new key; a client that pinned the previous one sees the pages as
# untrusted until it forgets the pin (SPEC-7.4.2, 7.4.3). Keys are never
# written into <out-dir>; `*.key` is git-ignored.
#
# Previews are the first frame at 1280x800, scale 1, with the draft's resources
# in order (SPEC-4.5.1) and the capabilities it requests; `vy-cli render` is
# deterministic, so the PNG is the same on every machine (SPEC-11.3.1). A page
# that builds its world over its first frames is drawn at a later one
# (`preview_frames`): at the first, Tassar is two buttons over open water and
# Hopp 3D a haze.
#
# conformance/manifests/studio.json is skipped: Studio is local-only. It talks
# to the dev API of a running `vy-dev serve` on loopback, which `vy-dev` serves
# itself with the run's origin and key patched in (docs/DEVELOPING.md); it is
# not part of the public site.
#
# A draft whose page needs an ABI that no released client has is skipped too
# (`released` below; today Arena, which needs 1.6). It joins the site with the
# release that carries its ABI.
#
# Unless the draft is named in VY_SITE_AHEAD (names separated by spaces): the
# pages the owner has put on a site ahead of that release, to be tried there
# with a test build of the client. A released client rejects such a page
# before any of it runs and shows the page's fallback (SPEC-4.3.3,
# SPEC-8.3.1). A name that is not a draft with an unreleased ABI is an error,
# so a misspelt one does not publish a site without the page. Tassar was on
# the public server this way before v0.4.0 (docs/notes/tassar-pa-servern.md).
#
# A page that talks to its own server (Arena, docs/multiplayer/README.md) is fitted to the
# site: a page is not told where it was fetched from, so the origin in VY_SITE_ORIGIN
# (default http://localhost:8080, where `vy-serve` listens when nothing else is said) is
# written into its module and its manifest by `vy-publish build --origin`. Such a page is
# known by the origin block in its module. A page with a room module (modules/<name>/room)
# gets it, built as target/rooms/<name>.wasm, beside its package as
# <out-dir>/<name>.room.wasm, where `vy-serve` looks for it; one that is not built stops the
# script, and a file left in target/rooms by a module that has no room any more is not
# published. With VY_SITE_ROOMS=0 no room module is published: the pages are there, and the
# server has no rooms (the Dockerfile says when, and why).
#
#   tools/publish_site.sh --list      the names this run would publish
set -euo pipefail
cd "$(dirname "$0")/.."

usage() {
  echo "usage: tools/publish_site.sh <out-dir> [key]" >&2
  echo "       tools/publish_site.sh --list" >&2
  exit 2
}

# The ABI versions a released client has: 1.1 since v0.4.0 (SPEC-D.1.2), 1.2
# since v0.5.0 (SPEC-E.1.2), 1.3 since v0.6.0 (SPEC-F.1.2), 1.4 since v0.7.0
# (SPEC-G.1.2).
released=" 1.0 1.1 1.2 1.3 1.4 1.5 "

# The names of the drafts this run publishes, one per line in the order they
# are published; on stderr, which are left out for their ABI.
site_names() {
  local ahead=" ${VY_SITE_AHEAD:-} " named=" " draft name abi
  for draft in conformance/manifests/*.json; do
    name=$(basename "$draft" .json)
    # Local-only, see the header.
    [ "$name" = studio ] && continue
    abi=$(tr -d '\n\r' < "$draft" | sed -n 's/.*"abi"[[:space:]]*:[[:space:]]*"\([0-9.]*\)".*/\1/p')
    case "$released" in
      *" $abi "*) ;;
      *)
        case "$ahead" in
          *" $name "*) named="$named$name " ;;
          *)
            # Not before a client with its ABI is released, see the header.
            echo "not on the site: $name needs ABI ${abi:-?}" >&2
            continue
            ;;
        esac
        ;;
    esac
    printf '%s\n' "$name"
  done
  # The names as they are written: `*` is a wrong name, not the files here.
  set -f
  for name in ${VY_SITE_AHEAD:-}; do
    case "$named" in
      *" $name "*) ;;
      *)
        echo "error: VY_SITE_AHEAD names $name, which is not a draft that needs an ABI no released client has" >&2
        return 1
        ;;
    esac
  done
  set +f
}

# The frame a page's preview is taken at. Tassar has built its garden at
# frame 17, and frame 24 is what its first conformance case draws
# (conformance/cases.toml). Hopp 3D builds its first course over 571 frames
# and then needs no more: 1000 is the most the render runs, as in the page's
# conformance cases.
preview_frames() {
  case "$1" in
    tassar) echo 24 ;;
    hopp3d) echo 1000 ;;
    # Arena hands over a model a frame and asks for a room when it has all
    # seven: at frame 6 the arena is there, and the page has not yet been
    # told that there is no server to reach when a preview is drawn.
    arena) echo 6 ;;
    *) echo 1 ;;
  esac
}

if [ $# -eq 1 ] && [ "$1" = --list ]; then
  site_names
  exit
fi
[ $# -ge 1 ] && [ $# -le 2 ] || usage
out=$1
key=${2:-}
# Before the builds, so that a wrong name fails in a second.
names=$(site_names)

# Resource lines "path<TAB>w<TAB>h" of a draft in order; w and h are empty for
# a resource that is not an image. A draft is JSON where every resource is one
# `{...}` object without nested braces (vy_manifest::DraftResource is flat), so
# the objects can be cut out without a JSON parser; the count is checked
# against what vy-publish built.
draft_resources() {
  tr -d '\n\r' < "$1" | { grep -o '{[^{}]*"path"[^{}]*}' || true; } | while read -r obj; do
    path=$(printf '%s' "$obj" | sed -n 's/.*"path" *: *"\([^"]*\)".*/\1/p')
    w=$(printf '%s' "$obj" | sed -n 's/.*"w" *: *\([0-9][0-9]*\).*/\1/p')
    h=$(printf '%s' "$obj" | sed -n 's/.*"h" *: *\([0-9][0-9]*\).*/\1/p')
    printf '%s\t%s\t%s\n' "$path" "$w" "$h"
  done
}

# The capability names a draft requests, comma-separated, in draft order:
# the keys of the `capabilities` map, whose values are objects at most one
# level deep (SPEC-8.2.1).
draft_capabilities() {
  tr -d '\n\r' < "$1" \
    | sed -n 's/.*"capabilities" *: *\({\([^{}]*{[^{}]*}\)*[^{}]*}\).*/\1/p' \
    | { grep -o '"[a-z_]*" *: *{' || true; } \
    | sed 's/^"\([a-z_]*\)".*/\1/' \
    | paste -sd, -
}

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
# The key is checked before the builds so a wrong one fails in a second.
if [ -n "$key" ] && [ ! -f "$key" ]; then
  echo "error: $key: no such file" >&2
  exit 1
fi
if [ -n "$key" ] && [ "$(wc -c < "$key" | tr -d ' ')" -ne 32 ]; then
  hex=$(tr -d ' \n\r\t' < "$key")
  case "$hex" in
    *[!0-9a-fA-F]* | '')
      echo "error: $key is neither a 32-byte seed nor 64 hex characters" >&2
      exit 1
      ;;
  esac
  if [ "${#hex}" -ne 64 ]; then
    echo "error: $key: expected 64 hex characters, found ${#hex}" >&2
    exit 1
  fi
  (umask 077 && : > "$tmp/dev.key")
  for ((i = 0; i < 64; i += 2)); do printf "\\x${hex:i:2}"; done > "$tmp/dev.key"
  key=$tmp/dev.key
fi

# VY_SITE_PREBUILT=1: the tools and the modules are already built (by a step
# that never saw the key), and this run only signs, renders and packs. The
# release workflow uses it so that no build script runs with the signing key
# in its environment (granskning 0012:4).
bin=target/release
if [ "${VY_SITE_PREBUILT:-}" = 1 ]; then
  for f in "$bin/vy-publish" "$bin/vy-cli" target/wasm/hello.wasm; do
    [ -e "$f" ] || { echo "error: VY_SITE_PREBUILT=1 but $f is not built" >&2; exit 1; }
  done
else
  cargo build --release -p vy-publish -p vy-cli
  tools/build_modules.sh
fi

if [ -z "$key" ]; then
  "$bin/vy-publish" keygen --out "$tmp/dev.key" > /dev/null
  key=$tmp/dev.key
  echo "no key given: signing with a temporary key (vy-publish keygen --out dev.key for a stable one)"
fi

mkdir -p "$out/previews"
"$bin/vy-publish" pubkey --key "$key" --out "$out/dev.key.pub"
origin=${VY_SITE_ORIGIN:-http://localhost:8080}

count=0
for name in $names; do
  draft=conformance/manifests/$name.json
  module=target/wasm/$name.wasm
  fit=()
  if grep -a -q 'VY-SITE-ORIGIN ' "$module"; then
    fit=(--origin "$origin")
  fi
  # Before the page's package is written: a page is not left in the site
  # without the rules it asks for.
  rooms=0
  if [ -d "modules/$name/room" ] && [ "${VY_SITE_ROOMS:-1}" != 0 ]; then
    rooms=1
    if [ ! -f "target/rooms/$name.wasm" ]; then
      echo "error: modules/$name/room is not built: no target/rooms/$name.wasm (tools/build_modules.sh)" >&2
      exit 1
    fi
  fi
  # ${fit[@]+...}: an empty array is unset to the bash 3.2 of a Mac.
  report=$("$bin/vy-publish" build --manifest "$draft" --module "$module" --key "$key" --out "$out/$name.vyp" ${fit[@]+"${fit[@]}"})
  printf '%s\n' "$report"
  if [ "$rooms" = 1 ]; then
    cp "target/rooms/$name.wasm" "$out/$name.room.wasm"
    echo "room:     $out/$name.room.wasm"
  elif [ -d "modules/$name/room" ]; then
    echo "room:     left out of this site (VY_SITE_ROOMS=0)"
  fi
  built=$(printf '%s\n' "$report" | sed -n 's/.*, \([0-9][0-9]*\) resources,.*/\1/p')

  args=()
  found=0
  while IFS=$'\t' read -r path w h; do
    args+=(--resource "$(dirname "$draft")/$path")
    if [ -n "$w" ]; then
      args+=(--resource-size "${w}x${h}")
    fi
    found=$((found + 1))
  done < <(draft_resources "$draft")
  if [ -z "$built" ] || [ "$found" -ne "$built" ]; then
    echo "error: $draft: read $found resources but vy-publish built ${built:-?}" >&2
    exit 1
  fi
  caps=$(draft_capabilities "$draft")
  if [ -n "$caps" ]; then
    args+=(--grant "$caps")
  fi
  frames=$(preview_frames "$name")
  if [ "$frames" -gt 1 ]; then
    args+=(--frames "$frames")
  fi
  # Module and host log lines go to stderr; shown only when the render fails.
  if ! "$bin/vy-cli" render "$module" --out "$out/previews/$name.png" --size 1280x800 --scale 1 \
      ${args[@]+"${args[@]}"} 2> "$tmp/render.log"; then
    cat "$tmp/render.log" >&2
    exit 1
  fi
  count=$((count + 1))
done

# The web view (docs/webb/W2.md): the core, tools/webb-prov built for wasm32
# (tools/webb-prov/build.sh; the Dockerfile builds it in a step of its own), and
# the five files around it (vy-webb-gl.mjs since W3, docs/webb/W3.md), copied to
# <out-dir>/webb/, each with its gzip beside it
# (`gzip -9 -n`, no name or time in it), where vy-serve serves them under
# /webb/<page>. The core is looked for in $VY_WEBB_CORE, then where build.sh puts it.
# One older than a file its build read is refused, so that an old core is never
# published with new glue: the files are the ones cargo's dep-info beside it
# (vy_webb_prov.d) lists, and no other, so that a file the core does not read does
# not matter (granskning 0133, fynd 7). A core without its dep-info, or built from
# another checkout than this one, is refused too: nothing would say it is current. Without it the site is published without the web view,
# and this says so; with VY_SITE_WEBB=1 (the Dockerfile) a missing core stops the
# script, so that no image is built without it.
webb_core=""
for c in ${VY_WEBB_CORE:-} \
    "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/vy_webb_prov.wasm" \
    tools/webb-prov/target/wasm32-unknown-unknown/release/vy_webb_prov.wasm; do
  if [ -s "$c" ]; then webb_core=$c; break; fi
done
# The first file of the core's dep-info that is newer than the core, gone, or not in
# this checkout; nothing when the core is current. Cargo writes one line,
# `<core>: <file> <file> ...`, with a space in a name as `\ `.
webb_core_stale() {
  local core=$1 deps=${1%.wasm}.d here here_real line f
  if [ ! -s "$deps" ]; then
    echo "$deps (no dep-info beside the core)"
    return
  fi
  here=$(pwd)
  here_real=$(pwd -P)
  IFS= read -r line < "$deps" || true
  line=${line#*: }
  line=${line//\\ /$'\037'}
  local files=()
  read -r -a files <<< "$line"
  for f in ${files[@]+"${files[@]}"}; do
    f=${f//$'\037'/ }
    case "$f" in
      "$here"/* | "$here_real"/*) ;;
      /*)
        echo "$f (built from another checkout)"
        return
        ;;
      *) f="$here/$f" ;;
    esac
    if [ ! -e "$f" ] || [ "$f" -nt "$core" ]; then
      echo "$f"
      return
    fi
  done
}

if [ -n "$webb_core" ]; then
  stale=$(webb_core_stale "$webb_core")
  if [ -n "$stale" ]; then
    echo "error: the web view's core $webb_core is older than what it is built from: $stale; build it again (tools/webb-prov/build.sh)" >&2
    exit 1
  fi
  mkdir -p "$out/webb"
  for f in viewer.mjs vy-webb.mjs vy-webb-worker.mjs vy-webb-gl.mjs webb.css; do
    cp "tools/webb-prov/web/$f" "$out/webb/$f"
  done
  cp "$webb_core" "$out/webb/vy-webb.wasm"
  for f in viewer.mjs vy-webb.mjs vy-webb-worker.mjs vy-webb-gl.mjs webb.css vy-webb.wasm; do
    gzip -9 -n -c "$out/webb/$f" > "$out/webb/$f.gz"
  done
  echo "web view: $out/webb/ (the core from $webb_core)"
elif [ "${VY_SITE_WEBB:-}" = 1 ]; then
  echo "error: VY_SITE_WEBB=1 but the web view's core is not built (tools/webb-prov/build.sh)" >&2
  exit 1
else
  echo "web view: left out, its core is not built (tools/webb-prov/build.sh)"
fi

echo
echo "$count packages, $count previews and dev.key.pub in $out. Serve them with:"
echo "  cargo run --release -p vy-serve -- --dir $out --public-key $out/dev.key.pub --port 8080"
echo "then open http://localhost:8080/ in a browser or vy://localhost:8080/hello in Vy."
