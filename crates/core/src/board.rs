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

/// Short names for Suno's tools, so every key can be read, in the order they sit on the board.
/// A tool that isn't here still gets a key, under its own name. As Suno listed them in December 2026.
pub const TOOLS: &[(&str, &str)] = &[
    ("audio-create", "NEW SONG"),
    ("audio-covers-create", "COVER"),
    ("audio-extensions-create", "EXTEND"),
    ("audio-mashups-create", "MASHUP"),
    ("audio-full-song", "JOIN EXTENDS"),
    ("speech-create", "SPEECH"),
    ("sounds-create", "SOUND EFFECT"),
    ("audio-stems-create", "SPLIT STEMS"),
    ("audio-stems-retrieve", "GET STEMS"),
    ("audio-midi", "TO MIDI"),
    ("audio-download", "DOWNLOAD"),
    ("audio-wait", "WAIT FOR SONG"),
    ("audio-listen", "ASK ABOUT SONG"),
    ("audio-listen-wait", "GET ANSWER"),
    ("audio-analysis", "ANALYSE"),
    ("audio-lyrics-alignment", "LYRIC TIMES"),
    ("audio-retrieve", "SONG DETAILS"),
    ("audio-edit", "EDIT DETAILS"),
    ("audio-settings", "PUBLISH"),
    ("audio-like", "LIKE"),
    ("audio-unlike", "UNLIKE"),
    ("library-list", "MY SONGS"),
    ("library-search", "SEARCH"),
    ("library-liked", "LIKED SONGS"),
    ("voices-start", "MAKE A VOICE"),
    ("voices-list", "MY VOICES"),
    ("custom-models-list", "MY MODELS"),
    ("audio-upload-create", "UPLOAD"),
    ("audio-upload-complete", "END UPLOAD"),
    ("audio-costs", "PRICE LIST"),
    ("midi-upload-create", "UPLOAD MIDI"),
    ("midi-upload-complete", "END MIDI UP"),
    ("account-usage", "USAGE"),
    ("account-me", "WHO AM I"),
    ("account-upgrade", "GET CREDITS"),
    ("playlists-list", "PLAYLISTS"),
    ("playlists-list-clips", "SHOW PLAYLIST"),
    ("playlists-create", "NEW PLAYLIST"),
    ("playlists-add-clips", "ADD TO LIST"),
    ("playlists-remove-clips", "TAKE OFF LIST"),
    ("albums-list", "ALBUMS"),
    ("albums-list-clips", "SHOW ALBUM"),
    ("workspaces-list", "WORKSPACES"),
    ("workspaces-create", "NEW WORKSPACE"),
    ("workspaces-update-clips", "FILE SONGS"),
    ("image-create", "IMAGE"),
    ("video-create", "VIDEO CLIP"),
    ("video-assemble", "MUSIC VIDEO"),
    ("sequence-create", "NEW SEQUENCE"),
    ("sequence-generate", "FILL SHOTS"),
    ("sequence-update", "EDIT SEQ."),
    ("sequence-get", "SHOW SEQ."),
    ("sequence-list", "SEQUENCES"),
    ("sequence-export", "EXPORT SEQ."),
    ("visuals-library", "MY VISUALS"),
    ("visuals-show", "SHOW IMAGE"),
    ("visuals-wait", "WAIT FOR ART"),
    ("visuals-download", "GET VISUAL"),
    ("visuals-models", "ART MODELS"),
    ("visuals-upload-create", "UPLOAD ART"),
    ("visuals-upload-complete", "END ART UP"),
    ("visuals-upload-consent", "ART CONSENT"),
    ("characters-list", "CHARACTERS"),
    ("characters-save", "SAVE FIGURE"),
];

pub fn short(tool: &str) -> String {
    TOOLS.iter().find(|t| t.0 == tool).map_or_else(|| tool.replace(['-', '_'], " ").to_uppercase(), |t| t.1.into())
}

pub fn place(tool: &str) -> usize {
    TOOLS.iter().position(|t| t.0 == tool).unwrap_or(TOOLS.len())
}
