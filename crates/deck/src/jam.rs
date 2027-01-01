//! THE BAND: press any instruments, as many as you like, press PLAY, and they play together. The band is the
//! same for every project, and is still there tomorrow.

use crate::app::{App, Event};
use crate::charts::{Live, Spans, next};
use crate::pages::Page;
use crate::sound::Player;
use crate::tracks::TracksNews;
use decks_core::audio::{Clip, Frame, RATE};
use decks_core::jam::{self, BANDS, Book, FAMILIES, Jam, KEYS, MUSIC, ROLES, Take, WHO};
use decks_core::stretches::Players;
use decks_core::touch::Way;
use decks_core::tracks::Reel;
use decks_core::{Fault, data_dir, files, shelf};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

pub const BAND: usize = 2011;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ja {
    /// Whose instruments are shown.
    Family(usize),
    /// Somebody with this instrument joins, by its place in `WHO`.
    Join(usize),
    /// A band that is ready.
    Call(usize),
    /// A member: what they are for, silent or not, louder or softer, and out of the band.
    Role(usize),
    Quiet(usize),
    Level(usize, bool),
    Off(usize),
    Music(bool),
    Speed(bool),
    Key(bool),
    Rounds(bool),
    Play,
    /// Other people's ideas for the same band.
    New,
    Keep,
    Tracks,
    Undo,
    Clear,
}

pub enum JamNews {
    Heard(Arc<Live>, Result<Box<Made>, Fault>),
}

/// A piece as far as the band knows it.
pub struct Made {
    of: Jam,
    pub take: Arc<Take>,
    clip: Arc<Clip>,
    step: f32,
    done: Vec<bool>,
    by: Vec<String>,
    /// When each member plays, in the order of the band.
    pub who: Arc<Vec<Spans>>,
}

impl Made {
    fn whole(&self) -> bool {
        self.done.iter().all(|d| *d)
    }

    fn ready(&self, seconds: f32) -> bool {
        self.done.get((seconds / self.step) as usize).copied().unwrap_or(true)
    }

    pub fn long(&self) -> f32 {
        self.clip.seconds()
    }
}

#[derive(Default)]
pub struct Band {
    pub jam: Jam,
    pub family: usize,
    /// How many rows of members are above the first one seen.
    pub down: usize,
    pub made: Option<Made>,
    pub laying: bool,
    undo: Vec<Jam>,
    live: Option<(Jam, Arc<Live>)>,
    play: Option<f32>,
    keep: bool,
    /// Where it was paused, in seconds.
    pub at: f32,
    asked: bool,
    pub back: Page,
}

impl Band {
    pub fn waits(&self) -> bool {
        self.play.is_some() || self.keep
    }

    pub fn keeps(&self) -> bool {
        self.keep
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    fn rest(&mut self) {
        if let Some((_, live)) = self.live.take() {
            live.stop.store(true, Relaxed);
        }
    }

    /// The ready band this still is, person for person.
    pub fn called(&self) -> Option<usize> {
        let same = |b: &(&str, &str, &[&str])| b.2.len() == self.jam.band.len() && b.2.iter().zip(&self.jam.band).all(|(n, m)| *n == m.who);
        BANDS.iter().position(same)
    }

    pub fn demo(&mut self, bands: &[usize]) {
        self.jam = Jam::default();
        self.jam.band.clear();
        if let [one] = bands {
            self.jam.call(*one);
        }
        for b in bands.iter().filter(|_| bands.len() > 1) {
            BANDS[b % BANDS.len()].2.iter().filter_map(|n| jam::who(n)).for_each(|w| self.jam.join(w));
        }
        self.asked = true;
    }
}

/// The band learns the piece, first what somebody is waiting for, and tells how far it is.
fn learn(j: &Jam, live: &Live, mut each: impl FnMut(Made)) -> Result<(), Fault> {
    let book = Book::open()?;
    let take = Arc::new(jam::arrange(j, &book)?);
    let mut band = Players::of_tab(&take.song, &take.hands, &shelf::folder(), way())?;
    let mut who: Vec<Spans> = vec![vec![]; j.band.len()];
    for (i, p) in take.whose.iter().zip(&take.song.parts) {
        who[*i] = p.notes.iter().map(|n| (n.start, n.end)).collect();
    }
    let who = Arc::new(who);
    let mut tape: Vec<Frame> = vec![[0.0; 2]; (band.long * RATE as f32) as usize];
    let mut done = vec![false; (band.long / band.step).ceil() as usize];
    let most = std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(2)).clamp(1, 6);
    loop {
        let at = (live.at.load(Relaxed) as f32 / RATE as f32 / band.step) as usize;
        let Some((from, to, ahead)) = next(&done, at.min(done.len().saturating_sub(1)), band.step) else { return Ok(()) };
        if !band.play(from, to, &mut tape, if ahead > 20.0 { most.min(3) } else { most }, &live.stop)? {
            return Ok(());
        }
        done[from..to].fill(true);
        let mut clip = Clip { frames: tape.clone() };
        take.ride(&mut clip.frames);
        clip.louder(0.0);
        each(Made {
            of: j.clone(),
            take: take.clone(),
            clip: clip.into(),
            step: band.step,
            done: done.clone(),
            by: [band.credits(), book.by.clone()].concat(),
            who: who.clone(),
        });
    }
}

fn way() -> Way<'static> {
    Way { style: "POP", effects: "SMALL ROOM", ..Way::default() }
}

/// The name, the file, the sound, and whether it is silent.
type Stems = Vec<(String, PathBuf, Reel, bool)>;

/// Every member alone, equally long, into files of their own.
fn stems(j: &Jam, root: &std::path::Path) -> Result<(Stems, Arc<Take>, Vec<String>), Fault> {
    let book = Book::open()?;
    let take = Arc::new(jam::arrange(j, &book)?);
    std::fs::create_dir_all(root).map_err(|e| Fault::deck(format!("{}: {e}", root.display())))?;
    let (mut out, mut thanks) = (vec![], vec![]);
    let long = take.song.parts.iter().flat_map(|p| &p.notes).map(|n| n.end).fold(0.0, f32::max) + 3.0;
    for (p, h) in take.song.parts.iter().zip(&take.hands).filter(|p| !p.0.notes.is_empty()) {
        let one = decks_score::Song { parts: vec![p.clone()], ..take.song.clone() };
        let mut alone = Players::of_tab(&one, std::slice::from_ref(h), &shelf::folder(), way())?;
        let mut tape: Vec<Frame> = vec![[0.0; 2]; (long.max(alone.long) * RATE as f32) as usize];
        let n = (alone.long / alone.step).ceil() as usize;
        let most = std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(2)).clamp(1, 6);
        alone.play(0, n, &mut tape, most, &false.into())?;
        thanks.extend(alone.credits());
        let mut clip = Clip { frames: tape };
        take.ride(&mut clip.frames);
        clip.louder(0.0);
        let to = files::free(root, &files::safe_name(&p.name), ".wav");
        clip.save(&to)?;
        out.push((p.name.clone(), to, Reel::new(&clip), false));
    }
    thanks.sort();
    thanks.dedup();
    thanks.extend(book.by.iter().cloned());
    Ok((out, take, thanks))
}

/// Every member alone, by what they are to a band sound.
pub fn parts(j: &Jam) -> Result<Vec<(String, Vec<Frame>)>, Fault> {
    let root = decks_core::state_dir().join(format!("band-parts-{}", std::process::id()));
    let made = stems(j, &root);
    let kinds: Vec<(String, decks_score::Kind)> =
        made.as_ref().map(|m| m.1.song.parts.iter().map(|p| (p.name.clone(), p.kind)).collect()).unwrap_or_default();
    let all = made.and_then(|(all, ..)| {
        let one = |(name, file, ..): &(String, PathBuf, Reel, bool)| {
            let kind = kinds.iter().find(|k| k.0 == *name).map(|k| k.1);
            Ok((crate::like::part(name, kind).to_string(), Clip::load(file)?.frames))
        };
        all.iter().map(one).collect()
    });
    let _ = std::fs::remove_dir_all(&root);
    all
}

impl App {
    pub fn flip_band(&mut self) {
        let to = if self.page == Page::Band { self.band.back } else { Page::Band };
        self.turn(to);
    }

    pub fn band_turned(&mut self, from: Page, to: Page) {
        if to != Page::Band {
            return;
        }
        if from != to {
            self.band.back = from;
        }
        if cfg!(test) || std::mem::replace(&mut self.band.asked, true) {
            return;
        }
        if let Some(j) = std::fs::read(data_dir().join("band.json")).ok().and_then(|b| serde_json::from_slice::<Jam>(&b).ok()) {
            self.band.jam = j;
        }
    }

    fn band_stays(&mut self) {
        if cfg!(test) {
            return;
        }
        let text = serde_json::to_vec_pretty(&self.band.jam).unwrap_or_default();
        if let Err(e) = decks_core::write_file(&data_dir().join("band.json"), &text, false) {
            self.fault(Fault::deck(format!("The band can't be kept: {e}")));
        }
    }

    pub fn plays_band(&self) -> Option<f32> {
        self.player.as_ref().filter(|p| p.deck == BAND).map(|p| p.at() as f32 / RATE as f32)
    }

    /// Where somebody listens, in the piece as it is wanted now.
    fn band_at(&self) -> Option<f32> {
        let at = self.plays_band()?;
        let m = self.band.made.as_ref()?;
        // Another piece begins at the beginning.
        if m.of.seed != self.band.jam.seed || m.of.music != self.band.jam.music {
            return Some(0.0);
        }
        Some(at * m.take.bpm / self.band.jam.bpm.unwrap_or(m.take.bpm))
    }

    fn next_band(&mut self) {
        let b = &mut self.band;
        let now = b.jam.clone();
        if let Some(m) = b.made.as_ref().filter(|m| m.of == now)
            && let Some(t) = b.play.take_if(|t| m.ready(*t))
        {
            let clip = m.clip.clone();
            let at = ((t * RATE as f32) as usize).min(clip.frames.len().saturating_sub(1));
            self.player = None;
            match Player::over(BAND, &clip, at) {
                Ok(p) => self.player = Some(p),
                Err(f) => self.fault(f),
            }
        }
        let b = &mut self.band;
        if b.keep && b.made.as_ref().is_some_and(|m| m.whole() && m.of == now) {
            b.keep = false;
            if let Err(f) = self.keep_band() {
                self.fault(f);
            }
        }
        let b = &mut self.band;
        if !b.waits() {
            return;
        }
        let at = (b.play.unwrap_or(0.0) * RATE as f32) as usize;
        if let Some((_, live)) = b.live.as_ref().filter(|l| l.0 == now) {
            if b.play.is_some() {
                live.at.store(at, Relaxed);
            }
            return;
        }
        b.rest();
        let live = Arc::new(Live { at: at.into(), ..Live::default() });
        b.live = Some((now.clone(), live.clone()));
        let post = self.post.clone();
        std::thread::spawn(move || {
            let r = learn(&now, &live, |m| post(Event::Jam(JamNews::Heard(live.clone(), Ok(m.into())))));
            if let Err(f) = r {
                post(Event::Jam(JamNews::Heard(live.clone(), Err(f))));
            }
        });
    }

    /// If the band was too slow, the music waits for it.
    pub fn tick_band(&mut self) {
        let Some(at) = self.plays_band() else { return };
        let b = &self.band;
        let Some(m) = b.made.as_ref().filter(|m| !m.whole()) else { return };
        let ready = m.ready(at + 0.05);
        if let Some((_, live)) = b.live.as_ref().filter(|l| l.0 == m.of) {
            live.at.store((at * RATE as f32) as usize, Relaxed);
        }
        if !ready {
            let at = self.band_at();
            self.player = None;
            self.band.play = at;
            self.next_band();
        }
    }

    pub fn band_news(&mut self, JamNews::Heard(live, r): JamNews) {
        if !self.band.live.as_ref().is_some_and(|l| Arc::ptr_eq(&l.1, &live)) {
            return;
        }
        let made = match r {
            Ok(m) => *m,
            Err(f) => {
                self.band.rest();
                (self.band.keep, self.band.play) = (false, None);
                self.player.take_if(|p| p.deck == BAND);
                return self.fault(f);
            }
        };
        if made.whole() {
            self.band.live = None;
        }
        let same = self.band.made.as_ref().is_some_and(|m| m.of == made.of);
        if let Some(at) = self.band_at() {
            let on = same && self.player.as_mut().is_some_and(|p| p.swap(&made.clip));
            if !on {
                self.band.play = Some(at);
            }
        }
        self.band.made = Some(made);
        self.next_band();
    }

    fn keep_band(&mut self) -> Result<(), Fault> {
        let Some(m) = &self.band.made else { return Ok(()) };
        let root = self.project.as_ref().map(|p| p.root.join("takes")).ok_or_else(|| Fault::deck("Open a project first"))?;
        std::fs::create_dir_all(&root).map_err(|e| Fault::deck(format!("{}: {e}", root.display())))?;
        let name = self.band.called().map_or("My band".into(), |i| BANDS[i].0.to_lowercase());
        let (kind, key) = m.take.song.title.split_once(" in ").unwrap_or((&m.take.song.title, ""));
        let name = if m.of.title.is_empty() { format!("{name}, {} in {key}", kind.to_lowercase()) } else { m.of.title.clone() };
        let path = files::free(&root, &files::safe_name(&name), ".wav");
        let title = path.file_stem().map_or(name, |n| n.to_string_lossy().into_owned());
        let (mut clip, by) = (Clip::clone(&m.clip), m.by.clone());
        clip.normalise(0..clip.frames.len());
        clip.save(&path)?;
        self.deck_says(format!("Name these when you publish it. {}", by.join(", ")));
        self.made(&path, title, clip);
        Ok(())
    }

    /// Everybody on a track of their own, to sing over them and to mix them.
    fn band_to_tracks(&mut self) {
        let Some(root) = self.project.as_ref().map(|p| p.root.join("built")) else {
            return self.fault(Fault::deck("Open a project first"));
        };
        if std::mem::replace(&mut self.band.laying, true) {
            return;
        }
        self.player.take_if(|p| p.deck == BAND);
        self.lay_table(None);
        self.apart.song_at = 0.0;
        self.turn(Page::Tracks);
        self.deck_says(format!(
            "{} players go to tracks of their own. They come in a moment",
            self.band.jam.band.iter().filter(|m| !m.quiet).count()
        ));
        let (j, post) = (self.band.jam.clone(), self.post.clone());
        std::thread::spawn(move || match stems(&j, &root) {
            Ok((all, take, thanks)) => {
                let beats = take.song.beats.clone();
                let bars = beats.iter().step_by(4).copied().collect();
                post(Event::Tracks(TracksNews::Built(Ok(all), (beats, bars), thanks)));
            }
            Err(f) => post(Event::Tracks(TracksNews::Built(Err(f), (vec![], vec![]), vec![]))),
        });
    }

    pub fn jam(&mut self, a: Ja) {
        let runs = self.plays_band().is_some() || self.band.play.is_some();
        let was = self.band.jam.clone();
        let b = &mut self.band;
        let j = &mut b.jam;
        match a {
            Ja::Family(i) => b.family = i.min(FAMILIES.len() - 1),
            Ja::Play => {
                if runs {
                    self.band.at = self.plays_band().unwrap_or(0.0);
                    self.band.play = None;
                    self.player.take_if(|p| p.deck == BAND);
                    return;
                }
                return self.begin_band();
            }
            Ja::Keep => {
                b.keep = !j.band.is_empty();
                return self.next_band();
            }
            Ja::Tracks => {
                if j.band.iter().all(|m| m.quiet) {
                    return self.fault(Fault::deck("Nobody plays yet. Press an instrument"));
                }
                return self.band_to_tracks();
            }
            Ja::Undo => {
                let Some(old) = b.undo.pop() else { return };
                b.jam = old;
                self.band_stays();
                return self.band_changed(runs);
            }
            Ja::Join(i) => {
                let Some(w) = WHO.get(i) else { return };
                j.join(w);
                // Whoever came last is in sight.
                b.down = usize::MAX;
            }
            Ja::Call(i) => {
                j.call(i);
                b.down = 0;
            }
            Ja::Clear => {
                j.band.clear();
                j.forget();
            }
            Ja::Role(i) => {
                let Some(m) = j.band.get_mut(i) else { return };
                let at = ROLES.iter().position(|r| r.0 == m.role).unwrap_or(0);
                // What is only struck keeps the beat, whatever else is asked.
                if jam::who(&m.who).is_some_and(|w| w.family == 0) {
                    return self.deck_says("Drums keep the beat. Every other instrument can do anything");
                }
                // An instrument with notes can't be the beat.
                m.role = ROLES[at % (ROLES.len() - 1) + 1].0;
            }
            Ja::Quiet(i) => {
                let Some(m) = j.band.get_mut(i) else { return };
                m.quiet ^= true;
            }
            Ja::Level(i, up) => {
                let Some(m) = j.band.get_mut(i) else { return };
                m.level = (m.level + if up { 1 } else { -1 }).clamp(-6, 6);
            }
            Ja::Off(i) => {
                if i < j.band.len() {
                    j.band.remove(i);
                }
            }
            Ja::Music(up) => {
                let n = MUSIC.len();
                let at = MUSIC.iter().position(|m| m.name == j.music).unwrap_or(0);
                j.music = MUSIC[(at + if up { 1 } else { n - 1 }) % n].name.into();
                j.bpm = None;
            }
            Ja::Speed(up) => {
                let now = j.bpm.or(b.made.as_ref().filter(|m| m.of.music == j.music && m.of.seed == j.seed).map(|m| m.take.bpm)).unwrap_or(90.0);
                j.bpm = Some((now.round() + if up { 4.0 } else { -4.0 }).clamp(40.0, 240.0));
            }
            Ja::Key(up) => {
                // Between B and C is the one that suits the tune.
                let at = j.key.map_or(0, |k| k + 1);
                let to = (at + if up { 1 } else { 12 }) % 13;
                j.key = to.checked_sub(1);
            }
            Ja::Rounds(_) if !j.form.is_empty() => {
                return self.deck_says("This song has parts of its own. SOMETHING NEW goes back to tunes that go round");
            }
            Ja::Rounds(up) => j.rounds = if up { (j.rounds + 1).min(8) } else { j.rounds.saturating_sub(1).max(1) },
            Ja::New => {
                // Another piece, not this song once more.
                j.forget();
                j.seed =
                    decks_suno::random().map_or(j.seed.wrapping_add(1), |s| s.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b.into())));
            }
        }
        if self.band.jam == was {
            return;
        }
        self.band.undo.push(was);
        if self.band.undo.len() > 200 {
            self.band.undo.remove(0);
        }
        self.band_stays();
        if a == Ja::New {
            self.band.at = 0.0;
            return self.begin_band();
        }
        self.band_changed(runs);
    }

    /// A song that was written is what the band plays now. UNDO brings back what it had.
    pub fn take_song(&mut self, j: Jam, play: bool) {
        self.band.undo.push(std::mem::replace(&mut self.band.jam, j));
        (self.band.down, self.band.at) = (0, 0.0);
        self.band_stays();
        if play {
            self.begin_band();
        }
    }

    fn begin_band(&mut self) {
        if self.recorder.is_some() {
            return self.fault(Fault::deck("Recording. Press STOP first"));
        }
        if self.band.jam.band.iter().all(|m| m.quiet) {
            return self.fault(Fault::deck("Nobody plays yet. Press an instrument, or one of the bands that are ready"));
        }
        self.bench.finger = None;
        self.player.take_if(|p| p.deck != BAND);
        // Where it was paused, if there is anything left from there on.
        let m = self.band.made.as_ref().filter(|m| m.of == self.band.jam);
        let at = self.band.at;
        self.band.play = Some(if m.is_some_and(|m| at < m.long() - 1.0) { at } else { 0.0 });
        self.next_band();
    }

    /// The old one is heard until the band knows the new one from here on.
    fn band_changed(&mut self, runs: bool) {
        if !runs {
            return;
        }
        if self.band.jam.band.iter().all(|m| m.quiet) {
            (self.band.play, self.band.keep) = (None, false);
            self.player.take_if(|p| p.deck == BAND);
            return;
        }
        self.band.play = self.band_at().or(self.band.play);
        self.next_band();
    }

    pub fn band_name(&self) -> String {
        let b = &self.band;
        if !b.jam.title.is_empty() {
            return format!("Your new song: {}", b.jam.title);
        }
        let who = b.called().map_or_else(|| format!("Your band of {}", b.jam.band.len()), |i| BANDS[i].0.into());
        match b.made.as_ref().filter(|m| m.of == b.jam) {
            Some(m) => format!("{who}: {}", m.take.song.title),
            None => format!("{who}: {}", b.jam.music),
        }
    }

    pub fn band_next(&self) -> (usize, String) {
        let b = &self.band;
        if b.jam.band.is_empty() {
            return (1, "Press any instrument, as many as you like, also the same one twice. Or a whole band that is ready.".into());
        }
        if let (Some(at), Some(m)) = (self.plays_band(), &b.made) {
            let part = m.take.parts.iter().rev().find(|p| p.1 <= at).map_or("", |p| &p.0);
            return (3, format!("{part}. Put others in while they play, or press SOMETHING NEW. KEEP IT when you like it."));
        }
        if b.play.is_some() {
            return (3, "They tune up. It begins in a moment.".into());
        }
        (3, "Press PLAY. SOMETHING NEW gives the same band another piece, as often as you like.".into())
    }
}

pub fn about(app: &App, a: Ja) -> String {
    let b = &app.band;
    let name = |i: usize| b.jam.names().get(i).cloned().unwrap_or_default();
    match a {
        Ja::Family(i) => format!("Shows the instruments called {}.", FAMILIES[i.min(FAMILIES.len() - 1)].to_lowercase()),
        Ja::Join(i) => {
            let Some(w) = WHO.get(i) else { return String::new() };
            let n = b.jam.band.iter().filter(|m| m.who == w.name).count();
            let role = ROLES.iter().find(|r| r.0 == w.role).map_or("", |r| r.1).to_lowercase();
            let more = match n {
                0 => "Press it twice for two of them.".into(),
                n => format!("You have {n}. This is one more."),
            };
            format!("Somebody with this instrument joins your band, for {role}. {more} Real recordings, played from what people played.")
        }
        Ja::Call(i) => BANDS.get(i).map_or(String::new(), |b| {
            format!("{} people: {}. They take the place of who is there now, and UNDO brings those back.", b.2.len(), b.2.join(", ").to_lowercase())
        }),
        Ja::Role(i) => {
            let role = b.jam.band.get(i).map(|m| m.role).unwrap_or_default();
            let (name_, does) = ROLES.iter().find(|r| r.0 == role).map_or(("", ""), |r| (r.1, r.2));
            format!("{} is for {}: {does}. Press for something else.", name(i), name_.to_lowercase())
        }
        Ja::Quiet(i) => format!("{} is silent, or plays again. The others go on.", name(i)),
        Ja::Level(i, up) => format!("{} plays a little {}.", name(i), if up { "louder" } else { "softer" }),
        Ja::Off(i) => format!("{} goes home. UNDO brings them back.", name(i)),
        Ja::Music(_) => "What kind of music they play. The band stays the same.".into(),
        Ja::Speed(_) => "Faster or slower, in beats a minute. The pitch stays.".into(),
        Ja::Key(_) => "Which key it is in. ANY is what suits the piece.".into(),
        Ja::Rounds(_) => "How many times they go round. More is longer, and it builds up on the way.".into(),
        Ja::Play => "The whole band plays, a moment after you press it. You can change everything while it does. Space does the same.".into(),
        Ja::New => {
            "The same band plays something else, at once. As often as you like, until it is what you feel. UNDO goes back to the one before.".into()
        }
        Ja::Keep => "Saves this piece in the project and puts it in your player.".into(),
        Ja::Tracks => "Puts everybody on a track of their own, on ALL TRACKS: to sing or rap over them, mute them and mix them.".into(),
        Ja::Undo => "Takes back the last change: somebody who went home, or the piece before this one.".into(),
        Ja::Clear => "Everybody goes home, and you begin with an empty stage. UNDO brings them back.".into(),
    }
}

/// The names of the keys, with what suits the piece in front.
pub fn key_name(k: Option<u8>) -> &'static str {
    k.map_or("ANY", |k| KEYS[usize::from(k % 12)])
}
