//! The insides of boxes that turn, split, bend and shine. Each has a memory of its own, so a sound that
//! is playing and a whole file go through the same thing.

use crate::audio::{Frame, RATE};
use crate::fx::{Line, Space, Unit, pole};
use std::f32::consts::TAU;

const R: f32 = RATE as f32;

/// Where something that turns `hz` times a second is after `i` frames, from 0 to 1.
fn turn(hz: f32, i: usize) -> f32 {
    (f64::from(hz) * i as f64 / f64::from(RATE)).fract() as f32
}

/// The dark one: a lamp in the middle of four cells that don't agree. It limps, and that is the charm.
pub(crate) fn vibe(hz: f32, deep: f32, mut i: usize) -> Unit {
    let mut z = [[0f32; 2]; 4];
    Box::new(move |x| {
        for f in x {
            // A lamp warms up faster than it cools.
            let t = turn(hz, i);
            let lamp = if t < 0.38 { (t / 0.38 * TAU / 4.0).sin() } else { ((t - 0.38) / 0.62 * TAU / 4.0).cos().powf(1.6) };
            for s in 0..2 {
                let mut v = f[s];
                for (z, own) in z.iter_mut().zip([90.0, 420.0, 760.0, 1600.0]) {
                    let hz = own * 2f32.powf((lamp - 0.4) * 3.4 * deep);
                    let a = (1.0 - TAU * hz * 0.5 / R) / (1.0 + TAU * hz * 0.5 / R);
                    let y = -a * v + z[s];
                    z[s] = v + a * y;
                    v = y;
                }
                f[s] = (f[s] + v) * 0.62 * (1.0 - 0.25 * deep * (1.0 - lamp));
            }
            i += 1;
        }
    })
}

/// Up and down in pitch, all of it.
pub(crate) fn swim(hz: f32, deep: f32, mut i: usize) -> Unit {
    // `deep` is how far it goes, in semitones.
    let by = (2f32.powf(deep / 12.0) - 1.0) / (TAU * hz);
    let mut l = Line::new(by * 2.0 + 0.004);
    Box::new(move |x| {
        for f in x {
            l.push(*f);
            let d = (by * (1.0 + (TAU * turn(hz, i)).sin()) + 0.001) * R;
            *f = [l.back(d, 0), l.back(d, 1)];
            i += 1;
        }
    })
}

/// A horn that turns above and a drum that turns below, not as fast, each with a microphone on both sides.
pub(crate) fn spin(hz: f32, deep: f32, mut i: usize) -> Unit {
    let mut lines = [Line::new(0.012), Line::new(0.012)];
    let (k, mut low) = (pole(800.0), [0f32; 2]);
    Box::new(move |x| {
        for f in x {
            let mut out = [0f32; 2];
            for s in 0..2 {
                low[s] += (f[s] - low[s]) * k;
            }
            let high = [f[0] - low[0], f[1] - low[1]];
            for (l, (v, hz, far, loud)) in lines.iter_mut().zip([(high, hz, 0.00038, 0.55), (low, hz * 0.83, 0.00012, 0.35)]) {
                let m = (v[0] + v[1]) * 0.5;
                l.push([m; 2]);
                for (s, o) in out.iter_mut().enumerate() {
                    let near = (TAU * (turn(hz, i) + s as f32 * 0.42)).sin();
                    let v = l.back((far * (1.0 + near) * 2.0 + 0.0005) * R * deep.max(0.05), 0);
                    *o += v * (1.0 + near * loud * deep);
                }
            }
            *f = out;
            i += 1;
        }
    })
}

/// Loud and nearly silent in turn, in step with the song. `beat` in seconds.
pub(crate) fn chop(beat: f32, steps: f32, deep: f32, mut i: usize) -> Unit {
    let (hz, k, mut g) = (steps / beat, pole(220.0), 1f32);
    Box::new(move |x| {
        for f in x {
            g += (if turn(hz, i) < 0.5 { 1.0 } else { 1.0 - deep } - g) * k;
            *f = f.map(|v| v * g);
            i += 1;
        }
    })
}

/// Something at another pitch: two heads read the same tape faster or slower, and where one jumps back
/// the other is heard.
pub(crate) struct Shift {
    line: Line,
    at: f32,
    by: f32,
}

const HEAD: f32 = 0.055;

impl Shift {
    pub(crate) fn new(semitones: f32) -> Shift {
        Shift { line: Line::new(HEAD + 0.01), at: 0.0, by: 1.0 - 2f32.powf(semitones / 12.0) }
    }

    pub(crate) fn step(&mut self, f: Frame) -> Frame {
        let long = HEAD * R;
        self.line.push(f);
        self.at = (self.at + self.by / long).rem_euclid(1.0);
        let mut out = [0f32; 2];
        for t in [self.at, (self.at + 0.5).fract()] {
            let g = (t * TAU / 2.0).sin().powi(2);
            for (s, o) in out.iter_mut().enumerate() {
                *o += self.line.back(t * long + 2.0, s) * g;
            }
        }
        out
    }
}

pub(crate) fn shift(semitones: f32, wet: f32) -> Unit {
    let mut s = Shift::new(semitones);
    Box::new(move |x| {
        for f in x {
            let v = s.step(*f);
            *f = [0, 1].map(|c| f[c] * (1.0 - wet * 0.5) + v[c] * wet);
        }
    })
}

/// Everything times a tone that has nothing to do with it.
pub(crate) fn ring(hz: f32, wet: f32, mut i: usize) -> Unit {
    Box::new(move |x| {
        for f in x {
            let t = (TAU * turn(hz, i)).sin() * 1.4;
            *f = f.map(|v| v * (1.0 - wet) + v * t * wet);
            i += 1;
        }
    })
}

/// An echo that waits until nobody speaks.
pub(crate) fn polite(gap: f32, back: f32, wet: f32, loud: f32) -> Unit {
    let mut echo = crate::fx::repeats(gap, back, 1.0, 5200.0, true);
    let (up, down, mut env) = (pole(60.0), pole(1.6), 0f32);
    let mut w = Vec::new();
    Box::new(move |x| {
        w.clear();
        w.extend_from_slice(x);
        echo(&mut w);
        for (f, w) in x.iter_mut().zip(&w) {
            let a = f[0].abs().max(f[1].abs()) / loud;
            env += (a - env) * if a > env { up } else { down };
            let g = wet / (1.0 + (env * 3.0).powi(2));
            *f = [f[0] + (w[0] - f[0]) * g, f[1] + (w[1] - f[1]) * g];
        }
    })
}

/// A hall in which everything comes back an octave higher, and that again.
pub(crate) fn choir(seconds: f32, size: f32, wet: f32) -> Unit {
    let (mut room, mut up, mut last) = (Space::new(seconds, size, 5200.0), Shift::new(12.0), [0f32; 2]);
    let (k, mut z) = (pole(4200.0), [0f32; 2]);
    Box::new(move |x| {
        for f in x {
            let r = room.step([f[0] + last[0] * 0.42, f[1] + last[1] * 0.42]);
            last = up.step(r);
            z = [0, 1].map(|s| z[s] + (last[s] - z[s]) * k);
            last = z;
            for s in 0..2 {
                f[s] += (r[s] * 0.6 + z[s] * 0.8) * wet;
            }
        }
    })
}

/// Takes the pick away: every note comes up out of nothing, like a bow.
pub(crate) fn rise(seconds: f32, loud: f32) -> Unit {
    let (fast, slow, mut a, mut b) = (pole(70.0), pole(7.0), 0f32, 0f32);
    let (step, mut g, mut wait) = (1.0 / (seconds * R), 1f32, 0usize);
    Box::new(move |x| {
        for f in x {
            let v = f[0].abs().max(f[1].abs()) / loud;
            a += (v - a) * fast;
            b += (v - b) * slow;
            wait = wait.saturating_sub(1);
            // A stroke is when it is suddenly much louder than it was.
            if wait == 0 && a > b * 1.7 + 0.04 {
                (g, wait) = (g.min(0.02), (R * 0.09) as usize);
            }
            g = (g + step).min(1.0);
            let k = g * g;
            *f = f.map(|v| v * k);
        }
    })
}

/// More of one end and less of the other, in dB.
pub(crate) fn tilt(by: f32) -> Unit {
    let (k, mut low) = (pole(750.0), [0f32; 2]);
    let (a, b) = (10f32.powf(-by / 20.0), 10f32.powf(by / 20.0));
    Box::new(move |x| {
        for f in x {
            for s in 0..2 {
                low[s] += (f[s] - low[s]) * k;
                f[s] = low[s] * a + (f[s] - low[s]) * b;
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32) -> Vec<Frame> {
        (0..RATE as usize).map(|i| [(TAU * turn(hz, i)).sin() * 0.1; 2]).collect()
    }

    /// How often it goes up through nothing in a second.
    fn pitch(x: &[Frame]) -> usize {
        x.windows(2).filter(|w| w[0][0] <= 0.0 && w[1][0] > 0.0).count()
    }

    #[test]
    fn a_tone_is_moved_to_where_it_was_told() {
        for (by, hz) in [(12.0, 880), (-12.0, 220), (7.0, 659)] {
            let mut x = tone(440.0);
            shift(by, 2.0)(&mut x);
            let got = pitch(&x);
            assert!(got.abs_diff(hz) < 25, "{by}: {got}, not {hz}");
        }
    }

    #[test]
    fn a_vibrato_goes_as_far_as_it_says_and_ends_where_it_began() {
        let mut x = tone(440.0);
        swim(5.0, 1.0, 0)(&mut x);
        assert!(pitch(&x).abs_diff(440) < 4);
        let steps: Vec<usize> = x.windows(2).enumerate().filter(|(_, w)| w[0][0] <= 0.0 && w[1][0] > 0.0).map(|w| w.0).collect();
        let short = steps[20..].windows(2).map(|w| w[1] - w[0]).min().unwrap() as f32;
        let cents = 1200.0 * (R / 440.0 / short).log2();
        assert!((60.0..150.0).contains(&cents), "{cents}");
    }

    #[test]
    fn an_echo_is_polite() {
        // A note, and then silence: the echo is louder after it than during it.
        let mut x: Vec<Frame> = tone(300.0);
        x.iter_mut().skip(RATE as usize / 2).for_each(|f| *f = [0.0; 2]);
        let dry = x.clone();
        polite(0.2, 0.6, 0.8, 0.1)(&mut x);
        let left = |r: std::ops::Range<usize>| r.map(|i| (x[i][0] - dry[i][0]).abs()).fold(0f32, f32::max);
        assert!(left(28_000..34_000) > 2.0 * left(14_000..23_000), "{} {}", left(28_000..34_000), left(14_000..23_000));
    }
}
