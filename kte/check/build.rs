//! Generates the Rust code of the test templates and of all components of htmxlcars.

use std::path::Path;

fn main() {
    println!("cargo::rerun-if-changed=templates");
    println!("cargo::rerun-if-changed=../../components/jte");
    let folder = std::env::var("OUT_DIR").unwrap();
    for name in ["templates", "components"] {
        println!("cargo::rerun-if-changed={name}.conf");
        let mut config =
            kte_generator::Config::read(Path::new(&format!("{name}.conf"))).unwrap_or_else(|error| panic!("{error}"));
        config.output = Path::new(&folder).join(format!("{name}.rs"));
        let code = kte_generator::generate(&config)
            .unwrap_or_else(|errors| panic!("{}", errors.iter().map(|error| format!("\n{error}")).collect::<String>()));
        std::fs::write(&config.output, code).unwrap();
    }
}
