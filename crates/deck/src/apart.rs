//! Taking a song apart: what the page for beats, fills and riffs does.

use crate::app::{App, Event, Pick};
use crate::bench::New;
use crate::pages::Page;
use crate::patterns;
use crate::sound::Player;
use decks_core::audio::{Clip, RATE};
use decks_core::mine::{self, Shelved};
use decks_core::music::{self, Track};
use decks_core::pattern::Pattern;
use decks_core::recipe::RECIPES;
use decks_core::{Fault, Level, Origin, files, fx, replay, shelf, touch};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Its number in the player, away from the decks and the pads.
pub const TAPE: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Apart {
    /// A song in the list: from the collection, or one taken apart before.
    Row(usize),
    File,
    Take,
    Stop,
    Pick(usize),
    Play,
    /// The sound it had in the song, or other instruments.
    Real(bool),
    Another,
    Music(bool),
    /// How it is played.
    Style(bool),
    /// What it goes through.
    Effects(bool),
    Move(bool),
    Undo,
    /// Onto deck A, to cut it.
    Deck,
    Pad,
    Save,
    Tab,
    Sheet,
    Remix,
}

/// Where the sound of a pattern goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum To {
    Ear,
    Pad,
    Deck,
}

pub enum ApartNews {
    List(Result<Vec<Track>, Fault>),
    Step(String, f32),
    Done(Result<PathBuf, Fault>),
    /// Which version of the pattern it is, and what it is for.
    Sound(u64, To, Result<Clip, Fault>),
    Remix(Result<(PathBuf, String), Fault>),
}

pub struct Job {
    pub step: String,
    pub done: f32,
    stop: Arc<AtomicBool>,
}

/// What the page has in hand.
#[derive(Default)]
pub struct Taken {
    pub search: crate::editor::Editor,
    all: Arc<Vec<Track>>,
    asked: bool,
    /// Made up for a picture, so the real shelves stay out of it.
    fixed: bool,
    /// What the search found, in the collection.
    pub found: Vec<Track>,
    pub shelves: Vec<Shelved>,
    pub row: Option<usize>,
    /// The song whose patterns are shown.
    pub open: Option<Shelved>,
    pub patterns: Vec<(PathBuf, Pattern)>,
    pub picked: Option<usize>,
    /// The picked one, with the changes made to it.
    pub now: Option<Pattern>,
    undo: Vec<Pattern>,
    pub other: bool,
    pub turn: usize,
    pub music: usize,
    pub style: &'static str,
    pub effects: &'static str,
    pub scroll: (usize, usize),
    pub job: Option<Job>,
    pub making: bool,
    /// Counts up with every change, so a sound made for an older one is let go.
    version: u64,
    sound: Option<(u64, Arc<Clip>)>,
}

impl Taken {
    pub fn searching(&self) -> bool {
        !self.search.text.trim().is_empty()
    }

    pub fn rows(&self) -> usize {
        if self.searching() { self.found.len() } else { self.shelves.len() }
    }

    pub fn shown(&self) -> Option<&Pattern> {
        self.now.as_ref()
    }

    pub fn changed(&self) -> bool {
        self.picked.and_then(|i| self.patterns.get(i)).is_some_and(|p| self.now.as_ref().is_some_and(|n| *n != p.1))
    }

    /// The notes themselves are others than the song played.
    pub fn new_notes(&self) -> bool {
        self.picked.and_then(|i| self.patterns.get(i)).is_some_and(|p| self.now.as_ref().is_some_and(|n| n.hits != p.1.hits))
    }

    pub fn speed(&self) -> f32 {
        let own = self.picked.and_then(|i| self.patterns.get(i)).map_or(1.0, |p| p.1.bpm);
        self.now.as_ref().map_or(1.0, |n| n.bpm / own)
    }

    pub fn music(&self) -> &'static str {
        self.music.checked_sub(1).and_then(|i| RECIPES.get(i)).map_or("", |r| r.name)
    }

    /// Something to look at, without a real song.
    pub fn demo(&mut self) {
        let one = |t: &str, other: Option<&str>| Shelved { title: t.into(), dir: t.into(), other: other.map(String::from) };
        self.fixed = true;
        self.shelves = vec![one("Cold Harbour", None), one("Low Tide", None), one("Rust Choir - Harbour Lights", Some("Rust Choir"))];
        self.open = self.shelves.first().cloned();
        let texts = [
            "name: DRUMS BEAT 1\nkind: drums\nbpm: 98\nplayed at: 12.2-14.6, 14.6-17.1, 17.1-19.5\nhat |x.o.x.o.x.o.x.o.|\nsnare |....X.......X..o|\nkick |X..x..X...X.....|",
            "name: DRUMS FILL 1\nkind: drums\nbpm: 98\nplayed at: 41.6-44.1\ncrash |X...............|\nsnare |....X.xx........|\nhigh-tom |........X.x.....|\ntom |...........xX...|\nlow-tom |.............xXX|\nkick |X.....X...X.....|",
            "name: BASS RIFF 1\nkind: bass\nbpm: 98\nplayed at: 12.2-17.1, 22.0-26.9\nG1 |......X-....x...|................|\nE1 |X--x.x....X-..x.|X--x.x..X---....|\nD1 |................|............X---|",
        ];
        self.patterns = texts.iter().filter_map(|t| Some((PathBuf::new(), Pattern::read(t).ok()?))).collect();
        self.show(1);
    }

    pub fn stop(&mut self) {
        if let Some(j) = self.job.take() {
            j.stop.store(true, Relaxed);
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    fn touch(&mut self) {
        self.version += 1;
        self.sound = None;
    }

    fn show(&mut self, i: usize) {
        self.picked = self.patterns.get(i).map(|_| i);
        self.now = self.patterns.get(i).map(|p| p.1.clone());
        self.undo.clear();
        self.touch();
    }
}

impl App {
    pub fn open_shelves(&mut self) {
        if self.apart.fixed {
            return;
        }
        self.apart.shelves = mine::shelved(&shelf::folder());
        if !std::mem::replace(&mut self.apart.asked, true) {
            let post = self.post.clone();
            std::thread::spawn(move || post(Event::Apart(ApartNews::List(music::load()))));
        }
    }

    pub fn look_up(&mut self) {
        let a = &mut self.apart;
        a.found = music::search(&a.all, &a.search.text).into_iter().take(400).cloned().collect();
        (a.scroll.0, a.row) = (0, None);
    }

    pub fn apart_next(&self) -> (usize, String) {
        let a = &self.apart;
        if let Some(j) = &a.job {
            return (1, format!("{}. You can go on with something else meanwhile.", j.step));
        }
        if a.now.is_some() {
            return (
                3,
                if a.making {
                    "Playing it on other instruments..".into()
                } else {
                    "PLAY it. Click squares to change it, then put it on a pad for your own song.".into()
                },
            );
        }
        if a.open.is_some() {
            return (2, "These came out of the song. Pick one to see and hear it.".into());
        }
        (
            1,
            if a.row.is_some() {
                "Press TAKE IT APART.".into()
            } else {
                "Type an artist or a title to search your music, or pick a song you took apart before.".into()
            },
        )
    }

    /// Take a song apart, on a thread. `mine` says the person picked the file as their own.
    pub fn take_apart(&mut self, from: PathBuf, mine: bool) {
        if self.apart.job.is_some() {
            return self.fault(Fault::deck("One song at a time. Press STOP first"));
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.apart.job = Some(Job { step: "Starting".into(), done: 0.0, stop: stop.clone() });
        let post = self.post.clone();
        std::thread::spawn(move || {
            let step = |s: &str, d: f32| {
                if !stop.load(Relaxed) {
                    post(Event::Apart(ApartNews::Step(s.into(), d)));
                }
            };
            // A song in the collection says whose it is. A file from elsewhere doesn't.
            let known = || {
                let place = decks_core::project::Config::load().ok()?.music?;
                from.strip_prefix(&place.folder).ok().map(|_| ())
            };
            let mine = mine && known().is_none();
            let work = || {
                let (raw, other) = patterns::open(&from, mine, &stop, step)?;
                let (dir, ..) = mine::gather(&raw, &patterns::shelf_for(other.as_deref()), other.as_deref(), |s| step(s, 1.0))?;
                Ok(dir)
            };
            let done = work();
            if !stop.load(Relaxed) {
                post(Event::Apart(ApartNews::Done(done)));
            }
        });
    }

    fn open_song(&mut self, s: Shelved) {
        let a = &mut self.apart;
        a.patterns = mine::patterns(&s.dir);
        (a.open, a.scroll.1) = (Some(s), 0);
        a.other = false;
        a.show(0);
        self.player.take_if(|p| p.deck == TAPE);
    }

    pub fn apart_news(&mut self, n: ApartNews) {
        match n {
            ApartNews::List(Ok(all)) => {
                self.apart.all = all.into();
                if self.apart.searching() {
                    self.look_up();
                }
            }
            // Nobody has to have a collection.
            ApartNews::List(Err(_)) => {}
            ApartNews::Step(s, d) => {
                if let Some(j) = &mut self.apart.job {
                    (j.step, j.done) = (s, d);
                }
            }
            ApartNews::Done(r) => {
                self.apart.job = None;
                match r {
                    Err(f) => self.fault(f),
                    Ok(dir) => {
                        self.open_shelves();
                        if let Some(s) = self.apart.shelves.iter().find(|s| s.dir == dir).cloned() {
                            self.apart.search.set("");
                            self.look_up();
                            let whose =
                                s.other.as_ref().map_or("on your own shelf".to_string(), |o| format!("by {o}: to practise with, not to publish"));
                            self.say(Origin::Deck, Level::Good, format!("{} is taken apart, {whose}", s.title));
                            self.open_song(s);
                        }
                    }
                }
            }
            ApartNews::Sound(v, to, r) => {
                self.apart.making = false;
                match r {
                    Err(f) => self.fault(f),
                    Ok(_) if v != self.apart.version => {
                        // It was changed meanwhile: make it again.
                        self.sound_of_it(to);
                    }
                    Ok(c) => {
                        self.apart.sound = Some((v, c.into()));
                        self.sound_of_it(to);
                    }
                }
            }
            ApartNews::Remix(r) => {
                self.apart.job = None;
                match r {
                    Err(f) => self.fault(f),
                    Ok((file, who)) => {
                        self.say(Origin::Deck, Level::Good, format!("Remixed. {who}"));
                        self.load(1, file);
                        self.turn(Page::Cut);
                    }
                }
            }
        }
    }

    pub fn press_step(&mut self, at: usize, pitch: u8) {
        self.change_pattern(|p| p.press(at, pitch));
    }

    pub fn pattern_speed(&mut self, to: f32) {
        let a = &mut self.apart;
        let Some(own) = a.picked.and_then(|i| a.patterns.get(i)).map(|p| p.1.bpm) else { return };
        if let Some(n) = a.now.as_mut().filter(|n| n.bpm != own * to) {
            n.bpm = own * to;
            a.touch();
            if self.player.take_if(|p| p.deck == TAPE).is_some() {
                self.sound_of_it(To::Ear);
            }
        }
    }

    fn change_pattern(&mut self, f: impl FnOnce(&mut Pattern)) {
        let a = &mut self.apart;
        let Some(now) = &mut a.now else { return };
        let was = now.clone();
        f(now);
        if *now != was {
            a.undo.push(was);
            a.touch();
            // What the song played isn't this any more.
            a.other = true;
            if self.player.take_if(|p| p.deck == TAPE).is_some() {
                self.sound_of_it(To::Ear);
            }
        }
    }

    /// Play the pattern or put it on a pad, once its sound is there.
    fn sound_of_it(&mut self, to: To) {
        let Some(p) = self.apart.now.clone() else { return };
        if let Some((_, c)) = self.apart.sound.clone().filter(|s| s.0 == self.apart.version) {
            match to {
                To::Ear => {}
                To::Pad => return self.put_on_pad(&p, &c),
                To::Deck => {
                    self.hear(Event::Loaded(0, Ok((Clip::clone(&c), format!("{}.wav", p.name).into()))));
                    // It is in no file yet.
                    self.decks[0].path = None;
                    return self.turn(Page::Cut);
                }
            }
            match Player::start(TAPE, &c, 0, c.frames.len()) {
                Ok(p) => self.player = Some(p),
                Err(f) => self.fault(f),
            }
            return;
        }
        if std::mem::replace(&mut self.apart.making, true) {
            return;
        }
        let a = &self.apart;
        let (v, other, music, style, effects, turn, speed) = (a.version, a.other, a.music(), a.style, a.effects, a.turn, a.speed());
        let dir = a.open.as_ref().map(|o| o.dir.clone()).unwrap_or_default();
        let part = p.name.rsplitn(3, ' ').nth(2).unwrap_or("").to_string();
        let post = self.post.clone();
        std::thread::spawn(move || {
            let make = || {
                if other {
                    return p.play(&shelf::folder(), music, (style, effects), turn).map(|c| c.0);
                }
                let raw = mine::source(&dir)?;
                let track = raw.tracks.iter().find(|t| t.0.to_uppercase() == part).map(|t| t.1);
                let track = track.ok_or_else(|| Fault::deck("This has no track of its own in the song. Press OTHER INSTRUMENTS"))?;
                let own = p.sound(&Clip::load(track)?).ok_or_else(|| Fault::deck("That place isn't in the track any more"))?;
                Ok(if speed == 1.0 { own } else { own.at_speed(speed, false) })
            };
            post(Event::Apart(ApartNews::Sound(v, to, make())));
        });
    }

    fn put_on_pad(&mut self, p: &Pattern, c: &Clip) {
        let Some(root) = self.project.as_ref().map(|p| p.root.clone()) else { return };
        let name = p.name.clone();
        match decks_core::song::keep(&root, &name, c) {
            Ok(file) => {
                self.new_pads(Ok((Some(p.bpm), vec![New { name, file, beats: p.beats(), fits: true }])));
                if let Some(o) = self.apart.open.as_ref().and_then(|o| o.other.clone()) {
                    let what = if self.apart.other { "The notes are" } else { "The sound is" };
                    self.say(Origin::Deck, Level::Warn, format!("{what} by {o}. For yourself only: don't publish it or send it to Suno"));
                }
            }
            Err(f) => self.fault(f),
        }
    }

    /// Where the tab and the notes of the pattern are, written now if it was changed.
    fn saved(&mut self) -> Option<PathBuf> {
        let changed = self.apart.changed();
        let a = &mut self.apart;
        let (i, mut p) = (a.picked?, a.now.clone()?);
        let old = a.patterns.get(i)?.0.clone();
        if !changed {
            return Some(old);
        }
        let dir = old.parent()?.to_path_buf();
        let base = p.name.split(" MINE").next().unwrap_or("").to_string();
        p.name = (1..).map(|n| format!("{base} MINE {n}")).find(|n| !dir.join(format!("{}.txt", files::safe_name(n))).exists())?;
        match p.save(&dir) {
            Ok(_) => {
                let file = dir.join(format!("{}.txt", files::safe_name(&p.name)));
                a.patterns.insert(i + 1, (file.clone(), p.clone()));
                (a.picked, a.now) = (Some(i + 1), Some(p.clone()));
                self.say(Origin::Deck, Level::Good, format!("Saved as {}. The first one is still there", p.name));
                Some(file)
            }
            Err(f) => {
                self.fault(f);
                None
            }
        }
    }

    fn open_as(&mut self, end: &str) {
        let Some(f) = self.saved() else { return };
        match crate::ear::open(&f.with_extension(end)) {
            Ok(with) => self.say(Origin::Deck, Level::Info, format!("Opened with {with}")),
            Err(f) => self.fault(f),
        }
    }

    fn remix(&mut self) {
        let Some(o) = self.apart.open.clone() else { return };
        let Some(root) = self.project.as_ref().map(|p| p.root.join("remixes")) else { return };
        if self.apart.job.is_some() {
            return self.fault(Fault::deck("One song at a time. Press STOP first"));
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.apart.job = Some(Job { step: "Swapping the instruments".into(), done: 0.0, stop: stop.clone() });
        let (music, style, effects, turn, post) = (self.apart.music(), self.apart.style, self.apart.effects, self.apart.turn, self.post.clone());
        std::thread::spawn(move || {
            let work = || {
                let raw = mine::source(&o.dir)?;
                let r = replay::remix(&raw.song, &raw.tracks, &shelf::folder(), music, (style, effects), turn, |s| {
                    if !stop.load(Relaxed) {
                        post(Event::Apart(ApartNews::Step(format!("Swapping the instruments: {s}"), 0.5)));
                    }
                })?;
                if stop.load(Relaxed) {
                    return Err(Fault::deck("Stopped"));
                }
                let dir = files::free(&root, &files::safe_name(&o.title), "");
                patterns::save(&r, &o.title, &dir)?;
                let whole = dir.join("with voice.wav");
                let who: Vec<String> =
                    r.players.iter().filter_map(|p| Some(format!("{}: {}", p.name, p.with.as_ref().ok()?.split('/').nth(1)?))).collect();
                Ok((if whole.is_file() { whole } else { dir.join("without voice.wav") }, who.join(", ")))
            };
            let done = work();
            if !stop.load(Relaxed) {
                post(Event::Apart(ApartNews::Remix(done)));
            }
        });
    }

    pub fn apart(&mut self, a: Apart) {
        let again = |app: &mut App| {
            app.apart.touch();
            if app.player.take_if(|p| p.deck == TAPE).is_some() {
                app.sound_of_it(To::Ear);
            }
        };
        match a {
            Apart::Row(i) => {
                self.apart.row = Some(i);
                if !self.apart.searching()
                    && let Some(s) = self.apart.shelves.get(i).cloned()
                {
                    self.open_song(s);
                }
            }
            Apart::File => self.pick(Pick::Apart),
            Apart::Take => {
                let Some(t) = self.apart.row.filter(|_| self.apart.searching()).and_then(|i| self.apart.found.get(i)).cloned() else {
                    return self.fault(Fault::deck("Search for a song and pick it first, or press A FILE.."));
                };
                let place = self.config.music.clone().unwrap_or_default();
                self.take_apart(place.folder.join(&t.file), false);
            }
            Apart::Stop => {
                self.apart.stop();
                self.say(Origin::Deck, Level::Info, "Stopped");
            }
            Apart::Pick(i) => {
                let playing = self.player.take_if(|p| p.deck == TAPE).is_some();
                self.apart.show(i);
                // Another pattern of the song: its own sound first.
                self.apart.other = false;
                if playing {
                    self.sound_of_it(To::Ear);
                }
            }
            Apart::Play => {
                if self.player.take_if(|p| p.deck == TAPE).is_none() {
                    if self.recorder.is_some() {
                        return self.fault(Fault::deck("Recording. Press STOP REC first"));
                    }
                    self.sound_of_it(To::Ear);
                }
            }
            Apart::Real(real) => {
                if real && self.apart.new_notes() {
                    return self.fault(Fault::deck("You changed the notes, so the song never played this. UNDO goes back"));
                }
                self.apart.other = !real;
                again(self);
            }
            Apart::Another => {
                (self.apart.turn, self.apart.other) = (self.apart.turn + 1, true);
                again(self);
            }
            Apart::Music(up) => {
                let n = RECIPES.len() + 1;
                (self.apart.music, self.apart.turn, self.apart.other) = ((self.apart.music + if up { 1 } else { n - 1 }) % n, 0, true);
                again(self);
            }
            Apart::Style(up) => {
                (self.apart.style, self.apart.other) = (touch::next(self.apart.style, up), true);
                again(self);
            }
            Apart::Effects(up) => {
                (self.apart.effects, self.apart.other) = (fx::next(self.apart.effects, up), true);
                again(self);
            }
            Apart::Move(up) => self.change_pattern(|p| *p = p.clone().moved(if up { 1 } else { -1 })),
            Apart::Undo => {
                if let Some(p) = self.apart.undo.pop() {
                    let bpm = self.apart.now.as_ref().map_or(p.bpm, |n| n.bpm);
                    self.apart.now = Some(Pattern { bpm, ..p });
                    again(self);
                }
            }
            Apart::Pad => self.sound_of_it(To::Pad),
            Apart::Deck => self.sound_of_it(To::Deck),
            Apart::Save => {
                self.saved();
            }
            Apart::Tab => self.open_as("gp5"),
            Apart::Sheet => self.open_as("musicxml"),
            Apart::Remix => self.remix(),
        }
    }

    /// Which step is sounding.
    pub fn step_now(&self) -> Option<usize> {
        let p = self.apart.now.as_ref()?;
        let at = self.player.as_ref().filter(|p| p.deck == TAPE)?.at() as f32 / RATE as f32;
        Some((at * p.bpm / 60.0 * p.steps as f32) as usize)
    }
}

pub fn about(app: &App, a: Apart) -> String {
    match a {
        Apart::Row(_) if app.apart.searching() => "Press to pick this song, then TAKE IT APART. Double-click does both. The file itself is never changed.",
        Apart::Row(_) => "A song you took apart before. Press to see its patterns.",
        Apart::File => "Pick a recording of your own from anywhere on this computer: MP3, FLAC, WAV and others.",
        Apart::Take => "Splits the song into its instruments, writes down what they play, and looks for beats, fills and riffs. Can take four times as long as the song.",
        Apart::Stop => "Stops the work. What is on your shelves stays.",
        Apart::Pick(_) => "Shows this pattern as a grid. Double-click plays it.",
        Apart::Play => "Plays the pattern, or stops it.",
        Apart::Real(true) => "The way it sounds in the song itself.",
        Apart::Real(false) => "Plays the same notes on instruments from your sound library.",
        Apart::Another => "Plays it on the next instruments that suit it. Each press gives others. It counts for the remix too.",
        Apart::Music(_) => "Which kind of music the instruments should suit, for this pattern and for the remix.",
        Apart::Style(_) => "How the notes are played: how they flow into each other, swing, slide, shake and ring. The notes stay the same. AS THE MUSIC follows the kind of music. STRAIGHT is a machine.",
        Apart::Effects(_) => "What the instruments go through: pedals, amplifier, echo, room. AS THE MUSIC gives each instrument what it usually has in that kind of music. DRY is the bare recording.",
        Apart::Move(_) => "Moves all the notes one step on the piano, up or down. Drums stay as they are.",
        Apart::Deck => "Puts it on deck A as you hear it now, to cut it, change it and save it as a sample.",
        Apart::Undo => "Takes back the last change to the pattern.",
        Apart::Pad => "Puts it on a pad of BUILD A SONG, as you hear it now, ready to use in a new song.",
        Apart::Save => "Saves your version beside the first one, with tab, sheet music and MIDI.",
        Apart::Tab => "Opens the pattern as guitar tab, in TuxGuitar if you have it. Saves your changes first.",
        Apart::Sheet => "Opens the pattern as sheet music, in MuseScore if you have it. Saves your changes first.",
        Apart::Remix => "Plays the whole song again with every instrument swapped for one from your library. The voice stays. It goes on deck B and in your project's remixes folder.",
    }
    .into()
}

/// How the list says whose a song is.
pub fn whose(s: &Shelved) -> String {
    s.other.as_ref().map_or("MINE".into(), |o| format!("BY {}", o.to_uppercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_is_changed_undone_and_kept_beside_the_first() {
        let dir = std::env::temp_dir().join(format!("decks-apart-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("patterns")).unwrap();
        std::fs::write(dir.join("patterns/DRUMS FILL 1.txt"), "name: DRUMS FILL 1\nkind: drums\nbpm: 120\nsnare |X...X...X...X...|\n").unwrap();
        let mut a = App::new("/nonexistent".into(), Arc::new(|_| {}));
        a.open_song(Shelved { title: "S".into(), dir: dir.clone(), other: None });
        assert_eq!((a.apart.patterns.len(), a.apart.changed(), a.apart.other), (1, false, false));
        a.press_step(2, 36);
        assert!(a.apart.changed() && a.apart.other, "a changed one can't sound the way the song did");
        a.apart(Apart::Real(true));
        assert!(a.apart.other);
        a.apart(Apart::Save);
        assert_eq!((a.apart.patterns.len(), a.apart.changed()), (2, false));
        assert!(dir.join("patterns/DRUMS FILL 1 MINE 1.gp5").is_file());
        a.press_step(3, 36);
        a.apart(Apart::Undo);
        assert!(!a.apart.changed());
        a.apart(Apart::Pick(0));
        assert_eq!(a.apart.shown().unwrap().hits.len(), 4, "the first one is as it was");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
