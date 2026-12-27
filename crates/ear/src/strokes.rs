//! Fast picked guitars and basses. The network that writes down notes hears one long note where
//! somebody plays eight short ones, most of all through a loud amplifier. The strokes themselves
//! are plain to see: each is a sudden jump high up in the sound. So they are found there, and what
//! was played is read from the sound just after.

use crate::beat::jumps;
use decks_score::{Kind, Note};
use rustfft::{FftPlanner, num_complex::Complex};

const HOP: usize = 110;

/// The moments something was struck, in seconds.
fn strokes(sound: &[f32], rate: u32, over: f32) -> Vec<f32> {
    let level = sound.iter().map(|v| v.abs()).sum::<f32>() / sound.len().max(1) as f32;
    let even: Vec<f32> = sound.iter().map(|v| v / level.max(1e-5) * 0.05).collect();
    let f = &jumps(&even, rate, 512, HOP, &[(1000.0, 7000.0)], 5.0)[0];
    let mut sorted = f.clone();
    sorted.sort_by(f32::total_cmp);
    let top = sorted.get(sorted.len() * 99 / 100).copied().unwrap_or(0.0);
    (8..f.len().saturating_sub(8))
        .filter(|&i| {
            let near = &f[i.saturating_sub(40)..(i + 40).min(f.len())];
            let usual = near.iter().sum::<f32>() / near.len() as f32;
            f[i] > top * 0.15 && f[i] > usual * over && f[i - 8..i].iter().all(|v| *v < f[i]) && f[i + 1..i + 9].iter().all(|v| *v <= f[i])
        })
        .map(|i| (i * HOP) as f32 / rate as f32)
        .collect()
}

/// How strongly each key from `low` to `high` sounds between two moments: its first ten overtones.
struct Keys {
    plan: std::sync::Arc<dyn rustfft::Fft<f32>>,
    low: u8,
    high: u8,
}

const SIZE: usize = 32_768;

impl Keys {
    fn new(low: u8, high: u8) -> Keys {
        Keys { plan: FftPlanner::new().plan_fft_forward(SIZE), low, high }
    }

    fn hear(&self, sound: &[f32], rate: u32, from: f32, to: f32) -> Option<Vec<f32>> {
        let (a, b) = ((from * rate as f32) as usize, ((to * rate as f32) as usize).min(sound.len()));
        let s = sound.get(a..b).filter(|s| s.len() > rate as usize / 25)?;
        let mut x = vec![Complex::default(); SIZE];
        for (i, (x, v)) in x.iter_mut().zip(s).enumerate() {
            x.re = v * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / s.len() as f32).cos());
        }
        self.plan.process(&mut x);
        // The root evens it out: one loud overtone shouldn't decide.
        let f: Vec<f32> = x[..SIZE / 2].iter().map(|c| c.norm().sqrt()).collect();
        let usual = f.iter().sum::<f32>() / f.len() as f32;
        let of = |key: u8| {
            let hz = 440.0 * 2f32.powf((f32::from(key) - 69.0) / 12.0);
            (1..=10i32)
                .map(|h| {
                    let at = hz * h as f32 * SIZE as f32 / rate as f32;
                    let wide = (at * 0.012) as usize + 1;
                    let l = f.get(at as usize - wide..(at as usize + wide + 1).min(f.len())).unwrap_or(&[]);
                    0.9f32.powi(h) * l.iter().copied().fold(0.0, f32::max)
                })
                .sum::<f32>()
        };
        (usual > 1e-6).then(|| (self.low..=self.high).map(|k| of(k) / usual).collect())
    }
}

/// Where a note struck at `t` has faded by 18 dB, or the next one begins. A muted note and one that
/// rings are the same until then, and it is most of what makes them sound right.
fn fade(sound: &[f32], rate: u32, t: f32, next: f32) -> f32 {
    let step = rate as usize * 3 / 100;
    let from = (t * rate as f32) as usize;
    let to = ((next * rate as f32) as usize).min(sound.len());
    let mut top = 0f32;
    for (i, c) in sound.get(from..to).unwrap_or(&[]).chunks(step).enumerate() {
        let level = c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32;
        top = top.max(level);
        if level < top * 0.0158 {
            return (t + i as f32 * 0.03).max(t + 0.05).min(next);
        }
    }
    next
}

/// Put the strokes into what the network heard.
pub fn strike(notes: Vec<Note>, sound: &[f32], rate: u32, kind: Kind) -> Vec<Note> {
    let bass = kind == Kind::Bass;
    let at = strokes(sound, rate, 2.2);
    // Where the network hears the strokes itself, it knows better than this.
    let known = at.iter().filter(|t| notes.iter().any(|n| (n.start - **t).abs() < 0.05)).count();
    if at.len() < 20 || known * 100 > at.len() * 46 {
        return notes;
    }
    // A guitar's strokes are softer than a bass player's, so listen closer now it is worth it.
    let at = if bass { at } else { strokes(sound, rate, 1.7) };
    let keys = if bass { Keys::new(26, 60) } else { Keys::new(30, 64) };
    let long = sound.len() as f32 / rate as f32;
    let mut out = Vec::new();
    let mut used = vec![false; notes.len()];
    let edges: Vec<f32> = at.iter().copied().chain([long]).collect();
    for w in edges.windows(2) {
        let (t, next) = (w[0], w[1]);
        // What the network heard sounding just after the stroke.
        let when = (t + 0.05).min((t + next) * 0.5);
        let on: Vec<usize> = (0..notes.len()).filter(|i| notes[*i].start <= when && notes[*i].end > when).collect();
        on.iter().for_each(|i| used[*i] = true);
        let until = fade(sound, rate, t, next);
        let loud = on.iter().map(|i| notes[*i].loud).fold(0f32, f32::max);
        if !bass && !on.is_empty() {
            out.extend(on.iter().map(|i| Note { start: t, end: notes[*i].end.min(next).max(t + 0.05), ..notes[*i] }));
            continue;
        }
        let Some(k) = keys.hear(sound, rate, t + 0.02, (t + 0.2).min(next + 0.01)) else { continue };
        let Some(best) = (0..k.len()).max_by(|a, b| k[*a].total_cmp(&k[*b])) else { continue };
        let pitch = keys.low + best as u8;
        let loud = if loud > 0.0 { loud } else { 0.6 };
        out.push(Note { start: t, end: until, pitch, loud });
    }
    // Soft notes without a stroke stay as they were heard.
    out.extend(notes.iter().zip(&used).filter(|(n, u)| !**u && !at.iter().any(|t| (t - n.start).abs() < 0.05)).map(|(n, _)| *n));
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    out
}

#[test]
fn fast_strokes_on_one_note_are_counted_and_named() {
    let rate = 22_050;
    let mut s = vec![0f32; rate as usize * 5];
    for i in 0..40 {
        let (from, hz) = ((0.2 + i as f32 * 0.11) * rate as f32, if i < 20 { 55.0 } else { 73.416 });
        for k in 0..2300 {
            let t = k as f32 / rate as f32;
            let tone: f32 = (1..12).map(|h| (std::f32::consts::TAU * hz * h as f32 * t).sin() / h as f32).sum();
            let pick = (std::f32::consts::TAU * 3100.0 * t).sin() * (-300.0 * t).exp();
            s[from as usize + k] += (tone * 0.3 + pick) * (-9.0 * t).exp();
        }
    }
    // The network heard two long notes.
    let long = |start, end, pitch| Note { start, end, pitch, loud: 0.7 };
    let got = strike(vec![long(0.2, 2.4, 33), long(2.4, 4.6, 38)], &s, rate, Kind::Bass);
    let right = (0..40).filter(|i| {
        let (at, want) = (0.2 + *i as f32 * 0.11, if *i < 20 { 33 } else { 38 });
        got.iter().any(|n| (n.start - at).abs() < 0.03 && n.pitch == want)
    });
    let right = right.count();
    assert!(right > 34 && got.len() < 46, "{right} of 40 right, {} written", got.len());
}
