//! All tracks: the song that was taken apart, its own instruments below each other, and as many
//! sounds beside them as a person likes. It is also what plays the whole song on TAKE APART, so what
//! is tried there is heard in the song while it goes on.

use crate::apart::WHOLE;
use crate::app::{App, Event, Pick};
use crate::pages::Page;
use crate::sound::{Player, Recorder};
use decks_core::audio::{Clip, RATE};
use decks_core::beat::Tempo;
use decks_core::pattern::Pattern;
use decks_core::recipe;
use decks_core::ring::Ring;
use decks_core::tracks::{Ask, By, LEVELS, Mix, Piece, Reel, Table, Track};
use decks_core::{Fault, Level, Origin, files, fx, mine, pressure, replay, shelf, touch, touch::Way};
use decks_score::Kind;
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const PRESSURE: &str = "How hard every note is played. AS IN THE SONG follows the hands in the recording: a string that is dug into, a cymbal that is only tapped, a hand laid on the strings. TWICE AS MUCH overdoes it. NONE plays every note alike, to hear what the difference is.";

/// The same on TAKE APART and here.
pub const HAND: &str = "What a bass or a guitar is struck with: fingers, a pick, a thumb that slaps with a finger that pulls, or a hand laid on the strings. They are different recordings, not an effect. Other instruments take no notice of it.";

/// A sound by itself, played over the song. The pads have the numbers below it.
const TASTE: usize = 3000;
/// What is tried has no file yet.
const TRIED: &str = "tried";
const SOON: &str = "soon";
const WET: &str = "wet";
/// The most files the list shows.
const MANY: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tk {
    Play,
    Start,
    Back,
    On,
    Loop,
    Zoom(bool),
    Snap,
    Save,
    /// Every track in a file of its own, for another program.
    Each,
    /// Count in whoever records.
    Count,
    /// Sing or play while the song goes on.
    Rec,
    /// The table without a song, and back.
    Blank,
    Undo,
    Split,
    Copy,
    Fit,
    /// The picked clip goes round without a seam, and back.
    Ring,
    Remove,
    /// The song's own instrument, or others.
    Own,
    Others,
    Another,
    Music(bool),
    Style(bool),
    Effects(bool),
    Press(bool),
    Hand(bool),
    /// Which sounds the list shows.
    Shelf(bool),
    Clip(usize),
    All,
    Files,
    /// True: each on its own track.
    Add(bool),
    Track(usize),
    Quiet(usize),
    Solo(usize),
    Level(usize),
    Row(usize),
    Times,
}

pub enum TracksNews {
    Reel(PathBuf, Result<Reel, Fault>),
    Made(PathBuf, By, Result<(Reel, Vec<String>, Vec<String>), Fault>),
    /// Only the stretch from here to there, which is there much sooner.
    Soon(PathBuf, By, (f32, f32), Result<(Reel, Vec<String>, Vec<String>), Fault>),
    /// Which version of the pattern it is.
    Tried(u64, Result<(Clip, Vec<String>), Fault>),
    /// Sounds that were read, to be put down: where, and on which track, or each on its own.
    Add(Vec<(String, PathBuf, Reel)>, Vec<Fault>, f32, Onto),
    Fit(Piece, Result<(PathBuf, Reel), Fault>),
    Ring(PathBuf, Option<Ring>),
    Shelf(bool, Vec<(String, PathBuf)>),
    /// The lanes of a song from the pads, when its beats fall, and whose sounds they are.
    Built(Result<Vec<(String, PathBuf, Reel, bool)>, Fault>, (Vec<f32>, Vec<f32>), Vec<String>),
    Each(Result<(PathBuf, usize, f32), Fault>),
    /// A track with its moves done, and by how many dB it is softer than it should be.
    Wet(Box<Table>, Reel, f32),
    Tempo(PathBuf, Option<Tempo>),
    /// Clips as they were, and as they are on the beat.
    Aligned(Vec<(Piece, Piece)>, Vec<(PathBuf, Reel)>, Vec<Fault>),
    Kept(Result<(PathBuf, String, Clip), Fault>),
    Taste(PathBuf, Result<Clip, Fault>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Onto {
    Own,
    Row,
    Track(usize),
}

/// Somebody who sings or plays over the song.
struct Take {
    /// Where the song begins to play.
    from: f32,
    rolled: bool,
    /// How far the song was ahead of the recording, each time one looked.
    ahead: Vec<f32>,
}

/// How much later than the song itself a sound is that goes out and comes straight back in, in seconds.
/// Measured with tests/sing.sh and tests/rap.sh: PipeWire is quicker than PulseAudio itself. A real room
/// and sound card add a few thousandths.
pub fn late() -> f32 {
    static LATE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *LATE.get_or_init(|| {
        let ask = std::process::Command::new("pactl").arg("info").env("LC_ALL", "C").output();
        let own = ask.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).lines().any(|l| l.trim() == "Server Name: pulseaudio"));
        if own { 0.100 } else { 0.083 }
    })
}

/// Others who are learning a whole track. They stop when nobody waits for it any more.
struct Lesson {
    by: By,
    stop: Arc<AtomicBool>,
}

impl Drop for Lesson {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

/// What they know of it so far.
struct Soon {
    stem: PathBuf,
    by: By,
    span: (f32, f32),
    reel: Arc<Reel>,
}

/// The first stretch is short, so that it is heard soon. While that plays there is time for more.
const FIRST: f32 = 20.0;
const NEXT: f32 = 15.0;

/// A pattern as it was changed, in the place of what the song has there.
pub struct Trial {
    pub name: String,
    clip: Clip,
    reel: Arc<Reel>,
    over: PathBuf,
    places: Vec<(f32, f32)>,
    level: f32,
    thanks: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Snap {
    #[default]
    Beat,
    Bar,
    Free,
}

#[derive(Default)]
pub struct Tracks {
    pub table: Table,
    /// Changed, and not saved yet.
    pub dirty: Option<Instant>,
    pub reels: HashMap<PathBuf, Arc<Reel>>,
    made: Vec<(PathBuf, By, Arc<Reel>)>,
    pub asked: HashSet<PathBuf>,
    /// The tracks that other people are just learning.
    lessons: HashMap<PathBuf, Lesson>,
    soon: Vec<Soon>,
    hurry: Vec<(PathBuf, By)>,
    /// Who plays a track instead of the song's own.
    who: HashMap<PathBuf, String>,
    pub trial: Option<Trial>,
    pub trying: bool,
    pub piece: Option<usize>,
    pub track: Option<usize>,
    undo: Vec<Table>,
    /// What the page shows: from when, and how much of it. Nothing: all of it.
    pub view: Option<(f32, f32)>,
    pub scroll: usize,
    pub snap: Snap,
    pub round: Option<(f32, f32)>,
    /// The sounds to choose from: those of this song, or of the project.
    pub project: bool,
    pub shelf: Vec<(String, PathBuf)>,
    pub chosen: BTreeSet<usize>,
    pub back: usize,
    /// Play as soon as all is read.
    wanted: bool,
    take: Option<Take>,
    /// Record without a bar of clicks first.
    no_count: bool,
    /// Tracks as they sound with their moves: what they were made of, the sound, and its level.
    wet: Vec<(Table, Arc<Reel>, f32)>,
    pub wetting: bool,
    /// Whose own speed was looked for already.
    timed: HashMap<PathBuf, Option<Tempo>>,
    /// What all of it together looks like.
    pub all: Option<Arc<Reel>>,
    /// Which moves the mixer shows.
    pub place: usize,
    pub keeping: bool,
    pub aligning: bool,
    /// The tracks are being written to files.
    pub writing: bool,
    pub fixed: bool,
}

impl Tracks {
    pub fn count(&self) -> bool {
        !self.no_count
    }

    /// How many seconds the song has.
    pub fn long(&self) -> f32 {
        let own = self.table.tracks.iter().filter_map(|t| self.reels.get(t.stem.as_ref()?)).map(|r| r.seconds());
        own.fold(self.table.end(), f32::max)
    }

    /// From when to when the page shows it.
    pub fn shown(&self) -> (f32, f32) {
        let all = if self.table.song.is_some() { self.long() } else { self.long() * 1.15 }.max(20.0);
        self.view.map_or((0.0, all), |v| (v.0.clamp(0.0, (all - v.1).max(0.0)), v.1.min(all)))
    }

    pub fn reading(&self) -> usize {
        self.asked.iter().filter(|a| !self.reels.contains_key(*a)).count()
    }

    pub fn unsaved(&self) -> bool {
        self.dirty.is_some()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn reel(&self, t: &Track) -> Option<&Arc<Reel>> {
        let f = t.stem.as_ref()?;
        let other = t.by.as_ref().and_then(|b| self.made.iter().find(|m| m.0 == *f && m.1 == *b)).map(|m| &m.2);
        // Until the others know it, the song's own plays on.
        other.or_else(|| self.reels.get(f))
    }

    /// Whether other instruments play it by now.
    pub fn learned(&self, t: &Track) -> bool {
        t.by.as_ref().is_some_and(|b| self.made.iter().any(|m| Some(&m.0) == t.stem.as_ref() && m.1 == *b))
    }

    fn stretches<'a>(&'a self, t: &'a Track) -> impl Iterator<Item = &'a Soon> {
        self.soon.iter().filter(|s| t.stem.as_ref() == Some(&s.stem) && t.by.as_ref() == Some(&s.by))
    }

    /// Whether others play it at this moment, though they don't know all of it.
    pub fn soon(&self, t: &Track, at: f32) -> bool {
        self.stretches(t).any(|s| (s.span.0..s.span.1).contains(&at))
    }

    pub fn who(&self, t: &Track) -> &str {
        t.stem.as_ref().and_then(|s| self.who.get(s)).map_or("OTHERS", |s| s)
    }

    /// What the moves of a track, or of all of it, are done to. None if there are none, or if some of it
    /// isn't there yet.
    fn dry(&self, track: Option<usize>) -> Option<Table> {
        let there = |t: &Table| t.pieces.iter().all(|p| p.file.as_os_str().is_empty() || self.reels.contains_key(&p.file));
        let Some(i) = track else {
            let t = &self.table;
            let ready = |k: &Track| if k.by.is_some() { self.learned(k) } else { k.stem.is_none() || self.reel(k).is_some() };
            return (!t.moves.is_empty() && there(t) && t.wrap.is_none() && t.tracks.iter().all(ready)).then(|| t.clone());
        };
        let own = self.table.tracks.get(i).filter(|t| !t.moves.is_empty())?;
        if own.by.is_some() && !self.learned(own) || own.stem.is_some() && self.reel(own).is_none() {
            return None;
        }
        let whole = self.stems();
        let mut pieces = vec![];
        for p in self.table.pieces.iter().filter(|p| p.track == i) {
            let one = Piece { track: 0, every: 0, over: None, ..p.clone() };
            pieces.extend(self.table.again(p, whole).into_iter().map(|at| Piece { at, ..one.clone() }));
            pieces.push(one);
        }
        // Where something else is played instead.
        let over = self.table.pieces.iter().filter(|p| p.over.is_some() && p.over == own.stem && self.table.heard(p.track));
        pieces.extend(over.map(|p| Piece { track: 1, at: p.at, long: p.long, over: p.over.clone(), ..Default::default() }));
        let track = Track { level: 0.0, pan: 0.0, quiet: false, solo: false, marks: vec![], ..own.clone() };
        let t = Table { tracks: vec![track, Track::default()], pieces, beats: self.table.beats.clone(), ..Default::default() };
        there(&t).then_some(t)
    }

    pub fn stems(&self) -> f32 {
        self.table.tracks.iter().filter_map(|t| self.reel(t)).map(|r| r.seconds()).fold(0.0, f32::max)
    }

    fn wet(&self, dry: &Table) -> Option<&(Table, Arc<Reel>, f32)> {
        self.wet.iter().find(|w| w.0 == *dry)
    }

    /// Whether there are moves that aren't heard yet.
    pub fn soaking(&self) -> bool {
        self.wetting || (0..self.table.tracks.len()).map(Some).chain([None]).filter_map(|i| self.dry(i)).any(|d| self.wet(&d).is_none())
    }

    pub fn mix(&self) -> Mix {
        match self.dry(None).and_then(|d| self.wet(&d)) {
            Some((_, r, level)) if self.trial.is_none() => {
                let p = Piece { file: WET.into(), long: r.seconds(), level: *level, ..Default::default() };
                Table { tracks: vec![Track::default()], pieces: vec![p], ..Default::default() }.mix(|_| Some(r.clone()))
            }
            _ => self.parts(),
        }
    }

    /// The same without what is done to all of it together, so each track can still be told apart.
    pub fn parts(&self) -> Mix {
        let mut t = self.table.clone();
        let mut wets = vec![];
        for i in 0..self.table.tracks.len() {
            let Some((_, r, level)) = self.dry(Some(i)).and_then(|d| self.wet(&d)) else { continue };
            // Its clips make way for what became of them. Those that silence the song's own still do.
            t.pieces.iter_mut().filter(|p| p.track == i).for_each(|p| (p.level, p.every) = (-200.0, 0));
            let file = Path::new(WET).join(wets.len().to_string());
            t.pieces.push(Piece { track: i, file, long: r.seconds(), level: *level, ..Default::default() });
            // The song's own is silent all the way: it is in there.
            if let Some(s) = &t.tracks[i].stem {
                t.pieces.push(Piece { track: i, long: r.seconds() + 1.0, over: Some(s.clone()), ..Default::default() });
            }
            wets.push(r.clone());
        }
        for (i, track) in self.table.tracks.iter().enumerate().filter(|t| !self.learned(t.1)) {
            for s in self.stretches(track) {
                let file = Path::new(SOON).join(self.soon.iter().position(|x| std::ptr::eq(x, s)).unwrap_or(0).to_string());
                let long = (s.span.1 - s.span.0).min(s.reel.seconds());
                t.pieces.push(Piece { track: i, file, at: s.span.0, long, over: Some(s.stem.clone()), ..Default::default() });
            }
        }
        if let Some(n) = &self.trial
            && let Some(own) = t.tracks.iter().find(|t| t.stem.as_ref() == Some(&n.over)).cloned()
        {
            // One that was kept there before makes way while another is tried.
            t.pieces.retain(|p| !(p.over.as_ref() == Some(&n.over) && n.places.iter().any(|x| p.at < x.1 && x.0 < p.end())));
            let track = t.tracks.len();
            t.tracks.push(Track { stem: None, by: None, ..own });
            t.pieces.extend(n.pieces(track, TRIED.as_ref()));
        }
        t.mix(|a| match a {
            Ask::Track(t) => self.reel(t).cloned(),
            Ask::File(f) if f == Path::new(TRIED) => self.trial.as_ref().map(|t| t.reel.clone()),
            Ask::File(f) if f.starts_with(WET) => f.file_name()?.to_str()?.parse().ok().and_then(|i: usize| wets.get(i)).cloned(),
            Ask::File(f) if f.starts_with(SOON) => {
                f.file_name()?.to_str()?.parse().ok().and_then(|i: usize| self.soon.get(i)).map(|s| s.reel.clone())
            }
            Ask::File(f) => self.reels.get(f).cloned(),
        })
    }

    /// The piece at this moment of a track, and whether that is near its right-hand end.
    pub fn under(&self, track: usize, at: f32, edge: f32) -> Option<(usize, bool)> {
        // The one that was put there last is on top.
        let i = self.table.pieces.iter().rposition(|p| p.track == track && at >= p.at && at < p.end())?;
        let p = &self.table.pieces[i];
        Some((i, p.end() - at < edge.min(p.long / 3.0)))
    }

    pub fn demo(&mut self) {
        self.fixed = true;
        let wave = |n: usize, long: f32| {
            let v = |i: usize| {
                (0.25 + 0.3 * (i as f32 * 0.013 * (n + 1) as f32).sin().abs() + 0.35 * ((i * (7919 + n * 31) % 97) as f32 / 97.0)).min(1.0)
            };
            Arc::new(Reel::picture((0..(long * decks_core::tracks::FINE as f32) as usize).map(v).collect()))
        };
        let t = &mut self.table;
        t.song = Some("Cold Harbour".into());
        (t.title, t.beats) = ("Cold Harbour".into(), (0..340).map(|i| 0.4 + i as f32 * 0.612).collect());
        for (i, (name, kind)) in
            [("VOCALS", Kind::Voice), ("GUITAR", Kind::Guitar), ("BASS", Kind::Bass), ("DRUMS", Kind::Drums)].into_iter().enumerate()
        {
            t.tracks.push(Track { name: name.into(), stem: Some(name.into()), kind: Some(kind), ..Default::default() });
            self.reels.insert(name.into(), wave(i, 214.0));
        }
        t.tracks[1].by = Some(By { style: "BLUES".into(), ..Default::default() });
        let names = ["TRUMPET CALL", "HARBOUR BELL", "RAIN", "TAMBOURINE", "HAND CLAPS", "ORGAN SWELL", "CHOIR AH", "SHAKER"];
        for (i, name) in names.into_iter().enumerate() {
            self.reels.insert(name.into(), wave(i + 4, 6.0));
            t.tracks.push(Track { name: name.into(), ..Default::default() });
            for k in 0..=(i * 5 % 4) {
                let at = 6.5 + i as f32 * 9.8 + k as f32 * (24.0 + i as f32 * 3.0);
                t.pieces.push(Piece {
                    track: i + 4,
                    name: name.into(),
                    file: name.into(),
                    at,
                    long: 6.0 + (i % 3) as f32 * 5.0,
                    ..Default::default()
                });
            }
        }
        for (i, on) in [(0, vec!["FROM A RADIO"]), (3, vec!["FILTER OPENS", "PUMP", "TAPE STOPS"]), (4, vec!["ECHO", "ECHO AWAY"])] {
            t.tracks[i].moves.on = on.into_iter().map(String::from).collect();
        }
        (t.tracks[5].pan, t.tracks[6].pan) = (-0.4, 0.6);
        for (i, p) in t.pieces.iter_mut().enumerate() {
            p.tempo = Some(Tempo { gap: if i % 3 == 0 { 0.612 } else { 0.55 }, first: 0.0 });
        }
        t.pieces[1].every = 8;
        self.all = Some(wave(3, 214.0));
        (self.piece, self.track) = (Some(1), t.pieces.get(1).map(|p| p.track));
        self.shelf = names.iter().map(|n| (format!("{}.wav", n.to_lowercase()), (*n).into())).collect();
        self.chosen = [1, 3, 4].into();
    }
}

impl Trial {
    fn pieces(&self, track: usize, file: &Path) -> impl Iterator<Item = Piece> {
        self.places.iter().map(move |(from, to)| Piece {
            track,
            name: self.name.clone(),
            file: file.into(),
            at: *from,
            long: (to - from).min(self.reel.seconds()),
            level: self.level,
            over: Some(self.over.clone()),
            thanks: self.thanks.clone(),
            ..Default::default()
        })
    }
}

/// The parts of the song that are on this track.
fn parts(raw: &mine::Raw, stem: &Path) -> Vec<usize> {
    let on = |name: &str| raw.tracks.iter().any(|t| t.0.eq_ignore_ascii_case(name) && t.1 == stem);
    (0..raw.song.parts.len()).filter(|i| on(&raw.song.parts[*i].name)).collect()
}

pub fn sounds_in(dir: &Path, name: &str, deep: usize, out: &mut Vec<(String, PathBuf)>) {
    let mut all: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    all.sort();
    for p in all {
        let own = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let name = if name.is_empty() { own } else { format!("{name}/{own}") };
        if out.len() >= MANY || name.starts_with('.') {
            continue;
        }
        if p.is_dir() && deep > 0 {
            sounds_in(&p, &name, deep - 1, out);
        } else if files::kind(&p) == Some(files::Kind::Sound) {
            out.push((name, p));
        }
    }
}

/// Others play a track of the song, all of it or a stretch.
fn learn(dir: &Path, stem: &Path, by: &By, near: Option<(f32, f32)>) -> Result<(Reel, Vec<String>, Vec<String>), Fault> {
    let raw = mine::source(dir)?;
    let how = Way { style: &by.style, effects: &by.effects, press: &by.press, hand: &by.hand };
    let r = replay::chair(&raw.song, &raw.tracks, &parts(&raw, stem), &shelf::folder(), &by.music, how, by.turn, near)?;
    Ok((Reel::new(&r.0), r.1, r.2))
}

/// "guitar: Electric Guitar Clean" without the first half, which the row says already.
fn names(who: &[String]) -> String {
    let mut all: Vec<&str> = who.iter().map(|w| w.split_once(": ").map_or(w.as_str(), |w| w.1)).collect();
    all.dedup();
    all.join(", ")
}

impl App {
    /// Where the table is kept in the project.
    fn table_file(&self, song: Option<&Path>) -> Option<PathBuf> {
        let name = song.map_or("no song".into(), |s| files::safe_name(&s.file_name().unwrap_or_default().to_string_lossy()));
        Some(self.project.as_ref()?.root.join("tracks").join(format!("{name}.json")))
    }

    pub fn save_table(&mut self) {
        if self.tracks.dirty.take().is_none() {
            return;
        }
        if let Some(f) = self.table_file(self.tracks.table.song.as_deref())
            && let Err(f) = self.tracks.table.save(&f)
        {
            self.fault(f);
        }
    }

    /// Now and then: keep what was changed.
    pub fn tick_table(&mut self) {
        self.hurry();
        if self.tracks.dirty.is_some_and(|t| t.elapsed() > Duration::from_secs(2)) {
            self.save_table();
        }
    }

    /// The table of this song, as it was left, or of none.
    pub fn lay_table(&mut self, song: Option<&Path>) {
        if self.tracks.fixed {
            return;
        }
        self.save_table();
        let old = self.table_file(song).filter(|f| f.is_file());
        let table = match (&old, song) {
            (Some(f), _) => Table::load(f),
            (None, Some(s)) => Table::of(s),
            (None, None) => Ok(Table { title: "NO SONG".into(), ..Default::default() }),
        };
        let (snap, project) = (self.tracks.snap, self.tracks.project || song.is_none());
        self.tracks = Tracks { snap, project, ..Default::default() };
        match table {
            Ok(t) => self.tracks.table = t,
            Err(f) => self.fault(f),
        }
        if crate::mixer::has_tracks(self.page) {
            self.set_table();
        }
        self.look_shelf();
    }

    /// The page is opened.
    pub fn open_table(&mut self) {
        if self.tracks.fixed {
            return;
        }
        if self.apart.open.is_none() && self.tracks.table == Table::default() {
            // Where the person was last time.
            let dir = self.table_file(None).and_then(|f| f.parent().map(Path::to_path_buf));
            let last = dir.and_then(|d| {
                let all = std::fs::read_dir(d).ok()?.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json"));
                all.max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok()).map(|e| e.path())
            });
            let song = last.and_then(|f| Table::load(&f).ok()).and_then(|t| t.song);
            self.open_shelves();
            match song.and_then(|s| self.apart.shelves.iter().find(|x| x.dir == s).cloned()) {
                Some(s) => self.open_song(s),
                None => self.lay_table(None),
            }
        }
        self.set_table();
        self.look_shelf();
    }

    fn look_shelf(&mut self) {
        let (project, song) = (self.tracks.project, self.tracks.table.song.clone());
        let root = self.project.as_ref().map(|p| p.root.clone());
        let post = self.post.clone();
        std::thread::spawn(move || {
            let mut all = vec![];
            match (project, song, root) {
                (false, Some(s), _) => sounds_in(&s, "", 2, &mut all),
                (_, _, Some(r)) => ["samples", "takes", "tracks", "remixes", "parts"].iter().for_each(|d| sounds_in(&r.join(d), d, 2, &mut all)),
                _ => {}
            }
            post(Event::Tracks(TracksNews::Shelf(project, all)));
        });
    }

    /// Read what the table needs and hasn't got, and ask the players to learn what they don't know yet.
    fn set_table(&mut self) {
        if self.tracks.fixed {
            return;
        }
        let t = &mut self.tracks;
        let stems = t.table.tracks.iter().filter_map(|t| t.stem.clone());
        let need: HashSet<PathBuf> = stems.chain(t.table.pieces.iter().map(|p| p.file.clone())).collect();
        let mut new: Vec<PathBuf> = need.into_iter().filter(|f| !t.reels.contains_key(f) && !t.asked.contains(f)).collect();
        new.sort();
        t.asked.extend(new.iter().cloned());
        if !new.is_empty() {
            let all = Arc::new(std::sync::Mutex::new(new));
            for _ in 0..3 {
                let (all, post) = (all.clone(), self.post.clone());
                std::thread::spawn(move || {
                    while let Some(f) = { all.lock().unwrap_or_else(|e| e.into_inner()).pop() } {
                        let r = Clip::load(&f).map(|c| Reel::new(&c));
                        post(Event::Tracks(TracksNews::Reel(f, r)));
                    }
                });
            }
        }
        // Whoever isn't wanted any more stops learning.
        let wanted = |stem: &PathBuf, by: &By| t.table.tracks.iter().any(|x| x.stem.as_ref() == Some(stem) && x.by.as_ref() == Some(by));
        t.lessons.retain(|stem, l| wanted(stem, &l.by));
        let Some(dir) = t.table.song.clone() else { return };
        let new: Vec<(PathBuf, By)> =
            t.table.tracks.iter().filter(|x| !t.learned(x)).filter_map(|x| Some((x.stem.clone()?, x.by.clone()?))).collect();
        for (stem, by) in new {
            if t.lessons.contains_key(&stem) {
                continue;
            }
            let stop = Arc::new(AtomicBool::new(false));
            t.lessons.insert(stem.clone(), Lesson { by: by.clone(), stop: stop.clone() });
            let (post, dir) = (self.post.clone(), dir.clone());
            std::thread::spawn(move || {
                // Somebody who tries one after another doesn't want all of each. And one at a time.
                static ONE: Mutex<()> = Mutex::new(());
                std::thread::sleep(Duration::from_millis(2500));
                let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
                if !stop.load(Relaxed) {
                    let r = learn(&dir, &stem, &by, None);
                    post(Event::Tracks(TracksNews::Made(stem, by, r)));
                }
            });
        }
        self.hurry();
    }

    /// Until others know all of a track, they play the stretch where the song is, and then the next.
    fn hurry(&mut self) {
        if self.tracks.fixed || self.tracks.lessons.is_empty() {
            return;
        }
        let (line, runs) = (self.song_line().0, self.player.as_ref().is_some_and(|p| p.deck == WHOLE));
        let (long, t) = (self.tracks.long(), &mut self.tracks);
        let Some(dir) = t.table.song.clone() else { return };
        let mut ask = vec![];
        for x in t.table.tracks.iter().filter(|x| !t.learned(x)) {
            let (Some(stem), Some(by)) = (&x.stem, &x.by) else { continue };
            if t.hurry.iter().any(|h| h.0 == *stem && h.1 == *by) {
                continue;
            }
            // How far they can play on from here.
            let mut to = line;
            while let Some(s) = t.stretches(x).find(|s| s.span.0 <= to + 0.01 && s.span.1 > to + 0.01) {
                to = s.span.1;
            }
            if to == line {
                ask.push((stem.clone(), by.clone(), (line, line + FIRST)));
            } else if runs && to - line < FIRST && to < long {
                ask.push((stem.clone(), by.clone(), (to, to + NEXT)));
            }
        }
        for (stem, by, span) in ask {
            t.hurry.push((stem.clone(), by.clone()));
            let (post, dir) = (self.post.clone(), dir.clone());
            std::thread::spawn(move || {
                let r = learn(&dir, &stem, &by, Some(span));
                post(Event::Tracks(TracksNews::Soon(stem, by, span, r)));
            });
        }
    }

    /// The names of the tracks that others are learning.
    pub fn learning(&self) -> Option<String> {
        let t = &self.tracks;
        let all: Vec<&str> =
            t.table.tracks.iter().filter(|x| x.stem.as_ref().is_some_and(|s| t.lessons.contains_key(s))).map(|x| x.name.as_str()).collect();
        (!all.is_empty()).then(|| all.join(", "))
    }

    /// Something about it is different: hear it at once, in the same place.
    pub fn heard_table(&mut self) {
        self.set_table();
        self.soak();
        self.time_clips();
        let t = &mut self.tracks;
        t.all = Some(t.parts().picture().into());
        let t = &self.tracks;
        if self.player.as_ref().is_none_or(|p| p.deck != WHOLE) {
            return;
        }
        let m = Arc::new(t.mix());
        let end = t.round.map_or(m.end, |r| frame(r.1));
        let at = self.song_line().0;
        if !self.player.as_mut().is_some_and(|p| p.remix(&m, end)) {
            self.apart.song_at = at;
            self.roll_table();
        }
    }

    /// Do the moves of every track that changed, one after another. Until then it is heard without them.
    fn soak(&mut self) {
        let t = &mut self.tracks;
        if t.fixed || t.wetting {
            return;
        }
        let all: Vec<Table> = (0..t.table.tracks.len()).map(Some).chain([None]).filter_map(|i| t.dry(i)).collect();
        t.wet.retain(|w| all.contains(&w.0));
        // All of it together comes last, when its tracks are done.
        let Some(dry) = all.into_iter().find(|d| t.wet(d).is_none()) else { return };
        let mix = if dry.moves.is_empty() {
            let own = dry.tracks[0].clone();
            dry.mix(|a| match a {
                Ask::Track(_) => t.reel(&own).cloned(),
                Ask::File(f) => t.reels.get(f).cloned(),
            })
        } else {
            t.parts()
        };
        t.wetting = true;
        let post = self.post.clone();
        std::thread::spawn(move || {
            let moves = if dry.moves.is_empty() { &dry.tracks[0].moves } else { &dry.moves };
            let mut f = mix.raw();
            let heard = |x: &[f32; 2]| x[0].abs().max(x[1].abs()) > 0.002;
            let span = (f.iter().position(heard).unwrap_or(0), f.iter().rposition(heard).map_or(0, |i| i + 1));
            f.resize(f.len() + frame(moves.tail()), [0.0; 2]);
            moves.run(&mut f, span, 60.0 / dry.bpm(), dry.beats.first().copied().unwrap_or(0.0));
            f.truncate(f.iter().rposition(|x| x[0].abs().max(x[1].abs()) > 0.0004).map_or(0, |i| i + 1).max(mix.end));
            let top = f.iter().flatten().fold(1f32, |m, v| m.max(v.abs()));
            f.iter_mut().for_each(|x| *x = x.map(|v| v / top));
            post(Event::Tracks(TracksNews::Wet(dry.into(), Reel::new(&Clip { frames: f }), 20.0 * top.log10())));
        });
    }

    /// Find out how fast each clip goes by itself.
    fn time_clips(&mut self) {
        let t = &mut self.tracks;
        if self.page != Page::Mixer || t.fixed || t.reading() > 0 {
            return;
        }
        for p in t.table.pieces.iter_mut().filter(|p| p.tempo.is_none()) {
            p.tempo = t.timed.get(&p.file).copied().flatten();
        }
        let new: Vec<(PathBuf, Arc<Reel>)> = {
            let ask = t.table.pieces.iter().filter(|p| p.tempo.is_none() && !t.timed.contains_key(&p.file));
            // In the order they are in: the first one with a beat may become the beat of the song.
            let mut seen = HashSet::new();
            ask.filter(|p| seen.insert(&p.file)).filter_map(|p| Some((p.file.clone(), t.reels.get(&p.file)?.clone()))).collect()
        };
        if new.is_empty() {
            return;
        }
        t.timed.extend(new.iter().map(|n| (n.0.clone(), None)));
        let post = self.post.clone();
        std::thread::spawn(move || new.into_iter().for_each(|(f, r)| post(Event::Tracks(TracksNews::Tempo(f, r.tempo())))));
    }

    /// Play all of it from where the line is.
    pub fn roll_table(&mut self) {
        if self.recorder.is_some() && (self.tracks.take.is_none() || self.player.is_some()) {
            return self.fault(Fault::deck("Recording. Press STOP REC first"));
        }
        self.set_table();
        let t = &mut self.tracks;
        if t.table.tracks.is_empty() {
            return self.fault(Fault::deck("There is nothing on the tracks yet. Pick sounds on the left and add them"));
        }
        self.player = None;
        if t.reading() > 0 {
            t.wanted = true;
            return;
        }
        let m = Arc::new(t.mix());
        // Whoever sings does it once.
        let once = t.take.is_some();
        let line = frame(self.apart.song_at);
        let round = t.round.or(t.table.wrap.map(|w| (0.0, w))).filter(|_| !once);
        let (from, into, end) = match (round, t.round) {
            (Some(r), _) => {
                let (from, end) = (frame(r.0), frame(r.1).min(m.end));
                // From the line, if that is inside, and then round from the beginning.
                (from, line.checked_sub(from).filter(|n| from + n + RATE as usize / 10 <= end).unwrap_or(0), end)
            }
            (None, Some(r)) => (frame(r.0), 0, frame(r.1).min(m.end)),
            (None, None) => (line, 0, m.end),
        };
        let from = if from + RATE as usize / 10 > end { 0 } else { from };
        // Whoever sings is counted in.
        let lead = (t.count() && t.take.is_some()).then(|| {
            let (many, gap) = t.table.bar_at(from as f32 / RATE as f32);
            decks_core::meter::count_in(many, gap)
        });
        match Player::mix(WHOLE, &m, from, into, end, lead) {
            Ok(p) => self.player = Some(if round.is_some() { p.around() } else { p }),
            Err(f) => self.fault(f),
        }
        self.wire();
    }

    /// Waiting for sounds to be read, and then it plays.
    pub fn table_waits(&self) -> bool {
        self.tracks.wanted
    }

    pub fn table_stays(&mut self) {
        self.tracks.wanted = false;
    }

    pub fn table_round(&mut self, r: Option<(f32, f32)>) {
        self.tracks.round = r.filter(|r| r.1 - r.0 > 0.15);
        let runs = self.player.as_ref().is_some_and(|p| p.deck == WHOLE);
        if runs {
            self.apart.song_at = self.tracks.round.map_or(self.song_line().0, |r| r.0);
            self.roll_table();
        }
    }

    pub fn change_table(&mut self, f: impl FnOnce(&mut Table)) {
        let before = self.tracks.table.clone();
        f(&mut self.tracks.table);
        if self.tracks.table != before {
            self.keep_undo(before);
            self.table_moved();
        }
    }

    pub fn keep_undo(&mut self, before: Table) {
        self.tracks.undo.push(before);
        if self.tracks.undo.len() > 200 {
            self.tracks.undo.remove(0);
        }
    }

    /// It was changed already, step by step under a hand.
    pub fn table_moved(&mut self) {
        self.tracks.dirty.get_or_insert_with(Instant::now);
        let t = &mut self.tracks;
        t.piece = t.piece.filter(|i| *i < t.table.pieces.len());
        t.track = t.track.filter(|i| *i < t.table.tracks.len());
        self.heard_table();
    }

    pub fn snapped(&self, t: f32, free: bool) -> f32 {
        match self.tracks.snap {
            _ if free => t.max(0.0),
            Snap::Free => t.max(0.0),
            s => self.tracks.table.snap(t, s == Snap::Bar),
        }
    }

    pub fn tracks_news(&mut self, n: TracksNews) {
        match n {
            TracksNews::Ring(f, r) => self.ringed(&f, r),
            TracksNews::Reel(f, r) => {
                if !self.tracks.asked.contains(&f) {
                    return;
                }
                let r = r.unwrap_or_else(|e| {
                    self.fault(e);
                    // Silent, and not asked for again.
                    Reel::default()
                });
                self.tracks.reels.insert(f, r.into());
                if self.tracks.reading() == 0
                    && std::mem::take(&mut self.tracks.wanted)
                    && matches!(self.page, Page::Apart | Page::Tracks | Page::Mixer | Page::Pedals)
                {
                    self.roll_table();
                    self.try_it();
                }
                if self.tracks.reading() == 0 {
                    self.heard_table();
                }
            }
            TracksNews::Wet(dry, r, level) => {
                self.tracks.wetting = false;
                self.tracks.wet.push((*dry, r.into(), level));
                self.heard_table();
            }
            TracksNews::Tempo(f, tempo) => {
                self.tracks.timed.insert(f.clone(), tempo);
                self.timed(&f, tempo);
            }
            TracksNews::Aligned(all, reels, faults) => self.aligned(all, reels, faults),
            TracksNews::Kept(r) => {
                self.tracks.keeping = false;
                match r {
                    Ok((f, title, c)) => self.made(&f, title, c),
                    Err(f) => self.fault(f),
                }
            }
            TracksNews::Made(stem, by, r) => {
                let t = &mut self.tracks;
                if t.lessons.get(&stem).is_none_or(|l| l.by != by) {
                    // Another song is on the table by now.
                    return;
                }
                t.lessons.remove(&stem);
                match r {
                    Err(f) => {
                        t.table.tracks.iter_mut().filter(|x| x.stem.as_ref() == Some(&stem) && x.by.as_ref() == Some(&by)).for_each(|x| x.by = None);
                        self.fault(f);
                    }
                    Ok((reel, who, thanks)) => {
                        // This one and the one before, to compare.
                        while t.made.iter().filter(|m| m.0 == stem).count() > 1 {
                            let i = t.made.iter().position(|m| m.0 == stem).unwrap_or(0);
                            t.made.remove(i);
                        }
                        t.made.push((stem.clone(), by.clone(), reel.into()));
                        t.table.tracks.iter_mut().filter(|x| x.stem.as_ref() == Some(&stem)).for_each(|x| x.thanks = thanks.clone());
                        t.soon.retain(|s| s.stem != stem);
                        t.who.insert(stem.clone(), names(&who));
                        self.say(Origin::Deck, Level::Good, format!("All through the song now: {}", who.join(", ")));
                    }
                }
                self.heard_table();
            }
            TracksNews::Soon(stem, by, span, r) => {
                let t = &mut self.tracks;
                t.hurry.retain(|h| *h != (stem.clone(), by.clone()));
                if t.lessons.get(&stem).is_none_or(|l| l.by != by) {
                    return;
                }
                match r {
                    Err(f) => {
                        t.lessons.remove(&stem);
                        t.table.tracks.iter_mut().filter(|x| x.stem.as_ref() == Some(&stem)).for_each(|x| x.by = None);
                        self.fault(f);
                    }
                    Ok((reel, who, thanks)) => {
                        // Those of before aren't heard any more, and the last few are enough.
                        t.soon.retain(|s| s.stem != stem || s.by == by);
                        if t.soon.iter().filter(|s| s.stem == stem).count() > 3 {
                            let i = t.soon.iter().position(|s| s.stem == stem).unwrap_or(0);
                            t.soon.remove(i);
                        }
                        if !who.is_empty() {
                            t.who.insert(stem.clone(), names(&who));
                            t.table.tracks.iter_mut().filter(|x| x.stem.as_ref() == Some(&stem)).for_each(|x| x.thanks = thanks.clone());
                        }
                        t.soon.push(Soon { stem, by, span, reel: reel.into() });
                    }
                }
                self.heard_table();
                self.hurry();
            }
            TracksNews::Tried(v, r) => {
                self.tracks.trying = false;
                if v != self.apart.version() {
                    return self.try_it();
                }
                match r {
                    Err(f) => self.fault(f),
                    Ok((clip, thanks)) => {
                        let Some(p) = self.apart.now.clone() else { return };
                        let part = p.name.rsplitn(3, ' ').nth(2).unwrap_or("").to_string();
                        let own = |t: &Track| t.stem.is_some() && t.name.split(" + ").any(|n| n == part);
                        let Some(over) = self.tracks.table.tracks.iter().find(|t| own(t)).and_then(|t| t.stem.clone()) else { return };
                        let reel = Arc::new(Reel::new(&clip));
                        let at = p.places.first().copied().unwrap_or_default();
                        let (is, was) = (reel.strong(0.0, reel.seconds()), self.tracks.reels.get(&over).map_or(0.0, |r| r.strong(at.0, at.1)));
                        // As loud as what it takes the place of.
                        let level = if is > 1e-4 && was > 1e-4 { (20.0 * (was / is).log10()).clamp(-24.0, 12.0) } else { 0.0 };
                        self.tracks.trial = Some(Trial { name: p.name.clone(), clip, reel, over, places: p.places.clone(), level, thanks });
                        self.heard_table();
                    }
                }
            }
            TracksNews::Add(all, faults, at, onto) => {
                faults.into_iter().for_each(|f| self.fault(f));
                if all.is_empty() {
                    return;
                }
                let named: Vec<(String, PathBuf, f32)> = all.iter().map(|a| (a.0.clone(), a.1.clone(), a.2.seconds())).collect();
                for (_, f, r) in all {
                    self.tracks.asked.insert(f.clone());
                    self.tracks.reels.insert(f, r.into());
                }
                let mut first = 0;
                self.change_table(|t| {
                    first = t.add(&named, at, onto == Onto::Own);
                    if let Onto::Track(i) = onto
                        && i < t.tracks.len() - 1
                    {
                        t.tracks.pop();
                        t.pieces[first..].iter_mut().for_each(|p| p.track = i);
                    }
                });
                let t = &mut self.tracks;
                (t.piece, t.track) = (Some(first), t.table.pieces.get(first).map(|p| p.track));
                t.scroll = t.track.unwrap_or(0);
                t.chosen.clear();
                let n = named.len();
                self.say(Origin::Deck, Level::Good, format!("{n} SOUND{} ADDED. Drag them to where you want them", if n == 1 { "" } else { "S" }));
            }
            TracksNews::Fit(p, r) => match r {
                Err(f) => self.fault(f),
                Ok((file, reel)) => {
                    let long = reel.seconds();
                    self.tracks.asked.insert(file.clone());
                    self.tracks.reels.insert(file.clone(), reel.into());
                    self.change_table(|t| {
                        if let Some(x) = t.pieces.iter_mut().find(|x| **x == p) {
                            (x.file, x.from, x.long, x.tempo) = (file, 0.0, long, None);
                        }
                    });
                }
            },
            TracksNews::Shelf(project, all) => {
                if project == self.tracks.project && self.tracks.shelf != all {
                    (self.tracks.shelf, self.tracks.back) = (all, 0);
                    self.tracks.chosen.clear();
                }
            }
            TracksNews::Built(r, beats, thanks) => match r {
                Err(f) => {
                    self.band.laying = false;
                    self.fault(f);
                }
                Ok(all) => {
                    self.band.laying = false;
                    let named: Vec<_> = all.iter().map(|a| (a.0.clone(), a.1.clone(), a.2.seconds(), a.3)).collect();
                    let folder = named.first().and_then(|n| n.1.parent()).map(Path::to_path_buf).unwrap_or_default();
                    for (_, f, r, _) in all {
                        self.tracks.asked.insert(f.clone());
                        self.tracks.reels.insert(f, r.into());
                    }
                    self.change_table(|t| {
                        t.title = "MY SONG".into();
                        t.lay(&folder, &named, beats, &thanks);
                    });
                    self.say(
                        Origin::Deck,
                        Level::Good,
                        format!("{} players, each on their own track. RECORD OVER IT to sing or play with them", named.len()),
                    );
                }
            },
            TracksNews::Each(r) => {
                self.tracks.writing = false;
                match r {
                    Err(f) => self.fault(f),
                    Ok((to, n, down)) => {
                        let soft = if down > 0.05 { format!(", all {down:.1} dB softer so that none is cut off") } else { String::new() };
                        self.say(Origin::Deck, Level::Good, format!("{n} tracks are in {}{soft}", to.display()));
                    }
                }
            }
            TracksNews::Taste(f, r) => match r {
                Err(f) => self.fault(f),
                Ok(c) => {
                    // Something else was pressed meanwhile.
                    if !self.tracks.chosen.iter().any(|i| self.tracks.shelf.get(*i).is_some_and(|s| s.1 == f)) {
                        return;
                    }
                    let n = c.frames.len();
                    self.bench.finger = None;
                    match Player::start(TASTE, &c.into(), 0, n) {
                        Ok(p) => self.bench.finger = Some(p),
                        Err(f) => self.fault(f),
                    }
                }
            },
        }
    }

    /// Read these and put them down.
    pub fn add_sounds(&mut self, all: Vec<PathBuf>, at: f32, onto: Onto) {
        let post = self.post.clone();
        self.say(Origin::Deck, Level::Info, format!("Reading {}..", all.len()));
        std::thread::spawn(move || {
            let (mut good, mut bad) = (vec![], vec![]);
            for f in all {
                let name = f.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                match Clip::load(&f) {
                    Ok(c) if !c.is_empty() => good.push((name, f, Reel::new(&c))),
                    Ok(_) => bad.push(Fault::deck(format!("{name} is empty"))),
                    Err(e) => bad.push(e),
                }
            }
            post(Event::Tracks(TracksNews::Add(good, bad, at, onto)));
        });
    }

    pub fn add_chosen(&mut self, at: f32, onto: Onto) {
        let t = &self.tracks;
        let all: Vec<PathBuf> = t.chosen.iter().filter_map(|i| Some(t.shelf.get(*i)?.1.clone())).collect();
        if all.is_empty() {
            return self.fault(Fault::deck("Click the sounds you want in the list first. As many as you like"));
        }
        self.add_sounds(all, at, onto);
    }

    /// Hear the pattern as it is now in the song itself, in every place where it is played.
    pub fn try_it(&mut self) {
        let a = &self.apart;
        let was = self.tracks.trial.is_some();
        if !a.other || a.now.is_none() || self.tracks.fixed {
            self.tracks.trial = None;
            if was {
                self.heard_table();
            }
            return;
        }
        let runs = self.player.as_ref().is_some_and(|p| p.deck == WHOLE);
        if !runs || std::mem::replace(&mut self.tracks.trying, true) {
            return;
        }
        let a = &self.apart;
        let Some(p) = a.now.clone() else { return };
        // The song has its own speed.
        let own = a.picked.and_then(|i| a.patterns.get(i)).map_or(p.bpm, |p| p.1.bpm);
        let p = Pattern { bpm: own, ..p };
        let (v, music, how, turn, post) = (a.version(), a.music(), a.way(), a.turn, self.post.clone());
        std::thread::spawn(move || {
            post(Event::Tracks(TracksNews::Tried(v, p.play(&shelf::folder(), music, how, turn))));
        });
    }

    /// What is tried stays in the song, on a track of its own.
    pub fn keep_trial(&mut self) {
        let Some(root) = self.project.as_ref().map(|p| p.root.join("tracks")) else { return };
        let Some(t) = self.tracks.trial.take() else {
            return self.fault(Fault::deck("Nothing is being tried in the song. Press PLAY THE SONG and change something first"));
        };
        let file = files::free(&root, &files::safe_name(&t.name), ".wav");
        if let Err(f) = std::fs::create_dir_all(&root).map_err(|e| Fault::deck(format!("{}: {e}", root.display()))).and_then(|()| t.clip.save(&file))
        {
            self.tracks.trial = Some(t);
            return self.fault(f);
        }
        self.tracks.asked.insert(file.clone());
        self.tracks.reels.insert(file.clone(), t.reel.clone());
        self.change_table(|table| {
            // The one before it in the same places makes way.
            table.pieces.retain(|p| !(p.over.as_ref() == Some(&t.over) && t.places.iter().any(|x| p.at < x.1 && x.0 < p.end())));
            let own = table.tracks.iter().find(|x| x.stem.as_ref() == Some(&t.over));
            let (level, kind) = own.map_or((0.0, None), |o| (o.level, o.kind));
            table.tracks.push(Track { name: t.name.clone(), level, kind, ..Default::default() });
            let n = table.tracks.len() - 1;
            table.pieces.extend(t.pieces(n, &file));
        });
        self.apart.back_to_song();
        self.say(Origin::Deck, Level::Good, format!("{} stays in the song. It has its own track on ALL TRACKS", t.name));
    }

    /// Everybody but the singer on other instruments, one after another, while the song goes on.
    pub fn swap_all(&mut self) {
        let by = self.choices(self.apart.turn);
        self.change_table(|t| t.tracks.iter_mut().filter(|t| t.stem.is_some() && t.kind != Some(Kind::Voice)).for_each(|t| t.by = Some(by.clone())));
        if self.player.as_ref().is_none_or(|p| p.deck != WHOLE) {
            self.roll_table();
        }
    }

    fn choices(&self, turn: usize) -> By {
        let a = &self.apart;
        if self.page == Page::Apart && !a.one {
            // Only what is on show counts: the picked instrument's settings.
            let by = self.tracks.track.and_then(|i| self.tracks.table.tracks.get(i)).and_then(|t| t.by.clone());
            return By { turn, ..by.unwrap_or_default() };
        }
        By { music: a.music().into(), style: a.style.into(), effects: a.effects.into(), press: a.press.into(), hand: a.hand.into(), turn }
    }

    /// Change who plays the picked track.
    fn by(&mut self, f: impl FnOnce(&mut By)) {
        let Some(i) = self.tracks.track.filter(|i| self.can_swap(*i)) else { return };
        let mut by = self.tracks.table.tracks[i].by.clone().unwrap_or_default();
        f(&mut by);
        self.change_table(|t| t.tracks[i].by = Some(by));
    }

    pub fn can_swap(&self, i: usize) -> bool {
        self.tracks.table.tracks.get(i).is_some_and(|t| t.stem.is_some() && t.kind != Some(Kind::Voice))
    }

    /// What is recorded over the song now: for how long, and how loud from 0 to 1.
    pub fn on_tape(&self) -> Option<(f32, f32)> {
        self.recorder.as_ref().filter(|r| r.deck == WHOLE).map(|r| (r.seconds(), r.level()))
    }

    pub fn set_level(&mut self, i: usize, part: f32) {
        if let Some(t) = self.tracks.table.tracks.get_mut(i) {
            let v = LEVELS.0 + part.clamp(0.0, 1.0) * (LEVELS.1 - LEVELS.0);
            // Close to as it was it stops there.
            t.level = if v.abs() < 0.8 { 0.0 } else { (v * 2.0).round() / 2.0 };
            self.table_moved();
        }
    }

    pub fn go_table(&mut self, t: f32) {
        if self.recorder.is_some() {
            return self.fault(Fault::deck("Recording. Press STOP REC first"));
        }
        let end = self.tracks.long();
        self.apart.song_at = t.clamp(0.0, end.max(0.0));
        if self.tracks.round.is_some_and(|r| t < r.0 || t >= r.1) {
            self.tracks.round = None;
        }
        if self.player.as_ref().is_some_and(|p| p.deck == WHOLE) {
            self.roll_table();
        }
    }

    pub fn table(&mut self, a: Tk) {
        let (line, runs) = (self.song_line().0, self.player.as_ref().is_some_and(|p| p.deck == WHOLE));
        if self.recorder.is_some() && !matches!(a, Tk::Play | Tk::Rec | Tk::Quiet(_) | Tk::Solo(_) | Tk::Level(_) | Tk::Track(_) | Tk::Zoom(_)) {
            return self.fault(Fault::deck("Recording. Press STOP REC first"));
        }
        match a {
            Tk::Rec => self.sing(),
            Tk::Play if self.recorder.is_some() => self.stop_recording(),
            Tk::Each => self.each_track(),
            Tk::Count => self.tracks.no_count ^= true,
            Tk::Play => {
                if runs {
                    self.apart.song_at = line;
                    self.player = None;
                } else if !std::mem::take(&mut self.tracks.wanted) {
                    self.roll_table();
                }
            }
            Tk::Start => self.go_table(self.tracks.round.map_or(0.0, |r| r.0)),
            Tk::Back => self.go_table(line - 5.0),
            Tk::On => self.go_table(line + 5.0),
            Tk::Loop => {
                if self.tracks.round.is_some() {
                    return self.table_round(None);
                }
                let t = &self.tracks;
                let r = match t.piece.and_then(|i| t.table.pieces.get(i)) {
                    Some(p) => (p.at, p.end()),
                    // Four bars from here.
                    None => (self.snapped(line, false), self.snapped(line + 8.0, false)),
                };
                self.table_round(Some(r));
            }
            Tk::Zoom(near) => {
                let (from, long) = self.tracks.shown();
                let to = if near { (long / 2.0).max(2.0) } else { long * 2.0 };
                let mid = if (from..from + long).contains(&line) { line } else { from + long / 2.0 };
                self.tracks.view = Some((mid - to / 2.0, to)).filter(|_| to < self.tracks.long().max(20.0));
            }
            Tk::Snap => {
                self.tracks.snap = match self.tracks.snap {
                    Snap::Beat => Snap::Bar,
                    Snap::Bar => Snap::Free,
                    Snap::Free => Snap::Beat,
                }
            }
            Tk::Save => {
                if self.tracks.table.tracks.is_empty() {
                    return self.fault(Fault::deck("There is nothing on the tracks yet"));
                }
                if let Some(who) = self.learning() {
                    return self.fault(Fault::deck(format!("Others are still learning {who}. Save it when they know all of it")));
                }
                if self.tracks.soaking() {
                    return self.fault(Fault::deck("The effects are still being made. Try again in a moment"));
                }
                self.pick(Pick::Save(WHOLE));
            }
            Tk::Blank => {
                self.player.take_if(|p| p.deck == WHOLE);
                self.apart.song_at = 0.0;
                match self.apart.open.as_ref().map(|o| o.dir.clone()).filter(|_| self.tracks.table.song.is_none()) {
                    Some(d) => self.lay_table(Some(&d)),
                    None => self.lay_table(None),
                }
            }
            Tk::Undo => {
                if let Some(t) = self.tracks.undo.pop() {
                    self.tracks.table = t;
                    self.table_moved();
                }
            }
            Tk::Split => {
                let t = &self.tracks;
                let on = |i: &usize| t.table.pieces.get(*i).is_some_and(|p| line > p.at && line < p.end());
                let i = t.piece.filter(on).or_else(|| (0..t.table.pieces.len()).find(|i| on(i) && Some(t.table.pieces[*i].track) == t.track));
                match i {
                    Some(i) => self.change_table(|t| _ = t.split(i, line)),
                    None => self.fault(Fault::deck("The line isn't inside the picked clip. Click in the times above to move the line")),
                }
            }
            Tk::Copy => {
                let Some(p) = self.tracks.piece.and_then(|i| self.tracks.table.pieces.get(i)).cloned() else { return };
                let at = self.snapped(p.end(), false).max(p.at + 0.1);
                self.change_table(|t| t.pieces.push(Piece { at, ..p }));
                self.tracks.piece = Some(self.tracks.table.pieces.len() - 1);
            }
            Tk::Fit => self.fit(),
            Tk::Ring => self.ring(),
            Tk::Remove => {
                let (piece, track) = (self.tracks.piece, self.tracks.track);
                match (piece, track) {
                    (Some(i), _) => self.change_table(|t| _ = t.pieces.remove(i)),
                    (None, Some(i)) if self.tracks.table.tracks[i].stem.is_none() => self.change_table(|t| t.remove_track(i)),
                    (None, Some(_)) => self.fault(Fault::deck("That one belongs to the song. MUTE silences it")),
                    _ => {}
                }
                self.tracks.piece = None;
            }
            Tk::Own => {
                if let Some(i) = self.tracks.track {
                    self.change_table(|t| t.tracks[i].by = None);
                }
            }
            Tk::Others => {
                let by = self.choices(0);
                self.by(|b| *b = by);
            }
            Tk::Another => self.by(|b| b.turn += 1),
            Tk::Music(up) => self.by(|b| {
                (b.music, b.turn) = (recipe::next(&b.music, up).into(), 0);
            }),
            Tk::Style(up) => self.by(|b| b.style = touch::next(&b.style, up).into()),
            Tk::Effects(up) => self.by(|b| b.effects = fx::next(&b.effects, up).into()),
            Tk::Press(up) => self.by(|b| b.press = pressure::next(&b.press, up).into()),
            Tk::Hand(up) => self.by(|b| b.hand = touch::next_hand(&b.hand, up).into()),
            Tk::Shelf(project) => {
                self.tracks.project = project;
                self.look_shelf();
            }
            Tk::Clip(i) => {
                let t = &mut self.tracks;
                self.bench.finger = None;
                if t.chosen.remove(&i) {
                    return;
                }
                t.chosen.insert(i);
                let Some(f) = t.shelf.get(i).map(|s| s.1.clone()).filter(|_| !t.fixed) else { return };
                if self.recorder.is_none() {
                    let post = self.post.clone();
                    std::thread::spawn(move || {
                        let c = Clip::part(&f, 0.0, 12.0);
                        post(Event::Tracks(TracksNews::Taste(f, c)));
                    });
                }
            }
            Tk::All => {
                let t = &mut self.tracks;
                t.chosen = if t.chosen.is_empty() { (0..t.shelf.len()).collect() } else { BTreeSet::new() };
            }
            Tk::Files => self.pick(Pick::Clips),
            Tk::Add(own) => self.add_chosen(self.snapped(line, false), if own { Onto::Own } else { Onto::Row }),
            Tk::Track(i) => (self.tracks.track, self.tracks.piece) = (Some(i), None),
            Tk::Quiet(i) => self.change_table(|t| t.tracks[i].quiet ^= true),
            Tk::Solo(i) => self.change_table(|t| t.tracks[i].solo ^= true),
            Tk::Level(_) | Tk::Row(_) | Tk::Times => {}
        }
    }

    /// The song on the pads, each lane on a track. Made on a thread, so the page is there at once.
    pub fn song_to_tracks(&mut self) {
        let Some(root) = self.project.as_ref().map(|p| p.root.join("built")) else {
            return self.fault(Fault::deck("Open a project first"));
        };
        let (song, sounds, thanks, post) = (self.bench.song.clone(), self.bench.sounds.clone(), self.bench.song.credits(), self.post.clone());
        let clock = song.clock();
        self.lay_table(None);
        self.apart.song_at = clock.at(self.bench.at) as f32;
        self.turn(Page::Tracks);
        std::thread::spawn(move || {
            let make = || {
                std::fs::create_dir_all(&root).map_err(|e| Fault::deck(format!("{}: {e}", root.display())))?;
                let mut out = vec![];
                for (lane, clip, quiet) in song.lanes(&sounds) {
                    let name = decks_core::song::LANES[lane];
                    // What is on the table now may still be undone to, so it stays.
                    let to = files::free(&root, name, ".wav");
                    clip.save(&to)?;
                    out.push((name.to_string(), to, Reel::new(&clip), quiet));
                }
                Ok(out)
            };
            let at = |i: usize| clock.at(i as f32) as f32;
            let beats = ((0..=song.end()).map(at).collect(), song.bars(song.end() + 1).into_iter().map(at).collect());
            post(Event::Tracks(TracksNews::Built(make(), beats, thanks)));
        });
    }

    /// Record the microphone while the song plays from the line, or stop that.
    fn sing(&mut self) {
        if self.recorder.is_some() {
            return self.stop_recording();
        }
        if self.project.is_none() {
            return self.fault(Fault::deck("Open a project first"));
        }
        self.set_table();
        if self.tracks.reading() > 0 {
            return self.fault(Fault::deck("The tracks are still being read. Try again in a moment"));
        }
        let from = self.tracks.round.map_or(self.song_line().0, |r| r.0);
        let from = if from + 0.2 > self.tracks.long() && self.tracks.long() > 0.0 { 0.0 } else { from };
        self.player = None;
        self.bench.finger = None;
        let mic = self.mics.get(self.mic).ok_or_else(|| Fault::deck("No microphone or line in found. Press INPUT to look again"));
        match mic.and_then(|m| Recorder::start(WHOLE, m, self.channel)) {
            Err(f) => self.fault(f),
            Ok(r) => {
                self.recorder = Some(r);
                self.apart.song_at = from;
                self.tracks.take = Some(Take { from, rolled: false, ahead: vec![] });
            }
        }
    }

    /// The song waits for the microphone, so that the first word isn't lost. Then one keeps an eye on
    /// how far apart the two are.
    pub fn singing(&mut self) {
        let Some(have) = self.recorder.as_ref().filter(|r| r.deck == WHOLE).map(Recorder::seconds) else { return };
        let Some(t) = &mut self.tracks.take else { return };
        if !t.rolled {
            if have > 0.0 && !self.tracks.table.tracks.is_empty() {
                self.roll_table();
                match (&mut self.tracks.take, self.player.is_some()) {
                    (Some(t), true) => t.rolled = true,
                    _ => self.stop_recording(),
                }
            }
            return;
        }
        match &self.player {
            Some(p) => {
                let at = p.at() as f32 / RATE as f32;
                // Before the first of it is heard its place doesn't move.
                if at > t.from + 0.05 {
                    t.ahead.push(at - p.late() - have);
                }
            }
            // The song is over, or the stretch that was marked.
            None => self.stop_recording(),
        }
    }

    /// A take is finished: on disk first, then on a track of its own, where it was sung.
    pub fn sung(&mut self, r: Recorder) {
        let Some(mut t) = self.tracks.take.take() else { return };
        let mut clip = r.stop();
        self.player.take_if(|p| p.deck == WHOLE);
        self.apart.song_at = t.from;
        if clip.is_empty() {
            return self.fault(Fault::deck("Nothing was recorded. Check the input and its channel"));
        }
        t.ahead.sort_by(f32::total_cmp);
        // Where in the song the first moment of the recording is.
        let begins = t.ahead.get(t.ahead.len() / 2).map_or(t.from, |a| a - late());
        // Many songs begin with a word before the bar, so the last beat of the count is kept.
        let first = if self.tracks.count() { (t.from - self.tracks.table.bar_at(t.from).1).max(0.0) } else { t.from };
        let early = frame(first - begins).min(clip.frames.len());
        let at = begins.max(first);
        clip.frames.drain(..early);
        // One microphone on the first of two inputs would only be in the left ear.
        let side = |k: usize| clip.frames.iter().fold(0f32, |m, f| m.max(f[k].abs()));
        let (l, r) = (side(0), side(1));
        if l.max(r) > 30.0 * l.min(r) {
            let k = usize::from(r > l);
            clip.frames.iter_mut().for_each(|f| *f = [f[k]; 2]);
        }
        let Some(path) = self.project.as_ref().map(|p| p.take("voice")) else { return };
        if let Err(f) = clip.save(&path) {
            return self.fault(f);
        }
        let n = 1 + self.tracks.table.tracks.iter().filter_map(|t| t.name.strip_prefix("TAKE ")?.parse::<usize>().ok()).max().unwrap_or(0);
        self.tracks.asked.insert(path.clone());
        self.tracks.reels.insert(path.clone(), Reel::new(&clip).into());
        let all = [(format!("TAKE {n}"), path, clip.seconds())];
        self.change_table(|t| _ = t.add(&all, at, true));
        let t = &mut self.tracks;
        (t.piece, t.track) = (Some(t.table.pieces.len() - 1), Some(t.table.tracks.len() - 1));
        t.scroll = t.table.tracks.len() - 1;
        if l.max(r) < 0.001 {
            self.say(Origin::Deck, Level::Warn, format!("TAKE {n} is silent. Try another INPUT or CHANNEL"));
        } else if l.max(r) > 0.99 {
            self.say(
                Origin::Deck,
                Level::Warn,
                format!("TAKE {n} is kept, but it was too loud for the input in places. Turn the microphone down a little"),
            );
        } else {
            self.say(Origin::Deck, Level::Good, format!("TAKE {n} is on its own track. PLAY it with the song. SHIFT and drag moves it a little"));
        }
    }

    /// Every track that is heard in a file of its own, and a project that opens them.
    fn each_track(&mut self) {
        let Some(root) = self.project.as_ref().map(|p| p.root.join("for other programs")) else {
            return self.fault(Fault::deck("Open a project first"));
        };
        if self.tracks.table.tracks.is_empty() {
            return self.fault(Fault::deck("There is nothing on the tracks yet"));
        }
        if self.tracks.reading() > 0 {
            return self.fault(Fault::deck("The tracks are still being read. Try again in a moment"));
        }
        if let Some(who) = self.learning() {
            return self.fault(Fault::deck(format!("Others are still learning {who}. Save it when they know all of it")));
        }
        if self.tracks.soaking() {
            return self.fault(Fault::deck("The effects are still being made. Try again in a moment"));
        }
        if self.tracks.fixed || std::mem::replace(&mut self.tracks.writing, true) {
            return;
        }
        let t = &self.tracks.table;
        let names: Vec<String> = t.tracks.iter().map(|t| t.name.clone()).collect();
        let (mix, title, bpm, thanks, post) = (self.tracks.parts(), t.title.clone(), t.bpm(), t.thanks(), self.post.clone());
        self.deck_says("Writing every track to a file of its own..");
        std::thread::spawn(move || {
            let make = || {
                let to = files::free(&root, &format!("{} - every track", files::safe_name(&title)), "");
                let bad = |e: std::io::Error| Fault::deck(format!("{}: {e}", to.display()));
                std::fs::create_dir_all(&to).map_err(bad)?;
                let mut all = vec![];
                let down = mix.each(|i, c| {
                    let name = names.get(i).map_or("TRIED", |n| n.as_str());
                    let file = format!("{:02} {}.wav", all.len() + 1, files::safe_name(name));
                    c.save(&to.join(&file))?;
                    all.push((name.to_string(), file));
                    Ok(())
                })?;
                std::fs::write(to.join("open in Reaper.rpp"), decks_core::tracks::reaper(&all, mix.end as f32 / RATE as f32, bpm)).map_err(bad)?;
                if !thanks.is_empty() {
                    let text = format!(
                        "The sounds in this song were recorded by these people. Put their names with it when you publish it.\n\n{}\n",
                        thanks.join("\n")
                    );
                    std::fs::write(to.join("credits.txt"), text).map_err(bad)?;
                }
                Ok((to, all.len(), down))
            };
            let r = make();
            post(Event::Tracks(TracksNews::Each(r)));
        });
    }

    /// Make the picked clip last a whole number of beats, without another pitch.
    fn fit(&mut self) {
        let Some(p) = self.tracks.piece.and_then(|i| self.tracks.table.pieces.get(i)).cloned() else { return };
        let Some(root) = self.project.as_ref().map(|p| p.root.join("tracks")) else { return };
        let b = &self.tracks.table.beats;
        let near = b.partition_point(|t| *t < p.at).min(b.len().saturating_sub(2));
        let beat = if b.len() > 1 { b[near + 1] - b[near] } else { 0.5 };
        let Some(whole) = self.tracks.reels.get(&p.file).map(|r| r.seconds()) else { return };
        let part = p.long.min(whole - p.from);
        let beats = (part / beat).round().max(1.0);
        // To the beats as they really fall here.
        let long = match (b.get(near), b.get(near + beats as usize)) {
            (Some(a), Some(z)) => z - a,
            _ => beats * beat,
        };
        if !(0.5..2.0).contains(&(long / part)) {
            return self.fault(Fault::deck("It would have to be more than twice as fast or slow. Make it shorter or longer first"));
        }
        let post = self.post.clone();
        self.say(Origin::Deck, Level::Info, format!("{}: {part:.2} s becomes {beats:.0} beats, {long:.2} s", p.name));
        std::thread::spawn(move || {
            let make = || {
                let c = Clip::part(&p.file, p.from, p.from + part)?.stretch_to((long * RATE as f32) as usize);
                std::fs::create_dir_all(&root).map_err(|e| Fault::deck(format!("{}: {e}", root.display())))?;
                let to = files::free(&root, &format!("{} on the beat", files::safe_name(&p.name)), ".wav");
                c.save(&to)?;
                Ok((to, Reel::new(&c)))
            };
            let r = make();
            post(Event::Tracks(TracksNews::Fit(p, r)));
        });
    }

    /// The picked clip goes round without a seam to the end of what is here, or no more.
    fn ring(&mut self) {
        let Some((i, p)) = self.tracks.piece.and_then(|i| Some((i, self.tracks.table.pieces.get(i)?.clone()))) else { return };
        let Some(reel) = self.tracks.reels.get(&p.file).cloned() else { return };
        if p.ring.is_some() {
            return self.change_table(|t| {
                let p = &mut t.pieces[i];
                (p.ring, p.long) = (None, p.long.min((reel.seconds() - p.from).max(0.1)));
            });
        }
        self.say(Origin::Deck, Level::Info, format!("{}: looking for the best place to go round..", p.name));
        let post = self.post.clone();
        std::thread::spawn(move || post(Event::Tracks(TracksNews::Ring(p.file, reel.ring()))));
    }

    fn ringed(&mut self, file: &Path, ring: Option<Ring>) {
        let Some(r) = ring else {
            return self.fault(Fault::deck(
                "That sound is too short or dies away, so there is no place where it could go round. Its right edge can still be dragged",
            ));
        };
        let table = &self.tracks.table;
        // The one that was asked for, unless another was picked meanwhile.
        let Some(i) = self.tracks.piece.filter(|i| table.pieces.get(*i).is_some_and(|p| p.file == *file && p.ring.is_none())) else { return };
        let turn = r.long() as f32 / RATE as f32;
        // As far as the others go, and at least four times round.
        let others = table.pieces.iter().enumerate().filter(|p| p.0 != i).map(|p| p.1.end()).fold(0.0, f32::max);
        let end = table.wrap.unwrap_or(others);
        self.change_table(|t| {
            let p = &mut t.pieces[i];
            p.ring = Some(r);
            if p.end() < end || end == 0.0 {
                p.long = (end - p.at).max(if t.wrap.is_some() { 0.0 } else { turn * 4.0 }).max(p.long);
            }
        });
        let name = &self.tracks.table.pieces[i].name;
        let how = if r.like > 0.8 { "The two ends are nearly the same" } else { "The two ends fade into each other" };
        self.say(Origin::Deck, Level::Good, format!("{name} goes round every {turn:.1} seconds. {how}"));
    }

    /// What Claude may do on this page. Nothing of a person's is lost: what was on the table goes in a
    /// file of its own first, and UNDO brings it back.
    pub fn claude_tracks(&mut self, ask: &Value) -> Result<Value, Fault> {
        let num = |k: &str| ask[k].as_f64().map(|v| v as f32);
        let action = ask["action"].as_str().unwrap_or("");
        if self.recorder.is_some() && !action.is_empty() {
            return Err(Fault::deck("Somebody is recording. Wait until they stop"));
        }
        match action {
            "" => {}
            "show" => {
                let new = match ask["file"].as_str() {
                    Some(f) => {
                        let root = self.project.as_ref().map(|p| p.root.clone()).unwrap_or_default();
                        let t = Table::load(&root.join(f))?;
                        if t.song.is_some() || t.pieces.iter().any(|p| p.track >= t.tracks.len()) {
                            return Err(Fault::deck("That file isn't a table of tracks without a song"));
                        }
                        Some((root, t))
                    }
                    None => None,
                };
                self.turn(Page::Tracks);
                if let Some((root, new)) = new {
                    if self.tracks.table.song.is_some() {
                        self.player.take_if(|p| p.deck == WHOLE);
                        self.apart.song_at = 0.0;
                        self.lay_table(None);
                    }
                    let old = &self.tracks.table;
                    if !old.tracks.is_empty() && *old != new {
                        old.save(&files::free(&root.join("tracks"), "no song before", ".json"))?;
                    }
                    (self.tracks.round, self.tracks.view, self.tracks.scroll) = (None, None, 0);
                    self.change_table(|t| *t = new);
                }
            }
            "play" => {
                self.turn(Page::Tracks);
                if let Some(t) = num("from") {
                    self.apart.song_at = t.max(0.0);
                }
                self.roll_table();
            }
            "stop" => {
                self.apart.song_at = self.song_line().0;
                self.table_stays();
                self.player.take_if(|p| p.deck == WHOLE);
            }
            "round" => self.table_round(num("from").zip(num("to"))),
            "undo" => self.table(Tk::Undo),
            "loop_clip" => {
                let i = ask["clip"].as_u64().map(|i| i as usize).filter(|i| *i < self.tracks.table.pieces.len());
                let i = i.ok_or_else(|| Fault::deck("loop_clip needs `clip`, a number from the list of clips"))?;
                if !self.tracks.reels.contains_key(&self.tracks.table.pieces[i].file) {
                    return Err(Fault::deck("That clip is still being read. Try again in a moment"));
                }
                (self.tracks.piece, self.tracks.track) = (Some(i), Some(self.tracks.table.pieces[i].track));
                self.ring();
            }
            a => return Err(Fault::deck(format!("There is no action called {a} on ALL TRACKS"))),
        }
        let t = &self.tracks;
        let tracks = t
            .table
            .tracks
            .iter()
            .map(|x| json!({ "name": x.name, "level": x.level, "mute": x.quiet, "solo": x.solo, "sounds_inside": x.marks.len() }));
        let clips = t.table.pieces.iter().enumerate().map(|(i, p)| {
            let every = p.ring.map(|r| rounded(r.long() as f32 / RATE as f32));
            json!({ "clip": i, "track": p.track, "name": p.name, "at": rounded(p.at), "seconds": rounded(p.long), "goes_round_every": every })
        });
        Ok(json!({
            "title": t.table.title, "seconds": rounded(t.long()), "whole_loop": t.table.wrap, "line": rounded(self.song_line().0),
            "playing": self.player.as_ref().is_some_and(|p| p.deck == WHOLE), "still_reading": t.reading(),
            "round": t.round, "tracks": tracks.collect::<Value>(), "clips": clips.collect::<Value>(),
        }))
    }

    pub fn tracks_next(&self) -> (usize, String) {
        let t = &self.tracks;
        let some = t.chosen.len();
        if self.on_tape().is_some() {
            (2, "Recording. Sing or play with the song. STOP REC keeps it on a track of its own.".into())
        } else if t.wanted || t.reading() > 0 {
            (2, format!("Reading the tracks.. {} to go.{}", t.reading(), if t.wanted { " It plays by itself." } else { "" }))
        } else if let Some(name) = self.learning() {
            (3, format!("Others are learning {name}. They come in where the song is now, and know all of it a little later."))
        } else if some > 0 {
            (1, format!("{some} picked. ADD puts them down at the line, or drag them onto the tracks."))
        } else if t.table.tracks.is_empty() {
            (1, "Click sounds in the list and add them, or RECORD. A song comes here from TAKE APART, or from BUILD A SONG.".into())
        } else if self.player.as_ref().is_some_and(|p| p.deck == WHOLE) {
            (2, "It's playing. All you change is heard at once: MUTE, SOLO, the level, and clips you drag.".into())
        } else {
            (2, "PLAY it. RECORD OVER IT to sing or play along, or click sounds on the left and add them. KEEP IT when it is right.".into())
        }
    }
}

fn rounded(t: f32) -> f64 {
    (f64::from(t) * 100.0).round() / 100.0
}

pub fn frame(t: f32) -> usize {
    (f64::from(t.max(0.0)) * f64::from(RATE)) as usize
}

pub fn about(app: &App, a: Tk) -> String {
    let t = &app.tracks;
    match a {
        Tk::Play => "Plays all tracks together from the line, and stops there again. SPACE does the same.",
        Tk::Start => "Moves the line to the beginning. While it goes round: to the beginning of that.",
        Tk::Back => "Five seconds back. The LEFT key does the same.",
        Tk::On => "Five seconds on. The RIGHT key does the same.",
        Tk::Loop if t.round.is_some() => "Stops going round, and plays on to the end.",
        Tk::Loop => "Plays the picked clip's place round and round, or the next eight seconds. You can also drag across the times above the tracks.",
        Tk::Zoom(true) => "Shows less of the song, larger, around the line.",
        Tk::Zoom(false) => "Shows more of the song.",
        Tk::Snap => "Where a clip lands when you drag it: on the nearest BEAT of the song, the nearest BAR, or exactly where you let go. SHIFT is always exact.",
        Tk::Save => "Saves what you hear, all tracks together, as WAV, FLAC or MP3. The tracks stay as they are.",
        Tk::Count => "Lit: a bar of clicks before the song begins when you record, in its own time and at its own speed, so you know when to come in. The clicks aren't in the song. Sing from the beat before it if the words do.",
        Tk::Each => "Writes every track you hear to a WAV of its own, all equally long and as loud as here, into a folder in your project. Any music program can take them. Reaper opens the .rpp file beside them.",
        Tk::Rec if app.on_tape().is_some() => "Stops, and keeps what you sang or played on a track of its own.",
        Tk::Rec => "Plays the song from the line and records your microphone or line in with it. Each time is a new TAKE on its own track. Mark a stretch in the times above and it stops there by itself. Wear headphones, or the song is recorded too.",
        Tk::Blank if t.table.song.is_none() => "Back to the song that is open in TAKE APART.",
        Tk::Blank => "Tracks without a song, to build something from clips only. What is here is kept with its song.",
        Tk::Undo => "Takes back the last change to the tracks.",
        Tk::Split => "Cuts the picked clip in two at the line.",
        Tk::Copy => "Puts the same clip once more, right after this one.",
        Tk::Ring if t.piece.and_then(|i| t.table.pieces.get(i)).is_some_and(|p| p.ring.is_some()) => "The picked clip stops going round without a seam, and is as long as its sound again.",
        Tk::Ring => "Finds the best place for the picked clip to go round, and fades its end into what came before, so there is no seam. Every clip goes round in its own time: several together hardly ever meet the same way twice. Your file stays as it is.",
        Tk::Fit => "Makes the picked clip a little faster or slower, so it lasts whole beats of this song. The pitch stays, and so does your file.",
        Tk::Remove => "Takes the picked clip away, or the picked track with all on it when no clip is picked. Your files stay.",
        Tk::Own => "This track the way it is in the song.",
        Tk::Others => "Plays this track's notes on instruments from your library. The song goes on, and they come in when they know it.",
        Tk::Another => "The next instruments that suit this track.",
        Tk::Music(_) => "Which kind of music the instruments of this track should suit.",
        Tk::Style(_) => "How the notes of this track are played. The notes stay the same.",
        Tk::Effects(_) => "What the other instruments on this track go through: amplifier, echo, room.",
        Tk::Press(_) => PRESSURE,
        Tk::Hand(_) => HAND,
        Tk::Shelf(false) => "Shows the drum hits, notes and loops that were taken out of this song.",
        Tk::Shelf(true) => "Shows the sounds in your project: samples, takes, parts, remixes.",
        Tk::Clip(_) => "Click to hear it and pick it. Pick as many as you like, then add them or drag them onto the tracks. Click again to let it go.",
        Tk::All => "Picks every sound in the list, or none.",
        Tk::Files => "Picks sounds from anywhere on this computer, many at once with CTRL or SHIFT. Or drop files on the tracks.",
        Tk::Add(true) => "Puts every picked sound on a track of its own, all starting at the line.",
        Tk::Add(false) => "Puts the picked sounds on one new track, one after another from the line.",
        Tk::Track(i) if app.can_swap(i) => "Picks this track. Below you choose who plays it.",
        Tk::Track(_) => "Picks this track.",
        Tk::Quiet(_) => "Silences this track, at once. Again brings it back.",
        Tk::Solo(_) => "Only this track is heard, with any others that have SOLO on.",
        Tk::Level(_) => "How loud this track is. Drag it. In the middle of the click it stays as it was: 0.",
        Tk::Row(i) if t.table.tracks.get(i).is_some_and(|t| t.stem.is_some()) => "The song's own track. Click to play from there.",
        Tk::Row(_) => "Drag a clip to another time or track. Drag its right edge: longer than the sound, it goes round. Click beside it to play from there.",
        Tk::Times => "Click to go there. Drag across it to hear that stretch round and round.",
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Clips are picked, added at the line, moved to another song and found again.
    #[test]
    fn many_clips_are_added_and_kept_with_their_song() {
        let dir = std::env::temp_dir().join(format!("decks-tracks-{}", std::process::id()));
        let (root, song) = (dir.join("project"), dir.join("Song"));
        for d in [root.join("samples"), song.join("patterns")] {
            std::fs::create_dir_all(d).unwrap();
        }
        let tone = |f: f32, s: f32| Clip { frames: (0..(s * RATE as f32) as usize).map(|i| [(i as f32 * f * 0.0001).sin() * 0.02; 2]).collect() };
        for i in 0..40 {
            tone(400.0 + i as f32 * 20.0, 0.5).save(&root.join(format!("samples/clip {i:02}.wav"))).unwrap();
        }
        tone(300.0, 8.0).save(&song.join("bass.wav")).unwrap();
        let beats: Vec<String> = (0..16).map(|i| format!("{}", i as f32 * 0.5)).collect();
        let text = format!(
            r#"{{"song":{{"title":"Song","artist":"","beats":[{}],"parts":[]}},"tracks":{{"Bass":{:?}}}}}"#,
            beats.join(","),
            song.join("bass.wav")
        );
        std::fs::write(song.join("SOURCE.json"), text).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let mut a = App::new(root.clone(), Arc::new(move |e| drop(tx.send(e))));
        a.project = Some(decks_core::project::Project::create(&root).unwrap());
        let wait = |a: &mut App, ok: &dyn Fn(&App) -> bool| {
            for _ in 0..500 {
                if ok(a) {
                    return;
                }
                if let Ok(e) = rx.recv_timeout(Duration::from_millis(20)) {
                    a.hear(e);
                }
            }
            panic!("it never came");
        };
        a.open_song(mine::Shelved { title: "Song".into(), dir: song.clone(), other: None });
        a.turn(Page::Tracks);
        wait(&mut a, &|a| a.tracks.reading() == 0 && a.tracks.reels.len() == 1);
        a.table(Tk::Shelf(true));
        wait(&mut a, &|a| a.tracks.shelf.len() == 40);
        a.table(Tk::All);
        a.apart.song_at = 2.1;
        a.table(Tk::Add(true));
        wait(&mut a, &|a| a.tracks.table.pieces.len() == 40);
        assert_eq!(a.tracks.table.tracks.len(), 41);
        assert!(a.tracks.table.pieces.iter().all(|p| p.at == 2.0), "at the beat next to the line");
        let loud = |a: &App| decks_core::fx::strong(&a.tracks.mix().stretch(frame(2.1), frame(2.4)));
        let all = loud(&a);
        a.table(Tk::Solo(0));
        assert!(loud(&a) < all * 0.6, "{} {all}", loud(&a));
        a.table(Tk::Undo);
        a.table(Tk::Split);
        assert_eq!(a.tracks.table.pieces.len(), 41, "the picked one is cut where the line is");
        a.table(Tk::Undo);
        a.table(Tk::Undo);
        assert_eq!(a.tracks.table.pieces.len(), 0);
        a.tracks.chosen = [3, 4, 5].into();
        a.table(Tk::Add(false));
        wait(&mut a, &|a| a.tracks.table.pieces.len() == 3);
        assert_eq!((a.tracks.table.tracks.len(), a.tracks.table.pieces[2].at), (2, 3.0));
        // Tracks without a song are something else, and the song's come back as they were.
        a.table(Tk::Blank);
        assert!(a.tracks.table.tracks.is_empty());
        a.table(Tk::Blank);
        assert_eq!(a.tracks.table.pieces.len(), 3);
        wait(&mut a, &|a| a.tracks.reading() == 0);
        assert!((a.tracks.long() - 8.0).abs() < 0.01);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Claude puts a loop on the page. What a person had there is kept, and one of its clips goes round.
    #[test]
    fn claude_shows_a_loop_and_nothing_is_lost() {
        let root = std::env::temp_dir().join(format!("decks-shown-{}", std::process::id()));
        std::fs::create_dir_all(root.join("tracks")).unwrap();
        let tone = Clip { frames: (0..RATE as usize * 3).map(|i| [(i as f32 * 0.05).sin() * 0.1; 2]).collect() };
        tone.save(&root.join("tracks/pad.wav")).unwrap();
        let mut new = Table { title: "CALM".into(), wrap: Some(9.0), ..Default::default() };
        new.add(&[("PAD".into(), root.join("tracks/pad.wav"), 3.0)], 0.0, true);
        new.tracks[0].marks = vec![decks_core::tracks::Mark { at: 1.0, long: 1.0, note: 60, name: "C4".into() }];
        new.save(&root.join("tracks/calm.json")).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let mut a = App::new(root.clone(), Arc::new(move |e| drop(tx.send(e))));
        a.project = Some(decks_core::project::Project::create(&root).unwrap());
        a.turn(Page::Tracks);
        a.change_table(|t| t.tracks.push(Track { name: "MINE".into(), ..Default::default() }));
        assert!(a.claude_tracks(&json!({ "action": "show", "file": "tracks/none.json" })).is_err() && a.tracks.table.tracks[0].name == "MINE");
        a.claude_tracks(&json!({ "action": "show", "file": "tracks/calm.json" })).unwrap();
        assert_eq!((a.tracks.table.title.as_str(), a.tracks.table.tracks[0].marks.len()), ("CALM", 1));
        let kept = Table::load(&root.join("tracks/no song before.json")).unwrap();
        assert_eq!(kept.tracks[0].name, "MINE");
        let wait = |a: &mut App, ok: &dyn Fn(&App) -> bool| {
            for _ in 0..1500 {
                if ok(a) {
                    return;
                }
                if let Ok(e) = rx.recv_timeout(Duration::from_millis(20)) {
                    a.hear(e);
                }
            }
            panic!("it never came");
        };
        wait(&mut a, &|a| a.tracks.reading() == 0);
        a.claude_tracks(&json!({ "action": "loop_clip", "clip": 0 })).unwrap();
        wait(&mut a, &|a| a.tracks.table.pieces[0].ring.is_some());
        assert_eq!(a.tracks.table.pieces[0].long, 9.0, "to the end of the whole");
        a.table(Tk::Ring);
        assert_eq!((a.tracks.table.pieces[0].ring, a.tracks.table.pieces[0].long), (None, 3.0));
        for _ in 0..3 {
            a.table(Tk::Undo);
        }
        assert_eq!(a.tracks.table.tracks[0].name, "MINE");
        std::fs::remove_dir_all(root).unwrap();
    }

    /// What Claude makes is in the player and listed, and doesn't start by itself.
    #[test]
    fn what_is_made_is_ready_to_play() {
        let root = std::env::temp_dir().join(format!("decks-made-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut a = App::new(root.clone(), Arc::new(|_| {}));
        // Never the list of whoever runs the tests.
        a.library = decks_core::library::Library::at(&root);
        let clip = || Clip { frames: vec![[0.1; 2]; RATE as usize] };
        a.hear(Event::Made(root.join("one.wav"), "One".into(), Ok(clip())));
        a.hear(Event::Made(root.join("two.wav"), "Two".into(), Ok(clip())));
        assert_eq!(a.library.next.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["Two", "One"]);
        assert_eq!((a.track.as_ref().unwrap().title.as_str(), a.song.as_ref()), ("Two", Some(&a.library.next[0].id)));
        assert!(a.player.is_none());
        a.act(crate::app::Act::SongOff);
        assert!(a.track.is_none() && a.library.next.len() == 1);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// With a real song: `SONG=/folder/of/a/song cargo test --release -p sue-no-decks -- --ignored tried --nocapture`.
    /// Plays into the sound card, so point PULSE_SINK at a made-up one.
    #[test]
    #[ignore]
    fn what_is_tried_comes_into_a_real_song() {
        let Some(dir) = std::env::var_os("SONG").map(PathBuf::from) else { return };
        let root = std::env::temp_dir().join(format!("decks-tried-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let mut a = App::new(root.clone(), Arc::new(move |e| drop(tx.send(e))));
        a.project = Some(decks_core::project::Project::create(&root).unwrap());
        a.page = Page::Apart;
        let wait = |a: &mut App, what: &str, ok: &dyn Fn(&App) -> bool| {
            let from = Instant::now();
            while !ok(a) {
                assert!(from.elapsed() < Duration::from_secs(60), "{what} never came");
                a.tick();
                if let Ok(e) = rx.recv_timeout(Duration::from_millis(5)) {
                    a.hear(e);
                }
            }
            println!("{what}: {:.2} s", from.elapsed().as_secs_f32());
        };
        let runs = |a: &App| a.player.as_ref().is_some_and(|p| p.deck == WHOLE);
        a.open_song(mine::Shelved { title: "Song".into(), dir, other: None });
        let i = a.apart.patterns.iter().position(|p| p.1.kind == Kind::Bass).unwrap();
        a.apart(crate::apart::Apart::Pick(i));
        a.play_whole(a.apart.patterns[i].1.places[0].0);
        wait(&mut a, "the song plays", &runs);
        let (at, start) = (a.song_line().0, Instant::now());
        a.apart(crate::apart::Apart::Real(false));
        wait(&mut a, "other instruments in the song", &|a| a.tracks.trial.is_some());
        a.apart(crate::apart::Apart::Move(true));
        let old = Arc::as_ptr(&a.tracks.trial.as_ref().unwrap().reel);
        wait(&mut a, "other notes in the song", &|a| a.tracks.trial.as_ref().is_some_and(|t| Arc::as_ptr(&t.reel) != old));
        let t = a.tracks.trial.as_ref().unwrap();
        println!("{} in {} places, {:+.1} dB", t.name, t.places.len(), t.level);
        a.keep_trial();
        assert!(a.tracks.table.pieces.iter().all(|p| p.over.is_some() && p.file.is_file()));
        let went = a.song_line().0 - at - start.elapsed().as_secs_f32();
        assert!(runs(&a) && went.abs() < 0.3, "the song went on meanwhile: {went}");
        a.apart.one = false;
        // The slowest there is. Two presses: the first one isn't waited for.
        let i = a.tracks.table.tracks.iter().position(|t| t.kind == Some(Kind::Guitar)).unwrap();
        a.apart(crate::apart::Apart::Swap(i));
        a.apart(crate::apart::Apart::Swap(i));
        let on = move |a: &App| a.tracks.soon(&a.tracks.table.tracks[i], a.song_line().0) || a.tracks.learned(&a.tracks.table.tracks[i]);
        wait(&mut a, "others play the guitar where the song is", &on);
        let gone = std::cell::Cell::new(0);
        wait(&mut a, "and all of it", &|a| {
            // The desk looks after it many times a second.
            gone.set(gone.get() + usize::from(!on(a)));
            a.tracks.lessons.is_empty()
        });
        assert_eq!(gone.get(), 0, "the song's own guitar came back in between");
        assert!(runs(&a) && a.tracks.learned(&a.tracks.table.tracks[i]));
        std::fs::remove_dir_all(root).unwrap();
    }
}
