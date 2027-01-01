//! A song from words, without the desk: `compose ask WORDS WILD` prints what Claude is asked,
//! `compose read ANSWER OUT.wav` plays what it wrote, and `compose make WORDS WILD SEED OUT.wav` needs nobody.
use decks_core::audio::{Clip, RATE};
use decks_core::jam::{self, Book, Jam};
use decks_core::stretches::Players;
use decks_core::touch::Way;
use decks_core::{shelf, write};

fn play(j: &Jam, to: &str) -> Result<(), Box<dyn std::error::Error>> {
    let book = Book::open()?;
    let take = jam::arrange(j, &book)?;
    println!("{}: {} beats a minute, {}\n{}", j.title, take.bpm, j.music, write::cast(j));
    for (name, at) in &take.parts {
        println!("  {}:{:02} {name}", *at as u32 / 60, *at as u32 % 60);
    }
    let mut band = Players::of_tab(&take.song, &take.hands, &shelf::folder(), Way { style: "POP", effects: "SMALL ROOM", ..Way::default() })?;
    let mut tape = vec![[0.0; 2]; (band.long * RATE as f32) as usize];
    let n = (band.long / band.step).ceil() as usize;
    band.play(0, n, &mut tape, 4, &false.into())?;
    let mut clip = Clip { frames: tape };
    take.ride(&mut clip.frames);
    clip.louder(0.0);
    clip.normalise(0..clip.frames.len());
    Ok(clip.save(std::path::Path::new(to))?)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    let want = |style: &str, wild: &str, seed: u32| write::Want { style: style.into(), wild: wild.parse().unwrap_or(3), seed, ..Default::default() };
    match a[..] {
        ["ask", style, wild] => println!("{}", write::ask(&want(style, wild, 1), false)),
        ["read", from, to] => play(&write::read(&std::fs::read_to_string(from)?, 1)?.0, to)?,
        ["make", style, wild, seed, to] => play(&write::song(&want(style, wild, seed.parse()?)), to)?,
        _ => return Err("compose ask WORDS WILD, compose read ANSWER OUT.wav, or compose make WORDS WILD SEED OUT.wav".into()),
    }
    Ok(())
}
