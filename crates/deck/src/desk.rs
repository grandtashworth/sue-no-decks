//! Where everything sits and what it looks like. The desk is laid out in its own units and
//! scaled to the window as one piece, so nothing is ever hidden, folded away or off the edge.

use crate::app::{Act, App, Field, KNOBS, Op, PLACES, Wire};
use crate::editor::{Editor, wrap};
use crate::explain::{Note, explain, hear};
use crate::guide::{DIRECTIONS, Guide};
use crate::pages::{CARDS, CHANGES, Change, PAGES, Page, SING, STAGES, Sing, stage};
use crate::paint::{Face, Fonts, Painter, Rect, Rgb, blend, ink};
use decks_core::audio::RATE;
use decks_core::files::Kind;
use decks_core::price::{self, Kind as Cost};
use decks_core::{Level, Origin, board, words};
use std::cell::RefCell;
use tiny_skia::Pixmap;

/// The desk is never narrower or lower than this, in its own units.
const WIDE: f32 = 2320.0;
const HIGH: f32 = 1305.0;
/// A page with one job on it has room to be larger.
const PAGE_WIDE: f32 = 1600.0;
const PAGE_HIGH: f32 = 900.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    Green,
    Amber,
    Red,
    /// Free, but it changes something in the account.
    Blue,
}

impl Tone {
    fn ink(self) -> (Rgb, Rgb) {
        match self {
            Tone::Green => (ink::PHOSPHOR, ink::BRIGHT),
            Tone::Amber => (ink::AMBER, (255, 208, 136)),
            Tone::Blue => (ink::BLUE, (190, 225, 240)),
            Tone::Red => (ink::RED, (255, 136, 112)),
        }
    }
}

/// One row of the console: when and who, on the first row of a message, then how bad and what.
type Line = (Option<(String, Origin)>, Level, String);

/// Everything needed to draw a control. If it hasn't changed, it isn't drawn again.
#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    /// `tag` is the price, on keys that reach Suno.
    Key {
        label: String,
        tag: String,
        lit: bool,
        tone: Tone,
        dead: bool,
    },
    /// A song: title, facts, how it can be heard, picked, playing.
    Song {
        title: String,
        facts: String,
        hear: &'static str,
        picked: bool,
        playing: bool,
    },
    /// How far through the song the player is, 0 to 1, and the time beside it.
    Seek {
        title: String,
        time: String,
        at: f32,
    },
    Tile(crate::guide_desk::Tile),
    Sheet(String),
    Pad(crate::bench_desk::Tile),
    /// The name of a line of the song, and how loud it is now.
    Lane {
        name: &'static str,
        quiet: bool,
        level: u8,
    },
    Row(Box<crate::bench_desk::Row>),
    Grid(Box<crate::apart_desk::Grid>),
    Strip(Box<crate::apart_desk::Strip>),
    Stompbox(Box<crate::stomp_desk::Stompbox>),
    /// A pedal on the shelf, and whether there is no room for it.
    Shelf(usize, bool),
    Rig(Box<crate::stomp_desk::RigCard>),
    Stage(Box<crate::stomp_desk::Stage>),
    Slide {
        name: &'static str,
        value: String,
        turn: f32,
    },
    Ruler {
        span: usize,
        head: u32,
        text: String,
        parts: Vec<(usize, String)>,
    },
    Note(Option<Note>),
    /// What to do now.
    Next(String, Option<Level>),
    /// A large key: what it does, a sentence about it, and what it costs.
    Card {
        title: String,
        text: String,
        tag: String,
        lit: bool,
        dead: bool,
    },
    Knob {
        name: &'static str,
        value: String,
        turn: f32,
    },
    Text {
        rows: Vec<String>,
        cursor: Option<(usize, usize)>,
        marked: Vec<(usize, usize, usize)>,
        hint: &'static str,
        size: f32,
    },
    Wave {
        deck: usize,
        version: u64,
        name: String,
        mark: (usize, usize),
        head: Option<usize>,
        tape: Option<(f32, u32)>,
        active: bool,
        note: String,
    },
    Readout {
        name: &'static str,
        value: String,
        tone: Tone,
    },
    Bar {
        name: &'static str,
        value: String,
        fill: f32,
        tone: Tone,
    },
    Lamp {
        name: &'static str,
        lit: bool,
        tone: Tone,
    },
    Console {
        rows: Vec<Line>,
        back: bool,
    },
    Words {
        text: String,
        face: Face,
        size: f32,
        color: Rgb,
        middle: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Widget {
    pub at: Rect,
    pub act: Act,
    pub look: Look,
}

impl std::fmt::Debug for Face {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", *self as u8)
    }
}

/// A steel plate with a name.
pub struct Plate {
    at: Rect,
    name: &'static str,
}

const SMALL: f32 = 13.5;
const TITLE: f32 = 21.0;

pub struct Desk {
    pub w: f32,
    pub h: f32,
    pub scale: f32,
    page: Page,
    /// How the sound on each deck looks. Working it out goes through the whole sound.
    pub peaks: RefCell<[(u64, usize, Vec<f32>); 2]>,
    /// Each line of the song without the moving line on it, and what it was drawn from.
    pub rows: RefCell<[Option<(crate::bench_desk::Row, Pixmap)>; decks_core::song::LANES.len()]>,
}

/// Where a page begins, under the keys and what to do next.
const TOP: f32 = 180.0;

impl Desk {
    pub fn new(w: u32, h: u32, page: Page) -> Desk {
        let (wide, high) = if page == Page::Whole { (WIDE, HIGH) } else { (PAGE_WIDE, PAGE_HIGH) };
        let scale = (w as f32 / wide).min(h as f32 / high);
        Desk { page, w: w as f32 / scale, h: h as f32 / scale, scale, peaks: RefCell::default(), rows: RefCell::default() }
    }

    /// Sound on this computer, words for Suno, and Suno itself.
    fn zones(&self) -> [Rect; 3] {
        let all = Rect::new(8.0, 157.0, self.w - 16.0, self.h - 165.0);
        let mut right = all;
        let mut left = right.left((self.w - 16.0) * 0.56);
        left.w -= 5.0;
        let sound = left.top((left.h * 0.56).max(638.0));
        left.top(6.0);
        right.bottom(self.h * 0.15);
        [sound, left, Rect { x: right.x + 5.0, w: right.w - 5.0, ..right }]
    }

    fn plates(&self, app: &App) -> Vec<Plate> {
        if app.project.is_none() {
            let (w, h) = (820.0, 560.0);
            return vec![Plate { at: Rect::new((self.w - w) / 2.0, (self.h - h) / 2.0, w, h), name: "" }];
        }
        if self.page != Page::Whole {
            return self.page_plates();
        }
        let [here, words, suno] = self.zones();
        let console = Rect::new(suno.x, suno.y + suno.h + 6.0, suno.w, self.h - 8.0 - (suno.y + suno.h + 6.0));
        let inner = |z: Rect| Rect::new(z.x + 4.0, z.y + 30.0, z.w - 8.0, z.h - 34.0);
        let (mut left, mut words, mut right) = (inner(here), inner(words), inner(suno));
        let mut rack = left.bottom(138.0);
        let score = rack.right(rack.w * 0.34);
        let mut decks = left;
        let files = decks.right(decks.w * 0.34);
        let a = decks.top(decks.h / 2.0);
        let script = words.left(words.w * 0.36);
        let library = right.top(right.h * 0.39);
        let patch = right.bottom((right.h * 0.30).max(200.0));
        [
            (script, "SCRIPT"),
            (words, "STYLE"),
            (a, "DECK A"),
            (decks, "DECK B"),
            (rack, "VOICE RACK"),
            (library, "YOUR SONGS"),
            (right, "SUNO BOARD"),
            (patch, "PATCH BAY"),
            (console, "CONSOLE"),
            (files, "FILES"),
            (score, "SPLIT + SCORE"),
        ]
        .map(|(r, name)| Plate { at: r.inset(3.0), name })
        .into()
    }

    /// The room for controls inside plate `i`, under its name.
    fn room(p: &Plate) -> Rect {
        let mut r = p.at.inset(10.0);
        r.top(20.0);
        r
    }

    pub fn widgets(&self, app: &App, fonts: &Fonts) -> Vec<Widget> {
        let mut out = Vec::with_capacity(220);
        let plates = self.plates(app);
        if app.project.is_none() {
            self.gate(app, plates[0].at.inset(30.0), &mut out);
            return out;
        }
        self.head(app, &mut out);
        let whole_ = app.page == Page::Whole;
        let mut bar = Rect::new(8.0, 74.0, self.w - 16.0, if whole_ { 42.0 } else { 36.0 });
        let now = stage(app.page);
        let ends = 138.0f32.min(bar.w * 0.11);
        let (first, last) = (bar.left(ends), bar.right(ends));
        for (i, (name, ..)) in STAGES.iter().enumerate() {
            let at = match i {
                0 => first,
                5 => last,
                _ => bar.cell(i - 1, STAGES.len() - 2, 1),
            };
            out.push(key(at.inset(2.0), Act::Step(i), name, i == now, if i == 5 { Tone::Amber } else { Tone::Green }, false));
        }
        let note = if whole_ {
            Rect::new(8.0, 119.0, self.w - 16.0, 32.0)
        } else {
            self.pages_of(app, now, Rect::new(8.0, 110.0, self.w - 16.0, 31.0), &mut out);
            let at = Rect::new(8.0, 142.0, self.w - 16.0, 36.0);
            out.push(Widget { at, act: Act::Nothing, look: next(app) });
            Rect::new(8.0, self.h - 40.0, self.w - 16.0, 32.0)
        };
        out.push(Widget { at: note, act: Act::Nothing, look: Look::Note(app.hover.and_then(|a| explain(app, a))) });
        if app.page != Page::Whole {
            self.page(app, fonts, &plates, &mut out);
            return out;
        }
        self.script(app, fonts, Self::room(&plates[0]), &mut out);
        self.style(app, fonts, Self::room(&plates[1]), &mut out);
        for d in 0..2 {
            Self::deck(app, d, Self::room(&plates[2 + d]), &whole(d), 10, &mut out);
        }
        Self::rack(app, Self::room(&plates[4]), &mut out);
        self.songs(app, fonts, plates[5].at.inset(8.0), 176.0, &mut out);
        Self::suno(app, Self::room(&plates[6]), &mut out);
        self.patch(app, fonts, Self::room(&plates[7]), &mut out);
        self.console(app, fonts, Self::room(&plates[8]), &mut out);
        self.files(app, fonts, plates[9].at.inset(8.0), 122.0, &mut out);
        Self::score(app, Self::room(&plates[10]), &mut out);
        out
    }

    /// The pages of a stage, and on the right the way on.
    fn pages_of(&self, app: &App, now: usize, mut r: Rect, out: &mut Vec<Widget>) {
        let words = |at, text: &str| Widget {
            at,
            act: Act::Nothing,
            look: Look::Words { text: text.into(), face: Face::Mono, size: 13.5, color: ink::DIM, middle: false },
        };
        if (1..=3).contains(&now) {
            let to = STAGES[now + 1].0;
            out.push(key(r.right(230.0f32.min(r.w * 0.2)).inset(2.0), Act::Step(now + 1), &format!("ON TO {to} >"), false, Tone::Green, false));
        }
        let pages = STAGES[now].1;
        if pages.len() > 1 {
            let mut keys = r.left(r.w * 0.17 * pages.len() as f32);
            keys.w = keys.w.min(self.w);
            for (i, p) in pages.iter().enumerate() {
                let name = PAGES.iter().find(|x| x.0 == *p).map_or("", |x| x.1);
                out.push(key(keys.cell(i, pages.len(), 1).inset(2.0), Act::Page(*p), name, app.page == *p, Tone::Green, false));
            }
            r.left(12.0);
        }
        r.top(8.0);
        if r.w > 420.0 {
            out.push(words(r, STAGES[now].2));
        }
    }

    /// The plates of a page with one job on it. Their numbers are the order to work in.
    fn page_plates(&self) -> Vec<Plate> {
        let mut all = Rect::new(8.0, TOP, self.w - 16.0, self.h - TOP - 44.0);
        // What the desk and Suno say has a place on every page.
        let console = (all.bottom(66.0), "");
        let (w, h) = (all.w, all.h);
        let mut out = match self.page {
            Page::Make => {
                let style = all.left(w * 0.42);
                let mut top = all.top(h * 0.58);
                let words = top.left(top.w * 0.56);
                vec![(style, "1  WHAT SHOULD IT SOUND LIKE?"), (words, "2  WHO WRITES THE WORDS?"), (top, "3  MAKE IT"), (all, "4  LISTEN")]
            }
            Page::Guide => {
                all.top(46.0);
                vec![(all.left(w * 0.62), "1  ANSWER ONE QUESTION AT A TIME"), (all, "2  YOUR SONG SO FAR")]
            }
            Page::Build => vec![(all.top(h * 0.475), "1  PLAY THE PADS"), (all, "2  DRAG THEM DOWN HERE TO BUILD YOUR SONG")],
            Page::Songs => vec![(all.left(w * 0.68), "1  PICK A SONG"), (all, "2  WHAT DO YOU WANT TO DO?")],
            Page::Change => {
                let songs = all.left(w * 0.52);
                let what = all.top(h * 0.60);
                vec![(songs, "1  PICK A SONG"), (what, "2  WHAT SHOULD CHANGE?"), (all, "3  MAKE IT")]
            }
            Page::Cut => {
                let files = all.left(w * 0.32);
                let a = all.top(h / 2.0);
                vec![(files, "1  PICK A SOUND"), (a, "2  CUT OUT WHAT YOU LIKE (DECK A)"), (all, "3  YOUR MIX (DECK B)")]
            }
            Page::Notes => {
                let files = all.left(w * 0.36);
                let a = all.top(h * 0.60);
                vec![
                    (files, "1  PICK A SONG     4  OPEN THE NOTES"),
                    (a, "2  LISTEN, AND MARK A PART IF YOU LIKE (DECK A)"),
                    (all, "3  WRITE IT DOWN"),
                ]
            }
            Page::Apart => {
                let mut left = all.left(w * 0.54);
                let song = left.bottom(h * 0.215);
                let songs = left.left(w * 0.30);
                let found = left;
                let remix = all.bottom(h * 0.215);
                vec![
                    (songs, "1  PICK A SONG"),
                    (found, "2  PICK A PATTERN"),
                    (all, "3  HEAR IT, CHANGE IT, USE IT"),
                    (remix, "OR REMIX THE WHOLE SONG"),
                    (song, "THE WHOLE SONG"),
                ]
            }
            Page::Players => {
                let who = all.left(w * 0.27);
                let hear = all.left(w * 0.43);
                vec![(who, "1  WHO ARE WE WORKING ON?"), (hear, "2  LISTEN"), (all, "3  WHAT DO YOU THINK?")]
            }
            Page::Pedals => {
                let mut what = all.top((h * 0.24).max(152.0));
                let low = all.bottom((h * 0.28).max(176.0));
                let stage = what.right(w * 0.24);
                vec![(what, "1  WHO GOES THROUGH WHAT"), (all, "2  THE BOARD"), (low, "3  THE SHELF: PRESS ONE TO PUT IT ON"), (stage, "NEAR OR FAR")]
            }
            Page::Voice => {
                let a = all.top(h * 0.46);
                let rack = all.top(all.h * 0.48);
                let make = all.left(w * 0.56);
                vec![(a, "1  RECORD (DECK A)"), (rack, "2  CLEAN IT UP"), (make, "3  MAKE MY SUNO VOICE"), (all, "OR USE IT AS IT IS")]
            }
            _ => vec![],
        };
        out.push(console);
        out.into_iter().map(|(r, name)| Plate { at: r.inset(3.0), name }).collect()
    }

    fn page(&self, app: &App, fonts: &Fonts, plates: &[Plate], out: &mut Vec<Widget>) {
        let at = |i: usize| Self::room(&plates[i]);
        let words = |at, text: String, size, color| Widget {
            at,
            act: Act::Nothing,
            look: Look::Words { text, face: Face::Mono, size, color, middle: false },
        };
        let on = |d, name, op| (name, Act::Deck(d, op));
        // Mark the step the person is at.
        let step = app.next().0;
        let mark = match (self.page, step) {
            (Page::Notes, 4) => Some(0),
            (_, 0) => None,
            (_, n) => Some(n - 1),
        };
        if let Some(p) = mark.and_then(|i| plates.get(i)) {
            let r = Rect::new(p.at.x + p.at.w - 128.0, p.at.y + 6.0, 112.0, 19.0);
            out.push(Widget {
                at: r,
                act: Act::Nothing,
                look: Look::Words { text: "< DO THIS".into(), face: Face::Bold, size: 15.0, color: ink::AMBER, middle: true },
            });
        }
        match self.page {
            Page::Start => {
                let all = Rect::new(8.0, TOP, self.w - 16.0, self.h - TOP - 116.0);
                // A column for each stage, in the order of the work.
                for (n, s) in STAGES[1..5].iter().enumerate() {
                    let mut column = all.cell(n, 4, 1);
                    let head = column.top(34.0).inset(6.0);
                    let look = Look::Words { text: s.0.into(), face: Face::Bold, size: 19.0, color: ink::AMBER, middle: true };
                    out.push(Widget { at: head, act: Act::Nothing, look });
                    for (i, p) in s.1.iter().enumerate() {
                        let Some((_, text, tag)) = CARDS.iter().find(|c| c.0 == *p) else { continue };
                        let title = PAGES.iter().find(|x| x.0 == *p).map_or("", |x| x.1);
                        let look = Look::Card { title: title.into(), text: (*text).into(), tag: (*tag).into(), lit: false, dead: false };
                        out.push(Widget { at: column.cell(i, 1, 4).inset(6.0), act: Act::Page(*p), look });
                    }
                }
            }
            Page::Make => {
                self.style(app, fonts, at(0), out);
                let mut r = at(1);
                let who = r.top(36.0);
                for (i, (s, name)) in SING.into_iter().enumerate() {
                    out.push(key(who.cell(i, 3, 1).inset(2.0), Act::Sing(i), name, app.sing == s, Tone::Green, false));
                }
                r.top(4.0);
                if app.sing == Sing::Mine {
                    self.script(app, fonts, r, out);
                } else {
                    let text = if app.sing == Sing::Suno {
                        "Suno makes up the words and a title from what you say in 1. So say there what the song is about as well: \"a slow blues about a harbour where nobody works any more\"."
                    } else {
                        "Only instruments, nobody sings."
                    };
                    r.top(8.0);
                    out.push(words(r, text.into(), 16.0, ink::DIM));
                }
                Self::make(app, at(2), "MAKE THE SONG", out);
                self.songs(app, fonts, at(3), 0.0, out);
            }
            Page::Guide => {
                self.guide_steps(app, Rect::new(8.0, TOP, self.w - 16.0, 42.0), out);
                self.guide_question(app, fonts, at(0), out);
                self.guide_song(app, at(1), out);
            }
            Page::Build => {
                self.pads(app, at(0), out);
                self.timeline(app, at(1), out);
            }
            Page::Songs => {
                self.songs(app, fonts, at(0), 0.0, out);
                let r = at(1);
                let song = app.picked();
                let how = song.map(|s| hear(app, s));
                let web = how == Some("1 DL");
                let need = "Suno only gives the sound to other programs after a download. Press KEEP IT HERE first.";
                let playing = app.player.as_ref().is_some_and(|p| p.deck == 2);
                let get = if web && app.locked.is_some() && app.locked == app.song {
                    "Press again to use one of your plan's downloads."
                } else if web {
                    "Asks Suno first. It uses one of your plan's downloads, and only on a second press."
                } else if how == Some("HERE") {
                    "This song is already on this computer."
                } else {
                    "You downloaded it before, so it costs nothing."
                };
                let cards = [
                    (
                        if web { Act::SongOpen } else { Act::SongPlay },
                        if playing { "PAUSE" } else { "LISTEN" },
                        if web { "Opens it on Suno's site, where it plays free." } else { "Plays it here." },
                        false,
                    ),
                    (Act::Take(Page::Change), "CHANGE IT", "Another style, longer, or mixed with another song.", false),
                    (Act::SongGet, "KEEP IT HERE", get, how == Some("HERE")),
                    (Act::Take(Page::Cut), "CUT IT UP", if web { need } else { "Puts it on deck A for cutting and remixing." }, web),
                    (Act::Take(Page::Build), "CHOP IT INTO PADS", if web { need } else { "Cuts it on the beat, to build a new song from." }, web),
                    (Act::Take(Page::Notes), "GET ITS NOTES", if web { need } else { "Guitar tab, sheet music and MIDI." }, web),
                ];
                for (i, (act, title, text, dead)) in cards.into_iter().enumerate() {
                    let dead = dead || song.is_none();
                    out.push(Widget {
                        at: r.cell(i, 1, 6).inset(4.0),
                        act,
                        look: Look::Card { title: title.into(), text: text.into(), tag: String::new(), lit: false, dead },
                    });
                }
            }
            Page::Change => {
                self.songs(app, fonts, at(0), 0.0, out);
                let mut r = at(1);
                let keys = r.top((r.h * 0.62).min(190.0));
                for (i, (c, title, text)) in CHANGES.into_iter().enumerate() {
                    let look = Look::Card { title: title.into(), text: text.into(), tag: String::new(), lit: app.change == c, dead: false };
                    out.push(Widget { at: keys.cell(i, 2, 2).inset(3.0), act: Act::Change(i), look });
                }
                r.top(6.0);
                if app.change == Change::Tell {
                    let hint = "What should be different? For example: slower, with a cello, and let a woman sing it.";
                    out.push(self.text(r, Field::Wish, &app.wish, app.focus == Some(Field::Wish), hint, fonts));
                }
                Self::make(app, at(2), "MAKE IT", out);
            }
            Page::Cut => {
                self.files(app, fonts, at(0), 0.0, out);
                let a = [
                    on(0, "PLAY", Op::Play),
                    on(0, "CUT STARTS", Op::In),
                    on(0, "CUT ENDS", Op::Out),
                    on(0, "HEAR CUT", Op::PlayCut),
                    on(1, "ADD TO MIX", Op::Splice),
                    on(0, "UNDO", Op::Undo),
                    on(0, "MARK ALL", Op::All),
                    on(0, "ERASE CUT", Op::Cut),
                    on(0, "KEEP CUT", Op::Keep),
                    on(1, "LAY OVER MIX", Op::Lay),
                    on(0, "CUT TO A PAD", Op::ToPad),
                    ("TO THE PADS", Act::Page(Page::Build)),
                ];
                Self::deck(app, 0, at(1), &a, 6, out);
                let b = [
                    on(1, "PLAY", Op::Play),
                    on(1, "UNDO", Op::Undo),
                    on(1, "FADE IN", Op::FadeIn),
                    on(1, "FADE OUT", Op::FadeOut),
                    on(1, "SAVE AS..", Op::Save),
                    on(1, "ERASE CUT", Op::Cut),
                    on(1, "LEVEL", Op::Level),
                    on(1, "REVERSE", Op::Reverse),
                    on(1, "START AGAIN", Op::Eject),
                    ("SEND TO SUNO", Act::Send(1)),
                ];
                Self::deck(app, 1, at(2), &b, 5, out);
            }
            Page::Notes => {
                self.files(app, fonts, at(0), 0.0, out);
                let a = [
                    on(0, "PLAY", Op::Play),
                    on(0, "CUT STARTS", Op::In),
                    on(0, "CUT ENDS", Op::Out),
                    on(0, "HEAR CUT", Op::PlayCut),
                    on(0, "MARK ALL", Op::All),
                ];
                Self::deck(app, 0, at(1), &a, 5, out);
                Self::score(app, at(2), out);
            }
            Page::Players => self.players(app, fonts, [at(0), at(1), at(2)], out),
            Page::Apart => self.apart(app, fonts, [at(0), at(1), at(2), at(3), at(4)], out),
            Page::Pedals => self.pedals(app, [at(0), at(1), at(2), at(3)], out),
            Page::Voice => {
                let a = [
                    on(0, "REC MIC", Op::Rec),
                    on(0, "PLAY", Op::Play),
                    on(0, "CUT STARTS", Op::In),
                    on(0, "CUT ENDS", Op::Out),
                    on(0, "ERASE CUT", Op::Cut),
                    on(0, "TRIM", Op::Trim),
                    on(0, "UNDO", Op::Undo),
                    on(0, "SAVE AS..", Op::Save),
                ];
                Self::deck(app, 0, at(0), &a, 8, out);
                Self::rack(app, at(1), out);
                Self::make(app, at(2), "OPEN SUNO'S VOICE PAGE", out);
                let mut r = at(3);
                let send = r.bottom(40.0).inset(2.0);
                out.push(key(send, Act::Send(0), "SEND THE RECORDING TO SUNO", false, Tone::Blue, app.decks[0].clip.is_empty()));
                out.push(words(
                    r,
                    "Puts the recording in your Suno songs, so you can pick it in CHANGE A SONG and build a song around it.".into(),
                    14.0,
                    ink::DIM,
                ));
            }
            Page::Whole => {}
        }
        if let Some(p) = plates.last() {
            self.console(app, fonts, p.at.inset(6.0), out);
        }
    }

    /// What will be sent, what it costs, and the two keys that do it.
    pub fn make(app: &App, mut r: Rect, name: &str, out: &mut Vec<Widget>) {
        let mut words = |at, text: String, face, size, color| {
            out.push(Widget { at, act: Act::Nothing, look: Look::Words { text, face, size, color, middle: false } })
        };
        if app.wire != Wire::On {
            let k = r.bottom(46.0).inset(2.0);
            words(r, "Suno makes this one, so it needs you to sign in first. The deck never sees your password.".into(), Face::Mono, 15.0, ink::DIM);
            let label = if app.wire == Wire::Waiting { "WAITING FOR SUNO" } else { "SIGN IN TO SUNO" };
            return out.push(key(k, Act::SignIn, label, app.wire == Wire::Waiting, Tone::Amber, false));
        }
        let wide = r.w > 560.0;
        let keys = r.bottom(if wide { 46.0 } else { 88.0 });
        r.bottom(4.0);
        let recipe = app.recipe();
        let price = match &recipe {
            Some(Ok((i, args))) => {
                let p = price::of(&app.tools[*i], &app.costs, &app.ledger);
                let why = r.bottom(if wide { 40.0 } else { 62.0 });
                let mut told = app.told(args);
                // Its box is right above, there.
                told.retain(|t| app.page != Page::Guide || t.0 != "TITLE");
                let high = (r.h / told.len().max(1) as f32).min(44.0);
                for (k, v) in told {
                    let mut row = r.top(high);
                    words(row.left(66.0), k.into(), Face::Bold, 14.0, ink::BRIGHT);
                    let room = ((row.w / 8.6) as usize).max(4) * if high >= 40.0 { 2 } else { 1 };
                    words(row, cut(&v, room), Face::Mono, 14.0, ink::TEXT);
                }
                let why_text = if app.page == Page::Voice {
                    "Suno's page opens in your browser. There you make the voice and show that it is yours.".into()
                } else {
                    p.why.clone()
                };
                words(why, why_text, Face::Mono, 13.5, if p.kind == Cost::Spends { ink::AMBER } else { ink::DIM });
                Some(p)
            }
            Some(Err((_, need))) => {
                words(r, need.clone(), Face::Mono, 16.0, ink::DIM);
                None
            }
            None => None,
        };
        let ready = price.is_some();
        let free = price.as_ref().is_some_and(|p| p.kind == Cost::Free);
        let (cols, rows) = if wide { (2, 1) } else { (1, 2) };
        let arm = if app.armed { "UNLOCKED" } else { "FIRST: UNLOCK" };
        out.push(key(keys.cell(0, cols, rows).inset(2.0), Act::Arm, arm, app.armed, Tone::Amber, !ready || app.firing));
        let go = ready && app.armed && !app.firing;
        let label = if app.firing { "SENDING".into() } else { format!("THEN: {name}") };
        let tag = price.filter(|_| !free).map_or(String::new(), |p| p.tag);
        out.push(Widget {
            at: keys.cell(1, cols, rows).inset(2.0),
            act: Act::Fire,
            look: Look::Key { label, tag, lit: go, tone: Tone::Amber, dead: !go },
        });
    }

    fn gate(&self, app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        let words =
            |at, text: String, face, size, color| Widget { at, act: Act::Nothing, look: Look::Words { text, face, size, color, middle: false } };
        out.push(words(r.top(62.0), "NO DECK IN THIS FOLDER".into(), Face::Tube, 54.0, ink::BRIGHT));
        out.push(words(r.top(26.0), app.folder.display().to_string(), Face::Bold, 17.0, ink::AMBER));
        r.top(10.0);
        out.push(words(
            r.top(22.0),
            "Is this the project you meant? Setting it up adds one small file, .sue-no-decks.toml.".into(),
            Face::Mono,
            14.0,
            ink::DIM,
        ));
        r.top(14.0);
        let mut keys = r.top(46.0);
        let key = |at: Rect, act, label: &str, lit| Widget {
            at: at.inset(3.0),
            act,
            look: Look::Key { label: label.into(), tag: String::new(), lit, tone: Tone::Green, dead: false },
        };
        out.push(key(keys.left(330.0), Act::UseFolder, "YES, SET UP A DECK HERE", true));
        out.push(key(keys.left(330.0), Act::PickFolder, "NO, CHOOSE A FOLDER", false));
        r.top(16.0);
        if !app.config.recent.is_empty() {
            out.push(words(r.top(26.0), "OR GO BACK TO".into(), Face::Tube, TITLE, ink::PHOSPHOR));
        }
        let mut log = r.bottom(40.0);
        let rows = r.top((r.h - 6.0).min(200.0));
        for (i, p) in app.config.recent.iter().enumerate().take(8) {
            let home = std::env::var("HOME").unwrap_or_default();
            let label = p.display().to_string();
            let label = label.strip_prefix(&home).filter(|_| !home.is_empty()).map_or(label.clone(), |s| format!("~{s}"));
            out.push(key(rows.cell(i, 2, 4), Act::Recent(i), &label, false));
        }
        if let Some(e) = app.console.last() {
            let text = format!("[{}] {}", e.origin.label(), e.text);
            let color = if e.level == Level::Fault { ink::RED } else { ink::DIM };
            out.push(words(log.top(24.0), text, Face::Mono, 13.0, color));
        }
    }

    fn head(&self, app: &App, out: &mut Vec<Widget>) {
        let whole = self.page == Page::Whole;
        let mut r = Rect::new(20.0, 16.0, self.w - 40.0, 52.0);
        let mut put = |at: Rect, act, look| out.push(Widget { at, act, look });
        put(r.left(230.0), Act::Nothing, Look::Words { text: "SUE-NO-DECKS".into(), face: Face::Tube, size: 52.0, color: ink::BRIGHT, middle: false });
        let name = app.project.as_ref().map(|p| p.name()).unwrap_or_default();
        put(r.left(250.0), Act::Nothing, Look::Words { text: name, face: Face::Bold, size: 17.0, color: ink::AMBER, middle: false });

        let (label, lit, tone) = match app.wire {
            Wire::Out => ("SIGN IN TO SUNO", false, Tone::Amber),
            Wire::Waiting => ("WAITING FOR SUNO", true, Tone::Amber),
            Wire::On => ("SUNO CONNECTED", true, Tone::Green),
        };
        put(r.right(184.0).inset(7.0), Act::SignIn, Look::Key { label: label.into(), tag: String::new(), lit, tone, dead: false });
        let bar = if whole { 166.0 } else { 142.0 };
        for (name, g) in [("CLAUDE WEEK", app.limits.week), ("CLAUDE 5-HOUR", app.limits.five_hour)] {
            let used = g.map_or(0.0, |g| g.used as f32);
            let tone = if used >= 90.0 {
                Tone::Red
            } else if used >= 75.0 {
                Tone::Amber
            } else {
                Tone::Green
            };
            let value = g.map_or("NO READING".into(), |g| format!("{:.0}% USED", g.used));
            put(r.right(bar).inset(5.0), Act::Nothing, Look::Bar { name, value, fill: used / 100.0, tone });
        }
        let spent = app.ledger.spent_today();
        put(r.right(134.0).inset(5.0), Act::Balance, Look::Readout { name: "SPENT TODAY", value: spent.to_string(), tone: Tone::Amber });
        let downloads = app.downloads.map_or("--".into(), |c| c.to_string());
        put(r.right(144.0).inset(5.0), Act::Balance, Look::Readout { name: "DOWNLOADS LEFT", value: downloads, tone: Tone::Green });
        let left = app.credits.map_or("----".into(), |c| c.to_string());
        put(r.right(144.0).inset(5.0), Act::Balance, Look::Readout { name: "CREDITS LEFT", value: left, tone: Tone::Green });
        if !whole {
            return;
        }
        let on_air = app.recorder.is_some();
        put(r.right(74.0), Act::Nothing, Look::Lamp { name: "ARMED", lit: app.armed, tone: Tone::Amber });
        put(r.right(74.0), Act::Nothing, Look::Lamp { name: "REC", lit: on_air, tone: Tone::Red });
        put(r.right(74.0), Act::Nothing, Look::Lamp { name: "SENDING", lit: app.firing, tone: Tone::Amber });
    }

    fn cells(at: Rect, size: f32, fonts: &Fonts, scale: f32) -> (usize, usize, f32, f32) {
        let cw = fonts.advance(Face::Mono, size * scale) / scale;
        let lh = size * 1.4;
        (((at.w - 14.0) / cw).max(4.0) as usize, ((at.h - 8.0) / lh).max(1.0) as usize, cw, lh)
    }

    pub fn text(&self, at: Rect, field: Field, e: &Editor, focus: bool, hint: &'static str, fonts: &Fonts) -> Widget {
        let size = size_of(field);
        let (cols, lines, ..) = Self::cells(at, size, fonts, self.scale);
        let all = e.rows(cols);
        let (skip_row, skip_col) = if e.single { (0, e.scroll) } else { (e.scroll.min(all.len() - 1), 0) };
        let shown = all.iter().enumerate().skip(skip_row).take(lines);
        let rows = shown.clone().map(|(_, r)| e.text[r.clone()].chars().skip(skip_col).take(cols).collect()).collect();
        let sel = e.selection();
        let marked = if sel.is_empty() {
            Vec::new()
        } else {
            shown
                .filter_map(|(i, r)| {
                    let (a, b) = (sel.start.max(r.start), sel.end.min(r.end));
                    let col = |at: usize| e.text[r.start..at].chars().count().saturating_sub(skip_col).min(cols);
                    (a <= b && sel.start <= r.end && sel.end > r.start).then(|| (i - skip_row, col(a), col(b) + usize::from(sel.end > r.end)))
                })
                .collect()
        };
        let (row, col) = e.place(&all, e.at);
        let seen = row >= skip_row && row < skip_row + lines && col >= skip_col;
        let cursor = (focus && seen).then(|| (row - skip_row, (col - skip_col).min(cols)));
        Widget { at, act: Act::Focus(field), look: Look::Text { rows, cursor, marked, hint: if e.text.is_empty() { hint } else { "" }, size } }
    }

    /// Which letter is under a point in a text box.
    pub fn letter(&self, at: Rect, field: Field, e: &Editor, p: (f32, f32), fonts: &Fonts) -> usize {
        let (cols, _, cw, lh) = Self::cells(at, size_of(field), fonts, self.scale);
        let rows = e.rows(cols);
        let row = ((p.1 - at.y - 4.0) / lh).max(0.0) as usize;
        let col = ((p.0 - at.x - 7.0) / cw).round().max(0.0) as usize;
        if e.single { e.offset(&rows, 0, col + e.scroll) } else { e.offset(&rows, row + e.scroll, col) }
    }

    pub fn grid(&self, at: Rect, field: Field, fonts: &Fonts) -> (usize, usize) {
        let c = Self::cells(at, size_of(field), fonts, self.scale);
        (c.0, c.1)
    }

    fn script(&self, app: &App, fonts: &Fonts, mut r: Rect, out: &mut Vec<Widget>) {
        let is = |f| app.focus == Some(f);
        out.push(self.text(r.top(30.0), Field::Title, &app.title, is(Field::Title), "Title", fonts));
        r.top(6.0);
        let marks = r.bottom(84.0);
        r.bottom(6.0);
        let hint = "Write or paste the words here. Green keys below put in the parts of the song, blue ones say how it should sound.";
        out.push(self.text(r, Field::Script, &app.script, is(Field::Script), hint, fonts));
        for (i, s) in board::SECTIONS.iter().enumerate() {
            out.push(key(marks.cell(i, 5, 3).inset(2.0), Act::Section(i), s, false, Tone::Green, false));
        }
        let n = board::SECTIONS.len();
        for (i, c) in board::CUES.iter().enumerate() {
            out.push(key(marks.cell(n + i, 5, 3).inset(2.0), Act::Cue(i), c, false, Tone::Blue, false));
        }
        out.push(key(marks.cell(n + board::CUES.len(), 5, 3).inset(2.0), Act::Guide(Guide::Step(DIRECTIONS)), "MORE..", false, Tone::Blue, false));
    }

    fn deck(app: &App, d: usize, mut r: Rect, ops: &[(&'static str, Act)], cols: usize, out: &mut Vec<Widget>) {
        let k = &app.decks[d];
        let rows = ops.len().div_ceil(cols);
        let keys = r.bottom(rows as f32 * if app.page == Page::Whole { 33.0 } else { 38.0 });
        r.bottom(6.0);
        let rec = app.recorder.as_ref().filter(|r| r.deck == d);
        let play = app.player.as_ref().filter(|p| p.deck == d);
        let note = match app.mics.get(app.mic) {
            Some(m) => {
                let ch = if app.channel == 0 { "channels 1+2".to_string() } else { format!("channel {}", app.channel) };
                format!("REC MIC records {}, {ch}, onto this deck.", m.name.replace(" Analog Stereo", ""))
            }
            None => "No microphone found. Press INPUT to look again.".into(),
        };
        let note =
            if k.clip.is_empty() { format!("Empty. Double-click a sound in FILES, press LOAD, or drop one here. {note}") } else { String::new() };
        let tape = rec.map(|r| ((r.seconds() * 10.0).floor() / 10.0, (r.level().min(1.0) * 100.0) as u32));
        let wave = Look::Wave {
            deck: d,
            version: k.version,
            name: k.name.clone(),
            mark: k.mark,
            head: (!k.clip.is_empty()).then(|| app.line(d)),
            tape,
            active: app.active == d,
            note,
        };
        // The dial beside the wave, the number under it. They are one control.
        let speed = r.bottom(34.0);
        speed_line(app, d, speed, out);
        r.bottom(3.0);
        let side = r.right(104.0);
        r.right(4.0);
        let look = Look::Knob { name: "SPEED", value: format!("{:.0} %", k.pace.speed * 100.0), turn: crate::pace::turn(k.pace.speed) };
        out.push(Widget { at: side, act: Act::Speed(d), look });
        out.push(Widget { at: r, act: Act::Wave(d), look: wave });
        let cut = !k.selection().is_empty();
        for (i, &(label, act)) in ops.iter().enumerate() {
            let at = keys.cell(i, cols, rows).inset(2.0);
            let Act::Deck(on, op) = act else {
                let dead = matches!(act, Act::Send(_)) && k.clip.is_empty();
                out.push(key(at, act, label, false, if matches!(act, Act::Send(_)) { Tone::Blue } else { Tone::Green }, dead));
                continue;
            };
            let (label, lit, tone) = match op {
                Op::Rec => (if rec.is_some() { "STOP REC" } else { label }, rec.is_some(), Tone::Red),
                Op::Play => (if play.is_some() { "PAUSE" } else { label }, play.is_some(), Tone::Green),
                Op::In | Op::Out | Op::PlayCut | Op::Keep | Op::ToPad | Op::Trim | Op::Cut => (label, false, Tone::Amber),
                _ => (label, false, Tone::Green),
            };
            let dead = on == d && !cut && matches!(op, Op::PlayCut | Op::Keep | Op::ToPad | Op::Trim | Op::Cut);
            out.push(key(at, act, label, lit, tone, dead));
        }
    }

    /// The folder on show, and the keys for what is picked in it.
    fn files(&self, app: &App, fonts: &Fonts, mut r: Rect, name: f32, out: &mut Vec<Widget>) {
        let f = &app.files;
        let mut head = r.top(30.0);
        head.left(name);
        let cw = fonts.advance(Face::Mono, 13.0 * self.scale) / self.scale;
        let home = std::env::var("HOME").unwrap_or_default();
        let dir = f.dir.display().to_string();
        let dir = dir.strip_prefix(&home).filter(|_| !home.is_empty()).map_or(dir.clone(), |s| format!("~{s}"));
        // The end of a long path says more than its start.
        let (n, room) = (dir.chars().count(), (head.w / cw) as usize);
        let dir = if n > room { format!("..{}", dir.chars().skip(n + 2 - room.max(2)).collect::<String>()) } else { dir };
        out.push(Widget {
            at: head,
            act: Act::Nothing,
            look: Look::Words { text: dir, face: Face::Mono, size: 13.0, color: ink::AMBER, middle: false },
        });
        let places = r.top(32.0);
        for (i, name) in PLACES.iter().enumerate() {
            let at = |p: &str| app.project.as_ref().is_some_and(|x| f.dir == x.root.join(p));
            let lit = match *name {
                "UP" | "HOME" => false,
                "PROJECT" => at(""),
                n => at(&n.to_lowercase()),
            };
            out.push(key(places.cell(i, PLACES.len(), 1).inset(2.0), Act::Place(i), name, lit, Tone::Green, false));
        }
        r.top(3.0);
        let keys = r.bottom(33.0);
        r.bottom(3.0);
        let picked = app.file();
        let sound = picked.is_some_and(|p| p.kind == Kind::Sound);
        for (i, (label, act, dead)) in
            [("TO DECK A", Act::FileDeck(0), !sound), ("TO DECK B", Act::FileDeck(1), !sound), ("OPEN", Act::FileOpen, picked.is_none())]
                .into_iter()
                .enumerate()
        {
            out.push(key(keys.cell(i, 3, 1).inset(2.0), act, label, false, Tone::Green, dead));
        }
        let lines = (r.h / 24.0).max(1.0) as usize;
        let from = f.scroll.min(f.all.len().saturating_sub(lines));
        for i in 0..lines {
            let at = Rect::new(r.x, r.y + i as f32 * r.h / lines as f32, r.w, r.h / lines as f32);
            let (act, look) = match f.all.get(from + i) {
                Some(e) => {
                    let look =
                        Look::Song { title: e.name.clone(), facts: e.size(), hear: e.label(), picked: f.picked == Some(from + i), playing: false };
                    (Act::File(from + i), look)
                }
                None => {
                    let text = if i == 0 { f.nothing() } else { "" };
                    (Act::Nothing, Look::Words { text: text.into(), face: Face::Mono, size: 13.0, color: ink::FAINT, middle: false })
                }
            };
            out.push(Widget { at, act, look });
        }
    }

    /// Splitting a song and writing down its notes.
    fn score(app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        let d = app.on();
        let busy = app.ear.is_some();
        let empty = app.decks[d].clip.is_empty();
        let keys = r.bottom(34.0);
        let page = app.page != Page::Whole;
        let label = match (app.ear_asked, page) {
            (true, _) => "FETCH 136 MB",
            (_, true) => "A WHOLE SONG",
            _ => ["SPLIT + SCORE A", "SPLIT + SCORE B"][d],
        };
        let cells = [
            (Act::Score(true), label, app.ear_asked, Tone::Green, busy || empty),
            (Act::Score(false), if page { "ONE INSTRUMENT" } else { ["SCORE A ONLY", "SCORE B ONLY"][d] }, false, Tone::Green, busy || empty),
            (Act::ScoreStop, "STOP", false, Tone::Red, !busy),
        ];
        let mut row = keys;
        for ((act, label, lit, tone, dead), w) in cells.into_iter().zip([0.42, 0.36, 0.22]) {
            out.push(key(row.left(keys.w * w).inset(2.0), act, label, lit, tone, dead));
        }
        r.bottom(3.0);
        let look = match &app.ear {
            Some(w) => Look::Seek { title: w.step.clone(), time: format!("{:.0}%", w.done * 100.0), at: (w.done * 500.0).round() / 500.0 },
            None => {
                let text = if app.ear_asked {
                    "Splitting needs a free helper file, fetched once. Press again to fetch it and begin."
                } else if page {
                    "A WHOLE SONG is split into voice, guitar, bass, piano and drums first, which can take four times as long as the music lasts. ONE INSTRUMENT is for a recording of just one, and takes seconds. You get tab for TuxGuitar, sheet music, and MIDI."
                } else {
                    "Voice, guitar, bass, piano and drums, each as sound and as notes, for TuxGuitar, MuseScore and mixing programs."
                };
                Look::Words { text: text.into(), face: Face::Mono, size: 13.0, color: ink::DIM, middle: false }
            }
        };
        out.push(Widget { at: r, act: Act::Nothing, look });
    }

    fn rack(app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        let mic = app.mics.get(app.mic);
        let input = r.left(168.0);
        let name = mic.map_or("NO INPUT FOUND".into(), |m| m.name.replace(" Analog Stereo", "").chars().take(26).collect::<String>());
        out.push(key(input.cell(0, 1, 2).inset(2.0), Act::Mic, &format!("INPUT: {name}"), mic.is_some(), Tone::Green, false));
        let ch = if app.channel == 0 { "CHANNEL 1+2".to_string() } else { format!("CHANNEL {}", app.channel) };
        let of = mic.map_or(String::new(), |m| format!(" OF {}", m.channels));
        out.push(key(input.cell(1, 1, 2).inset(2.0), Act::Channel, &(ch + &of), false, Tone::Green, mic.is_none()));
        let side = r.right(132.0);
        for (i, (label, act)) in
            [("APPLY TO A", Act::Deck(0, Op::Voice)), ("APPLY TO B", Act::Deck(1, Op::Voice)), ("RESET", Act::Rest)].into_iter().enumerate()
        {
            out.push(key(side.cell(i, 1, 3).inset(2.0), act, label, false, Tone::Green, false));
        }
        let mut voice = app.voice;
        for (i, k) in KNOBS.iter().enumerate() {
            let v = *(k.get)(&mut voice);
            let look = Look::Knob { name: k.name, value: (k.show)(v), turn: (v - k.low) / (k.high - k.low) };
            out.push(Widget { at: r.cell(i, KNOBS.len(), 1).inset(1.0), act: Act::Knob(i), look });
        }
    }

    fn style(&self, app: &App, fonts: &Fonts, mut r: Rect, out: &mut Vec<Widget>) {
        let cols = if r.w < 760.0 { 5 } else { 6 };
        let typed = r.top(30.0);
        r.top(3.0);
        let sent = r.bottom(40.0);
        let rows: usize = board::BANKS.iter().map(|b| b.words.len().div_ceil(cols)).sum();
        let name = 19.0;
        let high = ((r.h - name * board::BANKS.len() as f32) / rows as f32).min(34.0);
        for (b, bank) in board::BANKS.iter().enumerate() {
            let look = Look::Words { text: format!("{} WORDS", bank.name), face: Face::Tube, size: 17.0, color: ink::AMBER, middle: false };
            out.push(Widget { at: r.top(name), act: Act::Nothing, look });
            let n = bank.words.len().div_ceil(cols);
            let g = r.top(high * n as f32);
            for (i, w) in bank.words.iter().enumerate() {
                // With what stands in front of it, so it reads as it is sent.
                let layer = app.tags.iter().find(|t| words::split(t).2 == *w);
                let (on, w) = (layer.is_some(), layer.map_or(*w, |l| l.as_str()));
                out.push(key(g.cell(i, cols, n).inset(1.5), Act::Tag(b, i), w, on, Tone::Green, false));
            }
        }
        let text = app.style_text();
        let text = if text.is_empty() {
            "What Suno will be told appears here. The keys are only shortcuts for common words.".into()
        } else {
            format!("SENT AS: {text}")
        };
        out.push(Widget { at: sent, act: Act::Nothing, look: Look::Words { text, face: Face::Mono, size: SMALL, color: ink::DIM, middle: false } });
        out.push(self.text(
            typed,
            Field::Style,
            &app.style,
            app.focus == Some(Field::Style),
            "Type any style you like, or press the keys below for common words",
            fonts,
        ));
    }

    /// The account's songs, and the player for them.
    fn songs(&self, app: &App, fonts: &Fonts, mut r: Rect, name: f32, out: &mut Vec<Widget>) {
        let mut put = |at: Rect, act, label: &str, tag: &str, lit, tone, dead| {
            out.push(Widget { at: at.inset(2.0), act, look: Look::Key { label: label.into(), tag: tag.into(), lit, tone, dead } });
        };
        let mut head = r.top(30.0);
        head.left(name);
        put(head.right(120.0), Act::Sync, if app.syncing { "READING" } else { "REFRESH" }, "", app.syncing, Tone::Green, app.wire != Wire::On);
        let count = head.right(104.0);
        r.top(3.0);
        let song = app.picked();
        let how = song.map(|s| hear(app, s));
        let none = song.is_none();
        let keys = r.bottom(31.0);
        let playing = app.player.as_ref().filter(|p| p.deck == 2);
        let same = app.track.as_ref().map(|t| &t.id) == app.song.as_ref();
        let (get, tag) = match how {
            Some("HERE") => ("ON THIS PC", ""),
            Some("FREE") => ("FETCH", "FREE"),
            _ if app.locked.is_some() && app.locked == app.song => ("USE 1 DOWNLOAD", ""),
            _ => ("DOWNLOAD", "ASKS"),
        };
        let web = how == Some("1 DL");
        let cells: [(Act, &str, &str, bool, Tone, bool); 7] = [
            (Act::SongStep(true), "PREV", "", false, Tone::Green, false),
            (Act::SongPlay, if playing.is_some() && same { "PAUSE" } else { "PLAY" }, "", playing.is_some(), Tone::Green, none || web),
            (Act::SongStop, "STOP", "", false, Tone::Green, playing.is_none()),
            (Act::SongStep(false), "NEXT", "", false, Tone::Green, false),
            (Act::SongOpen, "OPEN ON SUNO", "", web, Tone::Green, none),
            (Act::SongGet, get, tag, app.locked.is_some(), Tone::Amber, none || how == Some("HERE")),
            (Act::SongDeck(0), "TO DECK A", "", false, Tone::Green, none || web),
        ];
        let widths = [0.10, 0.11, 0.10, 0.10, 0.18, 0.21, 0.20];
        let mut row = keys;
        for ((act, label, tag, lit, tone, dead), w) in cells.into_iter().zip(widths) {
            put(row.left(keys.w * w), act, label, tag, lit, tone, dead);
        }
        r.bottom(3.0);
        let time = |f: usize| format!("{}:{:02}", f / RATE as usize / 60, f / RATE as usize % 60);
        let look = match &app.track {
            Some(t) => {
                let (at, all) = (playing.map_or(t.at, |p| p.at()), t.clip.frames.len().max(1));
                Look::Seek {
                    title: t.title.clone(),
                    time: format!("{} / {}", time(at), time(all)),
                    at: (at as f32 / all as f32 * 500.0).round() / 500.0,
                }
            }
            None => Look::Seek { title: "Nothing in the player".into(), time: String::new(), at: 0.0 },
        };
        out.push(Widget { at: r.bottom(34.0), act: Act::Seek, look });
        r.bottom(3.0);
        let songs = app.songs();
        let high = 24.0;
        let lines = (r.h / high).max(1.0) as usize;
        let from = app.song_scroll.min(songs.len().saturating_sub(lines));
        for i in 0..lines {
            let at = Rect::new(r.x, r.y + i as f32 * r.h / lines as f32, r.w, r.h / lines as f32);
            let (act, look) = match songs.get(from + i) {
                Some(s) => {
                    let day = s.created_at.get(..10).unwrap_or("");
                    let look = Look::Song {
                        title: if s.title.is_empty() { "Untitled".into() } else { s.title.clone() },
                        facts: format!("{:<9}{:>6}  {day}", s.model, s.clock()),
                        hear: hear(app, s),
                        picked: app.song.as_ref() == Some(&s.id),
                        playing: playing.is_some() && app.track.as_ref().is_some_and(|t| t.id == s.id),
                    };
                    (Act::Song(from + i), look)
                }
                None => {
                    let text = match (i, app.wire, songs.is_empty()) {
                        (0, Wire::On, true) if app.syncing => "Reading your songs from Suno. This takes a few seconds the first time.",
                        (0, Wire::On, true) => "No songs match.",
                        (0, _, true) => "Your Suno songs appear here after SIGN IN, and stay listed when you are offline.",
                        _ => "",
                    };
                    (Act::Nothing, Look::Words { text: text.into(), face: Face::Mono, size: 13.0, color: ink::FAINT, middle: false })
                }
            };
            out.push(Widget { at, act, look });
        }
        let text = format!("{} SONGS", songs.len());
        out.push(Widget { at: count, act: Act::Nothing, look: Look::Words { text, face: Face::Mono, size: SMALL, color: ink::DIM, middle: true } });
        head.w -= 4.0;
        out.push(self.text(head.inset(1.0), Field::Search, &app.search, app.focus == Some(Field::Search), "Search your songs", fonts));
    }

    fn suno(app: &App, r: Rect, out: &mut Vec<Widget>) {
        let live = app.wire == Wire::On && !app.tools.is_empty();
        let n = if live { app.tools.len() } else { board::DOCUMENTED.len() };
        // The fewest columns that keep the keys tall enough to read, however many tools there are.
        let cols = (4..=7).find(|c| r.h / n.div_ceil(*c) as f32 >= 21.0).unwrap_or(7);
        let rows = n.div_ceil(cols);
        let at = Rect { h: r.h.min(rows as f32 * 40.0), ..r };
        for i in 0..n {
            let cell = at.cell(i, cols, rows).inset(1.5);
            out.push(if live {
                let t = &app.tools[i];
                let p = price::of(t, &app.costs, &app.ledger);
                // The colour says it before the words do: green looks, blue changes, amber spends.
                let tone = match p.kind {
                    Cost::Free => Tone::Green,
                    Cost::Changes => Tone::Blue,
                    Cost::Spends => Tone::Amber,
                };
                let tag = if p.kind == Cost::Spends { p.tag } else { String::new() };
                Widget {
                    at: cell,
                    act: Act::Tool(i),
                    look: Look::Key { label: board::short(&t.name), tag, lit: app.tool == Some(i), tone, dead: false },
                }
            } else {
                key(cell, Act::Documented(i), board::DOCUMENTED[i], false, Tone::Amber, true)
            });
        }
    }

    fn patch(&self, app: &App, fonts: &Fonts, mut r: Rect, out: &mut Vec<Widget>) {
        let mut side = r.right((r.w * 0.36).min(330.0));
        side.left(10.0);
        let tool = app.tool.and_then(|i| app.tools.get(i));
        let hint = "Pick a key on the Suno board. Its settings appear here, already filled from the desk. Nothing is sent until SEND.";
        out.push(self.text(r, Field::Patch, &app.patch, app.focus == Some(Field::Patch), hint, fonts));
        let p = tool.map(|t| price::of(t, &app.costs, &app.ledger));
        let free = p.as_ref().is_some_and(|p| p.kind == Cost::Free);
        let send = side.bottom(40.0);
        let arm = side.bottom(36.0);
        let name = tool.map_or("NOTHING PICKED".into(), |t| board::short(&t.name));
        let mut words = |at, text: String, face, size, color| {
            out.push(Widget { at, act: Act::Nothing, look: Look::Words { text, face, size, color, middle: false } })
        };
        words(side.top(24.0), name, Face::Tube, 22.0, ink::BRIGHT);
        let why = p.as_ref().map_or("The price shows here before you send anything.".into(), |p| p.why.clone());
        words(side, why, Face::Mono, 13.0, if p.as_ref().is_some_and(|p| p.kind == Cost::Spends) { ink::AMBER } else { ink::DIM });
        let ready = tool.is_some() && (free || app.armed) && !app.firing;
        let arm_says = if free {
            "NO NEED TO ARM"
        } else if app.armed {
            "ARMED FOR ONE SEND"
        } else {
            "1. ARM"
        };
        out.push(key(arm.inset(2.0), Act::Arm, arm_says, app.armed, Tone::Amber, free || tool.is_none()));
        let label = if app.firing {
            "SENDING"
        } else if free {
            "SEND"
        } else {
            "2. SEND"
        };
        let tag = p.map_or(String::new(), |p| p.tag);
        out.push(Widget {
            at: send.inset(2.0),
            act: Act::Fire,
            look: Look::Key { label: label.into(), tag, lit: ready, tone: Tone::Amber, dead: !ready },
        });
    }

    fn console(&self, app: &App, fonts: &Fonts, r: Rect, out: &mut Vec<Widget>) {
        let (cols, lines, ..) = Self::cells(r, SMALL, fonts, self.scale);
        let cols = cols.saturating_sub(18).max(10);
        let mut rows = Vec::new();
        let mut skip = app.console_back;
        // From the newest back, until the glass is full.
        'all: for e in app.console.iter().rev() {
            let parts = wrap(&e.text, cols);
            for (i, p) in parts.iter().enumerate().rev() {
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
                let head = (i == 0).then(|| (e.time.clone(), e.origin));
                rows.push((head, e.level, e.text[p.clone()].to_string()));
                if rows.len() == lines {
                    break 'all;
                }
            }
        }
        rows.reverse();
        out.push(Widget { at: r, act: Act::Console, look: Look::Console { rows, back: app.console_back > 0 } });
    }

    // ---- drawing --------------------------------------------------------------

    /// Everything that never changes until the window does.
    /// The bare wall, which is the same behind every page.
    pub fn wall(&self, pix: Pixmap, fonts: &Fonts) -> Pixmap {
        let mut p = Painter::new(pix, fonts, self.scale, (0.0, 0.0));
        let all = Rect::new(0.0, 0.0, self.w + 1.0, self.h + 1.0);
        p.shade(all, 0.0, (34, 33, 30), (22, 21, 19));
        p.wear(all, 3, 22);
        p.pix
    }

    /// What hangs on the wall.
    pub fn chrome(&self, app: &App, wall: Pixmap, fonts: &Fonts) -> Pixmap {
        let mut p = Painter::new(wall, fonts, self.scale, (0.0, 0.0));
        let plates = self.plates(app);
        if app.project.is_some() && self.page == Page::Whole {
            let names = [
                "YOUR SOUND   ON THIS COMPUTER, FREE",
                "WORDS FOR A NEW SUNO SONG   THEY DON'T CHANGE THE SOUND ON YOUR DECKS",
                "SUNO   ONLINE. AMBER SPENDS, BLUE CHANGES YOUR ACCOUNT, GREEN IS FREE",
            ];
            for ((z, name), (deep, light)) in
                self.zones().into_iter().zip(names).zip([((36, 46, 28), ink::PHOSPHOR), ((62, 44, 22), ink::AMBER), ((62, 44, 22), ink::AMBER)])
            {
                p.fill(z, 9.0, deep, 1.0);
                p.outline(z, 9.0, 1.6, light, 0.75);
                p.fill(Rect::new(z.x, z.y, z.w, 28.0), 9.0, light, 0.20);
                p.text(z.x + 14.0, z.y + 21.0, Face::Tube, 23.0, 1.0, blend(light, ink::TEXT, 0.35), name);
            }
        }
        // The rail the panels hang from: bare steel that has rusted.
        p.shade(Rect::new(0.0, 0.0, self.w + 1.0, 9.0), 0.0, (104, 96, 82), (44, 38, 31));
        p.wear(Rect::new(0.0, 0.0, self.w + 1.0, 9.0), 11, 90);
        p.fill(Rect::new(0.0, 9.0, self.w + 1.0, 2.0), 0.0, ink::VOID, 0.8);
        for (n, q) in plates.iter().enumerate() {
            let (r, seed) = (q.at, n as u32 * 97 + (q.at.x + q.at.y * 3.0) as u32);
            p.fill(Rect::new(r.x + 1.0, r.y + 4.0, r.w + 1.0, r.h), 4.0, ink::VOID, 0.85);
            p.shade(r, 4.0, ink::STEEL, ink::STEEL_DARK);
            p.wear(r.inset(1.0), seed, 26);
            p.outline(r, 4.0, 1.4, (30, 30, 26), 0.9);
            p.line((r.x + 4.0, r.y + 1.6), (r.x + r.w - 4.0, r.y + 1.6), 1.0, (212, 208, 184), 0.30);
            p.line((r.x + 1.6, r.y + 4.0), (r.x + 1.6, r.y + r.h - 4.0), 1.0, (212, 208, 184), 0.14);
            p.chips(r, seed, ((r.w + r.h) / 34.0) as usize);
            for (i, (cx, cy)) in [(9.0, 9.0), (r.w - 9.0, 9.0), (9.0, r.h - 9.0), (r.w - 9.0, r.h - 9.0)].into_iter().enumerate() {
                p.screw((r.x + cx, r.y + cy), seed + i as u32);
            }
            if q.name.is_empty() {
                continue;
            }
            let online = matches!(q.name, "SCRIPT" | "STYLE" | "YOUR SONGS" | "3  MAKE IT" | "3  MAKE MY SUNO VOICE" | "SUNO BOARD" | "PATCH BAY");
            // An engraved strip, black with bone letters, riveted on. The lamp says where the work is
            // done: green here, amber at Suno.
            let w = fonts.width(Face::Tube, TITLE, 0.6, q.name) + 50.0;
            let strip = Rect::new(r.x + 20.0, r.y + 5.0, w, 20.0);
            p.fill(Rect::new(strip.x + 1.0, strip.y + 1.6, strip.w, strip.h), 2.0, ink::VOID, 0.55);
            p.shade(strip, 2.0, (40, 37, 33), (24, 22, 20));
            p.line((strip.x + 2.0, strip.y + 0.8), (strip.x + strip.w - 2.0, strip.y + 0.8), 0.8, ink::TEXT, 0.22);
            p.jewel((strip.x + 14.0, strip.y + 10.0), 3.6, if online { ink::AMBER } else { ink::PHOSPHOR }, true);
            p.text(strip.x + 29.0, strip.y + 15.4, Face::Tube, TITLE, 0.6, ink::TEXT, q.name);
        }
        p.pix
    }

    /// The part of the window a widget may touch, in pixels: room for its glow included.
    pub fn pixels(&self, w: &Widget, size: (u32, u32)) -> (u32, u32, u32, u32) {
        let pad = if matches!(w.look, Look::Key { .. }) { 1.5 } else { 0.0 };
        let s = self.scale;
        let x = ((w.at.x - pad) * s).floor().max(0.0) as u32;
        let y = ((w.at.y - pad) * s).floor().max(0.0) as u32;
        let right = (((w.at.x + w.at.w + pad) * s).ceil() as u32).min(size.0);
        let low = (((w.at.y + w.at.h + pad) * s).ceil() as u32).min(size.1);
        (x, y, right.saturating_sub(x), low.saturating_sub(y))
    }

    pub fn draw(&self, app: &App, w: &Widget, p: &mut Painter) {
        let r = w.at;
        match &w.look {
            Look::Key { label, tag, lit, tone, dead } => draw_key(p, r, label, tag, *lit, *tone, *dead),
            Look::Song { title, facts, hear, picked, playing } => {
                p.fill(Rect { h: r.h - 1.0, ..r }, 2.0, if *picked { ink::LOW } else { ink::GLASS }, if *picked { 0.95 } else { 0.9 });
                let base = r.y + r.h / 2.0 + 4.5;
                let cw = p.fonts.advance(Face::Mono, 13.0 * self.scale) / self.scale;
                let facts_w = facts.chars().count() as f32 * cw;
                let tone = if *hear == "1 DL" { ink::AMBER } else { ink::BRIGHT };
                p.text(r.x + 8.0, base, Face::Bold, 12.5, 0.0, tone, if *playing { "PLAY" } else { hear });
                let left = if hear.is_empty() && !*playing { 8.0 } else { 54.0 };
                let room = ((r.w - left - 8.0 - facts_w - 20.0) / cw) as usize;
                p.text(r.x + left, base, Face::Mono, 13.0, 0.0, ink::TEXT, &cut(title, room));
                p.text(r.x + r.w - 8.0 - facts_w, base, Face::Mono, 13.0, 0.0, if *picked { ink::TEXT } else { ink::DIM }, facts);
            }
            Look::Tile(t) => self.draw_tile(p, r, t),
            Look::Sheet(t) => self.draw_sheet(p, r, t),
            Look::Pad(t) => self.draw_pad(p, r, t),
            Look::Lane { name, quiet, level } => self.draw_lane(p, r, name, *quiet, *level),
            Look::Row(w) => self.draw_row(app, p, r, w),
            Look::Grid(g) => self.draw_grid(p, r, g),
            Look::Strip(s) => self.draw_strip(p, r, s),
            Look::Stompbox(s) => self.draw_stompbox(p, r, s),
            Look::Rig(c) => self.draw_rig(p, r, c),
            Look::Shelf(i, dead) => self.draw_shelf(p, r, *i, *dead),
            Look::Stage(s) => self.draw_stage(p, r, s),
            Look::Ruler { span, head, text, parts } => self.draw_ruler(p, r, *span, *head, text, parts),
            Look::Seek { title, time, at } => {
                glass(p, r, false);
                let cw = p.fonts.advance(Face::Mono, 13.0 * self.scale) / self.scale;
                let time_w = time.chars().count() as f32 * cw;
                p.text(r.x + 8.0, r.y + 16.0, Face::Bold, 13.0, 0.0, ink::TEXT, &cut(title, ((r.w - time_w - 30.0) / cw) as usize));
                p.text(r.x + r.w - 8.0 - time_w, r.y + 16.0, Face::Mono, 13.0, 0.0, ink::DIM, time);
                p.fill(Rect::new(r.x + 8.0, r.y + 23.0, r.w - 16.0, 5.0), 2.0, ink::LOW, 0.7);
                p.fill(Rect::new(r.x + 8.0, r.y + 23.0, (r.w - 16.0) * at, 5.0), 2.0, ink::BRIGHT, 1.0);
            }
            Look::Next(text, said) => {
                p.shade(r, 3.0, (24, 23, 20), (126, 121, 104));
                p.shade(r.inset(1.4), 3.0, (30, 25, 17), (46, 36, 22));
                let tag = Rect::new(r.x + 5.0, r.y + 5.0, 84.0, r.h - 10.0);
                let (light, glow, word) = match said {
                    None => ((255, 224, 164), ink::AMBER, "NEXT"),
                    Some(Level::Fault) => ((250, 170, 150), ink::RED, "NO"),
                    Some(_) => ((222, 244, 190), ink::BRIGHT, "DESK"),
                };
                p.glow(tag, 2.0, glow);
                p.shade(tag, 2.0, light, glow);
                p.label(tag, Face::Bold, 16.0, 0.5, ink::VOID, word);
                let size = 19.0_f32.min(19.0 * (r.w - 120.0) / p.fonts.width(Face::Bold, 19.0, 0.0, text));
                p.text(r.x + 104.0, r.y + r.h / 2.0 + size * 0.34, Face::Bold, size, 0.0, ink::TEXT, text);
            }
            Look::Card { title, text, tag, lit, dead } => {
                let tone = if tag.starts_with("ABOUT") { Tone::Amber } else { Tone::Green };
                draw_key(p, r, "", "", false, tone, *dead);
                if *lit {
                    p.glow(r.inset(1.0), 3.0, tone.ink().0);
                    p.outline(r.inset(1.0), 3.0, 2.4, tone.ink().1, 1.0);
                }
                let big = r.h > 90.0;
                let (pad, head, body) = card_text(p.fonts, r, title, text, tag);
                let mut y = r.y + if big { 58.0 } else { 24.0 };
                p.text(r.x + pad, y, Face::Tube, head, 1.0, if *dead { ink::FAINT } else { ink::BRIGHT }, title);
                let cols = ((r.w - pad * 2.0) / p.fonts.width(Face::Mono, body, 0.0, "0")) as usize;
                y += if big { 14.0 } else { 4.0 };
                for l in wrap(text, cols) {
                    y += body * 1.35;
                    p.text(r.x + pad, y, Face::Mono, body, 0.0, if *dead { ink::FAINT } else { ink::TEXT }, &text[l]);
                }
                if !tag.is_empty() {
                    // A wide, low card has no room under the text, so it goes at the other end.
                    let x = if r.h < 160.0 { r.x + r.w - 20.0 - p.fonts.width(Face::Bold, 16.0, 0.0, tag) } else { r.x + pad };
                    let y = if r.h < 160.0 { r.y + 50.0 } else { r.y + r.h - 20.0 };
                    p.text(x, y, Face::Bold, 16.0, 0.0, if tag.starts_with("ABOUT") { ink::AMBER } else { ink::BRIGHT }, tag);
                }
            }
            Look::Note(note) => {
                glass(p, r, false);
                let base = r.y + 21.0;
                let Some(n) = note else {
                    p.text(
                        r.x + 12.0,
                        base,
                        Face::Mono,
                        15.0,
                        0.0,
                        ink::FAINT,
                        "Point at anything to see what it does, where, and what it costs, before you press it.",
                    );
                    return;
                };
                let (place, light) = if n.online { ("SUNO", ink::AMBER) } else { ("THIS COMPUTER", ink::BRIGHT) };
                let mut x = r.x + 12.0;
                p.text(x, base, Face::Bold, 15.0, 0.0, light, place);
                x += p.fonts.width(Face::Bold, 15.0, 0.0, place) + 18.0;
                p.text(x, base, Face::Bold, 15.0, 0.0, if n.price.starts_with("FREE") { ink::BRIGHT } else { ink::AMBER }, &n.price);
                x += p.fonts.width(Face::Bold, 15.0, 0.0, &n.price) + 18.0;
                // A long sentence takes two smaller lines, never fewer words.
                let one = p.fonts.width(Face::Mono, 15.0, 0.0, &n.text) <= r.x + r.w - 12.0 - x;
                if one {
                    p.text(x, base, Face::Mono, 15.0, 0.0, ink::TEXT, &n.text);
                } else {
                    let cols = ((r.x + r.w - 12.0 - x) / p.fonts.width(Face::Mono, 12.0, 0.0, "0")) as usize;
                    let lines = wrap(&n.text, cols);
                    let down = if lines.len() == 1 { 7.0 } else { 0.0 };
                    for (i, l) in lines.into_iter().take(2).enumerate() {
                        p.text(x, r.y + 13.5 + down + i as f32 * 14.0, Face::Mono, 12.0, 0.0, ink::TEXT, &n.text[l]);
                    }
                }
            }
            Look::Knob { name, value, turn } => draw_knob(p, r, name, value, *turn),
            Look::Slide { name, value, turn } => draw_slide(p, r, name, value, *turn),
            Look::Text { rows, cursor, marked, hint, size } => {
                glass(p, r, cursor.is_some());
                let cw = p.fonts.advance(Face::Mono, size * self.scale) / self.scale;
                let lh = size * 1.4;
                for (row, a, b) in marked {
                    let m = Rect::new(r.x + 7.0 + *a as f32 * cw, r.y + 4.0 + *row as f32 * lh, (b - a) as f32 * cw, lh);
                    p.fill(m, 0.0, ink::LOW, 0.9);
                }
                for (i, t) in rows.iter().enumerate() {
                    crate::guide_desk::script_line(p, r.x + 7.0, r.y + 4.0 + i as f32 * lh + size, *size, t, 0..t.len());
                }
                if !hint.is_empty() {
                    let cols = ((r.w - 14.0) / cw) as usize;
                    for (i, l) in wrap(hint, cols).into_iter().enumerate() {
                        p.text(r.x + 7.0, r.y + 4.0 + i as f32 * lh + size, Face::Mono, *size, 0.0, ink::FAINT, &hint[l]);
                    }
                }
                if let Some((row, col)) = cursor {
                    p.fill(Rect::new(r.x + 7.0 + *col as f32 * cw - 0.8, r.y + 4.0 + *row as f32 * lh, 1.8, lh), 0.0, ink::BRIGHT, 1.0);
                }
            }
            Look::Wave { deck, version, name, mark, head, tape, active, note } => {
                self.draw_wave(app, p, r, *deck, *version, name, *mark, *head, *tape, *active, note)
            }
            Look::Readout { name, value, tone } => {
                glass(p, r, false);
                p.text(r.x + 7.0, r.y + 12.5, Face::Mono, 10.5, 0.6, ink::DIM, name);
                p.label(
                    Rect::new(r.x + 6.0, r.y + 14.0, r.w - 12.0, r.h - 16.0),
                    Face::Tube,
                    ((r.h - 14.0) * 1.06).min(29.0),
                    0.0,
                    tone.ink().1,
                    value,
                );
            }
            Look::Bar { name, value, fill, tone } => {
                glass(p, r, false);
                p.text(r.x + 7.0, r.y + 12.5, Face::Mono, 10.5, 0.6, ink::DIM, name);
                p.text(r.x + 7.0, r.y + 26.5, Face::Mono, 12.0, 0.0, tone.ink().1, value);
                let n = 20;
                for i in 0..n {
                    let seg = Rect::new(r.x + 7.0 + i as f32 * (r.w - 14.0) / n as f32, r.y + r.h - 10.0, (r.w - 14.0) / n as f32 - 1.5, 5.0);
                    let on = (i as f32 + 0.5) / (n as f32) < *fill;
                    p.fill(seg, 0.0, if on { tone.ink().0 } else { ink::LOW }, if on { 1.0 } else { 0.35 });
                }
            }
            Look::Lamp { name, lit, tone } => {
                let c = (r.x + r.w / 2.0, r.y + 17.0);
                p.jewel(c, 6.6, tone.ink().0, *lit);
                p.label(Rect::new(r.x, r.y + 33.0, r.w, 14.0), Face::Mono, 10.5, 0.8, ink::DIM, name);
            }
            Look::Console { rows, back } => {
                glass(p, r, false);
                let lh = SMALL * 1.4;
                for (i, (head, level, text)) in rows.iter().enumerate() {
                    let base = r.y + 4.0 + i as f32 * lh + SMALL;
                    if let Some((time, from)) = head {
                        p.text(r.x + 7.0, base, Face::Mono, SMALL, 0.0, ink::FAINT, time);
                        let color = match from {
                            Origin::Deck => ink::PHOSPHOR,
                            Origin::Suno => ink::AMBER,
                            Origin::Line => ink::BLUE,
                            Origin::Claude => ink::TEXT,
                        };
                        p.text(r.x + 7.0 + p.fonts.width(Face::Mono, SMALL, 0.0, "00:00:00 "), base, Face::Bold, SMALL, 0.0, color, from.label());
                    }
                    let color = match level {
                        Level::Info => ink::DIM,
                        Level::Good => ink::BRIGHT,
                        Level::Warn => ink::AMBER,
                        Level::Fault => (255, 112, 98),
                    };
                    p.text(r.x + 7.0 + p.fonts.width(Face::Mono, SMALL, 0.0, "00:00:00 CLAUDE  "), base, Face::Mono, SMALL, 0.0, color, text);
                }
                if *back {
                    p.fill(Rect::new(r.x + r.w - 118.0, r.y + r.h - 22.0, 112.0, 17.0), 2.0, ink::LOW, 1.0);
                    p.text(r.x + r.w - 112.0, r.y + r.h - 9.0, Face::Mono, 11.0, 0.0, ink::TEXT, "OLDER MESSAGES");
                }
            }
            Look::Words { text, face, size, color, middle } => {
                if *middle {
                    p.label(r, *face, *size, 0.0, *color, text);
                    return;
                }
                // Long text gets smaller before any of it is lost.
                let mut size = *size;
                let (rows, lh) = loop {
                    let cw = p.fonts.advance(*face, size * self.scale) / self.scale;
                    let rows = wrap(text, (r.w / cw) as usize);
                    let lh = size * 1.25;
                    if rows.len() as f32 * lh <= r.h || size < 6.0 {
                        break (rows, lh);
                    }
                    size -= 0.5;
                };
                let fit = ((r.h / lh) as usize).max(1);
                let high = lh * rows.len().min(fit) as f32;
                for (i, l) in rows.into_iter().take(fit).enumerate() {
                    p.text(r.x, r.y + (r.h - high) / 2.0 + i as f32 * lh + size * 0.92, *face, size, 0.0, *color, &text[l]);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_wave(
        &self,
        app: &App,
        p: &mut Painter,
        r: Rect,
        d: usize,
        version: u64,
        name: &str,
        mark: (usize, usize),
        head: Option<usize>,
        tape: Option<(f32, u32)>,
        active: bool,
        note: &str,
    ) {
        glass(p, r, active);
        let mid = r.y + r.h / 2.0 + 8.0;
        let half = r.h / 2.0 - 16.0;
        for i in 1..12 {
            let x = r.x + r.w * i as f32 / 12.0;
            p.line((x, r.y + 20.0), (x, r.y + r.h - 5.0), 0.6, ink::LOW, 0.4);
        }
        p.line((r.x + 4.0, mid), (r.x + r.w - 4.0, mid), 0.7, ink::LOW, 0.9);
        let clock = |f: usize| {
            let s = f as f32 / RATE as f32;
            format!("{}:{:05.2}", (s / 60.0) as u32, s % 60.0)
        };
        if let Some((seconds, level)) = tape {
            p.text(r.x + 12.0, mid - 6.0, Face::Tube, 42.0, 1.0, Tone::Red.ink().1, &format!("RECORDING {seconds:.1} S"));
            let n = 48;
            for i in 0..n {
                let x = r.x + 12.0 + i as f32 * (r.w - 24.0) / n as f32;
                let on = i * 100 / n < level as usize;
                let c = if i > n * 9 / 10 {
                    ink::RED
                } else if i > n * 7 / 10 {
                    ink::AMBER
                } else {
                    ink::PHOSPHOR
                };
                p.fill(Rect::new(x, mid + 14.0, (r.w - 24.0) / n as f32 - 2.0, 12.0), 1.0, c, if on { 1.0 } else { 0.18 });
            }
            return;
        }
        let k = &app.decks[d];
        let n = k.clip.frames.len();
        if n == 0 {
            let cols = ((r.w - 24.0) / p.fonts.width(Face::Mono, 14.0, 0.0, "0")) as usize;
            for (i, l) in wrap(note, cols).into_iter().enumerate() {
                p.text(r.x + 12.0, r.y + 38.0 + i as f32 * 20.0, Face::Mono, 14.0, 0.0, ink::DIM, &note[l]);
            }
            return;
        }
        let bars = (r.w * self.scale / 2.0) as usize;
        let mut cache = self.peaks.borrow_mut();
        if (cache[d].0, cache[d].1) != (version, bars) {
            cache[d] = (version, bars, k.clip.peaks(bars));
        }
        let x = |f: usize| r.x + r.w * f as f32 / n as f32;
        let (a, b) = (mark.0.min(mark.1), mark.0.max(mark.1));
        if a < b {
            p.fill(Rect::new(x(a), r.y + 19.0, x(b) - x(a), r.h - 23.0), 0.0, ink::AMBER, 0.17);
        }
        let step = r.w / bars as f32;
        for (i, v) in cache[d].2.iter().enumerate() {
            let h = (v.min(1.0) * half).max(0.4);
            let f = i * n / bars;
            let c = if f >= a && f < b {
                ink::AMBER
            } else if *v > 0.98 {
                ink::RED
            } else {
                ink::PHOSPHOR
            };
            p.fill(Rect::new(r.x + i as f32 * step, mid - h, step * 0.72, h * 2.0), 0.0, c, 0.92);
        }
        // Where the cut starts, even before it has an end.
        for f in [a, b] {
            if b > 0 {
                p.line((x(f), r.y + 19.0), (x(f), r.y + r.h - 4.0), 1.0, ink::AMBER, 0.95);
            }
        }
        if let Some(h) = head {
            p.line((x(h), r.y + 19.0), (x(h), r.y + r.h - 4.0), 1.6, ink::TEXT, 1.0);
        }
        let right = if a < b { format!("CUT {} TO {}, {}   OF {}", clock(a), clock(b), clock(b - a), clock(n)) } else { format!("OF {}", clock(n)) };
        let right = match head {
            Some(h) => format!("{}   {right}", clock(h)),
            None => right,
        };
        let room = ((r.w - 30.0) / p.fonts.width(Face::Mono, SMALL, 0.0, "0")) as usize;
        let short_name = cut(name, room.saturating_sub(right.chars().count()));
        p.text(r.x + 8.0, r.y + 14.0, Face::Bold, SMALL, 0.0, ink::TEXT, &short_name);
        p.text(r.x + r.w - 8.0 - p.fonts.width(Face::Mono, SMALL, 0.0, &right), r.y + 14.0, Face::Mono, SMALL, 0.0, ink::DIM, &right);
    }
}

fn size_of(f: Field) -> f32 {
    match f {
        Field::Title => 15.0,
        Field::Script => 14.0,
        Field::Style => 14.0,
        Field::Wish => 16.0,
        Field::Part => 17.0,
        Field::Own => 14.0,
        Field::Search | Field::Music | Field::Say => 14.0,
        Field::Patch => 13.0,
    }
}

/// Every control a deck has, for the whole desk.
fn whole(d: usize) -> [(&'static str, Act); 20] {
    let k = |name, op| (name, Act::Deck(d, op));
    [
        k("PLAY", Op::Play),
        k("CUT IN", Op::In),
        k("CUT OUT", Op::Out),
        k("PLAY CUT", Op::PlayCut),
        k("KEEP CUT", Op::Keep),
        k(["INSERT B", "INSERT A"][d], Op::Splice),
        k(["OVERLAY B", "OVERLAY A"][d], Op::Lay),
        k("UNDO", Op::Undo),
        k("SAVE AS..", Op::Save),
        k("LOAD", Op::Load),
        k("REC MIC", Op::Rec),
        k("MARK ALL", Op::All),
        k("TRIM", Op::Trim),
        k("ERASE CUT", Op::Cut),
        k("FADE IN", Op::FadeIn),
        k("FADE OUT", Op::FadeOut),
        k("LEVEL", Op::Level),
        k("REVERSE", Op::Reverse),
        k("EJECT", Op::Eject),
        ("TO SUNO", Act::Send(d)),
    ]
}

pub fn key(at: Rect, act: Act, label: &str, lit: bool, tone: Tone, dead: bool) -> Widget {
    Widget { at, act, look: Look::Key { label: label.to_uppercase(), tag: String::new(), lit, tone, dead } }
}

/// Whether this is something that goes down when it is pressed.
pub fn moves(l: &Look) -> bool {
    matches!(l, Look::Key { .. } | Look::Rig(_) | Look::Shelf(..) | Look::Song { .. } | Look::Card { .. })
}

/// A key that is held down: in the shadow of the ones around it.
pub fn pushed(p: &mut Painter, r: Rect) {
    p.fill(r, 3.0, ink::VOID, 0.42);
    p.fill(Rect { h: 3.5, ..r }, 2.0, ink::VOID, 0.75);
    p.outline(r, 3.0, 1.6, ink::BRIGHT, 0.75);
}

/// The answer to what was just pressed, or else what to do now.
fn next(app: &App) -> Look {
    match &app.answer {
        Some((_, e)) => Look::Next(e.text.clone(), Some(e.level)),
        None => Look::Next(app.next().1, None),
    }
}

/// Dark glass sunk into the steel.
pub fn glass(p: &mut Painter, r: Rect, lit: bool) {
    // A window with a bevelled frame, and the light from above on old glass.
    p.shade(r, 3.0, (24, 23, 20), (126, 121, 104));
    p.fill(r.inset(1.0), 3.0, (34, 32, 28), 1.0);
    p.shade(r.inset(2.0), 2.0, (12, 12, 10), (26, 25, 20));
    p.fill(Rect::new(r.x + 3.0, r.y + 2.0, r.w - 6.0, 3.0), 1.0, ink::VOID, 0.7);
    if r.h > 24.0 {
        p.fill(Rect::new(r.x + 3.0, r.y + r.h - 5.0, r.w - 6.0, 2.0), 1.0, (216, 208, 180), 0.05);
    }
    if lit {
        p.outline(r, 3.0, 1.4, ink::PHOSPHOR, 0.9);
    }
}

/// Text that has to be cut says so.
pub fn cut(text: &str, room: usize) -> String {
    if text.chars().count() <= room { text.into() } else { text.chars().take(room.saturating_sub(2)).chain("..".chars()).collect() }
}

const TAG: f32 = 12.0;

/// The margin of a card, and how large its title and its text are. All of both has to fit, a little
/// smaller if need be, and the price keeps its own line.
fn card_text(fonts: &Fonts, r: Rect, title: &str, text: &str, tag: &str) -> (f32, f32, f32) {
    if r.h <= 90.0 {
        return (16.0, 24.0, 13.5);
    }
    let (pad, mut head, mut body) = (28.0, 46.0, 19.0);
    // On a low card the price is beside the title.
    let price = if tag.is_empty() || r.h >= 160.0 { 0.0 } else { fonts.width(Face::Bold, 15.0, 0.3, tag) + 16.0 };
    while head > 20.0 && fonts.width(Face::Tube, head, 1.0, title) > r.w - pad * 2.0 - price {
        head -= 1.0;
    }
    let room = r.h - if tag.is_empty() || r.h < 160.0 { 82.0 } else { 114.0 };
    let high = |body: f32| wrap(text, ((r.w - pad * 2.0) / fonts.width(Face::Mono, body, 0.0, "0")) as usize).len() as f32 * body * 1.35;
    while body > 13.0 && high(body) > room {
        body -= 0.5;
    }
    (pad, head, body)
}

/// The size a key's words are written at, and the room its price takes. Also what the test
/// that every key can be read asks.
fn key_text(fonts: &Fonts, r: Rect, label: &str, tag: &str) -> (f32, f32) {
    let price = if tag.is_empty() { 0.0 } else { fonts.width(Face::Bold, TAG, 0.0, tag) + 9.0 };
    let size = (r.h * 0.52).clamp(12.0, 15.0);
    let wide = fonts.width(Face::Bold, size, 0.2, label);
    ((size * ((r.w - 14.0 - price) / wide).min(1.0)), price)
}

pub fn draw_key(p: &mut Painter, r: Rect, label: &str, tag: &str, lit: bool, tone: Tone, dead: bool) {
    let (mid, high) = tone.ink();
    // It sits in a hole in the panel. A lit one is a lamp under milk glass.
    p.fill(r, 3.0, (12, 11, 10), 1.0);
    p.line((r.x + 3.0, r.y + r.h - 0.6), (r.x + r.w - 3.0, r.y + r.h - 0.6), 0.8, (212, 208, 184), 0.20);
    let cap = Rect::new(r.x + 1.6, r.y + 1.4, r.w - 3.2, r.h - 4.4);
    let light = blend(high, (255, 248, 224), 0.35);
    let (top, low) = match (lit, dead) {
        (true, _) => (light, blend(mid, high, 0.35)),
        (_, true) => ((52, 49, 43), (40, 38, 33)),
        _ => ((84, 78, 68), (45, 41, 36)),
    };
    if lit {
        p.glow(r.inset(1.0), 3.0, mid);
    }
    // The side of the cap, below it, and then its face.
    p.fill(Rect::new(cap.x, cap.y + 2.0, cap.w, cap.h), 2.6, if lit { blend(mid, ink::VOID, 0.55) } else { (24, 22, 19) }, 1.0);
    p.shade(cap, 2.6, top, low);
    p.line((cap.x + 3.0, cap.y + 0.9), (cap.x + cap.w - 3.0, cap.y + 0.9), 0.9, (255, 248, 226), if dead { 0.10 } else { 0.36 });
    p.line((cap.x + 3.0, cap.y + cap.h - 0.8), (cap.x + cap.w - 3.0, cap.y + cap.h - 0.8), 0.9, ink::VOID, 0.35);
    // A small lens says what sort of key it is before it is pressed.
    let lens = Rect::new(cap.x + 3.0, cap.y + 4.0, 3.0, cap.h - 8.0);
    if !lit {
        p.fill(Rect::new(lens.x - 0.8, lens.y - 0.8, lens.w + 1.6, lens.h + 1.6), 1.2, (14, 13, 11), 1.0);
        p.fill(lens, 0.8, if dead { blend(mid, ink::VOID, 0.6) } else { blend(mid, ink::VOID, 0.12) }, 1.0);
    }
    let color = if lit {
        (20, 17, 12)
    } else if dead {
        ink::FAINT
    } else {
        ink::TEXT
    };
    let (size, price) = key_text(p.fonts, r, label, tag);
    p.label(Rect::new(cap.x + 8.0, cap.y, cap.w - 10.0 - price, cap.h), Face::Bold, size, 0.2, color, label);
    if price > 0.0 {
        let pill = Rect::new(cap.x + cap.w - price, cap.y + 2.0, price - 2.0, cap.h - 4.0);
        p.fill(pill, 2.0, ink::VOID, 0.72);
        p.label(pill, Face::Bold, TAG, 0.0, if dead { ink::FAINT } else { high }, tag);
    }
}

/// One step slower, a number to drag, one step faster.
pub fn speed_line(app: &App, d: usize, mut r: Rect, out: &mut Vec<Widget>) {
    let dead = app.decks.get(d).is_some_and(|k| k.clip.is_empty());
    out.push(key(r.left(46.0).inset(2.0), Act::SpeedStep(d, false), "-", false, Tone::Green, dead));
    out.push(key(r.right(46.0).inset(2.0), Act::SpeedStep(d, true), "+", false, Tone::Green, dead));
    if let Some(k) = app.decks.get(d) {
        let name = if k.pace.tape { "LIKE A TAPE" } else { "KEEP PITCH" };
        out.push(key(r.right(112.0).inset(2.0), Act::Tape(d), name, k.pace.tape, Tone::Green, false));
    }
    let v = app.speed(d);
    let mut value = format!("{:.0} %", v * 100.0);
    if let Some(p) = app.apart.shown().filter(|_| d == crate::pace::PATTERN) {
        value += &format!("  {:.0} BPM", p.bpm);
    } else if app.decks.get(d).is_some_and(|k| k.pace.making()) {
        value += "  ..";
    }
    out.push(Widget { at: r.inset(2.0), act: Act::Speed(d), look: Look::Slide { name: "SPEED", value, turn: crate::pace::turn(v) } });
}

/// The part of a slider that is dragged along. The number stands before it.
pub fn track(r: Rect) -> Rect {
    Rect::new(r.x + 176.0, r.y, r.w - 188.0, r.h)
}

fn draw_slide(p: &mut Painter, r: Rect, name: &str, value: &str, turn: f32) {
    glass(p, r, false);
    let room = track(r);
    let (mid, x) = (room.x + room.w / 2.0, room.x + room.w * turn.clamp(0.0, 1.0));
    p.fill(Rect::new(mid.min(x), r.y + 3.0, (x - mid).abs(), r.h - 6.0), 0.0, ink::LOW, 0.8);
    for i in 0..=16 {
        let t = room.x + room.w * i as f32 / 16.0;
        let h = if i % 4 == 0 { 7.0 } else { 4.0 };
        p.fill(Rect::new(t - 0.5, r.y + r.h - 2.0 - h, 1.0, h), 0.0, ink::EDGE, 0.9);
    }
    p.text(r.x + 9.0, r.y + r.h / 2.0 + 4.0, Face::Mono, 11.0, 0.3, ink::DIM, name);
    p.text(r.x + 50.0, r.y + r.h / 2.0 + 5.0, Face::Bold, 14.0, 0.0, ink::BRIGHT, value);
    p.fill(Rect::new(x - 6.0, r.y + 3.0, 14.0, r.h - 4.0).within(r), 2.0, ink::VOID, 0.7);
    p.shade(Rect::new(x - 6.0, r.y + 2.0, 12.0, r.h - 5.0).within(r), 1.5, (222, 215, 196), (126, 119, 104));
    p.fill(Rect::new(x - 1.0, r.y + 3.0, 2.0, r.h - 7.0).within(r), 0.0, (30, 26, 20), 1.0);
}

fn draw_knob(p: &mut Painter, r: Rect, name: &str, value: &str, turn: f32) {
    let rad = (r.h - 34.0).min(r.w) / 2.0 - 5.0;
    let c = (r.x + r.w / 2.0, r.y + rad + 6.0);
    let angle = |t: f32| (0.75 + 1.5 * t) * std::f32::consts::PI;
    let spot = |t: f32, d: f32| (c.0 + angle(t).cos() * d, c.1 + angle(t).sin() * d);
    for i in 0..=20 {
        let t = i as f32 / 20.0;
        let on = t <= turn + 0.01;
        p.line(spot(t, rad + 1.5), spot(t, rad + 4.5), 1.3, if on { ink::PHOSPHOR } else { ink::EDGE }, if on { 1.0 } else { 0.7 });
    }
    p.knob(c, rad - 1.0, spot(turn, rad * 0.30), spot(turn, rad * 0.86));
    p.label(Rect::new(r.x, r.y + r.h - 30.0, r.w, 14.0), Face::Mono, 11.0, 0.3, ink::DIM, name);
    p.label(Rect::new(r.x, r.y + r.h - 16.0, r.w, 16.0), Face::Bold, 12.0, 0.0, ink::BRIGHT, value);
}

#[cfg(test)]
mod tests {
    use super::*;
    use decks_core::patch::Tool;
    use decks_core::project::{Prefs, Project};

    /// A desk signed in with every tool Suno listed, which is what a person really sees.
    fn full() -> App {
        let mut app = App::new("/nonexistent".into(), std::sync::Arc::new(|_| {}));
        app.project = Some(Project { root: "/x".into(), prefs: Prefs::default() });
        app.page = Page::Whole;
        app.wire = Wire::On;
        app.costs = serde_json::json!({ "two_stem_split": { "default_cost": 10 }, "twelve_stem_split": { "default_cost": 50 } });
        app.ledger = Default::default();
        app.tools = board::TOOLS
            .iter()
            .map(|(n, _)| Tool {
                name: n.to_string(),
                title: n.to_string(),
                about: String::new(),
                schema: Default::default(),
                read_only: n.ends_with("list"),
            })
            .collect();
        app
    }

    /// The same desk on every page, with something on the decks and without.
    fn all_pages(mut each: impl FnMut(&App, Page)) {
        let mut app = full();
        app.library = Default::default();
        app.library.merge(vec![decks_core::library::Song { id: "a".into(), title: "A".into(), duration: 60.0, ..Default::default() }]);
        for (page, _) in PAGES {
            for i in 0..4 {
                app.turn(page);
                app.apart = Default::default();
                if i > 0 {
                    app.apart.demo();
                    app.casting.demo();
                }
                app.sing = SING[i % 3].0;
                app.change = CHANGES[i].0;
                app.song = (i > 0).then(|| "a".into());
                if i > 0 {
                    app.style.set("slow blues");
                    app.wish.set("slower");
                }
                app.wire = if i == 3 { Wire::Out } else { Wire::On };
                each(&app, page);
            }
        }
    }

    #[test]
    fn every_page_fits_reads_and_explains_itself() {
        let fonts = Fonts::new();
        all_pages(|app, page| {
            assert!(!app.next().1.is_empty());
            for size in [(2880, 1620), (1440, 810), (2000, 900), (1200, 1400)] {
                let desk = Desk::new(size.0, size.1, page);
                let all = desk.widgets(app, &fonts);
                for (i, a) in all.iter().enumerate() {
                    assert!(a.at.w > 4.0 && a.at.h > 4.0, "{page:?} has no room for {a:?}");
                    assert!(
                        a.at.x >= 0.0 && a.at.y >= 0.0 && a.at.x + a.at.w <= desk.w + 0.5 && a.at.y + a.at.h <= desk.h + 0.5,
                        "off {page:?}: {a:?}"
                    );
                    if let Look::Key { label, tag, .. } = &a.look {
                        let (size, _) = key_text(&fonts, a.at, label, tag);
                        assert!(size >= 11.0 && a.at.h >= 18.0, "{page:?}: {label} {tag} at {size:.1}, {:.1} high", a.at.h);
                    }
                    if let (Look::Card { title, text, tag, .. }, true) = (&a.look, a.at.h > 90.0) {
                        let (pad, head, body) = card_text(&fonts, a.at, title, text, tag);
                        assert!(fonts.width(Face::Tube, head, 1.0, title) <= a.at.w - pad * 2.0, "{page:?} at {size:?}: {title} is cut off");
                        let lines = wrap(text, ((a.at.w - pad * 2.0) / fonts.width(Face::Mono, body, 0.0, "0")) as usize).len() as f32;
                        let room = a.at.h - if tag.is_empty() || a.at.h < 160.0 { 82.0 } else { 114.0 };
                        assert!(lines * body * 1.35 <= room, "{page:?} at {size:?}: the text of {title} runs into its price");
                    }
                    if !matches!(a.act, Act::Nothing | Act::Console) {
                        assert!(explain(app, a.act).is_some_and(|n| !n.text.is_empty()), "{page:?}: {:?} says nothing", a.act);
                    }
                    for b in &all[i + 1..] {
                        let (x, y) = (a.at.x.max(b.at.x), a.at.y.max(b.at.y));
                        let (w, h) = ((a.at.x + a.at.w).min(b.at.x + b.at.w) - x, (a.at.y + a.at.h).min(b.at.y + b.at.h) - y);
                        assert!(w < 0.5 || h < 0.5, "{page:?} at {size:?}: {:?} is over {:?}", a.act, b.act);
                    }
                }
            }
        });
    }

    #[test]
    fn every_key_can_be_read() {
        let (app, fonts) = (full(), Fonts::new());
        let desk = Desk::new(2880, 1620, Page::Whole);
        let mut keys = 0;
        for w in desk.widgets(&app, &fonts) {
            assert!(w.at.x >= 0.0 && w.at.y >= 0.0 && w.at.x + w.at.w <= desk.w + 0.5 && w.at.y + w.at.h <= desk.h + 0.5, "off the desk: {w:?}");
            if let Look::Key { label, tag, .. } = &w.look {
                let (size, _) = key_text(&fonts, w.at, label, tag);
                assert!(size >= 11.0, "{label} {tag} is written at {size:.1}, too small to read");
                assert!(w.at.h >= 18.0, "{label} is only {:.1} high", w.at.h);
                keys += 1;
            }
        }
        assert!(keys > 64 + 68, "{keys}");
    }

    #[test]
    fn nothing_overlaps() {
        let (app, fonts) = (full(), Fonts::new());
        for size in [(2880, 1620), (1440, 810), (2000, 900), (1200, 1400)] {
            let all = Desk::new(size.0, size.1, Page::Whole).widgets(&app, &fonts);
            for (i, a) in all.iter().enumerate() {
                for b in &all[i + 1..] {
                    let (x, y) = (a.at.x.max(b.at.x), a.at.y.max(b.at.y));
                    let (w, h) = ((a.at.x + a.at.w).min(b.at.x + b.at.w) - x, (a.at.y + a.at.h).min(b.at.y + b.at.h) - y);
                    assert!(w < 0.5 || h < 0.5, "at {size:?}: {:?} is over {:?}", a.act, b.act);
                }
            }
        }
    }

    #[test]
    fn every_control_explains_itself() {
        let (app, fonts) = (full(), Fonts::new());
        for w in Desk::new(2880, 1620, Page::Whole).widgets(&app, &fonts) {
            if !matches!(w.act, Act::Nothing | Act::Console) {
                let n = explain(&app, w.act).unwrap_or_else(|| panic!("{:?} says nothing", w.act));
                assert!(!n.text.is_empty() && !n.price.is_empty());
            }
        }
    }
}
