//! What the configuration does, and that everything unknown is an error with its place.

use std::path::{Path, PathBuf};

fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&folder);
    for (file, text) in files {
        let file = folder.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    folder
}

fn generate(name: &str, configuration: &str, files: &[(&str, &str)]) -> Result<String, Vec<String>> {
    let folder = folder(name, files);
    let config = kte_generator::Config::parse(configuration, &folder.join("kte.conf")).unwrap();
    let short = |error: kte_generator::Error| error.to_string().replace(&format!("{}/", folder.display()), "");
    kte_generator::generate(&config).map_err(|errors| errors.into_iter().map(short).collect())
}

/// The one error of a template.
fn error(name: &str, source: &str) -> String {
    let errors = generate(name, "source jte\npackage app = crate::app", &[("jte/app/page.kte", source)]).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    errors[0].clone()
}

#[test]
fn errors_name_file_and_line() {
    for (name, source, message) in [
        ("event", "\n<p onclick=\"${1}\">", "2: no expression in an event handler or a style attribute"),
        ("style", "<p style=\"${1}\">", "1: no expression in an event handler or a style attribute"),
        ("unquoted", "<p id=${1}>", "1: an expression is only supported in text and in quoted attributes"),
        ("script", "<script>\n${1}</script>", "2: an expression is only supported in text and in quoted attributes"),
        ("script-comment", "<script>\n// x\n</script>", "2: a comment in a script or style is not supported"),
        ("directive", "<p @if(true)hidden@endif>", "1: a directive inside a tag is not supported"),
        ("open", "@if(true)\n\nx", "3: "),
        ("stray", "x\n@endif", "2: unexpected directive"),
        ("name", "@param a: String\n\n${b}", "3: unknown name b"),
        (
            "method",
            "@param a: String\n@if(true)\n${a.reversed()}\n@endif",
            "3: reversed with 0 arguments on a String is not supported",
        ),
        ("null", "@param a: String?\n${a.trim()}", "2: trim on a value that may be null"),
        ("type", "@param a: String\n@param b: Set<String>\n", "2: unsupported type Set<String>"),
        ("default", "@param a: Int = \"x\"\n", "1: expected Int, found String"),
        ("template", "\n@template.app.missing()", "2: no template app.missing"),
        ("object", "${Clock.now()}", "1: unknown Clock.now; the configuration can declare it"),
        ("comment", "x\n<%-- y", "2: no --%> found"),
        ("flag", "\n<p hidden=\"${\"x\"}\">", "2: the attribute hidden takes a Boolean, found String"),
    ] {
        let error = error(&format!("error-{name}"), source);
        assert!(error.starts_with(&format!("jte/app/page.kte:{message}")), "{name}: {error}");
    }
}

#[test]
fn every_template_reports_its_error() {
    let files = [("jte/app/a.kte", "${x}"), ("jte/app/b.kte", "<p style='${1}'>"), ("jte/app/c.kte", "fine")];
    assert_eq!(generate("all", "source jte\npackage app = crate", &files).unwrap_err().len(), 2);
}

#[test]
fn the_configuration_connects_the_app() {
    let configuration = "
        # A comment
        source jte
        library other
        package app = crate::web
        package ui = ui_library
        manual app.by-hand = crate::hand::ByHand
        val App.NAMES = crate::NAMES: &[&str]
        fun App.greet = crate::greet(&str, Option<i32>) -> String";
    let page = "@for(name in App.NAMES)${App.greet(name, null)}@endfor@template.app.by-hand()@template.ui.badge(text = \"x\")";
    let files = [
        ("jte/app/page.kte", page),
        ("jte/app/by-hand.kte", "${anything.at.all()}"),
        ("other/ui/badge.kte", "@param text: String\n${unknown()}"),
    ];
    let code = generate("app", configuration, &files).unwrap();
    for part in [
        "pub mod web {",
        "pub struct Page;",
        "for &name in crate::NAMES.iter() {",
        "crate::greet(name, None)",
        "crate::hand::ByHand::new().render(out);",
        "ui_library::Badge::new(\"x\").render(out);",
    ] {
        assert!(code.contains(part), "no {part} in\n{code}");
    }
    assert!(!code.contains("struct Badge") && !code.contains("struct ByHand"), "{code}");
}

#[test]
fn a_mistake_in_the_configuration_has_a_line() {
    for (text, message) in [
        ("source jte\nsauce x", "kte.conf:2: unknown statement sauce"),
        ("package x", "kte.conf:1: expected <name> = <value>"),
        ("val App.X = crate::X: u8", "kte.conf:1: unsupported type u8"),
    ] {
        assert_eq!(kte_generator::Config::parse(text, Path::new("kte.conf")).unwrap_err().to_string(), message);
    }
}

#[test]
fn names_that_rust_reserves() {
    let source = "@param type: String\n@param out: Int = 1\n@param self: Boolean = false\n${type}${out}${self}";
    let code = generate("names", "source jte\npackage app = crate", &[("jte/app/option.kte", source)]).unwrap();
    for part in ["pub r#type: &'a str", "pub out_: i32", "pub self_: bool", "pub struct OptionTemplate<'a>"] {
        assert!(code.contains(part), "no {part} in\n{code}");
    }
}
