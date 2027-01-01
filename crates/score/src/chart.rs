//! Chord charts: the songs of Band-in-a-Box (.SG? without a tune, .MG? with one), read from what is
//! in the files, and an accompaniment of our own for them.
//!
//! How such a file is made was worked out from some four thousand of them. After the title everything
//! is at a fixed place: style, key, speed, a mark for every bar, what kind of chord is on every beat,
//! on which root, and where the chorus begins and ends and how often it goes round. Older files have
//! that as it is, for 64 bars. Later ones are for 255 bars, with every row of zeros written as a zero
//! and how many. The tune is a list of 12 bytes for every note: when, what, how hard and how long, 120
//! to a beat, and it begins two bars before the first, where they count in. What each number of a chord
//! means was found by what is played over it, and by songs everybody knows. Where that left doubt it
//! says so below, and the sound keeps to the tones that are sure.

use crate::{Kind, Note, Part, Song};

/// A chord: its root and its bass from 0 for C, and its place in `KINDS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub root: u8,
    pub bass: u8,
    kind: u8,
}

/// The number in the file, how it is written, and its tones above the root.
const KINDS: [(u8, &str, &[u8]); 56] = [
    (0, "?", &[0, 7]),
    (1, "", &[0, 4, 7]),
    (2, "", &[0, 4, 7]),
    (3, "(b5)", &[0, 4, 6]),
    (4, "+", &[0, 4, 8]),
    (5, "6", &[0, 4, 7, 9]),
    (6, "maj7", &[0, 4, 7, 11]),
    (7, "maj13", &[0, 4, 7, 11, 14, 21]),
    (8, "maj7#11", &[0, 4, 7, 11, 18]),
    (9, "maj13#11", &[0, 4, 7, 11, 18, 21]),
    // A last chord, mostly: a major one with something added.
    (10, "", &[0, 4, 7]),
    (12, "+", &[0, 4, 8]),
    (13, "maj7#5", &[0, 4, 8, 11]),
    (14, "maj9", &[0, 4, 7, 11, 14]),
    (15, "6/9", &[0, 4, 7, 9, 14]),
    (16, "m", &[0, 3, 7]),
    (18, "m(maj7)", &[0, 3, 7, 11]),
    (19, "m7", &[0, 3, 7, 10]),
    (20, "m9", &[0, 3, 7, 10, 14]),
    (21, "m11", &[0, 3, 7, 10, 17]),
    (22, "m13", &[0, 3, 7, 10, 21]),
    (23, "m6", &[0, 3, 7, 9]),
    (24, "m#5", &[0, 3, 8]),
    (25, "m7#5", &[0, 3, 8, 10]),
    (26, "m6/9", &[0, 3, 7, 9, 14]),
    (27, "", &[0, 4, 7]),
    (32, "m7b5", &[0, 3, 6, 10]),
    (33, "dim", &[0, 3, 6, 9]),
    (40, "5", &[0, 7]),
    (56, "7+", &[0, 4, 8, 10]),
    (57, "9+", &[0, 4, 8, 10, 14]),
    (58, "13+", &[0, 4, 8, 10, 21]),
    (64, "7", &[0, 4, 7, 10]),
    (65, "13", &[0, 4, 7, 10, 21]),
    (66, "7b13", &[0, 4, 10, 20]),
    (67, "7#11", &[0, 4, 7, 10, 18]),
    (70, "9", &[0, 4, 7, 10, 14]),
    (73, "9#11", &[0, 4, 10, 14, 18]),
    (74, "13#11", &[0, 4, 10, 18, 21]),
    (76, "7b9", &[0, 4, 7, 10, 13]),
    (77, "13b9", &[0, 4, 7, 10, 13, 21]),
    (79, "7b9#11", &[0, 4, 10, 13, 18]),
    (82, "7#9", &[0, 4, 7, 10, 15]),
    (83, "13#9", &[0, 4, 7, 10, 15, 21]),
    (85, "7#11", &[0, 4, 10, 18]),
    (88, "7b5", &[0, 4, 6, 10]),
    (89, "13b5", &[0, 4, 6, 10, 21]),
    (91, "9b5", &[0, 4, 6, 10, 14]),
    (93, "7b5b9", &[0, 4, 6, 10, 13]),
    (99, "7#5", &[0, 4, 8, 10]),
    (103, "9#5", &[0, 4, 8, 10, 14]),
    (105, "7#5b9", &[0, 4, 8, 10, 13]),
    (109, "7#5#9", &[0, 4, 8, 10, 15]),
    // Something is raised or lowered in these. Only the third and the seventh are sure.
    (113, "7alt", &[0, 4, 10]),
    (128, "7sus", &[0, 5, 7, 10]),
    (177, "sus", &[0, 5, 7]),
];
/// Numbers that are another way to write one of those, or so rare that only that much is sure.
const LIKE: [(u8, u8); 9] = [(84, 113), (94, 113), (95, 113), (96, 113), (129, 128), (134, 128), (140, 128), (169, 128), (184, 177)];

impl Chord {
    fn new(root: u8, kind: u8) -> Option<Chord> {
        // C to B, and then five that are written with a sharp. A bass of its own is added in rows of 18.
        const ROOTS: [u8; 18] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 1, 3, 6, 8, 10, 6];
        let r = root.checked_sub(1)?;
        let (up, root) = (r / 18, ROOTS[usize::from(r % 18)]);
        let kind = LIKE.iter().find(|l| l.0 == kind).map_or(kind, |l| l.1);
        let kind = KINDS.iter().position(|k| k.0 == kind).unwrap_or(0) as u8;
        (up < 12).then_some(Chord { root, bass: (root + up) % 12, kind })
    }

    pub fn tones(&self) -> &'static [u8] {
        KINDS[usize::from(self.kind)].2
    }

    fn up(self, by: i32) -> Chord {
        let to = |n: u8| (i32::from(n) + by).rem_euclid(12) as u8;
        Chord { root: to(self.root), bass: to(self.bass), ..self }
    }
}

const FLATS: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
const SHARPS: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// A note of the tune, in beats from the first bar, as it is played with every time round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sung {
    pub at: f32,
    pub long: f32,
    pub key: u8,
    pub loud: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chart {
    pub title: String,
    /// From 0 for C.
    pub key: u8,
    pub minor: bool,
    pub bpm: f32,
    /// Beats in a bar, 3 or 4.
    pub time: usize,
    /// What is on every beat of every bar. Nothing means the one before goes on.
    pub bars: Vec<[Option<Chord>; 4]>,
    /// Bars where a part begins, and which of the two sounds it has.
    pub marks: Vec<(usize, char)>,
    /// The chorus, from 0, its last bar included.
    pub start: usize,
    pub end: usize,
    pub rounds: usize,
    pub tune: Vec<Sung>,
    pub feel: Feel,
}

/// How the band plays it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Feel {
    #[default]
    Swing,
    Bossa,
    Ballad,
    Straight,
    /// Long chords, a harp and no drums.
    Calm,
}

pub const FEELS: [(Feel, &str); 5] =
    [(Feel::Swing, "SWING"), (Feel::Bossa, "BOSSA"), (Feel::Ballad, "BALLAD"), (Feel::Straight, "STRAIGHT"), (Feel::Calm, "CALM")];

/// Rows of zeros written out again.
fn unpack(b: &[u8], from: usize) -> Vec<u8> {
    let mut out = b[..from].to_vec();
    let mut rest = b[from..].iter();
    while let Some(x) = rest.next() {
        match (x, rest.as_slice().first()) {
            (0, Some(many)) => {
                out.resize(out.len() + usize::from(*many), 0);
                rest.next();
            }
            _ => out.push(*x),
        }
        // All that is wanted is far before this.
        if out.len() > 20_000 {
            break;
        }
    }
    out
}

/// The tune: the first place where notes follow each other all the way to the mark for the end.
fn sung(b: &[u8], from: usize, time: usize) -> Vec<Sung> {
    const LAST: u32 = 0xfffff;
    let word = |i: usize| b.get(i..i + 4).map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]));
    let run = |mut i: usize| -> Option<Vec<Sung>> {
        let (mut out, mut was) = (vec![], 0);
        loop {
            let at = word(i)?;
            if at == LAST {
                return Some(out).filter(|o| o.len() > 1);
            }
            let (what, long) = (b.get(i + 4..i + 8)?, word(i + 8)?);
            if at > LAST || at + 480 < was || what[0] < 128 || what[1] > 127 || what[2] > 127 || long > LAST {
                return None;
            }
            let beat = at as f32 / 120.0 - 2.0 * time as f32;
            if what[0] >> 4 == 9 && what[2] > 0 && beat > -0.5 {
                out.push(Sung { at: beat.max(0.0), long: long as f32 / 120.0, key: what[1], loud: f32::from(what[2]) / 127.0 });
            }
            was = at;
            i += 12;
        }
    };
    (from..b.len().saturating_sub(24)).filter(|i| b[i + 4] >> 4 == 9).find_map(run).unwrap_or_default()
}

/// Read one. `None` if it isn't such a file, or a damaged one.
pub fn read(b: &[u8]) -> Option<Chart> {
    const TITLE: usize = 62;
    let (first, long) = (*b.first()?, usize::from(*b.get(1)?));
    let old = first == 0xbb;
    if !(old || (0x31..=0x49).contains(&first)) || long > TITLE - 2 || b.len() < 2 + long {
        return None;
    }
    let (n, all) = if old { (64, b.to_vec()) } else { (255, unpack(b, 2 + long)) };
    let form = TITLE + 4 + n * 9;
    let head = all.get(TITLE..TITLE + 4)?;
    let form = all.get(form..form + 4)?;
    let (style, key, bpm) = (head[0], head[1].checked_sub(1)?, u16::from_le_bytes([head[2], head[3]]));
    // The seventeen names of the keys, and then the same in minor.
    let (minor, key) = (key >= 17, key % 17);
    let key = if key < 12 { key } else { [1, 3, 6, 8, 10][usize::from(key) - 12] };
    let (start, end, rounds) = (usize::from(form[1]), usize::from(form[2]), usize::from(form[3]));
    if head[1] > 34 || !(20..=500).contains(&bpm) || start < 1 || end < start || end > n {
        return None;
    }
    let at = TITLE + 4;
    let (marks, kinds, roots) = (&all[at..at + n], &all[at + n..at + n * 5], &all[at + n * 5..at + n * 9]);
    let mut bars: Vec<[Option<Chord>; 4]> = (0..n).map(|i| [0, 1, 2, 3].map(|k| Chord::new(roots[i * 4 + k], kinds[i * 4 + k]))).collect();
    // Two bars after the chorus are the end.
    bars.truncate((end + 2).min(n));
    bars.iter().flatten().flatten().next()?;
    let title: String = b[2..2 + long].iter().take_while(|c| **c != 0).map(|c| char::from(*c)).collect();
    let marks =
        marks.iter().take(bars.len()).enumerate().filter_map(|(i, m)| Some((i, *[None, Some('A'), Some('B')].get(usize::from(*m))?.as_ref()?)));
    let band = band(b);
    let mut c = Chart {
        title: title.split_whitespace().collect::<Vec<_>>().join(" "),
        key,
        minor,
        bpm: f32::from(bpm),
        time: 4,
        marks: marks.collect(),
        start: start - 1,
        end: end - 1,
        rounds: rounds.clamp(1, 40),
        feel: feel(style, &band),
        tune: vec![],
        bars,
    };
    let three = Chart { time: 3, tune: if old { vec![] } else { sung(b, 2 + long, 3) }, ..c.clone() };
    c.tune = if old { vec![] } else { sung(b, 2 + long, 4) };
    let fourth = c.bars.iter().any(|b| b[3].is_some());
    let waltz = matches!(style, 8 | 17) || ["WAL", "WLZ", "WZ"].iter().any(|w| band.contains(w));
    // Nothing in the file says it plainly for a style of somebody's own, so the tune has to.
    if waltz || !fourth && three.fits() > c.fits() + 0.04 { Some(three) } else { Some(c) }
}

/// The name of the style in the file, if it has one of its own.
fn band(b: &[u8]) -> String {
    let at = b.windows(4).position(|w| w.eq_ignore_ascii_case(b".STY")).unwrap_or(0);
    b[at.saturating_sub(8)..at].iter().map(|c| char::from(*c).to_ascii_uppercase()).collect()
}

fn feel(style: u8, band: &str) -> Feel {
    let has = |all: &[&str]| all.iter().any(|w| band.contains(w));
    match style {
        _ if has(&["BOS", "SAMB", "LATIN", "BRAZ"]) => Feel::Bossa,
        _ if has(&["BAL", "SLOW"]) => Feel::Ballad,
        _ if has(&["ROK", "ROC", "POP", "C_", "C~", "FUNK", "16"]) => Feel::Straight,
        4 | 5 | 14 | 18 | 19 => Feel::Bossa,
        9 | 22 => Feel::Ballad,
        3 | 7 | 11..=13 | 15 | 16 | 23 | 24 => Feel::Straight,
        _ => Feel::Swing,
    }
}

/// A song of our own, to look at and to try things with.
pub fn sample() -> Chart {
    let row = |all: &[(u8, u8)]| {
        let mut b = [None; 4];
        all.iter().enumerate().for_each(|(i, (root, kind))| b[i * 2] = Chord::new(*root, *kind));
        b
    };
    let verse = [row(&[(11, 6)]), row(&[(8, 19)]), row(&[(1, 20)]), row(&[(6, 65), (6 + 5 * 18, 76)])];
    let bars: Vec<_> = verse.iter().copied().cycle().take(32).chain([row(&[(4, 6), (6, 128)]), row(&[(11, 15)])]).collect();
    let tune = (0..64).map(|i| Sung { at: i as f32 * 2.0, long: 1.5, key: [70, 74, 72, 77][i % 4], loud: 0.6 }).collect();
    Chart {
        title: "Sample".into(),
        key: 10,
        bpm: 96.0,
        time: 4,
        marks: vec![(0, 'A'), (16, 'B')],
        start: 0,
        end: 31,
        rounds: 2,
        tune,
        bars,
        ..Chart::default()
    }
}

impl Chart {
    /// The bars in the order they are played, `rounds` times round.
    pub fn order(&self, rounds: usize) -> Vec<usize> {
        let round = self.start..self.end + 1;
        (0..self.start).chain((0..rounds.max(1)).flat_map(|_| round.clone())).chain(self.end + 1..self.bars.len()).collect()
    }

    /// The chord that sounds on every beat of what `order` gives.
    fn beats(&self, order: &[usize]) -> Vec<Option<Chord>> {
        let mut now = None;
        let one = |c: Option<Chord>| {
            now = c.or(now);
            now
        };
        order.iter().flat_map(|b| self.bars[*b][..self.time].iter().copied()).map(one).collect()
    }

    /// How much of the tune are tones of its chords.
    fn fits(&self) -> f32 {
        let all = self.beats(&self.order(self.rounds));
        let long = || self.tune.iter().filter(|n| n.long >= 0.5);
        let on = |n: &&Sung| {
            let c = all.get((n.at + 0.1) as usize).copied().flatten();
            c.is_some_and(|c| c.tones().iter().any(|t| (c.root + t) % 12 == n.key % 12))
        };
        if long().count() < 12 { 0.0 } else { long().filter(on).count() as f32 / long().count() as f32 }
    }

    fn note(&self, n: u8) -> &'static str {
        let major = if self.minor { (self.key + 3) % 12 } else { self.key };
        if matches!(major, 7 | 2 | 9 | 4 | 11) { SHARPS[usize::from(n)] } else { FLATS[usize::from(n)] }
    }

    pub fn key_name(&self) -> String {
        format!("{} {}", self.note(self.key), if self.minor { "MINOR" } else { "MAJOR" })
    }

    pub fn name(&self, c: Chord) -> String {
        let bass = if c.bass == c.root { String::new() } else { format!("/{}", self.note(c.bass)) };
        format!("{}{}{bass}", self.note(c.root), KINDS[usize::from(c.kind)].1)
    }

    /// The same in another key: up by so many half notes, the tune no more than six either way.
    pub fn moved(&self, by: i32) -> Chart {
        let by = (by + 6).rem_euclid(12) - 6;
        let mut c = self.clone();
        c.key = (i32::from(c.key) + by).rem_euclid(12) as u8;
        c.bars.iter_mut().flatten().flatten().for_each(|x| *x = x.up(by));
        c.tune.iter_mut().for_each(|n| n.key = (i32::from(n.key) + by).clamp(0, 127) as u8);
        c
    }

    /// Everything the band plays. The notes are ours: only the chords and the tune are the song's.
    pub fn song(&self, rounds: usize, tune: bool) -> Song {
        let order = self.order(rounds);
        let all = self.beats(&order);
        let (many, bar) = (all.len(), self.time);
        let mut b = Band { notes: Default::default() };
        // Chords from where they begin to the next one or the end of the bar, whatever is first.
        let mut spans: Vec<(usize, usize, Chord)> = vec![];
        for (i, c) in all.iter().enumerate() {
            let Some(c) = c else { continue };
            match spans.last_mut() {
                Some(s) if s.2 == *c && s.0 + s.1 == i && (self.feel == Feel::Calm || i % bar != 0) => s.1 += 1,
                _ => spans.push((i, 1, *c)),
            }
        }
        for (i, (at, long, c)) in spans.iter().enumerate() {
            let next = spans.get(i + 1).map_or(c.bass, |s| s.2.bass);
            b.chord(self.feel, *at, *long, *c, next, at / bar, bar);
        }
        let ending = many.saturating_sub(bar * self.bars.len().saturating_sub(self.end + 1));
        for i in 0..many / bar {
            if all[i * bar].is_some() && i * bar < ending {
                b.drums(self.feel, i, bar);
            }
        }
        // Where the last chord is, everybody stops.
        let last = spans.last().map_or(0.0, |s| s.0 as f32);
        if tune {
            // The file has every time round. What is played less often ends earlier.
            let whole = self.order(self.rounds).len() * bar;
            let to = if rounds < self.rounds { (self.end + 1 + (self.end + 1 - self.start) * (rounds.max(1) - 1)) * bar } else { whole };
            for n in self.tune.iter().filter(|n| n.at < to as f32) {
                let part = n.at.fract();
                // It is written swung. The band swings by itself.
                let at = if self.feel == Feel::Swing && (0.57..0.78).contains(&part) { n.at.floor() + 0.5 } else { n.at };
                b.put(TUNE, at, n.long.max(0.1), n.key, 0.35 + n.loud * 0.5);
            }
        }
        let beat = 60.0 / self.bpm;
        let second = |n: &(f32, f32, u8, f32)| Note { start: n.0 * beat, end: (n.0 + n.1) * beat, pitch: n.2, loud: n.3 };
        let calm = self.feel == Feel::Calm;
        let names = [
            ("flute", Kind::Other),
            if calm { ("strings", Kind::Other) } else { ("piano", Kind::Keys) },
            ("harp", Kind::Keys),
            ("bass", Kind::Bass),
            ("drums", Kind::Drums),
        ];
        let parts = names.iter().zip(&b.notes).filter(|p| !p.1.is_empty());
        let parts = parts.map(|((name, kind), notes)| {
            let mut notes: Vec<Note> = notes.iter().map(second).collect();
            notes.sort_by(|a, b| a.start.total_cmp(&b.start));
            Part { name: (*name).into(), kind: *kind, notes }
        });
        let end = (last as usize + bar).max(many);
        Song { title: self.title.clone(), artist: String::new(), beats: (0..=end).map(|i| i as f32 * beat).collect(), parts: parts.collect() }
    }
}

const TUNE: usize = 0;
const CHORDS: usize = 1;
const HARP: usize = 2;
const BASS: usize = 3;
const DRUMS: usize = 4;

/// Notes in beats, for every player.
struct Band {
    notes: [Vec<(f32, f32, u8, f32)>; 5],
}

/// The tones of a chord inside one octave from `low` on. The same octave every time, so from chord to
/// chord every finger moves as little as it can.
fn hand(c: Chord, low: u8) -> Vec<u8> {
    let t = c.tones();
    // The bass has the root already, when there is enough without it.
    let skip = usize::from(t.len() > 3);
    let mut out: Vec<u8> = t[skip..].iter().map(|x| low + (c.root + x + 120 - low % 12) % 12).collect();
    out.sort_unstable();
    out.dedup();
    // A half note between the two highest is harsh.
    if let [.., a, b] = out[..]
        && b - a == 1
        && out.len() > 3
    {
        let i = out.len() - 1;
        out[i] = b - 12;
        out.sort_unstable();
    }
    out
}

fn deep(n: u8) -> u8 {
    // E of a bass is the lowest there is.
    28 + (n + 12 - 4) % 12
}

impl Band {
    fn put(&mut self, who: usize, at: f32, long: f32, key: u8, loud: f32) {
        self.notes[who].push((at, long, key, loud.clamp(0.05, 1.0)));
    }

    #[allow(clippy::too_many_arguments)]
    fn chord(&mut self, feel: Feel, at: usize, long: usize, c: Chord, next: u8, bar: usize, time: usize) {
        let (from, end) = (at as f32, (at + long) as f32);
        let strike = |s: &mut Band, hits: &[(f32, f32)], low: u8, loud: f32| {
            for (i, (x, l)) in hits.iter().filter(|h| h.0 < long as f32).enumerate() {
                let soft = if i == 0 { loud } else { loud * 0.88 };
                hand(c, low).iter().for_each(|k| s.put(CHORDS, from + x, l.min(end - from - x), *k, soft));
            }
        };
        let root = deep(c.bass);
        let fifth = c.tones().iter().find(|t| (6..=8).contains(*t)).copied().unwrap_or(7);
        let third = c.tones().iter().find(|t| (3..=5).contains(*t)).copied().unwrap_or(12);
        let over = |t: u8| if c.bass == c.root { root + t } else { root };
        match feel {
            Feel::Swing => {
                let hits: [&[(f32, f32)]; 4] = if time == 3 {
                    [&[(0.0, 1.4), (1.5, 0.4)], &[(1.0, 1.6)], &[(0.0, 2.6)], &[(1.0, 0.5), (2.0, 0.8)]]
                } else {
                    [&[(0.0, 1.2), (1.5, 0.4)], &[(0.5, 0.4), (2.5, 1.0)], &[(0.0, 1.8), (2.5, 0.4)], &[(1.5, 1.2), (3.0, 0.5)]]
                };
                // A chord of two beats only gets its beginning.
                strike(self, if long < 3 { &[(0.0, 1.3)] } else { hits[bar * 7 % 13 % 4] }, 53, 0.42);
                // Walk: the root, tones of the chord, and into the next root from beside it.
                let to = deep(next);
                for i in 0..long {
                    let key = match (i, long - i) {
                        (0, _) => root,
                        (_, 1) if to != root => {
                            if to > root {
                                to - 1
                            } else {
                                to + 1
                            }
                        }
                        (i, _) => [over(third), over(fifth), over(third)][(i + bar) % 3],
                    };
                    self.put(BASS, from + i as f32, 0.92, key, if i % 2 == 0 { 0.62 } else { 0.55 });
                }
            }
            Feel::Bossa => {
                strike(
                    self,
                    if bar.is_multiple_of(2) { &[(0.0, 0.9), (1.5, 0.4), (3.0, 0.8)] } else { &[(0.5, 0.9), (2.0, 0.9), (3.5, 0.4)] },
                    53,
                    0.4,
                );
                for (x, l, t) in [(0.0, 1.4, 0), (1.5, 0.45, fifth), (2.0, 1.4, fifth), (3.5, 0.45, 0)] {
                    if x < long as f32 && !(time == 3 && x > 2.0) {
                        self.put(BASS, from + x, l, if t == 0 { root } else { over(t) }, 0.58);
                    }
                }
            }
            Feel::Ballad => {
                strike(self, &[(0.0, long as f32 * 0.98)], 53, 0.4);
                self.put(BASS, from, (long as f32).min(2.0) * 0.95, root, 0.55);
                if long > 2 {
                    self.put(BASS, from + 2.0, (long as f32 - 2.0) * 0.95, over(fifth), 0.48);
                }
            }
            Feel::Straight => {
                strike(self, &[(0.0, 1.4), (1.5, 0.45), (2.0, 1.8)], 53, 0.45);
                for i in 0..long * 2 {
                    self.put(BASS, from + i as f32 / 2.0, 0.42, if i == 3 { over(fifth) } else { root }, if i % 2 == 0 { 0.62 } else { 0.5 });
                }
            }
            Feel::Calm => {
                hand(c, 55).iter().for_each(|k| self.put(CHORDS, from, long as f32 + 0.4, *k, 0.32));
                self.put(BASS, from, long as f32 * 0.98, root, 0.42);
                // The harp climbs through the chord and then waits.
                let mut climb: Vec<u8> = hand(c, 60);
                climb.extend(hand(c, 72));
                for (i, k) in climb.iter().take(long.min(6)).enumerate() {
                    self.put(HARP, from + i as f32, 2.5, *k, 0.4 - i as f32 * 0.025);
                }
            }
        }
    }

    fn drums(&mut self, feel: Feel, bar: usize, time: usize) {
        let from = (bar * time) as f32;
        const KICK: u8 = 36;
        const STICK: u8 = 37;
        const SNARE: u8 = 38;
        const HAT: u8 = 42;
        const FOOT: u8 = 44;
        const RIDE: u8 = 51;
        let hits: &[(f32, u8, f32)] = match (feel, time) {
            (Feel::Swing, 3) => &[(0.0, RIDE, 0.5), (1.0, RIDE, 0.42), (1.5, RIDE, 0.32), (2.0, RIDE, 0.42), (1.0, FOOT, 0.4), (0.0, KICK, 0.25)],
            (Feel::Swing, _) => &[
                (0.0, RIDE, 0.45),
                (1.0, RIDE, 0.5),
                (1.5, RIDE, 0.32),
                (2.0, RIDE, 0.45),
                (3.0, RIDE, 0.5),
                (3.5, RIDE, 0.32),
                (1.0, FOOT, 0.42),
                (3.0, FOOT, 0.42),
            ],
            (Feel::Bossa, 4) if bar.is_multiple_of(2) => {
                &[(0.0, STICK, 0.42), (1.5, STICK, 0.4), (3.0, STICK, 0.42), (0.0, KICK, 0.42), (1.5, KICK, 0.3), (2.0, KICK, 0.42), (3.5, KICK, 0.3)]
            }
            (Feel::Bossa, 4) => &[(1.0, STICK, 0.42), (2.5, STICK, 0.4), (0.0, KICK, 0.42), (1.5, KICK, 0.3), (2.0, KICK, 0.42), (3.5, KICK, 0.3)],
            (Feel::Ballad, 4) => &[(0.0, KICK, 0.35), (1.0, STICK, 0.3), (2.0, KICK, 0.28), (3.0, STICK, 0.32)],
            (Feel::Straight, 4) => &[(0.0, KICK, 0.62), (1.0, SNARE, 0.55), (2.0, KICK, 0.58), (2.5, KICK, 0.42), (3.0, SNARE, 0.58)],
            (Feel::Calm, _) => &[],
            _ => &[(0.0, KICK, 0.4), (1.0, STICK, 0.3), (2.0, STICK, 0.3)],
        };
        hits.iter().for_each(|(x, key, loud)| self.put(DRUMS, from + x, 0.2, *key, *loud));
        if matches!(feel, Feel::Bossa | Feel::Straight) {
            (0..time * 2).for_each(|i| self.put(DRUMS, from + i as f32 / 2.0, 0.1, HAT, if i % 2 == 0 { 0.32 } else { 0.22 }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file as the program writes it: 8 bars, the chorus from the third on, twice round.
    fn file(chords: &[(usize, u8, u8)], notes: &[(u32, u8, u32)], style: u8) -> Vec<u8> {
        let mut b = vec![0u8; 66 + 255 * 9];
        b[62..66].copy_from_slice(&[style, 27, 120, 0]);
        b[66 + 2] = 1;
        for (at, root, kind) in chords {
            (b[66 + 255 + at], b[66 + 255 * 5 + at]) = (*kind, *root);
        }
        b.extend([1, 3, 6, 2]);
        let mut out = vec![0x47, 5];
        out.extend(b"Test ");
        let mut rest = &b[7..];
        while let Some(x) = rest.first() {
            if *x == 0 {
                let many = rest.iter().take(255).take_while(|x| **x == 0).count();
                out.extend([0, many as u8]);
                rest = &rest[many..];
            } else {
                out.push(*x);
                rest = &rest[1..];
            }
        }
        out.extend([0xa0, 0xb0, 0xc1]);
        for (at, key, long) in notes {
            out.extend(at.to_le_bytes());
            out.extend([0x90, *key, 90, 0]);
            out.extend(long.to_le_bytes());
        }
        out.extend([0xff, 0xff, 0x0f, 0, 0, 0]);
        out
    }

    #[test]
    fn a_file_is_read_and_played() {
        // Am7 | D7b9/A | Gmaj7 Em7 | ..
        let b =
            file(&[(0, 10, 19), (4, 3 + 7 * 18, 76), (8, 8, 6), (10, 5, 19), (15, 1, 200)], &[(960, 69, 120), (1040, 72, 40), (1920, 71, 240)], 1);
        let c = read(&b).unwrap();
        assert_eq!((c.title.as_str(), c.key_name().as_str(), c.bpm, c.time), ("Test", "A MINOR", 120.0, 4));
        assert_eq!((c.start, c.end, c.rounds, c.bars.len(), c.marks.as_slice()), (2, 5, 2, 8, [(2, 'A')].as_slice()));
        let names: Vec<_> = c.bars.iter().flatten().flatten().map(|x| c.name(*x)).collect();
        assert_eq!(names, ["Am7", "D7b9/A", "Gmaj7", "Em7", "C?"]);
        assert_eq!(c.order(2), [0, 1, 2, 3, 4, 5, 2, 3, 4, 5, 6, 7]);
        assert_eq!(c.tune.iter().map(|n| (n.at * 120.0).round()).collect::<Vec<_>>(), [0.0, 80.0, 960.0]);
        let up = c.moved(3);
        assert_eq!((up.key_name(), up.name(up.bars[1][0].unwrap()), up.tune[0].key), ("C MINOR".into(), "F7b9/C".into(), 72));
        assert_eq!(c.moved(12), c);
        for (feel, _) in FEELS {
            for time in [3, 4] {
                let c = Chart { feel, time, ..c.clone() };
                let s = c.song(2, true);
                let whole = 12.0 * time as f32 * 0.5;
                assert!(s.parts.iter().any(|p| p.name == "flute") && s.parts.iter().any(|p| p.name == "bass"));
                assert_eq!(s.parts.iter().any(|p| p.kind == Kind::Drums), feel != Feel::Calm);
                for n in s.parts.iter().flat_map(|p| &p.notes) {
                    assert!(n.start >= 0.0 && n.start < whole && n.end > n.start && n.end < whole + 1.0, "{feel:?} {time}: {n:?}");
                }
                assert!(!c.song(1, false).parts.iter().any(|p| p.name == "flute"));
                assert!(c.song(1, false).beats.len() < s.beats.len());
            }
        }
    }

    #[test]
    fn a_waltz_is_one() {
        assert_eq!(read(&file(&[(0, 1, 6)], &[], 8)).unwrap().time, 3);
        assert_eq!(read(&file(&[(0, 1, 6)], &[], 1)).unwrap().time, 4);
    }

    #[test]
    fn other_files_and_damaged_ones_are_refused() {
        let b = file(&[(0, 1, 6)], &[(960, 60, 120), (1080, 62, 120)], 1);
        for n in 0..b.len() {
            let _ = read(&b[..n]);
        }
        for i in 0..b.len().min(400) {
            for x in [0, 1, 127, 255] {
                let mut b = b.clone();
                b[i] = x;
                if let Some(c) = read(&b) {
                    c.song(2, true);
                }
            }
        }
        assert!(read(b"MThd").is_none() && read(&[]).is_none() && read(&[0xbb; 700]).is_none());
        assert!(read(&file(&[], &[], 1)).is_none(), "no chords, no chart");
    }

    /// `CHARTS=/a/folder cargo test every_chart -- --ignored --nocapture`
    #[test]
    #[ignore = "needs songs"]
    fn every_chart_of_a_folder() {
        let Some(root) = std::env::var_os("CHARTS") else { return };
        let (mut dirs, mut files) = (vec![std::path::PathBuf::from(root)], vec![]);
        while let Some(d) = dirs.pop() {
            for p in std::fs::read_dir(d).unwrap().flatten().map(|e| e.path()) {
                let end = p.extension().map(|e| e.to_string_lossy().to_uppercase()).unwrap_or_default();
                if p.is_dir() {
                    dirs.push(p);
                } else if end.len() == 3 && (end.starts_with("SG") || end.starts_with("MG")) {
                    files.push(p);
                }
            }
        }
        let (mut good, mut tunes, mut threes, mut odd, mut fits, mut all) = (0, 0, 0, 0, 0.0, 0);
        for f in &files {
            let Some(c) = read(&std::fs::read(f).unwrap()) else {
                println!("not read: {}", f.display());
                continue;
            };
            good += 1;
            threes += usize::from(c.time == 3);
            tunes += usize::from(!c.tune.is_empty());
            let chords: Vec<_> = c.bars.iter().flatten().flatten().collect();
            all += chords.len();
            odd += chords.iter().filter(|c| c.kind == 0).count();
            fits += c.fits();
            c.song(c.rounds, true);
            if ["AFTERNOON IN PARIS", "BLUESETTE", "ALL THE THINGS YOU ARE", "BLUE IN GREEN"].contains(&c.title.to_uppercase().as_str()) {
                let line = |b: &[Option<Chord>; 4]| b.iter().flatten().map(|x| c.name(*x)).collect::<Vec<_>>().join(" ");
                println!(
                    "{} {} {}/4 {:?}: {}",
                    c.title,
                    c.key_name(),
                    c.time,
                    c.feel,
                    c.bars.iter().take(8).map(line).collect::<Vec<_>>().join(" | ")
                );
            }
        }
        println!(
            "{good} of {} read, {tunes} with a tune, {threes} waltzes, {odd} of {all} chords unknown, {:.2} of the tunes in the chords",
            files.len(),
            fits / tunes as f32
        );
        assert!(good * 100 > files.len() * 99);
    }
}
