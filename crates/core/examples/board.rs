//! Sends files through a board of pedals, to hold it against a recording of the real thing.
//!   cargo run --release -p decks-core --example board -- LIST
//! LIST is a text file with a line for each: IN.wav | BOARD | OUT.wav
use decks_core::audio::Clip;
fn main() {
    let list = std::fs::read_to_string(std::env::args().nth(1).expect("a list")).expect("the list can't be read");
    let lines: Vec<Vec<&str>> = list.lines().map(|l| l.split('|').map(str::trim).collect()).collect();
    std::thread::scope(|s| {
        for part in lines.chunks(lines.len().div_ceil(3).max(1)) {
            s.spawn(move || {
                for l in part {
                    let mut c = Clip::load(l[0].as_ref()).unwrap_or_else(|e| panic!("{}: {}", l[0], e.text));
                    let board = decks_core::pedals::read(l[1]).expect("a board").unwrap_or_else(|e| panic!("{}", e.text));
                    decks_core::pedals::run(&mut c.frames, &board, 0.5);
                    c.save(l[2].as_ref()).unwrap_or_else(|e| panic!("{}", e.text));
                }
            });
        }
    });
}
