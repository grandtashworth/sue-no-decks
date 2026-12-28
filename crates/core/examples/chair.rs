//! How long it takes to put another player in a song: `cargo run --release -p decks-core --example chair -- FOLDER`.
use decks_core::{mine, replay, shelf, touch::Way};
use std::time::Instant;
fn main() {
    let dir = std::env::args().nth(1).expect("the folder of a song that was taken apart");
    let raw = mine::source(dir.as_ref()).expect("a song");
    for (i, p) in raw.song.parts.iter().enumerate().filter(|p| p.1.kind != decks_score::Kind::Voice) {
        for near in [Some((60.0, 90.0)), None] {
            let t = Instant::now();
            match replay::chair(&raw.song, &raw.tracks, &[i], &shelf::folder(), "", Way::default(), 0, near) {
                Ok((c, who, _)) => {
                    println!("{}: {:.0} s of sound, {} notes, in {:.1?}: {}", p.name, c.seconds(), p.notes.len(), t.elapsed(), who.join(", "))
                }
                Err(f) => println!("{}: {f}", p.name),
            }
        }
    }
}
