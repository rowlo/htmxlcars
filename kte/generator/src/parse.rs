//! Reads a subset of kte. Anything else is an error with file and line, never a guess.

use crate::Error;

#[derive(Debug, Clone)]
pub struct Node {
    pub line: usize,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Escape {
    Text,
    Attribute,
    /// The `href` of a link, where jte drops a `javascript:` URL.
    Href,
    /// `$unsafe{expression}`
    None,
}

#[derive(Debug, Clone)]
pub enum Kind {
    Text(String),
    /// `${expression}` in text, or in an attribute beside other text.
    Out {
        expr: Expr,
        escape: Escape,
    },
    /// ` name="${expression}"`: absent on null.
    Attr {
        name: String,
        quote: char,
        expr: Expr,
        escape: Escape,
    },
    /// The same for an attribute that HTML knows as boolean: bare on true, absent on false.
    Flag {
        name: String,
        expr: Expr,
    },
    Val(String, Expr),
    If(Vec<(Expr, Vec<Node>)>, Option<Vec<Node>>),
    For(Vec<String>, Expr, Vec<Node>),
    Call(String, Vec<(String, Expr)>),
}

#[derive(Debug, Clone)]
pub enum Expr {
    Null,
    Bool(bool),
    Int(i32),
    Double(String),
    Str(String),
    /// `"a $b ${c}"`
    Template(Vec<Expr>),
    Name(String),
    Member(Box<Expr>, String, bool),
    Call(Box<Expr>, Vec<Expr>),
    Index(Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Bin(&'static str, Box<Expr>, Box<Expr>),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    Lambda(Vec<(String, String)>, Box<Expr>),
    Content(Vec<Node>),
}

#[derive(Debug, Clone)]
pub struct Param {
    pub line: usize,
    pub name: String,
    pub kind: String,
    pub default: Option<Expr>,
}

pub struct Template {
    pub file: String,
    pub params: Vec<Param>,
    pub doc: String,
    pub body: Vec<Node>,
}

pub struct Parser<'a> {
    source: &'a str,
    at: usize,
    file: &'a str,
    one_line: bool,
    html: Html,
}

/// Where in the HTML the parser is: what decides how an expression is escaped.
#[derive(Default)]
struct Html {
    tag: String,
    in_tag: bool,
    /// The text of the tag since the last space, and the name of the attribute that an open quote belongs to.
    word: String,
    attribute: String,
    quote: Option<char>,
    /// In a script or style element: only its end tag is markup.
    raw: bool,
}

/// The attributes that jte writes without a value.
const FLAGS: [&str; 27] = [
    "allowfullscreen",
    "allowpaymentrequest",
    "async",
    "autofocus",
    "autoplay",
    "checked",
    "controls",
    "default",
    "defer",
    "disabled",
    "formnovalidate",
    "hidden",
    "inert",
    "ismap",
    "itemscope",
    "loop",
    "multiple",
    "muted",
    "nomodule",
    "novalidate",
    "open",
    "playsinline",
    "readonly",
    "required",
    "reversed",
    "selected",
    "truespeed",
];

/// What starts a directive. Any other @ is text, such as the one of a mail address.
const UNSUPPORTED: [&str; 10] =
    ["@import", "@param", "@elseif", "@else", "@endif", "@endfor", "@endraw", "@tag.", "@layout.", "@if"];

type Result<T> = std::result::Result<T, Error>;

pub fn template(file: &str, source: &str, with_body: bool) -> Result<Template> {
    let mut parser = Parser { source, at: 0, file, one_line: false, html: Html::default() };
    let mut params = Vec::new();
    let mut comment: Option<usize> = None;
    loop {
        let start = parser.at;
        parser.space();
        if parser.eat("@import ") {
            parser.line_rest();
        } else if parser.eat("@param ") {
            params.push(parser.param()?);
        } else if parser.eat("<%--") {
            comment = comment.or(Some(start));
            parser.skip_to("--%>")?;
            continue;
        } else {
            // A comment after the last parameter belongs to the body, with the spaces around it.
            parser.at = comment.unwrap_or(start);
            break;
        }
        comment = None;
    }
    let doc = source.split_once("<%--").and_then(|(_, rest)| rest.split_once("--%>")).map_or("", |(doc, _)| doc);
    let doc = doc.lines().map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\n");
    let body = if with_body { parser.nodes(&[])? } else { Vec::new() };
    if with_body && parser.at < source.len() {
        return parser.fail("unexpected end of a block");
    }
    Ok(Template { file: file.to_string(), params, doc, body })
}

impl Parser<'_> {
    fn rest(&self) -> &str {
        &self.source[self.at..]
    }

    fn fail<T>(&self, message: &str) -> Result<T> {
        let near: String = self.rest().chars().take(40).collect();
        Err(Error { file: self.file.to_string(), line: self.line(), message: format!("{message} at {near:?}") })
    }

    fn line(&self) -> usize {
        self.source[..self.at].matches('\n').count() + 1
    }

    fn eat(&mut self, text: &str) -> bool {
        let found = self.rest().starts_with(text);
        if found {
            self.at += text.len();
        }
        found
    }

    fn need(&mut self, text: &str) -> Result<()> {
        self.space();
        if self.eat(text) { Ok(()) } else { self.fail(&format!("expected {text:?}")) }
    }

    fn space(&mut self) {
        while let Some(c) = self.rest().chars().next() {
            if !c.is_whitespace() || (self.one_line && c == '\n') {
                break;
            }
            self.at += c.len_utf8();
        }
    }

    fn line_rest(&mut self) {
        self.at += self.rest().find('\n').map_or(self.rest().len(), |end| end + 1);
    }

    fn name(&mut self) -> Result<String> {
        self.space();
        let length = self.rest().find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(self.rest().len());
        if length == 0 {
            return self.fail("expected a name");
        }
        let name = self.rest()[..length].to_string();
        self.at += length;
        Ok(name)
    }

    fn param(&mut self) -> Result<Param> {
        let position = self.line();
        let name = self.name()?;
        self.need(":")?;
        let line = self.rest().lines().next().unwrap_or("");
        let kind = line.split('=').next().unwrap_or("").trim().to_string();
        let default_at = line.find('=');
        let mut default = None;
        if let Some(offset) = default_at {
            self.at += offset + 1;
            self.one_line = true;
            default = Some(self.expr()?);
            self.space();
            self.one_line = false;
            if !self.rest().starts_with('\n') {
                return self.fail("unexpected text after a default value");
            }
        }
        self.line_rest();
        Ok(Param { line: position, name, kind, default })
    }

    // ------------------------------------------------------------------------------------------------ markup

    fn nodes(&mut self, ends: &[&str]) -> Result<Vec<Node>> {
        let mut nodes = Vec::new();
        let mut text = String::new();
        while self.at < self.source.len() && !ends.iter().any(|end| self.rest().starts_with(end)) {
            let line = self.line();
            if self.eat("<%--") {
                self.skip_to("--%>")?;
            } else if !self.html.raw && !self.html.in_tag && self.eat("<!--") {
                self.skip_to("-->")?;
            } else if self.html.raw
                && (self.rest().starts_with("/*") || (self.html.tag == "script" && self.rest().starts_with("//")))
            {
                return self.fail("a comment in a script or style is not supported");
            } else if self.eat("@raw") {
                let start = self.at;
                self.skip_to("@endraw")?;
                text.push_str(&self.source[start..self.at - "@endraw".len()]);
            } else if self.eat("${") {
                self.output(line, &mut nodes, &mut text)?;
            } else if self.eat("$unsafe{") {
                let expr = self.expr()?;
                self.need("}")?;
                flush(line, &mut nodes, &mut text);
                nodes.push(Node { line, kind: Kind::Out { expr, escape: Escape::None } });
            } else if let Some(kind) = self.directive()? {
                flush(line, &mut nodes, &mut text);
                nodes.push(Node { line, kind });
            } else {
                let c = self.rest().chars().next().unwrap_or_default();
                self.follow(c);
                text.push(c);
                self.at += c.len_utf8();
            }
        }
        flush(self.line(), &mut nodes, &mut text);
        Ok(nodes)
    }

    fn skip_to(&mut self, end: &str) -> Result<()> {
        match self.rest().find(end) {
            Some(length) => {
                self.at += length + end.len();
                Ok(())
            }
            None => self.fail(&format!("no {end} found")),
        }
    }

    fn directive(&mut self) -> Result<Option<Kind>> {
        let Some(directive) = ["!{", "@if(", "@for(", "@template."].iter().find(|word| self.rest().starts_with(**word)) else {
            return if UNSUPPORTED.iter().any(|word| self.rest().starts_with(word)) {
                self.fail("unexpected directive")
            } else {
                Ok(None)
            };
        };
        if self.html.in_tag {
            return self.fail("a directive inside a tag is not supported");
        }
        self.at += directive.len();
        Ok(Some(match *directive {
            "!{" => self.value()?,
            "@if(" => self.condition()?,
            "@for(" => self.repetition()?,
            _ => self.call()?,
        }))
    }

    fn follow(&mut self, c: char) {
        let rest = &self.source[self.at..];
        let next = rest.chars().nth(1).unwrap_or(' ');
        let html = &mut self.html;
        if let Some(quote) = html.quote {
            if c == quote {
                html.quote = None;
                html.word.clear();
            }
        } else if html.in_tag {
            match c {
                '"' | '\'' => {
                    html.quote = Some(c);
                    html.attribute = html.word.strip_suffix('=').unwrap_or("").to_string();
                }
                '>' => {
                    html.in_tag = false;
                    html.raw = html.tag == "script" || html.tag == "style";
                }
                c if c.is_whitespace() => html.word.clear(),
                c => html.word.push(c),
            }
        } else if c == '<'
            && if html.raw {
                rest[1..].starts_with(&format!("/{}", html.tag))
            } else {
                next.is_alphabetic() || next == '/' || next == '!'
            }
        {
            let tag = &rest[1..];
            let end = tag.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(tag.len());
            html.tag = tag[..end].to_string();
            html.word.clear();
            html.in_tag = true;
        }
    }

    fn output(&mut self, line: usize, nodes: &mut Vec<Node>, text: &mut String) -> Result<()> {
        if self.html.raw || (self.html.in_tag && self.html.quote.is_none()) {
            return self.fail("an expression is only supported in text and in quoted attributes");
        }
        let expr = self.expr()?;
        self.need("}")?;
        let Some(quote) = self.html.quote else {
            flush(line, nodes, text);
            nodes.push(Node { line, kind: Kind::Out { expr, escape: Escape::Text } });
            return Ok(());
        };
        let name = self.html.attribute.clone();
        if name.is_empty() {
            return self.fail("expected name=\"${expression}\", without spaces");
        }
        if name.starts_with("on") || name == "style" {
            return self.fail("no expression in an event handler or a style attribute");
        }
        let escape = if self.html.tag == "a" && name == "href" { Escape::Href } else { Escape::Attribute };
        let start = format!("{name}={quote}");
        if text.ends_with(&start) && self.rest().starts_with(quote) {
            // The whole value: the expression decides whether there is an attribute at all.
            text.truncate(text.len() - start.len() - 1);
            flush(line, nodes, text);
            self.at += quote.len_utf8();
            self.html.quote = None;
            self.html.word.clear();
            let flag = FLAGS.contains(&name.as_str());
            nodes.push(Node {
                line,
                kind: if flag { Kind::Flag { name, expr } } else { Kind::Attr { name, quote, expr, escape } },
            });
        } else {
            flush(line, nodes, text);
            nodes.push(Node { line, kind: Kind::Out { expr, escape } });
        }
        Ok(())
    }

    fn value(&mut self) -> Result<Kind> {
        self.need("val ")?;
        let name = self.name()?;
        self.need("=")?;
        let value = self.expr()?;
        self.need("}")?;
        Ok(Kind::Val(name, value))
    }

    fn condition(&mut self) -> Result<Kind> {
        let mut branches = Vec::new();
        let ends = ["@elseif(", "@else", "@endif"];
        loop {
            let condition = self.expr()?;
            self.need(")")?;
            branches.push((condition, self.nodes(&ends)?));
            if self.eat("@elseif(") {
                continue;
            }
            let other = if self.eat("@else") { Some(self.nodes(&["@endif"])?) } else { None };
            self.need("@endif")?;
            return Ok(Kind::If(branches, other));
        }
    }

    fn repetition(&mut self) -> Result<Kind> {
        let mut names = Vec::new();
        self.space();
        if self.eat("(") {
            names.push(self.name()?);
            self.need(",")?;
            names.push(self.name()?);
            self.need(")")?;
        } else {
            names.push(self.name()?);
        }
        self.need("in ")?;
        let list = self.expr()?;
        self.need(")")?;
        let body = self.nodes(&["@endfor"])?;
        self.need("@endfor")?;
        Ok(Kind::For(names, list, body))
    }

    fn call(&mut self) -> Result<Kind> {
        let Some(end) = self.rest().find('(') else { return self.fail("expected (") };
        let path = self.rest()[..end].to_string();
        self.at += end + 1;
        let mut arguments = Vec::new();
        self.space();
        while !self.eat(")") {
            let name = self.name()?;
            self.need("=")?;
            arguments.push((name, self.expr()?));
            self.space();
            if !self.eat(",") && !self.rest().starts_with(')') {
                return self.fail("expected , or )");
            }
            self.space();
        }
        Ok(Kind::Call(path, arguments))
    }

    // ------------------------------------------------------------------------------------------------ Kotlin

    /// Binary operators from the loosest to the tightest, as in the grammar of Kotlin.
    const LEVELS: [&'static [&'static str]; 9] =
        [&["||"], &["&&"], &["==", "!="], &["<=", ">=", "<", ">"], &["!in ", "in "], &["?:"], &["to "], &[".."], &["+", "-"]];

    pub fn expr(&mut self) -> Result<Expr> {
        self.binary(0)
    }

    fn binary(&mut self, level: usize) -> Result<Expr> {
        let next = |parser: &mut Self| if level + 1 < Self::LEVELS.len() { parser.binary(level + 1) } else { parser.product() };
        let mut left = next(self)?;
        loop {
            self.space();
            let Some(operator) = Self::LEVELS[level].iter().find(|operator| self.rest().starts_with(**operator)) else {
                return Ok(left);
            };
            self.at += operator.len();
            left = Expr::Bin(operator.trim(), Box::new(left), Box::new(next(self)?));
        }
    }

    fn product(&mut self) -> Result<Expr> {
        let mut left = self.unary()?;
        loop {
            self.space();
            let Some(operator) = ["*", "/", "%"].into_iter().find(|operator| self.rest().starts_with(operator)) else {
                return Ok(left);
            };
            self.at += 1;
            left = Expr::Bin(operator, Box::new(left), Box::new(self.unary()?));
        }
    }

    fn unary(&mut self) -> Result<Expr> {
        self.space();
        if self.eat("-") {
            Ok(Expr::Neg(Box::new(self.unary()?)))
        } else if self.eat("!") {
            Ok(Expr::Not(Box::new(self.unary()?)))
        } else {
            self.postfix()
        }
    }

    fn postfix(&mut self) -> Result<Expr> {
        let mut value = self.primary()?;
        loop {
            if self.eat("?.") {
                value = Expr::Member(Box::new(value), self.name()?, true);
            } else if self.rest().starts_with('.') && !self.rest().starts_with("..") {
                self.at += 1;
                value = Expr::Member(Box::new(value), self.name()?, false);
            } else if self.eat("(") {
                value = Expr::Call(Box::new(value), self.arguments()?);
            } else if self.eat("[") {
                let index = self.expr()?;
                self.need("]")?;
                value = Expr::Index(Box::new(value), Box::new(index));
            } else if self.rest().starts_with(" {") && matches!(value, Expr::Member(..)) {
                self.at += 2;
                let lambda = self.lambda()?;
                value = Expr::Call(Box::new(value), vec![lambda]);
            } else {
                return Ok(value);
            }
        }
    }

    fn arguments(&mut self) -> Result<Vec<Expr>> {
        let one_line = std::mem::replace(&mut self.one_line, false);
        let mut arguments = Vec::new();
        self.space();
        while !self.eat(")") {
            arguments.push(self.expr()?);
            self.space();
            if !self.eat(",") && !self.rest().starts_with(')') {
                return self.fail("expected , or )");
            }
            self.space();
        }
        self.one_line = one_line;
        Ok(arguments)
    }

    fn lambda(&mut self) -> Result<Expr> {
        let mut params = Vec::new();
        let head = self.rest().split('}').next().unwrap_or("");
        if head.contains("->") {
            loop {
                let name = self.name()?;
                self.need(":")?;
                params.push((name, self.name()?));
                self.space();
                if !self.eat(",") {
                    break;
                }
            }
            self.need("->")?;
        }
        let body = self.expr()?;
        self.need("}")?;
        Ok(Expr::Lambda(params, Box::new(body)))
    }

    fn primary(&mut self) -> Result<Expr> {
        self.space();
        if self.eat("(") {
            let value = self.expr()?;
            self.need(")")?;
            return Ok(value);
        }
        if self.eat("@`") {
            let outer = std::mem::take(&mut self.html);
            let one_line = std::mem::replace(&mut self.one_line, false);
            let nodes = self.nodes(&["`"])?;
            self.need("`")?;
            self.html = outer;
            self.one_line = one_line;
            return Ok(Expr::Content(nodes));
        }
        if self.eat("{") {
            return self.lambda();
        }
        if self.eat("\"") {
            return self.string();
        }
        if self.rest().starts_with(|c: char| c.is_ascii_digit()) {
            let text = self.rest();
            let mut end = text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len());
            let fraction = text[end..].strip_prefix('.').filter(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
            if let Some(fraction) = fraction {
                end += 1 + fraction.find(|c: char| !c.is_ascii_digit()).unwrap_or(fraction.len());
            }
            let (number, double) = (text[..end].to_string(), fraction.is_some());
            self.at += end;
            return if double {
                Ok(Expr::Double(number))
            } else {
                number.parse().map(Expr::Int).or_else(|_| self.fail("number too large"))
            };
        }
        let name = self.name()?;
        Ok(match name.as_str() {
            "null" => Expr::Null,
            "true" => Expr::Bool(true),
            "false" => Expr::Bool(false),
            "if" => {
                self.need("(")?;
                let condition = self.expr()?;
                self.need(")")?;
                let then = self.expr()?;
                self.need("else")?;
                Expr::If(Box::new(condition), Box::new(then), Box::new(self.expr()?))
            }
            _ => Expr::Name(name),
        })
    }

    fn string(&mut self) -> Result<Expr> {
        let mut parts = Vec::new();
        let mut text = String::new();
        loop {
            let Some(c) = self.rest().chars().next() else { return self.fail("string without an end") };
            self.at += c.len_utf8();
            match c {
                '"' if parts.is_empty() => return Ok(Expr::Str(text)),
                '"' => {
                    parts.push(Expr::Str(text));
                    return Ok(Expr::Template(parts));
                }
                '\\' => {
                    let escapes = [("n", '\n'), ("t", '\t'), ("r", '\r'), ("\"", '"'), ("'", '\''), ("\\", '\\'), ("$", '$')];
                    match escapes.iter().find(|(name, _)| self.rest().starts_with(name)) {
                        Some((_, c)) => text.push(*c),
                        None => return self.fail("unsupported escape in a string"),
                    }
                    self.at += 1;
                }
                '$' if self.eat("{") => {
                    parts.push(Expr::Str(std::mem::take(&mut text)));
                    parts.push(self.expr()?);
                    self.need("}")?;
                }
                '$' if self.rest().starts_with(|c: char| c.is_alphabetic() || c == '_') => {
                    parts.push(Expr::Str(std::mem::take(&mut text)));
                    let name = self.name()?;
                    parts.push(Expr::Name(name));
                }
                _ => text.push(c),
            }
        }
    }
}

fn flush(line: usize, nodes: &mut Vec<Node>, text: &mut String) {
    if !text.is_empty() {
        nodes.push(Node { line, kind: Kind::Text(std::mem::take(text)) });
    }
}
