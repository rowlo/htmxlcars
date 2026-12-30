# AGENTS.md

A library of LCARS components: `.kte` templates, plain CSS and as little JavaScript as possible, for apps with jte and htmx 4. `README.md` explains the JAR, the
components and how an app uses them.

`.envrc` may hold a credential: never print or commit it.

## Where things are

| | |
|---|---|
| `components/jte/lcars` | the templates, the one source of every library built here |
| `components/css` | one part file per group; `tokens.css` and `themes.css` hold all literal colors |
| `components/js` | the scripts of tooltip and dial, versioned by file name |
| `gallery` | the pages that show every component. Not in the JAR |
| `jvm` | the Gradle build of the JAR, and the small server of the gallery for live round trips |
| `kte` | `generator` turns kte into Rust, `runtime` is what the result calls, `check` tests both. Knows nothing of LCARS, its README lists what it supports |
| `rust` | `htmxlcars` is the Rust library of the components, `gallery` serves the gallery without a JVM. `generated.rs` and `assets` come from `rust/generate.sh`: never edit them |
| `tools` | the checks |

## Rules

1. No `style` attribute, no `hx-on`. A native element (`dialog`, `popover`, `command`, `details`) before anything else, and a
   script only for what neither HTML, CSS nor htmx can do.
2. A script is `components/js/<name>-<major>.<minor>.<patch>.js`, loaded by `layouts/scripts.kte`. **A change of its content is a
   new version in its name**: browsers keep the old file. No semicolons, no markup from strings, no inline style, listeners on
   the document, so that swapped-in content works.
3. A parameter is a primitive, a `String`, a `Content`, a `Map<String, String>`, a `List<String>` or a type of `java.time`.
   The JAR has no classes.
4. A new parameter is optional and changes nothing for today's callers. Its default uses no other parameter and no import:
   jte copies it into every caller. Write `@param id: String? = null` and `${id ?: name}`.
5. All CSS is in `@layer lcars` and bound to an `lcars-` class. Sizes derive from `--lcars-size`.
6. Responsive by wrapping first. The only breakpoints of the screen are 40rem of width and 31rem of height; a
   component that needs its own uses a container query.
7. State shows without color, too: the CRT themes have only one. The one exception is a skipped point of the timeline.
8. Every template is on a gallery page and in the table of the README.
9. The LCARS font is for titles, buttons and labels. A sentence, also a status or a tooltip, takes `--lcars-text-font`.
10. The font file stays byte for byte as it is, name included.
11. A block of chrome is always filled: no outlined buttons, no strikethrough. A state is another color, dimmed, or a code cut
    out of the block.

## Checks

`tools/rules.sh && (cd jvm && ./gradlew build)`, then `tools/screenshot-gallery.sh` and `tools/walk-gallery.sh`. The skill
`verify-gallery` says what each proves. Look at the screenshots.

After a change in `kte` or in a template: `cd kte && cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings &&
cargo test --workspace`. A template may only use what `kte-generator` supports.

After a change in `components`, `gallery` or `kte/generator`: run `rust/generate.sh` and commit the result, then the same three
cargo commands in `rust`, and `tools/compare-galleries.sh`: both galleries have to answer the same. A new page, endpoint or
script also needs its line in `rust/gallery/src/main.rs` or `rust/htmxlcars/src/lib.rs`.
