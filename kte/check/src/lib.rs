//! Holds the generated code, so that the compiler and clippy see it.

include!(concat!(env!("OUT_DIR"), "/templates.rs"));
include!(concat!(env!("OUT_DIR"), "/components.rs"));

#[cfg(test)]
mod tests {
    use crate::templates::case;

    /// The files in `expected` are the output of jte, written by `expected.sh`.
    fn compare(name: &str, render: impl Fn(&mut String)) {
        let mut out = String::new();
        render(&mut out);
        let expected = std::fs::read_to_string(format!("expected/{name}.html")).unwrap();
        assert_eq!(out, expected, "{name}");
    }

    #[test]
    fn same_output_as_jte() {
        compare("attributes", |out| case::Attributes::new().render(out));
        compare("box", |out| case::Box::new().render(out));
        compare("branches", |out| case::Branches::new().render(out));
        compare("lists", |out| case::Lists::new().render(out));
        compare("numbers", |out| case::Numbers::new().render(out));
        compare("text", |out| case::Text::new().render(out));
    }
}
