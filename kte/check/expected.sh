#!/bin/bash
# Writes the files in expected/ with jte itself, in the version of the JVM build: run it after a change in templates/.
set -euo pipefail
cd "$(dirname "$0")"
T=$(mktemp -d)
trap 'rm -r "$T"' EXIT
cat > "$T/classpath.gradle" <<'G'
allprojects { afterEvaluate { tasks.register("galleryClasspath") {
    def files = sourceSets.gallery.compileClasspath + configurations.galleryRuntimeClasspath
    doLast { println files.asPath }
} } }
G
CLASSPATH=$(../../jvm/gradlew -q -p ../../jvm -I "$T/classpath.gradle" galleryClasspath)
java -cp "$CLASSPATH" Expected.java templates "$T" expected
