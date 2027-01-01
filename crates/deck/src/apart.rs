//! Taking a song apart: what the page for beats, fills and riffs does.

use crate::app::{App, Event, Pick};
use crate::bench::New;
use crate::pages::Page;
use crate::patterns;
use crate::sound::Player;
use crate::tracks::{HAND, PRESSURE, Tk};
use decks_core::audio::{Clip, RATE};
use decks_core::mine::{self, Shelved};
use decks_core::music::{self, Track};
use decks_core::pattern::Pattern;
use decks_core::recipe::{self, RECIPES};
use decks_core::{Fault, Level, Origin, files, fx, pressure, replay, rewrite, rudiments, shelf, touch, touch::Way};
use decks_score::Kind;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Its number in the player, away from the decks and the pads.
pub const TAPE: usize = 2000;
/// The song the patterns came from, whole.
pub const WHOLE: usize = 2001;
/// How many strokes the picture of a song has.
const STROKES: usize = 420;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Apart {
    /// A song in the list: from the collection, or one taken apart before.
    Row(usize),
    File,
    Take,
    Stop,
    Pick(usize),
    /// Everybody at once, or one loop large.
    View(bool),
    /// An instrument of the song: its name, what it plays, and others in its place.
    Who(usize),
    Loop(usize),
    Swap(usize),
    Play,
    /// The whole song, from where it was.
    Song,
    /// The sound it had in the song, or other instruments.
    Real(bool),
    Another,
    Music(bool),
    /// How it is played.
    Style(bool),
    /// What it goes through.
    Effects(bool),
    /// How hard they play: as in the song, more, less, or like a machine.
    Press(bool),
    Hand(bool),
    Move(bool),
    /// What a click on a drum puts down: one stroke, or a rudiment.
    Figure(bool),
    Undo,
    /// Onto deck A, to cut it.
    Deck,
    Pad,
    Save,
    Tab,
    Sheet,
    Remix,
    /// Five seconds back and on, and the place of the pattern again and again.
    Back,
    On,
    Round,
    /// What is tried stays in the song.
    Stay,
    /// Everybody on other instruments, while the song goes on.
    All,
    /// To the page with all tracks.
    Table,
    /// The song note by note as text, the time it is in, and the song played from it.
    Script,
    Time,
    Again,
}

/// The times a script can be put in from here. Any other can be written in the script.
pub const TIMES: [(u8, u8); 6] = [(4, 4), (6, 8), (12, 8), (3, 4), (5, 4), (7, 8)];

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
    /// The script to open, and how the score did in its test.
    Script(Result<(PathBuf, String), Fault>),
    /// The picture of the song in this folder: how loud it is all along, and how long it takes.
    Picture(PathBuf, Result<(Vec<f32>, f32), Fault>),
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
    pub all: Arc<Vec<Track>>,
    asked: bool,
    /// There is no list of the person's music to search.
    pub nolist: bool,
    /// What the sound that is being made is for.
    wish: Option<To>,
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
    /// One loop is shown large, and not everybody at once.
    pub one: bool,
    /// What each track of the song plays, by its name.
    pub notes: std::collections::HashMap<String, crate::loops_desk::Notes>,
    /// The picked one, with the changes made to it.
    pub now: Option<Pattern>,
    /// What it was, and whether other instruments played it.
    undo: Vec<(Pattern, bool)>,
    pub other: bool,
    pub turn: usize,
    pub music: usize,
    pub style: &'static str,
    pub effects: &'static str,
    /// How much of the pressure in the song is played.
    pub press: &'static str,
    /// What strings are struck with.
    pub hand: &'static str,
    /// 0 is a single stroke, and then the rudiments.
    pub figure: usize,
    pub scroll: (usize, usize),
    /// Which of `TIMES` the script is in.
    pub time: usize,
    pub job: Option<Job>,
    pub making: bool,
    /// What the open song looks like, and how many seconds it has.
    pub picture: Option<(Arc<Vec<f32>>, f32)>,
    /// Where the whole song goes on, in seconds.
    pub song_at: f32,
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
        self.picked
            .and_then(|i| self.patterns.get(i))
            .is_some_and(|p| self.now.as_ref().is_some_and(|n| n.hits != p.1.hits || n.figures != p.1.figures))
    }

    pub fn speed(&self) -> f32 {
        let own = self.picked.and_then(|i| self.patterns.get(i)).map_or(1.0, |p| p.1.bpm);
        self.now.as_ref().map_or(1.0, |n| n.bpm / own)
    }

    pub fn way(&self) -> Way<'static> {
        Way { style: self.style, effects: self.effects, press: self.press, hand: self.hand }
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
        let wave = |i: usize| (0.35 + 0.3 * (i as f32 * 0.021).sin() + 0.35 * ((i * 7919 % 97) as f32 / 97.0)).clamp(0.05, 1.0);
        (self.picture, self.song_at) = (Some((Arc::new((0..STROKES).map(wave).collect()), 214.0)), 41.6);
        let texts = [
            "name: DRUMS BEAT 1\nkind: drums\nbpm: 98\nplayed at: 12.2-14.6, 14.6-17.1, 17.1-19.5\nhat |x.o.x.o.x.o.x.o.|\nsnare |....X.......X..o|\nkick |X..x..X...X.....|",
            "name: DRUMS FILL 1\nkind: drums\nbpm: 98\nplayed at: 41.6-44.1\ncrash |X...............|\nsnare |....X.xx........|\nhigh-tom |........X.x.....|\ntom |...........xX...|\nlow-tom |.............xXX|\nkick |X.....X...X.....|\nfigure: OPEN FIVE on snare at step 13\nfigure: FLAM on snare at step 9",
            "name: BASS RIFF 1\nkind: bass\nbpm: 98\nplayed at: 12.2-17.1, 22.0-26.9\nG1 |......X-....x...|................|\nE1 |X--x.x....X-..x.|X--x.x..X---....|\nD1 |................|............X---|",
        ];
        self.patterns = texts.iter().filter_map(|t| Some((PathBuf::new(), Pattern::read(t).ok()?))).collect();
        self.demo_notes();
        self.show(1);
    }

    /// The loops again and again, so there is something to see.
    fn demo_notes(&mut self) {
        let mut notes: std::collections::HashMap<&str, Vec<decks_score::Note>> = Default::default();
        for (_, p) in &mut self.patterns {
            let (long, step) = (p.beats() as f32 * 60.0 / p.bpm, 60.0 / p.bpm / p.steps as f32);
            let bar = 0.612 * 4.0;
            let bars = (0..80).filter(|i| match p.name.as_str() {
                "DRUMS BEAT 1" => i % 4 != 3,
                "DRUMS FILL 1" => i % 4 == 3,
                _ => i % 2 == 0,
            });
            p.places = bars.map(|i| 0.4 + i as f32 * bar).map(|t| (t, t + long)).collect();
            // What the guitar and the singer do is near enough to the bass for a picture.
            let to: &[(&str, u8)] = if p.name.starts_with("DRUMS") { &[("DRUMS", 0)] } else { &[("BASS", 0), ("GUITAR", 12), ("VOCALS", 24)] };
            for (name, up) in to {
                notes.entry(name).or_default().extend(p.places.iter().flat_map(|x| {
                    p.hits.iter().map(move |h| decks_score::Note {
                        start: x.0 + (h.at as f32 + f32::from(*up) * 0.25) * step,
                        end: x.0 + (h.at + h.len) as f32 * step + f32::from(*up) * 0.02,
                        pitch: h.pitch + up,
                        loud: h.loud,
                    })
                }));
            }
        }
        self.notes = notes.into_iter().map(|(k, v)| (k.into(), crate::loops_desk::Notes(Arc::new(v)))).collect();
    }

    pub fn stop(&mut self) {
        if let Some(j) = self.job.take() {
            j.stop.store(true, Relaxed);
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    /// The song's own again, or what was kept in its place.
    pub fn back_to_song(&mut self) {
        self.other = false;
        self.touch();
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
        if !a.one && a.open.is_some() && !self.table_waits() {
            let says = if let Some(name) = self.learning() {
                format!("Others are learning {name}. They come in where the song is now, and know all of it a little later.")
            } else if self.hears(WHOLE) {
                "Click an instrument, then SWAP or TRY OTHERS: you hear it in the song in a few seconds. Double-click a loop to change its notes."
                    .into()
            } else {
                "PLAY THE SONG and see what everybody plays. SWAP puts others in the place of an instrument.".into()
            };
            return (3, says);
        }
        if a.now.is_some() {
            return (
                3,
                if self.table_waits() {
                    format!("Reading the song's own tracks.. {} to go. It plays by itself.", self.tracks.reading())
                } else if self.tracks.trying {
                    "Playing your version. The song goes on, and it comes in by itself..".into()
                } else if let (Some(t), true) = (&self.tracks.trial, self.hears(WHOLE)) {
                    format!(
                        "You hear your {} in the song. AS IN THE SONG compares. KEEP IT leaves it there. Not near it? Press ROUND + ROUND.",
                        t.name
                    )
                } else if a.making {
                    if a.other { "Playing it on other instruments. It starts by itself..".into() } else { "Getting it out of the song..".into() }
                } else if self.hears(WHOLE) {
                    "The song is playing. Change the pattern, or try other instruments: it is heard in the song within a moment.".into()
                } else if self.hears(TAPE) {
                    format!(
                        "{} goes round until you press STOP. Pick another, or PLAY THE SONG to hear all of it.",
                        a.now.as_ref().map_or("It", |n| &n.name)
                    )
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

    pub fn open_song(&mut self, s: Shelved) {
        self.keep_change();
        let a = &mut self.apart;
        a.patterns = mine::patterns(&s.dir);
        (a.open, a.scroll.1) = (Some(s), 0);
        a.other = false;
        a.show(0);
        a.one = false;
        (a.picture, a.song_at) = (None, 0.0);
        self.player.take_if(|p| p.deck == TAPE || p.deck == WHOLE);
        if self.apart.fixed {
            return;
        }
        let (post, dir) = (self.post.clone(), self.apart.open.as_ref().map(|o| o.dir.clone()).unwrap_or_default());
        self.lay_table(Some(&dir));
        self.read_notes(&dir);
        std::thread::spawn(move || {
            let r = whole(&dir).map(|c| {
                let step = c.frames.len().div_ceil(STROKES).max(1);
                let all: Vec<f32> = c.frames.chunks(step).map(decks_core::fx::strong).collect();
                let top = all.iter().copied().fold(1e-6, f32::max);
                (all.iter().map(|v| v / top).collect(), c.seconds())
            });
            post(Event::Apart(ApartNews::Picture(dir, r)));
        });
    }

    /// What everybody plays, on the tracks they are on.
    fn read_notes(&mut self, dir: &std::path::Path) {
        self.apart.notes.clear();
        // A song that can't be read said so already.
        let Ok(raw) = mine::source(dir) else { return };
        for t in &self.tracks.table.tracks {
            let on = |p: &&decks_score::Part| t.name.split(" + ").any(|n| p.name.eq_ignore_ascii_case(n));
            let all = raw.song.parts.iter().filter(on).flat_map(|p| p.notes.iter().copied()).collect();
            self.apart.notes.insert(t.name.clone(), crate::loops_desk::Notes(Arc::new(all)));
        }
    }

    fn hears(&self, deck: usize) -> bool {
        self.player.as_ref().is_some_and(|p| p.deck == deck)
    }

    /// Play the whole song from here, in seconds. Its tracks are added up as they are heard, so what is
    /// tried meanwhile can take the place of what the song has.
    pub fn play_whole(&mut self, from: f32) {
        let Some(dir) = self.apart.open.as_ref().map(|o| o.dir.clone()) else { return };
        if self.tracks.table.song.as_ref() != Some(&dir) {
            self.lay_table(Some(&dir));
        }
        self.apart.song_at = from.max(0.0);
        if self.tracks.round.is_some_and(|r| from < r.0 || from >= r.1) {
            self.tracks.round = None;
        }
        self.roll_table();
        self.try_it();
    }

    /// Where in the song it is now, in seconds, and whether that is being heard.
    pub fn song_line(&self) -> (f32, bool) {
        let a = &self.apart;
        match &self.player {
            Some(p) if p.deck == WHOLE => (p.at() as f32 / RATE as f32, true),
            // The song's own sound of a pattern comes from the first place it was heard.
            Some(p) if p.deck == TAPE && !a.other => {
                let from = a.now.as_ref().and_then(|n| n.places.first()).map_or(0.0, |x| x.0);
                (from + p.at() as f32 / RATE as f32 * a.speed(), true)
            }
            _ => (a.song_at, false),
        }
    }

    /// Whether this pattern is heard at this moment.
    pub fn heard(&self, i: usize) -> bool {
        if self.hears(TAPE) {
            return self.apart.picked == Some(i);
        }
        let (t, _) = self.song_line();
        self.hears(WHOLE) && self.apart.patterns.get(i).is_some_and(|p| p.1.places.iter().any(|x| (x.0..x.1).contains(&t)))
    }

    pub fn apart_news(&mut self, n: ApartNews) {
        match n {
            ApartNews::List(Ok(all)) => {
                self.apart.all = all.into();
                if self.apart.searching() {
                    self.look_up();
                }
                self.count_records();
            }
            // Nobody has to have a collection.
            ApartNews::List(Err(_)) => self.apart.nolist = true,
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
                let to = self.apart.wish.take().unwrap_or(to);
                match r {
                    Err(f) => self.fault(f),
                    Ok(_) if v != self.apart.version => {
                        // It was changed meanwhile: make it again.
                        self.sound_of_it(to);
                    }
                    Ok(c) => {
                        self.apart.sound = Some((v, c.into()));
                        // Nobody wants to hear it on another page by now.
                        if to != To::Ear || matches!(self.page, Page::Apart | Page::Pedals) {
                            self.sound_of_it(to);
                        }
                    }
                }
            }
            ApartNews::Picture(dir, r) => {
                if self.apart.open.as_ref().is_some_and(|o| o.dir == dir) {
                    match r {
                        Ok((all, long)) => self.apart.picture = Some((all.into(), long)),
                        Err(f) => self.fault(f),
                    }
                }
            }
            ApartNews::Script(r) => {
                self.apart.job = None;
                match r.and_then(|(f, how)| Ok((crate::ear::open(&f)?, f, how))) {
                    Err(f) => self.fault(f),
                    Ok((with, f, how)) => {
                        self.say(
                            Origin::Deck,
                            Level::Good,
                            format!("Opened with {with}: {}. {how}. Change it, save it, and press REGENERATE", f.display()),
                        );
                    }
                }
            }
            ApartNews::Remix(r) => {
                self.apart.job = None;
                match r {
                    Err(f) => self.fault(f),
                    Ok((file, who)) => {
                        self.say(
                            Origin::Deck,
                            Level::Good,
                            format!("The new song is ready, on deck B of CUT + REMIX, and as {}. {who}", file.display()),
                        );
                        self.load(1, file);
                    }
                }
            }
        }
    }

    pub fn press_step(&mut self, at: usize, pitch: u8) {
        match self.apart.figure.checked_sub(1).filter(|_| self.apart.shown().is_some_and(|p| p.kind == Kind::Drums)) {
            Some(what) => self.change_pattern(|p| p.put(at, pitch, what)),
            None => self.change_pattern(|p| p.press(at, pitch)),
        }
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
            a.undo.push((was, a.other));
            a.touch();
            // What the song played isn't this any more.
            a.other = true;
            if self.player.take_if(|p| p.deck == TAPE).is_some() {
                self.sound_of_it(To::Ear);
            }
            self.try_it();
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
                Ok(p) => self.player = Some(p.around()),
                Err(f) => self.fault(f),
            }
            return;
        }
        self.apart.wish = Some(to);
        if std::mem::replace(&mut self.apart.making, true) {
            return;
        }
        let a = &self.apart;
        let (v, other, music, how, turn, speed) = (a.version, a.other, a.music(), a.way(), a.turn, a.speed());
        let dir = a.open.as_ref().map(|o| o.dir.clone()).unwrap_or_default();
        let post = self.post.clone();
        std::thread::spawn(move || {
            let make = || {
                if other {
                    return p.play(&shelf::folder(), music, how, turn).map(|c| c.0);
                }
                let own = own_sound(&p, &dir)?;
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
        let (music, how, turn, post) = (self.apart.music(), self.apart.way(), self.apart.turn, self.post.clone());
        std::thread::spawn(move || {
            let work = || {
                let raw = mine::source(&o.dir)?;
                let r = replay::remix(&raw.song, &raw.tracks, &shelf::folder(), music, how, turn, |s| {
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

    /// Write the script and open it, or play the song as the script has it now.
    fn script(&mut self, play: bool) {
        let Some(o) = self.apart.open.clone() else { return };
        let Some(root) = self.project.as_ref().map(|p| p.root.join("remixes")) else { return };
        if self.apart.job.is_some() {
            return self.fault(Fault::deck("One song at a time. Press STOP first"));
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.apart.job = Some(Job { step: "Reading the script".into(), done: 0.0, stop: stop.clone() });
        let (time, post) = (TIMES[self.apart.time], self.post.clone());
        std::thread::spawn(move || {
            let work = || {
                let file = rewrite::shelved(&o.dir, time)?;
                let s = rewrite::open(&file)?;
                if !play {
                    let r = rewrite::check(&s);
                    let _ = decks_core::write_file(&file.with_extension("check"), r.text().as_bytes(), false);
                    let sound = r
                        .marks
                        .iter()
                        .find(|m| m.test == rewrite::SOUND.0 && m.looked > 0)
                        .map_or(String::new(), |m| format!(", held against the sound {:.0}", m.of));
                    return Ok((file, format!("As a score it gets {:.0} of 100{sound}", r.total())));
                }
                let dir = files::free(&root, &format!("{} from script", files::safe_name(&o.title)), "");
                let (r, did) = rewrite::regenerate(&s, &shelf::folder(), &dir, |s| {
                    if !stop.load(Relaxed) {
                        post(Event::Apart(ApartNews::Step(format!("Playing the script: {s}"), 0.5)));
                    }
                })?;
                if stop.load(Relaxed) {
                    return Err(Fault::deck("Stopped"));
                }
                patterns::save(&r, &o.title, &dir)?;
                rewrite::keep(&s, &dir.join("script.txt"))?;
                let whole = dir.join("with voice.wav");
                Ok((if whole.is_file() { whole } else { dir.join("without voice.wav") }, did.join(". ")))
            };
            let done = work();
            if !stop.load(Relaxed) {
                post(Event::Apart(if play { ApartNews::Remix(done) } else { ApartNews::Script(done) }));
            }
        });
    }

    pub fn apart(&mut self, a: Apart) {
        let again = |app: &mut App| {
            app.apart.touch();
            if app.player.take_if(|p| p.deck == TAPE).is_some() {
                app.sound_of_it(To::Ear);
            }
            app.try_it();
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
                    return self.fault(Fault::deck("Search for a song and pick it first, or press MY OWN FILE.."));
                };
                let place = self.config.music.clone().unwrap_or_default();
                self.take_apart(place.folder.join(&t.file), false);
            }
            Apart::Stop => {
                self.apart.stop();
                self.say(Origin::Deck, Level::Info, "Stopped");
            }
            Apart::Song => {
                if self.hears(WHOLE) {
                    self.apart.song_at = self.song_line().0;
                    self.player = None;
                } else if self.table_waits() {
                    self.table_stays();
                } else {
                    self.play_whole(self.apart.song_at);
                }
            }
            Apart::View(all) => self.apart.one = !all,
            Apart::Who(i) | Apart::Loop(i) => self.table(Tk::Track(i)),
            Apart::Swap(i) => {
                self.table(Tk::Track(i));
                let had = self.tracks.table.tracks.get(i).is_some_and(|t| t.by.is_some());
                self.table(if had { Tk::Another } else { Tk::Others });
                if !self.hears(WHOLE) && !self.table_waits() {
                    self.play_whole(self.apart.song_at);
                }
            }
            Apart::Pick(i) => {
                self.apart.one = true;
                if self.apart.picked == Some(i) {
                    return;
                }
                let playing = self.player.take_if(|p| p.deck == TAPE).is_some();
                // A new one was put before it.
                let i = i + usize::from(self.keep_change().is_some_and(|k| k <= i));
                self.apart.show(i);
                // Another pattern of the song: its own sound first.
                self.apart.other = false;
                self.try_it();
                if playing {
                    self.sound_of_it(To::Ear);
                }
            }
            Apart::Play => {
                if self.player.take_if(|p| p.deck == TAPE).is_none() {
                    if self.recorder.is_some() {
                        return self.fault(Fault::deck("Recording. Press STOP REC first"));
                    }
                    self.stop_song();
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
                let to = recipe::next(self.apart.music(), up);
                self.apart.music = RECIPES.iter().position(|r| r.name == to).map_or(0, |i| i + 1);
                (self.apart.turn, self.apart.other) = (0, true);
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
            Apart::Press(up) => {
                (self.apart.press, self.apart.other) = (pressure::next(self.apart.press, up), true);
                again(self);
            }
            Apart::Hand(up) => {
                (self.apart.hand, self.apart.other) = (touch::next_hand(self.apart.hand, up), true);
                again(self);
            }
            Apart::Figure(up) => {
                let n = rudiments::ALL.len() + 1;
                self.apart.figure = (self.apart.figure + if up { 1 } else { n - 1 }) % n;
            }
            Apart::Move(up) => self.change_pattern(|p| *p = p.clone().moved(if up { 1 } else { -1 })),
            Apart::Undo => {
                if let Some((p, other)) = self.apart.undo.pop() {
                    let bpm = self.apart.now.as_ref().map_or(p.bpm, |n| n.bpm);
                    self.apart.other = other;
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
            Apart::Back => self.play_near(-5.0),
            Apart::On => self.play_near(5.0),
            Apart::Round => {
                if self.tracks.round.is_some() {
                    return self.table_round(None);
                }
                let line = self.song_line().0;
                let Some(p) = &self.apart.now else { return };
                // The one that is heard, or else the next one.
                let all = || p.places.iter().filter(|x| x.1 > line);
                let Some((from, to)) = all().min_by(|a, b| a.0.total_cmp(&b.0)).or(p.places.first()).copied() else { return };
                self.tracks.round = Some((from, to));
                self.play_whole(from);
            }
            Apart::Stay => self.keep_trial(),
            Apart::All => self.swap_all(),
            Apart::Table => self.turn(Page::Tracks),
            Apart::Script => self.script(false),
            Apart::Time => self.apart.time = (self.apart.time + 1) % TIMES.len(),
            Apart::Again => self.script(true),
        }
    }

    /// What the space bar does here: stop what plays, else play the pattern.
    pub fn apart_space(&self) -> Apart {
        if self.hears(WHOLE) || self.table_waits() || !self.apart.one { Apart::Song } else { Apart::Play }
    }

    /// Leave the song where it is, to go on from there.
    fn stop_song(&mut self) {
        if self.hears(WHOLE) {
            self.apart.song_at = self.song_line().0;
            self.player = None;
        }
        self.table_stays();
    }

    fn play_near(&mut self, by: f32) {
        let (at, runs) = (self.song_line().0 + by, self.hears(WHOLE));
        if runs { self.play_whole(at) } else { self.apart.song_at = at.max(0.0) }
    }

    /// A changed pattern is put beside the first one before anything else is shown, so no work is
    /// lost. Says where it was put.
    fn keep_change(&mut self) -> Option<usize> {
        if self.apart.fixed || !self.apart.new_notes() {
            return None;
        }
        self.saved()?;
        self.apart.picked
    }

    /// Which step is sounding.
    pub fn step_now(&self) -> Option<usize> {
        let p = self.apart.now.as_ref()?;
        if self.hears(WHOLE) {
            let (t, _) = self.song_line();
            let own = self.apart.patterns.get(self.apart.picked?)?.1.bpm;
            let from = p.places.iter().find(|x| (x.0..x.1).contains(&t))?.0;
            return Some(((t - from) * own / 60.0 * p.steps as f32) as usize);
        }
        let at = self.player.as_ref().filter(|p| p.deck == TAPE)?.at() as f32 / RATE as f32;
        Some((at * p.bpm / 60.0 * p.steps as f32) as usize)
    }
}

/// A pattern the way it sounds in its song.
pub fn own_sound(p: &Pattern, dir: &std::path::Path) -> Result<Clip, Fault> {
    let part = p.name.rsplitn(3, ' ').nth(2).unwrap_or("").to_string();
    let raw = mine::source(dir)?;
    let track = raw.tracks.iter().find(|t| t.0.to_uppercase() == part).map(|t| t.1);
    p.sound_in(track.ok_or_else(|| Fault::deck("This has no track of its own in the song. Press OTHER INSTRUMENTS"))?)
}

/// The song a folder was taken from.
fn whole(dir: &std::path::Path) -> Result<Clip, Fault> {
    let raw = mine::source(dir)?;
    // The splitter leaves the song beside its parts.
    let beside = raw.tracks.values().find_map(|t| Some(t.parent()?.join("song.wav")).filter(|s| s.is_file()));
    if let Some(s) = beside {
        return Clip::load(&s);
    }
    let mut all: Option<Clip> = None;
    for t in raw.tracks.values() {
        let c = Clip::load(t)?;
        match &mut all {
            None => all = Some(c),
            Some(a) => {
                a.frames.resize(a.frames.len().max(c.frames.len()), [0.0; 2]);
                a.frames.iter_mut().zip(c.frames).for_each(|(a, c)| *a = [a[0] + c[0], a[1] + c[1]]);
            }
        }
    }
    all.ok_or_else(|| Fault::deck("The song is gone. Take it apart again"))
}

pub fn about(app: &App, a: Apart) -> String {
    match a {
        Apart::Row(_) if app.apart.searching() => "Press to pick this song, then TAKE IT APART. Double-click does both. The file itself is never changed.",
        Apart::Row(_) => "A song you took apart before. Press to see its patterns.",
        Apart::File => "Pick a recording of your own from anywhere on this computer: MP3, FLAC, WAV and others.",
        Apart::Take => "Splits the song into its instruments, writes down what they play, and looks for beats, fills and riffs. Can take four times as long as the song.",
        Apart::Stop => "Stops the work. What is on your shelves stays.",
        Apart::Pick(_) => "Shows this pattern as a grid. Double-click plays it. If you changed the one before, that is saved first.",
        Apart::Play => "Plays the pattern round and round, until you press STOP. SPACE does the same.",
        Apart::Song => "Plays the whole song from the line in the picture. What you change in the pattern is heard in it a moment later. SPACE stops it.",
        Apart::Real(true) => "The way the song itself plays it. Press the two in turn to compare, also while the song plays.",
        Apart::Real(false) => "Plays the same notes on instruments from your sound library, by itself or in the song while that plays.",
        Apart::Another => "Plays it on the next instruments that suit it. Each press gives others.",
        Apart::Music(_) => "Which kind of music the instruments should suit: of this pattern at once, and of all the others when you press SWAP ALL.",
        Apart::Style(_) => "How the notes are played: how they flow into each other, swing, slide, shake and ring. The notes stay the same. AS THE MUSIC follows the kind of music. STRAIGHT is a machine.",
        Apart::Press(_) => PRESSURE,
        Apart::Hand(_) => HAND,
        Apart::Effects(_) => "What the instruments go through: pedals, amplifier, echo, room. AS THE MUSIC gives each instrument what it usually has in that kind of music. DRY is the bare recording.",
        Apart::Figure(_) => "What a click on a drum puts down: one stroke, or a rudiment such as a flam, a five or a paradiddle. Every stroke of it has its own hand and its own pressure. Click on one that is there to take it away.",
        Apart::Move(_) => "Moves all the notes one step on the piano, up or down. Drums stay as they are.",
        Apart::Deck => "Puts it on deck A as you hear it now and goes there, to cut it, change it and save it as a sample.",
        Apart::Undo => "Takes back the last change to the pattern.",
        Apart::Pad => "Puts it on a pad of BUILD A SONG, as you hear it now, ready to use in a new song.",
        Apart::Save => "Saves your version beside the first one, with tab, sheet music and MIDI. KEEP IT IN THE SONG puts it in the song.",
        Apart::Tab => "Opens the pattern as guitar tab, in TuxGuitar if you have it. Saves your changes first.",
        Apart::Sheet => "Opens the pattern as sheet music, in MuseScore if you have it. Saves your changes first.",
        Apart::View(true) => "Shows every instrument of the song at once, with the loops they play as it goes on.",
        Apart::View(false) => "Shows the picked loop large, to change its notes.",
        Apart::Who(_) => "Picks this instrument. The keys below change who plays it, all through the song.",
        Apart::Loop(_) => "What this instrument plays now. Click to pick it. Double-click a loop to see it large and change its notes.",
        Apart::Swap(_) => "Puts others in the place of this instrument, all through the song, while it plays. Each press gives others. AS IN THE SONG brings the first one back.",
        Apart::Back => "Five seconds back in the song.",
        Apart::On => "Five seconds on in the song.",
        Apart::Round if app.tracks.round.is_some() => "Stops going round, and plays on.",
        Apart::Round => "Plays only the place in the song where this pattern is, with everybody, round and round. Good for trying things.",
        Apart::Stay => "Leaves what you try in the song, everywhere this pattern is played. It gets a track of its own on ALL TRACKS, where you can take it out again.",
        Apart::All => "Every instrument but the voice is played by others, one after another, while the song goes on. Each needs a few seconds, a guitar up to half a minute.",
        Apart::Table => "Shows the song with all its instruments on tracks. There you put as many clips with it as you like, and save it.",
        Apart::Remix => "Makes a new sound file with every instrument swapped, and judges who goes with whom. Takes some minutes. It takes the place of what is on deck B, and is kept in your project's remixes folder.",
        Apart::Script => "Opens the whole song as text: every note of every player, with its length and loudness. Change it and save it, then press REGENERATE.",
        Apart::Time => "The beat of the script: 4/4, 6/8 and others. Each has a script of its own. In 6/8 and 12/8 the voice stays. Where bars get longer or shorter it can't.",
        Apart::Again => "Makes a sound file of the song as its script has it now. Takes some minutes. Notes you didn't touch are played as they were. It takes the place of what is on deck B, and is kept in your project's remixes folder.",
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
        a.apart.song_at = 7.0;
        assert_eq!(a.song_line(), (7.0, false));
        a.press_step(3, 36);
        a.apart(Apart::Pick(0));
        assert_eq!(a.apart.shown().unwrap().hits.len(), 4, "the first one is as it was");
        assert!(dir.join("patterns/DRUMS FILL 1 MINE 2.txt").is_file(), "a change nobody saved isn't lost when another is picked");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Needs a sound server, like the other one. Plays only silence.
    #[test]
    #[ignore]
    fn a_long_song_is_heard_at_once_and_goes_round() {
        use std::time::{Duration, Instant};
        let dir = std::env::temp_dir().join(format!("decks-long-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("patterns")).unwrap();
        // Six minutes of nothing, as the splitter writes it: 44100 a second, 24 bits, two channels.
        let long = 44_100u32 * 360 * 6;
        let mut w = b"RIFF".to_vec();
        w.extend((36 + long).to_le_bytes());
        w.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
        [44_100u32, 44_100 * 6].iter().for_each(|n| w.extend(n.to_le_bytes()));
        w.extend(b"\x06\0\x18\0data");
        w.extend(long.to_le_bytes());
        w.resize(44 + long as usize, 0);
        std::fs::write(dir.join("drums.wav"), w).unwrap();
        let text = "name: DRUMS BEAT 1\nkind: drums\nbpm: 240\nplayed at: 300.0-301.0, 10.0-11.0\nkick |X...X...X...X...|\n";
        std::fs::write(dir.join("patterns/DRUMS BEAT 1.txt"), text).unwrap();
        let song = r#"{"title":"L","artist":"","beats":[],"parts":[]}"#;
        std::fs::write(dir.join("SOURCE.json"), format!(r#"{{"song":{song},"tracks":{{"drums":{:?}}}}}"#, dir.join("drums.wav"))).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let mut a = App::new("/nonexistent".into(), Arc::new(move |e| drop(tx.send(e))));
        let wait = |a: &mut App, on: usize| {
            let from = Instant::now();
            while !a.hears(on) && from.elapsed() < Duration::from_secs(20) {
                if let Ok(e) = rx.recv_timeout(Duration::from_millis(20)) {
                    a.hear(e);
                }
            }
            from.elapsed().as_secs_f32()
        };
        a.page = Page::Apart;
        a.open_song(Shelved { title: "L".into(), dir: dir.clone(), other: None });
        a.apart(Apart::Play);
        let took = wait(&mut a, TAPE);
        assert!(took < 1.0, "a pattern of one second took {took} s to start");
        std::thread::sleep(Duration::from_millis(1700));
        a.tick();
        assert!(a.hears(TAPE) && a.heard(0), "it goes round");
        assert!((300.0..301.1).contains(&a.song_line().0), "{:?}", a.song_line());
        // Then the song, from a place in the picture where the same beat is.
        a.play_whole(10.2);
        println!("a pattern: {took:.2} s. The song: {:.2} s", wait(&mut a, WHOLE));
        std::thread::sleep(Duration::from_millis(400));
        let (t, heard) = a.song_line();
        assert!(heard && (10.2..11.0).contains(&t) && a.heard(0), "{t}");
        assert!(a.step_now().is_some_and(|s| s < 16));
        assert!(a.apart.picture.is_some());
        assert_eq!(a.apart_space(), Apart::Song);
        a.apart(Apart::Song);
        assert!(a.player.is_none() && a.apart.song_at > 10.2, "it goes on from here next time");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
