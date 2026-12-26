//! What a Suno tool costs, said before it is used. Only from Suno's own words, its price
//! list (`audio-costs`), or what this deck has measured. Anything else is marked as a guess.

use crate::{ledger::Ledger, patch::Tool};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Only looks.
    Free,
    /// Free, but changes something in the account.
    Changes,
    /// Spends song credits, downloads or visual credits, or might.
    Spends,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Price {
    pub kind: Kind,
    /// Short, for the key.
    pub tag: String,
    /// A sentence saying where the figure comes from.
    pub why: String,
}

fn listed(costs: &Value, what: &str) -> Option<i64> {
    costs[what]["default_cost"].as_i64()
}

pub fn of(tool: &Tool, costs: &Value, ledger: &Ledger) -> Price {
    let p = |kind, tag: &str, why: &str| Price { kind, tag: tag.into(), why: why.into() };
    if tool.read_only {
        return p(Kind::Free, "FREE", "Free. Suno marks this as only reading.");
    }
    let n = tool.name.as_str();
    let list = |what| listed(costs, what).map(|c| p(Kind::Spends, &format!("{c} CR"), &format!("{c} credits, from Suno's price list.")));
    let from_list = match n {
        "audio-midi" => list("midi_transcription"),
        "sounds-create" => list("sound"),
        "audio-stems-create" => match (listed(costs, "two_stem_split"), listed(costs, "twelve_stem_split")) {
            (Some(a), Some(b)) => {
                Some(p(Kind::Spends, &format!("{a}-{b} CR"), &format!("{a} credits for two stems or {b} for twelve, from Suno's price list.")))
            }
            _ => None,
        },
        _ => None,
    };
    if let Some(l) = from_list {
        return l;
    }
    match n {
        "audio-download" => {
            return p(Kind::Spends, "1 DL", "One of your monthly downloads, or nothing if the song is already unlocked. No song credits.");
        }
        "audio-full-song" | "audio-listen" | "sequence-create" | "sequence-update" | "sequence-export" | "video-assemble" => {
            return p(Kind::Changes, "FREE", "Free, says Suno.");
        }
        "image-create" | "video-create" | "sequence-generate" => {
            return p(Kind::Spends, "VISUAL", "Visual credits, a separate balance. Set dry_run = true to be told the exact price without spending.");
        }
        _ => {}
    }
    if let Some((c, times)) = ledger.cost(n) {
        return p(Kind::Spends, &format!("{c:.0} CR"), &format!("{c:.0} credits on average, measured {times} times by this deck."));
    }
    if matches!(n, "audio-create" | "audio-covers-create" | "audio-extensions-create" | "audio-mashups-create") {
        return p(Kind::Spends, "~10 CR", "About 10 credits for two songs. Suno doesn't list this price; the deck measures it the first time.");
    }
    const TIDY: [&str; 13] = [
        "audio-like",
        "audio-unlike",
        "audio-edit",
        "audio-settings",
        "audio-upload-create",
        "audio-upload-complete",
        "midi-upload-create",
        "midi-upload-complete",
        "playlists-create",
        "playlists-add-clips",
        "playlists-remove-clips",
        "workspaces-create",
        "workspaces-update-clips",
    ];
    if TIDY.contains(&n) {
        return p(Kind::Changes, "FREE", "Free: Suno says uploads and organising spend no credits. It does change your account.");
    }
    p(Kind::Spends, "? CR", "Suno doesn't say what this costs. The deck measures it the first time.")
}

#[test]
fn prices_are_never_made_up() {
    let tool = |n: &str, free| Tool { name: n.into(), title: n.into(), about: String::new(), schema: Value::Null, read_only: free };
    let costs =
        serde_json::json!({ "sound": { "default_cost": 1 }, "two_stem_split": { "default_cost": 10 }, "twelve_stem_split": { "default_cost": 50 } });
    let tag = |n: &str, free| of(&tool(n, free), &costs, &Ledger::default()).tag;
    assert_eq!(tag("library-list", true), "FREE");
    assert_eq!(tag("sounds-create", false), "1 CR");
    assert_eq!(tag("audio-stems-create", false), "10-50 CR");
    assert_eq!(tag("audio-create", false), "~10 CR");
    assert_eq!(tag("audio-midi", false), "? CR", "not on the list it was given");
    assert_eq!(of(&tool("brand-new", false), &costs, &Ledger::default()).kind, Kind::Spends, "what isn't known is treated as if it costs");
}
