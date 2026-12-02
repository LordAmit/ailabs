//! Totals for a period, shared by the Reports view and the MCP server.

use chrono::{Duration, NaiveDate};

use crate::model::Record;
use crate::timeutil::*;

pub const PERIODS: [(&str, &str); 5] =
    [("week", "This week"), ("7d", "Last 7 days"), ("month", "This month"), ("30d", "Last 30 days"), ("all", "All time")];

/// First day and the day after the last, as in the web app's periodRange.
pub fn period_days(kind: &str, t: NaiveDate) -> (NaiveDate, NaiveDate) {
    match kind {
        "week" => (start_of_week(t), start_of_week(t) + Duration::days(7)),
        "7d" => (t - Duration::days(6), t + Duration::days(1)),
        "month" => (start_of_month(t), add_months(t, 1)),
        "30d" => (t - Duration::days(29), t + Duration::days(1)),
        _ => (NaiveDate::from_ymd_opt(1970, 1, 1).expect("valid"), t + Duration::days(1)),
    }
}

pub fn period_range(kind: &str) -> (i64, i64) {
    let (a, b) = period_days(kind, today());
    let from = if kind == "all" { 0 } else { midnight(a) };
    (from, midnight(b))
}

/// A record's part on one day, clipped to a period.
#[derive(Clone, Debug)]
pub struct Seg {
    pub day: NaiveDate,
    pub start: i64,
    pub end: i64,
    pub project_id: String,
}

impl Seg {
    pub fn secs(&self) -> i64 {
        self.end - self.start
    }
}

pub fn clip(recs: &[Record], from: i64, to: i64, now: i64) -> Vec<Seg> {
    let mut out = Vec::new();
    for r in recs {
        for s in segments(r, now) {
            let (a, b) = (s.start.max(from), s.end.min(to));
            if b > a {
                out.push(Seg { day: s.day, start: a, end: b, project_id: r.project_id.clone() });
            }
        }
    }
    out
}

/// Seconds per project, largest first.
pub fn by_project(segs: &[Seg]) -> Vec<(String, i64)> {
    let mut m: Vec<(String, i64)> = Vec::new();
    for s in segs {
        match m.iter_mut().find(|(p, _)| *p == s.project_id) {
            Some(x) => x.1 += s.secs(),
            None => m.push((s.project_id.clone(), s.secs())),
        }
    }
    m.sort_by(|a, b| b.1.cmp(&a.1));
    m
}

/// Hours tracked in each hour of the day (0 to 23).
pub fn by_hour(segs: &[Seg]) -> [f64; 24] {
    let mut hours = [0.0; 24];
    for s in segs {
        let mut a = s.start;
        while a < s.end {
            let b = next_hour(a).min(s.end);
            hours[hour_of(a) as usize] += (b - a) as f64 / 3600.0;
            a = b;
        }
    }
    hours
}
