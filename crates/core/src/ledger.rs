//! What Suno's credits were really spent on. Suno publishes no price list for its MCP
//! tools, so the deck reads the balance before and after and writes down the difference.

use crate::{Fault, state_dir};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub time: chrono_time::Stamp,
    pub project: String,
    /// Empty when this was only a look at the balance.
    #[serde(default)]
    pub tool: String,
    #[serde(default)]
    pub before: Option<i64>,
    pub after: Option<i64>,
}

/// Seconds since 1970, so the file needs no time library to read.
pub mod chrono_time {
    pub type Stamp = i64;
    pub fn now() -> Stamp {
        chrono::Local::now().timestamp()
    }
    pub fn is_today(t: Stamp) -> bool {
        use chrono::{Local, TimeZone};
        Local.timestamp_opt(t, 0).single().is_some_and(|d| d.date_naive() == Local::now().date_naive())
    }
}

#[derive(Clone, Debug, Default)]
pub struct Ledger {
    path: PathBuf,
    pub rows: Vec<Row>,
}

impl Ledger {
    pub fn load() -> Ledger {
        Self::at(&state_dir().join("ledger.jsonl"))
    }

    pub fn at(path: &Path) -> Ledger {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        Ledger { path: path.into(), rows: text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect() }
    }

    pub fn add(&mut self, project: &str, tool: &str, before: Option<i64>, after: Option<i64>) -> Result<(), Fault> {
        let row = Row { time: chrono_time::now(), project: project.into(), tool: tool.into(), before, after };
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(Fault::deck)?;
        }
        let mut line = serde_json::to_string(&row).map_err(Fault::deck)?;
        line.push('\n');
        self.rows.push(row);
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .and_then(|mut f| f.write_all(line.as_bytes()))
            .map_err(|e| Fault::deck(format!("Can't write the ledger: {e}")))
    }

    /// Average measured cost of a tool and how many times it was measured.
    pub fn cost(&self, tool: &str) -> Option<(f64, usize)> {
        let costs: Vec<i64> = self.rows.iter().filter(|r| r.tool == tool).filter_map(|r| Some(r.before? - r.after?)).filter(|c| *c >= 0).collect();
        (!costs.is_empty()).then(|| (costs.iter().sum::<i64>() as f64 / costs.len() as f64, costs.len()))
    }

    /// Every fall in the balance seen today, including songs made outside the deck.
    pub fn spent_today(&self) -> i64 {
        let seen = self.rows.iter().flat_map(|r| [(r.time, r.before), (r.time, r.after)]);
        let (mut last, mut spent) = (None, 0);
        for (time, balance) in seen {
            let Some(now) = balance else { continue };
            if let Some(was) = last
                && was > now
                && chrono_time::is_today(time)
            {
                spent += was - now;
            }
            last = Some(now);
        }
        spent
    }
}

/// Find the credit balance in whatever shape Suno sends it.
pub fn find_credits(v: &Value) -> Option<i64> {
    fn rank(key: &str) -> u8 {
        let k = key.to_lowercase();
        let credit = k.contains("credit");
        let left = ["left", "remaining", "balance", "available"].iter().any(|w| k.contains(w));
        let other = ["limit", "used", "usage", "visual", "download", "monthly", "total_used", "cost", "per_"].iter().any(|w| k.contains(w));
        match (credit, left, other) {
            (_, _, true) => 0,
            (true, true, _) => 4,
            (true, false, _) => 2,
            (false, true, _) => 1,
            _ => 0,
        }
    }
    fn walk(v: &Value, inside: bool, best: &mut Option<(u8, i64)>) {
        match v {
            Value::Object(m) => {
                for (k, v) in m {
                    let r = rank(k);
                    if let Some(n) = v.as_i64().or_else(|| v.as_f64().map(|f| f as i64))
                        && (r > 1 || (r == 1 && inside))
                        && best.is_none_or(|(b, _)| r > b)
                    {
                        *best = Some((r, n));
                    }
                    walk(
                        v,
                        (inside || k.to_lowercase().contains("credit")) && !["visual", "download"].iter().any(|w| k.to_lowercase().contains(w)),
                        best,
                    );
                }
            }
            Value::Array(a) => a.iter().for_each(|v| walk(v, inside, best)),
            Value::String(s) if s.trim_start().starts_with(['{', '[']) => {
                if let Ok(v) = serde_json::from_str(s) {
                    walk(&v, inside, best);
                }
            }
            _ => {}
        }
    }
    let mut best = None;
    walk(v, false, &mut best);
    best.map(|(_, n)| n).or_else(|| {
        // Plain words: "You have 2,310 credits left."
        let text = v["content"].as_array()?.iter().filter_map(|c| c["text"].as_str()).collect::<Vec<_>>().join(" ");
        let words: Vec<&str> = text.split_whitespace().collect();
        words.iter().enumerate().find_map(|(i, w)| {
            let next = |n: usize| words.get(i + n).is_some_and(|w| w.to_lowercase().starts_with("credit"));
            let n = w.trim_matches(|c: char| !c.is_ascii_digit()).replace(',', "").parse().ok()?;
            (next(1) || next(2)).then_some(n)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn credits_are_found_in_any_shape() {
        assert_eq!(find_credits(&json!({"structuredContent": {"total_credits_left": 2310, "monthly_limit": 2500}})), Some(2310));
        assert_eq!(find_credits(&json!({"content": [{"type": "text", "text": "{\"credits\": {\"remaining\": 40, \"limit\": 50}}"}]})), Some(40));
        assert_eq!(find_credits(&json!({"visual_credits_left": 9, "credits_left": 7})), Some(7));
        let usage = json!({"suno_account": {"download_credits_remaining": 12, "visuals_credits_remaining": 56, "credits_remaining": 1234, "monthly_limit": 2500, "monthly_usage": 1266}});
        assert_eq!(find_credits(&usage), Some(1234), "songs, not downloads, whatever the order");
        assert_eq!(find_credits(&json!({"content": [{"type": "text", "text": "You have 2,310 credits left"}]})), Some(2310));
        assert_eq!(find_credits(&json!({"content": [{"type": "text", "text": "Done."}]})), None);
    }

    #[test]
    fn costs_are_measured() {
        let path = std::env::temp_dir().join(format!("ledger-{}.jsonl", std::process::id()));
        let mut l = Ledger::at(&path);
        l.add("p", "", None, Some(100)).unwrap();
        l.add("p", "make", Some(100), Some(90)).unwrap();
        l.add("p", "make", Some(85), Some(75)).unwrap();
        l.add("p", "", None, Some(2500)).unwrap();
        let l = Ledger::at(&path);
        assert_eq!(l.cost("make"), Some((10.0, 2)));
        assert_eq!(l.cost("other"), None);
        assert_eq!(l.spent_today(), 25, "5 were spent somewhere else, and a refill is not spending");
        std::fs::remove_file(path).unwrap();
    }
}
