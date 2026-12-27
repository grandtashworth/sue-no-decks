//! The script of a song: every note of every player as text that a person or an AI can read, change
//! and have played again. It is a full score: bars, note values with dots, triplets and ties,
//! loudness from ppp to fff, accents, short and held notes, and slurs.

use crate::{Kind, Note, Part, Song};
use std::collections::BTreeMap;
use std::fmt::Write;

/// Parts of a quarter note. Everything that can be written is a whole number of them.
pub const Q: u32 = 48;
pub const HEAD: &str = "# sue-no-decks song script 1";
const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
pub(crate) const LOUD: [(&str, f32); 8] =
    [("ppp", 0.12), ("pp", 0.25), ("p", 0.38), ("mp", 0.5), ("mf", 0.62), ("f", 0.74), ("ff", 0.86), ("fff", 0.97)];
/// Note values, longest first.
const VALUES: [(u32, &str); 15] = [
    (288, "1."),
    (192, "1"),
    (144, "2."),
    (96, "2"),
    (72, "4."),
    (48, "4"),
    (36, "8."),
    (32, "4t"),
    (24, "8"),
    (18, "16."),
    (16, "8t"),
    (12, "16"),
    (8, "16t"),
    (6, "32"),
    (4, "32t"),
];
const DRUMS: [(&str, u8); 13] = [
    ("kick", 36),
    ("snare", 38),
    ("hat", 42),
    ("open-hat", 46),
    ("crash", 49),
    ("ride", 51),
    ("low-tom", 41),
    ("tom", 45),
    ("high-tom", 48),
    ("clap", 39),
    ("stick", 37),
    ("pedal-hat", 44),
    ("shaker", 70),
];

/// How a note is played.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    #[default]
    Plain,
    /// Half as long as it is written.
    Short,
    Accent,
    /// Accented and short.
    Hammer,
    /// Its full length and a little weight.
    Held,
}

const MARKS: [(Mark, &str); 5] = [(Mark::Plain, ""), (Mark::Short, "'"), (Mark::Accent, "^"), (Mark::Hammer, "^'"), (Mark::Held, "_")];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    /// From the start of the song, and how long, in parts of a quarter note.
    pub at: u32,
    pub long: u32,
    pub pitch: u8,
    pub loud: f32,
    pub mark: Mark,
    /// Goes over into the next note without a new stroke.
    pub slur: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub name: String,
    /// Everything said about the player: kind, role, sound, pedals, back, side.
    pub says: BTreeMap<String, String>,
    pub notes: Vec<Event>,
}

impl Line {
    pub fn drums(&self) -> bool {
        self.says.get("kind").is_some_and(|k| k == "drums")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Script {
    pub title: String,
    pub artist: String,
    /// The time signature: 4 and 4, or 6 and 8.
    pub time: (u8, u8),
    /// Sharps, or flats below zero, and whether it is minor.
    pub key: (i8, bool),
    /// Beats a minute. In 6/8 a beat is three eighths.
    pub bpm: f32,
    /// When each bar begins in the recording, in seconds. Empty: all bars are as long as `bpm` says.
    pub clock: Vec<f32>,
    /// The parts of the song: a name, its first bar and its last, from 1.
    pub form: Vec<(String, usize, usize)>,
    /// Whatever else is said at the top: music, style, effects.
    pub says: BTreeMap<String, String>,
    pub lines: Vec<Line>,
}

/// How long a bar is, and a beat.
pub fn bar(time: (u8, u8)) -> u32 {
    Q * 4 * u32::from(time.0) / u32::from(time.1)
}

pub fn beat(time: (u8, u8)) -> u32 {
    if time.1 == 8 && time.0.is_multiple_of(3) { Q * 3 / 2 } else { Q * 4 / u32::from(time.1) }
}

pub fn name(pitch: u8) -> String {
    format!("{}{}", NAMES[pitch as usize % 12], i32::from(pitch) / 12 - 1)
}

fn pitch(t: &str) -> Option<u8> {
    let at = t.find(|c: char| c == '-' || c.is_ascii_digit())?;
    let (n, o) = t.split_at(at);
    let mut c = n.chars();
    let step = match c.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let bend: i32 = c
        .map(|c| {
            if c == '#' {
                Some(1)
            } else if c == 'b' {
                Some(-1)
            } else {
                None
            }
        })
        .sum::<Option<i32>>()?;
    u8::try_from(step + bend + (o.parse::<i32>().ok()? + 1) * 12).ok().filter(|p| *p < 128)
}

pub fn drum(p: u8) -> &'static str {
    let near = match p {
        35 => 36,
        40 => 38,
        43 => 41,
        47 => 45,
        50 => 48,
        52 | 55 | 57 => 49,
        53 | 59 => 51,
        54 | 56 | 60..=127 => 70,
        p => p,
    };
    DRUMS.iter().find(|d| d.1 == near).map_or("shaker", |d| d.0)
}

pub fn key_name((sharps, minor): (i8, bool)) -> String {
    let major = (i32::from(sharps) * 7).rem_euclid(12) as usize;
    let flat = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];
    let root = if minor { (major + 9) % 12 } else { major };
    format!("{} {}", if sharps < 0 { flat[root] } else { NAMES[root] }, if minor { "minor" } else { "major" })
}

fn key(t: &str) -> Option<(i8, bool)> {
    (-6..=6).flat_map(|k| [(k, false), (k, true)]).find(|k| key_name(*k).eq_ignore_ascii_case(t.trim()))
}

pub fn time(t: &str) -> Option<(u8, u8)> {
    let (a, b) = t.trim().split_once('/')?;
    let (a, b) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
    ((1..=16).contains(&a) && matches!(b, 2 | 4 | 8 | 16)).then_some((a, b))
}

/// The nearest place on paper: sixteenths or triplets, whichever this beat's notes sit better on.
fn place(all: &[f32], beat: u32) -> Vec<u32> {
    let mut out = vec![0; all.len()];
    let mut i = 0;
    while i < all.len() {
        let b = (all[i] / beat as f32 + 0.06).floor();
        let j = i + all[i..].iter().take_while(|t| (**t / beat as f32 + 0.06).floor() == b).count().max(1);
        let miss = |grid: f32| all[i..j].iter().map(|t| (t / grid - (t / grid).round()).abs() * grid).sum::<f32>();
        // A beat of three eighths has its triplets already. A finer grid is nearer by luck alone.
        let grid = if beat != Q || miss(12.0) <= miss(16.0) * 1.35 + 1.5 * (j - i) as f32 { 12.0 } else { 16.0 };
        for k in i..j {
            out[k] = ((all[k] / grid).round() * grid).max(0.0) as u32;
        }
        i = j;
    }
    out
}

impl Script {
    /// Write a song down. `form`: names of its parts, and when they begin and end, in seconds.
    pub fn of(song: &Song, time: (u8, u8), form: &[(String, f32, f32)]) -> Script {
        let (long, one) = (bar(time), beat(time));
        let many = long / one;
        let tick = |t: f32| song.beat(t) * one as f32;
        let mut lines = Vec::new();
        for p in song.parts.iter().filter(|p| !p.notes.is_empty()) {
            let drums = p.kind == Kind::Drums;
            let mut notes: Vec<&Note> = p.notes.iter().filter(|n| tick(n.start) > -6.0).collect();
            notes.sort_by(|a, b| a.start.total_cmp(&b.start));
            let at = place(&notes.iter().map(|n| tick(n.start).max(0.0)).collect::<Vec<_>>(), one);
            let mut all: Vec<Event> = Vec::new();
            for (n, at) in notes.iter().zip(at) {
                let end = tick(n.end).max(at as f32 + 3.0);
                // Struck in the same moment on paper: once, as loud as the louder.
                if let Some(o) = all.iter_mut().rev().take_while(|o| o.at == at).find(|o| o.pitch == n.pitch) {
                    (o.loud, o.long) = (o.loud.max(n.loud), o.long.max((end - at as f32) as u32));
                    continue;
                }
                all.push(Event { at, long: (end - at as f32) as u32, pitch: n.pitch, loud: n.loud, mark: Mark::Plain, slur: false });
            }
            lengths(&mut all, one, drums);
            weigh(&mut all, long);
            let mut says = BTreeMap::new();
            says.insert("kind".to_string(), kind(p.kind).to_string());
            lines.push(Line { name: p.name.clone(), says, notes: all });
        }
        let bars = lines.iter().flat_map(|l| &l.notes).map(|n| (n.at + n.long).div_ceil(long)).max().unwrap_or(1) as usize;
        let clock = if song.beats.len() > 1 { (0..=bars).map(|b| beyond(song, b as f32 * many as f32)).collect() } else { vec![] };
        let form = (form.iter())
            .filter_map(|(n, a, b)| {
                let at = |t: f32| (tick(t).max(0.0) / long as f32).round() as usize;
                let (a, b) = (at(*a) + 1, at(*b).min(bars));
                (a <= b).then(|| (n.clone(), a, b))
            })
            .collect();
        Script {
            title: song.title.clone(),
            artist: song.artist.clone(),
            time,
            key: song.key(),
            bpm: song.tempo(),
            clock,
            form,
            says: BTreeMap::new(),
            lines,
        }
    }

    pub fn bars(&self) -> usize {
        let long = bar(self.time);
        let last = self.lines.iter().flat_map(|l| &l.notes).map(|n| (n.at + n.long).div_ceil(long) as usize).max().unwrap_or(0);
        last.max(self.form.iter().map(|f| f.2).max().unwrap_or(0))
    }

    /// When a place on paper is heard, in seconds.
    pub fn when(&self, at: f32) -> f32 {
        let long = bar(self.time) as f32;
        let whole = 60.0 / self.bpm.max(20.0) * long / beat(self.time) as f32;
        let b = at / long;
        match self.clock.len() {
            0 | 1 => b * whole + self.clock.first().copied().unwrap_or(0.0),
            n => {
                let i = (b.max(0.0) as usize).min(n - 2);
                if b as usize >= n - 1 {
                    self.clock[n - 1] + (b - (n - 1) as f32) * whole
                } else {
                    self.clock[i] + (b - i as f32) * (self.clock[i + 1] - self.clock[i])
                }
            }
        }
    }

    /// What is heard of a line, in seconds: marks and slurs become length and weight.
    pub fn heard(&self, l: &Line) -> Vec<Note> {
        (l.notes.iter())
            .map(|n| {
                let part = match n.mark {
                    Mark::Short | Mark::Hammer => 0.5,
                    _ if n.slur || n.mark == Mark::Held => 1.0,
                    _ => 0.94,
                };
                let more = match n.mark {
                    Mark::Accent | Mark::Hammer => 0.14,
                    Mark::Held => 0.03,
                    _ => 0.0,
                };
                Note {
                    start: self.when(n.at as f32),
                    end: self.when(n.at as f32 + n.long as f32 * part),
                    pitch: n.pitch,
                    loud: (n.loud + more).clamp(0.05, 1.0),
                }
            })
            .collect()
    }

    /// As a song, for everything that makes files from one.
    pub fn song(&self) -> Song {
        let one = beat(self.time) as f32;
        let many = (self.bars() as u32 * bar(self.time)) as f32 / one;
        Song {
            title: self.title.clone(),
            artist: self.artist.clone(),
            beats: (0..=many as usize).map(|b| self.when(b as f32 * one)).collect(),
            parts: self
                .lines
                .iter()
                .map(|l| Part { name: l.name.clone(), kind: kind_of(l.says.get("kind").map_or("", |k| k)), notes: self.heard(l) })
                .collect(),
        }
    }

    pub fn text(&self) -> String {
        let mut o = format!("{HEAD}\n");
        let mut say = |k: &str, v: &str| {
            if !v.is_empty() {
                let _ = writeln!(o, "{k}: {v}");
            }
        };
        say("title", &self.title);
        say("artist", &self.artist);
        say("time", &format!("{}/{}", self.time.0, self.time.1));
        say("key", &key_name(self.key));
        say("tempo", &format!("{:.1}", self.bpm));
        self.says.iter().for_each(|(k, v)| say(k, v));
        say("form", &self.form.iter().map(|(n, a, b)| format!("{n} {a}-{b}")).collect::<Vec<_>>().join(", "));
        say("bars begin at", &self.clock.iter().map(|t| format!("{t:.3}")).collect::<Vec<_>>().join(" "));
        o += "\n# A bar: its number, then notes with their value. D4/8 is an eighth, /4. a dotted quarter, /8t one of a triplet,\n\
              # [D3 A3]/2 a chord, r/4 a rest. After a value: ~ goes on in the next note (in a chord also after one name), ' short, ^ accent, _ held, ) runs into the next.\n\
              # ppp pp p mp mf f ff fff say how loud from there on; < or > gets louder or softer until the next of those.\n\
              # \"= 5\" plays bar 5 again, \"= 5-8\" those four. Change bar 5 and they change along. Bars that aren't written are silent.\n";
        for l in &self.lines {
            let _ = writeln!(o, "\n== {}", l.name);
            l.says.iter().for_each(|(k, v)| {
                let _ = writeln!(o, "{k}: {v}");
            });
            o += &self.bars_of(l);
        }
        o
    }

    fn bars_of(&self, l: &Line) -> String {
        let long = bar(self.time);
        let bars = self.bars();
        let all: Vec<String> = (0..bars as u32).map(|b| self.one_bar(l, b * long, (b + 1) * long)).collect();
        let empty = |b: usize| all[b].is_empty();
        let mut o = String::new();
        let mut b = 0;
        while b < bars {
            if empty(b) {
                b += 1;
                continue;
            }
            // The longest stretch that was there before.
            let again = (0..b)
                .map(|a| (a, (0..(b - a).min(bars - b)).take_while(|k| all[a + k] == all[b + k] && !empty(b + k)).count()))
                .filter(|x| x.1 > 0)
                .max_by_key(|x| (x.1, usize::MAX - x.0));
            if let Some((a, n)) = again {
                let span = |a: usize| if n == 1 { format!("{}", a + 1) } else { format!("{}-{}", a + 1, a + n) };
                let _ = writeln!(o, "{:>3} | = {}", span(b), span(a));
                b += n;
                continue;
            }
            let _ = writeln!(o, "{:>3} | {}", b + 1, all[b]);
            b += 1;
        }
        o
    }

    /// One bar as text. It says how loud it is by itself, so it can stand anywhere.
    fn one_bar(&self, l: &Line, from: u32, to: u32) -> String {
        let one = beat(self.time);
        let inside: Vec<&Event> = l.notes.iter().filter(|n| n.at < to && n.at + n.long > from).collect();
        if inside.is_empty() {
            return String::new();
        }
        let mut cuts: Vec<u32> = inside.iter().flat_map(|n| [n.at.max(from), (n.at + n.long).min(to)]).chain([from, to]).collect();
        cuts.sort_unstable();
        cuts.dedup();
        let (mut o, mut now) = (Vec::new(), usize::MAX);
        for w in cuts.windows(2) {
            let on: Vec<&&Event> = inside.iter().filter(|n| n.at <= w[0] && n.at + n.long >= w[1]).collect();
            let level = |v: f32| (0..8).min_by(|a, b| (LOUD[*a].1 - v).abs().total_cmp(&(LOUD[*b].1 - v).abs())).unwrap_or(4);
            if let Some(n) = on.iter().map(|n| n.loud).reduce(f32::max) {
                let is = level(n);
                if is != now {
                    o.push(LOUD[is].0.to_string());
                    now = is;
                }
            }
            let mut at = w[0];
            while at < w[1] {
                let v = value(at - from, w[1] - at, one);
                let end = at + v.0;
                let what = |n: &Event| if l.drums() { drum(n.pitch).to_string() } else { name(n.pitch) };
                // In a chord some may be held on while others are struck again.
                let over = |n: &Event| n.at + n.long > end;
                let tie = !on.is_empty() && on.iter().all(|n| over(n));
                let mut names: Vec<String> = on.iter().map(|n| format!("{}{}", what(n), if over(n) && !tie { "~" } else { "" })).collect();
                names.dedup();
                let first = on.iter().find(|n| n.at == at);
                let mark = first.and_then(|n| MARKS.iter().find(|m| m.0 == n.mark)).map_or("", |m| m.1);
                let slur = if !tie && on.first().is_some_and(|n| n.slur) { ")" } else { "" };
                o.push(match names.as_slice() {
                    [] => format!("r/{}", v.1),
                    [n] => format!("{n}/{}{mark}{}{slur}", v.1, if tie { "~" } else { "" }),
                    _ => format!("[{}]/{}{mark}{}{slur}", names.join(" "), v.1, if tie { "~" } else { "" }),
                });
                at = end;
            }
        }
        o.join(" ")
    }

    /// Sheet music with everything the script has, for MuseScore and other notation programs.
    pub fn musicxml(&self) -> String {
        crate::xml::script(self)
    }

    /// Everything between two bar lines, cut into values that can be written: how long, its name, the
    /// notes that sound, and whether each comes from before and goes on.
    #[allow(clippy::type_complexity)]
    pub(crate) fn cut<'a>(&self, l: &'a Line, from: u32, to: u32) -> Vec<(u32, &'static str, Vec<(&'a Event, bool, bool)>)> {
        let inside: Vec<&Event> = l.notes.iter().filter(|n| n.at < to && n.at + n.long > from).collect();
        let mut cuts: Vec<u32> = inside.iter().flat_map(|n| [n.at.max(from), (n.at + n.long).min(to)]).chain([from, to]).collect();
        cuts.sort_unstable();
        cuts.dedup();
        let mut out = Vec::new();
        for w in cuts.windows(2) {
            let mut at = w[0];
            while at < w[1] {
                let v = value(at - from, w[1] - at, beat(self.time));
                let end = at + v.0;
                let on = inside.iter().filter(|n| n.at <= at && n.at + n.long >= end).map(|n| (*n, n.at < at, n.at + n.long > end)).collect();
                out.push((v.0, v.1, on));
                at = end;
            }
        }
        out
    }

    pub fn read(text: &str) -> Result<Script, String> {
        let mut s = Script {
            title: String::new(),
            artist: String::new(),
            time: (4, 4),
            key: (0, false),
            bpm: 120.0,
            clock: vec![],
            form: vec![],
            says: BTreeMap::new(),
            lines: vec![],
        };
        if !text.trim_start().starts_with("# sue-no-decks song script") {
            return Err("this isn't a song script: the first line should be \"# sue-no-decks song script 1\"".into());
        }
        // Bars of the line that is being read, each from its own start.
        let mut bars: BTreeMap<usize, Vec<(Event, bool)>> = BTreeMap::new();
        for (i, row) in text.lines().enumerate() {
            let row = row.trim();
            let fault = |t: String| format!("line {}: {t}", i + 1);
            if row.is_empty() || row.starts_with('#') {
                continue;
            }
            if let Some(n) = row.strip_prefix("==") {
                s.finish(&mut bars);
                s.lines.push(Line { name: n.trim().into(), ..Default::default() });
                continue;
            }
            if let Some((number, rest)) = row.split_once('|') {
                let drums = s.lines.last().ok_or_else(|| fault("notes before the first \"== player\"".into()))?.drums();
                let span = |t: &str| -> Option<(usize, usize)> {
                    let (a, b) = t.trim().split_once('-').unwrap_or((t.trim(), t.trim()));
                    Some((a.trim().parse().ok()?, b.trim().parse().ok()?)).filter(|(a, b)| *a > 0 && a <= b && *b < 10_000)
                };
                let (a, b) = span(number).ok_or_else(|| fault(format!("\"{}\" isn't the number of a bar", number.trim())))?;
                let rest = rest.trim().trim_end_matches('|').trim();
                if let Some(old) = rest.strip_prefix('=') {
                    let (c, d) = span(old).ok_or_else(|| fault(format!("\"{}\" doesn't say which bars", old.trim())))?;
                    for k in 0..=b - a {
                        let from = c + k % (d - c + 1);
                        if from >= a + k {
                            return Err(fault(format!("bar {} can only repeat a bar before it", a + k)));
                        }
                        let old = bars.get(&from).cloned().unwrap_or_default();
                        bars.insert(a + k, old);
                    }
                } else {
                    let one = read_bar(rest, drums, bar(s.time)).map_err(|e| fault(format!("bar {a}: {e}")))?;
                    (a..=b).for_each(|k| {
                        bars.insert(k, one.clone());
                    });
                }
                continue;
            }
            let (k, v) = row.split_once(':').ok_or_else(|| fault(format!("I don't understand \"{row}\"")))?;
            let (k, v) = (k.trim().to_lowercase(), v.trim());
            if let Some(l) = s.lines.last_mut() {
                l.says.insert(k, v.into());
                continue;
            }
            match k.as_str() {
                "title" => s.title = v.into(),
                "artist" => s.artist = v.into(),
                "time" => s.time = time(v).ok_or_else(|| fault(format!("\"{v}\" isn't a time like 4/4 or 6/8")))?,
                "key" => s.key = key(v).ok_or_else(|| fault(format!("\"{v}\" isn't a key like D minor")))?,
                "tempo" => {
                    s.bpm =
                        v.parse().ok().filter(|b| (20.0..=400.0).contains(b)).ok_or_else(|| fault(format!("\"{v}\" isn't a tempo from 20 to 400")))?
                }
                "bars begin at" => {
                    s.clock = v
                        .split_whitespace()
                        .map(str::parse)
                        .collect::<Result<_, _>>()
                        .map_err(|_| fault("the times of the bars aren't all numbers".into()))?;
                    if s.clock.windows(2).any(|w| w[1] <= w[0]) {
                        return Err(fault("every bar has to begin after the one before".into()));
                    }
                }
                "form" => {
                    for p in v.split(',') {
                        let got = p.trim().rsplit_once(' ').and_then(|(n, b)| {
                            let (a, b) = b.split_once('-').unwrap_or((b, b));
                            Some((n.trim().to_string(), a.parse().ok()?, b.parse().ok()?))
                        });
                        s.form.push(got.ok_or_else(|| fault(format!("\"{}\" should be a name and its bars, like CHORUS 1 9-16", p.trim())))?);
                    }
                }
                _ => {
                    s.says.insert(k, v.into());
                }
            }
        }
        s.finish(&mut bars);
        Ok(s)
    }

    /// Bars become one line of notes, and what is tied becomes one note.
    fn finish(&mut self, bars: &mut BTreeMap<usize, Vec<(Event, bool)>>) {
        let long = bar(self.time);
        let Some(l) = self.lines.last_mut() else { return };
        let mut open: BTreeMap<u8, usize> = BTreeMap::new();
        for (b, notes) in std::mem::take(bars) {
            for (n, on) in notes {
                let n = Event { at: n.at + (b as u32 - 1) * long, ..n };
                let before = open.remove(&n.pitch).filter(|i| l.notes[*i].at + l.notes[*i].long == n.at);
                let i = if let Some(i) = before {
                    l.notes[i].long += n.long;
                    l.notes[i].slur = n.slur;
                    i
                } else {
                    l.notes.push(n);
                    l.notes.len() - 1
                };
                if on {
                    open.insert(n.pitch, i);
                }
            }
        }
    }

    /// The same song in another time. Every note stays; where it falls in the bar moves. A beat goes
    /// to a beat, so 4/4 becomes 12/8 in the same number of bars, or 6/8 in twice as many.
    pub fn in_time(&self, to: (u8, u8)) -> Script {
        let (old, new) = (bar(self.time), bar(to));
        let (a, b) = (old / beat(self.time), new / beat(to));
        let mut s = self.clone();
        s.time = to;
        if self.time == to {
            return s;
        }
        // How many new bars one old bar fills: two of 6/8 for one of 4/4.
        let fold = if a > b && a.is_multiple_of(b) { a / b } else { 1 };
        // Two short bars that make one long one.
        let join = if b > a && b.is_multiple_of(a) { b / a } else { 1 };
        let (from, into) = (old * join, new * fold);
        let (n, m) = ((from / beat(self.time)) as usize, (into / beat(to)) as usize);
        let (one, two) = (beat(self.time) as f32, beat(to) as f32);
        // Where each old beat goes. With fewer beats the last ones are twice as quick, with more the
        // last one is held, and from three to four the first is.
        let anchor: Vec<f32> = match (n, m) {
            (n, m) if n == m => (0..=n).map(|i| i as f32 * two).collect(),
            (3, 4) => vec![0.0, 2.0 * two, 3.0 * two, 4.0 * two],
            (n, m) if n > m => {
                let quick = 2 * (n - m).min(m);
                let plain = n - quick.min(n);
                (0..=n)
                    .map(|i| {
                        if i <= plain {
                            i as f32 * two
                        } else {
                            plain as f32 * two + (i - plain) as f32 * (m - plain) as f32 * two / (n - plain) as f32
                        }
                    })
                    .collect()
            }
            (n, m) => (0..=n).map(|i| if i == n { m as f32 * two } else { i as f32 * two }).collect(),
        };
        let swing = |x: f32| {
            // Halves of a beat are two thirds and one in a beat of three.
            match (self.time.1, to.1) {
                (4, 8) if beat(to) == Q * 3 / 2 => {
                    if x < 0.5 {
                        x * 4.0 / 3.0
                    } else {
                        2.0 / 3.0 + (x - 0.5) * 2.0 / 3.0
                    }
                }
                (8, 4) if beat(self.time) == Q * 3 / 2 => {
                    if x < 2.0 / 3.0 {
                        x * 0.75
                    } else {
                        0.5 + (x - 2.0 / 3.0) * 1.5
                    }
                }
                _ => x,
            }
        };
        let go = |at: u32| -> u32 {
            let whole = at / from;
            let x = (at % from) as f32 / one;
            let i = (x as usize).min(n - 1);
            let place = anchor[i] + (anchor[i + 1] - anchor[i]) * swing(x - i as f32);
            whole * into + ((place / 12.0).round() * 12.0) as u32
        };
        for l in &mut s.lines {
            for e in &mut l.notes {
                let (x, y) = (go(e.at), go(e.at + e.long));
                (e.at, e.long) = (x, y.saturating_sub(x).max(12));
            }
            l.notes.sort_by_key(|e| (e.at, e.pitch));
            l.notes.dedup_by(|b, a| a.at == b.at && a.pitch == b.pitch);
        }
        let turn = |b: usize| b as u32 * fold / join;
        s.form = self.form.iter().map(|(n, a, b)| (n.clone(), turn(a - 1) as usize + 1, (turn(*b) as usize).max(turn(a - 1) as usize + 1))).collect();
        // The recording's own times only hold while its beats do.
        s.clock = if m == n && !self.clock.is_empty() {
            let bars = (self.bars() as u32 * fold).div_ceil(join);
            (0..=bars).map(|b| self.when(b as f32 * old as f32 * join as f32 / fold as f32)).collect()
        } else {
            vec![]
        };
        s
    }
}

/// When a beat falls, also after the last one that was heard.
fn beyond(song: &Song, b: f32) -> f32 {
    let last = (song.beats.len() - 1) as f32;
    if b <= last { song.time(b) } else { song.time(last) + (b - last) * 60.0 / song.tempo() }
}

pub fn kind(k: Kind) -> &'static str {
    match k {
        Kind::Voice => "voice",
        Kind::Guitar => "guitar",
        Kind::Bass => "bass",
        Kind::Keys => "keys",
        Kind::Drums => "drums",
        Kind::Other => "other",
    }
}

fn kind_of(t: &str) -> Kind {
    match t {
        "voice" => Kind::Voice,
        "guitar" => Kind::Guitar,
        "bass" => Kind::Bass,
        "keys" | "organ" => Kind::Keys,
        "drums" => Kind::Drums,
        _ => Kind::Other,
    }
}

/// The longest value that can be written here and reads well: inside a beat not over its edge.
fn value(at: u32, room: u32, beat: u32) -> (u32, &'static str) {
    let inside = at % beat;
    let room = if inside == 0 { room } else { room.min(beat - inside) };
    // From a triplet's place, or to one, only triplets fit.
    let odd = !inside.is_multiple_of(6) || !room.is_multiple_of(6) && room < beat;
    let fits = |v: &&(u32, &str)| {
        v.0 <= room
            && (v.1.ends_with('t') == odd || room < 4)
            && (inside != 0 || v.0 >= room || v.0.is_multiple_of(beat) || v.0 < beat || beat == Q * 3 / 2)
    };
    *VALUES.iter().find(fits).or_else(|| VALUES.iter().find(|v| v.0 <= room)).unwrap_or(&(room.max(1), "32t"))
}

/// Give every note a length that can be written, and say if it is played shorter.
fn lengths(all: &mut [Event], one: u32, drums: bool) {
    all.sort_by_key(|n| (n.at, n.pitch));
    let mut i = 0;
    while i < all.len() {
        let at = all[i].at;
        let j = i + all[i..].iter().take_while(|n| n.at == at).count();
        let next = all.get(j).map_or(u32::MAX, |n| n.at);
        let real = all[i..j].iter().map(|n| n.long).max().unwrap_or(12);
        let room = next - at;
        let mut long;
        let mut mark = Mark::Plain;
        if drums {
            long = room.min(one - at % one);
        } else if real as f32 >= room as f32 * 0.72 || room <= 12 {
            long = room.min(real.max(room));
        } else {
            // A note that is let go early within a beat is a short note, not a note and a crumb of rest.
            let grid = if at.is_multiple_of(12) { 12 } else { 8 };
            long = (real.div_ceil(grid) * grid).max(grid).min(room);
            let to = room.min(one - at % one);
            if real * 2 <= to + 6 && to <= one {
                (long, mark) = (to, Mark::Short);
            } else if room - long < 12 {
                long = room;
            }
        }
        // To a place that is on paper.
        if long != room {
            let end = at + long;
            let on = if end.is_multiple_of(12) || end.is_multiple_of(16) { end } else { (end as f32 / 12.0).round() as u32 * 12 };
            long = on.max(at + if at.is_multiple_of(12) { 12 } else { 8 }).min(next) - at;
        }
        all[i..j].iter_mut().for_each(|n| (n.long, n.mark) = (long, mark));
        i = j;
    }
}

/// How loud: a phrase has one loudness, and what sticks out of it is an accent.
fn weigh(all: &mut [Event], bar: u32) {
    let mut last = 9usize;
    let mut i = 0;
    while i < all.len() {
        let b = all[i].at / bar;
        let j = i + all[i..].iter().take_while(|n| n.at / bar == b).count();
        let mut v: Vec<f32> = all[i..j].iter().map(|n| n.loud).collect();
        v.sort_by(f32::total_cmp);
        let mid = v[v.len() / 2];
        // It has to change clearly before it is another word.
        if last > 7 || (LOUD[last].1 - mid).abs() > 0.09 {
            last = (0..8).min_by(|a, b| (LOUD[*a].1 - mid).abs().total_cmp(&(LOUD[*b].1 - mid).abs())).unwrap_or(4);
        }
        let base = LOUD[last].1;
        for n in &mut all[i..j] {
            let by = n.loud - base;
            n.loud = base;
            if by > 0.1 {
                n.mark = if n.mark == Mark::Short { Mark::Hammer } else { Mark::Accent };
            } else if by < -0.2 {
                n.loud = LOUD[last.saturating_sub(2)].1;
            }
        }
        i = j;
    }
}

fn read_bar(t: &str, drums: bool, long: u32) -> Result<Vec<(Event, bool)>, String> {
    let mut out: Vec<(Event, bool)> = Vec::new();
    let (mut at, mut loud, mut chord, mut hairpin) = (0u32, LOUD[4].1, None::<Vec<String>>, None::<(usize, f32)>);
    for w in t.split_whitespace() {
        if let Some(l) = LOUD.iter().find(|l| l.0 == w) {
            // Everything since the hairpin goes from one loudness to the other.
            if let Some((from, was)) = hairpin.take() {
                let (a, b) = (out.get(from).map_or(at, |n| n.0.at), at.max(1));
                out.iter_mut().skip(from).for_each(|n| n.0.loud = was + (l.1 - was) * (n.0.at - a) as f32 / (b - a).max(1) as f32);
            }
            loud = l.1;
            continue;
        }
        if w == "<" || w == ">" {
            hairpin = Some((out.len(), loud));
            continue;
        }
        let mut last = w;
        if let Some(c) = &mut chord {
            let Some((n, rest)) = w.split_once(']') else {
                c.push(w.into());
                continue;
            };
            c.push(n.into());
            last = rest;
        } else if let Some(n) = w.strip_prefix('[') {
            let Some((n, rest)) = n.split_once(']') else {
                chord = Some(vec![n.into()]);
                continue;
            };
            chord = Some(vec![n.into()]);
            last = rest;
        }
        let (what, v) = last.split_once('/').ok_or_else(|| format!("\"{w}\" has no value, like {w}/8"))?;
        let names = chord.take().unwrap_or_else(|| vec![what.into()]);
        let mut v = v;
        let slur = v.strip_suffix(')').inspect(|r| v = r).is_some();
        let tie = v.strip_suffix('~').inspect(|r| v = r).is_some();
        let end = v.find(['\'', '^', '_']).unwrap_or(v.len());
        let mark = MARKS.iter().find(|m| m.1 == &v[end..]).ok_or_else(|| format!("I don't know the sign \"{}\" in \"{w}\"", &v[end..]))?.0;
        let value = VALUES.iter().find(|x| x.1 == &v[..end]).ok_or_else(|| format!("\"{}\" in \"{w}\" isn't a note value", &v[..end]))?.0;
        for n in names.iter().filter(|n| !n.is_empty() && n.as_str() != "r") {
            let (n, held) = n.strip_suffix('~').map_or((n.as_str(), tie), |n| (n, true));
            let p = if drums { DRUMS.iter().find(|d| d.0 == n).map(|d| d.1).or_else(|| pitch(n)) } else { pitch(n) };
            let pitch = p.ok_or_else(|| format!("\"{n}\" isn't {}", if drums { "a drum" } else { "a note" }))?;
            out.push((Event { at, long: value, pitch, loud, mark, slur }, held));
        }
        at += value;
    }
    if chord.is_some() {
        return Err("a chord that begins with [ never ends".into());
    }
    let quarter = |t: u32| format!("{:.3}", t as f32 / Q as f32).trim_end_matches('0').trim_end_matches('.').to_string();
    if at > long || at < long && at > 0 && !t.trim().is_empty() {
        return Err(format!("it has {} quarter notes in it, and the time says {}", quarter(at), quarter(long)));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_is_written_down_and_read_again() {
        let song = crate::tests::song();
        let s = Script::of(&song, (4, 4), &[("VERSE".into(), 1.0, 5.0)]);
        let t = s.text();
        let back = Script::read(&t).unwrap_or_else(|e| panic!("{e}\n{t}"));
        assert_eq!(back.text(), t);
        assert_eq!(back.lines, s.lines, "{t}");
        assert_eq!(s.form, [("VERSE".to_string(), 1, 2)]);
        // Heard again, every note is where it was.
        let again = back.song();
        for (a, b) in song.parts.iter().zip(&again.parts) {
            assert_eq!(a.notes.len(), b.notes.len(), "{}", a.name);
            assert!(a.notes.iter().all(|n| b.notes.iter().any(|m| m.pitch == n.pitch && (m.start - n.start).abs() < 0.03)), "{}", a.name);
        }
    }

    #[test]
    fn everything_that_can_be_written_is_understood() {
        let t = format!(
            "{HEAD}\ntime: 4/4\ntempo: 60\n\n== horn\nkind: other\n1 | p < D4/8 E4/8 F4/4^ f G4/8t A4/8t B4/8t C5/4_~\n2 | C5/2. r/4\n3-4 | = 1-2\n5 | [D4 F#4 Ab4]/1'\n"
        );
        let s = Script::read(&t).unwrap();
        let n = &s.lines[0].notes;
        assert_eq!(n.len(), 7 * 2 + 3, "{n:?}");
        assert_eq!((n[6].long, n[6].mark), (Q * 4, Mark::Held), "tied over the bar");
        assert!(n[0].loud < n[1].loud && n[1].loud < n[2].loud && n[2].loud < n[3].loud);
        assert_eq!(n[14..].iter().map(|n| n.pitch).collect::<Vec<_>>(), [62, 66, 68]);
        let h = s.heard(&s.lines[0]);
        assert!((h[3].start - 2.0).abs() < 1e-3 && (h[4].start - 2.333).abs() < 1e-2);
        for (bad, says) in [
            ("1 | D4/8", "quarter notes"),
            ("1 | H4/1", "isn't a note"),
            ("1 | D4/7", "note value"),
            ("2 | = 2", "before it"),
            ("x | D4/1", "number of a bar"),
        ] {
            let e = Script::read(&format!("{HEAD}\n== a\nkind: other\n{bad}\n")).unwrap_err();
            assert!(e.contains(says) && e.contains("line 4"), "{e}");
        }
    }

    #[test]
    fn another_time_keeps_every_note() {
        let t = format!("{HEAD}\ntime: 4/4\ntempo: 100\nform: A 1-2\n\n== horn\nkind: other\n1 | C4/8 D4/8 E4/4 F4/8 G4/8 A4/4\n2 | C5/1\n");
        let s = Script::read(&t).unwrap();
        let count = |s: &Script| s.lines[0].notes.len();
        let six = s.in_time((6, 8));
        assert_eq!((count(&six), six.bars(), six.form[0].2), (7, 4, 4), "{}", six.text());
        assert!(six.text().contains("C4/4 D4/8 E4/4."), "{}", six.text());
        // As long as it was, and back it is what it was.
        assert!((six.when((six.bars() as u32 * bar((6, 8))) as f32) - s.when((2 * bar((4, 4))) as f32)).abs() < 1e-3);
        assert_eq!(six.in_time((4, 4)).lines, s.lines);
        for time in [(3, 4), (5, 4), (7, 8), (12, 8), (2, 4)] {
            let o = s.in_time(time);
            assert_eq!(count(&o), 7, "{time:?}\n{}", o.text());
            assert_eq!(Script::read(&o.text()).unwrap().lines, o.lines, "{time:?}\n{}", o.text());
        }
    }
}
