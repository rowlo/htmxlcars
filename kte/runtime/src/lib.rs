//! What the generated code calls: the escaping of jte and the number formats of Java. An app needs only [`Content`] of it.

/// A piece of markup that a template takes as a parameter: a function that writes it.
pub type Content<'a> = &'a dyn Fn(&mut String);

/// `java.time.LocalTime`
#[cfg(feature = "time")]
pub type LocalTime = jiff::civil::Time;

/// `java.time.ZonedDateTime`
#[cfg(feature = "time")]
pub type ZonedDateTime = jiff::ZonedDateTime;

/// Empty content.
pub fn nothing(_: &mut String) {}

fn escape(out: &mut String, value: &str, special: &[char], entity: fn(char) -> &'static str) {
    let mut rest = value;
    while let Some(at) = rest.find(special) {
        out.push_str(&rest[..at]);
        let c = rest[at..].chars().next().unwrap_or_default();
        out.push_str(entity(c));
        rest = &rest[at + c.len_utf8()..];
    }
    out.push_str(rest);
}

fn entity(c: char) -> &'static str {
    match c {
        '&' => "&amp;",
        '<' => "&lt;",
        '>' => "&gt;",
        '"' => "&#34;",
        _ => "&#39;",
    }
}

pub fn text(out: &mut String, value: &str) {
    escape(out, value, &['&', '<', '>'], entity);
}

pub fn attribute(out: &mut String, value: &str) {
    escape(out, value, &['\'', '"', '&', '<'], entity);
}

/// The href of a link: a javascript: URL is dropped, as jte does it.
pub fn href(out: &mut String, value: &str) {
    let start: String = value.chars().filter(|c| !c.is_whitespace()).take(11).collect();
    if !start.eq_ignore_ascii_case("javascript:") {
        attribute(out, value);
    }
}

/// An attribute that is absent on null. `start` is everything up to the value, with the quote that also ends it.
pub fn optional(out: &mut String, start: &str, value: Option<&str>, write: fn(&mut String, &str)) {
    if let Some(value) = value {
        out.push_str(start);
        write(out, value);
        out.extend(start.chars().next_back());
    }
}

/// `Double.toString`. Of two texts that are equally short and close, Java may pick the other one.
pub fn double(value: f64) -> String {
    let size = value.abs();
    if size == 0.0 || (1e-3..1e7).contains(&size) || !value.is_finite() {
        return if value.is_infinite() {
            if value > 0.0 { "Infinity" } else { "-Infinity" }.into()
        } else {
            format!("{value:?}")
        };
    }
    let text = format!("{value:E}");
    if text.contains('.') { text } else { text.replace('E', ".0E") }
}

/// `Math.round`, up to the range of an Int
pub fn round(value: f64) -> i32 {
    let low = value.floor();
    // Not floor(value + 0.5): that sum is rounded itself.
    (if value - low >= 0.5 { low + 1.0 } else { low }) as i32
}

/// `String.format("%.<digits>f")`: Java rounds the shortest decimal text half up, Rust the exact binary value half to even.
pub fn fixed(value: f64, digits: usize) -> String {
    let text = format!("{:?}", value.abs());
    if !value.is_finite() || text.contains('e') {
        return format!("{value:.digits$}");
    }
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let mut number: Vec<u8> = whole.bytes().chain(fraction.bytes().chain(std::iter::repeat(b'0')).take(digits)).collect();
    if fraction.as_bytes().get(digits).is_some_and(|digit| *digit >= b'5') {
        let mut at = number.len();
        loop {
            if at == 0 {
                number.insert(0, b'1');
                break;
            }
            at -= 1;
            if number[at] < b'9' {
                number[at] += 1;
                break;
            }
            number[at] = b'0';
        }
    }
    let mut text = String::from_utf8_lossy(&number).into_owned();
    if digits > 0 {
        text.insert(text.len() - digits, '.');
    }
    if value.is_sign_negative() { format!("-{text}") } else { text }
}

pub fn get<T: Copy>(map: &[(&str, T)], key: &str) -> Option<T> {
    map.iter().find(|(known, _)| *known == key).map(|(_, value)| *value)
}

pub fn before<'a>(text: &'a str, end: &str) -> &'a str {
    text.split_once(end).map_or(text, |(before, _)| before)
}

pub fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

#[cfg(feature = "time")]
pub fn second_of_day(time: LocalTime) -> i32 {
    i32::from(time.hour()) * 3600 + i32::from(time.minute()) * 60 + i32::from(time.second())
}

/// `DateTimeFormatter`, only with the letters HH, mm and ss. All others stay as they are.
#[cfg(feature = "time")]
pub fn time(time: LocalTime, pattern: &str) -> String {
    pattern
        .replace("HH", &format!("{:02}", time.hour()))
        .replace("mm", &format!("{:02}", time.minute()))
        .replace("ss", &format!("{:02}", time.second()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(write: fn(&mut String, &str), value: &str) -> String {
        let mut out = String::new();
        write(&mut out, value);
        out
    }

    #[test]
    fn escapes_like_jte() {
        assert_eq!(written(text, "<a> & \"b\" 'c'"), "&lt;a&gt; &amp; \"b\" 'c'");
        assert_eq!(written(attribute, "<a> & \"b\" 'c'"), "&lt;a> &amp; &#34;b&#34; &#39;c&#39;");
        assert_eq!(written(href, "/a?b&c"), "/a?b&amp;c");
        for bad in ["javascript:x", "JavaScript:x", " javascript:x"] {
            assert_eq!(written(href, bad), "", "{bad}");
        }
    }

    #[test]
    fn numbers_look_like_those_of_java() {
        for (value, expected) in [
            (0.0, "0.0"),
            (-0.0, "-0.0"),
            (1.0, "1.0"),
            (0.001, "0.001"),
            (0.0001, "1.0E-4"),
            (9_999_999.0, "9999999.0"),
            (1e7, "1.0E7"),
            (1.0 / 3.0, "0.3333333333333333"),
            (f64::NAN, "NaN"),
            (f64::INFINITY, "Infinity"),
        ] {
            assert_eq!(double(value), expected);
        }
        assert_eq!([round(2.5), round(-2.5), round(0.499_999_999_999_999_94)], [3, -2, 0]);
        assert_eq!([fixed(1.005, 2), fixed(0.5, 0), fixed(-0.25, 1), fixed(3.0, 3)], ["1.01", "1", "-0.3", "3.000"]);
    }
}
