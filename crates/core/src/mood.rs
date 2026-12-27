//! What a feeling does to the music: which sounds, major or minor, how fast, and who plays.
//! Which sounds suit a mood is measured by tools/sounds.py, and written in MOODS.json beside them.

pub struct Mood {
    /// As on the board, and in small letters as in the words for Suno.
    pub name: &'static str,
    /// Out of a hundred songs, how many in minor.
    pub minor: u8,
    /// Times the usual speed.
    pub fast: f32,
    /// Who may play the chords and the tune, by number in General MIDI.
    pub chords: &'static [i32],
    pub lead: &'static [i32],
    pub bass: &'static str,
    /// Drum packs that have it in them. Empty: whichever suit the kind of music.
    pub drums: &'static str,
    /// The kinds of music it is mostly heard in.
    pub kinds: &'static [&'static str],
}

pub const MOODS: [Mood; 8] = [
    Mood {
        name: "HOPEFUL",
        minor: 10,
        fast: 1.0,
        chords: &[0, 25, 48],
        lead: &[73, 11, 0, 25],
        bass: "fashionbass|pastabass|yr/bass/finger",
        drums: "",
        kinds: &["POP", "FOLK", "COUNTRY"],
    },
    Mood {
        name: "MELANCHOLIC",
        minor: 90,
        fast: 0.88,
        chords: &[0, 48, 89, 24],
        lead: &[42, 40, 68, 0],
        bass: "double bass/bass/pizz|ergo/bass/pizz|meatbass/bass/pizz",
        drums: "",
        kinds: &["FOLK", "JAZZ", "POP"],
    },
    Mood {
        name: "DARK",
        minor: 100,
        fast: 0.93,
        chords: &[89, 50, 19],
        lead: &[42, 70, 81],
        bass: "darkblack/|meatbass/bass/arco|synth bass",
        drums: "",
        kinds: &["DARKWAVE", "INDUSTRIAL", "TECHNO"],
    },
    Mood {
        name: "AGGRESSIVE",
        minor: 85,
        fast: 1.1,
        chords: &[30, 29],
        lead: &[30, 81],
        bass: "growlybass/bass/notes|yr/bass/pick",
        drums: "",
        kinds: &["METAL", "PUNK", "INDUSTRIAL"],
    },
    Mood {
        name: "HYPNOTIC",
        minor: 75,
        fast: 1.0,
        chords: &[5, 89, 12],
        lead: &[12, 11, 80],
        bass: "synth bass|lately bass|caveman cosmonaut",
        drums: "",
        kinds: &["TECHNO", "HOUSE", "DARKWAVE"],
    },
    Mood {
        name: "CINEMATIC",
        minor: 70,
        fast: 0.85,
        chords: &[48, 52, 50],
        lead: &[60, 40, 42],
        bass: "meatbass/bass/arco|double bass/bass/arco",
        drums: "",
        kinds: &["SYNTHWAVE", "DARKWAVE", "FOLK"],
    },
    Mood {
        name: "LO-FI",
        minor: 55,
        fast: 0.85,
        chords: &[4, 5, 26],
        lead: &[11, 4, 66],
        bass: "sneakybass/bass/mute|double bass/bass/pizz|yr/bass/finger",
        drums: "weird tr-808|mailbox badger",
        kinds: &["HIP HOP", "JAZZ"],
    },
    Mood {
        name: "DISTORTED",
        minor: 80,
        fast: 1.05,
        chords: &[30, 29, 81],
        lead: &[30, 87],
        bass: "growlybass|darkblack/",
        drums: "weird tr-808|volca|hard electro|unruly",
        kinds: &["INDUSTRIAL", "METAL", "TECHNO"],
    },
];

pub fn named(name: &str) -> Option<&'static Mood> {
    MOODS.iter().find(|m| m.name.eq_ignore_ascii_case(name))
}
