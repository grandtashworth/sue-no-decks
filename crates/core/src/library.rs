//! The songs in the person's Suno account, catalogued on this computer, with the sound of
//! those they have downloaded. Shared by every project.

use crate::{Fault, data_dir, write_file};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Song {
    pub id: String,
    pub title: String,
    pub created_at: String,
    pub duration: f64,
    pub model: String,
    pub style: String,
    pub kind: String,
    pub visibility: String,
    pub liked: bool,
    pub plays: i64,
    pub url: String,
    /// Already unlocked at Suno, so fetching the sound costs nothing.
    pub unlocked: bool,
}

impl Song {
    pub fn from_suno(v: &Value) -> Option<Song> {
        let (text, meta) = (|v: &Value| v.as_str().unwrap_or("").to_string(), &v["metadata"]);
        let id = text(&v["id"]);
        // It becomes a file name, so it may only be what Suno's ids are made of.
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return None;
        }
        Some(Song {
            id,
            title: text(&v["title"]),
            created_at: text(&v["created_at"]),
            duration: meta["duration"].as_f64().unwrap_or(0.0),
            model: text(&meta["model"]),
            style: text(&meta["style"]),
            kind: text(&meta["type"]),
            visibility: text(&v["visibility"]),
            liked: v["liked"].as_bool().unwrap_or(false),
            plays: v["play_count"].as_i64().unwrap_or(0),
            url: text(&v["song_url"]),
            unlocked: false,
        })
    }

    pub fn clock(&self) -> String {
        let s = self.duration.round() as u64;
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Library {
    dir: PathBuf,
    /// Newest first.
    pub songs: Vec<Song>,
    here: HashSet<String>,
}

impl Library {
    pub fn load() -> Library {
        Self::at(&data_dir())
    }

    pub fn at(dir: &Path) -> Library {
        let text = std::fs::read_to_string(dir.join("library.json")).unwrap_or_default();
        let here = std::fs::read_dir(dir.join("songs")).into_iter().flatten().flatten();
        let here = here.filter_map(|f| f.path().file_name()?.to_str()?.strip_suffix(".mp3").map(String::from)).collect();
        Library { dir: dir.into(), songs: serde_json::from_str(&text).unwrap_or_default(), here }
    }

    pub fn save(&self) -> Result<(), Fault> {
        let text = serde_json::to_vec(&self.songs).map_err(Fault::deck)?;
        write_file(&self.dir.join("library.json"), &text, false).map_err(|e| Fault::deck(format!("Can't save the library: {e}")))
    }

    pub fn file(&self, id: &str) -> PathBuf {
        self.dir.join("songs").join(format!("{id}.mp3"))
    }

    pub fn is_here(&self, id: &str) -> bool {
        self.here.contains(id)
    }

    pub fn arrived(&mut self, id: &str) {
        self.here.insert(id.into());
        self.unlock(id);
    }

    pub fn unlock(&mut self, id: &str) {
        if let Some(s) = self.songs.iter_mut().find(|s| s.id == id) {
            s.unlocked = true;
        }
    }

    pub fn get(&self, id: &str) -> Option<&Song> {
        self.songs.iter().find(|s| s.id == id)
    }

    /// Add new songs and refresh known ones, keeping what only this computer knows.
    pub fn merge(&mut self, new: Vec<Song>) {
        for mut s in new {
            match self.songs.iter_mut().find(|o| o.id == s.id) {
                Some(old) => {
                    s.unlocked |= old.unlocked;
                    *old = s;
                }
                None => self.songs.push(s),
            }
        }
        self.songs.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    }

    /// Forget songs that are gone from Suno, unless their sound is here.
    pub fn keep(&mut self, all: &HashSet<String>) {
        let here = &self.here;
        self.songs.retain(|s| all.contains(&s.id) || here.contains(&s.id));
    }

    /// Songs with every one of these words in the title, style or model.
    pub fn find(&self, words: &str) -> Vec<&Song> {
        let words: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
        self.songs
            .iter()
            .filter(|s| {
                let text = format!("{} {} {}", s.title, s.style, s.model).to_lowercase();
                words.iter().all(|w| text.contains(w))
            })
            .collect()
    }
}

#[test]
fn a_catalogue_that_remembers() {
    use serde_json::json;
    let dir = std::env::temp_dir().join(format!("library-{}", std::process::id()));
    let song = |id: &str, title: &str, at: &str| {
        Song::from_suno(&json!({ "id": id, "title": title, "created_at": at, "metadata": { "duration": 65.4, "style": "Dark folk" } })).unwrap()
    };
    let mut l = Library::at(&dir);
    l.merge(vec![song("a", "Old", "2026-01-01"), song("b", "New", "2026-02-01")]);
    assert_eq!((l.songs[0].id.as_str(), l.songs[0].clock()), ("b", "1:05".into()));
    write_file(&l.file("a"), b"x", false).unwrap();
    l.arrived("a");
    l.merge(vec![song("a", "Renamed", "2026-01-01")]);
    l.save().unwrap();
    let mut l = Library::at(&dir);
    assert!(l.is_here("a") && l.get("a").unwrap().unlocked && l.get("a").unwrap().title == "Renamed");
    assert_eq!(l.find("folk RENAMED").len(), 1);
    l.keep(&HashSet::new());
    assert_eq!(l.songs.len(), 1, "a song whose sound is here stays");
    assert!(Song::from_suno(&json!({ "id": "../../x" })).is_none());
    std::fs::remove_dir_all(dir).unwrap();
}
