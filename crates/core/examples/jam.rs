//! `jam BAND SEED OUT.wav`: a ready band plays, to listen to and to measure how long that takes.
use decks_core::audio::{Clip, RATE};
use decks_core::jam::{self, BANDS, Book, Jam};
use decks_core::{shelf, stretches::Players, touch::Way};
use std::sync::atomic::AtomicBool;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut j = Jam { seed: a[1].parse().unwrap(), ..Jam::default() };
    j.call(BANDS.iter().position(|b| b.0 == a[0]).expect("no such band"));
    let t = std::time::Instant::now();
    let take = jam::arrange(&j, &Book::open().unwrap()).unwrap();
    for p in &take.song.parts {
        eprintln!("{:<20} {:>5} notes", p.name, p.notes.len());
    }
    let how = Way { style: "POP", effects: "SMALL ROOM", ..Way::default() };
    let mut band = Players::of_tab(&take.song, &take.hands, &shelf::folder(), how).unwrap();
    eprintln!("{} at {:.0}, {:.0} s; who after {:?}\n{}", take.song.title, take.bpm, band.long, t.elapsed(), band.who().join("\n"));
    let mut tape = vec![[0f32; 2]; (band.long * RATE as f32) as usize];
    let n = (band.long / band.step).ceil() as usize;
    band.play(0, 3, &mut tape, 6, &AtomicBool::new(false)).unwrap();
    eprintln!("the first {:.0} s after {:?}", band.step * 3.0, t.elapsed());
    band.play(3, n, &mut tape, 6, &AtomicBool::new(false)).unwrap();
    eprintln!("all of it after {:?}", t.elapsed());
    let mut c = Clip { frames: tape };
    c.louder(0.0);
    c.save(std::path::Path::new(&a[2])).unwrap();
}
