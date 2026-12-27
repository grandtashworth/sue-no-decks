//! Which notes are played, heard by Basic Pitch (Spotify, Apache-2.0), which is small enough
//! to be part of the program.

use crate::{Any, beat::jumps};
use decks_score::{Kind, Note, Part};
use ort::{environment::Environment, session::Session, value::TensorRef};

pub const RATE: u32 = 22_050;
const MODEL: &[u8] = include_bytes!("../../../assets/models/basic-pitch.onnx");
const WINDOW: usize = 43_844;
const HOP: usize = 256;
/// The first and last frames of a window are guesses, so windows overlap and those are dropped.
const EDGE: usize = 15;
const KEEP: usize = 142;
const KEYS: usize = 88;
const LOWEST: u8 = 21;

pub struct Ear(Session);

impl Ear {
    pub fn new(env: &Environment) -> Any<Ear> {
        Ok(Ear(Session::builder(env)?.with_intra_threads(2)?.commit_from_memory(MODEL)?))
    }

    pub fn notes(&mut self, sound: &[f32], kind: Kind, mut done: impl FnMut(f32)) -> Any<Vec<Note>> {
        // Quiet parts are brought up, as the model expects a recording at a normal level.
        let peak = sound.iter().fold(0f32, |m, v| m.max(v.abs())).max(1e-4);
        let (mut frames, mut onsets) = (Vec::new(), Vec::new());
        let total = sound.len() / HOP + 1;
        let count = total.div_ceil(KEEP);
        for w in 0..count {
            let input: Vec<f32> = (0..WINDOW)
                .map(|i| (w * KEEP * HOP + i).checked_sub(EDGE * HOP).and_then(|i| sound.get(i)).map_or(0.0, |v| v / peak * 0.9))
                .collect();
            let out = self.0.run(ort::inputs![TensorRef::from_array_view(([1usize, WINDOW, 1], input.as_slice()))?])?;
            let part = |name: &str| -> Any<Vec<f32>> {
                let (_, y) = out.get(name).ok_or("the model has changed")?.try_extract_tensor::<f32>()?;
                Ok(y[EDGE * KEYS..(EDGE + KEEP) * KEYS].to_vec())
            };
            frames.extend(part("StatefulPartitionedCall:1")?);
            onsets.extend(part("StatefulPartitionedCall:2")?);
            if w % 8 == 0 {
                done(w as f32 / count as f32);
            }
        }
        let (low, high) = match kind {
            Kind::Bass => (23, 67),
            Kind::Guitar => (35, 88),
            Kind::Voice => (40, 84),
            _ => (28, 100),
        };
        let mut notes = decode(&frames, &onsets, low, high);
        notes.retain(|n| n.loud > 0.35);
        on_the_attack(&mut notes, sound);
        if matches!(kind, Kind::Bass | Kind::Guitar) {
            notes = crate::strokes::strike(notes, sound, RATE, kind);
        }
        if kind.single() {
            notes = one_at_a_time(notes);
        } else {
            notes = without_echoes(notes);
        }
        Ok(notes)
    }
}

const FLOOR: f32 = 0.3;
const STRIKE: f32 = 0.5;
/// About an eighth of a second: how long a note may dip before it has ended, and how long it
/// must last to be one.
const GAP: usize = 11;

fn decode(frames: &[f32], onsets: &[f32], low: u8, high: u8) -> Vec<Note> {
    let n = frames.len() / KEYS;
    let keys = usize::from(low - LOWEST)..usize::from(high - LOWEST).min(KEYS - 1) + 1;
    let at = |t: usize, k: usize| t * KEYS + k;
    // A sudden rise counts as a strike too, even where the model didn't call it one. Not where
    // two windows meet, though: there the level steps by itself.
    let rise = |t: usize, k: usize| {
        if t % KEEP < 2 { 0.0 } else { (frames[at(t, k)] - frames[at(t - 1, k)]).min(frames[at(t, k)] - frames[at(t - 2, k)]).max(0.0) }
    };
    let (mut top, mut steep) = (0f32, 1e-6f32);
    for t in 0..n {
        for k in keys.clone() {
            top = top.max(onsets[at(t, k)]);
            steep = steep.max(rise(t, k));
        }
    }
    let strike = |t: usize, k: usize| onsets[at(t, k)].max(rise(t, k) / steep * top);
    let mut left = frames.to_vec();
    let mut notes = Vec::new();
    let mut add = |a: usize, b: usize, k: usize| {
        let time = |f: usize| (f * HOP) as f32 / RATE as f32;
        let loud = (a..b).map(|t| frames[at(t, k)]).sum::<f32>() / (b - a) as f32;
        notes.push(Note { start: time(a), end: time(b), pitch: k as u8 + LOWEST, loud });
    };
    let end = |left: &[f32], from: usize, k: usize| {
        let (mut i, mut quiet) = (from + 1, 0);
        while i < n - 1 && quiet < GAP {
            quiet = if left[at(i, k)] < FLOOR { quiet + 1 } else { 0 };
            i += 1;
        }
        i - quiet
    };
    let clear = |left: &mut [f32], r: std::ops::Range<usize>, k: usize| {
        for t in r {
            for k in k.saturating_sub(1)..(k + 2).min(KEYS) {
                left[at(t, k)] = 0.0;
            }
        }
    };
    // Backwards, so a note struck again ends where the next strike begins.
    for t in (1..n.saturating_sub(1)).rev() {
        for k in keys.clone() {
            let s = strike(t, k);
            if s < STRIKE || s <= strike(t - 1, k) || s <= strike(t + 1, k) {
                continue;
            }
            let e = end(&left, t, k);
            if e - t > GAP {
                clear(&mut left, t..e, k);
                add(t, e, k);
            }
        }
    }
    // What still sounds but was never struck: slides and soft entries.
    for k in keys {
        let mut t = 0;
        while t < n {
            if left[at(t, k)] <= FLOOR * 1.2 {
                t += 1;
                continue;
            }
            let e = end(&left, t, k).max(t + 1);
            if e - t > GAP {
                add(t, e, k);
            }
            clear(&mut left, t..e, k);
            t = e;
        }
    }
    notes.sort_by(|a, b| a.start.total_cmp(&b.start));
    notes
}

/// For a singer or a bass: where two notes overlap, the stronger one wins.
fn one_at_a_time(mut notes: Vec<Note>) -> Vec<Note> {
    notes.sort_by(|a, b| (b.loud * (b.end - b.start).min(1.0)).total_cmp(&(a.loud * (a.end - a.start).min(1.0))));
    let mut kept: Vec<Note> = Vec::new();
    for mut n in notes {
        for k in &kept {
            if n.start < k.end && n.end > k.start {
                // Keep the end that sticks out further.
                if k.start - n.start > n.end - k.end { n.end = k.start } else { n.start = k.end }
            }
        }
        if n.end - n.start > 0.08 && !kept.iter().any(|k| n.start < k.end - 0.001 && n.end > k.start + 0.001) {
            kept.push(n);
        }
    }
    kept.sort_by(|a, b| a.start.total_cmp(&b.start));
    kept
}

/// The model is sure of a note a little after it begins, most of all a low one. The sound
/// itself shows when it was struck.
fn on_the_attack(notes: &mut [Note], sound: &[f32]) {
    let jump = &jumps(sound, RATE, 512, 128, &[(40.0, 6000.0)], 30.0)[0];
    let time = |i: usize| (i * 128) as f32 / RATE as f32;
    let usual = jump.iter().sum::<f32>() / jump.len().max(1) as f32;
    let attacks: Vec<(f32, f32)> = (1..jump.len().saturating_sub(1))
        .filter(|i| jump[*i] > jump[i - 1] && jump[*i] >= jump[i + 1] && jump[*i] > usual * 3.0)
        .map(|i| (time(i), jump[i]))
        .collect();
    for n in notes {
        let from = attacks.partition_point(|a| a.0 < n.start - 0.12);
        let near = attacks[from..].iter().take_while(|a| a.0 < n.start + 0.05);
        if let Some(a) = near.max_by(|a, b| a.1.total_cmp(&b.1)) {
            n.start = a.0.min(n.end - 0.05);
        }
    }
}

/// Splitting is not perfect, so a loud note can be heard faintly in another part as well.
/// It belongs to the part it is clearest in.
pub fn one_owner(parts: &mut [Part]) {
    let all: Vec<(usize, Note)> =
        parts.iter().enumerate().filter(|(_, p)| p.kind != Kind::Drums).flat_map(|(i, p)| p.notes.iter().map(move |n| (i, *n))).collect();
    for (i, p) in parts.iter_mut().enumerate().filter(|(_, p)| p.kind != Kind::Drums) {
        p.notes.retain(|n| {
            !all.iter().any(|(j, m)| *j != i && m.pitch == n.pitch && m.start < n.start + 0.07 && m.end > n.start + 0.03 && n.loud < m.loud * 0.9)
        });
    }
}

/// A string rings an octave and a twelfth higher too. Those are heard as faint extra notes.
fn without_echoes(notes: Vec<Note>) -> Vec<Note> {
    let echo = |n: &Note| {
        notes
            .iter()
            .any(|m| matches!(n.pitch.checked_sub(m.pitch), Some(12 | 19 | 24 | 28)) && (m.start - n.start).abs() < 0.1 && n.loud < m.loud * 0.7)
    };
    notes.iter().filter(|n| !echo(n)).copied().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plucked string: a tone with its overtones, dying away.
    fn pluck(out: &mut [f32], at: f32, long: f32, pitch: u8) {
        let hz = 440.0 * 2f32.powf((f32::from(pitch) - 69.0) / 12.0);
        let from = (at * RATE as f32) as usize;
        for i in 0..(long * RATE as f32) as usize {
            let t = i as f32 / RATE as f32;
            let v: f32 = (1..6).map(|h| (std::f32::consts::TAU * hz * h as f32 * t).sin() / (h * h) as f32).sum();
            out[from + i] += v * 0.3 * (-2.5 * t).exp() * (t * 200.0).min(1.0);
        }
    }

    #[test]
    fn a_tune_is_written_down_right() {
        let tune = [(0.5, 52), (1.0, 55), (1.5, 59), (2.0, 64), (2.5, 59), (3.0, 57)];
        let mut sound = vec![0f32; RATE as usize * 4];
        for (at, p) in tune {
            pluck(&mut sound, at, 0.48, p);
        }
        let env = ort::init().with_telemetry(false).build().unwrap();
        let got = Ear::new(&env).unwrap().notes(&sound, Kind::Guitar, |_| {}).unwrap();
        assert_eq!(got.iter().map(|n| n.pitch).collect::<Vec<_>>(), tune.map(|t| t.1), "{got:?}");
        for (g, (at, _)) in got.iter().zip(tune) {
            assert!((g.start - at).abs() < 0.04, "{} should start at {at}", g.start);
        }
    }

    #[test]
    fn a_chord_is_heard_whole_and_a_singer_has_one_voice() {
        let mut sound = vec![0f32; RATE as usize * 3];
        for p in [45, 52, 57, 60] {
            pluck(&mut sound, 0.5, 1.5, p);
        }
        let env = ort::init().with_telemetry(false).build().unwrap();
        let mut ear = Ear::new(&env).unwrap();
        let all = ear.notes(&sound, Kind::Guitar, |_| {}).unwrap();
        let mut got: Vec<u8> = all.iter().map(|n| n.pitch).collect();
        got.sort_unstable();
        assert_eq!(got, [45, 52, 57, 60], "{all:?}");
        let one = ear.notes(&sound, Kind::Voice, |_| {}).unwrap();
        assert!(one.windows(2).all(|w| w[0].end <= w[1].start + 0.001), "{one:?}");
    }
}
