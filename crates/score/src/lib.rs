//! Notes heard in a song, written down: put on beats and bars, given strings and frets, and
//! saved for Guitar Pro and TuxGuitar (`gp5`), notation programs (`musicxml`) and mixing
//! programs (`midi`).

pub mod chart;
pub mod gp;
mod gp5;
pub mod hands;
pub mod midi;
pub mod proof;
pub mod script;
mod tab;
mod xml;

pub use gp5::gp5;
pub use midi::{Track, midi, read as read_midi};
pub use tab::Tuning;
pub use xml::musicxml;

use serde::{Deserialize, Serialize};

/// A note as it was played, in seconds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub start: f32,
    pub end: f32,
    /// MIDI number: 60 is middle C. For drums, the General MIDI drum.
    pub pitch: u8,
    /// 0 to 1.
    pub loud: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Voice,
    Guitar,
    Bass,
    Keys,
    Drums,
    Other,
}

impl Kind {
    /// General MIDI instrument, from 0.
    pub fn program(self) -> u8 {
        match self {
            Kind::Voice => 52,
            Kind::Guitar => 27,
            Kind::Bass => 33,
            Kind::Keys => 0,
            Kind::Drums => 0,
            Kind::Other => 48,
        }
    }

    /// These sing or play one note at a time.
    pub fn single(self) -> bool {
        matches!(self, Kind::Voice | Kind::Bass)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub name: String,
    pub kind: Kind,
    pub notes: Vec<Note>,
}

/// Everything heard in one song. This is what is kept; the files are made from it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Song {
    pub title: String,
    pub artist: String,
    /// When each beat falls, in seconds, the first being the first beat of a bar.
    pub beats: Vec<f32>,
    pub parts: Vec<Part>,
}

/// Beats in a bar. Other time signatures are not worked out yet.
pub const BAR: usize = 4;

/// One moment of a written part: notes struck together, or a rest.
#[derive(Clone, Debug, PartialEq)]
pub struct Beat {
    /// Length in steps, always one that has a single note value.
    pub len: usize,
    /// Pitch, loudness, and whether it carries on from the beat before.
    pub notes: Vec<Written>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Written {
    pub pitch: u8,
    pub loud: f32,
    pub tied: bool,
    /// The same note goes on into the next beat.
    pub on: bool,
    /// String from the top (1) and fret, where the part has them.
    pub string: u8,
    pub fret: u8,
}

pub struct Staff<'a> {
    pub part: &'a Part,
    pub tuning: Tuning,
    /// Every bar has the same number of steps.
    pub bars: Vec<Vec<Beat>>,
}

pub struct Score<'a> {
    pub song: &'a Song,
    pub tempo: f32,
    /// Steps in a beat: 4 for sixteenths, 3 when the song swings in triplets.
    pub steps: usize,
    /// Sharps, or flats below zero.
    pub key: i8,
    pub minor: bool,
    pub staves: Vec<Staff<'a>>,
}

impl Song {
    /// Where a time falls, in beats from the first.
    pub fn beat(&self, t: f32) -> f32 {
        let b = &self.beats;
        if b.len() < 2 {
            return t * 2.0;
        }
        let i = b.partition_point(|x| *x <= t).clamp(1, b.len() - 1) - 1;
        i as f32 + (t - b[i]) / (b[i + 1] - b[i]).max(0.01)
    }

    /// When a beat falls, in seconds: `beat` the other way round.
    pub fn time(&self, beat: f32) -> f32 {
        let b = &self.beats;
        if b.len() < 2 {
            return beat * 0.5;
        }
        let i = (beat.max(0.0) as usize).min(b.len() - 2);
        b[i] + (beat - i as f32) * (b[i + 1] - b[i])
    }

    pub fn tempo(&self) -> f32 {
        match (self.beats.first(), self.beats.last()) {
            (Some(a), Some(b)) if b > a => 60.0 * (self.beats.len() - 1) as f32 / (b - a),
            _ => 120.0,
        }
    }

    /// Sixteenths, or triplets if the notes sit clearly better on them.
    pub fn steps(&self) -> usize {
        let miss = |n: f32| -> f32 {
            let all = self.parts.iter().flat_map(|p| &p.notes);
            let (mut sum, mut count) = (0.0, 0.0);
            for x in all {
                let at = self.beat(x.start) * n;
                sum += (at - at.round()).abs() / n;
                count += 1.0;
            }
            sum / f32::max(count, 1.0)
        };
        // A finer grid is nearer by luck alone (1/16 of a beat against 1/12), so allow for that.
        if miss(3.0) / (1.0 / 12.0) < 0.75 * miss(4.0) / (1.0 / 16.0) { 3 } else { 4 }
    }

    /// The key whose notes the song uses most, after Krumhansl and Kessler.
    fn key(&self) -> (i8, bool) {
        const MAJOR: [f32; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
        const MINOR: [f32; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];
        let mut used = [0f32; 12];
        for n in self.parts.iter().filter(|p| p.kind != Kind::Drums).flat_map(|p| &p.notes) {
            used[n.pitch as usize % 12] += (n.end - n.start).min(2.0);
        }
        let fit = |shape: &[f32; 12], root: usize| {
            let (mu, ms) = (used.iter().sum::<f32>() / 12.0, shape.iter().sum::<f32>() / 12.0);
            let (mut top, mut a, mut b) = (0.0, 0.0, 0.0);
            for i in 0..12 {
                let (u, s) = (used[(root + i) % 12] - mu, shape[i] - ms);
                top += u * s;
                a += u * u;
                b += s * s;
            }
            top / (a * b).sqrt().max(1e-6)
        };
        let all = (0..12).flat_map(|r| [(fit(&MAJOR, r), r, false), (fit(&MINOR, r), r, true)]);
        let (_, root, minor) = all.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((0.0, 0, false));
        // A minor key is written like the major key three semitones above it.
        let major = if minor { (root + 3) % 12 } else { root };
        let fifths = (major * 7 % 12) as i8;
        (if fifths > 6 { fifths - 12 } else { fifths }, minor)
    }

    pub fn write(&self) -> Score<'_> {
        let steps = self.steps();
        let (key, minor) = self.key();
        let bar = steps * BAR;
        let last = self.parts.iter().flat_map(|p| &p.notes).map(|n| self.beat(n.start)).fold(0.0, f32::max);
        let bars = (last * steps as f32).round() as usize / bar + 1;
        let staves = self.parts.iter().filter(|p| !p.notes.is_empty()).map(|p| self.staff(p, steps, bars)).collect();
        Score { song: self, tempo: self.tempo(), steps, key, minor, staves }
    }

    fn staff<'a>(&self, part: &'a Part, steps: usize, bars: usize) -> Staff<'a> {
        let all = bars * steps * BAR;
        // Notes that start in the same step are struck together.
        let mut struck: Vec<(usize, usize, Vec<Written>)> = Vec::new();
        let mut notes: Vec<_> = part
            .notes
            .iter()
            .filter_map(|n| {
                let at = (self.beat(n.start) * steps as f32).round().max(0.0) as usize;
                let end = (self.beat(n.end) * steps as f32).round() as usize;
                (at < all).then(|| (at, end.clamp(at + 1, all), n))
            })
            .collect();
        notes.sort_by_key(|n| (n.0, n.2.pitch));
        for (at, end, n) in notes {
            let w = Written { pitch: n.pitch, loud: n.loud, tied: false, on: false, string: 0, fret: 0 };
            match struck.last_mut() {
                Some(s) if s.0 == at => {
                    s.1 = s.1.max(end);
                    match s.2.last_mut() {
                        Some(same) if same.pitch == w.pitch => same.loud = same.loud.max(w.loud),
                        _ => s.2.push(w),
                    }
                }
                _ => struck.push((at, end, vec![w])),
            }
        }
        for i in 1..struck.len() {
            struck[i - 1].1 = struck[i - 1].1.min(struck[i].0);
        }
        // A gap too short to be meant is the end of the note before it, not a rest.
        for i in 0..struck.len() {
            let next = struck.get(i + 1).map_or(all, |s| s.0);
            if part.kind == Kind::Drums {
                // A drum has no length worth writing: give it what is left of its beat.
                struck[i].1 = next.min(struck[i].0 + steps - struck[i].0 % steps);
            } else if next - struck[i].1 <= steps / 2 {
                struck[i].1 = next;
            }
        }
        let tuning = Tuning::of(part);
        tuning.finger(struck.iter_mut().map(|s| &mut s.2));
        let mut out = Bars { bars: vec![Vec::new()], at: 0, steps };
        for (at, end, notes) in struck {
            out.put(at, &[]);
            if !notes.is_empty() {
                out.put(end, &notes);
            }
        }
        out.put(all, &[]);
        out.bars.truncate(bars);
        Staff { part, tuning, bars: out.bars }
    }
}

struct Bars {
    bars: Vec<Vec<Beat>>,
    at: usize,
    steps: usize,
}

impl Bars {
    /// Fill up to a step with these notes, or with rests, in lengths that can be written.
    fn put(&mut self, to: usize, notes: &[Written]) {
        let from = self.at;
        while self.at < to {
            let bar = self.steps * BAR;
            let len = length(self.at % bar, (to - self.at).min(bar - self.at % bar), self.steps);
            let tied = self.at > from;
            let on = self.at + len < to;
            let beat = Beat { len, notes: notes.iter().map(|n| Written { tied, on, ..*n }).collect() };
            self.bars.last_mut().expect("there is always a bar").push(beat);
            self.at += len;
            if self.at.is_multiple_of(bar) {
                self.bars.push(Vec::new());
            }
        }
    }
}

/// The longest single note value that fits, and reads well from this place in the bar.
fn length(at: usize, room: usize, steps: usize) -> usize {
    let values: &[usize] = if steps == 3 { &[12, 9, 6, 3, 2, 1] } else { &[16, 12, 8, 6, 4, 3, 2, 1] };
    // Inside a beat, don't run over its edge: that keeps triplets whole and beats easy to see.
    let inside = at % steps;
    let room = if inside == 0 { room } else { room.min(steps - inside) };
    *values.iter().find(|v| **v <= room).unwrap_or(&1)
}

/// A length as a note value: 1 whole, 2 half, 4 quarter and so on, dotted, in a triplet.
pub(crate) fn value(len: usize, steps: usize) -> (u8, bool, bool) {
    if steps == 3 {
        match len {
            12 => (1, false, false),
            9 => (2, true, false),
            6 => (2, false, false),
            3 => (4, false, false),
            2 => (4, false, true),
            _ => (8, false, true),
        }
    } else {
        match len {
            16 => (1, false, false),
            12 => (2, true, false),
            8 => (2, false, false),
            6 => (4, true, false),
            4 => (4, false, false),
            3 => (8, true, false),
            2 => (8, false, false),
            _ => (16, false, false),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Two bars at 120: a riff, a bass line, a voice and drums.
    pub fn song() -> Song {
        let n = |beat: f32, len: f32, pitch: u8| Note { start: 1.0 + beat * 0.5, end: 1.0 + (beat + len) * 0.5, pitch, loud: 0.8 };
        let part = |name: &str, kind, notes: Vec<Note>| Part { name: name.into(), kind, notes };
        Song {
            title: "Cold Harbour".into(),
            artist: "Nobody".into(),
            beats: (0..9).map(|i| 1.0 + i as f32 * 0.5).collect(),
            parts: vec![
                part("Guitar", Kind::Guitar, vec![n(0.0, 1.0, 40), n(0.0, 1.0, 47), n(0.0, 1.0, 52), n(1.5, 0.5, 43), n(2.0, 3.0, 45)]),
                part("Bass", Kind::Bass, vec![n(0.0, 1.0, 28), n(2.02, 1.0, 33), n(4.0, 4.0, 31)]),
                part("Voice", Kind::Voice, vec![n(1.0, 1.0, 64), n(2.0, 0.25, 67), n(2.25, 1.75, 66)]),
                part("Drums", Kind::Drums, (0..8).flat_map(|i| [n(i as f32, 0.1, if i % 2 == 0 { 36 } else { 38 }), n(i as f32, 0.1, 42)]).collect()),
            ],
        }
    }

    #[test]
    fn a_note_a_hair_before_the_last_bar_line_is_kept() {
        let mut song = song();
        song.parts.truncate(1);
        song.parts[0].notes.push(Note { start: 1.0 + 7.99 * 0.5, end: 5.2, pitch: 50, loud: 0.8 });
        let score = song.write();
        assert_eq!(score.staves[0].bars.len(), 3);
    }

    #[test]
    fn notes_land_on_the_beat_and_bars_are_full() {
        let song = song();
        let score = song.write();
        assert_eq!((score.tempo.round(), score.steps, score.staves.len()), (120.0, 4, 4));
        for s in &score.staves {
            assert_eq!(s.bars.len(), 2);
            for b in &s.bars {
                assert_eq!(b.iter().map(|b| b.len).sum::<usize>(), 16, "{} {b:?}", s.part.name);
            }
        }
        let bar = &score.staves[0].bars[0];
        assert_eq!((bar[0].len, bar[0].notes.len()), (6, 3), "a short gap is played through");
        // Held over the bar line, it is one note, tied.
        assert!(bar.last().unwrap().notes[0].on);
        assert!(score.staves[0].bars[1][0].notes[0].tied);
    }

    #[test]
    fn triplets_are_noticed() {
        let mut song = song();
        song.parts.truncate(1);
        song.parts[0].notes = (0..24).map(|i| Note { start: 1.0 + i as f32 / 6.0, end: 1.1 + i as f32 / 6.0, pitch: 60, loud: 0.5 }).collect();
        let score = song.write();
        assert_eq!(score.steps, 3);
        assert!(score.staves[0].bars.iter().all(|b| b.iter().map(|b| b.len).sum::<usize>() == 12));
    }

    #[test]
    fn the_key_is_found() {
        let mut song = song();
        let run = |notes: &[u8]| notes.iter().enumerate().map(|(i, p)| Note { start: i as f32, end: i as f32 + 1.0, pitch: *p, loud: 0.5 }).collect();
        song.parts.truncate(1);
        song.parts[0].notes = run(&[62, 66, 69, 62, 64, 66, 67, 69, 71, 73, 74, 69, 62]);
        assert_eq!(song.key(), (2, false));
        song.parts[0].notes = run(&[69, 72, 76, 69, 71, 72, 74, 76, 77, 76, 69, 64, 69]);
        assert_eq!(song.key(), (0, true));
    }
}
