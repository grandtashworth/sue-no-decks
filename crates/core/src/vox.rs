//! One voice made into many. The pitch of a recording is found, and the voice is put together again from
//! its own small pieces: higher or lower, from a bigger or a smaller throat, a little early or late,
//! whispered, or on one note. A chorus is a list of such voices. The recording itself is never changed.

use crate::audio::{Clip, Frame, RATE};
use crate::fx;
use std::f32::consts::{PI, TAU};

const R: f32 = RATE as f32;
/// Frames between two looks at the pitch.
const HOP: usize = 480;

/// How high a voice is all along, in Hz. 0 where it has no pitch: an s, a breath, silence.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line(pub Vec<f32>);

impl Line {
    fn at(&self, i: usize) -> f32 {
        self.0.get(i / HOP).copied().unwrap_or(0.0)
    }
}

pub fn mono(f: &[Frame]) -> Vec<f32> {
    f.iter().map(|f| (f[0] + f[1]) * 0.5).collect()
}

/// Finds the pitch, by how well the sound fits on itself one turn later.
pub fn pitch(x: &[f32]) -> Line {
    // A quarter of the rate is enough for a voice, and sixteen times faster.
    const D: usize = 4;
    let low: Vec<f32> = x.chunks(D).map(|c| c.iter().sum::<f32>() / D as f32).collect();
    let r = R / D as f32;
    let (short, long) = ((r / 520.0) as usize, (r / 62.0) as usize);
    let win = long * 2;
    let loud = (low.iter().map(|v| v * v).sum::<f32>() / low.len().max(1) as f32).sqrt();
    let mut out = vec![];
    let mut fit = vec![0f32; long + 2];
    for k in 0..x.len().div_ceil(HOP) {
        let mid = k * HOP / D;
        let from = mid.saturating_sub((win + long) / 2);
        let Some(w) = low.get(from..from + win + long + 1) else {
            out.push(0.0);
            continue;
        };
        let own: f32 = w[..win].iter().map(|v| v * v).sum();
        if (own / win as f32).sqrt() < (loud * 0.12).max(1e-4) {
            out.push(0.0);
            continue;
        }
        let mut then: f32 = w[short - 1..short - 1 + win].iter().map(|v| v * v).sum();
        for t in short - 1..=long {
            let dot: f32 = w[..win].iter().zip(&w[t..]).map(|(a, b)| a * b).sum();
            fit[t] = dot / (own * then).sqrt().max(1e-9);
            then += w[t + win] * w[t + win] - w[t] * w[t];
        }
        let best = fit[short..long].iter().copied().fold(0f32, f32::max);
        // Twice as long fits as well. The first that fits nearly as well as the best is the turn.
        let turn = (short..long).find(|t| fit[*t] > best * 0.9 && fit[*t] >= fit[t - 1] && fit[*t] >= fit[t + 1]);
        out.push(match turn.filter(|_| best > 0.55) {
            Some(t) => {
                let (a, b, c) = (fit[t - 1], fit[t], fit[t + 1]);
                let off = if (a - 2.0 * b + c).abs() > 1e-9 { 0.5 * (a - c) / (a - 2.0 * b + c) } else { 0.0 };
                r / (t as f32 + off)
            }
            None => 0.0,
        });
    }
    // One look that jumps away from both beside it was wrong.
    for i in 1..out.len().saturating_sub(1) {
        let (a, b, c) = (out[i - 1], out[i], out[i + 1]);
        if a > 0.0 && c > 0.0 && (a / c - 1.0).abs() < 0.12 && (b / a - 1.0).abs() > 0.2 {
            out[i] = (a + c) * 0.5;
        }
    }
    Line(out)
}

/// The same words at other pitches. `to` gives the pitch wanted, from when and what it was; `throat` is
/// how much smaller the throat is: 1 is the same person, 1.2 somebody small, 0.8 somebody big.
pub fn sing(x: &[f32], line: &Line, throat: f32, to: impl Fn(usize, f32) -> f32) -> Vec<f32> {
    let n = x.len();
    let mut out = vec![0f32; n + RATE as usize / 10];
    let mut sum = vec![0f32; out.len()];
    // Where each turn of the voice begins: one turn after the last, moved to where it fits best.
    let mut marks: Vec<(usize, usize, bool)> = vec![];
    let mut at = 0usize;
    while at < n {
        let hz = line.at(at);
        let voiced = hz > 0.0;
        let turn = if voiced { (R / hz) as usize } else { RATE as usize / 200 };
        if voiced {
            let wide = turn / 6;
            let from = at.saturating_sub(wide);
            let peak = |i: usize| x.get(i).copied().unwrap_or(0.0);
            // The same way up all along: the strongest push of each turn.
            if let Some(best) = (from..(at + wide).min(n)).max_by(|a, b| peak(*a).total_cmp(&peak(*b))) {
                at = best.max(marks.last().map_or(0, |m| m.0 + turn / 2));
            }
        }
        marks.push((at, turn, voiced));
        at += turn.max(16);
    }
    let (mut t, mut k) = (0f32, 0usize);
    while (t as usize) < n && !marks.is_empty() {
        let now = t as usize;
        while k + 1 < marks.len() && marks[k + 1].0.abs_diff(now) <= marks[k].0.abs_diff(now) {
            k += 1;
        }
        let (mid, turn, voiced) = marks[k];
        let step = if voiced { (R / to(now, R / turn as f32).clamp(30.0, 1600.0)).max(20.0) } else { turn as f32 };
        // Two turns, softly in and out, read faster for a smaller throat.
        let half = (turn as f32 / throat).max(step.min(turn as f32 * 1.6));
        let wide = half as isize;
        for d in -wide..=wide {
            let i = now as isize + d;
            if i < 0 || i as usize >= out.len() {
                continue;
            }
            let from = mid as f32 + d as f32 * throat;
            let (a, part) = (from.floor(), from.fract());
            let get = |i: f32| if i >= 0.0 { x.get(i as usize).copied().unwrap_or(0.0) } else { 0.0 };
            let v = get(a) + (get(a + 1.0) - get(a)) * part;
            let w = 0.5 + 0.5 * (PI * d as f32 / (half + 1.0)).cos();
            out[i as usize] += v * w;
            sum[i as usize] += w;
        }
        t += step;
    }
    out.truncate(n);
    for (o, s) in out.iter_mut().zip(&sum) {
        // Close together they add up, far apart they leave gaps, as real ones do.
        *o /= if *s > 1.0 { s.sqrt() } else { s.max(0.6) };
    }
    out
}

/// Which notes there are in a key, from C.
const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
const MINOR: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];

/// A key to sing in: the note it is built on, 0 for C, and whether it is minor.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Key {
    pub note: i32,
    pub minor: bool,
}

impl Key {
    /// The nearest note of the key, `steps` of the key away, as a MIDI number.
    pub fn near(self, midi: f32, steps: i32) -> f32 {
        let scale = if self.minor { MINOR } else { MAJOR };
        let all = |k: i32| (12 * k.div_euclid(7) + self.note + scale[k.rem_euclid(7) as usize]) as f32;
        let about = ((midi - self.note as f32) / 12.0 * 7.0).round() as i32;
        let k = (about - 3..=about + 3).min_by(|a, b| (all(*a) - midi).abs().total_cmp(&(all(*b) - midi).abs())).unwrap_or(about);
        all(k + steps)
    }
}

/// The key most of a sound fits, after Krumhansl: how much of each note is in it, beside how much of it
/// people expect in every key.
pub fn key_of(x: &[f32]) -> Key {
    const EXPECT: [[f32; 12]; 2] = [
        [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88],
        [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17],
    ];
    const N: usize = 4096;
    let low: Vec<f32> = x.chunks(8).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect();
    let rate = R / 8.0;
    let fft = rustfft::FftPlanner::new().plan_fft_forward(N);
    let mut much = [0f32; 12];
    for w in low.windows(N).step_by(N / 2) {
        let one = |(i, v): (usize, &f32)| rustfft::num_complex::Complex::new(v * (0.5 - 0.5 * (TAU * i as f32 / N as f32).cos()), 0.0);
        let mut b: Vec<_> = w.iter().enumerate().map(one).collect();
        fft.process(&mut b);
        for (i, c) in b.iter().enumerate().take(N / 2).skip(1) {
            let f = i as f32 * rate / N as f32;
            if (60.0..2000.0).contains(&f) {
                much[(midi(f).round() as i32).rem_euclid(12) as usize] += c.norm().sqrt();
            }
        }
    }
    let mean = |v: &[f32; 12]| v.iter().sum::<f32>() / 12.0;
    let m = mean(&much);
    let fits = |k: Key| {
        let e = &EXPECT[usize::from(k.minor)];
        let em = mean(e);
        let of = |i: usize| (much[(i + k.note as usize) % 12] - m, e[i] - em);
        let (a, b, c) = (0..12).map(of).fold((0f32, 0f32, 0f32), |s, (x, y)| (s.0 + x * y, s.1 + x * x, s.2 + y * y));
        a / (b * c).sqrt().max(1e-9)
    };
    let all = (0..24).map(|i| Key { note: i / 2, minor: i % 2 == 1 });
    all.max_by(|a, b| fits(*a).total_cmp(&fits(*b))).unwrap_or_default()
}

fn midi(hz: f32) -> f32 {
    69.0 + 12.0 * (hz / 440.0).log2()
}

fn hz(midi: f32) -> f32 {
    440.0 * 2f32.powf((midi - 69.0) / 12.0)
}

/// What a voice in a chorus does with the pitch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Note {
    /// So many half notes away.
    By(f32),
    /// So many steps of the key away, and exactly on the note.
    Key(i32),
    /// Every word on one note, `By` this far from how high the person usually is.
    Flat(f32),
    /// It has none: only breath.
    Breath,
    /// Falling, or rising, by this many half notes in every phrase.
    Slide(f32),
}

/// One voice of a chorus.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Who {
    pub note: Note,
    pub throat: f32,
    /// Milliseconds late.
    pub late: f32,
    /// How far off they can be: in time, in milliseconds, and in pitch, in hundredths of a half note.
    pub loose: (f32, f32),
    /// -1 is left, 1 is right.
    pub side: f32,
    /// dB.
    pub level: f32,
}

const fn who(note: Note, throat: f32, late: f32, side: f32, level: f32) -> Who {
    Who { note, throat, late, loose: (14.0, 14.0), side, level }
}

/// When a chorus is heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum When {
    Always,
    /// Only the last words of each line, as a crew does.
    Ends,
    /// Said again after the line, in the gap.
    After,
    /// Heard before the words come: backwards.
    Before,
}

/// A chorus that can be picked.
pub struct Chorus {
    pub name: &'static str,
    pub group: usize,
    pub about: &'static str,
    /// How many people, made from these in turn.
    pub many: usize,
    pub who: &'static [Who],
    pub when: When,
    /// What it goes through after, as in `fx`.
    pub effects: &'static str,
}

pub const GROUPS: [&str; 8] = ["DOUBLES", "CREW", "HARMONY", "CHOIR", "BIG + SMALL", "WHISPERS", "MACHINES", "OTHER WORLDS"];

use Note::{Breath, By, Flat, Key as InKey, Slide};
use When::{After, Always, Before, Ends};

const fn c(name: &'static str, group: usize, many: usize, who: &'static [Who], when: When, effects: &'static str, about: &'static str) -> Chorus {
    Chorus { name, group, about, many, who, when, effects }
}

pub const CHORUSES: &[Chorus] = &[
    c("TIGHT DOUBLE", 0, 1, &[who(By(0.0), 1.0, 18.0, 0.0, -5.0)], Always, "", "You a second time, right behind you. Every rap record has it."),
    c(
        "LEFT + RIGHT",
        0,
        2,
        &[who(By(0.0), 0.98, 14.0, -0.9, -6.0), who(By(0.0), 1.02, 22.0, 0.9, -6.0)],
        Always,
        "",
        "Two more of you, one at each ear.",
    ),
    c(
        "FOUR OF ME",
        0,
        4,
        &[
            who(By(0.0), 0.96, 12.0, -0.9, -8.0),
            who(By(0.0), 1.04, 24.0, 0.9, -8.0),
            who(By(0.0), 1.0, 32.0, -0.4, -9.0),
            who(By(0.0), 1.0, 8.0, 0.4, -9.0),
        ],
        Always,
        "",
        "Four more takes that you never had to do.",
    ),
    c(
        "LINE ENDS",
        0,
        2,
        &[who(By(0.0), 0.97, 10.0, -0.7, -3.0), who(By(0.0), 1.03, 16.0, 0.7, -3.0)],
        Ends,
        "",
        "Doubles only the last words of each line, so that they land.",
    ),
    c("LAZY DOUBLE", 0, 1, &[who(By(-0.1), 0.98, 70.0, 0.2, -6.0)], Always, "", "A second you that is a bit behind, as if it didn't care."),
    c("SLAPBACK", 0, 1, &[who(By(0.0), 1.0, 110.0, 0.0, -7.0)], Always, "TAPE 2, RADIO 1", "Once more off the wall behind you, as on old records."),
    c("OCTAVE UNDER", 0, 1, &[who(By(-12.0), 0.92, 12.0, 0.0, -7.0)], Always, "", "The same words an octave lower, for weight."),
    c("OCTAVE OVER", 0, 1, &[who(By(12.0), 1.08, 12.0, 0.0, -11.0)], Always, "", "The same words an octave higher, for shine."),
    c(
        "CREW SHOUT",
        1,
        8,
        &[
            who(By(0.0), 0.9, 20.0, -0.8, -7.0),
            who(By(2.0), 1.05, 30.0, 0.8, -7.0),
            who(By(-3.0), 0.86, 8.0, -0.3, -8.0),
            who(By(4.0), 1.1, 26.0, 0.4, -9.0),
        ],
        Ends,
        "SQUEEZE 4, DIRT 1, ROOM 1",
        "Eight people shout the end of every line with you.",
    ),
    c(
        "WHOLE GANG",
        1,
        12,
        &[
            who(By(0.0), 0.88, 20.0, -1.0, -9.0),
            who(By(-4.0), 0.84, 34.0, 1.0, -9.0),
            who(By(3.0), 1.08, 12.0, -0.5, -10.0),
            who(By(-1.0), 0.95, 44.0, 0.5, -10.0),
        ],
        Always,
        "SQUEEZE 4, ROOM 2",
        "Twelve people say all of it.",
    ),
    c(
        "STADIUM",
        1,
        24,
        &[
            who(By(0.0), 0.9, 60.0, -1.0, -12.0),
            who(By(-5.0), 0.85, 90.0, 1.0, -12.0),
            who(By(5.0), 1.12, 40.0, -0.6, -13.0),
            who(By(12.0), 1.15, 80.0, 0.6, -15.0),
        ],
        Ends,
        "SQUEEZE 3, HALL 4",
        "A stadium gives you the last words back.",
    ),
    c(
        "CALL + ANSWER",
        1,
        6,
        &[who(By(0.0), 0.9, 0.0, -0.8, -5.0), who(By(3.0), 1.06, 14.0, 0.8, -5.0), who(By(-4.0), 0.86, 22.0, 0.0, -6.0)],
        After,
        "SQUEEZE 3, ROOM 2",
        "You say the line, and the crew says its end again in the gap.",
    ),
    c(
        "HYPE MAN",
        1,
        1,
        &[who(By(3.0), 1.06, 6.0, 0.5, -3.0)],
        Ends,
        "SQUEEZE 5, DIRT 2, RADIO 1",
        "One friend beside you with more energy than is good for them.",
    ),
    c(
        "PLAYGROUND",
        1,
        10,
        &[who(By(10.0), 1.28, 30.0, -0.8, -9.0), who(By(12.0), 1.34, 50.0, 0.8, -9.0), who(By(8.0), 1.24, 16.0, 0.0, -10.0)],
        Ends,
        "ROOM 2",
        "A schoolyard shouts it with you.",
    ),
    c(
        "LOCKER ROOM",
        1,
        7,
        &[who(By(-3.0), 0.84, 26.0, -0.7, -8.0), who(By(-6.0), 0.8, 14.0, 0.7, -8.0), who(By(0.0), 0.9, 36.0, 0.0, -9.0)],
        Always,
        "SQUEEZE 3, ROOM 5",
        "Big men in a room of tiles.",
    ),
    c(
        "PROTEST",
        1,
        18,
        &[who(By(-2.0), 0.9, 70.0, -1.0, -11.0), who(By(4.0), 1.1, 110.0, 1.0, -11.0), who(By(0.0), 1.0, 40.0, 0.0, -11.0)],
        After,
        "RADIO 2, ROOM 3",
        "A crowd in the street says it after you.",
    ),
    c("THIRD ABOVE", 2, 1, &[who(InKey(2), 1.03, 10.0, 0.4, -7.0)], Always, "", "Sings the note of the key that is two above yours."),
    c("THIRD BELOW", 2, 1, &[who(InKey(-2), 0.97, 10.0, -0.4, -7.0)], Always, "", "The same below you."),
    c(
        "THREE PARTS",
        2,
        2,
        &[who(InKey(2), 1.04, 8.0, -0.6, -8.0), who(InKey(4), 1.08, 14.0, 0.6, -9.0)],
        Always,
        "",
        "You and two more: a whole chord.",
    ),
    c(
        "FIVE PARTS",
        2,
        5,
        &[
            who(InKey(-7), 0.88, 10.0, 0.0, -8.0),
            who(InKey(-3), 0.95, 14.0, -0.7, -9.0),
            who(InKey(0), 1.0, 6.0, 0.3, -9.0),
            who(InKey(2), 1.05, 18.0, 0.7, -9.0),
            who(InKey(4), 1.09, 12.0, -0.3, -10.0),
        ],
        Always,
        "ROOM 1",
        "Close harmony, from a bass to a high voice.",
    ),
    c(
        "HARMONY ENDS",
        2,
        3,
        &[who(InKey(2), 1.04, 8.0, -0.7, -6.0), who(InKey(4), 1.08, 14.0, 0.7, -7.0), who(InKey(-3), 0.94, 10.0, 0.0, -7.0)],
        Ends,
        "ROOM 1",
        "A chord opens on the last words of each line.",
    ),
    c(
        "ON THE NOTE",
        2,
        1,
        &[who(InKey(0), 1.0, 0.0, 0.0, -3.0)],
        Always,
        "",
        "You, exactly on the notes of the key. The hard tuning everybody knows.",
    ),
    c(
        "ON THE NOTE, WIDE",
        2,
        3,
        &[who(InKey(0), 1.0, 0.0, 0.0, -4.0), who(InKey(0), 1.05, 16.0, -0.9, -8.0), who(InKey(7), 1.1, 22.0, 0.9, -12.0)],
        Always,
        "CHORUS 2, HALL 1",
        "Tuned hard, with two more beside it.",
    ),
    c(
        "SOUL SISTERS",
        2,
        3,
        &[who(InKey(4), 1.2, 20.0, -0.6, -8.0), who(InKey(6), 1.24, 26.0, 0.0, -9.0), who(InKey(9), 1.28, 16.0, 0.6, -10.0)],
        Ends,
        "SQUEEZE 2, ROOM 2",
        "Three high voices behind you, at the ends of the lines.",
    ),
    c(
        "GOSPEL CHOIR",
        3,
        18,
        &[
            who(InKey(0), 0.94, 30.0, -0.8, -12.0),
            who(InKey(2), 1.1, 44.0, 0.8, -12.0),
            who(InKey(4), 1.18, 24.0, -0.3, -12.0),
            who(InKey(-3), 0.88, 38.0, 0.3, -12.0),
            who(InKey(7), 1.22, 50.0, 0.0, -14.0),
        ],
        Always,
        "SQUEEZE 2, HALL 3",
        "Eighteen people in good clothes who mean every word.",
    ),
    c(
        "CHURCH, FAR",
        3,
        14,
        &[who(InKey(0), 0.96, 60.0, -0.9, -12.0), who(InKey(4), 1.12, 90.0, 0.9, -12.0), who(InKey(-7), 0.84, 40.0, 0.0, -12.0)],
        Always,
        "RADIO 1, HALL 5",
        "A choir at the other end of a cathedral.",
    ),
    c(
        "MONKS",
        3,
        10,
        &[who(Flat(-7.0), 0.86, 50.0, -0.7, -10.0), who(Flat(-12.0), 0.82, 70.0, 0.7, -10.0), who(Flat(-7.0), 0.9, 90.0, 0.0, -11.0)],
        Always,
        "HALL 5",
        "All your words on one low note.",
    ),
    c(
        "ANGELS",
        3,
        12,
        &[who(InKey(7), 1.22, 60.0, -0.9, -13.0), who(InKey(9), 1.28, 90.0, 0.9, -13.0), who(InKey(11), 1.32, 40.0, 0.0, -14.0)],
        Always,
        "CHORUS 3, HALL 5",
        "Very high, very soft, and a long way up.",
    ),
    c(
        "OOHS UNDER ME",
        3,
        8,
        &[who(Flat(0.0), 0.95, 40.0, -0.8, -14.0), who(Flat(7.0), 1.1, 60.0, 0.8, -14.0), who(Flat(3.0), 1.04, 50.0, 0.0, -14.0)],
        Always,
        "RADIO 3, CHORUS 3, HALL 4",
        "A bed of held voices under the words.",
    ),
    c(
        "OPERA",
        3,
        6,
        &[who(InKey(7), 0.95, 30.0, -0.5, -9.0), who(InKey(0), 0.82, 40.0, 0.5, -9.0)],
        Always,
        "TREMOLO 1, HALL 4",
        "Big lungs, big room.",
    ),
    c(
        "CHILDREN'S CHOIR",
        3,
        14,
        &[who(InKey(7), 1.34, 40.0, -0.8, -12.0), who(InKey(7), 1.4, 64.0, 0.8, -12.0), who(InKey(9), 1.37, 28.0, 0.0, -13.0)],
        Always,
        "HALL 3",
        "Small voices in a big hall.",
    ),
    c("GIANT", 4, 1, &[who(By(-9.0), 0.68, 10.0, 0.0, -2.0)], Always, "SQUEEZE 2, ROOM 1", "You, five metres tall."),
    c("DEEP", 4, 1, &[who(By(-5.0), 0.8, 6.0, 0.0, -3.0)], Always, "", "A lower, bigger you."),
    c(
        "DOUBLE BASS THROAT",
        4,
        2,
        &[who(By(-12.0), 0.74, 8.0, 0.0, -4.0), who(By(-12.1), 0.78, 16.0, 0.0, -6.0)],
        Always,
        "DIRT 1",
        "An octave down and wide. Feel it more than hear it.",
    ),
    c("SQUEAKY", 4, 1, &[who(By(9.0), 1.42, 6.0, 0.0, -4.0)], Always, "", "Half your size and twice as cheeky."),
    c(
        "CHIPMUNKS",
        4,
        3,
        &[who(By(12.0), 1.55, 4.0, -0.5, -6.0), who(By(12.2), 1.5, 14.0, 0.5, -6.0), who(By(16.0), 1.6, 10.0, 0.0, -9.0)],
        Always,
        "",
        "Three of them. Sorry.",
    ),
    c("SOMEBODY ELSE", 4, 1, &[who(By(4.0), 1.17, 4.0, 0.0, -3.0)], Always, "", "The same words from another person."),
    c("OLD FRIEND", 4, 1, &[who(By(-2.0), 0.88, 4.0, 0.0, -3.0)], Always, "TREMOLO 1, RADIO 1", "The same words from somebody older."),
    c(
        "BIG + SMALL TOGETHER",
        4,
        2,
        &[who(By(-10.0), 0.72, 10.0, -0.5, -5.0), who(By(9.0), 1.36, 14.0, 0.5, -7.0)],
        Always,
        "",
        "A giant and a mouse agree with you.",
    ),
    c(
        "WHISPER WITH ME",
        5,
        2,
        &[who(Breath, 1.0, 8.0, -0.7, -5.0), who(Breath, 1.06, 18.0, 0.7, -5.0)],
        Always,
        "",
        "The same words with no voice, only breath, close to both ears.",
    ),
    c(
        "WHISPER AFTER ME",
        5,
        2,
        &[who(Breath, 0.95, 0.0, -0.9, -2.0), who(Breath, 1.05, 30.0, 0.9, -2.0)],
        After,
        "ECHO 2",
        "The ends of your lines come back as a whisper.",
    ),
    c(
        "VOICES IN MY HEAD",
        5,
        9,
        &[who(Breath, 0.9, 120.0, -1.0, -8.0), who(Breath, 1.15, 210.0, 1.0, -8.0), who(By(-7.0), 0.8, 160.0, 0.0, -14.0)],
        Always,
        "PHASER 2, HALL 3",
        "Many whispers that aren't quite together.",
    ),
    c(
        "GHOST",
        5,
        3,
        &[who(Breath, 1.1, 60.0, 0.0, -5.0), who(By(12.0), 1.1, 90.0, -0.8, -15.0), who(By(-12.0), 0.8, 120.0, 0.8, -13.0)],
        Always,
        "TREMOLO 2, HALL 5",
        "Somebody who isn't there says it too.",
    ),
    c(
        "BEFORE I SPEAK",
        5,
        2,
        &[who(By(0.0), 1.0, 0.0, -0.5, -8.0), who(Breath, 1.0, 0.0, 0.5, -8.0)],
        Before,
        "HALL 5",
        "Your words are sucked in backwards before you say them.",
    ),
    c("ROBOT", 6, 1, &[who(Flat(-5.0), 1.0, 0.0, 0.0, -3.0)], Always, "CRUSH 1", "No feelings, one note."),
    c(
        "ROBOT CHORD",
        6,
        3,
        &[who(Flat(-5.0), 0.95, 0.0, 0.0, -6.0), who(Flat(-1.0), 1.0, 0.0, -0.7, -7.0), who(Flat(2.0), 1.05, 0.0, 0.7, -7.0)],
        Always,
        "CHORUS 2",
        "Three robots, and together they are a chord.",
    ),
    c(
        "ROBOT ARMY",
        6,
        10,
        &[who(Flat(-12.0), 0.8, 10.0, -1.0, -10.0), who(Flat(-5.0), 0.9, 26.0, 1.0, -10.0), who(Flat(-12.1), 0.76, 40.0, 0.0, -10.0)],
        Always,
        "CRUSH 2, SQUEEZE 3, ROOM 3",
        "They are marching.",
    ),
    c("TELEPHONE", 6, 1, &[who(By(0.0), 1.0, 0.0, 0.0, 0.0)], Always, "SQUEEZE 4, RADIO 5", "You, on a bad line."),
    c("MEGAPHONE", 6, 1, &[who(By(0.0), 1.0, 0.0, 0.0, -1.0)], Always, "SQUEEZE 5, DIRT 4, RADIO 4, ECHO 1", "You, on the back of a truck."),
    c("OLD GAME", 6, 1, &[who(By(5.0), 1.2, 0.0, 0.0, -4.0)], Always, "CRUSH 5", "Eight bits of you."),
    c(
        "BROKEN RADIO",
        6,
        2,
        &[who(By(0.0), 1.0, 0.0, 0.0, -2.0), who(By(-1.0), 0.96, 60.0, 0.6, -10.0)],
        Always,
        "CRUSH 3, TAPE 5, RADIO 5",
        "A station that is nearly out of reach.",
    ),
    c(
        "DEMON",
        7,
        4,
        &[
            who(By(-12.0), 0.7, 6.0, 0.0, -4.0),
            who(By(-17.0), 0.64, 18.0, -0.7, -6.0),
            who(By(-7.0), 0.76, 26.0, 0.7, -8.0),
            who(Breath, 0.8, 10.0, 0.0, -9.0),
        ],
        Always,
        "DIRT 2, ROOM 2",
        "What answers when you say it three times.",
    ),
    c(
        "ALIENS",
        7,
        4,
        &[who(Slide(5.0), 1.3, 0.0, -0.8, -7.0), who(Slide(-5.0), 1.4, 20.0, 0.8, -7.0), who(Flat(4.0), 1.5, 10.0, 0.0, -10.0)],
        Always,
        "FLANGER 4, PHASER 3",
        "They learned your language from the radio.",
    ),
    c(
        "FALLING",
        7,
        2,
        &[who(Slide(-9.0), 0.95, 10.0, -0.5, -5.0), who(Slide(-12.0), 0.9, 30.0, 0.5, -7.0)],
        Ends,
        "ECHO 3, HALL 2",
        "The end of every line falls down a hole.",
    ),
    c(
        "UNDER WATER",
        7,
        2,
        &[who(By(-3.0), 0.9, 20.0, -0.4, -4.0), who(By(-2.7), 0.92, 40.0, 0.4, -4.0)],
        Always,
        "CHORUS 5, RADIO 3, HALL 3",
        "You, three metres down.",
    ),
    c(
        "COUNCIL OF ME",
        7,
        7,
        &[
            who(By(-7.0), 0.76, 180.0, -1.0, -9.0),
            who(By(5.0), 1.2, 260.0, 1.0, -9.0),
            who(By(-3.0), 0.88, 340.0, -0.4, -10.0),
            who(By(0.0), 1.0, 420.0, 0.4, -11.0),
        ],
        After,
        "HALL 4",
        "Seven of you talk it over after every line.",
    ),
];

/// A number between -1 and 1 that is always the same for the same place.
fn chance(n: usize) -> f32 {
    let mut x = (n as u32).wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995;
    x ^= x >> 15;
    x = x.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 13;
    (x >> 8) as f32 / (1 << 23) as f32 - 1.0
}

/// Where something is said, in frames: from the first sound of a line to the last.
pub fn phrases(x: &[f32]) -> Vec<(usize, usize)> {
    const B: usize = 480;
    let loud: Vec<f32> = x.chunks(B).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
    let mut sorted = loud.clone();
    sorted.sort_by(f32::total_cmp);
    let top = sorted.get(sorted.len() * 95 / 100).copied().unwrap_or(0.0);
    let line = (top * 0.09).max(5e-4);
    let mut out: Vec<(usize, usize)> = vec![];
    for (i, _) in loud.iter().enumerate().filter(|l| *l.1 > line) {
        let (a, b) = (i * B, ((i + 1) * B).min(x.len()));
        match out.last_mut() {
            // A breath is shorter than the pause after a line.
            Some(p) if a - p.1 < RATE as usize * 28 / 100 => p.1 = b,
            _ => out.push((a, b)),
        }
    }
    out.retain(|p| p.1 - p.0 > RATE as usize / 12);
    out
}

/// The last words of a line: from the last weak place that leaves enough of it.
fn ending(x: &[f32], (a, b): (usize, usize)) -> usize {
    let (least, most) = (RATE as usize * 25 / 100, RATE as usize * 90 / 100);
    if b - a <= least + RATE as usize / 10 {
        return a;
    }
    let from = b.saturating_sub(most).max(a);
    let strong = |i: usize| x[i..(i + 960).min(x.len())].iter().map(|v| v * v).sum::<f32>();
    (from..b - least).step_by(240).min_by(|i, j| strong(*i).total_cmp(&strong(*j))).map_or(from, |i| i + 480)
}

/// Only breath: what the mouth does is kept, and the voice in it is taken away.
pub fn breath(x: &[f32], throat: f32) -> Vec<f32> {
    // A comb of narrow bands: how loud each is, given to noise.
    let bands: Vec<f32> = (0..26).map(|i| 170.0 * 1.165f32.powi(i)).take_while(|f| *f * throat < 14_000.0).collect();
    let mut out = vec![0f32; x.len()];
    for (n, f) in bands.iter().enumerate() {
        let (mut a, mut b) = (Band::new(*f, 5.0), Band::new(*f * throat, 5.0));
        let mut level = 0f32;
        let tilt = (f / 1200.0).powf(0.45).min(2.0);
        for (i, (o, v)) in out.iter_mut().zip(x).enumerate() {
            let y = a.run(*v).abs();
            level += (y - level) * if y > level { 0.01 } else { 0.0016 };
            *o += b.run(chance(i.wrapping_mul(31) + n * 7919)) * level * tilt * 5.0;
        }
    }
    out
}

struct Band {
    c: [f32; 3],
    z: [f32; 2],
}

impl Band {
    fn new(hz: f32, q: f32) -> Band {
        let w = TAU * (hz / R).min(0.45);
        let a = w.sin() / (2.0 * q);
        Band { c: [a / (1.0 + a), -2.0 * w.cos() / (1.0 + a), (1.0 - a) / (1.0 + a)], z: [0.0; 2] }
    }

    fn run(&mut self, x: f32) -> f32 {
        let y = self.c[0] * x + self.z[0];
        let still = |v: f32| if v.abs() < 1e-15 { 0.0 } else { v };
        self.z[0] = still(self.z[1] - self.c[1] * y);
        self.z[1] = still(-self.c[0] * x - self.c[2] * y);
        y
    }
}

/// The chorus alone, as long as the voice and what rings after it. `beat` is one beat in seconds.
pub fn chorus(voice: &Clip, line: &Line, ch: &Chorus, key: Key, beat: f32) -> Clip {
    let x = mono(&voice.frames);
    let lines = phrases(&x);
    let usual = {
        let mut p: Vec<f32> = line.0.iter().copied().filter(|p| *p > 0.0).collect();
        p.sort_by(f32::total_cmp);
        p.get(p.len() / 2).copied().unwrap_or(130.0)
    };
    // What of it is heard, before anybody says it.
    let mut part = vec![0f32; x.len()];
    let soft = RATE as usize / 100;
    let mut open = |from: usize, to: usize| {
        for (i, g) in part.iter_mut().enumerate().take(to.min(x.len())).skip(from) {
            *g = ((i - from).min(to - i) as f32 / soft as f32).min(1.0);
        }
    };
    match ch.when {
        Always => part.fill(1.0),
        Before => lines.iter().for_each(|l| open(l.0, l.1.min(l.0 + RATE as usize * 7 / 10))),
        Ends | After => lines.iter().for_each(|l| open(ending(&x, *l), l.1 + soft)),
    }
    let src: Vec<f32> = x.iter().zip(&part).map(|(a, g)| a * g).collect();
    let many = ch.many.max(ch.who.len());
    let tail = RATE as usize * if ch.effects.contains("HALL") || ch.effects.contains("ECHO") { 3 } else { 1 };
    // Everybody is somebody else, and works by themselves.
    let made: Vec<(Vec<f32>, usize, f32, f32)> = std::thread::scope(|s| {
        let workers = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 6);
        let hands: Vec<_> = (0..workers)
            .map(|w| {
                let (src, lines) = (&src, &lines);
                s.spawn(move || {
                    (w..many)
                        .step_by(workers)
                        .map(|n| {
                            let p = &ch.who[n % ch.who.len()];
                            // Those that are in it again are a bit different each time.
                            let again = n >= ch.who.len();
                            let (a, b, d) = (chance(n * 3 + 1), chance(n * 3 + 2), chance(n * 3 + 3));
                            let throat = p.throat * if again { 1.0 + 0.09 * a } else { 1.0 };
                            let off = p.loose.1 / 100.0 * b * if again { 1.6 } else { 0.6 };
                            let sway = |i: usize| off + p.loose.1 / 400.0 * (TAU * (i as f32 / R * (0.31 + 0.07 * n as f32) + a)).sin();
                            let y = match p.note {
                                By(h) => sing(src, line, throat, |i, f| f * 2f32.powf((h + sway(i)) / 12.0)),
                                InKey(k) => sing(src, line, throat, |i, f| hz(key.near(midi(f), k) + sway(i) * 0.5)),
                                Flat(h) => {
                                    let to = hz(key.near(midi(usual) + h, 0));
                                    sing(src, line, throat, |i, _| to * 2f32.powf(sway(i) * 0.4 / 12.0))
                                }
                                Slide(h) => sing(src, line, throat, |i, f| {
                                    let l = lines.iter().find(|l| i >= l.0 && i < l.1);
                                    let t = l.map_or(0.0, |l| (i - l.0) as f32 / (l.1 - l.0) as f32);
                                    f * 2f32.powf(h * t * t / 12.0)
                                }),
                                Breath => breath(src, throat),
                            };
                            let late = (p.late + p.loose.0 * d * if again { 2.0 } else { 0.5 }).max(0.0) / 1000.0;
                            let side = if again { (p.side + 0.5 * b).clamp(-1.0, 1.0) } else { p.side };
                            // A crowd isn't louder than two people, only thicker.
                            let g = 10f32.powf(p.level / 20.0) * (ch.who.len() as f32 / many as f32).powf(0.35);
                            (y, (late * R) as usize, side, g)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hands.into_iter().filter_map(|h| h.join().ok()).flatten().collect()
    });
    let mut out = Clip { frames: vec![[0.0; 2]; x.len() + tail] };
    for (y, late, side, g) in made {
        // The same power wherever they stand.
        let (l, r) = (((1.0 - side) * PI / 4.0).sin() * g * 1.2, ((1.0 + side) * PI / 4.0).sin() * g * 1.2);
        for (i, v) in y.iter().enumerate() {
            if let Some(o) = out.frames.get_mut(i + late) {
                *o = [o[0] + v * l, o[1] + v * r];
            }
        }
    }
    match ch.when {
        After => {
            // Into the gap: half a beat after the line, or on the next half beat.
            let was = std::mem::replace(&mut out.frames, vec![[0.0; 2]; x.len() + tail]);
            for (n, l) in lines.iter().enumerate() {
                let from = ending(&x, *l);
                let half = (beat * 0.5 * R).max(1.0) as usize;
                let to = (l.1 + half / 4).div_ceil(half) * half;
                let end = (l.1 + RATE as usize / 2).min(lines.get(n + 1).map_or(usize::MAX, |n| ending(&x, *n)));
                let end = end.min(was.len());
                for (o, w) in out.frames.iter_mut().skip(to).zip(&was[from.min(end)..end]) {
                    *o = [o[0] + w[0], o[1] + w[1]];
                }
            }
        }
        Before => {
            // Its room is what is heard, turned round, and it ends where the line begins.
            let was = std::mem::replace(&mut out.frames, vec![[0.0; 2]; x.len() + tail]);
            for l in &lines {
                let end = (l.1.min(l.0 + RATE as usize * 7 / 10)).min(was.len());
                let mut one = was[l.0.min(end)..end].to_vec();
                one.resize(one.len() + RATE as usize * 3 / 2, [0.0; 2]);
                let wet = fx::big(&one);
                for (i, f) in wet.iter().enumerate() {
                    if let Some(o) = l.0.checked_sub(i + 1).and_then(|k| out.frames.get_mut(k)) {
                        *o = [o[0] + f[0] * 1.4, o[1] + f[1] * 1.4];
                    }
                }
            }
        }
        _ => {}
    }
    let rack = fx::read(if ch.when == Before { "" } else { ch.effects }).unwrap_or_default();
    let before = fx::strong(&out.frames);
    fx::run(&mut out.frames, &rack, beat * 0.75);
    // Effects change the sound, and not how much of it there is.
    let after = fx::strong(&out.frames);
    if before > 0.0 && after > 0.0 {
        let g = (before / after).clamp(0.1, 6.0);
        out.frames.iter_mut().for_each(|f| *f = f.map(|v| v * g));
    }
    out
}

/// How a voice in front is made ready, as a studio does it.
pub struct Lead {
    pub name: &'static str,
    pub about: &'static str,
    /// Low cut, gate, warmth, presence, and how hard it is held in place.
    pub desk: [f32; 5],
    /// How much an s is held down, 0 to 1.
    pub hiss: f32,
    pub tune: bool,
    pub effects: &'static str,
}

const fn l(name: &'static str, desk: [f32; 5], hiss: f32, tune: bool, effects: &'static str, about: &'static str) -> Lead {
    Lead { name, about, desk, hiss, tune, effects }
}

pub const LEADS: [Lead; 12] = [
    l("AS RECORDED", [0.0; 5], 0.0, false, "", "Nothing at all is done to it."),
    l("CLEAN", [80.0, 0.3, 0.0, 2.0, 0.35], 0.4, false, "", "Tidied up, and otherwise you."),
    l("IN YOUR FACE", [95.0, 0.5, 1.5, 4.5, 0.75], 0.6, false, "DIRT 0.5", "Loud, close and steady. The modern rap voice."),
    l("BOOM BAP", [110.0, 0.4, 2.0, 3.0, 0.6], 0.4, false, "DIRT 1, TAPE 1, ROOM 0.5", "Warm, a little dirty, as from a sampler in 1994."),
    l("DARK", [70.0, 0.4, 4.0, -1.0, 0.7], 0.7, false, "DIRT 0.5, ROOM 0.5", "Low and near, with the lights off."),
    l("GRIT", [120.0, 0.5, 1.0, 5.0, 0.9], 0.5, false, "DIRT 2.5", "It tears at the edges."),
    l("TUNED", [100.0, 0.5, 0.0, 4.0, 0.7], 0.6, true, "ECHO 0.5, HALL 0.7", "Locked on to the key. Melodic rap."),
    l("DREAMY", [120.0, 0.3, 0.0, 3.0, 0.6], 0.6, true, "CHORUS 1.5, ECHO 1.5, HALL 2", "Tuned, wide and far up in the clouds."),
    l("RADIO HOST", [70.0, 0.6, 4.5, 3.0, 0.9], 0.6, false, "", "Deep, smooth, five in the morning."),
    l("LO-FI", [180.0, 0.3, 2.0, 0.0, 0.6], 0.2, false, "CRUSH 1, TAPE 3, RADIO 2", "From an old tape somebody found."),
    l("LIVE ON STAGE", [120.0, 0.3, 0.0, 4.0, 0.7], 0.4, false, "DIRT 0.5, ECHO 1, HALL 1.5", "A microphone, a big room, people."),
    l("CONFESSION", [60.0, 0.1, 2.5, 3.5, 0.8], 0.8, false, "", "Every breath is heard. As if to one person."),
];

/// The voice in front.
pub fn lead(voice: &Clip, line: &Line, how: &Lead, key: Key, beat: f32) -> Clip {
    if how.desk == [0.0; 5] && !how.tune {
        return voice.clone();
    }
    let mut x = mono(&voice.frames);
    if how.tune {
        x = sing(&x, line, 1.0, |_, f| {
            let m = midi(f);
            hz(m + (key.near(m, 0) - m) * 0.92)
        });
    }
    hush_hiss(&mut x, how.hiss);
    let mut out = Clip { frames: x.iter().map(|v| [*v; 2]).collect() };
    // Every voice comes in as loud as any other, so that the settings mean the same for all.
    let strong = fx::strong(&out.frames).max(1e-5);
    out.frames.iter_mut().for_each(|f| *f = f.map(|v| v * 0.12 / strong));
    let [low_cut, gate, warmth, presence, squeeze] = how.desk;
    let n = out.frames.len();
    out.voice(0..n, &crate::audio::Voice { low_cut, gate, warmth, presence, squeeze, ..Default::default() });
    let rack = fx::read(how.effects).unwrap_or_default();
    if how.effects.contains("HALL") || how.effects.contains("ECHO") {
        out.frames.resize(n + RATE as usize * 3, [0.0; 2]);
    }
    fx::run(&mut out.frames, &rack, beat * 0.75);
    let g = 0.16 / fx::strong(&out.frames).max(1e-5);
    out.frames.iter_mut().for_each(|f| *f = f.map(|v| (v * g).tanh_soft()));
    out
}

trait Soft {
    fn tanh_soft(self) -> f32;
}

impl Soft for f32 {
    /// As it is, up to where it would be too loud.
    fn tanh_soft(self) -> f32 {
        if self.abs() < 0.7 { self } else { self.signum() * (0.7 + 0.28 * ((self.abs() - 0.7) / 0.28).tanh()) }
    }
}

/// Holds an s down while it lasts.
fn hush_hiss(x: &mut [f32], much: f32) {
    if much <= 0.0 {
        return;
    }
    let (mut low, mut s, mut all) = (0f32, 0f32, 0f32);
    let k = fx::pole(5200.0);
    for v in x {
        low += (*v - low) * k;
        let high = *v - low;
        s += (high.abs() - s) * 0.004;
        all += (v.abs() - all) * 0.0008;
        let over = (s / (all * 0.45).max(1e-5)).max(1.0);
        *v = low + high * over.powf(-1.2 * much);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A throat: pulses at a pitch through two resonances, three lines with pauses between.
    fn voice(f: f32) -> Clip {
        let n = RATE as usize * 4;
        let (mut a, mut b) = (Band::new(700.0, 6.0), Band::new(1200.0, 8.0));
        let mut t = 0f32;
        let frames = (0..n)
            .map(|i| {
                t += f / R;
                let p = if t >= 1.0 {
                    t -= 1.0;
                    1.0
                } else {
                    0.0
                };
                let on = i % (RATE as usize * 4 / 3) < RATE as usize;
                let y = a.run(p) + b.run(p) * 0.7;
                [if on { y * 4.0 } else { 0.0 }; 2]
            })
            .collect();
        Clip { frames }
    }

    fn middle(l: &Line) -> f32 {
        let mut p: Vec<f32> = l.0.iter().copied().filter(|p| *p > 0.0).collect();
        p.sort_by(f32::total_cmp);
        p[p.len() / 2]
    }

    #[test]
    fn a_voice_is_found_and_moved() {
        for f in [92.0, 140.0, 231.0] {
            let v = voice(f);
            let x = mono(&v.frames);
            let line = pitch(&x);
            assert!((middle(&line) / f - 1.0).abs() < 0.01, "{f}: {}", middle(&line));
            assert_eq!(phrases(&x).len(), 3);
            for h in [-7.0f32, 5.0, 12.0] {
                let y = sing(&x, &line, 1.0, |_, f| f * 2f32.powf(h / 12.0));
                if f * 2f32.powf(h / 12.0) < 66.0 {
                    // Lower than anybody is looked for.
                    continue;
                }
                let got = middle(&pitch(&y));
                let want = f * 2f32.powf(h / 12.0);
                assert!((got / want - 1.0).abs() < 0.03, "{f} by {h}: {got} not {want}");
                let (a, b) = (x.iter().map(|v| v * v).sum::<f32>(), y.iter().map(|v| v * v).sum::<f32>());
                assert!((0.25..4.0).contains(&(b / a)), "{f} by {h}: {}", b / a);
            }
        }
    }

    #[test]
    fn notes_of_a_key() {
        let c = Key { note: 0, minor: false };
        assert_eq!((c.near(61.2, 0), c.near(60.4, 2), c.near(60.0, -7)), (62.0, 64.0, 48.0));
        let a = Key { note: 9, minor: true };
        assert_eq!((a.near(68.6, 0), a.near(69.0, 2), a.near(57.0, 7)), (69.0, 72.0, 69.0));
    }

    #[test]
    fn the_key_of_a_beat_is_found() {
        // D minor: its three chords.
        let chord = |i: usize| [[50, 57, 62, 65], [55, 58, 62, 67], [57, 61, 64, 69]][i / RATE as usize % 3];
        let one = |i: usize| chord(i).iter().map(|m| (i as f32 / R * hz(*m as f32) * TAU).sin()).sum::<f32>() * 0.1;
        let x: Vec<f32> = (0..RATE as usize * 9).map(one).collect();
        assert_eq!(key_of(&x), Key { note: 2, minor: true });
        key_of(&[]);
    }

    #[test]
    fn every_chorus_and_every_lead_sounds() {
        let v = voice(120.0);
        let v = v.slice(0..RATE as usize * 2);
        let line = pitch(&mono(&v.frames));
        std::thread::scope(|s| {
            for all in CHORUSES.chunks(14) {
                let (v, line) = (&v, &line);
                s.spawn(move || {
                    for c in all {
                        assert!(fx::read(c.effects).is_ok() && c.group < GROUPS.len(), "{}", c.name);
                        let y = chorus(v, line, c, Key::default(), 0.5);
                        let loud = fx::strong(&y.frames);
                        assert!((0.0005..0.9).contains(&loud), "{} is {loud}", c.name);
                        assert!(y.frames.iter().flatten().all(|v| v.is_finite() && v.abs() < 4.0), "{}", c.name);
                    }
                });
            }
        });
        for l in &LEADS {
            assert!(fx::read(l.effects).is_ok(), "{}", l.name);
            let y = lead(&v, &line, l, Key::default(), 0.5);
            assert!(y.frames.len() >= v.frames.len() && y.frames.iter().flatten().all(|v| v.abs() <= 1.0), "{}", l.name);
        }
        let mut names: Vec<_> = CHORUSES.iter().map(|c| c.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), CHORUSES.len());
    }

    #[test]
    fn the_crew_only_says_the_ends() {
        let v = voice(120.0);
        let line = pitch(&mono(&v.frames));
        let ch = CHORUSES.iter().find(|c| c.name == "LINE ENDS").unwrap();
        let y = chorus(&v, &line, ch, Key::default(), 0.5);
        let loud = |a: f32, b: f32| y.frames[(a * R) as usize..(b * R) as usize].iter().map(|f| f[0].abs()).fold(0f32, f32::max);
        assert!(loud(0.0, 0.05) < 1e-3 && loud(0.8, 0.98) > 0.01);
        // Nothing at all, and only silence, are no trouble either.
        for n in [0, 100, 48_000] {
            let s = Clip { frames: vec![[0.0; 2]; n] };
            let l = pitch(&mono(&s.frames));
            for c in &CHORUSES[..14] {
                chorus(&s, &l, c, Key::default(), 0.5);
            }
            lead(&s, &l, &LEADS[2], Key::default(), 0.5);
        }
    }

    /// `VOICE=take.wav OUT=/a/folder cargo test --release hear_them -- --ignored`
    #[test]
    #[ignore = "needs a voice"]
    fn hear_them() {
        let (Some(v), Some(out)) = (std::env::var_os("VOICE"), std::env::var_os("OUT")) else { return };
        let v = Clip::load(v.as_ref()).unwrap();
        let line = pitch(&mono(&v.frames));
        let out = std::path::PathBuf::from(out);
        for c in CHORUSES {
            let t = std::time::Instant::now();
            let y = chorus(&v, &line, c, Key { note: 9, minor: true }, 0.6);
            println!("{:<22} {:.2}s loud {:.3}", c.name, t.elapsed().as_secs_f32(), fx::strong(&y.frames));
            y.save(&out.join(format!("{}.wav", c.name))).unwrap();
        }
        for l in &LEADS {
            lead(&v, &line, l, Key { note: 9, minor: true }, 0.6).save(&out.join(format!("lead {}.wav", l.name))).unwrap();
        }
    }
}
