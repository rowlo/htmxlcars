#!/usr/bin/env bash
#
# The conventions of AGENTS.md that a script can check, checked. Output is file:line and the rule; exit code 1 on a violation.

set -uo pipefail

cd "${1:-$(dirname "$0")/..}" || exit 2

violations=0
report() { # <rule> <matches>
    [[ -z "$2" ]] && return
    printf '%s\n' "$2" | while IFS= read -r line; do printf '%s\n    -> %s\n' "$line" "$1"; done
    violations=1
}

templates=components/jte
styles=components/css
scripts=components/js

report "no style attribute, script or inline handler in a component: a strict Content-Security-Policy refuses them" \
    "$(grep -rnE '\bstyle="|<script|\son[a-z]+="|\shx-on' "$templates" | grep -vE '/layouts/scripts\.kte:[0-9]+:<script src="[^"]+" defer nonce=')"

report "a literal color belongs into tokens.css or themes.css; use a custom property here" \
    "$(grep -rnE '#[0-9a-fA-F]{3,8}\b|\b(rgba?|hsla?)\(' "$styles" --include='*.css' | grep -vE '^[^:]*/(tokens|themes)\.css:')"

report "a template imports nothing but jte and the JDK: the JAR holds no class" \
    "$(grep -rnE '^@import ' "$templates" | grep -vE '@import (gg\.jte|java)\.')"

for file in "$styles"/*.css; do
    name="$(basename "$file")"
    [[ "$name" == lcars.css ]] || grep -qF "@import \"$name\";" "$styles/lcars.css" ||
        report "this stylesheet is not imported in lcars.css, so the JAR lacks it" "$file"
done

# A browser may keep a script forever, so another content needs another name.
for file in "$scripts"/*.js; do
    name="$(basename "$file")"
    [[ "$name" =~ -[0-9]+\.[0-9]+\.[0-9]+\.js$ ]] ||
        report "a script has its version in its name: <name>-<major>.<minor>.<patch>.js" "$file"
    grep -qF "/lcars/js/$name\"" "$templates/lcars/layouts/scripts.kte" ||
        report "layouts/scripts.kte does not load this script" "$file"
done
for name in $(grep -oE '/lcars/js/[^"]+' "$templates/lcars/layouts/scripts.kte"); do
    [[ -f "$scripts/$(basename "$name")" ]] ||
        report "this script does not exist in $scripts" "$templates/lcars/layouts/scripts.kte: $name"
done
report "this script changed since the last commit: give it a new version in its name" \
    "$(git diff --name-only --diff-filter=M HEAD -- "$scripts" 2>/dev/null)"
report "a script builds no markup from strings" \
    "$(grep -nE 'innerHTML|outerHTML|insertAdjacentHTML|document\.write' "$scripts"/*.js)"

while IFS= read -r file; do
    name="${file#"$templates"/}"
    name="${name%.kte}"
    grep -rqF "@template.${name//\//.}(" gallery/jte "$templates/lcars/layouts/document.kte" ||
        report "this template is on no gallery page, so nobody sees it break" "$file"
done < <(find "$templates" -name '*.kte')

[[ "$violations" == 0 ]] && echo "all rules hold"
exit "$violations"
