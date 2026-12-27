//! Sounds to begin with, made here at whatever speed the song has. They belong to nobody, and
//! they loop without a seam because every tail runs on into the start.

use crate::audio::{Clip, Frame, RATE};
use crate::real::Note;
use std::f32::consts::TAU;

/// Name, lane and length in beats.
pub const KIT: [(&str, usize, usize); 8] =
    [("BEAT", 0, 16), ("SLOW BEAT", 0, 16), ("HATS", 0, 16), ("FILL", 0, 4), ("BASS", 1, 16), ("PULSE", 1, 16), ("CHORDS", 2, 16), ("LEAD", 3, 16)];

pub fn frames(beats: f32, bpm: f32) -> usize {
    (beats * 60.0 / bpm * RATE as f32).round() as usize
}

pub(crate) struct Tape {
    pub f: Vec<Frame>,
    /// Frames in a beat.
    pub beat: f32,
    /// Notes for a recorded instrument, if there is one to play them.
    pub notes: Option<Vec<Note>>,
    noise: u32,
}

impl Tape {
    pub(crate) fn new(beats: f32, bpm: f32, noise: u32) -> Tape {
        Tape { f: vec![[0.0; 2]; frames(beats, bpm)], beat: 60.0 / bpm * RATE as f32, notes: None, noise }
    }

    /// Whether a recorded instrument takes this note. If not, it has to be made here.
    pub(crate) fn real(&mut self, beat: f32, beats: f32, note: f32, loud: f32) -> bool {
        let (at, long) = ((beat * self.beat) as usize, (beats * self.beat) as usize);
        self.notes.as_mut().map(|n| n.push(Note { at, long, key: note.round() as i32, loud })).is_some()
    }

    /// Put a recording in, at its own pitch or another.
    pub(crate) fn clip(&mut self, beat: f32, c: &Clip, loud: f32, pan: f32, speed: f32) {
        let (n, at) = (self.f.len(), (beat * self.beat) as usize);
        let long = ((c.frames.len() as f32 / speed) as usize).min(n);
        for i in 0..long {
            let x = i as f32 * speed;
            let (k, part) = (x as usize, x.fract());
            let Some(a) = c.frames.get(k) else { break };
            let b = c.frames.get(k + 1).unwrap_or(a);
            let v = |s: usize| (a[s] + (b[s] - a[s]) * part) * loud;
            let f = &mut self.f[(at + i) % n];
            *f = [f[0] + v(0) * (1.0 - pan.max(0.0)), f[1] + v(1) * (1.0 + pan.min(0.0))];
        }
    }

    /// An amplifier turned up too far, and the speaker that takes the fizz off.
    pub(crate) fn drive(&mut self, hard: f32) {
        let mut s = [[0f32; 2]; 2];
        for f in &mut self.f {
            for (c, v) in f.iter_mut().enumerate() {
                let hot = (*v * hard).tanh() * 0.5;
                s[0][c] += (hot - s[0][c]) * 0.42;
                s[1][c] += (s[0][c] - s[1][c]) * 0.42;
                *v = s[1][c];
            }
        }
    }

    /// Add a sound from a beat on, going round to the start at the end.
    pub(crate) fn add(&mut self, beat: f32, seconds: f32, pan: f32, mut sound: impl FnMut(f32, f32) -> f32) {
        let (n, at) = (self.f.len(), (beat * self.beat) as usize);
        for i in 0..((seconds * RATE as f32) as usize).min(n) {
            self.noise = self.noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let v = sound(i as f32 / RATE as f32, (self.noise >> 16) as f32 / 32768.0 - 1.0);
            let f = &mut self.f[(at + i) % n];
            *f = [f[0] + v * (1.0 - pan.max(0.0)), f[1] + v * (1.0 + pan.min(0.0))];
        }
    }

    pub(crate) fn kick(&mut self, beat: f32) {
        self.add(beat, 0.4, 0.0, |t, _| {
            let turns = 46.0 * t + 95.0 * (1.0 - (-32.0 * t).exp()) / 32.0;
            0.85 * (TAU * turns).sin() * (-8.0 * t).exp()
        });
    }

    pub(crate) fn snare(&mut self, beat: f32, loud: f32) {
        let mut last = 0.0;
        self.add(beat, 0.28, 0.0, |t, n| {
            let hiss = n - last * 0.6;
            last = n;
            loud * (0.30 * hiss * (-17.0 * t).exp() + 0.40 * (TAU * 185.0 * t).sin() * (-26.0 * t).exp())
        });
    }

    pub(crate) fn hat(&mut self, beat: f32, loud: f32, open: bool) {
        let (mut a, mut b) = (0.0, 0.0);
        self.add(beat, if open { 0.3 } else { 0.07 }, 0.25, |t, n| {
            let v = n - 2.0 * a + b;
            (b, a) = (a, n);
            loud * 0.09 * v * (if open { -11.0 } else { -60.0 } * t).exp()
        });
    }

    /// A row of overtones that gets duller as it rings: a saw wave through a closing filter.
    pub(crate) fn string(&mut self, beat: f32, beats: f32, note: f32, loud: f32, bright: f32, pan: f32) {
        let hz = 440.0 * 2f32.powf((note - 69.0) / 12.0);
        let hold = beats * self.beat / RATE as f32;
        let most = ((9000.0 / hz) as usize).clamp(1, 24);
        self.add(beat, hold + 0.08, pan, |t, _| {
            let edge = (t / 0.004).min(1.0) * ((hold + 0.08 - t) / 0.08).clamp(0.0, 1.0);
            let open = bright * (0.25 + 0.75 * (-3.5 * t).exp());
            // Each overtone is one step more of the same turn, so one sine and cosine do for all.
            let (s, c) = (TAU * (hz * t).fract()).sin_cos();
            let (mut x, mut y, mut sum) = (c, s, 0.0);
            for k in 1..=most {
                sum += y / k as f32 * (-(k as f32) / (open * 12.0 + 0.6)).exp();
                (x, y) = (x * c - y * s, x * s + y * c);
            }
            loud * sum * edge
        });
    }

    pub(crate) fn echo(&mut self, beats: f32, back: f32) {
        let (n, gap) = (self.f.len(), (beats * self.beat) as usize);
        let dry = self.f.clone();
        for r in 1..5 {
            let g = back.powi(r as i32);
            for i in 0..n {
                let s = dry[(i + n * 4 - r * gap) % n];
                // From side to side.
                let (l, m) = if r % 2 == 1 { (g, g * 0.4) } else { (g * 0.4, g) };
                self.f[i] = [self.f[i][0] + s[0] * l, self.f[i][1] + s[1] * m];
            }
        }
    }
}

/// A minor, F, C, G: a bar each.
const ROOTS: [f32; 4] = [33.0, 29.0, 36.0, 31.0];
const CHORDS: [[f32; 3]; 4] = [[57.0, 60.0, 64.0], [57.0, 60.0, 65.0], [55.0, 60.0, 64.0], [55.0, 59.0, 62.0]];

pub fn make(i: usize, bpm: f32) -> Clip {
    let beats = KIT[i].2;
    let mut t = Tape::new(beats as f32, bpm, 7 + i as u32);
    for bar in 0..beats / 4 {
        let b = bar as f32 * 4.0;
        match i {
            0 => {
                [0.0, 1.0, 2.0, 3.0].iter().for_each(|k| t.kick(b + k));
                [1.0, 3.0].iter().for_each(|k| t.snare(b + k, 0.8));
                (0..8).for_each(|k| t.hat(b + k as f32 / 2.0, if k % 2 == 1 { 1.0 } else { 0.5 }, k % 2 == 1 && bar % 2 == 1 && k == 7));
                if bar % 2 == 1 {
                    t.kick(b + 3.5);
                }
            }
            1 => {
                [0.0, 0.75, 2.5].iter().for_each(|k| t.kick(b + k));
                t.snare(b + 2.0, 1.0);
                (0..8).for_each(|k| t.hat(b + k as f32 / 2.0, 0.6, k == 7));
                if bar == 3 {
                    [3.5, 3.75].iter().for_each(|k| t.snare(b + k, 0.35));
                }
            }
            2 => (0..16).for_each(|k| t.hat(b + k as f32 / 4.0, [1.2, 0.5, 0.9, 0.5][k % 4], k % 8 == 6)),
            3 => {
                (0..16).for_each(|k| t.snare(b + k as f32 / 4.0, 0.15 + 0.045 * k as f32));
                [0.0, 1.0, 2.0, 3.0].iter().for_each(|k| t.kick(b + k));
            }
            4 => [(0.0, 1.4), (1.5, 0.9), (2.5, 0.45), (3.0, 0.9)].iter().for_each(|(k, l)| t.string(b + k, *l, ROOTS[bar], 0.42, 0.7, 0.0)),
            5 => (0..16).for_each(|k| {
                let up = if k % 4 == 2 { 12.0 } else { 0.0 };
                t.string(b + k as f32 / 4.0, 0.2, ROOTS[bar] + up, 0.36, if k % 4 == 0 { 1.0 } else { 0.45 }, 0.0);
            }),
            6 => {
                for (k, n) in CHORDS[bar].iter().enumerate() {
                    for (off, pan) in [(-0.07, -0.5), (0.0, 0.0), (0.08, 0.5)] {
                        t.string(b, 3.95, n + off, 0.085, 0.8, pan * if k == 1 { -1.0 } else { 1.0 });
                    }
                }
            }
            _ => {
                let c = CHORDS[bar];
                let tune = [c[0] + 12.0, c[2] + 12.0, c[1] + 12.0, c[2] + 12.0, c[0] + 24.0, c[2] + 12.0];
                for (k, n) in tune.iter().enumerate() {
                    t.string(b + k as f32 / 2.0 + if k > 3 { 0.5 } else { 0.0 }, 0.4, *n, 0.17, 0.6, 0.0);
                }
            }
        }
    }
    if i == 7 {
        t.echo(0.75, 0.45);
    }
    if i == 6 {
        t.echo(0.5, 0.25);
    }
    level(Clip { frames: t.f }, 0.85)
}

/// Drums on top of drums add up. All of it down together keeps the punch.
fn level(mut c: Clip, most: f32) -> Clip {
    let top = c.peaks(1)[0];
    if top > most {
        c.frames.iter_mut().for_each(|f| *f = [f[0] * most / top, f[1] * most / top]);
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_whole_bars_loud_enough_and_never_too_loud() {
        for (i, (name, _, beats)) in KIT.iter().enumerate() {
            let c = make(i, 97.0);
            assert_eq!(c.frames.len(), frames(*beats as f32, 97.0));
            let top = c.peaks(1)[0];
            assert!((0.15..0.98).contains(&top), "{name} peaks at {top}");
            let seam = (c.frames[0][0] - c.frames[c.frames.len() - 1][0]).abs();
            assert!(seam < 0.2, "{name} clicks when it goes round: {seam}");
        }
    }
}
