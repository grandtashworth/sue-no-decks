//! How much of Claude's allowance is gone. Claude Code only tells its status line,
//! so `sue-no-decks statusline` is one: it saves the figures for the deck and prints them.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Gauge {
    pub used: f64,
    pub resets_at: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Limits {
    pub five_hour: Option<Gauge>,
    pub week: Option<Gauge>,
}

fn path() -> std::path::PathBuf {
    crate::state_dir().join("claude-limits.json")
}

impl Limits {
    pub fn from_statusline(v: &Value) -> Limits {
        let get = |k: &str| {
            let g = &v["rate_limits"][k];
            Some(Gauge { used: g["used_percentage"].as_f64()?, resets_at: g["resets_at"].as_i64().unwrap_or(0) })
        };
        Limits { five_hour: get("five_hour"), week: get("seven_day") }
    }

    /// Windows that have since reset are dropped rather than shown stale.
    pub fn load() -> Limits {
        let text = std::fs::read_to_string(path()).unwrap_or_default();
        let l: Limits = serde_json::from_str(&text).unwrap_or_default();
        let now = chrono::Local::now().timestamp();
        let live = |g: Option<Gauge>| g.filter(|g| g.resets_at == 0 || g.resets_at > now);
        Limits { five_hour: live(l.five_hour), week: live(l.week) }
    }

    pub fn save(&self) {
        if self.five_hour.is_some() || self.week.is_some() {
            let _ = crate::write_file(&path(), serde_json::to_string(self).unwrap_or_default().as_bytes(), false);
        }
    }

    pub fn line(&self) -> String {
        let bar = |name: &str, g: Option<Gauge>| match g {
            None => format!("{name} --"),
            Some(g) => {
                let full = ((g.used / 10.0).round() as usize).min(10);
                let colour = if g.used >= 90.0 {
                    31
                } else if g.used >= 75.0 {
                    33
                } else {
                    32
                };
                format!("{name} \x1b[{colour}m{}{}\x1b[0m {:.0}%", "█".repeat(full), "░".repeat(10 - full), g.used)
            }
        };
        format!("CLAUDE  {}   {}", bar("5H", self.five_hour), bar("WEEK", self.week))
    }
}

#[test]
fn reads_what_claude_code_sends() {
    let v = serde_json::json!({"rate_limits": {"five_hour": {"used_percentage": 23.5, "resets_at": 1738425600}}});
    let l = Limits::from_statusline(&v);
    assert_eq!(l.five_hour.unwrap().used, 23.5);
    assert!(l.week.is_none());
    assert!(l.line().contains("24%") || l.line().contains("23%"));
}
