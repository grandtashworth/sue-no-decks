//! Drums, told apart by where their sound is: a kick is low, a snare is in the middle with
//! noise on top, and cymbals are only high. Toms are not told apart yet.

use crate::beat::jumps;
use decks_score::Note;

pub const RATE: u32 = 44_100;
const HOP: usize = 441;

const KICK: u8 = 36;
const SNARE: u8 = 38;
const HAT: u8 = 42;

/// The moments a band jumps well above what is usual around it.
fn peaks(x: &[f32], over: f32) -> Vec<(usize, f32)> {
    let mut out: Vec<(usize, f32)> = Vec::new();
    for t in 1..x.len().saturating_sub(1) {
        let near = &x[t.saturating_sub(12)..(t + 12).min(x.len())];
        let usual = near.iter().sum::<f32>() / near.len() as f32;
        if x[t] > x[t - 1] && x[t] >= x[t + 1] && x[t] > usual * 1.8 {
            match out.last_mut() {
                // One hit can jump twice. 60 ms is quicker than anyone plays.
                Some(l) if t - l.0 < 6 => {
                    if x[t] > l.1 {
                        *l = (t, x[t]);
                    }
                }
                _ => out.push((t, x[t])),
            }
        }
    }
    // Measured against the hardest hits, not the whole track: then a leak from another drum
    // stays small however few hits there are.
    let mut hard: Vec<f32> = out.iter().map(|p| p.1).collect();
    hard.sort_by(f32::total_cmp);
    let top = hard.get(hard.len() * 9 / 10).copied().unwrap_or(1.0).max(1e-6);
    out.iter_mut().for_each(|p| p.1 = (p.1 / top).min(1.0));
    out.retain(|p| p.1 > over);
    out
}

pub fn hits(sound: &[f32]) -> Vec<Note> {
    let b = jumps(sound, RATE, 1024, HOP, &[(30.0, 110.0), (170.0, 500.0), (1500.0, 5000.0), (8000.0, 16_000.0)], 0.5);
    let body: Vec<f32> = b[1].iter().zip(&b[2]).map(|(a, c)| (a * c).sqrt()).collect();
    let mut out = Vec::new();
    let mut add = |found: Vec<(usize, f32)>, pitch: u8| {
        out.extend(found.into_iter().map(|(t, loud)| {
            let start = (t * HOP) as f32 / RATE as f32;
            Note { start, end: start + 0.1, pitch, loud }
        }));
    };
    let kicks = peaks(&b[0], 0.5);
    // A hard kick reaches the middle too. It is only a snare if the noise is there as well.
    let snares: Vec<_> = peaks(&body, 0.45).into_iter().filter(|s| !kicks.iter().any(|k| k.0.abs_diff(s.0) < 3 && s.1 < 0.8 * k.1)).collect();
    let hats: Vec<_> = peaks(&b[3], 0.25).into_iter().filter(|h| !snares.iter().any(|s| s.0.abs_diff(h.0) < 3 && h.1 < 0.6)).collect();
    add(kicks, KICK);
    add(snares, SNARE);
    add(hats, HAT);
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    out
}

#[test]
fn kick_snare_and_hat_are_told_apart() {
    let mut s = vec![0f32; RATE as usize * 4];
    let mut noise = 1u32;
    let mut last = 0.0;
    for b in 0..14 {
        let at = (0.25 + b as f32 * 0.25) * RATE as f32;
        for i in 0..6000 {
            let t = i as f32 / RATE as f32;
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let white = (noise >> 16) as f32 / 32768.0 - 1.0;
            let high = white - last;
            last = white;
            s[at as usize + i] += match b % 4 {
                0 => 0.8 * (std::f32::consts::TAU * 55.0 * t).sin() * (-15.0 * t).exp(),
                2 => (0.4 * white + 0.4 * (std::f32::consts::TAU * 220.0 * t).sin()) * (-18.0 * t).exp(),
                _ => 0.15 * high * (-60.0 * t).exp(),
            };
        }
    }
    let got = hits(&s);
    let at = |b: usize| -> Vec<u8> { got.iter().filter(|n| (n.start - 0.25 - b as f32 * 0.25).abs() < 0.03).map(|n| n.pitch).collect() };
    for b in 0..14 {
        let want = [KICK, HAT, SNARE, HAT][b % 4];
        assert!(at(b).contains(&want), "hit {b}: {:?} without {want}", at(b));
        if want != SNARE {
            assert!(!at(b).contains(&SNARE), "hit {b} was called a snare too: {got:?}");
        }
    }
}
