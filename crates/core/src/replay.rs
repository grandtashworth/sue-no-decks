//! Plays a song again on recorded instruments. A song sheet (docs/song-sheet.md) says what plays,
//! a MIDI file which notes, and the song's own separate tracks how loud each was. The voice stays
//! the one from the song. Only sounds whose licence is known are used.

use crate::audio::{Biquad, Clip, Frame, RATE, resample};
use crate::fx::{self, Effect};
use crate::hear::{self, Heard};
use crate::jury;
use crate::pedals::{self, Board};
use crate::pressure::{self, Felt};
use crate::recipe::RECIPES;
use crate::touch::{self, Hand, How, Sound, Take, Way};
use crate::{Fault, shelf};
use decks_score::{Note, Song, Track};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Debug, Deserialize)]
pub struct Sheet {
    pub title: String,
    /// Only needed to find patterns: the score has its own times.
    #[serde(default)]
    pub bpm: f32,
    #[serde(default)]
    pub music: String,
    #[serde(default)]
    pub stems: BTreeMap<String, PathBuf>,
    pub score: Option<PathBuf>,
    /// The song itself, to know how loud it is.
    #[serde(default)]
    pub audio: Option<PathBuf>,
    #[serde(default)]
    pub parts: Vec<Section>,
    pub instruments: Vec<Player>,
    /// Stretches of the song's own tracks that stay as they are.
    #[serde(default)]
    pub keep: Vec<Keep>,
    /// How the notes are played, by the name of a style. Empty is as in its kind of music.
    #[serde(default)]
    pub style: String,
    /// What everything goes through: a set or a list from fx.rs. Empty is as in the song itself, or as
    /// its kind of music has it.
    #[serde(default)]
    pub effects: String,
    /// How much of the pressure in the song is played, by a name from pressure.rs. Empty is all of it.
    #[serde(default)]
    pub press: String,
    /// What the hands did, by part, where somebody listened to the whole song already.
    #[serde(skip)]
    pub felt: BTreeMap<String, Vec<Felt>>,
    /// Only to know how an echo falls: in thirds of a beat, or in quarters.
    #[serde(default)]
    pub time: String,
    /// The notes were written on a grid, so when each is played is up to the player.
    #[serde(skip)]
    pub(crate) grid: bool,
    /// Let the judges in jury.rs choose among the nearest sounds, by how the players go together.
    #[serde(default)]
    pub argue: bool,
    /// Notes a person wrote. The song's own track knows nothing about them and doesn't put them right.
    #[serde(skip)]
    pub edited: Vec<Note>,
    /// The notes come from a script, in the octave they should have.
    #[serde(skip)]
    pub written: bool,
    /// Dirty guitars get no amplifier of the desk's: one comes later.
    #[serde(skip)]
    pub bare: bool,
    /// What a tab says about every note, by player.
    #[serde(skip)]
    pub hands: BTreeMap<String, Vec<decks_score::hands::Did>>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Keep {
    pub track: String,
    pub from: f32,
    pub to: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Section {
    pub name: String,
    pub from: f32,
    pub to: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Player {
    pub name: String,
    pub kind: String,
    pub role: String,
    pub sound: Feel,
    pub describe: String,
    #[serde(default)]
    pub parts: Vec<String>,
    /// The tracks it is on, by the names they have in `stems` and in the score.
    #[serde(default)]
    pub tracks: Vec<String>,
    #[serde(default = "middle")]
    pub loud: f32,
    /// The sound a person chose, by its name in the catalogue. Otherwise the nearest.
    #[serde(default)]
    pub with: Option<String>,
    /// What this one goes through, if somebody chose that.
    #[serde(default)]
    pub effects: Option<String>,
    /// How far back this one stands: 0 right in front, 10 against the back wall. Otherwise the desk says.
    #[serde(default)]
    pub depth: Option<f32>,
    /// From -5, all the way to the left, to 5.
    #[serde(default)]
    pub side: f32,
    /// Not the nearest but one further on, to hear another.
    #[serde(default)]
    pub turn: usize,
    /// What the strings are struck with, if somebody chose that: a name from touch.rs.
    #[serde(default)]
    pub hand: String,
}

fn middle() -> f32 {
    3.0
}

/// Each from 1, the least, to 5.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Feel {
    pub bright: f32,
    pub rings: f32,
    pub rough: f32,
}

/// A sound in the catalogue that tools/sounds.py writes.
struct Row {
    path: String,
    kind: String,
    feel: [f32; 3],
}

const TUNED: [&str; 9] = ["bass", "guitar", "keys", "organ", "pads", "synth", "strings", "wind", "voices"];

/// Words in a description, and what the packs call the same thing.
const SAME: [(&[&str], &[&str]); 27] = [
    (&["distort", "overdriv", "fuzz", "dirty"], &["distort", "/dist"]),
    (&["clean"], &["clean", "jazz"]),
    (&["muted", "choked", "chug", "staccato"], &["/stac", "mute", " stac", " short"]),
    (&["acoustic"], &["acoustic", "emily"]),
    (&["nylon", "spanish", "classical"], &["spanish"]),
    (&["pick", "plectrum"], &["/pick"]),
    (&["fingers", "fingerstyle"], &["/finger"]),
    (&["upright", "contrabass"], &["double bass", "meatbass", "contrabass"]),
    (&["bow"], &["arco", "bowed"]),
    (&["slap"], &["slap"]),
    (&["choir", "voices"], &["choir"]),
    (&["electric-piano", "rhodes", "wurli"], &["rhodes", "e-pianos"]),
    (&["piano", "grand"], &["piano", "steinway", "kawai"]),
    (&["brush"], &["brush"]),
    (&["808"], &["808"]),
    (&["rim", "rimshot", "sidestick"], &["rim", "stick"]),
    (&["organ", "church"], &["organ"]),
    (&["trumpet", "cornet", "bugle"], &["/trumpet"]),
    (&["trombone"], &["/trombone"]),
    (&["tuba", "sousaphone"], &["/tuba"]),
    (&["horn", "horns"], &["/horn"]),
    (&["marching", "clash", "clashed", "hand-cymbals"], &["/clash/"]),
    (&["music-box", "bells", "glockenspiel"], &["glock", "vibraphone"]),
    (&["violin", "fiddle"], &["violin"]),
    (&["cello"], &["cello"]),
    (&["orchestra"], &["chamber orchestra", "versilian"]),
    (&["saxophone", "sax", "flute", "clarinet", "oboe"], &["saxophone", "flute", "clarinet", "oboe"]),
];

/// Who holds the strings down while they are struck.
fn mutes(p: &Player) -> bool {
    said(p).iter().any(|w| ["muted", "palm", "choked", "chug"].iter().any(|k| w.starts_with(k)))
}

/// What is said about an instrument, without what it is said not to be.
fn said(p: &Player) -> Vec<String> {
    let text = format!("{}. {}", p.name, p.describe).to_lowercase();
    let text = text.replace("electric piano", "electric-piano").replace("music box", "music-box");
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric() && c != '-').filter(|w| !w.is_empty()).collect();
    (words.iter().enumerate())
        .filter(|(i, _)| !words[i.saturating_sub(2)..*i].iter().any(|w| ["not", "no", "never", "without"].contains(w)))
        .map(|(_, w)| (*w).to_string())
        .collect()
}

/// One line of a CSV file, in which a field with a comma in it stands between quotes.
pub(crate) fn fields(line: &str) -> Vec<String> {
    let (mut out, mut quoted) = (vec![String::new()], false);
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(String::new()),
            _ => out.last_mut().into_iter().for_each(|f| f.push(c)),
        }
    }
    out
}

/// The catalogue, read again only when it is another one.
fn catalogue(root: &Path) -> Result<Arc<Vec<Row>>, Fault> {
    type Known = (PathBuf, Option<std::time::SystemTime>, Arc<Vec<Row>>);
    static KNOWN: std::sync::Mutex<Option<Known>> = std::sync::Mutex::new(None);
    let when = std::fs::metadata(root.join("CATALOGUE.csv")).and_then(|m| m.modified()).ok();
    let mut known = KNOWN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(k) = known.as_ref().filter(|k| k.0 == root && k.1 == when) {
        return Ok(k.2.clone());
    }
    let rows = Arc::new(read_catalogue(root)?);
    *known = Some((root.into(), when, rows.clone()));
    Ok(rows)
}

fn read_catalogue(root: &Path) -> Result<Vec<Row>, Fault> {
    let file = root.join("CATALOGUE.csv");
    let text = std::fs::read_to_string(&file).map_err(|e| Fault::deck(format!("I can't read {}: {e}", file.display())))?;
    let mut lines = text.lines();
    let head = fields(lines.next().unwrap_or_default());
    let at = |k: &str| head.iter().position(|h| h == k);
    let (Some(path), Some(half), Some(kind), Some(b), Some(l), Some(r)) =
        (at("path"), at("half"), at("kind"), at("bright"), at("rings"), at("rough"))
    else {
        return Err(Fault::deck("The sound catalogue is an old one. Run tools/sounds.py catalogue"));
    };
    let rows = lines.map(fields).filter(|f| f.get(half).is_some_and(|h| h == "free"));
    Ok(rows
        .filter_map(|f| {
            let n = |i: usize| f.get(i)?.parse::<f32>().ok();
            Some(Row { path: f.get(path)?.clone(), kind: f.get(kind)?.clone(), feel: [n(b)?, n(l)?, n(r)?] })
        })
        .collect())
}

/// `kick_v11_r2.flac` is the second recording of the eleventh loudness of `kick`.
pub(crate) fn layer(path: &str) -> (&str, u32, u32) {
    let stem = path.rsplit_once('.').map_or(path, |p| p.0);
    let number = |s: &str, k: char| s.strip_prefix(k).and_then(|n| n.parse().ok());
    let (rest, r) = stem.rsplit_once('_').and_then(|(a, b)| Some((a, number(b, 'r')?))).unwrap_or((stem, 1));
    let (rest, v) = rest.rsplit_once('_').and_then(|(a, b)| Some((a, number(b, 'v')?))).unwrap_or((rest, 1));
    (rest, v, r)
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |p| p.0)
}

/// The key a recording was made at: the number its name starts with.
fn key(path: &str) -> Option<i32> {
    path.rsplit('/').next()?.get(..3)?.parse().ok()
}

/// Packs that came out of a synthesizer or a drum machine, whatever they are called after.
pub fn electronic(path: &str) -> bool {
    const MADE: [&str; 32] = [
        "synth",
        "emulated",
        "sfxr",
        "lately",
        "cosmonaut",
        "cowsynth",
        "calliope",
        "crystal",
        "fifths",
        "goblins",
        "new age",
        "pad bowed",
        "pad choir",
        "sci-fi",
        "soundtrack",
        "square",
        "string cyborgs",
        "sweep pad",
        "fm piano",
        "808",
        "909",
        "drum machines",
        "hard electro",
        "electric empire",
        "volca",
        "varibreaks",
        "mailbox badger",
        "kringel",
        "tamtam",
        "rumpf",
        "zgas",
        "audiophob",
    ];
    let low = path.to_lowercase();
    let pack = low.split('/').nth(1).unwrap_or(&low);
    MADE.iter().any(|m| pack.contains(m)) || low.contains("clavisynth")
}

/// Whether a machine may play this: the music is made by machines, or it is said of this one. Without
/// either a real instrument is played by a recording of one, or by nobody: a synthesizer between
/// people who play is heard at once.
fn machines(p: &Player, music: &str) -> bool {
    const SAID: [&str; 10] = ["synth", "electronic", "808", "909", "drum-machine", "sequenc", "moog", "computer", "robot", "machine"];
    if crate::shelf::real_only() {
        return false;
    }
    matches!(crate::recipe::family(music), "HOUSE" | "TECHNO" | "SYNTHWAVE" | "DRUM AND BASS" | "HIP HOP" | "INDUSTRIAL" | "DARKWAVE")
        || p.kind == "synth"
        || p.kind == "effects"
        || said(p).iter().any(|w| w == "sub" || SAID.iter().any(|s| w.starts_with(s)))
}

/// Every instrument with notes there is, and the keys it was recorded at.
pub(crate) fn instruments(root: &Path) -> Result<BTreeMap<String, Vec<i32>>, Fault> {
    let mut out: BTreeMap<String, Vec<i32>> = BTreeMap::new();
    for r in catalogue(root)?.iter() {
        let tuned = TUNED.contains(&r.kind.as_str());
        let name = if tuned { folder(&r.path) } else { layer(&r.path).0 };
        let keys = out.entry(name.into()).or_default();
        keys.extend(key(&r.path).filter(|k| !keys.contains(k)));
    }
    Ok(out)
}

/// What could play this, nearest first, and one from each pack. Instruments with notes are judged
/// whole and named by their folder; a drum is all the recordings of one drum.
fn ranked<'a>(rows: &'a [Row], p: &Player, music: &str, notes: &[Note]) -> Vec<(f32, &'a str)> {
    let machines = machines(p, music);
    // A pad is a synthesizer. Where there is none, people hold a long chord with bows.
    let kind = if p.kind == "pads" && !machines { "strings" } else { &p.kind };
    let g: Vec<&Row> = rows.iter().filter(|r| r.kind == kind && (machines || !electronic(&r.path))).collect();
    let tuned = TUNED.contains(&p.kind.as_str());
    // By place among the others: "bright" for a kick isn't "bright" for a cymbal.
    let mut place = vec![[0f32; 3]; g.len()];
    (0..3).for_each(|k| {
        let mut order: Vec<usize> = (0..g.len()).collect();
        order.sort_by(|a, b| g[*a].feel[k].total_cmp(&g[*b].feel[k]));
        order.iter().enumerate().for_each(|(at, i)| place[*i][k] = at as f32 / (g.len().max(2) - 1) as f32);
    });
    let mut sets: BTreeMap<&str, (Vec<[f32; 3]>, Vec<i32>)> = BTreeMap::new();
    for (r, at) in g.iter().zip(&place) {
        let name = if tuned { folder(&r.path) } else { layer(&r.path).0 };
        let s = sets.entry(name).or_default();
        s.0.push(*at);
        s.1.extend(key(&r.path));
    }
    if tuned {
        // Three notes aren't an instrument.
        sets.retain(|_, s| s.1.iter().collect::<BTreeSet<_>>().len() >= 6);
    }
    let want = [p.sound.bright, p.sound.rings, p.sound.rough].map(|v| (v - 1.0) / 4.0);
    let words = said(p);
    let heard = |l: &[&str]| words.iter().any(|w| l.iter().any(|o| w.starts_with(o)));
    let mut all: Vec<(f32, &str)> = (sets.iter())
        .map(|(name, (at, keys))| {
            let low = format!("{}/", name.to_lowercase());
            let mean = |k: usize| at.iter().map(|a| a[k]).sum::<f32>() / at.len() as f32;
            let mut off: f32 = (0..3).map(|k| (mean(k) - want[k]).powi(2)).sum();
            off -= 0.25 * SAME.iter().filter(|(ours, theirs)| heard(ours) && theirs.iter().any(|t| low.contains(t))).count() as f32;
            // What it is called says more than how it is described.
            let called = p.name.to_lowercase();
            off -= 0.5
                * SAME.iter().filter(|(ours, theirs)| ours.iter().any(|o| called.contains(o)) && theirs.iter().any(|t| low.contains(t))).count()
                    as f32;
            // The drums that suit the music: real ones for metal, machines for techno.
            let kits = RECIPES.iter().find(|r| r.name == music).map_or("", |r| r.like);
            let band = !heard(&["orchestra"]);
            off -= if p.role == "drums" && band && kits.split('|').any(|k| !k.is_empty() && low.contains(k)) { 0.4 } else { 0.0 };
            // A bass guitar isn't a double bass.
            let wood = ["contrabass", "double bass", "meatbass", "/ergo/", "arco"].iter().any(|w| low.contains(w));
            off += if p.kind == "bass" && wood && !heard(&["upright", "contrabass", "double", "bow", "standup"]) { 0.5 } else { 0.0 };
            // Nobody plugs a banjo into a big dirty amplifier, unless they say so.
            let quiet = ["acoustic", "ganjo", "ukulele", "spanish", "psaltery", "dan tranh", "emily", "cithara", "strumstick"]
                .iter()
                .any(|w| low.contains(w));
            let unplugged = heard(&["acoustic", "nylon", "spanish", "classical", "banjo", "ukulele", "zither"]);
            off += if p.kind == "guitar" && p.sound.rough >= 3.5 && quiet && !unplugged { 0.6 } else { 0.0 };
            // "A piano" is one with strings.
            let plugged = ["e-pianos", "rhodes", "fm piano", "/synth/"].iter().any(|w| low.contains(w));
            off += if heard(&["piano", "grand"]) && plugged && !heard(&["electric", "rhodes", "wurli", "synth"]) { 0.8 } else { 0.0 };
            let plucked = ["/harp", " pizz"].iter().any(|w| low.contains(w));
            off += if p.kind == "strings" && plucked && !heard(&["harp", "pizz", "pluck"]) { 0.5 } else { 0.0 };
            // Recordings of short notes are for short notes, and those find them by themselves.
            let clipped = [" spic/", " stac/", "/stac/", " stacc/", "staccato/", " short/", "/mute/"].iter().any(|w| low.contains(w));
            let wanted = heard(&["muted", "choked", "chug", "stac", "short", "stab", "spic", "bounc"]);
            off += if tuned && clipped && !wanted { 0.5 } else { 0.0 };
            // A chord is dirty as a whole. Dirty notes laid over each other are another thing.
            let own_dirt = p.kind == "guitar" && p.role == "chords" && low.contains("distort");
            off += if own_dirt && p.sound.rough >= 3.5 { 1.0 } else { 0.0 };
            // Small struck bars of metal: nothing else here is nearer to a music box.
            off -= if heard(&["music-box", "glockenspiel"]) && low.contains("/glock") { 0.8 } else { 0.0 };
            // A person who chose the hand means it, if anybody recorded it.
            let by: &[&str] = match p.hand.as_str() {
                "FINGERS" => &["/finger/", "babyblue"],
                "PICK" => &["/pick/"],
                "SLAP" => &["/slap/"],
                "PALM MUTED" => &["/mute/", "/stac/", "staccato/"],
                _ => &[],
            };
            off -= if by.iter().any(|b| low.contains(b)) { 3.0 } else { 0.0 };
            // So is a string that is pulled.
            off += if low.contains("/bass/pop/") { 5.0 } else { 0.0 };
            // Ghost notes only go between others.
            off += if low.contains("ghost") && !heard(&["ghost"]) { 1.0 } else { 0.0 };
            // Stretched too far from where it was recorded, nothing sounds like itself.
            if tuned && !notes.is_empty() {
                let far = |n: &Note| keys.iter().map(|k| (k - i32::from(n.pitch)).abs()).min().unwrap_or(99);
                off += notes.iter().map(|n| (far(n) - 3).clamp(0, 24) as f32).sum::<f32>() / notes.len() as f32 * 0.1;
            }
            (off, *name)
        })
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut packs = BTreeSet::new();
    all.retain(|(_, n)| packs.insert(n.split('/').nth(1)));
    all
}

/// Everything that plays in a song, when nobody wrote a sheet for it: what the notes say, and how
/// that kind of music usually sounds. `turn` goes through the instruments that would also do.
pub fn cast(song: &Song, music: &str, turn: usize) -> Vec<Player> {
    let music = crate::recipe::family(music);
    let hard = matches!(music, "METAL" | "PUNK" | "INDUSTRIAL" | "ROCK");
    let machine = matches!(music, "HOUSE" | "TECHNO" | "SYNTHWAVE" | "DRUM AND BASS" | "HIP HOP");
    let player = |name: &str, kind: &str, role: &str, describe: &str, feel: [f32; 3], line: &str| Player {
        name: name.into(),
        kind: kind.into(),
        role: role.into(),
        sound: Feel { bright: feel[0], rings: feel[1], rough: feel[2] },
        describe: describe.into(),
        parts: Vec::new(),
        tracks: vec![line.into()],
        loud: 3.0,
        with: None,
        effects: None,
        depth: None,
        side: 0.0,
        turn,
        hand: String::new(),
    };
    let mut out: Vec<Player> = Vec::new();
    for p in song.parts.iter().filter(|p| !p.notes.is_empty()) {
        let name = p.name.to_lowercase();
        match p.kind {
            decks_score::Kind::Voice => {}
            decks_score::Kind::Drums => {
                let played: BTreeSet<&str> = p.notes.iter().map(|n| drum(n.pitch)).collect();
                for d in played {
                    let rings = if matches!(d, "crash" | "ride" | "open-hat") { 4.0 } else { 2.5 };
                    out.push(player(d, d, "drums", "", [3.0, rings, 3.0], &p.name));
                }
            }
            decks_score::Kind::Bass if machine => out.push(player(&name, "bass", "bass", "A synth bass", [2.5, 3.0, 3.0], &p.name)),
            decks_score::Kind::Bass => out.push(player(&name, "bass", "bass", "An electric bass", [3.0, 3.0, if hard { 3.5 } else { 2.0 }], &p.name)),
            decks_score::Kind::Guitar if hard => out.push(player(&name, "guitar", "chords", "Distorted electric guitars", [3.5, 4.0, 4.5], &p.name)),
            decks_score::Kind::Guitar => out.push(player(&name, "guitar", "chords", "A clean guitar", [3.0, 3.5, 1.5], &p.name)),
            decks_score::Kind::Keys => out.push(player(&name, "keys", "chords", "A piano", [3.0, 3.5, 1.5], &p.name)),
            decks_score::Kind::Other
                if ["trumpet", "trombone", "tuba", "horn", "brass", "sax", "flute", "clarinet", "oboe"].iter().any(|w| name.contains(w)) =>
            {
                out.push(player(&name, "wind", if name.contains("trumpet") { "lead" } else { "chords" }, "", [3.5, 3.0, 2.5], &p.name));
            }
            decks_score::Kind::Other if machine => out.push(player(&name, "synth", "chords", "A synth", [3.0, 3.5, 3.0], &p.name)),
            decks_score::Kind::Other => out.push(player(&name, "strings", "chords", "A string section", [3.0, 4.0, 2.0], &p.name)),
        }
    }
    out
}

pub(crate) fn lines(song: &Song) -> Vec<Track> {
    song.parts
        .iter()
        .map(|p| Track { name: p.name.clone(), drums: p.kind == decks_score::Kind::Drums, notes: p.notes.clone(), ..Track::default() })
        .collect()
}

/// Effects for `phrase`: none, and a guitar without its amplifier, to find pedals for.
pub const NO_AMP: &str = "NO AMP";

/// A short piece by itself, on what suits `music`, with the names of who made the sounds.
pub fn phrase(song: &Song, root: &Path, music: &str, how: Way, turn: usize) -> Result<(Clip, Vec<String>), Fault> {
    // A voice's tune still has to be heard on something.
    let mut song = song.clone();
    song.parts.iter_mut().filter(|p| p.kind == decks_score::Kind::Voice).for_each(|p| p.kind = decks_score::Kind::Keys);
    let board = pedals::read(how.effects).transpose()?;
    // A board has its own amplifier.
    let bare = board.is_some() || how.effects == NO_AMP;
    let effects = if bare { "DRY" } else { how.effects };
    let sheet = Sheet {
        style: how.style.into(),
        effects: effects.into(),
        press: how.press.into(),
        grid: true,
        bare,
        ..sheet(&song, BTreeMap::new(), music, turn, how.hand)
    };
    let r = perform(&sheet, lines(&song), root, true, |_| {})?;
    if r.tracks.is_empty() {
        return Err(Fault::deck("There is no sound here yet that can play that"));
    }
    let mut c = mix(r.tracks.iter().map(|t| &t.1));
    if let Some(b) = board {
        pedals::run(&mut c.frames, &b, 0.75 * 60.0 / sheet.bpm);
    }
    c.louder(0.0);
    Ok((c, r.credits.into_iter().collect()))
}

pub(crate) fn sheet(song: &Song, stems: BTreeMap<String, PathBuf>, music: &str, turn: usize, hand: &str) -> Sheet {
    let mut instruments = cast(song, music, turn);
    for p in instruments.iter_mut().filter(|p| matches!(p.kind.as_str(), "bass" | "guitar")) {
        p.hand = hand.into();
        if let Some(h) = touch::HANDS.iter().find(|h| h.0 == hand && !h.0.is_empty()) {
            p.describe += &format!(", {}", h.1);
        }
    }
    let bpm = song.tempo();
    Sheet {
        title: song.title.clone(),
        bpm,
        music: music.into(),
        stems,
        score: None,
        audio: None,
        parts: vec![],
        instruments,
        keep: vec![],
        style: String::new(),
        effects: String::new(),
        press: String::new(),
        felt: BTreeMap::new(),
        time: String::new(),
        grid: false,
        argue: false,
        edited: vec![],
        written: false,
        bare: false,
        hands: BTreeMap::new(),
    }
}

/// The whole song with every instrument swapped. The voice stays, if there is one.
pub fn remix(
    song: &Song,
    stems: &BTreeMap<String, PathBuf>,
    root: &Path,
    music: &str,
    how: Way,
    turn: usize,
    done: impl FnMut(&str),
) -> Result<Replay, Fault> {
    perform(
        &Sheet {
            style: how.style.into(),
            effects: how.effects.into(),
            press: how.press.into(),
            argue: true,
            ..sheet(song, stems.clone(), music, turn, how.hand)
        },
        lines(song),
        root,
        true,
        done,
    )
}

/// Some of the parts of a song on other instruments, for a song that goes on playing meanwhile. They
/// come back as one sound, as loud as these parts are in the song, with who plays what and whom to
/// thank. `near` is from when to when, in seconds: only that is played, by the same people, and the
/// sound begins there. It is there much sooner.
#[allow(clippy::too_many_arguments)]
pub fn chair(
    song: &Song,
    stems: &BTreeMap<String, PathBuf>,
    parts: &[usize],
    root: &Path,
    music: &str,
    how: Way,
    turn: usize,
    near: Option<(f32, f32)>,
) -> Result<(Clip, Vec<String>, Vec<String>), Fault> {
    let mut few = Song { parts: parts.iter().filter_map(|i| song.parts.get(*i).cloned()).collect(), ..song.clone() };
    let mut stems: BTreeMap<String, PathBuf> =
        stems.iter().filter(|s| few.parts.iter().any(|p| p.name.eq_ignore_ascii_case(s.0))).map(|(k, v)| (k.clone(), v.clone())).collect();
    let mut s =
        Sheet { style: how.style.into(), effects: how.effects.into(), press: how.press.into(), ..sheet(&few, stems.clone(), music, turn, how.hand) };
    // Who plays is settled by all the notes, so that a stretch and the whole have the same people.
    let who = perform(&s, lines(&few), root, false, |_| {})?;
    s.instruments.iter_mut().zip(who.players).for_each(|(p, w)| p.with = w.with.ok());
    let mut scrap = None;
    if let Some((from, to)) = near {
        // What is a hard stroke is settled by the whole song too.
        let whole = share(&s, &lines(&few));
        for (i, (p, n)) in s.instruments.iter().zip(&whole).enumerate().filter(|p| !p.1.1.is_empty()) {
            let Some(file) = stem(&s, p).map(|k| &s.stems[k]) else { continue };
            if let Some(f) = feel(file, p, n, &noise(&s, &whole, i))? {
                let near = f.into_iter().filter(|f| f.at > from - 0.1 && f.at < to).map(|f| Felt { at: f.at - from, ..f });
                s.felt.insert(p.name.clone(), near.collect());
            }
        }
        for p in &mut few.parts {
            p.notes.retain(|n| n.start >= from && n.start < to);
            p.notes.iter_mut().for_each(|n| (n.start, n.end) = (n.start - from, n.end.min(to) - from));
        }
        if few.parts.iter().all(|p| p.notes.is_empty()) {
            return Ok((Clip { frames: vec![[0.0; 2]; ((to - from) * RATE as f32) as usize] }, vec![], vec![]));
        }
        static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = Scrap(std::env::temp_dir().join(format!("sue-no-decks-near-{}-{n}", std::process::id())));
        std::fs::create_dir_all(&dir.0).map_err(Fault::deck)?;
        let mut done: BTreeMap<PathBuf, PathBuf> = BTreeMap::new();
        for file in stems.values_mut() {
            if !done.contains_key(file) {
                let new = dir.0.join(format!("{}.wav", done.len()));
                Clip::part(file, from, to)?.save(&new)?;
                done.insert(file.clone(), new);
            }
            *file = done[file].clone();
        }
        s.stems = stems;
        scrap = Some(dir);
    }
    let r = perform(&s, lines(&few), root, true, |_| {})?;
    drop(scrap);
    if r.tracks.is_empty() {
        let why = r.players.iter().find_map(|p| p.with.as_ref().err()).copied().unwrap_or("it has no notes");
        return Err(Fault::deck(format!("Nobody here can play that: {why}")));
    }
    let who = r.players.iter().filter_map(|p| Some(format!("{}: {}", p.name, p.with.as_ref().ok()?.split('/').nth(1)?))).collect();
    let mut c = mix(r.tracks.iter().map(|t| &t.1));
    if let Some((from, to)) = near {
        c.frames.truncate(((to - from) * RATE as f32) as usize);
    }
    Ok((c, who, r.credits))
}

/// Whether these are chords more often than a line.
fn together(notes: &[Note]) -> bool {
    notes.windows(2).filter(|n| (n[1].start - n[0].start).abs() < 0.03).count() * 6 > notes.len()
}

/// When the drums sound that drown this one.
fn noise(sheet: &Sheet, notes: &[Vec<Note>], who: usize) -> Vec<f32> {
    let loud = |i: usize| i != who && sheet.instruments[i].role == "drums" && pressure::NOISY.contains(&sheet.instruments[i].kind.as_str());
    (0..notes.len()).filter(|i| loud(*i)).flat_map(|i| &notes[i]).map(|n| n.start).collect()
}

/// What this player's hands do in the song. The last few are kept, because the same player is heard
/// again and again while somebody tries things, and reading a long track takes a while.
fn feel(file: &Path, p: &Player, notes: &[Note], noise: &[f32]) -> Result<Option<Vec<Felt>>, Fault> {
    type Key = (PathBuf, Option<std::time::SystemTime>, String, bool, usize, u32);
    type Known = Vec<(Key, Option<Vec<Felt>>)>;
    static KNOWN: std::sync::Mutex<Known> = std::sync::Mutex::new(Vec::new());
    let sum = notes.iter().fold(0u32, |a, n| a.rotate_left(5) ^ n.start.to_bits() ^ u32::from(n.pitch));
    let when = std::fs::metadata(file).and_then(|m| m.modified()).ok();
    let key = (file.to_path_buf(), when, p.kind.clone(), p.sound.rough >= 3.5, notes.len(), sum);
    // Whoever asks for the same meanwhile waits for it, which is quicker than reading it twice.
    let mut all = KNOWN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(k) = all.iter().find(|k| k.0 == key) {
        return Ok(k.1.clone());
    }
    let track = Clip::load(file)?.frames;
    let felt = if p.role == "drums" { pressure::read_drum(&track, notes, &p.kind, noise) } else { pressure::read(&track, notes, &p.kind, key.3) };
    if all.len() > 40 {
        all.remove(0);
    }
    all.push((key, felt.clone()));
    Ok(felt)
}

/// A folder that is gone when it isn't needed any more.
struct Scrap(PathBuf);

impl Drop for Scrap {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn voice(name: &str) -> bool {
    ["voc", "voice", "choir", "shout"].iter().any(|k| name.to_lowercase().contains(k))
}

/// The drum a note of a drum track means.
pub(crate) fn drum(pitch: u8) -> &'static str {
    match pitch {
        35 | 36 => "kick",
        37 | 38 | 40 => "snare",
        39 => "clap",
        42 | 44 => "hat",
        46 => "open-hat",
        41 | 43 | 45 | 47 | 48 | 50 => "tom",
        49 | 52 | 55 | 57 => "crash",
        51 | 53 | 59 => "ride",
        _ => "percussion",
    }
}

/// Whether a line called this can be this instrument's.
fn fits(line: &str, kind: &str) -> bool {
    let line = line.to_lowercase();
    let has = |l: &[&str]| l.iter().any(|w| line.contains(w));
    match kind {
        "guitar" => has(&["guitar", "gtr", "banjo"]),
        "bass" => has(&["bass"]),
        "keys" | "organ" => has(&["piano", "key", "organ", "other"]),
        "effects" | "hits" => line == "fx" || has(&["effect"]),
        "strings" => has(&["string", "violin", "cello", "other"]),
        "wind" => has(&["wind", "brass", "trumpet", "sax", "flute", "other"]),
        "synth" | "pads" => has(&["synth", "pad", "other"]),
        _ => false,
    }
}

/// Whether an instrument is on a line of the score or a track of the song.
pub(crate) fn on(p: &Player, line: &str) -> bool {
    if p.tracks.is_empty() { !voice(line) && fits(line, &p.kind) } else { p.tracks.iter().any(|t| t.eq_ignore_ascii_case(line)) }
}

/// Which player gets each note. A note is played once, by somebody who is playing at that moment.
fn share(sheet: &Sheet, tracks: &[Track]) -> Vec<Vec<Note>> {
    let who = &sheet.instruments;
    let mut out = vec![Vec::new(); who.len()];
    let plays = |i: usize, t: f32| {
        let p = &who[i].parts;
        p.is_empty() || sheet.parts.iter().any(|s| p.contains(&s.name) && s.from <= t && t < s.to)
    };
    for t in tracks {
        for n in &t.notes {
            let of = |ok: &dyn Fn(&Player) -> bool| (0..who.len()).filter(|i| ok(&who[*i])).collect::<Vec<_>>();
            let now = |l: Vec<usize>| l.into_iter().filter(|i| plays(*i, n.start)).collect::<Vec<_>>();
            let from = if t.drums {
                let named = drum(n.pitch);
                let own = of(&|p| p.role == "drums" && p.kind == named);
                // The score only tells a few drums apart. If that one isn't playing here, what was
                // heard is whatever does: a ride for a hat, a clap or a tick for a snare.
                let near: &[&str] = match named {
                    "hat" | "open-hat" | "ride" | "crash" => &["hat", "open-hat", "ride", "crash", "percussion"],
                    "snare" | "clap" => &["snare", "clap", "percussion", "tom"],
                    "tom" => &["tom"],
                    _ => &[],
                };
                let mut l = now(own.clone());
                for k in near {
                    if l.is_empty() {
                        l = now(of(&|p| p.role == "drums" && p.kind == *k));
                    }
                }
                if l.is_empty() { own } else { l }
            } else {
                let all = of(&|p| p.role != "drums" && p.role != "voice" && on(p, &t.name));
                let l = now(all.clone());
                // Where the sheet says who is on a track, a note at another time leaked in.
                if l.is_empty() { all.into_iter().filter(|i| who[*i].tracks.is_empty()).collect() } else { l }
            };
            // A lead takes the high notes, and the chords the rest.
            let lead = |i: &&usize| who[**i].role == "lead";
            let one = if n.pitch >= 64 { from.iter().find(lead) } else { from.iter().find(|i| !lead(i)) };
            if let Some(i) = one.or(from.first()) {
                out[*i].push(*n);
            }
        }
    }
    out
}

/// How strong the body of every recording is made. About what a plucked string has when its peak is 1.
const BODY: f32 = 0.28;

type Wave = Arc<Vec<Frame>>;

/// Recordings at the pitches they were last needed at, the newest at the end. A song that is played a
/// stretch at a time asks for the same ones again and again.
static KEPT: std::sync::Mutex<Vec<(PathBuf, i32, Wave)>> = std::sync::Mutex::new(Vec::new());
/// So many frames of them at most: 300 MB.
const MOST: usize = 300_000_000 / size_of::<Frame>();

fn kept(file: &Path, by: i32) -> Option<Wave> {
    let mut all = KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let i = all.iter().position(|k| k.1 == by && k.0 == file)?;
    let k = all.remove(i);
    let wave = k.2.clone();
    all.push(k);
    Some(wave)
}

fn keep(file: PathBuf, by: i32, wave: &Wave) {
    let mut all = KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    all.push((file, by, wave.clone()));
    let mut much: usize = all.iter().map(|k| k.2.len()).sum();
    while much > MOST {
        much -= all.remove(0).2.len();
    }
}

/// The recordings of one instrument, read when they are first needed.
struct Sampler<'a> {
    root: &'a Path,
    /// Key, how hard, which of the same, and the file.
    all: Vec<(i32, u32, u32, &'a str)>,
    /// The same instrument played short, if somebody recorded that too.
    quick: Vec<(i32, u32, u32, &'a str)>,
    /// And with other touches: the ghost of a note, and a string that is pulled.
    ghost: Vec<(i32, u32, u32, &'a str)>,
    pop: Vec<(i32, u32, u32, &'a str)>,
    shakes: bool,
    tuned: bool,
    ready: HashMap<(&'a str, i32), Arc<Vec<Frame>>>,
    turn: usize,
}

impl<'a> Sampler<'a> {
    fn new(root: &'a Path, rows: &'a [Row], name: &str, tuned: bool) -> Sampler<'a> {
        let of = |name: &str| {
            let own = rows.iter().filter(|r| if tuned { folder(&r.path) == name } else { layer(&r.path).0 == name });
            let all = own.filter_map(|r| {
                let (_, v, n) = layer(&r.path);
                Some((if tuned { key(&r.path)? } else { 0 }, v, n, r.path.as_str()))
            });
            all.collect::<Vec<_>>()
        };
        let quick = if tuned { shorter(rows, name).map_or(vec![], of) } else { vec![] };
        let shakes = name.contains("vib") && !name.contains("non-vib");
        let near = |other: &str| {
            let up = name.rsplit_once('/').map_or("", |n| n.0);
            let (beside, joined) = (format!("{up}/{other}"), format!("{name}-{other}"));
            if tuned && name != beside { [of(&joined), of(&beside)].concat() } else { vec![] }
        };
        Sampler { root, all: of(name), quick, ghost: near("ghost"), pop: near("pop"), shakes, tuned, ready: HashMap::new(), turn: 0 }
    }

    /// The recording for a note, already at the right pitch.
    fn sound(&mut self, pitch: i32, loud: f32, take: Take) -> Option<Sound> {
        let want = if self.tuned { pitch } else { 0 };
        let far = |l: &[(i32, u32, u32, &str)]| l.iter().map(|s| (s.0 - want).abs()).min();
        // Not when the short ones would have to be stretched out of shape.
        let fits = |l: &[(i32, u32, u32, &str)]| far(l).is_some_and(|q| q <= 4 + far(&self.all).unwrap_or(99));
        let ghost = take == Take::Ghost && fits(&self.ghost);
        let short = ghost || matches!(take, Take::Short | Take::Ghost) && fits(&self.quick);
        let all = if ghost {
            &self.ghost
        } else if short {
            &self.quick
        } else if take == Take::Pop && fits(&self.pop) {
            &self.pop
        } else {
            &self.all
        };
        let near = all.iter().map(|s| s.0).min_by_key(|k| (k - want).abs())?;
        let mut hard: Vec<u32> = all.iter().filter(|s| s.0 == near).map(|s| s.1).collect();
        hard.sort_unstable();
        hard.dedup();
        let which = ((loud * hard.len() as f32) as usize).min(hard.len() - 1);
        let v = hard[which];
        let was = if hard.len() > 1 { (which as f32 + 0.5) / hard.len() as f32 } else { pressure::USUAL };
        let mut same: Vec<(&str, i32)> = all.iter().filter(|s| s.0 == near && s.1 == v).map(|s| (s.3, near)).collect();
        // Never the same recording twice in a row where there are two: that sounds like a machine. Where
        // there is one, the neighbour's is another stroke of the same hand, and half a note isn't far.
        if self.tuned && same.len() < 3 {
            same.extend(all.iter().filter(|s| (s.0 - near).abs() == 1 && (s.0 - want).abs() <= 2 && s.1 == v).map(|s| (s.3, s.0)));
        }
        self.turn += 1;
        let (i, near) = same[self.turn % same.len()];
        let by = want - near;
        let file = self.root.join(i);
        if let Some(w) = kept(&file, by).filter(|_| !self.ready.contains_key(&(i, by))) {
            self.ready.insert((i, by), w);
        }
        if let std::collections::hash_map::Entry::Vacant(ready) = self.ready.entry((i, by)) {
            let mut c = Clip::load(&file).ok()?;
            let top = c.frames.iter().flatten().fold(0f32, |a, b| a.max(b.abs()));
            let from = c.frames.iter().position(|f| f[0].abs().max(f[1].abs()) > top * 0.02).unwrap_or(0);
            // Half a millisecond from before the note, so it doesn't start with a click.
            let from = from.saturating_sub(24);
            c.frames.drain(..struck(&c.frames[from..], top).map_or(from, |s| from + s));
            c.frames.iter_mut().take(48).enumerate().for_each(|(i, f)| *f = f.map(|x| x * (i + 1) as f32 / 48.0));
            c.frames.truncate(RATE as usize * 12);
            // By the body of the note, not by its peak: a hard stroke is mostly a spike, and made as high as
            // a soft one it would be the quieter of the two.
            let body = pressure::body(&c.frames).max(top * 0.08).max(1e-4);
            c.frames.iter_mut().flatten().for_each(|x| *x *= BODY / body);
            let wave = Arc::new(resample(&c.frames, 2f64.powf(f64::from(by) / 12.0)));
            keep(file, by, &wave);
            ready.insert(wave);
        }
        let wave = self.ready.get(&(i, by))?.clone();
        Some(Sound { wave, hard: was, shakes: self.shakes && !short, short })
    }
}

impl touch::Sounds for Sampler<'_> {
    fn get(&mut self, key: i32, loud: f32, take: Take) -> Option<Sound> {
        self.sound(key, loud, take)
    }
}

/// The folder with the same instrument played short: a bow that bounces, a hand on the strings.
fn shorter<'a>(rows: &'a [Row], name: &str) -> Option<&'a str> {
    const LONG: [&str; 15] = [
        "sus",
        "susvib",
        "susnv",
        "suslong",
        "vib",
        "expvib",
        "sustain",
        "vibrato",
        "non-vibrato",
        "arco",
        "ord",
        "notes",
        "finger",
        "pluck",
        "slap",
    ];
    const SHORT: [&str; 7] = ["spic", "stac", "stacc", "staccato", "short", "mute", "spiccato"];
    let (up, last) = name.rsplit_once('/')?;
    let mut who: Vec<&str> = last.split(' ').collect();
    let all = who.len();
    while who.last().is_some_and(|w| LONG.contains(w)) {
        who.pop();
    }
    if who.len() == all {
        return None;
    }
    let is = |f: &str| {
        let (u, l) = f.rsplit_once('/').unwrap_or_default();
        let l: Vec<&str> = l.split(' ').collect();
        u == up && l.len() == who.len() + 1 && l.starts_with(&who) && SHORT.contains(&l[who.len()])
    };
    rows.iter().map(|r| folder(&r.path)).find(|f| is(f))
}

/// Where a note that is struck or picked really begins. Before that is the hand on the string, and
/// played from there everything comes a little late. A slow sound has no such place.
fn struck(frames: &[Frame], top: f32) -> Option<usize> {
    let at = frames.iter().position(|f| f[0].abs().max(f[1].abs()) > top * 0.25)?;
    (at < RATE as usize / 25).then(|| at.saturating_sub(72))
}

/// The middles of the bands that a track's tone is measured in, and where they end.
const BANDS: [(f32, f32); 9] = [
    (75.0, 110.0),
    (150.0, 220.0),
    (300.0, 420.0),
    (580.0, 800.0),
    (1100.0, 1550.0),
    (2100.0, 2900.0),
    (3900.0, 5200.0),
    (7000.0, 9000.0),
    (11_500.0, 15_000.0),
];
const MANY: usize = BANDS.len();

/// How strong each band is, in dB.
fn tone(frames: &[Frame]) -> [f32; MANY] {
    const SIZE: usize = 8192;
    let fft = rustfft::FftPlanner::new().plan_fft_forward(SIZE);
    let mut sums = [1e-9f32; MANY];
    // A look every half second says enough about a whole song.
    for c in frames.chunks(RATE as usize / 2).filter_map(|c| c.get(..SIZE)) {
        let mut b: Vec<_> = (c.iter().enumerate())
            .map(|(i, f)| {
                rustfft::num_complex::Complex::new((f[0] + f[1]) * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / SIZE as f32).cos()), 0.0)
            })
            .collect();
        fft.process(&mut b);
        for (i, v) in b[..SIZE / 2].iter().enumerate() {
            let hz = i as f32 * RATE as f32 / SIZE as f32;
            if hz >= 35.0
                && let Some(n) = BANDS.iter().position(|b| hz < b.1)
            {
                sums[n] += v.norm_sqr();
            }
        }
    }
    sums.map(|s| 10.0 * s.log10())
}

/// What has to change for the new one to have the tone of the old: never more than 9 dB, because it
/// is another instrument and may sound like one.
fn closer(was: &[f32; MANY], now: &[f32; MANY]) -> [f32; MANY] {
    let part = was.map(|w| 10f32.powf(w / 10.0));
    let all: f32 = part.iter().sum();
    let mean: f32 = (0..MANY).map(|i| (was[i] - now[i]) * part[i] / all).sum();
    std::array::from_fn(|i| ((was[i] - now[i] - mean) * 0.8).clamp(-9.0, 9.0))
}

/// How strong the lower overtones of a note are from moment to moment, and the upper ones, in dB.
fn breath(x: &[Frame], n: &Note, end: f32) -> Vec<[f32; 2]> {
    const LONG: usize = RATE as usize / 25;
    let hz = 440.0 * 2f32.powf((f32::from(n.pitch) - 69.0) / 12.0);
    let long = LONG.max((RATE as f32 / hz * 3.0) as usize);
    let steps = ((end - n.start) * 100.0).max(1.0) as usize;
    (0..steps)
        .map(|i| {
            let from = ((n.start + i as f32 * 0.01) * RATE as f32) as usize;
            let part = x.get(from.saturating_sub(long / 2)..(from + long / 2).min(x.len())).unwrap_or(&[]);
            let mut sum = [1e-10f32; 2];
            for h in 1..=12 {
                let f = hz * h as f32;
                if f > 9000.0 {
                    break;
                }
                let step = std::f32::consts::TAU * f / RATE as f32;
                // One tone, by a turning pointer.
                let (turn, mut at, mut re, mut im) = ((step.cos(), step.sin()), (1f32, 0f32), 0f32, 0f32);
                for (k, v) in part.iter().enumerate() {
                    let w = (v[0] + v[1]) * (0.5 - 0.5 * (std::f32::consts::TAU * k as f32 / part.len() as f32).cos());
                    re += w * at.0;
                    im += w * at.1;
                    at = (at.0 * turn.0 - at.1 * turn.1, at.0 * turn.1 + at.1 * turn.0);
                }
                sum[usize::from(h > 4)] += (re * re + im * im) / (part.len().max(1) as f32).powi(2);
            }
            sum.map(|s| 10.0 * s.log10())
        })
        .collect()
}

/// Let every note swell, brighten and die down as it does in the song: a breath is never level, and
/// blown harder a horn isn't only louder but brighter. A keyboard has neither, and that is how one hears it.
fn breathe(t: &mut [Frame], song: &[Frame], notes: &[Note]) {
    let ends: Vec<f32> = (0..notes.len())
        .map(|i| notes[i].end.min(notes.get(i + 1).map_or(f32::MAX, |n| if n.start > notes[i].start + 0.03 { n.start } else { f32::MAX })))
        .collect();
    let all: Vec<[Vec<[f32; 2]>; 2]> = notes.iter().zip(&ends).map(|(n, e)| [breath(t, n, *e), breath(song, n, *e)]).collect();
    // What is always louder or duller is somebody else's business: only the moving counts, and that
    // around the usual difference between the two.
    let usual: [f32; 2] = std::array::from_fn(|k| {
        let mut d: Vec<f32> = all.iter().flat_map(|a| a[1].iter().zip(&a[0]).map(move |(s, o)| s[k] - o[k])).collect();
        d.sort_by(f32::total_cmp);
        d.get(d.len() / 2).copied().unwrap_or(0.0)
    });
    // One curve for the whole track, in steps of 10 ms: between notes it keeps what it had.
    let steps = t.len() / (RATE as usize / 100) + 2;
    let mut curve = vec![[0f32; 2]; steps];
    let mut split = vec![0f32; steps];
    for ((n, a), next) in notes.iter().zip(&all).zip(notes.iter().skip(1).map(|n| n.start).chain([f32::MAX])) {
        let first = (n.start * 100.0) as usize;
        let hz = 440.0 * 2f32.powf((f32::from(n.pitch) - 69.0) / 12.0) * 4.5;
        let last = a[0].len();
        // A tail of a fifth of a second is still this note.
        let stop = (last + 20).min(((next - n.start).max(0.01) * 100.0) as usize).max(1);
        for i in 0..stop.min(steps.saturating_sub(first)) {
            let near = i.min(last - 1);
            let part = near.saturating_sub(1)..(near + 2).min(last);
            curve[first + i] = std::array::from_fn(|k| {
                let by = part.clone().map(|j| a[1][j][k] - a[0][j][k] - usual[k]).sum::<f32>() / part.len() as f32;
                (by * 0.85).clamp(-14.0, 7.0)
            });
            split[first + i] = hz;
        }
    }
    let (mut low, mut g, mut f) = ([0f32; 2], [1f32; 2], 1500f32);
    let soft = 1.0 - (-1.0 / (0.012 * RATE as f32)).exp();
    for (i, v) in t.iter_mut().enumerate() {
        let k = i / (RATE as usize / 100);
        let want = curve[k].map(|c| 10f32.powf(c / 20.0));
        g = std::array::from_fn(|n| g[n] + (want[n] - g[n]) * soft);
        if split[k] > 0.0 {
            f += (split[k] - f) * soft;
        }
        let by = 1.0 - (-std::f32::consts::TAU * f / RATE as f32).exp();
        for s in 0..2 {
            low[s] += (v[s] - low[s]) * by;
            v[s] = low[s] * g[0] + (v[s] - low[s]) * g[1];
        }
    }
}

/// Frames that share one place on the stage.
const PLACE: usize = RATE as usize / 20;

/// Where somebody usually stands, by what they do. The singer has the front to themselves.
fn stands(p: &Player) -> f32 {
    let words = said(p);
    let has = |l: &[&str]| words.iter().any(|w| l.iter().any(|k| w.starts_with(k)));
    let by = match (p.role.as_str(), p.kind.as_str()) {
        ("lead", _) => 1.5,
        ("drums", "crash" | "ride" | "percussion") => 4.5,
        ("drums", _) => 3.0,
        (_, "bass") => 2.0,
        (_, "pads" | "strings" | "organ") => 6.0,
        _ => 3.0,
    };
    by + if has(&["far", "distant", "background", "behind"]) { 3.0 } else { 0.0 } - if has(&["close", "upfront", "intimate"]) { 1.5 } else { 0.0 }
}

/// Up to `many` strokes where nobody else on this track of the song plays: loud ones that are held.
/// Those show best what a player's sound is. Every loud part of the song has its share, so that a few
/// loud notes somewhere don't speak for all of it.
fn alone(notes: &[Note], struck: &[f32], others: &[&Vec<Note>], song: &[Frame], parts: &[Section], many: usize) -> Vec<f32> {
    let mut all: Vec<(f32, f32)> = Vec::new();
    let mut last = -9.0;
    for n in notes {
        if n.start - last < 0.1 || !struck.iter().any(|t| (t - n.start).abs() < 0.03) {
            continue;
        }
        last = n.start;
        if others.iter().any(|o| o.iter().any(|o| o.start < n.start + 0.45 && o.end > n.start - 0.03)) {
            continue;
        }
        let at = |t: f32| (((n.start + t) * RATE as f32) as usize).min(song.len());
        let part = &song[at(0.0)..at(0.4)];
        let loud = (part.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>() / part.len().max(1) as f32).sqrt();
        all.push((loud * (n.end - n.start).clamp(0.05, 0.5).sqrt(), n.start));
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    // Not the very loudest few: those are often two things at once.
    let skip = all.len() / 20;
    let all: Vec<(f32, f32)> = all.into_iter().skip(skip).collect();
    let mut here: Vec<Vec<(f32, f32)>> = parts.iter().map(|p| all.iter().filter(|a| p.from <= a.1 && a.1 < p.to).copied().collect()).collect();
    here.retain(|h| h.len() >= 3);
    let middle = |h: &[(f32, f32)]| h[h.len() / 2].0;
    let top = here.iter().map(|h| middle(h)).fold(0f32, f32::max);
    here.retain(|h| middle(h) > top * 0.5);
    let share = many / here.len().max(1);
    let mut out: Vec<f32> = here.iter().flat_map(|h| h.iter().take(share)).map(|a| a.1).collect();
    let rest: Vec<f32> = all.iter().map(|a| a.1).filter(|t| !out.contains(t)).take(many - out.len()).collect();
    out.extend(rest);
    out.sort_by(f32::total_cmp);
    out
}

/// Bring one player as far forward in each part of the song as the notes are on the song's own track.
/// Says how much further back than usual that is, for every `PLACE`.
fn balance(sheet: &Sheet, notes: &[Note], was: &Heard, now: &Heard, frames: &mut [Frame]) -> Vec<f32> {
    let whole = || notes.iter();
    let (Some(a), Some(b)) = (was.strength(whole()), now.strength(whole())) else { return vec![] };
    let usual = a / b.max(1e-9);
    let mut gains = vec![usual; frames.len() / PLACE + 2];
    for s in &sheet.parts {
        let here = || notes.iter().filter(|n| s.from <= n.start && n.start < s.to);
        if let (Some(a), Some(b)) = (was.strength(here()), now.strength(here())) {
            let g = (a / b.max(1e-9)).clamp(usual * 0.25, usual * 4.0);
            let at = |t: f32| ((t * RATE as f32) as usize / PLACE).min(gains.len());
            let (from, to) = (at(s.from), at(s.to));
            gains[from..to].fill(g);
        }
    }
    fx::ride(frames, &gains, PLACE);
    // Softer is also further away, or it sounds like the same player with a fader pulled down.
    gains.iter().map(|g| (-20.0 * (g / usual).log10() * 0.3).clamp(-1.5, 3.0)).collect()
}

/// Give new tracks the treatment the old one had: how much it was squeezed, the room it was in, its
/// tone, how wide it is, and where somebody moved the fader. All tracks of a group get the same, as
/// if they went through one desk. Says what was done.
fn like_the_song(sheet: &Sheet, stem: &str, was: &[Frame], tracks: &mut [&mut Clip], places: &[Vec<f32>], hall: bool) -> String {
    let sum = |tracks: &[&mut Clip]| {
        let mut all = mix(tracks.iter().map(|t| &**t)).frames;
        without_kept(sheet, stem, &mut all);
        all
    };
    let mut say = Vec::new();

    let mut now = sum(tracks);
    let want = fx::shape(was);
    let tries = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0].map(|much| {
        let g = fx::squeeze(&now, much);
        let mut x = now.clone();
        fx::ride(&mut x, &g, fx::STEP);
        (fx::unlike(&fx::shape(&x), &want) + much * 0.05, much, g)
    });
    if let Some((_, much, g)) = tries.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).filter(|t| t.1 > 0.0) {
        tracks.iter_mut().for_each(|t| fx::ride(&mut t.frames, &g, fx::STEP));
        say.push(format!("SQUEEZE {much:.0}"));
        now = sum(tracks);
    }

    // The room: just after a note stops there is nothing else to hear. If nothing ever stops, a little.
    let name = if hall { "HALL" } else { "ROOM" };
    let space = |f: &[Frame]| if hall { fx::big(f) } else { fx::small(f) };
    let room = space(&now);
    // Splitting leaves a little of everybody on every track, which isn't a room. So never more than
    // makes the loud and the soft moments alike.
    let near = |wet: f32| {
        let x: Vec<Frame> = now.iter().zip(&room).map(|(f, w)| [f[0] + w[0] * wet, f[1] + w[1] * wet]).collect();
        fx::unlike(&fx::shape(&x), &want)
    };
    let most = [0.04, 0.08, 0.13, 0.2, 0.3, 0.45].into_iter().map(|w| (near(w), w)).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(0.13, |b| b.1);
    let wet = fx::wet(was, &now, &room).unwrap_or(0.13).clamp(0.04, most * 1.2);
    // Together they have as much of it as the song's own track. Whoever stands further back has more.
    let mean = |p: &Vec<f32>| p.iter().sum::<f32>() / p.len().max(1) as f32;
    let middle = places.iter().map(mean).sum::<f32>() / places.len().max(1) as f32;
    for (t, p) in tracks.iter_mut().zip(places) {
        fx::stage(&mut t.frames, p, PLACE, hall, |z| (wet * 2f32.powf((z - middle) * 0.35)).min(0.8));
    }
    say.push(format!("{name} {:.0}", (wet * 10.0).ceil().min(5.0)));

    // Its tone, in two goes, because neighbouring bands help each other.
    for _ in 0..2 {
        let by = closer(&tone(was), &tone(&sum(tracks)));
        for t in tracks.iter_mut() {
            let mut eq: Vec<Biquad> = BANDS.iter().zip(by).filter(|b| b.1.abs() > 0.5).map(|(b, g)| Biquad::bell(b.0, g * 0.8, 1.1)).collect();
            t.frames.iter_mut().for_each(|f| eq.iter_mut().for_each(|b| b.run(f)));
        }
    }

    // A bass stays in the middle, whatever the splitting did to it.
    let by = 10f32.powf((fx::width(was) - fx::width(&sum(tracks))) / 20.0).clamp(0.3, 2.5);
    tracks.iter_mut().for_each(|t| fx::sides(&mut t.frames, by));
    if by > 1.15 {
        say.push("WIDER".into());
    }

    // Where it swells and where it holds back.
    const PART: usize = RATE as usize * 2 / 5;
    let (old, new) = (fx::curve(was, PART), fx::curve(&sum(tracks), PART));
    let g = 20.0 * (fx::strong(was) / fx::strong(&sum(tracks)).max(1e-6)).max(1e-6).log10();
    let top = |v: &[f32]| v.iter().copied().fold(0f32, f32::max) * 0.001;
    let (a, b) = (top(&old), top(&new));
    let raw: Vec<f32> = (0..new.len())
        .map(|i| {
            let o = old.get(i).copied().unwrap_or(0.0);
            if new[i] < b || o < a { 0.0 } else { ((10.0 * (o / new[i]).log10() - g) * 0.8).clamp(-6.0, 6.0) }
        })
        .collect();
    let ride: Vec<f32> = (0..raw.len())
        .map(|i| {
            let near = &raw[i.saturating_sub(1)..(i + 2).min(raw.len())];
            10f32.powf(near.iter().sum::<f32>() / near.len() as f32 / 20.0)
        })
        .collect();
    tracks.iter_mut().for_each(|t| fx::ride(&mut t.frames, &ride, PART));
    say.push("the fader moves as in the song".into());
    say.join(", ")
}

/// People write a bass an octave above where it sounds, and some files do the same. With the song's
/// own track beside it there is no need to guess: this is how far to move the notes.
pub(crate) fn octave(notes: &[Note], was: &Clip) -> i32 {
    const SIZE: usize = 32_768;
    let fft = rustfft::FftPlanner::new().plan_fft_forward(SIZE);
    let mut fits = [0f32; 3];
    for n in notes.iter().step_by((notes.len() / 60).max(1)) {
        let from = ((n.start + 0.03) * RATE as f32) as usize;
        let to = from + (((n.end - n.start).clamp(0.12, 0.4)) * RATE as f32) as usize;
        let Some(s) = was.frames.get(from..to) else { continue };
        let mut x = vec![rustfft::num_complex::Complex::default(); SIZE];
        for (i, (x, f)) in x.iter_mut().zip(s).enumerate() {
            x.re = (f[0] + f[1]) * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / s.len() as f32).cos());
        }
        fft.process(&mut x);
        let f: Vec<f32> = x[..SIZE / 2].iter().map(|c| c.norm().sqrt()).collect();
        let usual = (f.iter().sum::<f32>() / f.len() as f32).max(1e-9);
        for (k, by) in [-12, 0, 12].into_iter().enumerate() {
            let hz = 440.0 * 2f32.powf((f32::from(n.pitch) + by as f32 - 69.0) / 12.0);
            for h in 1..=10i32 {
                let at = (hz * h as f32 * SIZE as f32 / RATE as f32) as usize;
                let wide = at / 80 + 1;
                let top = f.get(at.saturating_sub(wide)..at + wide + 1).unwrap_or(&[]).iter().copied().fold(0f32, f32::max);
                fits[k] += 0.9f32.powi(h) * top / usual;
            }
        }
    }
    // Only when it is plain. An octave lower always fits a little: every second overtone is there.
    if fits[0] > fits[1] * 1.12 && fits[0] >= fits[2] {
        -12
    } else if fits[2] > fits[1] * 1.12 {
        12
    } else {
        0
    }
}

/// A stretch that stays as it was says nothing about how loud the new players should be.
fn without_kept(sheet: &Sheet, stem: &str, frames: &mut [Frame]) {
    for k in sheet.keep.iter().filter(|k| k.track.eq_ignore_ascii_case(stem)) {
        let at = |t: f32| ((t.max(0.0) * RATE as f32) as usize).min(frames.len());
        let (from, to) = (at(k.from), at(k.to));
        frames.get_mut(from..to).unwrap_or(&mut []).fill([0.0; 2]);
    }
}

/// The song's own track that this instrument is in. One called just what it is comes first.
fn stem<'a>(sheet: &'a Sheet, p: &Player) -> Option<&'a String> {
    if let Some(t) = p.tracks.iter().find_map(|t| sheet.stems.keys().find(|k| k.eq_ignore_ascii_case(t))) {
        return Some(t);
    }
    let fit = |k: &&String| if p.role == "drums" { k.to_lowercase().contains("drum") } else { !voice(k) && fits(k, &p.kind) };
    let other = |k: &String| k.to_lowercase().contains("other");
    sheet.stems.keys().filter(fit).min_by_key(|k| other(k))
}

/// What became of one instrument.
#[derive(Clone, Debug)]
pub struct Played {
    pub name: String,
    /// The instrument that plays it now, or why none does.
    pub with: Result<String, &'static str>,
    pub others: Vec<String>,
    pub notes: usize,
}

#[derive(Default)]
pub struct Replay {
    pub players: Vec<Played>,
    pub credits: Vec<String>,
    /// Each new track by name, all the same length, at the loudness they have in the song.
    pub tracks: Vec<(String, Clip)>,
    /// How much louder each of them was made for that.
    pub gains: Vec<f32>,
    pub voices: Vec<(String, Clip)>,
    /// How loud the song itself is, in LUFS.
    pub loud: Option<f32>,
    /// What each group of tracks went through.
    pub effects: Vec<String>,
    /// How the judges came to these instruments, and what they couldn't put right.
    pub argued: Vec<String>,
}

impl Replay {
    /// The whole song without its voice, and with it if it has one. As loud as the song was: what
    /// is softer sounds worse than it is.
    pub fn mixes(&self) -> (Clip, Option<Clip>) {
        let new = || self.tracks.iter().map(|t| &t.1);
        let (mut bare, mut full) = (mix(new()), (!self.voices.is_empty()).then(|| mix(new().chain(self.voices.iter().map(|t| &t.1)))));
        let mut by = 0.0;
        let whole = full.as_mut().unwrap_or(&mut bare);
        // The limiter takes a little away again, so a second look puts that back.
        for _ in 0..2 {
            let mut c = whole.clone();
            c.louder(by);
            if let (Some(want), Some(is)) = (self.loud, c.loudness()) {
                by = (by + want - is).clamp(-12.0, 12.0);
            }
        }
        whole.louder(by);
        if full.is_some() {
            bare.louder(by);
        }
        (bare, full)
    }
}

pub fn read(file: &Path) -> Result<Sheet, Fault> {
    let text = std::fs::read(file).map_err(|e| Fault::deck(format!("I can't read {}: {e}", file.display())))?;
    serde_json::from_slice(&text).map_err(|e| Fault::deck(format!("{} isn't a song sheet: {e}", file.display())))
}

/// Choose who plays what, and with `sound` play it. `root` is the folder of sounds.
pub fn play(sheet: &Sheet, root: &Path, sound: bool, done: impl FnMut(&str)) -> Result<Replay, Fault> {
    let tracks = match &sheet.score {
        Some(f) => {
            let b = std::fs::read(f).map_err(|e| Fault::deck(format!("I can't read {}: {e}", f.display())))?;
            decks_score::read_midi(&b).ok_or_else(|| Fault::deck(format!("{} isn't a MIDI file I can read", f.display())))?
        }
        None if sound => return Err(Fault::deck("The sheet has no score. Split the song first: sue-no-decks-ear writes the notes down")),
        None => Vec::new(),
    };
    perform(sheet, tracks, root, sound, done)
}

/// Measure who could play each part, on the notes it has, and let the judges argue about it.
fn settle<'a>(
    sheet: &Sheet,
    rows: &'a [Row],
    root: &Path,
    notes: &[Vec<Note>],
    said: &mut Vec<String>,
    mut done: impl FnMut(&str),
) -> Vec<Option<&'a str>> {
    const MANY: usize = 8;
    done("measuring who could play what");
    let measure = |i: usize| -> (Vec<&'a str>, jury::Seat) {
        let (p, n) = (&sheet.instruments[i], &notes[i]);
        let mut seat = jury::Seat { name: p.name.clone(), role: p.role.clone(), notes: n.clone(), cards: vec![], fixed: p.with.is_some() };
        let mut all = if n.is_empty() || p.role == "voice" { vec![] } else { ranked(rows, p, &sheet.music, n) };
        let best = all.first().map_or(0.0, |a| a.0);
        if let Some(w) = &p.with {
            all.retain(|a| a.1 == w);
        } else if !all.is_empty() {
            let by = p.turn % all.len().min(12);
            all.rotate_left(by);
        }
        // Low, middle and high, of what it really has to play.
        let mut keys: Vec<u8> = n.iter().map(|n| n.pitch).collect();
        keys.sort_unstable();
        let tuned = TUNED.contains(&p.kind.as_str());
        let mut names = vec![];
        for (off, name) in all.into_iter().take(MANY) {
            let mut s = Sampler::new(root, rows, name, tuned);
            let amplified = p.kind == "guitar" && p.sound.rough >= 3.5 && !name.to_lowercase().contains("distort");
            let one = |key: Option<u8>| {
                let wave = s.sound(key.map_or(0, i32::from), 0.6, Take::Long)?.wave;
                let mut f = wave[..wave.len().min(RATE as usize * 3 / 2)].to_vec();
                if amplified {
                    pedals::run(&mut f, &pedals::usual(p.sound.rough, false, p.role == "lead"), 0.4);
                }
                Some((key, f))
            };
            let at = |part: usize| keys[(keys.len() - 1) * part / 10];
            let sounds: Vec<(Option<u8>, Vec<Frame>)> = if tuned {
                [2, 5, 8].map(|k| Some(at(k))).into_iter().filter_map(one).collect()
            } else {
                [None].into_iter().filter_map(one).collect()
            };
            let few: Vec<(Option<u8>, &[Frame])> = sounds.iter().map(|s| (s.0, s.1.as_slice())).collect();
            // After TRY OTHERS the first is meant to be another one, so it isn't held against it.
            let off = if p.turn > 0 { 0.0 } else { off - best };
            if let Some(c) = jury::card(name, off, &few) {
                seat.cards.push(c);
                names.push(name);
            }
        }
        (names, seat)
    };
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut all: Vec<(usize, (Vec<&'a str>, jury::Seat))> = std::thread::scope(|s| {
        let work: Vec<_> = (0..3)
            .map(|_| {
                s.spawn(|| {
                    let mut mine = vec![];
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= notes.len() {
                            return mine;
                        }
                        mine.push((i, measure(i)));
                    }
                })
            })
            .collect();
        work.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
    });
    all.retain(|a| !a.1.0.is_empty());
    all.sort_by_key(|a| a.0);
    let (who, seats): (Vec<_>, Vec<_>) = all.into_iter().map(|(i, (names, seat))| ((i, names), seat)).unzip();
    done("the judges argue about who goes with whom");
    let v = jury::argue(&seats);
    said.extend(v.minutes);
    said.push(format!("In all, {:.1} was wrong before and {:.1} after", v.before, v.after));
    said.extend(
        v.open
            .iter()
            .map(|c| format!("NOT SETTLED, for your ears: {}, on {}: {} ({:.1})", jury::JUDGES[c.judge], seats[c.seat].name, c.why, c.points)),
    );
    said.iter().for_each(|m| done(m));
    let mut out = vec![None; notes.len()];
    who.iter().zip(&v.picks).for_each(|((i, names), pick)| out[*i] = names.get(*pick).copied());
    out
}

/// Play notes that are here already.
pub(crate) fn perform(sheet: &Sheet, tracks: Vec<Track>, root: &Path, sound: bool, mut done: impl FnMut(&str)) -> Result<Replay, Fault> {
    let rows = catalogue(root)?;
    touch::known(&sheet.style)?;
    let set = fx::known(&sheet.effects)?;
    // With the song beside it, how much of everything is measured there.
    let fits_song = sheet.score.is_some() && set.is_none();
    let gap =
        60.0 / if sheet.bpm > 0.0 { sheet.bpm } else { 110.0 } * if matches!(sheet.time.as_str(), "12/8" | "6/8" | "9/8") { 2.0 / 3.0 } else { 0.75 };
    let style = touch::style_for(&sheet.style, &sheet.music);
    let mut tracks = tracks;
    if sound && !sheet.written {
        for t in tracks.iter_mut().filter(|t| !t.drums && !voice(&t.name)) {
            let same = sheet.stems.keys().find(|k| k.eq_ignore_ascii_case(&t.name));
            // Somebody wrote this line for one instrument, so they know its octave. Beside a low drone
            // on the same track, "an octave lower" would always seem to fit.
            if same.is_none() && sheet.instruments.iter().any(|p| p.tracks.iter().any(|k| k.eq_ignore_ascii_case(&t.name))) {
                continue;
            }
            let guess = || sheet.instruments.iter().find(|p| p.role != "drums" && on(p, &t.name)).and_then(|p| stem(sheet, p));
            let Some(s) = same.or_else(guess) else { continue };
            let by = octave(&t.notes, &Clip::load(&sheet.stems[s])?);
            if by != 0 {
                done(&format!("{} is written an octave too {}", t.name, if by < 0 { "high" } else { "low" }));
                t.notes.iter_mut().for_each(|n| n.pitch = (i32::from(n.pitch) + by).clamp(0, 127) as u8);
            }
        }
    }
    let mut notes = share(sheet, &tracks);
    let mut struck: Vec<Option<Vec<f32>>> = vec![None; notes.len()];
    let mut heard: BTreeMap<&String, Heard> = BTreeMap::new();
    // Which instrument each new track is.
    let mut whose: Vec<usize> = Vec::new();
    // The tracks of the song that somebody was matched with, one at a time: they are large.
    let mut near_by: Option<(&String, Vec<Frame>)> = None;
    // Where a note of each player can be held against the song, once all is done.
    let mut held: HashMap<usize, (Vec<f32>, f32)> = HashMap::new();
    if sound {
        // What is held, what is struck, and where a whole chord was played: the song's own track knows.
        for (i, p) in sheet.instruments.iter().enumerate() {
            if notes[i].is_empty() || !TUNED.contains(&p.kind.as_str()) || p.role == "voice" {
                continue;
            }
            let Some(s) = stem(sheet, p) else { continue };
            if !heard.contains_key(s) {
                done(&format!("listening to {s}"));
                heard.insert(s, Heard::new(&Clip::load(&sheet.stems[s])?.frames));
            }
            let Some(h) = heard.get(s) else { continue };
            let with = notes[i].iter().filter(|n| notes[i].iter().any(|o| o.pitch != n.pitch && (o.start - n.start).abs() < 0.03)).count();
            let line = matches!(p.kind.as_str(), "bass" | "guitar" | "wind" | "strings") && with * 6 < notes[i].len();
            let before = notes[i].len();
            // A muted string can't ring on, so every stroke that is written down is one. An open one fades.
            let rings = match p.kind.as_str() {
                "guitar" | "bass" if mutes(p) => 0.0,
                "guitar" | "bass" | "keys" => 1.2,
                // A tongue is softer than a pick, and says the same note again all the time.
                "wind" => 0.2,
                _ => f32::MAX,
            };
            let (new, old): (Vec<Note>, Vec<Note>) = notes[i].iter().partition(|n| sheet.edited.contains(n));
            notes[i] = hear::mend(&old, h, line, rings);
            if !new.is_empty() {
                // One at a time still: what sounded before stops for the new one.
                for n in new.iter().filter(|_| line) {
                    notes[i].iter_mut().filter(|o| o.start < n.start && o.end > n.start).for_each(|o| o.end = n.start);
                }
                notes[i].extend(new);
                notes[i].sort_by(|a, b| a.start.total_cmp(&b.start));
            }
            let whole = notes[i].len();
            if p.kind == "guitar" && p.role == "chords" && p.sound.rough >= 3.5 {
                notes[i] = hear::power(&notes[i], h);
            }
            done(&format!(
                "{}: {before} notes were {whole} strokes{}",
                p.name,
                if notes[i].len() > whole { ", many of them power chords" } else { "" }
            ));
            struck[i] = Some(notes[i].iter().map(|n| n.start).filter(|t| rings == 0.0 || h.struck(*t)).collect());
        }
    }
    // How hard every note was played: the song's own track says it, and nothing else does.
    let press = pressure::amount(&sheet.press);
    let mut felt: Vec<Option<Vec<Felt>>> = vec![None; notes.len()];
    if sound && press > 0.0 {
        for (i, p) in sheet.instruments.iter().enumerate() {
            felt[i] = match (sheet.felt.get(&p.name), stem(sheet, p)) {
                (Some(f), _) => Some(f.clone()),
                (_, Some(s)) if !notes[i].is_empty() && p.role != "voice" => {
                    let old: Vec<Note> = notes[i].iter().filter(|n| !sheet.edited.contains(n)).copied().collect();
                    feel(&sheet.stems[s], p, &old, &noise(sheet, &notes, i))?
                }
                _ => None,
            };
        }
    }
    let end = tracks.iter().flat_map(|t| &t.notes).map(|n| n.end).fold(0f32, f32::max);
    let long = ((end + 3.0) * RATE as f32) as usize;
    let mut out = Replay::default();
    let mut credits = BTreeSet::new();
    // Players that share a track of the song share its loudness.
    let mut groups: BTreeMap<Option<&String>, (Vec<usize>, bool)> = BTreeMap::new();
    let chosen = if sheet.argue { settle(sheet, &rows, root, &notes, &mut out.argued, &mut done) } else { vec![None; notes.len()] };
    for (who, (p, n)) in sheet.instruments.iter().zip(&notes).enumerate() {
        let mut near: Vec<&str> = ranked(&rows, p, &sheet.music, n).into_iter().map(|a| a.1).collect();
        if let Some(w) = &p.with {
            let own = near.iter().position(|s| s == w).map(|i| near.remove(i));
            // One that isn't the nearest of its pack isn't in the list, but it can be chosen.
            let any = || {
                rows.iter()
                    .filter(|r| r.kind == p.kind || p.role == "drums" && !TUNED.contains(&r.kind.as_str()))
                    .map(|r| if TUNED.contains(&p.kind.as_str()) { folder(&r.path) } else { layer(&r.path).0 })
                    .find(|s| s == w)
            };
            match own.or_else(any) {
                Some(s) => near.insert(0, s),
                None => return Err(Fault::deck(format!("There is no {} called \"{w}\"", p.kind))),
            }
        } else if !near.is_empty() {
            let by = p.turn % near.len().min(12);
            near.rotate_left(by);
            if let Some(at) = chosen[who].and_then(|c| near.iter().position(|s| *s == c)) {
                let c = near.remove(at);
                near.insert(0, c);
            }
        }
        let mut one =
            Played { name: p.name.clone(), with: Err(""), others: near.iter().skip(1).take(2).map(|s| (*s).into()).collect(), notes: n.len() };
        let Some(&name) = near.first() else {
            one.with = Err(if p.role == "voice" {
                "a voice: the song's own stays"
            } else {
                "no recording of a real one yet, and a synthesizer would stand out"
            });
            out.players.push(one);
            continue;
        };
        one.with = Ok(name.into());
        if p.role == "voice" {
            one.with = Err("a voice: the song's own stays");
        } else if n.is_empty() && !tracks.is_empty() {
            one.with = Err("no notes for it in the score");
        }
        let plays = sound && one.with.is_ok();
        out.players.push(one);
        if !plays {
            continue;
        }
        done(&p.name);
        let tuned = TUNED.contains(&p.kind.as_str());
        let mut s = Sampler::new(root, &rows, name, tuned);
        credits.extend(s.all.first().and_then(|a| shelf::credit(&root.join(a.3))));
        // Two takes of a guitar that plays chords, one on each side, as it is done in a studio.
        let takes: &[f32] = if p.kind == "guitar" && p.role == "chords" { &[-0.85, 0.85] } else { &[0.0] };
        let amplified = p.kind == "guitar" && p.sound.rough >= 3.5 && !name.to_lowercase().contains("distort");
        let mut rack = match (&p.effects, &set) {
            (Some(own), _) if pedals::read(own).is_some() => fx::Rack::new(),
            (Some(own), _) => fx::known(own)?.unwrap_or_default(),
            (None, Some(set)) => set.clone(),
            (None, None) => {
                let mut r = fx::usual(tuned.then(|| Hand::of(&p.kind, name)), p.role == "lead", p.sound.rough, &sheet.music);
                fx::told(&said(p), &mut r);
                r
            }
        };
        let on_stem = stem(sheet, p);
        let fitted = fits_song && on_stem.is_some() && p.effects.is_none();
        // What bends the tone comes with the instrument, and what is around it at the end.
        let around = |e: Effect| matches!(e, Effect::Squeeze | Effect::Room | Effect::Hall | Effect::Wide | Effect::Echo);
        let mut own: fx::Rack = rack.iter().filter(|r| !around(r.0) || fitted && r.0 == Effect::Echo).copied().collect();
        rack.retain(|r| around(r.0));
        if amplified || name.to_lowercase().contains("distort") {
            // It says "dirty" because of the amplifier, and that is here already.
            own.retain(|r| r.0 != Effect::Dirt);
        }
        if amplified && !sheet.bare {
            own.push((Effect::Amp, (p.sound.rough - 3.0) * 2.5));
        }
        if !fitted {
            let all = [own.as_slice(), rack.as_slice()].concat();
            out.effects.push(format!("{}: {}", p.name, fx::text(&all)));
        } else if !own.is_empty() {
            out.effects.push(format!("{}: {}", p.name, fx::text(&own)));
        }
        // Which pedals make a note unfold as it does in the song: that is measured, not guessed.
        let electric = matches!(p.kind.as_str(), "guitar" | "bass") || p.role == "lead" && p.sound.rough >= 3.0;
        let mut mine: Option<Board> = p.effects.as_deref().and_then(pedals::read).transpose()?;
        let mut find = fitted && electric && struck[who].is_some();
        if let Some(b) = &mine {
            // A board that somebody wrote down has its own amplifier, or none on purpose.
            own.retain(|r| !matches!(r.0, Effect::Amp | Effect::Dirt));
            out.effects.retain(|e| !e.starts_with(&format!("{}: ", p.name)));
            out.effects.push(format!("{}: {}", p.name, pedals::text(b)));
        }
        let mut mixed = vec![[0f32; 2]; long];
        for (take, pan) in takes.iter().enumerate() {
            let mut t = vec![[0f32; 2]; long];
            s.turn += take;
            // Nobody plays the same thing twice at exactly the same moment.
            let late = |i: usize| if take == 0 { 0 } else { (i * 7919 % 13) * RATE as usize / 1000 };
            let seed = (who * 101 + take) as u32;
            if tuned {
                let how = How {
                    style,
                    bpm: sheet.grid.then_some(sheet.bpm).filter(|b| *b > 0.0),
                    swung: false,
                    bar: crate::meter::Meter::named(&sheet.time).unwrap_or_default().quarters(),
                    free: sheet.score.is_none(),
                    dirty: amplified || name.to_lowercase().contains("distort"),
                    seed,
                    struck: struck[who].clone(),
                    // On a sheet it says who mutes the strings. Somebody else's short notes ring.
                    mutes: sheet.score.is_some().then(|| mutes(p)),
                    felt: felt[who].clone(),
                    press,
                    did: sheet.hands.get(&p.name).cloned(),
                };
                let hand = Hand::of(&p.kind, name);
                touch::play(&touch::plan(n, hand, &how), (hand, &p.kind), &mut s, late, pressure::gain, &mut t);
                t.truncate(long);
            } else {
                for (i, n) in n.iter().enumerate() {
                    let (start, loud) = if sheet.grid && sheet.bpm > 0.0 && !style.straight() {
                        style.drum(n.start, n.loud, sheet.bpm, seed + i as u32 * 7)
                    } else {
                        (n.start.max(0.0), n.loud)
                    };
                    let hit = felt[who].as_ref().and_then(|f| pressure::at(f, n.start)).map(|f| pressure::scaled(f, press).hard);
                    let loud = hit.unwrap_or(pressure::USUAL + (loud - pressure::USUAL) * press).clamp(0.05, 1.0);
                    let at = (start * RATE as f32) as usize + late(i);
                    let (g, Some(sound)) = (pressure::gain(loud), s.sound(0, loud, Take::Long)) else { continue };
                    // A skin that is hit harder has more of the stick in it.
                    let by = (pressure::db(loud) - pressure::db(sound.hard)) * pressure::brighter(&p.kind) / 10.0;
                    let mut top = pressure::Top::new(if p.kind == "kick" { 700.0 } else { 2500.0 }, by.clamp(-12.0, 8.0));
                    // A hat that closes is silent, however long it was going to ring.
                    let shut = p.kind == "open-hat" && sheet.hands.contains_key(&p.name);
                    let hold = if shut { ((n.end - n.start) * RATE as f32) as usize } else { usize::MAX };
                    t.iter_mut().skip(at).zip(sound.wave.iter()).enumerate().for_each(|(i, (f, w))| {
                        let mut w = top.as_mut().map_or(*w, |t| t.run(*w));
                        if i > hold {
                            w = w.map(|x| x * (-((i - hold) as f32) / (0.018 * RATE as f32)).exp());
                        }
                        *f = [f[0] + w[0] * g, f[1] + w[1] * g];
                    });
                }
            }
            // Who holds a note with their breath or a bow never holds it still. The song knows how.
            if let (true, Some(stem)) = ((fitted || press > 0.0 && !together(n)) && matches!(p.kind.as_str(), "wind" | "strings"), on_stem) {
                if near_by.as_ref().is_none_or(|n| n.0 != stem) {
                    near_by = Some((stem, Clip::load(&sheet.stems[stem])?.frames));
                }
                let old: Vec<Note> = n.iter().filter(|n| !sheet.edited.contains(n)).copied().collect();
                breathe(&mut t, near_by.as_ref().map_or(&[][..], |n| &n.1), &old);
            }
            if let (true, Some(stem)) = (std::mem::take(&mut find), on_stem) {
                if near_by.as_ref().is_none_or(|n| n.0 != stem) {
                    near_by = Some((stem, Clip::load(&sheet.stems[stem])?.frames));
                }
                let song = near_by.as_ref().map_or(&[][..], |n| &n.1);
                let others: Vec<&Vec<Note>> =
                    (0..notes.len()).filter(|i| *i != who && self::stem(sheet, &sheet.instruments[*i]) == Some(stem)).map(|i| &notes[i]).collect();
                let known = struck[who].as_deref().unwrap_or(&[]);
                let mut at = alone(n, known, &others, song, &sheet.parts, 24);
                let mut floor = 0.0;
                if at.len() < 4 && p.role == "lead" {
                    // Above its own lowest note a lead is the loudest there is.
                    // In such a crowd few of its strokes stand out, so any note will do.
                    let any: Vec<f32> = n.iter().map(|n| n.start).collect();
                    at = alone(n, &any, &[], song, &sheet.parts, 24);
                    let low = n.iter().filter(|n| at.contains(&n.start)).map(|n| n.pitch).min().unwrap_or(60);
                    floor = 440.0 * 2f32.powf((f32::from(low) - 69.0) / 12.0) * 0.8;
                }
                done(&format!("finding the pedals of {}, from {} notes", p.name, at.len()));
                match pedals::fit(&t, song, &at, p.kind == "bass", floor) {
                    Some(f) if f.after < f.before - 0.3 => {
                        done(&format!("{}: a note was {:.1} dB unlike the song's, now {:.1}", p.name, f.before, f.after));
                        mine = Some(f.board);
                    }
                    Some(f) => done(&format!("{}: no pedal brings it nearer than {:.1} dB", p.name, f.before)),
                    None => done(&format!("{}: never plays alone, so its pedals are by the book", p.name)),
                }
                held.insert(who, (at, floor));
                if mine.is_none() && own.iter().any(|r| r.0 == Effect::Amp) {
                    mine = Some(pedals::usual(p.sound.rough, p.kind == "bass", p.role == "lead"));
                }
                if let Some(b) = &mine {
                    own.retain(|r| !matches!(r.0, Effect::Amp | Effect::Dirt));
                    out.effects.retain(|e| !e.starts_with(&format!("{}: ", p.name)));
                    own.retain(|r| r.1 > 0.0);
                    let more = if own.is_empty() { String::new() } else { format!(" > {}", fx::text(&own)) };
                    out.effects.push(format!("{}: {}{more}", p.name, pedals::text(b)));
                }
            }
            // Two guitars each have an amplifier of their own, and no two of those are set the same.
            if let Some(b) = &mine {
                let mut b = b.clone();
                if take > 0 {
                    b.iter_mut().filter(|p| p.model.sort != pedals::Sort::Shape).flat_map(|p| &mut p.dials).enumerate().for_each(|(i, d)| {
                        *d = (*d + if i % 2 == 0 { 0.3 } else { -0.3 }).clamp(0.0, 10.0);
                    });
                }
                pedals::run(&mut t, &b, gap);
            }
            fx::run(&mut t, &own, gap);
            let (l, r) = (((1.0 - pan) * 0.5).sqrt(), ((1.0 + pan) * 0.5).sqrt());
            for (m, f) in mixed.iter_mut().zip(&t) {
                *m = [m[0] + f[0] * l, m[1] + f[1] * r];
            }
        }
        if !fitted {
            if p.depth.is_some() {
                rack.retain(|r| !matches!(r.0, Effect::Room | Effect::Hall));
            }
            fx::run(&mut mixed, &rack, gap);
            if let Some(z) = p.depth {
                fx::stage(&mut mixed, &[z], PLACE, false, fx::wet_at);
            }
        }
        // Last, because whatever squeezes the sound would even it out again.
        if let Some(f) = &felt[who] {
            pressure::follow(&mut mixed, n, f, &p.kind, press);
        }
        pedals::aside(&mut mixed, p.side);
        let now = fx::strong(&mixed).max(1e-5);
        let g = 0.1 * 10f32.powf((p.loud - 3.0) * 4.0 / 20.0) / now;
        mixed.iter_mut().flatten().for_each(|x| *x *= g);
        out.gains.push(g);
        let group = groups.entry(on_stem).or_default();
        group.0.push(out.tracks.len());
        group.1 |= rack.iter().any(|r| r.0 == Effect::Hall && r.1 >= 2.5);
        out.tracks.push((p.name.clone(), Clip { frames: mixed }));
        whose.push(who);
    }
    for (stem, (who, hall)) in groups {
        let Some(stem) = stem.filter(|_| sound) else { continue };
        done(&format!("the sound of {stem}"));
        let mut was = Clip::load(&sheet.stems[stem])?.frames;
        without_kept(sheet, stem, &mut was);
        was.resize(was.len().max(long), [0.0; 2]);
        if fits_song {
            // Who is in front in which part of the song.
            let tuned: Vec<usize> = who.iter().copied().filter(|i| struck[whose[*i]].is_some()).collect();
            let mut further: BTreeMap<usize, Vec<f32>> = BTreeMap::new();
            if let Some(h) = heard.get(stem).filter(|_| tuned.len() > 1) {
                for i in tuned {
                    let own = Heard::tones_of(&out.tracks[i].1.frames);
                    further.insert(i, balance(sheet, &notes[whose[i]], h, &own, &mut out.tracks[i].1.frames));
                }
            }
            let mut all: Vec<&mut Clip> = Vec::new();
            let mut places: Vec<Vec<f32>> = Vec::new();
            for (i, t) in out.tracks.iter_mut().enumerate() {
                if who.contains(&i) {
                    all.push(&mut t.1);
                    let p = &sheet.instruments[whose[i]];
                    let z = p.depth.unwrap_or_else(|| stands(p));
                    places.push(match further.remove(&i).filter(|f| !f.is_empty() && p.depth.is_none()) {
                        Some(f) => f.into_iter().map(|f| (z + f).clamp(0.0, 10.0)).collect(),
                        None => vec![z],
                    });
                }
            }
            out.effects.push(format!("{stem}: {}", like_the_song(sheet, stem, &was, &mut all, &places, hall)));
        }
        let mut all = mix(who.iter().map(|i| &out.tracks[*i].1)).frames;
        without_kept(sheet, stem, &mut all);
        let g = fx::strong(&was) / fx::strong(&all).max(1e-5);
        who.iter().for_each(|i| out.tracks[*i].1.frames.iter_mut().flatten().for_each(|x| *x *= g));
        for i in &who {
            let near = held.get(&whose[*i]).and_then(|h| pedals::unlike(&out.tracks[*i].1.frames, &was, &h.0, h.1));
            if let Some(d) = near {
                done(&format!("{}: in the end a note is {d:.1} dB unlike the song's", out.tracks[*i].0));
            }
        }
    }
    if sound {
        done("how loud the song is");
        out.loud = match &sheet.audio {
            Some(f) if f.is_file() => Clip::load(f)?.loudness(),
            _ => {
                let all: Vec<Clip> = sheet.stems.values().map(|f| Clip::load(f)).collect::<Result<_, _>>()?;
                mix(all.iter()).loudness()
            }
        };
        for (name, file) in sheet.stems.iter().filter(|s| voice(s.0)) {
            out.voices.push((name.clone(), Clip::load(file)?));
        }
        let mut kept: BTreeMap<String, Vec<&Keep>> = BTreeMap::new();
        for k in &sheet.keep {
            kept.entry(k.track.to_lowercase()).or_default().push(k);
        }
        // The voice stays whole as it is, so there is nothing to keep of it.
        for (track, spans) in kept.into_iter().filter(|k| !voice(&k.0)) {
            let file = (sheet.stems.iter().find(|s| s.0.eq_ignore_ascii_case(&track)))
                .ok_or_else(|| Fault::deck(format!("The sheet keeps a stretch of \"{track}\", but there is no such stem")))?;
            let mut c = Clip::load(file.1)?;
            let soft = 0.02;
            for (i, f) in c.frames.iter_mut().enumerate() {
                let t = i as f32 / RATE as f32;
                let g = spans.iter().map(|k| ((t - k.from).min(k.to - t) / soft).clamp(0.0, 1.0)).fold(0f32, f32::max);
                *f = [f[0] * g, f[1] * g];
            }
            out.tracks.push((format!("{track} kept from the song"), c));
        }
    }
    out.credits = credits.into_iter().collect();
    Ok(out)
}

/// All of them together, however loud that gets.
fn mix<'a>(all: impl Iterator<Item = &'a Clip>) -> Clip {
    let mut out: Vec<Frame> = Vec::new();
    for c in all {
        out.resize(out.len().max(c.frames.len()), [0.0; 2]);
        out.iter_mut().zip(&c.frames).for_each(|(a, f)| *a = [a[0] + f[0], a[1] + f[1]]);
    }
    Clip { frames: out }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(name: &str, kind: &str, role: &str, describe: &str, parts: &[&str]) -> Player {
        Player {
            name: name.into(),
            kind: kind.into(),
            role: role.into(),
            sound: Feel { bright: 3.0, rings: 3.0, rough: 3.0 },
            describe: describe.into(),
            parts: parts.iter().map(|p| (*p).into()).collect(),
            tracks: Vec::new(),
            loud: 3.0,
            with: None,
            effects: None,
            depth: None,
            side: 0.0,
            turn: 0,
            hand: String::new(),
        }
    }

    #[test]
    fn loud_notes_in_one_part_dont_speak_for_the_song() {
        let notes: Vec<Note> = (0..60).map(|i| Note { start: i as f32, end: i as f32 + 0.5, pitch: 40, loud: 0.8 }).collect();
        let at: Vec<f32> = notes.iter().map(|n| n.start).collect();
        // The first part a bit louder than the second, and a quiet third.
        let song: Vec<Frame> = (0..RATE as usize * 60).map(|i| [[0.5, 0.4, 0.05][i / (RATE as usize * 20)] * (i as f32 * 0.01).sin(); 2]).collect();
        let part = |n: &str, from: f32| Section { name: n.into(), from, to: from + 20.0 };
        let got = alone(&notes, &at, &[], &song, &[part("A", 0.0), part("B", 20.0), part("C", 40.0)], 12);
        let count = |a: f32| got.iter().filter(|t| (a..a + 20.0).contains(*t)).count();
        assert_eq!((got.len(), count(0.0), count(20.0), count(40.0)), (12, 6, 6, 0), "{got:?}");
    }

    #[test]
    fn a_note_breathes_as_it_does_in_the_song() {
        let tone = |g: &dyn Fn(f32) -> f32| -> Vec<Frame> {
            (0..RATE as usize * 2)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    let v: f32 = (1..10).map(|h| (std::f32::consts::TAU * (440.0 * h as f32 * t).fract()).sin() / h as f32).sum();
                    [v * 0.1 * g(t); 2]
                })
                .collect()
        };
        // In the song it swells for a second. Ours is a keyboard's.
        let song = tone(&|t| 0.1 + 0.9 * (t / 1.0).min(1.0));
        let mut ours = tone(&|_| 1.0);
        breathe(&mut ours, &song, &[Note { start: 0.0, end: 1.9, pitch: 69, loud: 0.8 }]);
        let level = |x: &[Frame], t: f32| fx::strong(&x[(t * RATE as f32) as usize..((t + 0.1) * RATE as f32) as usize]);
        assert!(level(&ours, 1.4) > 2.0 * level(&ours, 0.15), "{} {}", level(&ours, 0.15), level(&ours, 1.4));
        assert!(level(&ours, 1.4) / level(&ours, 1.1) < 1.2);
    }

    #[test]
    fn no_machine_stands_in_for_somebody_who_plays() {
        let row = |pack: &str, kind: &str, k: i32| Row { path: format!("free/{pack}/{kind}/notes/{k:03}.flac"), kind: kind.into(), feel: [0.5; 3] };
        let mut rows = vec![];
        for k in 40..60 {
            for (pack, kind) in
                [("Lately Bass", "bass"), ("Sneakybass", "bass"), ("Synth Brass 2", "wind"), ("Pad Choir", "pads"), ("Chamber Orchestra", "strings")]
            {
                rows.push(row(pack, kind, k));
            }
        }
        let who = |kind: &str, describe: &str, music: &str| {
            let p = Player { describe: describe.into(), ..cast_one(kind) };
            ranked(&rows, &p, music, &[]).into_iter().map(|a| a.1.split('/').nth(1).unwrap().to_string()).collect::<Vec<_>>()
        };
        // Nobody said what kind of music it is: that is no reason for a synthesizer.
        assert_eq!(who("bass", "subtle, played with fingers", ""), ["Sneakybass"]);
        assert_eq!(who("pads", "something soft", "METAL"), ["Chamber Orchestra"]);
        assert!(who("wind", "a trumpet", "ROCK").is_empty());
        assert_eq!(who("bass", "", "TECHNO").len(), 2);
        assert_eq!(who("pads", "a synth", "ROCK"), ["Pad Choir"]);
    }

    fn cast_one(kind: &str) -> Player {
        Player {
            name: kind.into(),
            kind: kind.into(),
            role: "lead".into(),
            sound: Feel { bright: 3.0, rings: 3.0, rough: 2.0 },
            describe: String::new(),
            parts: vec![],
            tracks: vec![],
            loud: 3.0,
            with: None,
            effects: None,
            depth: None,
            side: 0.0,
            turn: 0,
            hand: String::new(),
        }
    }

    #[test]
    fn a_song_is_played_by_the_instruments_on_its_sheet() {
        let root = std::env::temp_dir().join(format!("decks-replay-{}", std::process::id()));
        let mut csv = String::from("path,half,kind,bright,rings,rough\n");
        let mut put = |path: &str, half: &str, kind: &str, hz: f32| {
            let file = root.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            let wave = |i: usize| [(std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin() * 0.5; 2];
            Clip { frames: (0..RATE as usize).map(wave).collect() }.save(&file).unwrap();
            csv += &format!("\"{path}\",{half},{kind},1000,1,0.1\n");
        };
        for k in [40, 45, 50, 55, 60, 65] {
            let hz = 440.0 * 2f32.powf((k - 69) as f32 / 12.0);
            put(&format!("free/A, B/guitar/open/{k:03}.wav"), "free", "guitar", hz);
            put(&format!("free/C/guitar/stac/{k:03}.wav"), "free", "guitar", hz);
            put(&format!("private/D/guitar/muted stac/{k:03}.wav"), "private", "guitar", hz);
        }
        put("free/A, B/kick/big_v1_r1.wav", "free", "kick", 60.0);
        std::fs::write(root.join("CATALOGUE.csv"), csv).unwrap();
        std::fs::write(root.join("free/C/PACK.json"), r#"{"name":"C","licence":"CC0 1.0","credit":"Somebody"}"#).unwrap();

        let note = |start: f32, pitch: u8| Note { start, end: start + 0.5, pitch, loud: 0.8 };
        let song = decks_score::Song {
            title: "T".into(),
            artist: String::new(),
            beats: (0..9).map(|i| i as f32 * 0.5).collect(),
            parts: vec![
                decks_score::Part {
                    name: "Guitar".into(),
                    kind: decks_score::Kind::Guitar,
                    notes: vec![note(0.0, 45), note(1.0, 69), note(2.0, 47)],
                },
                decks_score::Part { name: "Drums".into(), kind: decks_score::Kind::Drums, notes: vec![note(0.0, 36)] },
            ],
        };
        std::fs::write(root.join("song.mid"), decks_score::midi(&song)).unwrap();
        let sheet = Sheet {
            argue: false,
            edited: vec![],
            written: false,
            bare: false,
            style: "STRAIGHT".into(),
            effects: "DRY".into(),
            press: String::new(),
            felt: BTreeMap::new(),
            hands: BTreeMap::new(),
            time: String::new(),
            grid: false,
            title: "T".into(),
            bpm: 0.0,
            music: String::new(),
            stems: BTreeMap::new(),
            score: Some(root.join("song.mid")),
            audio: None,
            parts: vec![Section { name: "ONE".into(), from: 0.0, to: 1.9 }, Section { name: "TWO".into(), from: 1.9, to: 9.0 }],
            instruments: vec![
                player("muted guitar", "guitar", "chords", "Short and choked", &["ONE"]),
                player("open guitar", "guitar", "chords", "Rings out, not muted at all", &["TWO"]),
                player("lead", "guitar", "lead", "High notes", &["ONE"]),
                player("bass drum", "kick", "drums", "A plain thump", &[]),
                player("trumpet", "wind", "lead", "There is none on the shelf", &[]),
            ],
            keep: Vec::new(),
        };
        let r = play(&sheet, &root, true, |_| ()).unwrap();
        let count: Vec<usize> = r.players.iter().map(|p| p.notes).collect();
        assert_eq!(count, [1, 1, 1, 1, 0], "every note once, to who plays then");
        assert_eq!(r.players[0].with.as_deref(), Ok("free/C/guitar/stac"), "what is said counts, and a private pack is never used");
        assert_ne!(r.players[1].with.as_deref(), Ok("free/C/guitar/stac"), "not muted");
        assert!(r.players[4].with.is_err() && r.tracks.len() == 4);
        assert!(r.credits.iter().any(|c| c.contains("Somebody")), "{:?}", r.credits);

        // The second guitar's note is a low B, and it starts where the score says.
        let f = &r.tracks[1].1.frames;
        let first = f.iter().position(|f| f[0].abs() > 0.02).unwrap() as f32 / RATE as f32;
        assert!((first - 2.0).abs() < 0.03, "starts at {first}");
        let some = &f[RATE as usize * 21 / 10..RATE as usize * 24 / 10];
        let ups = some.windows(2).filter(|w| w[0][0] <= 0.0 && w[1][0] > 0.0).count() as f32 / 0.3;
        assert!((ups - 123.5).abs() < 5.0, "{ups} Hz");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn what_a_string_is_struck_with_is_another_recording() {
        let row = |at: &str, k: i32| Row { path: format!("free/{at}/{k:03}.flac"), kind: "bass".into(), feel: [0.5; 3] };
        let mut rows = vec![];
        for k in 33..52 {
            for at in [
                "A/bass/finger",
                "A/bass/ghost",
                "A/bass/mute",
                "B/bass/pick",
                "C/bass/slap",
                "C/bass/stac",
                "C/bass/pop",
                "D/bass/dark",
                "D/bass/dark-ghost",
            ] {
                rows.push(row(at, k));
            }
        }
        let with = |hand: &str| ranked(&rows, &Player { hand: hand.into(), ..cast_one("bass") }, "ROCK", &[])[0].1;
        assert_eq!(
            ["FINGERS", "PICK", "SLAP", "PALM MUTED"].map(with),
            ["free/A/bass/finger", "free/B/bass/pick", "free/C/bass/slap", "free/A/bass/mute"]
        );
        // Nobody plays a whole line by pulling, or in ghosts.
        assert!(!with("").ends_with("pop") && !with("").contains("ghost"));
        let of = |name| {
            let s = Sampler::new(Path::new("/"), &rows, name, true);
            (s.pop.len(), s.ghost.len(), s.quick.len())
        };
        assert_eq!(of("free/C/bass/slap"), (19, 0, 19), "a finger pulls beside the thumb");
        assert_eq!(of("free/A/bass/finger"), (0, 19, 19));
        assert_eq!(of("free/D/bass/dark").1, 19, "its ghosts are named after it");
    }

    #[test]
    fn the_short_recordings_of_an_instrument_are_found() {
        let row = |p: &str| Row { path: format!("free/{p}/060_v1_r1.flac"), kind: "wind".into(), feel: [0.0; 3] };
        let rows = [
            "A/wind/horn sus",
            "A/wind/horn stac",
            "A/wind/oboe vib",
            "A/strings/solo violin spic",
            "B/wind/oboe stacc",
            "C/bass/finger",
            "C/bass/mute",
        ]
        .map(row);
        assert_eq!(shorter(&rows, "free/A/wind/horn sus"), Some("free/A/wind/horn stac"));
        assert_eq!(shorter(&rows, "free/A/strings/solo violin arco vib"), Some("free/A/strings/solo violin spic"));
        assert_eq!(shorter(&rows, "free/C/bass/finger"), Some("free/C/bass/mute"));
        assert_eq!(shorter(&rows, "free/A/wind/oboe vib"), None, "not somebody else's");
        assert_eq!(shorter(&rows, "free/A/wind/horn stac"), None);
    }

    #[test]
    fn the_tone_comes_closer_but_stays_its_own() {
        let make = |low: f32, mid: f32| -> Vec<Frame> {
            let s = |i: usize, hz: f32| (i as f32 * hz * std::f32::consts::TAU / RATE as f32).sin();
            (0..RATE as usize * 3).map(|i| [s(i, 100.0) * low + s(i, 330.0) * mid; 2]).collect()
        };
        let (was, now) = (tone(&make(0.5, 0.1)), tone(&make(0.5, 0.3)));
        let by = closer(&was, &now);
        assert!(by[2] < -5.0 && by[0].abs() < 1.0, "{by:?}");
        assert!(closer(&was, &was).iter().all(|b| b.abs() < 0.01));
        let mut late = vec![[0.03; 2]; 700];
        late.extend(vec![[1.0; 2]; 5000]);
        assert_eq!(struck(&late, 1.0), Some(628));
        assert_eq!(struck(&(0..48_000).map(|i| [i as f32 / 48_000.0; 2]).collect::<Vec<_>>(), 1.0), None, "a slow one stays");
    }

    #[test]
    fn a_kept_stretch_does_not_count_for_the_loudness() {
        let sheet: Sheet = serde_json::from_str(
            r#"{"title": "", "instruments": [], "parts": [], "keep": [{"track": "guitar", "from": 1, "to": 2}, {"track": "bass", "from": 0, "to": 9}]}"#,
        )
        .unwrap();
        let mut f = vec![[1f32; 2]; RATE as usize * 3];
        without_kept(&sheet, "Guitar", &mut f);
        assert_eq!(f.iter().filter(|f| f[0] == 0.0).count(), RATE as usize);
        assert_eq!((f[0][0], f[RATE as usize * 3 / 2][0], f[RATE as usize * 5 / 2][0]), (1.0, 0.0, 1.0));
    }

    #[test]
    fn a_note_goes_to_whoever_is_on_that_track_then() {
        let section = |name: &str, from, to| Section { name: name.into(), from, to };
        let mut organ = player("soft organ", "organ", "chords", "", &["QUIET"]);
        organ.tracks = vec!["guitar".into()];
        let mut loud = player("guitars", "guitar", "chords", "", &["LOUD"]);
        loud.tracks = vec!["guitar".into(), "other".into()];
        let sheet = Sheet {
            argue: false,
            edited: vec![],
            written: false,
            bare: false,
            style: "STRAIGHT".into(),
            effects: "DRY".into(),
            press: String::new(),
            felt: BTreeMap::new(),
            hands: BTreeMap::new(),
            time: String::new(),
            grid: false,
            title: String::new(),
            bpm: 0.0,
            music: String::new(),
            stems: BTreeMap::new(),
            score: None,
            audio: None,
            parts: vec![section("LOUD", 0.0, 10.0), section("QUIET", 10.0, 20.0), section("END", 20.0, 30.0)],
            instruments: vec![loud, organ, player("clap", "clap", "drums", "", &["QUIET"]), player("snare", "snare", "drums", "", &["LOUD"])],
            keep: Vec::new(),
        };
        let note = |start: f32, pitch: u8| Note { start, end: start + 0.5, pitch, loud: 0.8 };
        let line = |name: &str, drums, notes| Track { name: name.into(), drums, notes, ..Track::default() };
        let tracks =
            [line("Guitar", false, vec![note(1.0, 50), note(11.0, 50), note(21.0, 50)]), line("Drums", true, vec![note(2.0, 38), note(12.0, 38)])];
        let got: Vec<usize> = share(&sheet, &tracks).iter().map(Vec::len).collect();
        assert_eq!(got, [1, 1, 1, 1], "the last guitar note is a leak, and the second snare is the clap");
    }
}
