//! LEVELS: how loud each side and each player of the song in the player is, while it plays. The sides work
//! at once. For the players the song is taken apart first, once, here on this computer.

use crate::app::{App, Event};
use crate::ear::{self, Said, Work};
use crate::pages::Page;
use decks_core::audio::{Clip, Frame};
use decks_core::likeness::PARTS;
use decks_core::{Fault, files};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Left and right, and then the players in the order of `PARTS`.
pub const SIDES: usize = 2;
pub const ALL: usize = SIDES + PARTS.len();

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lv {
    /// Here from any page, and back.
    Open,
    Fader(usize),
    Off(usize),
    /// Everything as it was made.
    Plain,
    Split,
    Keep,
}

pub enum LevelNews {
    Ear(u64, Said),
    Parts(u64, Result<Vec<Vec<Frame>>, Fault>),
    Mixed(u64, Clip),
    Kept(Result<(PathBuf, String, Clip), Fault>),
}

pub struct Levels {
    /// The song this is about, and how it was before anything was changed.
    pub of: Option<String>,
    bare: Option<Arc<Clip>>,
    pub parts: Option<Arc<Vec<Vec<Frame>>>>,
    pub at: [f32; ALL],
    pub off: [bool; ALL],
    pub work: Option<Work>,
    /// The players are being read, or mixed.
    pub making: bool,
    pub keeping: bool,
    /// A fader moved while it was being mixed.
    again: bool,
    turn: u64,
    pub back: Option<Page>,
}

impl Default for Levels {
    fn default() -> Levels {
        Levels {
            of: None,
            bare: None,
            parts: None,
            at: [1.0; ALL],
            off: [false; ALL],
            work: None,
            making: false,
            keeping: false,
            again: false,
            turn: 0,
            back: None,
        }
    }
}

impl Levels {
    /// From nothing to 1 for a side, which can't be louder than full, and to 2 for a player.
    pub fn most(i: usize) -> f32 {
        if i < SIDES { 1.0 } else { 2.0 }
    }

    pub fn name(i: usize) -> &'static str {
        ["LEFT SIDE", "RIGHT SIDE", "DRUMS", "BASS", "GUITAR", "PIANO + KEYS", "VOICE", "EVERYTHING ELSE"]
            .get(match PARTS.get(i.wrapping_sub(SIDES)) {
                None => i,
                Some(&"drums") => 2,
                Some(&"bass") => 3,
                Some(&"guitar") => 4,
                Some(&"piano") => 5,
                Some(&"vocals") => 6,
                Some(_) => 7,
            })
            .copied()
            .unwrap_or("")
    }

    pub fn gain(&self, i: usize) -> f32 {
        if self.off[i] { 0.0 } else { self.at[i] }
    }

    fn players(&self) -> Vec<f32> {
        (SIDES..ALL).map(|i| self.gain(i)).collect()
    }

    pub fn plain(&self) -> bool {
        (0..ALL).all(|i| self.gain(i) == 1.0)
    }

    pub fn demo(&mut self) {
        self.of = Some("demo".into());
        self.parts = Some(Arc::new(vec![vec![]; PARTS.len()]));
        self.at[3] = 1.3;
        self.off[6] = true;
    }
}

/// The song, and each player as much louder or softer as their fader says. What belongs to no player stays,
/// so with every fader in the middle it is exactly the song.
fn mix(bare: &[Frame], parts: &[Vec<Frame>], gains: &[f32]) -> Clip {
    let mut x = bare.to_vec();
    for (p, g) in parts.iter().zip(gains).filter(|(_, g)| **g != 1.0) {
        x.iter_mut().zip(p).for_each(|(a, b)| *a = [a[0] + b[0] * (g - 1.0), a[1] + b[1] * (g - 1.0)]);
    }
    let top = x.iter().flatten().fold(0f32, |a, s| a.max(s.abs()));
    if top > 1.0 {
        x.iter_mut().flatten().for_each(|s| *s /= top);
    }
    Clip { frames: x }
}

fn read(folder: &Path) -> Result<Vec<Vec<Frame>>, Fault> {
    PARTS.iter().map(|p| Ok(Clip::load(&folder.join(format!("{p}.wav")))?.frames)).collect()
}

impl App {
    /// Another song is in the player: nothing that was set belongs to it, but the sides stay.
    pub fn tick_levels(&mut self) {
        let now = self.track.as_ref().map(|t| &t.id);
        if self.levels.of.as_ref() == now || self.levels.of.as_deref() == Some("demo") {
            return;
        }
        let (of, was) = (now.cloned(), std::mem::take(&mut self.levels));
        let l = &mut self.levels;
        (l.of, l.turn, l.back, l.keeping) = (of, was.turn + 1, was.back, was.keeping);
        l.at[..SIDES].copy_from_slice(&was.at[..SIDES]);
        l.off[..SIDES].copy_from_slice(&was.off[..SIDES]);
    }

    pub fn levels_act(&mut self, a: Lv) {
        self.tick_levels();
        match a {
            Lv::Open => {
                if self.page == Page::Levels {
                    let back = self.levels.back.take().unwrap_or(Page::Start);
                    return self.turn(back);
                }
                self.levels.back = Some(self.page);
                self.turn(Page::Levels);
            }
            Lv::Fader(_) => {}
            Lv::Off(i) => {
                if i < SIDES || self.levels.parts.is_some() {
                    self.levels.off[i] = !self.levels.off[i];
                    self.level_moved(i);
                }
            }
            Lv::Plain => {
                (self.levels.at, self.levels.off) = ([1.0; ALL], [false; ALL]);
                self.level_moved(0);
                self.level_moved(SIDES);
            }
            Lv::Split => {
                if self.levels.parts.is_some() {
                    return;
                }
                if self.levels.work.take().is_some() {
                    self.levels.turn += 1;
                    return self.deck_says("Stopped");
                }
                let Some(t) = &self.track else { return self.deck_says("Nothing is in the player yet") };
                let order = ear::Order {
                    clip: Clip::clone(&t.clip),
                    title: t.title.clone(),
                    parts: self.project.as_ref().map_or_else(|| decks_core::data_dir().join("split"), |p| p.root.join("parts")),
                    split: true,
                };
                self.levels.bare = Some(t.clip.clone());
                let (turn, post) = (self.levels.turn, self.post.clone());
                self.levels.work = Some(ear::start(order, move |s| post(Event::Levels(LevelNews::Ear(turn, s)))));
            }
            Lv::Keep => self.keep_levels(),
        }
    }

    /// `to` goes from 0 to 1 along the fader.
    pub fn set_fader(&mut self, i: usize, to: f32) {
        self.tick_levels();
        if i >= ALL || i >= SIDES && self.levels.parts.is_none() {
            return;
        }
        let to = (to.clamp(0.0, 1.0) * 40.0).round() / 40.0 * Levels::most(i);
        if self.levels.at[i] == to && !self.levels.off[i] {
            return;
        }
        (self.levels.at[i], self.levels.off[i]) = (to, false);
        self.level_moved(i);
    }

    fn level_moved(&mut self, i: usize) {
        if i < SIDES {
            return crate::sound::set_sides([self.levels.gain(0), self.levels.gain(1)]);
        }
        let (Some(parts), Some(bare)) = (self.levels.parts.clone(), self.levels.bare.clone()) else { return };
        if self.levels.making {
            self.levels.again = true;
            return;
        }
        (self.levels.making, self.levels.again) = (true, false);
        let (gains, turn, post) = (self.levels.players(), self.levels.turn, self.post.clone());
        std::thread::spawn(move || post(Event::Levels(LevelNews::Mixed(turn, mix(&bare.frames, &parts, &gains)))));
    }

    fn keep_levels(&mut self) {
        let Some(t) = &self.track else { return self.deck_says("Nothing is in the player yet") };
        if self.levels.keeping {
            return;
        }
        let Some(p) = &self.project else { return self.fault(Fault::deck("Open a project first")) };
        let (bare, parts) = (self.levels.bare.clone().unwrap_or_else(|| t.clip.clone()), self.levels.parts.clone());
        let (gains, sides) = (self.levels.players(), [self.levels.gain(0), self.levels.gain(1)]);
        let (root, title, post) = (p.root.join("takes"), format!("{}, my levels", t.title), self.post.clone());
        self.levels.keeping = true;
        std::thread::spawn(move || {
            let make = || {
                let mut c = mix(&bare.frames, parts.as_deref().map_or(&[], |p| p), &gains);
                c.frames.iter_mut().for_each(|f| *f = [f[0] * sides[0], f[1] * sides[1]]);
                std::fs::create_dir_all(&root).map_err(|e| Fault::deck(format!("{}: {e}", root.display())))?;
                let path = files::free(&root, &files::safe_name(&title), ".wav");
                c.save(&path)?;
                Ok((path, title, c))
            };
            post(Event::Levels(LevelNews::Kept(make())));
        });
    }

    pub fn level_news(&mut self, n: LevelNews) {
        match n {
            LevelNews::Ear(turn, _) | LevelNews::Parts(turn, _) | LevelNews::Mixed(turn, _) if turn != self.levels.turn => {}
            LevelNews::Ear(_, Said::Step(s, d)) => {
                if let Some(w) = &mut self.levels.work {
                    (w.step, w.done) = (s, d);
                }
            }
            LevelNews::Ear(turn, Said::Done(r)) => {
                self.levels.work = None;
                match r {
                    Err(f) => self.fault(f),
                    Ok((folder, _)) => {
                        self.levels.making = true;
                        let post = self.post.clone();
                        std::thread::spawn(move || post(Event::Levels(LevelNews::Parts(turn, read(&folder)))));
                    }
                }
            }
            LevelNews::Parts(_, r) => {
                self.levels.making = false;
                match r {
                    Err(f) => self.fault(f),
                    Ok(p) => {
                        self.levels.parts = Some(p.into());
                        self.deck_says("Every player has their own fader now");
                    }
                }
            }
            LevelNews::Mixed(_, clip) => {
                self.levels.making = false;
                let clip = Arc::new(clip);
                let Some(t) = &mut self.track else { return };
                t.clip = clip.clone();
                if let Some(p) = self.player.as_mut().filter(|p| p.deck == 2)
                    && !p.swap(&clip)
                {
                    let at = p.at();
                    self.play_track(at);
                }
                if std::mem::take(&mut self.levels.again) {
                    self.level_moved(SIDES);
                }
            }
            LevelNews::Kept(r) => {
                self.levels.keeping = false;
                match r {
                    Ok((path, title, clip)) => self.made(&path, title, clip),
                    Err(f) => self.fault(f),
                }
            }
        }
    }

    pub fn levels_next(&self) -> (usize, String) {
        let l = &self.levels;
        if self.track.is_none() {
            return (0, "Play a song first. Its levels are here while it plays.".into());
        }
        match (&l.work, &l.parts) {
            (Some(_), _) => (1, "It is being taken apart. The music goes on meanwhile.".into()),
            (_, None) => (1, "Drag a side to make it softer. For the drums, the bass and the others, press TAKE IT APART.".into()),
            _ if l.plain() => (1, "Drag any fader while it plays. The middle is as it was made.".into()),
            _ => (2, "SAVE IT when you like it. The song you have stays as it is.".into()),
        }
    }
}

pub fn about(app: &App, a: Lv) -> String {
    match a {
        Lv::Open if app.page == Page::Levels => "Back to the page you came from.".into(),
        Lv::Open => "How loud each side is, and each player: drums, bass, guitar, keys and voice. While it plays.".into(),
        Lv::Fader(i) if i < SIDES => format!("How loud the {} is. Drag it. Double-click for full.", Levels::name(i).to_lowercase()),
        Lv::Fader(i) => {
            format!("How loud this is in the song: {}. Drag it. The middle is as it was made, and a double-click goes back there.", Levels::name(i).to_lowercase())
        }
        Lv::Off(i) => format!("Silences this, or brings it back: {}.", Levels::name(i).to_lowercase()),
        Lv::Plain => "Every fader back to how the song was made.".into(),
        Lv::Split if app.levels.work.is_some() => "Stops taking it apart.".into(),
        Lv::Split => "Takes the song in the player apart into drums, bass, guitar, keys, voice and the rest, so each gets a fader. On this computer, and free. It can take longer than the song lasts, and only the first time.".into(),
        Lv::Keep => "Saves the song with these levels as a new file, and puts it in your player.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_is_exactly_the_song() {
        let bare = vec![[0.5, -0.25]; 100];
        let parts = vec![vec![[0.3, 0.1]; 100], vec![[0.1, -0.3]; 90]];
        assert_eq!(mix(&bare, &parts, &[1.0, 1.0]).frames, bare);
        let quiet = mix(&bare, &parts, &[0.0, 1.0]).frames;
        assert!((quiet[5][0] - 0.2).abs() < 1e-6 && (quiet[5][1] + 0.35).abs() < 1e-6);
        // never cut off, however loud
        assert!(mix(&bare, &parts, &[2.0, 2.0]).frames.iter().flatten().all(|s| s.abs() <= 1.0));
        assert!(mix(&[[0.9, 0.9]; 4], &[vec![[0.9, 0.9]; 4]], &[2.0]).frames.iter().flatten().all(|s| s.abs() <= 1.0));
    }

    #[test]
    fn every_fader_has_a_name_of_its_own() {
        let mut all: Vec<&str> = (0..ALL).map(Levels::name).collect();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), ALL);
        assert!(!all.contains(&""));
    }
}
