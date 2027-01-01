//! BAND SOUND: make every player sound as if recorded by a certain band. What is kept of a band is only
//! numbers, measured on somebody's own records: how strong each third of an octave is, how far loud and
//! soft are apart, how rough it is, how wide, and how loud each player is beside the others. Not a
//! moment of the records themselves is kept or heard.

use crate::Fault;
use crate::audio::{Clip, Frame, RATE};
use crate::fx;
use crate::pedals;
use rustfft::{FftPlanner, num_complex::Complex};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::path::{Path, PathBuf};

/// Thirds of an octave, from 25 Hz up.
pub const MANY: usize = 29;
const LOWEST: f32 = 25.0;
const SIZE: usize = 8192;
/// How far one third of an octave may be turned up or down, in dB. More than this isn't an instrument
/// that sounds different but another one, and turning it up brings out noise.
const FAR: (f32, f32) = (-15.0, 11.0);
/// The third of an octave where buzz begins, 2 kHz.
const BUZZ: usize = 19;
/// 5 kHz. The speaker of a guitar or bass amplifier gives next to nothing above it: what is there is hiss.
const TOP: usize = 23;
/// Up to 80 Hz: the weight of a song. Old records have little of it, and nobody misses it less for that.
const WEIGHT: usize = 5;
/// 400 Hz to 3.2 kHz: where a bass growls.
const GROWL: std::ops::RangeInclusive<usize> = 12..=21;
/// The players that are told apart, by the names the splitter has for them. ALL is the finished mix.
pub const PARTS: [&str; 6] = ["drums", "bass", "guitar", "piano", "vocals", "other"];
pub const ALL: &str = "all";

/// What was measured of one player.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tone {
    /// Each third of an octave beside the whole, in dB.
    pub curve: Vec<f32>,
    /// The same for all of it added up, where a cymbal that is struck now and then counts in full.
    pub full: Vec<f32>,
    /// How far the strokes stand out, in dB.
    pub punch: f32,
    /// How far loud and soft moments are apart, in dB.
    pub spread: f32,
    /// How full it is between the overtones: near 0 is a wall of noise, far below is a clean string.
    pub grit: f32,
    /// The sides beside the middle, in dB.
    pub width: f32,
    /// How loud beside all of it together, in dB.
    pub level: f32,
}

/// The room and the amplifiers, which can't be measured in a finished record. They are known from how
/// such a band recorded, or nothing special.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gear {
    /// `{}` is where how far it is turned up goes.
    pub guitar: String,
    pub bass: String,
    /// How long the room of the drums rings, in seconds, and how much of it there is, in dB.
    pub room: (f32, f32),
    /// The same for everybody else.
    pub air: (f32, f32),
    /// The tape: 0 to 5.
    pub tape: f32,
    /// What comes after the guitar's amplifier, such as "ECHO 1, PHASER 1".
    pub after: String,
    /// The same guitar played a second time on the other side, in dB beside the first.
    pub twice: f32,
}

impl Default for Gear {
    fn default() -> Gear {
        Gear {
            guitar: "MARTIAL LAW {} 5 6 5 > FOUR TWELVES AND A FUNERAL 6 5".into(),
            bass: "BOTTOM FEEDER {} 6 5 5 > THE FRIDGE 6 4".into(),
            room: (0.6, -17.0),
            air: (0.6, -24.0),
            tape: 1.0,
            after: String::new(),
            twice: -12.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Likeness {
    pub name: String,
    pub about: String,
    pub parts: BTreeMap<String, Tone>,
    pub gear: Gear,
    /// How many seconds of records it was measured on.
    pub heard: f32,
}

fn db(p: f32) -> f32 {
    10.0 * p.max(1e-12).log10()
}

fn middle(v: &mut [f32]) -> f32 {
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

/// How strong each third of an octave is in one window, and how full it is between the overtones.
fn window(x: &[Frame], fft: &dyn rustfft::Fft<f32>) -> ([f32; MANY], f32) {
    let mut all = [0f32; MANY];
    let (mut logs, mut sums, mut n) = ([0f32; MANY], [0f32; MANY], [0f32; MANY]);
    for side in 0..2 {
        let mut b: Vec<Complex<f32>> =
            x.iter().enumerate().map(|(i, f)| Complex::new(f[side] * (0.5 - 0.5 * (TAU * i as f32 / SIZE as f32).cos()), 0.0)).collect();
        fft.process(&mut b);
        for (i, v) in b[1..SIZE / 2].iter().enumerate() {
            let k = (3.0 * ((i + 1) as f32 * RATE as f32 / SIZE as f32 / LOWEST).log2() + 0.5).floor();
            if k >= 0.0 && (k as usize) < MANY {
                let (k, p) = (k as usize, v.norm_sqr());
                all[k] += p;
                logs[k] += (p + 1e-12).ln();
                sums[k] += p + 1e-12;
                n[k] += 1.0;
            }
        }
    }
    // From 500 Hz to 4 kHz, where an amplifier shows.
    let flat: Vec<f32> = (13..23).map(|k| (logs[k] / n[k] - (sums[k] / n[k]).ln()) * 10.0 / std::f32::consts::LN_10).collect();
    (all, flat.iter().sum::<f32>() / flat.len() as f32)
}

/// Measure a sound. None if there is next to nothing in it.
pub fn measure(x: &[Frame]) -> Option<Tone> {
    let fft = FftPlanner::new().plan_fft_forward(SIZE);
    let power = |c: &[Frame]| c.iter().map(|f| (f[0] * f[0] + f[1] * f[1]) * 0.5).sum::<f32>() / c.len().max(1) as f32;
    let top = x.chunks(SIZE).map(power).fold(0f32, f32::max);
    if top < 1e-8 {
        return None;
    }
    let mut each: Vec<([f32; MANY], f32)> = Vec::new();
    let mut loud = [0f32; MANY];
    for w in x.chunks_exact(SIZE).filter(|w| power(w) > top * 0.004) {
        let (b, g) = window(w, &*fft);
        let whole: f32 = b.iter().sum::<f32>().max(1e-12);
        loud.iter_mut().zip(&b).for_each(|(a, b)| *a += b);
        each.push((b.map(|v| db(v / whole).max(-70.0)), g));
    }
    if each.len() < 8 {
        return None;
    }
    let curve = (0..MANY).map(|k| middle(&mut each.iter().map(|e| e.0[k]).collect::<Vec<_>>())).collect();
    let whole: f32 = loud.iter().sum::<f32>().max(1e-12);
    let full = loud.iter().map(|v| db(v / whole).max(-70.0)).collect();
    let grit = middle(&mut each.iter().map(|e| e.1).collect::<Vec<_>>());
    // Loud and soft, by twentieths of a second.
    let mut small: Vec<f32> = x.chunks_exact(RATE as usize / 20).map(|c| db(power(c))).filter(|v| *v > db(top) - 30.0).collect();
    small.sort_by(f32::total_cmp);
    let at = |p: usize| small[(small.len() * p / 100).min(small.len() - 1)];
    let mut tops: Vec<f32> = (x.chunks_exact(RATE as usize / 5).filter(|c| power(c) > top * 0.004))
        .map(|c| 20.0 * c.iter().map(|f| f[0].abs().max(f[1].abs())).fold(1e-6f32, f32::max).log10() - db(power(c)))
        .collect();
    Some(Tone { curve, full, punch: middle(&mut tops), spread: at(90) - at(30), grit, width: fx::width(x), level: db(fx::strong(x).powi(2)) })
}

/// How unlike two are, in dB: the tone where it is strong enough to be heard, and how it moves.
pub fn unlike(a: &Tone, b: &Tone) -> f32 {
    let (mut sum, mut all) = (0f32, 0f32);
    let by = lean(a, b);
    for (x, y) in a.curve.iter().zip(&b.curve) {
        let w = ((x.max(*y) + 45.0) / 45.0).clamp(0.0, 1.0);
        sum += (x - y + by).abs().min(24.0) * w;
        all += w;
    }
    sum / all.max(1e-6) + 0.25 * (a.punch - b.punch).abs() + 0.25 * (a.spread - b.spread).abs() + 0.5 * (a.grit - b.grit).abs()
}

/// By how much `b` is above `a` all in all, where they are strong.
fn lean(a: &Tone, b: &Tone) -> f32 {
    let (mut sum, mut all) = (0f32, 0f32);
    for (x, y) in a.curve.iter().zip(&b.curve) {
        let w = ((x.max(*y) + 45.0) / 45.0).clamp(0.0, 1.0);
        sum += (y - x) * w;
        all += w;
    }
    sum / all.max(1e-6)
}

/// What to turn up and down so that `a` gets the tone of `b`, for each third of an octave.
fn turns(part: &str, a: &Tone, b: &Tone, much: f32) -> Vec<f32> {
    let by = lean(a, b);
    let cymbals = (part == "drums" || part == ALL) && a.full.len() == MANY && b.full.len() == MANY;
    let raw: Vec<f32> = (0..MANY)
        .map(|k| {
            let (x, y) = (a.curve.get(k).copied().unwrap_or(-70.0), b.curve.get(k).copied().unwrap_or(-70.0));
            if cymbals && k > BUZZ {
                return (b.full[k] - a.full[k]).clamp(-20.0, 8.0);
            }
            let low = match part {
                "guitar" | "bass" if k >= TOP => -45.0,
                "bass" | ALL if k <= WEIGHT => -1.5,
                ALL if k >= TOP + 3 => -24.0,
                _ => FAR.0,
            };
            let d = (y - x - by).clamp(low, FAR.1);
            // High up, what is missing is seldom more than this, and the rest would be buzz.
            let d = if k >= BUZZ { d.min(4.0) } else { d };
            // There is nothing there but noise, so nothing to turn up.
            if d > 0.0 { d * ((x + 55.0) / 20.0).clamp(0.0, 1.0) } else { d }
        })
        .collect();
    // One note isn't a tone: what is next to it counts too.
    let at = |k: isize| raw[k.clamp(0, MANY as isize - 1) as usize];
    (0..MANY as isize).map(|k| (0.25 * at(k - 1) + 0.5 * at(k) + 0.25 * at(k + 1)) * much).collect()
}

/// A filter with this curve that doesn't come before the stroke it belongs to.
fn filter(turns: &[f32]) -> Vec<f32> {
    const N: usize = 8192;
    let mut plan = FftPlanner::new();
    let (go, back) = (plan.plan_fft_forward(N), plan.plan_fft_inverse(N));
    let mut b: Vec<Complex<f32>> = (0..N)
        .map(|i| {
            let f = i.min(N - i) as f32 * RATE as f32 / N as f32;
            let x = (3.0 * (f.max(1.0) / LOWEST).log2()).clamp(0.0, (turns.len() - 1) as f32);
            let (k, t) = (x as usize, x.fract());
            let d = turns[k] + (turns.get(k + 1).copied().unwrap_or(turns[k]) - turns[k]) * t;
            Complex::new(d * std::f32::consts::LN_10 / 20.0, 0.0)
        })
        .collect();
    back.process(&mut b);
    for (i, v) in b.iter_mut().enumerate() {
        let w = if i == 0 || i == N / 2 {
            1.0
        } else if i < N / 2 {
            2.0
        } else {
            0.0
        };
        *v = Complex::new(v.re * w / N as f32, 0.0);
    }
    go.process(&mut b);
    b.iter_mut().for_each(|v| *v = v.exp());
    back.process(&mut b);
    let long = N / 2;
    (0..long)
        .map(|i| b[i].re / N as f32 * if i > long / 2 { 0.5 + 0.5 * (TAU * 0.5 * (i - long / 2) as f32 / (long / 2) as f32).cos() } else { 1.0 })
        .collect()
}

/// Send a sound through a filter. It comes out as long as it went in.
fn through(x: &mut [Frame], h: &[f32]) {
    const N: usize = 16_384;
    let mut plan = FftPlanner::new();
    let (go, back) = (plan.plan_fft_forward(N), plan.plan_fft_inverse(N));
    let mut f: Vec<Complex<f32>> = (0..N).map(|i| Complex::new(h.get(i).copied().unwrap_or(0.0) / N as f32, 0.0)).collect();
    go.process(&mut f);
    let step = N - h.len();
    let mut tail = vec![Complex::new(0f32, 0.0); h.len()];
    for c in x.chunks_mut(step) {
        // Two sides are one complex number, since the filter is the same for both.
        let mut b: Vec<Complex<f32>> = (0..N).map(|i| c.get(i).map_or(Complex::new(0.0, 0.0), |v| Complex::new(v[0], v[1]))).collect();
        go.process(&mut b);
        b.iter_mut().zip(&f).for_each(|(a, f)| *a *= f);
        back.process(&mut b);
        for (i, t) in tail.iter().enumerate() {
            b[i] += t;
        }
        for (v, b) in c.iter_mut().zip(&b) {
            *v = [b.re, b.im];
        }
        let n = c.len();
        tail.copy_from_slice(&b[n..n + h.len()]);
    }
}

/// In how much of a song somebody is heard beside the others.
fn often(x: &[Frame], whole: &[Frame]) -> f32 {
    let half = RATE as usize / 2;
    let power = |c: &[Frame]| c.iter().step_by(4).map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>();
    let all: Vec<bool> = x.chunks(half).zip(whole.chunks(half)).map(|(a, b)| power(a) > power(b) * 0.01).collect();
    all.iter().filter(|b| **b).count() as f32 / all.len().max(1) as f32
}

fn add(x: &mut [Frame], y: &[Frame], g: f32) {
    x.iter_mut().zip(y).for_each(|(a, b)| *a = [a[0] + b[0] * g, a[1] + b[1] * g]);
}

fn as_loud(x: &mut [Frame], own: f32) {
    let g = own / fx::strong(x).max(1e-7);
    x.iter_mut().for_each(|f| *f = f.map(|v| v * g));
}

/// An amplifier, turned up until it is as rough as it is on the records. What is already as rough
/// isn't sent through a second one.
fn amp(x: &mut [Frame], board: &str, want: &Tone, much: f32) -> Option<f32> {
    let own = measure(x)?;
    if board.is_empty() || own.grit > want.grit - 1.5 || much < 0.05 {
        return None;
    }
    // A few seconds from where it is loudest are enough to find out.
    let n = (6 * RATE as usize).min(x.len());
    let from = (0..=(x.len() - n) / RATE as usize).max_by(|a, b| {
        let p = |i: usize| x[i * RATE as usize..i * RATE as usize + n].iter().step_by(16).map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>();
        p(*a).total_cmp(&p(*b))
    })? * RATE as usize;
    let part = &x[from..from + n];
    let mut best: Option<(f32, f32)> = None;
    for gain in [1.5f32, 3.0, 4.5, 6.0, 7.5, 9.0] {
        let Some(Ok(b)) = pedals::read(&board.replace("{}", &format!("{gain}"))) else { return None };
        let mut y = part.to_vec();
        pedals::run(&mut y, &b, 0.3);
        let Some(t) = measure(&y) else { continue };
        // An amplifier that is turned up too far is flat and buzzes: its strokes are gone.
        if t.punch < own.punch.min(want.punch) - 1.2 || t.grit > want.grit + 0.5 {
            continue;
        }
        let off = (t.grit - want.grit).abs() + 0.15 * (t.spread - want.spread).abs();
        if best.is_none_or(|b| off < b.0) {
            best = Some((off, gain));
        }
    }
    let gain = best?.1;
    let Some(Ok(b)) = pedals::read(&board.replace("{}", &format!("{gain}"))) else { return None };
    let loud = fx::strong(x);
    let mut y = x.to_vec();
    pedals::run(&mut y, &b, 0.3);
    as_loud(&mut y, loud);
    // Something of the clean string stays beside it, and with it the pick.
    let k = much * 0.8;
    x.iter_mut().zip(&y).for_each(|(a, b)| *a = [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]);
    Some(gain)
}

/// Bring loud and soft as near to each other as they are on the records. Never further apart.
fn even(x: &mut [Frame], want: &Tone, much: f32) -> f32 {
    let Some(own) = measure(x) else { return 0.0 };
    let over = |t: &Tone| (t.spread - want.spread).max(0.0) + 0.6 * (t.punch - want.punch).max(0.0);
    let mut best = (over(&own), 0f32);
    if best.0 < 1.0 {
        return 0.0;
    }
    for k in [1.0f32, 2.0, 3.0, 4.0, 5.0] {
        let mut y = x.to_vec();
        fx::ride(&mut y, &fx::squeeze(x, k), fx::STEP);
        let Some(t) = measure(&y) else { continue };
        // Even is good and flat isn't.
        if t.punch < want.punch - 0.3 || t.spread < want.spread - 1.0 {
            break;
        }
        let short = (want.spread - t.spread).max(0.0) + 0.6 * (want.punch - t.punch).max(0.0);
        let off = over(&t) + short;
        if off < best.0 - 0.2 {
            best = (off, k);
        }
    }
    let k = best.1 * much;
    if k > 0.0 {
        fx::ride(x, &fx::squeeze(x, k), fx::STEP);
    }
    k
}

/// Strokes that came squashed stand out again, as far as they do on the records and not further.
fn open(x: &mut [Frame], want: &Tone, much: f32) -> f32 {
    let Some(own) = measure(x) else { return 0.0 };
    let miss = (want.punch - own.punch) * much;
    if miss < 0.4 {
        return 0.0;
    }
    let step = fx::STEP as f32 / RATE as f32;
    let (fall, mean, soft) = ((-step / 0.03).exp(), 1.0 - (-step / 0.12).exp(), 1.0 - (-step / 0.0015).exp());
    let (mut top, mut slow) = (0f32, 0f32);
    let mut out: Vec<f32> = x
        .chunks(fx::STEP)
        .map(|c| {
            let now = c.iter().map(|f| f[0].abs().max(f[1].abs())).fold(0f32, f32::max);
            top = now.max(top * fall);
            slow += (c.iter().map(|f| (f[0] * f[0] + f[1] * f[1]) * 0.5).sum::<f32>() / c.len() as f32 - slow) * mean;
            20.0 * top.max(1e-6).log10() - db(slow)
        })
        .collect();
    let usual = middle(&mut out.clone());
    // The strokes go up a little and what rings behind them down, so nothing gets louder all in all.
    let (loud, mut best, mut y) = (fx::strong(x), own.punch, x.to_vec());
    out.iter_mut().for_each(|v| *v -= usual);
    let mut did = 0.0;
    for k in [0.3f32, 0.6, 0.9, 1.3] {
        let mut g = 0f32;
        let gains: Vec<f32> = (out.iter())
            .map(|v| {
                g += ((v * k).clamp(-3.0, 6.0) - g) * soft;
                10f32.powf(g / 20.0)
            })
            .collect();
        let mut z = x.to_vec();
        fx::ride(&mut z, &gains, fx::STEP);
        let Some(t) = measure(&z) else { break };
        if t.punch < best {
            break;
        }
        (best, y, did) = (t.punch, z, k);
        if best >= own.punch + miss {
            break;
        }
    }
    x.copy_from_slice(&y);
    as_loud(x, loud);
    did
}

/// As wide as on the records. What has no sides isn't given any that aren't there.
fn wide(x: &mut [Frame], want: &Tone, much: f32) {
    let own = fx::width(x);
    if own < -35.0 {
        return;
    }
    let by = ((want.width - own).clamp(-9.0, 5.0) * much / 20.0 * std::f32::consts::LN_10).exp();
    fx::sides(x, by);
}

/// A bass that only hums gets the strings and the amplifier back: overtones of its own notes, as strong as
/// on the records. An equaliser can't do it, because there is nothing there to turn up. Gives back how many
/// dB that part came up.
fn growl(x: &mut [Frame], want: &Tone, much: f32) -> f32 {
    let Some(own) = measure(x) else { return 0.0 };
    let sum = |t: &Tone, r: std::ops::RangeInclusive<usize>| r.map(|k| 10f32.powf(t.curve.get(k).copied().unwrap_or(-90.0) / 10.0)).sum::<f32>();
    let (low_own, low_want) = (sum(&own, 2..=9), sum(want, 2..=9));
    // On some records the guitars hide it and nothing is measured. A bass with less than this is only felt.
    const LEAST: f32 = 0.0063;
    let (has, should) = (sum(&own, GROWL) / low_own.max(1e-9), (sum(want, GROWL) / low_want.max(1e-9)).max(LEAST));
    let short = should - has;
    if short <= 0.0 || db(should / has.max(1e-9)) < 1.5 {
        return 0.0;
    }
    // Loud notes are as rough as soft ones, as in an amplifier that is always a little too small.
    let (mut at, loud) = (0f32, fx::strong(x).max(1e-6));
    let rough: Vec<Frame> = x
        .iter()
        .map(|f| {
            let m = (f[0] + f[1]) * 0.5;
            at = m.abs().max(at * 0.9997);
            let y = (3.5 * m / (at + loud * 0.25) + 0.25).tanh() * (at + loud * 0.25);
            [y, y]
        })
        .collect();
    let mut y = rough;
    let only: Vec<f32> =
        (0..MANY).map(|k| if GROWL.contains(&k) { 0.0 } else { -14.0 * (k.abs_diff(if k < 12 { 12 } else { 21 }) as f32).min(5.0) }).collect();
    through(&mut y, &filter(&only));
    let low: f32 = {
        let mut l = x.to_vec();
        let keep: Vec<f32> = (0..MANY).map(|k| if k <= 9 { 0.0 } else { -14.0 * ((k - 9) as f32).min(5.0) }).collect();
        through(&mut l, &filter(&keep));
        fx::strong(&l)
    };
    // never more than a third of the note itself
    let g = (short.sqrt() * low / fx::strong(&y).max(1e-7)).min(0.33 * low / fx::strong(&y).max(1e-7)) * much;
    add(x, &y, g);
    measure(x).map_or(0.0, |t| db(sum(&t, GROWL) / sum(&t, 2..=9).max(1e-9)) - db(has))
}

/// The low end stands in the middle and doesn't wander.
fn middle_low(x: &mut [Frame], much: f32) {
    let mut s: Vec<Frame> = x.iter().map(|f| [(f[0] - f[1]) * 0.5; 2]).collect();
    let low: Vec<f32> = (0..MANY).map(|k| if k <= 8 { 0.0 } else { -12.0 * ((k - 8) as f32).min(5.0) }).collect();
    through(&mut s, &filter(&low));
    x.iter_mut().zip(&s).for_each(|(f, s)| *f = [f[0] - s[0] * much, f[1] + s[0] * much]);
}

/// The same part played a second time, on the other side: never at quite the same moment, and never quite
/// in tune with the first, as two hands do it.
fn twice(x: &mut [Frame], g: f32) {
    let was = x.to_vec();
    // In 64 bits: with less, where it is in a long song is rounded, and that is heard as hiss.
    let (rate, turn) = (f64::from(RATE), std::f64::consts::TAU);
    for (i, f) in x.iter_mut().enumerate() {
        let t = i as f64 / rate;
        for c in 0..2 {
            let k = c as f64;
            let late = 0.019 + 0.005 * k + 0.0022 * (turn * (0.23 + 0.06 * k) * t + k).sin() + 0.0013 * (turn * 0.61 * t + 2.0 * k).sin();
            let p = i as f64 - late * rate;
            if p >= 1.0 {
                let (n, w) = (p as usize, p.fract() as f32);
                f[c] += g * (was[n][1 - c] * (1.0 - w) + was[(n + 1).min(was.len() - 1)][1 - c] * w);
            }
        }
    }
}

/// What tape and tubes put between the notes, beside the strokes and not instead of them.
fn grain(x: &mut [Frame], much: f32) {
    if much <= 0.0 {
        return;
    }
    let loud = fx::strong(x).max(1e-6);
    let mut y: Vec<Frame> = x.iter().map(|f| f.map(|v| (1.6 * v / (2.0 * loud) + 0.15).tanh() * 2.0 * loud)).collect();
    // warm: from the low middle up to where hiss would begin
    let warm: Vec<f32> = (0..MANY)
        .map(|k| {
            if k < 7 {
                -18.0
            } else if k > 21 {
                -9.0 * ((k - 21) as f32).min(4.0)
            } else {
                0.0
            }
        })
        .collect();
    through(&mut y, &filter(&warm));
    add(x, &y, 0.35 * much);
}

fn room(x: &mut [Frame], (seconds, much): (f32, f32), k: f32) {
    if much < -40.0 || k <= 0.0 {
        return;
    }
    let wet = fx::space(x, seconds, (seconds * 0.7).clamp(0.3, 1.4), 4200.0);
    let g = fx::strong(x) / fx::strong(&wet).max(1e-7) * 10f32.powf(much / 20.0) * k;
    add(x, &wet, g);
}

/// What was done to a player, to say it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Done {
    pub part: String,
    /// How unlike the records it was, and is, in dB.
    pub before: f32,
    pub after: f32,
    /// How far the amplifier was turned up. None: it had enough of its own.
    pub gain: Option<f32>,
    pub squeeze: f32,
    /// How much growl a bass got, in dB.
    pub growl: f32,
}

impl Likeness {
    pub fn load(file: &Path) -> Result<Likeness, Fault> {
        let text = std::fs::read_to_string(file).map_err(|e| Fault::deck(format!("{} can't be read: {e}", file.display())))?;
        serde_json::from_str(&text).map_err(|e| Fault::deck(format!("{} isn't a band sound: {e}", file.display())))
    }

    pub fn save(&self, file: &Path) -> Result<(), Fault> {
        let text = serde_json::to_vec_pretty(self).map_err(|e| Fault::deck(e.to_string()))?;
        let told = |e: std::io::Error| Fault::deck(format!("{} can't be written: {e}", file.display()));
        std::fs::create_dir_all(file.parent().unwrap_or(Path::new("."))).map_err(told)?;
        std::fs::write(file, text).map_err(told)
    }

    /// Measure a band in the parts of its records that the splitter made, one folder for each.
    pub fn learn(name: &str, folders: &[PathBuf]) -> Result<Likeness, Fault> {
        let mut l = Likeness { name: name.into(), ..Default::default() };
        let read = |p: &str| -> Result<Vec<Frame>, Fault> {
            let mut all: Vec<Frame> = vec![];
            for f in folders {
                all.extend(Clip::load(&f.join(format!("{p}.wav")))?.frames);
            }
            Ok(all)
        };
        let mut whole: Vec<Frame> = vec![];
        for p in PARTS {
            let x = read(p)?;
            whole.resize(whole.len().max(x.len()), [0.0; 2]);
            add(&mut whole, &x, 1.0);
        }
        for p in PARTS {
            let all = read(p)?;
            // One that is heard now and then is what leaked out of the others.
            if let Some(t) = measure(&all).filter(|_| often(&all, &whole) > 0.25) {
                l.parts.insert(p.into(), t);
            }
        }
        l.heard = whole.len() as f32 / RATE as f32;
        let t = measure(&whole).ok_or_else(|| Fault::deck(format!("There is next to nothing to hear in what was given for {name}")))?;
        let loud = t.level;
        l.parts.insert(ALL.into(), t);
        l.parts.values_mut().for_each(|t| t.level -= loud);
        Ok(l)
    }

    /// The nearest there is for a player this band doesn't have.
    fn tone(&self, part: &str) -> Option<&Tone> {
        self.parts.get(part).or_else(|| (part != ALL).then(|| self.parts.get("other")).flatten())
    }

    /// Make one player sound like this band's. `much` is from 0, as it was, to 1.
    pub fn play(&self, part: &str, x: &mut [Frame], much: f32) -> Option<Done> {
        // Somebody this band doesn't have keeps their own sound, and stands in the same room.
        let Some(want) = self.tone(part) else {
            let loud = fx::strong(x);
            room(x, self.gear.air, much);
            as_loud(x, loud);
            return None;
        };
        let own = measure(x)?;
        let much = much.clamp(0.0, 1.0);
        let mut d = Done { part: part.into(), before: unlike(&own, want), ..Default::default() };
        let loud = fx::strong(x);
        match part {
            "guitar" => d.gain = amp(x, &self.gear.guitar, want, much),
            "bass" => {
                d.gain = amp(x, &self.gear.bass, want, much);
                middle_low(x, much);
                d.growl = growl(x, want, much);
            }
            _ => {}
        }
        d.squeeze = even(x, want, much);
        // Twice, because the second time it is measured with the first one done.
        for k in [1.0, 0.6] {
            let h = filter(&turns(part, &measure(x)?, want, much * k));
            through(x, &h);
        }
        wide(x, want, much);
        open(x, want, much);
        d.after = unlike(&measure(x)?, want);
        if part == "guitar" {
            if self.gear.twice > -30.0 {
                twice(x, 10f32.powf(self.gear.twice / 20.0) * much);
            }
            let rack: fx::Rack = fx::read(&self.gear.after).unwrap_or_default().into_iter().map(|(e, m)| (e, m * much)).collect();
            fx::run(x, &rack, 0.36);
        }
        room(x, if part == "drums" { self.gear.room } else { self.gear.air }, much);
        as_loud(x, loud);
        Some(d)
    }

    /// How loud each of these should be beside the others, in dB, as this band has them. What nobody
    /// knows stays where it is.
    pub fn balance(&self, parts: &[(&str, f32)], much: f32) -> Vec<f32> {
        let off: Vec<Option<f32>> = parts.iter().map(|(p, own)| Some(self.parts.get(*p)?.level - own)).collect();
        let known: Vec<f32> = off.iter().flatten().copied().collect();
        let mid = known.iter().sum::<f32>() / known.len().max(1) as f32;
        off.into_iter().map(|o| o.map_or(0.0, |o| ((o - mid) * much * 0.8).clamp(-9.0, 9.0))).collect()
    }

    /// The last thing: all of it together, as one record.
    pub fn finish(&self, x: &mut [Frame], much: f32) -> Option<Done> {
        let want = self.parts.get(ALL)?;
        let own = measure(x)?;
        let loud = fx::strong(x);
        let mut d = Done { part: ALL.into(), before: unlike(&own, want), ..Default::default() };
        d.squeeze = even(x, want, much * 0.7);
        let h = filter(&turns(ALL, &measure(x)?, want, much * 0.8));
        through(x, &h);
        grain(x, much * (0.4 + 0.2 * self.gear.tape).min(1.0));
        // Tape rounds the strokes off, so only what has some to spare goes through it.
        if self.gear.tape > 0.0 && measure(x).is_some_and(|t| t.punch > want.punch + 0.5) {
            fx::run(x, &fx::read(&format!("TAPE {:.0}", (self.gear.tape * much).clamp(0.0, 5.0))).unwrap_or_default(), 0.3);
        }
        open(x, want, much);
        d.after = unlike(&measure(x)?, want);
        as_loud(x, loud);
        Some(d)
    }

    /// All players of a song, each made to sound like this band's, set as loud as it has them, and put
    /// together.
    pub fn band(&self, parts: Vec<(String, Vec<Frame>)>, much: f32, balance: bool) -> (Clip, Vec<Done>) {
        let own: Vec<f32> = parts.iter().map(|p| db(fx::strong(&p.1).powi(2))).collect();
        let seats: Vec<(&str, f32)> = parts.iter().zip(&own).map(|(p, l)| (p.0.as_str(), *l)).collect();
        let gains = if balance { self.balance(&seats, much) } else { vec![0.0; own.len()] };
        let mut all: Vec<Frame> = vec![[0.0; 2]; parts.iter().map(|p| p.1.len()).max().unwrap_or(0)];
        let mut done = vec![];
        // The strongest is what a record is about: something 30 dB below it is a leak, and stays one.
        let top = own.iter().copied().fold(-99.0, f32::max);
        for (((part, mut x), g), own) in parts.into_iter().zip(gains).zip(own) {
            if own > top - 30.0 {
                done.extend(self.play(&part, &mut x, much));
            }
            add(&mut all, &x, 10f32.powf(g / 20.0));
        }
        done.extend(self.finish(&mut all, much));
        let mut c = Clip { frames: all };
        if let Some(l) = c.loudness() {
            c.louder(-14.0 - l);
        }
        (c, done)
    }
}

/// Where band sounds are kept, the person's own.
pub fn folder() -> PathBuf {
    crate::data_dir().join("band-sounds")
}

/// Every band sound there is, by name.
pub fn all() -> Vec<Likeness> {
    let mut v: Vec<Likeness> = std::fs::read_dir(folder())
        .map(|d| d.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")).filter_map(|e| Likeness::load(&e.path()).ok()).collect())
        .unwrap_or_default();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(n: usize, dull: f32) -> Vec<Frame> {
        let (mut s, mut z) = (1u32, 0f32);
        (0..n)
            .map(|i| {
                s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                z += ((s >> 8) as f32 / 8_388_608.0 - 1.0 - z) * dull;
                [z * 0.3 * (1.0 - (i % 12_000) as f32 / 14_000.0); 2]
            })
            .collect()
    }

    #[test]
    fn a_sound_gets_the_tone_of_another() {
        let (mut a, b) = (noise(RATE as usize * 4, 1.0), noise(RATE as usize * 4, 0.08));
        let want = measure(&b).unwrap();
        let before = unlike(&measure(&a).unwrap(), &want);
        let l = Likeness {
            parts: [("other".to_string(), want.clone())].into(),
            gear: Gear { air: (0.5, -60.0), ..Default::default() },
            ..Default::default()
        };
        let (n, loud) = (a.len(), fx::strong(&a));
        let d = l.play("other", &mut a, 1.0).unwrap();
        assert_eq!(a.len(), n);
        assert!((fx::strong(&a) / loud - 1.0).abs() < 0.02);
        assert!(d.after < before * 0.4, "{before} to {}", d.after);
    }

    #[test]
    fn nobody_comes_out_flatter_than_on_the_records() {
        let real = noise(RATE as usize * 4, 0.3);
        let mut flat = real.clone();
        // As a limiter that was turned up too far leaves it.
        flat.iter_mut().for_each(|f| *f = f.map(|v| (v * 9.0).tanh() * 0.3));
        let (want, was) = (measure(&real).unwrap(), measure(&flat).unwrap());
        assert!(was.punch < want.punch - 1.0, "{} {}", was.punch, want.punch);
        open(&mut flat, &want, 1.0);
        let now = measure(&flat).unwrap();
        assert!(now.punch > was.punch + 0.8 && now.punch < want.punch + 1.5, "{} to {}, wanted {}", was.punch, now.punch, want.punch);
        let l = Likeness { parts: [("guitar".to_string(), want.clone())].into(), ..Default::default() };
        let mut g = real.clone();
        l.play("guitar", &mut g, 1.0);
        assert!(measure(&g).unwrap().punch > want.punch - 1.0);
    }

    #[test]
    fn nothing_changes_at_nought() {
        let a = noise(RATE as usize * 3, 1.0);
        let l = Likeness { parts: [("drums".to_string(), measure(&noise(RATE as usize * 3, 0.1)).unwrap())].into(), ..Default::default() };
        let mut b = a.clone();
        l.play("drums", &mut b, 0.0);
        let off = a.iter().zip(&b).map(|(a, b)| (a[0] - b[0]).abs()).fold(0f32, f32::max);
        assert!(off < 0.003, "{off}");
    }

    #[test]
    fn a_filter_does_not_come_before_the_stroke() {
        let mut t = vec![0f32; MANY];
        t[15] = 10.0;
        let mut x = vec![[0f32; 2]; 30_000];
        x[20_000] = [1.0; 2];
        through(&mut x, &filter(&t));
        let early = x[..19_999].iter().map(|f| f[0].abs()).fold(0f32, f32::max);
        assert!(early < 0.001 && x[20_000][0] > 0.5, "{early} {}", x[20_000][0]);
    }

    #[test]
    fn a_bass_that_hums_gets_its_growl_back() {
        let note = |over: f32| -> Vec<Frame> {
            (0..RATE as usize * 6)
                .map(|i| {
                    let (t, fade) = (i as f32 / RATE as f32, (-3.0 * (i % 24_000) as f32 / RATE as f32).exp());
                    let v = (1..12).map(|k| (TAU * 82.4 * k as f32 * t).sin() * if k == 1 { 0.5 } else { over / k as f32 }).sum::<f32>();
                    [v * fade * 0.5; 2]
                })
                .collect()
        };
        let (want, mut x) = (measure(&note(0.35)).unwrap(), note(0.004));
        assert!(growl(&mut x, &want, 1.0) > 6.0);
        let mut full = note(0.35);
        assert!(growl(&mut full, &want, 1.0) < 0.1, "one that growls is left alone");
    }

    #[test]
    fn a_second_guitar_adds_no_hiss_late_in_a_song() {
        let late = RATE as usize * 200;
        let mut x: Vec<Frame> = vec![[0.0; 2]; late];
        x.extend((0..RATE as usize * 3).map(|i| [(TAU * 440.0 * (i % 1200) as f32 / RATE as f32).sin() * 0.5; 2]));
        twice(&mut x, 0.5);
        let end = &x[late + 9_600..late + 9_600 + 8192 * 12];
        let top = measure(end).unwrap();
        assert!(top.curve[TOP + 2] < -60.0, "{}", top.curve[TOP + 2]);
    }

    #[test]
    fn silence_has_no_sound() {
        assert!(measure(&vec![[0.0; 2]; RATE as usize * 2]).is_none());
    }
}
