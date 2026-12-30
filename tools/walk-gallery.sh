#!/usr/bin/env bash
#
# Serves the gallery and walks it in a real browser: htmx round trips, dialog, menu, focus. See tools/walk-gallery.js.
#
#   tools/walk-gallery.sh           on port 8097
#   PORT=9000 tools/walk-gallery.sh
#
# Needs Docker.

set -euo pipefail

cd "$(dirname "$0")/.."

playwright=1.56.1
port="${PORT:-8097}"
gradle="${GRADLE:-jvm/gradlew}"
mkdir -p jvm/build/screenshots

if curl -s -o /dev/null "http://localhost:$port/"; then
    echo "port $port is taken, pass another one as PORT" >&2
    exit 1
fi

# --no-daemon, so that stopping this process also stops the server.
"$gradle" -p jvm --quiet serveGallery "-Pport=$port" >jvm/build/walk-gallery.log 2>&1 &
server=$!
trap 'pkill -P "$server" 2>/dev/null || true; kill "$server" 2>/dev/null || true' EXIT

for _ in $(seq 1 60); do
    curl -sf -o /dev/null "http://localhost:$port/" && break
    kill -0 "$server" 2>/dev/null || { cat jvm/build/walk-gallery.log >&2; exit 1; }
    sleep 0.5
done

docker run --rm \
    --add-host=host.docker.internal:host-gateway \
    -v "$PWD/tools/walk-gallery.js:/walk-gallery.js:ro" \
    -v "$PWD/jvm/build/screenshots:/shots" \
    -v "htmxlcars-playwright-$playwright:/opt/playwright" \
    -e NODE_PATH=/opt/playwright/node_modules -e SHOTS=/shots -e "BASE=http://host.docker.internal:$port" \
    "mcr.microsoft.com/playwright:v$playwright-noble" \
    sh -c "
        [ -d /opt/playwright/node_modules/playwright ] || npm install --prefix /opt/playwright playwright@$playwright --silent --no-fund --no-audit
        node /walk-gallery.js
    "
