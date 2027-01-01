//! A song played a stretch at a time, so that it can be heard long before all of it is there.
//! Every player is somebody by themselves, and several of them play at the same moment.

use crate::audio::{Clip, Frame, RATE};
use crate::pressure;
use crate::replay::{self, Player, Sheet};
use crate::touch::Way;
use crate::{Fault, fx, gm};
use decks_score::hands::{Did, Hands};
use decks_score::{Kind, Note, Part, Song};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

/// What a sound rings on after the last note.
const RING: f32 = 3.0;

struct Seat {
    sheet: Sheet,
    part: Part,
    /// How much this player's own sound is made louder. Settled the first time, and then it stays.
    gain: Option<f32>,
    /// How much louder this one is than the others.
    level: f32,
    /// What a tab says about every note, in the same order.
    did: Vec<Did>,
}

pub struct Players {
    seats: Vec<Seat>,
    root: PathBuf,
    /// Four beats, in seconds. Stretches begin on one of these, or the players would lose the beat.
    pub step: f32,
    /// In seconds, with what rings on.
    pub long: f32,
    loud: f32,
    credits: BTreeSet<String>,
}

impl Players {
    /// Who plays is settled by the whole song, so that every stretch has the same people.
    pub fn new(song: &Song, root: &Path, music: &str, how: Way) -> Result<Players, Fault> {
        fx::known(how.effects)?;
        let mut seats = vec![];
        for (i, p) in song.parts.iter().filter(|p| !p.notes.is_empty()).enumerate() {
            let mut p = p.clone();
            if p.kind == Kind::Voice {
                p.kind = Kind::Keys;
            }
            // Two guitars can have the same name, and each still plays its own notes.
            p.name = format!("{} {}", p.name, i + 1);
            let one = Song { parts: vec![p.clone()], ..song.clone() };
            let sheet = Sheet {
                style: how.style.into(),
                effects: how.effects.into(),
                press: how.press.into(),
                grid: true,
                ..replay::sheet(&one, BTreeMap::new(), music, 0, how.hand)
            };
            let who = replay::perform(&sheet, replay::lines(&one), root, false, |_| {})?;
            for (mut player, w) in sheet.instruments.clone().into_iter().zip(who.players) {
                let Ok(with) = w.with else { continue };
                let mut part = p.clone();
                if p.kind == Kind::Drums {
                    part.notes.retain(|n| replay::drum(n.pitch) == player.kind);
                }
                player.with = Some(with);
                seats.push(Seat { sheet: Sheet { instruments: vec![player], ..sheet.clone() }, part, gain: None, level: 1.0, did: vec![] });
            }
        }
        Players::seated(seats, song, root)
    }

    /// The parts of a tab, played as they are written: every one on the real instrument it asks for, with
    /// everything the hands do. Who has no recordings here is played by whoever is nearest.
    pub fn of_tab(song: &Song, hands: &[Hands], root: &Path, how: Way) -> Result<Players, Fault> {
        fx::known(how.effects)?;
        let dirty = |h: &Hands| !h.drums && matches!(h.program, 29 | 30);
        let hard = hands.iter().any(dirty);
        // Guitars that nobody gave a place stand on both sides, or they are one thick guitar in the middle.
        let placed = hands.iter().any(|h| h.side.abs() > 0.1);
        let many = hands.iter().filter(|h| dirty(h)).count();
        let mut seats = vec![];
        let (mut left, mut few) = (false, Song { parts: vec![], ..song.clone() });
        for (p, h) in song.parts.iter().zip(hands).filter(|p| !p.0.notes.is_empty()) {
            let mut h = h.clone();
            if !placed && !h.drums && matches!(h.program, 24..=31) && many + hands.iter().filter(|h| (24..=28).contains(&h.program)).count() > 1 {
                left = !left;
                h.side = if left { -0.6 } else { 0.6 };
            }
            let Some(chairs) = gm::chairs(root, p, &h, hard, many == 1 && h.side.abs() < 0.2)? else {
                few.parts.push(p.clone());
                continue;
            };
            for c in chairs {
                let one = Song { parts: vec![c.part.clone()], ..song.clone() };
                let mut sheet = Sheet {
                    style: how.style.into(),
                    effects: how.effects.into(),
                    press: how.press.into(),
                    hands: BTreeMap::from([(c.player.name.clone(), vec![])]),
                    ..replay::sheet(&one, BTreeMap::new(), if hard { "ROCK" } else { "POP" }, 0, how.hand)
                };
                // DRY is the string itself, before any amplifier.
                sheet.bare = how.effects == "DRY";
                sheet.instruments = vec![Player { effects: c.player.effects.filter(|_| !sheet.bare), ..c.player }];
                seats.push(Seat { sheet, part: c.part, gain: None, level: 10f32.powf(c.level / 20.0), did: c.did });
            }
        }
        if !few.parts.is_empty() {
            let music = if hard { "ROCK" } else { "POP" };
            match Players::new(&few, root, music, how) {
                Ok(p) => seats.extend(p.seats.into_iter().map(|s| Seat { level: 0.6, ..s })),
                Err(e) if seats.is_empty() => return Err(e),
                Err(_) => {}
            }
        }
        // With everyone in their place there is room above them.
        Players::seated(seats, song, root).map(|p| Players { loud: p.loud * 1.4, ..p })
    }

    fn seated(seats: Vec<Seat>, song: &Song, root: &Path) -> Result<Players, Fault> {
        if seats.is_empty() {
            return Err(Fault::deck("There is no sound here yet that can play that"));
        }
        let end = song.parts.iter().flat_map(|p| &p.notes).map(|n| n.end).fold(0f32, f32::max);
        let many = song.parts.iter().filter(|p| !p.notes.is_empty()).count();
        // Every player is equally strong alone. Together they are as loud as one song.
        let loud = 1.5 / (many as f32).sqrt();
        Ok(Players { seats, root: root.into(), step: 240.0 / song.tempo(), long: end + RING, loud, credits: BTreeSet::new() })
    }

    /// Who plays what, for whoever wants to know.
    pub fn who(&self) -> Vec<String> {
        self.seats.iter().flat_map(|s| &s.sheet.instruments).map(|p| format!("{}: {}", p.name, p.with.as_deref().unwrap_or("nobody"))).collect()
    }

    /// Whom to thank for the sounds that were heard so far.
    pub fn credits(&self) -> Vec<String> {
        self.credits.iter().cloned().collect()
    }

    /// The notes that begin in steps `from` to `to` are added to `tape`, which begins with the song.
    /// `hands` players play at the same time. False if it was stopped halfway.
    pub fn play(&mut self, from: usize, to: usize, tape: &mut [Frame], hands: usize, stop: &AtomicBool) -> Result<bool, Fault> {
        let (step, root) = (self.step, &self.root);
        let (a, b) = (from as f32 * step - 1e-4, to as f32 * step - 1e-4);
        let seats = &self.seats;
        // Those with an amplifier take longest, so they begin.
        let mut all: Vec<usize> = (0..seats.len()).filter(|i| seats[*i].part.notes.iter().any(|n| n.start >= a && n.start < b)).collect();
        all.sort_by_key(|i| match seats[*i].part.kind {
            Kind::Guitar => 0,
            Kind::Drums => 2,
            _ => 1,
        });
        let next = AtomicUsize::new(0);
        type Heard = (usize, usize, Clip, f32, Vec<String>);
        let out: Mutex<Vec<Result<Heard, Fault>>> = Mutex::default();
        std::thread::scope(|s| {
            for _ in 0..hands.clamp(1, all.len().max(1)) {
                s.spawn(|| {
                    while let Some(i) = all.get(next.fetch_add(1, Relaxed)).filter(|_| !stop.load(Relaxed)) {
                        let r = seats[*i].stretch(root, a, b, step).map(|(at, clip, gain, by)| (*i, at, clip, gain, by));
                        out.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(r);
                    }
                });
            }
        });
        if stop.load(Relaxed) {
            return Ok(false);
        }
        for r in out.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner) {
            let (i, at, clip, gain, by) = r?;
            self.seats[i].gain = Some(gain);
            self.credits.extend(by);
            let g = gain * self.loud * self.seats[i].level;
            tape.iter_mut().skip(at).zip(&clip.frames).for_each(|(t, f)| *t = [t[0] + f[0] * g, t[1] + f[1] * g]);
        }
        Ok(true)
    }
}

impl Seat {
    /// From which frame it sounds, the sound as it is, how much louder it has to be, and who made it.
    fn stretch(&self, root: &Path, a: f32, b: f32, step: f32) -> Result<(usize, Clip, f32, Vec<String>), Fault> {
        let now = |n: &Note| n.start >= a && n.start < b;
        let mut notes: Vec<Note> = self.part.notes.iter().filter(|n| now(n)).copied().collect();
        let did: Vec<Did> = self.part.notes.iter().zip(&self.did).filter(|n| now(n.0)).map(|n| n.1.clone()).collect();
        // Silence before the first note doesn't have to go through an amplifier.
        let first = notes.iter().map(|n| n.start).fold(f32::MAX, f32::min);
        let begin = ((first + 1e-3) / step).floor() * step;
        notes.iter_mut().for_each(|n| (n.start, n.end) = ((n.start - begin).max(0.0), n.end - begin));
        let few = Song { title: String::new(), artist: String::new(), beats: vec![], parts: vec![Part { notes, ..self.part.clone() }] };
        let mut sheet = self.sheet.clone();
        sheet.hands.values_mut().for_each(|h| h.clone_from(&did));
        let mut r = replay::perform(&sheet, replay::lines(&few), root, true, |_| {})?;
        let Some((_, mut clip)) = r.tracks.pop() else { return Ok((0, Clip::default(), self.gain.unwrap_or(1.0), vec![])) };
        let was = r.gains.last().copied().unwrap_or(1.0).max(1e-9);
        clip.frames.iter_mut().flatten().for_each(|x| *x /= was);
        // As strong as the whole part would be, when these few notes are softer or harder than the rest.
        let hard = |n: &[Note]| (n.iter().map(|n| pressure::gain(n.loud).powi(2)).sum::<f32>() / n.len().max(1) as f32).sqrt().max(1e-4);
        let gain = self.gain.unwrap_or_else(|| was * (hard(&few.parts[0].notes) / hard(&self.part.notes)).clamp(0.4, 2.5));
        Ok(((begin * RATE as f32).round() as usize, clip, gain, r.credits))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A piano that is a short tone at every key, and nothing else.
    fn shelf(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("decks-stretch-{name}-{}", std::process::id()));
        let mut csv = String::from("path,half,kind,bright,rings,rough\n");
        for key in [48, 53, 58, 60, 62, 67, 72] {
            let hz = 440.0 * 2f32.powf((key - 69) as f32 / 12.0);
            let wave = |i: usize| {
                let t = i as f32 / RATE as f32;
                (t * hz * std::f32::consts::TAU).sin() * (-t * 12.0).exp() * 0.8
            };
            let path = format!("free/Own/keys/piano/{key:03}.wav");
            let file = root.join(&path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            Clip { frames: (0..RATE as usize / 2).map(|i| [wave(i); 2]).collect() }.save(&file).unwrap();
            csv += &format!("{path},free,keys,1000,1,0.1\n");
        }
        std::fs::write(root.join("CATALOGUE.csv"), csv).unwrap();
        root
    }

    fn song() -> Song {
        let part = |name: &str, off: f32| Part {
            name: name.into(),
            kind: Kind::Keys,
            notes: (0..16).map(|i| i as f32 + off).map(|t| Note { start: t, end: t + 0.3, pitch: 60 + (t as u8 % 5), loud: 0.7 }).collect(),
        };
        // Both have the same name, as two guitars of one player often have.
        Song {
            title: "T".into(),
            artist: String::new(),
            beats: (0..=32).map(|i| i as f32 * 0.5).collect(),
            parts: vec![part("GEORGE", 0.0), part("GEORGE", 0.5)],
        }
    }

    #[test]
    fn every_note_is_heard_when_it_is_written_and_stretches_make_the_whole() {
        let root = shelf("when");
        let how = Way { style: "STRAIGHT", effects: "DRY", ..Way::default() };
        let go = AtomicBool::new(false);
        let mut band = Players::new(&song(), &root, "POP", how).unwrap();
        assert_eq!(band.seats.iter().map(|s| s.part.notes.len()).collect::<Vec<_>>(), [16, 16], "each plays its own notes");
        assert!((band.step - 2.0).abs() < 1e-3);
        let long = (band.long * RATE as f32) as usize;
        let mut tape = vec![[0f32; 2]; long];
        // From the middle on, as when somebody begins to listen there.
        for (a, b) in [(4, 7), (7, 10), (0, 4)] {
            assert!(band.play(a, b, &mut tape, 2, &go).unwrap());
        }
        for i in 0..32 {
            let at = (i as f32 * 0.5 * RATE as f32) as usize;
            let top = tape[at..at + 4800].iter().fold(0f32, |m, f| m.max(f[0].abs()));
            let on = tape[at.saturating_sub(480)..at + 4800].iter().position(|f| f[0].abs() > top * 0.2).unwrap() as f32 - at.min(480) as f32;
            assert!(on.abs() < 0.006 * RATE as f32, "note {i} is {on} frames off");
        }
        let mut again = Players::new(&song(), &root, "POP", how).unwrap();
        let mut whole = vec![[0f32; 2]; long];
        assert!(again.play(0, 10, &mut whole, 1, &go).unwrap());
        let off: f32 = tape.iter().zip(&whole).map(|(a, b)| (a[0] - b[0]).powi(2)).sum();
        let all: f32 = whole.iter().map(|f| f[0].powi(2)).sum();
        assert!(all > 1.0 && off / all < 0.02, "{off} of {all}");
        // Whoever is sent home stops.
        assert!(!band.play(0, 4, &mut tape, 2, &AtomicBool::new(true)).unwrap());
        std::fs::remove_dir_all(root).unwrap();
    }
}
