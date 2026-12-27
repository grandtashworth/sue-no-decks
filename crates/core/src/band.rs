//! The eight sounds of the kit played by a band: what a kind of music does, with a choice made by
//! luck and as much oddness as was asked for. The same settings always give the same sounds.

use crate::audio::{Clip, RATE};
use crate::kit::{KIT, Tape};
use crate::real::{self, Font};
use crate::recipe::{Comp, Recipe, Voice};
use crate::shelf::{Kind, Shelf};
use std::f32::consts::TAU;

pub struct Luck(u64);

impl Luck {
    pub fn new(seed: u32) -> Luck {
        let mut l = Luck(u64::from(seed) ^ 0x5DEE_CE66);
        l.next(1);
        l
    }

    pub fn next(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % n.max(1)
    }

    fn part(&mut self) -> f32 {
        self.next(1000) as f32 / 1000.0
    }
}

type Drum = Option<Clip>;

pub struct Band {
    r: &'static Recipe,
    weird: usize,
    seed: u32,
    minor: bool,
    turn: [u8; 4],
    kick: Vec<usize>,
    snare: Vec<usize>,
    hat: Vec<usize>,
    bass: Vec<usize>,
    chords: Voice,
    lead: Voice,
    drums: [Drum; 6],
    odd: Vec<Clip>,
    strums: Vec<Drum>,
    font: Option<Font>,
    /// Which recorded instruments play the bass, the chords and the lead.
    who: [i32; 3],
    /// Which sounds of the person's own are in it.
    pub used: Vec<String>,
}

/// Where a drum falls. Songs of a kind agree on the strong places and differ on the rest, so the
/// weaker ones come and go with luck.
fn groove(of: &[u8; 16], l: &mut Luck, low: usize, high: usize, weird: usize) -> Vec<usize> {
    let most = f32::from(*of.iter().max().unwrap_or(&1)).max(1.0);
    let line = (low + l.next(high - low)) as f32;
    let sway = 6 + weird * 14;
    (0..16).filter(|i| f32::from(of[*i]) * 100.0 / most + l.next(sway * 2) as f32 - sway as f32 > line).collect()
}

/// The notes over a root that fit the key.
fn chord(minor: bool, step: u8, seventh: bool) -> Vec<f32> {
    let small = if minor { matches!(step, 0 | 5 | 7) } else { matches!(step, 2 | 4 | 9) };
    let mut c = vec![0.0, if small { 3.0 } else { 4.0 }, 7.0];
    if seventh {
        c.push(if !small && matches!(step, 0 | 5 | 3 | 8) { 11.0 } else { 10.0 });
    }
    c
}

/// Who plays what, by number in General MIDI. The strange voices get strange instruments.
fn cast(r: &Recipe, chords: Voice, lead: Voice, l: &mut Luck) -> [i32; 3] {
    let bass: &[i32] = match r.name {
        "JAZZ" | "BLUES" | "FOLK" | "COUNTRY" => &[32],
        "ROCK" | "METAL" | "PUNK" | "INDUSTRIAL" => &[34, 33],
        "FUNK" => &[33, 36],
        "POP" | "REGGAE" | "DARKWAVE" => &[33],
        _ => &[38, 39],
    };
    let one = |v: Voice| -> &[i32] {
        match v {
            Voice::Drive => &[29, 30],
            Voice::Pluck => match r.name {
                "FOLK" | "COUNTRY" => &[25, 24, 105],
                "HOUSE" | "DRUM AND BASS" => &[11, 80],
                _ => &[27, 28],
            },
            Voice::Strum => &[25],
            Voice::Keys => {
                if matches!(r.name, "POP" | "HOUSE") {
                    &[0, 1]
                } else {
                    &[4, 5]
                }
            }
            Voice::Organ => &[16, 17, 18],
            Voice::Pad => &[48, 50, 89],
            Voice::Buzz => &[81, 87],
            Voice::Bell => &[14, 9, 108, 12],
        }
    };
    // A tune often goes to somebody who doesn't play the chords.
    let solo: &[i32] = match r.name {
        "JAZZ" => &[66, 56, 11, 26],
        "BLUES" => &[29, 22, 26],
        "FOLK" => &[73, 40, 25],
        "REGGAE" | "FUNK" => &[56, 66, 16],
        "COUNTRY" => &[25, 40, 22],
        _ => &[],
    };
    let mut pick = |from: &[i32]| from[l.next(from.len())];
    [pick(bass), pick(one(chords)), pick(if solo.is_empty() || lead != r.lead { one(lead) } else { solo })]
}

/// A at the bottom of a bass.
const LOW: f32 = 33.0;

impl Band {
    pub fn new(r: &'static Recipe, weird: usize, seed: u32, shelf: &Shelf, font: Option<Font>) -> Band {
        let mut l = Luck::new(seed);
        let minor = l.next(100) < r.minor as usize;
        let mut turns: Vec<_> = r.turns.iter().filter(|t| t.0 == minor).collect();
        if turns.is_empty() {
            turns = r.turns.iter().collect();
        }
        let &(minor, mut turn) = turns[l.next(turns.len())];
        if weird > 1 {
            let scale: [u8; 7] = if minor { [0, 2, 3, 5, 7, 8, 10] } else { [0, 2, 4, 5, 7, 9, 10] };
            turn[1 + l.next(3)] = scale[l.next(7)];
        }
        const ODD: [Voice; 4] = [Voice::Bell, Voice::Buzz, Voice::Organ, Voice::Pad];
        let swap = |v: Voice, l: &mut Luck| if l.next(3) < weird { ODD[l.next(4)] } else { v };
        let (chords, lead) = (swap(r.chords, &mut l), swap(r.lead, &mut l));
        let kick = groove(&r.kick, &mut l, 32, 62, weird);
        let snare = groove(&r.snare, &mut l, 48, 74, weird);
        let hat = groove(&r.hat, &mut l, 35, 88, weird);
        let mut bass = groove(&r.bass, &mut l, 45, 85, weird);
        if !bass.contains(&0) && r.heard > 0 {
            bass.insert(0, 0);
        }
        let mut used = Vec::new();
        let mut near: Option<String> = None;
        let mut take = |k: Kind, l: &mut Luck| {
            let like = if matches!(k, Kind::Strum(..)) {
                "_down"
            } else if weird > 2 {
                ""
            } else {
                r.like
            };
            let (s, c) = shelf.pick(k, like, near.as_deref().filter(|_| weird < 2 && !matches!(k, Kind::Strum(..))), l.next(1 << 20))?;
            near.get_or_insert_with(|| s.tags.clone());
            used.push(s.path.file_stem().unwrap_or_default().to_string_lossy().into_owned());
            Some(c)
        };
        let drums = [Kind::Kick, Kind::Snare, Kind::Hat, Kind::Open, Kind::Crash, Kind::Tom].map(|k| take(k, &mut l));
        let odd = (0..weird * 2).filter_map(|_| take(Kind::Odd, &mut l)).collect();
        let strums = if chords == Voice::Strum {
            turn.iter().map(|s| take(Kind::Strum((9 + s) % 12, chord(minor, *s, false)[1] == 3.0), &mut l)).collect()
        } else {
            vec![]
        };
        let who = cast(r, chords, lead, &mut l);
        Band { font, who, r, weird, seed, minor, turn, kick, snare, hat, bass, chords, lead, drums, odd, strums, used }
    }

    pub fn key(&self) -> &'static str {
        if self.minor { "A MINOR" } else { "A MAJOR" }
    }

    /// A sixteenth in beats. Blues and jazz lean on the first of every two.
    fn step(&self, s: usize) -> f32 {
        let swing = matches!(self.r.name, "BLUES" | "JAZZ" | "REGGAE");
        match s % 4 {
            2 | 3 if swing => (s / 4) as f32 + 2.0 / 3.0,
            _ => s as f32 / 4.0,
        }
    }

    fn hit(&self, t: &mut Tape, i: usize, beat: f32, loud: f32) {
        match (&self.drums[i], i) {
            (Some(c), 0) => t.clip(beat, c, 0.85 * loud, 0.0, 1.0),
            (Some(c), 1) => t.clip(beat, c, 0.62 * loud, 0.0, 1.0),
            (Some(c), 2 | 3) => t.clip(beat, c, 0.24 * loud, 0.25, 1.0),
            (Some(c), 4) => t.clip(beat, c, 0.34 * loud, -0.2, 1.0),
            (Some(c), _) => t.clip(beat, c, 0.6 * loud, -0.3, 1.0),
            (None, 0) => t.kick(beat),
            (None, 1 | 5) => t.snare(beat, 0.9 * loud),
            (None, _) => t.hat(beat, loud, i > 2),
        }
    }

    fn root(&self, bar: usize) -> f32 {
        let s = f32::from(self.turn[bar % 4]);
        LOW + if s > 7.0 { s - 12.0 } else { s }
    }

    fn play(t: &mut Tape, v: Voice, beat: f32, beats: f32, note: f32, loud: f32, pan: f32) {
        if t.real(beat, beats, note, (loud * 2.2).clamp(0.45, 0.95)) {
            return;
        }
        let hz = 440.0 * 2f32.powf((note - 69.0) / 12.0);
        let hold = beats * t.beat / RATE as f32;
        let gate = move |t: f32, up: f32, down: f32| (t / up).min(1.0) * ((hold + down - t) / down).clamp(0.0, 1.0);
        let sine = move |t: f32, k: f32| (TAU * (hz * k * t).fract()).sin();
        match v {
            Voice::Drive => t.string(beat, beats, note, loud * 1.3, 1.0, pan),
            Voice::Pluck => t.string(beat, beats.max(0.9), note, loud * 1.1, 0.75, pan),
            Voice::Strum => t.string(beat, beats.max(1.2), note, loud, 0.95, pan),
            Voice::Buzz => {
                t.string(beat, beats, note, loud * 0.7, 1.2, pan - 0.2);
                t.string(beat, beats, note + 0.12, loud * 0.7, 1.2, pan + 0.2);
            }
            Voice::Keys => t.add(beat, hold + 0.25, pan, |t, _| {
                let ping = 0.35 * sine(t, 14.0) * (-22.0 * t).exp();
                loud * (TAU * hz * t + 1.3 * sine(t, 1.0) * (-3.0 * t).exp() + ping).sin() * (-1.4 * t).exp() * gate(t, 0.003, 0.25)
            }),
            Voice::Organ => t.add(beat, hold + 0.05, pan, |t, _| {
                let shake = 1.0 + 0.12 * (TAU * 6.1 * t).sin();
                loud * 0.5 * shake * (sine(t, 1.0) + 0.7 * sine(t, 2.0) + 0.5 * sine(t, 3.0) + 0.25 * sine(t, 4.0)) * gate(t, 0.006, 0.05)
            }),
            Voice::Pad => {
                for (off, p) in [(-0.08, -0.6), (0.07, 0.6)] {
                    let hz = 440.0 * 2f32.powf((note + off - 69.0) / 12.0);
                    let up = (hold * 0.3).min(0.6);
                    t.add(beat, hold + 0.5, p, |t, _| {
                        let s = |k: f32| (TAU * (hz * k * t).fract()).sin() / k;
                        loud * 0.8
                            * (s(1.0) + 0.8 * s(2.0) + 0.5 * s(3.0) + 0.3 * s(5.0))
                            * (t / up).min(1.0)
                            * ((hold + 0.5 - t) / 0.5).clamp(0.0, 1.0)
                    });
                }
            }
            Voice::Bell => t.add(beat, hold + 0.9, pan, |t, _| {
                loud * (TAU * hz * t + 2.2 * (-4.0 * t).exp() * sine(t, 3.51)).sin() * (-2.2 * t).exp() * gate(t, 0.002, 0.9)
            }),
        }
    }

    fn low(t: &mut Tape, beat: f32, beats: f32, note: f32, loud: f32, bright: f32) {
        if !t.real(beat, beats, note, loud * 2.0) {
            t.string(beat, beats, note, loud, bright, 0.0);
        }
    }

    pub fn make(&self, i: usize, bpm: f32) -> Clip {
        let beats = KIT[i].2;
        let mut t = Tape::new(beats as f32, bpm, 7 + i as u32);
        let font = self.font.as_ref().filter(|_| i > 3);
        t.notes = font.map(|_| Vec::new());
        // Its own luck for each sound, so one doesn't depend on how the others were made.
        let mut l = Luck::new(self.seed ^ (i as u32 + 1).wrapping_mul(0x9E37_79B9));
        for bar in 0..beats / 4 {
            let b = bar as f32 * 4.0;
            match i {
                0 | 1 => self.drum_bar(&mut t, i == 1, bar, b, &mut l),
                2 => {
                    for s in &self.hat {
                        self.hit(&mut t, 2, b + self.step(*s), 0.75 + 0.35 * f32::from(u8::from(s % 4 == 0)));
                    }
                }
                3 => {
                    // A roll that grows, and comes down over the toms.
                    for s in 0..16 {
                        let i = if s >= 8 && s % 2 == 0 { 5 } else { 1 };
                        if s % 2 == 0 || s > 7 || l.next(3) == 0 {
                            self.hit(&mut t, i, b + s as f32 / 4.0, 0.3 + 0.04 * s as f32);
                        }
                    }
                    (0..4).for_each(|k| self.hit(&mut t, 0, b + k as f32, 0.9));
                }
                4 => self.bass_bar(&mut t, bar, b, &mut l),
                5 => (0..8).for_each(|k| {
                    let up = if l.next(5) == 0 { 12.0 } else { 0.0 };
                    Self::low(&mut t, b + k as f32 / 2.0, 0.4, self.root(bar) + up, 0.36, if k % 2 == 0 { 0.9 } else { 0.5 });
                }),
                6 => self.chord_bar(&mut t, bar, b, &mut l),
                _ => {}
            }
        }
        if i == 7 {
            self.tune(&mut t, &mut l);
        }
        // Real guitars are recorded through a real amplifier.
        let real = match (font, t.notes.take()) {
            (Some(f), Some(n)) if !n.is_empty() => real::play(f, self.who[i.saturating_sub(5)], &n, &mut t.f).is_some(),
            _ => false,
        };
        match i {
            6 if self.chords == Voice::Drive && !real => t.drive(5.0),
            6 if matches!(self.chords, Voice::Organ | Voice::Keys | Voice::Pad) => t.echo(0.5, 0.18),
            7 => {
                if self.lead == Voice::Drive && !real {
                    t.drive(4.0);
                }
                t.echo(0.75, 0.3);
                if self.weird > 2 && l.next(2) == 0 {
                    t.f.reverse();
                }
            }
            _ => {}
        }
        // By how loud it is over time, not at its peak, or the bass buries the drums.
        let want = [0.19, 0.17, 0.065, 0.2, 0.18, 0.16, 0.11, 0.11][i];
        let mut c = Clip { frames: t.f };
        let (sum, top) = c.frames.iter().fold((0f32, 0f32), |(s, m), f| (s + f[0] * f[0] + f[1] * f[1], m.max(f[0].abs()).max(f[1].abs())));
        let g = (want / (sum / 2.0 / c.frames.len() as f32).sqrt().max(1e-4)).min(0.92 / top.max(1e-4));
        c.frames.iter_mut().for_each(|f| *f = [f[0] * g, f[1] * g]);
        c
    }

    fn drum_bar(&self, t: &mut Tape, half: bool, bar: usize, b: f32, l: &mut Luck) {
        if half {
            // Half as fast: the snare once a bar.
            let kicks: Vec<_> = self.kick.iter().filter(|s| **s < 4 || **s > 9).collect();
            kicks.iter().for_each(|s| self.hit(t, 0, b + self.step(**s), 1.0));
            self.hit(t, 1, b + 2.0, 1.0);
            (0..4).for_each(|k| self.hit(t, 2, b + k as f32, 0.9));
        } else {
            self.kick.iter().for_each(|s| self.hit(t, 0, b + self.step(*s), if s % 4 == 0 { 1.0 } else { 0.88 }));
            self.snare.iter().for_each(|s| self.hit(t, 1, b + self.step(*s), if s % 8 == 4 { 1.0 } else { 0.7 }));
            for s in &self.hat {
                let open = bar % 2 == 1 && *s >= 14;
                self.hit(t, if open { 3 } else { 2 }, b + self.step(*s), 0.65 + 0.35 * f32::from(u8::from(s % 4 == 0)));
            }
        }
        if bar == 0 {
            self.hit(t, 4, b, 0.8);
        }
        if bar == 3 && !half {
            (13..16).filter(|_| l.next(3) > 0).for_each(|s| self.hit(t, 1, b + s as f32 / 4.0, 0.5));
        }
        for c in &self.odd {
            let at = l.next(16) as f32 / 4.0;
            t.clip(b + at, c, 0.32, l.part() * 1.4 - 0.7, 0.7 + l.part() * self.weird as f32 * 0.35);
        }
    }

    fn bass_bar(&self, t: &mut Tape, bar: usize, b: f32, l: &mut Luck) {
        let (root, next) = (self.root(bar), self.root(bar + 1));
        if self.r.name == "JAZZ" {
            // Walking: the chord, then a step below or above where it goes.
            let c = chord(self.minor, self.turn[bar % 4], true);
            let walk = [root, root + c[1 + l.next(2)], root + c[2 + l.next(2)], next + if l.next(2) == 0 { 1.0 } else { -1.0 }];
            return walk.iter().enumerate().for_each(|(k, n)| Self::low(t, b + k as f32, 0.9, *n, 0.42, 0.45));
        }
        for (k, s) in self.bass.iter().enumerate() {
            let to = self.bass.get(k + 1).copied().unwrap_or(16);
            let long = ((to - s) as f32 / 4.0).min(1.5) * 0.9;
            let up = match l.next(12) {
                0 => 7.0,
                1 => 12.0,
                _ => 0.0,
            };
            Self::low(t, b + self.step(*s), long, root + if *s == 0 { 0.0 } else { up }, 0.42, if self.r.chords == Voice::Drive { 0.9 } else { 0.6 });
        }
    }

    fn chord_bar(&self, t: &mut Tape, bar: usize, b: f32, l: &mut Luck) {
        let v = self.chords;
        let root = self.root(bar) + if v == Voice::Drive { 12.0 } else { 24.0 };
        let heavy = v == Voice::Drive;
        let notes: Vec<f32> =
            if heavy { vec![0.0, 7.0, 12.0] } else { chord(self.minor, self.turn[bar % 4], matches!(self.r.name, "JAZZ" | "BLUES" | "FUNK")) };
        if let (Voice::Strum, Some(Some(c))) = (v, self.strums.get(bar)) {
            for (s, loud) in [(0, 1.0), (4, 0.7), (6, 0.5), (10, 0.6), (12, 0.8), (14, 0.5)] {
                t.clip(b + s as f32 / 4.0, c, 0.4 * loud, 0.0, 1.0);
            }
            return;
        }
        let when: Vec<(f32, f32)> = match self.r.comp {
            Comp::Hold => vec![(0.0, 3.9)],
            Comp::Eights => self.bass.iter().filter(|s| *s % 2 == 0).map(|s| (*s as f32 / 4.0, 0.42)).collect(),
            Comp::Off => (0..4).map(|k| (k as f32 + 0.5, 0.2)).collect(),
            Comp::Strum => [0.0, 1.0, 1.5, 2.5, 3.0, 3.5].map(|k| (k, 0.9)).into(),
            Comp::Stabs => {
                let two = [[0.0, 1.5], [0.5, 2.5], [1.5, 3.5], [0.0, 2.5]][l.next(4)];
                two.map(|k| (k, 0.45)).into()
            }
        };
        for (k, long) in when {
            for (n, up) in notes.iter().enumerate() {
                // A hand crosses the strings one after another.
                let late = if v == Voice::Strum { n as f32 * 0.02 } else { 0.0 };
                Self::play(t, v, b + k + late, long, root + up, 0.16, (n as f32 - 1.0) * 0.35);
            }
        }
    }

    /// Four bars that say something, say it again, and answer.
    fn tune(&self, t: &mut Tape, l: &mut Luck) {
        let scale: [f32; 5] = if self.minor { [0.0, 3.0, 5.0, 7.0, 10.0] } else { [0.0, 2.0, 4.0, 7.0, 9.0] };
        let mut idea = Vec::new();
        let (mut at, mut step) = (0usize, 5 + l.next(3) as i32);
        while at < 14 {
            let long = [2, 2, 3, 4, 6][l.next(5)].min(16 - at);
            if l.next(5) > 0 {
                idea.push((at, long, step));
            }
            step = (step + [-2, -1, -1, 1, 1, 2][l.next(6)] + if l.next(8) < self.weird { 4 } else { 0 }).clamp(2, 11);
            at += long;
        }
        for bar in 0..4 {
            let c = chord(self.minor, self.turn[bar], false);
            for (k, (at, long, step)) in idea.iter().enumerate() {
                let step = step + if bar == 3 { -(k as i32 % 3) } else { 0 };
                let mut n = scale[(step.rem_euclid(5)) as usize] + 12.0 * (step.div_euclid(5)) as f32;
                // What starts a bar belongs to its chord.
                if *at % 8 == 0 {
                    let tones = (-1..4).flat_map(|o| c.iter().map(move |x| x + f32::from(self.turn[bar]) + 12.0 * o as f32));
                    n = tones.min_by(|a, b| (a - n).abs().total_cmp(&(b - n).abs())).unwrap_or(n);
                }
                Self::play(t, self.lead, bar as f32 * 4.0 + self.step(*at), *long as f32 / 4.0 * 0.92, 57.0 + n, 0.3, 0.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::frames;
    use crate::recipe::RECIPES;

    fn plays(weird: usize) {
        let none = Shelf::default();
        // Fast, so there is less of it to make.
        let bpm = 200.0;
        for (k, r) in RECIPES.iter().enumerate() {
            assert!(r.bpm.0 <= r.bpm.1 && r.bpm.1 <= r.bpm.2 && !r.turns.is_empty(), "{}", r.name);
            let band = Band::new(r, weird, 40 + k as u32, &none, None);
            assert!(!band.kick.is_empty() && !band.hat.is_empty(), "{} has no beat", r.name);
            for (i, (name, _, beats)) in KIT.iter().enumerate() {
                let c = band.make(i, bpm);
                assert_eq!(c.frames.len(), frames(*beats as f32, bpm));
                let top = c.peaks(1)[0];
                assert!((0.1..0.98).contains(&top) && c.frames.iter().all(|f| f[0].is_finite()), "{} {name} peaks at {top}", r.name);
            }
        }
    }

    #[test]
    fn every_kind_of_music_plays() {
        plays(0);
    }

    #[test]
    fn every_kind_of_music_plays_strangely() {
        plays(3);
    }

    /// Only where the free instruments are installed. They are too big to keep with the tests.
    #[test]
    fn recorded_instruments_play_the_right_note() {
        let Some(font) = real::font() else { return };
        let notes = [real::Note { at: 0, long: RATE as usize, key: 69, loud: 0.8 }];
        let mut out = vec![[0f32; 2]; RATE as usize * 2];
        real::play(&font, 73, &notes, &mut out).unwrap();
        // A flute on A: 440 turns a second.
        let part: Vec<f32> = out[12_000..36_000].iter().map(|f| f[0]).collect();
        let like = |hz: f32| {
            let (s, c) = part.iter().enumerate().fold((0f32, 0f32), |(s, c), (i, v)| {
                let (a, b) = (TAU * hz * i as f32 / RATE as f32).sin_cos();
                (s + v * a, c + v * b)
            });
            s.hypot(c)
        };
        assert!(like(440.0) > 5.0 * like(415.3).max(like(466.2)), "{} {} {}", like(415.3), like(440.0), like(466.2));
        assert!(out[RATE as usize + 40_000..].iter().all(|f| f[0].abs() < 0.05), "the note never ended");
    }

    #[test]
    fn the_same_seed_is_the_same_song() {
        let two = |seed| Band::new(&RECIPES[0], 1, seed, &Shelf::default(), None).make(0, 200.0).frames;
        assert_eq!(two(9), two(9));
        assert_ne!(two(9), two(10));
    }

    #[test]
    fn a_groove_keeps_what_the_music_is_known_for() {
        let none = Shelf::default();
        let share =
            |name: &str, f: fn(&Band) -> bool| (0..100).filter(|s| f(&Band::new(crate::recipe::named(name).unwrap(), 0, *s, &none, None))).count();
        for r in ["ROCK", "POP", "FUNK", "HOUSE", "HIP HOP"] {
            assert!(share(r, |b| b.snare.contains(&4) && b.snare.contains(&12) && b.kick.contains(&0)) == 100, "{r}");
        }
        assert_eq!(share("HOUSE", |b| b.kick == [0, 4, 8, 12]), 100);
        assert!(share("METAL", |b| b.minor) > 60 && share("POP", |b| b.minor) < 40);
        assert!(share("PUNK", |b| b.snare.len() > 3) > 10 && share("POP", |b| b.snare.len() > 3) < 5);
    }

    /// Not a check but something to listen to: a song of every kind, with your own packs.
    /// `LISTEN=/some/folder cargo test -p decks-core -- --ignored listen --nocapture`
    #[test]
    #[ignore = "writes files to listen to"]
    fn listen() {
        let Ok(to) = std::env::var("LISTEN") else { return };
        let t = std::time::Instant::now();
        let shelf = Shelf::read(&crate::shelf::folder());
        let count = |k: Kind| shelf.0.iter().filter(|s| s.kind == k).count();
        println!(
            "{} sounds in {:.1?}: {:?}",
            shelf.0.len(),
            t.elapsed(),
            [Kind::Kick, Kind::Snare, Kind::Clap, Kind::Hat, Kind::Open, Kind::Crash, Kind::Tom, Kind::Odd].map(|k| (k, count(k)))
        );
        for (r, weird) in RECIPES.iter().map(|r| (r, 0)).chain([(&RECIPES[3], 3), (&RECIPES[9], 2)]) {
            let mut s = crate::song::Song { music: r.name.into(), weird, ..Default::default() };
            s.surprise(77);
            let t = std::time::Instant::now();
            let (sounds, _) = s.sounds(std::path::Path::new("/"), None);
            let took = t.elapsed();
            let b = Band::new(r, weird, s.seed, &shelf, None);
            let loud = |c: &Clip| 20.0 * (c.frames.iter().map(|f| f[0] * f[0]).sum::<f32>() / c.frames.len() as f32).sqrt().max(1e-6).log10();
            let all: Vec<_> = (0..KIT.len()).map(|i| format!("{} {:.0}", KIT[i].0, loud(&sounds[&i]))).collect();
            let c = s.render(&sounds);
            println!(
                "{} {weird}: {} bpm {} {:?} {:?}/{:?} {took:.1?} all {:.0} dB | {} | {}",
                r.name,
                s.bpm,
                b.key(),
                b.turn,
                b.chords,
                b.lead,
                loud(&c),
                all.join(" "),
                b.used.join(", ")
            );
            c.save(&std::path::Path::new(&to).join(format!("{} {weird}.wav", r.name))).unwrap();
        }
    }
}
