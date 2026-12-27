//! Recorded instruments, from a SoundFont: one file with a hundred of them. The desk uses the free
//! FluidR3 if the computer has it, or one the person put with their own sounds.

use crate::audio::{Frame, RATE};
use rustysynth::{SoundFont, Synthesizer, SynthesizerSettings};
use std::path::PathBuf;
use std::sync::Arc;

pub type Font = Arc<SoundFont>;

/// A note to be played: from which frame, for how long, how high and how hard (0 to 1).
pub struct Note {
    pub at: usize,
    pub long: usize,
    pub key: i32,
    pub loud: f32,
}

fn places(mine: bool) -> Vec<PathBuf> {
    let inside = |d: PathBuf| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path());
    let root = crate::shelf::folder();
    // Loose in the folder, or where tools/sounds.py puts them: free/<pack>/instruments.
    let sorted = ["free", "private"]
        .into_iter()
        .take(1 + usize::from(mine))
        .flat_map(|half| inside(root.join(half)))
        .flat_map(|p| inside(p.join("instruments")));
    let mut own: Vec<_> =
        inside(root.clone()).filter(|_| mine).chain(sorted).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("sf2"))).collect();
    own.sort();
    own.extend(["FluidR3_GM.sf2", "default-GM.sf2"].map(|n| PathBuf::from("/usr/share/sounds/sf2").join(n)));
    own
}

/// It is big, so whoever asks for it should let go of it again.
pub fn font(mine: bool) -> Option<(Font, PathBuf)> {
    places(mine).into_iter().find_map(|p| {
        let mut f = std::io::BufReader::new(std::fs::File::open(&p).ok()?);
        SoundFont::new(&mut f).ok().map(|f| (Arc::new(f), p))
    })
}

/// Play notes on one instrument (numbered as in General MIDI) over a loop. What still rings at the
/// end goes on at the start.
pub fn play(font: &Font, program: i32, notes: &[Note], out: &mut [Frame]) -> Option<()> {
    let mut set = SynthesizerSettings::new(RATE as i32);
    set.enable_reverb_and_chorus = false;
    let mut s = Synthesizer::new(font, &set).ok()?;
    s.process_midi_message(0, 0xC0, program, 0);
    // On and off, in order. A note that ends where the next begins has to end first.
    let mut todo: Vec<(usize, bool, i32, i32)> = Vec::new();
    for n in notes {
        todo.push((n.at, true, n.key, ((n.loud * 127.0) as i32).clamp(20, 127)));
        todo.push((n.at + n.long.max(1), false, n.key, 0));
    }
    todo.sort_by_key(|t| (t.0, t.1));
    let end = out.len() + RATE as usize * 2;
    todo.push((end, false, 0, 0));
    let (mut at, mut left, mut right) = (0, Vec::new(), Vec::new());
    for (when, on, key, hard) in todo {
        let when = when.min(end);
        let n = when.saturating_sub(at);
        left.clear();
        right.clear();
        left.resize(n, 0.0);
        right.resize(n, 0.0);
        s.render(&mut left, &mut right);
        for i in 0..n {
            let f = &mut out[(at + i) % end.min(out.len())];
            *f = [f[0] + left[i], f[1] + right[i]];
        }
        at += n;
        if on {
            s.note_on(0, key, hard);
        } else {
            s.note_off(0, key);
        }
    }
    Some(())
}
