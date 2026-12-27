//! Plays a song again on recorded instruments. A song sheet (docs/song-sheet.md) says what plays,
//! a MIDI file which notes, and the song's own separate tracks how loud each was. The voice stays
//! the one from the song. Only sounds whose licence is known are used.

use crate::audio::{Clip, Frame, RATE, resample};
use crate::recipe::RECIPES;
use crate::{Fault, shelf};
use decks_score::{Note, Track};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Deserialize)]
pub struct Sheet {
    pub title: String,
    #[serde(default)]
    pub music: String,
    #[serde(default)]
    pub stems: BTreeMap<String, PathBuf>,
    pub score: Option<PathBuf>,
    #[serde(default)]
    pub parts: Vec<Section>,
    pub instruments: Vec<Player>,
    /// Stretches of the song's own tracks that stay as they are.
    #[serde(default)]
    pub keep: Vec<Keep>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Keep {
    pub track: String,
    pub from: f32,
    pub to: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Section {
    pub name: String,
    pub from: f32,
    pub to: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Player {
    pub name: String,
    pub kind: String,
    pub role: String,
    pub sound: Feel,
    pub describe: String,
    #[serde(default)]
    pub parts: Vec<String>,
    /// The tracks it is on, by the names they have in `stems` and in the score.
    #[serde(default)]
    pub tracks: Vec<String>,
    #[serde(default = "middle")]
    pub loud: f32,
}

fn middle() -> f32 {
    3.0
}

/// Each from 1, the least, to 5.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Feel {
    pub bright: f32,
    pub rings: f32,
    pub rough: f32,
}

/// A sound in the catalogue that tools/sounds.py writes.
struct Row {
    path: String,
    kind: String,
    feel: [f32; 3],
}

const TUNED: [&str; 8] = ["bass", "guitar", "keys", "organ", "pads", "synth", "strings", "wind"];

/// Words in a description, and what the packs call the same thing.
const SAME: [(&[&str], &[&str]); 22] = [
    (&["distort", "overdriv", "fuzz", "dirty"], &["distort", "/dist"]),
    (&["clean"], &["clean", "jazz"]),
    (&["muted", "choked", "chug", "staccato"], &["/stac", "mute", " stac", " short"]),
    (&["acoustic"], &["acoustic", "emily"]),
    (&["nylon", "spanish", "classical"], &["spanish"]),
    (&["pick", "plectrum"], &["/pick"]),
    (&["upright", "contrabass"], &["double bass", "meatbass", "contrabass"]),
    (&["bow"], &["arco", "bowed"]),
    (&["slap"], &["slap"]),
    (&["choir", "voices"], &["choir"]),
    (&["electric-piano", "rhodes", "wurli"], &["rhodes", "e-pianos"]),
    (&["piano", "grand"], &["piano", "steinway", "kawai"]),
    (&["brush"], &["brush"]),
    (&["808"], &["808"]),
    (&["rim", "rimshot", "sidestick"], &["rim", "stick"]),
    (&["organ", "church"], &["organ"]),
    (&["trumpet"], &["/trumpet"]),
    (&["music-box", "bells", "glockenspiel"], &["glock", "vibraphone"]),
    (&["violin", "fiddle"], &["violin"]),
    (&["cello"], &["cello"]),
    (&["orchestra"], &["chamber orchestra", "versilian"]),
    (&["saxophone", "sax", "flute", "clarinet", "oboe"], &["saxophone", "flute", "clarinet", "oboe"]),
];

/// What is said about an instrument, without what it is said not to be.
fn said(p: &Player) -> Vec<String> {
    let text = format!("{}. {}", p.name, p.describe).to_lowercase();
    let text = text.replace("electric piano", "electric-piano").replace("music box", "music-box");
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric() && c != '-').filter(|w| !w.is_empty()).collect();
    (words.iter().enumerate())
        .filter(|(i, _)| !words[i.saturating_sub(2)..*i].iter().any(|w| ["not", "no", "never", "without"].contains(w)))
        .map(|(_, w)| (*w).to_string())
        .collect()
}

/// One line of a CSV file, in which a field with a comma in it stands between quotes.
fn fields(line: &str) -> Vec<String> {
    let (mut out, mut quoted) = (vec![String::new()], false);
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(String::new()),
            _ => out.last_mut().into_iter().for_each(|f| f.push(c)),
        }
    }
    out
}

fn catalogue(root: &Path) -> Result<Vec<Row>, Fault> {
    let file = root.join("CATALOGUE.csv");
    let text = std::fs::read_to_string(&file).map_err(|e| Fault::deck(format!("I can't read {}: {e}", file.display())))?;
    let mut lines = text.lines();
    let head = fields(lines.next().unwrap_or_default());
    let at = |k: &str| head.iter().position(|h| h == k);
    let (Some(path), Some(half), Some(kind), Some(b), Some(l), Some(r)) =
        (at("path"), at("half"), at("kind"), at("bright"), at("rings"), at("rough"))
    else {
        return Err(Fault::deck("The sound catalogue is an old one. Run tools/sounds.py catalogue"));
    };
    let rows = lines.map(fields).filter(|f| f.get(half).is_some_and(|h| h == "free"));
    Ok(rows
        .filter_map(|f| {
            let n = |i: usize| f.get(i)?.parse::<f32>().ok();
            Some(Row { path: f.get(path)?.clone(), kind: f.get(kind)?.clone(), feel: [n(b)?, n(l)?, n(r)?] })
        })
        .collect())
}

/// `kick_v11_r2.flac` is the second recording of the eleventh loudness of `kick`.
fn layer(path: &str) -> (&str, u32, u32) {
    let stem = path.rsplit_once('.').map_or(path, |p| p.0);
    let number = |s: &str, k: char| s.strip_prefix(k).and_then(|n| n.parse().ok());
    let (rest, r) = stem.rsplit_once('_').and_then(|(a, b)| Some((a, number(b, 'r')?))).unwrap_or((stem, 1));
    let (rest, v) = rest.rsplit_once('_').and_then(|(a, b)| Some((a, number(b, 'v')?))).unwrap_or((rest, 1));
    (rest, v, r)
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |p| p.0)
}

/// The key a recording was made at: the number its name starts with.
fn key(path: &str) -> Option<i32> {
    path.rsplit('/').next()?.get(..3)?.parse().ok()
}

/// What could play this, nearest first, and one from each pack. Instruments with notes are judged
/// whole and named by their folder; a drum is all the recordings of one drum.
fn nearest<'a>(rows: &'a [Row], p: &Player, music: &str, notes: &[Note]) -> Vec<&'a str> {
    let g: Vec<&Row> = rows.iter().filter(|r| r.kind == p.kind).collect();
    let tuned = TUNED.contains(&p.kind.as_str());
    // By place among the others: "bright" for a kick isn't "bright" for a cymbal.
    let mut place = vec![[0f32; 3]; g.len()];
    (0..3).for_each(|k| {
        let mut order: Vec<usize> = (0..g.len()).collect();
        order.sort_by(|a, b| g[*a].feel[k].total_cmp(&g[*b].feel[k]));
        order.iter().enumerate().for_each(|(at, i)| place[*i][k] = at as f32 / (g.len().max(2) - 1) as f32);
    });
    let mut sets: BTreeMap<&str, (Vec<[f32; 3]>, Vec<i32>)> = BTreeMap::new();
    for (r, at) in g.iter().zip(&place) {
        let name = if tuned { folder(&r.path) } else { layer(&r.path).0 };
        let s = sets.entry(name).or_default();
        s.0.push(*at);
        s.1.extend(key(&r.path));
    }
    if tuned {
        // Three notes aren't an instrument.
        sets.retain(|_, s| s.1.iter().collect::<BTreeSet<_>>().len() >= 6);
    }
    let want = [p.sound.bright, p.sound.rings, p.sound.rough].map(|v| (v - 1.0) / 4.0);
    let words = said(p);
    let heard = |l: &[&str]| words.iter().any(|w| l.iter().any(|o| w.starts_with(o)));
    let mut all: Vec<(f32, &str)> = (sets.iter())
        .map(|(name, (at, keys))| {
            let low = format!("{}/", name.to_lowercase());
            let mean = |k: usize| at.iter().map(|a| a[k]).sum::<f32>() / at.len() as f32;
            let mut off: f32 = (0..3).map(|k| (mean(k) - want[k]).powi(2)).sum();
            off -= 0.25 * SAME.iter().filter(|(ours, theirs)| heard(ours) && theirs.iter().any(|t| low.contains(t))).count() as f32;
            // What it is called says more than how it is described.
            let called = p.name.to_lowercase();
            off -= 0.5
                * SAME.iter().filter(|(ours, theirs)| ours.iter().any(|o| called.contains(o)) && theirs.iter().any(|t| low.contains(t))).count()
                    as f32;
            // The drums that suit the music: real ones for metal, machines for techno.
            let kits = RECIPES.iter().find(|r| r.name == music).map_or("", |r| r.like);
            let band = !heard(&["orchestra"]);
            off -= if p.role == "drums" && band && kits.split('|').any(|k| !k.is_empty() && low.contains(k)) { 0.4 } else { 0.0 };
            // A bass guitar isn't a double bass.
            let wood = ["contrabass", "double bass", "meatbass", "/ergo/", "arco"].iter().any(|w| low.contains(w));
            off += if p.kind == "bass" && wood && !heard(&["upright", "contrabass", "double", "bow", "standup"]) { 0.5 } else { 0.0 };
            // Ghost notes only go between others.
            off += if low.contains("ghost") && !heard(&["ghost"]) { 1.0 } else { 0.0 };
            // Stretched too far from where it was recorded, nothing sounds like itself.
            if tuned && !notes.is_empty() {
                let far = |n: &Note| keys.iter().map(|k| (k - i32::from(n.pitch)).abs()).min().unwrap_or(99);
                off += notes.iter().map(|n| (far(n) - 3).clamp(0, 24) as f32).sum::<f32>() / notes.len() as f32 * 0.1;
            }
            (off, *name)
        })
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut packs = BTreeSet::new();
    all.retain(|(_, n)| packs.insert(n.split('/').nth(1)));
    all.into_iter().map(|a| a.1).collect()
}

fn voice(name: &str) -> bool {
    ["voc", "voice", "choir", "shout"].iter().any(|k| name.to_lowercase().contains(k))
}

/// The drum a note of a drum track means.
fn drum(pitch: u8) -> &'static str {
    match pitch {
        35 | 36 => "kick",
        37 | 38 | 40 => "snare",
        39 => "clap",
        42 | 44 => "hat",
        46 => "open-hat",
        41 | 43 | 45 | 47 | 48 | 50 => "tom",
        49 | 52 | 55 | 57 => "crash",
        51 | 53 | 59 => "ride",
        _ => "percussion",
    }
}

/// Whether a line called this can be this instrument's.
fn fits(line: &str, kind: &str) -> bool {
    let line = line.to_lowercase();
    let has = |l: &[&str]| l.iter().any(|w| line.contains(w));
    match kind {
        "guitar" => has(&["guitar", "gtr", "banjo"]),
        "bass" => has(&["bass"]),
        "keys" | "organ" => has(&["piano", "key", "organ", "other"]),
        "effects" | "hits" => line == "fx" || has(&["effect"]),
        "strings" => has(&["string", "violin", "cello", "other"]),
        "wind" => has(&["wind", "brass", "trumpet", "sax", "flute", "other"]),
        "synth" | "pads" => has(&["synth", "pad", "other"]),
        _ => false,
    }
}

/// Whether an instrument is on a line of the score or a track of the song.
fn on(p: &Player, line: &str) -> bool {
    if p.tracks.is_empty() { !voice(line) && fits(line, &p.kind) } else { p.tracks.iter().any(|t| t.eq_ignore_ascii_case(line)) }
}

/// Which player gets each note. A note is played once, by somebody who is playing at that moment.
fn share(sheet: &Sheet, tracks: &[Track]) -> Vec<Vec<Note>> {
    let who = &sheet.instruments;
    let mut out = vec![Vec::new(); who.len()];
    let plays = |i: usize, t: f32| {
        let p = &who[i].parts;
        p.is_empty() || sheet.parts.iter().any(|s| p.contains(&s.name) && s.from <= t && t < s.to)
    };
    for t in tracks {
        for n in &t.notes {
            let of = |ok: &dyn Fn(&Player) -> bool| (0..who.len()).filter(|i| ok(&who[*i])).collect::<Vec<_>>();
            let now = |l: Vec<usize>| l.into_iter().filter(|i| plays(*i, n.start)).collect::<Vec<_>>();
            let from = if t.drums {
                let named = drum(n.pitch);
                let own = of(&|p| p.role == "drums" && p.kind == named);
                // The score only tells a few drums apart. If that one isn't playing here, what was
                // heard is whatever does: a ride for a hat, a clap or a tick for a snare.
                let near: &[&str] = match named {
                    "hat" | "open-hat" | "ride" | "crash" => &["hat", "open-hat", "ride", "crash", "percussion"],
                    "snare" | "clap" => &["snare", "clap", "percussion", "tom"],
                    "tom" => &["tom"],
                    _ => &[],
                };
                let mut l = now(own.clone());
                for k in near {
                    if l.is_empty() {
                        l = now(of(&|p| p.role == "drums" && p.kind == *k));
                    }
                }
                if l.is_empty() { own } else { l }
            } else {
                let all = of(&|p| p.role != "drums" && p.role != "voice" && on(p, &t.name));
                let l = now(all.clone());
                // Where the sheet says who is on a track, a note at another time leaked in.
                if l.is_empty() { all.into_iter().filter(|i| who[*i].tracks.is_empty()).collect() } else { l }
            };
            // A lead takes the high notes, and the chords the rest.
            let lead = |i: &&usize| who[**i].role == "lead";
            let one = if n.pitch >= 64 { from.iter().find(lead) } else { from.iter().find(|i| !lead(i)) };
            if let Some(i) = one.or(from.first()) {
                out[*i].push(*n);
            }
        }
    }
    out
}

/// The recordings of one instrument, read when they are first needed.
struct Sampler<'a> {
    root: &'a Path,
    /// Key, how hard, which of the same, and the file.
    all: Vec<(i32, u32, u32, &'a str)>,
    tuned: bool,
    ready: HashMap<(usize, i32), Vec<Frame>>,
    turn: usize,
}

impl<'a> Sampler<'a> {
    fn new(root: &'a Path, rows: &'a [Row], name: &str, tuned: bool) -> Sampler<'a> {
        let own = rows.iter().filter(|r| if tuned { folder(&r.path) == name } else { layer(&r.path).0 == name });
        let all = own.filter_map(|r| {
            let (_, v, n) = layer(&r.path);
            Some((if tuned { key(&r.path)? } else { 0 }, v, n, r.path.as_str()))
        });
        Sampler { root, all: all.collect(), tuned, ready: HashMap::new(), turn: 0 }
    }

    /// The recording for a note, already at the right pitch.
    fn sound(&mut self, n: &Note) -> Option<&[Frame]> {
        let want = if self.tuned { i32::from(n.pitch) } else { 0 };
        let near = self.all.iter().map(|s| s.0).min_by_key(|k| (k - want).abs())?;
        let mut hard: Vec<u32> = self.all.iter().filter(|s| s.0 == near).map(|s| s.1).collect();
        hard.sort_unstable();
        hard.dedup();
        let v = hard[((n.loud * hard.len() as f32) as usize).min(hard.len() - 1)];
        let same: Vec<usize> = (0..self.all.len()).filter(|i| self.all[*i].0 == near && self.all[*i].1 == v).collect();
        // Never the same recording twice in a row where there are two: that sounds like a machine.
        self.turn += 1;
        let i = same[self.turn % same.len()];
        let by = want - near;
        if !self.ready.contains_key(&(i, by)) {
            let mut c = Clip::load(&self.root.join(self.all[i].3)).ok()?;
            let top = c.frames.iter().flatten().fold(0f32, |a, b| a.max(b.abs()));
            let from = c.frames.iter().position(|f| f[0].abs().max(f[1].abs()) > top * 0.02).unwrap_or(0);
            // Half a millisecond from before the note, so it doesn't start with a click.
            c.frames.drain(..from.saturating_sub(24));
            c.frames.truncate(RATE as usize * 12);
            c.frames.iter_mut().flatten().for_each(|x| *x /= top.max(1e-4));
            self.ready.insert((i, by), resample(&c.frames, 2f64.powf(f64::from(by) / 12.0)));
        }
        self.ready.get(&(i, by)).map(Vec::as_slice)
    }
}

/// A valve amplifier turned up, and its loudspeaker, for a guitar that was recorded without one.
fn amplifier(track: &mut [Frame], rough: f32) {
    let loud = track.iter().map(|f| f[0].abs()).fold(0f32, f32::max).max(1e-4);
    let gain = 4f32 * 2f32.powf(rough) / loud;
    let pole = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / RATE as f32).exp();
    let (thin, deep, dark) = (pole(120.0), pole(75.0), pole(4200.0));
    let (mut a, mut d, mut s) = (0f32, 0f32, [0f32; 3]);
    for f in track.iter_mut() {
        a += (f[0] - a) * thin;
        // More one way than the other: that is what makes it warm.
        let x = ((f[0] - a) * gain + 0.2).tanh() - 0.197;
        d += (x - d) * deep;
        let mut y = x - d;
        for p in &mut s {
            *p += (y - *p) * dark;
            y = *p;
        }
        *f = [y, y];
    }
}

fn rms(frames: &[Frame]) -> f32 {
    // Only where there is something: a part that plays for a minute isn't quieter for it.
    let blocks: Vec<f32> = frames.chunks(4800).map(|c| c.iter().map(|f| (f[0] * f[0] + f[1] * f[1]) * 0.5).sum::<f32>() / c.len() as f32).collect();
    let top = blocks.iter().copied().fold(0f32, f32::max);
    let on: Vec<f32> = blocks.into_iter().filter(|b| *b > top * 0.003).collect();
    (on.iter().sum::<f32>() / on.len().max(1) as f32).sqrt()
}

/// People write a bass an octave above where it sounds, and some files do the same. With the song's
/// own track beside it there is no need to guess: this is how far to move the notes.
fn octave(notes: &[Note], was: &Clip) -> i32 {
    const SIZE: usize = 32_768;
    let fft = rustfft::FftPlanner::new().plan_fft_forward(SIZE);
    let mut fits = [0f32; 3];
    for n in notes.iter().step_by((notes.len() / 60).max(1)) {
        let from = ((n.start + 0.03) * RATE as f32) as usize;
        let to = from + (((n.end - n.start).clamp(0.12, 0.4)) * RATE as f32) as usize;
        let Some(s) = was.frames.get(from..to) else { continue };
        let mut x = vec![rustfft::num_complex::Complex::default(); SIZE];
        for (i, (x, f)) in x.iter_mut().zip(s).enumerate() {
            x.re = (f[0] + f[1]) * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / s.len() as f32).cos());
        }
        fft.process(&mut x);
        let f: Vec<f32> = x[..SIZE / 2].iter().map(|c| c.norm().sqrt()).collect();
        let usual = (f.iter().sum::<f32>() / f.len() as f32).max(1e-9);
        for (k, by) in [-12, 0, 12].into_iter().enumerate() {
            let hz = 440.0 * 2f32.powf((f32::from(n.pitch) + by as f32 - 69.0) / 12.0);
            for h in 1..=10i32 {
                let at = (hz * h as f32 * SIZE as f32 / RATE as f32) as usize;
                let wide = at / 80 + 1;
                let top = f.get(at.saturating_sub(wide)..at + wide + 1).unwrap_or(&[]).iter().copied().fold(0f32, f32::max);
                fits[k] += 0.9f32.powi(h) * top / usual;
            }
        }
    }
    // Only when it is plain. An octave lower always fits a little: every second overtone is there.
    if fits[0] > fits[1] * 1.12 && fits[0] >= fits[2] {
        -12
    } else if fits[2] > fits[1] * 1.12 {
        12
    } else {
        0
    }
}

/// The song's own track that this instrument is in. One called just what it is comes first.
fn stem<'a>(sheet: &'a Sheet, p: &Player) -> Option<&'a String> {
    if let Some(t) = p.tracks.iter().find_map(|t| sheet.stems.keys().find(|k| k.eq_ignore_ascii_case(t))) {
        return Some(t);
    }
    let fit = |k: &&String| if p.role == "drums" { k.to_lowercase().contains("drum") } else { !voice(k) && fits(k, &p.kind) };
    let other = |k: &String| k.to_lowercase().contains("other");
    sheet.stems.keys().filter(fit).min_by_key(|k| other(k))
}

/// What became of one instrument.
#[derive(Clone, Debug)]
pub struct Played {
    pub name: String,
    /// The instrument that plays it now, or why none does.
    pub with: Result<String, &'static str>,
    pub others: Vec<String>,
    pub notes: usize,
}

#[derive(Default)]
pub struct Replay {
    pub players: Vec<Played>,
    pub credits: Vec<String>,
    /// Each new track by name, all the same length, at the loudness they have in the song.
    pub tracks: Vec<(String, Clip)>,
    pub voices: Vec<(String, Clip)>,
}

pub fn read(file: &Path) -> Result<Sheet, Fault> {
    let text = std::fs::read(file).map_err(|e| Fault::deck(format!("I can't read {}: {e}", file.display())))?;
    serde_json::from_slice(&text).map_err(|e| Fault::deck(format!("{} isn't a song sheet: {e}", file.display())))
}

/// Choose who plays what, and with `sound` play it. `root` is the folder of sounds.
pub fn play(sheet: &Sheet, root: &Path, sound: bool, mut done: impl FnMut(&str)) -> Result<Replay, Fault> {
    let rows = catalogue(root)?;
    let tracks = match &sheet.score {
        Some(f) => {
            let b = std::fs::read(f).map_err(|e| Fault::deck(format!("I can't read {}: {e}", f.display())))?;
            decks_score::read_midi(&b).ok_or_else(|| Fault::deck(format!("{} isn't a MIDI file I can read", f.display())))?
        }
        None if sound => return Err(Fault::deck("The sheet has no score. Split the song first: sue-no-decks-ear writes the notes down")),
        None => Vec::new(),
    };
    let mut tracks = tracks;
    if sound {
        for t in tracks.iter_mut().filter(|t| !t.drums && !voice(&t.name)) {
            let same = sheet.stems.keys().find(|k| k.eq_ignore_ascii_case(&t.name));
            let guess = || sheet.instruments.iter().find(|p| p.role != "drums" && on(p, &t.name)).and_then(|p| stem(sheet, p));
            let Some(s) = same.or_else(guess) else { continue };
            let by = octave(&t.notes, &Clip::load(&sheet.stems[s])?);
            if by != 0 {
                done(&format!("{} is written an octave too {}", t.name, if by < 0 { "high" } else { "low" }));
                t.notes.iter_mut().for_each(|n| n.pitch = (i32::from(n.pitch) + by).clamp(0, 127) as u8);
            }
        }
    }
    let notes = share(sheet, &tracks);
    let end = tracks.iter().flat_map(|t| &t.notes).map(|n| n.end).fold(0f32, f32::max);
    let long = ((end + 3.0) * RATE as f32) as usize;
    let mut out = Replay::default();
    let mut credits = BTreeSet::new();
    // Players that share a track of the song share its loudness.
    let mut groups: BTreeMap<Option<&String>, Vec<usize>> = BTreeMap::new();
    for (p, n) in sheet.instruments.iter().zip(&notes) {
        let near = nearest(&rows, p, &sheet.music, n);
        let mut one =
            Played { name: p.name.clone(), with: Err(""), others: near.iter().skip(1).take(2).map(|s| (*s).into()).collect(), notes: n.len() };
        let Some(&name) = near.first() else {
            one.with = Err(if p.role == "voice" { "a voice: the song's own stays" } else { "no free sound of that kind yet" });
            out.players.push(one);
            continue;
        };
        one.with = Ok(name.into());
        if p.role == "voice" {
            one.with = Err("a voice: the song's own stays");
        } else if n.is_empty() && !tracks.is_empty() {
            one.with = Err("no notes for it in the score");
        }
        let plays = sound && one.with.is_ok();
        out.players.push(one);
        if !plays {
            continue;
        }
        done(&p.name);
        let tuned = TUNED.contains(&p.kind.as_str());
        let mut s = Sampler::new(root, &rows, name, tuned);
        credits.extend(s.all.first().and_then(|a| shelf::credit(&root.join(a.3))));
        // Two takes of a guitar that plays chords, one on each side, as it is done in a studio.
        let takes: &[f32] = if p.kind == "guitar" && p.role == "chords" { &[-0.85, 0.85] } else { &[0.0] };
        let mut mixed = vec![[0f32; 2]; long];
        for (take, pan) in takes.iter().enumerate() {
            let mut t = vec![[0f32; 2]; long];
            s.turn += take;
            for (i, n) in n.iter().enumerate() {
                // Nobody plays the same thing twice at exactly the same moment.
                let late = if take == 0 { 0 } else { (i * 7919 % 13) * RATE as usize / 1000 };
                let at = (n.start.max(0.0) * RATE as f32) as usize + late;
                let stop = if tuned { ((n.end - n.start).max(0.05) * RATE as f32) as usize } else { usize::MAX };
                let g = 0.25 + 0.75 * n.loud * n.loud;
                let Some(wave) = s.sound(n) else { continue };
                let fade = RATE as usize / 12;
                for (k, w) in wave.iter().take(stop.saturating_add(fade)).enumerate() {
                    let Some(f) = t.get_mut(at + k) else { break };
                    let g = g * (stop.saturating_add(fade).saturating_sub(k) as f32 / fade as f32).min(1.0);
                    *f = [f[0] + w[0] * g, f[1] + w[1] * g];
                }
            }
            if p.kind == "guitar" && p.sound.rough >= 3.5 && !name.to_lowercase().contains("distort") {
                t.iter_mut().for_each(|f| *f = [(f[0] + f[1]) * 0.5; 2]);
                amplifier(&mut t, p.sound.rough - 3.0);
            }
            let (l, r) = (((1.0 - pan) * 0.5).sqrt(), ((1.0 + pan) * 0.5).sqrt());
            for (m, f) in mixed.iter_mut().zip(&t) {
                *m = [m[0] + f[0] * l, m[1] + f[1] * r];
            }
        }
        let now = rms(&mixed).max(1e-5);
        let g = 0.1 * 10f32.powf((p.loud - 3.0) * 4.0 / 20.0) / now;
        mixed.iter_mut().flatten().for_each(|x| *x *= g);
        groups.entry(stem(sheet, p)).or_default().push(out.tracks.len());
        out.tracks.push((p.name.clone(), Clip { frames: mixed }));
    }
    for (stem, who) in groups {
        let Some(stem) = stem.filter(|_| sound) else { continue };
        done(&format!("the loudness of {stem}"));
        let was = rms(&Clip::load(&sheet.stems[stem])?.frames);
        let mut all = vec![[0f32; 2]; long];
        for i in &who {
            all.iter_mut().zip(&out.tracks[*i].1.frames).for_each(|(a, f)| *a = [a[0] + f[0], a[1] + f[1]]);
        }
        let g = was / rms(&all).max(1e-5);
        who.iter().for_each(|i| out.tracks[*i].1.frames.iter_mut().flatten().for_each(|x| *x *= g));
    }
    if sound {
        for (name, file) in sheet.stems.iter().filter(|s| voice(s.0)) {
            out.voices.push((name.clone(), Clip::load(file)?));
        }
        for k in &sheet.keep {
            let file = (sheet.stems.iter().find(|s| s.0.eq_ignore_ascii_case(&k.track)))
                .ok_or_else(|| Fault::deck(format!("The sheet keeps a stretch of \"{}\", but there is no such stem", k.track)))?;
            let mut c = Clip::load(file.1)?;
            let at = |t: f32| ((t.max(0.0) * RATE as f32) as usize).min(c.frames.len());
            let (from, to) = (at(k.from), at(k.to).max(at(k.from)));
            let soft = RATE as usize / 50;
            for (i, f) in c.frames.iter_mut().enumerate() {
                let g = if i < from || i >= to { 0.0 } else { ((i - from).min(to - i) as f32 / soft as f32).min(1.0) };
                *f = [f[0] * g, f[1] * g];
            }
            out.voices.push((format!("{} kept from {:.0}", k.track, k.from), c));
        }
    }
    out.credits = credits.into_iter().collect();
    Ok(out)
}

/// All of them together, kept below the top.
pub fn mix<'a>(all: impl Iterator<Item = &'a Clip>) -> Clip {
    let mut out: Vec<Frame> = Vec::new();
    for c in all {
        out.resize(out.len().max(c.frames.len()), [0.0; 2]);
        out.iter_mut().zip(&c.frames).for_each(|(a, f)| *a = [a[0] + f[0], a[1] + f[1]]);
    }
    // Only the tips are rounded off. Turning all of it down for one hard hit leaves a song too quiet.
    for x in out.iter_mut().flatten().filter(|x| x.abs() > 0.7) {
        *x = x.signum() * (0.7 + 0.27 * ((x.abs() - 0.7) / 0.27).tanh());
    }
    Clip { frames: out }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(name: &str, kind: &str, role: &str, describe: &str, parts: &[&str]) -> Player {
        Player {
            name: name.into(),
            kind: kind.into(),
            role: role.into(),
            sound: Feel { bright: 3.0, rings: 3.0, rough: 3.0 },
            describe: describe.into(),
            parts: parts.iter().map(|p| (*p).into()).collect(),
            tracks: Vec::new(),
            loud: 3.0,
        }
    }

    #[test]
    fn a_song_is_played_by_the_instruments_on_its_sheet() {
        let root = std::env::temp_dir().join(format!("decks-replay-{}", std::process::id()));
        let mut csv = String::from("path,half,kind,bright,rings,rough\n");
        let mut put = |path: &str, half: &str, kind: &str, hz: f32| {
            let file = root.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            let wave = |i: usize| [(std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin() * 0.5; 2];
            Clip { frames: (0..RATE as usize).map(wave).collect() }.save(&file).unwrap();
            csv += &format!("\"{path}\",{half},{kind},1000,1,0.1\n");
        };
        for k in [40, 45, 50, 55, 60, 65] {
            let hz = 440.0 * 2f32.powf((k - 69) as f32 / 12.0);
            put(&format!("free/A, B/guitar/open/{k:03}.wav"), "free", "guitar", hz);
            put(&format!("free/C/guitar/stac/{k:03}.wav"), "free", "guitar", hz);
            put(&format!("private/D/guitar/muted stac/{k:03}.wav"), "private", "guitar", hz);
        }
        put("free/A, B/kick/big_v1_r1.wav", "free", "kick", 60.0);
        std::fs::write(root.join("CATALOGUE.csv"), csv).unwrap();
        std::fs::write(root.join("free/C/PACK.json"), r#"{"name":"C","licence":"CC0 1.0","credit":"Somebody"}"#).unwrap();

        let note = |start: f32, pitch: u8| Note { start, end: start + 0.5, pitch, loud: 0.8 };
        let song = decks_score::Song {
            title: "T".into(),
            artist: String::new(),
            beats: (0..9).map(|i| i as f32 * 0.5).collect(),
            parts: vec![
                decks_score::Part {
                    name: "Guitar".into(),
                    kind: decks_score::Kind::Guitar,
                    notes: vec![note(0.0, 45), note(1.0, 69), note(2.0, 47)],
                },
                decks_score::Part { name: "Drums".into(), kind: decks_score::Kind::Drums, notes: vec![note(0.0, 36)] },
            ],
        };
        std::fs::write(root.join("song.mid"), decks_score::midi(&song)).unwrap();
        let sheet = Sheet {
            title: "T".into(),
            music: String::new(),
            stems: BTreeMap::new(),
            score: Some(root.join("song.mid")),
            parts: vec![Section { name: "ONE".into(), from: 0.0, to: 1.9 }, Section { name: "TWO".into(), from: 1.9, to: 9.0 }],
            instruments: vec![
                player("muted guitar", "guitar", "chords", "Short and choked", &["ONE"]),
                player("open guitar", "guitar", "chords", "Rings out, not muted at all", &["TWO"]),
                player("lead", "guitar", "lead", "High notes", &["ONE"]),
                player("bass drum", "kick", "drums", "A plain thump", &[]),
                player("trumpet", "wind", "lead", "There is none on the shelf", &[]),
            ],
            keep: Vec::new(),
        };
        let r = play(&sheet, &root, true, |_| ()).unwrap();
        let count: Vec<usize> = r.players.iter().map(|p| p.notes).collect();
        assert_eq!(count, [1, 1, 1, 1, 0], "every note once, to who plays then");
        assert_eq!(r.players[0].with.as_deref(), Ok("free/C/guitar/stac"), "what is said counts, and a private pack is never used");
        assert_ne!(r.players[1].with.as_deref(), Ok("free/C/guitar/stac"), "not muted");
        assert!(r.players[4].with.is_err() && r.tracks.len() == 4);
        assert!(r.credits.iter().any(|c| c.contains("Somebody")), "{:?}", r.credits);

        // The second guitar's note is a low B, and it starts where the score says.
        let f = &r.tracks[1].1.frames;
        let first = f.iter().position(|f| f[0].abs() > 0.02).unwrap() as f32 / RATE as f32;
        assert!((first - 2.0).abs() < 0.03, "starts at {first}");
        let some = &f[RATE as usize * 21 / 10..RATE as usize * 24 / 10];
        let ups = some.windows(2).filter(|w| w[0][0] <= 0.0 && w[1][0] > 0.0).count() as f32 / 0.3;
        assert!((ups - 123.5).abs() < 5.0, "{ups} Hz");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_note_goes_to_whoever_is_on_that_track_then() {
        let section = |name: &str, from, to| Section { name: name.into(), from, to };
        let mut organ = player("soft organ", "organ", "chords", "", &["QUIET"]);
        organ.tracks = vec!["guitar".into()];
        let mut loud = player("guitars", "guitar", "chords", "", &["LOUD"]);
        loud.tracks = vec!["guitar".into(), "other".into()];
        let sheet = Sheet {
            title: String::new(),
            music: String::new(),
            stems: BTreeMap::new(),
            score: None,
            parts: vec![section("LOUD", 0.0, 10.0), section("QUIET", 10.0, 20.0), section("END", 20.0, 30.0)],
            instruments: vec![loud, organ, player("clap", "clap", "drums", "", &["QUIET"]), player("snare", "snare", "drums", "", &["LOUD"])],
            keep: Vec::new(),
        };
        let note = |start: f32, pitch: u8| Note { start, end: start + 0.5, pitch, loud: 0.8 };
        let line = |name: &str, drums, notes| Track { name: name.into(), drums, notes };
        let tracks =
            [line("Guitar", false, vec![note(1.0, 50), note(11.0, 50), note(21.0, 50)]), line("Drums", true, vec![note(2.0, 38), note(12.0, 38)])];
        let got: Vec<usize> = share(&sheet, &tracks).iter().map(Vec::len).collect();
        assert_eq!(got, [1, 1, 1, 1], "the last guitar note is a leak, and the second snare is the clap");
    }
}
