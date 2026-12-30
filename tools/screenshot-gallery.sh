#!/usr/bin/env bash
#
# Renders the gallery and shoots every page at six viewports in a real browser. No application, no server.
#
#   tools/screenshot-gallery.sh [page ...]      all pages, or only the named ones, such as "forms live"
#
# Output: jvm/build/screenshots/<page>-<viewport>.png (what a person sees first) and -full.png (the whole page).
# It fails when a page is wider than its viewport, a file is missing, the console shows an error, a touch target is too
# low or a text has too little contrast. See tools/screenshot-gallery.js.
#
# Needs Docker. SKIP_RENDER=1 shoots the gallery as it was rendered last.

set -euo pipefail

cd "$(dirname "$0")/.."

# The npm package has to match the version of the image, which brings the browsers.
playwright=1.56.1

[[ "${SKIP_RENDER:-}" == 1 ]] || jvm/gradlew -p jvm --quiet renderGallery

rm -rf jvm/build/screenshots
mkdir -p jvm/build/screenshots

# The image lacks the npm package. A named volume keeps it after the first run.
docker run --rm \
    -v "$PWD/jvm/build/gallery:/gallery:ro" \
    -v "$PWD/jvm/build/screenshots:/shots" \
    -v "$PWD/tools/screenshot-gallery.js:/screenshot-gallery.js:ro" \
    -v "htmxlcars-playwright-$playwright:/opt/playwright" \
    -e NODE_PATH=/opt/playwright/node_modules \
    "mcr.microsoft.com/playwright:v$playwright-noble" \
    sh -c "
        [ -d /opt/playwright/node_modules/playwright ] || npm install --prefix /opt/playwright playwright@$playwright --silent --no-fund --no-audit
        node /screenshot-gallery.js $*
    "

echo "screenshots in jvm/build/screenshots"
