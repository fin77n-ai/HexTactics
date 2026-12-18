#!/usr/bin/env bash
set -euo pipefail

DIR="$(cd "$(dirname "$0")" && pwd)"
DIST_DIR="$DIR/dist"

if [ ! -d "$DIST_DIR" ]; then
  echo "[HexTactics] dist/ not found. Building with npm run build..."
  (cd "$DIR" && npm run build)
fi

PORT=4173
while lsof -iTCP:"$PORT" -sTCP:LISTEN >/dev/null 2>&1; do
  PORT=$((PORT + 1))
done

URL="http://127.0.0.1:${PORT}"
echo "[HexTactics] Serving pure aram-mayhem sandbox at ${URL}"
echo "[HexTactics] Press Ctrl+C to stop."

(sleep 1 && open "$URL") &
exec python3 -m http.server "$PORT" --bind 127.0.0.1 --directory "$DIST_DIR"
