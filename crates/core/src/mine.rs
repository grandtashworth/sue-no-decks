//! My samples: what is taken out of a person's own songs, to use again in new ones. It doesn't
//! matter where a song comes from. One the listener split and one described by a song sheet are
//! the same here: notes, and the tracks they were heard on.
//!
//! Each song gets a folder in `sounds/mine`, laid out like the packs, so a drum or a bass from an
//! old song can play a new one: `patterns`, `loops`, one folder for each drum, and one with notes
//! for each instrument.

use crate::audio::{Clip, RATE};
use crate::pattern::{self, Pattern};
use crate::{Fault, files, pressure, replay, shelf, write_file};
use decks_score::{BAR, Kind, Note, Part, Song, read_midi};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A song as it comes in: what was played, and the tracks it is on, by the names of the parts.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Raw {
    pub song: Song,
    pub tracks: BTreeMap<String, PathBuf>,
}

pub fn folder() -> PathBuf {
    shelf::folder().join("mine")
}

fn kind(name: &str, drums: bool) -> Kind {
    let n = name.to_lowercase();
    let has = |l: &[&str]| l.iter().any(|w| n.contains(w));
    if drums || has(&["drum"]) {
        Kind::Drums
    } else if has(&["voc", "voice", "sing"]) {
        Kind::Voice
    } else if has(&["bass"]) {
        Kind::Bass
    } else if has(&["guitar", "gtr"]) {
        Kind::Guitar
    } else if has(&["piano", "key", "organ"]) {
        Kind::Keys
    } else {
        Kind::Other
    }
}

/// Where the beats are, for notes that come with a speed but no beats. The drums say it best: a
/// kick on the one, a snare on the two.
fn beats(tracks: &[decks_score::Track], bpm: f32) -> Vec<f32> {
    let all: Vec<(f32, u8, bool)> = tracks.iter().flat_map(|t| t.notes.iter().map(|n| (n.start, n.pitch, t.drums))).collect();
    let drums = all.iter().any(|n| n.2);
    let some: Vec<&(f32, u8, bool)> = all.iter().filter(|n| n.2 == drums).collect();
    let end = tracks.iter().flat_map(|t| &t.notes).map(|n| n.end).fold(0f32, f32::max);
    // How well the hits agree on one place in the beat, for speeds close to the one that was said.
    let fit = |b: f32| {
        let (mut x, mut y) = (0f32, 0f32);
        for n in &some {
            for (times, weight) in [(1.0, 1.0), (2.0, 0.6)] {
                let a = n.0 * b / 60.0 * times * std::f32::consts::TAU;
                if times == 1.0 {
                    x += a.cos() * weight;
                    y += a.sin() * weight;
                }
            }
        }
        ((x * x + y * y).sqrt(), y.atan2(x))
    };
    let tries = (-60..=60).map(|i| bpm * (1.0 + i as f32 * 0.0001));
    let best = tries.map(|b| (fit(b), b)).max_by(|a, b| a.0.0.total_cmp(&b.0.0));
    let ((_, turn), bpm) = best.unwrap_or(((0.0, 0.0), bpm));
    let beat = 60.0 / bpm;
    let first = (turn / std::f32::consts::TAU).rem_euclid(1.0) * beat;
    // Which of the four is the one.
    let mut votes = [0f32; BAR];
    for n in &some {
        let at = (n.0 - first) / beat;
        if (at - at.round()).abs() < 0.12 {
            let k = (at.round() as i64).rem_euclid(BAR as i64) as usize;
            match n.1 {
                35 | 36 if n.2 => {
                    votes[k] += 1.0;
                    votes[(k + 2) % BAR] += 0.4;
                }
                38 | 40 if n.2 => {
                    votes[(k + 3) % BAR] += 0.8;
                    votes[(k + 1) % BAR] += 0.8;
                }
                49 | 57 if n.2 => votes[k] += 2.0,
                _ if !n.2 => votes[k] += 0.3,
                _ => {}
            }
        }
    }
    let one = (0..BAR).max_by(|a, b| votes[*a].total_cmp(&votes[*b])).unwrap_or(0);
    let mut t = first + one as f32 * beat;
    while t - BAR as f32 * beat > -0.05 {
        t -= BAR as f32 * beat;
    }
    (0..).map(|i| t + i as f32 * beat).take_while(|b| *b < end + beat * 4.0).collect()
}

/// Read a song sheet, or a folder the listener filled.
pub fn raw(path: &Path) -> Result<Raw, Fault> {
    let cant = |e: &dyn std::fmt::Display| Fault::deck(format!("I can't read {}: {e}", path.display()));
    if path.join("SOURCE.json").is_file() {
        return source(path);
    }
    if path.is_dir() {
        let song: Song = serde_json::from_slice(
            &std::fs::read(path.join("notes.json"))
                .map_err(|_| Fault::deck(format!("{} has no notes.json. Split the song first", path.display())))?,
        )
        .map_err(|e| cant(&e))?;
        let mut tracks = BTreeMap::new();
        for e in std::fs::read_dir(path).map_err(|e| cant(&e))?.flatten() {
            let (p, stem) = (e.path(), e.path().file_stem().unwrap_or_default().to_string_lossy().to_lowercase());
            if files::kind(&p) != Some(files::Kind::Sound) || stem == "song" {
                continue;
            }
            for part in &song.parts {
                let name = part.name.to_lowercase();
                if name == stem || kind(&name, part.kind == Kind::Drums) == kind(&stem, false) && part.kind != Kind::Other {
                    tracks.insert(part.name.clone(), p.clone());
                }
            }
        }
        return Ok(Raw { song, tracks });
    }
    let sheet = replay::read(path)?;
    let score = sheet.score.as_ref().ok_or_else(|| Fault::deck("The sheet has no score, so there are no notes to find patterns in"))?;
    let lines = read_midi(&std::fs::read(score).map_err(|e| cant(&e))?)
        .ok_or_else(|| Fault::deck(format!("{} isn't a MIDI file I can read", score.display())))?;
    if sheet.bpm < 20.0 {
        return Err(Fault::deck("The sheet doesn't say how fast the song is (bpm)"));
    }
    let mut tracks = BTreeMap::new();
    for l in &lines {
        // Its own stem, or the one that the instrument with this line is on.
        let own = |n: &str| sheet.stems.iter().find(|s| s.0.eq_ignore_ascii_case(n)).map(|s| s.1);
        let player = sheet.instruments.iter().find(|p| p.tracks.iter().any(|t| t.eq_ignore_ascii_case(&l.name)));
        let by_kind = || sheet.stems.iter().find(|s| kind(s.0, false) == kind(&l.name, l.drums)).map(|s| s.1);
        if let Some(f) = own(&l.name).or_else(|| player.and_then(|p| p.tracks.iter().find_map(|t| own(t)))).or_else(by_kind) {
            tracks.insert(l.name.clone(), f.clone());
        }
    }
    let parts = lines.iter().map(|l| Part { name: l.name.clone(), kind: kind(&l.name, l.drums), notes: l.notes.clone() }).collect();
    Ok(Raw { song: Song { title: sheet.title.clone(), artist: String::new(), beats: beats(&lines, sheet.bpm), parts }, tracks })
}

/// A song that is on a shelf.
#[derive(Clone, Debug, PartialEq)]
pub struct Shelved {
    pub title: String,
    pub dir: PathBuf,
    /// Whose it is, if it isn't the person's own.
    pub other: Option<String>,
}

/// The songs taken apart so far, one's own first.
pub fn shelved(sounds: &Path) -> Vec<Shelved> {
    let mut out = Vec::new();
    for (shelf, own) in [("mine", true), ("others", false)] {
        let mut some: Vec<Shelved> = (std::fs::read_dir(sounds.join(shelf)).into_iter().flatten().flatten())
            .filter(|e| e.path().join("patterns").is_dir())
            .map(|e| {
                let pack: serde_json::Value =
                    std::fs::read(e.path().join("PACK.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
                let other = (!own).then(|| pack["credit"].as_str().unwrap_or("somebody").to_string());
                Shelved { title: e.file_name().to_string_lossy().into_owned(), dir: e.path(), other }
            })
            .collect();
        some.sort_by_key(|s| s.title.to_lowercase());
        out.extend(some);
    }
    out
}

/// The patterns of a song on a shelf, with any a person changed.
pub fn patterns(dir: &Path) -> Vec<(PathBuf, Pattern)> {
    let mut all: Vec<(PathBuf, Pattern)> = (std::fs::read_dir(dir.join("patterns")).into_iter().flatten().flatten())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "txt"))
        .filter_map(|p| Some((p.clone(), Pattern::read(&std::fs::read_to_string(&p).ok()?).ok()?)))
        .collect();
    // Drums first, then the low, then the rest, each in its own order.
    let rank = |k: Kind| [Kind::Drums, Kind::Bass, Kind::Guitar, Kind::Keys, Kind::Other, Kind::Voice].iter().position(|x| *x == k);
    let number = |n: &str| n.rsplit(' ').next().and_then(|d| d.parse::<u32>().ok()).unwrap_or(0);
    let head = |n: &str| n.rsplit_once(' ').map_or(n.to_string(), |x| x.0.to_string());
    all.sort_by_key(|(_, p)| (rank(p.kind), head(&p.name), number(&p.name)));
    all
}

/// The song it was taken from, if its tracks are still where they were.
pub fn source(dir: &Path) -> Result<Raw, Fault> {
    let b = std::fs::read(dir.join("SOURCE.json"))
        .map_err(|_| Fault::deck("I don't know any more what this was taken from. Take the song apart again"))?;
    let raw: Raw = serde_json::from_slice(&b).map_err(Fault::deck)?;
    match raw.tracks.values().find(|t| !t.is_file()) {
        Some(t) => Err(Fault::deck(format!("{} is gone. Take the song apart again", t.display()))),
        None => Ok(raw),
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Got {
    pub patterns: usize,
    pub loops: usize,
    pub hits: usize,
    pub notes: usize,
}

/// The pitch of a stretch of sound, if it is the note it should be or that note an octave up.
fn really(x: &[f32], pitch: u8) -> Option<u8> {
    let period = |p: u8| RATE as f32 / (440.0 * 2f32.powf((f32::from(p) - 69.0) / 12.0));
    let alike = |t: f32| -> f32 {
        let near = (t * 0.98) as usize..=(t * 1.02) as usize + 1;
        near.map(|t| {
            let n = x.len().saturating_sub(t);
            let (mut a, mut b, mut c) = (0f32, 1e-9f32, 1e-9f32);
            for i in 0..n {
                a += x[i] * x[i + t];
                b += x[i] * x[i];
                c += x[i + t] * x[i + t];
            }
            a / (b * c).sqrt()
        })
        .fold(-1f32, f32::max)
    };
    let own = alike(period(pitch));
    if own < 0.75 {
        return None;
    }
    let up = pitch.checked_add(12).filter(|p| *p < 128)?;
    Some(if alike(period(up)) > own - 0.02 { up } else { pitch })
}

/// The cleanest single sounds of a part: nothing else starts while they last.
fn singles(part: &Part, track: &Clip) -> Vec<(String, Clip)> {
    let folder = match part.kind {
        Kind::Voice => return Vec::new(),
        Kind::Drums => "",
        Kind::Bass => "bass",
        Kind::Guitar => "guitar",
        Kind::Keys => "keys",
        Kind::Other => "synth",
    };
    let mut notes: Vec<Note> = part.notes.clone();
    notes.sort_by(|a, b| a.start.total_cmp(&b.start));
    let drums = part.kind == Kind::Drums;
    let mut found: BTreeMap<u8, Vec<(f32, Clip)>> = BTreeMap::new();
    for (i, n) in notes.iter().enumerate() {
        let before = if drums {
            notes[..i].iter().map(|o| o.start).fold(-1f32, f32::max)
        } else {
            notes[..i].iter().map(|o| o.end - 0.06).fold(-1f32, f32::max)
        };
        let next = notes.get(i + 1).map_or(f32::MAX, |o| o.start);
        let end = if drums { next.min(n.start + 1.5) } else { next.min(n.end + 0.1).min(n.start + 4.0) };
        let long = end - n.start;
        if n.start - before < 0.05 || long < if drums { 0.12 } else { 0.22 } {
            continue;
        }
        let from = ((n.start - 0.004).max(0.0) * RATE as f32) as usize;
        let to = ((end - 0.008) * RATE as f32) as usize;
        if to >= track.frames.len() || from >= to {
            continue;
        }
        let c = track.slice(from..to);
        let top = c.frames.iter().flatten().fold(0f32, |a, b| a.max(b.abs()));
        if top < 0.02 {
            continue;
        }
        let pitch = if drums {
            n.pitch
        } else {
            let x: Vec<f32> = c.frames.iter().skip(RATE as usize / 25).take(RATE as usize / 7).map(|f| (f[0] + f[1]) * 0.5).collect();
            match really(&x, n.pitch) {
                Some(p) => p,
                None => continue,
            }
        };
        found.entry(pitch).or_default().push((long.min(0.8) * (0.3 + top), c));
    }
    let mut out = Vec::new();
    for (pitch, mut all) in found {
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (i, (_, mut c)) in all.into_iter().take(if drums { 4 } else { 2 }).enumerate() {
            let n = c.frames.len();
            c.fade(n - (RATE as usize / 40).min(n / 3)..n, true);
            c.normalise(0..n);
            let name = if drums {
                let d = replay::drum(pitch);
                format!("{d}/{d} {pitch}_r{}", i + 1)
            } else {
                format!("{folder}/{}/{pitch:03}_r{}", files::safe_name(&part.name.to_lowercase()), i + 1)
            };
            out.push((name, c));
        }
    }
    out
}

/// Take a song apart onto the shelf. Doing it again makes that song's folder new; what a person
/// changed or added there by hand is kept.
pub fn gather(raw: &Raw, shelf: &Path, other: Option<&str>, mut say: impl FnMut(&str)) -> Result<(PathBuf, Vec<Pattern>, Got), Fault> {
    let dir = shelf.join(files::safe_name(&raw.song.title));
    let made = dir.join("MADE.json");
    let old: Vec<(String, u64)> = std::fs::read(&made).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let size = |p: &Path| std::fs::metadata(p).map_or(0, |m| m.len());
    for (f, was) in &old {
        let p = dir.join(f);
        if Path::new(f).is_relative() && !f.contains("..") && size(&p) == *was {
            let _ = std::fs::remove_file(p);
        }
    }
    let (mut got, mut wrote) = (Got::default(), Vec::<String>::new());
    let mut save = |rel: String, bytes: Vec<u8>| -> Result<bool, Fault> {
        let to = dir.join(&rel);
        // Still there: a person changed it.
        if to.exists() {
            return Ok(false);
        }
        write_file(&to, &bytes, false).map_err(|e| Fault::deck(format!("Can't write {}: {e}", to.display())))?;
        wrote.push(rel);
        Ok(true)
    };
    // How hard each note was played is in the track, and patterns say it in capitals.
    let mut song = raw.song.clone();
    for p in &mut song.parts {
        if let Some(c) = raw.tracks.get(&p.name).and_then(|f| Clip::load(f).ok()) {
            pressure::mark(&c.frames, &mut p.notes, p.kind);
        }
    }
    let patterns = pattern::find(&song);
    let mut open: Option<(PathBuf, Clip)> = None;
    // Those on the same track one after the other, so that it is read once.
    let mut order: Vec<&Part> = raw.song.parts.iter().collect();
    order.sort_by_key(|p| raw.tracks.get(&p.name));
    for part in order {
        let name = part.name.to_uppercase();
        say(&format!("{} is taken apart", part.name.to_lowercase()));
        if let Some(f) = raw.tracks.get(&part.name).filter(|f| open.as_ref().is_none_or(|o| o.0 != **f)) {
            open = Some((f.clone(), Clip::load(f)?));
        }
        let track = raw.tracks.get(&part.name).and_then(|f| open.as_ref().filter(|o| o.0 == *f)).map(|o| &o.1);
        for p in patterns
            .iter()
            .filter(|p| p.kind == part.kind && p.name.strip_prefix(&name).is_some_and(|r| r.starts_with(' ') && r.split_whitespace().count() == 2))
        {
            let song = p.song();
            let base = format!("patterns/{}", files::safe_name(&p.name));
            save(format!("{base}.txt"), p.text().into_bytes())?;
            save(format!("{base}.mid"), decks_score::midi(&song))?;
            save(format!("{base}.gp5"), decks_score::gp5(&song))?;
            save(format!("{base}.musicxml"), decks_score::musicxml(&song).into_bytes())?;
            got.patterns += 1;
            if let Some(c) = track.and_then(|t| p.sound(t)) {
                save(format!("loops/{} {:.0} bpm.wav", files::safe_name(&p.name), p.bpm), c.wav()?)?;
                got.loops += 1;
            }
        }
        for (name, c) in track.map(|t| singles(part, t)).unwrap_or_default() {
            save(format!("{name}.wav"), c.wav()?)?;
            if part.kind == Kind::Drums { got.hits += 1 } else { got.notes += 1 }
        }
    }
    let pack = match other {
        None => serde_json::json!({ "name": format!("My samples: {}", raw.song.title), "credit": "you", "licence": "Your own song" }),
        Some(who) => {
            serde_json::json!({ "name": raw.song.title, "credit": who, "licence": "NOT YOURS: to practise with. Don't publish it or send it to Suno" })
        }
    };
    save("PACK.json".into(), serde_json::to_vec_pretty(&pack).map_err(Fault::deck)?)?;
    // What it was taken from, so the whole song can be played again later.
    save("SOURCE.json".into(), serde_json::to_vec(raw).map_err(Fault::deck)?)?;
    // And every note of it as text, to read, to change and to have played again.
    say("the script is written");
    let s = crate::rewrite::of(&dir, "")?;
    save("script.txt".into(), s.text().into_bytes())?;
    save("script.musicxml".into(), s.musicxml().into_bytes())?;
    save("script.mid".into(), decks_score::midi(&s.song()))?;
    let list: Vec<(String, u64)> = wrote.into_iter().map(|f| (f.clone(), size(&dir.join(&f)))).collect();
    write_file(&made, &serde_json::to_vec(&list).map_err(Fault::deck)?, false).map_err(Fault::deck)?;
    Ok((dir, patterns, got))
}

#[cfg(test)]
mod tests {
    use super::*;
    use decks_score::Track;

    fn note(start: f32, end: f32, pitch: u8) -> Note {
        Note { start, end, pitch, loud: 0.8 }
    }

    #[test]
    fn the_beat_is_found_from_the_drums() {
        // 100 beats a minute, the one at 0.35 s, and the sheet a little off.
        let hits = (0..64).map(|i| note(0.35 + i as f32 * 0.6, 0.4 + i as f32 * 0.6, if i % 2 == 0 { 36 } else { 38 }));
        let mut hits: Vec<Note> = hits.collect();
        hits.extend((0..8).map(|i| note(0.35 + i as f32 * 4.8, 1.0 + i as f32 * 4.8, 49)));
        let b = beats(&[Track { name: "Drums".into(), drums: true, notes: hits, ..Track::default() }], 100.3);
        assert!((b[0] - 0.35).abs() < 0.03 && (b[40] - b[0] - 24.0).abs() < 0.05, "{} {}", b[0], b[40] - b[0]);
    }

    #[test]
    fn a_song_goes_on_the_shelf_and_again_without_touching_what_was_changed() {
        let dir = std::env::temp_dir().join(format!("decks-mine-{}", std::process::id()));
        let track = dir.join("in/bass.wav");
        let mut c = Clip { frames: vec![[0.0; 2]; RATE as usize * 9] };
        let mut notes = Vec::new();
        for i in 0..16usize {
            let (t, p) = (0.5 + i as f32 * 0.5, [40u8, 43, 45, 38][i % 4]);
            let hz = 440.0 * 2f32.powf((f32::from(p) - 69.0) / 12.0);
            for k in 0..RATE as usize * 2 / 5 {
                let s = k as f32 / RATE as f32;
                let v: f32 = (1..6).map(|h| (std::f32::consts::TAU * hz * h as f32 * s).sin() / h as f32).sum();
                c.frames[(t * RATE as f32) as usize + k] = [v * 0.3; 2];
            }
            notes.push(note(t, t + 0.4, p));
        }
        std::fs::create_dir_all(track.parent().unwrap()).unwrap();
        c.save(&track).unwrap();
        let song = Song {
            title: "My Song".into(),
            artist: String::new(),
            beats: (0..18).map(|i| 0.5 + i as f32 * 0.5).collect(),
            parts: vec![Part { name: "Bass".into(), kind: Kind::Bass, notes }],
        };
        let raw = Raw { song, tracks: [("Bass".to_string(), track)].into() };
        let (home, patterns, got) = gather(&raw, &dir.join("shelf"), None, |_| {}).unwrap();
        assert_eq!(got, Got { patterns: 1, loops: 1, hits: 0, notes: 8 });
        assert_eq!((patterns[0].bars, patterns[0].places.len()), (1, 4));
        assert!(home.join("bass/bass/040_r1.wav").is_file(), "the note is known by its key");
        // All of it is there as text, and in another time too.
        let s = crate::rewrite::open(&home.join("script.txt")).unwrap();
        assert_eq!((s.lines.len(), s.lines[0].notes.len(), s.time), (1, 16, (4, 4)), "{}", s.text());
        let six = crate::rewrite::shelved(&home, (6, 8)).unwrap();
        assert_eq!(crate::rewrite::open(&six).unwrap().lines[0].notes.len(), 16);
        assert!(crate::rewrite::check(&s).marks[0].of > 90.0, "{}", crate::rewrite::check(&s).text());
        let mine = home.join("patterns/BASS RIFF 1.txt");
        std::fs::write(&mine, "changed").unwrap();
        gather(&raw, &dir.join("shelf"), None, |_| {}).unwrap();
        assert_eq!(std::fs::read_to_string(&mine).unwrap(), "changed");
        let on = shelved(&dir);
        assert!(on.is_empty(), "the shelf in this test has another name");
        std::fs::rename(dir.join("shelf"), dir.join("others")).unwrap();
        let on = shelved(&dir);
        assert_eq!((on[0].title.as_str(), on[0].other.as_deref()), ("My Song", Some("you")));
        assert!(super::patterns(&on[0].dir).is_empty(), "the changed one can't be read");
        assert_eq!(source(&on[0].dir).unwrap().song.parts[0].notes.len(), 16);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
