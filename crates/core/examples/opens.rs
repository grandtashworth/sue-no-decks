//! Says whether the desk can open a file: opens FILE...
fn main() {
    for f in std::env::args().skip(1) {
        match decks_core::audio::Clip::load(std::path::Path::new(&f)) {
            Ok(c) => println!("{f}: {:.1} s, loudest {:.2}", c.seconds(), c.frames.iter().flatten().fold(0f32, |m, s| m.max(s.abs()))),
            Err(e) => println!("{f}: {e}"),
        }
    }
}
