//! Patterns: the beats, fills, riffs and lines a song is made of. Each has notes on a grid, the
//! places in the song where it is played, and so the sound behind it. A pattern is kept as text
//! that a person can read and change, and becomes a tab, sheet music, MIDI or sound from there.

use crate::audio::{Clip, RATE};
use crate::rudiments;
use crate::touch::Way;
use crate::{Fault, files, replay};
use decks_score::{BAR, Kind, Note, Part, Song};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// In steps from the start.
    pub at: usize,
    pub len: usize,
    pub pitch: u8,
    pub loud: f32,
}

/// A rudiment on a drum, from a step on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figure {
    pub at: usize,
    pub pitch: u8,
    /// Which one in `rudiments::ALL`.
    pub what: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    pub name: String,
    pub kind: Kind,
    pub bpm: f32,
    /// Steps in a beat.
    pub steps: usize,
    pub bars: usize,
    pub hits: Vec<Hit>,
    /// Set pieces between them, finer than the steps are.
    pub figures: Vec<Figure>,
    /// Where it is played, in seconds: the clearest one first.
    pub places: Vec<(f32, f32)>,
}

const HEAD: &str = "# sue-no-decks pattern 1";
const DRUMS: [(&str, u8); 11] = [
    ("crash", 49),
    ("ride", 51),
    ("open-hat", 46),
    ("hat", 42),
    ("clap", 39),
    ("snare", 38),
    ("stick", 37),
    ("high-tom", 48),
    ("tom", 45),
    ("low-tom", 41),
    ("kick", 36),
];
const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// The nearest of the drums that have a row of their own.
fn drum(pitch: u8) -> u8 {
    match pitch {
        35 | 36 => 36,
        37 => 37,
        39 => 39,
        38 | 40 => 38,
        41 | 43 => 41,
        45 | 47 => 45,
        48 | 50 => 48,
        46 => 46,
        49 | 52 | 55 | 57 => 49,
        51 | 53 | 59 => 51,
        _ => 42,
    }
}

/// What a drum or a note is called.
pub fn row(kind: Kind, pitch: u8) -> String {
    if kind == Kind::Drums {
        return DRUMS.iter().find(|d| d.1 == drum(pitch)).map_or("hat", |d| d.0).into();
    }
    format!("{}{}", NAMES[pitch as usize % 12], i32::from(pitch) / 12 - 1)
}

fn pitch(kind: Kind, name: &str) -> Option<u8> {
    if kind == Kind::Drums {
        return DRUMS.iter().find(|d| d.0 == name).map(|d| d.1);
    }
    let cut = name.find(|c: char| c.is_ascii_digit() || c == '-')?;
    let (note, octave) = name.split_at(cut);
    let flat = |n: &str| Some(NAMES.iter().position(|k| *k == &n[..1])? + 11);
    let at = NAMES.iter().position(|n| n.eq_ignore_ascii_case(note)).or_else(|| if note.ends_with('b') { flat(note) } else { None })?;
    u8::try_from((octave.parse::<i32>().ok()? + 1) * 12 + at as i32 % 12).ok().filter(|p| *p < 128)
}

fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Voice => "voice",
        Kind::Guitar => "guitar",
        Kind::Bass => "bass",
        Kind::Keys => "keys",
        Kind::Drums => "drums",
        Kind::Other => "other",
    }
}

/// How alike two bars are, from 0 to 1. Empty bars are like nothing.
fn alike(kind: Kind, a: &[Hit], b: &[Hit]) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let mut free = vec![true; b.len()];
    let mut sum = 0.0;
    for x in a {
        let near = |y: &Hit| {
            let late = x.at.abs_diff(y.at);
            let same = match (kind, x.pitch == y.pitch) {
                (_, true) => 1.0,
                (Kind::Drums, false) => 0.0,
                // An octave wrong is the most usual way of mishearing.
                _ if x.pitch % 12 == y.pitch % 12 => 0.8,
                _ => 0.0,
            };
            if late > 1 { 0.0 } else { same * (1.0 - 0.4 * late as f32) }
        };
        let best = (0..b.len()).filter(|i| free[*i]).map(|i| (near(&b[i]), i)).max_by(|p, q| p.0.total_cmp(&q.0));
        if let Some((v, i)) = best.filter(|b| b.0 > 0.0) {
            free[i] = false;
            sum += v;
        }
    }
    2.0 * sum / (a.len() + b.len()) as f32
}

/// The notes most of the repeats agree on. One hearing has mistakes; four seldom make the same.
fn agreed(all: &[&[Vec<Hit>]], best: usize, kind: Kind, bar: usize) -> Vec<Hit> {
    let flat =
        |b: &[Vec<Hit>]| -> Vec<Hit> { b.iter().enumerate().flat_map(|(i, h)| h.iter().map(move |h| Hit { at: h.at + i * bar, ..*h })).collect() };
    let all: Vec<Vec<Hit>> = all.iter().map(|b| flat(b)).collect();
    if all.len() < 3 {
        return all[best].clone();
    }
    let has = |b: &[Hit], h: &Hit| b.iter().any(|o| o.at == h.at && o.pitch == h.pitch);
    let mut out: Vec<Hit> = Vec::new();
    for h in all.iter().flatten() {
        if !has(&out, h) && all.iter().filter(|b| has(b, h)).count() * 2 >= all.len() {
            out.push(*h);
        }
    }
    // Repeats that agree on little are not one pattern played cleanly: keep the clearest as it is.
    if out.len() * 2 < all[best].len() { all[best].clone() } else { sorted(out, kind) }
}

fn sorted(mut hits: Vec<Hit>, kind: Kind) -> Vec<Hit> {
    hits.sort_by_key(|h| (h.at, h.pitch));
    hits.dedup_by_key(|h| (h.at, h.pitch));
    // One note stops where the same one is struck again.
    for i in 0..hits.len() {
        let next = hits[i + 1..].iter().find(|n| n.pitch == hits[i].pitch).map_or(usize::MAX, |n| n.at);
        hits[i].len = if kind == Kind::Drums { 1 } else { hits[i].len.min(next - hits[i].at).max(1) };
    }
    hits
}

/// The bars of one instrument, on the grid.
fn bars(song: &Song, part: &Part) -> Vec<Vec<Hit>> {
    let steps = song.steps();
    let bar = steps * BAR;
    let grid = |t: f32| (song.beat(t) * steps as f32).round();
    let last = part.notes.iter().map(|n| grid(n.start)).fold(-1f32, f32::max);
    // Loud and soft are between the notes of one player, however loud they are in the song.
    let mut loud: Vec<f32> = part.notes.iter().map(|n| n.loud).collect();
    loud.sort_by(f32::total_cmp);
    let full = loud.get(loud.len() * 9 / 10).copied().unwrap_or(1.0).max(0.05);
    let mut out = vec![Vec::new(); (last.max(-1.0) + 1.0) as usize / bar + 1];
    for n in part.notes.iter().filter(|n| grid(n.start) >= 0.0) {
        let at = grid(n.start) as usize;
        let len = (grid(n.end) as usize).saturating_sub(at).max(1);
        let pitch = if part.kind == Kind::Drums { drum(n.pitch) } else { n.pitch };
        if let Some(b) = out.get_mut(at / bar) {
            b.push(Hit { at: at % bar, len, pitch, loud: (n.loud / full * 0.85).min(1.0) });
        }
    }
    out.into_iter().map(|b| sorted(b, part.kind)).collect()
}

/// Everything in a song that is worth taking out, most used first for each instrument.
pub fn find(song: &Song) -> Vec<Pattern> {
    song.parts.iter().flat_map(|p| part(song, p)).collect()
}

fn part(song: &Song, part: &Part) -> Vec<Pattern> {
    let all = bars(song, part);
    let (n, kind, steps) = (all.len(), part.kind, song.steps());
    let like: Vec<Vec<f32>> = all.iter().map(|a| all.iter().map(|b| alike(kind, a, b)).collect()).collect();
    // A drummer repeats more exactly than the listener hears a guitar.
    let enough = if kind == Kind::Drums { 0.72 } else { 0.6 };
    let same = |a: usize, b: usize, len: usize| (0..len).all(|k| like[a + k][b + k] >= enough);
    let mut used = vec![false; n];
    let mut found: Vec<(usize, Vec<usize>)> = Vec::new();
    while found.len() < 8 {
        let mut best: Option<(f32, usize, Vec<usize>)> = None;
        for len in [1, 2, 4] {
            for from in 0..(n + 1).saturating_sub(len) {
                let open = |s: usize| (s..s + len).all(|k| !used[k] && !all[k].is_empty());
                // Two bars that are the same are one bar, twice.
                if !open(from) || (len > 1 && same(from, from + len / 2, len / 2)) {
                    continue;
                }
                let (mut at, mut s) = (Vec::new(), from);
                while s + len <= n {
                    if open(s) && same(from, s, len) {
                        at.push(s);
                        s += len;
                    } else {
                        s += 1;
                    }
                }
                let worth = (at.len() * len) as f32 + len as f32 * 0.5;
                if at.len() > 1 && best.as_ref().is_none_or(|b| worth > b.0) {
                    best = Some((worth, len, at));
                }
            }
        }
        let Some((_, len, at)) = best else { break };
        at.iter().for_each(|s| used[*s..*s + len].fill(true));
        found.push((len, at));
    }
    // A fill breaks the beat for a bar: more snare and toms, and then a beat comes back.
    if kind == Kind::Drums && !found.is_empty() {
        let busy = |b: usize| all[b].iter().filter(|h| matches!(h.pitch, 38 | 41 | 45 | 48)).count();
        let mut usual: Vec<usize> = found[0].1.iter().map(|b| busy(*b)).collect();
        usual.sort_unstable();
        let usual = usual[usual.len() / 2];
        let mut fills: Vec<usize> =
            (1..n.saturating_sub(1)).filter(|b| !used[*b] && busy(*b) >= (usual + 2).max(4) && !all[b + 1].is_empty()).collect();
        fills.sort_by_key(|b| std::cmp::Reverse(busy(*b)));
        found.extend(fills.into_iter().take(8).map(|b| (1, vec![b])));
    }
    let (mut beats, mut fills) = (0, 0);
    let long = song.beats.len().saturating_sub(1);
    let time = |bar: usize| song.time((bar * BAR) as f32);
    (found.into_iter())
        .map(|(len, at)| {
            let mean = |i: usize| -> f32 { at.iter().map(|o| (0..len).map(|k| like[at[i] + k][o + k]).sum::<f32>()).sum() };
            let clear = (0..at.len()).max_by(|a, b| mean(*a).total_cmp(&mean(*b))).unwrap_or(0);
            let runs: Vec<&[Vec<Hit>]> = at.iter().map(|s| &all[*s..*s + len]).collect();
            let hits = agreed(&runs, clear, kind, steps * BAR);
            let what = match kind {
                Kind::Drums if at.len() == 1 => {
                    fills += 1;
                    format!("FILL {fills}")
                }
                _ => {
                    beats += 1;
                    format!(
                        "{} {beats}",
                        if kind == Kind::Drums {
                            "BEAT"
                        } else if kind == Kind::Voice {
                            "TUNE"
                        } else {
                            "RIFF"
                        }
                    )
                }
            };
            let mut places: Vec<(f32, f32)> = at.iter().map(|s| (time(*s), time(s + len))).collect();
            places.swap(0, clear);
            let (from, to) = places[0];
            let bpm = if long > 1 && to > from { 60.0 * (len * BAR) as f32 / (to - from) } else { song.tempo() };
            Pattern {
                name: format!("{} {what}", part.name.to_uppercase()),
                kind,
                bpm: (bpm * 10.0).round() / 10.0,
                steps,
                bars: len,
                hits,
                figures: vec![],
                places,
            }
        })
        .collect()
}

/// Any stretch of bars, chosen by hand.
pub fn take(song: &Song, part: &Part, from: usize, bars_: usize) -> Pattern {
    let all = bars(song, part);
    let bar = song.steps() * BAR;
    let hits =
        (all.iter().enumerate().skip(from).take(bars_)).flat_map(|(i, b)| b.iter().map(move |h| Hit { at: h.at + (i - from) * bar, ..*h })).collect();
    let (a, b) = (song.time((from * BAR) as f32), song.time(((from + bars_) * BAR) as f32));
    let bpm = 60.0 * (bars_ * BAR) as f32 / (b - a).max(0.1);
    let name = format!("{} BAR {}", part.name.to_uppercase(), from + 1);
    Pattern {
        name,
        kind: part.kind,
        bpm: (bpm * 10.0).round() / 10.0,
        steps: song.steps(),
        bars: bars_,
        hits: sorted(hits, part.kind),
        figures: vec![],
        places: vec![(a, b)],
    }
}

impl Pattern {
    pub fn long(&self) -> usize {
        self.bars * BAR * self.steps
    }

    /// The pattern as text: a row for each drum or note, a letter for each step.
    pub fn text(&self) -> String {
        let mut rows: Vec<u8> = self.hits.iter().map(|h| h.pitch).collect();
        rows.sort_unstable();
        rows.dedup();
        if self.kind == Kind::Drums {
            rows.sort_by_key(|p| DRUMS.iter().position(|d| d.1 == *p));
        } else {
            rows.reverse();
        }
        let mut out =
            format!("{HEAD}\nname: {}\nkind: {}\nbpm: {}\nsteps: {}\n", self.name.replace('\n', " "), kind_name(self.kind), self.bpm, self.steps);
        let at: Vec<String> = self.places.iter().map(|p| format!("{:.2}-{:.2}", p.0, p.1)).collect();
        if !at.is_empty() {
            out += &format!("played at: {}\n", at.join(", "));
        }
        for f in &self.figures {
            out += &format!("figure: {} on {} at step {}\n", rudiments::ALL[f.what].name, row(self.kind, f.pitch), f.at + 1);
        }
        out += "# X loud, x normal, o soft, - rings on, . nothing. A | after every bar.\n\n";
        for p in rows {
            let mut line = vec!['.'; self.long()];
            for h in self.hits.iter().filter(|h| h.pitch == p && h.at < self.long()) {
                line[h.at] = if h.loud >= 0.75 {
                    'X'
                } else if h.loud >= 0.4 {
                    'x'
                } else {
                    'o'
                };
                let end = (h.at + h.len).min(line.len());
                line[h.at + 1..end].fill('-');
            }
            let cells: Vec<String> = line.chunks(self.steps * BAR).map(|c| c.iter().collect()).collect();
            out += &format!("{:<9}|{}|\n", row(self.kind, p), cells.join("|"));
        }
        out
    }

    /// Text back to a pattern. What is wrong is said with its line, so it can be put right.
    pub fn read(text: &str) -> Result<Pattern, Fault> {
        let mut p =
            Pattern { name: "PATTERN".into(), kind: Kind::Other, bpm: 100.0, steps: 4, bars: 0, hits: vec![], figures: vec![], places: vec![] };
        let mut long = 0;
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            let bad = |why: String| Fault::deck(format!("Line {}: {why}", n + 1));
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((name, cells)) = line.split_once('|') else {
                let (k, v) = line.split_once(':').ok_or_else(|| bad(format!("\"{line}\" is neither a row of steps nor a setting")))?;
                let v = v.trim();
                match k.trim() {
                    "name" => p.name = v.into(),
                    "kind" => {
                        let all = [Kind::Voice, Kind::Guitar, Kind::Bass, Kind::Keys, Kind::Drums, Kind::Other];
                        p.kind = all
                            .into_iter()
                            .find(|k| kind_name(*k) == v)
                            .ok_or_else(|| bad(format!("there is no kind \"{v}\". It can be drums, bass, guitar, keys, voice or other")))?;
                    }
                    "bpm" => p.bpm = v.parse().ok().filter(|b| (20.0..=400.0).contains(b)).ok_or_else(|| bad("bpm is from 20 to 400".into()))?,
                    "steps" => {
                        p.steps = v.parse().ok().filter(|s| (1..=12).contains(s)).ok_or_else(|| bad("steps is from 1 to 12, in one beat".into()))?
                    }
                    "played at" => {
                        p.places = v
                            .split(',')
                            .filter_map(|s| s.trim().split_once('-'))
                            .filter_map(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
                            .collect();
                    }
                    "figure" => {
                        let say = || {
                            bad(format!(
                                "\"{v}\" should be like: OPEN FIVE on snare at step 13. There are {}",
                                rudiments::ALL.map(|r| r.name).join("; ")
                            ))
                        };
                        let (what, rest) = v.rsplit_once(" on ").ok_or_else(say)?;
                        let (drum, at) = rest.split_once(" at step ").ok_or_else(say)?;
                        let at = at.trim().parse::<usize>().ok().and_then(|a| a.checked_sub(1)).ok_or_else(say)?;
                        let pitch = pitch(Kind::Drums, drum.trim()).ok_or_else(say)?;
                        p.figures.push(Figure { at, pitch, what: rudiments::named(what).ok_or_else(say)? });
                    }
                    other => return Err(bad(format!("I don't know the setting \"{other}\""))),
                }
                continue;
            };
            let note = pitch(p.kind, name.trim()).ok_or_else(|| {
                bad(if p.kind == Kind::Drums {
                    format!("there is no drum \"{}\". There are {}", name.trim(), DRUMS.map(|d| d.0).join(", "))
                } else {
                    format!("\"{}\" isn't a note, such as E2 or F#3", name.trim())
                })
            })?;
            let mut at = 0;
            let mut on: Option<usize> = None;
            for c in cells.chars().filter(|c| *c != '|' && *c != ' ') {
                let loud = match c {
                    'X' => 0.9,
                    'x' => 0.6,
                    'o' | 'O' => 0.3,
                    '-' => {
                        if let Some(i) = on {
                            p.hits[i].len += 1;
                        }
                        at += 1;
                        continue;
                    }
                    '.' => {
                        on = None;
                        at += 1;
                        continue;
                    }
                    c => return Err(bad(format!("\"{c}\" means nothing here. Use X, x, o, - and ."))),
                };
                on = Some(p.hits.len());
                p.hits.push(Hit { at, len: 1, pitch: note, loud });
                at += 1;
            }
            long = long.max(at);
        }
        if p.kind != Kind::Drums && !p.figures.is_empty() {
            return Err(Fault::deck("Only drums have figures"));
        }
        if p.hits.is_empty() && p.figures.is_empty() {
            return Err(Fault::deck("There are no notes in that pattern"));
        }
        let last = p.figures.iter().map(|f| f.at + 1).max().unwrap_or(0);
        p.bars = long.max(last).div_ceil(p.steps * BAR);
        p.hits = sorted(p.hits, p.kind);
        Ok(p)
    }

    /// As a song of its own, for tab, sheet music and MIDI.
    pub fn song(&self) -> Song {
        let beat = 60.0 / self.bpm;
        let step = beat / self.steps as f32;
        let note = |h: &Hit| Note { start: h.at as f32 * step, end: (h.at + h.len) as f32 * step, pitch: h.pitch, loud: h.loud };
        let mut notes: Vec<Note> = self.hits.iter().map(note).collect();
        self.phrase(&mut notes);
        let all = self.long() as f32 * step;
        for f in &self.figures {
            for s in rudiments::ALL[f.what].strokes(self.bpm) {
                // What comes before the first beat, or lands after the last, is heard as it goes round.
                let start = (f.at as f32 * step + s.at * beat).rem_euclid(all);
                let start = if all - start < 1e-3 { 0.0 } else { start };
                notes.push(Note { start, end: start + step * 0.5, pitch: f.pitch, loud: s.loud });
            }
        }
        notes.sort_by(|a, b| a.start.total_cmp(&b.start));
        Song {
            title: self.name.clone(),
            artist: String::new(),
            beats: (0..=self.bars * BAR).map(|i| i as f32 * beat).collect(),
            parts: vec![Part { name: self.name.clone(), kind: self.kind, notes }],
        }
    }

    /// Strokes in a row that all say the same are played hand to hand, and grow towards what follows.
    /// Where the song or the person made them different, that stays.
    fn phrase(&self, notes: &mut [Note]) {
        if self.kind != Kind::Drums {
            return;
        }
        for pitch in [38, 41, 45, 48] {
            let on: Vec<usize> = (0..self.hits.len()).filter(|i| self.hits[*i].pitch == pitch).collect();
            for run in on.chunk_by(|a, b| self.hits[*b].at == self.hits[*a].at + 1 && (self.hits[*b].loud - self.hits[*a].loud).abs() < 0.005) {
                let n = run.len();
                for (k, i) in run.iter().enumerate().filter(|_| n > 2) {
                    notes[*i].loud *= (0.85 + 0.2 * k as f32 / (n - 1) as f32) * if k % 2 == 1 { 0.95 } else { 1.0 };
                }
            }
        }
    }

    /// The steps a figure takes up. It may go on at the front.
    fn spans(&self, f: &Figure) -> impl Fn(usize) -> bool + use<> {
        let (long, at, n) = (self.long().max(1), f.at, (rudiments::ALL[f.what].beats() * self.steps as f32).ceil() as usize);
        move |step| (step + long - at % long) % long <= n
    }

    /// The figure on a step of a drum.
    pub fn figure(&self, at: usize, pitch: u8) -> Option<usize> {
        self.figures.iter().position(|f| f.pitch == pitch && self.spans(f)(at))
    }

    /// Put a rudiment on a drum, in the place of what is there. On top of a figure it takes that away.
    pub fn put(&mut self, at: usize, pitch: u8, what: usize) {
        if at >= self.long() || self.kind != Kind::Drums || rudiments::ALL[what].beats() >= self.beats() as f32 {
            return;
        }
        if let Some(i) = self.figure(at, pitch) {
            self.figures.remove(i);
            return;
        }
        let f = Figure { at, pitch, what };
        let mine = self.spans(&f);
        self.hits.retain(|h| h.pitch != pitch || !mine(h.at));
        let mut others = std::mem::take(&mut self.figures);
        others.retain(|o| {
            let theirs = self.spans(o);
            o.pitch != pitch || !(0..self.long()).any(|s| mine(s) && theirs(s))
        });
        others.push(f);
        others.sort_by_key(|f| (f.at, f.pitch));
        self.figures = others;
    }

    /// The rows to show, from the top: every drum, or the notes around the ones that are played.
    pub fn rows(&self, most: usize) -> Vec<u8> {
        if self.kind == Kind::Drums {
            return DRUMS.iter().map(|d| d.1).collect();
        }
        let (low, high) = self.hits.iter().fold((127u8, 0u8), |(l, h), n| (l.min(n.pitch), h.max(n.pitch)));
        if self.hits.is_empty() {
            return (48..=60).rev().collect();
        }
        if usize::from(high - low) < most {
            let spare = most - usize::from(high - low) - 1;
            let (up, down) = ((spare / 2).min(2) as u8, (spare - (spare / 2).min(2)).min(2) as u8);
            return (low.saturating_sub(down)..=(high + up).min(127)).rev().collect();
        }
        // Too far apart to show the ones between.
        let mut all: Vec<u8> = self.hits.iter().map(|h| h.pitch).collect();
        all.sort_unstable();
        all.dedup();
        all.into_iter().rev().take(most).collect()
    }

    /// Press a step: nothing, normal, loud, soft, and nothing again.
    pub fn press(&mut self, at: usize, pitch: u8) {
        if at >= self.long() {
            return;
        }
        if let Some(i) = self.figure(at, pitch) {
            self.figures.remove(i);
            return;
        }
        match self.hits.iter().position(|h| h.pitch == pitch && (h.at..h.at + h.len).contains(&at)) {
            None => self.hits.push(Hit { at, len: 1, pitch, loud: 0.6 }),
            Some(i) if self.hits[i].loud < 0.4 => {
                self.hits.remove(i);
            }
            Some(i) => self.hits[i].loud = if self.hits[i].loud >= 0.75 { 0.3 } else { 0.9 },
        }
        self.hits = sorted(std::mem::take(&mut self.hits), self.kind);
    }

    pub fn beats(&self) -> usize {
        self.bars * BAR
    }

    /// The real sound of it, out of the track it was heard on.
    pub fn sound(&self, track: &Clip) -> Option<Clip> {
        self.cut(track, 0.0)
    }

    /// The same from a file, without reading all of it.
    pub fn sound_in(&self, track: &Path) -> Result<Clip, Fault> {
        let gone = || Fault::deck("That place isn't in the track any more");
        let (from, to) = *self.places.first().ok_or_else(gone)?;
        self.cut(&Clip::part(track, from, to)?, from.max(0.0)).ok_or_else(gone)
    }

    /// `track` begins at `start`.
    fn cut(&self, track: &Clip, start: f32) -> Option<Clip> {
        let (from, to) = *self.places.first()?;
        let at = |t: f32| ((t - start).max(0.0) * RATE as f32) as usize;
        let end = at(to).min(track.frames.len());
        if at(from) + RATE as usize / 20 > end {
            return None;
        }
        let mut c = track.slice(at(from)..end);
        let edge = (RATE as usize / 200).min(c.frames.len() / 4);
        c.fade(0..edge, false);
        let n = c.frames.len();
        c.fade(n - edge..n, true);
        Some(c)
    }

    /// The same length again on recorded instruments, looping cleanly. `music` picks which ones, and
    /// `how` in which style they play and what they go through.
    pub fn play(&self, root: &Path, music: &str, how: Way, turn: usize) -> Result<(Clip, Vec<String>), Fault> {
        let (mut c, by) = replay::phrase(&self.song(), root, music, how, turn)?;
        let long = (self.beats() as f32 * 60.0 / self.bpm * RATE as f32).round() as usize;
        // What still rings at the end goes round to the beginning, as it would in a loop.
        let tail = c.frames.split_off(long.min(c.frames.len()));
        c.frames.resize(long, [0.0; 2]);
        for (f, t) in c.frames.iter_mut().zip(tail) {
            *f = [f[0] + t[0], f[1] + t[1]];
        }
        let n = c.frames.len();
        c.normalise(0..n);
        Ok((c, by))
    }

    /// Up or down by half notes. Drums stay what they are.
    pub fn moved(mut self, by: i32) -> Pattern {
        if self.kind != Kind::Drums {
            self.hits.iter_mut().for_each(|h| h.pitch = (i32::from(h.pitch) + by).clamp(0, 127) as u8);
        }
        self
    }

    /// Write everything about it next to each other, and say what was written.
    pub fn save(&self, dir: &Path) -> Result<Vec<std::path::PathBuf>, Fault> {
        let name = files::safe_name(&self.name);
        let song = self.song();
        let mut out =
            vec![("txt", self.text().into_bytes()), ("mid", decks_score::midi(&song)), ("musicxml", decks_score::musicxml(&song).into_bytes())];
        out.push(("gp5", decks_score::gp5(&song)));
        let mut said = Vec::new();
        for (end, bytes) in out {
            let to = dir.join(format!("{name}.{end}"));
            crate::write_file(&to, &bytes, false).map_err(|e| Fault::deck(format!("Can't write {}: {e}", to.display())))?;
            said.push(to);
        }
        Ok(said)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(kind: Kind, bars: &[&[(usize, u8)]]) -> Song {
        let step = 0.125;
        let notes = (bars.iter().enumerate()).flat_map(|(b, h)| h.iter().map(move |(at, p)| (b * 16 + at, *p))).map(|(at, pitch)| Note {
            start: 1.0 + at as f32 * step + 0.01,
            end: 1.0 + (at + 2) as f32 * step,
            pitch,
            loud: 0.8,
        });
        let beats = (0..=bars.len() * 4).map(|i| 1.0 + i as f32 * 0.5).collect();
        Song { title: "T".into(), artist: String::new(), beats, parts: vec![Part { name: "Part".into(), kind, notes: notes.collect() }] }
    }

    const BEAT: &[(usize, u8)] = &[(0, 36), (0, 42), (4, 38), (4, 42), (8, 36), (8, 42), (12, 38), (12, 42)];
    const FILL: &[(usize, u8)] = &[(0, 36), (4, 38), (6, 38), (8, 48), (10, 48), (12, 45), (13, 45), (14, 41), (15, 41)];

    #[test]
    fn a_beat_and_its_fill_are_told_apart() {
        let all = find(&song(Kind::Drums, &[BEAT, BEAT, BEAT, FILL, BEAT, BEAT]));
        let names: Vec<_> = all.iter().map(|p| (p.name.as_str(), p.places.len(), p.hits.len())).collect();
        assert_eq!(names, [("PART BEAT 1", 5, 8), ("PART FILL 1", 1, 9)]);
        assert_eq!(all[1].places, [(7.0, 9.0)]);
        assert_eq!(all[0].bpm, 120.0);
    }

    #[test]
    fn a_riff_of_two_bars_is_one_and_mishearings_are_voted_out() {
        let a: &[(usize, u8)] = &[(0, 40), (4, 40), (6, 43), (8, 45), (12, 40)];
        let b: &[(usize, u8)] = &[(0, 38), (4, 38), (6, 41), (8, 43), (12, 47)];
        let wrong: &[(usize, u8)] = &[(0, 40), (4, 40), (6, 43), (8, 45), (12, 40), (14, 66)];
        let all = find(&song(Kind::Guitar, &[a, b, wrong, b, a, b]));
        assert_eq!((all.len(), all[0].bars, all[0].places.len(), all[0].hits.len()), (1, 2, 3, 10));
        assert!(all[0].hits.iter().all(|h| h.pitch != 66));
    }

    #[test]
    fn the_text_can_be_read_back_and_says_what_is_wrong() {
        let all = find(&song(Kind::Drums, &[BEAT, BEAT, FILL, BEAT]));
        let p = &all[1];
        let t = p.text();
        assert!(t.contains("snare    |....X.X.........|"), "{t}");
        let back = Pattern::read(&t).unwrap();
        assert_eq!(back.text(), t);
        let e = Pattern::read("kind: drums\nkick |x...\nbongo |x...").unwrap_err().text;
        assert!(e.starts_with("Line 3: there is no drum \"bongo\""), "{e}");
        let g = Pattern::read("kind: bass\nbpm: 90\nE2 |x---..o.|\nBb1 |....x...|").unwrap();
        assert_eq!(g.hits.iter().map(|h| (h.at, h.len, h.pitch)).collect::<Vec<_>>(), [(0, 4, 40), (4, 1, 34), (6, 1, 40)]);
        assert_eq!(g.moved(2).hits[0].pitch, 42);
        let mut p = back;
        let many = p.hits.len();
        let loud = |p: &Pattern| p.hits.iter().find(|h| h.at == 3 && h.pitch == 42).map(|h| h.loud);
        let seen: Vec<_> = (0..4)
            .map(|_| {
                p.press(3, 42);
                loud(&p)
            })
            .collect();
        assert_eq!((seen, p.hits.len()), (vec![Some(0.6), Some(0.9), Some(0.3), None], many));
    }

    #[test]
    fn it_becomes_notes_and_keeps_its_length() {
        let p = Pattern::read("kind: guitar\nbpm: 120\nE2 |X---X---X---X---|").unwrap();
        let s = p.song();
        assert_eq!((s.beats.len(), s.parts[0].notes.len(), s.write().staves[0].bars.len()), (5, 4, 1));
        let track = Clip { frames: vec![[0.5; 2]; RATE as usize * 4] };
        assert!(p.sound(&track).is_none());
        let p = Pattern { places: vec![(1.0, 3.0)], ..p };
        assert_eq!(p.sound(&track).unwrap().frames.len(), RATE as usize * 2);
    }

    #[test]
    fn a_rudiment_is_put_on_a_drum_and_played_finer_than_the_steps() {
        let mut p = Pattern::read("kind: drums\nbpm: 100\nsnare |....X.....xxx...|\nkick |X.......X.......|").unwrap();
        let of = |n: &str| rudiments::named(n).unwrap();
        p.put(12, 38, of("OPEN FIVE"));
        assert!(p.hits.iter().all(|h| h.pitch != 38 || h.at < 12), "what was there makes way");
        let t = p.text();
        assert!(t.contains("figure: OPEN FIVE on snare at step 13"), "{t}");
        assert_eq!(Pattern::read(&t).unwrap().text(), t);
        let snare = |p: &Pattern| p.song().parts[0].notes.iter().filter(|n| n.pitch == 38).map(|n| (n.start, n.loud)).collect::<Vec<_>>();
        let five = snare(&p).split_off(3);
        assert_eq!(five.len(), 5);
        assert!(five.windows(2).all(|w| (w[1].0 - w[0].0 - 0.075).abs() < 1e-4) && five[4].1 > five[3].1 + 0.2);
        // A flam on the first beat has its light note at the end of the round.
        p.put(0, 38, of("FLAM"));
        let all = snare(&p);
        assert!(all[0].0 == 0.0 && all.last().unwrap().0 > 2.36 && all.last().unwrap().1 < 0.4, "{all:?}");
        // Again on the same place takes it away, and so does a click anywhere on it.
        p.put(0, 38, of("FLAM"));
        p.press(14, 38);
        assert!(p.figures.is_empty());
        // One that comes over the end goes on at the front, and two never sound at once.
        p.put(14, 38, of("OPEN NINE"));
        assert_eq!((p.figure(1, 38), p.figure(3, 38), p.figure(1, 36)), (Some(0), None, None));
        p.put(12, 38, of("CLOSED FIVE"));
        assert_eq!(p.figures.len(), 1);
        for r in 0..rudiments::ALL.len() {
            let mut p = Pattern::read("kind: drums\nbpm: 90\nkick |X...|....|").unwrap();
            p.put(4, 38, r);
            let s = p.song();
            assert!(p.figures.len() == 1 && s.parts[0].notes.iter().all(|n| (0.0..5.34).contains(&n.start)));
            assert!(!decks_score::gp5(&s).is_empty() && !decks_score::midi(&s).is_empty() && !decks_score::musicxml(&s).is_empty());
        }
        assert!(Pattern::read("kind: drums\nfigure: SOMETHING on snare at step 1\nkick |X...|").unwrap_err().text.contains("OPEN FIVE"));
    }

    #[test]
    fn equal_strokes_go_hand_to_hand_and_what_was_played_stays() {
        let loud = |t: &str| Pattern::read(t).unwrap().song().parts[0].notes.iter().map(|n| n.loud).collect::<Vec<_>>();
        let run = loud("kind: drums\nsnare |xxxxX...|");
        assert!(run[2] > run[0] && run[1] < run[2] && run[3] > run[1] && run[4] == 0.9, "{run:?}");
        assert_eq!(loud("kind: drums\nsnare |XxoX....|"), [0.9, 0.6, 0.3, 0.9]);
    }
}
