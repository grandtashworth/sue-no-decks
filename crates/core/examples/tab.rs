//! A stretch of a tab as sound, to hear what a change does:
//! `cargo run --release --example tab -- FILE OUT.wav FROM SECONDS [plain]`
//! `plain` is without the hands and the real instruments, as it was before there were any.

use decks_core::audio::{Clip, RATE};
use decks_core::{shelf, stretches::Players, touch::Way};
use std::sync::atomic::AtomicBool;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [file, out, from, long, rest @ ..] = a.as_slice() else { panic!("FILE OUT.wav FROM SECONDS [plain]") };
    let (from, long): (f32, f32) = (from.parse().unwrap(), long.parse().unwrap());
    let tab = decks_score::gp::read(&std::fs::read(file).unwrap()).expect("not a tab");
    let root = shelf::folder();
    // `solo` and a number: one part alone, as loud as it is among the others.
    let solo: Option<usize> = rest.iter().position(|r| r == "solo").and_then(|i| rest.get(i + 1)?.parse().ok());
    let quiet: Vec<usize> = (0..tab.lines.len()).filter(|l| solo.is_some_and(|s| s != *l)).collect();
    let mut band = if rest.first().is_some_and(|r| r == "plain") {
        let (music, style) = match (tab.lines.iter().any(|l| l.dirty()), tab.bars.iter().all(|b| b.speeds.is_empty())) {
            (true, true) => ("ROCK", "ROCK"),
            (true, false) => ("ROCK", "STRAIGHT"),
            _ => ("POP", "STRAIGHT"),
        };
        Players::new(&tab.song(0), &root, music, Way { style, effects: "SMALL ROOM", ..Way::default() })
    } else {
        let (song, hands) = tab.band(0, &quiet);
        for (p, h) in song.parts.iter().zip(&hands) {
            let n = |f: &dyn Fn(&decks_score::hands::Did) -> bool| h.did.iter().filter(|d| f(d)).count();
            println!(
                "{} | program {} | {} notes | {} pulled, {} grown, {} muted, {} shaken | {:+.1} dB, side {:+.1}",
                p.name,
                h.program,
                p.notes.len(),
                n(&|d| !d.path.is_empty()),
                n(&|d| d.grown.is_some()),
                n(&|d| d.muted),
                n(&|d| d.shake.is_some()),
                h.level,
                h.side
            );
        }
        let effects = if rest.iter().any(|r| r == "dry") { "DRY" } else { "SMALL ROOM" };
        Players::of_tab(&song, &hands, &root, Way { style: "POP", effects, ..Way::default() })
    }
    .unwrap();
    band.who().iter().for_each(|w| println!("  {w}"));
    let mut tape = vec![[0f32; 2]; (band.long * RATE as f32) as usize];
    let step = |t: f32| (t / band.step) as usize;
    let (a, b) = (step(from), step(from + long).max(step(from) + 1));
    let start = std::time::Instant::now();
    band.play(a, b, &mut tape, 4, &AtomicBool::new(false)).unwrap();
    println!("{:.1} s of music in {:.1} s", (b - a) as f32 * band.step, start.elapsed().as_secs_f32());
    let at = |k: usize| ((k as f32 * band.step * RATE as f32) as usize).min(tape.len());
    let mut c = Clip { frames: tape[at(a)..(at(b) + RATE as usize * 2).min(tape.len())].to_vec() };
    // How hard the whole band pushes against what a file can hold.
    let mut tops: Vec<f32> = c.frames.iter().map(|f| f[0].abs().max(f[1].abs())).collect();
    let over = tops.iter().filter(|t| **t > 0.7).count() as f32 / tops.len() as f32;
    tops.sort_by(f32::total_cmp);
    println!(
        "peak {:.2}, {:.2}% of the time over 0.7, rms {:.1} dB",
        tops[tops.len() - 1],
        over * 100.0,
        10.0 * (c.frames.iter().map(|f| f[0] * f[0]).sum::<f32>() / tops.len() as f32).log10()
    );
    if solo.is_none() {
        c.louder(0.0);
    }
    c.save(out.as_ref()).unwrap();
}
