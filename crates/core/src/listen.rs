//! Reads a line of single notes out of a track by itself, and says how sure a written note is. It
//! looks at which key has its whole row of overtones, not only the loudest tone, and takes the
//! likeliest way through the song: a hand stays where it is unless it hears a reason to move.

use crate::audio::{Frame, RATE};
use decks_score::Note;
use rustfft::{FftPlanner, num_complex::Complex};

/// Four samples made one: nothing above 4 kHz is needed to know a key.
const LESS: usize = 4;
const SIZE: usize = 4096;
const LOW: u8 = 20;
const KEYS: usize = 77;
const STEP: f32 = 0.01;

pub struct Track {
    /// How well every key fits, from moment to moment. One is a perfect row.
    keys: Vec<[f32; KEYS]>,
    loud: Vec<f32>,
    /// How much comes in new, every 5 ms, for finding strokes.
    new: Vec<f32>,
    usual: f32,
}

fn hz(k: f32) -> f32 {
    440.0 * 2f32.powf((k - 69.0) / 12.0)
}

impl Track {
    pub fn new(x: &[Frame]) -> Track {
        // Twice an average is filter enough here: what is left above folds back very softly.
        let mono: Vec<f32> = x.iter().map(|f| (f[0] + f[1]) * 0.5).collect();
        let soft = |v: &[f32]| -> Vec<f32> { v.windows(LESS).map(|w| w.iter().sum::<f32>() / LESS as f32).collect() };
        let small: Vec<f32> = soft(&soft(&mono)).into_iter().step_by(LESS).collect();
        let rate = RATE as f32 / LESS as f32;
        let (long, hop) = ((rate * 0.1) as usize, (rate * STEP) as usize);
        let fft = FftPlanner::new().plan_fft_forward(SIZE);
        let bin = rate / SIZE as f32;
        let top = (4200.0 / bin) as usize;
        let n = small.len().saturating_sub(long) / hop;
        let mut t = Track { keys: Vec::with_capacity(n), loud: Vec::with_capacity(n), new: Vec::new(), usual: 0.0 };
        t.new = fresh(&small);
        let mut buf = vec![Complex::default(); SIZE];
        for i in 0..n {
            buf.fill(Complex::default());
            for (k, (b, v)) in buf.iter_mut().zip(&small[i * hop..i * hop + long]).enumerate() {
                b.re = v * (0.5 - 0.5 * (std::f32::consts::TAU * k as f32 / long as f32).cos());
            }
            fft.process(&mut buf);
            let m: Vec<f32> = buf[..top].iter().map(|c| c.norm()).collect();
            t.loud.push(m.iter().map(|v| v * v).sum::<f32>().sqrt());
            // Every tone against what is around it, so that a loud bass doesn't drown its own overtones.
            let most = m.iter().copied().fold(0f32, f32::max);
            let wide = (180.0 / bin) as usize;
            let mut sums = vec![0f32; top + 1];
            (0..top).for_each(|k| sums[k + 1] = sums[k] + m[k]);
            let l: Vec<f32> = (0..top)
                .map(|k| {
                    let (a, b) = (k.saturating_sub(wide), (k + wide).min(top));
                    (m[k] / ((sums[b] - sums[a]) / (b - a) as f32 + most * 0.004 + 1e-9)).sqrt()
                })
                .collect();
            let at = |f: f32| {
                l.get((f * 0.985 / bin) as usize..((f * 1.015 / bin) as usize + 2).min(top)).unwrap_or(&[]).iter().copied().fold(0f32, f32::max)
            };
            t.keys.push(std::array::from_fn(|k| {
                let q = hz(f32::from(LOW) + k as f32);
                let (mut sum, mut all) = (0.0, 0.0);
                for h in (1..=10).take_while(|h| q * *h as f32 <= 4000.0) {
                    let w = 0.86f32.powi(h - 1);
                    // What stands between the overtones belongs to a lower note.
                    sum += w * (at(q * h as f32) - 0.5 * at(q * (h as f32 - 0.5)));
                    all += w;
                }
                sum / f32::max(all, 0.1)
            }));
        }
        let mut s = t.loud.clone();
        s.sort_by(f32::total_cmp);
        t.usual = s.get(s.len() * 9 / 10).copied().unwrap_or(0.0).max(1e-9);
        t
    }

    fn at(&self, t: f32) -> usize {
        // A window is known by its middle.
        (((t - 0.05) / STEP).max(0.0) as usize).min(self.keys.len().saturating_sub(1))
    }

    fn silent(&self, i: usize) -> bool {
        20.0 * (self.loud[i] / self.usual + 1e-9).log10() < -26.0
    }

    /// How well a note fits against the best fitting key, over its length: one is the best there is.
    /// None where the track is silent: there is nothing to hear.
    pub fn sure(&self, n: &Note) -> Option<f32> {
        if self.keys.is_empty() || !(LOW..LOW + KEYS as u8).contains(&n.pitch) {
            return None;
        }
        let (a, b) = (self.at(n.start + 0.03), self.at(n.end.min(n.start + 0.6)));
        let k = usize::from(n.pitch - LOW);
        let all: Vec<f32> =
            (a..=b.max(a)).filter(|i| !self.silent(*i)).map(|i| self.keys[i][k] / self.keys[i].iter().copied().fold(0.3, f32::max)).collect();
        (!all.is_empty()).then(|| all.iter().sum::<f32>() / all.len() as f32)
    }

    /// The key that fits best while this note sounds.
    pub fn best(&self, n: &Note) -> Option<u8> {
        self.sure(n)?;
        let (a, b) = (self.at(n.start + 0.03), self.at(n.end.min(n.start + 0.6)));
        let sum = |k: usize| self.keys[a..=b.max(a)].iter().map(|v| v[k]).sum::<f32>();
        (0..KEYS).max_by(|a, b| sum(*a).total_cmp(&sum(*b))).map(|k| k as u8 + LOW)
    }

    /// The line of single notes that is played here, between two keys.
    pub fn line(&self, low: u8, high: u8, loud: impl Fn(f32) -> f32) -> Vec<Note> {
        let (low, high) = (low.max(LOW), high.min(LOW + KEYS as u8 - 1));
        if self.keys.is_empty() || low >= high {
            return vec![];
        }
        let many = usize::from(high - low) + 1;
        let from = usize::from(low - LOW);
        // The last place is silence.
        let mut score = vec![0f32; many + 1];
        let mut back: Vec<Vec<u8>> = Vec::with_capacity(self.keys.len());
        for (i, k) in self.keys.iter().enumerate() {
            let k = &k[from..from + many];
            let most = k.iter().copied().fold(0.3, f32::max);
            let still = self.silent(i);
            let mut next = vec![0f32; many + 1];
            let mut b = vec![0u8; many + 1];
            for to in 0..=many {
                let (mut best, mut whom) = (f32::MIN, 0);
                for (was, s) in score.iter().enumerate() {
                    let cost = match (was == to, was == many || to == many) {
                        (true, _) => 0.0,
                        (_, true) => 1.2,
                        _ => 1.2 + 0.05 * was.abs_diff(to).min(12) as f32,
                    };
                    if s - cost > best {
                        (best, whom) = (s - cost, was);
                    }
                }
                let here = match (to == many, still) {
                    (true, true) => 3.0,
                    (true, false) => 0.55,
                    (false, _) => k[to] / most - if still { 1.0 } else { 0.0 },
                };
                (next[to], b[to]) = (best + here, whom as u8);
            }
            score = next;
            back.push(b);
        }
        let mut path = vec![0usize; back.len()];
        let mut at = (0..=many).max_by(|a, b| score[*a].total_cmp(&score[*b])).unwrap_or(many);
        for i in (0..back.len()).rev() {
            path[i] = at;
            at = usize::from(back[i][at]);
        }
        let time = |i: usize| i as f32 * STEP + 0.05;
        let strokes = self.strokes();
        let mut out: Vec<Note> = Vec::new();
        let mut i = 0;
        while i < path.len() {
            let j = i + path[i..].iter().take_while(|p| **p == path[i]).count();
            if path[i] < many {
                let (a, b) = (time(i), time(j.min(path.len() - 1)));
                // A note begins where it is struck, if that is near.
                let a = strokes.iter().copied().filter(|s| (s - a).abs() < 0.07).min_by(|x, y| (x - a).abs().total_cmp(&(y - a).abs())).unwrap_or(a);
                let mut cuts = vec![a];
                cuts.extend(strokes.iter().copied().filter(|s| *s > a + 0.07 && *s < b - 0.05));
                cuts.push(b);
                out.extend(cuts.windows(2).filter(|w| w[1] - w[0] >= 0.05).map(|w| Note {
                    start: w[0],
                    end: w[1],
                    pitch: low + path[i] as u8,
                    loud: loud(w[0]),
                }));
            }
            i = j;
        }
        out.sort_by(|a, b| a.start.total_cmp(&b.start));
        for i in 1..out.len() {
            out[i - 1].end = out[i - 1].end.min(out[i].start).max(out[i - 1].start + 0.03);
        }
        out
    }

    /// When something is struck, in seconds.
    fn strokes(&self) -> Vec<f32> {
        let mut s = self.new.clone();
        s.sort_by(f32::total_cmp);
        let part = |p: usize| s.get(s.len() * p / 100).copied().unwrap_or(0.0);
        // Out of the ordinary, and not nothing beside the strong ones.
        let least = (part(50) * 3.2).max(part(99) * 0.25);
        let n = &self.new;
        (3..n.len().saturating_sub(3))
            .filter(|i| n[*i] > least && n[i - 3..i + 4].iter().all(|v| *v <= n[*i]))
            .map(|i| i as f32 * 0.005 + 0.029)
            .collect()
    }
}

/// How much louder all tones together got within 15 ms, in short windows: that shows when.
fn fresh(x: &[f32]) -> Vec<f32> {
    const W: usize = 512;
    const HOP: usize = RATE as usize / LESS / 200;
    let fft = FftPlanner::new().plan_fft_forward(W);
    let all: Vec<Vec<f32>> = (0..x.len().saturating_sub(W) / HOP)
        .map(|i| {
            let mut b: Vec<Complex<f32>> = (x[i * HOP..i * HOP + W].iter().enumerate())
                .map(|(k, v)| Complex::new(v * (0.5 - 0.5 * (std::f32::consts::TAU * k as f32 / W as f32).cos()), 0.0))
                .collect();
            fft.process(&mut b);
            b[..W / 2].iter().map(|c| (1.0 + 200.0 * c.norm()).ln()).collect()
        })
        .collect();
    all.windows(4).map(|w| w[3].iter().zip(&w[0]).map(|(a, b)| (a - b).max(0.0)).sum::<f32>() / (W / 2) as f32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_read_from_the_sound() {
        // A string whose lowest tone is weak: the ear is easily an octave off there.
        let want = [(0.2, 33), (0.7, 33), (1.2, 40), (1.7, 28), (2.2, 45), (2.9, 33)];
        let mut x = vec![[0f32; 2]; RATE as usize * 4];
        for (i, (from, p)) in want.iter().enumerate() {
            let to = want.get(i + 1).map_or(3.4, |n| n.0);
            for (k, v) in x[(from * RATE as f32) as usize..(to * RATE as f32) as usize].iter_mut().enumerate() {
                let t = k as f32 / RATE as f32;
                let s: f32 = (1..12)
                    .map(|h| (std::f32::consts::TAU * (hz(*p as f32) * h as f32 * t).fract()).sin() * if h == 1 { 0.3 } else { 1.0 / h as f32 })
                    .sum();
                *v = [s * 0.2 * (-t * 3.0).exp() * (t * 200.0).min(1.0); 2];
            }
        }
        let t = Track::new(&x);
        let got = t.line(20, 60, |_| 0.7);
        assert_eq!(got.iter().map(|n| i32::from(n.pitch)).collect::<Vec<_>>(), want.map(|w| w.1), "{got:?}");
        assert!(got.iter().zip(want).all(|(n, w)| (n.start - w.0).abs() < 0.03), "{got:?}");
        let sure = |p: u8| t.sure(&Note { start: 1.2, end: 1.6, pitch: p, loud: 0.5 }).unwrap();
        assert!(sure(40) > 0.95 && sure(41) < 0.6 && sure(52) < 0.9, "{} {} {}", sure(40), sure(41), sure(52));
        assert!(t.sure(&Note { start: 3.7, end: 3.9, pitch: 40, loud: 0.5 }).is_none());
    }
}
