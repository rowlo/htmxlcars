#!/usr/bin/env bash
#
# Writes everything in rust/ that derives from components/ and gallery/: run it after a change there, and commit the result.
#
#   htmxlcars/assets/lcars.css      the stylesheet with its imports inlined, as in the JAR
#   */src/generated.rs              the templates as Rust

set -euo pipefail

cd "$(dirname "$0")"

styles=../components/css
stylesheet=htmxlcars/assets/lcars.css

while IFS= read -r line; do
    if [[ "$line" =~ ^@import\ \"(.+)\"\;$ ]]; then
        line="$(<"$styles/${BASH_REMATCH[1]}")"
    fi
    printf '%s\n' "$line"
done <"$styles/lcars.css" >"$stylesheet"

# A page links the stylesheet with this hash, so that a browser never keeps an old one.
hash="$(sha256sum "$stylesheet" | cut -c1-12)"

for crate in htmxlcars gallery; do
    cargo run --quiet --locked --manifest-path ../kte/Cargo.toml --package kte-generator -- \
        --set "@stylesheetHash@=$hash" "$crate/kte.conf"
done
