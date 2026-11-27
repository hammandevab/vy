#!/usr/bin/env bash
# Start Vy.app the way a person does, through LaunchServices, on one page, and
# show that the windowed client came up and stays up:
#
#   tools/macos_smoke.sh <Vy.app> <vy://address | page.vyp> <out-prefix> [keys.applescript]
#
# It waits for the line the client writes when its window is shown and says
# how it presents, gives the page a few seconds, and then records what there
# is: <out-prefix>-1.png and -2.png (the screen, two seconds apart, so a page
# that animates shows as two different pictures), <out-prefix>.err (the
# client's stderr), <out-prefix>.txt (the processes, and what was checked).
# It fails when no window comes within a minute, when the client or its tab
# process is gone after the wait, or when the client does not end when asked.
#
# What it does not judge (granskning 0020:7): that the page loaded. A client
# that shows an error in its window passes; the caller checks the server's
# log for the page, and the pictures are there to be looked at. "The two
# pictures differ" compares the whole screen, the menu bar's clock included.
#
# With a fourth argument, that AppleScript is run once the window is up, to
# press keys as a person does (System Events); the pictures are taken after
# it. Whether the machine lets a script press keys is its own setting: when
# it does not, that is written down and the start is judged as without keys.
# "keys pressed" says that the script ran, not what the page did with them.
#
# CI's macOS runners have a logged-in desktop; this is what
# .github/workflows/macos-app.yml runs. Nobody clicks: it is a start, not a
# test of the pages.
set -euo pipefail
[ $# -eq 3 ] || [ $# -eq 4 ] || {
  echo "usage: tools/macos_smoke.sh <Vy.app> <address or file> <out-prefix> [keys.applescript]" >&2
  exit 2
}
keys=${4:-}
app=$(cd "$1" && pwd)
page=$2
case "$page" in vy://*) ;; *) page=$(cd "$(dirname "$page")" && pwd)/$(basename "$page") ;; esac
mkdir -p "$(dirname "$3")"
out=$(cd "$(dirname "$3")" && pwd)/$(basename "$3")
bin=$app/Contents/MacOS/vy-shell
data=$(mktemp -d)
: > "$out.err"
: > "$out.out"

running() { pgrep -f "$bin" || true; }
stop() {
  pkill -TERM -f "$bin" 2> /dev/null || true
  for _ in $(seq 1 40); do
    [ -z "$(running)" ] && return 0
    sleep 0.25
  done
  pkill -KILL -f "$bin" 2> /dev/null || true
  return 1
}
if [ -n "$(running)" ]; then
  echo "error: a client from $app is already running" >&2
  exit 1
fi

open -n --stdout "$out.out" --stderr "$out.err" --env "VY_DATA_DIR=$data" "$app" --args "$page"
shown=""
for _ in $(seq 1 120); do
  if grep -q "vy-shell: presentation:" "$out.err"; then shown=1; break; fi
  sleep 0.5
done
if [ -z "$shown" ]; then
  echo "error: no window within 60 s; the client said:" >&2
  cat "$out.err" >&2
  stop || true
  exit 1
fi
sleep 6
pressed=""
if [ -n "$keys" ]; then
  if osascript "$keys" 2> "$out.keys.err"; then
    pressed="keys pressed: $(basename "$keys")"
  else
    pressed="keys not pressed: $(tr '\n' ' ' < "$out.keys.err")"
  fi
fi

{
  echo "page: $page"
  [ -z "$pressed" ] || echo "$pressed"
  grep "vy-shell: presentation:" "$out.err"
  echo "architectures in the bundle: $(lipo -archs "$bin")"
  echo "this machine: $(uname -m), macOS $(sw_vers -productVersion)"
  echo "processes:"
  ps -o pid=,ppid=,rss=,args= -p "$(running | paste -sd, -)" | sed "s|$app|Vy.app|g"
} > "$out.txt"
count=$(running | wc -l | tr -d ' ')
status=0
if [ "$count" -lt 2 ]; then
  echo "error: $count client processes after the wait; a window and its tab are two" | tee -a "$out.txt" >&2
  status=1
fi

# Two pictures of the screen. Without the screen-recording permission the
# capture shows the desktop without windows; the pictures are evidence to
# look at, not something this script judges.
screencapture -x "$out-1.png" 2>> "$out.txt" || echo "screencapture failed" >> "$out.txt"
sleep 2
screencapture -x "$out-2.png" 2>> "$out.txt" || true
if [ -f "$out-1.png" ] && [ -f "$out-2.png" ]; then
  if cmp -s "$out-1.png" "$out-2.png"; then
    echo "the two pictures are the same" >> "$out.txt"
  else
    echo "the two pictures differ" >> "$out.txt"
  fi
fi

if stop; then
  echo "ended when asked (SIGTERM)" >> "$out.txt"
else
  echo "error: the client did not end within 10 s of SIGTERM" | tee -a "$out.txt" >&2
  status=1
fi
if grep -i -E "panicked|sandbox not applied|running unsandboxed" "$out.err" >> "$out.txt"; then
  echo "error: the client reported a problem on stderr (above)" | tee -a "$out.txt" >&2
  status=1
fi
cat "$out.txt"
exit "$status"
