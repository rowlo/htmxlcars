//! Turns kte templates, the Kotlin templates of [jte](https://jte.gg), into plain Rust functions. See the README.

mod config;
mod emit;
mod parse;

pub use config::Config;
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

/// Something that kte does not support, and where it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Error {
    pub file: String,
    pub line: usize,
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file, self.line, self.message)
    }
}

impl std::error::Error for Error {}

fn failure(file: &Path, message: impl fmt::Display) -> Error {
    Error { file: file.display().to_string(), line: 1, message: message.to_string() }
}

/// The Rust code for all templates of the configuration, or everything that is wrong with them.
pub fn generate(config: &Config) -> Result<String, Vec<Error>> {
    let mut templates = BTreeMap::new();
    let mut errors = Vec::new();
    let sources = config.sources.iter().map(|folder| (folder, true));
    for (root, own) in sources.chain(config.libraries.iter().map(|folder| (folder, false))) {
        let mut files = Vec::new();
        if let Err(error) = walk(root, &mut files) {
            errors.push(failure(root, error));
        }
        files.sort();
        for file in files {
            let relative = file.strip_prefix(root).unwrap_or(&file).with_extension("");
            let path: Vec<_> = relative.iter().map(|part| part.to_string_lossy()).collect();
            let path = path.join(".");
            let body = own && !config.manual.contains_key(&path);
            let mut source = match std::fs::read_to_string(&file) {
                Ok(source) => source,
                Err(error) => {
                    errors.push(failure(&file, error));
                    continue;
                }
            };
            for (token, value) in &config.replacements {
                source = source.replace(token, value);
            }
            match parse::template(&file.to_string_lossy(), &source, body) {
                Ok(template) if templates.contains_key(&path) => {
                    errors.push(failure(Path::new(&template.file), "a second template of this name"))
                }
                Ok(template) => drop(templates.insert(path, (template, body))),
                Err(error) => errors.push(error),
            }
        }
    }
    let code = emit::package(config, &templates, &mut errors);
    if errors.is_empty() { Ok(code) } else { Err(errors) }
}

/// All templates below the folder, but not through links.
fn walk(folder: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            walk(&entry.path(), files)?;
        } else if entry.path().extension().is_some_and(|extension| extension == "kte") {
            files.push(entry.path());
        }
    }
    Ok(())
}
