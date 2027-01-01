//! SOUNDS: the whole sound library as a box of cards. Pick a drawer, press a letter, and every card that is
//! touched is heard at once. A star keeps it at the front, for every project.

use crate::app::{Act, App, Event, Field};
use crate::booth::{Bo, Shape, shape};
use crate::booth_desk::Lane;
use crate::desk::{Desk, Look, Tone, Widget, cut, key};
use crate::editor::Editor;
use crate::pages::Page;
use crate::paint::{Face, Fonts, Painter, Rect, ink};
use crate::sound::Player;
use crate::tracks::Onto;
use decks_core::audio::Clip;
use decks_core::rolo::{self, ALL, Card, Marks, PARTS, drawer};
use decks_core::{Fault, shelf, song};
use std::path::PathBuf;
use std::sync::Arc;

pub const ROLO: usize = 2010;
/// The two drawers in front of all others.
const FRONT: [&str; 2] = ["FAVOURITES", "USED LAST"];
/// Cards that are seen at once.
pub const ROWS: usize = 14;
const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ#";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ro {
    Drawer(usize),
    /// Only what somebody recorded, or what machines made as well.
    Real,
    Letter(usize),
    /// A card that is seen: hear it.
    Row(usize),
    /// The star on it.
    Star(usize),
    /// One card back or on.
    Flip(bool),
    Play,
    Fav,
    Another,
    Pad,
    Mixer,
    Behind,
}

pub enum RoloNews {
    Cards(Vec<Card>, Marks, Option<Fault>),
    /// A card's sound: which, and which take of it.
    Sound(String, usize, Result<(Arc<Clip>, Shape), Fault>),
}

#[derive(Default)]
pub struct Rolo {
    pub cards: Arc<Vec<Card>>,
    pub marks: Marks,
    pub drawer: usize,
    pub search: Editor,
    /// The cards of this drawer, as places in all of them, and the one that is out.
    pub shown: Vec<usize>,
    pub at: usize,
    pub down: usize,
    /// How many cards each drawer has, and which letters lead somewhere.
    counts: Vec<usize>,
    there: String,
    asked: bool,
    take: usize,
    /// The sound of the card that is out, and how it looks.
    heard: Option<(String, Arc<Clip>, Shape)>,
    file: Option<PathBuf>,
    pub back: Page,
}

pub fn label(i: usize) -> &'static str {
    FRONT.get(i).copied().unwrap_or_else(|| drawer(i - FRONT.len()))
}

impl Rolo {
    pub fn card(&self) -> Option<&Card> {
        self.cards.get(*self.shown.get(self.at)?)
    }

    fn starred(&self, c: &Card) -> bool {
        self.marks.favourites.contains(&c.key)
    }

    /// The cards that belong here. Whoever searches looks through every drawer.
    pub fn sift(&mut self) {
        let was = self.card().map(|c| c.key.clone());
        let words: Vec<String> = self.search.text.to_lowercase().split_whitespace().map(String::from).collect();
        let all = self.marks.machines;
        let every = || (0..self.cards.len()).filter(|i| all || self.cards[*i].real);
        self.shown = match self.drawer {
            _ if !words.is_empty() => every().filter(|i| self.cards[*i].has(&words)).collect(),
            0 => every().filter(|i| self.starred(&self.cards[*i])).collect(),
            1 => self.marks.used.iter().filter_map(|k| self.cards.iter().position(|c| c.key == *k && (all || c.real))).collect(),
            d => every().filter(|i| self.cards[*i].drawer == d - FRONT.len()).collect(),
        };
        // Favourites come first when somebody searches.
        if !words.is_empty() {
            let stars: std::collections::HashSet<&str> = self.marks.favourites.iter().map(String::as_str).collect();
            self.shown.sort_by_key(|i| !stars.contains(self.cards[*i].key.as_str()));
        }
        self.counts = vec![0; ALL];
        for i in every() {
            self.counts[self.cards[i].drawer] += 1;
        }
        self.there = LETTERS.chars().filter(|l| self.shown.iter().any(|i| self.cards[*i].letter() == *l)).collect();
        self.at = was.and_then(|k| self.shown.iter().position(|i| self.cards[*i].key == k)).unwrap_or(0);
        self.follow();
    }

    /// The card that is out stays in sight.
    fn follow(&mut self) {
        let most = self.shown.len().saturating_sub(ROWS);
        self.down = self.down.clamp((self.at + 1).saturating_sub(ROWS), self.at).min(most);
    }

    /// The first card of a letter, or of the next one there is.
    fn letter(&self, l: char) -> Option<usize> {
        let rank = |c: char| LETTERS.find(c).unwrap_or(LETTERS.len());
        self.shown.iter().position(|i| rank(self.cards[*i].letter()) >= rank(l)).or(self.shown.len().checked_sub(1))
    }

    /// The drawers that are seen: those with only machines in them come and go.
    fn drawers(&self) -> Vec<usize> {
        let machine = |d: usize| d >= FRONT.len() && matches!(drawer(d - FRONT.len()), "SYNTHS" | "DESK-MADE");
        (0..FRONT.len() + ALL).filter(|d| self.marks.machines || !machine(*d)).collect()
    }

    fn many(&self, d: usize) -> usize {
        match d {
            0 => self.marks.favourites.len(),
            1 => self.marks.used.len(),
            d => self.counts.get(d - FRONT.len()).copied().unwrap_or(0),
        }
    }

    pub fn demo(&mut self) {
        let card = |name: &str, d: usize, made| Card {
            key: name.into(),
            name: name.into(),
            drawer: d,
            pack: if made { "MADE BY THE DESK" } else { "TR808 Emulation Kit" }.into(),
            files: vec!["a".into(), "b".into()],
            seconds: 0.8,
            licence: "CC0 1.0".into(),
            made: made.then_some(0),
            real: !made,
            words: format!("{name} {}", if made { "desk-made" } else { "kicks" }).to_lowercase(),
        };
        let kicks =
            ["Acidic kick", "Big rusty kick", "Boom", "Clean kick", "Deep 808 Kick", "Dusty kick", "Hard kick 2", "Migraine kick", "Velvet thud"];
        let mut all: Vec<Card> = kicks.iter().map(|n| card(n, 1, false)).collect();
        all.extend(["Air horn", "Lighter", "Police radio"].map(|n| card(n, rolo::MADE, true)));
        self.cards = all.into();
        self.marks = Marks { favourites: vec!["Deep 808 Kick".into(), "Air horn".into()], used: vec!["Boom".into()], machines: true };
        self.drawer = FRONT.len() + 1;
        self.asked = true;
        self.sift();
        self.at = 4;
        let wave = (0..300).map(|i| ((-(i as f32) / 80.0).exp() * (0.6 + 0.4 * (i as f32 * 0.7).sin().abs()), 0.1)).collect();
        self.heard = Some(("Deep 808 Kick".into(), Arc::default(), Arc::new(wave)));
    }
}

impl App {
    /// Between the sounds and the page before them.
    pub fn flip_sounds(&mut self) {
        let to = if self.page == Page::Sounds { self.rolo.back } else { Page::Sounds };
        self.turn(to);
    }

    pub fn rolo_turned(&mut self, from: Page, to: Page) {
        if to != Page::Sounds {
            return;
        }
        if from != to {
            self.rolo.back = from;
        }
        if cfg!(test) || std::mem::replace(&mut self.rolo.asked, true) {
            return;
        }
        let file = decks_core::data_dir().join("favourites.json");
        self.rolo.file = Some(file.clone());
        let post = self.post.clone();
        std::thread::spawn(move || {
            let (marks, bad) = Marks::read(&file).map_or_else(|f| (Marks::default(), Some(f)), |m| (m, None));
            post(Event::Rolo(RoloNews::Cards(rolo::read(&shelf::folder()), marks, bad)));
        });
    }

    pub fn rolo_news(&mut self, n: RoloNews) {
        match n {
            RoloNews::Cards(cards, marks, bad) => {
                let r = &mut self.rolo;
                (r.cards, r.marks) = (cards.into(), marks);
                shelf::only_real(!r.marks.machines);
                // What was marked is what somebody comes for.
                r.drawer = if r.marks.favourites.is_empty() { FRONT.len() } else { 0 };
                r.sift();
                if let Some(f) = bad {
                    self.fault(f);
                }
            }
            RoloNews::Sound(k, take, r) => {
                // Another card may be out by now.
                if self.rolo.card().is_none_or(|c| c.key != k) || self.rolo.take != take {
                    return;
                }
                match r {
                    Ok((c, s)) => {
                        self.rolo.heard = Some((k, c, s));
                        self.rolo_sound();
                    }
                    Err(f) => self.fault(f),
                }
            }
        }
    }

    /// Hear the card that is out, over whatever else plays.
    fn rolo_play(&mut self) {
        let Some(c) = self.rolo.card().cloned() else { return };
        if self.recorder.is_some() {
            return self.fault(Fault::deck("Recording. Press STOP REC first"));
        }
        self.bench.finger = None;
        if self.rolo.heard.as_ref().is_some_and(|h| h.0 == c.key) {
            return self.rolo_sound();
        }
        self.rolo.heard = None;
        let (take, post) = (self.rolo.take, self.post.clone());
        std::thread::spawn(move || {
            let r = c.sound(&shelf::folder(), take).map(|s| {
                let look = shape(&s.frames);
                (Arc::new(s), Arc::new(look))
            });
            post(Event::Rolo(RoloNews::Sound(c.key, take, r)));
        });
    }

    fn rolo_sound(&mut self) {
        let Some((_, c, _)) = &self.rolo.heard else { return };
        if self.page != Page::Sounds || c.is_empty() {
            return;
        }
        match Player::start(ROLO, c, 0, c.frames.len()) {
            Ok(p) => self.bench.finger = Some(p),
            Err(f) => self.fault(f),
        }
    }

    fn rolo_mark(&mut self, how: impl Fn(&mut Marks)) {
        match &self.rolo.file {
            None => how(&mut self.rolo.marks),
            Some(f) => match Marks::change(f, how) {
                Ok(m) => self.rolo.marks = m,
                Err(f) => self.fault(f),
            },
        }
    }

    fn rolo_star(&mut self, i: usize) {
        let Some(c) = self.rolo.shown.get(i).and_then(|i| self.rolo.cards.get(*i)).cloned() else { return };
        self.rolo_mark(|m| m.turn(&c.key));
        let on = self.rolo.starred(&c);
        self.deck_says(if on { format!("{} is with your FAVOURITES", c.name) } else { format!("{} is no favourite any more", c.name) });
        if self.rolo.drawer == 0 && self.rolo.search.text.is_empty() {
            self.rolo.sift();
        }
    }

    fn rolo_out(&mut self, i: usize) {
        if i < self.rolo.shown.len() {
            (self.rolo.at, self.rolo.take) = (i, 0);
            self.rolo.follow();
            self.rolo_play();
        }
    }

    pub fn rolo(&mut self, a: Ro) {
        let r = &mut self.rolo;
        match a {
            Ro::Drawer(d) => {
                r.search.set("");
                (r.drawer, r.at, r.down) = (d, 0, 0);
                r.sift();
                (r.at, r.down) = (0, 0);
            }
            Ro::Real => {
                let on = !r.marks.machines;
                self.rolo_mark(|m| m.machines = on);
                shelf::only_real(!on);
                // The song that is open was made with the others.
                self.bench.tuned = None;
                let r = &mut self.rolo;
                if !r.drawers().contains(&r.drawer) {
                    r.drawer = FRONT.len();
                }
                r.sift();
                self.deck_says(if on {
                    "What machines made is there as well now, here and in new songs"
                } else {
                    "Only what somebody recorded, here and in new songs"
                });
            }
            Ro::Letter(l) => {
                if let Some(i) = LETTERS.chars().nth(l).and_then(|l| r.letter(l)) {
                    // The first of that letter is the first that is seen.
                    r.down = i;
                    self.rolo_out(i);
                }
            }
            Ro::Row(i) => {
                let i = r.down + i;
                self.rolo_out(i);
            }
            Ro::Star(i) => {
                let i = r.down + i;
                self.rolo_star(i);
            }
            Ro::Flip(on) => {
                let to = if on { r.at + 1 } else { r.at.saturating_sub(1) };
                self.rolo_out(to);
            }
            Ro::Play => {
                if self.bench.finger.take_if(|p| p.deck == ROLO).is_none() {
                    self.rolo_play();
                }
            }
            Ro::Fav => {
                let i = r.at;
                self.rolo_star(i);
            }
            Ro::Another => {
                r.take += 1;
                r.heard = None;
                // The takes of a beat are what it is made of.
                if let Some(p) = r.card().filter(|c| c.drawer == 0 && !c.files.is_empty()).and_then(|c| PARTS.get(r.take % c.files.len())) {
                    let text = format!("Now {p}. PUT IT ON A PAD and INTO THE MIXER take what you hear");
                    self.deck_says(text);
                }
                self.rolo_play();
            }
            Ro::Pad | Ro::Mixer => self.rolo_take(a == Ro::Pad),
            Ro::Behind => {
                let Some(c) = r.card().cloned() else { return };
                let Some(i) = c.made else {
                    return self.fault(Fault::deck("Only the sounds the desk makes itself can lie behind a rap. INTO THE MIXER takes any sound"));
                };
                self.booth(Bo::Sound(i));
                self.rolo_mark(|m| m.took(&c.key));
                self.turn(Page::Booth);
                self.deck_says(format!("{} is in the box on RAP BOOTH. Say more about it if you like, and press HEAR IT", c.name));
            }
        }
    }

    /// Put the card that is out to use.
    fn rolo_take(&mut self, pad: bool) {
        let Some(c) = self.rolo.card().cloned() else { return };
        let Some(root) = self.project.as_ref().map(|p| p.root.clone()) else { return };
        let take = self.rolo.take;
        // What is made here is no file yet.
        let file = match c.files.get(take % c.files.len().max(1)) {
            Some(f) => shelf::folder().join(f),
            None => {
                let made = c.sound(&shelf::folder(), take).and_then(|s| song::keep(&root, &c.name, &s));
                match made {
                    Ok(f) => root.join(f),
                    Err(f) => return self.fault(f),
                }
            }
        };
        self.rolo_mark(|m| m.took(&c.key));
        let only = if c.free() { "" } else { ". Nobody knows whose it is, so keep it out of what you publish" };
        if pad {
            self.fill_pads(file, false);
            self.deck_says(format!("{} goes on a free pad on BUILD A SONG{only}", c.name));
        } else {
            self.add_sounds(vec![file], 0.0, Onto::Own);
            self.deck_says(format!("{} goes on a track of its own in the MIXER{only}", c.name));
        }
    }
}

pub fn about(app: &App, a: Ro) -> String {
    let r = &app.rolo;
    let name = r.card().map_or("this sound".into(), |c| c.name.clone());
    match a {
        Ro::Drawer(0) => "Everything you gave a star, in every project.".into(),
        Ro::Drawer(1) => "What you put to use, the last one first.".into(),
        Ro::Drawer(d) => format!("Opens the drawer {}, from A to Z.", label(d)),
        Ro::Real => "Lit: only sounds that somebody recorded, here and in every song you build. Press it to have synths, drum machines and what the desk makes as well.".into(),
        Ro::Letter(i) => format!("Goes to the first card with {}. Typing the letter does the same.", &LETTERS[i..=i]),
        Ro::Row(i) => {
            let c = r.shown.get(r.down + i).and_then(|i| r.cards.get(*i));
            format!("Plays {}. The arrow keys go to the next one and play it.", c.map_or("it".into(), |c| c.name.clone()))
        }
        Ro::Star(_) | Ro::Fav => "The star: puts it with your FAVOURITES, or takes it out again. The key * does the same.".into(),
        Ro::Flip(on) => format!("The {} card, and plays it. So do the arrow keys.", if on { "next" } else { "previous" }),
        Ro::Play => format!("Plays {name}, or stops it. SPACE does the same."),
        Ro::Another => "The same sound from another recording: softer, harder, or another note.".into(),
        Ro::Pad => format!("Puts {name} on a free pad, to build a song with."),
        Ro::Mixer => format!("Puts {name} on a track of its own, at the beginning. Then drag it where you want it."),
        Ro::Behind => format!("Puts {name} behind your voice in the RAP BOOTH. For sounds the desk makes itself."),
    }
}

impl Desk {
    pub fn rolo(&self, app: &App, fonts: &Fonts, [drawers, mut list, mut card]: [Rect; 3], out: &mut Vec<Widget>) {
        let r = &app.rolo;
        let words = |at: Rect, text: String, size: f32, color| Widget {
            at,
            act: Act::Nothing,
            look: Look::Words { text, face: Face::Text, size, color, middle: false },
        };
        let open = r.drawers();
        let rows = open.len().div_ceil(2);
        let mut drawers = drawers;
        let real = drawers.top(drawers.h / (rows + 1) as f32);
        out.push(key(real.inset(1.5), Act::Rolo(Ro::Real), "REAL ONLY", !r.marks.machines, Tone::Amber, false));
        for (i, d) in open.into_iter().enumerate() {
            // Down the first column, and then the second.
            let at = drawers.cell(i % rows * 2 + i / rows, 2, rows).inset(1.5);
            let open = r.drawer == d && r.search.text.is_empty();
            let tone = if d < FRONT.len() { Tone::Amber } else { Tone::Green };
            out.push(key(at, Act::Rolo(Ro::Drawer(d)), label(d), open, tone, r.many(d) == 0 && d > 0));
        }

        let find = list.top(34.0);
        out.push(self.text(
            find.inset(1.0),
            Field::Sounds,
            &r.search,
            app.focus == Some(Field::Sounds),
            "Search every drawer: thunder, sitar, laugh..",
            fonts,
        ));
        list.top(3.0);
        let tabs = list.top(28.0);
        // Only letters that lead somewhere are lit.
        let out_now = r.card().map(Card::letter);
        for (i, l) in LETTERS.chars().enumerate() {
            let at = tabs.cell(i, LETTERS.len(), 1).inset(1.0);
            out.push(Widget {
                at,
                act: Act::Rolo(Ro::Letter(i)),
                look: Look::Tab { text: l.into(), on: out_now == Some(l), there: r.there.contains(l) },
            });
        }
        list.top(3.0);
        if r.shown.is_empty() {
            let text = match r.drawer {
                _ if r.cards.is_empty() => "Opening the drawers..",
                _ if !r.search.text.is_empty() => "No sound has all those words.",
                0 => "No favourites yet. Press the star on any sound, and it is here from then on.",
                1 => "Nothing used yet. What you put on a pad or in the mixer is here afterwards.",
                _ => "This drawer is empty.",
            };
            out.push(words(list.inset(8.0), text.into(), 15.0, ink::DIM));
        }
        for i in 0..ROWS {
            let mut at = list.cell(i, 1, ROWS).inset(1.0);
            let Some(c) = r.shown.get(r.down + i).and_then(|i| r.cards.get(*i)) else { break };
            let star = at.left(34.0);
            out.push(Widget { at: star, act: Act::Rolo(Ro::Star(i)), look: Look::Star(r.starred(c)) });
            let picked = r.down + i == r.at;
            let playing = picked && app.bench.finger.as_ref().is_some_and(|p| p.deck == ROLO);
            let facts = if r.drawer < FRONT.len() || !r.search.text.is_empty() { drawer(c.drawer).into() } else { cut(&c.pack.to_uppercase(), 20) };
            out.push(Widget { at, act: Act::Rolo(Ro::Row(i)), look: Look::Song { title: c.name.clone(), facts, hear: "", picked, playing } });
        }

        let none = r.card().is_none();
        let mut put = |at: Rect, a, label: &str, lit, tone, dead| out.push(key(at.inset(2.0), Act::Rolo(a), label, lit, tone, dead));
        let runs = app.bench.finger.as_ref().is_some_and(|p| p.deck == ROLO);
        let mut keys = card.bottom((card.h * 0.52).min(230.0));
        let h = keys.h / 5.0;
        let mut row = keys.top(h);
        put(row.left(row.w * 0.2), Ro::Flip(false), "<", false, Tone::Green, r.at == 0);
        put(row.right(row.w * 0.25), Ro::Flip(true), ">", false, Tone::Green, r.at + 1 >= r.shown.len());
        put(row, Ro::Play, if runs { "STOP" } else { "PLAY" }, runs, Tone::Green, none);
        let row = keys.top(h);
        let starred = r.card().is_some_and(|c| r.starred(c));
        put(row.cell(0, 2, 1), Ro::Fav, "FAVOURITE", starred, Tone::Amber, none);
        put(row.cell(1, 2, 1), Ro::Another, "ANOTHER TAKE", false, Tone::Green, r.card().is_none_or(|c| c.files.len() < 2 && c.made.is_none()));
        put(keys.top(h), Ro::Pad, "PUT IT ON A PAD", false, Tone::Green, none);
        put(keys.top(h), Ro::Mixer, "INTO THE MIXER", false, Tone::Green, none);
        put(keys.top(h), Ro::Behind, "BEHIND MY RAP", false, Tone::Green, r.card().is_none_or(|c| c.made.is_none()));
        card.bottom(6.0);
        let Some(c) = r.card() else { return };
        let room = (card.w / fonts.width(Face::Bold, 20.0, 0.0, "n")) as usize;
        let look = Look::Words { text: cut(&c.name, room), face: Face::Bold, size: 20.0, color: ink::AMBER, middle: false };
        out.push(Widget { at: card.top(30.0), act: Act::Nothing, look });
        let takes = match c.files.len() {
            0 | 1 => String::new(),
            _ if c.drawer == 0 => " ANOTHER TAKE goes through its drums, its bass and its tune.".into(),
            n => format!(" It has {n} takes."),
        };
        let whose = if !c.free() {
            "Nobody knows whose it is: only for yourself, not for what you publish."
        } else if c.made.is_some() || c.licence == "yours" {
            "It is yours, for anything."
        } else if c.licence.contains("not to be passed on") {
            "Free in your songs and videos. Don't pass it on by itself."
        } else if c.licence.starts_with("CC-BY-SA") {
            "Free to use if you say who made it, and give away what you make of it the same way."
        } else if c.licence.starts_with("CC-BY") {
            "Free to use, also in videos, if you say who made it."
        } else if c.licence.starts_with("GPL") {
            "Free to use in your music. Don't pass it on by itself."
        } else {
            "Free to use for anything, also in videos."
        };
        let wave = card.bottom((card.h * 0.42).max(36.0));
        out.push(words(card, format!("{} in {}.{takes} {whose}", c.pack, drawer(c.drawer)), 14.0, ink::TEXT));
        if let Some((_, clip, s)) = r.heard.as_ref().filter(|h| h.0 == c.key) {
            let part = app.bench.finger.as_ref().filter(|p| p.deck == ROLO).map_or(0.0, |p| p.at() as f32 / clip.frames.len().max(1) as f32);
            out.push(Widget { at: wave.inset(2.0), act: Act::Rolo(Ro::Play), look: Look::BoothLane(Box::new(Lane::plain(s.clone(), part))) });
        }
    }

    pub fn draw_star(&self, p: &mut Painter, r: Rect, on: bool) {
        let (x, y, size) = (r.x + r.w / 2.0, r.y + r.h / 2.0, (r.h * 0.40).min(11.0));
        let at = |k: usize| {
            let far = if k.is_multiple_of(2) { size } else { size * 0.42 };
            let a = (k as f32 * 0.2 - 0.5) * std::f32::consts::PI;
            (x + far * a.cos(), y + far * a.sin())
        };
        let color = if on { ink::AMBER } else { ink::FAINT };
        if on {
            // From the middle to every point, wide enough to leave no gap.
            for k in 0..10 {
                for i in 1..8 {
                    let (a, b, t) = (at(k), at((k + 1) % 10), i as f32 / 8.0);
                    p.line((x, y), (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t), 1.6, color, 1.0);
                }
            }
        }
        (0..10).for_each(|k| p.line(at(k), at((k + 1) % 10), 1.4, color, 1.0));
    }

    pub fn draw_tab(p: &mut Painter, r: Rect, text: &str, on: bool, there: bool) {
        p.fill(r, 3.0, if on { ink::AMBER } else { ink::VOID }, if on { 0.95 } else { 0.55 });
        p.label(
            r,
            Face::Bold,
            14.0,
            0.0,
            if on {
                ink::VOID
            } else if there {
                ink::TEXT
            } else {
                ink::FAINT
            },
            text,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_is_found_heard_and_marked() {
        let mut a = App::new("/nonexistent".into(), Arc::new(|_| {}));
        a.rolo.demo();
        a.page = Page::Sounds;
        let names = |a: &App| a.rolo.shown.iter().map(|i| a.rolo.cards[*i].name.clone()).collect::<Vec<_>>();
        a.rolo(Ro::Letter(LETTERS.find('M').unwrap()));
        assert_eq!(a.rolo.card().unwrap().name, "Migraine kick");
        // Nothing begins with P, so the next there is.
        a.rolo(Ro::Letter(LETTERS.find('P').unwrap()));
        assert_eq!(a.rolo.card().unwrap().name, "Velvet thud");
        a.rolo(Ro::Fav);
        a.rolo(Ro::Drawer(0));
        assert_eq!(names(&a), ["Deep 808 Kick", "Velvet thud", "Air horn"]);
        a.rolo(Ro::Star(0));
        assert_eq!(names(&a), ["Velvet thud", "Air horn"]);
        a.field(Field::Sounds).insert("kick");
        a.rolo.sift();
        assert_eq!(names(&a).len(), 9, "the drawer's name counts as well");
        assert_eq!(names(&a)[0], "Velvet thud", "favourites are first");
        a.rolo(Ro::Drawer(1));
        assert!(a.rolo.search.text.is_empty() && names(&a) == ["Boom"]);
        a.rolo(Ro::Drawer(2 + rolo::MADE));
        a.rolo(Ro::Real);
        assert!(names(&a).iter().all(|n| n != "Air horn") && a.rolo.drawer == 2, "only what is real");
        a.rolo(Ro::Real);
        a.rolo(Ro::Drawer(2 + rolo::MADE));
        a.rolo(Ro::Behind);
        assert_eq!((a.page, a.booth.thought.text.as_str()), (Page::Booth, decks_core::noise::SOUNDS[0].name()));
        assert_eq!(a.rolo.marks.used[0], "Air horn");
    }
}
