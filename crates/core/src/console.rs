//! The console, and the rule behind it: every message says who is speaking.

/// Who a message came from. Never guess this: a fault is made where it happens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Origin {
    /// This program.
    Deck,
    /// Suno's server, in its own words.
    Suno,
    /// The connection between the two: Suno never answered.
    Line,
    /// Claude, working the deck through the plugin.
    Claude,
}

impl Origin {
    pub fn label(self) -> &'static str {
        match self {
            Origin::Deck => "DECK",
            Origin::Suno => "SUNO",
            Origin::Line => "LINE",
            Origin::Claude => "CLAUDE",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Level {
    Info,
    Good,
    Warn,
    Fault,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Entry {
    pub time: String,
    pub origin: Origin,
    pub level: Level,
    pub text: String,
}

impl Entry {
    pub fn new(origin: Origin, level: Level, text: impl Into<String>) -> Self {
        let time = chrono::Local::now().format("%H:%M:%S").to_string();
        Entry { time, origin, level, text: text.into() }
    }
}

/// An error that remembers where it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub origin: Origin,
    pub text: String,
}

impl Fault {
    pub fn deck(text: impl std::fmt::Display) -> Self {
        Fault { origin: Origin::Deck, text: text.to_string() }
    }
    pub fn suno(text: impl std::fmt::Display) -> Self {
        Fault { origin: Origin::Suno, text: text.to_string() }
    }
    pub fn line(text: impl std::fmt::Display) -> Self {
        Fault { origin: Origin::Line, text: text.to_string() }
    }
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.origin.label(), self.text)
    }
}

impl std::error::Error for Fault {}
