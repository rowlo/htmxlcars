#!/usr/bin/env bash
#
# Serves the gallery on the JVM and in Rust, and sends the same requests to both: every page, every asset, and the endpoints
# with usual and hostile input. Status, content type and body have to be the same, but for minutes and seconds.
#
#   tools/compare-galleries.sh          on the ports 8098 and 8099
#
# Build both first, or it waits longer: (cd jvm && ./gradlew build), (cd rust && cargo build).

set -euo pipefail

cd "$(dirname "$0")/.."

java=8098
rust=8099
work="$(mktemp -d)"
servers=()
stop() {
    for server in "${servers[@]}"; do
        pkill -P "$server" 2>/dev/null || true
        kill "$server" 2>/dev/null || true
    done
    rm -r "$work"
}

for port in "$java" "$rust"; do
    if curl -s -o /dev/null "http://localhost:$port/"; then
        echo "port $port is taken" >&2
        exit 1
    fi
done
trap stop EXIT

# Not UTC, which a server also shows when it does not find the time zone.
export TZ=Asia/Tokyo

cargo build --quiet --locked --manifest-path rust/Cargo.toml --package gallery
# --no-daemon, so that stopping this process also stops the server.
jvm/gradlew -p jvm --no-daemon --quiet serveGallery "-Pport=$java" >"$work/java.log" 2>&1 &
servers+=("$!")
rust/target/debug/gallery "$rust" >"$work/rust.log" 2>&1 &
servers+=("$!")

# Up to three minutes: without a build before, Gradle first downloads itself and compiles everything.
wait_for() { # <name> <process>
    for _ in $(seq 1 360); do
        curl -sf -o /dev/null "http://localhost:${!1}/" && return
        kill -0 "$2" 2>/dev/null || break
        sleep 0.5
    done
    echo "the gallery in $1 does not answer" >&2
    cat "$work/$1.log" >&2
    exit 1
}
wait_for java "${servers[0]}"
wait_for rust "${servers[1]}"

requests=0
differences=0

ask() { # <path> [curl arguments]
    local path="$1" name
    shift
    for name in java rust; do
        curl -s -b "$work/$name.cookies" -c "$work/$name.cookies" -o "$work/$name.body" "$@" \
            -w '%{http_code} %{content_type}\n' "http://localhost:${!name}$path" >"$work/$name"
        sed -E 's/(id="lcars-clock"[^>]*>[0-9]+):[0-9:]+/\1:NOW/; s/(id="lcars-stardate"[^>]*>[0-9]+)\.[0-9]+/\1.NOW/' \
            "$work/$name.body" >>"$work/$name"
    done
    requests=$((requests + 1))
    if ! cmp -s "$work/java" "$work/rust"; then
        differences=$((differences + 1))
        echo "DIFFERENT $path $*"
        diff --text "$work/java" "$work/rust" | cut -c1-200 | head -10 || true
    fi
}

for page in gallery/jte/gallery/pages/*.kte; do ask "/$(basename "$page" .kte).html"; done
for endpoint in gallery/jte/gallery/api/*.kte; do ask "/api/$(basename "$endpoint" .kte)"; done
for asset in $(cd components && ls font/* js/*); do ask "/lcars/${asset#font/}"; done
for asset in $(cd gallery/static && find . -type f); do ask "${asset#.}"; done
for path in / /lcars/lcars.css /nothing /api/nothing /nothing.html; do ask "$path"; done

hostile="<script>alert(\"1\")</script>&'ü"
ask /api/tabs?deck=holodeck
ask /api/tabs -G --data-urlencode "deck=$hostile"
ask /api/control -d mode=ON -d amperes=7
ask /api/control --data-urlencode "mode=$hostile" --data-urlencode "amperes=$hostile"
ask /api/crew?search=TO
ask /api/dial -d posted=true
ask /api/dial -d posted=true -d hours=9
ask /api/dial -d posted=true -d days=SA
ask /api/dial -d posted=true -d hours=23 -d hours=1 -d hours=2 -d hours=5 -d days=SU -d days=MO -d days=FR
ask /api/calculator --data-urlencode "formula=12+3×4" -d key== --data-urlencode "log=1+1 = 2"
ask /api/calculator --data-urlencode "formula=1÷3" -d key==
ask /api/calculator --data-urlencode "formula=1÷0" -d key==
ask /api/calculator -d formula=12 -d key=C
ask /api/calculator --data-urlencode "formula=$hostile" -d key=7 --data-urlencode "log=$hostile"
ask /api/calculator --data-urlencode "recall=12+3"
# A chosen theme stays for this client, on every page.
ask /api/theme?name=klingon -X POST
ask /index.html
ask /api/theme?name=nonsense -X POST

echo "$requests requests, $differences differences"
[[ "$differences" == 0 ]]
