//! Plugins: effects and instruments that somebody installed for any other music program. The desk never opens one
//! itself. `sue-no-decks-plug` does, once for every sound, so that a bad plugin only ends itself.

use crate::app::{App, Event};
use crate::editor::Editor;
use crate::pages::Page;
use crate::sound::Player;
use decks_core::Fault;
use decks_core::audio::{Clip, RATE};
use decks_core::files;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// The number of the player that this page has.
pub const PLUG: usize = 2003;
/// How much is tried at a time, in seconds. KEEP IT does all of it.
const LISTEN: usize = 30;
/// Dials that are shown together.
pub const DIALS: usize = 12;
/// A hand that turns a dial has to rest for this long.
const REST: Duration = Duration::from_millis(180);

pub const KINDS: [&str; 8] = ["SPACE", "ECHO", "TONE", "LOUDNESS", "COLOUR", "OTHER", "INSTRUMENTS", "ALL"];
const PLAYED: usize = ALL - 1;
const ALL: usize = KINDS.len() - 1;
pub const FROM: [&str; 3] = ["DECK A", "DECK B", "THE PLAYER"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Plug {
    Row(usize),
    Kind(usize),
    /// Look for plugins again.
    Look,
    Dial(usize),
    More(bool),
    Normal,
    From(usize),
    /// The notes after these, or before.
    Notes(bool),
    Play,
    With(bool),
    Loop,
    Keep,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dial {
    pub id: u32,
    pub name: String,
    pub low: f64,
    pub high: f64,
    pub normal: f64,
    pub steps: bool,
    pub unit: String,
    /// What each step is called, from the lowest.
    pub names: Vec<String>,
}

impl Dial {
    pub fn turn(&self, v: f64) -> f32 {
        ((v - self.low) / (self.high - self.low).max(1e-12)).clamp(0.0, 1.0) as f32
    }

    fn at(&self, turn: f32) -> f64 {
        let v = self.low + (self.high - self.low) * f64::from(turn.clamp(0.0, 1.0));
        if self.steps { v.round().clamp(self.low, self.high) } else { v }
    }

    pub fn says(&self, v: f64) -> String {
        if let Some(n) = self.names.get((v - self.low).round().max(0.0) as usize) {
            return n.clone();
        }
        let places = match (self.high - self.low).abs() {
            _ if self.steps => 0,
            r if r >= 200.0 => 0,
            r if r >= 20.0 => 1,
            _ => 2,
        };
        format!("{v:.places$}{}", self.unit)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plugin {
    pub id: String,
    pub file: PathBuf,
    pub name: String,
    pub by: String,
    pub about: String,
    pub changes_sound: bool,
    pub plays: bool,
    pub features: Vec<String>,
    pub dials: Vec<Dial>,
}

impl Plugin {
    /// An old one from Windows.
    pub fn windows(&self) -> bool {
        self.file.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll"))
    }

    /// It makes a sound of its own, from notes. A sampler takes sound as well, and has nothing to play
    /// until somebody gives it recordings, which can't be done here.
    pub fn instrument(&self) -> bool {
        self.plays && !self.changes_sound
    }

    /// Which of the kinds it is, by what it calls itself.
    fn kind(&self) -> usize {
        if self.instrument() {
            return PLAYED;
        }
        let text = format!("{} {}", self.name, self.features.join(" ")).to_lowercase();
        let has = |all: &[&str]| all.iter().any(|w| text.contains(w));
        // The name counts before what it says of itself: "reverb" is in both, "delay" in many.
        match () {
            () if has(&["verb", "room", "hall", "plate", "early reflections"]) => 0,
            () if has(&["compensator", "tester", "analyzer", "meter", "visual", "oscillo", "glbars", "prom"]) => 5,
            () if has(&["preampus", "cabenhance", "redshift", "tribeir", "ir-a-live", "amplifier"]) => 4,
            () if has(&["echo", "delay"]) => 1,
            () if has(&["equalizer", " eq", "eq2", "geq", "filter", "crossover", "splitter"]) => 2,
            () if has(&["comp", "limit", "gate", "expander", "dynamic", "maxim", "gain", "loud", "clipper"]) => 3,
            () if has(&[
                "chorus", "flang", "phas", "distort", "satur", "autosat", "tube", "crush", "pitch", "grain", "exciter", "head", "force", "shift",
                "ampli",
            ]) =>
            {
                4
            }
            () => 5,
        }
    }

    fn key(&self) -> (PathBuf, String, String) {
        (self.file.clone(), self.id.clone(), self.name.clone())
    }

    /// The same plugin again for one channel, or for each side: only listed under ALL.
    fn variant(&self, all: &[Plugin]) -> bool {
        if self.name.starts_with("Sidechain") {
            return true;
        }
        [" Mono", " LeftRight", " MidSide"].iter().filter_map(|e| self.name.find(e).map(|i| (i, e.len()))).any(|(i, n)| {
            let twin = format!("{} Stereo{}", &self.name[..i], &self.name[i + n..]);
            all.iter().any(|p| p.name == twin)
        })
    }
}

/// Notes for an instrument: a MIDI file, or one track of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Notes {
    pub name: String,
    /// None is the desk's own tune.
    file: Option<PathBuf>,
    track: Option<usize>,
}

impl Notes {
    fn own() -> Notes {
        Notes { name: "A SHORT TUNE".into(), file: None, track: None }
    }
}

/// What goes into a plugin.
#[derive(Clone)]
enum Source {
    Sound(Arc<Clip>),
    /// And how many seconds of them, if not all.
    Notes(Notes, Option<usize>),
}

/// Something to hear an instrument with: low, then a tune in the middle, then three notes together.
fn own_tune() -> Vec<u8> {
    let mut b = vec![];
    // How long after the one before, in ticks of 48 to a beat. From 128 on it takes two bytes.
    let mut tell = |after: u8, m: [u8; 3]| {
        b.extend([(after >> 7) | 128, after & 127].into_iter().skip(usize::from(after < 128)));
        b.extend(m);
    };
    for (key, long) in [(38, 96), (45, 96), (62, 48), (64, 48), (66, 48), (69, 96), (66, 48), (64, 48), (59, 48), (62, 144)] {
        tell(0, [0x90, key, 88]);
        tell(long, [0x80, key, 0]);
    }
    let three = [50, 57, 66];
    three.iter().for_each(|k| tell(0, [0x90, *k, 80]));
    three.iter().enumerate().for_each(|(i, k)| tell(if i == 0 { 192 } else { 0 }, [0x80, *k, 0]));
    b.extend([0, 0xff, 0x2f, 0]);
    let mut out = b"MThd\0\0\0\x06\0\0\0\x01\0\x30MTrk".to_vec();
    out.extend((b.len() as u32).to_be_bytes());
    out.extend(b);
    out
}

/// The MIDI files of a project, every track with notes by itself. Drums are left out: on an
/// instrument they are only odd notes.
fn notes_in(root: &Path) -> Vec<Notes> {
    let (mut dirs, mut found, mut seen) = (vec![(root.to_path_buf(), 0)], vec![], 0);
    while let Some((dir, deep)) = dirs.pop() {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            seen += 1;
            // Somebody's whole disk can be a project too.
            if seen > 5000 || found.len() >= 200 {
                break;
            }
            let (p, hidden) = (e.path(), e.file_name().to_string_lossy().starts_with('.'));
            match e.file_type() {
                Ok(t) if t.is_dir() && !hidden && deep < 4 => dirs.push((p, deep + 1)),
                Ok(t) if t.is_file() && !hidden && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mid") || x.eq_ignore_ascii_case("midi")) => {
                    found.push(p)
                }
                _ => {}
            }
        }
    }
    found.sort();
    let mut all = vec![];
    for f in found {
        let small = std::fs::metadata(&f).is_ok_and(|m| m.len() < 4_000_000);
        let Some(tracks) = std::fs::read(&f).ok().filter(|_| small).and_then(|b| decks_score::read_midi(&b)) else { continue };
        let tracks: Vec<_> = tracks.into_iter().filter(|t| !t.drums).collect();
        let stem = f.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        for t in &tracks {
            let name = match (tracks.len(), t.name.trim()) {
                (1, _) => stem.clone(),
                (_, "") => format!("{stem}: track {}", t.track + 1),
                (_, n) => format!("{stem}: {n}"),
            };
            all.push(Notes { name, file: Some(f.clone()), track: Some(t.track) });
        }
    }
    all
}

/// What a try-out was made with. If anything is different by now, it is made again.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    plugin: (PathBuf, String, String),
    values: Vec<f64>,
    piece: usize,
}

pub enum PlugNews {
    Found(Result<Vec<Plugin>, Fault>),
    Heard(Made, Result<Clip, Fault>),
    Kept(Result<(PathBuf, String, Clip, f32), Fault>),
    /// How many have been looked at, and how many there are.
    Step(usize, usize),
}

pub struct Plugs {
    pub all: Vec<Plugin>,
    pub looking: bool,
    asked: bool,
    pub search: Editor,
    pub kind: usize,
    pub scroll: usize,
    /// Its place in `all`.
    pub picked: Option<usize>,
    /// How the dials were left, for every plugin that was touched.
    values: HashMap<(PathBuf, String, String), Vec<f64>>,
    /// Which twelve dials are shown.
    pub sheet: usize,
    pub from: usize,
    pub with: bool,
    pub round: bool,
    /// The song from the player. What KEEP IT makes goes there too, and isn't meant next time.
    song: Option<(String, Arc<Clip>, usize)>,
    /// The piece that is tried, and its number.
    dry: Option<(usize, Source)>,
    /// What an instrument can be given, and which of them it is.
    pub notes: Vec<Notes>,
    pub note: usize,
    pieces: usize,
    wet: Option<(Made, Arc<Clip>)>,
    pub busy: bool,
    pub keeping: bool,
    /// PLAY was pressed, and the sound is still being made.
    pub wanted: bool,
    turned: Option<Instant>,
    /// How much of the search is done, 0 to 1, and how hot the valves are that show it.
    found: f32,
    pub steps: (usize, usize),
    pub heat: f32,
    heated: Option<Instant>,
}

impl Default for Plugs {
    fn default() -> Plugs {
        Plugs {
            all: vec![],
            looking: false,
            asked: false,
            search: Editor::line(""),
            kind: 0,
            scroll: 0,
            picked: None,
            values: HashMap::new(),
            sheet: 0,
            from: 0,
            with: true,
            round: false,
            song: None,
            dry: None,
            notes: vec![Notes::own()],
            note: 0,
            pieces: 0,
            wet: None,
            busy: false,
            keeping: false,
            wanted: false,
            turned: None,
            found: 0.0,
            steps: (0, 0),
            heat: 0.0,
            heated: None,
        }
    }
}

impl Plugs {
    pub fn plugin(&self) -> Option<&Plugin> {
        self.all.get(self.picked?)
    }

    /// How the dials of the picked one are.
    pub fn values(&self) -> Vec<f64> {
        let Some(p) = self.plugin() else { return vec![] };
        self.values.get(&p.key()).filter(|v| v.len() == p.dials.len()).cloned().unwrap_or_else(|| p.dials.iter().map(|d| d.normal).collect())
    }

    /// What the list shows. Who searches means all of them.
    pub fn shown(&self) -> Vec<usize> {
        let words: Vec<String> = self.search.text.split_whitespace().map(str::to_lowercase).collect();
        let fits = |p: &Plugin| {
            if !words.is_empty() {
                let text = format!("{} {} {}", p.name, p.by, p.about).to_lowercase();
                return words.iter().all(|w| text.contains(w));
            }
            self.kind == ALL || p.kind() == self.kind && !p.variant(&self.all)
        };
        (0..self.all.len()).filter(|i| fits(&self.all[*i])).collect()
    }

    pub fn instrument(&self) -> bool {
        self.plugin().is_some_and(Plugin::instrument)
    }

    pub fn meant(&self) -> Notes {
        self.notes.get(self.note).cloned().unwrap_or_else(Notes::own)
    }

    pub fn sheets(&self) -> usize {
        self.plugin().map_or(1, |p| p.dials.len().div_ceil(DIALS).max(1))
    }

    fn found(&mut self, all: Vec<Plugin>) {
        let was = self.plugin().map(Plugin::key);
        self.all = all.into_iter().filter(|p| p.changes_sound || p.plays).collect();
        // Old ones shorten their name to a few letters. The file often has all of it.
        for p in self.all.iter_mut().filter(|p| p.windows() && p.instrument()) {
            let stem = p.file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            if stem.starts_with(&p.name) {
                p.name = stem;
            }
        }
        self.all.sort_by_key(|p| p.name.to_lowercase());
        self.picked = was.and_then(|k| self.all.iter().position(|p| p.key() == k));
    }

    fn making(&self) -> Option<Made> {
        Some(Made { plugin: self.plugin()?.key(), values: self.values(), piece: self.dry.as_ref()?.0 })
    }

    /// The try-out, if it is made with how everything is now.
    fn ready(&self) -> Option<Arc<Clip>> {
        let now = self.making()?;
        self.wet.as_ref().filter(|w| w.0 == now).map(|w| w.1.clone())
    }

    /// Something to look at, without any plugin installed.
    pub fn demo(&mut self) {
        let dial = |name: &str, high: f64, normal: f64, unit: &str| Dial { name: name.into(), high, normal, unit: unit.into(), ..Dial::default() };
        let mut dials = vec![
            dial("Dry Level", 100.0, 80.0, " %"),
            dial("Early Level", 100.0, 10.0, " %"),
            dial("Late Level", 100.0, 20.0, " %"),
            dial("Size", 60.0, 24.0, " m"),
            dial("A name that is much too long for the place it has", 16000.0, 7600.0, " Hz"),
            Dial { steps: true, names: ["OFF".into(), "ON".into()].into(), ..dial("Freeze", 1.0, 0.0, "") },
        ];
        dials.extend((1..9).map(|i| dial(&format!("Band {i}"), 10.0, i as f64, "")));
        let one = |name: &str, by: &str| Plugin {
            id: name.into(),
            name: name.into(),
            by: by.into(),
            about: "A concert hall that isn't there. The sound goes on in it after the players have stopped.".into(),
            changes_sound: true,
            dials: dials.clone(),
            ..Plugin::default()
        };
        self.found(vec![
            one("Hall Reverb", "Somebody kind"),
            one("Plate Reverb", "Somebody kind"),
            one("Room Reverb with a rather long name", "Somebody else"),
            Plugin { changes_sound: false, plays: true, about: "Strings that are plucked.".into(), ..one("Small Harp", "Somebody kind") },
        ]);
        self.picked = self.all.iter().position(|p| p.name == "Hall Reverb");
        self.asked = true;
    }
}

fn cache() -> PathBuf {
    decks_core::data_dir().join("plugins.json")
}

fn program() -> PathBuf {
    let beside = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("sue-no-decks-plug"))).filter(|p| p.is_file());
    beside.unwrap_or_else(|| "sue-no-decks-plug".into())
}

/// Run the plugin program, and give back its last line. A plugin may write whatever it likes before that.
fn run(cmd: &mut Command, name: &str, most: Duration, told: impl Fn(&str) + Send + 'static) -> Result<Value, Fault> {
    let cant = |e| Fault::deck(format!("Can't start the program for plugins, sue-no-decks-plug: {e}"));
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(cant)?;
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let out = std::thread::spawn(move || {
        let mut last = String::new();
        for l in out.into_iter().flat_map(|o| BufReader::new(o).split(b'\n')).map_while(Result::ok) {
            last = String::from_utf8_lossy(&l).into_owned();
            told(&last);
        }
        last
    });
    let err = std::thread::spawn(move || {
        let mut all = vec![];
        // Half of what it complains about is better than nothing.
        let _ = err.map(|mut r| r.read_to_end(&mut all));
        String::from_utf8_lossy(&all).into_owned()
    });
    let from = Instant::now();
    let done = loop {
        match child.try_wait().map_err(Fault::deck)? {
            Some(s) => break s,
            None if from.elapsed() > most => {
                child.kill().map_err(Fault::deck)?;
                child.wait().map_err(Fault::deck)?;
                return Err(Fault::deck(format!("{name} didn't finish, so it was stopped. Nothing else is touched by that")));
            }
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    };
    let (out, err) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    match done.code() {
        Some(0) => serde_json::from_str(&out).map_err(|_| Fault::deck(format!("{name} gave an answer that can't be read"))),
        Some(_) => Err(Fault::deck(format!("{name}: {}", err.trim().lines().last().unwrap_or("it stopped without saying why")))),
        None => Err(Fault::deck(format!("{name} crashed. Only the plugin did: the desk and your sound are fine"))),
    }
}

fn look(told: impl Fn(usize, usize) + Send + 'static) -> Result<Vec<Plugin>, Fault> {
    let told = move |l: &str| {
        let v: Value = serde_json::from_str(l).unwrap_or_default();
        if let (Some(done), Some(of)) = (v["done"].as_u64(), v["of"].as_u64()) {
            told(done as usize, of as usize);
        }
    };
    let v = run(Command::new(program()).arg("list"), "The search for plugins", Duration::from_secs(600), told)?;
    let all: Vec<Plugin> = serde_json::from_value(v["plugins"].clone()).map_err(Fault::deck)?;
    // Only so that the page is there at once next time.
    if let Ok(text) = serde_json::to_vec(&all) {
        let _ = decks_core::write_file(&cache(), &text, false);
    }
    Ok(all)
}

/// Send a sound through, or have notes played. Also gives how many dB it had to be turned down, so that nothing is cut off.
fn through(p: &Plugin, values: &[f64], source: &Source, round: bool, most: Duration) -> Result<(Clip, f32), Fault> {
    static NUMBER: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("sue-no-decks-plug-{}-{}", std::process::id(), NUMBER.fetch_add(1, Relaxed)));
    std::fs::create_dir_all(&dir).map_err(Fault::deck)?;
    let to = dir.join("out.wav");
    let work = || {
        let mut c = Command::new(program());
        match source {
            Source::Sound(clip) => {
                let from = dir.join("in.wav");
                clip.save(&from)?;
                c.arg("run").arg(&p.file).arg(&p.id).arg(&from).arg(&to);
            }
            Source::Notes(n, most) => {
                let from = n.file.clone().unwrap_or_else(|| dir.join("in.mid"));
                if n.file.is_none() {
                    std::fs::write(&from, own_tune()).map_err(Fault::deck)?;
                }
                c.arg("play").arg(&p.file).arg(&p.id).arg(&from).arg(&to);
                c.args(n.track.iter().flat_map(|t| ["--track".into(), t.to_string()]));
                c.args(most.iter().flat_map(|s| ["--try".into(), s.to_string()]));
            }
        }
        for (d, v) in p.dials.iter().zip(values).filter(|(d, v)| d.normal != **v) {
            c.arg("--dial").arg(format!("{}={v}", d.id));
        }
        if round && matches!(source, Source::Sound(_)) {
            c.arg("--loop");
        }
        let said = run(&mut c, &p.name, most, |_| ())?;
        let made = Clip::load(&to)?;
        if matches!(source, Source::Notes(..)) && made.frames.iter().flatten().all(|v| v.abs() < 1e-4) {
            return Err(Fault::deck(format!("{} played the notes, but nothing can be heard. Try other notes, or turn up its volume dial", p.name)));
        }
        Ok((made, said["turned_down"].as_f64().unwrap_or(0.0) as f32))
    };
    let done = work();
    let _ = std::fs::remove_dir_all(&dir);
    done
}

impl App {
    pub fn open_plugs(&mut self) {
        self.plugs.song = None;
        self.find_notes();
        self.find_plugs();
    }

    /// The desk is opened: what was found last time at once, and a look at what is there now.
    pub fn find_plugs(&mut self) {
        // Tests don't search the computer they run on.
        if self.plugs.asked || cfg!(test) {
            return;
        }
        if let Some(all) = std::fs::read(cache()).ok().and_then(|t| serde_json::from_slice(&t).ok()) {
            self.plugs.found(all);
        }
        self.look_plugs();
    }

    /// The project's MIDI files. The one that was meant stays meant.
    fn find_notes(&mut self) {
        let was = self.plugs.meant();
        self.plugs.notes = vec![Notes::own()];
        if let Some(p) = &self.project {
            self.plugs.notes.extend(notes_in(&p.root));
        }
        self.plugs.note = self.plugs.notes.iter().position(|n| *n == was).unwrap_or(0);
    }

    fn look_plugs(&mut self) {
        self.plugs.asked = true;
        if std::mem::replace(&mut self.plugs.looking, true) {
            return;
        }
        self.plugs.found = 0.0;
        let post = self.post.clone();
        std::thread::spawn(move || {
            let step = post.clone();
            post(Event::Plug(PlugNews::Found(look(move |done, of| step(Event::Plug(PlugNews::Step(done, of)))))));
        });
    }

    fn plays_plug(&self) -> Option<usize> {
        self.player.as_ref().filter(|p| p.deck == PLUG).map(Player::at)
    }

    /// The sound that is meant: its name, all of it, and where the line is.
    fn plug_source(&self) -> Result<(String, Arc<Clip>, std::ops::Range<usize>, usize), Fault> {
        match self.plugs.from {
            d @ (0 | 1) => {
                let k = &self.decks[d];
                if k.clip.is_empty() {
                    return Err(Fault::deck(format!("{} is empty. Put a sound on it in CUT + REMIX, or pick something else", FROM[d])));
                }
                let cut = k.selection();
                let all = if cut.is_empty() { 0..k.clip.frames.len() } else { cut };
                let name = Path::new(&k.name).file_stem().unwrap_or_default().to_string_lossy().into_owned();
                Ok((name, k.clip.clone(), all, k.at))
            }
            _ => {
                if let Some((name, clip, at)) = self.plugs.song.clone() {
                    let n = clip.frames.len();
                    return Ok((name, clip, 0..n, at));
                }
                let t = self.track.as_ref().ok_or_else(|| Fault::deck("Nothing is in the player. Play a song in MY SONGS first, or pick a deck"))?;
                Ok((t.title.clone(), t.clip.clone(), 0..t.clip.frames.len(), t.at))
            }
        }
    }

    fn hold_song(&mut self, name: &str, clip: &Arc<Clip>, at: usize) {
        if self.plugs.from == 2 {
            self.plugs.song = Some((name.into(), clip.clone(), at));
        }
    }

    /// Cut out what is tried.
    fn plug_piece(&mut self) -> Result<(), Fault> {
        if self.plugs.instrument() {
            self.plugs.pieces += 1;
            self.plugs.dry = Some((self.plugs.pieces, Source::Notes(self.plugs.meant(), Some(LISTEN))));
            return Ok(());
        }
        let (name, clip, all, at) = self.plug_source()?;
        self.hold_song(&name, &clip, at);
        let second = RATE as usize;
        let from = if all.contains(&at) && at + second < all.end && all.len() > LISTEN * second { at } else { all.start };
        let end = all.end.min(from + LISTEN * second);
        self.plugs.pieces += 1;
        self.plugs.dry = Some((self.plugs.pieces, Source::Sound(clip.slice(from..end).into())));
        Ok(())
    }

    fn make_plug(&mut self) {
        let s = &mut self.plugs;
        if s.busy {
            return;
        }
        let (Some(made), Some(p), Some((_, dry))) = (s.making(), s.plugin().cloned(), s.dry.clone()) else { return };
        (s.busy, s.turned) = (true, None);
        let (post, round) = (self.post.clone(), self.plugs.round && matches!(&dry, Source::Sound(c) if c.frames.len() < LISTEN * RATE as usize));
        std::thread::spawn(move || {
            let clip = through(&p, &made.values, &dry, round, Duration::from_secs(60)).map(|c| c.0);
            post(Event::Plug(PlugNews::Heard(made, clip)));
        });
    }

    /// Play what is meant now, from where the other one was.
    fn sound_plug(&mut self) {
        let at = self.plays_plug().unwrap_or(0);
        let clip = match &self.plugs.dry {
            // An instrument has nothing to be without.
            Some((_, Source::Sound(dry))) if !self.plugs.with => Some(dry.clone()),
            _ => self.plugs.ready(),
        };
        let Some(clip) = clip else {
            self.plugs.wanted = true;
            return self.make_plug();
        };
        self.plugs.wanted = false;
        if at < clip.frames.len() && self.player.as_mut().is_some_and(|p| p.deck == PLUG && p.swap(&clip)) {
            return;
        }
        self.player = None;
        match Player::over(PLUG, &clip, if at < clip.frames.len() { at } else { 0 }) {
            Ok(p) => self.player = Some(p),
            Err(f) => self.fault(f),
        }
    }

    pub fn hush_plug(&mut self) {
        self.plugs.wanted = false;
        self.player.take_if(|p| p.deck == PLUG);
    }

    pub fn plug(&mut self, a: Plug) {
        match a {
            Plug::Row(i) => {
                let Some(k) = self.plugs.shown().get(self.plugs.scroll + i).copied() else { return };
                if self.plugs.picked == Some(k) {
                    return;
                }
                let was = self.plugs.instrument();
                (self.plugs.picked, self.plugs.sheet, self.plugs.with) = (Some(k), 0, true);
                let runs = self.plays_plug().is_some() || self.plugs.wanted;
                if was != self.plugs.instrument() {
                    // Notes instead of a sound, or the other way round.
                    self.hush_plug();
                    (self.plugs.dry, self.plugs.wet) = (None, None);
                    if runs {
                        self.plug(Plug::Play);
                    }
                } else if runs {
                    self.sound_plug();
                }
            }
            Plug::Kind(i) => {
                (self.plugs.kind, self.plugs.scroll) = (i, 0);
                self.plugs.search.set("");
            }
            Plug::Look => self.look_plugs(),
            Plug::Dial(_) => {}
            Plug::More(on) => {
                let n = self.plugs.sheets();
                self.plugs.sheet = (self.plugs.sheet + if on { 1 } else { n - 1 }) % n;
            }
            Plug::Normal => {
                if let Some(k) = self.plugs.plugin().map(Plugin::key) {
                    self.plugs.values.remove(&k);
                    self.plugs.turned = Some(Instant::now());
                }
            }
            Plug::From(i) => {
                self.hush_plug();
                (self.plugs.from, self.plugs.dry, self.plugs.wet, self.plugs.song) = (i, None, None, None);
            }
            Plug::Notes(on) => {
                let n = self.plugs.notes.len();
                self.plugs.note = (self.plugs.note + if on { 1 } else { n - 1 }) % n;
                let runs = self.plays_plug().is_some() || self.plugs.wanted;
                self.hush_plug();
                (self.plugs.dry, self.plugs.wet) = (None, None);
                if runs {
                    self.plug(Plug::Play);
                }
            }
            Plug::Play => {
                if self.plays_plug().is_some() || self.plugs.wanted {
                    return self.hush_plug();
                }
                if self.recorder.is_some() {
                    return self.fault(Fault::deck("Recording. Press STOP first"));
                }
                if self.plugs.plugin().is_none() {
                    return self.fault(Fault::deck("Pick a plugin in the list first"));
                }
                match self.plug_piece() {
                    Ok(()) => self.sound_plug(),
                    Err(f) => self.fault(f),
                }
            }
            Plug::With(on) => {
                self.plugs.with = on;
                if self.plays_plug().is_some() {
                    self.sound_plug();
                }
            }
            Plug::Loop => {
                self.plugs.round = !self.plugs.round;
                self.plugs.wet = None;
                self.plugs.turned = Some(Instant::now());
            }
            Plug::Keep => {
                if let Err(f) = self.keep_plug() {
                    self.fault(f);
                }
            }
        }
    }

    fn keep_plug(&mut self) -> Result<(), Fault> {
        let p = self.plugs.plugin().cloned().ok_or_else(|| Fault::deck("Pick a plugin in the list first"))?;
        let root = self.project.as_ref().map(|p| p.root.clone()).ok_or_else(|| Fault::deck("There is no project open"))?;
        let (title, source) = if p.instrument() {
            let n = self.plugs.meant();
            (format!("{} on {}", n.name, p.name), Source::Notes(n, None))
        } else {
            let (name, clip, all, at) = self.plug_source()?;
            self.hold_song(&name, &clip, at);
            (format!("{name} + {}", p.name), Source::Sound(clip.slice(all).into()))
        };
        if std::mem::replace(&mut self.plugs.keeping, true) {
            return Ok(());
        }
        let (values, round, post) = (self.plugs.values(), self.plugs.round, self.post.clone());
        self.deck_says(format!("Making {title}"));
        std::thread::spawn(move || {
            let work = || {
                let (made, down) = through(&p, &values, &source, round, Duration::from_secs(900))?;
                let path = files::free(&root.join("takes"), &files::safe_name(&title), ".wav");
                made.save(&path)?;
                Ok((path, title.clone(), made, down))
            };
            post(Event::Plug(PlugNews::Kept(work())));
        });
        Ok(())
    }

    pub fn turn_plug(&mut self, i: usize, turn: f32) {
        let Some(v) = self.plugs.plugin().and_then(|p| p.dials.get(i)).map(|d| d.at(turn)) else { return };
        self.set_plug(i, v);
    }

    /// Back to how it was made.
    pub fn plain_plug(&mut self, i: usize) {
        let Some(v) = self.plugs.plugin().and_then(|p| p.dials.get(i)).map(|d| d.normal) else { return };
        self.set_plug(i, v);
    }

    /// A notch of the wheel: one step, or a hundredth of the way.
    pub fn nudge_plug(&mut self, i: usize, up: bool) {
        let now = self.plugs.values();
        let Some((d, v)) = self.plugs.plugin().and_then(|p| Some((p.dials.get(i)?, *now.get(i)?))) else { return };
        let by = if d.steps { 1.0 } else { (d.high - d.low) / 100.0 };
        let v = (v + if up { by } else { -by }).clamp(d.low, d.high);
        self.set_plug(i, v);
    }

    fn set_plug(&mut self, i: usize, v: f64) {
        let mut all = self.plugs.values();
        let Some(k) = self.plugs.plugin().map(Plugin::key) else { return };
        if all.get(i).is_none_or(|old| *old == v) {
            return;
        }
        all[i] = v;
        self.plugs.values.insert(k, all);
        // Whoever turns a dial wants to hear what it does.
        (self.plugs.with, self.plugs.turned) = (true, Some(Instant::now()));
    }

    /// The valves follow the search, but no valve is hot at once: from cold it takes them two seconds.
    pub fn plugs_warm(&self) -> bool {
        self.plugs.heat != self.plugs.found
    }

    /// The hand rests: make what is heard again.
    pub fn tick_plug(&mut self) {
        let gone = self.plugs.heated.replace(Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f32().min(0.1));
        let step = self.plugs.found - self.plugs.heat;
        self.plugs.heat = if step.abs() < 0.002 { self.plugs.found } else { self.plugs.heat + step.clamp(-gone / 2.0, gone / 2.0) };
        let rested = self.plugs.turned.is_some_and(|t| t.elapsed() > REST);
        if rested && self.plugs.with && !self.plugs.busy && self.plays_plug().is_some() {
            self.plugs.turned = None;
            if self.plugs.ready().is_none() {
                self.make_plug();
            }
        }
    }

    pub fn plug_news(&mut self, n: PlugNews) {
        match n {
            PlugNews::Step(done, of) => (self.plugs.found, self.plugs.steps) = (done as f32 / of.max(1) as f32, (done, of)),
            PlugNews::Found(r) => {
                self.plugs.looking = false;
                match r {
                    Ok(all) => {
                        self.plugs.found = 1.0;
                        self.plugs.found(all);
                    }
                    Err(f) => {
                        self.plugs.found = 0.0;
                        self.fault(f);
                    }
                }
            }
            PlugNews::Heard(made, r) => {
                self.plugs.busy = false;
                let meant = self.plugs.making().as_ref() == Some(&made);
                let waits = self.page == Page::Plugins && (self.plugs.wanted || self.plugs.with && self.plays_plug().is_some());
                match r {
                    Ok(c) if meant => {
                        self.plugs.wet = Some((made, c.into()));
                        if waits {
                            self.sound_plug();
                        }
                    }
                    // Something was changed meanwhile.
                    Ok(_) if waits => self.make_plug(),
                    Ok(_) => {}
                    Err(f) => {
                        self.plugs.wanted = false;
                        if meant {
                            self.fault(f);
                        } else if waits {
                            self.make_plug();
                        }
                    }
                }
            }
            PlugNews::Kept(r) => {
                self.plugs.keeping = false;
                match r {
                    Ok((path, title, clip, down)) => {
                        // It wouldn't come into the player while the try-out goes on.
                        self.made(&path, title, clip);
                        if down > 0.05 {
                            self.deck_says(format!("It came out too loud, so all of it is {down:.1} dB softer. Nothing is distorted"));
                        }
                    }
                    Err(f) => self.fault(f),
                }
            }
        }
    }

    pub fn plug_next(&self) -> (usize, String) {
        let s = &self.plugs;
        let Some(p) = s.plugin() else {
            return match (s.all.is_empty(), s.looking) {
                (true, true) => (1, "Looking for the plugins on this computer. The valves at the top warm up as they are found.".into()),
                (true, false) => {
                    (1, "There are no plugins here that the desk can use. It takes CLAP plugins, and old Windows ones (.dll, 32 bits): install some, then press LOOK AGAIN.".into())
                }
                _ => (1, "Pick a plugin in the list. SPACE has the rooms and halls, INSTRUMENTS what plays by itself.".into()),
            };
        };
        if !p.instrument()
            && let Err(f) = self.plug_source()
        {
            return (3, f.text);
        }
        if s.keeping {
            return (3, "It is being made. When it is done it is in your player, and on top of what plays next.".into());
        }
        if self.plays_plug().is_some() {
            if p.instrument() {
                return (2, "Turn the dials while you listen, or give it other notes with < and >. KEEP IT when you like it.".into());
            }
            return (2, "Turn the dials while you listen. WITHOUT IT is how it was. KEEP IT when you like it.".into());
        }
        if p.instrument() {
            return (3, format!("Press PLAY to hear {} play {}.", p.name, s.meant().name));
        }
        (3, format!("Press PLAY to hear {} through {}.", FROM[s.from], p.name))
    }
}

/// What the valves at the top say.
pub fn valves(app: &App) -> String {
    let (s, n) = (&app.plugs, app.plugs.all.len());
    match s.steps {
        (done, of) if s.looking => format!("The valves warm up while your plugins are looked at: {done} of {of} so far. You can work meanwhile."),
        _ if s.found < 1.0 => "The valves are cold: the plugins haven't been looked at. Press this for PLUGINS, and there LOOK AGAIN.".into(),
        _ => format!("The valves are warm: {n} plugins are ready. Press this for PLUGINS."),
    }
}

pub fn about(app: &App, a: Plug) -> String {
    let s = &app.plugs;
    let name = s.plugin().map_or("the plugin", |p| p.name.as_str());
    match a {
        Plug::Row(i) => match s.shown().get(s.scroll + i).map(|k| &s.all[*k]) {
            Some(p) => format!("{}, by {}. {}", p.name, p.by, one_line(&p.about, 220)),
            None => "A plugin of the list.".into(),
        },
        Plug::Kind(i) => [
            "Rooms, halls and plates: what makes a sound come from somewhere.",
            "What comes back a moment later.",
            "Brings out the low, the middle or the high.",
            "Evens out loud and soft, or keeps quiet what should be quiet.",
            "Changes the sound itself: warmer, dirtier, wider, higher.",
            "What doesn't fit under the others.",
            "What makes a sound of its own from notes. It plays the MIDI files in your project.",
            "Every plugin, also the ones for one channel or for each side.",
        ][i.min(ALL)]
        .into(),
        Plug::Look => "Looks for plugins on this computer again. Press it after you installed one.".into(),
        Plug::Dial(i) => match (s.plugin().and_then(|p| p.dials.get(i)), s.values().get(i)) {
            (Some(d), Some(v)) => {
                format!("{}: {}. It goes from {} to {}. Drag it, or turn the wheel on it. Twice puts it back to {}.", d.name, d.says(*v), d.says(d.low), d.says(d.high), d.says(d.normal))
            }
            _ => "A dial of the plugin.".into(),
        },
        Plug::More(on) => format!("The {} dials of {name}.", if on { "next" } else { "last" }),
        Plug::Normal => format!("Puts every dial of {name} back to how it was made."),
        Plug::From(i) => [
            "Sends deck A through it: the part you marked, or all of it.",
            "Sends deck B through it, which is your mix: the part you marked, or all of it.",
            "Sends the song through it that is in the player.",
        ][i.min(2)]
        .into(),
        Plug::Notes(on) => format!("The {} notes. There are {}: a short tune of the desk's own, and every MIDI file in your project, track by track.", if on { "next" } else { "last" }, s.notes.len()),
        Plug::Play if s.instrument() => format!("Plays up to {LISTEN} seconds from the first note on, over and over, so you can turn the dials. Space does the same."),
        Plug::Play => format!("Plays up to {LISTEN} seconds, over and over, so you can turn the dials. Space does the same."),
        Plug::With(_) if s.instrument() => "This is for effects. An instrument makes its own sound, so there is nothing to compare it with.".into(),
        Plug::Loop if s.instrument() => "This is for effects. What an instrument plays can be made into a loop on ALL TRACKS, with LOOP CLIP.".into(),
        Plug::With(true) => format!("Hear it through {name}."),
        Plug::With(false) => "Hear it as it was, from the same place.".into(),
        Plug::Loop => "For music that goes round and round: what still rings at the end is put at the beginning, and it stays exactly as long as it was.".into(),
        Plug::Keep if s.instrument() => "Plays all the notes and saves that as a new file in the project's takes. It goes in your player.".into(),
        Plug::Keep => "Sends all of it through and saves that as a new file in the project's takes. It goes in your player. The sound you started from stays as it is.".into(),
    }
}

pub fn one_line(text: &str, most: usize) -> String {
    let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
    crate::desk::cut(&t, most)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dial_says_what_it_is_at() {
        let d = Dial { low: 20.0, high: 16000.0, normal: 500.0, unit: " Hz".into(), ..Dial::default() };
        assert_eq!((d.says(500.0), d.turn(16000.0), d.at(0.0)), ("500 Hz".into(), 1.0, 20.0));
        let s = Dial { high: 2.0, steps: true, names: ["OFF", "LOW", "HIGH"].map(String::from).into(), ..Dial::default() };
        assert_eq!((s.at(0.6), s.says(s.at(0.6))), (1.0, "LOW".into()));
    }

    #[test]
    fn the_list_is_short_and_nothing_is_lost() {
        let p =
            |name: &str, f: &str| Plugin { id: name.into(), name: name.into(), changes_sound: true, features: vec![f.into()], ..Plugin::default() };
        let mut s = Plugs::default();
        let mute = Plugin { changes_sound: false, ..p("Piano", "") };
        s.found(vec![
            p("Dragonfly Hall Reverb", ""),
            p("Impulse Reverb Mono", "reverb"),
            p("Impulse Reverb Stereo", "reverb"),
            p("ZamDelay", ""),
            p("ZamComp", ""),
            mute,
        ]);
        let names = |s: &Plugs| s.shown().iter().map(|i| s.all[*i].name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&s), ["Dragonfly Hall Reverb", "Impulse Reverb Stereo"]);
        (s.kind, s.picked) = (ALL, Some(3));
        assert_eq!(s.shown().len(), 5);
        s.kind = 1;
        assert_eq!(names(&s), ["ZamDelay"]);
        s.search.set("impulse mono");
        assert_eq!(names(&s), ["Impulse Reverb Mono"], "a search goes through all of them");
        let was = s.plugin().unwrap().name.clone();
        s.found(vec![p("Aaa", ""), p(&was, "")]);
        assert_eq!(s.plugin().unwrap().name, was, "the same one stays picked");
    }

    /// With the program on the PATH and Dragonfly Hall installed: `cargo test real_hall -- --ignored`
    #[test]
    #[ignore = "needs a plugin on this computer"]
    fn a_real_hall_from_the_key_to_the_player() {
        let root = std::env::temp_dir().join(format!("decks-hall-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let mut a = App::new(root.clone(), Arc::new(move |e| drop(tx.send(e))));
        a.library = decks_core::library::Library::at(&root);
        a.project = Some(decks_core::project::Project::create(&root).unwrap());
        let all = run(Command::new(program()).arg("list"), "list", Duration::from_secs(60), |_| ()).unwrap();
        a.plug_news(PlugNews::Found(Ok(serde_json::from_value(all["plugins"].clone()).unwrap())));
        a.plugs.picked = a.plugs.all.iter().position(|p| p.name == "Dragonfly Hall Reverb");
        let i = a.plugs.plugin().unwrap().dials.iter().position(|d| d.name == "Late Level").unwrap();
        a.turn_plug(i, 1.0);
        let n = RATE as usize;
        a.decks[0].name = "Tone.wav".into();
        a.decks[0].clip = Arc::new(Clip { frames: (0..n * 3).map(|i| [if i < n { (i as f32 * 0.05).sin() * 0.2 } else { 0.0 }; 2]).collect() });
        for round in [false, true] {
            a.plugs.round = round;
            a.plug(Plug::Keep);
            while a.plugs.keeping {
                a.hear(rx.recv_timeout(Duration::from_secs(20)).unwrap());
            }
            let t = a.track.as_ref().unwrap();
            assert_eq!(t.title, "Tone + Dragonfly Hall Reverb");
            assert!(t.clip.frames[n * 3 / 2][0].abs() > 1e-5, "it rings on where it was silent");
            assert_eq!(t.clip.frames.len() == n * 3, round, "a loop stays as long as it was");
        }
        assert_eq!(a.library.next.len(), 2);
        assert_eq!(std::fs::read_dir(root.join("takes")).unwrap().count(), 2);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// `DLL=/a/plugin.dll cargo test windows_one -- --ignored`, with sue-no-decks-plug on the PATH
    #[test]
    #[ignore = "needs a plugin"]
    fn a_windows_one_opens_without_windows() {
        let Some(file) = std::env::var_os("DLL").map(PathBuf::from) else { return };
        let dial = Dial { high: 1.0, normal: 0.5, ..Dial::default() };
        let p = Plugin { id: "x".into(), name: "X".into(), file, dials: vec![dial], ..Plugin::default() };
        let clip = Clip { frames: (0..RATE as usize).map(|i| [(i as f32 * 0.03).sin() * 0.2; 2]).collect() };
        let t = Instant::now();
        let round = through(&p, &[0.5], &Source::Sound(clip.clone().into()), true, Duration::from_secs(60)).unwrap().0;
        assert!(t.elapsed() < Duration::from_secs(10), "{:?}", t.elapsed());
        assert_eq!(round.frames.len(), clip.frames.len());
        assert!(round.frames != clip.frames, "it did something");
    }

    #[test]
    fn an_instrument_gets_notes_and_not_a_sound() {
        let root = std::env::temp_dir().join(format!("decks-notes-{}", std::process::id()));
        std::fs::create_dir_all(root.join("midi")).unwrap();
        std::fs::write(root.join("midi/harp.mid"), own_tune()).unwrap();
        std::fs::write(root.join("midi/broken.mid"), b"MThd").unwrap();
        let mut a = App::new(root.clone(), Arc::new(|_| {}));
        a.project = Some(decks_core::project::Project::create(&root).unwrap());
        a.plugs.demo();
        a.find_notes();
        assert_eq!(a.plugs.notes.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["A SHORT TUNE", "harp"]);
        a.plug(Plug::Kind(PLAYED));
        assert_eq!(a.plugs.shown().len(), 1, "only the one that plays");
        a.plug(Plug::Row(0));
        assert!(a.plugs.instrument() && a.plug_next().1.contains("Small Harp play A SHORT TUNE"), "and no sound on a deck is needed");
        a.plug(Plug::Notes(true));
        a.plug_piece().unwrap();
        assert!(matches!(&a.plugs.dry, Some((_, Source::Notes(n, Some(LISTEN)))) if n.name == "harp"));
        a.find_notes();
        assert_eq!(a.plugs.meant().name, "harp", "it stays after a new look");
        a.plug(Plug::Notes(true));
        assert_eq!(a.plugs.note, 0, "round to the first again");
        std::fs::remove_dir_all(root).unwrap();
        let told = decks_score::read_midi(&own_tune()).unwrap();
        assert_eq!((told.len(), told[0].notes.len()), (1, 13));
        // 912 ticks of 48 to a beat, at two beats a second.
        assert!((told[0].notes.iter().map(|n| n.end).fold(0.0, f32::max) - 9.5).abs() < 0.01);
    }

    /// `cargo test real_instrument -- --ignored`, with Kars installed
    #[test]
    #[ignore = "needs a plugin on this computer"]
    fn a_real_instrument_from_the_key_to_the_player() {
        let root = std::env::temp_dir().join(format!("decks-played-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let mut a = App::new(root.clone(), Arc::new(move |e| drop(tx.send(e))));
        a.library = decks_core::library::Library::at(&root);
        a.project = Some(decks_core::project::Project::create(&root).unwrap());
        let all = run(Command::new(program()).arg("list"), "list", Duration::from_secs(60), |_| ()).unwrap();
        a.plug_news(PlugNews::Found(Ok(serde_json::from_value(all["plugins"].clone()).unwrap())));
        let played: Vec<_> = (0..a.plugs.all.len()).filter(|i| a.plugs.all[*i].instrument()).collect();
        assert!(!played.is_empty());
        for i in played {
            a.plugs.picked = Some(i);
            a.plug(Plug::Keep);
            while a.plugs.keeping {
                a.hear(rx.recv_timeout(Duration::from_secs(30)).unwrap());
            }
            let (t, name) = (a.track.as_ref().unwrap(), &a.plugs.all[i].name);
            assert_eq!(t.title, format!("A SHORT TUNE on {name}"));
            let top = t.clip.frames.iter().flatten().fold(0f32, |m, v| m.max(v.abs()));
            println!("{name}: {:.1} s, peak {top:.2}", t.clip.frames.len() as f32 / RATE as f32);
            assert!(top > 0.01);
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_valves_follow_the_search() {
        let mut a = App::new("/nonexistent".into(), Arc::new(|_| {}));
        a.plug_news(PlugNews::Step(3, 6));
        assert!(a.plugs_warm() && a.plugs.heat == 0.0, "cold at first");
        for _ in 0..40 {
            a.plugs.heated = Instant::now().checked_sub(Duration::from_millis(100));
            a.tick_plug();
        }
        assert_eq!(a.plugs.heat, 0.5);
        a.plug_news(PlugNews::Found(Err(Fault::deck("no"))));
        assert!(a.plugs_warm(), "and go cold again when it fails");
    }

    #[test]
    fn a_missing_or_broken_plugin_only_says_so() {
        let mut a = App::new("/nonexistent".into(), Arc::new(|_| {}));
        a.plugs.demo();
        a.plug(Plug::Play);
        assert!(a.player.is_none() && !a.plugs.wanted, "nothing is on the deck");
        a.decks[0].clip = Arc::new(Clip { frames: vec![[0.1; 2]; RATE as usize * 2] });
        a.turn_plug(3, 1.0);
        assert_eq!(a.plugs.values()[3], 60.0);
        a.plug_piece().unwrap();
        let made = a.plugs.making().unwrap();
        (a.plugs.busy, a.plugs.wanted) = (true, true);
        a.plug_news(PlugNews::Heard(made, Err(Fault::deck("Hall Reverb crashed"))));
        assert!(!a.plugs.busy && !a.plugs.wanted && a.console.last().unwrap().text.contains("crashed"));
        a.plug(Plug::Normal);
        assert_eq!(a.plugs.values()[3], 24.0);
        let quick = Duration::from_millis(100);
        assert!(run(Command::new("sleep").arg("5"), "X", quick, |_| ()).unwrap_err().text.contains("didn't finish"));
        assert!(run(Command::new("sh").args(["-c", "kill -SEGV $$"]), "X", Duration::from_secs(5), |_| ()).unwrap_err().text.contains("crashed"));
        assert_eq!(run(Command::new("sh").args(["-c", "echo chat; echo '{\"a\":1}'"]), "X", Duration::from_secs(5), |_| ()).unwrap()["a"], 1);
    }
}
