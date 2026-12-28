//! The players, one at a time. Each has a folder with versions of how they play, to be heard beside
//! a real one, and what the person said about each. Nobody is finished until the person says so, and
//! then they stay as they are.
//!
//! ```text
//! players/trumpet/player.json      its name, what it is, its place in the row
//! players/trumpet/real/*.wav       a real one, playing the same or something like it
//! players/trumpet/2/version.json   what is different
//! players/trumpet/2/*.wav          the same tunes in every version
//! players/trumpet/said.json        every word about it, never thrown away
//! ```

use crate::{Fault, write_file};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Said {
    pub version: usize,
    pub yes: bool,
    #[serde(default)]
    pub why: Vec<String>,
    #[serde(default)]
    pub words: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Version {
    pub number: usize,
    pub changed: String,
    /// The name of each tune, and its file.
    pub tunes: Vec<(String, PathBuf)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Member {
    pub folder: PathBuf,
    pub name: String,
    pub about: String,
    pub order: usize,
    pub real: Vec<(String, PathBuf)>,
    /// Newest first.
    pub versions: Vec<Version>,
    pub said: Vec<Said>,
}

#[derive(Default, Serialize, Deserialize)]
struct Card {
    name: String,
    #[serde(default)]
    about: String,
    #[serde(default)]
    order: usize,
}

#[derive(Default, Serialize, Deserialize)]
struct Change {
    #[serde(default)]
    changed: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    /// There is nothing to hear yet.
    Waiting,
    /// There is a version nobody has judged.
    Listen,
    /// It was sent back, and a new version is still to come.
    Again,
    Approved,
}

impl Member {
    pub fn state(&self) -> State {
        let Some(new) = self.versions.first() else { return State::Waiting };
        match self.said.iter().rev().find(|s| s.version == new.number) {
            _ if self.approved().is_some() => State::Approved,
            Some(_) => State::Again,
            None => State::Listen,
        }
    }

    /// The version that was approved, unless that was taken back.
    pub fn approved(&self) -> Option<usize> {
        self.said.last().filter(|s| s.yes).map(|s| s.version)
    }

    pub fn last(&self, version: usize) -> Option<&Said> {
        self.said.iter().rev().find(|s| s.version == version)
    }

    pub fn say(&mut self, said: Said) -> Result<(), Fault> {
        self.said.push(said);
        let text = serde_json::to_vec_pretty(&self.said).map_err(Fault::deck)?;
        write_file(&self.folder.join("said.json"), &text, false).map_err(Fault::deck)
    }
}

pub fn folder() -> PathBuf {
    crate::data_dir().join("players")
}

/// Who there is to work on, in this order, before anybody has a folder.
pub const ROW: [(&str, &str); 8] = [
    ("TRUMPET", "The tune on top. Breath, tongue and lips."),
    ("MARCHING CYMBALS", "A pair clashed by hand, not cymbals on a stand."),
    ("ELECTRIC GUITAR", "Two hands, a pick and a loud amplifier."),
    ("BASS GUITAR", "Fingers or a pick, tight with the drums."),
    ("DRUMS", "One person with two hands and two feet."),
    ("PIANO", "Ten fingers and a pedal."),
    ("STRINGS", "Bows that never stop between two notes."),
    ("CHOIR", "People breathing in together."),
];

fn json<T: Default + for<'a> Deserialize<'a>>(p: &Path) -> T {
    std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn tunes(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut l: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    l.retain(|p| crate::files::kind(p) == Some(crate::files::Kind::Sound));
    l.sort();
    // "1 slow tune.wav": the number only says in what order.
    let name = |p: &PathBuf| {
        let s = p.file_stem().unwrap_or_default().to_string_lossy().to_uppercase();
        s.trim_start_matches(|c: char| c.is_ascii_digit()).trim().to_string()
    };
    l.into_iter().map(|p| (name(&p), p)).collect()
}

pub fn load(root: &Path) -> Vec<Member> {
    let mut all: Vec<Member> = ROW
        .iter()
        .enumerate()
        .map(|(i, (name, about))| Member {
            folder: root.join(name.to_lowercase()),
            name: (*name).into(),
            about: (*about).into(),
            order: i,
            ..Default::default()
        })
        .collect();
    for dir in std::fs::read_dir(root).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        let card: Card = json(&dir.join("player.json"));
        let i = all.iter().position(|m| m.folder == dir).unwrap_or_else(|| {
            let name = dir.file_name().unwrap_or_default().to_string_lossy().to_uppercase();
            all.push(Member { folder: dir.clone(), name, order: all.len(), ..Default::default() });
            all.len() - 1
        });
        let m = &mut all[i];
        if !card.name.is_empty() {
            (m.name, m.order) = (card.name, card.order);
            m.about = if card.about.is_empty() { std::mem::take(&mut m.about) } else { card.about };
        }
        (m.real, m.said) = (tunes(&dir.join("real")), json(&dir.join("said.json")));
        m.versions = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let number = e.file_name().to_str()?.parse().ok()?;
                let change: Change = json(&e.path().join("version.json"));
                Some(Version { number, changed: change.changed, tunes: tunes(&e.path()) }).filter(|v| !v.tunes.is_empty())
            })
            .collect();
        m.versions.sort_by_key(|v| std::cmp::Reverse(v.number));
    }
    all.sort_by_key(|m| m.order);
    all
}

/// Hand in a new version: every sound in `from` is copied, and the person's own files stay where they are.
pub fn add(root: &Path, name: &str, from: &Path, changed: &str) -> Result<usize, Fault> {
    let all = load(root);
    let m = all.iter().find(|m| m.name.eq_ignore_ascii_case(name)).ok_or_else(|| {
        Fault::deck(format!("There is no player called {name}. There are: {}", all.iter().map(|m| m.name.as_str()).collect::<Vec<_>>().join(", ")))
    })?;
    if let Some(v) = m.approved() {
        return Err(Fault::deck(format!("{} is approved as version {v} and stays as it is. It can be opened again on the page PLAYERS", m.name)));
    }
    let files = tunes(from);
    if files.is_empty() {
        return Err(Fault::deck(format!("There are no sounds in {}", from.display())));
    }
    let number = m.versions.first().map_or(0, |v| v.number) + 1;
    // It only gets its number when it is whole, so nobody hears half of it.
    let (part, to) = (m.folder.join(format!("part-{number}")), m.folder.join(number.to_string()));
    std::fs::create_dir_all(&part).map_err(Fault::deck)?;
    for (_, f) in &files {
        std::fs::copy(f, part.join(f.file_name().unwrap_or_default())).map_err(Fault::deck)?;
    }
    let card = serde_json::to_vec_pretty(&Change { changed: changed.into() }).map_err(Fault::deck)?;
    write_file(&part.join("version.json"), &card, false).map_err(Fault::deck)?;
    std::fs::rename(&part, &to).map_err(Fault::deck)?;
    Ok(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_is_finished_when_the_person_says_so_and_then_stays() {
        let root = std::env::temp_dir().join(format!("decks-cast-{}", std::process::id()));
        let from = root.join("new");
        std::fs::create_dir_all(&from).unwrap();
        crate::audio::Clip { frames: vec![[0.1; 2]; 4800] }.save(&from.join("1 slow tune.wav")).unwrap();
        let root = root.join("players");
        let first = |r: &Path| load(r).remove(0);
        assert_eq!((first(&root).name.as_str(), first(&root).state()), ("TRUMPET", State::Waiting));
        assert_eq!(add(&root, "trumpet", &from, "breath").unwrap(), 1);
        let mut m = first(&root);
        assert_eq!((m.state(), m.versions[0].tunes[0].0.as_str(), m.versions[0].changed.as_str()), (State::Listen, "SLOW TUNE", "breath"));
        m.say(Said { version: 1, why: vec!["TOO STIFF".into()], ..Default::default() }).unwrap();
        assert_eq!(first(&root).state(), State::Again);
        assert_eq!(add(&root, "Trumpet", &from, "less stiff").unwrap(), 2);
        let mut m = first(&root);
        assert_eq!((m.state(), m.versions[0].number, m.last(1).unwrap().why[0].as_str()), (State::Listen, 2, "TOO STIFF"));
        m.say(Said { version: 2, yes: true, ..Default::default() }).unwrap();
        assert_eq!((first(&root).state(), first(&root).approved()), (State::Approved, Some(2)));
        assert!(add(&root, "trumpet", &from, "x").is_err(), "approved is approved");
        m.say(Said { version: 2, words: "open it again".into(), ..Default::default() }).unwrap();
        assert_eq!(add(&root, "trumpet", &from, "x").unwrap(), 3);
        assert_eq!(first(&root).said.len(), 3, "every word is kept");
        assert!(add(&root, "kazoo", &from, "x").is_err());
        std::fs::remove_dir_all(root.parent().unwrap()).unwrap();
    }
}
