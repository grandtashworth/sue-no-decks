//! How notes are glued together. The notes say what is played; this says how: which note grows out
//! of the one before, how a chord is spread, how long the pedal holds, where a tone bends or
//! shakes. That depends on the instrument (`Hand`) and on the style. The same notes in another
//! style are another performance.

use crate::audio::{Frame, RATE};
use crate::pressure::{self, Felt};
use decks_score::Note;
use decks_score::hands::Did;
use std::f32::consts::TAU;
use std::sync::{Arc, LazyLock};

/// What a player can do with a note once it sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Keys,
    Organ,
    Guitar,
    Bass,
    Bowed,
    Wind,
    Pad,
    Synth,
    /// Struck or plucked and left to ring: bells, a harp, a marimba.
    Bell,
}

impl Hand {
    /// What kind of instrument it is, where only the hand is known.
    pub fn kind(self) -> &'static str {
        match self {
            Hand::Keys => "keys",
            Hand::Guitar => "guitar",
            Hand::Bass => "bass",
            Hand::Wind => "wind",
            Hand::Organ | Hand::Bowed | Hand::Pad | Hand::Synth | Hand::Bell => "",
        }
    }

    /// By the kind of instrument and the name of its recordings.
    pub fn of(kind: &str, name: &str) -> Hand {
        let name = name.to_lowercase();
        let has = |l: &[&str]| l.iter().any(|w| name.contains(w));
        match kind {
            "keys"
                if has(&[
                    "glock",
                    "marimba",
                    "xylo",
                    "vibraphone",
                    "kalimba",
                    "mbira",
                    "nyunga",
                    "balafon",
                    "chime",
                    "bell",
                    "glasses",
                    "steel drum",
                    "hang",
                    "timpani",
                    "zither",
                ]) =>
            {
                Hand::Bell
            }
            "organ" if has(&["harmonica"]) => Hand::Wind,
            "organ" => Hand::Organ,
            "guitar" => Hand::Guitar,
            "bass" if has(&["arco", "susvib", "susnv"]) => Hand::Bowed,
            "bass" if has(&["synth", "lately", "cosmonaut", "sfxr", "drum kits"]) => Hand::Synth,
            "bass" => Hand::Bass,
            "strings" if has(&["harp", "pizz"]) => Hand::Bell,
            "strings" => Hand::Bowed,
            "wind" => Hand::Wind,
            "pads" | "voices" => Hand::Pad,
            "synth" => Hand::Synth,
            _ => Hand::Keys,
        }
    }

    /// How far a note can be reached without starting anew, in half notes.
    fn reach(self) -> i32 {
        match self {
            Hand::Wind | Hand::Synth => 12,
            Hand::Bowed => 7,
            Hand::Bass => 5,
            Hand::Guitar => 4,
            _ => 0,
        }
    }

    /// Seconds: the way from one tone to the next, both sounding together, and the start of a
    /// recording that isn't heard then.
    fn joint(self) -> (f32, f32, f32) {
        match self {
            Hand::Wind => (0.03, 0.05, 0.09),
            Hand::Bowed => (0.045, 0.07, 0.12),
            Hand::Synth => (0.06, 0.04, 0.03),
            _ => (0.014, 0.022, 0.02),
        }
    }

    /// Seconds a tone needs to end when it is let go.
    fn release(self, key: i32) -> f32 {
        match self {
            // Dampers take longer to stop the long strings.
            Hand::Keys => (0.36 - key as f32 * 0.002).max(0.1),
            Hand::Bell => 0.9,
            Hand::Pad => 0.6,
            Hand::Bowed => 0.2,
            Hand::Wind => 0.1,
            Hand::Guitar => 0.09,
            Hand::Bass => 0.07,
            Hand::Synth => 0.1,
            Hand::Organ => 0.06,
        }
    }

    fn holds(self) -> bool {
        matches!(self, Hand::Organ | Hand::Bowed | Hand::Wind | Hand::Pad | Hand::Synth)
    }
}

/// A way of playing. Everything from 0 to 1 unless it says so.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub name: &'static str,
    /// The second half of a beat comes late: 1 is a triplet.
    swing: f32,
    /// Milliseconds behind the beat, or ahead of it. And how much that varies.
    lay: f32,
    loose: f32,
    /// How much the beat is leant on. Below 0 it's the notes between the beats.
    lean: f32,
    /// Milliseconds from one note of a chord to the next.
    roll: f32,
    /// How much of its time a note that isn't joined sounds.
    long: f32,
    /// How often a note grows out of the one before, and how slowly it gets there.
    join: f32,
    slide: f32,
    shake: f32,
    /// Coming up to a note from below.
    scoop: f32,
    /// The pedal, or strings left to ring.
    ring: f32,
    /// A quick note just before.
    grace: f32,
    /// The side of the hand on the strings.
    mute: f32,
}

const fn style(name: &'static str, time: [f32; 4], v: [f32; 9]) -> Style {
    let [swing, lay, loose, lean] = time;
    let [roll, long, join, slide, shake, scoop, ring, grace, mute] = v;
    Style { name, swing, lay, loose, lean, roll, long, join, slide, shake, scoop, ring, grace, mute }
}

/// One for each kind of music, in the order of the recipes, and a few that are only ways to play.
/// These are by ear and by the book, not measured.
#[rustfmt::skip]
pub const STYLES: [Style; 28] = [
    //                     swing  lay   loose lean     roll  long  join slide shake scoop ring grace mute
    style("ROCK",          [0.0,   0.0,  7.0,  0.5], [ 9.0, 0.95, 0.45, 0.4, 0.7, 0.30, 0.15, 0.03, 0.30]),
    style("POP",           [0.0,   2.0,  5.0,  0.4], [10.0, 0.92, 0.50, 0.3, 0.5, 0.12, 0.45, 0.04, 0.10]),
    style("METAL",         [0.0,  -3.0,  3.0,  0.7], [ 4.0, 0.88, 0.40, 0.2, 1.0, 0.10, 0.00, 0.00, 0.90]),
    style("PUNK",          [0.0,  -7.0,  8.0,  0.3], [ 7.0, 0.90, 0.15, 0.2, 0.3, 0.05, 0.05, 0.00, 0.35]),
    style("FUNK",          [0.15,  4.0,  4.0, -0.6], [ 5.0, 0.55, 0.40, 0.4, 0.4, 0.30, 0.00, 0.08, 0.60]),
    style("REGGAE",        [0.7,  10.0,  6.0, -0.5], [ 9.0, 0.60, 0.35, 0.5, 0.4, 0.15, 0.00, 0.03, 0.45]),
    style("BLUES",         [1.0,  12.0, 10.0,  0.5], [14.0, 0.90, 0.60, 0.8, 1.0, 0.60, 0.25, 0.30, 0.05]),
    style("COUNTRY",       [0.15,  0.0,  6.0,  0.5], [15.0, 0.85, 0.55, 0.6, 0.5, 0.40, 0.35, 0.20, 0.15]),
    style("FOLK",          [0.0,   3.0, 11.0,  0.5], [20.0, 0.98, 0.50, 0.3, 0.4, 0.12, 0.85, 0.12, 0.00]),
    style("JAZZ",          [0.85, 14.0,  8.0, -0.5], [ 7.0, 0.80, 0.70, 0.5, 0.7, 0.35, 0.15, 0.20, 0.00]),
    style("DARKWAVE",      [0.0,   3.0,  3.0,  0.3], [ 6.0, 0.95, 0.70, 0.6, 0.6, 0.05, 0.60, 0.00, 0.10]),
    style("INDUSTRIAL",    [0.0,   0.0,  1.0,  0.6], [ 2.0, 0.75, 0.30, 0.3, 0.2, 0.05, 0.00, 0.00, 0.70]),
    style("HOUSE",         [0.2,   0.0,  2.0, -0.3], [ 3.0, 0.55, 0.40, 0.4, 0.2, 0.05, 0.05, 0.00, 0.10]),
    style("TECHNO",        [0.0,   0.0,  0.5,  0.3], [ 0.0, 0.50, 0.50, 0.7, 0.1, 0.00, 0.00, 0.00, 0.40]),
    style("HIP HOP",       [0.45, 16.0,  6.0,  0.3], [16.0, 0.90, 0.60, 1.0, 0.4, 0.15, 0.35, 0.08, 0.05]),
    style("SYNTHWAVE",     [0.0,   0.0,  2.0,  0.3], [ 3.0, 0.90, 0.80, 0.8, 0.8, 0.15, 0.25, 0.00, 0.10]),
    style("DRUM AND BASS", [0.1,  -2.0,  2.0,  0.4], [ 4.0, 0.80, 0.80, 1.0, 0.4, 0.05, 0.30, 0.00, 0.10]),
    style("CLASSICAL",     [0.0,   0.0,  9.0,  0.4], [ 8.0, 0.96, 0.85, 0.2, 0.8, 0.00, 0.70, 0.05, 0.00]),
    style("ROMANTIC",      [0.0,  12.0, 22.0,  0.6], [28.0, 1.00, 0.95, 0.7, 1.0, 0.05, 1.00, 0.12, 0.00]),
    style("GOSPEL",        [0.6,   8.0,  9.0, -0.4], [13.0, 0.95, 0.70, 0.6, 0.9, 0.50, 0.50, 0.45, 0.00]),
    style("BOSSA NOVA",    [0.1,   5.0,  6.0, -0.3], [ 8.0, 0.75, 0.65, 0.3, 0.4, 0.10, 0.10, 0.05, 0.10]),
    style("LULLABY",       [0.2,  10.0, 14.0,  0.2], [32.0, 1.00, 0.80, 0.3, 0.3, 0.00, 1.00, 0.06, 0.00]),
    style("DRUNK",         [0.6,  25.0, 38.0, -0.3], [36.0, 0.90, 0.80, 1.0, 1.0, 0.70, 0.60, 0.40, 0.00]),
    // Every note by itself, exactly on time: what a machine does.
    style("BOOM BAP",      [0.55, 20.0,  9.0,  0.5], [12.0, 0.85, 0.50, 0.6, 0.3, 0.10, 0.25, 0.08, 0.10]),
    style("G-FUNK",        [0.3,  12.0,  5.0,  0.4], [14.0, 0.92, 0.85, 1.0, 0.8, 0.25, 0.30, 0.05, 0.05]),
    style("TRAP",          [0.0,   1.0,  1.5,  0.4], [ 3.0, 0.90, 0.40, 0.8, 0.2, 0.00, 0.40, 0.00, 0.05]),
    style("LO-FI",         [0.5,  26.0, 14.0,  0.3], [24.0, 0.95, 0.60, 0.5, 0.5, 0.15, 0.60, 0.15, 0.00]),
    style("STRAIGHT",      [0.0,   0.0,  0.0,  0.0], [ 0.0, 1.00, 0.00, 0.0, 0.0, 0.00, 0.00, 0.00, 0.00]),
];

/// The same style with air between the notes: nothing joined, nothing left to ring.
pub fn apart(s: &'static Style) -> &'static Style {
    static ALL: LazyLock<Vec<Style>> =
        LazyLock::new(|| STYLES.iter().map(|s| Style { long: 0.95, join: 0.0, slide: 0.0, shake: 0.0, ring: 0.0, ..s.clone() }).collect());
    STYLES.iter().position(|o| o.name == s.name).filter(|_| !s.straight()).map_or(s, |i| &ALL[i])
}

/// The same style with every note held until the next, and growing out of the one before.
pub fn joined(s: &'static Style) -> &'static Style {
    static ALL: LazyLock<Vec<Style>> =
        LazyLock::new(|| STYLES.iter().map(|s| Style { long: 1.0, join: 1.0, mute: 0.0, ring: s.ring.max(0.6), ..s.clone() }).collect());
    STYLES.iter().position(|o| o.name == s.name).filter(|_| !s.straight()).map_or(s, |i| &ALL[i])
}

pub fn named(name: &str) -> Option<&'static Style> {
    STYLES.iter().find(|s| s.name.eq_ignore_ascii_case(name.trim()))
}

/// The style for a piece: the one asked for, or else its kind of music's.
pub fn style_for(asked: &str, music: &str) -> &'static Style {
    let kind = crate::recipe::named(music);
    let suits = kind.and_then(|r| named(r.kin.touch));
    named(asked).or_else(|| named(music)).or(suits).or_else(|| named(kind?.family())).unwrap_or(&STYLES[1])
}

/// The next style in the list, or the one before. Empty is as the kind of music has it.
pub fn next(now: &str, up: bool) -> &'static str {
    let n = STYLES.len() + 1;
    let at = STYLES.iter().position(|s| s.name == now).map_or(0, |i| i + 1);
    let at = (at + if up { 1 } else { n - 1 }) % n;
    at.checked_sub(1).map_or("", |i| STYLES[i].name)
}

/// The name in the list, or what there is.
pub fn known(name: &str) -> Result<&'static str, crate::Fault> {
    if name.trim().is_empty() {
        return Ok("");
    }
    let all = || STYLES.iter().map(|s| s.name).collect::<Vec<_>>().join(", ");
    named(name).map(|s| s.name).ok_or_else(|| crate::Fault::deck(format!("There is no way to play called \"{name}\". There are {}", all())))
}

impl Style {
    pub fn straight(&self) -> bool {
        self.name == "STRAIGHT"
    }

    /// Where a beat position goes, in beats.
    fn swung(&self, beat: f32) -> f32 {
        let (whole, part) = (beat.floor(), beat - beat.floor());
        let half = 0.5 + self.swing / 6.0;
        whole + if part < 0.5 { part * 2.0 * half } else { half + (part - 0.5) * 2.0 * (1.0 - half) }
    }

    /// The time in seconds of a drum that was written at `at`, and how hard it is hit.
    pub fn drum(&self, at: f32, loud: f32, bpm: f32, seed: u32) -> (f32, f32) {
        let t = self.swung(at * bpm / 60.0 + 1e-3) * 60.0 / bpm + self.loose * 0.0004 * chance(seed, 1).mul_add(2.0, -1.0);
        (t.max(0.0), loud * (1.0 + self.loose.min(10.0) * 0.012 * (chance(seed, 2) * 2.0 - 1.0)))
    }
}

pub struct How {
    pub style: &'static Style,
    /// Notes that were written on a grid of so many beats a minute. None: people's own timing, that stays.
    pub bpm: Option<f32>,
    /// Swing is in the notes already.
    pub swung: bool,
    /// Quarter notes in a bar.
    pub bar: f32,
    /// Loudness, length and small extra notes are up to the player. If not, the notes come from a
    /// real performance, and only what is between them is ours.
    pub free: bool,
    /// Goes into a distorting amplifier, where everything that rings on turns to mud.
    pub dirty: bool,
    pub seed: u32,
    /// When a string was really struck, if somebody listened. Any other note grew out of the one before.
    pub struck: Option<Vec<f32>>,
    /// Whether this player keeps a hand on the strings, if somebody said so. None: as the style has it.
    pub mutes: Option<bool>,
    /// How hard each note was played in the song, in order of time, and how much of that is wanted.
    pub felt: Option<Vec<Felt>>,
    pub press: f32,
    /// What is written about every note, in the same order. Then the time, the weight and the way over
    /// the strings are in the notes already.
    pub did: Option<Vec<Did>>,
}

/// Everything a person can choose about how notes are played.
#[derive(Clone, Copy, Debug, Default)]
pub struct Way<'a> {
    /// A style, a set of effects and an amount of pressure, each by name. Empty is as it comes.
    pub style: &'a str,
    pub effects: &'a str,
    pub press: &'a str,
    /// What strings are struck with, by a name from `HANDS`. Empty is whatever suits.
    pub hand: &'a str,
}

/// What a string can be struck with, and how an instrument's description says that.
pub const HANDS: [(&str, &str); 5] =
    [("", ""), ("FINGERS", "played with fingers"), ("PICK", "played with a pick"), ("SLAP", "slap"), ("PALM MUTED", "palm muted")];

pub fn next_hand(now: &str, up: bool) -> &'static str {
    let n = HANDS.len();
    let at = HANDS.iter().position(|h| h.0 == now).unwrap_or(0);
    HANDS[(at + if up { 1 } else { n - 1 }) % n].0
}

/// What a note is played from, where somebody recorded that.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Take {
    Long,
    /// Stopped at once: a hand on the strings, a bow that bounces.
    Short,
    /// Hardly a note, only the touch of it.
    Ghost,
    /// Pulled off the neck by a finger, so that it snaps back.
    Pop,
}

impl<'a> From<(&'a str, &'a str)> for Way<'a> {
    fn from((style, effects): (&'a str, &'a str)) -> Way<'a> {
        Way { style, effects, ..Way::default() }
    }
}

/// One note as a hand plays it. Times in seconds, pitch in half notes.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub at: f32,
    pub end: f32,
    /// How long it takes to stop after that.
    pub off: f32,
    pub key: i32,
    pub loud: f32,
    /// How much brighter than with the usual touch, in dB. None: as its loudness makes it.
    pub tone: Option<f32>,
    /// How much more of a snap at the start, in dB.
    pub snap: f32,
    /// Pushed out of tune by a hard hand, in half notes, and back within a moment.
    pub push: f32,
    /// Starts this far from its pitch, and gets there in `glide`.
    pub from: f32,
    pub glide: f32,
    /// Where the next note takes it while the two are joined, and how fast. They bend together, so
    /// their waves stay in step.
    pub to: f32,
    pub way: f32,
    /// Drops away at the end.
    pub fall: f32,
    /// How far it shakes, and how often a second.
    pub shake: f32,
    pub rate: f32,
    /// Grows out of the stroke before it.
    pub tied: bool,
    pub short: bool,
    pub mute: bool,
    pub ghost: bool,
    pub pop: bool,
    /// How much sooner it dies than it would by itself, in dB a second: the other hand lets go of it.
    pub dies: f32,
    /// Where the string is pulled to: seconds from the start, and half notes. It stays at the last.
    pub path: Vec<(f32, f32)>,
    /// It comes up out of nothing.
    pub swell: bool,
}

/// Luck that is the same every time: from 0 to 1.
fn chance(seed: u32, n: usize) -> f32 {
    let mut x = (u64::from(seed) << 32 | n as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((x ^ (x >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// Together closer than this is a chord.
const CHORD: f32 = 0.03;

/// Read the notes as a musician would, and decide how each is played.
pub fn plan(notes: &[Note], hand: Hand, how: &How) -> Vec<Stroke> {
    let s = how.style;
    let stroke = |n: &Note| Stroke {
        at: n.start.max(0.0),
        end: n.end.max(n.start + 0.05),
        off: 1.0 / 12.0,
        key: n.pitch.into(),
        loud: n.loud,
        tone: None,
        snap: 0.0,
        push: 0.0,
        from: 0.0,
        glide: 0.0,
        to: 0.0,
        way: 0.0,
        fall: 0.0,
        shake: 0.0,
        rate: 5.0,
        tied: false,
        short: false,
        mute: false,
        ghost: false,
        pop: false,
        dies: 0.0,
        path: vec![],
        swell: false,
    };
    if let Some(did) = how.did.as_ref().filter(|d| d.len() == notes.len()) {
        return written(notes.iter().map(stroke).collect(), did, hand, how);
    }
    let mut notes = notes.to_vec();
    notes.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
    // What the hand did in the song goes with the note, whatever happens to its time.
    let felt = |t: f32| how.felt.as_ref().and_then(|f| pressure::at(f, t)).map(|f| pressure::scaled(f, how.press));
    let stroke = |n: &Note| {
        let mut s = stroke(n);
        if let Some(f) = felt(n.start) {
            (s.loud, s.tone, s.snap, s.mute, s.dies) = (f.hard, f.tone, f.snap, f.muted, f.dies);
        } else if how.press == 0.0 {
            s.loud = pressure::USUAL;
        }
        s
    };
    let known = how.felt.is_some() || how.press == 0.0;
    let shape = how.free && !known;
    if s.straight() {
        return notes.iter().map(stroke).collect();
    }
    let luck = |i: usize, what: usize| chance(how.seed, i * 16 + what);

    // Chords, and the place each has in the bar.
    let mut chords: Vec<(Vec<Stroke>, f32)> = Vec::new();
    let mut first = f32::NEG_INFINITY;
    for n in &notes {
        if n.start - first >= CHORD {
            first = n.start;
            chords.push((Vec::new(), how.bpm.map_or(-1.0, |b| n.start * b / 60.0)));
        }
        if let Some(c) = chords.last_mut() {
            c.0.push(stroke(n));
        }
    }

    // Time and weight.
    for (i, (c, beat)) in chords.iter_mut().enumerate() {
        if let Some(bpm) = how.bpm {
            let swing = |t: f32| if how.swung { t } else { s.swung(t * bpm / 60.0 + 1e-3) * 60.0 / bpm };
            let late = (s.lay + s.loose * (luck(i, 0) * 2.0 - 1.0)) / 1000.0;
            for n in c.iter_mut() {
                (n.at, n.end) = ((swing(n.at) + late).max(0.0), swing(n.end) + late);
            }
        }
        if how.free {
            let part = (*beat + 0.02).rem_euclid(1.0);
            let on = if *beat < 0.0 {
                0.0
            } else if part < 0.06 {
                if (*beat + 0.02).rem_euclid(how.bar) < 0.06 { 1.0 } else { 0.5 }
            } else if (part - 0.5).abs() < 0.2 {
                -0.5
            } else {
                -0.8
            };
            let on = if known { 0.0 } else { on };
            let wander = if known { 0.0 } else { 1.0 } * (luck(i, 1) * 2.0 - 1.0) * s.loose.min(12.0) * 0.008;
            let many = c.len();
            for (k, n) in c.iter_mut().enumerate() {
                n.loud *= 1.0 + 0.22 * s.lean * on + wander;
                // The tune is on top, the ground below, and the rest stays behind them.
                if many > 2 && matches!(hand, Hand::Keys | Hand::Guitar | Hand::Bell) {
                    n.loud *= if k + 1 == many {
                        1.08
                    } else if k == 0 {
                        0.94
                    } else {
                        0.8 + 0.06 * luck(i, 8 + k % 6)
                    };
                }
            }
        }
    }
    if shape {
        phrase(&mut chords);
    }
    if shape && how.press != 1.0 {
        for n in chords.iter_mut().flat_map(|c| &mut c.0) {
            n.loud = (pressure::USUAL + (n.loud - pressure::USUAL) * how.press).clamp(0.1, 1.0);
        }
    }

    ring(&mut chords, hand, how);

    // A chord held into the next keeps the fingers that both have.
    if how.free && s.join >= 0.5 && matches!(hand, Hand::Organ | Hand::Pad) {
        for i in (1..chords.len()).rev() {
            let (before, now) = chords.split_at_mut(i);
            let Some(before) = before.last_mut() else { break };
            now[0].0.retain(|n| {
                let held = before.0.iter_mut().find(|p| p.key == n.key && (n.at - p.end).abs() < 0.09);
                held.map(|p| p.end = n.end).is_none()
            });
        }
        chords.retain(|c| !c.0.is_empty());
    }

    // A hand crosses the strings, or the fingers don't come down as one.
    let starts: Vec<f32> = chords.iter().map(|c| c.0[0].at).collect();
    for (i, (c, _)) in chords.iter_mut().enumerate() {
        let many = c.len();
        if many < 2 || !matches!(hand, Hand::Keys | Hand::Guitar | Hand::Bell) {
            continue;
        }
        let room = starts.get(i + 1).map_or(1.0, |n| n - starts[i]) * 0.25;
        let soft = 1.35 - 0.7 * c[0].loud;
        let step = (s.roll * soft * (0.75 + 0.5 * luck(i, 2)) / 1000.0).min(room / many as f32).min(0.16 / many as f32);
        let up = hand == Hand::Guitar && s.mute < 0.8 && i % 2 == 1;
        // In a real performance the middle of the chord stays where it was.
        let back = if how.free { 0.0 } else { step * 0.5 * (many - 1) as f32 * 0.5 };
        let step = if how.free { step } else { step * 0.5 };
        for (k, n) in c.iter_mut().enumerate() {
            let place = if up { many - 1 - k } else { k };
            n.at = (n.at + step * place as f32 - back).max(0.0);
            n.end = n.end.max(n.at + 0.04);
            if up && how.free && how.press > 0.0 {
                n.loud *= 0.8 + 0.12 * k as f32 / many as f32;
            }
        }
    }

    glue(&mut chords, hand, how);

    let mut out: Vec<Stroke> = Vec::with_capacity(notes.len());
    let tops: Vec<i32> = chords.iter().map(|c| c.0[0].key).collect();
    for (i, (c, _)) in chords.into_iter().enumerate() {
        let alone = c.len() == 1;
        for (k, mut n) in c.into_iter().enumerate() {
            let long = n.end - n.at;
            // Quick notes are played shorter and harder, which was recorded for many instruments.
            let quick = if matches!(hand, Hand::Bowed | Hand::Wind) { 0.15 } else { 0.13 };
            let strings = matches!(hand, Hand::Guitar | Hand::Bass);
            // A hand that was heard on the strings needs no luck.
            let heard = how.felt.is_some().then_some(n.mute);
            n.mute = strings && long < 0.3 && n.key < 57 && how.mutes.or(heard).unwrap_or(luck(i, 5) < s.mute && (how.free || s.mute > 0.5));
            // Hardly more than the touch of a finger, between the others.
            n.ghost = n.mute && n.loud < 0.35;
            // The song says which one snapped. Without one, it's the octave above the thumb.
            let jump = i > 0 && n.key - tops[i - 1] >= 7;
            n.pop = hand == Hand::Bass
                && !n.mute
                && if how.felt.is_some() { n.snap > 2.5 && n.tone.unwrap_or(0.0) > 2.0 || jump && n.loud > 0.7 } else { jump };
            // The short recordings of strings are muted ones.
            n.short = !n.tied && (n.mute || long < quick && !(strings && how.mutes == Some(false)));
            let depth = match hand {
                Hand::Guitar => 0.35,
                Hand::Bowed => 0.22,
                Hand::Wind => 0.2,
                Hand::Synth => 0.14,
                Hand::Bass => 0.1,
                _ => 0.0,
            };
            // A string that is hit hard is stretched, and sounds sharp until it calms down. The fingers
            // of the other hand press harder too. By the book, not measured.
            if strings && how.press > 0.0 {
                let hard = (n.loud - pressure::USUAL) * how.press.min(1.5);
                n.push = hard.max(0.0) * if hand == Hand::Bass { 0.35 } else { 0.25 } * ((64 - n.key) as f32 / 24.0).clamp(0.3, 1.0);
            }
            if alone && long > 0.42 {
                n.shake = depth * s.shake * (0.7 + 0.6 * luck(i, 3));
                n.rate = 4.7 + 1.1 * luck(i, 4);
            }
            // Pressed a moment too early, next to the right key.
            let crushes = matches!(hand, Hand::Keys | Hand::Bell | Hand::Organ);
            if how.free && crushes && k == 0 && n.at > 0.08 && long > 0.2 && luck(i, 6) < s.grace {
                let start = n.at - 0.055;
                out.push(Stroke { at: start, end: n.at + 0.005, off: 0.04, key: n.key - 1, loud: n.loud * 0.6, shake: 0.0, ..n.clone() });
            }
            out.push(n);
        }
    }
    carry(&mut out, hand, how);
    out
}

/// How loud everything is within a line, as somebody breathes it.
fn phrase(chords: &mut [(Vec<Stroke>, f32)]) {
    // A phrase leans towards its longest note and lets go before the next breath: nobody plays
    // sixteen notes with the same hand.
    let mut from = 0;
    for i in 1..=chords.len() {
        let ends = |c: &[Stroke]| c.iter().map(|n| n.end).fold(0f32, f32::max);
        let breath = i == chords.len() || chords[i].0[0].at - ends(&chords[i - 1].0) > 0.18 || i - from >= 16;
        if !breath {
            continue;
        }
        let part = &mut chords[from..i];
        if part.len() > 3 {
            let long = |c: &[Stroke]| ends(c) - c[0].at;
            let last = part.len() - 1;
            let top = (1..part.len())
                .max_by(|a, b| (long(&part[*a].0) + *a as f32 * 0.01).total_cmp(&(long(&part[*b].0) + *b as f32 * 0.01)))
                .unwrap_or(last);
            for (k, (c, _)) in part.iter_mut().enumerate() {
                let near = if k <= top { k as f32 / top as f32 } else { 1.0 - (k - top) as f32 / (last - top + 1) as f32 };
                c.iter_mut().for_each(|n| n.loud *= 0.86 + 0.24 * near);
            }
        }
        from = i;
    }
    // A line that climbs gets louder, and lets go on the way down.
    let tops: Vec<f32> = chords.iter().map(|c| c.0.last().map_or(0.0, |n| n.key as f32)).collect();
    for (i, (c, _)) in chords.iter_mut().enumerate() {
        let near = &tops[i.saturating_sub(4)..(i + 5).min(tops.len())];
        let by = (tops[i] - near.iter().sum::<f32>() / near.len() as f32).clamp(-8.0, 8.0) * 0.012;
        c.iter_mut().for_each(|n| n.loud = (n.loud * (1.0 + by)).clamp(0.05, 1.0));
    }
}

/// Notes somebody wrote down with everything the hands do. Nothing is guessed that is written, and what
/// nobody writes is added: how a line breathes, and how a long note is held.
fn written(notes: Vec<Stroke>, did: &[Did], hand: Hand, how: &How) -> Vec<Stroke> {
    let luck = |i: usize, what: usize| chance(how.seed ^ 0x2F, i * 16 + what);
    let strings = matches!(hand, Hand::Guitar | Hand::Bass);
    let (_, both, _) = hand.joint();
    let mut chords: Vec<(Vec<Stroke>, f32)> = Vec::new();
    let mut first = f32::NEG_INFINITY;
    for n in notes {
        if n.at - first >= CHORD {
            first = n.at;
            chords.push((Vec::new(), -1.0));
        }
        if let Some(c) = chords.last_mut() {
            c.0.push(n);
        }
    }
    phrase(&mut chords);
    if matches!(hand, Hand::Keys | Hand::Bell) && !how.style.straight() {
        ring(&mut chords, hand, how);
    }
    let many: Vec<usize> = chords.iter().flat_map(|c| std::iter::repeat_n(c.0.len(), c.0.len())).collect();
    let mut out: Vec<Stroke> = Vec::with_capacity(did.len());
    for (i, (mut n, d)) in chords.into_iter().flat_map(|c| c.0).zip(did).enumerate() {
        let long = n.end - n.at;
        n.loud = (pressure::USUAL + (n.loud - pressure::USUAL) * how.press).clamp(0.05, 1.0);
        n.off = hand.release(n.key);
        n.path.clone_from(&d.path);
        n.swell = d.swell;
        (n.mute, n.ghost) = (d.muted || d.dead, d.dead);
        n.pop = d.popped && hand == Hand::Bass;
        if strings {
            // By the book: a hard hand pulls a string sharp for a moment.
            let hard = (n.loud - pressure::USUAL) * how.press.min(1.5);
            n.push = hard.max(0.0) * if hand == Hand::Bass { 0.35 } else { 0.25 } * ((64 - n.key) as f32 / 24.0).clamp(0.3, 1.0);
        }
        if d.pure {
            n.tone = Some(-7.0);
        }
        let step = out.last().map_or(0, |p: &Stroke| n.key - p.key);
        if let (Some(way), Some(p)) = (d.grown, out.last_mut().filter(|p| p.at < n.at - 0.03 && (p.end - n.at).abs() < 0.07 && step.abs() <= 12)) {
            // The string was somewhere else when the finger came down: bent, or on its way.
            let was = p.path.last().map_or(0.0, |x| x.1);
            (n.tied, n.from, n.glide) = (true, was - step as f32, way);
            (p.end, p.off, p.to, p.way) = (n.at, both, step as f32 - was, way);
        } else if d.grown.is_some() {
            // Its string is lost among others that ring, but a finger still isn't a pick.
            n.loud *= 0.75;
            n.snap = -4.0;
        } else if !strings && many[i] == 1 && matches!(hand, Hand::Wind | Hand::Bowed) {
            // One breath, or one bow, for notes that follow each other.
            if let Some(p) = out.last_mut().filter(|p| (p.end - n.at).abs() < 0.03 && p.at < n.at - 0.09 && step != 0 && step.abs() <= hand.reach())
                && luck(i, 0) < 0.65
            {
                let way = hand.joint().0;
                (n.tied, n.from, n.glide) = (true, -step as f32, way);
                (p.end, p.off, p.to, p.way) = (n.at, both, step as f32, way);
            }
        }
        let quick = !strings && matches!(hand, Hand::Bowed | Hand::Wind) && long < 0.16;
        n.short = !n.tied && (n.mute || quick);
        n.rate = 4.9 + 0.9 * luck(i, 4);
        let bent = n.path.iter().any(|p| p.1 != 0.0);
        n.shake = match (d.shake, hand) {
            (Some(s), _) => s,
            // Whoever holds a long note alone shakes it, a little.
            (None, Hand::Guitar) if many[i] == 1 && long > 0.55 && !bent && !d.pure => 0.16 + 0.14 * luck(i, 3),
            (None, Hand::Bowed | Hand::Wind) if many[i] <= 2 && long > 0.45 => 0.12 + 0.12 * luck(i, 3),
            _ => 0.0,
        };
        out.push(n);
    }
    carry(&mut out, hand, how);
    out
}

/// A finger stays down until the next note needs it. Where none comes soon, the string fades instead of
/// stopping: silence right after a note is what a machine leaves.
fn carry(notes: &mut [Stroke], hand: Hand, how: &How) {
    let (soon, fade) = match hand {
        Hand::Guitar => (0.45, 0.4),
        Hand::Bass => (0.25, 0.22),
        _ => return,
    };
    for i in 0..notes.len() {
        let (now, later) = notes.split_at_mut(i + 1);
        let Some(n) = now.last_mut() else { return };
        // What the hand stopped on purpose stays short, and what grows into the next note is joined already.
        if n.mute || n.ghost || n.short || n.pop || n.way > 0.0 {
            continue;
        }
        // The first that comes after it, and not the rest of its own chord.
        let near = later.iter().take_while(|l| l.at < n.end + 8.0);
        let next = near.clone().filter(|l| l.at > n.at + CHORD * 2.0 && l.at > n.end - 0.06).map(|l| l.at).reduce(f32::min);
        let again = near.filter(|l| l.key == n.key && l.at > n.at + 0.03).map(|l| l.at).reduce(f32::min);
        // A stab is short because somebody wanted it so. It still isn't cut with a knife.
        let stab = n.end - n.at < 0.2;
        match next.map(|t| (t, t - n.end)) {
            Some((t, gap)) if gap < soon && !stab => {
                n.end = n.end.max(t + 0.01);
                // Into a distorting amplifier two notes at once are mud.
                n.off = n.off.max(if how.dirty { 0.1 } else { 0.16 });
            }
            _ => n.off = n.off.max(if stab { 0.14 } else { fade }),
        }
        // A string can only sound once.
        if let Some(t) = again {
            n.end = n.end.min(t).max(n.at + 0.03);
            n.off = n.off.min((t - n.end).max(0.05));
        }
    }
}

/// How long each note rings: the pedal of a piano, or a string nobody stops.
fn ring(chords: &mut [(Vec<Stroke>, f32)], hand: Hand, how: &How) {
    let s = how.style;
    let rings = matches!(hand, Hand::Keys | Hand::Guitar | Hand::Bell) && !how.dirty;
    let ahead: Vec<(f32, Vec<i32>)> = chords.iter().map(|c| (c.0[0].at, c.0.iter().map(|n| n.key).collect())).collect();
    for (i, (c, _)) in chords.iter_mut().enumerate() {
        let low = c.iter().map(|n| n.key).min().unwrap_or(0);
        for n in c.iter_mut() {
            n.off = hand.release(n.key);
            let again = ahead[i + 1..].iter().take_while(|a| a.0 < n.end + 8.0).find(|a| a.1.contains(&n.key)).map(|a| a.0);
            // What would sound wrong with it lifts the pedal, and so does another bass note.
            let clash = |k: &i32| matches!((k - n.key).rem_euclid(12), 1 | 11) || (k - n.key).abs() == 2 || (*k < 53 && *k < low);
            let wrong = ahead[i + 1..].iter().take_while(|a| a.0 < n.at + 8.0).find(|a| a.1.iter().any(clash)).map(|a| a.0);
            if rings && how.free && s.ring > 0.1 {
                let most = n.at + 6.0 * s.ring;
                // It lifts just after the new chord is down, so there is no hole.
                n.end = n.end.max(wrong.map_or(most, |w| (w + 0.04).min(most)));
            } else if rings && !how.free {
                // A short hole in what was heard is the end of a decay, not a hand lifted.
                if let Some(next) = ahead.get(i + 1).map(|a| a.0).filter(|t| *t > n.end && *t - n.end < 0.2) {
                    n.end = next + 0.01;
                }
            } else if how.free && !matches!(hand, Hand::Organ | Hand::Pad) {
                n.end = n.at + (n.end - n.at) * s.long;
            }
            // A string can only sound once.
            if let Some(t) = again.filter(|t| *t < n.end) {
                n.end = t.max(n.at + 0.03);
                n.off = n.off.min(0.05);
            }
        }
    }
}

/// Join single notes into lines.
fn glue(chords: &mut [(Vec<Stroke>, f32)], hand: Hand, how: &How) {
    let s = how.style;
    let luck = |i: usize, what: usize| chance(how.seed ^ 0x51, i * 16 + what);
    let (way, both, _) = hand.joint();
    let mut run = 0;
    let most = match hand {
        // A plucked string has only so much in it.
        Hand::Guitar | Hand::Bass => 2,
        Hand::Bowed | Hand::Wind => 5,
        _ => 99,
    };
    for i in 0..chords.len() {
        let (before, now) = chords.split_at_mut(i);
        let last = now.get(1).is_none_or(|c| c.0[0].at > now[0].0[0].end + 0.25);
        let [n] = now[0].0.as_mut_slice() else {
            run = 0;
            continue;
        };
        let long = n.end - n.at;
        if let Some((p, _)) = before.last_mut()
            && let [p] = p.as_mut_slice()
        {
            let step = n.key - p.key;
            let gap = n.at - p.end;
            let near = gap < if how.free { 0.07 + 0.12 * s.join } else { 0.07 };
            // A note that is louder than the one before was started anew.
            let soft = match &how.struck {
                Some(all) => !all.iter().any(|t| (t - n.at).abs() < 0.04),
                None => n.loud <= p.loud + if how.free { 0.25 } else { 0.1 },
            };
            let wants = if how.struck.is_some() {
                1.0
            } else if how.free || !matches!(hand, Hand::Bowed | Hand::Wind) {
                s.join
            } else {
                s.join.max(0.6)
            };
            if step != 0 && step.abs() <= hand.reach() && near && soft && n.at - p.at > 0.07 && run < most && luck(i, 0) < wants {
                let plucked = matches!(hand, Hand::Guitar | Hand::Bass);
                // In a written part nobody with valves or keys slides over half an octave.
                let far = !how.free && hand == Hand::Wind && step.abs() > 4;
                let slides = luck(i, 1) < s.slide * if how.free { 0.6 } else { 0.25 } && long > 0.16 && !far;
                let mut glide = way * (0.7 + 0.6 * s.slide);
                if slides {
                    glide = (0.05 + 0.02 * step.abs() as f32 + 0.05 * s.slide).min(long * 0.5);
                } else if plucked && step.abs() > 2 || far {
                    glide = 0.045;
                }
                (n.tied, n.from, n.glide) = (true, -step as f32, glide);
                p.end = n.at;
                p.off = both;
                (p.to, p.way) = (step as f32, glide);
                p.fall = 0.0;
                run += 1;
                continue;
            }
        }
        run = 0;
        if !how.free || !matches!(hand, Hand::Guitar | Hand::Bass | Hand::Wind | Hand::Bowed | Hand::Synth) {
            continue;
        }
        if long > 0.22 && luck(i, 2) < s.scoop {
            n.from = if luck(i, 3) < 0.6 || hand == Hand::Bowed { -1.0 } else { -2.0 };
            n.glide = (0.07 + 0.09 * luck(i, 4)).min(long * 0.4);
        }
        if last && long > 0.35 && matches!(hand, Hand::Guitar | Hand::Wind | Hand::Bass) && luck(i, 5) < s.scoop * 0.6 {
            n.fall = -(1.5 + 2.5 * luck(i, 6));
        }
    }
}

/// A recording to play from, at the right pitch.
#[derive(Clone)]
pub struct Sound {
    pub wave: Arc<Vec<Frame>>,
    /// How hard it was played when it was recorded, as a loudness. What is asked beyond that is made.
    pub hard: f32,
    /// The player shook it already.
    pub shakes: bool,
    /// It is short by itself.
    pub short: bool,
}

pub trait Sounds {
    fn get(&mut self, key: i32, loud: f32, take: Take) -> Option<Sound>;
}

/// Between the frames of a recording, a curve through four of them.
fn read(w: &[Frame], x: f64) -> Frame {
    let k = x as usize;
    let t = (x - k as f64) as f32;
    let at = |i: usize| w.get(i).copied().unwrap_or([0.0; 2]);
    if t == 0.0 {
        return at(k);
    }
    let (a, b, c, d) = (at(k.saturating_sub(1)), at(k), at(k + 1), at(k + 2));
    std::array::from_fn(|i| {
        let (m, n) = ((c[i] - a[i]) * 0.5, (d[i] - b[i]) * 0.5);
        let e = b[i] - c[i];
        b[i] + t * (m + t * (-3.0 * e - 2.0 * m - n + t * (2.0 * e + m + n)))
    })
}

fn level(w: &[Frame]) -> f32 {
    (w.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>() / w.len().max(1) as f32).sqrt()
}

/// How far to move into `new` so that its waves run along with those of `old`. Two tones that are
/// laid over each other anyhow cancel in part, and that hole is what a splice sounds like.
fn align(old: &[Frame], new: &[Frame], from: usize, rate: f64, period: f32) -> usize {
    let many = (period.ceil() as usize).clamp(8, 1600);
    let fine = (many / 160).max(1);
    let like = |by: usize| {
        let (mut both, mut own) = (0f32, 1e-9f32);
        for (i, o) in old.iter().enumerate().step_by(3) {
            let f = read(new, (from + by) as f64 + i as f64 * rate);
            let (a, b) = (o[0] + o[1], f[0] + f[1]);
            both += a * b;
            own += b * b;
        }
        both / own.sqrt()
    };
    (0..many).step_by(fine).map(|b| (like(b), b)).max_by(|a, b| a.0.total_cmp(&b.0)).map_or(0, |b| b.1)
}

/// A recording that lasts at least `need` frames: from its steady middle it goes round again, joined
/// where the waves match. None if it dies away, as a string does that was plucked.
fn longer(w: &[Frame], need: usize, key: i32) -> Option<Vec<Frame>> {
    const PART: usize = RATE as usize / 20;
    let loud: Vec<f32> = w.chunks(PART).map(level).collect();
    let top = loud.iter().copied().fold(0f32, f32::max);
    // Where it is let go.
    let end = loud.iter().rposition(|l| *l > top * 0.45)? * PART;
    let from = (end * 2 / 5).max(RATE as usize * 3 / 10);
    let lap = RATE as usize / 12;
    if end < from + lap * 3 || level(&w[end - lap..end]) < 0.5 * level(&w[from..from + lap]) {
        return None;
    }
    let mut out = w[..end].to_vec();
    let from = from + align(&w[end - lap..end - lap + 1200], w, from, 1.0, RATE as f32 / hz(key));
    let same = (level(&w[end - lap..end]) / level(&w[from..from + lap]).max(1e-6)).min(1.0);
    let once = end.checked_sub(from + lap).filter(|n| *n > lap)?;
    let mut g = 1.0;
    while out.len() < need {
        let at = out.len() - lap;
        g *= same.max(0.93);
        for i in 0..lap {
            let k = i as f32 / lap as f32;
            for s in 0..2 {
                out[at + i][s] = out[at + i][s] * (1.0 - k) + w[from + i][s] * g * k;
            }
        }
        out.extend(w[from + lap..from + lap + once].iter().map(|f| [f[0] * g, f[1] * g]));
    }
    Some(out)
}

fn hz(key: i32) -> f32 {
    440.0 * 2f32.powf((key - 69) as f32 / 12.0)
}

/// Frames between two looks at the pitch.
const STEP: usize = 16;

/// The stroke before, for the one that grows out of it.
struct Before {
    wave: Arc<Vec<Frame>>,
    /// Where in the recording it was, every few frames.
    path: Vec<f64>,
    at: usize,
    gain: f32,
}

/// Play the strokes. `late` moves one by so many frames, `gain` turns loudness into strength.
/// `kind` is what it is, to know how much brighter it gets when it's played harder.
pub fn play(
    strokes: &[Stroke],
    (hand, kind): (Hand, &str),
    from: &mut impl Sounds,
    late: impl Fn(usize) -> usize,
    gain: impl Fn(f32) -> f32,
    out: &mut Vec<Frame>,
) {
    let rate = RATE as f32;
    let (_, both, skip) = hand.joint();
    let mut before: Option<Before> = None;
    for (i, s) in strokes.iter().enumerate() {
        let take = match s {
            Stroke { ghost: true, .. } => Take::Ghost,
            Stroke { short: true, .. } => Take::Short,
            Stroke { pop: true, .. } => Take::Pop,
            _ => Take::Long,
        };
        let Some(sound) = from.get(s.key, s.loud, take) else {
            before = None;
            continue;
        };
        let at = (s.at * rate) as usize + late(i);
        let mut wave = sound.wave;
        let hold = ((s.end - s.at).max(0.02) * rate) as usize;
        let off = ((s.off * rate) as usize).max(48);
        let long = hold + off;
        if hand.holds()
            && !sound.short
            && wave.len() < long + RATE as usize / 5
            && let Some(w) = longer(&wave, long + RATE as usize / 2, s.key)
        {
            wave = Arc::new(w);
        }
        let mut g = gain(s.loud);
        let (mut x, mut start, mut settle) = (0f64, 1.0, 1.0);
        let grown = before.take().filter(|_| s.tied).filter(|b| at > b.at);
        if let Some(b) = &grown {
            let speed = 2f64.powf(f64::from(s.from) / 12.0);
            let k = at - b.at;
            let place = b.path.get(k / STEP).copied().unwrap_or(f64::MAX);
            let step = b.path.get(k / STEP + 1).map_or(1.0, |n| (n - place) / STEP as f64);
            let n = (2.5 * rate / hz(s.key)).clamp(480.0, 2400.0) as usize;
            let old: Vec<Frame> = (0..n).map(|i| read(&b.wave, place + ((k % STEP) + i) as f64 * step)).collect();
            let was = level(&old) * b.gain;
            let base = (skip * rate) as usize;
            if was > 1e-5 && wave.len() > base + n * 3 {
                x = (base + align(&old, &wave, base, speed, rate / hz(s.key))) as f64;
                let is = level(&wave[x as usize..x as usize + n]) * g;
                start = (was / is.max(1e-6)).clamp(0.2, 2.5);
                // A finger that comes down on a sounding string adds little to it.
                settle = if matches!(hand, Hand::Guitar | Hand::Bass) { 0.35 + 0.65 * start.min(1.0) } else { 1.0 };
            }
        }
        // Soft is duller, not only quieter, and hard is brighter. What the recording has of that already
        // isn't done twice.
        let more = pressure::brighter(kind) / 10.0;
        let made = |loud: f32| (pressure::db(loud) - pressure::db(pressure::USUAL)) * more;
        let mut top = pressure::Top::new(pressure::split(hz(s.key)), (s.tone.unwrap_or_else(|| made(s.loud)) - made(sound.hard)).clamp(-14.0, 11.0));
        let snap = 10f32.powf(s.snap / 20.0) - 1.0;
        // A hand on the strings takes the top off at once.
        let mut dull = (s.mute && !sound.short).then_some(900.0).map(|f| (1.0 - (-TAU * f / rate).exp(), [0f32; 2]));
        let wobble = if sound.shakes { 0.0 } else { s.shake };
        let still = wobble == 0.0 && s.from == 0.0 && s.fall == 0.0 && s.to == 0.0 && s.push == 0.0 && s.path.is_empty();
        let mut on_path = 0;
        let mut path = Vec::with_capacity(long / STEP + 2);
        let mut speed = 1f64;
        let need = at + long;
        if out.len() < need {
            out.resize(need, [0.0; 2]);
        }
        let blend = (both * rate) as usize;
        for i in 0..long {
            if i % STEP == 0 {
                path.push(x);
                if !still {
                    let t = i as f32 / rate;
                    let mut p = 0.0;
                    let bend = |t: f32, long: f32| {
                        let k = (t / long.max(1e-4)).clamp(0.0, 1.0);
                        k * k * (3.0 - 2.0 * k)
                    };
                    p += s.from * (1.0 - bend(t, s.glide)) + s.to * bend(t - (s.end - s.at), s.way);
                    p += s.push * (-t / 0.09).exp();
                    while s.path.get(on_path).is_some_and(|x| x.0 <= t) {
                        on_path += 1;
                    }
                    p += match (on_path.checked_sub(1).map(|i| s.path[i]), s.path.get(on_path)) {
                        (Some(a), Some(b)) => a.1 + (b.1 - a.1) * bend(t - a.0, b.0 - a.0),
                        (Some(a), None) => a.1,
                        (None, _) => 0.0,
                    };
                    let begun = ((t - s.glide - 0.22) / 0.35).clamp(0.0, 1.0);
                    if begun > 0.0 && wobble > 0.0 {
                        let turn = (TAU * s.rate * (t - s.glide - 0.22)).sin();
                        // A string can only be pulled up. A bow or a breath goes both ways.
                        p += wobble * begun * if hand == Hand::Guitar { 0.5 - 0.5 * (TAU * s.rate * (t - s.glide - 0.22)).cos() } else { turn };
                    }
                    if s.fall != 0.0 {
                        let k = ((t - (s.end - s.at) + 0.16) / (0.16 + s.off)).clamp(0.0, 1.0);
                        p += s.fall * k * k;
                    }
                    speed = 2f64.powf(f64::from(p) / 12.0);
                }
            }
            if x as usize >= wave.len() {
                break;
            }
            let mut f = read(&wave, x);
            x += speed;
            if let Some(t) = &mut top {
                f = t.run(f);
            }
            if let Some((k, z)) = &mut dull {
                for (v, z) in f.iter_mut().zip(z) {
                    *z += (*v - *z) * *k;
                    *v = *z;
                }
            }
            let mut e = g;
            if snap != 0.0 && i < 6000 {
                // Tied notes have no start of their own.
                e *= 1.0 + if grown.is_some() { 0.0 } else { snap * (-(i as f32) / (0.02 * rate)).exp() };
            }
            if grown.is_some() {
                e *= settle + (start - settle) * (-(i as f32) / (0.12 * rate)).exp();
                e *= ((i + 1) as f32 / blend as f32).min(1.0);
            }
            // A finger that holds a string loosely lets it die early. One that lets go does it at once.
            if s.dies > 0.0 && !sound.short {
                e *= 10f32.powf(-(s.dies * i as f32 / rate).min(24.0) / 20.0);
            }
            if s.swell {
                e *= (i as f32 / (hold as f32 * 0.7)).min(1.0).powf(1.5);
            }
            if s.mute && !sound.short {
                e *= (-(i as f32) / (0.09 * rate)).exp();
            }
            if i > hold {
                let left = (long - i) as f32 / off as f32;
                // Dampers and rooms let go quickly at first. A joint has to add up to one.
                e *= if off > 5000 { left * left } else { left };
            }
            let o = &mut out[at + i];
            *o = [o[0] + f[0] * e, o[1] + f[1] * e];
        }
        if grown.is_some() {
            g *= settle;
        }
        before = Some(Before { wave, path, at, gain: g });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A saw at the right pitch that starts softly and holds, with a phase of its own for each note.
    struct Tone(f32);
    impl Sounds for Tone {
        fn get(&mut self, key: i32, _: f32, _: Take) -> Option<Sound> {
            let wave = (0..(self.0 * RATE as f32) as usize)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    let turn = |k: f32| (TAU * (hz(key) * k * t + key as f32 * 0.37).fract()).sin() / k;
                    [(turn(1.0) + turn(2.0)) * 0.4 * (t / 0.08).min(1.0); 2]
                })
                .collect();
            Some(Sound { wave: Arc::new(wave), hard: pressure::USUAL, shakes: false, short: false })
        }
    }

    fn how(style: &str, free: bool) -> How {
        How {
            style: named(style).unwrap(),
            bpm: free.then_some(120.0),
            swung: false,
            bar: 4.0,
            free,
            dirty: false,
            seed: 5,
            struck: None,
            mutes: None,
            felt: None,
            press: 1.0,
            did: None,
        }
    }

    fn line(keys: &[u8], long: f32) -> Vec<Note> {
        keys.iter().enumerate().map(|(i, k)| Note { start: i as f32 * long, end: (i + 1) as f32 * long - 0.01, pitch: *k, loud: 0.7 }).collect()
    }

    fn sound(notes: &[Note], hand: Hand, h: &How, long: f32) -> Vec<Frame> {
        let mut out = Vec::new();
        play(&plan(notes, hand, h), (hand, hand.kind()), &mut Tone(long), |_| 0, |l| l, &mut out);
        out
    }

    /// The quietest moment between two times, against the middle one.
    fn dip(f: &[Frame], from: f32, to: f32) -> f32 {
        let n = RATE as usize / 100;
        let mut l: Vec<f32> = f[(from * RATE as f32) as usize..(to * RATE as f32) as usize].chunks_exact(n).map(level).collect();
        let low = l.iter().copied().fold(9f32, f32::min);
        l.sort_by(f32::total_cmp);
        low / l[l.len() / 2]
    }

    #[test]
    fn a_line_has_no_holes_where_a_machine_leaves_them() {
        let notes = line(&[69, 71, 72, 74, 72, 71], 0.4);
        let h = How {
            style: named("ROMANTIC").unwrap(),
            bpm: None,
            swung: false,
            bar: 4.0,
            free: false,
            dirty: false,
            seed: 5,
            struck: None,
            mutes: None,
            felt: None,
            press: 1.0,
            did: None,
        };
        assert!(plan(&notes, Hand::Wind, &h).iter().filter(|s| s.tied).count() >= 4);
        let (glued, cut) = (sound(&notes, Hand::Wind, &h, 2.0), sound(&notes, Hand::Wind, &how("STRAIGHT", false), 2.0));
        assert!(dip(&glued, 0.2, 2.2) > 0.6, "{}", dip(&glued, 0.2, 2.2));
        assert!(dip(&cut, 0.2, 2.2) < 0.5, "{}", dip(&cut, 0.2, 2.2));
    }

    #[test]
    fn a_string_is_held_to_the_next_note_or_fades() {
        // Half a second, a hole, another note, and then nothing for long.
        let note = |start: f32, end: f32, pitch: u8| Note { start, end, pitch, loud: 0.7 };
        let notes = [note(0.0, 0.5, 60), note(0.75, 1.25, 67), note(4.0, 4.5, 60)];
        for style in ["POP", "BLUES", "ROCK"] {
            let all = plan(&notes, Hand::Guitar, &how(style, true));
            let at = |k: i32| all.iter().filter(|n| n.key == k).min_by(|a, b| a.at.total_cmp(&b.at)).unwrap();
            assert!(at(60).end >= at(67).at - 0.02, "{style}: a hole of {}", at(67).at - at(60).end);
            assert!(at(67).off >= 0.3 || at(67).end > 2.0, "{style}: cut after {}", at(67).off);
        }
        // The same string again: never twice at once.
        let all = plan(&[note(0.0, 0.5, 60), note(0.7, 1.2, 60)], Hand::Guitar, &how("POP", true));
        assert!(all[0].end + all[0].off <= all[1].at + 0.06);
    }

    #[test]
    fn every_joint_is_as_strong_as_what_it_joins() {
        // Over many pairs of notes, whatever their waves were doing at that moment.
        for (a, b) in [(40u8, 42u8), (52, 55), (60, 61), (64, 60), (69, 81), (76, 74), (50, 49)] {
            let notes = line(&[a, b], 0.63);
            static GLUED: Style = style("GLUED", [0.0; 4], [0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
            let h = How { style: &GLUED, ..how("POP", false) };
            let hand = if (b as i32 - a as i32).abs() > 7 { Hand::Wind } else { Hand::Bowed };
            let f = sound(&notes, hand, &h, 2.0);
            assert!(dip(&f, 0.4, 1.0) > 0.7, "{a} to {b}: {}", dip(&f, 0.4, 1.0));
        }
    }

    #[test]
    fn the_same_notes_in_every_style_are_another_performance() {
        let mut notes = line(&[57, 60, 64, 65, 64, 62, 60, 59], 0.5);
        notes.extend(line(&[45, 40], 2.0));
        for hand in [Hand::Keys, Hand::Guitar, Hand::Wind, Hand::Bass, Hand::Bowed] {
            let all: Vec<_> = STYLES.iter().map(|s| plan(&notes, hand, &how(s.name, true))).collect();
            for (i, a) in all.iter().enumerate() {
                assert!(all[..i].iter().all(|b| a != b), "{hand:?}: {} is like another", STYLES[i].name);
                assert!(a.iter().all(|s| s.end > s.at && s.off > 0.0 && (0.0..=1.0).contains(&s.loud)), "{hand:?} {}", STYLES[i].name);
            }
        }
        assert_eq!(plan(&notes, Hand::Keys, &how("JAZZ", true)), plan(&notes, Hand::Keys, &how("JAZZ", true)));
    }

    #[test]
    fn a_real_performance_keeps_its_time_and_its_loudness() {
        let mut notes = line(&[60, 62, 64, 65, 67, 69], 0.37);
        notes.iter_mut().enumerate().for_each(|(i, n)| n.start += i as f32 * 0.011);
        for s in &STYLES {
            let p = plan(&notes, Hand::Wind, &how(s.name, false));
            assert!(p.iter().zip(&notes).all(|(p, n)| p.at == n.start && p.loud == n.loud), "{}", s.name);
            assert_eq!(p.len(), notes.len(), "nothing is added to {}", s.name);
        }
    }

    #[test]
    fn only_who_is_said_to_mute_the_strings_does() {
        let notes = line(&[40, 40, 43, 40, 45, 40], 0.2);
        let muted = |mutes| plan(&notes, Hand::Guitar, &How { mutes, ..how("METAL", false) }).iter().filter(|s| s.mute || s.short).count();
        assert_eq!((muted(Some(false)), muted(Some(true))), (0, 6));
        assert!(muted(None) > 2);
    }

    #[test]
    fn the_pedal_holds_a_chord_and_lifts_for_the_next() {
        // C, E and G one by one, then an F over F in the bass.
        let notes = line(&[48, 52, 55, 41, 53, 57], 0.5);
        let p = plan(&notes, Hand::Keys, &how("ROMANTIC", true));
        let c = p.iter().find(|s| s.key == 48).unwrap();
        assert!((1.45..1.65).contains(&c.end), "{}", c.end);
    }

    #[test]
    fn the_hand_in_the_song_decides_and_not_luck() {
        let notes = line(&[40, 40, 40, 40], 0.25);
        let felt = notes.iter().enumerate().map(|(i, n)| Felt {
            at: n.start,
            hard: [1.0, 0.3, 0.6, 0.6][i],
            level: 0.0,
            tone: Some([6.0, -6.0, 0.0, 0.0][i]),
            snap: 0.0,
            muted: i == 2,
            dies: 0.0,
        });
        let h = How { felt: Some(felt.collect()), ..how("METAL", true) };
        let p = plan(&notes, Hand::Guitar, &How { bpm: None, ..h });
        assert_eq!(p.iter().map(|s| s.mute).collect::<Vec<_>>(), [false, false, true, false]);
        assert!(p[0].loud > p[2].loud && p[1].loud < p[2].loud && p[0].tone > p[1].tone);
        assert!(p[0].push > 0.0 && p[1].push == 0.0, "only a string that is hit hard goes sharp");
    }

    #[test]
    fn a_short_recording_holds_as_long_as_it_is_asked_to() {
        let long = [Note { start: 0.0, end: 5.0, pitch: 60, loud: 0.8 }];
        let f = sound(&long, Hand::Organ, &how("GOSPEL", false), 1.0);
        assert!(dip(&f, 0.3, 4.9) > 0.7, "{}", dip(&f, 0.3, 4.9));
    }

    #[test]
    fn a_thumb_slaps_and_a_finger_pulls_the_octave() {
        let note = |i: usize, pitch, loud| Note { start: i as f32 * 0.3, end: i as f32 * 0.3 + 0.25, pitch, loud };
        let notes = [note(0, 36, 0.7), note(1, 48, 0.7), note(2, 36, 0.7), note(3, 38, 0.7)];
        let pops: Vec<bool> = plan(&notes, Hand::Bass, &how("FUNK", false)).iter().map(|s| s.pop).collect();
        assert_eq!(pops, [false, true, false, false]);
        assert!(plan(&notes, Hand::Guitar, &how("FUNK", false)).iter().all(|s| !s.pop), "only on a bass");
        // The song says one is hardly touched, and that another is let go of early.
        let felt: Vec<Felt> = notes
            .iter()
            .enumerate()
            .map(|(i, n)| Felt {
                at: n.start,
                hard: if i == 2 { 0.2 } else { 0.6 },
                level: 0.5,
                tone: None,
                snap: 0.0,
                muted: i == 2,
                dies: if i == 3 { 30.0 } else { 0.0 },
            })
            .collect();
        let s = plan(&notes, Hand::Bass, &How { felt: Some(felt), ..how("FUNK", false) });
        assert!(s[2].ghost && !s[0].ghost && !s[3].ghost);
        assert_eq!(s[3].dies, 30.0);
        assert_eq!(next_hand(next_hand("", true), false), "");
    }
}
