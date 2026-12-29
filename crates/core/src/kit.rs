//! Sounds to begin with, made here at whatever speed the song has. They belong to nobody, and
//! they loop without a seam because every tail runs on into the start.

use crate::audio::{Clip, Frame, RATE};
use crate::meter::{Meter, Touch, Turn};
use crate::pressure;
use crate::real::Note;
use std::f32::consts::TAU;

/// Name, lane and length in beats.
pub const KIT: [(&str, usize, usize); 8] =
    [("BEAT", 0, 16), ("SLOW BEAT", 0, 16), ("HATS", 0, 16), ("FILL", 0, 4), ("BASS", 1, 16), ("PULSE", 1, 16), ("CHORDS", 2, 16), ("LEAD", 3, 16)];

pub fn frames(beats: f32, bpm: f32) -> usize {
    (beats * 60.0 / bpm * RATE as f32).round() as usize
}

/// How long the last notes ring after the end, in frames.
const RING: usize = RATE as usize * 4;

pub(crate) struct Tape {
    pub f: Vec<Frame>,
    /// Frames in a quarter note, where it begins.
    pub beat: f32,
    /// Notes for a recorded instrument, if there is one to play them. As if the speed never changed.
    pub notes: Option<Vec<Note>>,
    pub turn: Turn,
    noise: u32,
}

impl Tape {
    #[cfg(test)]
    pub(crate) fn new(beats: f32, bpm: f32, noise: u32) -> Tape {
        Tape::of(beats, &Turn::plain(Meter::default(), bpm), noise)
    }

    /// `beats`: how long it is when it goes round.
    pub(crate) fn of(beats: f32, turn: &Turn, noise: u32) -> Tape {
        let n = if turn.long > 0.0 { turn.frame(turn.long) + RING } else { turn.frame(beats) };
        Tape { f: vec![[0.0; 2]; n], beat: 60.0 / turn.bpm[0] * RATE as f32, notes: None, turn: *turn, noise }
    }

    /// Nothing is struck after the end.
    fn over(&self, beat: f32) -> bool {
        self.turn.long > 0.0 && beat > self.turn.long - 0.01
    }

    fn touched(&self, beats: f32) -> f32 {
        match self.turn.touch {
            Touch::Staccato => (beats * 0.42).min(0.4),
            Touch::Legato => beats * 1.06,
            _ => beats,
        }
    }

    /// How long this lasts there, in seconds.
    pub(crate) fn hold(&self, beat: f32, beats: f32) -> f32 {
        (self.turn.frame(beat + self.touched(beats)) - self.turn.frame(beat)) as f32 / RATE as f32
    }

    /// Whether a recorded instrument takes this note. If not, it has to be made here.
    pub(crate) fn real(&mut self, beat: f32, beats: f32, note: f32, loud: f32) -> bool {
        let over = self.over(beat);
        let (at, long, loud) = ((beat * self.beat) as usize, (self.touched(beats) * self.beat) as usize, loud * self.turn.hard(beat));
        self.notes
            .as_mut()
            .map(|n| {
                if !over {
                    n.push(Note { at, long, key: note.round() as i32, loud })
                }
            })
            .is_some()
    }

    /// Put a recording in, at its own pitch or another. `kind`: what it is, because soft isn't only quieter.
    pub(crate) fn clip(&mut self, beat: f32, c: &Clip, loud: f32, pan: f32, speed: f32, kind: &str) {
        if self.over(beat) {
            return;
        }
        let (n, at, rings) = (self.f.len(), self.turn.frame(beat), self.turn.long > 0.0);
        let hard = self.turn.hard(beat);
        let by = self.turn.db(beat) + 20.0 * hard.log10();
        let mut top = pressure::Top::new(if kind == "kick" { 400.0 } else { 2500.0 }, (by * pressure::brighter(kind) / 10.0).clamp(-14.0, 8.0));
        let loud = loud * hard;
        let long = ((c.frames.len() as f32 / speed) as usize).min(if rings { n.saturating_sub(at) } else { n });
        for i in 0..long {
            let x = i as f32 * speed;
            let (k, part) = (x as usize, x.fract());
            let Some(a) = c.frames.get(k) else { break };
            let b = c.frames.get(k + 1).unwrap_or(a);
            let mut v: Frame = std::array::from_fn(|s| (a[s] + (b[s] - a[s]) * part) * loud);
            if let Some(t) = &mut top {
                v = t.run(v);
            }
            let f = &mut self.f[(at + i) % n];
            *f = [f[0] + v[0] * (1.0 - pan.max(0.0)), f[1] + v[1] * (1.0 + pan.min(0.0))];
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
        if self.over(beat) {
            return;
        }
        let (n, at, hard) = (self.f.len(), self.turn.frame(beat), self.turn.hard(beat));
        let most = if self.turn.long > 0.0 { n.saturating_sub(at) } else { n };
        for i in 0..((seconds * RATE as f32) as usize).min(most) {
            self.noise = self.noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let v = sound(i as f32 / RATE as f32, (self.noise >> 16) as f32 / 32768.0 - 1.0) * hard;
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
        let hold = self.hold(beat, beats);
        // Soft is duller, not only quieter.
        let bright = bright * 10f32.powf(self.turn.db(beat).min(0.0) / 40.0);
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
    play(i, &Turn::plain(Meter::default(), bpm))
}

/// How many bars there are on a pad of the kit.
pub fn bars(i: usize) -> usize {
    KIT[i].2 / 4
}

pub fn play(i: usize, turn: &Turn) -> Clip {
    let (m, long) = (turn.meter, turn.meter.quarters());
    let mut t = Tape::of(bars(i) as f32 * long, turn, 7 + i as u32);
    let (taps, steps) = (m.taps(), m.steps());
    let half = taps[taps.len() / 2].0 as f32 / 4.0;
    for bar in 0..bars(i) {
        let b = bar as f32 * long;
        // What an ordinary bar has on these sixteenths, wherever that is in this one.
        let on = |of: &[usize]| m.fit(of, false).into_iter().map(|s| b + s.0 as f32 / 4.0).collect::<Vec<_>>();
        let hats = m.fit(&[0, 2, 4, 6, 8, 10, 12, 14], true);
        match i {
            0 => {
                on(&[0, 4, 8, 12]).iter().for_each(|k| t.kick(*k));
                on(&[4, 12]).iter().for_each(|k| t.snare(*k, 0.8));
                for (k, was) in &hats {
                    let off = was % 4 == 2;
                    t.hat(b + *k as f32 / 4.0, if off { 1.0 } else { 0.5 }, off && bar % 2 == 1 && k + 2 == steps);
                }
                if bar % 2 == 1 {
                    t.kick(b + long - 0.5);
                }
            }
            1 => {
                on(&[0, 3, 10]).iter().for_each(|k| t.kick(*k));
                t.snare(b + half, 1.0);
                hats.iter().for_each(|k| t.hat(b + k.0 as f32 / 4.0, 0.6, k.0 + 2 == steps));
                if bar == 3 {
                    [0.5, 0.25].iter().for_each(|k| t.snare(b + long - k, 0.35));
                }
            }
            2 => taps.iter().enumerate().for_each(|(n, (at, many, _))| {
                (0..*many).for_each(|k| t.hat(b + (at + k) as f32 / 4.0, [1.2, 0.5, 0.9, 0.5][k % 4], n % 2 == 1 && k + 2 == *many));
            }),
            3 => {
                (0..steps).for_each(|k| t.snare(b + k as f32 / 4.0, 0.15 + 0.72 * k as f32 / steps as f32));
                taps.iter().for_each(|k| t.kick(b + k.0 as f32 / 4.0));
            }
            4 => {
                let on = m.fit(&[0, 6, 10, 12], false);
                for (n, (k, was)) in on.iter().enumerate() {
                    let room = (on.get(n + 1).map_or(steps, |o| o.0) - k) as f32 / 4.0 - 0.1;
                    t.string(
                        b + *k as f32 / 4.0,
                        room.min([1.4, 0.9, 0.45, 0.9][[0, 6, 10, 12].iter().position(|w| w == was).unwrap_or(0)]),
                        ROOTS[bar],
                        0.42,
                        0.7,
                        0.0,
                    );
                }
            }
            5 => taps.iter().for_each(|(at, many, _)| {
                for k in 0..*many {
                    let up = if k == 2 { 12.0 } else { 0.0 };
                    t.string(b + (at + k) as f32 / 4.0, 0.2, ROOTS[bar] + up, 0.36, if k == 0 { 1.0 } else { 0.45 }, 0.0);
                }
            }),
            6 => {
                for (k, n) in CHORDS[bar].iter().enumerate() {
                    for (off, pan) in [(-0.07, -0.5), (0.0, 0.0), (0.08, 0.5)] {
                        t.string(b, long - 0.05, n + off, 0.085, 0.8, pan * if k == 1 { -1.0 } else { 1.0 });
                    }
                }
            }
            _ => {
                let c = CHORDS[bar];
                let tune = [c[0] + 12.0, c[2] + 12.0, c[1] + 12.0, c[2] + 12.0, c[0] + 24.0, c[2] + 12.0];
                let when = [0, 1, 2, 3, 5, 6, 8, 9, 10, 11, 13].into_iter().filter(|e| e * 2 < steps);
                for (e, n) in when.zip(tune.iter().cycle()) {
                    t.string(b + e as f32 / 2.0, 0.4, *n, 0.17, 0.6, 0.0);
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
    let mut c = level(Clip { frames: t.f }, 0.85);
    turn.swell(&mut c.frames);
    c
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
