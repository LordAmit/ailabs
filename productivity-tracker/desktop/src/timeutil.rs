//! Local-time helpers and the duration formats of the web app. Times are Unix seconds.

use chrono::{Datelike, Duration, Local, NaiveDate, NaiveDateTime, TimeZone, Timelike};

use crate::model::{Record, Task};

pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Local midnight at the start of `d`, as Unix seconds.
pub fn midnight(d: NaiveDate) -> i64 {
    local_ts(d.and_hms_opt(0, 0, 0).expect("valid time"))
}

/// A local wall-clock time as Unix seconds. In a DST gap, the next valid hour.
pub fn local_ts(t: NaiveDateTime) -> i64 {
    match Local.from_local_datetime(&t) {
        chrono::LocalResult::Single(x) => x.timestamp(),
        chrono::LocalResult::Ambiguous(a, _) => a.timestamp(),
        chrono::LocalResult::None => local_ts(t + Duration::hours(1)),
    }
}

pub fn local(ts: i64) -> chrono::DateTime<Local> {
    Local.timestamp_opt(ts, 0).single().unwrap_or_else(Local::now)
}

pub fn date_of(ts: i64) -> NaiveDate {
    local(ts).date_naive()
}

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

/// Monday of the week holding `d`.
pub fn start_of_week(d: NaiveDate) -> NaiveDate {
    d - Duration::days(d.weekday().num_days_from_monday() as i64)
}

pub fn start_of_month(d: NaiveDate) -> NaiveDate {
    d.with_day(1).expect("day 1")
}

pub fn add_months(d: NaiveDate, n: i32) -> NaiveDate {
    let total = d.year() * 12 + d.month0() as i32 + n;
    NaiveDate::from_ymd_opt(total.div_euclid(12), total.rem_euclid(12) as u32 + 1, 1).expect("valid month")
}

pub fn day_key(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

/// One day's part of a record. `last` marks the final part; for a running record that is the one still growing.
#[derive(Clone, Copy, Debug)]
pub struct Segment {
    pub day: NaiveDate,
    pub start: i64,
    pub end: i64,
    pub last: bool,
}

/// Split a record into per-day segments so day totals are correct across midnight.
pub fn segments(r: &Record, now: i64) -> Vec<Segment> {
    let mut out = Vec::new();
    let mut s = r.start;
    let e = r.end.unwrap_or(now);
    while s < e {
        let day = date_of(s);
        let day_end = midnight(day + Duration::days(1));
        let seg_end = e.min(day_end.max(s + 1));
        out.push(Segment { day, start: s, end: seg_end, last: false });
        s = seg_end;
    }
    if let Some(l) = out.last_mut() {
        l.last = true;
    }
    out
}

pub fn duration(r: &Record, now: i64) -> i64 {
    r.end.unwrap_or(now) - r.start
}

/// "2h 5m", "12m", "40s".
pub fn fmt_dur(s: f64) -> String {
    let s = s.round().max(0.0) as i64;
    let (h, m) = (s / 3600, (s % 3600) / 60);
    if h > 0 {
        format!("{h}h {m}m")
    } else if m > 0 {
        format!("{m}m")
    } else {
        format!("{s}s")
    }
}

/// Whole minutes as "15m", "1h", "1h30m".
pub fn fmt_min(m: i64) -> String {
    let (h, r) = (m / 60, m % 60);
    if h > 0 {
        if r > 0 { format!("{h}h{r}m") } else { format!("{h}h") }
    } else {
        format!("{r}m")
    }
}

/// "15m" untouched, "10m left of 15m" while time is left, "over by 3m of 15m" after.
pub fn estimate_text(estimate: i64, own: i64) -> String {
    if own == 0 {
        return fmt_min(estimate);
    }
    let left = estimate * 60 - own;
    if left > 0 {
        format!("{} left of {}", fmt_min((left + 59) / 60), fmt_min(estimate))
    } else {
        format!("over by {} of {}", fmt_min(-left / 60), fmt_min(estimate))
    }
}

/// "2026-12-14" as "Mon, Dec 14", with the year when it is not this year: the task row's plan line.
pub fn fmt_plan_day(s: &str) -> String {
    match NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        Ok(d) if d.year() == today().year() => d.format("%a, %b %-d").to_string(),
        Ok(d) => d.format("%a, %b %-d, %Y").to_string(),
        Err(_) => s.to_string(),
    }
}

/// "Target Mon, Dec 14 \u{b7} Deadline Fri, Dec 18 \u{b7} urgent, important", leaving out what is not
/// set; none when nothing is.
pub fn plan_text(t: &Task) -> Option<String> {
    let parts: Vec<String> = [
        t.target_day.as_deref().map(|d| format!("Target {}", fmt_plan_day(d))),
        t.deadline.as_deref().map(|d| format!("Deadline {}", fmt_plan_day(d))),
        t.category.clone(),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| parts.join(" \u{b7} "))
}

/// "1:02:03" or "2:03".
pub fn fmt_clock(s: i64) -> String {
    let s = s.max(0);
    let (h, m, sec) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{sec:02}") } else { format!("{m}:{sec:02}") }
}

pub fn fmt_time(ts: i64) -> String {
    local(ts).format("%H:%M").to_string()
}

/// "Today", "Yesterday", or "Mon, Dec 1".
pub fn fmt_day(d: NaiveDate) -> String {
    let t = today();
    if d == t {
        "Today".into()
    } else if d == t - Duration::days(1) {
        "Yesterday".into()
    } else {
        d.format("%a, %b %-d").to_string()
    }
}

/// The text a record dialog shows and reads back: "2026-12-01 09:30".
pub fn to_input(ts: i64) -> String {
    local(ts).format("%Y-%m-%d %H:%M").to_string()
}

/// Reads "2026-12-01 09:30", "2026-12-01T09:30", with optional seconds, as local time.
pub fn from_input(s: &str) -> Option<i64> {
    let s = s.trim();
    for f in ["%Y-%m-%d %H:%M", "%Y-%m-%dT%H:%M", "%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M:%S"] {
        if let Ok(t) = NaiveDateTime::parse_from_str(s, f) {
            return Some(local_ts(t));
        }
    }
    None
}

/// Reads a time given to the MCP server: Unix seconds, an RFC 3339 time, a local "YYYY-MM-DD HH:MM",
/// or a bare date (its local midnight).
pub fn parse_time_value(v: &serde_json::Value) -> Option<i64> {
    if let Some(n) = v.as_f64() {
        return Some(n.floor() as i64);
    }
    let s = v.as_str()?.trim();
    if let Ok(n) = s.parse::<i64>() {
        return Some(n);
    }
    if let Ok(t) = chrono::DateTime::parse_from_rfc3339(s) {
        return Some(t.timestamp());
    }
    if let Some(t) = from_input(s) {
        return Some(t);
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok().map(midnight)
}

pub fn hour_of(ts: i64) -> u32 {
    local(ts).hour()
}

/// Start of the local hour after the one holding `ts`.
pub fn next_hour(ts: i64) -> i64 {
    let t = local(ts).naive_local();
    let h = t.date().and_hms_opt(t.hour(), 0, 0).expect("valid hour") + Duration::hours(1);
    local_ts(h).max(ts + 1)
}
