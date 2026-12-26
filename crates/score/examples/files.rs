//! Write every format for a song kept as JSON on standard input, to look at in other programs.
//!   cargo run -p decks-score --example files -- folder < song.json
use std::io::Read;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).ok_or("which folder?")?);
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text)?;
    let song: decks_score::Song = serde_json::from_str(&text)?;
    std::fs::write(folder.join("song.gp5"), decks_score::gp5(&song))?;
    std::fs::write(folder.join("song.mid"), decks_score::midi(&song))?;
    std::fs::write(folder.join("song.musicxml"), decks_score::musicxml(&song))?;
    Ok(())
}
