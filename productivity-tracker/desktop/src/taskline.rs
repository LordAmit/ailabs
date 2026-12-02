//! Task names with a length after "!", and pasted lists. Same rules as the web app.

use crate::model::MAX_COUNTDOWN_MINUTES;

const HOUR_UNITS: [&str; 5] = ["h", "hr", "hrs", "hour", "hours"];
const MINUTE_UNITS: [&str; 5] = ["m", "min", "mins", "minute", "minutes"];

/// Lengths accepted after "!": "15", "15 min", "15m", "1h", "1h30m", "1h 30 min", "1:30".
/// Whole numbers only, 1 to 720 minutes.
pub fn length_minutes(text: &str) -> Option<i64> {
    let s = text.trim().to_lowercase();
    let b = s.as_bytes();
    let mut i = 0;
    let digits = |i: &mut usize| -> Option<(u64, usize)> {
        let start = *i;
        while *i < b.len() && b[*i].is_ascii_digit() {
            *i += 1;
        }
        if *i == start {
            return None;
        }
        s[start..*i].parse::<u64>().ok().map(|n| (n, *i - start))
    };
    let spaces = |i: &mut usize| {
        while *i < b.len() && (b[*i] as char).is_whitespace() {
            *i += 1;
        }
    };
    let letters = |i: &mut usize| -> String {
        let start = *i;
        while *i < b.len() && b[*i].is_ascii_alphabetic() {
            *i += 1;
        }
        s[start..*i].to_string()
    };

    let (n1, _) = digits(&mut i)?;
    let mins: u64 = if i < b.len() && b[i] == b':' {
        i += 1;
        let (m, len) = digits(&mut i)?;
        if len > 2 || i != b.len() || m > 59 {
            return None;
        }
        n1.checked_mul(60)?.checked_add(m)?
    } else {
        spaces(&mut i);
        let unit = letters(&mut i);
        if unit.is_empty() {
            if i != b.len() {
                return None;
            }
            n1
        } else if HOUR_UNITS.contains(&unit.as_str()) {
            spaces(&mut i);
            if i == b.len() {
                n1.checked_mul(60)?
            } else {
                let (n2, _) = digits(&mut i)?;
                spaces(&mut i);
                let unit2 = letters(&mut i);
                if !MINUTE_UNITS.contains(&unit2.as_str()) || i != b.len() || n2 > 59 {
                    return None;
                }
                n1.checked_mul(60)?.checked_add(n2)?
            }
        } else if MINUTE_UNITS.contains(&unit.as_str()) {
            if i != b.len() {
                return None;
            }
            n1
        } else {
            return None;
        }
    };
    let mins = i64::try_from(mins).ok()?;
    (1..=MAX_COUNTDOWN_MINUTES).contains(&mins).then_some(mins)
}

/// "do blah !15 min" -> ("do blah", Some(15)). Splits at the last "!". When what follows is not a
/// length, or nothing precedes it, the whole trimmed text is the name and there is no estimate.
pub fn parse_task_line(text: &str) -> (String, Option<i64>) {
    let whole = text.trim();
    if let Some(i) = whole.rfind('!') {
        if i > 0 {
            let name = whole[..i].trim();
            if let Some(est) = length_minutes(&whole[i + 1..]) {
                if !name.is_empty() {
                    return (name.to_string(), Some(est));
                }
            }
        }
    }
    (whole.to_string(), None)
}

/// Drops a leading list marker: "- ", "* ", "+ ", "• ", "1. ", "1) ", then "[ ] " or "[x] ".
fn strip_marker(line: &str) -> &str {
    let mut rest = line.trim_start();
    let after_bullet = {
        let mut chars = rest.char_indices();
        match chars.next() {
            Some((_, c)) if matches!(c, '-' | '*' | '+' | '\u{2022}') => Some(&rest[c.len_utf8()..]),
            Some((_, c)) if c.is_ascii_digit() => {
                let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
                let tail = &rest[end..];
                if tail.starts_with('.') || tail.starts_with(')') { Some(&tail[1..]) } else { None }
            }
            _ => None,
        }
    };
    if let Some(r) = after_bullet {
        if r.starts_with(char::is_whitespace) {
            rest = r.trim_start();
        }
    }
    for box_ in ["[ ]", "[x]", "[X]"] {
        if let Some(r) = rest.strip_prefix(box_) {
            if r.starts_with(char::is_whitespace) {
                rest = r.trim_start();
            }
            break;
        }
    }
    rest
}

/// Pasted text with line breaks becomes one task per non-empty line. Empty for single-line text.
pub fn split_task_lines(text: &str) -> Vec<String> {
    let lines: Vec<String> = text
        .lines()
        .map(|l| strip_marker(l).trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    if lines.len() > 1 { lines } else { vec![] }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths() {
        assert_eq!(length_minutes("15"), Some(15));
        assert_eq!(length_minutes("15 min"), Some(15));
        assert_eq!(length_minutes("15m"), Some(15));
        assert_eq!(length_minutes("1h"), Some(60));
        assert_eq!(length_minutes("1h30m"), Some(90));
        assert_eq!(length_minutes("1h 30 min"), Some(90));
        assert_eq!(length_minutes("1:30"), Some(90));
        assert_eq!(length_minutes("1:75"), None);
        assert_eq!(length_minutes("13h"), None);
        assert_eq!(length_minutes("0"), None);
        assert_eq!(length_minutes("abc"), None);
        assert_eq!(length_minutes("15 apples"), None);
    }

    #[test]
    fn task_lines() {
        assert_eq!(parse_task_line("do blah !15 min"), ("do blah".into(), Some(15)));
        assert_eq!(parse_task_line("Wow!"), ("Wow!".into(), None));
        assert_eq!(parse_task_line("!25"), ("!25".into(), None));
        assert_eq!(split_task_lines("- a\n* [ ] b\n\n1. c !5"), vec!["a", "b", "c !5"]);
        assert!(split_task_lines("one line").is_empty());
    }
}
