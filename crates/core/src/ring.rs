//! Sounds that go round without a seam. A sound is searched for two places that are alike, and
//! where it goes back from the second to the first, what came before the first fades in.

use crate::audio::{Frame, RATE};
use serde::{Deserialize, Serialize};

/// The rate at which places are compared. The rest is found at the full rate.
const ROUGH: usize = 4000;

/// How a sound goes round: it plays up to `to`, and goes on from `from`. In frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ring {
    pub from: usize,
    pub to: usize,
    /// How long the two places fade into each other. Never more than there is before `from`.
    pub join: usize,
    /// How alike they are, from 0 to 1. Sounds that are alike add up louder, so they fade another way.
    pub like: f32,
}

impl Ring {
    /// One that can be played: a file on disk may say anything.
    pub fn sound(self, long: usize) -> Option<Ring> {
        let to = self.to.min(long);
        let many = to.checked_sub(self.from).filter(|n| *n >= RATE as usize / 100)?;
        Some(Ring { to, join: self.join.min(self.from).min(many), like: self.like.clamp(0.0, 1.0), ..self })
    }

    pub fn long(&self) -> usize {
        self.to - self.from
    }

    /// Where in the sound one is after this many frames.
    pub fn place(&self, x: usize) -> usize {
        if x < self.to { x } else { self.from + (x - self.from) % self.long() }
    }

    /// What is heard after this many frames.
    pub fn frame(&self, x: usize, get: impl Fn(usize) -> Frame) -> Frame {
        let at = self.place(x);
        let f = get(at);
        let into = (at + self.join).saturating_sub(self.to);
        if self.join == 0 || at + self.join < self.to {
            return f;
        }
        let new = (into as f32 + 0.5) / self.join as f32;
        let old = 1.0 - new;
        // As loud all the way across, however alike the two are.
        let up = (old * old + new * new + 2.0 * old * new * self.like).sqrt().recip();
        let g = get(at - self.long());
        std::array::from_fn(|c| (f[c] * old + g[c] * new) * up)
    }

    /// The best place to go round in a sound of `long` frames, if there is one worth it.
    /// It keeps as much of the sound as it can: the longer a loop, the less one notices it.
    pub fn find(long: usize, get: impl Fn(usize) -> Frame) -> Option<Ring> {
        let rate = RATE as usize;
        if long < rate * 2 / 5 {
            return None;
        }
        let one = |i: usize| get(i).iter().sum::<f32>() / 2.0;
        let by = rate / ROUGH;
        let rough: Vec<f32> = (0..long / by).map(|i| (i * by..(i + 1) * by).map(one).sum::<f32>() / by as f32).collect();
        let n = rough.len();
        let join = (n / 5).min(ROUGH * 3 / 2);
        let look = join.min(ROUGH / 4);
        // The sums of squares up to each place, so that no loudness is added up twice.
        let mut sums = vec![0f64];
        for v in &rough {
            sums.push(sums[sums.len() - 1] + f64::from(v * v));
        }
        let power = |i: usize| (sums[i + look] - sums[i]) as f32 / look as f32;
        let most = (0..n - look).map(power).fold(0f32, f32::max);
        if most < 1e-9 {
            return None;
        }
        let score = |a: usize, b: usize| {
            let (p, q) = (power(a), power(b));
            // What has died away is no place to go round.
            if p.min(q) < most * 0.003 {
                return (f32::MIN, 0.0);
            }
            let dot: f32 = rough[a..a + look].iter().zip(&rough[b..b + look]).map(|(x, y)| x * y).sum::<f32>() / look as f32;
            let like = dot / (p * q).sqrt();
            let step = (10.0 * (p / q).log10()).abs();
            (like - step * 0.06 + 0.15 * (b - a) as f32 / n as f32, like)
        };
        // `a` and `b` are where the fade begins: it ends at the two places themselves.
        let last = n - join.max(look);
        let least = (n * 3 / 10).max(ROUGH / 10);
        let mut best = (f32::MIN, 0, 0, 0.0);
        for k in 0..12 {
            let a = k * (n / 4) / 12;
            // Of a whole piece of music only the end is searched.
            for b in (a + least).max(last.saturating_sub(ROUGH * 5))..last {
                let (s, like) = score(a, b);
                if s > best.0 {
                    best = (s, a, b, like);
                }
            }
        }
        if best.0 == f32::MIN {
            return None;
        }
        // The same at the full rate, a few frames to either side.
        let (a, b, wide) = (best.1 * by, best.2 * by, look * by / 2);
        let same = |b: usize| (0..wide).map(|i| one(a + i) * one(b + i)).sum::<f32>();
        let top = long - join * by;
        let b = (b.saturating_sub(by)..=(b + by).min(top)).max_by(|x, y| same(*x).total_cmp(&same(*y)))?;
        Ring { from: a + join * by, to: b + join * by, join: join * by, like: best.3.max(0.0) }.sound(long)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    fn dice(n: &mut u32) -> f32 {
        *n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (*n >> 8) as f32 / 8_388_608.0 - 1.0
    }

    /// The largest step from one frame to the next.
    fn step(f: &[Frame]) -> f32 {
        f.windows(2).map(|w| (w[1][0] - w[0][0]).abs()).fold(0.0, f32::max)
    }

    #[test]
    fn a_held_note_goes_round_without_a_seam() {
        // Two strings that beat against each other, with a beginning and an end of their own.
        let long = RATE as usize * 5;
        let sound: Vec<Frame> = (0..long)
            .map(|i| {
                let t = i as f32 / RATE as f32;
                let e = (t / 0.4).min(1.0) * ((5.0 - t) / 0.6).min(1.0);
                [e * 0.2 * ((TAU * 220.0 * t).sin() + (TAU * 331.3 * t).sin()); 2]
            })
            .collect();
        let r = Ring::find(long, |i| sound[i]).unwrap();
        assert!(r.like > 0.9 && r.long() > RATE as usize * 3 / 2, "{r:?}");
        let round: Vec<Frame> = (0..long * 4).map(|x| r.frame(x, |i| sound[i])).collect();
        assert!(step(&round) <= step(&sound) * 1.05, "no click");
        let loud = |f: &[Frame]| (f.iter().map(|f| f[0] * f[0]).sum::<f32>() / f.len() as f32).sqrt();
        let part = RATE as usize / 5;
        let all: Vec<f32> = round[r.from..].chunks_exact(part).map(loud).collect();
        let (low, high) = all.iter().fold((f32::MAX, 0f32), |m, v| (m.0.min(*v), m.1.max(*v)));
        assert!(20.0 * (high / low).log10() < 2.5, "no hole and no bump: {low} {high}");
    }

    #[test]
    fn what_is_never_alike_stays_as_loud() {
        // Wind: no two places are the same.
        let (long, mut n) = (RATE as usize * 4, 7);
        let sound: Vec<Frame> = (0..long).map(|_| [dice(&mut n) * 0.2; 2]).collect();
        let r = Ring::find(long, |i| sound[i]).unwrap();
        assert!(r.like < 0.4, "{r:?}");
        let loud = |a: usize| ((a..a + 4800).map(|x| r.frame(x, |i| sound[i])[0].powi(2)).sum::<f32>() / 4800.0).sqrt();
        let (mid, plain) = (loud(r.to - r.join / 2 - 2400), loud(r.from));
        assert!((20.0 * (mid / plain).log10()).abs() < 1.0, "{mid} {plain}");
    }

    #[test]
    fn silence_and_specks_have_no_ring_and_a_damaged_one_is_mended() {
        assert_eq!(Ring::find(RATE as usize * 3, |_| [0.0; 2]), None);
        assert_eq!(Ring::find(100, |_| [0.5; 2]), None);
        assert_eq!(Ring { from: 9, to: 3, ..Default::default() }.sound(100_000), None);
        let r = Ring { from: 1000, to: 900_000, join: 5000, like: 7.0 }.sound(48_000).unwrap();
        assert_eq!((r.to, r.join, r.like), (48_000, 1000, 1.0));
        assert_eq!((r.place(47_999), r.place(48_000), r.place(48_000 + 47_000)), (47_999, 1000, 1000));
    }
}
