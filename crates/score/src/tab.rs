//! Which string and fret to play each note on.

use crate::{Kind, Part, Written};

#[derive(Clone, Debug, PartialEq)]
pub struct Tuning {
    /// Open strings from the highest. Empty for drums.
    pub strings: Vec<u8>,
    pub frets: u8,
}

const GUITAR: [u8; 6] = [64, 59, 55, 50, 45, 40];

impl Tuning {
    /// The usual tuning, or the nearest one that reaches the lowest notes.
    pub fn of(part: &Part) -> Tuning {
        let mut low: Vec<u8> = part.notes.iter().map(|n| n.pitch).collect();
        low.sort_unstable();
        // A few stray notes below the instrument are mishearings, not a reason to retune.
        let low = low.get(low.len() / 50).copied().unwrap_or(60);
        let (strings, frets) = match part.kind {
            Kind::Drums => (vec![], 0),
            Kind::Bass if low >= 28 => (vec![43, 38, 33, 28], 24),
            Kind::Bass => (vec![43, 38, 33, 28, 23], 24),
            Kind::Guitar if low >= 40 => (GUITAR.into(), 22),
            Kind::Guitar if low >= 38 => (vec![64, 59, 55, 50, 45, 38], 22),
            Kind::Guitar => (vec![64, 59, 55, 50, 45, 40, 35], 22),
            Kind::Voice => (GUITAR.into(), 24),
            // Not a real instrument with strings, but tab programs want some: wide enough for ten fingers.
            Kind::Keys | Kind::Other => (vec![84, 76, 67, 58, 49, 40, 28], 24),
        };
        Tuning { strings, frets }
    }

    /// Give every note a string and fret, keeping the hand in one place as long as possible.
    /// A note out of reach is moved by octaves; one with no string left is dropped.
    pub fn finger<'a>(&self, all: impl Iterator<Item = &'a mut Vec<Written>>) {
        let mut hand = 3.0;
        for chord in all {
            if self.strings.is_empty() {
                for (i, n) in chord.iter_mut().enumerate() {
                    (n.string, n.fret) = (i as u8 + 1, n.pitch);
                }
                chord.truncate(6);
                continue;
            }
            let (low, high) = (self.strings[self.strings.len() - 1], self.strings[0] + self.frets);
            for n in chord.iter_mut() {
                while n.pitch < low {
                    n.pitch += 12;
                }
                while n.pitch > high {
                    n.pitch -= 12;
                }
            }
            chord.sort_by_key(|n| n.pitch);
            chord.dedup_by_key(|n| n.pitch);
            let shape = loop {
                let mut best = (f32::MAX, Vec::new());
                self.reach(chord, 0, hand, &mut Vec::new(), &mut best);
                if best.1.len() == chord.len() {
                    break best.1;
                }
                // Can't be held: the quietest note is the likeliest mistake.
                let quiet = (0..chord.len()).min_by(|a, b| chord[*a].loud.total_cmp(&chord[*b].loud)).unwrap_or(0);
                chord.remove(quiet);
            };
            for (n, (s, f)) in chord.iter_mut().zip(&shape) {
                (n.string, n.fret) = (*s as u8 + 1, *f);
            }
            let held: Vec<f32> = shape.iter().filter(|p| p.1 > 0).map(|p| f32::from(p.1)).collect();
            if let Some(m) = held.iter().copied().reduce(f32::min) {
                hand = m;
            }
        }
    }

    fn reach(&self, chord: &[Written], i: usize, hand: f32, so_far: &mut Vec<(usize, u8)>, best: &mut (f32, Vec<(usize, u8)>)) {
        let held = || so_far.iter().filter(|p| p.1 > 0).map(|p| p.1);
        let (low, high) = (held().min().unwrap_or(0), held().max().unwrap_or(0));
        if high - low > 4 {
            return;
        }
        if i == chord.len() {
            let at = if high == 0 { hand } else { f32::from(low) };
            // Moving the hand costs most, then stretching, then playing far up the neck.
            let cost = (at - hand).abs() + 0.6 * f32::from(high - low) + 0.15 * at;
            if cost < best.0 {
                *best = (cost, so_far.clone());
            }
            return;
        }
        for (s, open) in self.strings.iter().enumerate() {
            // Notes go up as strings do, so each takes a higher string than the one before.
            if so_far.last().is_some_and(|l| l.0 <= s) || chord[i].pitch < *open || chord[i].pitch - open > self.frets {
                continue;
            }
            so_far.push((s, chord[i].pitch - open));
            self.reach(chord, i + 1, hand, so_far, best);
            so_far.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(kind: Kind, chords: &[&[u8]]) -> (Tuning, Vec<Vec<(u8, u8)>>) {
        let w = |p: &u8| Written { pitch: *p, loud: 0.5, tied: false, on: false, string: 0, fret: 0 };
        let mut all: Vec<Vec<Written>> = chords.iter().map(|c| c.iter().map(w).collect()).collect();
        let notes = chords.iter().flat_map(|c| c.iter()).map(|p| crate::Note { start: 0.0, end: 1.0, pitch: *p, loud: 0.5 }).collect();
        let t = Tuning::of(&Part { name: String::new(), kind, notes });
        t.finger(all.iter_mut());
        (t, all.iter().map(|c| c.iter().map(|n| (n.string, n.fret)).collect()).collect())
    }

    #[test]
    fn chords_get_the_shapes_a_guitarist_knows() {
        // Open E minor, then A5.
        let (_, got) = play(Kind::Guitar, &[&[40, 47, 52, 55, 59, 64], &[45, 52, 57]]);
        assert_eq!(got[0], [(6, 0), (5, 2), (4, 2), (3, 0), (2, 0), (1, 0)]);
        assert_eq!(got[1], [(5, 0), (4, 2), (3, 2)]);
    }

    #[test]
    fn every_note_can_be_reached_and_no_string_is_used_twice() {
        let (t, got) = play(Kind::Guitar, &[&[40, 41, 42], &[30, 100], &[50, 54, 57, 60, 62, 66, 70]]);
        for chord in got {
            assert!(!chord.is_empty());
            let mut strings: Vec<u8> = chord.iter().map(|c| c.0).collect();
            strings.dedup();
            assert_eq!(strings.len(), chord.len());
            assert!(chord.iter().all(|c| c.1 <= t.frets));
        }
    }

    #[test]
    fn low_songs_get_low_tunings() {
        assert_eq!(play(Kind::Guitar, &[&[38, 45, 50]]).0.strings[5], 38);
        assert_eq!(play(Kind::Bass, &[&[24]]).0.strings.len(), 5);
    }
}
