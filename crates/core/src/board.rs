//! The buttons that write words. Suno has no fixed list of instruments or genres:
//! its style box takes plain words, so these are words, and any other can be typed.

pub struct Bank {
    pub name: &'static str,
    pub words: &'static [&'static str],
}

pub const BANKS: &[Bank] = &[
    Bank {
        name: "GENRE",
        words: &[
            "industrial",
            "darkwave",
            "techno",
            "drum and bass",
            "ambient",
            "synthwave",
            "trip hop",
            "dubstep",
            "metal",
            "punk",
            "rock",
            "blues",
            "folk",
            "country",
            "jazz",
            "soul",
            "hip hop",
            "house",
            "classical",
            "pop",
        ],
    },
    Bank {
        name: "INSTRUMENT",
        words: &[
            "electric guitar",
            "acoustic guitar",
            "slide guitar",
            "bass guitar",
            "sub bass",
            "808",
            "live drums",
            "drum machine",
            "percussion",
            "piano",
            "organ",
            "analog synth",
            "modular synth",
            "pads",
            "strings",
            "cello",
            "violin",
            "brass",
            "saxophone",
            "flute",
            "harmonica",
            "banjo",
            "choir",
            "vocoder",
        ],
    },
    Bank {
        name: "VOICE",
        words: &[
            "male vocals",
            "female vocals",
            "deep voice",
            "raspy",
            "whispered",
            "spoken word",
            "falsetto",
            "growl",
            "duet",
            "harmonies",
            "gospel choir",
            "no vocals",
        ],
    },
    Bank {
        name: "MOOD + PACE",
        words: &[
            "dark",
            "hopeful",
            "melancholic",
            "aggressive",
            "hypnotic",
            "cinematic",
            "lo-fi",
            "distorted",
            "slow",
            "mid-tempo",
            "fast",
            "minor key",
        ],
    },
];

/// Section marks that go into the script at the cursor.
pub const SECTIONS: &[&str] = &["Intro", "Verse", "Pre-Chorus", "Chorus", "Hook", "Bridge", "Break", "Build", "Drop", "Solo", "Interlude", "Outro"];

/// What Suno says its MCP server can do (help.suno.com, article 14551361, November 2026).
/// Shown unlit until sign-in, when the server's own tool list takes over.
pub const DOCUMENTED: &[&str] = &[
    "Song",
    "Custom Voice",
    "Cover",
    "Extend",
    "Mashup",
    "Edit section",
    "Split stems",
    "Upload audio",
    "Upload MIDI",
    "Convert to MIDI",
    "Visuals",
    "Sounds",
    "Speech (beta)",
    "Analyse song",
    "Library",
    "Playlists",
    "Workspaces",
    "Song settings",
    "Plan + credits",
];

/// The style prompt: picked words in board order, then whatever was typed.
pub fn style(tags: &[String], typed: &str) -> String {
    let mut out: Vec<&str> = BANKS.iter().flat_map(|b| b.words).copied().filter(|w| tags.iter().any(|t| t == w)).collect();
    let typed = typed.trim();
    if !typed.is_empty() {
        out.push(typed);
    }
    out.join(", ")
}
