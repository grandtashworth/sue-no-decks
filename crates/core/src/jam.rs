//! THE BAND: any people with any instruments, and something for them to play at once. What they play was
//! played by somebody: six guitarists over the same thirty tunes, and drummers to a click (tools/performances.py).
//! Six people over one tune go together, so a flute can have what one of them played and a piano what another did.

use crate::band::Luck;
use crate::{Fault, shelf};
use decks_score::hands::{Did, Hands};
use decks_score::{Kind, Note, Part, Song};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Beat,
    Low,
    #[default]
    Chords,
    Tune,
    Long,
}

pub const ROLES: [(Role, &str, &str); 5] = [
    (Role::Beat, "THE BEAT", "keeps everybody together"),
    (Role::Low, "THE BASS", "the low notes that everything stands on"),
    (Role::Chords, "CHORDS", "what a person played under a song"),
    (Role::Tune, "THE TUNE", "in front, taking turns with the others who play it"),
    (Role::Long, "LONG NOTES", "a soft bed behind the others, and short answers when it gets loud"),
];

impl Role {
    pub fn name(self) -> &'static str {
        ROLES.iter().find(|r| r.0 == self).map_or("", |r| r.1)
    }
}

/// What strikes for what in a drummer's hands, when somebody with a small drum follows them.
type Follows = &'static [(&'static [u8], u8)];

/// An instrument somebody can bring along.
pub struct Who {
    pub name: &'static str,
    pub family: usize,
    /// Its number in `gm`. For what is struck: 0, and `follows` says the rest.
    program: u8,
    pub role: Role,
    low: u8,
    high: u8,
    /// How many notes it has at a time.
    voices: usize,
    follows: Follows,
}

pub const FAMILIES: [&str; 8] = ["DRUMS", "BASS", "GUITARS", "KEYS", "STRINGS", "WIND + BRASS", "BELLS + MALLETS", "THE WORLD"];

const HATS: &[u8] = &[42, 46, 51, 53];
const SNARE: &[u8] = &[38, 37];
const TOMS: &[u8] = &[43, 45, 48];
const KICK: &[u8] = &[36];

const fn w(name: &'static str, family: usize, program: u8, role: Role, range: (u8, u8), voices: usize) -> Who {
    Who { name, family, program, role, low: range.0, high: range.1, voices, follows: &[] }
}

const fn struck(name: &'static str, follows: Follows) -> Who {
    Who { name, family: 0, program: 0, role: Role::Beat, low: 0, high: 127, voices: 4, follows }
}

use Role::{Beat, Chords, Long, Low, Tune};

pub const WHO: &[Who] = &[
    struck("DRUM KIT", &[]),
    struck("CONGAS", &[(SNARE, 63), (TOMS, 64), (&[36], 62)]),
    struck("BONGOS", &[(SNARE, 60), (TOMS, 61)]),
    struck("TIMBALES", &[(SNARE, 65), (TOMS, 66)]),
    struck("SHAKER", &[(HATS, 70)]),
    struck("TAMBOURINE", &[(SNARE, 54)]),
    struck("COWBELL", &[(&[51, 53, 46], 56), (KICK, 56)]),
    struck("AGOGO", &[(&[51, 46], 67), (TOMS, 68)]),
    struck("CLAVES", &[(KICK, 75)]),
    struck("WOOD BLOCKS", &[(SNARE, 76), (KICK, 77)]),
    struck("GUIRO", &[(SNARE, 73), (&[46], 74)]),
    struck("TRIANGLE", &[(&[46, 51], 81), (SNARE, 80)]),
    struck("HAND CLAPS", &[(&[38], 39)]),
    w("TAIKO", 0, 116, Beat, (60, 60), 1),
    w("TIMPANI", 0, 47, Beat, (41, 55), 1),
    w("UPRIGHT BASS", 1, 32, Low, (28, 55), 1),
    w("ELECTRIC BASS", 1, 33, Low, (28, 55), 1),
    w("BASS WITH A PICK", 1, 34, Low, (28, 55), 1),
    w("OLD ROUND BASS", 1, 35, Low, (28, 55), 1),
    w("SLAP BASS", 1, 36, Low, (28, 55), 1),
    w("BOWED BASS", 1, 43, Low, (28, 55), 1),
    w("TUBA", 1, 58, Low, (29, 53), 1),
    w("CONTRABASSOON", 1, 158, Low, (26, 53), 1),
    w("STEEL GUITAR", 2, 25, Chords, (40, 80), 6),
    w("NYLON GUITAR", 2, 24, Chords, (40, 80), 6),
    w("CLEAN ELECTRIC", 2, 27, Chords, (40, 84), 6),
    w("ARCHTOP GUITAR", 2, 26, Chords, (40, 82), 6),
    w("BLUES GUITAR", 2, 133, Tune, (60, 90), 2),
    w("OVERDRIVEN GUITAR", 2, 29, Tune, (40, 86), 2),
    w("DISTORTED GUITAR", 2, 30, Tune, (40, 86), 2),
    w("SLIDE GUITAR", 2, 131, Tune, (40, 66), 1),
    w("ELECTRIC SLIDE", 2, 132, Tune, (48, 84), 1),
    w("BANJO", 2, 105, Chords, (48, 80), 4),
    w("MANDOLIN", 2, 137, Tune, (55, 90), 2),
    w("UKULELE", 2, 136, Chords, (60, 84), 4),
    w("GRAND PIANO", 3, 0, Chords, (43, 88), 5),
    w("UPRIGHT PIANO", 3, 134, Chords, (43, 88), 5),
    w("OLD PIANO", 3, 3, Chords, (43, 88), 5),
    w("RHODES", 3, 4, Chords, (43, 84), 4),
    w("REED PIANO", 3, 5, Chords, (43, 84), 4),
    w("ELECTRIC GRAND", 3, 2, Chords, (43, 88), 4),
    w("HARPSICHORD", 3, 6, Chords, (41, 84), 4),
    w("CHURCH ORGAN", 3, 19, Long, (43, 80), 4),
    w("PIPE ORGAN, SOFT", 3, 16, Long, (43, 84), 4),
    w("SMALL ORGAN", 3, 20, Long, (48, 84), 4),
    w("ACCORDION", 3, 21, Chords, (50, 79), 4),
    w("HARMONIUM", 3, 17, Long, (43, 72), 4),
    w("VIOLIN", 4, 40, Tune, (57, 90), 1),
    w("VIOLA", 4, 167, Long, (48, 80), 1),
    w("CELLO", 4, 42, Long, (38, 69), 1),
    w("STRING SECTION", 4, 48, Long, (43, 84), 4),
    w("TREMBLING STRINGS", 4, 44, Long, (43, 84), 4),
    w("PLUCKED STRINGS", 4, 45, Chords, (43, 84), 3),
    w("HARP", 4, 46, Chords, (40, 88), 4),
    w("ERHU", 4, 139, Tune, (62, 81), 1),
    w("CHOIR, AH", 4, 52, Long, (46, 77), 4),
    w("CHOIR, OOH", 4, 53, Long, (46, 77), 4),
    w("FLUTE", 5, 73, Tune, (62, 91), 1),
    w("ALTO FLUTE", 5, 160, Long, (55, 84), 1),
    w("BASS FLUTE", 5, 161, Long, (48, 77), 1),
    w("CLARINET", 5, 71, Tune, (52, 86), 1),
    w("BASS CLARINET", 5, 157, Long, (38, 70), 1),
    w("OBOE", 5, 68, Tune, (60, 86), 1),
    w("COR ANGLAIS", 5, 69, Tune, (54, 79), 1),
    w("BASSOON", 5, 70, Long, (38, 70), 1),
    w("SOPRANO SAX", 5, 64, Tune, (57, 86), 1),
    w("ALTO SAX", 5, 65, Tune, (50, 80), 1),
    w("TENOR SAX", 5, 66, Tune, (46, 75), 1),
    w("BARITONE SAX", 5, 67, Long, (38, 68), 1),
    w("TRUMPET", 5, 56, Tune, (55, 82), 1),
    w("MUTED TRUMPET", 5, 59, Tune, (58, 81), 1),
    w("FRENCH HORN", 5, 60, Long, (41, 74), 1),
    w("TROMBONE", 5, 57, Long, (41, 67), 1),
    w("BRASS SECTION", 5, 61, Long, (41, 80), 3),
    w("HARMONICA", 5, 22, Tune, (60, 93), 2),
    w("BLUES HARP", 5, 130, Tune, (58, 92), 2),
    w("RECORDER", 5, 74, Tune, (66, 87), 1),
    w("VIBRAPHONE", 6, 11, Chords, (54, 87), 4),
    w("BOWED VIBRAPHONE", 6, 156, Long, (50, 86), 3),
    w("MARIMBA", 6, 12, Chords, (43, 91), 3),
    w("XYLOPHONE", 6, 13, Tune, (67, 98), 2),
    w("GLOCKENSPIEL", 6, 9, Tune, (79, 100), 2),
    w("TUBULAR BELLS", 6, 14, Long, (60, 77), 1),
    w("HAND CHIMES", 6, 155, Long, (60, 90), 3),
    w("CROTALES", 6, 154, Long, (84, 104), 1),
    w("MUSICAL GLASSES", 6, 153, Long, (70, 88), 2),
    w("STEEL DRUM", 6, 114, Tune, (60, 88), 2),
    w("HANDPAN", 6, 147, Chords, (57, 74), 2),
    w("THUMB PIANO", 6, 108, Chords, (53, 90), 2),
    w("MBIRA", 6, 148, Chords, (48, 84), 2),
    w("HAMMERED DULCIMER", 6, 15, Chords, (57, 86), 3),
    w("SITAR", 7, 104, Tune, (47, 72), 1),
    w("OUD", 7, 135, Tune, (40, 67), 1),
    w("SAZ", 7, 142, Tune, (44, 64), 1),
    w("QANUN", 7, 141, Tune, (54, 87), 2),
    w("GUZHENG", 7, 107, Chords, (43, 86), 3),
    w("DAN TRANH", 7, 143, Chords, (48, 82), 3),
    w("GAYAGEUM", 7, 140, Tune, (40, 73), 1),
    w("LYRE", 7, 145, Chords, (64, 83), 3),
    w("ZITHER", 7, 144, Chords, (67, 98), 3),
    w("BANSURI", 7, 164, Tune, (70, 90), 1),
    w("PAN PIPES", 7, 75, Tune, (57, 83), 1),
    w("DAEGEUM", 7, 163, Tune, (60, 88), 1),
    w("XIAO", 7, 77, Tune, (60, 81), 1),
    w("OCARINA", 7, 79, Tune, (69, 85), 1),
    w("ANGKLUNG", 7, 149, Chords, (67, 86), 3),
];

pub fn who(name: &str) -> Option<&'static Who> {
    WHO.iter().find(|w| w.name.eq_ignore_ascii_case(name))
}

/// A kind of music: which tunes suit it, which drummers, and how slow and fast it goes.
pub struct Music {
    pub name: &'static str,
    tunes: &'static [(&'static str, usize)],
    drums: &'static [&'static str],
    slow: f32,
    fast: f32,
    /// Horns answer with short notes when it gets loud.
    answers: bool,
    walks: bool,
}

const fn m(
    name: &'static str,
    tunes: &'static [(&'static str, usize)],
    drums: &'static [&'static str],
    pace: (f32, f32),
    answers: bool,
    walks: bool,
) -> Music {
    Music { name, tunes, drums, slow: pace.0, fast: pace.1, answers, walks }
}

impl Music {
    /// Beats a minute, from slow to fast.
    pub fn pace(&self) -> (f32, f32) {
        (self.slow, self.fast)
    }
}

/// 0 is every tune of that kind. The first of each goes through a blues of twelve bars.
pub const MUSIC: &[Music] = &[
    m("BLUES", &[("Rock", 1), ("SS", 1), ("Jazz", 1), ("Funk", 1)], &["blues", "soul", "rock"], (66.0, 120.0), true, false),
    m("ROCK", &[("Rock", 0)], &["rock", "punk"], (85.0, 150.0), false, false),
    m("FUNK", &[("Funk", 0)], &["funk"], (94.0, 120.0), true, false),
    m("SOUL", &[("Funk", 0), ("SS", 0)], &["soul", "gospel"], (80.0, 106.0), true, false),
    m("JAZZ", &[("Jazz", 0)], &["jazz"], (105.0, 190.0), true, true),
    m("BOSSA NOVA", &[("BN", 0)], &["latin"], (110.0, 140.0), false, false),
    m("LATIN", &[("BN", 0), ("Funk", 0)], &["afrocuban", "latin"], (100.0, 130.0), true, false),
    m("AFROBEAT", &[("Funk", 0)], &["afrobeat", "highlife"], (94.0, 118.0), true, false),
    m("NEW ORLEANS", &[("Funk", 1), ("Jazz", 1), ("Rock", 1)], &["neworleans"], (84.0, 108.0), true, false),
    m("HIP HOP", &[("Funk", 0), ("SS", 0)], &["hiphop"], (78.0, 98.0), false, false),
    m("SONGWRITER", &[("SS", 0)], &["pop", "country", "rock"], (68.0, 107.0), false, false),
    m("QUIET", &[("SS", 0), ("BN", 0)], &["soul", "hiphop"], (56.0, 72.0), false, false),
];

pub fn music(name: &str) -> &'static Music {
    MUSIC.iter().find(|m| m.name.eq_ignore_ascii_case(name)).unwrap_or(&MUSIC[0])
}

/// Bands to begin with, for whoever wants to play this minute.
pub const BANDS: &[(&str, &str, &[&str])] = &[
    ("BLUES BAND", "BLUES", &["DRUM KIT", "UPRIGHT BASS", "ARCHTOP GUITAR", "UPRIGHT PIANO", "BLUES HARP", "BLUES GUITAR"]),
    ("ROCK BAND", "ROCK", &["DRUM KIT", "BASS WITH A PICK", "CLEAN ELECTRIC", "STEEL GUITAR", "OVERDRIVEN GUITAR"]),
    ("JAZZ CLUB", "JAZZ", &["DRUM KIT", "UPRIGHT BASS", "GRAND PIANO", "TENOR SAX", "MUTED TRUMPET", "VIBRAPHONE"]),
    (
        "SOUL REVUE",
        "SOUL",
        &["DRUM KIT", "OLD ROUND BASS", "RHODES", "CLEAN ELECTRIC", "TAMBOURINE", "ALTO SAX", "TRUMPET", "TROMBONE", "BARITONE SAX"],
    ),
    (
        "BIG BAND",
        "JAZZ",
        &[
            "DRUM KIT",
            "UPRIGHT BASS",
            "GRAND PIANO",
            "ARCHTOP GUITAR",
            "CLARINET",
            "ALTO SAX",
            "TENOR SAX",
            "TENOR SAX",
            "BARITONE SAX",
            "TRUMPET",
            "TRUMPET",
            "MUTED TRUMPET",
            "TROMBONE",
            "TROMBONE",
            "TUBA",
        ],
    ),
    ("RIO", "BOSSA NOVA", &["DRUM KIT", "UPRIGHT BASS", "NYLON GUITAR", "GRAND PIANO", "FLUTE", "SHAKER", "TRIANGLE"]),
    (
        "HAVANA",
        "LATIN",
        &["CONGAS", "BONGOS", "TIMBALES", "CLAVES", "GUIRO", "UPRIGHT BASS", "UPRIGHT PIANO", "TRUMPET", "TRUMPET", "TROMBONE", "FLUTE"],
    ),
    (
        "ORCHESTRA",
        "SONGWRITER",
        &[
            "TIMPANI",
            "BOWED BASS",
            "CELLO",
            "VIOLA",
            "STRING SECTION",
            "VIOLIN",
            "HARP",
            "FLUTE",
            "OBOE",
            "CLARINET",
            "BASSOON",
            "FRENCH HORN",
            "FRENCH HORN",
            "TRUMPET",
            "TROMBONE",
            "TUBA",
            "CHOIR, AH",
            "GLOCKENSPIEL",
        ],
    ),
    ("PORCH", "SONGWRITER", &["UPRIGHT BASS", "STEEL GUITAR", "BANJO", "MANDOLIN", "VIOLIN", "HARMONICA", "TAMBOURINE"]),
    ("INNER PEACE", "QUIET", &["HANDPAN", "HARP", "NYLON GUITAR", "BANSURI", "CELLO", "CHOIR, OOH", "MUSICAL GLASSES"]),
    ("SILK ROAD", "QUIET", &["OUD", "QANUN", "GUZHENG", "ERHU", "BANSURI", "HARMONIUM", "SITAR", "CONGAS", "BOWED BASS"]),
    ("HIP HOP CREW", "HIP HOP", &["DRUM KIT", "ELECTRIC BASS", "RHODES", "STRING SECTION", "HAND CLAPS", "MUTED TRUMPET"]),
];

/// Somebody in the band.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub who: String,
    pub role: Role,
    /// Louder or softer than usual, in steps of 2 dB.
    #[serde(default)]
    pub level: i8,
    #[serde(default)]
    pub quiet: bool,
}

/// The band, and what it is asked to play. The same seed is the same piece.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Jam {
    pub band: Vec<Member>,
    pub music: String,
    /// None is what suits the tune.
    pub bpm: Option<f32>,
    pub key: Option<u8>,
    /// How many times round.
    pub rounds: usize,
    pub seed: u32,
    /// What it is called, when somebody wrote it.
    pub title: String,
    /// A song that was written: what comes after what, its tunes, and the key they are in. Without that they
    /// play one of the thirty tunes, round and round.
    pub form: Vec<Piece>,
    pub own: Vec<Own>,
    pub written: u8,
}

/// A part of a song: which of its tunes, for how many bars, and from 0 to 10 how much goes on in it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Piece {
    pub name: String,
    pub tune: usize,
    pub bars: usize,
    pub energy: u8,
    /// So many half notes higher than written.
    pub lift: i8,
}

/// Chords, each with the beat it begins on, its root and what kind it is, and a melody if there is one.
/// Without one they play what a guitarist played, moved to these chords.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Own {
    pub bars: usize,
    pub chords: Vec<(f32, u8, String)>,
    pub melody: Vec<Played>,
}

impl Default for Jam {
    fn default() -> Jam {
        let mut j = Jam {
            band: vec![],
            music: "BLUES".into(),
            bpm: None,
            key: None,
            rounds: 4,
            seed: 1,
            title: String::new(),
            form: vec![],
            own: vec![],
            written: 0,
        };
        j.call(0);
        j
    }
}

pub const KEYS: [&str; 12] = ["C", "C#", "D", "E FLAT", "E", "F", "F#", "G", "A FLAT", "A", "B FLAT", "B"];

impl Jam {
    pub fn join(&mut self, w: &Who) {
        self.band.push(Member { who: w.name.into(), role: w.role, level: 0, quiet: false });
    }

    /// One of the bands that are ready, with its kind of music.
    pub fn call(&mut self, i: usize) {
        let Some((_, music, all)) = BANDS.get(i) else { return };
        self.band.clear();
        self.forget();
        (self.music, self.bpm, self.key) = ((*music).into(), None, None);
        all.iter().filter_map(|n| who(n)).for_each(|w| self.join(w));
    }

    /// Back to tunes that go round.
    pub fn forget(&mut self) {
        self.title.clear();
        self.form.clear();
        self.own.clear();
    }

    /// Everybody has a name of their own, also when there are three trumpets.
    pub fn names(&self) -> Vec<String> {
        let same = |i: usize| self.band[..i].iter().filter(|m| m.who == self.band[i].who).count();
        let many = |m: &Member| self.band.iter().filter(|o| o.who == m.who).count() > 1;
        self.band.iter().enumerate().map(|(i, m)| if many(m) { format!("{} {}", m.who, same(i) + 1) } else { m.who.clone() }).collect()
    }
}

// ---- what was played ------------------------------------------------------------

/// Beat, how long in beats, pitch, how hard.
pub type Played = (f32, f32, u8, f32);

#[derive(Clone, Deserialize)]
struct Air {
    kind: String,
    n: usize,
    bpm: f32,
    key: u8,
    long: f32,
    chords: Vec<(f32, u8, String)>,
    comp: Vec<Vec<Played>>,
    solo: Vec<Vec<Played>>,
}

#[derive(Deserialize)]
struct Drums {
    style: String,
    bpm: f32,
    bars: usize,
    notes: Vec<(f32, u8, f32)>,
}

#[derive(Deserialize)]
pub struct Book {
    pub by: Vec<String>,
    tunes: Vec<Air>,
    drums: Vec<Drums>,
}

impl Book {
    /// Read once, the first time somebody wants to play.
    pub fn open() -> Result<Arc<Book>, Fault> {
        static BOOK: OnceLock<Arc<Book>> = OnceLock::new();
        if let Some(b) = BOOK.get() {
            return Ok(b.clone());
        }
        let file = shelf::folder().join("band/players.json");
        let text = std::fs::read(&file)
            .map_err(|_| Fault::deck("The band has nothing to play yet: what people played isn't on this computer (sounds/band/players.json)"))?;
        let b: Book = serde_json::from_slice(&text).map_err(|e| Fault::deck(format!("{}: {e}", file.display())))?;
        Ok(BOOK.get_or_init(|| Arc::new(b)).clone())
    }
}

/// A piece: who plays which note, and how it is laid out.
pub struct Take {
    pub song: Song,
    pub hands: Vec<Hands>,
    /// Which member each part belongs to.
    pub whose: Vec<usize>,
    /// Name, and from which second.
    pub parts: Vec<(String, f32)>,
    /// How strong each part of a written song is, for the hand on the faders. Empty: they are left alone.
    pub ride: Vec<f32>,
    pub bpm: f32,
    pub key: u8,
    pub minor: bool,
}

impl Take {
    /// People who play softer aren't soft enough on a record. A quiet verse is turned down as well, and the
    /// chorus after it comes in at once.
    pub fn ride(&self, frames: &mut [crate::audio::Frame]) {
        let rate = crate::audio::RATE as f32;
        let mut now = self.ride.first().copied().unwrap_or(1.0);
        for (i, (p, to)) in self.parts.iter().zip(&self.ride).enumerate() {
            let from = ((p.1 - 0.06).max(0.0) * rate) as usize;
            let end = self.parts.get(i + 1).map_or(frames.len(), |n| ((n.1 - 0.06) * rate) as usize).min(frames.len());
            // What rings on from a loud part isn't cut off when a quiet one begins.
            let step = if *to > now { 1.0 / (0.05 * rate) } else { 1.0 / (0.9 * rate) };
            for f in frames.iter_mut().take(end).skip(from) {
                now += (to - now).clamp(-step, step);
                *f = f.map(|x| x * now);
            }
        }
    }
}

struct Section {
    name: String,
    /// Which tune, how far it was moved up, and whose way of playing it. In a song the chorus comes back as it was.
    air: usize,
    up: i32,
    take: usize,
    at: f32,
    long: f32,
    /// Which time round this is, and how loud all of it is.
    round: usize,
    loud: f32,
    kind: Place,
}

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Intro,
    Round,
    Down,
    All,
    End,
}

fn tones(quality: &str) -> &'static [u8] {
    match quality {
        "min" => &[0, 3, 7],
        "7" => &[0, 4, 7, 10],
        "m7" => &[0, 3, 7, 10],
        "maj7" => &[0, 4, 7, 11],
        "sus4" => &[0, 5, 7],
        "hdim7" => &[0, 3, 6, 10],
        _ => &[0, 4, 7],
    }
}

/// The key of this name nearest to `to` that the instrument has.
fn near(class: u8, to: f32, w: &Who) -> u8 {
    let all = (w.low..=w.high).filter(|k| k % 12 == class % 12);
    all.min_by(|a, b| (f32::from(*a) - to).abs().total_cmp(&(f32::from(*b) - to).abs())).unwrap_or(w.low)
}

/// Notes that begin together, each group in order of pitch.
fn strokes(notes: &[Played], beat: f32) -> Vec<Vec<Played>> {
    let mut out: Vec<Vec<Played>> = vec![];
    for n in notes {
        match out.last_mut() {
            Some(g) if (n.0 - g[0].0) * beat < 0.045 => g.push(*n),
            _ => out.push(vec![*n]),
        }
    }
    out.iter_mut().for_each(|g| g.sort_by_key(|n| n.2));
    out
}

/// What a guitarist played, for the hands and the range of another instrument.
fn fitted(notes: &[Played], up: i32, w: &Who, beat: f32) -> Vec<Played> {
    let mut pitches: Vec<i32> = notes.iter().map(|n| i32::from(n.2) + up).collect();
    pitches.sort_unstable();
    let Some(mid) = pitches.get(pitches.len() / 2) else { return vec![] };
    let (low, high) = (i32::from(w.low), i32::from(w.high));
    // As many octaves as leave the fewest notes outside, and of those the nearest to where it sounds best.
    let shift = (-4..=4)
        .map(|o| o * 12)
        .min_by_key(|o| {
            pitches.iter().filter(|p| !(low..=high).contains(&(**p + o))).count() as i32 * 1000 / pitches.len() as i32 * 8
                + (mid + o - (low + high) / 2).abs() * 4
                + o.abs()
        })
        .unwrap_or(0);
    let mut out = vec![];
    for g in strokes(notes, beat) {
        let mut g: Vec<Played> = g
            .into_iter()
            .map(|n| {
                let mut p = i32::from(n.2) + up + shift;
                while p < low {
                    p += 12;
                }
                while p > high {
                    p -= 12;
                }
                (n.0, n.1, p.clamp(low, high) as u8, n.3)
            })
            .collect();
        g.sort_by_key(|n| n.2);
        g.dedup_by_key(|n| n.2);
        // Fewer fingers: the top stays, for that is what one hears.
        let skip = g.len().saturating_sub(w.voices);
        out.extend(g.into_iter().skip(skip));
    }
    if w.voices == 1 {
        // One breath, one bow: a note ends where the next one begins.
        for i in 1..out.len() {
            let next = out[i].0;
            let n: &mut Played = &mut out[i - 1];
            n.1 = n.1.min((next - n.0).max(0.05));
        }
    }
    out
}

/// Which phrase every note belongs to: people breathe between them.
fn phrases(notes: &[Played]) -> Vec<&[Played]> {
    let mut out = vec![];
    let mut from = 0;
    for i in 1..=notes.len() {
        if i == notes.len() || notes[i].0 - (notes[i - 1].0 + notes[i - 1].1) > 0.55 {
            out.push(&notes[from..i]);
            from = i;
        }
    }
    out
}

#[derive(Clone)]
struct Chord {
    at: f32,
    long: f32,
    root: u8,
    tones: &'static [u8],
}

/// A tune with the chords that belong to it.
struct Side {
    air: Air,
    chords: Vec<Chord>,
}

fn laid(air: &Air, up: i32) -> Vec<Chord> {
    let end = |i: usize| air.chords.get(i + 1).map_or(air.long, |n| n.0);
    let one = |(i, c): (usize, &(f32, u8, String))| Chord {
        at: c.0,
        long: end(i) - c.0,
        root: (i32::from(c.1) + up).rem_euclid(12) as u8,
        tones: tones(&c.2),
    };
    air.chords.iter().enumerate().map(one).collect()
}

fn under(chords: &[Chord], t: f32) -> &Chord {
    chords.iter().rev().find(|c| c.at <= t + 0.05).unwrap_or(&chords[0])
}

/// Chords somebody wrote, played the way people played another tune: every note of a chord becomes the same
/// one of the new chord, and what is between them the nearest note of the key.
fn moved(own: &Own, key: u8, minor: bool, from: &Air) -> Air {
    let long = own.bars.max(1) as f32 * 4.0;
    let mut out = Air { key, long, chords: own.chords.clone(), comp: vec![], solo: vec![], ..from.clone() };
    let (old, new) = (laid(from, 0), laid(&out, 0));
    let scale: &[u8] = if minor { &[0, 2, 3, 5, 7, 8, 10] } else { &[0, 2, 4, 5, 7, 9, 11] };
    let near = |p: i32, class: i32| p + (class - p + 6).rem_euclid(12) - 6;
    let play = |all: &Vec<Played>| {
        let mut notes: Vec<Played> = vec![];
        for r in 0..(long / from.long).ceil() as usize {
            let gone = r as f32 * from.long;
            for n in all.iter().filter(|n| n.0 + gone < long - 0.1) {
                let (a, b, p) = (under(&old, n.0), under(&new, n.0 + gone), i32::from(n.2));
                let place = (p - i32::from(a.root)).rem_euclid(12);
                let to = match a.tones.iter().position(|t| i32::from(*t) == place) {
                    // A seventh where the new chord has none is its root.
                    Some(k) => near(p, i32::from(b.root) + i32::from(b.tones.get(k).copied().unwrap_or(0))),
                    None => {
                        let all = scale.iter().map(|s| near(p, i32::from(key) + i32::from(*s)));
                        all.chain(b.tones.iter().map(|t| near(p, i32::from(b.root) + i32::from(*t)))).min_by_key(|q| (q - p).abs()).unwrap_or(p)
                    }
                };
                // Nothing rings on into a chord it doesn't fit.
                let end = new.iter().find(|c| c.at > n.0 + gone + 0.05).map_or(long, |c| c.at) + 0.4;
                notes.push((n.0 + gone, n.1.min(end - n.0 - gone).max(0.1), to.clamp(0, 127) as u8, n.3));
            }
        }
        // Two that became one, and a tune doesn't stand still because its chord did.
        notes.dedup_by(|b, a| b.2 == a.2 && b.0 - a.0 < 0.04);
        notes
    };
    out.comp = from.comp.iter().map(play).collect();
    out.solo = if own.melody.is_empty() { from.solo.iter().map(play).collect() } else { vec![own.melody.clone()] };
    out
}

struct Desk<'a> {
    sides: Vec<Side>,
    drums: &'a Drums,
    hands: &'a Drums,
    music: &'static Music,
    /// In seconds.
    beat: f32,
    plan: Vec<Section>,
    /// How far the notes are from where they were played.
    up: i32,
    /// Which of the six guitarists begins.
    first: usize,
    seed: u32,
    /// It was written, so what comes back is the same.
    song: bool,
    home: (u8, &'static [u8]),
}

impl Desk<'_> {
    fn chord(&self, s: &Section, t: f32) -> Chord {
        let c = under(&self.sides[s.air].chords, t - s.at);
        Chord { root: (i32::from(c.root) + s.up).rem_euclid(12) as u8, ..c.clone() }
    }

    fn home(&self, s: &Section) -> (u8, &'static [u8]) {
        ((i32::from(self.home.0) + s.up).rem_euclid(12) as u8, self.home.1)
    }

    /// The chords of a section. One that is held for long is struck again every two bars.
    fn spans(&self, s: &Section) -> Vec<(f32, f32, u8, &'static [u8])> {
        if s.kind == Place::End {
            return vec![(s.at, 4.0, self.home(s).0, self.home.1)];
        }
        let mut out = vec![];
        for c in &self.sides[s.air].chords {
            let mut t = c.at;
            while t < (c.at + c.long).min(s.long) - 0.1 {
                let long = (c.at + c.long - t).min(s.long - t).min(8.0);
                out.push((s.at + t, long, (i32::from(c.root) + s.up).rem_euclid(12) as u8, c.tones));
                t += long;
            }
        }
        out
    }

    /// Part of what one of the six played, moved to where a section is.
    fn of(&self, all: &[Vec<Played>], who: usize, s: &Section, from: f32, to: f32) -> Vec<Played> {
        let Some(take) = all.get((who + self.first) % all.len().max(1)) else { return vec![] };
        let up = |p: u8| (i32::from(p) + self.up + s.up).clamp(0, 127) as u8;
        take.iter().filter(|n| n.0 >= from - 0.1 && n.0 < to - 0.1).map(|n| (n.0 + s.at, n.1.min(to + 0.5 - n.0), up(n.2), n.3 * s.loud)).collect()
    }

    /// The last chord, all together, held until it has died away.
    fn last(&self, s: &Section, w: &Who, i: usize, loud: f32) -> Vec<Played> {
        let (root, t) = self.home(s);
        let mid = (f32::from(w.low) + f32::from(w.high)) / 2.0;
        let mut l = Luck::new(self.seed ^ (i as u32 * 77));
        let mut keys: Vec<u8> = (0..w.voices.min(4)).map(|v| near(root + t[(v + i) % t.len()], mid + v as f32 * 4.0 - 4.0, w)).collect();
        keys.sort_unstable();
        keys.dedup();
        keys.iter().enumerate().map(|(v, k)| (s.at + v as f32 * 0.02 + l.next(20) as f32 / 1000.0, 3.8, *k, loud * s.loud)).collect()
    }

    fn comp(&self, w: &Who, i: usize, many: usize) -> Vec<Played> {
        let mut out = vec![];
        for s in &self.plan {
            // Three at a time, or nobody can be heard. At the end everybody.
            let place = match s.kind {
                Place::End => {
                    out.extend(self.last(s, w, i, 0.6));
                    continue;
                }
                Place::Intro | Place::Down => (i == s.round % many).then_some(0),
                Place::Round => {
                    let at = (i + many - s.round.saturating_sub(1) * 3 % many) % many;
                    (at < 3).then_some(at)
                }
                Place::All => Some(i),
            };
            let Some(place) = place else { continue };
            // More than three double each other, as people in a big band do.
            let notes = self.of(&self.sides[s.air].air.comp, place % 3 + s.take, s, 0.0, s.long);
            let soft = if place > 2 { 0.8 } else { 1.0 };
            out.extend(notes.into_iter().map(|n| (n.0, n.1, n.2, n.3 * soft)));
        }
        fitted(&out, 0, w, self.beat).into_iter().collect()
    }

    fn solo(&self, w: &Who, i: usize, many: usize) -> Vec<Played> {
        let rounds: Vec<&Section> = self.plan.iter().filter(|s| matches!(s.kind, Place::Round | Place::Down | Place::All)).collect();
        // Everybody gets a turn: a whole time round, or half of one.
        let halves = if many > rounds.len() { 2 } else { 1 };
        let slots = rounds.len() * halves;
        let mut out = vec![];
        for (r, s) in rounds.iter().enumerate() {
            for h in 0..halves {
                let slot = r * halves + h;
                let mine = if many <= slots { slot % many == i } else { i % slots == slot };
                if !mine {
                    continue;
                }
                let half = s.long / halves as f32;
                let (from, to) = (h as f32 * half, (h + 1) as f32 * half);
                // Phrases are never cut: they belong to whoever begins them.
                let whose = if self.song { s.take } else { slot };
                let all = self.of(&self.sides[s.air].air.solo, whose, s, 0.0, s.long);
                let had = out.len();
                for p in phrases(&all) {
                    let begins = p[0].0 - s.at;
                    if begins >= from - 0.6 && begins < to - 0.6 {
                        out.extend(p.iter().copied());
                    }
                }
                if out.len() < had + 8 {
                    // One long phrase goes over the middle. Nobody stands there with nothing to play.
                    out.truncate(had);
                    out.extend(all.iter().filter(|n| (from..to).contains(&(n.0 - s.at))).copied());
                }
            }
        }
        let mut out = fitted(&out, 0, w, self.beat);
        out.iter_mut().for_each(|n| n.3 = (n.3 * 1.12).min(1.0));
        if let Some(s) = self.plan.iter().find(|s| s.kind == Place::End) {
            out.extend(self.last(s, w, i, 0.55));
        }
        out
    }

    /// Long notes, each finger going to the nearest one of the next chord. In front of a loud part, horns
    /// answer with short ones, all of them where one guitarist struck.
    fn bed(&self, w: &Who, i: usize, many: usize, alone: bool) -> Vec<Played> {
        let mut out: Vec<Played> = vec![];
        let mid = (f32::from(w.low) + f32::from(w.high)) / 2.0;
        let mut now: Vec<f32> = (0..w.voices).map(|v| mid + (v as f32 - (w.voices as f32 - 1.0) / 2.0) * 4.5).collect();
        let mut l = Luck::new(self.seed ^ (i as u32 * 991 + 5));
        for s in &self.plan {
            let on = match s.kind {
                Place::Intro | Place::Down => i.is_multiple_of(2) || many < 4,
                Place::Round => alone || s.round > 1 && (many < 4 || (i + s.round).is_multiple_of(2)),
                Place::All | Place::End => true,
            };
            if !on {
                continue;
            }
            let short = self.music.answers && w.family == 5 && s.kind != Place::Intro && s.kind != Place::End && s.round.is_multiple_of(2);
            let hits = if short { self.answers(s) } else { vec![] };
            for (at, long, root, t) in self.spans(s) {
                let mut keys: Vec<u8> = now
                    .iter()
                    .enumerate()
                    .map(|(v, k)| {
                        if w.voices == 1 {
                            // Each of a section has another note of the chord.
                            return near(root + t[(i + 1) % t.len()], (*k + mid) / 2.0, w);
                        }
                        let best = t.iter().map(|x| near(root + x, (*k * 3.0 + mid + v as f32) / 4.0, w));
                        best.min_by(|a, b| (f32::from(*a) - k).abs().total_cmp(&(f32::from(*b) - k).abs())).unwrap_or(w.low)
                    })
                    .collect();
                // Two fingers on one key: the upper one takes the next note of the chord.
                keys.sort_unstable();
                for v in 1..keys.len() {
                    if keys[v] <= keys[v - 1] {
                        let above = keys[v - 1] + 1..=w.high;
                        keys[v] = above.into_iter().find(|k| t.contains(&((k + 144 - root) % 12))).unwrap_or(keys[v]);
                    }
                }
                keys.dedup();
                now.iter_mut().zip(&keys).for_each(|(n, k)| *n = f32::from(*k));
                if short {
                    for h in hits.iter().filter(|h| h.0 >= at - 0.05 && h.0 < at + long - 0.05) {
                        out.extend(keys.iter().map(|k| (h.0 + l.next(14) as f32 / 1000.0, h.1, *k, h.3 * 0.92)));
                    }
                    continue;
                }
                // Nobody comes in like a machine, and everybody breathes before the next one.
                let late = l.next(40) as f32 / 1000.0;
                let hold = if s.kind == Place::End { 3.8 } else { (long - 0.12 - l.next(20) as f32 / 100.0).max(0.4) };
                let loud = (0.46 + l.next(10) as f32 / 100.0) * s.loud;
                out.extend(keys.iter().map(|k| (at + late, hold, *k, loud)));
            }
        }
        out
    }

    /// Where the horns come in: the strongest strokes of one guitarist in every second pair of bars.
    fn answers(&self, s: &Section) -> Vec<Played> {
        let all = strokes(&self.of(&self.sides[s.air].air.comp, s.take + 3, s, 0.0, s.long), self.beat);
        let mut out = vec![];
        let mut from = s.at + 4.0;
        while from < s.at + s.long {
            let mut here: Vec<Played> = all.iter().map(|g| g[g.len() - 1]).filter(|n| n.0 >= from - 0.05 && n.0 < from + 4.0).collect();
            here.sort_by(|a, b| b.3.total_cmp(&a.3));
            here.truncate(4);
            here.sort_by(|a, b| a.0.total_cmp(&b.0));
            let n = here.len();
            for (i, h) in here.iter().enumerate() {
                let room = here.get(i + 1).map_or(1.4, |o| o.0 - h.0) * 0.85;
                out.push((h.0, room.min(if i + 1 == n { 1.4 } else { 0.6 }).max(0.12), 0, h.3.max(0.55)));
            }
            from += 8.0;
        }
        out
    }

    /// The bass goes with the foot of the drummer, as it does in a band. In jazz it walks.
    fn low(&self, w: &Who, i: usize) -> Vec<Played> {
        let mut l = Luck::new(self.seed ^ 0xBA55 ^ (i as u32 * 31));
        let mut out: Vec<Played> = vec![];
        for s in &self.plan {
            if s.kind == Place::Intro {
                continue;
            }
            if s.kind == Place::End {
                out.push((s.at, 3.6, near(self.home(s).0, 36.0, w), 0.7 * s.loud));
                continue;
            }
            let when: Vec<(f32, f32)> = if self.music.walks {
                (0..s.long as usize)
                    .map(|b| (s.at + b as f32 + l.next(24) as f32 / 1000.0 - 0.006, 0.6 + 0.08 * f32::from(u8::from(b % 2 == 1))))
                    .collect()
            } else {
                let mut feet: Vec<(f32, f32)> =
                    self.beat_of(self.drums, s).into_iter().filter(|n| n.1 == 36 && n.2 > 0.25).map(|n| (n.0, 0.5 + n.2 * 0.25)).collect();
                // Where a chord begins there is always a note.
                for c in self.spans(s) {
                    if !feet.iter().any(|f| (f.0 - c.0).abs() < 0.2) {
                        feet.push((c.0, 0.66));
                    }
                }
                feet.sort_by(|a, b| a.0.total_cmp(&b.0));
                feet.dedup_by(|b, a| b.0 - a.0 < 0.22);
                feet
            };
            let mut was = 255;
            for (k, (at, loud)) in when.iter().enumerate() {
                let next = when.get(k + 1).map_or(s.at + s.long, |n| n.0);
                let c = self.chord(s, *at);
                let new = c.root != was || (at - s.at).rem_euclid(8.0) < 0.15;
                let after = self.chord(s, next + 0.1);
                let root = near(c.root, 36.0, w);
                let key = if new {
                    root
                } else if after.root != c.root && next - at < 1.3 && (at - s.at).rem_euclid(4.0) > 2.4 {
                    // A half note below or above where it goes.
                    let to = near(after.root, 36.0, w);
                    if l.next(3) == 0 && to < w.high { to + 1 } else { to.saturating_sub(1).max(w.low) }
                } else if self.music.walks {
                    near(c.root + c.tones[1 + l.next(c.tones.len() - 1)], f32::from(root) + 5.0, w)
                } else {
                    match l.next(10) {
                        0..=5 => root,
                        6 | 7 => near(c.root + c.tones[2], f32::from(root) + 6.0, w),
                        8 => near(c.root, f32::from(root) + 12.0, w),
                        _ => near(c.root + *c.tones.last().unwrap_or(&7), f32::from(root) + 6.0, w),
                    }
                };
                was = c.root;
                out.push((*at, ((next - at) * 0.92).clamp(0.1, 2.6), key, loud * s.loud));
            }
        }
        out
    }

    /// What a drummer played, from some fourth bar of it on, for as long as this section is.
    fn beat_of(&self, d: &Drums, s: &Section) -> Vec<(f32, u8, f32)> {
        let whole = d.bars as f32 * 4.0;
        let from = (s.round * 8 % d.bars) as f32 * 4.0;
        let mut out: Vec<(f32, u8, f32)> = (0..=(s.long / whole) as usize + 1)
            .flat_map(|r| d.notes.iter().map(move |n| (n.0 - from + r as f32 * whole, n.1, n.2)))
            .filter(|n| n.0 >= -0.06 && n.0 < s.long - 0.06)
            .map(|n| (n.0 + s.at, n.1, n.2))
            .collect();
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    fn kit(&self, others: bool) -> Vec<Played> {
        let mut out = vec![];
        for s in &self.plan {
            if s.kind == Place::End {
                out.extend([(s.at, 1.0, 36, 0.8 * s.loud), (s.at, 3.5, 49, 0.7 * s.loud)]);
                continue;
            }
            let start = if s.round > 1 && s.kind != Place::Down { vec![(s.at, 49, 0.66)] } else { vec![] };
            for (at, k, v) in self.beat_of(self.drums, s).into_iter().chain(start) {
                // Before the others are there only the hats, and when it is quiet the rim.
                let k = match s.kind {
                    Place::Intro if others && !matches!(k, 42 | 44 | 46 | 51 | 53) && at < s.at + s.long - 4.0 => continue,
                    Place::Down if k == 38 => 37,
                    _ => k,
                };
                out.push((at, 0.25, k, (v * s.loud).clamp(0.08, 1.0)));
            }
        }
        out
    }

    fn follow(&self, w: &Who, i: usize) -> Vec<Played> {
        let mut out = vec![];
        for s in self.plan.iter().filter(|s| s.kind != Place::Intro || i.is_multiple_of(2)) {
            if s.kind == Place::End {
                out.extend(w.follows.first().map(|f| (s.at, 0.5, f.1, 0.6)));
                continue;
            }
            for (at, k, v) in self.beat_of(self.hands, s) {
                if let Some(f) = w.follows.iter().find(|f| f.0.contains(&k)) {
                    out.push((at, 0.25, f.1, (v * 0.9 * s.loud).clamp(0.12, 0.95)));
                }
            }
        }
        // Two drums of theirs may have become one of ours.
        out.dedup_by(|b, a| a.2 == b.2 && b.0 - a.0 < 0.09);
        out
    }

    /// Big drums that have a note, or are as low as one: they mark where things begin.
    fn big(&self, w: &Who) -> Vec<Played> {
        let mut out = vec![];
        for s in &self.plan {
            if s.kind == Place::End {
                out.push((s.at, 3.0, near(self.home(s).0, 47.0, w), 0.85 * s.loud));
                continue;
            }
            if w.program == 116 {
                let hits = self.beat_of(self.hands, s).into_iter().filter(|n| KICK.contains(&n.1) || TOMS.contains(&n.1));
                out.extend(hits.map(|n| (n.0, 0.5, 60, n.2 * 0.9 * s.loud)));
                continue;
            }
            for c in self.spans(s) {
                out.push((c.0, 1.0, near(c.2, 47.0, w), 0.6 * s.loud));
                if c.1 >= 4.0 && s.kind == Place::All {
                    out.push((c.0 + 2.5, 0.5, near(c.2 + 7, 47.0, w), 0.45 * s.loud));
                }
            }
            if matches!(s.kind, Place::Round | Place::Down) {
                // A roll that grows, into what comes next.
                let from = s.at + s.long - 2.0;
                out.extend((0..16).map(|k| (from + k as f32 * 0.125, 0.12, near(self.home(s).0 + 7, 47.0, w), (0.18 + 0.03 * k as f32) * s.loud)));
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }
}

/// Round and round, with something else each time.
fn plan(rounds: usize, long: f32) -> Vec<Section> {
    let one = |name: &str, at, long, round, loud, kind| Section { name: name.into(), air: 0, up: 0, take: round, at, long, round, loud, kind };
    let mut plan = vec![one("INTRO", 0.0, 16.0, 0, 0.8, Place::Intro)];
    let rounds = rounds.clamp(1, 8);
    const NAMES: [&str; 8] = ["FIRST TIME ROUND", "SECOND", "THIRD", "FOURTH", "FIFTH", "SIXTH", "SEVENTH", "EIGHTH"];
    for r in 1..=rounds {
        let (kind, name, loud) = match r {
            r if r == rounds => (Place::All, "EVERYBODY", 1.04),
            r if r + 1 == rounds && rounds > 3 => (Place::Down, "DOWN LOW", 0.74),
            r => (Place::Round, NAMES[r - 1], 0.86 + 0.05 * r as f32),
        };
        plan.push(one(name, 16.0 + (r - 1) as f32 * long, long, r, loud, kind));
    }
    plan.push(one("END", 16.0 + rounds as f32 * long, 4.0, rounds + 1, 0.9, Place::End));
    plan
}

/// Part after part, as it was written.
fn song_plan(j: &Jam, sides: &[Side]) -> Vec<Section> {
    let (mut out, mut at): (Vec<Section>, f32) = (vec![], 0.0);
    for (i, p) in j.form.iter().enumerate() {
        let air = p.tune.min(sides.len() - 1);
        let long = (p.bars.max(1) as f32 * 4.0).min(sides[air].air.long);
        let kind = match p.energy {
            _ if i == 0 && p.name.to_uppercase().contains("INTRO") => Place::Intro,
            0..=3 => Place::Down,
            8.. => Place::All,
            _ => Place::Round,
        };
        let loud = 0.34 + 0.07 * f32::from(p.energy.min(10));
        out.push(Section {
            name: p.name.to_uppercase(),
            air,
            up: p.lift.into(),
            take: air,
            at,
            long,
            round: i.max(usize::from(kind != Place::Intro)),
            loud,
            kind,
        });
        at += long;
    }
    let last = out.last().map_or((0, 0), |s| (s.air, s.up));
    out.push(Section { name: "END".into(), air: last.0, up: last.1, take: 0, at, long: 4.0, round: out.len() + 1, loud: 0.9, kind: Place::End });
    out
}

/// A piece for this band. Whoever is quiet is in it with no notes.
pub fn arrange(j: &Jam, book: &Book) -> Result<Take, Fault> {
    if j.band.iter().all(|m| m.quiet) {
        return Err(Fault::deck(if j.band.is_empty() {
            "Nobody is in the band yet. Press an instrument"
        } else {
            "Everybody is muted. Let one of them play"
        }));
    }
    let music = music(&j.music);
    let mut l = Luck::new(j.seed);
    let tunes: Vec<&Air> = book.tunes.iter().filter(|t| music.tunes.iter().any(|m| m.0 == t.kind && (m.1 == 0 || m.1 == t.n))).collect();
    let tune = *tunes.get(l.next(tunes.len())).ok_or_else(|| Fault::deck("There is no tune for this kind of music"))?;
    let bpm = j.bpm.unwrap_or_else(|| tune.bpm.clamp(music.slow, music.fast));
    // Drummers who played about as fast as this.
    let mut drummers: Vec<&Drums> = book.drums.iter().filter(|d| music.drums.contains(&d.style.as_str())).collect();
    drummers.sort_by(|a, b| (a.bpm / bpm).ln().abs().total_cmp(&(b.bpm / bpm).ln().abs()));
    drummers.truncate(8);
    let mut drummer = || drummers.get(l.next(drummers.len())).copied().ok_or_else(|| Fault::deck("There is no drummer for this kind of music"));
    let (drums, hands) = (drummer()?, drummer()?);
    let key = j.key.unwrap_or(tune.key);
    let up = (i32::from(key) - i32::from(tune.key) + 18) % 12 - 6;
    let song = !j.form.is_empty() && !j.own.is_empty();
    let up = if song { (i32::from(key) - i32::from(j.written) + 18) % 12 - 6 } else { up };
    let minor = j.own.first().and_then(|o| o.chords.iter().find(|c| c.1 == j.written)).is_some_and(|c| tones(&c.2)[1] == 3);
    let airs: Vec<Air> = if song {
        // Tunes where the chord changes in nearly every bar are nearest to a song.
        let busy: Vec<&Air> = tunes.iter().copied().filter(|t| t.chords.len() > 8).collect();
        let from = if busy.is_empty() { &tunes } else { &busy };
        j.own.iter().map(|o| moved(o, j.written, minor, from[l.next(from.len())])).collect()
    } else {
        vec![tune.clone()]
    };
    if airs.iter().any(|a| a.chords.is_empty()) {
        return Err(Fault::deck("A part of this song has no chords"));
    }
    let sides: Vec<Side> = airs.into_iter().map(|air| Side { chords: laid(&air, up), air }).collect();
    let home = if song {
        tones(if minor { "min" } else { "maj" })
    } else {
        sides[0].chords.iter().find(|c| c.root == key).map_or(tones("maj"), |c| c.tones)
    };
    let plan = if song { song_plan(j, &sides) } else { plan(j.rounds, tune.long) };
    let beat = 60.0 / bpm;
    let d = Desk { sides, drums, hands, music, up, beat, plan, song, first: l.next(6), seed: j.seed, home: (key, home) };
    let role = |r: Role| j.band.iter().enumerate().filter(move |m| m.1.role == r).map(|m| m.0).collect::<Vec<_>>();
    let has = |r: Role| j.band.iter().any(|m| m.role == r && !m.quiet);
    let names = j.names();
    let (mut parts, mut all, mut whose) = (vec![], vec![], vec![]);
    for (i, member) in j.band.iter().enumerate() {
        let Some(w) = who(&member.who) else { continue };
        let same = role(member.role);
        let at = same.iter().position(|k| *k == i).unwrap_or(0);
        let small = w.program == 0 && w.family == 0;
        let mut notes = match member.role {
            _ if member.quiet => vec![],
            _ if small && w.follows.is_empty() => d.kit(j.band.len() > 1),
            _ if small => d.follow(w, at),
            _ if w.family == 0 => d.big(w),
            Role::Chords => d.comp(w, at, same.len()),
            Role::Tune => d.solo(w, at, same.len()),
            Role::Low => d.low(w, at),
            // A bed of its own, when nobody else plays the chords.
            Role::Long | Role::Beat => d.bed(w, at, same.len(), !has(Role::Chords)),
        };
        notes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let kind = match (small, w.family, w.program) {
            (true, ..) => Kind::Drums,
            (_, 1, _) => Kind::Bass,
            (_, 2, _) => Kind::Guitar,
            (_, 3 | 6, _) => Kind::Keys,
            _ => Kind::Other,
        };
        let notes: Vec<Note> = (notes.iter())
            .map(|n| {
                let start = (n.0 * beat).max(0.0);
                Note { start, end: start + (n.1 * beat).max(0.05), pitch: n.2, loud: n.3.clamp(0.08, 1.0) }
            })
            .collect();
        // Those in front stand near the middle, the others all round them.
        let side = if kind == Kind::Bass || small && w.follows.is_empty() {
            0.0
        } else {
            ((i as f32 * 0.618).fract() * 2.0 - 1.0) * if member.role == Role::Tune { 0.35 } else { 0.8 }
        };
        let ahead = match member.role {
            Role::Tune => 1.5,
            Role::Long => -3.0,
            Role::Beat if !w.follows.is_empty() => -5.0,
            _ => 0.0,
        };
        let did = notes.iter().map(|n| Did { at: n.start, pitch: n.pitch, ..Did::default() }).collect();
        all.push(Hands { program: w.program, drums: small, line: i, level: ahead + f32::from(member.level) * 2.0, side, did });
        parts.push(Part { name: names[i].clone(), kind, notes });
        whose.push(i);
    }
    let end = d.plan.last().map_or(0.0, |s| s.at + s.long);
    let sections = d.plan.iter().map(|s| (s.name.clone(), s.at * beat)).collect();
    let ride = if song { d.plan.iter().map(|s| 10f32.powf(((s.loud - 0.9) * 14.0).clamp(-7.5, 1.5) / 20.0)).collect() } else { vec![] };
    Ok(Take {
        ride,
        song: Song {
            title: if song && !j.title.is_empty() { j.title.clone() } else { format!("{} in {}", music.name, KEYS[usize::from(key % 12)]) },
            artist: String::new(),
            beats: (0..=end as usize).map(|b| b as f32 * beat).collect(),
            parts,
        },
        hands: all,
        whose,
        parts: sections,
        bpm,
        key,
        minor: home.get(1) == Some(&3),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gm;
    use serde_json::json;

    /// A tune of twelve bars in every kind, and a drummer in every style.
    fn book() -> Book {
        let mut tunes = vec![];
        for kind in ["Rock", "SS", "Jazz", "Funk", "BN"] {
            let chords: Vec<_> = (0..12).map(|b| json!([b as f32 * 4.0, ([9, 2, 4][b % 3]), "7"])).collect();
            let notes = |up: usize| (0..48).map(|b| json!([b as f32, 0.8, 52 + (b * 7 + up) % 24, 0.6])).collect::<Vec<_>>();
            let six = |up: usize| (0..6).map(|p| notes(p * 5 + up)).collect::<Vec<_>>();
            tunes.push(json!({"kind": kind, "n": 1, "bpm": 100.0, "key": 9, "long": 48.0, "chords": chords, "comp": six(0), "solo": six(12)}));
        }
        let beat: Vec<_> = (0..32).map(|b| json!([b as f32 / 2.0, ([36, 42, 38, 45][b % 4]), 0.7])).collect();
        let styles: std::collections::BTreeSet<&str> = MUSIC.iter().flat_map(|m| m.drums).copied().collect();
        let drums: Vec<_> = styles.iter().map(|s| json!({"style": s, "bpm": 100.0, "bars": 4, "notes": beat})).collect();
        serde_json::from_value(json!({"by": [], "tunes": tunes, "drums": drums})).unwrap()
    }

    #[test]
    fn everybody_has_an_instrument_that_was_recorded() {
        for (i, w) in WHO.iter().enumerate() {
            assert!(w.family < FAMILIES.len() && WHO[..i].iter().all(|o| o.name != w.name), "{} is there twice", w.name);
            assert!(w.family == 0 && w.program == 0 || !gm::wanted(i32::from(w.program)).is_empty(), "{} has no recordings", w.name);
        }
        assert!((0..FAMILIES.len()).all(|f| WHO.iter().filter(|w| w.family == f).count() >= 6));
        for (name, kind, all) in BANDS {
            assert!(all.iter().all(|n| who(n).is_some()), "somebody in {name} doesn't exist");
            assert_eq!(music(kind).name, *kind);
        }
    }

    #[test]
    fn every_band_plays_every_kind_of_music_and_nobody_is_left_out() {
        let book = book();
        for (i, ready) in BANDS.iter().enumerate() {
            for m in MUSIC {
                let mut j = Jam { seed: i as u32 * 31 + 5, ..Jam::default() };
                j.call(i);
                j.music = m.name.into();
                let t = arrange(&j, &book).unwrap();
                assert_eq!(t.whose, (0..j.band.len()).collect::<Vec<_>>());
                for (p, of) in t.song.parts.iter().zip(&j.band) {
                    let w = who(&of.who).unwrap();
                    assert!(p.notes.len() >= 2, "{} has {} notes in {} of {}", p.name, p.notes.len(), m.name, ready.0);
                    let can = |n: &Note| (w.low..=w.high).contains(&n.pitch) && n.end > n.start && n.start >= 0.0;
                    assert!(p.notes.iter().all(can), "{} can't play that", p.name);
                }
            }
        }
    }

    #[test]
    fn the_same_seed_is_the_same_piece_and_the_keys_do_what_they_say() {
        let book = book();
        let notes = |j: &Jam| arrange(j, &book).unwrap().song.parts.iter().map(|p| p.notes.clone()).collect::<Vec<_>>();
        let mut j = Jam::default();
        let was = notes(&j);
        assert!(was == notes(&j));
        j.seed += 1;
        assert!(was != notes(&j));
        // Many more people, and three with the same thing have names of their own.
        for i in 0..21 {
            j.join(&WHO[(i * 5) % WHO.len()]);
        }
        (0..3).for_each(|_| j.join(who("TRUMPET").unwrap()));
        let names: std::collections::BTreeSet<_> = j.names().into_iter().collect();
        assert_eq!((names.len(), notes(&j).len()), (j.band.len(), j.band.len()));
        // Whoever is muted is there, silent.
        j.band[1].quiet = true;
        assert!(notes(&j)[1].is_empty());
        (j.bpm, j.rounds) = (Some(60.0), 1);
        let short = arrange(&j, &book).unwrap();
        assert!((short.bpm - 60.0).abs() < 0.01 && short.song.beats.len() < 80);
        j.band.iter_mut().for_each(|m| m.quiet = true);
        assert!(arrange(&j, &book).is_err());
    }

    #[test]
    fn a_written_song_is_played_as_written_and_its_chorus_comes_back() {
        let book = book();
        for seed in 0..40 {
            let w = crate::write::Want { style: "pop, violin".into(), wild: (seed % 11) as u8, seed, ..Default::default() };
            let mut j = crate::write::song(&w);
            let t = arrange(&j, &book).unwrap();
            assert_eq!(t.song.title, j.title);
            assert_eq!(t.parts.len(), j.form.len() + 1);
            // The loudest part is loudest on the record as well, and nothing jumps.
            let mut all = vec![[1.0f32; 2]; (t.parts[t.parts.len() - 1].1 + 3.0) as usize * crate::audio::RATE as usize];
            t.ride(&mut all);
            assert!(all.iter().all(|f| (0.4..1.2).contains(&f[0])) && all.windows(2).all(|w| (w[0][0] - w[1][0]).abs() < 0.001));
            for (p, m) in t.song.parts.iter().zip(&j.band) {
                let w = who(&m.who).unwrap();
                assert!(!p.notes.is_empty() && p.notes.iter().all(|n| (w.low..=w.high).contains(&n.pitch)), "{} in seed {seed}", p.name);
            }
            // One chord to a bar: on the first beat the bass has its root, or its fifth when the chord goes on.
            j.band.retain(|m| m.role == Role::Low);
            j.form.iter_mut().for_each(|p| p.lift = 0);
            let t = arrange(&j, &book).unwrap();
            let beat = 60.0 / t.bpm;
            for n in t.song.parts[0].notes.iter().filter(|n| (n.start / beat).rem_euclid(4.0) < 0.05) {
                let at = n.start / beat;
                let Some(k) = t.parts[..j.form.len()].iter().rposition(|p| p.1 / beat <= at + 0.05) else { continue };
                if at >= t.parts[j.form.len()].1 / beat - 0.05 {
                    continue;
                }
                let bar = ((at - t.parts[k].1 / beat + 0.05) / 4.0) as usize;
                let (all, root) = (&j.own[j.form[k].tune].chords, j.own[j.form[k].tune].chords[bar].1);
                let goes_on = bar > 0 && all[bar - 1].1 == root;
                assert!(
                    n.pitch % 12 == root || goes_on && tones(&all[bar].2).contains(&((n.pitch + 144 - root) % 12)),
                    "seed {seed}, part {k}, bar {bar}"
                );
            }
        }
    }
}
