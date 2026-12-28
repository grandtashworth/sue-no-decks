//! How hard each note is played. Whoever writes notes down only knows how sure they are of each, and
//! that has nothing to do with the hand. The song's own track knows: a string that is dug into isn't only
//! louder but brighter, starts with more of a snap, and a hand laid on it lets it die at once.

use crate::audio::{Frame, RATE};
use decks_score::Note;
use rustfft::{FftPlanner, num_complex::Complex};
use std::f32::consts::TAU;

/// What a hand did with the notes that begin together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Felt {
    pub at: f32,
    /// From 0 to 1, as the loudness of a note. The usual touch is `USUAL`.
    pub hard: f32,
    /// How much louder than usual, in dB, as it was measured.
    pub level: f32,
    /// How much brighter than usual at this pitch, in dB. None: as that hardness makes it.
    pub tone: Option<f32>,
    /// How much more of a snap at the start, in dB.
    pub snap: f32,
    /// The hand lies on the strings.
    pub muted: bool,
    /// How much sooner it dies than usual, in dB a second. How well the other hand holds it.
    pub dies: f32,
}

pub const USUAL: f32 = 0.6;

/// How much of it is played, by name. Empty is as it was played.
pub const AMOUNTS: [(&str, f32); 4] = [("", 1.0), ("TWICE AS MUCH", 2.0), ("HALF AS MUCH", 0.5), ("NONE, A MACHINE", 0.0)];

pub fn amount(name: &str) -> f32 {
    AMOUNTS.iter().find(|a| a.0 == name).map_or(1.0, |a| a.1)
}

pub fn next(now: &str, up: bool) -> &'static str {
    let n = AMOUNTS.len();
    let at = AMOUNTS.iter().position(|a| a.0 == now).unwrap_or(0);
    AMOUNTS[(at + if up { 1 } else { n - 1 }) % n].0
}

/// What loudness means in strength. Scores are written to come out right with this (docs/song-sheet.md).
pub fn gain(loud: f32) -> f32 {
    0.25 + 0.75 * loud * loud
}

pub fn db(loud: f32) -> f32 {
    20.0 * gain(loud).log10()
}

/// The loudness that is so many dB from the usual touch.
fn loud(by: f32) -> f32 {
    ((gain(USUAL) * 10f32.powf(by / 20.0) - 0.25).max(0.0) / 0.75).sqrt().clamp(0.1, 1.0)
}

/// How many dB the top gains when something is played 10 dB harder. Measured on recordings of the same
/// note at several strengths, up to 40 instruments of each kind.
pub fn brighter(kind: &str) -> f32 {
    match kind {
        "guitar" => 13.6,
        "bass" => 14.6,
        "keys" => 7.4,
        "kick" => 7.5,
        "tom" => 5.6,
        "crash" => 2.3,
        "hat" => 1.6,
        "wind" => 6.5,
        // Snares, rides, open hats and the rest: louder, and that is all.
        _ => 0.0,
    }
}

fn hz(pitch: u8) -> f32 {
    440.0 * 2f32.powf((f32::from(pitch) - 69.0) / 12.0)
}

/// Where the top of a note begins.
pub fn split(hz: f32) -> f32 {
    (hz * 4.5).clamp(700.0, 3000.0)
}

/// How strong a note is once it has begun: the loudest sixteenth of a second of its start.
pub fn body(x: &[Frame]) -> f32 {
    let part = RATE as usize / 16;
    let power = |w: &[Frame]| w.iter().map(|f| (f[0] * f[0] + f[1] * f[1]) * 0.5).sum::<f32>() / part as f32;
    x[..x.len().min(part * 5)].chunks(part).map(power).fold(0f32, f32::max).sqrt()
}

fn middle(v: &[f32]) -> f32 {
    let mut v: Vec<f32> = v.iter().copied().filter(|v| v.is_finite()).collect();
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

/// Read what the hand did from the song's own track. None where there is too little to compare.
/// `dirty`: through an amplifier that makes loud and soft alike, so small differences mean more.
pub fn read(track: &[Frame], notes: &[Note], kind: &str, dirty: bool) -> Option<Vec<Felt>> {
    let x: Vec<f32> = track.iter().map(|f| (f[0] + f[1]) * 0.5).collect();
    let rate = RATE as f32;
    let power = |from: f32, to: f32| {
        let at = |t: f32| ((t.max(0.0) * rate) as usize).min(x.len());
        let w = &x[at(from)..at(to).max(at(from))];
        w.iter().map(|v| v * v).sum::<f32>() / w.len().max(1) as f32
    };
    let db = |p: f32| 10.0 * (p + 1e-10).log10();
    // Each drum has a place of its own, and what else is struck then is somebody else.
    let band = match kind {
        "kick" => Some((30.0, 150.0)),
        "snare" | "clap" => Some((180.0, 5000.0)),
        "tom" => Some((70.0, 400.0)),
        "hat" | "open-hat" | "ride" | "crash" => Some((6000.0, 16_000.0)),
        "percussion" => Some((200.0, 12_000.0)),
        _ => None,
    };
    let mut groups: Vec<(f32, u8)> = Vec::new();
    let mut sorted: Vec<&Note> = notes.iter().collect();
    sorted.sort_by(|a, b| a.start.total_cmp(&b.start));
    for n in sorted {
        match groups.last_mut() {
            Some(g) if n.start - g.0 < 0.03 => g.1 = g.1.min(n.pitch),
            _ => groups.push((n.start, n.pitch)),
        }
    }
    if groups.len() < 6 {
        return None;
    }
    const SIZE: usize = 4096;
    let fft = FftPlanner::new().plan_fft_forward(SIZE);
    let mut buf = vec![Complex::default(); SIZE];
    // Level, top against bottom, snap, and how far it has died a moment later.
    let mut all: Vec<[f32; 4]> = Vec::with_capacity(groups.len());
    for (i, (t, pitch)) in groups.iter().enumerate() {
        let next = groups.get(i + 1).map_or(f32::MAX, |g| g.0) - t;
        let from = ((t - 0.005).max(0.0) * rate) as usize;
        for (k, b) in buf.iter_mut().enumerate() {
            let v = x.get(from + k).copied().unwrap_or(0.0);
            *b = Complex::new(v * (0.5 - 0.5 * (TAU * k as f32 / SIZE as f32).cos()), 0.0);
        }
        fft.process(&mut buf);
        let sum = |lo: f32, hi: f32| {
            let bin = |f: f32| ((f * SIZE as f32 / rate) as usize).clamp(1, SIZE / 2 - 1);
            buf[bin(lo)..=bin(hi)].iter().map(|c| c.norm_sqr()).sum::<f32>() / (SIZE * SIZE) as f32 * 8.0
        };
        let cut = split(hz(*pitch));
        let level = match band {
            Some((lo, hi)) => db(sum(lo, hi)),
            None => (0..4).map(|k| db(power(t + k as f32 * 0.015, t + k as f32 * 0.015 + 0.06))).fold(f32::MIN, f32::max),
        };
        let first = (-2..6).map(|k| db(power(t + k as f32 * 0.01, t + k as f32 * 0.01 + 0.01))).fold(f32::MIN, f32::max);
        let later = if next > 0.17 { db(power(t + 0.1, t + 0.16)) } else { f32::NAN };
        all.push([level, db(sum(cut, 12_000.0)) - db(sum(40.0, cut)), first - later, level - later]);
    }
    let usual: [f32; 4] = std::array::from_fn(|k| middle(&all.iter().map(|a| a[k]).collect::<Vec<_>>()));
    // High notes have less above them. That isn't the hand.
    let slope = {
        let (n, mean) = (groups.len() as f32, groups.iter().map(|g| f32::from(g.1)).sum::<f32>() / groups.len() as f32);
        let (mut a, mut b) = (0f32, n);
        for (g, v) in groups.iter().zip(&all) {
            let p = f32::from(g.1) - mean;
            a += p * (v[1] - usual[1]).clamp(-15.0, 15.0);
            b += p * p;
        }
        move |p: u8| (f32::from(p) - mean) * a / b
    };
    let more = brighter(kind);
    let felt = groups.iter().zip(&all).map(|(g, v)| {
        let level = v[0] - usual[0];
        let top = (v[1] - usual[1] - slope(g.1)).clamp(-15.0, 15.0);
        let by = match band {
            Some(_) => level,
            // An amplifier evens out how loud it is, but not how bright.
            None if more > 3.0 => level * if dirty { 1.2 } else { 0.8 } + top * 0.2 * 10.0 / more,
            None => level,
        };
        let died = v[3] - usual[3];
        Felt {
            at: g.0,
            hard: loud(by),
            level,
            tone: band.is_none().then_some((top * 0.8).clamp(-10.0, 8.0)),
            snap: if band.is_none() && v[2].is_finite() { ((v[2] - usual[2]) * 0.5).clamp(-5.0, 5.0) } else { 0.0 },
            muted: v[3] > 9.0 && died > 5.0,
            // Between a level at the start and one 0.1 s later. Less than 2 dB is only chance.
            dies: if matches!(kind, "guitar" | "bass") && died > 2.0 { ((died - 2.0) * 10.0 * 0.7).min(60.0) } else { 0.0 },
        }
    });
    Some(felt.collect())
}

/// Drums whose noise drowns a cymbal that is struck with them.
pub const NOISY: [&str; 4] = ["snare", "clap", "crash", "open-hat"];

/// The same for a drum, among others. A hat under a snare can't be told apart from it, so nobody
/// knows how hard that one was: it gets the usual touch, and doesn't count for what is usual.
pub fn read_drum(track: &[Frame], notes: &[Note], kind: &str, noise: &[f32]) -> Option<Vec<Felt>> {
    if !matches!(kind, "hat" | "ride" | "open-hat") {
        return read(track, notes, kind, false);
    }
    let (under, clear): (Vec<Note>, Vec<Note>) = notes.iter().partition(|n| noise.iter().any(|t| (t - n.start).abs() < 0.035));
    let mut felt = read(track, &clear, kind, false)?;
    felt.extend(under.iter().map(|n| Felt { at: n.start, hard: USUAL, level: 0.0, tone: None, snap: 0.0, muted: false, dies: 0.0 }));
    felt.sort_by(|a, b| a.at.total_cmp(&b.at));
    Some(felt)
}

/// An amplifier swallows much of what a hand does. This listens to what came out in the end, holds
/// every note against the song, and gives back what is missing.
pub fn follow(t: &mut [Frame], notes: &[Note], felt: &[Felt], kind: &str, by: f32) {
    const STEP: usize = RATE as usize / 200;
    let Some(now) = read(t, notes, kind, false) else { return };
    let want: Vec<Option<&Felt>> = now.iter().map(|n| at(felt, n.at)).collect();
    // Against what is usual in this stretch: how loud all of it is, is settled elsewhere.
    let usual = |f: fn(&Felt) -> f32| middle(&want.iter().flatten().map(|w| f(w)).collect::<Vec<_>>());
    let (level, top) = (usual(|f| f.level), usual(|f| f.tone.unwrap_or(0.0)));
    let mut curve = vec![[0f32; 2]; t.len() / STEP + 2];
    for (i, (n, w)) in now.iter().zip(&want).enumerate() {
        let Some(w) = w else { continue };
        let more = ((w.level - level).clamp(-12.0, 8.0) * by - n.level).clamp(-9.0, 6.0) * 0.85;
        let bright = ((w.tone.unwrap_or(0.0) - top) * by - n.tone.unwrap_or(0.0)).clamp(-7.0, 6.0) * 0.6;
        let step = |t: f32| (t.max(0.0) * 200.0) as usize;
        let to = now.get(i + 1).map_or(curve.len(), |n| step(n.at - 0.01)).min(curve.len());
        curve[step(n.at - 0.01).min(to)..to].fill([more, bright]);
    }
    let soft = 1.0 - (-1.0 / (0.006 * RATE as f32)).exp();
    let cut = 1.0 - (-TAU * 900.0 / RATE as f32).exp();
    let (mut g, mut low) = ([1f32; 2], [0f32; 2]);
    for (part, c) in t.chunks_mut(STEP).zip(&curve) {
        let to = c.map(|d| 10f32.powf(d / 20.0));
        for f in part {
            g = std::array::from_fn(|k| g[k] + (to[k] - g[k]) * soft);
            *f = std::array::from_fn(|s| {
                low[s] += (f[s] - low[s]) * cut;
                (low[s] + (f[s] - low[s]) * g[1]) * g[0]
            });
        }
    }
}

/// More or less of it.
pub fn scaled(f: &Felt, by: f32) -> Felt {
    Felt {
        hard: self::loud((db(f.hard) - db(USUAL)) * by),
        tone: f.tone.map(|t| (t * by).clamp(-14.0, 11.0)),
        snap: (f.snap * by).clamp(-8.0, 8.0),
        dies: f.dies * by,
        ..*f
    }
}

/// What was felt for a note that begins at `t`.
pub fn at(felt: &[Felt], t: f32) -> Option<&Felt> {
    let i = felt.partition_point(|f| f.at < t);
    felt[i.saturating_sub(1)..(i + 1).min(felt.len())]
        .iter()
        .min_by(|a, b| (a.at - t).abs().total_cmp(&(b.at - t).abs()))
        .filter(|f| (f.at - t).abs() < 0.05)
}

/// Write how hard they were played into the notes, for scores and patterns.
pub fn mark(track: &[Frame], notes: &mut [Note], kind: decks_score::Kind) {
    use decks_score::Kind;
    let noise = |but: &str| -> Vec<f32> {
        let loud = |p: u8| crate::replay::drum(p) != but && NOISY.contains(&crate::replay::drum(p));
        notes.iter().filter(|n| loud(n.pitch)).map(|n| n.start).collect()
    };
    let noise: Vec<(&str, Vec<f32>)> = if kind == Kind::Drums { ["hat", "ride", "open-hat"].map(|k| (k, noise(k))).into() } else { vec![] };
    let mut put = |only: &dyn Fn(u8) -> bool, kind: &str| {
        let own: Vec<Note> = notes.iter().filter(|n| only(n.pitch)).copied().collect();
        let near = noise.iter().find(|n| n.0 == kind).map_or(&[][..], |n| &n.1);
        let Some(felt) = read_drum(track, &own, kind, near) else { return };
        for n in notes.iter_mut().filter(|n| only(n.pitch)) {
            n.loud = at(&felt, n.start).map_or(n.loud, |f| f.hard);
        }
    };
    match kind {
        Kind::Drums => {
            for k in ["kick", "snare", "clap", "hat", "open-hat", "tom", "crash", "ride", "percussion"] {
                put(&|p| crate::replay::drum(p) == k, k);
            }
        }
        Kind::Voice => put(&|_| true, "voice"),
        Kind::Guitar => put(&|_| true, "guitar"),
        Kind::Bass => put(&|_| true, "bass"),
        Kind::Keys => put(&|_| true, "keys"),
        Kind::Other => put(&|_| true, "other"),
    }
}

/// Makes the top of a sound louder or softer, as a harder or softer touch does.
pub struct Top {
    k: f32,
    g: f32,
    low: Frame,
}

impl Top {
    pub fn new(split: f32, db: f32) -> Option<Top> {
        (db.abs() > 0.3).then(|| Top { k: 1.0 - (-TAU * split / RATE as f32).exp(), g: 10f32.powf(db / 20.0), low: [0.0; 2] })
    }

    pub fn run(&mut self, f: Frame) -> Frame {
        std::array::from_fn(|i| {
            self.low[i] += (f[i] - self.low[i]) * self.k;
            self.low[i] + (f[i] - self.low[i]) * self.g
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plucked string: harder is louder, and has more of the high tones.
    fn pluck(out: &mut [Frame], at: f32, pitch: u8, hard: f32, dies: f32) {
        let from = (at * RATE as f32) as usize;
        for (i, f) in out.iter_mut().skip(from).take(RATE as usize / 2).enumerate() {
            let t = i as f32 / RATE as f32;
            let v: f32 = (1..14).map(|h| (TAU * hz(pitch) * h as f32 * t).sin() / h as f32 * hard.powf(1.0 + h as f32 * 0.12)).sum();
            *f = f.map(|x| x + v * 0.3 * (-t * dies).exp());
        }
    }

    #[test]
    fn a_hand_is_read_back_from_the_sound() {
        let mut x = vec![[0f32; 2]; RATE as usize * 12];
        let hard = |i: usize| [0.9, 0.35, 0.6, 0.45, 0.75][i % 5];
        let notes: Vec<Note> =
            (0..20).map(|i| Note { start: i as f32 * 0.55 + 0.2, end: i as f32 * 0.55 + 0.6, pitch: 45 + (i * 7 % 12) as u8, loud: 0.5 }).collect();
        notes.iter().enumerate().for_each(|(i, n)| pluck(&mut x, n.start, n.pitch, hard(i), if i == 7 { 40.0 } else { 3.0 }));
        let felt = read(&x, &notes, "guitar", false).unwrap();
        assert_eq!(felt.len(), 20);
        for (i, a) in felt.iter().enumerate() {
            for (j, b) in felt.iter().enumerate() {
                if hard(i) > hard(j) + 0.1 && i != 7 && j != 7 {
                    assert!(a.hard > b.hard && (a.tone > b.tone || hard(i) < hard(j) + 0.3), "{i} {a:?} was harder than {j} {b:?}");
                }
            }
        }
        assert_eq!(felt.iter().filter(|f| f.muted).count(), 1);
        assert!(felt[7].muted);
        // Written into the notes, and nothing of it on a machine.
        let mut marked = notes.clone();
        mark(&x, &mut marked, decks_score::Kind::Guitar);
        assert!(marked[0].loud > marked[1].loud + 0.2);
        assert!(felt.iter().all(|f| (scaled(f, 0.0).hard - USUAL).abs() < 0.01));
        assert!(read(&x, &notes[..3], "guitar", false).is_none(), "three notes say nothing about what is usual");
    }

    #[test]
    fn what_an_amplifier_swallowed_comes_back() {
        let hard = |i: usize| [0.9, 0.4, 0.65, 0.5][i % 4];
        let notes: Vec<Note> = (0..16).map(|i| Note { start: i as f32 * 0.5 + 0.2, end: i as f32 * 0.5 + 0.6, pitch: 45, loud: 0.5 }).collect();
        let mut song = vec![[0f32; 2]; RATE as usize * 9];
        notes.iter().enumerate().for_each(|(i, n)| pluck(&mut song, n.start, n.pitch, hard(i), 3.0));
        let felt = read(&song, &notes, "guitar", true).unwrap();
        // Every note alike, as out of an amplifier that is turned up all the way.
        let mut flat = vec![[0f32; 2]; song.len()];
        notes.iter().for_each(|n| pluck(&mut flat, n.start, n.pitch, 0.6, 3.0));
        let mut same = flat.clone();
        follow(&mut flat, &notes, &felt, "guitar", 1.0);
        let level = |x: &[Frame], i: usize| {
            let from = ((notes[i].start + 0.03) * RATE as f32) as usize;
            10.0 * x[from..from + 4800].iter().map(|f| f[0] * f[0]).sum::<f32>().log10()
        };
        for i in 4..16 {
            let want = level(&song, i) - level(&song, 1);
            let got = level(&flat, i) - level(&flat, 1);
            assert!((want - got).abs() < 3.0, "note {i}: {got:.1} dB over the soft one, and in the song {want:.1}");
        }
        // No pressure leaves them alike.
        follow(&mut same, &notes, &felt, "guitar", 0.0);
        assert!((level(&same, 4) - level(&same, 5)).abs() < 0.5);
    }

    #[test]
    fn a_hat_under_a_snare_isnt_a_hard_hat() {
        let mut x = vec![[0f32; 2]; RATE as usize * 7];
        let mut seed = 1u32;
        let mut noise = |x: &mut [Frame], at: f32, loud: f32| {
            for (i, f) in x.iter_mut().skip((at * RATE as f32) as usize).take(4000).enumerate() {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let v = ((seed >> 16) as f32 / 32768.0 - 1.0) * loud * (-(i as f32) / 900.0).exp();
                *f = f.map(|x| x + v);
            }
        };
        let notes: Vec<Note> = (0..24).map(|i| Note { start: 0.1 + i as f32 * 0.25, end: 0.2 + i as f32 * 0.25, pitch: 42, loud: 0.5 }).collect();
        let snares: Vec<f32> = notes.iter().skip(2).step_by(4).map(|n| n.start).collect();
        notes.iter().enumerate().for_each(|(i, n)| noise(&mut x, n.start, if i % 2 == 0 { 0.1 } else { 0.04 }));
        snares.iter().for_each(|t| noise(&mut x, *t, 0.8));
        let felt = read_drum(&x, &notes, "hat", &snares).unwrap();
        assert_eq!(felt.len(), 24);
        assert!((felt[2].hard - USUAL).abs() < 1e-6);
        assert!(felt[4].hard > felt[5].hard + 0.1, "the tapped ones are softer");
    }

    #[test]
    fn every_amount_can_be_reached() {
        let mut now = "";
        for _ in 0..AMOUNTS.len() {
            now = next(now, true);
        }
        assert_eq!((now, next(next("", true), false)), ("", ""));
        assert_eq!(amount("HALF AS MUCH"), 0.5);
    }
}
