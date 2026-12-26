//! Where the beats fall. The tempo comes from how often the sound jumps, and then each beat is
//! placed on a jump near where it is due (after Ellis, "Beat Tracking by Dynamic Programming").

use decks_score::{Kind, Part};
use rustfft::{FftPlanner, num_complex::Complex};
use std::f32::consts::TAU;

pub const RATE: u32 = 22_050;
const HOP: usize = 256;
const SIZE: usize = 1024;
const FPS: f32 = RATE as f32 / HOP as f32;

/// How much each band of the sound grows from one moment to the next. The more it is squashed,
/// the more quiet sounds count beside loud ones.
pub fn jumps(sound: &[f32], rate: u32, size: usize, hop: usize, bands: &[(f32, f32)], squash: f32) -> Vec<Vec<f32>> {
    let fft = FftPlanner::new().plan_fft_forward(size);
    let shape: Vec<f32> = (0..size).map(|i| 0.5 - 0.5 * (TAU * i as f32 / size as f32).cos()).collect();
    let bin = |hz: f32| ((hz * size as f32 / rate as f32) as usize).min(size / 2);
    let mut before = vec![0f32; size / 2 + 1];
    let mut out = vec![Vec::new(); bands.len()];
    let mut buf = vec![Complex::default(); size];
    for t in 0..sound.len() / hop + 1 {
        for (i, b) in buf.iter_mut().enumerate() {
            let v = (t * hop + i).checked_sub(size / 2).and_then(|i| sound.get(i)).copied().unwrap_or(0.0);
            *b = Complex::new(v * shape[i], 0.0);
        }
        fft.process(&mut buf);
        let now: Vec<f32> = buf[..=size / 2].iter().map(|c| (1.0 + squash * c.norm()).ln()).collect();
        for (o, (lo, hi)) in out.iter_mut().zip(bands) {
            let (a, b) = (bin(*lo), bin(*hi).max(bin(*lo) + 1));
            o.push((a..b).map(|i| (now[i] - before[i]).max(0.0)).sum::<f32>() / (b - a) as f32);
        }
        before = now;
    }
    out
}

pub fn beats(sound: &[f32]) -> Vec<f32> {
    let bands = jumps(sound, RATE, SIZE, HOP, &[(30.0, 150.0), (150.0, 2000.0), (2000.0, 10_000.0)], 30.0);
    let n = bands[0].len();
    let mut env: Vec<f32> = (0..n).map(|t| bands.iter().map(|b| b[t]).sum()).collect();
    // Take away the slow swell, so loud parts don't outvote quiet ones.
    let around = |t: usize| &env[t.saturating_sub(40)..(t + 40).min(n)];
    env = (0..n).map(|t| (env[t] - around(t).iter().sum::<f32>() / around(t).len() as f32).max(0.0)).collect();
    let dev = (env.iter().map(|v| v * v).sum::<f32>() / n as f32).sqrt().max(1e-6);
    env.iter_mut().for_each(|v| *v = (*v / dev).min(5.0));

    // How well the song matches itself a while later, for every tempo from 60 to 200.
    let same = |lag: f32| {
        let (l, part) = (lag as usize, lag.fract());
        (0..n.saturating_sub(l + 1)).map(|t| env[t] * (env[t + l] * (1.0 - part) + env[t + l + 1] * part)).sum::<f32>() / n as f32
    };
    let mut best = (0.0, 120.0);
    let mut bpm = 60.0f32;
    while bpm <= 200.0 {
        let lag = 60.0 * FPS / bpm;
        // Two and four beats later should match as well. People mostly tap near 115.
        let taste = (-0.5 * ((bpm / 115.0).log2() / 0.7).powi(2)).exp();
        let v = (same(lag) + 0.5 * same(lag * 2.0) + 0.5 * same(lag * 4.0)) * taste;
        if v > best.0 {
            best = (v, bpm);
        }
        bpm += 0.5;
    }
    let gap = 60.0 * FPS / best.1;

    let (mut score, mut from) = (env.clone(), vec![usize::MAX; n]);
    for t in 0..n {
        let near = t.saturating_sub((gap * 2.0) as usize)..t.saturating_sub((gap * 0.5) as usize);
        let last = near.map(|p| (score[p] - 100.0 * ((t - p) as f32 / gap).ln().powi(2), p)).max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((s, p)) = last
            && s > 0.0
        {
            score[t] += s;
            from[t] = p;
        }
    }
    let tail = n.saturating_sub(gap as usize)..n;
    let Some(mut t) = tail.max_by(|a, b| score[*a].total_cmp(&score[*b])) else { return vec![] };
    let mut on = vec![t];
    while from[t] != usize::MAX {
        t = from[t];
        on.push(t);
    }
    on.reverse();
    // The beat most often hit low and hard is the first of the bar.
    let first = (0..4)
        .map(|k| {
            (on.iter().skip(k).step_by(4).map(|t| (t.saturating_sub(2)..(t + 3).min(n)).map(|i| bands[0][i]).fold(0.0, f32::max)).sum::<f32>(), k)
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(0, |b| b.1);
    // Frames are 12 ms apart, too coarse for one beat but not for a run of them.
    let raw: Vec<f32> = on.iter().map(|t| *t as f32 / FPS).collect();
    let smooth: Vec<f32> = (0..raw.len())
        .map(|i| {
            let r = 4.min(i).min(raw.len() - 1 - i);
            raw[i - r..=i + r].iter().sum::<f32>() / (2 * r + 1) as f32
        })
        .collect();
    let mut all = smooth[first.min(smooth.len())..].to_vec();
    // Carry on to the end, so notes after the last clear beat still have a place.
    let step = gap / FPS;
    // The bars before it too: a whole bar at a time, so the first beat stays the first.
    while let Some(f) = all.first().copied().filter(|f| *f > 4.0 * step) {
        for i in 1..=4 {
            all.insert(0, f - i as f32 * step);
        }
    }
    while let Some(l) = all.last().copied().filter(|l| *l < sound.len() as f32 / RATE as f32) {
        all.push(l + step);
    }
    all
}

/// Make the first beat the first of a bar. Bass lines and chords change there far more often
/// than anywhere else, and a kick falls there more often than not.
pub fn first_of_bar(beats: &mut Vec<f32>, parts: &[Part]) {
    if beats.len() < 9 {
        return;
    }
    let mut for_it = [0f32; 4];
    for p in parts {
        let mut near = vec![Vec::new(); beats.len()];
        for n in &p.notes {
            let i = beats.partition_point(|b| *b <= n.start);
            let i = if i == 0 || (i < beats.len() && beats[i] - n.start < n.start - beats[i - 1]) { i } else { i - 1 };
            let gap = beats[1] - beats[0];
            if i < beats.len() && (beats[i] - n.start).abs() < gap * 0.2 {
                near[i].push(n.pitch % 12);
            }
        }
        let mut last: Vec<u8> = Vec::new();
        for (i, now) in near.iter_mut().enumerate().filter(|(_, n)| !n.is_empty()) {
            now.sort_unstable();
            now.dedup();
            for_it[i % 4] += match p.kind {
                Kind::Drums => 0.3 * f32::from(u8::from(now.contains(&0)) - u8::from(now.contains(&0) && now.contains(&2))),
                Kind::Voice => 0.0,
                // How much of what sounds now is new.
                k => (if k == Kind::Bass { 2.0 } else { 1.0 }) * now.iter().filter(|n| !last.contains(n)).count() as f32 / now.len() as f32,
            };
            last = now.clone();
        }
    }
    let first = (0..4).max_by(|a, b| for_it[*a].total_cmp(&for_it[*b])).unwrap_or(0);
    // Keep the bars the beat tracker heard unless the notes clearly disagree.
    if for_it[first] > for_it[0] * 1.15 {
        let gap = beats[1] - beats[0];
        beats.drain(..first);
        while beats[0] > gap * 4.0 {
            let f = beats[0];
            (1..=4).for_each(|i| beats.insert(0, f - i as f32 * gap));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drum_pattern_is_counted() {
        for bpm in [92.0f32, 128.0] {
            let gap = 60.0 / bpm;
            let mut s = vec![0f32; RATE as usize * 24];
            let mut noise = 1u32;
            for b in 0..(22.0 / gap) as usize {
                // Low on one and three, noise on two and four, harder on the one.
                for i in 0..4000 {
                    let t = i as f32 / RATE as f32;
                    noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    let v =
                        if b % 2 == 0 { (TAU * 60.0 * t).sin() * if b % 4 == 0 { 0.9 } else { 0.4 } } else { (noise >> 16) as f32 / 65536.0 - 0.5 };
                    s[((0.7 + b as f32 * gap) * RATE as f32) as usize + i] += v * (-20.0 * t).exp();
                }
            }
            let got = beats(&s);
            let found = 60.0 * 20.0 / (got[30] - got[10]);
            assert!((found - bpm).abs() < 0.7, "{bpm} was heard as {found}");
            let off = ((got[8] - 0.7) / gap / 4.0).fract();
            assert!(!(0.06..=0.94).contains(&off), "the bar starts {off} of a bar late");
        }
    }
}
