//! The person's own music collection, as a list to take songs from. A Brennan music player keeps
//! a good index of everything it holds, and the same files are on this computer, so its index
//! is used to search and the files here to listen. Nothing in the collection is ever written to.

use crate::{Fault, data_dir, write_file};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// `[music]` in config.toml.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    /// Where the index comes from: `http://PLAYER/local-scan.py?action=index`.
    pub index: String,
    /// The folder on this computer with the same files.
    pub folder: PathBuf,
    /// Artists who are the person. Only their songs go on the shelf of own samples.
    pub mine: Vec<String>,
}

impl Place {
    pub fn is_mine(&self, artist: &str) -> bool {
        self.mine.iter().any(|m| m.trim().eq_ignore_ascii_case(artist.trim()))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub artist: String,
    pub album: String,
    pub year: String,
    pub title: String,
    pub genre: String,
    /// Seconds, or 0 if the index doesn't say.
    pub long: f32,
    /// Below the collection's folder.
    pub file: String,
}

fn kept() -> PathBuf {
    data_dir().join("music.json")
}

/// The player's index, as a plain list of tracks. A path that leads outside the folder is left out.
pub fn read(index: &[u8]) -> Result<Vec<Track>, Fault> {
    let v: serde_json::Value = serde_json::from_slice(index).map_err(|e| Fault::deck(format!("The music index can't be read: {e}")))?;
    let list = |v: &serde_json::Value, k: &str| v[k].as_array().cloned().unwrap_or_default();
    let text = |v: &serde_json::Value, k: &str| match &v[k] {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        _ => String::new(),
    };
    let mut out = Vec::new();
    for a in list(&v, "artists") {
        for b in list(&a, "albums") {
            let folder = text(&b, "folder");
            for t in list(&b, "tracks") {
                let file = format!("{folder}/{}", text(&t, "file"));
                if file.starts_with('/') || file.split('/').any(|p| p == "..") {
                    continue;
                }
                let artist = Some(text(&t, "artist")).filter(|s| !s.is_empty()).unwrap_or_else(|| text(&a, "name"));
                out.push(Track {
                    artist,
                    album: text(&b, "title"),
                    year: text(&b, "year"),
                    title: text(&t, "title"),
                    genre: text(&t, "genre"),
                    long: t["duration"].as_f64().unwrap_or(0.0) as f32,
                    file,
                });
            }
        }
    }
    if out.is_empty() {
        return Err(Fault::deck("There are no songs in that music index"));
    }
    Ok(out)
}

/// Keep the list here, so that searching doesn't need the player.
pub fn keep(all: &[Track]) -> Result<(), Fault> {
    write_file(&kept(), &serde_json::to_vec(all).map_err(Fault::deck)?, false).map_err(Fault::deck)
}

pub fn load() -> Result<Vec<Track>, Fault> {
    let b = std::fs::read(kept()).map_err(|_| Fault::deck("There is no list of your music yet. Get it with: sue-no-decks music update"))?;
    serde_json::from_slice(&b).map_err(Fault::deck)
}

/// Every word has to be somewhere in the artist, title, album, year or genre. A word that is in
/// the title or the artist counts most.
pub fn search<'a>(all: &'a [Track], words: &str) -> Vec<&'a Track> {
    let words: Vec<String> = words.to_lowercase().split_whitespace().map(String::from).collect();
    let mut out: Vec<(usize, &Track)> = Vec::new();
    for t in all {
        let (near, far) = (format!("{} {}", t.artist, t.title).to_lowercase(), format!("{} {} {}", t.album, t.year, t.genre).to_lowercase());
        let points: Option<usize> = words
            .iter()
            .map(|w| {
                if near.contains(w) {
                    Some(2)
                } else if far.contains(w) {
                    Some(1)
                } else {
                    None
                }
            })
            .sum();
        if let Some(p) = points.filter(|_| !words.is_empty()) {
            out.push((p, t));
        }
    }
    out.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| (&a.1.artist, &a.1.year, &a.1.file).cmp(&(&b.1.artist, &b.1.year, &b.1.file))));
    out.into_iter().map(|t| t.1).collect()
}

/// Whose a file is, if it is in the collection.
pub fn whose<'a>(all: &'a [Track], place: &Place, file: &Path) -> Option<&'a Track> {
    let rel = file.strip_prefix(&place.folder).ok()?.to_string_lossy().into_owned();
    all.iter().find(|t| t.file == rel)
}

#[test]
fn the_index_is_searched_and_a_file_knows_whose_it_is() {
    let index = br#"{"root":"/m","artists":[{"name":"Rust Choir","albums":[
        {"title":"Cold Harbour","year":"1998","folder":"Rock/Rust Choir/1998 Cold Harbour","tracks":[
            {"file":"101 - Low Tide.flac","title":"Low Tide","artist":"Rust Choir","genre":"Rock","duration":200.5},
            {"file":"../../../etc/passwd","title":"No","artist":"","genre":""}]},
        {"title":"Low Lights","year":2001,"folder":"Rock/Rust Choir/2001 Low Lights","tracks":[
            {"file":"101 - Harbour.mp3","title":"Harbour","artist":"","genre":"Rock","duration":null}]}]}]}"#;
    let all = read(index).unwrap();
    assert_eq!(all.len(), 2, "a path out of the folder is left out");
    assert_eq!((all[1].artist.as_str(), all[1].year.as_str()), ("Rust Choir", "2001"));
    assert_eq!(search(&all, "harbour rust")[0].title, "Harbour");
    assert_eq!(search(&all, "tide 1998").len(), 1);
    assert!(search(&all, "nothing").is_empty() && search(&all, " ").is_empty());
    let place = Place { folder: "/here".into(), mine: vec!["rust choir ".into()], ..Default::default() };
    let t = whose(&all, &place, Path::new("/here/Rock/Rust Choir/2001 Low Lights/101 - Harbour.mp3")).unwrap();
    assert!(place.is_mine(&t.artist) && !place.is_mine("Rust"));
}
