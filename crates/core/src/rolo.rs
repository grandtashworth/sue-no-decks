//! The sound library as a box of cards: one card for each sound, in drawers, from A to Z. A sound that was
//! recorded many times, softer and louder, is one card, and so is an instrument with all of its notes.

use crate::audio::Clip;
use crate::noise;
use crate::replay::{electronic, fields, layer};
use crate::{Fault, files};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The drawers: what is written on them, and what the catalogue calls what is in them.
pub const DRAWERS: [(&str, &[&str]); 29] = [
    ("BEATS", &[]),
    ("KICKS", &["kick"]),
    ("SNARES", &["snare"]),
    ("CLAPS", &["clap"]),
    ("HI-HATS", &["hat", "open-hat"]),
    ("CYMBALS", &["crash", "ride"]),
    ("TOMS", &["tom"]),
    ("PERCUSSION", &["percussion"]),
    ("LOOPS", &["loops"]),
    ("BASS", &["bass"]),
    ("GUITARS", &["guitar", "chords"]),
    ("KEYS", &["keys", "organ"]),
    ("STRINGS", &["strings"]),
    ("HORNS + WIND", &["wind"]),
    ("SYNTHS", &["synth", "pads"]),
    ("VOICES", &["voices"]),
    ("PEOPLE", &["people"]),
    ("ANIMALS", &["animals"]),
    ("WEATHER + WATER", &["nature"]),
    ("STREET + TRAVEL", &["traffic"]),
    ("MACHINES", &["machines"]),
    ("HOUSE + THINGS", &["house"]),
    ("BANGS", &["bangs"]),
    ("PLACES", &["places"]),
    ("MUSIC BITES", &["bites"]),
    ("HITS + EFFECTS", &["hits", "effects"]),
    ("ODD THINGS", &["other"]),
    ("MY OWN", &[]),
    ("DESK-MADE", &[]),
];
/// The takes of a beat, in this order.
pub const PARTS: [&str; 4] = ["all of it", "drums", "bass", "tune"];
const OWN: usize = DRAWERS.len() - 2;
pub const MADE: usize = DRAWERS.len() - 1;

/// What is on a drawer.
pub fn drawer(i: usize) -> &'static str {
    DRAWERS.get(i).map_or("", |d| d.0)
}

pub const ALL: usize = DRAWERS.len();

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// The same for as long as the sound is where it is. Favourites are kept by it.
    pub key: String,
    pub name: String,
    pub drawer: usize,
    pub pack: String,
    /// Below the sounds. More than one if there are other takes. Empty if it is made here.
    pub files: Vec<String>,
    pub seconds: f32,
    pub licence: String,
    /// Which of the noises.
    pub made: Option<usize>,
    /// Somebody recorded it, and no machine made it.
    pub real: bool,
    /// What is searched.
    pub words: String,
}

impl Card {
    /// A letter of the alphabet, or # for the rest.
    pub fn letter(&self) -> char {
        self.name.chars().next().map(|c| c.to_ascii_uppercase()).filter(char::is_ascii_uppercase).unwrap_or('#')
    }

    /// Whether it may be in something that others hear.
    pub fn free(&self) -> bool {
        self.made.is_some() || self.drawer == OWN || self.licence != "unknown"
    }

    /// Its sound. `take` goes through the other recordings of it.
    pub fn sound(&self, root: &Path, take: usize) -> Result<Clip, Fault> {
        if let Some(i) = self.made {
            return Ok(noise::think(noise::SOUNDS[i].name(), 6.0, 0.6, take as u32).0);
        }
        let file = self.files.get(take % self.files.len().max(1)).ok_or_else(|| Fault::deck(format!("{} has no sound", self.name)))?;
        Clip::load(&root.join(file))
    }

    pub fn has(&self, words: &[String]) -> bool {
        words.iter().all(|w| self.words.contains(w.as_str()))
    }
}

/// Numbers by how large they are, letters whether large or small: Kick 2 comes before Kick 10.
fn order(name: &str) -> Vec<(u8, u64, String)> {
    let mut out: Vec<(u8, u64, String)> = vec![];
    for c in name.to_lowercase().chars() {
        match (c.to_digit(10), out.last_mut()) {
            (Some(d), Some((0, n, _))) => *n = n.saturating_mul(10).saturating_add(d.into()),
            (Some(d), _) => out.push((0, d.into(), String::new())),
            (None, Some((1, _, s))) => s.push(c),
            (None, _) => out.push((1, 0, c.into())),
        }
    }
    // Names that begin with a number come last.
    if out.first().is_some_and(|o| o.0 == 0) {
        out.insert(0, (2, 0, String::new()));
    }
    out
}

/// What a file is called, for somebody who reads it: `mod-EnvFol_808_BD` is Mod EnvFol 808 Kick.
fn readable(stem: &str) -> String {
    const SHORT: [(&str, &str); 14] = [
        ("BD", "Kick"),
        ("SD", "Snare"),
        ("SN", "Snare"),
        ("HH", "Hi-hat"),
        ("CH", "Closed hat"),
        ("CHH", "Closed hat"),
        ("OH", "Open hat"),
        ("OHH", "Open hat"),
        ("CP", "Clap"),
        ("CB", "Cowbell"),
        ("LT", "Low tom"),
        ("MT", "Mid tom"),
        ("HT", "High tom"),
        ("CY", "Cymbal"),
    ];
    // Freesound puts a number and a person in front.
    let stem = stem.rsplit("__").next().unwrap_or(stem);
    // And some put the name of the whole pack in front of every sound.
    let stem = stem.rsplit(" - ").next().unwrap_or(stem);
    let words: Vec<&str> = stem.split(|c: char| c == '_' || c == '-' || c.is_whitespace()).filter(|w| !w.is_empty()).collect();
    let words = words.iter().enumerate().filter(|(i, w)| {
        // A number that only says where in the folder it was.
        !(*i == 0 && words.len() > 1 && w.len() >= 3 && w.starts_with('0') && w.chars().all(|c| c.is_ascii_digit()))
    });
    let all: Vec<&str> = words.map(|(_, w)| SHORT.iter().find(|s| s.0 == *w).map_or(*w, |s| s.1)).collect();
    let mut name = all.join(" ");
    if let Some(c) = name.get(..1) {
        name = c.to_uppercase() + &name[1..];
    }
    name
}

/// The name without what only says which of many takes it is: `slap_v2_rr1_Mid` is `slap`.
fn takes(stem: &str) -> String {
    let count = |w: &str, k: &str| w.to_lowercase().strip_prefix(k).is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    if !stem.split('_').any(|w| count(w, "rr")) {
        return stem.into();
    }
    let plain =
        |w: &&str| !(count(w, "rr") || count(w, "v") || count(w, "vl") || matches!(w.to_lowercase().as_str(), "main" | "sum" | "mid" | "dyn"));
    stem.split('_').filter(plain).collect::<Vec<_>>().join("_")
}

fn letters(s: &str) -> bool {
    s.chars().filter(|c| c.is_alphabetic()).count() > 1
}

/// Every card there is, from A to Z.
pub fn read(root: &Path) -> Vec<Card> {
    let mut all: BTreeMap<String, (Card, Vec<(u32, String)>)> = BTreeMap::new();
    let text = std::fs::read_to_string(root.join("CATALOGUE.csv")).unwrap_or_default();
    let mut lines = text.lines();
    let head = fields(lines.next().unwrap_or_default());
    let at = |k: &str| head.iter().position(|h| h == k).unwrap_or(usize::MAX);
    let (path, pack, kind, seconds, licence) = (at("path"), at("pack"), at("kind"), at("seconds"), at("licence"));
    for f in lines.map(fields) {
        let get = |i: usize| f.get(i).map_or("", String::as_str);
        let (file, sort) = (get(path), get(kind));
        let Some(d) = DRAWERS.iter().position(|d| d.1.contains(&sort)) else { continue };
        let (one, loud, turn) = layer(file);
        let (folder, stem) = one.rsplit_once('/').unwrap_or(("", one));
        // The notes of an instrument are numbers, and all of them are one card.
        let note = stem.parse::<i32>().ok().filter(|n| stem.len() == 3 && (12..=120).contains(n) && (9..=15).contains(&d));
        let (key, name) = match note {
            Some(_) => {
                // Below the pack: its kind, and then who it is and how it is played.
                let who: Vec<&str> = folder.split('/').skip(3).filter(|w| !matches!(*w, "notes" | "ord")).collect();
                let who = readable(&who.join(" "));
                (folder.to_string(), if letters(&who) { who } else { get(pack).to_string() })
            }
            None => {
                let stem = &takes(stem);
                let name = readable(stem);
                (format!("{folder}/{stem}"), if letters(&name) { name } else { format!("{} {name}", readable(sort)) })
            }
        };
        // Neither the lowest nor the softest is how somebody wants to hear it first.
        let middle = if d == 9 { 36 } else { 57 };
        let rank = note.map_or(0, |n| n.abs_diff(middle) * 1000) + 100u32.saturating_sub(loud) * 10 + turn.min(9);
        let card = || Card {
            key: key.clone(),
            name: name.trim().to_string(),
            drawer: d,
            pack: get(pack).into(),
            files: vec![],
            seconds: get(seconds).parse().unwrap_or(0.0),
            licence: get(licence).into(),
            made: None,
            real: true,
            words: String::new(),
        };
        let c = all.entry(key.clone()).or_insert_with(|| (card(), vec![]));
        if c.1.iter().all(|t| rank < t.0) {
            c.0.seconds = get(seconds).parse().unwrap_or(0.0);
        }
        c.1.push((rank, file.into()));
    }
    let mut out: Vec<Card> = all
        .into_values()
        .map(|(mut c, mut f)| {
            f.sort();
            c.files = f.into_iter().map(|f| f.1).collect();
            c
        })
        .collect();
    let mut own = vec![];
    sounds_below(&root.join("mine"), 0, &mut own);
    for p in own {
        let Ok(file) = p.strip_prefix(root) else { continue };
        let file = file.to_string_lossy().into_owned();
        let from = file.split('/').nth(1).unwrap_or("").to_string();
        let name = readable(&p.file_stem().unwrap_or_default().to_string_lossy());
        out.push(Card {
            key: file.clone(),
            name: if letters(&name) { name } else { format!("{from} {name}") },
            drawer: OWN,
            pack: from,
            files: vec![file],
            seconds: 0.0,
            licence: "yours".into(),
            made: None,
            real: true,
            words: String::new(),
        });
    }
    let mut beats = vec![];
    sounds_below(&root.join("beats"), 0, &mut beats);
    beats.sort();
    for p in beats.iter().filter(|p| !p.to_string_lossy().contains(" - ")) {
        let (Some(name), Some(kind)) = (p.file_stem().map(|n| n.to_string_lossy()), p.parent().and_then(Path::file_name)) else { continue };
        let part = |k: &&str| p.with_file_name(format!("{name} - {k}.{}", p.extension().unwrap_or_default().to_string_lossy()));
        let files = std::iter::once(p.clone()).chain(PARTS[1..].iter().map(part).filter(|p| p.exists()));
        let files: Vec<String> = files.filter_map(|p| Some(p.strip_prefix(root).ok()?.to_string_lossy().into_owned())).collect();
        out.push(Card {
            key: files[0].clone(),
            name: name.into_owned(),
            drawer: 0,
            pack: kind.to_string_lossy().into_owned(),
            files,
            seconds: 0.0,
            licence: "yours".into(),
            made: None,
            real: true,
            words: String::new(),
        });
    }
    for (i, s) in noise::SOUNDS.iter().enumerate() {
        out.push(Card {
            key: format!("made/{}", s.name()),
            name: readable(s.name()),
            drawer: MADE,
            pack: "MADE BY THE DESK".into(),
            files: vec![],
            seconds: 6.0,
            licence: "yours".into(),
            made: Some(i),
            real: false,
            words: String::new(),
        });
    }
    for c in &mut out {
        let more = c.made.map_or(String::new(), |i| format!("{} {}", noise::SOUNDS[i].group, noise::SOUNDS[i].words));
        c.words = format!("{} {} {} {more}", c.name, c.pack, drawer(c.drawer)).to_lowercase();
        // The beats that aren't said to be real were made with machines.
        c.real = match c.drawer {
            0 => c.pack.starts_with("BLUES"),
            OWN => true,
            MADE => false,
            _ => {
                let said = ["808", "909", "synth", "sine", "sfxr"].iter().any(|w| c.words.contains(w));
                !said && !c.files.first().is_some_and(|f| electronic(f)) && drawer(c.drawer) != "SYNTHS"
            }
        };
    }
    out.sort_by_cached_key(|c| (order(&c.name), c.key.clone()));
    out
}

fn sounds_below(dir: &Path, deep: usize, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() && deep < 5 {
            sounds_below(&p, deep + 1, out);
        } else if files::kind(&p).is_some() {
            out.push(p);
        }
    }
}

/// What somebody marked, and what they took last. Newest first.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Marks {
    pub favourites: Vec<String>,
    pub used: Vec<String>,
    /// What machines made is there as well.
    pub machines: bool,
}

impl Marks {
    pub fn read(file: &Path) -> Result<Marks, Fault> {
        match std::fs::read(file) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| Fault::deck(format!("The favourites can't be read, so they are left alone: {e}"))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Marks::default()),
            Err(e) => Err(Fault::deck(format!("The favourites can't be read: {e}"))),
        }
    }

    /// Change what is there now, which another desk may have written.
    pub fn change(file: &Path, how: impl FnOnce(&mut Marks)) -> Result<Marks, Fault> {
        let mut m = Marks::read(file)?;
        how(&mut m);
        crate::write_file(file, &serde_json::to_vec_pretty(&m).unwrap_or_default(), false)
            .map_err(|e| Fault::deck(format!("The favourites can't be saved: {e}")))?;
        Ok(m)
    }

    pub fn turn(&mut self, key: &str) {
        let n = self.favourites.len();
        self.favourites.retain(|k| k != key);
        if self.favourites.len() == n {
            self.favourites.insert(0, key.into());
        }
    }

    pub fn took(&mut self, key: &str) {
        self.used.retain(|k| k != key);
        self.used.insert(0, key.into());
        self.used.truncate(60);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_recordings_are_one_card_in_the_right_drawer() {
        let dir = std::env::temp_dir().join(format!("decks-rolo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let row = |p: &str, pack: &str, k: &str, l: &str| format!("{p},free,{pack},{k},1.5,,44100,2,1,{l},1,1,1,x\n");
        let text = String::from("path,half,pack,kind,seconds,bpm,rate,channels,bytes,licence,bright,rings,rough,sha256\n")
            + &row("free/A/kick/Kick 10.wav", "A", "kick", "CC0")
            + &row("free/A/kick/Kick 2.wav", "A", "kick", "CC0")
            + &row("free/A/snare/big_v1_r1.flac", "A", "snare", "CC0")
            + &row("free/A/snare/big_v9_r2.flac", "A", "snare", "CC0")
            + &row("free/A/hat/007.flac", "A", "hat", "CC0")
            + &row("free/A/kick/12__somebody__x_808_BD.wav", "A", "kick", "unknown")
            + &row("free/Growly/bass/fat/notes/028_v1_r1.flac", "Growly", "bass", "CC0")
            + &row("free/Growly/bass/fat/notes/036_v3_r1.flac", "Growly", "bass", "CC0");
        std::fs::write(dir.join("CATALOGUE.csv"), text).unwrap();
        std::fs::create_dir_all(dir.join("beats/HIP HOP")).unwrap();
        for f in ["Trap 1, 142 BPM", "Trap 1, 142 BPM - drums", "Trap 1, 142 BPM - tune"] {
            std::fs::write(dir.join(format!("beats/HIP HOP/{f}.flac")), "").unwrap();
        }
        let all = read(&dir);
        let in_it = |d: &str| all.iter().filter(|c| drawer(c.drawer) == d).map(|c| c.name.as_str()).collect::<Vec<_>>();
        assert_eq!(in_it("KICKS"), ["Kick 2", "Kick 10", "X 808 Kick"]);
        assert_eq!((in_it("SNARES"), in_it("HI-HATS"), in_it("BASS")), (vec!["Big"], vec!["Hat 007"], vec!["Fat"]));
        assert_eq!(in_it("BEATS"), ["Trap 1, 142 BPM"]);
        let one = |n: &str| all.iter().find(|c| c.name == n).unwrap();
        assert_eq!(one("Big").files[0], "free/A/snare/big_v9_r2.flac");
        assert_eq!(one("Fat").files, ["free/Growly/bass/fat/notes/036_v3_r1.flac", "free/Growly/bass/fat/notes/028_v1_r1.flac"]);
        assert_eq!(one("Trap 1, 142 BPM").files.len(), 3);
        assert!(one("Trap 1, 142 BPM").free() && one("Big").free() && !one("X 808 Kick").free());
        assert_eq!(in_it("DESK-MADE").len(), noise::SOUNDS.len());
        assert!(one("Big").real && !one("X 808 Kick").real && !one("Trap 1, 142 BPM").real && !one("Air horn").real);
        assert!(all.iter().any(|c| c.name == "Air horn" && c.letter() == 'A' && c.has(&["reggae".into()])));
        assert!(all.iter().all(|c| !drawer(c.drawer).is_empty() && !c.name.is_empty()));
        // A star goes on and off, and two desks don't lose each other's.
        let file = dir.join("favourites.json");
        Marks::change(&file, |m| m.turn("a")).unwrap();
        Marks::change(&file, |m| m.turn("b")).unwrap();
        assert_eq!(Marks::change(&file, |m| m.turn("a")).unwrap().favourites, ["b"]);
        std::fs::write(&file, "{ broken").unwrap();
        assert!(Marks::change(&file, |m| m.turn("c")).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ broken");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Only where the sounds are.
    #[test]
    fn the_real_box_is_in_order() {
        let root = crate::shelf::folder();
        if !root.join("CATALOGUE.csv").exists() {
            return;
        }
        let all = read(&root);
        for d in 0..ALL {
            let n: Vec<_> = all.iter().filter(|c| c.drawer == d).collect();
            println!(
                "{:16} {:5}  {}",
                drawer(d),
                n.len(),
                n.iter().step_by(n.len().div_ceil(6).max(1)).map(|c| c.name.as_str()).collect::<Vec<_>>().join(" | ")
            );
        }
        let mut keys: Vec<_> = all.iter().map(|c| &c.key).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), all.len());
        assert!(all.iter().all(|c| c.name.len() > 1));
    }
}
