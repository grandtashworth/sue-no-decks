//! The person's own drum sounds and strums: a folder of packs, sorted by what each file is called.
//! Nothing in it is ever changed.

use crate::audio::{Clip, RATE};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Kick,
    Snare,
    Clap,
    Hat,
    Open,
    Crash,
    Tom,
    Odd,
    /// One note of an instrument, counted as MIDI does: 33 is a low A.
    Note(u8),
    /// A whole chord on a guitar: its root, and whether it is minor.
    Strum(u8, bool),
}

#[derive(Clone, Debug)]
pub struct Sound {
    pub path: PathBuf,
    pub kind: Kind,
    /// Its path below the packs, in small letters.
    pub tags: String,
}

/// Which sounds may play.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum From {
    /// The packs whose licence is known.
    Free,
    /// The same, and first of all what came out of the person's own songs.
    Own,
    /// Everything, private packs too.
    All,
}

#[derive(Clone, Debug, Default)]
pub struct Shelf(pub Vec<Sound>, HashMap<String, HashSet<String>>, bool);

pub fn folder() -> PathBuf {
    crate::data_dir().join("sounds")
}

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

fn strum(name: &str) -> Option<Kind> {
    // "Csharp minor7b5_UP_02" is left out: only plain chords fit anywhere.
    let n = name.to_lowercase();
    let head = n.split('_').next()?.replace(' ', "");
    let (note, minor) = head.strip_suffix("minor").map(|n| (n, true)).or_else(|| head.strip_suffix("major").map(|n| (n, false)))?;
    let note = [("dflat", "csharp"), ("eflat", "dsharp"), ("gflat", "fsharp"), ("aflat", "gsharp"), ("bflat", "asharp")]
        .iter()
        .find_map(|(flat, sharp)| (*flat == note).then_some(*sharp))
        .unwrap_or(note);
    let i = ["c", "csharp", "d", "dsharp", "e", "f", "fsharp", "g", "gsharp", "a", "asharp", "b"].iter().position(|x| *x == note)?;
    Some(Kind::Strum(i as u8, minor))
}

/// What a sound is, from its name, or else from the folder it is in. Loops and grooves have their
/// own speed, so they aren't single hits.
pub fn sort(path: &str) -> Option<Kind> {
    let mut up = path.rsplit('/');
    let name = up.next()?;
    let stem = name.rsplit_once('.').map_or(name, |n| n.0);
    if let Some(k) = strum(stem) {
        return Some(k);
    }
    // tools/sounds.py has sorted these already: free/<pack>/<kind>/...
    let mut down = path.split('/');
    match down.next() {
        Some("inbox") => return None,
        Some("free" | "private" | "mine") => {
            return match down.nth(1)? {
                "kick" => Some(Kind::Kick),
                "snare" => Some(Kind::Snare),
                "clap" => Some(Kind::Clap),
                "hat" => Some(Kind::Hat),
                "open-hat" => Some(Kind::Open),
                "crash" => Some(Kind::Crash),
                "tom" => Some(Kind::Tom),
                "percussion" | "hits" => Some(Kind::Odd),
                // tools/mix.py puts the note first: 033_v2_r1.
                "bass" | "guitar" | "keys" | "organ" | "pads" | "synth" | "strings" | "wind" => stem.get(..3)?.parse().ok().map(Kind::Note),
                _ => None,
            };
        }
        _ => {}
    }
    let low = path.to_lowercase();
    if stem.contains('+')
        || ["loop", "groove", "bongolp", "flourish", "choke", "shapes/", "_fill", "demo", "blast", " bpm/"].iter().any(|w| low.contains(w))
    {
        return None;
    }
    let of = |text: &str| {
        let w = words(text);
        let has = |list: &[&str]| w.iter().any(|x| list.contains(&x.as_str()));
        let joined = w.join(" ");
        let hat = has(&["hat", "hats", "hh", "hihat", "hihats", "chh", "ohh", "hhclosed", "hhopen", "pedalhihat", "hho", "hhc"]);
        if hat && (has(&["open", "ohh", "hhopen", "hho", "o"]) || joined.contains("open")) {
            Some(Kind::Open)
        } else if hat || has(&["chh"]) {
            Some(Kind::Hat)
        } else if has(&["kick", "kicks", "bd", "bassdrum", "kik", "kck"]) || joined.contains("bass drum") || joined.contains("kick") {
            Some(Kind::Kick)
        } else if has(&["snare", "snares", "sd", "snr", "sn"]) || joined.contains("snare") {
            Some(Kind::Snare)
        } else if has(&["clap", "claps", "clp"]) {
            Some(Kind::Clap)
        } else if has(&["crash", "crashes", "crsh", "crs"]) || joined.contains("crash") {
            Some(Kind::Crash)
        } else if has(&["tom", "toms"]) {
            Some(Kind::Tom)
        } else if has(&[
            "shaker",
            "shakers",
            "shak",
            "bongo",
            "conga",
            "tamb",
            "tambourine",
            "cowbell",
            "perc",
            "percussion",
            "percs",
            "stab",
            "stabs",
            "splats",
            "whistle",
            "metal",
        ]) {
            Some(Kind::Odd)
        } else {
            None
        }
    };
    // The last two folders only: further up they name a whole pack.
    of(stem).or_else(|| up.take(2).find_map(of))
}

/// Who to thank for a sound, from the PACK.json that tools/sounds.py puts with every pack.
pub fn credit(sound: &Path) -> Option<String> {
    let pack = sound.ancestors().skip(1).take(8).find_map(|d| std::fs::read(d.join("PACK.json")).ok())?;
    let pack: serde_json::Value = serde_json::from_slice(&pack).ok()?;
    let of = |k: &str| pack[k].as_str().filter(|s| !s.is_empty() && *s != "unknown");
    let name = of("name")?;
    Some(match (of("licence"), of("credit")) {
        (Some(l), Some(by)) => format!("{name}, by {by}. {l}. {}", of("from").unwrap_or_default()).trim_end().to_string(),
        _ => format!("{name}: NOBODY KNOWS WHOSE THIS IS. Don't publish this song"),
    })
}

impl Shelf {
    pub fn read(root: &Path, from: From) -> Shelf {
        let mut out = Vec::new();
        let mut todo = match from {
            From::Free => vec![(root.join("free"), 0)],
            From::Own => vec![(root.join("free"), 0), (root.join("mine"), 0)],
            From::All => vec![(root.to_path_buf(), 0)],
        };
        // Songs by others are for practising with. They never get into a new song by themselves.
        let never = root.join("others");
        while let Some((dir, deep)) = todo.pop() {
            let Ok(list) = std::fs::read_dir(&dir) else { continue };
            for e in list.flatten() {
                let path = e.path();
                // Links to packs elsewhere count, and one that goes in circles ends soon.
                let Ok(meta) = std::fs::metadata(&path) else { continue };
                if meta.is_dir() {
                    // One that starts with a dot is still being made.
                    if deep < 7 && path != never && !e.file_name().to_string_lossy().starts_with('.') {
                        todo.push((path, deep + 1));
                    }
                    continue;
                }
                let ok = path.extension().is_some_and(|x| ["wav", "flac", "aif", "aiff"].iter().any(|k| x.eq_ignore_ascii_case(k)));
                if !ok || meta.len() > 3_000_000 {
                    continue;
                }
                let rel = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().into_owned();
                if let Some(kind) = sort(&rel) {
                    out.push(Sound { path, kind, tags: rel.to_lowercase() });
                }
            }
        }
        if from == From::Own {
            // Drums of one's own instead of the others, where there are any of that kind.
            let own = |s: &Sound| s.tags.starts_with("mine/");
            let have: Vec<Kind> = out.iter().filter(|s| own(s) && !matches!(s.kind, Kind::Note(_))).map(|s| s.kind).collect();
            out.retain(|s| own(s) || !have.contains(&s.kind));
        }
        // A disk lists files in any order, and the same seed has to give the same song.
        out.sort_by(|a, b| a.tags.cmp(&b.tags));
        let moods = std::fs::read(root.join("MOODS.json")).ok().and_then(|b| serde_json::from_slice::<HashMap<String, HashSet<String>>>(&b).ok());
        let small =
            |m: HashMap<String, HashSet<String>>| m.into_iter().map(|(k, v)| (k, v.into_iter().map(|p| p.to_lowercase()).collect())).collect();
        Shelf(out, moods.map_or_else(HashMap::new, small), from == From::Own)
    }

    /// An instrument to play on: notes a few steps apart, all from one. `like` says which, by the
    /// folder it is in, and with `any` another bass will do if there is none of those.
    pub fn instrument(&self, like: &str, any: bool, reach: std::ops::RangeInclusive<i32>, luck: usize) -> Vec<(i32, &Sound, Clip)> {
        let mut sets: std::collections::BTreeMap<&str, Vec<(i32, &Sound)>> = Default::default();
        for s in &self.0 {
            if let Kind::Note(n) = s.kind {
                sets.entry(s.tags.rsplit_once('/').map_or("", |t| t.0)).or_default().push((n.into(), s));
            }
        }
        // Stretched too far from where it was recorded, nothing sounds like itself.
        let (low, high) = (*reach.start(), *reach.end());
        // Ghost notes only go between others. Nothing can be played on them alone.
        sets.retain(|k, l| !k.ends_with("ghost") && l.iter().any(|n| n.0 <= low + 8) && l.iter().any(|n| n.0 >= high - 14));
        let mut suits: Vec<_> = sets.keys().copied().filter(|k| like.split('|').any(|w| !w.is_empty() && k.contains(w))).collect();
        // A bass of one's own is a bass, whatever it is called.
        let own = |k: &&str| k.starts_with("mine/") && (suits.contains(k) || any && k.contains("/bass"));
        let mine: Vec<_> = sets.keys().copied().filter(own).collect();
        if self.2 && !mine.is_empty() {
            suits = mine;
        }
        let from = if suits.is_empty() && any { sets.keys().copied().filter(|k| k.contains("/bass")).collect() } else { suits };
        let Some(set) = from.get(luck % from.len().max(1)).and_then(|k| sets.get(k)) else { return vec![] };
        let mut out: Vec<(i32, &Sound, Clip)> = Vec::new();
        for want in reach.step_by(3) {
            let Some(near) = set.iter().map(|n| n.0).min_by_key(|n| (n - want).abs()) else { continue };
            if out.iter().any(|o| o.0 == near) {
                continue;
            }
            let same: Vec<_> = set.iter().filter(|n| n.0 == near).collect();
            let s = same[luck / 7 % same.len()].1;
            if let Some(c) = Clip::load(&s.path).ok().and_then(|c| tidy(c, true)) {
                out.push((near, s, c));
            }
        }
        out
    }

    /// Whether there is an instrument in this folder.
    pub fn has(&self, dir: &str) -> bool {
        self.0.iter().any(|s| matches!(s.kind, Kind::Note(_)) && s.tags.rsplit_once('/').is_some_and(|t| t.0 == dir))
    }

    /// Every pitch in a folder once. For what an instrument does besides playing long notes.
    pub fn beside(&self, dir: &str, luck: usize) -> Vec<(i32, Clip)> {
        let mut all: std::collections::BTreeMap<i32, Vec<&Sound>> = Default::default();
        for s in &self.0 {
            if let (Kind::Note(n), Some((d, _))) = (s.kind, s.tags.rsplit_once('/'))
                && d == dir
            {
                all.entry(n.into()).or_default().push(s);
            }
        }
        // As with the long ones, a recording every three half notes will do.
        let mut last = i32::MIN;
        all.into_iter()
            .filter(|(k, _)| {
                *k >= last.saturating_add(3) && {
                    last = *k;
                    true
                }
            })
            .filter_map(|(k, l)| Some((k, tidy(Clip::load(&l[luck % l.len()].path).ok()?, true)?)))
            .collect()
    }

    /// One of a kind, suited to the music if there is one. Beside `near`, if that has one too, so
    /// a drum kit is mostly one kit.
    pub fn pick<'a>(&'a self, kind: Kind, like: &str, near: Option<&str>, mood: &str, luck: usize) -> Option<(&'a Sound, Clip)> {
        let all: Vec<&Sound> = self.0.iter().filter(|s| s.kind == kind).collect();
        let close: Vec<_> = all.iter().copied().filter(|s| near.is_some_and(|n| pack(n) == pack(&s.tags))).collect();
        let suits: Vec<_> = all.iter().copied().filter(|s| like.split('|').any(|w| !w.is_empty() && s.tags.contains(w))).collect();
        // Those that have the mood come first, even from another kit.
        let has = self.1.get(mood);
        let felt = |l: &[&'a Sound]| -> Vec<&'a Sound> { l.iter().copied().filter(|s| has.is_some_and(|m| m.contains(&s.tags))).collect() };
        let from = [felt(&close), felt(&suits), felt(&all), close, suits, all].into_iter().find(|l| !l.is_empty())?;
        // Some files are broken or empty. Try a few before giving up.
        (0..6).find_map(|i| {
            let s = from[(luck + i * 7) % from.len()];
            tidy(Clip::load(&s.path).ok()?, matches!(kind, Kind::Strum(..) | Kind::Crash)).map(|c| (s, c))
        })
    }
}

/// The kit a sound belongs to. In a sorted pack the folder of its kind comes between the pack and
/// the kit.
fn pack(tags: &str) -> String {
    let p: Vec<&str> = tags.split('/').collect();
    match p[..] {
        ["free" | "private" | "mine", name, _, kit, _, ..] => format!("{name}/{kit}"),
        ["free" | "private" | "mine", name, ..] => name.to_string(),
        _ => p[..p.len().min(2)].join("/"),
    }
}

/// Starts at once, is as loud as the others and isn't too long.
fn tidy(mut c: Clip, long: bool) -> Option<Clip> {
    let top = c.frames.iter().fold(0f32, |m, f| m.max(f[0].abs()).max(f[1].abs()));
    if top < 0.01 {
        return None;
    }
    let start = c.frames.iter().position(|f| f[0].abs().max(f[1].abs()) > top * 0.03)?;
    c.frames.drain(..start);
    let most = RATE as usize * if long { 4 } else { 1 };
    c.frames.truncate(most);
    if c.frames.len() < RATE as usize / 100 {
        return None;
    }
    let (n, end) = (c.frames.len(), (c.frames.len() / 5).min(RATE as usize / 5));
    for (i, f) in c.frames.iter_mut().enumerate() {
        let g = ((n - i) as f32 / end as f32).min(1.0) / top;
        *f = [f[0] * g, f[1] * g];
    }
    Some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_says_what_a_sound_is() {
        for (p, k) in [
            ("Kits/Snares/snares02 samples/echo gun snare.wav", Kind::Snare),
            ("Kits/Drum Machines/909 Kit 01 samples/909 kick4.wav", Kind::Kick),
            ("Kits/Hi Hats/HIHAT HOUSE 03 samples/D2 HH2-112.WAV", Kind::Hat),
            ("H/HardElectro1/Hard_Hse_OHH_1.flac", Kind::Open),
            ("H/Millo/hhopen_04.flac", Kind::Open),
            ("H/Millo/bd_04.flac", Kind::Kick),
            ("H/Pearl/SabianCrash-Soft.wav", Kind::Crash),
            ("Kits/Claps/claps01 samples/x 017.wav", Kind::Clap),
            ("H/x/86335__zgump__tom-0105.wav", Kind::Tom),
            ("H/Strums/Aminor_DOWN_00.flac", Kind::Strum(9, true)),
            ("H/Strums/Csharp major_UP_02.flac", Kind::Strum(1, false)),
            ("free/Guitar Strums/chords/Bflat major_00.flac", Kind::Strum(10, false)),
            ("free/BJA Pacific/open-hat/HH_09.aiff", Kind::Open),
            ("private/Kits/kick/Drum Machines/909 Kit/x 01.wav", Kind::Kick),
        ] {
            assert_eq!(sort(p), Some(k), "{p}");
        }
        assert_eq!(sort("free/Growlybass/bass/notes/033_v5_r1.flac"), Some(Kind::Note(33)));
        assert_eq!(sort("free/Growlybass/bass/noise.flac"), None);
        for p in [
            "R/90 BPM/90_HH_TripGroove_04.wav",
            "R/One Shots/kick+HH_01.wav",
            "H/Eminor7b5_DOWN_00.flac",
            "A/Pads/Mod Pad 03.wav",
            "inbox/New/kick.wav",
            "free/Rumpf Kit/loops/kick.flac",
        ] {
            assert_eq!(sort(p), None, "{p}");
        }
        assert_eq!(pack("private/kits/kick/drum machines/909 kit/x.wav"), pack("private/kits/hat/drum machines/909 kit/y.wav"));
        assert_ne!(pack("private/kits/kick/drum machines/909 kit/x.wav"), pack("private/kits/hat/hats/y.wav"));
    }

    #[test]
    fn only_free_packs_unless_asked_and_everybody_is_named() {
        let root = std::env::temp_dir().join(format!("decks-shelf-{}", std::process::id()));
        for (pack, about) in [
            ("free/A", r#"{"name":"A","licence":"CC0 1.0","credit":"Ann","from":"x"}"#),
            ("private/B", r#"{"name":"B","licence":"unknown","credit":""}"#),
            ("free/.C", "{}"),
            ("mine/My Song", r#"{"name":"My samples: My Song","licence":"Your own song","credit":"you"}"#),
            ("others/Theirs", "{}"),
        ] {
            let kick = root.join(pack).join("kick");
            std::fs::create_dir_all(&kick).unwrap();
            std::fs::write(kick.join("1.wav"), b"x").unwrap();
            std::fs::write(root.join(pack).join("PACK.json"), about).unwrap();
        }
        let got = |from| Shelf::read(&root, from).0.iter().map(|s| s.tags.clone()).collect::<Vec<_>>();
        assert_eq!(got(From::Free), ["free/a/kick/1.wav"]);
        assert_eq!(got(From::Own), ["mine/my song/kick/1.wav"], "one's own kick instead of the others");
        assert_eq!(got(From::All), ["free/a/kick/1.wav", "mine/my song/kick/1.wav", "private/b/kick/1.wav"], "never somebody else's song");
        assert_eq!(credit(&root.join("free/A/kick/1.wav")).unwrap(), "A, by Ann. CC0 1.0. x");
        assert!(credit(&root.join("private/B/kick/1.wav")).unwrap().contains("Don't publish"));
        std::fs::remove_dir_all(root).unwrap();
    }
}
