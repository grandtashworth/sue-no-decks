//! The players, one at a time: hear each version beside a real one, and say whether it is right.

use crate::app::{App, Event};
use crate::editor::Editor;
use crate::sound::Player;
use decks_core::audio::Clip;
use decks_core::cast::{self, Member, Said, State};
use decks_core::{Fault, Level, Origin};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

/// The player's number while a version is heard.
pub const HEARD: usize = 2002;

pub const WHY: [&str; 10] = [
    "LIKE A KEYBOARD",
    "NO FEELING",
    "TOO STIFF",
    "TOO THIN",
    "TOO SHARP",
    "TOO DULL",
    "SHAKES TOO MUCH",
    "NOTES CUT OFF",
    "WRONG NOTES",
    "WRONG INSTRUMENT",
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cast {
    Who(usize),
    Tune(usize),
    /// A row of the list: 0 is the real one, then the versions, newest first.
    Hear(usize),
    Play,
    Why(usize),
    No,
    Yes,
    /// Work on somebody again who was approved.
    Open,
}

#[derive(Default)]
pub struct Casting {
    pub all: Vec<Member>,
    pub who: usize,
    pub tune: usize,
    pub row: usize,
    pub why: [bool; WHY.len()],
    pub words: Editor,
    root: PathBuf,
    /// What was read already, so going from one version to another is heard at once.
    heard: HashMap<PathBuf, Arc<Clip>>,
    pub wanted: Option<PathBuf>,
}

impl Casting {
    pub fn who(&self) -> Option<&Member> {
        self.all.get(self.who)
    }

    /// The tunes of the newest version, and what else only the real one plays.
    pub fn tunes(&self) -> Vec<String> {
        let Some(m) = self.who() else { return vec![] };
        let mut l: Vec<String> = m.versions.first().map_or(vec![], |v| v.tunes.iter().map(|t| t.0.clone()).collect());
        if l.is_empty() {
            l = m.real.iter().map(|t| t.0.clone()).collect();
        }
        l
    }

    /// The file behind a row. A real one that doesn't play this tune plays what it has.
    pub fn file(&self, row: usize) -> Option<&PathBuf> {
        let m = self.who()?;
        let name = self.tunes().get(self.tune).cloned().unwrap_or_default();
        let from = if row == 0 { &m.real } else { &m.versions.get(row - 1)?.tunes };
        from.iter().find(|t| t.0 == name).or_else(|| if row == 0 { from.get(self.tune).or_else(|| from.first()) } else { None }).map(|t| &t.1)
    }

    /// The version that is judged: the one picked, or the newest.
    pub fn judged(&self) -> Option<usize> {
        self.who()?.versions.get(self.row.saturating_sub(1)).map(|v| v.number)
    }

    pub fn demo(&mut self) {
        self.all = cast::load(&PathBuf::from("/nonexistent"));
        let tunes = |n: &str| ["SLOW TUNE", "MARCH", "LOUD AND HIGH"].map(|t| (t.to_string(), PathBuf::from(format!("/{n}/{t}.wav")))).to_vec();
        let v = |number: usize, changed: &str| cast::Version { number, changed: changed.into(), tunes: tunes(&number.to_string()) };
        let m = &mut self.all[0];
        m.real = tunes("real");
        m.versions = vec![
            v(3, "The breath leads now: louder is brighter, and high notes are reached for."),
            v(2, "The tongue is softer."),
            v(1, "The first try."),
        ];
        m.said = vec![
            Said { version: 1, why: vec!["LIKE A KEYBOARD".into(), "NO FEELING".into()], ..Default::default() },
            Said { version: 2, why: vec!["TOO STIFF".into()], words: "nearly".into(), ..Default::default() },
        ];
        self.row = 1;
    }
}

impl App {
    pub fn open_cast(&mut self) {
        if self.casting.root.as_os_str().is_empty() {
            self.casting.root = cast::folder();
        }
        self.casting.all = cast::load(&self.casting.root);
        // Whoever has something to hear comes first, then whoever isn't finished.
        let at = |s: State| self.casting.all.iter().position(|m| m.state() == s);
        self.casting.who = at(State::Listen).or_else(|| at(State::Again)).or_else(|| at(State::Waiting)).unwrap_or(0);
        self.casting.row = 1;
    }

    /// New versions show up by themselves.
    pub fn look_cast(&mut self) {
        if self.page != crate::pages::Page::Players || self.casting.root.as_os_str().is_empty() {
            return;
        }
        let now = cast::load(&self.casting.root);
        if now != self.casting.all {
            let new = now
                .iter()
                .find(|m| m.state() == State::Listen && self.casting.all.iter().all(|o| o.name != m.name || o.versions.len() < m.versions.len()));
            if let Some(m) = new {
                let text = format!("Version {} of {} is here. Listen to it", m.versions[0].number, m.name);
                self.say(Origin::Deck, Level::Good, text);
            }
            self.casting.all = now;
        }
    }

    pub fn cast(&mut self, a: Cast) {
        let c = &mut self.casting;
        match a {
            Cast::Who(i) if i < c.all.len() => {
                (c.who, c.tune, c.row, c.why) = (i, 0, 1, Default::default());
                c.words = Editor::page("");
                c.heard.clear();
                self.player.take_if(|p| p.deck == HEARD);
            }
            Cast::Tune(i) => {
                c.tune = i;
                c.heard.clear();
                if self.player.take_if(|p| p.deck == HEARD).is_some() {
                    self.hear_row(self.casting.row, 0);
                }
            }
            Cast::Hear(row) => {
                // The same place in the tune, so one can go to and fro between two of them.
                let at = self.player.as_ref().filter(|p| p.deck == HEARD).map(Player::at);
                if at.is_some() && c.row == row {
                    self.player = None;
                    return;
                }
                c.row = row;
                self.hear_row(row, at.unwrap_or(0));
            }
            Cast::Play => {
                if self.player.take_if(|p| p.deck == HEARD).is_none() {
                    self.hear_row(self.casting.row, 0);
                }
            }
            Cast::Why(i) => c.why[i] = !c.why[i],
            Cast::Yes | Cast::No => self.judge(a == Cast::Yes),
            Cast::Open => {
                let Some(m) = c.all.get_mut(c.who) else { return };
                let said = Said { version: m.approved().unwrap_or(0), words: "Opened again".into(), ..Default::default() };
                let (name, done) = (m.name.clone(), m.say(said));
                match done {
                    Ok(()) => self.say(Origin::Deck, Level::Good, format!("{name} is open again. Say what should be different")),
                    Err(f) => self.fault(f),
                }
            }
            Cast::Who(_) => {}
        }
    }

    fn judge(&mut self, yes: bool) {
        let c = &mut self.casting;
        let (Some(version), Some(m)) = (c.judged(), c.all.get_mut(c.who)) else {
            return self.fault(Fault::deck("There is no version to judge yet"));
        };
        let why: Vec<String> = WHY.iter().zip(c.why).filter(|(_, on)| *on).map(|(w, _)| (*w).into()).collect();
        let words = c.words.text.trim().to_string();
        if !yes && why.is_empty() && words.is_empty() {
            return self.fault(Fault::deck("Press what is wrong with it, or type it. Then press NOT YET"));
        }
        let name = m.name.clone();
        if let Err(f) = m.say(Said { version, yes, why, words }) {
            return self.fault(f);
        }
        c.why = Default::default();
        c.words = Editor::page("");
        if yes {
            let next = c.all.iter().position(|m| m.state() != State::Approved);
            let then = next.map_or("Everybody is approved".into(), |i| format!("Next is {}", c.all[i].name));
            self.say(Origin::Deck, Level::Good, format!("{name} is approved as version {version} and stays like that. {then}"));
            if let Some(i) = next {
                self.cast(Cast::Who(i));
            }
        } else {
            self.say(
                Origin::Deck,
                Level::Good,
                format!("Written down. Tell Claude \"{} is judged\" and the next version comes here", name.to_lowercase()),
            );
        }
    }

    fn hear_row(&mut self, row: usize, at: usize) {
        if self.recorder.is_some() {
            return self.fault(Fault::deck("Recording. Press STOP REC first"));
        }
        let Some(file) = self.casting.file(row).cloned() else {
            return self.fault(Fault::deck("There is nothing to hear here yet"));
        };
        self.player = None;
        if let Some(clip) = self.casting.heard.get(&file).cloned() {
            let end = clip.frames.len();
            match Player::start(HEARD, &clip, if at < end { at } else { 0 }, end) {
                Ok(p) => self.player = Some(p),
                Err(f) => self.fault(f),
            }
            return;
        }
        self.casting.wanted = Some(file.clone());
        let post = self.post.clone();
        std::thread::spawn(move || {
            let clip = Clip::load(&file);
            post(Event::Cast(file, at, clip));
        });
    }

    pub fn cast_news(&mut self, file: PathBuf, at: usize, clip: Result<Clip, Fault>) {
        match clip {
            Err(f) => self.fault(f),
            Ok(c) => {
                self.casting.heard.insert(file.clone(), Arc::new(c));
                if self.casting.wanted.take_if(|w| *w == file).is_some() && self.casting.file(self.casting.row) == Some(&file) {
                    self.hear_row(self.casting.row, at);
                }
            }
        }
    }

    /// For Claude: who is approved, and what was said about the others.
    pub fn cast_status(&self) -> Value {
        let all = cast::load(&if self.casting.root.as_os_str().is_empty() { cast::folder() } else { self.casting.root.clone() });
        let one =
            |m: &Member| json!({ "name": m.name, "state": format!("{:?}", m.state()).to_lowercase(), "versions": m.versions.len(), "said": m.said });
        all.iter().map(one).collect()
    }

    pub fn cast_next(&self) -> (usize, String) {
        let c = &self.casting;
        let Some(m) = c.who() else { return (0, "Nobody is here yet.".into()) };
        let hears = self.player.as_ref().is_some_and(|p| p.deck == HEARD);
        match m.state() {
            State::Waiting => (0, format!("{} has nothing to hear yet. One player at a time: first the one before.", m.name)),
            State::Approved => (0, format!("{} is approved and stays like this. Pick the next one on the left.", m.name)),
            State::Again => {
                (0, "You sent this one back. Tell Claude, on the page CLAUDE, that it is judged. The next version then comes here.".into())
            }
            State::Listen if hears => (3, "Go to and fro between this and the real one. Then say on the right what you think.".into()),
            State::Listen => (2, format!("Press VERSION {} and listen.", m.versions[0].number)),
        }
    }
}

pub fn about(app: &App, a: Cast) -> String {
    let c = &app.casting;
    match a {
        Cast::Who(i) => c.all.get(i).map_or(String::new(), |m| format!("{} {}", m.about, "Press to hear every version and say what you think.")),
        Cast::Tune(_) => "The same tune in every version, so only the player is different.".into(),
        Cast::Hear(0) => "A real one, recorded. Going from here to a version carries on at the same place.".into(),
        Cast::Hear(_) => "Plays this version. Press another while it plays, and it carries on at the same place. Press again to stop.".into(),
        Cast::Play => "Plays or stops what is picked.".into(),
        Cast::Why(_) => "What is wrong with it. Press as many as you like.".into(),
        Cast::No => {
            "Sends this version back with what you pressed and typed. Then tell Claude: it reads what you wrote and makes the next one.".into()
        }
        Cast::Yes => "This is how it stays: nobody changes this player after this, unless you open it again.".into(),
        Cast::Open => "Takes the approval back, so new versions can be made.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Act;

    #[test]
    fn a_verdict_needs_a_reason_and_then_the_next_one_is_up() {
        let root = std::env::temp_dir().join(format!("decks-casting-{}", std::process::id()));
        let from = root.join("new");
        std::fs::create_dir_all(&from).unwrap();
        Clip { frames: vec![[0.1; 2]; 4800] }.save(&from.join("1 slow tune.wav")).unwrap();
        cast::add(&root.join("players"), "trumpet", &from, "breath").unwrap();
        let mut a = App::new("/nonexistent".into(), Arc::new(|_| {}));
        a.casting.root = root.join("players");
        a.act(Act::Page(crate::pages::Page::Players));
        assert_eq!((a.casting.who, a.casting.judged(), a.cast_next().0), (0, Some(1), 2));
        a.act(Act::Cast(Cast::No));
        assert!(a.casting.all[0].said.is_empty(), "no without a reason helps nobody");
        a.act(Act::Cast(Cast::Why(2)));
        a.act(Act::Cast(Cast::No));
        assert_eq!((a.casting.all[0].state(), a.casting.all[0].said[0].why[0].as_str()), (State::Again, "TOO STIFF"));
        cast::add(&root.join("players"), "trumpet", &from, "softer").unwrap();
        a.look_cast();
        assert_eq!((a.casting.judged(), a.casting.all[0].state()), (Some(2), State::Listen));
        a.act(Act::Cast(Cast::Yes));
        assert_eq!((a.casting.all[0].approved(), a.casting.who), (Some(2), 1));
        assert_eq!(a.cast_status()[0]["state"], "approved");
        std::fs::remove_dir_all(root).unwrap();
    }
}
