# htmxlcars

## tl;dr

Run one of these and see it live on <http://localhost:8080>:

```
cd jvm && ./gradlew serveGallery            # with Java
cd rust && cargo run --package gallery      # with Rust
```

## What it is

The LCARS interface of [htmLCARS](https://github.com/Xiphoseer/htmlcars) as [jte](https://jte.gg) templates (`.kte`) for
htmx 4, in a JAR. The JAR holds templates, one stylesheet, one font and two small scripts. It holds no class and has no
dependency.

![The Themes page of the gallery: a click on the frame of a card puts the page on its theme, first voyager, then andorian, then klingon](docs/images/theme-switch.gif)

| Desktop: the layout `guide` | Tablet: blocks in a `frame` | Phone: the same `frame` |
|---|---|---|
| <img src="docs/images/guide-desktop.png" width="480" alt="Overview and details side by side in the theme uss-na"> | <img src="docs/images/blocks-tablet.png" width="225" alt="Containers, a table and signs beside the sidebar"> | <img src="docs/images/live-phone.png" width="140" alt="Clock, stardate and a form; the sidebar is a menu in the bottom bar"> |

```
jte/lcars/**                    the templates, as source
META-INF/resources/lcars/**     lcars.css, the font and js/; Spring Boot serves them at /lcars/
```

The templates are source because jte resolves a template that another one calls from a single source tree. So the app unpacks
them beside its own and compiles both together. That also gives completion in the IDE and hot reload.

## Build

| | |
|---|---|
| `components` | templates, stylesheet, scripts and font: the source of everything |
| `gallery` | the pages that show every component |
| `jvm` | the Gradle build: the JAR, and the server of the gallery |
| `kte` | the crates `kte-generator` and `kte-runtime`: they turn kte templates into Rust, for an app without a JVM. Independent of LCARS, with a [README](kte/README.md) of its own |
| `rust` | the Rust library `htmxlcars`, and the same gallery in Rust |

In `jvm`:

```
./gradlew build                     # JAR in build/libs, every component rendered to build/gallery
./gradlew publishToMavenLocal       # de.rowlo:htmxlcars:0.2.0-SNAPSHOT
./gradlew serveGallery              # the gallery with live htmx round trips, http://localhost:8080 (-Pport=…)
```

In the root folder:

```
tools/rules.sh                      # conventions
tools/screenshot-gallery.sh         # every page at six viewports: overflow, contrast, touch size (Docker)
tools/walk-gallery.sh               # htmx round trips, dialog, menu, focus in a real browser (Docker)
tools/compare-galleries.sh          # the galleries on the JVM and in Rust give the same answers
```

In `rust`:

```
./generate.sh                       # templates and stylesheet to Rust, after a change in components or gallery
cargo test --workspace
cargo run --package gallery         # the gallery without a JVM, http://localhost:8080 (or: -- <port>)
```

### Releases

`.github/workflows/build.yml` runs these checks on every pull request. A merge to `main` also publishes the snapshot to GitHub
Packages. A tag publishes the release of its version, there and as a GitHub release with the JAR:

```
git tag v0.2.0 && git push origin v0.2.0        # de.rowlo:htmxlcars:0.2.0
```

The tag is also the release of the Rust library, so its version in `rust/htmxlcars/Cargo.toml` has to be the same. After a
release, raise it there, and the snapshot version in `jvm/build.gradle.kts`.

## Use it in an app

For an app with Spring Boot, jte 3.2 and the Gradle plugin `gg.jte.gradle`. The JARs are in the Maven repository
`https://maven.pkg.github.com/rowlo/htmxlcars`, which wants a GitHub user and a token with `read:packages` even for reading. To
work on both, use `includeBuild("../htmxlcars/jvm")` in `settings.gradle.kts` instead. In `build.gradle.kts`:

```kotlin
val lcars = configurations.create("lcars")
configurations.runtimeOnly { extendsFrom(lcars) }               // serves /lcars/lcars.css

dependencies {
    lcars("de.rowlo:htmxlcars:0.1.0")
}

val unpackLcarsTemplates = tasks.register<Sync>("unpackLcarsTemplates") {
    from({ lcars.map { zipTree(it) } }) {
        include("jte/lcars/**")
        eachFile { path = path.removePrefix("jte/lcars/") }
        includeEmptyDirs = false
    }
    into("src/main/jte/lcars")
}

tasks.generateJte { dependsOn(unpackLcarsTemplates) }
```

Then:

1. Add `/src/main/jte/lcars/` to `.gitignore`. `Sync` owns that folder and deletes everything else in it.
2. Let Spring Security pass `/lcars/**` without a login.
3. Render a page:

```html
@import gg.jte.Content

@param content: Content

@template.lcars.layouts.document(
    title = "Wallbox",
    head = @`
        <script src="/js/htmx.min-4.0.2.js" defer></script>
    `,
    content = @`
        @template.lcars.layouts.frame(
            topbar = @`
                @template.lcars.components.title(text = "Wallbox", level = 1)
                @template.lcars.components.spacer()
            `,
            sidebar = @`
                @template.lcars.components.button(label = "Overview", href = "/", current = true)
                @template.lcars.components.button(label = "History", href = "/history", color = "hopbush")
                @template.lcars.components.spacer(color = "chestnut-rose")
            `,
            content = content)
    `)
```

The app brings htmx itself. An app with a document template of its own needs four things instead of `document`: the link to
`/lcars/lcars.css`, `@template.lcars.layouts.scripts()` in the head, `class="lcars"` on the body, and
`data-lcars-theme="voyager"` on the html element.

### Scripts and caching

Only `tooltip` and `dial` need a script. Each script has its version in its name (`/lcars/js/dial-1.0.0.js`), and
`lcars.layouts.scripts` links the names that belong to the JAR. So the app never names a version, an update of the JAR reaches
every browser, and `/lcars/js/**` may be cached for a year. `document` and `scripts` take a `nonce` for a
Content-Security-Policy. `document` links the stylesheet with a hash of its content, to the same end.

### htmx 4

- Every interactive component takes `hxGet`, `hxPost`, `hxTarget`, `hxSwap` and so on. A parameter that is null leaves its
  attribute out.
- **Use htmx 4.0.2 or later.** In 4.0.0 a checkbox or slider with an id keeps its old value after a swap, although the response
  holds the new one.
- A component with `hxSwapOob` and an `id` can be updated by any response.
- An `id` on a control lets htmx give the focus back after a swap.
- No component carries a `style` attribute, a script or `hx-on`, so none needs `unsafe-inline` in a
  Content-Security-Policy.

## Use it in a Rust app

The same components as functions that write HTML, with the same output. No JVM, no macro, no generator in the build:

```toml
[dependencies]
htmxlcars = { git = "https://github.com/rowlo/htmxlcars", tag = "v0.1.0" }
```

Every template is a struct: `lcars.components.button-list` is `htmxlcars::components::ButtonList`. `new` takes the parameters
without a default, all others are fields in snake case. A `Content` is a closure that writes:

```rust
use htmxlcars::{components::Button, layouts::Document};

let mut html = String::new();
Document::new("Wallbox", &|out| {
    Button { label: "History", href: Some("/history"), color: Some("hopbush"), ..Button::new() }.render(out);
})
.render(&mut html);
```

The app serves the files in `htmxlcars::ASSETS`, each at its path, and brings htmx itself. `rust/gallery` does all of this with
axum. The library works with any web framework, and its only dependency from outside is `jiff`, for clock and stardate. An app
with kte templates of its own translates them with [kte-generator](kte/README.md).

A closure has to escape text that it writes itself. The components escape what they get as a parameter.

## Components

Each template opens with its parameters and a comment on their values.

| `lcars.layouts` | |
|---|---|
| `document` | the HTML page: stylesheet, theme, red alert |
| `frame` | the standard page: bars, sidebar, elbows. On a phone the sidebar is a menu, and `topMenu` and `bottomMenu` move there from the bars |
| `scripts` | the script tags, for an app with its own document template |
| `page` | two bars without a sidebar, for a login or a message |
| `analytical` | the bridge console: a status window above the content |
| `guide` | inside a `frame`: an overview beside the details of what is chosen in it, as in a handbook |
| `slide` | a grid of buttons beside the content |

| `lcars.components` | |
|---|---|
| `bar`, `column`, `title`, `spacer`, `field` | the chrome |
| `button`, `button-flat` | button or link, with code, shape, switch and blink; a line of a menu |
| `button-grid`, `button-list`, `button-panel` | groups of buttons |
| `console`, `console-line`, `console-number` | rows of buttons and figures |
| `container`, `cards`, `table`, `meter`, `timeline`, `timeline-point`, `badge` | content |
| `input`, `select`, `slider`, `choice`, `toggle` | form controls, on native elements |
| `dial`, `dial-ring` | a choice in a circle, for hours or weekdays: click, sweep or keyboard. With a script |
| `banner`, `dialog`, `tabs`, `tab`, `spinner` | feedback and navigation |
| `tooltip`, `tooltip-trigger` | a hint, or a small panel with links, beside its trigger. With a script |
| `message`, `quote`, `rule` | text |

| `lcars.widgets` | |
|---|---|
| `clock`, `stardate` | refresh themselves with `hxGet` |
| `calculator` | every key is a request, the server calculates. `jvm/src/gallery/java/gallery/Calculator.java` is an example |

Not taken over from htmLCARS: its Vue components as such. Radio, check and toggle buttons, clock, stardate and calculator are
templates here, and `frame` does the work of the grid layout with media queries. Only its tiled view, which it takes on wide
and very low screens, does not appear by itself: that look is the layout `slide`.

## Look

- **Themes**: `default`, `voyager`, `uss-na`, `year-2357`, `year-2369`, `year-2375`, `year-2379`, `crt-green`, `crt-amber`
  from htmLCARS, and `nx01`, `vulcan`, `andorian`, `klingon`, `romulan`, `cardassian`, `ferengi`. Set one as
  `data-lcars-theme` on any element.
- **Timeline**: the points have the shapes of buttons, with the label inside and the time below. `labelInside = false` puts the
  label beside its block, `timeAsCode = true` shows the time like the code of a button. In a narrow place each is a list.
- **Alerts**: `data-lcars-alert="red"`, `"yellow"` or `"blue"` on the html element outranks every theme. In `document` it is
  `alert = true` with `alertLevel`.
- **Links** have the color of the theme. The class `lcars-link-alt` gives a link the second one, for example for a term that
  opens its definition.
- **Colors**: `color` takes the name of a palette color (`hopbush`, `golden-tanoi`, …; `components/css/tokens.css`) or a role
  of the theme (`primary`, `secondary-alt-1`, …). The text on it turns black or white by itself.
- **Fonts**: titles, buttons and labels use the LCARS font (`--lcars-title-font`). Everything a person reads as a sentence uses
  Helvetica (`--lcars-text-font`): running text, a status, a tooltip.
- **Own rules**: all of the CSS is in the cascade layer `lcars`. Rules outside a layer, or in a layer declared later, win.
  Measures are custom properties, for example `--lcars-size`, the thickness of a bar.

Some values differ from their source because they were hard to read: one gray, a few link colors (noted in
`components/css/themes.css`), and white text on dark colors.

## Responsiveness

Most components need no breakpoint: bars wrap, grids fit as many columns as there is room for, wide tables scroll in their own
frame. The media queries do the rest:

| | |
|---|---|
| from 40rem of width | the full frame with elbows |
| below | the sidebar becomes a menu, opened from the bottom bar. The buttons in `topMenu` and `bottomMenu` of a `frame` move into it, so the bars stay one line |
| below 31rem of height | thinner bars, for a phone in landscape. Around a `guide` with a `menu` the frame disappears, and its menu moves into the guide |
| `pointer: coarse` | bars and buttons 44 px high |
| `prefers-reduced-motion` | no blinking |

The stylesheet needs a browser from 2024 or later (nesting, `popover`, relative colors). A dialog opens through `command` and
`commandfor`, which Safari and Firefox learned later than Chrome. The same holds for anchor positioning, which places a tooltip: a browser
without it still shows the tooltip, but not beside its trigger.

## License

MPL-2.0, as htmLCARS. The font has terms of its own, and LCARS belongs to CBS Studios, which matters for a commercial product:
see `NOTICE.md`.
