//! BAND SOUND: every player of a song sounds as a certain band did on its records. It goes on the song in
//! the player, on THE BAND, or on all tracks, and is learned from the person's own records, here and offline.

use crate::app::{App, Event, Pick};
use crate::ear::{self, Said, Work};
use crate::sound::Player;
use decks_core::audio::{Clip, Frame, RATE};
use decks_core::likeness::{self, ALL, Done, Likeness, PARTS};
use decks_core::{Fault, Level, Origin, data_dir, files};
use decks_score::Kind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const LIKE: usize = 2012;
/// How long a stretch of each record is listened to, and of how many records at most.
const LISTEN: (f32, usize) = (20.0, 14);
pub const FROM: [&str; 3] = ["THE SONG IN THE PLAYER", "THE BAND", "ALL TRACKS"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Li {
    /// A line of the list.
    Row(usize),
    From(usize),
    Much,
    Play,
    /// Hear it with the band's sound, or as it was.
    With(bool),
    Keep,
    Learn,
    Stop,
}

type Parts = Vec<(String, Vec<Frame>)>;

pub enum LikeNews {
    /// The splitter, on the song or on the records of a band.
    Ear(Said),
    /// The players of the song, each by themselves.
    Parts(u64, Result<Parts, Fault>),
    Made(u64, Box<Made>),
    /// Stretches of a band's records, to be split.
    Records(Result<(String, Clip), Fault>),
    Learned(Result<Likeness, Fault>),
}

pub struct Made {
    bare: Arc<Clip>,
    clip: Arc<Clip>,
    pub done: Vec<Done>,
    band: String,
    much: f32,
}

#[derive(Default)]
pub struct Like {
    pub all: Vec<Likeness>,
    pub pick: usize,
    pub down: usize,
    pub much: Option<f32>,
    pub from: usize,
    pub bare: bool,
    pub work: Option<Work>,
    /// The name of the band whose records are being split.
    pub learning: Option<String>,
    /// Records are being read.
    pub reading: bool,
    /// Which song the parts are of, and how many times something else was asked for.
    of: Option<(usize, String)>,
    parts: Option<Arc<Parts>>,
    turn: u64,
    pub making: bool,
    pub made: Option<Made>,
    play: bool,
    keep: bool,
    pub at: f32,
    asked: bool,
}

impl Like {
    pub fn band(&self) -> Option<&Likeness> {
        self.all.get(self.pick)
    }

    pub fn much(&self) -> f32 {
        self.much.unwrap_or(0.8)
    }

    pub fn waits(&self) -> bool {
        self.play || self.keep
    }

    pub fn busy(&self) -> bool {
        self.work.is_some() || self.making || self.reading
    }

    pub fn keeps(&self) -> bool {
        self.keep
    }

    /// What is there is what was asked for.
    pub fn fits(&self) -> bool {
        self.made.as_ref().is_some_and(|m| self.band().is_some_and(|b| b.name == m.band) && (m.much - self.much()).abs() < 0.001)
    }

    pub fn long(&self) -> f32 {
        self.made.as_ref().map_or(0.0, |m| m.clip.seconds())
    }

    fn heard(&self) -> Option<Arc<Clip>> {
        self.made.as_ref().map(|m| if self.bare { m.bare.clone() } else { m.clip.clone() })
    }

    pub fn demo(&mut self) {
        self.asked = true;
        self.all = ["THE LOUD ONES", "THE SLOW ONES", "THREE FROM THE GARAGE"]
            .iter()
            .map(|n| Likeness {
                name: n.to_string(),
                about: "Big open drums in a tall room, and a guitar that barks.".into(),
                heard: 240.0,
                ..Default::default()
            })
            .collect();
        let of = |p: &str, before, after| Done { part: p.into(), before, after, gain: None, squeeze: 1.0, growl: 0.0 };
        let done = vec![of("drums", 11.2, 2.4), of("bass", 9.0, 2.8), of("guitar", 14.6, 3.1), of("vocals", 6.3, 2.2), of(ALL, 8.8, 1.9)];
        let clip = Arc::new(Clip { frames: vec![[0.0; 2]; RATE as usize * 30] });
        self.made = Some(Made { bare: clip.clone(), clip, done, band: "THE LOUD ONES".into(), much: self.much() });
    }
}

/// What a player is to the splitter, and so to a band sound.
pub fn part(name: &str, kind: Option<Kind>) -> &'static str {
    match kind {
        Some(Kind::Drums) => "drums",
        Some(Kind::Bass) => "bass",
        Some(Kind::Guitar) => "guitar",
        Some(Kind::Keys) => "piano",
        Some(Kind::Voice) => "vocals",
        Some(Kind::Other) => "other",
        None => {
            let n = name.to_lowercase();
            let table = [
                ("bass", "bass"),
                ("drum", "drums"),
                ("beat", "drums"),
                ("kick", "drums"),
                ("snare", "drums"),
                ("guitar", "guitar"),
                ("riff", "guitar"),
                ("voc", "vocals"),
                ("voice", "vocals"),
                ("rap", "vocals"),
                ("sing", "vocals"),
                ("piano", "piano"),
                ("organ", "piano"),
                ("key", "piano"),
            ];
            table.iter().find(|t| n.contains(t.0)).map_or("other", |t| t.1)
        }
    }
}

/// In words, how near a player is to the band's own now.
pub fn near(d: &Done) -> &'static str {
    match d.after {
        // Two songs of one band are about this far from each other.
        a if a < 5.0 => "AS NEAR AS THEIR OWN SONGS ARE",
        a if a < 8.0 => "CLOSE",
        _ => "STILL FAR OFF",
    }
}

fn split(folder: &Path) -> Result<Parts, Fault> {
    PARTS.iter().map(|p| Ok((p.to_string(), Clip::load(&folder.join(format!("{p}.wav")))?.frames))).collect()
}

/// The strongest stretch of every record in a folder, and in the folders in it.
fn records(folder: &Path) -> Result<Clip, Fault> {
    let mut all: Vec<PathBuf> = vec![];
    let mut open = vec![(folder.to_path_buf(), 0)];
    while let Some((d, deep)) = open.pop() {
        for e in std::fs::read_dir(&d).map_err(|e| Fault::deck(format!("{}: {e}", d.display())))?.flatten() {
            let p = e.path();
            if p.is_dir() && deep < 2 {
                open.push((p, deep + 1));
            } else if matches!(files::kind(&p), Some(files::Kind::Sound)) {
                all.push(p);
            }
        }
    }
    if all.is_empty() {
        return Err(Fault::deck("There are no records in that folder"));
    }
    all.sort();
    // Not only the first record, if there are many.
    let every = all.len().div_ceil(LISTEN.1);
    let mut out = Clip::default();
    let n = (LISTEN.0 * RATE as f32) as usize;
    for p in all.iter().step_by(every) {
        let Ok(c) = Clip::load(p) else { continue };
        let second = |i: usize| c.frames[i * RATE as usize..].iter().take(n).step_by(32).map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>();
        let last = c.frames.len().saturating_sub(n) / RATE as usize;
        let Some(at) = (0..=last).max_by(|a, b| second(*a).total_cmp(&second(*b))) else { continue };
        let at = at * RATE as usize;
        out.frames.extend_from_slice(&c.frames[at..(at + n).min(c.frames.len())]);
    }
    if out.seconds() < 10.0 {
        return Err(Fault::deck("None of the records in that folder can be read"));
    }
    Ok(out)
}

impl App {
    pub fn open_likes(&mut self) {
        if cfg!(test) || std::mem::replace(&mut self.like.asked, true) {
            return;
        }
        self.like.all = likeness::all();
        let last = self.prefs_band();
        self.like.pick = self.like.all.iter().position(|b| Some(&b.name) == last.as_ref()).unwrap_or(0);
    }

    fn prefs_band(&self) -> Option<String> {
        std::fs::read_to_string(data_dir().join("band-sound.txt")).ok().map(|t| t.trim().to_string())
    }

    pub fn plays_like(&self) -> bool {
        self.player.as_ref().is_some_and(|p| p.deck == LIKE)
    }

    pub fn like_name(&self) -> String {
        self.like.band().map_or(String::new(), |b| if self.like.bare { "As it was".into() } else { format!("Like {}", b.name) })
    }

    /// What it goes on, and its name. None: there is nothing there yet.
    pub fn like_source(&self) -> Option<String> {
        match self.like.from {
            0 => self.track.as_ref().map(|t| t.title.clone()),
            1 => self.band.jam.band.iter().any(|m| !m.quiet).then(|| self.band_name()),
            _ => (!self.tracks.table.tracks.is_empty()).then(|| "All your tracks".into()),
        }
    }

    /// Changes with what it goes on, so that nobody hears the song before.
    fn like_mark(&self) -> Option<(usize, String)> {
        let name = self.like_source()?;
        let mark = match self.like.from {
            0 => self.track.as_ref().map(|t| t.id.clone())?,
            1 => serde_json::to_string(&self.band.jam).ok()?,
            _ => serde_json::to_string(&self.tracks.table).ok()?,
        };
        Some((self.like.from, format!("{name} {mark}")))
    }

    /// Whatever is still missing for what was asked for.
    fn next_like(&mut self) {
        if !self.like.waits() || self.like.busy() {
            return;
        }
        let Some(mark) = self.like_mark() else {
            (self.like.play, self.like.keep) = (false, false);
            return self.fault(Fault::deck(format!("There is nothing in {} yet", FROM[self.like.from].to_lowercase())));
        };
        if self.like.of.as_ref() != Some(&mark) {
            (self.like.parts, self.like.made) = (None, None);
            self.like.of = Some(mark);
            self.like.turn += 1;
            return self.like_parts();
        }
        let Some(parts) = self.like.parts.clone() else { return self.like_parts() };
        if !self.like.fits() {
            let Some(band) = self.like.band().cloned() else {
                (self.like.play, self.like.keep) = (false, false);
                return;
            };
            self.like.making = true;
            let (much, turn, post) = (self.like.much(), self.like.turn, self.post.clone());
            std::thread::spawn(move || {
                let mut bare = Clip { frames: vec![[0.0; 2]; parts.iter().map(|p| p.1.len()).max().unwrap_or(0)] };
                for (_, x) in parts.iter() {
                    bare.lay(0, &Clip { frames: x.clone() });
                }
                let (clip, done) = band.band(Parts::clone(&parts), much, true);
                // As loud as each other, or the louder one always sounds better.
                if let Some((a, b)) = bare.loudness().zip(clip.loudness()) {
                    bare.louder(b - a);
                }
                post(Event::Like(LikeNews::Made(turn, Box::new(Made { bare: bare.into(), clip: clip.into(), done, band: band.name, much }))));
            });
            return;
        }
        if std::mem::take(&mut self.like.play) {
            self.play_like(self.like.at);
        }
        if std::mem::take(&mut self.like.keep)
            && let Err(f) = self.keep_like()
        {
            self.fault(f);
        }
    }

    fn play_like(&mut self, at: f32) {
        let Some(c) = self.like.heard() else { return };
        self.player = None;
        let at = if at < c.seconds() - 0.2 { (at * RATE as f32) as usize } else { 0 };
        match Player::over(LIKE, &c, at) {
            Ok(p) => self.player = Some(p),
            Err(f) => self.fault(f),
        }
    }

    fn like_parts(&mut self) {
        let (turn, post) = (self.like.turn, self.post.clone());
        match self.like.from {
            0 => {
                let Some(t) = &self.track else { return };
                let order = ear::Order {
                    clip: Clip::clone(&t.clip),
                    title: t.title.clone(),
                    parts: self.project.as_ref().map_or_else(|| data_dir().join("split"), |p| p.root.join("parts")),
                    split: true,
                };
                self.like.work = Some(ear::start(order, move |s| post(Event::Like(LikeNews::Ear(s)))));
            }
            1 => {
                self.like.making = true;
                let j = self.band.jam.clone();
                std::thread::spawn(move || post(Event::Like(LikeNews::Parts(turn, crate::jam::parts(&j)))));
            }
            _ => {
                self.like.making = true;
                let mix = self.tracks.mix();
                let who: Vec<&'static str> = self.tracks.table.tracks.iter().map(|t| part(&t.name, t.kind)).collect();
                std::thread::spawn(move || {
                    let mut all: Parts = vec![];
                    let r = mix.each(|t, c| {
                        all.push((who.get(t).copied().unwrap_or("other").into(), c.frames));
                        Ok(())
                    });
                    let r = r.and_then(|_| if all.is_empty() { Err(Fault::deck("Nothing is heard on any track")) } else { Ok(all) });
                    post(Event::Like(LikeNews::Parts(turn, r)));
                });
            }
        }
    }

    fn keep_like(&mut self) -> Result<(), Fault> {
        let Some(m) = &self.like.made else { return Ok(()) };
        let root = self.project.as_ref().map(|p| p.root.join("takes")).ok_or_else(|| Fault::deck("Open a project first"))?;
        std::fs::create_dir_all(&root).map_err(|e| Fault::deck(format!("{}: {e}", root.display())))?;
        let name = format!("{}, like {}", self.like_source().unwrap_or_default(), m.band.to_lowercase());
        let path = files::free(&root, &files::safe_name(&name), ".wav");
        let title = path.file_stem().map_or(name, |n| n.to_string_lossy().into_owned());
        let clip = Clip::clone(&m.clip);
        clip.save(&path)?;
        self.made(&path, title, clip);
        Ok(())
    }

    /// A folder of records was picked: listen to the strongest stretch of each.
    pub fn learn_band(&mut self, folder: PathBuf) {
        if self.like.busy() {
            return self.deck_says("One thing at a time: it is still listening to something else");
        }
        self.like.reading = true;
        let name = folder.file_name().map_or("A BAND".into(), |n| n.to_string_lossy().to_uppercase());
        let post = self.post.clone();
        std::thread::spawn(move || {
            let r = records(&folder).map(|c| (name, c));
            crate::records::heard(&folder);
            post(Event::Like(LikeNews::Records(r)));
        });
    }

    pub fn like_news(&mut self, n: LikeNews) {
        let l = &mut self.like;
        match n {
            LikeNews::Ear(Said::Step(s, d)) => {
                if let Some(w) = &mut l.work {
                    (w.step, w.done) = (s, d);
                }
                return;
            }
            LikeNews::Ear(Said::Done(r)) => {
                l.work = None;
                let (turn, post) = (l.turn, self.post.clone());
                let learning = l.learning.take();
                match r {
                    Err(f) => {
                        (l.play, l.keep) = (false, false);
                        return self.fault(f);
                    }
                    Ok((folder, _)) => {
                        l.making = true;
                        std::thread::spawn(move || {
                            post(Event::Like(match learning {
                                Some(name) => LikeNews::Learned(Likeness::learn(&name, &[folder])),
                                None => LikeNews::Parts(turn, split(&folder)),
                            }));
                        });
                        return;
                    }
                }
            }
            LikeNews::Parts(turn, r) => {
                l.making = false;
                match r {
                    _ if turn != l.turn => {}
                    Ok(p) => l.parts = Some(p.into()),
                    Err(f) => {
                        (l.play, l.keep, l.of) = (false, false, None);
                        self.fault(f);
                    }
                }
            }
            LikeNews::Made(turn, m) => {
                l.making = false;
                if turn == l.turn {
                    l.made = Some(*m);
                    self.like_swap();
                }
            }
            LikeNews::Records(r) => {
                l.reading = false;
                match r {
                    Err(f) => return self.fault(f),
                    Ok((name, clip)) => {
                        let post = self.post.clone();
                        let order =
                            ear::Order { clip, title: format!("{name} records"), parts: data_dir().join("band-sounds").join("heard"), split: true };
                        self.like.work = Some(ear::start(order, move |s| post(Event::Like(LikeNews::Ear(s)))));
                        self.like.learning = Some(name);
                        return;
                    }
                }
            }
            LikeNews::Learned(r) => {
                l.making = false;
                let saved = r.and_then(|b| b.save(&likeness::folder().join(format!("{}.json", files::safe_name(&b.name)))).map(|()| b));
                match saved {
                    Err(f) => return self.fault(f),
                    Ok(b) => {
                        l.all = likeness::all();
                        l.pick = l.all.iter().position(|o| o.name == b.name).unwrap_or(0);
                        self.say(Origin::Deck, Level::Good, format!("{} is learned. Press PLAY to hear your song like that", b.name));
                    }
                }
            }
        }
        self.next_like();
    }

    /// Something else is heard from here on, at the same place in the song.
    fn like_swap(&mut self) {
        let Some(c) = self.like.heard().filter(|_| self.plays_like()) else { return };
        if !self.player.as_mut().is_some_and(|p| p.swap(&c)) {
            let at = self.player.as_ref().map_or(0.0, |p| p.at() as f32 / RATE as f32);
            self.play_like(at);
        }
    }

    pub fn set_like(&mut self, turn: f32) {
        self.like.much = Some((turn.clamp(0.0, 1.0) * 20.0).round() / 20.0);
    }

    /// The hand let go of it, so it is worked out again while the music goes on.
    pub fn like_stays(&mut self) {
        if self.plays_like() && !self.like.fits() {
            self.like.at = self.player.as_ref().map_or(0.0, |p| p.at() as f32 / RATE as f32);
            // It goes on playing until the new one is there.
            self.like_again();
        }
    }

    fn like_again(&mut self) {
        if self.like.busy() || self.like.parts.is_none() || self.like.of != self.like_mark() {
            return;
        }
        let was = std::mem::replace(&mut self.like.keep, true);
        self.next_like();
        self.like.keep = was;
    }

    pub fn like_act(&mut self, a: Li) {
        match a {
            Li::Row(i) => {
                let i = self.like.down + i;
                if i >= self.like.all.len() {
                    return;
                }
                self.like.pick = i;
                self.like.bare = false;
                if !cfg!(test) {
                    let _ = decks_core::write_file(&data_dir().join("band-sound.txt"), self.like.all[i].name.as_bytes(), false);
                }
                self.like_stays();
            }
            Li::From(i) => {
                self.player.take_if(|p| p.deck == LIKE);
                (self.like.from, self.like.at) = (i.min(FROM.len() - 1), 0.0);
            }
            Li::Much => {}
            Li::Play => {
                if self.plays_like() || self.like.play {
                    self.like.at = self.player.as_ref().filter(|p| p.deck == LIKE).map_or(self.like.at, |p| p.at() as f32 / RATE as f32);
                    self.like.play = false;
                    self.player.take_if(|p| p.deck == LIKE);
                    return;
                }
                if self.like.all.is_empty() {
                    return self.deck_says("There is no band to sound like yet. Press LEARN A BAND and give it a folder of their records");
                }
                self.like.play = true;
                self.next_like();
            }
            Li::With(on) => {
                self.like.bare = !on;
                self.like_swap();
            }
            Li::Keep => {
                self.like.keep = !self.like.all.is_empty();
                self.next_like();
            }
            Li::Learn => self.pick(Pick::Band),
            Li::Stop => {
                let l = &mut self.like;
                (l.work, l.learning, l.play, l.keep, l.of) = (None, None, false, false, None);
                self.deck_says("Stopped");
            }
        }
    }

    pub fn like_next(&self) -> (usize, String) {
        let l = &self.like;
        let say = |n, t: &str| (n, t.to_string());
        if let Some(n) = &l.learning {
            return (1, format!("Listening to {n}. It takes a few minutes, and you can do something else meanwhile."));
        }
        if l.reading {
            return say(1, "Looking for the strongest stretch of each record.");
        }
        if l.all.is_empty() {
            return say(1, "Press LEARN A BAND and pick a folder with their records. It is done here, and nothing leaves this computer.");
        }
        if l.work.is_some() {
            return say(2, "The song is taken apart first, so that every player gets their own sound. The next time it is at once.");
        }
        if l.making {
            return say(3, "Putting the band's sound on every player.");
        }
        match self.like_source() {
            None => (2, format!("There is nothing in {} yet. Pick another, or make something first.", FROM[l.from].to_lowercase())),
            Some(_) if self.plays_like() => say(3, "Now press AS IT WAS and WITH THE BAND'S SOUND while it plays, and hear what it does."),
            Some(n) => (3, format!("Press PLAY to hear \"{n}\" like that.")),
        }
    }
}

pub fn about(app: &App, a: Li) -> String {
    match a {
        Li::Row(i) => app.like.all.get(app.like.down + i).map_or(String::new(), |b| {
            format!("{} {}", b.about, if b.heard > 0.0 { format!("Measured on {:.0} minutes of your own records.", (b.heard / 60.0).max(1.0)) } else { String::new() })
        }),
        Li::From(0) => "The song that is in the player at the bottom. It is taken apart first, which takes a few minutes the first time.".into(),
        Li::From(1) => "What THE BAND plays now. Everybody there has a track already, so it is quick.".into(),
        Li::From(_) => "What is on ALL TRACKS and in the MIXER, each track as what it is: drums as drums, a bass as a bass.".into(),
        Li::Much => "Drag it. To the left it stays as it was, and to the right it sounds as much like the band as it can. Double-click puts it back.".into(),
        Li::Play => "Plays it with the band's sound, or stops it.".into(),
        Li::With(true) => "With the band's sound. You can change over while it plays.".into(),
        Li::With(false) => "The same song as it was, as loud, to compare.".into(),
        Li::Keep => "Saves it as a song of its own, in your player. The one you had stays as it is.".into(),
        Li::Learn => "Pick a folder with a band's records, and the desk measures how they sound: the drums, the bass, the guitars and the voice. It keeps only numbers, and nothing leaves this computer.".into(),
        Li::Stop => "Stops listening.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_track_is_known_by_its_kind_or_its_name() {
        assert_eq!(part("Whatever", Some(Kind::Keys)), "piano");
        assert_eq!(["Upright bass", "My guitar", "Vocals 2", "Harp"].map(|n| part(n, None)), ["bass", "guitar", "vocals", "other"]);
    }
}
