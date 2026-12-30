# kte

Turns kte templates, the Kotlin templates of [jte](https://jte.gg), into plain Rust functions. One set of templates then
serves an app on the JVM and an app in Rust, with the same output. The generator is Rust without any dependency and needs
no JVM. It supports a **subset** of kte and Kotlin: anything else is an error with file and line, never a guess.

| Crate | |
|---|---|
| `kte-generator` | turns templates into Rust, as a command and as a library. Only for the build |
| `kte-runtime` | the only one that an app depends on. The generated code calls it for escaping and number formats. No dependency, but `jiff` with the feature `time` |
| `kte-check` | not published: compiles the templates in `check/templates` and all of htmxlcars, and compares with the output of jte |

## Usage

`kte.conf`:

```
source templates
output src/generated.rs
package app = crate
```

```sh
cargo install --git https://github.com/rowlo/htmxlcars kte-generator
kte-generator kte.conf            # writes src/generated.rs
kte-generator --check kte.conf    # fails when it is out of date
```

`templates/app/hello.kte` becomes the struct `Hello`. Parameters without a default are the arguments of `new`, all others
are fields:

```rust
#[rustfmt::skip]
mod generated;
pub use generated::*;

let mut out = String::new();
Hello { greeting: "Hi", ..Hello::new("Robert") }.render(&mut out);
```

The output contains the modules from the root of the crate on, so include it there. The app needs `kte-runtime` as a
dependency, with the feature `time` for templates that use `LocalTime` or `ZonedDateTime`. A build script can call
`kte_generator::Config::read` and `kte_generator::generate` instead, see `check/build.rs`.

## Configuration

One statement a line, `#` starts a comment, folders are relative to the file.

| Statement | |
|---|---|
| `source <folder>` | templates to generate. The folder below it is the package, as in jte |
| `library <folder>` | templates that are only called, because another crate holds their Rust code |
| `output <file>` | the file to write |
| `package <package> = <path>` | where a package is in Rust: `crate::…` for a source, any crate for a library |
| `manual <template> = <path>` | a template that is written in Rust: a struct with the same `new`, fields and `render` |
| `fun <Object>.<name> = <path>(<types>) -> <type>` | a function of the app that templates call |
| `val <Object>.<name> = <path>: <type>` | a value of the app that templates read |

Types are `bool`, `i32`, `f64`, `&str`, `String`, `&[&str]`, `&[(&str, &str)]`, `&[(&str, &[&str])]`, `LocalTime`,
`&ZonedDateTime`, `ZonedDateTime` and `Option<…>`. `kte-runtime` exports both types for time.

`--set <token>=<value>` replaces a text in every template, such as the hash of a stylesheet.

## What it supports

**Templates:** `@import` (ignored), `@param` with and without default, `@if`, `@elseif`, `@else`, `@for`, `@template` with
named arguments, `@raw`, `!{val …}`, `${…}`, `$unsafe{…}`, content blocks and both kinds of comments. Attributes follow jte:
absent on null, bare for `true` where HTML has a boolean attribute, and no `javascript:` in the link of an `<a>`.

**Not supported:** directives inside a tag, expressions in scripts, styles, event handlers, `style` and unquoted attributes,
`@else` of a loop, positional arguments, comments in scripts and styles.

| Type | |
|---|---|
| parameters | `Boolean`, `Int`, `Double`, `String`, `Content`, `List<String>`, `Map<String, String>`, `Map<String, List<String>>`, `LocalTime`, `ZonedDateTime`, each also with `?` |
| `String` | `+`, templates, `isEmpty`, `isBlank` and their opposites, `contains`, `startsWith`, `endsWith`, `replace`, `split`, `substringBefore`, `trim`, `uppercase`, `lowercase`, `replaceFirstChar { it.uppercase() }` |
| numbers | arithmetic, comparison, `coerceIn`, `minOf`, `maxOf`, `Math.round`, `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `sqrt`, `toRadians`, `toDegrees`, `String.format(Locale.ROOT, "%.2f", …)` |
| lists and maps | `listOf`, `mapOf`, `[…]`, `in`, `size`, `isEmpty`, `first`, `withIndex`, `joinToString`, `associateWith`, `keys`, `entries`, ranges |
| time | `year`, `dayOfYear`, `toLocalTime`, `toSecondOfDay`, `format(DateTimeFormatter.ofPattern("HH:mm:ss"))` |
| other | `if` as an expression, `?.`, `?:`, `== null`, lambdas over numbers in a `val` |

Known differences: an `Int` that overflows panics in a debug build, where Kotlin wraps around. A few doubles from about 1e12
on have another last digit.

## Checks

```sh
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo deny check
```

After a change in `check/templates`, `check/expected.sh` lets jte itself write the expected output. That needs Java.
