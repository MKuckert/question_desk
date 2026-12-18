#!/usr/bin/env bash
# Captures a screenshot of a private Question Desk instance's window, and only that window.
#
# Usage: tools/screenshot.sh [-o OUT.png] [-d DATA_DIR] [-s WIDTHxHEIGHT] [-t light|dark] [DEMO_ROUND...]
#
#   -o OUT.png    where to write the PNG (default: /tmp/question-desk-<time>-<pid>.png)
#   -s WxH        window size in points, e.g. 520x700 (default: the app's 1100x800)
#   -t THEME      light or dark (default: follow the system)
#   -d DATA_DIR   XDG data home for the instance; its rounds are in
#                 DATA_DIR/question-desk/rounds/ (default: a fresh temp dir, so
#                 screenshots never touch the user's History)
#   DEMO_ROUND    arguments for `demo-client`, e.g. `all` or `grilling emoji`;
#                 without them, the window shows the rounds in DATA_DIR (or the empty state)
#
# Every run builds and starts its own instance of target/release/question-desk on a free
# port, with its own config, data and home dirs, and stops it afterwards. It runs next to
# the user's Question Desk, and several runs can go in parallel; neither touches the
# user's rounds, settings, or saved window state.
#
# The window is found by the instance's process id through CoreGraphics, not through
# System Events: the nono sandbox blocks Apple Events. The capture is always
# `screencapture -l <window id>`; if the instance shows no window, the script fails
# rather than capture the screen.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="/tmp/question-desk-$(date +%Y%m%d-%H%M%S)-$$.png"

if [[ "${1:-}" == "-h" || "${1:-}" == "--help" ]]; then
  sed -n '2,23p' "$0" | sed 's/^# \{0,1\}//'
  exit 0
fi
DATA=""
SIZE=""
THEME=""
while [[ "${1:-}" == "-o" || "${1:-}" == "-d" || "${1:-}" == "-s" || "${1:-}" == "-t" ]]; do
  case "$1" in
    -o) OUT="$2" ;;
    -d) DATA="$2" ;;
    -s) SIZE="$2" ;;
    -t) THEME="$2" ;;
  esac
  shift 2
done
# The app ignores a relative XDG_DATA_HOME and would use the real data dir instead.
if [[ -n "$DATA" && "$DATA" != /* ]]; then
  DATA="$PWD/$DATA"
fi
if [[ -n "$SIZE" && ! "$SIZE" =~ ^[0-9]+x[0-9]+$ ]]; then
  echo "screenshot: -s takes WIDTHxHEIGHT, e.g. 520x700" >&2
  exit 1
fi
case "$THEME" in
  "") ;;
  light) THEME=Light ;;
  dark) THEME=Dark ;;
  *) echo "screenshot: -t takes light or dark" >&2; exit 1 ;;
esac

WORK="$(mktemp -d)"
DATA="${DATA:-$WORK/data}"
PIDS=()
cleanup() {
  for pid in ${PIDS[@]+"${PIDS[@]}"}; do kill "$pid" 2>/dev/null || true; done
  rm -rf "$WORK"
}
trap cleanup EXIT

# The first on-screen, normal-layer window of the given process.
cat >"$WORK/winid.swift" <<'EOF'
import CoreGraphics
let pid = Int(CommandLine.arguments[1])!
let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
for w in list where (w[kCGWindowOwnerPID as String] as? Int) == pid
    && (w[kCGWindowLayer as String] as? Int) == 0 {
    print(w[kCGWindowNumber as String]!)
    break
}
EOF
swiftc -O -o "$WORK/winid" "$WORK/winid.swift" 2>"$WORK/swiftc.log" || {
  cat "$WORK/swiftc.log" >&2
  exit 1
}

# A locked Mac gives out no window images, so fail early with the actual reason.
cat >"$WORK/locked.swift" <<'EOF'
import CoreGraphics
let session = CGSessionCopyCurrentDictionary() as? [String: Any] ?? [:]
print((session["CGSSessionScreenIsLocked"] as? Bool) == true ? "locked" : "unlocked")
EOF
swiftc -O -o "$WORK/locked" "$WORK/locked.swift" 2>"$WORK/swiftc.log" || {
  cat "$WORK/swiftc.log" >&2
  exit 1
}
if [[ "$("$WORK/locked")" == "locked" ]]; then
  echo "screenshot: the screen is locked; windows cannot be captured until it is unlocked" >&2
  exit 1
fi

# The app rejects `port = 0`, so ask the OS for a free port. Another process could take it
# before the app binds it; the app then logs the error and the readiness check below fails.
PORT="$(python3 -I -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')"
URL="http://127.0.0.1:$PORT/mcp"
mkdir -p "$WORK/config/question-desk" "$WORK/home"
printf 'port = %s\n' "$PORT" >"$WORK/config/question-desk/config.toml"
# eframe restores the window size and egui's theme preference from its saved state in the
# (temporary) home dir.
ENTRIES=()
if [[ -n "$SIZE" ]]; then
  ENTRIES+=("$(printf '"window": "(normal_geometry:(outer_position_pixels:None,scale_factor:2.0,inner_size_points:(x:%s.0,y:%s.0)),fullscreen:false,maximized:false)"' \
    "${SIZE%x*}" "${SIZE#*x}")")
fi
if [[ -n "$THEME" ]]; then
  ENTRIES+=("$(printf '"egui": "(options:(theme_preference:%s))"' "$THEME")")
fi
if [[ ${#ENTRIES[@]} -gt 0 ]]; then
  STATE="$WORK/home/Library/Application Support/question-desk"
  mkdir -p "$STATE"
  (IFS=,; printf '{%s}\n' "${ENTRIES[*]}") >"$STATE/app.ron"
fi

(cd "$ROOT" && cargo build --release --bins --quiet)
# HOME too: on macOS eframe keeps window size and zoom under ~/Library, not the XDG dirs.
HOME="$WORK/home" XDG_CONFIG_HOME="$WORK/config" XDG_DATA_HOME="$DATA" \
  "$ROOT/target/release/question-desk" >"$WORK/app.log" 2>&1 &
APP=$!
PIDS+=("$APP")

server_up() { curl -s -o /dev/null -X POST "$URL"; }
for _ in $(seq 1 100); do
  server_up && break
  kill -0 "$APP" 2>/dev/null || break
  sleep 0.1
done
if ! server_up || ! grep -q "listening on $URL" "$WORK/app.log"; then
  echo "screenshot: the app did not start on port $PORT" >&2
  cat "$WORK/app.log" >&2
  exit 1
fi

if [[ $# -gt 0 ]]; then
  # The demo client blocks until its rounds are answered; it is stopped on exit.
  "$ROOT/target/release/demo-client" --url "$URL" "$@" >"$WORK/demo.log" 2>&1 &
  PIDS+=($!)
fi

ID=""
for _ in $(seq 1 50); do
  ID="$("$WORK/winid" "$APP")"
  [[ -n "$ID" ]] && break
  sleep 0.2
done
if [[ -z "$ID" ]]; then
  echo "screenshot: no on-screen window of the Question Desk instance (pid $APP)" >&2
  exit 1
fi

# Give new rounds time to arrive and render.
sleep 2
# screencapture warns "sandbox_extension_issue_file failed" inside nono; that is harmless,
# so its output is shown only when the capture fails.
if ! screencapture -x -o -l"$ID" "$OUT" 2>"$WORK/capture.log" || [[ ! -s "$OUT" ]]; then
  grep -v sandbox_extension_issue_file "$WORK/capture.log" >&2 || true
  echo "screenshot: capture failed; \"could not create image from window\" usually means" \
    "the app running this script lacks the Screen Recording permission" >&2
  exit 1
fi
echo "$OUT"
