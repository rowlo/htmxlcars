#!/usr/bin/env bash
#
# Sets up a prototype workspace on the real LCARS stylesheets and serves it.
#
#   prototype-workspace.sh <folder> [port]
#
# The folder gets symlinks to components/css and the font, so an edit of a stylesheet shows on reload, and template.html as
# index.html when it has none yet. Serves on 127.0.0.1:<port> (default 8098) in the foreground: start it in the background.

set -euo pipefail

if [[ $# -lt 1 ]]; then
    echo "usage: $0 <folder> [port]" >&2
    exit 2
fi

folder="$1"
port="${2:-8098}"
skill="$(cd "$(dirname "$0")/.." && pwd)"
repository="$(cd "$skill/../../.." && pwd)"

mkdir -p "$folder/lcars"
for file in "$repository"/components/css/*.css "$repository"/components/font/*.ttf; do
    ln -sfn "$file" "$folder/lcars/$(basename "$file")"
done
[[ -e "$folder/index.html" ]] || cp "$skill/template.html" "$folder/index.html"

echo "serving $folder on http://127.0.0.1:$port/index.html"
# Fails by itself when the port is taken.
exec python3 -I -m http.server "$port" --bind 127.0.0.1 --directory "$folder"
