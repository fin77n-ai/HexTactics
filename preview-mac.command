#!/usr/bin/env bash
set -euo pipefail

export PATH="$HOME/.local/bin:$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"

DIR="$(cd "$(dirname "$0")" && pwd)"
DIST_DIR="$DIR/dist"
RELEASE_BIN="$DIR/src-tauri/target/release/hextactics"
DEBUG_BIN="$DIR/src-tauri/target/debug/hextactics"

FORCE_WEB=false
for arg in "$@"; do
  if [ "$arg" = "--web" ]; then
    FORCE_WEB=true
  fi
done

if [ "$FORCE_WEB" = false ]; then
  NATIVE_BIN=""
  if [ -x "$RELEASE_BIN" ]; then
    NATIVE_BIN="$RELEASE_BIN"
  elif [ -x "$DEBUG_BIN" ]; then
    NATIVE_BIN="$DEBUG_BIN"
  fi

  if [ -n "$NATIVE_BIN" ]; then
    echo "============================================================"
    echo "  HexTactics · macOS Native Desktop App (Tauri + Rust Core)"
    echo "============================================================"
    echo "  Binary : $NATIVE_BIN"
    echo "  Engine : Full 173-Hero Rust TacticalSession + System Tray"
    echo "  Tip    : Pass --web to launch the browser sandbox instead."
    echo "============================================================"
    exec "$NATIVE_BIN"
  fi
fi

echo "============================================================"
echo "  HexTactics · Local Web Sandbox Preview"
echo "============================================================"
if [ "$FORCE_WEB" = false ]; then
  echo "  Note: Native Tauri binary not found yet; falling back to web preview."
fi

if [ ! -d "$DIST_DIR" ]; then
  echo "[HexTactics] dist/ not found. Building with npm run build..."
  (cd "$DIR" && npm run build)
fi

PORT=4173
while lsof -iTCP:"$PORT" -sTCP:LISTEN >/dev/null 2>&1; do
  PORT=$((PORT + 1))
done

URL="http://127.0.0.1:${PORT}"
echo "  URL    : ${URL}"
echo "  Mode   : Pure aram-mayhem interactive sandbox"
echo "  Action : Press Ctrl+C to stop."
echo "============================================================"

(sleep 1 && open "$URL") &
exec python3 -m http.server "$PORT" --bind 127.0.0.1 --directory "$DIST_DIR"
