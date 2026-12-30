//! The configuration file: one statement a line, see the README.

use crate::emit::Type;
use crate::{Error, failure};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct Config {
    /// Folders with the templates to generate.
    pub sources: Vec<PathBuf>,
    /// Folders with templates that are only called.
    pub libraries: Vec<PathBuf>,
    /// The file to write.
    pub output: PathBuf,
    /// Which text to replace in every template.
    pub replacements: Vec<(String, String)>,
    /// Package of templates and its path in Rust, the longest package first.
    pub(crate) packages: Vec<(String, String)>,
    /// Templates that are written in Rust, by name, and the path of their struct.
    pub(crate) manual: BTreeMap<String, String>,
    /// Functions and values of the app, by object and name.
    pub(crate) members: BTreeMap<(String, String), Member>,
}

#[derive(Debug, Clone)]
pub(crate) struct Member {
    pub path: String,
    /// None for a value.
    pub params: Option<Vec<Type>>,
    pub result: Type,
}

impl Config {
    /// Reads the file. Folders in it are relative to its own folder.
    pub fn read(file: &Path) -> Result<Self, Error> {
        let text = std::fs::read_to_string(file).map_err(|error| failure(file, error))?;
        Self::parse(&text, file)
    }

    /// Reads the text of a configuration that stands, or would stand, in `file`.
    pub fn parse(text: &str, file: &Path) -> Result<Self, Error> {
        let folder = file.parent().unwrap_or(Path::new(""));
        let mut config = Self::default();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if !line.is_empty() && !line.starts_with('#') {
                let error = |message| Error { file: file.display().to_string(), line: index + 1, message };
                config.statement(line, folder).map_err(error)?;
            }
        }
        config.packages.sort_by_key(|(package, _)| std::cmp::Reverse(package.len()));
        Ok(config)
    }

    fn statement(&mut self, line: &str, folder: &Path) -> Result<(), String> {
        let (word, rest) = line.split_once(' ').ok_or("a statement needs a value")?;
        let rest = rest.trim();
        let assignment = || {
            rest.split_once(" = ").map(|(name, value)| (name.trim().to_string(), value.trim())).ok_or("expected <name> = <value>")
        };
        match word {
            "source" => self.sources.push(folder.join(rest)),
            "library" => self.libraries.push(folder.join(rest)),
            "output" => self.output = folder.join(rest),
            "package" => {
                let (name, path) = assignment()?;
                self.packages.push((name, path.to_string()));
            }
            "manual" => {
                let (name, path) = assignment()?;
                self.manual.insert(name, path.to_string());
            }
            "fun" | "val" => {
                let (name, value) = assignment()?;
                let (object, name) = name.split_once('.').ok_or("expected <object>.<name>")?;
                let member = if word == "val" {
                    let (path, kind) = value.split_once(": ").ok_or("expected <path>: <type>")?;
                    Member { path: path.trim().to_string(), params: None, result: Type::from_rust(kind)? }
                } else {
                    let (path, rest) = value.split_once('(').ok_or("expected <path>(<types>) -> <type>")?;
                    let (params, result) = rest.rsplit_once(") -> ").ok_or("expected <path>(<types>) -> <type>")?;
                    let params = split(params).into_iter().map(Type::from_rust).collect::<Result<_, _>>()?;
                    Member { path: path.trim().to_string(), params: Some(params), result: Type::from_rust(result)? }
                };
                self.members.insert((object.to_string(), name.to_string()), member);
            }
            _ => return Err(format!("unknown statement {word}")),
        }
        Ok(())
    }
}

/// Splits at the commas outside of brackets.
fn split(types: &str) -> Vec<&str> {
    let (mut parts, mut depth, mut start) = (Vec::new(), 0, 0);
    for (at, c) in types.char_indices() {
        match c {
            '(' | '[' | '<' => depth += 1,
            ')' | ']' | '>' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&types[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(&types[start..]);
    parts.into_iter().map(str::trim).filter(|part| !part.is_empty()).collect()
}
