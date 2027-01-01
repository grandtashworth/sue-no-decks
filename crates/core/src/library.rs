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
    /// Made on this computer and not at Suno: where its sound is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<PathBuf>,
}

/// How many wait at most in what plays next.
const WAITING: usize = 40;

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
            file: None,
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
    /// What plays next, made here. Suno never hears of these: they are kept in a file of their own.
    pub next: Vec<Song>,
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
        let next = std::fs::read_to_string(dir.join("next.json")).unwrap_or_default();
        let next: Vec<Song> = serde_json::from_str(&next).unwrap_or_default();
        let next = next.into_iter().filter(|s| s.file.is_some()).collect();
        Library { dir: dir.into(), songs: serde_json::from_str(&text).unwrap_or_default(), next, here }
    }

    pub fn save(&self) -> Result<(), Fault> {
        let text = serde_json::to_vec(&self.songs).map_err(Fault::deck)?;
        write_file(&self.dir.join("library.json"), &text, false).map_err(|e| Fault::deck(format!("Can't save the library: {e}")))
    }

    /// Put a sound on top of what plays next. The same file again takes its old place away.
    pub fn play_next(&mut self, file: &Path, title: &str, seconds: f64) -> Result<String, Fault> {
        let old = self.next.iter().position(|s| s.file.as_deref() == Some(file)).map(|i| self.next.remove(i).id);
        let free = || (1..).map(|n| format!("mine-{n}")).find(|id| self.next.iter().all(|s| s.id != *id));
        let id = old.or_else(free).unwrap_or_default();
        let song =
            Song { id: id.clone(), title: title.into(), duration: seconds, model: "UP NEXT".into(), file: Some(file.into()), ..Default::default() };
        self.next.insert(0, song);
        self.next.truncate(WAITING);
        self.save_next()?;
        Ok(id)
    }

    /// Off the list. The file stays.
    pub fn not_next(&mut self, id: &str) -> Result<(), Fault> {
        self.next.retain(|s| s.id != id);
        self.save_next()
    }

    fn save_next(&self) -> Result<(), Fault> {
        let text = serde_json::to_vec(&self.next).map_err(Fault::deck)?;
        write_file(&self.dir.join("next.json"), &text, false).map_err(|e| Fault::deck(format!("Can't save what plays next: {e}")))
    }

    /// Made here, so Suno doesn't know it.
    pub fn is_mine(&self, id: &str) -> bool {
        self.next.iter().any(|s| s.id == id)
    }

    /// The one that plays after this one.
    pub fn after(&self, id: &str) -> Option<&Song> {
        let i = self.next.iter().position(|s| s.id == id)?;
        self.next[i + 1..].iter().find(|s| self.is_here(&s.id))
    }

    pub fn file(&self, id: &str) -> PathBuf {
        if let Some(f) = self.next.iter().find(|s| s.id == id).and_then(|s| s.file.clone()) {
            return f;
        }
        self.dir.join("songs").join(format!("{id}.mp3"))
    }

    pub fn is_here(&self, id: &str) -> bool {
        self.here.contains(id) || self.next.iter().any(|s| s.id == id && s.file.as_ref().is_some_and(|f| f.is_file()))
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
        self.next.iter().chain(&self.songs).find(|s| s.id == id)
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

    /// Songs with every one of these words in the title, style or model. What plays next is on top.
    pub fn find(&self, words: &str) -> Vec<&Song> {
        let words: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
        let next = self.next.iter().filter(|s| self.is_here(&s.id));
        next.chain(&self.songs)
            .filter(|s| {
                let text = format!("{} {} {}", s.title, s.style, s.model).to_lowercase();
                words.iter().all(|w| text.contains(w))
            })
            .collect()
    }
}

/// What somebody listened to, in order, whatever has happened to the list since.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Heard {
    /// The last one is what plays now.
    past: Vec<String>,
    /// Where NEXT goes after going back.
    ahead: Vec<String>,
}

/// The player as it was, for the next time the desk is opened.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Left {
    pub song: String,
    /// Where the line was, in frames.
    pub at: usize,
    pub heard: Heard,
}

impl Left {
    pub fn read(dir: &Path) -> Left {
        std::fs::read(dir.join("player.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> Result<(), Fault> {
        let text = serde_json::to_vec(self).map_err(Fault::deck)?;
        write_file(&dir.join("player.json"), &text, false).map_err(|e| Fault::deck(format!("Can't save what is in the player: {e}")))
    }
}

impl Heard {
    /// This one plays. Going on from where somebody went back to is over when they choose another.
    pub fn plays(&mut self, id: &str) {
        if self.past.last().is_none_or(|p| p != id) {
            self.past.push(id.into());
            self.ahead.clear();
            let many = self.past.len().saturating_sub(200);
            self.past.drain(..many);
        }
    }

    /// The one heard before `now`, if it is still there. `now` may be waiting in the player, not heard yet.
    pub fn back(&mut self, now: Option<&str>, here: impl Fn(&str) -> bool) -> Option<String> {
        if let Some(p) = self.past.pop_if(|p| Some(p.as_str()) == now) {
            self.ahead.push(p);
        }
        while self.past.pop_if(|p| !here(p)).is_some() {}
        self.past.last().cloned()
    }

    /// Before the first one that was heard comes the one that is above it in the list.
    pub fn first(&mut self, id: &str) {
        // Nothing above it either: then it begins again, and what comes next is still the next.
        self.ahead.pop_if(|a| a == id);
        self.past.insert(0, id.into());
    }

    /// The one somebody went back from.
    pub fn on(&mut self, here: impl Fn(&str) -> bool) -> Option<String> {
        while let Some(id) = self.ahead.pop() {
            if here(&id) {
                self.past.push(id.clone());
                return Some(id);
            }
        }
        None
    }
}

#[test]
fn back_is_what_was_heard_and_not_what_is_above() {
    let all = |_: &str| true;
    let mut h = Heard::default();
    ["a", "b", "b", "c"].iter().for_each(|s| h.plays(s));
    assert_eq!(h.back(Some("c"), all).as_deref(), Some("b"));
    h.plays("b");
    assert_eq!(h.back(Some("b"), all).as_deref(), Some("a"));
    assert_eq!((h.on(all).as_deref(), h.on(all).as_deref(), h.on(all)), (Some("b"), Some("c"), None));
    // Something new waits in the player, and nobody has heard it: back is what played last.
    assert_eq!(h.back(Some("new"), all).as_deref(), Some("c"));
    // What was taken away is passed over.
    assert_eq!(h.back(Some("c"), |s| s != "b").as_deref(), Some("a"));
    assert_eq!(h.back(Some("a"), all), None);
    h.first("z");
    h.plays("z");
    assert_eq!(h.on(all).as_deref(), Some("a"));
    h.plays("d");
    assert_eq!(h.on(all), None, "another choice, another way on");
    let mut h = Heard::default();
    ["a", "b"].iter().for_each(|s| h.plays(s));
    h.back(Some("b"), all);
    assert_eq!(h.back(Some("a"), all), None);
    h.first("a");
    assert_eq!(h.on(all).as_deref(), Some("b"), "the first one began again, and then comes the second");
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

#[test]
fn what_plays_next_is_on_top_and_apart_from_suno() {
    let dir = std::env::temp_dir().join(format!("next-{}", std::process::id()));
    let (a, b) = (dir.join("a.wav"), dir.join("b.wav"));
    [&a, &b].iter().for_each(|f| write_file(f, b"x", false).unwrap());
    let mut l = Library::at(&dir);
    l.songs = vec![Song { id: "suno".into(), title: "Old".into(), ..Default::default() }];
    let first = l.play_next(&a, "Calm", 60.0).unwrap();
    let second = l.play_next(&b, "Calmer", 70.0).unwrap();
    let titles = |l: &Library| l.find("").iter().map(|s| s.title.clone()).collect::<Vec<_>>();
    assert_eq!(titles(&l), ["Calmer", "Calm", "Old"]);
    assert_eq!((l.after(&second).unwrap().id.as_str(), l.after(&first)), (first.as_str(), None));
    assert_eq!(l.play_next(&a, "Calm again", 61.0).unwrap(), first, "the same file is not listed twice");
    // Whatever Suno says about its own songs, these stay, and never end up among them.
    l.keep(&HashSet::new());
    l.save().unwrap();
    let mut l = Library::at(&dir);
    assert_eq!((titles(&l), l.songs.len()), (vec!["Calm again".to_string(), "Calmer".into()], 0));
    assert!(l.is_mine(&first) && !l.is_mine("suno") && l.file(&first) == a);
    l.not_next(&first).unwrap();
    assert!(a.is_file() && titles(&l) == ["Calmer"], "only off the list");
    std::fs::remove_file(&b).unwrap();
    assert!(titles(&l).is_empty(), "what is gone isn't offered");
    std::fs::remove_dir_all(dir).unwrap();
}
