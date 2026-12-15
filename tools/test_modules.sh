#!/usr/bin/env bash
# Run every module's own gates (SPEC-12.2.1): rustfmt without a diff, its native
# tests against the SDK mock, and clippy for wasm32-unknown-unknown without warnings.
# Modules are excluded from the workspace, so `cargo test --workspace` never sees them;
# CI runs this on every platform next to tools/build_modules.sh.
#
# Last, a size ceiling for a page that has one-line text fields only (granskning 0014:7):
# target/wasm/form.wasm, as tools/build_modules.sh built it, is at most 33 300 bytes; and one
# for Arena, the largest page, well under what a module may be (granskning 0099, fynd 5).
set -euo pipefail
cd "$(dirname "$0")/.."
status=0
for dir in modules/*/; do
  name=$(basename "$dir")
  # --all and --workspace: a module that keeps its rules and its room module in crates of
  # their own (modules/arena) has them tested with it; for the others they change nothing.
  # The workspace's test builds the rules with every feature its crates ask for (the room's
  # `fine`); the rules are tested once more alone, as the page has them.
  if (cd "$dir" \
      && cargo fmt --all --check --quiet \
      && cargo test --workspace --quiet 2>&1 | grep -E '^test result' \
      && { [ ! -f rules/Cargo.toml ] || cargo test -p "${name}-rules" --quiet 2>&1 | grep -E '^test result'; } \
      && cargo clippy --workspace --quiet --target wasm32-unknown-unknown -- -D warnings); then
    printf '%s: ok\n' "$name"
  else
    printf '%s: FAILED\n' "$name" >&2
    status=1
  fi
done
# ui::TextBox keeps its editing code in one non-generic `Field` and hands it the line mode as an
# argument, which is the same constant at every call of a page with one-line fields only; the
# compiler folds it and drops the multi-line half (wrapping, the vertical keys, the wheel, the
# scroll bar). Nothing else says that it does, so the size of such a page is the check.
form=target/wasm/form.wasm
form_max=33300
if [ ! -f "$form" ]; then
  printf 'error: %s is missing; run tools/build_modules.sh first\n' "$form" >&2
  status=1
else
  form_size=$(wc -c < "$form" | tr -d ' ')
  if [ "$form_size" -gt "$form_max" ]; then
    cat >&2 <<EOF
form.wasm: $form_size bytes, over its ceiling of $form_max: FAILED
  form has one-line text fields only, so the multi-line half of ui::TextBox (wrap_with,
  fit_prefix, the vertical keys, the wheel, the scroll bar) must not be in the module.
  About 6 500 bytes over what it was (32 636) means the compiler no longer folds the line
  mode away: look for a change that made it a field, a function pointer or a value read at
  run time in crates/vy-sdk/src/ui/textbox.rs, or for changed build settings (opt-level,
  lto, codegen-units, the toolchain); docs/notes/m5-polish.md, punkt 4, has the background.
  A smaller growth means the page or the SDK really grew: raise form_max in
  tools/test_modules.sh in the same commit and say why in its message.
EOF
    status=1
  else
    printf 'form.wasm: %s bytes (ceiling %s): ok\n' "$form_size" "$form_max"
  fi
fi
# Arena holds its figures, sounds and music in the module: a module is at most 8 MiB
# (SPEC-4.1.4, crates/vy-manifest MAX_MODULE_BYTES), and a page over it is refused by every
# client. The ceiling leaves about 1 MB under that, so that the way to room is taken before
# it is needed.
arena=target/wasm/arena.wasm
arena_max=7400000
if [ -f "$arena" ]; then
  arena_size=$(wc -c < "$arena" | tr -d ' ')
  if [ "$arena_size" -gt "$arena_max" ]; then
    cat >&2 <<EOF
arena.wasm: $arena_size bytes, over its ceiling of $arena_max: FAILED
  A module may be at most 8 388 608 bytes (SPEC-4.1.4); this ceiling keeps about 1 MB of it.
  Most of Arena is its data: the figures (res/figurer.vyf, 2.7 MB), the sounds (res/ljud.vyl)
  and the music. Make room first, for example by packing the figures smaller in the module
  (docs/reviews/0099-fraktionsklader.md, fynd 5, has the ways), then raise arena_max in
  tools/test_modules.sh in the same commit and say why in its message.
EOF
    status=1
  else
    printf 'arena.wasm: %s bytes (ceiling %s): ok\n' "$arena_size" "$arena_max"
  fi
fi
exit "$status"
