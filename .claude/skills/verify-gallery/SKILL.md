---
name: verify-gallery
description: Use after any change to a template or stylesheet of htmxlcars, and before saying that it works. Which check proves which claim, how to run it, and how to read a failure.
---

# Verify with the gallery

| Command | Proves | Needs |
|---|---|---|
| `tools/rules.sh` | the conventions of `AGENTS.md` | nothing |
| `(cd jvm && ./gradlew build)` | every template compiles from the finished JAR and renders | nothing |
| `tools/screenshot-gallery.sh [page …]` | no overflow, readable contrast, touch size, no console error, at six viewports | Docker |
| `tools/walk-gallery.sh` | htmx round trips, dialog, menu, focus after a swap | Docker |
| `rust/generate.sh`, then `tools/compare-galleries.sh` | the Rust library gives the same output as the JAR | Rust and Java |

1. Run them in this order. The two with Docker do not depend on each other.
2. **Look at the pictures** in `jvm/build/screenshots`: `<page>-<viewport>.png` is what a person sees first, `-full.png` the whole page. A green check does not see an ugly joint. Look at desktop, phone and phone-landscape of each page you touched, and at `themes` after a change of color.
3. A new interaction gets a step in `tools/walk-gallery.js`. Watch it fail once.

## Failures that mislead

- **"Unresolved reference" in a caller, not in the template you changed**: jte copies the default of a parameter into every caller. A default may use neither another parameter nor an imported short name.
- **`Collection<String!>` where `List<String>` is expected**: `@import java.util.List` hides Kotlin's `List`. Remove the import.
- **A checkbox or slider shows its old value after a swap** although the response is right: the app loads htmx 4.0.0. 4.0.2 fixed it.
- **A full-page picture of a phone has smaller bars** than the other one: Chromium drops the touch emulation while it takes it.
