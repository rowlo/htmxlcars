//! What the endpoint behind the calculator does with a pressed key, as in Calculator.java.

const MAXIMUM_LENGTH: usize = 40;

/// The formula after `key`: extended by it, emptied by C, or replaced by its result by =.
pub fn press(formula: &str, key: &str) -> String {
    let next = match key {
        "C" => String::new(),
        "=" => evaluate(formula).unwrap_or_else(|| formula.into()),
        key => format!("{formula}{key}"),
    };
    if next.encode_utf16().count() > MAXIMUM_LENGTH { formula.into() } else { next }
}

/// The value of a formula of numbers and + − × ÷, × and ÷ first; none when it is incomplete. Floating point is good enough for
/// a demo, but very large numbers lose digits that the BigDecimal of Java keeps.
fn evaluate(formula: &str) -> Option<String> {
    let mut terms: Vec<f64> = Vec::new();
    for step in steps(formula) {
        let operator = step.chars().next()?;
        let number: f64 = step.strip_prefix(['+', '−', '×', '÷']).unwrap_or(step).parse().ok()?;
        match operator {
            '×' => *terms.last_mut()? *= number,
            '÷' if number == 0.0 => return None,
            '÷' => {
                let quotient = terms.last()? / number;
                // Seven digits, as with MathContext.DECIMAL32.
                *terms.last_mut()? = format!("{quotient:.6e}").parse().ok()?;
            }
            '−' => terms.push(-number),
            _ => terms.push(number),
        }
    }
    let sum = format!("{:.10}", terms.iter().sum::<f64>());
    Some(sum.trim_end_matches('0').trim_end_matches('.').replace('-', "−"))
}

/// Splits before each operator, except the sign of a leading negative number.
fn steps(formula: &str) -> Vec<&str> {
    let mut steps = Vec::new();
    let mut start = 0;
    for (at, _) in formula.match_indices(['+', '−', '×', '÷']) {
        if formula[..at].ends_with(|c: char| c.is_ascii_digit()) {
            steps.push(&formula[start..at]);
            start = at;
        }
    }
    steps.push(&formula[start..]);
    steps
}

#[cfg(test)]
mod tests {
    use super::press;

    #[test]
    fn calculates() {
        for (formula, result) in [
            ("7+5×8", "47"),
            ("1÷3", "0.3333333"),
            ("0.1+0.2", "0.3"),
            ("−3+1", "−2"),
            ("100", "100"),
            ("5−5", "0"),
            ("1÷0", "1÷0"),
            ("1+", "1+"),
            ("", ""),
        ] {
            assert_eq!(press(formula, "="), result, "{formula}");
        }
        assert_eq!(press("1", "2"), "12");
        assert_eq!(press("1", "C"), "");
        assert_eq!(press(&"1".repeat(40), "2"), "1".repeat(40));
    }
}
