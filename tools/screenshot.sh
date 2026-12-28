#!/usr/bin/env bash
# Captures a screenshot of a private Question Desk instance's window, and only that window.
#
# Usage: tools/screenshot.sh [-o OUT.png] [-d DATA_DIR] [-s WIDTHxHEIGHT] [DEMO_ROUND...]
#
#   -o OUT.png    where to write the PNG (default: /tmp/question-desk-<time>-<pid>.png)
#   -s WxH        window size in points, e.g. 520x700 (default: the app's 1100x800)
#   -d DATA_DIR   data home for the instance; its rounds are in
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
# On macOS, the window is found by the instance's process id through CoreGraphics, not
# through System Events: the nono sandbox blocks Apple Events. The capture is always
# `screencapture -l <window id>`; if the instance shows no window, the script fails
# rather than capture the screen.
#
# On Linux, every run starts its own virtual display (Xvfb) and captures the window there,
# never an existing display. No GPU is needed. On Debian and Ubuntu, install:
#   apt-get install xvfb imagemagick curl python3 libegl1 libxkbcommon-x11-0 libxcursor1 libxi6
set -euo pipefail

OS="$(uname)"
LINUX_SCALE=2
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="/tmp/question-desk-$(date +%Y%m%d-%H%M%S)-$$.png"

if [[ "${1:-}" == "-h" || "${1:-}" == "--help" ]]; then
  sed -n '2,26p' "$0" | sed 's/^# \{0,1\}//'
  exit 0
fi
DATA=""
SIZE=""
while [[ "${1:-}" == "-o" || "${1:-}" == "-d" || "${1:-}" == "-s" ]]; do
  case "$1" in
    -o) OUT="$2" ;;
    -d) DATA="$2" ;;
    -s) SIZE="$2" ;;
  esac
  shift 2
done
if [[ -n "$DATA" && "$DATA" != /* ]]; then
  DATA="$PWD/$DATA"
fi
if [[ -n "$SIZE" && ! "$SIZE" =~ ^[0-9]+x[0-9]+$ ]]; then
  echo "screenshot: -s takes WIDTHxHEIGHT, e.g. 520x700" >&2
  exit 1
fi

WORK="$(mktemp -d)"
DATA="${DATA:-$WORK/data}"
PIDS=()
cleanup() {
  for pid in ${PIDS[@]+"${PIDS[@]}"}; do kill "$pid" 2>/dev/null || true; done
  rm -rf "$WORK"
}
trap cleanup EXIT

prepare_macos() {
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
}

prepare_linux() {
  local missing="" tool lib package
  while read -r tool package; do
    command -v "$tool" >/dev/null || missing+="  $tool (package $package)"$'\n'
  done <<'EOF'
Xvfb xvfb
import imagemagick
identify imagemagick
curl curl
python3 python3
EOF
  if command -v python3 >/dev/null; then
    while read -r lib package; do
      python3 -I -c 'import ctypes, sys; ctypes.CDLL(sys.argv[1])' "$lib" 2>/dev/null ||
        missing+="  $lib (package $package)"$'\n'
    done <<'EOF'
libEGL.so.1 libegl1
libxkbcommon-x11.so.0 libxkbcommon-x11-0
libXcursor.so.1 libxcursor1
libXi.so.6 libxi6
EOF
  fi
  if [[ -n "$missing" ]]; then
    printf 'screenshot: missing on this machine (Debian/Ubuntu package names):\n%s' "$missing" >&2
    exit 1
  fi
}

# Without a window manager the window sits at the top left, and the mouse pointer starts in
# the middle of the display. At twice the window's size, the pointer hovers nothing.
start_display() {
  local width="${SIZE%x*}" height="${SIZE#*x}"
  width=$((2 * LINUX_SCALE * (${width:-0} > 1100 ? width : 1100)))
  height=$((2 * LINUX_SCALE * (${height:-0} > 800 ? height : 800)))
  # Without a cookie, Xvfb lets every local user see and control the window. This entry of
  # the Xauthority file format has the wildcard family and no display number, so it fits
  # the display whatever its number is.
  export XAUTHORITY="$WORK/xauthority"
  python3 -I -c '
import secrets, struct, sys
fields = [b"", b"", b"MIT-MAGIC-COOKIE-1", secrets.token_bytes(16)]
entry = b"\xff\xff" + b"".join(struct.pack(">H", len(f)) + f for f in fields)
open(sys.argv[1], "wb").write(entry)' "$XAUTHORITY"
  Xvfb -displayfd 1 -screen 0 "${width}x${height}x24" -nolisten tcp -auth "$XAUTHORITY" \
    >"$WORK/display" 2>"$WORK/xvfb.log" &
  local xvfb=$!
  PIDS+=("$xvfb")
  for _ in $(seq 1 100); do
    [[ -s "$WORK/display" ]] && break
    kill -0 "$xvfb" 2>/dev/null || break
    sleep 0.1
  done
  if [[ ! -s "$WORK/display" ]]; then
    echo "screenshot: the virtual display (Xvfb) did not start" >&2
    cat "$WORK/xvfb.log" >&2
    exit 1
  fi
  export DISPLAY=":$(<"$WORK/display")"
  # With either of these set, the window would open on the user's Wayland desktop.
  unset WAYLAND_DISPLAY WAYLAND_SOCKET
}

if [[ "$OS" == "Darwin" ]]; then prepare_macos; else prepare_linux; fi

PORT="$(python3 -I -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')"
URL="http://127.0.0.1:$PORT/mcp"
CONFIG="$WORK/config/question-desk/config.toml"
mkdir -p "$WORK/config/question-desk" "$WORK/home"
printf 'port = %s\n' "$PORT" >"$CONFIG"
if [[ "$OS" == "Darwin" ]]; then
  STATE="$WORK/home/Library/Application Support/question-desk"
  XDG_DATA="$DATA"
else
  # On Linux eframe keeps its state in the XDG data home, and DATA_DIR may hold the user's.
  XDG_DATA="$WORK/state"
  STATE="$XDG_DATA/question-desk"
  python3 -I -c 'import json, sys; print("data_dir =", json.dumps(sys.argv[1], ensure_ascii=False))' \
    "$DATA/question-desk" >>"$CONFIG"
fi
if [[ -n "$SIZE" ]]; then
  # eframe restores the window size from its saved state.
  mkdir -p "$STATE"
  printf '{"window": "(normal_geometry:(outer_position_pixels:None,scale_factor:2.0,inner_size_points:(x:%s.0,y:%s.0)),fullscreen:false,maximized:false)"}\n' \
    "${SIZE%x*}" "${SIZE#*x}" >"$STATE/app.ron"
fi

(cd "$ROOT" && cargo build --release --bins --quiet)
if [[ "$OS" != "Darwin" ]]; then
  start_display
  export WINIT_X11_SCALE_FACTOR="$LINUX_SCALE" WGPU_BACKEND=gl
fi
# HOME too: on macOS eframe keeps window size and zoom under ~/Library, not the XDG dirs.
HOME="$WORK/home" XDG_CONFIG_HOME="$WORK/config" XDG_DATA_HOME="$XDG_DATA" \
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
  "$ROOT/target/release/demo-client" --url "$URL" "$@" >"$WORK/demo.log" 2>&1 &
  PIDS+=($!)
fi

capture_linux() {
  local shot="$WORK/shot.png"
  : >"$WORK/capture.log"
  sleep 2
  for _ in $(seq 1 10); do
    kill -0 "$APP" 2>/dev/null || break
    # `import` waits for a mouse click when there is no such window, hence the timeout.
    if timeout 3 import -window "Question Desk" "$shot" 2>"$WORK/capture.log" &&
      [[ "$(identify -format %k "$shot")" -gt 1 ]]; then
      chmod 600 "$shot"
      mv -f "$shot" "$OUT"
      return
    fi
    sleep 0.2
  done
  echo "screenshot: the Question Desk instance (pid $APP) showed no rendered window" >&2
  cat "$WORK/capture.log" "$WORK/app.log" >&2
  exit 1
}

capture_macos() {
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

  sleep 2
  # screencapture warns "sandbox_extension_issue_file failed" inside nono; that is harmless,
  # so its output is shown only when the capture fails.
  if ! screencapture -x -o -l"$ID" "$OUT" 2>"$WORK/capture.log" || [[ ! -s "$OUT" ]]; then
    grep -v sandbox_extension_issue_file "$WORK/capture.log" >&2 || true
    echo "screenshot: capture failed; \"could not create image from window\" usually means" \
      "the app running this script lacks the Screen Recording permission" >&2
    exit 1
  fi
}

if [[ "$OS" == "Darwin" ]]; then capture_macos; else capture_linux; fi
echo "$OUT"
