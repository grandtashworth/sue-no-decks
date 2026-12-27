//! Listens to the song's own track to know what its notes really do. Whoever writes notes down hears
//! well where they begin and badly where they end: a chord that is held comes out as ten short ones.
//! The track itself knows better.

use crate::audio::{Frame, RATE};
use decks_score::Note;
use rustfft::{FftPlanner, num_complex::Complex};
use std::f32::consts::TAU;

/// Frames between two looks at how loud it is, and at which tones are in it.
const FINE: usize = RATE as usize / 200;
const LONG: usize = 1024;
const SIZE: usize = 8192;
/// Up to about 3 kHz.
const BINS: usize = 512;
/// A string that is struck jumps up by at least so many dB over all pitches. In a held note
/// through an amplifier the jumps stay below 12.
const STRUCK: f32 = 14.0;

pub struct Heard {
    /// How far the sound jumps up at each moment, in dB.
    jumps: Vec<f32>,
    level: Vec<f32>,
    tones: Vec<Vec<f32>>,
}

fn looks(x: &[f32], size: usize, hop: usize, mut each: impl FnMut(&[Complex<f32>])) {
    let fft = FftPlanner::new().plan_fft_forward(size);
    let shape: Vec<f32> = (0..size).map(|i| 0.5 - 0.5 * (TAU * i as f32 / size as f32).cos()).collect();
    let mut b = vec![Complex::default(); size];
    for t in 0..x.len() / hop + 1 {
        for (i, b) in b.iter_mut().enumerate() {
            let v = (t * hop + i).checked_sub(size / 2).and_then(|i| x.get(i)).copied().unwrap_or(0.0);
            *b = Complex::new(v * shape[i], 0.0);
        }
        fft.process(&mut b);
        each(&b[..size / 2]);
    }
}

impl Heard {
    pub fn new(track: &[Frame]) -> Heard {
        let x: Vec<f32> = track.iter().map(|f| (f[0] + f[1]) * 0.5).collect();
        let mut bands: Vec<[f32; 4]> = Vec::with_capacity(x.len() / FINE + 1);
        let bin = |hz: f32| (hz * 1024.0 / RATE as f32) as usize;
        let edges = [1, bin(250.0), bin(900.0), bin(2500.0), bin(8000.0)];
        looks(&x, 1024, FINE, |b| {
            bands.push(std::array::from_fn(|k| 10.0 * (b[edges[k]..edges[k + 1]].iter().map(|c| c.norm_sqr()).sum::<f32>() + 1e-7).log10()));
        });
        // What is far below the loud places is silence, however far.
        for k in 0..4 {
            let mut all: Vec<f32> = bands.iter().map(|b| b[k]).collect();
            all.sort_by(f32::total_cmp);
            let floor = all[all.len() * 19 / 20] - 45.0;
            bands.iter_mut().for_each(|b| b[k] = b[k].max(floor));
        }
        let jumps = (0..bands.len())
            .map(|i| {
                let mut up: [f32; 4] = std::array::from_fn(|k| {
                    let top = bands[i..(i + 8).min(bands.len())].iter().map(|b| b[k]).fold(f32::MIN, f32::max);
                    top - bands[i.saturating_sub(12)..=i].iter().map(|b| b[k]).fold(f32::MAX, f32::min)
                });
                up.sort_by(f32::total_cmp);
                (up[1] + up[2] + up[3]) / 3.0
            })
            .collect();
        let level = bands.iter().map(|b| b[0].max(b[1])).collect();
        let mut tones = Vec::with_capacity(x.len() / LONG + 1);
        looks(&x, SIZE, LONG, |b| tones.push(b[..BINS].iter().map(|c| c.norm()).collect()));
        Heard { jumps, level, tones }
    }

    /// Only what is needed to say how strong notes are.
    pub fn tones_of(track: &[Frame]) -> Heard {
        let x: Vec<f32> = track.iter().map(|f| (f[0] + f[1]) * 0.5).collect();
        let mut tones = Vec::with_capacity(x.len() / LONG + 1);
        looks(&x, SIZE, LONG, |b| tones.push(b[..BINS].iter().map(|c| c.norm()).collect()));
        Heard { jumps: vec![], level: vec![], tones }
    }

    fn jump(&self, t: f32) -> f32 {
        let i = |t: f32| ((t.max(0.0) * 200.0) as usize).min(self.jumps.len());
        self.jumps[i(t - 0.05)..i(t + 0.05)].iter().copied().fold(0.0, f32::max)
    }

    pub fn struck(&self, t: f32) -> bool {
        self.jump(t) >= STRUCK
    }

    fn near(&self, k: usize, hz: f32) -> f32 {
        let at = hz * SIZE as f32 / RATE as f32;
        let wide = (at * 0.02).max(1.0);
        let row = &self.tones[k.min(self.tones.len() - 1)];
        row.get((at - wide).round() as usize..=((at + wide).round() as usize).min(BINS - 1)).unwrap_or(&[]).iter().copied().fold(0.0, f32::max)
    }

    /// How strong a note is at a moment: its first four overtones.
    fn tone(&self, k: usize, pitch: u8) -> f32 {
        let hz = hz(pitch);
        (1..5).map(|h| self.near(k, hz * h as f32).powi(2)).sum::<f32>().sqrt()
    }

    fn low(&self, k: usize, pitch: u8) -> f32 {
        self.near(k, hz(pitch)).hypot(self.near(k, hz(pitch) * 2.0))
    }

    /// When a note that begins at `from` stops, `most` at the latest.
    fn until(&self, pitch: u8, from: f32, most: f32) -> f32 {
        let k = |t: f32| (t * RATE as f32 / LONG as f32) as usize;
        let l = |t: f32| self.level.get((t.max(0.0) * 200.0) as usize).copied().unwrap_or(-99.0);
        let first = |f: &dyn Fn(f32) -> f32| (1..12).map(|i| f(from + i as f32 * 0.02)).fold(f32::MIN, f32::max);
        let (tone, loud) = (first(&|t| self.tone(k(t), pitch)), first(&l));
        let (mut t, mut gone) = (from + 0.06, 0.0);
        while t < most {
            if self.tone(k(t), pitch) > tone * 0.2 && l(t) > loud - 18.0 {
                gone = 0.0;
            } else {
                gone += 0.01;
                // The wobble of an amplifier isn't an end.
                if gone > 0.045 {
                    return t - gone;
                }
            }
            t += 0.01;
        }
        most
    }

    /// Where a hand lets go before the next stroke.
    fn gap(&self, from: f32, next: f32) -> f32 {
        let l = |t: f32| self.level.get((t.max(0.0) * 200.0) as usize).copied().unwrap_or(-99.0);
        let loud = (1..12).map(|i| l(from + i as f32 * 0.02)).fold(f32::MIN, f32::max);
        let mut t = next - 0.01;
        // Back over the start of the next stroke, and then over the silence.
        while t > next - 0.05 && l(t) > loud - 12.0 {
            t -= 0.005;
        }
        while t > from + 0.07 && t > next - 0.25 && l(t) < loud - 7.0 {
            t -= 0.005;
        }
        t
    }

    /// How strong these notes are on this track, in the middle of what is usual. None if there are few.
    /// Only by the lowest two tones: higher up is where the others play.
    pub fn strength<'a>(&self, notes: impl Iterator<Item = &'a Note>) -> Option<f32> {
        let mut all: Vec<f32> =
            notes.map(|n| self.low((((n.start + 0.05) + (n.end - n.start).min(0.5) * 0.3) * RATE as f32 / LONG as f32) as usize, n.pitch)).collect();
        all.sort_by(f32::total_cmp);
        (all.len() > 2).then(|| all[all.len() / 2])
    }

    /// Whether the fifth above sounds as well. Half of one and a half times a tone isn't in the tone
    /// itself, however dirty it is.
    fn fifth(&self, n: &Note) -> bool {
        let k = |t: f32| (t * RATE as f32 / LONG as f32) as usize;
        let span = k(n.start + 0.06)..k((n.end - 0.03).max(n.start + 0.09)) + 1;
        let (mut fifth, mut own, mut around) = (0f32, 0f32, 0f32);
        for k in span {
            let f = hz(n.pitch);
            fifth += self.near(k, f * 1.5) + self.near(k, f * 4.5);
            own += self.near(k, f) + self.near(k, f * 4.0);
            around += self.near(k, f * 1.27) + self.near(k, f * 1.75) + self.near(k, f * 4.25) + self.near(k, f * 4.75);
        }
        fifth > own * 0.2 && fifth > around * 0.5 * 1.35
    }
}

fn hz(pitch: u8) -> f32 {
    440.0 * 2f32.powf((f32::from(pitch) - 69.0) / 12.0)
}

/// What is played, put right by what is heard. `line` is one note at a time, as on a bass. `rings` is
/// how many seconds a single stroke can fill: none for a muted string, any number for a bow or an organ.
pub fn mend(notes: &[Note], heard: &Heard, line: bool, rings: f32) -> Vec<Note> {
    let mut notes = notes.to_vec();
    // Only for a stroke that comes after a real silence.
    let breath = |n: &Note, next: f32, end: f32| {
        if line && next - end < 0.1 && heard.jump(next) > STRUCK * 1.4 { heard.gap(n.start, next).min(end) } else { end }
    };
    notes.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut out: Vec<Note> = Vec::with_capacity(notes.len());
    // Where the last piece of each note begins. It sounded until then at least, whatever its tones did on the way.
    let mut last: Vec<f32> = Vec::with_capacity(notes.len());
    for n in notes {
        if rings > 0.0 && !heard.struck(n.start) {
            // The same note again without a stroke: it was never let go.
            // Unless it is fading by now: then half a stroke is enough, and in the end any piece of it.
            let again = |p: &Note| {
                let old = n.start - p.start;
                old > rings && heard.jump(n.start) > STRUCK - 3.0 || old > rings * 3.0
            };
            let same = |i: &usize| out[*i].pitch == n.pitch && n.start - out[*i].end < 0.12;
            if let Some(i) = (0..out.len()).rev().take(8).find(same).filter(|i| !again(&out[*i])) {
                (out[i].end, out[i].loud) = (n.end.max(out[i].end), out[i].loud.max(n.loud));
                last[i] = n.start;
                continue;
            }
            // Too short to be a note, and next to the one that sounds.
            if let Some(p) = out.last_mut().filter(|p| line && n.end - n.start < 0.09 && p.pitch.abs_diff(n.pitch) < 3 && n.start - p.end < 0.05) {
                p.end = n.end;
                continue;
            }
        }
        out.push(n);
        last.push(n.start);
    }
    for i in 0..out.len() {
        let n = out[i];
        let next = out[i + 1..].iter().find(|o| o.start > n.start + 0.03 && (line || o.pitch == n.pitch)).map_or(f32::MAX, |o| o.start);
        let end = heard.until(n.pitch, last[i], next.min(n.start + 12.0));
        let end = breath(&n, next, end);
        // In a full track another tone can hide this one, so a chord's note doesn't get much shorter.
        out[i].end = if line { end } else { end.max(n.start + (n.end - n.start) * 0.6) }.max(n.start + 0.06);
    }
    out
}

/// Guitarists mostly play the fifth and the octave along, and the score has only the lowest string.
pub fn power(notes: &[Note], heard: &Heard) -> Vec<Note> {
    let mut out = Vec::with_capacity(notes.len() * 2);
    for n in notes {
        out.push(*n);
        let alone = !notes.iter().any(|o| o.pitch != n.pitch && (o.start - n.start).abs() < 0.03);
        if alone && n.pitch < 60 && heard.fifth(n) {
            out.extend([7, 12].map(|up| Note { pitch: n.pitch + up, loud: n.loud * 0.9, ..*n }));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Strings through an amplifier: from when, until when, and which keys.
    fn track(all: &[(f32, f32, &[u8])]) -> Vec<Frame> {
        let mut out = vec![[0f32; 2]; RATE as usize * 5];
        for (from, to, keys) in all {
            let (first, last) = ((from * RATE as f32) as usize, (to * RATE as f32) as usize);
            for (i, f) in out.iter_mut().enumerate().take(last).skip(first) {
                let t = i as f32 / RATE as f32;
                let x: f32 = keys.iter().map(|k| (TAU * (hz(*k) * t).fract()).sin()).sum();
                let e = ((t - from) / 0.003).min(1.0) * ((to - t) / 0.02).min(1.0);
                *f = [(x * 4.0).tanh() * 0.3 * e; 2];
            }
        }
        out
    }

    fn note(start: f32, end: f32, pitch: u8) -> Note {
        Note { start, end, pitch, loud: 0.7 }
    }

    #[test]
    fn a_held_chord_that_was_heard_as_many_is_one_again() {
        let h = Heard::new(&track(&[(0.5, 2.5, &[40]), (3.0, 3.4, &[40]), (3.5, 4.0, &[40])]));
        let cut: Vec<Note> =
            (0..12).map(|i| note(0.5 + i as f32 * 0.15, 0.62 + i as f32 * 0.15, 40)).chain([note(3.0, 3.1, 40), note(3.5, 3.6, 40)]).collect();
        let m = mend(&cut, &h, true, 1.2);
        assert_eq!(m.len(), 3, "{m:?}");
        for (n, end) in m.iter().zip([2.5, 3.4, 4.0]) {
            assert!((n.end - end).abs() < 0.12, "{n:?} should end at {end}");
        }
    }

    #[test]
    fn a_note_that_was_written_too_long_ends_where_it_ends() {
        let h = Heard::new(&track(&[(1.0, 1.2, &[45])]));
        let m = mend(&[note(1.0, 2.0, 45)], &h, true, 1.2);
        assert!(m[0].end < 1.35, "{m:?}");
    }

    /// The same track with a dip in it, without a click.
    fn dip(mut track: Vec<Frame>, from: f32, to: f32, by: f32) -> Vec<Frame> {
        let at = |t: f32| (t * RATE as f32) as usize;
        let (first, long) = (at(from), at(to) - at(from));
        for (i, f) in track[first..first + long].iter_mut().enumerate() {
            let way = (i as f32 / long as f32 * TAU * 0.5).sin().powi(2);
            *f = f.map(|x| x * (1.0 - (1.0 - by) * way));
        }
        track
    }

    #[test]
    fn a_held_chord_that_dips_on_the_way_goes_on_to_its_end() {
        let h = Heard::new(&dip(track(&[(0.5, 3.0, &[40])]), 1.15, 1.55, 0.02));
        let cut: Vec<Note> = [(0.5, 0.7), (0.7, 0.9), (0.9, 1.1), (1.1, 1.7), (1.7, 2.0), (2.0, 2.4)].map(|(a, z)| note(a, z, 40)).into();
        let m = mend(&cut, &h, true, f32::MAX);
        assert_eq!(m.len(), 1, "{m:?}");
        assert!((m[0].end - 3.0).abs() < 0.12, "{m:?}");
    }

    #[test]
    fn a_muted_string_is_struck_each_time_it_was_written() {
        let h = Heard::new(&track(&[(0.5, 2.5, &[40])]));
        let cut: Vec<Note> = (0..12).map(|i| note(0.5 + i as f32 * 0.15, 0.62 + i as f32 * 0.15, 40)).collect();
        assert_eq!(mend(&cut, &h, true, 0.0).len(), 12);
    }

    #[test]
    fn a_string_that_has_rung_long_enough_needs_only_half_a_stroke() {
        let h = Heard::new(&dip(track(&[(0.5, 4.0, &[40])]), 1.9, 2.05, 0.3));
        // Not enough for a stroke, and more than an amplifier wobbles.
        assert!((STRUCK - 3.0..STRUCK).contains(&h.jump(2.0)), "{}", h.jump(2.0));
        let cut = [note(0.5, 2.0, 40), note(2.0, 4.0, 40)];
        assert_eq!(mend(&cut, &h, true, f32::MAX).len(), 1);
        assert_eq!(mend(&cut, &h, true, 1.2).len(), 2);
        // Not even that much is heard at 3.4, but a string that only lasts so long would be silent by then.
        let cut = [note(0.5, 3.0, 40), note(3.0, 3.4, 40), note(3.4, 3.8, 40)];
        assert_eq!(mend(&cut, &h, true, 0.9).len(), 2);
        assert_eq!(mend(&cut, &h, true, 1.2).len(), 1);
    }

    #[test]
    fn a_power_chord_is_told_from_a_single_string() {
        let h = Heard::new(&track(&[(0.5, 1.5, &[38, 45, 50]), (2.0, 3.0, &[38])]));
        let p = power(&[note(0.5, 1.5, 38), note(2.0, 3.0, 38)], &h);
        assert_eq!(p.iter().map(|n| n.pitch).collect::<Vec<_>>(), [38, 45, 50, 38]);
    }
}
