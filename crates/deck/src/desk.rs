//! Where everything sits and what it looks like. The desk is laid out in its own units and
//! scaled to the window as one piece, so nothing is ever hidden, folded away or off the edge.

use crate::app::{Act, App, Field, KNOBS, Op, PLACES, Wire};
use crate::editor::{Editor, wrap};
use crate::explain::{Note, explain, hear};
use crate::guide::{DIRECTIONS, Guide};
use crate::levels::Lv;
use crate::material::{BRASS, COPPER, GUNMETAL, Solid, Stuff};
use crate::pages::{CARDS, CHANGES, Change, PAGES, Page, STAGES, Sing, stage};
use crate::paint::{Face, Fonts, Painter, Rect, Rgb, blend, ink};
use decks_core::audio::RATE;
use decks_core::files::Kind;
use decks_core::price::{self, Kind as Cost};
use decks_core::{Level, Origin, board, words};
use std::cell::RefCell;
use std::sync::LazyLock;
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
    /// An instrument of the song, and who plays it.
    Who {
        name: String,
        who: String,
        picked: bool,
        other: bool,
    },
    /// What it plays just now.
    Loops(Box<crate::loops_desk::Loops>),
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
    /// How warm the valves in the head are, 0 to 100.
    Valves(u8),
    Sheet(String),
    Pad(crate::bench_desk::Tile),
    /// The name of a line of the song, and how loud it is now.
    Lane {
        name: &'static str,
        quiet: bool,
        level: u8,
    },
    Row(Box<crate::bench_desk::Row>),
    /// A line of the talk with Claude.
    Talk(Box<crate::talk_desk::Row>),
    Grid(Box<crate::apart_desk::Grid>),
    Strip(Box<crate::apart_desk::Strip>),
    /// A track of the song with what is on it.
    Track(Box<crate::tracks_desk::Row>),
    Times(crate::tracks_desk::Times),
    /// How loud a track is, and that in numbers.
    Level(u32, String),
    /// On which side it stands, from -100 to 100.
    Pan(i32),
    /// How many lights of a meter are on.
    Vu(u32),
    Stompbox(Box<crate::stomp_desk::Stompbox>),
    /// A pedal on the shelf, and whether there is no room for it.
    Shelf(usize, bool),
    Rig(Box<crate::stomp_desk::RigCard>),
    Stage(Box<crate::stomp_desk::Stage>),
    PlugDial(Box<crate::plug_desk::Line>),
    /// A timeline of the rap booth.
    BoothLane(Box<crate::booth_desk::Lane>),
    /// A bar of a chord chart.
    ChartBar(Box<crate::charts_desk::Bar>),
    /// The same of a tab.
    TabBar(Box<crate::charts_desk::TabBar>),
    /// The words of a rap with a ball that bounces along.
    Verse(Box<crate::flow::Verse>),
    /// A star: whether it is a favourite.
    Star(bool),
    /// A letter to turn to: whether the card that is out has it, and whether any has.
    Tab {
        text: String,
        on: bool,
        there: bool,
    },
    /// Somebody in the band, who plays or doesn't.
    Light(crate::charts_desk::Light),
    Slide {
        name: &'static str,
        value: String,
        turn: f32,
    },
    Ruler {
        span: usize,
        head: u32,
        text: String,
        parts: Vec<crate::bench_desk::Tag>,
        bars: Vec<usize>,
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
    pub loops_kept: RefCell<std::collections::HashMap<usize, (crate::loops_desk::Loops, Pixmap)>>,
    pub tracks_kept: RefCell<std::collections::HashMap<usize, (crate::tracks_desk::Row, Pixmap)>>,
    pub rows: RefCell<[Option<(crate::bench_desk::Row, Pixmap)>; decks_core::song::LANES.len()]>,
}

/// The RAP BOOTH has more room at the top while the words are there.
pub fn tall(app: &App) -> bool {
    app.page == Page::Booth && app.booth.flow.on
}

/// Where a page begins, under the keys and what to do next.
const TOP: f32 = 180.0;

impl Desk {
    pub fn new(w: u32, h: u32, page: Page) -> Desk {
        let (wide, high) = if page == Page::Whole { (WIDE, HIGH) } else { (PAGE_WIDE, PAGE_HIGH) };
        let scale = (w as f32 / wide).min(h as f32 / high);
        Desk {
            page,
            w: w as f32 / scale,
            h: h as f32 / scale,
            scale,
            peaks: RefCell::default(),
            rows: RefCell::default(),
            loops_kept: RefCell::default(),
            tracks_kept: RefCell::default(),
        }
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
            return self.page_plates(tall(app));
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
        let ends = 126.0f32.min(bar.w * 0.1);
        // The band is next to the beginning: whoever has a tune in their head goes there first.
        let (first, band) = (bar.left(ends), bar.left(ends));
        let (last, talk, notes, sounds) = (bar.right(ends), bar.right(ends), bar.right(ends), bar.right(ends));
        for (i, (name, ..)) in STAGES.iter().enumerate() {
            let at = match i {
                0 => first,
                5 => last,
                6 => talk,
                7 => notes,
                8 => sounds,
                9 => band,
                _ => bar.cell(i - 1, STAGES.len() - 6, 1),
            };
            let name = if i == 6 && app.talking.calls { "CLAUDE CALLS" } else { name };
            out.push(key(at.inset(2.0), Act::Step(i), name, i == now, if matches!(i, 5 | 7..=9) { Tone::Amber } else { Tone::Green }, false));
        }
        let note = if whole_ {
            let mut at = Rect::new(8.0, 119.0, self.w - 16.0, 32.0);
            show(&mut at, &mut out);
            newer(app, &mut at, &mut out);
            if app.sounding() {
                out.push(key(at.right(180.0).inset(1.0), Act::Hush, "STOP THE SOUND", false, Tone::Red, false));
            }
            at
        } else {
            self.pages_of(app, now, Rect::new(8.0, 110.0, self.w - 16.0, 31.0), &mut out);
            let mut at = Rect::new(8.0, 142.0, self.w - 16.0, 36.0);
            show(&mut at, &mut out);
            newer(app, &mut at, &mut out);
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
            look: Look::Words { text: text.into(), face: Face::Text, size: 13.5, color: ink::DIM, middle: false },
        };
        if (1..=3).contains(&now) {
            let to = STAGES[now + 1].0;
            out.push(key(r.right(230.0f32.min(r.w * 0.2)).inset(2.0), Act::Step(now + 1), &format!("ON TO {to} >"), false, Tone::Green, false));
        }
        let pages = STAGES[now].1;
        let wide = r.w * 0.17f32.min(0.99 / pages.len() as f32);
        if pages.len() > 1 {
            let mut keys = r.left(wide * pages.len() as f32);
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
    fn page_plates(&self, tall: bool) -> Vec<Plate> {
        let mut all = Rect::new(8.0, TOP, self.w - 16.0, self.h - TOP - 44.0);
        // What the desk and Suno say has a place on every page.
        let mut low = all.bottom(66.0);
        // The player too, always in the same place.
        let player = (low.left(low.w * 0.62), "");
        let console = (low, "");
        let (w, h) = (all.w, all.h);
        let mut out = match self.page {
            Page::Make => {
                all.top(54.0);
                let h = h - 54.0;
                let style = all.left(w * 0.42);
                let mut top = all.top(h * 0.58);
                let words = top.left(top.w * 0.56);
                vec![(style, "1  WHAT SHOULD IT SOUND LIKE?"), (words, "2  WHO WRITES THE WORDS?"), (top, "3  MAKE IT"), (all, "4  LISTEN")]
            }
            Page::Guide => {
                all.top(46.0);
                vec![(all.left(w * 0.62), "1  ANSWER ONE QUESTION AT A TIME"), (all, "2  YOUR SONG SO FAR")]
            }
            Page::Build => vec![(all.top(h * 0.445), "1  PLAY THE PADS"), (all, "2  DRAG THEM DOWN HERE TO BUILD YOUR SONG")],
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
                let song = left.bottom(h * 0.28);
                let songs = left.left(w * 0.30);
                let found = left;
                let remix = all.bottom(h * 0.28);
                vec![
                    (songs, "1  PICK A SONG"),
                    (found, "2  PICK A PATTERN"),
                    (all, "3  HEAR IT, CHANGE IT, USE IT"),
                    (remix, "WHO PLAYS IT, AND HOW"),
                    (song, "THE WHOLE SONG"),
                ]
            }
            Page::Tracks => vec![(all.left(w * 0.20), "1  PICK SOUNDS"), (all, "2  THE SONG, AND ALL YOU PUT WITH IT")],
            Page::Mixer => {
                let list = all.left(w * 0.17);
                let mut low = all.bottom((h * 0.32).max(200.0));
                let beat = low.left(w * 0.35);
                vec![
                    (list, "1  PICK SOUNDS"),
                    (all, "2  EACH BY ITSELF, AND ALL TOGETHER"),
                    (beat, "3  ON THE BEAT"),
                    (low, "4  HOW IT COMES IN, SOUNDS, AND LEAVES"),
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
            Page::Booth => {
                // Whoever raps reads from further away.
                let lanes = all.top(h * if tall { 0.42 } else { 0.36 });
                let rec = all.left(w * 0.24);
                let voice = all.left(w * 0.38);
                vec![
                    (lanes, "1  THE TIMELINES"),
                    (rec, "2  A BEAT, AND YOU"),
                    (voice, "3  YOUR VOICE, AND ALL THE OTHERS"),
                    (all, "4  WHAT IS BEHIND IT"),
                ]
            }
            Page::Songbook => {
                let list = all.left(w * 0.30);
                let band = all.bottom((h * 0.30).max(172.0));
                vec![(list, "1  PICK A SONG"), (all, "2  ITS CHORDS, OR ITS TAB"), (band, "3  THE BAND")]
            }
            Page::Band => {
                let who = all.left(w * 0.42);
                let play = all.bottom(164.0);
                vec![(who, "1  WHO PLAYS?"), (all, "2  YOUR BAND"), (play, "3  PLAY")]
            }
            Page::Like => {
                let list = all.left(w * 0.36);
                let hear = all.bottom(148.0);
                vec![(list, "1  WHOSE SOUND?"), (all, "2  ON WHAT?"), (hear, "3  HEAR IT, AND KEEP IT")]
            }
            Page::Levels => {
                let sides = all.top(132.0);
                let end = all.bottom(112.0);
                vec![(sides, "1  LEFT AND RIGHT"), (all, "2  EVERY PLAYER"), (end, "3  KEEP IT")]
            }
            Page::Records => {
                let who = all.left(w * 0.36);
                let there = all.bottom(150.0);
                vec![(who, "1  WHO?"), (all, "2  WHICH SONG?"), (there, "3  ON THE BRENNAN NOW")]
            }
            Page::Plugins => {
                let list = all.left(w * 0.30);
                let hear = all.bottom((h * 0.30).max(172.0));
                vec![(list, "1  PICK A PLUGIN"), (all, "2  TURN ITS DIALS"), (hear, "3  HEAR IT, AND KEEP IT")]
            }
            Page::Voice => {
                let a = all.top(h * 0.46);
                let rack = all.top(all.h * 0.48);
                let make = all.left(w * 0.56);
                vec![(a, "1  RECORD (DECK A)"), (rack, "2  CLEAN IT UP"), (make, "3  MAKE MY SUNO VOICE"), (all, "OR USE IT AS IT IS")]
            }
            Page::Claude => vec![(all, "CLAUDE CODE")],
            Page::Sounds => {
                let drawers = all.left(w * 0.25);
                let card = all.right(w * 0.27);
                vec![(drawers, "1  OPEN A DRAWER"), (all, "2  PRESS A SOUND TO HEAR IT"), (card, "3  USE IT")]
            }
            Page::Notepad => vec![(all.left(w * 0.78), "WRITE IT DOWN"), (all, "WHAT TO DO WITH IT")],
            _ => vec![],
        };
        out.push(player);
        out.push(console);
        out.into_iter().map(|(r, name)| Plate { at: r.inset(3.0), name }).collect()
    }

    /// The glass Claude's page is behind.
    pub fn glass(&self) -> Option<Rect> {
        (self.page == Page::Claude).then(|| Self::room(&self.page_plates(false)[0]))
    }

    fn page(&self, app: &App, fonts: &Fonts, plates: &[Plate], out: &mut Vec<Widget>) {
        let at = |i: usize| Self::room(&plates[i]);
        let words = |at, text: String, size, color| Widget {
            at,
            act: Act::Nothing,
            look: Look::Words { text, face: Face::Text, size, color, middle: false },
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
            Page::Claude => self.talk(app, fonts, at(0), out),
            Page::Sounds => self.rolo(app, fonts, [at(0), at(1), at(2)], out),
            Page::Band => self.band(app, [at(0), at(1), at(2)], out),
            Page::Like => self.likes(app, fonts, [at(0), at(1), at(2)], out),
            Page::Records => self.records(app, fonts, [at(0), at(1), at(2)], out),
            Page::Levels => self.levels(app, [at(0), at(1), at(2)], out),
            Page::Notepad => self.notepad(app, fonts, [at(0), at(1)], out),
            Page::Start => {
                let mut all = self.start();
                let first = all.top(46.0);
                let three = [
                    (Page::Band, "THE BAND: any instruments, playing together"),
                    (Page::Like, "BAND SOUND: sound like a band you love"),
                    (Page::Records, "MY RECORDS: everything on your Brennan"),
                ];
                for (i, (p, text)) in three.into_iter().enumerate() {
                    out.push(key(first.cell(i, 3, 1).inset(5.0), Act::Page(p), text, false, Tone::Amber, false));
                }
                // A column for each stage, in the order of the work.
                for (n, s) in STAGES[1..5].iter().enumerate() {
                    let mut column = all.cell(n, 4, 1);
                    let head = column.top(28.0).inset(3.0);
                    let look = Look::Words { text: s.0.into(), face: Face::Bold, size: 19.0, color: ink::AMBER, middle: true };
                    out.push(Widget { at: head, act: Act::Nothing, look });
                    for (i, p) in s.1.iter().filter(|p| !matches!(p, Page::Like | Page::Records | Page::Levels)).enumerate() {
                        let Some((_, text, tag)) = CARDS.iter().find(|c| c.0 == *p) else { continue };
                        let title = PAGES.iter().find(|x| x.0 == *p).map_or("", |x| x.1);
                        let look = Look::Card { title: title.into(), text: (*text).into(), tag: (*tag).into(), lit: false, dead: false };
                        out.push(Widget { at: column.cell(i, 1, 4).inset(6.0), act: Act::Page(*p), look });
                    }
                }
            }
            Page::Make => {
                Self::makers(app, Rect::new(8.0, TOP, self.w - 16.0, 50.0), out);
                self.style(app, fonts, at(0), out);
                let mut r = at(1);
                let who = r.top(36.0);
                Self::singers(app, who, Act::Sing, out);
                r.top(4.0);
                match app.wordsmith() {
                    _ if app.maker.on_voice && app.records() => Self::voices(app, r, out),
                    Sing::Mine => self.script(app, fonts, r, out),
                    Sing::Claude => self.ideas(app, fonts, r, out),
                    _ => self.no_words(app, r, out),
                }
                Self::song_maker(app, at(2), out);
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
                let playing = app.player.as_ref().is_some_and(|p| p.deck == 2) && app.track.as_ref().map(|t| &t.id) == app.song.as_ref();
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
                        if web && !playing { Act::SongOpen } else { Act::SongPlay },
                        if playing { "PAUSE" } else { "LISTEN" },
                        if playing {
                            "Stops here, and goes on from here next time."
                        } else if web {
                            "Opens it on Suno's site, where it plays free."
                        } else {
                            "Plays it here."
                        },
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
                    ("GO TO THE PADS", Act::Page(Page::Build)),
                ];
                Self::deck(app, 0, at(1), &a, 6, out);
                let b = [
                    on(1, "PLAY", Op::Play),
                    on(1, "UNDO", Op::Undo),
                    on(1, "FADE IN", Op::FadeIn),
                    on(1, "FADE OUT", Op::FadeOut),
                    on(1, "SAVE AS..", Op::Save),
                    on(1, "ERASE CUT", Op::Cut),
                    on(1, "MAKE IT LOUD", Op::Level),
                    on(1, "REVERSE", Op::Reverse),
                    on(1, "EMPTY THE MIX", Op::Eject),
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
            Page::Tracks => self.tracks(app, [at(0), at(1)], out),
            Page::Mixer => self.mixer(app, [at(0), at(1), at(2), at(3)], out),
            Page::Apart => self.apart(app, fonts, [at(0), at(1), at(2), at(3), at(4)], out),
            Page::Booth => self.booth(app, fonts, [at(0), at(1), at(2), at(3)], out),
            Page::Songbook => self.songbook(app, fonts, [at(0), at(1), at(2)], out),
            Page::Plugins => self.plugins(app, fonts, [at(0), at(1), at(2)], out),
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
        if let [.., player, _] = plates {
            Self::transport(app, player.at.inset(6.0), out);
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
            words(r, "Suno makes this one, so it needs you to sign in first. The deck never sees your password.".into(), Face::Text, 15.0, ink::DIM);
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
                    words(row, cut(&v, room), Face::Text, 14.0, ink::TEXT);
                }
                let why_text = if app.page == Page::Voice {
                    "Suno's page opens in your browser, and there you make the voice. Your recording isn't sent along: SAVE AS first, to use it there.".into()
                } else {
                    p.why.clone()
                };
                words(why, why_text, Face::Text, 13.5, if p.kind == Cost::Spends { ink::AMBER } else { ink::DIM });
                Some(p)
            }
            Some(Err((_, need))) => {
                words(r, need.clone(), Face::Text, 16.0, ink::DIM);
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
            Face::Text,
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
            out.push(words(log.top(24.0), text, Face::Text, 13.0, color));
        }
    }

    fn head(&self, app: &App, out: &mut Vec<Widget>) {
        let whole = self.page == Page::Whole;
        let mut r = Rect::new(20.0, 16.0, self.w - 40.0, 52.0);
        let mut put = |at: Rect, act, look| out.push(Widget { at, act, look });
        put(
            r.left(246.0),
            Act::Nothing,
            Look::Words { text: "SUE-NO-DECKS".into(), face: Face::Tube, size: 42.0, color: (250, 206, 124), middle: false },
        );
        r.left(16.0);
        let name = app.project.as_ref().map(|p| p.name()).unwrap_or_default();
        put(r.left(160.0), Act::Nothing, Look::Words { text: name, face: Face::Bold, size: 17.0, color: ink::AMBER, middle: false });

        if let Some((shelf, _)) = self.valve_shelf() {
            put(Rect::new(shelf.x, 9.0, shelf.w, 60.0), Act::Valves, Look::Valves((app.plugs.heat * 100.0).round() as u8));
        }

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
        let cw = fonts.advance(Face::Text, 13.0 * self.scale) / self.scale;
        let home = std::env::var("HOME").unwrap_or_default();
        let dir = f.dir.display().to_string();
        let dir = dir.strip_prefix(&home).filter(|_| !home.is_empty()).map_or(dir.clone(), |s| format!("~{s}"));
        // The end of a long path says more than its start.
        let (n, room) = (dir.chars().count(), (head.w / cw) as usize);
        let dir = if n > room { format!("..{}", dir.chars().skip(n + 2 - room.max(2)).collect::<String>()) } else { dir };
        out.push(Widget {
            at: head,
            act: Act::Nothing,
            look: Look::Words { text: dir, face: Face::Text, size: 13.0, color: ink::AMBER, middle: false },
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
                    (Act::Nothing, Look::Words { text: text.into(), face: Face::Text, size: 13.0, color: ink::FAINT, middle: false })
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
                Look::Words { text: text.into(), face: Face::Text, size: 13.0, color: ink::DIM, middle: false }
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
        let mut keys = vec![("APPLY TO A", Act::Deck(0, Op::Voice)), ("APPLY TO B", Act::Deck(1, Op::Voice)), ("RESET KNOBS", Act::Rest)];
        if app.page != Page::Whole {
            // Deck B isn't on that page.
            keys.remove(1);
            keys[0].0 = "APPLY";
        }
        let n = keys.len();
        for (i, (label, act)) in keys.into_iter().enumerate() {
            out.push(key(side.cell(i, 1, n).inset(2.0), act, label, false, Tone::Green, false));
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
            let look = Look::Words { text: format!("{} WORDS", bank.name), face: Face::Bold, size: 14.0, color: ink::AMBER, middle: false };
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
            "What you picked appears here. The keys are only shortcuts for common words.".into()
        } else {
            format!("{}: {text}", if app.by_suno() { "SENT AS" } else { "THE SOUND" })
        };
        out.push(Widget { at: sent, act: Act::Nothing, look: Look::Words { text, face: Face::Text, size: SMALL, color: ink::DIM, middle: false } });
        out.push(self.text(
            typed,
            Field::Style,
            &app.style,
            app.focus == Some(Field::Style),
            "Type any style you like, or press the keys below for common words",
            fonts,
        ));
    }

    /// The player, at the bottom of every page: whatever is heard can be stopped and moved in from there.
    fn transport(app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        let own = app.shown();
        // Something else is heard: it is named, and STOP is for that.
        let other = app.other_sound().filter(|_| !own.as_ref().is_some_and(|o| o.runs));
        let song = app.player.as_ref().is_some_and(|p| p.deck == 2);
        let mut put = |at: Rect, act, label: &str, lit, tone, dead| out.push(key(at.inset(2.0), act, label, lit, tone, dead));
        let wide = (r.w * 0.082).clamp(50.0, 80.0);
        // A page that has music of its own says so, and the songs are one press away.
        let has = app.own();
        let side = r.left(wide * 1.25);
        put(side.cell(0, 1, 2), Act::Choose(false), "THIS PAGE", own.is_some(), Tone::Green, has.is_none_or(|o| o.empty));
        put(side.cell(1, 1, 2), Act::Choose(true), "MY SONGS", own.is_none(), Tone::Green, false);
        put(r.left(wide), Act::Hop(true), "PREV", false, Tone::Green, app.songs().is_empty());
        let none = own.is_none() && app.track.is_none() && app.song.is_none() && app.library.next.is_empty();
        let (runs, waits) = own.as_ref().map_or((song, false), |o| (o.runs, o.waits));
        let play = if runs {
            "PAUSE"
        } else if waits {
            "WAIT.."
        } else {
            "PLAY"
        };
        put(r.left(wide * 1.3), Act::Go, play, runs, Tone::Green, none);
        put(r.left(wide), Act::Halt, "STOP", false, Tone::Green, app.player.is_none() && !runs);
        put(r.left(wide), Act::Hop(false), "NEXT", false, Tone::Green, app.songs().is_empty());
        put(r.left(wide), Act::List, "LIST", app.listing.is_some(), Tone::Amber, app.songs().is_empty() && app.search.text.is_empty());
        let mut loud = r.right(108.0);
        put(r.right(66.0), Act::Levels(Lv::Open), "LEVELS", app.page == Page::Levels, Tone::Amber, false);
        put(loud.left(34.0), Act::Loud(false), "-", false, Tone::Green, app.config.quieter >= 10);
        put(loud.right(34.0), Act::Loud(true), "+", false, Tone::Green, app.config.quieter == 0);
        let text = format!("{}", 10 - app.config.quieter.min(10));
        out.push(Widget {
            at: loud,
            act: Act::Nothing,
            look: Look::Words { text, face: Face::Bold, size: 17.0, color: ink::PHOSPHOR, middle: true },
        });
        // Half of every song is missing, and it isn't the song: that is said where it is played.
        if app.speakers.0.is_some_and(crate::speakers::Speakers::wrong) {
            let at = r.right((r.w * 0.45).clamp(84.0, 116.0)).inset(2.0);
            out.push(key(at, Act::Speakers, "FIX SPEAKERS", true, Tone::Amber, false));
        }
        let clock = |f: usize| format!("{}:{:02}", f / RATE as usize / 60, f / RATE as usize % 60);
        if let Some(o) = own.filter(|_| other.is_none()) {
            let time = |s: f32| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
            let (time, at) =
                if o.long > 0.0 { (format!("{} / {}", time(o.at), time(o.long)), (o.at / o.long).clamp(0.0, 1.0)) } else { (String::new(), 0.0) };
            let look = Look::Seek { title: o.title, time, at: (at * 500.0).round() / 500.0 };
            return out.push(Widget { at: r.inset(4.0), act: Act::Seek, look });
        }
        let (title, at, all) = match (other, app.player.as_ref(), &app.track) {
            (Some(name), Some(p), _) => (name, p.at(), p.all()),
            (_, p, Some(t)) => (t.title.clone(), p.filter(|p| p.deck == 2).map_or(t.at, |p| p.at()), t.clip.frames.len().max(1)),
            _ => {
                let look = Look::Seek { title: "Nothing in the player".into(), time: String::new(), at: 0.0 };
                return out.push(Widget { at: r.inset(4.0), act: Act::Seek, look });
            }
        };
        let look = Look::Seek { title, time: format!("{} / {}", clock(at), clock(all)), at: (at as f32 / all as f32 * 500.0).round() / 500.0 };
        out.push(Widget { at: r.inset(4.0), act: Act::Seek, look });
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
        // On every other page the player is at the bottom.
        let whole = app.page == Page::Whole;
        let cells: [(Act, &str, &str, bool, Tone, bool); 7] = [
            (Act::Hop(true), "PREV", "", false, Tone::Green, false),
            (Act::SongPlay, if playing.is_some() && same { "PAUSE" } else { "PLAY" }, "", playing.is_some(), Tone::Green, none || web),
            (Act::SongStop, "STOP", "", false, Tone::Green, playing.is_none()),
            (Act::Hop(false), "NEXT", "", false, Tone::Green, false),
            if song.is_some_and(|s| s.file.is_some()) {
                (Act::SongOff, "OFF THE LIST", "", false, Tone::Green, false)
            } else {
                (Act::SongOpen, "OPEN ON SUNO", "", web, Tone::Green, none)
            },
            (Act::SongGet, get, tag, app.locked.is_some(), Tone::Amber, none || how == Some("HERE")),
            if app.page == Page::Whole {
                (Act::SongDeck(0), "TO DECK A", "", false, Tone::Green, none || web)
            } else {
                (Act::SongWide, if app.widening { "MAKING IT.." } else { "MAKE IT STEREO" }, "", app.widening, Tone::Green, how != Some("HERE"))
            },
        ];
        let widths = [0.10, 0.11, 0.10, 0.10, 0.18, 0.21, 0.20];
        let mut row = keys;
        let (skip, wide) = if whole { (0, 1.0) } else { (4, 1.0 / 0.59) };
        for ((act, label, tag, lit, tone, dead), w) in cells.into_iter().zip(widths).skip(skip) {
            put(row.left(keys.w * w * wide), act, label, tag, lit, tone, dead);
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
        if whole {
            out.push(Widget { at: r.bottom(34.0), act: Act::Seek, look });
            r.bottom(3.0);
        }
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
                    (Act::Nothing, Look::Words { text: text.into(), face: Face::Text, size: 13.0, color: ink::FAINT, middle: false })
                }
            };
            out.push(Widget { at, act, look });
        }
        let text = format!("{} SONGS", songs.len());
        out.push(Widget { at: count, act: Act::Nothing, look: Look::Words { text, face: Face::Text, size: SMALL, color: ink::DIM, middle: true } });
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
        words(side.top(24.0), name, Face::Bold, 19.0, ink::BRIGHT);
        let why = p.as_ref().map_or("The price shows here before you send anything.".into(), |p| p.why.clone());
        words(side, why, Face::Text, 13.0, if p.as_ref().is_some_and(|p| p.kind == Cost::Spends) { ink::AMBER } else { ink::DIM });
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
        p.fill(all, 0.0, ink::VOID, 1.0);
        p.solid(all, Solid::new(Stuff::Wood((74, 42, 26)), 0.0, 0.0));
        // The lamp hangs over the middle of the desk. Its corners are in the dark.
        let (w, h) = (self.w, self.h);
        p.pixels(all, move |x, y, c| {
            let (dx, dy) = ((x - w * 0.46) / w, (y - h * 0.30) / h);
            let k = (1.10 - (dx * dx * 1.5 + dy * dy * 1.3)).clamp(0.3, 1.1);
            c.iter_mut().for_each(|v| *v = (f32::from(*v) * k) as u8);
        });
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
                p.text(z.x + 14.0, z.y + 21.0, Face::Bold, 19.0, 0.6, blend(light, ink::TEXT, 0.35), name);
            }
        }
        // The brass rail along the top.
        let rail = Rect::new(-6.0, -4.0, self.w + 12.0, 13.0);
        p.halo(rail, 3.0, 9.0, (0, 0, 0), 0.7);
        p.solid(rail, Solid::new(BRASS, 3.0, 5.0));
        if app.project.is_some()
            && let Some((shelf, _)) = self.valve_shelf()
        {
            p.halo(shelf, 2.0, 5.0, (0, 0, 0), 0.7);
        }
        if app.project.is_some() && self.page == Page::Start {
            self.sue(&mut p);
        }
        for (n, q) in plates.iter().enumerate() {
            let (r, seed) = (q.at, n as u32 * 97 + (q.at.x + q.at.y * 3.0) as u32);
            p.shadow(Rect::new(r.x + 1.0, r.y + 5.0, r.w, r.h), 6.0, 7.0, 0.75);
            p.solid(r, Solid::new(BRASS, 7.0, 2.2).worn(0.0, seed).frame(5.0));
            let face = r.inset(3.2);
            p.outline(r.inset(2.2), 5.0, 1.6, (18, 13, 9), 1.0);
            p.solid(face, Solid::new(Stuff::Enamel(self.paint_of(q.name)), 4.5, 1.8).worn(0.62, seed));
            // A fine line of brass let into the enamel, as on a good clock.
            p.outline(r.inset(6.6), 3.0, 0.7, (222, 184, 112), 0.42);
            for (i, (cx, cy)) in [(10.0, 10.0), (r.w - 10.0, 10.0), (10.0, r.h - 10.0), (r.w - 10.0, r.h - 10.0)].into_iter().enumerate() {
                p.screw((r.x + cx, r.y + cy), seed + i as u32);
            }
            if q.name.is_empty() {
                continue;
            }
            let online = matches!(q.name, "SCRIPT" | "STYLE" | "YOUR SONGS" | "3  MAKE IT" | "3  MAKE MY SUNO VOICE" | "SUNO BOARD" | "PATCH BAY");
            // A name plate of brass, engraved and filled with black. The lamp says where the work is
            // done: green here, amber at Suno.
            let w = fonts.width(Face::Bold, PLATE, 0.8, q.name) + 40.0;
            let strip = Rect::new(r.x + 20.0, r.y + 5.0, w, 20.0);
            p.halo(Rect::new(strip.x, strip.y + 1.5, strip.w, strip.h), 2.5, 2.5, (0, 0, 0), 0.6);
            p.solid(strip, Solid::new(BRASS, 2.5, 1.4).worn(0.0, seed + 9));
            p.jewel((strip.x + 14.0, strip.y + 10.0), 4.0, if online { ink::AMBER } else { ink::PHOSPHOR }, true);
            p.engraved(strip.x + 28.0, strip.y + 15.4, Face::Bold, PLATE, 0.8, (30, 18, 8), q.name);
        }
        if let Some(r) = self.glass().filter(|_| app.project.is_some()) {
            p.window(r, false);
        }
        p.pix
    }

    /// The enamel of a plate. Every stage of the work has its own, so it can be told where one is
    /// without reading.
    fn paint_of(&self, name: &str) -> Rgb {
        if self.page == Page::Whole {
            return match name {
                "SCRIPT" | "STYLE" => PLUM,
                "YOUR SONGS" | "SUNO BOARD" | "PATCH BAY" => OCHRE,
                "CONSOLE" => NAVY,
                _ => PETROL,
            };
        }
        enamel(stage(self.page))
    }

    /// Where the cards of START go.
    fn start(&self) -> Rect {
        Rect::new(8.0, TOP, self.w - 16.0, self.h - TOP - 116.0)
    }

    /// Sue, on the wall under the stage that has the fewest pages.
    fn sue(&self, p: &mut Painter) {
        static POSTER: LazyLock<Pixmap> =
            LazyLock::new(|| Pixmap::decode_png(include_bytes!("../../../assets/sue/sue.png")).expect("a picture that was built in"));
        let mut wall = self.start();
        wall.top(34.0);
        let half = Rect::new(wall.x + wall.w * 0.5, wall.y + wall.h * 0.5, wall.w * 0.25, wall.h * 0.5).inset(10.0);
        let wide = (half.h * 0.8).min(half.w);
        let r = Rect::new(half.x + (half.w - wide) / 2.0, half.y + (half.h - wide / 0.8) / 2.0, wide, wide / 0.8);
        p.shadow(Rect::new(r.x - 4.0, r.y + 3.0, r.w + 10.0, r.h + 6.0), 4.0, 9.0, 0.8);
        p.solid(r.inset(-5.0), Solid::new(BRASS, 4.0, 2.4).worn(0.0, 17).frame(7.0));
        p.picture(r, &POSTER);
        for (x, y) in [(r.x + 2.0, r.y + 2.0), (r.x + r.w - 2.0, r.y + 2.0), (r.x + 2.0, r.y + r.h - 2.0), (r.x + r.w - 2.0, r.y + r.h - 2.0)] {
            p.screw((x, y), (x + y) as u32);
        }
    }

    /// Where the valves stand, in the empty part of the head, and how many there is room for.
    fn valve_shelf(&self) -> Option<(Rect, usize)> {
        let (from, to) = (if self.page == Page::Whole { 470.0 } else { 442.0 }, self.w - if self.page == Page::Whole { 1150.0 } else { 930.0 });
        let n = (((to - from) / 38.0).max(0.0) as usize).min(6);
        (to - from >= 76.0).then(|| (Rect::new(from, 58.0, n as f32 * 38.0, 9.0), n))
    }

    /// The valves warm up one after the other while the plugins load. `heat` is 0 to 100 for all of them.
    fn draw_valves(&self, p: &mut Painter, heat: u8) {
        let Some((shelf, n)) = self.valve_shelf() else { return };
        for i in 0..n {
            let x = shelf.x + 19.0 + i as f32 * 38.0;
            let hot = (f32::from(heat) / 100.0 * n as f32 - i as f32).clamp(0.0, 1.0);
            // Iron glows dark red long before it is bright.
            let bright = hot * hot;
            let wire = blend(blend((58, 40, 34), (206, 44, 12), (hot * 2.5).min(1.0)), (255, 226, 160), bright);
            let glow = blend((190, 30, 8), (255, 130, 36), hot);
            p.halo(Rect::new(x - 5.0, 34.0, 10.0, 18.0), 5.0, 12.0, glow, 0.36 * hot);
            p.solid(Rect::new(x - 11.0, 15.0, 22.0, 45.0), Solid::new(Stuff::Lens(blend((44, 44, 46), (104, 82, 66), hot), 0.12), 10.0, 5.0));
            // The plate, the grid, and the wire that is hot.
            p.solid(Rect::new(x - 6.0, 26.0, 12.0, 25.0), Solid::new(GUNMETAL, 2.0, 3.0).worn(0.0, i as u32));
            p.halo(Rect::new(x - 1.0, 30.0, 2.0, 17.0), 1.0, 6.0, glow, 0.85 * hot);
            p.fill(Rect::new(x - 0.9, 30.0, 1.8, 17.0), 0.9, wire, 1.0);
            for k in 0..5 {
                p.line((x - 6.0, 30.0 + k as f32 * 4.2), (x + 6.0, 30.0 + k as f32 * 4.2), 0.6, (40, 30, 24), 0.8);
            }
            // Silver at the top of the glass, and the window of the room in it.
            p.halo(Rect::new(x - 5.0, 18.0, 10.0, 2.0), 1.0, 4.5, (190, 186, 178), 0.55);
            p.fill(Rect::new(x - 8.0, 24.0, 1.8, 26.0), 0.9, (255, 246, 226), 0.38);
        }
        p.solid(shelf, Solid::new(COPPER, 2.0, 2.5));
    }

    /// The part of the window a widget may touch, in pixels: room for its glow included.
    pub fn pixels(&self, w: &Widget, size: (u32, u32)) -> (u32, u32, u32, u32) {
        // What ends on a whole pixel doesn't take one more because of the last digit.
        const NEAR: f32 = 0.01;
        let pad = if matches!(w.look, Look::Key { .. }) { 1.5 } else { 0.0 };
        let s = self.scale;
        let x = ((w.at.x - pad) * s + NEAR).floor().max(0.0) as u32;
        let y = ((w.at.y - pad) * s + NEAR).floor().max(0.0) as u32;
        let right = (((w.at.x + w.at.w + pad) * s - NEAR).ceil() as u32).min(size.0);
        let low = (((w.at.y + w.at.h + pad) * s - NEAR).ceil() as u32).min(size.1);
        (x, y, right.saturating_sub(x), low.saturating_sub(y))
    }

    pub fn draw(&self, app: &App, w: &Widget, p: &mut Painter) {
        let r = w.at;
        match &w.look {
            Look::Key { label, tag, lit, tone, dead } => draw_key(p, r, label, tag, *lit, *tone, *dead),
            Look::Song { title, facts, hear, picked, playing } => {
                p.fill(Rect { h: r.h - 1.0, ..r }, 2.0, if *picked { ink::LOW } else { ink::GLASS }, if *picked { 0.95 } else { 0.9 });
                let base = r.y + r.h / 2.0 + 4.5;
                let cw = p.fonts.advance(Face::Text, 13.0 * self.scale) / self.scale;
                let facts_w = p.fonts.width(Face::Mono, 12.0, 0.0, facts);
                let tone = if *hear == "1 DL" { ink::AMBER } else { ink::BRIGHT };
                p.text(r.x + 8.0, base, Face::Bold, 12.5, 0.0, tone, if *playing { "NOW" } else { hear });
                let left = if hear.is_empty() && !*playing { 8.0 } else { 54.0 };
                let room = ((r.w - left - 8.0 - facts_w - 20.0) / cw) as usize;
                p.text(r.x + left, base, Face::Text, 13.0, 0.0, ink::TEXT, &cut(title, room));
                p.text(r.x + r.w - 8.0 - facts_w, base, Face::Mono, 12.0, 0.0, if *picked { ink::TEXT } else { ink::DIM }, facts);
            }
            Look::Tile(t) => self.draw_tile(p, r, t),
            Look::Sheet(t) => self.draw_sheet(p, r, t),
            Look::Pad(t) => self.draw_pad(p, r, t),
            Look::Lane { name, quiet, level } => self.draw_lane(p, r, name, *quiet, *level),
            Look::Row(w) => self.draw_row(app, p, r, w),
            Look::Track(t) => self.draw_track(w.act, p, r, t),
            Look::Times(t) => self.draw_times(p, r, t),
            Look::PlugDial(l) => self.draw_plug_dial(p, r, l),
            Look::BoothLane(l) => self.draw_booth_lane(p, r, l),
            Look::ChartBar(b) => self.draw_bar(p, r, b),
            Look::TabBar(b) => self.draw_tab_bar(p, r, b),
            Look::Light(l) => self.draw_light(p, r, l),
            Look::Star(on) => self.draw_star(p, r, *on),
            Look::Tab { text, on, there } => Self::draw_tab(p, r, text, *on, *there),
            Look::Verse(v) => self.draw_verse(p, r, v),
            Look::Pan(v) => self.draw_pan(p, r, *v),
            Look::Vu(n) => self.draw_vu(p, r, *n),
            Look::Level(at, text) => self.draw_level(p, r, *at, text),
            Look::Valves(heat) => self.draw_valves(p, *heat),
            Look::Who { name, who, picked, other } => self.draw_who(p, r, name, who, *picked, *other),
            Look::Loops(l) => self.draw_loops(w.act, p, r, l),
            Look::Grid(g) => self.draw_grid(p, r, g),
            Look::Strip(s) => self.draw_strip(p, r, s),
            Look::Stompbox(s) => self.draw_stompbox(p, r, s),
            Look::Rig(c) => self.draw_rig(p, r, c),
            Look::Shelf(i, dead) => self.draw_shelf(p, r, *i, *dead),
            Look::Stage(s) => self.draw_stage(p, r, s),
            Look::Talk(row) => self.draw_talk(p, r, row),
            Look::Ruler { span, head, text, parts, bars } => self.draw_ruler(p, r, (*span, bars), *head, text, parts),
            Look::Seek { title, time, at } => {
                glass(p, r, false);
                let cw = p.fonts.advance(Face::Text, 13.0 * self.scale) / self.scale;
                let time_w = p.fonts.width(Face::Text, 13.0, 0.0, time);
                p.text(r.x + 8.0, r.y + 16.0, Face::Bold, 13.0, 0.0, ink::TEXT, &cut(title, ((r.w - time_w - 30.0) / cw) as usize));
                p.text(r.x + r.w - 8.0 - time_w, r.y + 16.0, Face::Text, 13.0, 0.0, ink::DIM, time);
                p.fill(Rect::new(r.x + 8.0, r.y + 23.0, r.w - 16.0, 5.0), 2.0, ink::LOW, 0.7);
                p.fill(Rect::new(r.x + 8.0, r.y + 23.0, (r.w - 16.0) * at, 5.0), 2.0, ink::BRIGHT, 1.0);
            }
            Look::Next(text, said) => {
                p.window(r, false);
                let tag = Rect::new(r.x + 5.0, r.y + 5.0, 84.0, r.h - 10.0);
                let (light, glow, word) = match said {
                    None => ((255, 224, 164), ink::AMBER, "NEXT"),
                    Some(Level::Fault) => ((250, 170, 150), ink::RED, "NO"),
                    Some(_) => ((222, 244, 190), ink::BRIGHT, "DESK"),
                };
                p.halo(tag, 3.0, 4.0, glow, 0.5);
                p.solid(tag, Solid::new(BRASS, 3.0, 1.5));
                p.solid(tag.inset(1.6), Solid::new(Stuff::Lens(blend(glow, light, 0.2), 1.0), 2.2, 1.6));
                let (x, y, size, _) = p.middle(tag, Face::Bold, 17.0, 0.0, word);
                p.engraved(x, y, Face::Bold, size, 0.0, (34, 16, 4), word);
                let size = 19.0_f32.min(19.0 * (r.w - 120.0) / p.fonts.width(Face::Bold, 19.0, 0.0, text));
                p.text(r.x + 104.0, r.y + r.h / 2.0 + size * 0.34, Face::Bold, size, 0.0, ink::TEXT, text);
            }
            Look::Card { title, text, tag, lit, dead } => {
                let tone = if tag.starts_with("ABOUT") { Tone::Amber } else { Tone::Green };
                p.shadow(Rect::new(r.x + 2.0, r.y + 4.0, r.w - 4.0, r.h - 5.0), 6.0, 2.0, 0.7);
                let r_ = Rect { h: r.h - 2.0, ..r };
                p.solid(r_, Solid::new(BRASS, 6.0, 2.0).worn(0.0, title.len() as u32 * 31).frame(4.0));
                p.fill(r_.inset(2.2), 4.0, (18, 13, 9), 1.0);
                let paint = match &w.act {
                    Act::Page(to) => enamel(stage(*to)),
                    _ => self.paint_of(""),
                };
                p.solid(
                    r_.inset(2.8),
                    Solid::new(Stuff::Enamel(blend(paint, ink::VOID, if *dead { 0.45 } else { 0.0 })), 3.6, 2.0).worn(0.66, title.len() as u32 * 7),
                );
                p.fill(Rect::new(r.x + 9.0, r.y + 12.0, 2.4, r.h - 26.0), 1.2, tone.ink().0, 0.9);
                if *lit {
                    p.glow(r.inset(1.0), 3.0, tone.ink().0);
                    p.outline(r.inset(1.0), 3.0, 2.4, tone.ink().1, 1.0);
                }
                let big = r.h > 90.0;
                let (pad, head, body) = card_text(p.fonts, r, title, text, tag);
                let mut y = r.y + if big { 54.0 - lift(r.h) } else { 24.0 };
                p.engraved(r.x + pad, y, Face::Tube, head, 1.0, if *dead { ink::FAINT } else { (250, 224, 164) }, title);
                y += if big { 14.0 } else { 4.0 };
                for l in p.fonts.lines(Face::Text, body, text, r.w - pad * 2.0) {
                    y += body * 1.35;
                    p.text(r.x + pad, y, Face::Text, body, 0.0, if *dead { ink::FAINT } else { ink::TEXT }, &text[l]);
                }
                if !tag.is_empty() {
                    // A wide, low card has no room under the text, so it goes at the other end.
                    let x = if r.h < 160.0 { r.x + r.w - 20.0 - p.fonts.width(Face::Bold, 16.0, 0.0, tag) } else { r.x + pad };
                    let y = if r.h < 160.0 { r.y + 50.0 - lift(r.h) } else { r.y + r.h - 20.0 };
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
                        Face::Text,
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
                let one = p.fonts.width(Face::Text, 15.0, 0.0, &n.text) <= r.x + r.w - 12.0 - x;
                if one {
                    p.text(x, base, Face::Text, 15.0, 0.0, ink::TEXT, &n.text);
                } else {
                    let lines = p.fonts.lines(Face::Text, 12.0, &n.text, r.x + r.w - 12.0 - x);
                    let down = if lines.len() == 1 { 7.0 } else { 0.0 };
                    for (i, l) in lines.into_iter().take(2).enumerate() {
                        p.text(x, r.y + 13.5 + down + i as f32 * 14.0, Face::Text, 12.0, 0.0, ink::TEXT, &n.text[l]);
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
            // A low and wide one: the name beside the value, not above it.
            Look::Readout { name, value, tone } if r.h < 33.0 && r.w > 130.0 => {
                glass(p, r, false);
                let side = p.fonts.width(Face::Text, 10.5, 0.3, name) + 12.0;
                p.text(r.x + 7.0, r.y + r.h / 2.0 + 3.8, Face::Text, 10.5, 0.3, ink::DIM, name);
                let at = Rect::new(r.x + side, r.y + 3.0, r.w - side - 5.0, r.h - 6.0);
                let (x, y, size, _) = p.middle(at, Face::Bold, 15.0, 0.8, value);
                p.neon(x, y, Face::Bold, size, 0.8, tone.ink().0, value);
            }
            Look::Readout { name, value, tone } => {
                glass(p, r, false);
                p.text(
                    r.x + 7.0,
                    r.y + 12.5,
                    Face::Text,
                    10.5f32.min(10.5 * (r.w - 12.0) / p.fonts.width(Face::Text, 10.5, 0.3, name)),
                    0.3,
                    ink::DIM,
                    name,
                );
                let at = Rect::new(r.x + 6.0, r.y + 14.0, r.w - 12.0, r.h - 16.0);
                let (x, y, size, _) = p.middle(at, Face::Bold, ((r.h - 14.0) * 0.92).min(26.0), 1.5, value);
                p.neon(x, y, Face::Bold, size, 1.5, tone.ink().0, value);
            }
            Look::Bar { name, value, fill, tone } => {
                p.window(r, false);
                // A meter with a needle, on the right. Its last quarter is red.
                let mut left = r.inset(4.0);
                let dial = left.right((r.h - 8.0) * 1.62);
                p.label(Rect::new(left.x + 1.0, left.y + 2.0, left.w - 4.0, 12.0), Face::Text, 10.5, 0.0, ink::DIM, name);
                let room = Rect::new(left.x + 1.0, left.y + 15.0, left.w - 4.0, left.h - 16.0);
                let (x, y, size, _) = p.middle(room, Face::Bold, 14.5, 0.0, value);
                p.neon(x, y, Face::Bold, size, 0.0, tone.ink().0, value);
                p.solid(dial, Solid::new(Stuff::Bakelite((236, 212, 160)), 2.5, 1.5).sunk());
                p.halo(Rect::new(dial.x + dial.w / 2.0, dial.y + dial.h, 1.0, 1.0), 1.0, dial.h, (255, 168, 70), 0.55);
                let c = (dial.x + dial.w / 2.0, dial.y + dial.h * 1.05);
                let far = dial.h * 0.84;
                let on = |t: f32, d: f32| {
                    let a = (-0.80 + 0.60 * t.clamp(0.0, 1.0)) * std::f32::consts::PI;
                    (c.0 + a.cos() * d, c.1 + a.sin() * d)
                };
                for i in 0..=20 {
                    let t = i as f32 / 20.0;
                    let long = if i % 5 == 0 { 5.0 } else { 2.6 };
                    p.line(on(t, far), on(t, far - long), 0.7, if t >= 0.75 { (190, 30, 16) } else { (40, 28, 18) }, 1.0);
                }
                p.line((on(*fill, 0.0).0 + 1.2, dial.y + dial.h - 1.0), (on(*fill, far).0 + 1.2, on(*fill, far).1 + 1.6), 1.0, (60, 40, 20), 0.35);
                let foot = on(*fill, dial.h * 0.12);
                p.line(foot, on(*fill, far - 0.5), 1.0, (24, 14, 10), 1.0);
                p.solid(Rect::new(c.0 - 6.0, dial.y + dial.h - 4.0, 12.0, 4.0), Solid::new(Stuff::Bakelite((40, 32, 28)), 2.0, 1.5));
            }
            Look::Lamp { name, lit, tone } => {
                let c = (r.x + r.w / 2.0, r.y + 17.0);
                p.jewel(c, 6.6, tone.ink().0, *lit);
                p.label(Rect::new(r.x, r.y + 33.0, r.w, 14.0), Face::Text, 10.5, 0.8, ink::DIM, name);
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
                    let rows = p.fonts.lines(*face, size, text, r.w);
                    let lh = size * 1.25;
                    let fits = rows.iter().all(|l| p.fonts.width(*face, size, 0.0, &text[l.clone()]) <= r.w + 0.5);
                    if fits && rows.len() as f32 * lh <= r.h || size < 6.0 {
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
            for (i, l) in p.fonts.lines(Face::Text, 14.0, note, r.w - 24.0).into_iter().enumerate() {
                p.text(r.x + 12.0, r.y + 38.0 + i as f32 * 20.0, Face::Text, 14.0, 0.0, ink::DIM, &note[l]);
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
        let room = ((r.w - 30.0) / p.fonts.width(Face::Text, SMALL, 0.0, "0")) as usize;
        let short_name = cut(name, room.saturating_sub(right.chars().count()));
        p.text(r.x + 8.0, r.y + 14.0, Face::Bold, SMALL, 0.0, ink::TEXT, &short_name);
        p.text(r.x + r.w - 8.0 - p.fonts.width(Face::Text, SMALL, 0.0, &right), r.y + 14.0, Face::Text, SMALL, 0.0, ink::DIM, &right);
    }
}

fn size_of(f: Field) -> f32 {
    match f {
        Field::Title => 15.0,
        Field::Script | Field::Idea => 14.0,
        Field::Style => 14.0,
        Field::Wish => 16.0,
        Field::Part => 17.0,
        Field::Own => 14.0,
        Field::Search | Field::Sounds | Field::Plugins | Field::Charts | Field::Music | Field::Say | Field::Thought => 14.0,
        Field::Patch => 13.0,
        Field::Note => 17.0,
        Field::NoteName => 15.0,
    }
}

/// Every control a deck has, for the whole desk.
fn whole(d: usize) -> [(&'static str, Act); 20] {
    let k = |name, op| (name, Act::Deck(d, op));
    [
        k("PLAY", Op::Play),
        k("CUT STARTS", Op::In),
        k("CUT ENDS", Op::Out),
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
        k("MAKE LOUD", Op::Level),
        k("REVERSE", Op::Reverse),
        k("EJECT", Op::Eject),
        ("TO SUNO", Act::Send(d)),
    ]
}

/// What to say when a dark key is pressed: it does nothing. Those that know better why say it themselves.
pub fn dark(app: &App, w: &Widget) -> Option<String> {
    let Look::Key { label, dead: true, .. } = &w.look else { return None };
    if matches!(w.act, Act::Fire | Act::Documented(_) | Act::Make(_)) {
        return None;
    }
    let what = explain(app, w.act).map_or(String::new(), |n| n.text);
    Some(format!("{label} has nothing to work on now. What it is for: {what}"))
}

pub fn key(at: Rect, act: Act, label: &str, lit: bool, tone: Tone, dead: bool) -> Widget {
    Widget { at, act, look: Look::Key { label: label.to_uppercase(), tag: String::new(), lit, tone, dead } }
}

const PETROL: Rgb = (30, 78, 92);
const VERDIGRIS: Rgb = (34, 88, 74);
const PLUM: Rgb = (80, 38, 52);
const OCHRE: Rgb = (116, 78, 34);
const NAVY: Rgb = (38, 50, 82);
const SLATE: Rgb = (52, 58, 66);
const UMBER: Rgb = (74, 46, 32);

/// The colour of each stage of the work, in the order of `STAGES`.
fn enamel(stage: usize) -> Rgb {
    const ALL: [Rgb; STAGES.len()] = [NAVY, PETROL, VERDIGRIS, PLUM, OCHRE, PETROL, SLATE, NAVY, UMBER, PLUM];
    ALL[stage]
}

/// Whether this is something that goes down when it is pressed.
pub fn moves(l: &Look) -> bool {
    matches!(l, Look::Who { .. } | Look::Key { .. } | Look::Rig(_) | Look::Shelf(..) | Look::Song { .. } | Look::Card { .. })
}

/// A key that is held down: in the shadow of the ones around it.
pub fn pushed(p: &mut Painter, r: Rect) {
    p.fill(r, 3.0, ink::VOID, 0.42);
    p.fill(Rect { h: 3.5, ..r }, 2.0, ink::VOID, 0.75);
    p.outline(r, 3.0, 1.6, ink::BRIGHT, 0.75);
}

/// A new version is installed. It waits here until it is pressed away: only the person restarts the desk.
fn show(at: &mut Rect, out: &mut Vec<Widget>) {
    out.push(key(at.right(130.0).inset(1.0), Act::Show, "SHOW ME", false, Tone::Blue, false));
}

fn newer(app: &App, at: &mut Rect, out: &mut Vec<Widget>) {
    let Some(n) = &app.update.ready else { return };
    let label = if n.is_empty() { "NEW VERSION: RESTART WHEN READY".into() } else { format!("VERSION {n}: RESTART WHEN READY") };
    let r = at.right(400.0f32.min(at.w * 0.36)).inset(1.0);
    out.push(Widget { at: r, act: Act::Later, look: Look::Key { label, tag: "DISMISS".into(), lit: true, tone: Tone::Amber, dead: false } });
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
    p.window(r, lit);
}

/// Text that has to be cut says so.
pub fn cut(text: &str, room: usize) -> String {
    if text.chars().count() <= room { text.into() } else { text.chars().take(room.saturating_sub(2)).chain("..".chars()).collect() }
}

const TAG: f32 = 12.0;
/// The letters on the brass plates.
const PLATE: f32 = 15.0;

/// The margin of a card, and how large its title and its text are. All of both has to fit, a little
/// smaller if need be, and the price keeps its own line.
/// On a low card everything stands a little higher.
fn lift(h: f32) -> f32 {
    if h < 128.0 { 10.0 } else { 0.0 }
}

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
    let room = r.h - if tag.is_empty() || r.h < 160.0 { 90.0 - lift(r.h) } else { 122.0 };
    let high = |body: f32| fonts.lines(Face::Text, body, text, r.w - pad * 2.0).len() as f32 * body * 1.35;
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
    ((size * ((r.w - 16.0 - price) / wide).min(1.0)), price)
}

pub fn draw_key(p: &mut Painter, r: Rect, label: &str, tag: &str, lit: bool, tone: Tone, dead: bool) {
    let (mid, high) = tone.ink();
    // It sits in a hole in the plate, with a thin brass rim. A lit one is coloured glass with a lamp
    // behind it.
    if lit {
        p.halo(r.inset(2.0), 4.0, 3.4, mid, 0.55);
    }
    let rim = Rect { h: r.h - 0.6, ..r };
    p.solid(rim, Solid::new(if dead { GUNMETAL } else { BRASS }, 4.2, 1.2).sunk().frame(2.5));
    p.fill(rim.inset(1.1), 3.4, (9, 7, 6), 1.0);
    let cap = Rect::new(r.x + 1.9, r.y + 1.8, r.w - 3.8, r.h - 5.2);
    if lit {
        p.solid(cap, Solid::new(Stuff::Lens(blend(mid, high, 0.25), 1.0), 3.2, 2.4));
    } else {
        // The side of the cap, below it, and then its face.
        p.fill(Rect::new(cap.x, cap.y + 1.8, cap.w, cap.h), 3.2, (20, 14, 11), 1.0);
        let paint = if dead { (40, 36, 34) } else { (66, 54, 46) };
        p.solid(cap, Solid::new(Stuff::Bakelite(paint), 3.2, 2.4));
        // A small lens says what sort of key it is before it is pressed.
        let lens = Rect::new(cap.x + 4.0, cap.y + cap.h * 0.26, 2.6, cap.h * 0.48);
        p.fill(lens.inset(-0.8), 1.8, (10, 8, 7), 1.0);
        p.fill(lens, 1.2, blend(mid, ink::VOID, if dead { 0.7 } else { 0.05 }), 1.0);
    }
    let color = if lit {
        (18, 22, 12)
    } else if dead {
        blend(ink::FAINT, ink::VOID, 0.12)
    } else {
        ink::TEXT
    };
    let (size, price) = key_text(p.fonts, r, label, tag);
    let (x, y, size, _) = p.middle(Rect::new(cap.x + 8.5, cap.y, cap.w - 11.5 - price, cap.h), Face::Bold, size, 0.2, label);
    p.engraved(x, y, Face::Bold, size, 0.2, color, label);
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
        out.push(key(r.right(112.0).inset(2.0), Act::Tape(d), "KEEP PITCH", !k.pace.tape, Tone::Green, false));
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
    p.text(r.x + 9.0, r.y + r.h / 2.0 + 4.0, Face::Text, 11.0, 0.3, ink::DIM, name);
    p.text(r.x + 50.0, r.y + r.h / 2.0 + 5.0, Face::Bold, 14.0, 0.0, ink::BRIGHT, value);
    p.fill(Rect::new(x - 6.0, r.y + 3.0, 14.0, r.h - 4.0).within(r), 2.0, ink::VOID, 0.7);
    p.solid(Rect::new(x - 6.0, r.y + 2.0, 12.0, r.h - 5.0).within(r), Solid::new(Stuff::Metal((214, 206, 190)), 2.0, 2.6));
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
    p.label(Rect::new(r.x, r.y + r.h - 30.0, r.w, 14.0), Face::Text, 11.0, 0.3, ink::DIM, name);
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
                app.config.more = i % 2 == 1;
                app.apart = Default::default();
                app.tracks = Default::default();
                app.plugs = Default::default();
                app.charts = Default::default();
                app.booth = Default::default();
                app.notepad = Default::default();
                app.rolo = Default::default();
                app.like = Default::default();
                app.records = Default::default();
                if i > 0 {
                    app.records.demo();
                    app.like.demo();
                    app.levels.demo();
                    app.like.from = i - 1;
                }
                app.band = Default::default();
                app.band.demo([&[][..], &[3], &[4, 7], &[4, 7, 5, 6, 10, 2]][i]);
                app.band.family = [5, 0, 4, 7][i];
                if i > 0 {
                    app.apart.demo();
                    app.apart.one = i == 2;
                    app.tracks.demo();
                    app.tracks.place = i - 1;
                    app.casting.demo();
                    app.plugs.demo();
                    app.charts.demo();
                    app.booth.demo();
                    app.notepad.demo();
                    app.rolo.demo();
                    if i == 3 {
                        (0..9).for_each(|_| app.notepad.tabs.extend(app.notepad.tabs.first().cloned()));
                    }
                    app.booth.takes = i == 2;
                    // With words, and with none to be found.
                    app.booth.flow.on = i >= 2;
                    (app.booth.group, app.booth.kind) = (i, i * 2);
                    if i == 3 {
                        app.plugs.picked = app.plugs.all.iter().position(|p| p.instrument());
                    }
                }
                app.talking = Default::default();
                if i == 2 {
                    app.talk_demo();
                }
                // A whole orchestra, and more than fit.
                app.walk = Default::default();
                app.tags = if i >= 2 { words::QUESTIONS[2].what[..i * 24 - 12].iter().map(|w| w.0.into()).collect() } else { vec![] };
                (app.walk.step, app.walk.sheet) = (i, if i == 2 { 3 } else { 0 });
                app.sing = crate::pages::SING[i % 4].0;
                app.change = CHANGES[i].0;
                app.song = (i > 0).then(|| "a".into());
                if i > 0 {
                    app.style.set("slow blues");
                    app.wish.set("slower");
                }
                app.wire = if i == 3 { Wire::Out } else { Wire::On };
                app.config.maker = [2, 0, 1, 2][i % 4];
                app.maker.ideas =
                    (0..i * 7).map(|n| format!("idea {n}: the last train home, and nobody on it but me and the driver's radio")).collect();
                app.maker.on_words = i == 2;
                each(&app, page);
                if i == 1 && matches!(page, Page::Make | Page::Guide) {
                    app.maker.studio = true;
                    app.walk.step = crate::guide::LAST;
                    each(&app, page);
                    app.maker.taken = Some("Slow blues, a violin that cries, and rain".into());
                    each(&app, page);
                    app.maker.on_voice = true;
                    for g in 0..decks_core::voices::GROUPS.len() {
                        app.maker.group = g;
                        each(&app, page);
                    }
                    app.maker.on_voice = false;
                    app.maker.studio = false;
                    app.maker.taken = None;
                }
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
                        let lines = fonts.lines(Face::Text, body, text, a.at.w - pad * 2.0).len() as f32;
                        let room = a.at.h - if tag.is_empty() || a.at.h < 160.0 { 90.0 - lift(a.at.h) } else { 122.0 };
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

    /// How long each page takes to draw: `cargo test --release -p sue-no-decks -- --ignored --nocapture turning`.
    #[test]
    #[ignore = "a measurement, not a check"]
    fn turning_a_page() {
        let fonts = Fonts::new();
        let mut was: Option<crate::View> = None;
        for _ in 0..2 {
            all_pages(|app, page| {
                let t = std::time::Instant::now();
                let desk = Desk::new(2880, 1620, page);
                let wall = was.take().map_or_else(|| desk.wall(Pixmap::new(2880, 1620).unwrap(), &fonts), |v| v.wall);
                let a = t.elapsed();
                let back = desk.chrome(app, wall.clone(), &fonts);
                let b = t.elapsed();
                let mut v = crate::View {
                    desk,
                    frame: back.clone(),
                    back,
                    wall,
                    shown: Vec::new(),
                    gate: false,
                    page,
                    tall: false,
                    down: None,
                    kept: Vec::new(),
                };
                v.update(app, &fonts, None);
                println!("{page:?}: wall {a:?}, plates {:?}, controls {:?}", b - a, t.elapsed() - b);
                was = Some(v);
            });
        }
    }

    #[test]
    fn a_dark_key_does_nothing_and_says_so() {
        let mut a = App::new("/nonexistent".into(), std::sync::Arc::new(|_| {}));
        let at = Rect::new(0.0, 0.0, 90.0, 40.0);
        let k = |act, dead| key(at, act, "UNDO", false, Tone::Green, dead);
        let act = Act::Deck(0, Op::Undo);
        assert!(dark(&a, &k(act, true)).unwrap().starts_with("UNDO has nothing"));
        assert!(dark(&a, &k(act, false)).is_none());
        // This one refuses by itself, and says what is missing.
        assert!(dark(&a, &k(Act::Fire, true)).is_none());
        a.press(Act::Fire);
        assert!(!a.firing);
    }
}
