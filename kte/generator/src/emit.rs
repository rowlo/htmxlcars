//! Writes Rust for the parsed templates. Every expression has a type here, because Kotlin's null, String and number
//! conversions have to become explicit.

use crate::config::{Config, Member};
use crate::parse::{Escape, Expr, Kind, Node, Template};
use std::collections::BTreeMap;
use std::fmt::Write;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Type {
    Null,
    Bool,
    Int,
    Double,
    /// `&str`
    Str,
    /// `String`
    Owned,
    Content,
    /// `&[&str]`
    List,
    /// `&[(&str, &str)]`
    Map,
    /// `&[(&str, &[&str])]`
    MultiMap,
    Entry,
    Range,
    LocalTime,
    /// `&ZonedDateTime`
    ZonedDateTime,
    /// `ZonedDateTime`
    OwnedZonedDateTime,
    Opt(Box<Type>),
    Indexed(Box<Type>),
    Keys,
    Function(Vec<Type>, Box<Type>),
}
use Type::*;

impl Type {
    /// A type as the configuration names it.
    pub fn from_rust(name: &str) -> std::result::Result<Self, String> {
        let name = name.trim();
        if let Some(inner) = name.strip_prefix("Option<").and_then(|name| name.strip_suffix('>')) {
            return Ok(Opt(Box::new(Self::from_rust(inner)?)));
        }
        Ok(match name {
            "bool" => Bool,
            "i32" => Int,
            "f64" => Double,
            "&str" => Str,
            "String" => Owned,
            "&[&str]" => List,
            "&[(&str, &str)]" => Map,
            "&[(&str, &[&str])]" => MultiMap,
            "LocalTime" => LocalTime,
            "&ZonedDateTime" => ZonedDateTime,
            "ZonedDateTime" => OwnedZonedDateTime,
            _ => return Err(format!("unsupported type {name}")),
        })
    }

    fn from_kotlin(name: &str) -> std::result::Result<Self, String> {
        if let Some(inner) = name.strip_suffix('?') {
            return Ok(Opt(Box::new(Self::from_kotlin(inner)?)));
        }
        Ok(match name {
            "Boolean" => Bool,
            "Int" => Int,
            "Double" => Double,
            "String" => Str,
            "Content" | "gg.jte.Content" => Content,
            "List<String>" => List,
            "Map<String, String>" => Map,
            "Map<String, List<String>>" => MultiMap,
            "LocalTime" => LocalTime,
            "ZonedDateTime" => ZonedDateTime,
            _ => return Err(format!("unsupported type {name}")),
        })
    }

    /// The type of a parameter in Rust.
    fn rust(&self) -> String {
        match self {
            Bool => "bool".into(),
            Int => "i32".into(),
            Double => "f64".into(),
            Str => "&'a str".into(),
            Content => "rt::Content<'a>".into(),
            List => "&'a [&'a str]".into(),
            Map => "&'a [(&'a str, &'a str)]".into(),
            MultiMap => "&'a [(&'a str, &'a [&'a str])]".into(),
            LocalTime => "rt::LocalTime".into(),
            ZonedDateTime => "&'a rt::ZonedDateTime".into(),
            Opt(inner) => format!("Option<{}>", inner.rust()),
            other => unreachable!("{other:?} is no type of a parameter"),
        }
    }

    /// How a message names it.
    fn name(&self) -> String {
        match self {
            Null => "null".into(),
            Bool => "Boolean".into(),
            Str | Owned => "String".into(),
            List => "List<String>".into(),
            Map => "Map<String, String>".into(),
            MultiMap => "Map<String, List<String>>".into(),
            LocalTime => "LocalTime".into(),
            ZonedDateTime | OwnedZonedDateTime => "ZonedDateTime".into(),
            Opt(inner) => format!("{}?", inner.name()),
            Function(..) => "function".into(),
            other => format!("{other:?}"),
        }
    }
}

/// An error that learns its line on the way out.
struct Fault {
    line: Option<usize>,
    message: String,
}

impl From<String> for Fault {
    fn from(message: String) -> Self {
        Self { line: None, message }
    }
}

impl From<&str> for Fault {
    fn from(message: &str) -> Self {
        message.to_string().into()
    }
}

type Value = (String, Type);
type Result<T> = std::result::Result<T, Fault>;

/// The modules of the output, by name.
#[derive(Default)]
struct Module {
    code: String,
    modules: BTreeMap<String, Module>,
}

pub(crate) fn package(config: &Config, templates: &BTreeMap<String, (Template, bool)>, errors: &mut Vec<crate::Error>) -> String {
    let mut root = Module::default();
    let mut names = BTreeMap::new();
    for (path, (template, own)) in templates {
        if !own {
            continue;
        }
        let mut emitter = Emitter { config, templates, scope: Vec::new(), hoisted: Vec::new(), count: 0 };
        let result = target(config, path).and_then(|target| {
            if let Some(other) = names.insert(target.clone(), path) {
                return Err(format!("has the same name in Rust as {other}").into());
            }
            let place = target.strip_prefix("crate::").ok_or("the package of a source has to be in crate")?.to_string();
            Ok((place, emitter.template(target.rsplit("::").next().unwrap_or(&target), template)?))
        });
        match result {
            Ok((place, code)) => {
                let mut module = &mut root;
                let mut parts = place.split("::").peekable();
                while let (Some(part), Some(_)) = (parts.next(), parts.peek()) {
                    module = module.modules.entry(part.to_string()).or_default();
                }
                module.code.push_str(&code);
            }
            Err(fault) => {
                errors.push(crate::Error { file: template.file.clone(), line: fault.line.unwrap_or(1), message: fault.message })
            }
        }
    }
    let mut code = String::from("// Generated by kte-generator from the templates. Do not edit.\n");
    write_module(&root, &mut code);
    indent(&code)
}

fn write_module(module: &Module, code: &mut String) {
    if !module.code.is_empty() {
        let _ = write!(code, "\n#[allow(unused_imports)]\nuse kte_runtime as rt;\n{}", module.code);
    }
    for (name, inner) in &module.modules {
        let _ = writeln!(code, "\npub mod {name} {{");
        write_module(inner, code);
        code.push_str("}\n");
    }
}

/// Indents by braces. Every statement and every brace that spans lines ends its line, and a string stays on one.
fn indent(code: &str) -> String {
    let (mut result, mut depth) = (String::new(), 0_usize);
    let mut empty = true;
    for line in code.lines() {
        if line.is_empty() {
            // No empty line after an opening brace or another empty line.
            if !empty {
                result.push('\n');
            }
            empty = true;
            continue;
        }
        let (mut opened, mut lowest) = (0_isize, 0_isize);
        if !line.starts_with("//") {
            for c in outside_strings(line) {
                match c.1 {
                    '{' => opened += 1,
                    '}' => {
                        opened -= 1;
                        lowest = lowest.min(opened);
                    }
                    _ => {}
                }
            }
        }
        let _ = writeln!(result, "{}{line}", "    ".repeat(depth.saturating_add_signed(lowest)));
        depth = depth.saturating_add_signed(opened);
        empty = line.ends_with('{');
    }
    result
}

/// The characters of Rust code that are in no string and no character literal, with their place.
fn outside_strings(code: &str) -> impl Iterator<Item = (usize, char)> {
    let mut chars = code.char_indices().peekable();
    let mut quoted = false;
    std::iter::from_fn(move || {
        loop {
            let (at, c) = chars.next()?;
            if quoted {
                match c {
                    '\\' => drop(chars.next()),
                    '"' => quoted = false,
                    _ => {}
                }
            } else if c == '"' {
                quoted = true;
            } else if c == '\'' && code[at..].chars().nth(2) == Some('\'') {
                chars.next();
                chars.next();
            } else if c == '\'' && code[at..].starts_with("'\\") {
                chars.next();
                chars.next();
                while chars.next().is_some_and(|(_, c)| c != '\'') {}
            } else {
                return Some((at, c));
            }
        }
    })
}

/// Without the brackets around the whole of it.
fn bare(code: &str) -> &str {
    let mut depth = 0;
    if code.starts_with('(') {
        for (at, c) in outside_strings(code) {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                return if at + 1 == code.len() { &code[1..at] } else { code };
            }
        }
    }
    code
}

/// With brackets where a method call after it would only take its last part.
fn operand(code: &str) -> String {
    let code = bare(code);
    let mut depth = 0;
    let compound = code.starts_with(['-', '!', '&', '|'])
        || outside_strings(code).any(|(_, c)| {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            }
            depth == 0 && c == ' '
        });
    if compound { format!("({code})") } else { code.to_string() }
}

/// Without its borrow: a method call binds tighter than &.
fn receiver(code: &str) -> &str {
    code.strip_prefix('&').unwrap_or(code)
}

fn mentions(code: &str, name: &str) -> bool {
    let is_part = |c: char| c.is_alphanumeric() || c == '_';
    code.match_indices(name).any(|(at, _)| !code[..at].ends_with(is_part) && !code[at + name.len()..].starts_with(is_part))
}

fn as_double(code: &str) -> String {
    if code.bytes().all(|byte| byte.is_ascii_digit()) { format!("{code}.0") } else { format!("f64::from({})", bare(code)) }
}

fn push(text: &str) -> String {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => format!("out.push({c:?});"),
        _ => format!("out.push_str({text:?});"),
    }
}

/// The name in Rust. `out` is the parameter of `render`, and self, super and crate cannot be raw identifiers.
fn snake(name: &str) -> String {
    const KEYWORDS: &str = " as break const continue else enum extern false fn for if impl in let loop match mod move mut pub ref return \
        static struct trait true type unsafe use where while async await dyn abstract become box do final macro override priv \
        typeof unsized virtual yield try gen ";
    let mut snake = String::new();
    for c in name.chars() {
        if c.is_uppercase() && !snake.is_empty() {
            snake.push('_');
        }
        snake.extend(if c == '-' { '_' } else { c }.to_lowercase());
    }
    if KEYWORDS.contains(&format!(" {snake} ")) {
        format!("r#{snake}")
    } else if ["out", "self", "super", "crate"].contains(&snake.as_str()) {
        snake + "_"
    } else {
        snake
    }
}

/// The name of the struct. One that hides a name which the generated code needs gets an ending.
fn pascal(name: &str) -> String {
    let mut pascal = String::new();
    for part in name.split(['-', '_']) {
        let mut chars = part.chars();
        pascal.extend(chars.next().into_iter().flat_map(char::to_uppercase).chain(chars));
    }
    if ["Option", "String", "Default", "Self"].contains(&pascal.as_str()) { pascal + "Template" } else { pascal }
}

/// The path of the struct of a template.
fn target(config: &Config, path: &str) -> Result<String> {
    if let Some(manual) = config.manual.get(path) {
        return Ok(manual.clone());
    }
    let (folder, name) = path.rsplit_once('.').unwrap_or(("", path));
    let inside = |package: &str| folder.strip_prefix(package).filter(|rest| rest.is_empty() || rest.starts_with('.'));
    let (rest, mapped) = config
        .packages
        .iter()
        .find_map(|(package, mapped)| Some((inside(package)?, mapped)))
        .ok_or_else(|| format!("the configuration has no package for the template {path}"))?;
    let modules: String = rest.split('.').filter(|part| !part.is_empty()).map(|part| format!("::{}", snake(part))).collect();
    Ok(format!("{mapped}{modules}::{}", pascal(name)))
}

struct Emitter<'a> {
    config: &'a Config,
    templates: &'a BTreeMap<String, (Template, bool)>,
    scope: Vec<(String, Type)>,
    /// Statements that must stand before the one under construction: values that it only borrows.
    hoisted: Vec<String>,
    count: usize,
}

/// Rust for a sequence of nodes; neighboring text becomes one `push_str`.
#[derive(Default)]
struct Block {
    code: String,
    text: String,
}

impl Block {
    fn flush(&mut self) {
        if !self.text.is_empty() {
            let _ = writeln!(self.code, "{}", push(&std::mem::take(&mut self.text)));
        }
    }

    fn statement(&mut self, emitter: &mut Emitter, code: &str) {
        self.flush();
        for hoisted in emitter.hoisted.drain(..) {
            self.code.push_str(&hoisted);
        }
        self.code.push_str(code);
        self.code.push('\n');
    }
}

impl Emitter<'_> {
    fn template(&mut self, name: &str, template: &Template) -> Result<String> {
        let mut code = String::from("\n");
        for line in template.doc.lines() {
            let _ = writeln!(code, "/// {}", line.replace(['[', ']'], "`").replace('<', "\\<"));
        }
        let (mut fields, mut required, mut values, mut names) = (String::new(), Vec::new(), Vec::new(), Vec::new());
        let mut kinds = Vec::new();
        for param in &template.params {
            let at = |fault: Fault| Fault { line: Some(param.line), ..fault };
            let kind = Type::from_kotlin(&param.kind).map_err(|message| at(message.into()))?;
            let field = snake(&param.name);
            let _ = writeln!(fields, "pub {field}: {},", kind.rust());
            if let Some(default) = &param.default {
                let value = self.expr(default).and_then(|value| self.coerce(value, &kind)).map_err(at)?;
                if !self.hoisted.is_empty() {
                    return Err(at("a default value has to be a plain literal".into()));
                }
                values.push(format!("{field}: {}", bare(&value)));
            } else {
                required.push(format!("{field}: {}", kind.rust()));
                values.push(field.clone());
            }
            names.push(field);
            kinds.push((param.name.clone(), kind));
        }
        self.scope = kinds;
        let body = self.nodes(&template.body)?;
        let life = if names.is_empty() { "" } else { "<'a>" };
        if !fields.contains("'a") && !names.is_empty() {
            // Every struct has the lifetime, so that a new parameter does not change its type.
            fields.push_str("#[doc(hidden)]\npub lifetime: std::marker::PhantomData<&'a ()>,\n");
            values.push("lifetime: std::marker::PhantomData".into());
        }
        let _ = write!(code, "#[derive(Clone, Copy)]\npub struct {name}{life}");
        if names.is_empty() {
            code.push_str(";\n");
        } else {
            let _ = write!(code, " {{\n{fields}}}\n");
        }
        let new = if values.is_empty() { "Self".to_string() } else { format!("Self {{ {} }}", values.join(", ")) };
        let known = if names.is_empty() { String::new() } else { format!("let Self {{ {}, .. }} = *self;\n", names.join(", ")) };
        let known = if fields.contains("lifetime") { known } else { known.replace(", .. }", " }") };
        let _ = write!(
            code,
            "\nimpl{life} {name}{life} {{\npub fn new({}) -> Self {{\n{new}\n}}\n\n\
             #[allow(unused_variables)]\npub fn render(&self, out: &mut String) {{\n{known}{body}}}\n}}\n",
            required.join(", "),
        );
        if required.is_empty() {
            let any = if names.is_empty() { "" } else { "<'_>" };
            let _ = write!(code, "\nimpl Default for {name}{any} {{\nfn default() -> Self {{\nSelf::new()\n}}\n}}\n");
        }
        Ok(code)
    }

    /// Works with more names in scope. What it hoists stands outside of that scope, so it must not use them.
    fn scoped<T>(&mut self, names: &[(String, Type)], work: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let (depth, hoisted) = (self.scope.len(), self.hoisted.len());
        self.scope.extend_from_slice(names);
        let result = work(self);
        self.scope.truncate(depth);
        let bad = |(name, _): &&(String, Type)| self.hoisted[hoisted..].iter().any(|code| mentions(code, &snake(name)));
        if let Some((name, _)) = names.iter().find(bad) {
            return Err(format!("too much in one expression: put the part with {name} into a !{{val ...}} or an @if").into());
        }
        result
    }

    fn nodes(&mut self, nodes: &[Node]) -> Result<String> {
        let outer = std::mem::take(&mut self.hoisted);
        let depth = self.scope.len();
        let mut block = Block::default();
        for node in nodes {
            self.node(&node.kind, &mut block).map_err(|fault| Fault { line: fault.line.or(Some(node.line)), ..fault })?;
        }
        block.flush();
        self.scope.truncate(depth);
        self.hoisted = outer;
        Ok(block.code)
    }

    /// The body of a branch or loop, with more names in scope.
    fn body(&mut self, names: &[(String, Type)], nodes: &[Node]) -> Result<String> {
        self.scoped(names, |emitter| emitter.nodes(nodes))
    }

    fn node(&mut self, node: &Kind, block: &mut Block) -> Result<()> {
        match node {
            Kind::Text(text) => block.text.push_str(text),
            Kind::Out { expr: Expr::Str(text), escape }
                if *escape != Escape::Href && !text.contains(['&', '<', '>', '"', '\'']) =>
            {
                block.text.push_str(text);
            }
            Kind::Out { expr, escape } => {
                let write = writer(*escape);
                let (code, kind) = self.expr(expr)?;
                let code = bare(&code);
                let code = match &kind {
                    Str => format!("{write}(out, {code});"),
                    Owned => format!("{write}(out, &{});", receiver(code)),
                    Bool | Int | Double => format!("{write}(out, &{});", text_of(code, &kind)),
                    Content if matches!(escape, Escape::Text | Escape::None) => {
                        format!("({code})(out);").replace("(&rt::nothing)", "rt::nothing")
                    }
                    Opt(inner) => match **inner {
                        Str => format!("if let Some(value) = {code} {{\n{write}(out, value);\n}}"),
                        Owned => format!("if let Some(value) = &{code} {{\n{write}(out, value);\n}}"),
                        Bool | Int | Double => {
                            format!("if let Some(value) = {code} {{\n{write}(out, &{});\n}}", text_of("value", inner))
                        }
                        Content if matches!(escape, Escape::Text | Escape::None) => {
                            format!("if let Some(content) = {code} {{\ncontent(out);\n}}")
                        }
                        _ => return Err(format!("cannot write a {}", kind.name()).into()),
                    },
                    _ => return Err(format!("cannot write a {} here", kind.name()).into()),
                };
                // A name for a content needs no brackets to be called.
                let code = match code.strip_prefix('(').and_then(|rest| rest.strip_suffix(")(out);")) {
                    Some(name) if name.chars().all(|c| c.is_alphanumeric() || c == '_') => format!("{name}(out);"),
                    _ => code,
                };
                block.statement(self, &code);
            }
            Kind::Flag { name, expr } => {
                let (code, kind) = self.expr(expr)?;
                if kind != Bool {
                    return Err(format!("the attribute {name} takes a Boolean, found {}", kind.name()).into());
                }
                block.statement(self, &format!("if {} {{\n{}\n}}", bare(&code), push(&format!(" {name}"))));
            }
            Kind::Attr { name, quote, expr, escape } => {
                let (code, kind) = self.expr(expr)?;
                let start = format!(" {name}={quote}");
                let write = writer(*escape);
                let code = bare(&code);
                match &kind {
                    Bool => block.statement(self, &format!("if {code} {{\n{}\n}}", push(&format!("{start}true{quote}")))),
                    Str | Owned | Int | Double => {
                        block.text.push_str(&start);
                        let code = match kind {
                            Str => format!("{write}(out, {code});"),
                            Owned => format!("{write}(out, &{});", receiver(code)),
                            _ => format!("{write}(out, &{});", text_of(code, &kind)),
                        };
                        block.statement(self, &code);
                        block.text.push(*quote);
                    }
                    Opt(inner) if matches!(**inner, Str | Owned | Int | Double) => {
                        let value = match **inner {
                            Str => code.to_string(),
                            Owned => format!("{}.as_deref()", operand(code)),
                            _ => format!("{}.map(|value| {}).as_deref()", operand(code), text_of("value", inner)),
                        };
                        block.statement(self, &format!("rt::optional(out, {start:?}, {value}, {write});"));
                    }
                    kind => return Err(format!("cannot write a {} as the attribute {name}", kind.name()).into()),
                }
            }
            Kind::Val(name, value) => {
                let (code, kind) = self.expr(value)?;
                let rust = snake(name);
                let (borrow, kind) = match kind {
                    Null => return Err("a val needs a value that is not always null".into()),
                    Owned => (format!("\nlet {rust} = {rust}.as_str();"), Str),
                    OwnedZonedDateTime => (format!("\nlet {rust} = &{rust};"), ZonedDateTime),
                    Opt(inner) if *inner == Owned => (format!("\nlet {rust} = {rust}.as_deref();"), Opt(Box::new(Str))),
                    kind => (String::new(), kind),
                };
                block.statement(self, &format!("let {rust} = {};{borrow}", bare(&code)));
                self.scope.push((name.clone(), kind));
            }
            Kind::If(branches, other) => {
                if let ([(Expr::Bin("==", left, right), body)], Some(other)) = (&branches[..], other)
                    && let (Expr::Name(name), Expr::Null) = (&**left, &**right)
                {
                    // Only in the else of `x == null` has x a value.
                    let then = self.nodes(body)?;
                    let present = Expr::Bin("!=", Box::new(Expr::Name(name.clone())), Box::new(Expr::Null));
                    let (head, names) = self.condition(&present)?;
                    let other = self.body(&names, other)?;
                    block.statement(self, &format!("{head} {{\n{other}}} else {{\n{then}}}"));
                    return Ok(());
                }
                let mut code = String::new();
                for (index, (condition, body)) in branches.iter().enumerate() {
                    if index > 0 {
                        code.push_str(" else ");
                    }
                    let (head, names) = self.condition(condition)?;
                    let _ = write!(code, "{head} {{\n{}}}", self.body(&names, body)?);
                }
                if let Some(other) = other {
                    let _ = write!(code, " else {{\n{}}}", self.nodes(other)?);
                }
                block.statement(self, &code);
            }
            Kind::For(names, list, body) => {
                let (code, kind) = self.expr(list)?;
                let items = receiver(&code);
                let rust: Vec<String> = names.iter().map(|name| snake(name)).collect();
                let (head, kinds) = match (&kind, &rust[..]) {
                    (List, [item]) => (format!("for &{item} in {items}.iter() {{"), vec![Str]),
                    (Range, [item]) => (format!("for {item} in {} {{", bare(&code)), vec![Int]),
                    (Keys, [item]) => (format!("for &({item}, _) in {items}.iter() {{"), vec![Str]),
                    (Map, [item]) => (format!("for &{item} in {items}.iter() {{"), vec![Entry]),
                    (Map, [key, value]) => (format!("for &({key}, {value}) in {items}.iter() {{"), vec![Str, Str]),
                    (MultiMap, [key, value]) => (format!("for &({key}, {value}) in {items}.iter() {{"), vec![Str, List]),
                    (Indexed(inner), [index, item]) => {
                        let item_kind = if **inner == Map { Entry } else { Str };
                        (
                            format!("for ({index}, &{item}) in {items}.iter().enumerate() {{\nlet {index} = {index} as i32;"),
                            vec![Int, item_kind],
                        )
                    }
                    _ => return Err(format!("cannot loop over a {} with {} names", kind.name(), names.len()).into()),
                };
                let names: Vec<(String, Type)> = names.iter().cloned().zip(kinds).collect();
                let outer = std::mem::take(&mut self.hoisted);
                let body = self.body(&names, body)?;
                self.hoisted = outer;
                block.statement(self, &format!("{head}\n{body}}}"));
            }
            Kind::Call(path, arguments) => {
                let code = self.call(path, arguments)?;
                block.statement(self, &code);
            }
        }
        Ok(())
    }

    fn call(&mut self, path: &str, arguments: &[(String, Expr)]) -> Result<String> {
        let templates = self.templates;
        let (template, _) = templates.get(path).ok_or_else(|| format!("no template {path}"))?;
        if let Some((name, _)) = arguments.iter().find(|(name, _)| !template.params.iter().any(|param| param.name == *name)) {
            return Err(format!("{path} has no parameter {name}").into());
        }
        let (mut required, mut fields) = (Vec::new(), String::new());
        for param in &template.params {
            match arguments.iter().find(|(name, _)| *name == param.name) {
                Some((_, value)) => {
                    let value = self.expr(value)?;
                    let kind = Type::from_kotlin(&param.kind)?;
                    let value = self.coerce(value, &kind).map_err(|fault| format!("{}: {}", param.name, fault.message))?;
                    let (value, field) = (bare(&value), snake(&param.name));
                    if param.default.is_none() {
                        required.push(value.to_string());
                    } else if value == field {
                        let _ = writeln!(fields, "{field},");
                    } else {
                        let _ = writeln!(fields, "{field}: {value},");
                    }
                }
                None if param.default.is_none() => return Err(format!("{path} needs {}", param.name).into()),
                None => {}
            }
        }
        let target = target(self.config, path)?;
        let new = format!("{target}::new({})", required.join(", "));
        if fields.is_empty() {
            return Ok(format!("{new}.render(out);"));
        }
        // With every parameter given, `..new()` would have no effect. Assignments work for any number of them.
        if arguments.len() == template.params.len() {
            let fields: String = fields
                .lines()
                .map(|line| line.trim_end_matches(','))
                .map(|line| line.split_once(": ").unwrap_or((line, line)))
                .map(|(field, value)| format!("template.{field} = {value};\n"))
                .collect();
            return Ok(format!("{{\nlet mut template = {new};\n{fields}template.render(out);\n}}"));
        }
        Ok(format!("{target} {{\n{fields}..{new}\n}}\n.render(out);"))
    }

    // ------------------------------------------------------------------------------------------------ expressions

    /// `if ...` or, where the condition is a null check, `if let ...` with the name that has a value inside.
    fn condition(&mut self, condition: &Expr) -> Result<(String, Vec<(String, Type)>)> {
        if let Expr::Bin("!=", left, right) = condition
            && let (Expr::Name(name), Expr::Null) = (&**left, &**right)
            && let (code, Opt(inner)) = self.expr(left)?
        {
            return Ok((format!("if let Some({code}) = {code}"), vec![(name.clone(), *inner)]));
        }
        match self.expr(condition)? {
            (code, Bool) => Ok((format!("if {}", bare(&code)), Vec::new())),
            (_, kind) => Err(format!("a condition has to be a Boolean, found {}", kind.name()).into()),
        }
    }

    fn hoist(&mut self, code: &str) -> String {
        self.count += 1;
        let name = format!("kte_part{}", self.count);
        self.hoisted.push(format!("let {name} = {};\n", bare(code)));
        name
    }

    fn coerce(&mut self, (code, from): Value, to: &Type) -> Result<String> {
        Ok(match (&from, to) {
            (from, to) if from == to => code,
            (Owned, Str) | (OwnedZonedDateTime, ZonedDateTime) => format!("&{}", self.hoist(&code)),
            (Str, Owned) => format!("{code}.to_string()"),
            (Int, Double) => as_double(&code),
            (Null, Opt(_)) => "None".into(),
            (Opt(inner), Opt(wanted)) if **inner == Owned && **wanted == Str => format!("{}.as_deref()", self.hoist(&code)),
            (_, Opt(wanted)) if !matches!(from, Opt(_)) => {
                let value = self.coerce((code, from), wanted)?;
                format!("Some({})", bare(&value))
            }
            _ => return Err(format!("expected {}, found {}", to.name(), from.name()).into()),
        })
    }

    /// Two branches of one expression, with the type that covers both.
    fn unify(&mut self, left: Value, right: Value) -> Result<(String, String, Type)> {
        let plain = |kind: &Type| if let Opt(inner) = kind { (**inner).clone() } else { kind.clone() };
        let optional = [&left.1, &right.1].iter().any(|kind| matches!(kind, Null | Opt(_)));
        let kind = match (plain(&left.1), plain(&right.1)) {
            (Null, kind) | (kind, Null) => kind,
            (Str, Owned) | (Owned, Str) => Owned,
            (left, right) if left == right => left,
            (left, right) => return Err(format!("{} and {} have no common type", left.name(), right.name()).into()),
        };
        let wrap = |(code, from): Value| match &from {
            Null => "None".into(),
            Opt(inner) if **inner != kind => format!("{code}.map(str::to_string)"),
            Opt(_) => code,
            _ => {
                let code = if kind == Owned && from == Str { format!("{code}.to_string()") } else { code };
                if optional { format!("Some({})", bare(&code)) } else { code }
            }
        };
        let (left, right) = (wrap(left), wrap(right));
        Ok((left, right, if optional { Opt(Box::new(kind)) } else { kind }))
    }

    fn expr(&mut self, expr: &Expr) -> Result<Value> {
        Ok(match expr {
            Expr::Null => ("None".into(), Null),
            Expr::Bool(value) => (value.to_string(), Bool),
            Expr::Int(value) => (value.to_string(), Int),
            Expr::Double(value) => (value.clone(), Double),
            Expr::Str(value) => (format!("{value:?}"), Str),
            Expr::Template(parts) => {
                let mut values = Vec::new();
                for part in parts {
                    values.push(if let Expr::Str(text) = part { (text.clone(), Null) } else { self.part(part)? });
                }
                (concatenated(values)?, Owned)
            }
            Expr::Name(name) => {
                let kind = self.scope.iter().rev().find(|(known, _)| known == name);
                (snake(name), kind.ok_or_else(|| format!("unknown name {name}"))?.1.clone())
            }
            Expr::Not(value) => match self.expr(value)? {
                (code, Bool) => (format!("(!{code})"), Bool),
                (_, kind) => return Err(format!("! needs a Boolean, found {}", kind.name()).into()),
            },
            Expr::Neg(value) => match self.expr(value)? {
                (code, kind @ (Int | Double)) => (format!("(-{code})"), kind),
                (_, kind) => return Err(format!("- needs a number, found {}", kind.name()).into()),
            },
            Expr::Content(nodes) if nodes.is_empty() => ("&rt::nothing".into(), Content),
            Expr::Content(nodes) => {
                let body = self.nodes(nodes)?;
                (format!("&{}", self.hoist(&format!("|out: &mut String| {{\n{body}}}"))), Content)
            }
            Expr::If(condition, then, other) => {
                if let Expr::Bin("==", left, right) = &**condition
                    && let (Expr::Name(_), Expr::Null) = (&**left, &**right)
                {
                    let flipped = Expr::Bin("!=", left.clone(), right.clone());
                    return self.expr(&Expr::If(Box::new(flipped), other.clone(), then.clone()));
                }
                let (head, names) = self.condition(condition)?;
                let then = self.scoped(&names, |emitter| emitter.expr(then))?;
                let other = self.expr(other)?;
                let (then, other, kind) = self.unify(then, other)?;
                (format!("({head} {{ {} }} else {{ {} }})", bare(&then), bare(&other)), kind)
            }
            Expr::Lambda(params, body) => {
                let params: Vec<(String, Type)> =
                    params.iter().map(|(name, kind)| Ok((name.clone(), Type::from_kotlin(kind)?))).collect::<Result<_>>()?;
                let (code, kind) = self.scoped(&params, |emitter| emitter.expr(body))?;
                if params.iter().any(|(_, kind)| !matches!(kind, Bool | Int | Double)) {
                    return Err("a lambda in a val takes only numbers and Booleans".into());
                }
                let head: Vec<String> = params.iter().map(|(name, kind)| format!("{}: {}", snake(name), kind.rust())).collect();
                let kinds = params.into_iter().map(|(_, kind)| kind).collect();
                (format!("|{}| {}", head.join(", "), bare(&code)), Function(kinds, Box::new(kind)))
            }
            Expr::Index(value, index) => {
                let (code, kind) = self.expr(value)?;
                let index = self.expr(index)?;
                match (kind, &index.1) {
                    (List, Int) => (format!("{}[{}]", receiver(&code), index_of(&index.0)), Str),
                    (Map, Str | Owned) => (format!("rt::get({code}, {})", self.coerce(index, &Str)?), Opt(Box::new(Str))),
                    (MultiMap, Str | Owned) => (format!("rt::get({code}, {})", self.coerce(index, &Str)?), Opt(Box::new(List))),
                    (kind, index) => return Err(format!("no index of type {} on a {}", index.name(), kind.name()).into()),
                }
            }
            Expr::Bin(operator, left, right) => self.binary(operator, left, right)?,
            Expr::Member(value, name, safe) => self.member(value, name, *safe, None)?,
            Expr::Call(target, arguments) => match &**target {
                Expr::Member(value, name, safe) => self.member(value, name, *safe, Some(arguments))?,
                Expr::Name(name) => self.function(name, arguments)?,
                _ => return Err("unsupported call".into()),
            },
        })
    }

    fn binary(&mut self, operator: &str, left: &Expr, right: &Expr) -> Result<Value> {
        if operator == "+" {
            let mut parts = Vec::new();
            if self.concatenation(left, &mut parts)? | self.concatenation(right, &mut parts)? {
                return Ok((concatenated(parts)?, Owned));
            }
        }
        let (left_code, left_kind) = self.expr(left)?;
        let (right_code, right_kind) = self.expr(right)?;
        let numbers = matches!((&left_kind, &right_kind), (Int | Double, Int | Double));
        let mismatch = || Err(format!("no {operator} for {} and {}", left_kind.name(), right_kind.name()).into());
        Ok(match operator {
            "+" if left_kind == List && right_kind == List => (format!("[{left_code}, {right_code}].concat()"), List),
            "==" | "!=" if numbers && left_kind != right_kind => return mismatch(),
            "+" | "-" | "*" | "/" | "%" | "<" | ">" | "<=" | ">=" | "==" | "!=" if numbers => {
                let double = left_kind == Double || right_kind == Double;
                let side = |code: String, kind: &Type| if double && *kind == Int { as_double(&code) } else { code };
                let code = format!("({} {operator} {})", side(left_code, &left_kind), side(right_code, &right_kind));
                (
                    code,
                    if operator.contains(['<', '>', '=']) {
                        Bool
                    } else if double {
                        Double
                    } else {
                        Int
                    },
                )
            }
            "==" | "!=" if right_kind == Null => match left_kind {
                Opt(_) => (format!("{left_code}.is_{}()", if operator == "==" { "none" } else { "some" }), Bool),
                _ => return Err("a comparison with null, but the value is never null".into()),
            },
            "==" | "!=" => {
                let borrowed = |(code, kind): Value| match kind {
                    Owned => (format!("{code}.as_str()"), Str),
                    Opt(inner) if *inner == Owned => (format!("{code}.as_deref()"), Opt(Box::new(Str))),
                    kind => (code, kind),
                };
                let (left, right, kind) = self.unify(borrowed((left_code, left_kind)), borrowed((right_code, right_kind)))?;
                if !matches!(&kind, Bool | Int | Double | Str | List)
                    && !matches!(&kind, Opt(inner) if matches!(**inner, Bool | Int | Double | Str))
                {
                    return Err(format!("no {operator} for {}", kind.name()).into());
                }
                (format!("({left} {operator} {right})"), Bool)
            }
            "&&" | "||" if left_kind == Bool && right_kind == Bool => (format!("({left_code} {operator} {right_code})"), Bool),
            "in" | "!in" => {
                let code = match (&left_kind, &right_kind) {
                    (Str, List) => format!("{}.contains(&{left_code})", receiver(&right_code)),
                    (Str, Map | MultiMap | Keys) => format!("rt::get({right_code}, {left_code}).is_some()"),
                    (Int, Range) => format!("{right_code}.contains(&{left_code})"),
                    _ => return mismatch(),
                };
                (if operator == "in" { code } else { format!("(!{code})") }, Bool)
            }
            ".." if left_kind == Int && right_kind == Int => (format!("({left_code}..={right_code})"), Range),
            "?:" => match left_kind.clone() {
                Opt(inner) if matches!(right_kind, Opt(_)) && left_kind == right_kind => {
                    (format!("{left_code}.or({})", bare(&right_code)), Opt(inner))
                }
                Opt(inner) if *inner == Str && right_kind == Owned => {
                    (format!("{left_code}.map_or_else(|| {}, str::to_string)", bare(&right_code)), Owned)
                }
                Opt(inner) if *inner == Owned && right_kind == Str => {
                    (format!("{left_code}.unwrap_or_else(|| {right_code}.to_string())"), Owned)
                }
                Opt(inner) if *inner == right_kind => {
                    // Kotlin looks at the right side only when it needs it.
                    let lazy = right_code.contains(['(', '[']) && !right_code.starts_with(['"', '&']);
                    let code = if lazy {
                        format!("{left_code}.unwrap_or_else(|| {})", bare(&right_code))
                    } else {
                        format!("{left_code}.unwrap_or({right_code})")
                    };
                    (code, right_kind)
                }
                _ => return mismatch(),
            },
            _ => return mismatch(),
        })
    }

    /// Flattens a + b + c. Whether it holds a String decides whether + concatenates; literal text has the type Null here.
    fn concatenation(&mut self, expr: &Expr, parts: &mut Vec<Value>) -> Result<bool> {
        if let Expr::Bin("+", left, right) = expr {
            let start = parts.len();
            // Not `||`: the right side has to be looked at in any case. Kotlin adds from the left.
            let left_text = self.concatenation(left, parts)?;
            let right_text = self.concatenation(right, parts)?;
            if !(left_text | right_text) {
                parts.truncate(start);
                let value = self.expr(expr)?;
                parts.push(value);
            }
            return Ok(left_text | right_text);
        }
        if let Expr::Str(text) = expr {
            parts.push((text.clone(), Null));
            return Ok(true);
        }
        let value = self.part(expr)?;
        let text = matches!(value.1, Str | Owned);
        parts.push(value);
        Ok(text)
    }

    /// A value to append. An expression that is always null would look like literal text.
    fn part(&mut self, expr: &Expr) -> Result<Value> {
        match self.expr(expr)? {
            (_, Null) => Err("null in a String".into()),
            value => Ok(value),
        }
    }

    fn doubles(&mut self, arguments: &[Expr]) -> Result<Vec<String>> {
        arguments
            .iter()
            .map(|argument| {
                let value = self.expr(argument)?;
                Ok(bare(&self.coerce(value, &Double)?).to_string())
            })
            .collect()
    }

    fn function(&mut self, name: &str, arguments: &[Expr]) -> Result<Value> {
        match (name, arguments) {
            ("maxOf" | "minOf", [left, right]) => {
                let (left, right) = (self.expr(left)?, self.expr(right)?);
                match (&left.1, &right.1) {
                    (Int, Int) => Ok((format!("{}.{}({})", left.0, &name[..3], bare(&right.0)), Int)),
                    (Double, Double) => Ok((format!("f64::{}({}, {})", &name[..3], bare(&left.0), bare(&right.0)), Double)),
                    (left, right) => Err(format!("no {name} for {} and {}", left.name(), right.name()).into()),
                }
            }
            ("listOf" | "mapOf", _) => {
                let mut items = Vec::new();
                for argument in arguments {
                    items.push(match argument {
                        Expr::Bin("to", key, value) if name == "mapOf" => format!("({}, {})", self.text(key)?, self.text(value)?),
                        value if name == "listOf" => self.text(value)?,
                        _ => return Err("mapOf needs pairs with to".into()),
                    });
                }
                Ok((format!("&[{}]", items.join(", ")), if name == "listOf" { List } else { Map }))
            }
            _ => {
                let known = self.scope.iter().rev().find(|(known, _)| known == name).map(|(_, kind)| kind.clone());
                let Some(Function(params, result)) = known else { return Err(format!("unknown function {name}").into()) };
                Ok((format!("{}({})", snake(name), self.arguments(arguments, &params)?), *result))
            }
        }
    }

    fn arguments(&mut self, arguments: &[Expr], params: &[Type]) -> Result<String> {
        if arguments.len() != params.len() {
            return Err(format!("expected {} arguments, found {}", params.len(), arguments.len()).into());
        }
        let mut values = Vec::new();
        for (argument, param) in arguments.iter().zip(params) {
            let value = self.expr(argument)?;
            values.push(bare(&self.coerce(value, param)?).to_string());
        }
        Ok(values.join(", "))
    }

    fn text(&mut self, expr: &Expr) -> Result<String> {
        let value = self.expr(expr)?;
        Ok(bare(&self.coerce(value, &Str)?).to_string())
    }

    fn member(&mut self, target: &Expr, name: &str, safe: bool, arguments: Option<&[Expr]>) -> Result<Value> {
        // Static functions: Math.round, kotlin.math.sin, String.format, and the objects of the app.
        let object = match target {
            Expr::Name(name) if !self.scope.iter().any(|(known, _)| known == name) => Some(name.as_str()),
            Expr::Member(outer, name, false) if matches!(&**outer, Expr::Name(outer) if outer == "kotlin") => Some(name.as_str()),
            _ => None,
        };
        if let Some(object) = object {
            return self.static_member(object, name, arguments);
        }
        let (code, kind) = self.expr(target)?;
        let arguments = arguments.unwrap_or_default();
        if safe {
            let Opt(inner) = kind else { return Err("?. on a value that is never null".into()) };
            let (body, kind) = self.method("value", &inner, name, arguments)?;
            if matches!(kind, Opt(_)) {
                return Err(format!("?.{name} with a result that may be null is not supported").into());
            }
            return Ok((format!("{code}.map(|value| {})", bare(&body)), Opt(Box::new(kind))));
        }
        if let Opt(_) = kind {
            return Err(format!("{name} on a value that may be null").into());
        }
        self.method(receiver(&code), &kind, name, arguments)
    }

    fn static_member(&mut self, object: &str, name: &str, arguments: Option<&[Expr]>) -> Result<Value> {
        let member: Option<Member> = self.config.members.get(&(object.to_string(), name.to_string())).cloned();
        if let Some(Member { path, params, result }) = member {
            return match (params, arguments) {
                (None, None) => Ok((path, result)),
                (Some(params), Some(arguments)) => Ok((format!("{path}({})", self.arguments(arguments, &params)?), result)),
                _ => Err(format!("{object}.{name} is a function in one place and a value in the other").into()),
            };
        }
        Ok(match (object, name, arguments.unwrap_or_default()) {
            (
                "Math" | "math",
                "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "sqrt" | "toRadians" | "toDegrees",
                arguments @ [_],
            ) => (format!("f64::{}({})", snake(name), self.doubles(arguments)?.join(", ")), Double),
            ("Math", "round", arguments @ [_]) => (format!("rt::round({})", self.doubles(arguments)?.join(", ")), Int),
            ("String", "format", [Expr::Member(locale, root, false), Expr::Str(format), values @ ..])
                if root == "ROOT" && matches!(&**locale, Expr::Name(name) if name == "Locale") =>
            {
                let mut values = self.doubles(values)?.into_iter();
                let mut parts = Vec::new();
                let mut rest = format.as_str();
                while let Some((before, after)) = rest.split_once('%') {
                    let (digits, after) = after
                        .strip_prefix('.')
                        .and_then(|after| after.split_once('f'))
                        .ok_or("only %.<n>f is supported in a format")?;
                    let digits: usize = digits.parse().map_err(|_| "only %.<n>f is supported in a format")?;
                    let value = values.next().ok_or("too few values for the format")?;
                    parts.push((before.to_string(), Null));
                    parts.push((format!("rt::fixed({value}, {digits})"), Owned));
                    rest = after;
                }
                parts.push((rest.to_string(), Null));
                (concatenated(parts)?, Owned)
            }
            _ => return Err(format!("unknown {object}.{name}; the configuration can declare it").into()),
        })
    }

    fn method(&mut self, code: &str, kind: &Type, name: &str, arguments: &[Expr]) -> Result<Value> {
        Ok(match (kind, name, arguments) {
            (Str, "toString", []) => (code.into(), Str),
            (Bool | Int | Double, "toString", []) => (text_of(code, kind), Owned),
            (Int, "coerceIn", [low, high]) => {
                let (low, high) = (self.expr(low)?, self.expr(high)?);
                if (&low.1, &high.1) != (&Int, &Int) {
                    return Err("coerceIn on an Int needs two Int".into());
                }
                (format!("{}.clamp({}, {})", typed(code), bare(&low.0), bare(&high.0)), Int)
            }
            (Double, "coerceIn", [_, _]) => (format!("{}.clamp({})", typed(code), self.doubles(arguments)?.join(", ")), Double),
            (List | Map | MultiMap, "size", []) => (format!("({code}.len() as i32)"), Int),
            (List | Map | MultiMap | Str | Owned, "isEmpty", []) => (format!("{code}.is_empty()"), Bool),
            (List | Map | MultiMap | Str | Owned, "isNotEmpty", []) => (format!("(!{code}.is_empty())"), Bool),
            (Str | Owned, "isBlank", []) => (format!("{code}.trim().is_empty()"), Bool),
            (Str | Owned, "isNotBlank", []) => (format!("(!{code}.trim().is_empty())"), Bool),
            (Map, "entries", []) => (format!("&{code}"), Map),
            (Map, "keys", []) => (format!("&{code}"), Keys),
            (List | Map, "withIndex", []) => (format!("&{code}"), Indexed(Box::new(kind.clone()))),
            (List, "first", []) => (format!("{code}[0]"), Str),
            (List, "joinToString", []) => (format!("{code}.join(\", \")"), Owned),
            (List, "joinToString", [separator]) => (format!("{code}.join({})", self.text(separator)?), Owned),
            (Entry, "key", []) => (format!("{code}.0"), Str),
            (Entry, "value", []) => (format!("{code}.1"), Str),
            (Str | Owned, "uppercase", []) => (format!("{code}.to_uppercase()"), Owned),
            (Str | Owned, "lowercase", []) => (format!("{code}.to_lowercase()"), Owned),
            (Str, "trim", []) => (format!("{code}.trim()"), Str),
            (Str | Owned, "contains" | "startsWith" | "endsWith", [part]) => {
                let method = if name == "contains" { name.to_string() } else { snake(name) };
                (format!("{code}.{method}({})", self.text(part)?), Bool)
            }
            (Str | Owned, "replace", [from, to]) => (format!("{code}.replace({}, {})", self.text(from)?, self.text(to)?), Owned),
            (Str, "substringBefore", [end]) => (format!("rt::before({code}, {})", self.text(end)?), Str),
            (Str | Owned, "split", [separator]) => {
                let text = if *kind == Owned { self.hoist(code) } else { code.to_string() };
                (format!("&{text}.split({}).collect::<Vec<_>>()", self.text(separator)?), List)
            }
            (Str, "replaceFirstChar", [Expr::Lambda(_, body)]) if matches!(&**body, Expr::Call(call, _) if matches!(&**call, Expr::Member(_, name, false) if name == "uppercase")) => {
                (format!("rt::capitalized({code})"), Owned)
            }
            (List, "associateWith", [Expr::Lambda(_, body)]) => {
                let body = self.scoped(&[("it".into(), Str)], |emitter| emitter.text(body))?;
                (format!("&{code}.iter().map(|&it| (it, {body})).collect::<Vec<_>>()"), Map)
            }
            (LocalTime, "format", [Expr::Call(function, pattern)])
                if matches!(&**function, Expr::Member(_, name, false) if name == "ofPattern") && pattern.len() == 1 =>
            {
                (format!("rt::time({code}, {})", self.text(&pattern[0])?), Owned)
            }
            (ZonedDateTime | OwnedZonedDateTime, "year", []) => (format!("i32::from({code}.year())"), Int),
            (ZonedDateTime | OwnedZonedDateTime, "dayOfYear", []) => (format!("i32::from({code}.day_of_year())"), Int),
            (ZonedDateTime | OwnedZonedDateTime, "toLocalTime", []) => (format!("{code}.time()"), LocalTime),
            (LocalTime, "toSecondOfDay", []) => (format!("rt::second_of_day({code})"), Int),
            _ => return Err(format!("{name} with {} arguments on a {} is not supported", arguments.len(), kind.name()).into()),
        })
    }
}

fn writer(escape: Escape) -> &'static str {
    match escape {
        Escape::Text => "rt::text",
        Escape::Attribute => "rt::attribute",
        Escape::Href => "rt::href",
        Escape::None => "String::push_str",
    }
}

/// A number or Boolean as an owned String, the way Kotlin prints it.
fn text_of(code: &str, kind: &Type) -> String {
    match kind {
        Double => format!("rt::double({})", bare(code)),
        _ => format!("{}.to_string()", operand(code)),
    }
}

/// A literal with its type: a method on a bare number does not compile.
fn typed(code: &str) -> String {
    if code.bytes().all(|byte| byte.is_ascii_digit()) {
        format!("{code}_i32")
    } else if code.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.') {
        format!("{code}_f64")
    } else {
        code.to_string()
    }
}

fn index_of(code: &str) -> String {
    if code.bytes().all(|byte| byte.is_ascii_digit()) { code.to_string() } else { format!("{code} as usize") }
}

/// `format!` for values and literal texts, which have the type Null.
fn concatenated(parts: Vec<Value>) -> Result<String> {
    let (mut format, mut values) = (String::new(), Vec::new());
    for (code, kind) in parts {
        match kind {
            Null => {
                format.push_str(&code.replace('{', "{{").replace('}', "}}"));
                continue;
            }
            Double => values.push(format!("rt::double({})", bare(&code))),
            Str | Owned | Int | Bool => values.push(bare(code.strip_suffix(".to_string()").unwrap_or(&code)).to_string()),
            kind => return Err(format!("cannot put a {} into a String", kind.name()).into()),
        }
        format.push_str("{}");
    }
    Ok(match &values[..] {
        [] => format!("{:?}.to_string()", format.replace("{{", "{").replace("}}", "}")),
        [value] if format == "{}" && value.starts_with("rt::") => value.clone(),
        [value] if format == "{}" => format!("{}.to_string()", operand(value)),
        _ => format!("format!({format:?}, {})", values.join(", ")),
    })
}
