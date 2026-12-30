//! The endpoints whose templates use more of Kotlin than kte-generator supports. They show how an app calls the components from
//! Rust.

use crate::Query;
use crate::schedule::DAYS;
use crate::{calculator, schedule};
use htmxlcars::{components, widgets};

fn values<'a>(query: Query<'a>, name: &str) -> Option<&'a [&'a str]> {
    query.iter().find(|(known, _)| *known == name).map(|(_, values)| *values)
}

fn value<'a>(query: Query<'a>, name: &str) -> Option<&'a str> {
    values(query, name)?.first().copied()
}

pub struct Calculator<'a>(Query<'a>);

impl<'a> Calculator<'a> {
    pub fn new(query: Query<'a>) -> Self {
        Self(query)
    }

    pub fn render(&self, out: &mut String) {
        let (formula, key) = (value(self.0, "formula").unwrap_or(""), value(self.0, "key").unwrap_or(""));
        let next = calculator::press(formula, key);
        let entry = format!("{formula} = {}", calculator::press(formula, "="));
        let mut log = values(self.0, "log").unwrap_or(&[]).to_vec();
        if key == "=" {
            log.push(&entry);
            log.drain(..log.len().saturating_sub(6));
        }
        out.push('\n');
        widgets::Calculator {
            formula: value(self.0, "recall").unwrap_or(&next),
            log: &log,
            ..widgets::Calculator::new("/api/calculator")
        }
        .render(out);
        out.push('\n');
    }
}

pub struct Crew<'a>(Query<'a>);

impl<'a> Crew<'a> {
    pub fn new(query: Query<'a>) -> Self {
        Self(query)
    }

    pub fn render(&self, out: &mut String) {
        let search = value(self.0, "search").unwrap_or("").to_lowercase();
        out.push('\n');
        components::ButtonList {
            label: Some("Crew"),
            ..components::ButtonList::new(&|out| {
                out.push_str("\n    ");
                for name in
                    ["Chakotay", "Harry Kim", "Kathryn Janeway", "Neelix", "Seven of Nine", "The Doctor", "Tom Paris", "Tuvok"]
                {
                    if name.to_lowercase().contains(&search) {
                        out.push_str("\n        ");
                        components::ButtonFlat::new(name).render(out);
                        out.push_str("\n    ");
                    }
                }
                out.push('\n');
            })
        }
        .render(out);
        out.push('\n');
    }
}

pub struct Dial<'a>(Query<'a>);

impl<'a> Dial<'a> {
    pub fn new(query: Query<'a>) -> Self {
        Self(query)
    }

    pub fn render(&self, out: &mut String) {
        let posted = |name, initial| values(self.0, name).unwrap_or(if self.0.is_empty() { initial } else { &[] });
        let hours = posted("hours", &["9", "10", "11"]);
        let days = posted("days", &["MO", "WE"]);
        let names: Vec<(String, String)> =
            (0..24).map(|hour| (hour.to_string(), format!("{hour}:00 to {}:00", hour + 1))).collect();
        let hour_options: Vec<_> = names.iter().map(|(hour, _)| (&hour[..], &hour[..])).collect();
        let hour_names: Vec<_> = names.iter().map(|(hour, name)| (&hour[..], &name[..])).collect();
        let day_options = DAYS.map(|(key, name)| (key, &name[..2]));
        out.push_str("\n\n\n<form id=\"schedule\" class=\"lcars-form\" hx-post=\"/api/dial\" hx-trigger=\"lcars-dial-change\" hx-swap=\"outerHTML\">\n    <input type=\"hidden\" name=\"posted\" value=\"true\">\n    ");
        components::Dial::new("Charging hours", &|out| {
            out.push_str("\n        ");
            components::DialRing {
                selected: hours,
                descriptions: &hour_names,
                ..components::DialRing::new("hours", "hours", "Hours", &hour_options)
            }
            .render(out);
            out.push_str("\n        ");
            components::DialRing {
                selected: days,
                inner_radius: 22.0,
                outer_radius: 56.0,
                color: Some("secondary-alt-1"),
                descriptions: &DAYS,
                ..components::DialRing::new("days", "days", "Days", &day_options)
            }
            .render(out);
            out.push_str("\n    ");
        })
        .render(out);
        out.push_str("\n    <p>Outer ring: hours · inner ring: days. Press and sweep to choose several at once.</p>\n    <p id=\"schedule-text\">");
        kte_runtime::text(out, &schedule::summary(days, hours));
        out.push_str("</p>\n</form>\n");
    }
}
