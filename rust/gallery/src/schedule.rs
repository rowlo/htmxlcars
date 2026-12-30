//! What the endpoint behind the dial says about the chosen days and hours, as in Schedule.java.

/// Value and name of each day, Monday first.
pub const DAYS: [(&str, &str); 7] = [
    ("MO", "Monday"),
    ("TU", "Tuesday"),
    ("WE", "Wednesday"),
    ("TH", "Thursday"),
    ("FR", "Friday"),
    ("SA", "Saturday"),
    ("SU", "Sunday"),
];

/// The choice as one sentence. An empty ring sets no limit: no day means every day, no hour means all day.
pub fn summary(days: &[&str], hours: &[&str]) -> String {
    if days.is_empty() && hours.is_empty() {
        return "Choose days, hours or both.".into();
    }
    let when = if days.is_empty() || days.len() == DAYS.len() {
        "every day".into()
    } else {
        let names: Vec<String> = DAYS.iter().filter(|(day, _)| days.contains(day)).map(|(_, name)| name.to_string()).collect();
        format!("on {}", join(&names))
    };
    let hours = if hours.is_empty() || hours.len() == 24 { "all day".into() } else { join(&ranges(hours)) };
    format!("Charge {when}, {hours}.")
}

/// Consecutive hours as one range: 9, 10 and 11 read 9:00–12:00.
fn ranges(hours: &[&str]) -> Vec<String> {
    let mut sorted: Vec<u8> = hours.iter().filter_map(|hour| hour.parse().ok()).filter(|hour| *hour < 24).collect();
    sorted.sort_unstable();
    sorted.chunk_by(|hour, next| hour + 1 == *next).map(|run| format!("{}:00–{}:00", run[0], run[run.len() - 1] + 1)).collect()
}

fn join(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [item] => item.clone(),
        [items @ .., last] => format!("{} and {last}", items.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::summary;

    #[test]
    fn says_what_was_chosen() {
        assert_eq!(summary(&[], &[]), "Choose days, hours or both.");
        assert_eq!(
            summary(&["WE", "MO"], &["11", "9", "10", "20"]),
            "Charge on Monday and Wednesday, 9:00–12:00 and 20:00–21:00."
        );
        assert_eq!(summary(&[], &["23"]), "Charge every day, 23:00–24:00.");
        assert_eq!(summary(&["SU"], &[]), "Charge on Sunday, all day.");
    }
}
