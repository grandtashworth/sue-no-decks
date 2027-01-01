//! What the page with one question at a time looks like: the question on the left, and on the
//! right what it is turning into.

use crate::app::{Act, App, Field};
use crate::bench_desk::{CYAN, MINT, PEACH, PINK, SKY, VIOLET};
use crate::desk::{Desk, Look, Tone, Widget, cut, glass, key};
use crate::guide::{AVOID, DIRECTIONS, Guide, LAST, LETTERS, SHAPE, SHEET, STEPS, TRICKY, WORDS};
use crate::material::{BRASS, Solid, Stuff};
use crate::pages::{Page, Sing};
use crate::paint::{Face, Fonts, Painter, Rect, Rgb, ink};
use decks_core::words::{self, BAND, QUESTIONS, SHAPES, SOUNDS, SUNG};

const COLOURS: [Rgb; 6] = [PINK, VIOLET, MINT, SKY, CYAN, PEACH];
/// Parts of the song, and directions for them. Two things that look alike and aren't.
pub const PART: Rgb = ink::BRIGHT;
pub const DIRECTION: Rgb = SKY;

/// A heading, its words, and what pressing one does.
type Group = (String, &'static [&'static str], fn(usize) -> Guide);

/// A coloured key with a word on it and, smaller, what it means.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    word: String,
    about: String,
    colour: Rgb,
    lit: bool,
    dead: bool,
    left: bool,
}

fn say(at: Rect, text: impl Into<String>, face: Face, size: f32, color: Rgb) -> Widget {
    Widget { at, act: Act::Nothing, look: Look::Words { text: text.into(), face, size, color, middle: false } }
}

fn tile(at: Rect, g: Guide, word: &str, about: &str, colour: Rgb, lit: bool, dead: bool) -> Widget {
    let t = Tile { word: word.into(), about: about.into(), colour, lit, dead, left: false };
    Widget { at: at.inset(2.5), act: Act::Guide(g), look: Look::Tile(t) }
}

impl Desk {
    pub fn guide_steps(&self, app: &App, r: Rect, out: &mut Vec<Widget>) {
        let done = |i: usize| match i {
            0..5 => app.tags.iter().any(|t| words::split(t).0 == i),
            AVOID => !app.avoid.is_empty(),
            SHAPE => !app.song_parts().is_empty(),
            DIRECTIONS => app.song_parts().iter().any(|p| !p.how.is_empty()),
            WORDS => words::has_words(&app.script.text),
            TRICKY => !app.respell.is_empty(),
            _ => false,
        };
        for (i, name) in STEPS.iter().enumerate() {
            let tone = if i == LAST || done(i) { Tone::Amber } else { Tone::Green };
            let mut w = key(
                r.cell(i, STEPS.len(), 1).inset(2.0),
                Act::Guide(Guide::Step(i)),
                name,
                app.walk.step == i,
                if app.walk.step == i { Tone::Green } else { tone },
                false,
            );
            if let (Look::Key { label, .. }, true) = (&mut w.look, done(i)) {
                label.insert_str(0, "\u{2713} ");
            }
            out.push(w);
        }
    }

    pub fn guide_question(&self, app: &App, fonts: &Fonts, mut r: Rect, out: &mut Vec<Widget>) {
        let s = app.walk.step;
        let nav = r.bottom(46.0);
        r.bottom(6.0);
        let (ask, about, tip) = match s {
            0..=AVOID => (QUESTIONS[s].ask, QUESTIONS[s].about, QUESTIONS[s].tip),
            SHAPE => (
                "What shape should it have?",
                "Every song is a few parts in a row. Words you have already are kept.",
                "These are the names Suno's own guide uses for the parts of a song. They are hints, not orders.",
            ),
            DIRECTIONS => (
                "How should each part sound?",
                "Pick a part on top. Then press what should happen in it.",
                "Green marks are parts of the song. Blue ones are directions. Both go in the words, in [square brackets], and neither is sung.",
            ),
            WORDS => (
                "Who writes the words?",
                "",
                "People found: (words in round brackets) are sung by the backing voices, and CAPITALS come out as shouting.",
            ),
            TRICKY => (
                "Will Suno say everything right?",
                "Only Suno gets the odd spelling. Your own words stay as you wrote them.",
                "We found: respelling works, but check by listening. The way Suno says a word can change from song to song.",
            ),
            _ => {
                ("Ready?", "Who should make it?", "Listen to it, then change one thing and try again. That is how you find out what each thing does.")
            }
        };
        out.push(say(r.top(36.0), ask, Face::Tube, 34.0, ink::BRIGHT));
        if !about.is_empty() {
            out.push(say(r.top(22.0), about, Face::Text, 15.0, ink::TEXT));
        }
        r.top(6.0);
        out.push(say(r.bottom(36.0), tip, Face::Text, 13.5, ink::AMBER));
        r.bottom(5.0);
        match s {
            0..=AVOID => self.guide_words(app, fonts, r, out),
            SHAPE => {
                for (i, (name, about, parts)) in SHAPES.iter().enumerate() {
                    let look = Look::Card {
                        title: (*name).into(),
                        text: format!("{about}\n\n{}", parts.split('|').map(|p| p.split(':').next().unwrap_or(p)).collect::<Vec<_>>().join(" > ")),
                        tag: String::new(),
                        lit: false,
                        dead: false,
                    };
                    out.push(Widget { at: r.cell(i, 2, 3).inset(4.0), act: Act::Guide(Guide::Shape(i)), look });
                }
            }
            DIRECTIONS => {
                let parts = app.song_parts();
                Self::guide_parts(app, r.top(78.0), out);
                let now = parts.get(app.walk.part).filter(|p| !p.name.is_empty());
                let name = now.map_or("PART".into(), |p| p.name.to_uppercase());
                let groups: [Group; 3] = [
                    (format!("HOW IS {name} SUNG?"), &SUNG, Guide::Sung),
                    ("WHAT DOES THE BAND DO?".into(), &BAND, Guide::Band),
                    ("SOUNDS YOU HEAR IN IT".into(), &SOUNDS, Guide::Sound),
                ];
                let high = (r.h - 12.0) / 3.0;
                for (title, list, act) in groups {
                    r.top(4.0);
                    let mut g = r.top(high);
                    out.push(say(g.top(20.0), title, Face::Bold, 14.0, ink::DIM));
                    for (i, w) in list.iter().enumerate() {
                        let on = now.is_some_and(|p| p.how.iter().any(|h| h == w) || p.body.lines().filter_map(words::mark).any(|m| m == *w));
                        out.push(tile(g.cell(i, 6, 2), act(i), w, "", DIRECTION, on, now.is_none()));
                    }
                }
            }
            WORDS => {
                let who = r.top(44.0);
                Self::singers(app, who, |i| Act::Guide(Guide::Sing(i)), out);
                r.top(6.0);
                if app.wordsmith() == Sing::Claude {
                    self.ideas(app, fonts, r, out);
                    return self.guide_nav(app, nav, out);
                }
                if app.sing != Sing::Mine {
                    let text = match app.wordsmith() {
                        Sing::Suno => "The words are made up from what you say here. Tell it what the song is about, in one line:",
                        _ => "Nobody sings. The band plays the shape you picked.",
                    };
                    out.push(say(r.top(30.0), text, Face::Text, 15.0, ink::TEXT));
                    if app.wordsmith() == Sing::Suno {
                        out.push(self.text(
                            r.top(32.0),
                            Field::Style,
                            &app.style,
                            app.focus == Some(Field::Style),
                            "For example: about a harbour where nobody works any more",
                            fonts,
                        ));
                    }
                    return self.guide_nav(app, nav, out);
                }
                Self::guide_parts(app, r.top(78.0), out);
                r.top(6.0);
                let parts = app.song_parts();
                let name = parts.get(app.walk.part).map_or("Verse 1", |p| &p.name);
                out.push(say(
                    r.top(24.0),
                    format!("{}: {}", if name.is_empty() { "BEFORE IT STARTS".into() } else { name.to_uppercase() }, words::advice(name)),
                    Face::Bold,
                    14.5,
                    PART,
                ));
                let ask = r.bottom(38.0);
                r.bottom(4.0);
                out.push(self.text(r, Field::Part, &app.part, app.focus == Some(Field::Part), "Click here and write this part.", fonts));
                out.push(key(ask.cell(0, 2, 1).inset(2.0), Act::Guide(Guide::Claude), "COPY A REQUEST FOR CLAUDE", false, Tone::Green, false));
                out.push(key(ask.cell(1, 2, 1).inset(2.0), Act::Page(Page::Make), "SEE ALL THE WORDS AT ONCE", false, Tone::Green, false));
            }
            TRICKY => {
                let own = r.bottom(32.0);
                r.bottom(4.0);
                out.push(self.text(
                    own,
                    Field::Own,
                    &app.own,
                    app.focus == Some(Field::Own),
                    "Another word? Write it like this, then press ENTER:  Linux = Linnux",
                    fonts,
                ));
                let all = app.tricky();
                if all.is_empty() {
                    let text = if words::has_words(&app.script.text) {
                        "Nothing here looks tricky. If you know a word that goes wrong, add it below."
                    } else {
                        "There are no words yet, so there is nothing to check."
                    };
                    out.push(say(r.top(40.0), text, Face::Text, 16.0, ink::DIM));
                }
                let high = (r.h / all.len().clamp(5, 9) as f32).min(50.0);
                for (i, (word, ways)) in all.iter().enumerate().take(9) {
                    let mut row = r.top(high);
                    let fixed = app.respelled(word);
                    out.push(say(row.left(130.0), cut(word, 14), Face::Bold, 18.0, ink::TEXT));
                    let off = row.right(120.0);
                    for (j, (to, means)) in ways.iter().enumerate() {
                        out.push(tile(row.cell(j, 2, 1), Guide::Fix(i, j), to, means, CYAN, fixed == Some(to), false));
                    }
                    out.push(tile(off, Guide::FixOff(i), "as it is", "", ink::EDGE, fixed.is_none(), false));
                }
            }
            _ => {
                if app.sing != Sing::Suno || !app.by_suno() {
                    let mut t = r.top(32.0);
                    out.push(say(t.left(70.0), "TITLE", Face::Bold, 14.0, ink::BRIGHT));
                    out.push(self.text(
                        t,
                        Field::Title,
                        &app.title,
                        app.focus == Some(Field::Title),
                        "What is it called? Leave it empty and it gets a name",
                        fonts,
                    ));
                    r.top(6.0);
                }
                Self::makers(app, r.top(50.0), out);
                r.top(6.0);
                Self::song_maker(app, r, out);
            }
        }
        self.guide_nav(app, nav, out);
    }

    fn guide_nav(&self, app: &App, mut nav: Rect, out: &mut Vec<Widget>) {
        let s = app.walk.step;
        out.push(key(nav.left(150.0).inset(2.0), Act::Guide(Guide::Back), "< BACK", false, Tone::Green, s == 0));
        let next = nav.right(260.0).inset(2.0);
        if s == LAST {
            out.push(key(next, Act::Page(Page::Songs), "LISTEN IN MY SONGS >", false, Tone::Green, false));
        } else {
            let label = format!("NEXT: {} >", STEPS[if s == WORDS && !app.words_here() { LAST } else { s + 1 }]);
            out.push(key(next, Act::Guide(Guide::Next), &label, true, Tone::Green, false));
        }
        let mid = nav.inset(2.0);
        if s < 5 {
            let mut mid = nav;
            if app.sheets() > 1 {
                let label = format!("MORE {} ({} OF {})", STEPS[s], app.walk.sheet + 1, app.sheets());
                out.push(key(mid.right(mid.w * 0.58).inset(2.0), Act::Guide(Guide::More), &label, false, Tone::Amber, false));
            }
            out.push(key(mid.inset(2.0), Act::Guide(Guide::Any), "PICK ONE FOR ME", false, Tone::Green, false));
        } else if s < LAST && !app.style_text().is_empty() {
            out.push(key(mid, Act::Guide(Guide::Step(LAST)), "THAT'S ENOUGH, ON TO MAKE IT", false, Tone::Amber, false));
        }
    }

    /// The words of a question, what goes in front of them, and what the picked one sounds like.
    fn guide_words(&self, app: &App, fonts: &Fonts, mut r: Rect, out: &mut Vec<Widget>) {
        let s = app.walk.step;
        let q = &QUESTIONS[s];
        let c = COLOURS[s];
        let own = r.bottom(32.0);
        r.bottom(5.0);
        let hand = app.in_hand();
        if !q.how.is_empty() {
            let hear = r.bottom(38.0);
            r.bottom(4.0);
            let rows = q.how.len().div_ceil(6);
            let mut how = r.bottom(22.0 + rows as f32 * 34.0);
            r.bottom(4.0);
            let title = match &hand {
                Some((_, _, w)) => format!("WHAT KIND OF {}?", w.trim_start_matches("sung in ").to_uppercase()),
                None => "WHAT KIND? PRESS A WORD ABOVE FIRST".into(),
            };
            out.push(say(how.top(22.0), title, Face::Bold, 14.0, if hand.is_some() { ink::BRIGHT } else { ink::FAINT }));
            for (i, h) in q.how.iter().enumerate() {
                let on = hand.as_ref().is_some_and(|x| x.1 == *h);
                out.push(tile(how.cell(i, 6, rows), Guide::How(i), h, "", c, on, hand.is_none()));
            }
            let mut line = hear;
            let n = app.alike().len();
            let playing = app.player.as_ref().is_some_and(|p| p.deck == 2);
            let label = if playing { "STOP".into() } else { format!("HEAR ONE OF YOURS ({n})") };
            out.push(key(line.right(250.0).inset(2.0), Act::Guide(Guide::Hear), &label, playing, Tone::Green, n == 0 && !playing));
            let text = match &hand {
                Some((_, h, w)) => {
                    let about = q.what.iter().find(|x| x.0 == w).map_or("", |x| x.1);
                    let name = format!("{h} {w}");
                    if about.is_empty() { format!("You picked: {}", name.trim()) } else { format!("You will hear: {}: {about}", name.trim()) }
                }
                None => String::new(),
            };
            out.push(say(line, text, Face::Bold, 15.0, ink::TEXT));
        }
        let from = if s == AVOID { 0 } else { app.walk.sheet * SHEET };
        let show = &q.what[from.min(q.what.len())..(from + SHEET).min(q.what.len())];
        let cols = if show.len() > 20 {
            6
        } else if show.len() > 12 {
            if show[0].1.is_empty() { 6 } else { 5 }
        } else {
            4
        };
        let rows = show.len().div_ceil(cols);
        let grid = r.top(r.h.min(rows as f32 * 74.0));
        for (cell, (w, about)) in show.iter().enumerate() {
            let i = from + cell;
            let (on, act) = if s == AVOID {
                (app.avoid.iter().any(|a| a == w), Guide::Avoid(i))
            } else {
                (
                    app.tags.iter().any(|t| {
                        let t = words::split(t);
                        t.0 == s && t.2 == *w
                    }),
                    Guide::What(i),
                )
            };
            out.push(tile(grid.cell(cell, cols, rows), act, w, about, c, on, false));
        }
        out.push(self.text(
            own,
            Field::Own,
            &app.own,
            app.focus == Some(Field::Own),
            "Not there? Type your own and press ENTER. Several at once: kazoo, spoons, musical saw",
            fonts,
        ));
    }

    /// The parts of the song in a row, with their directions under them.
    fn guide_parts(app: &App, r: Rect, out: &mut Vec<Widget>) {
        let parts = app.song_parts();
        if parts.is_empty() {
            out.push(say(r, "There are no parts yet. Go BACK to SHAPE and press one, or just start writing.", Face::Text, 15.0, ink::DIM));
            return;
        }
        let rows = if parts.len() > 8 { 2 } else { 1 };
        let cols = parts.len().div_ceil(rows).max(6);
        for (i, p) in parts.iter().enumerate().take(24) {
            let name = if p.name.is_empty() { "(start)" } else { &p.name };
            let cues = p.body.lines().filter_map(words::mark).map(str::to_lowercase);
            let how = p.how.iter().cloned().chain(cues).collect::<Vec<_>>().join(", ");
            out.push(tile(r.cell(i, cols, rows), Guide::Part(i), name, &how, PART, app.walk.part == i, false));
        }
    }

    /// The same song as the other pages have it: layers, then the two boxes Suno gets.
    pub fn guide_song(&self, app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        let foot = r.bottom(38.0);
        let label = if app.can_unblank() { "BRING IT BACK" } else { "START BLANK" };
        out.push(key(
            foot.cell(0, 2, 1).inset(2.0),
            Act::Guide(Guide::Blank),
            label,
            app.can_unblank(),
            Tone::Green,
            app.nothing_yet() && !app.can_unblank(),
        ));
        out.push(key(foot.cell(1, 2, 1).inset(2.0), Act::Page(Page::Make), "SEE IT ON MAKE A SONG", false, Tone::Green, false));
        r.bottom(6.0);
        // What was typed on another page is part of the sound as well.
        let typed = app.style.text.trim();
        let n = app.tags.len() + usize::from(!typed.is_empty());
        let mut layers = r.top(r.h * if n > 8 { 0.6 } else { 0.46 });
        let mut title = layers.top(20.0);
        // Always tall enough to read and press. Many of them stand side by side, and very many roll.
        let rows = ((layers.h / 21.5) as usize).max(1);
        let cols = n.div_ceil(rows).clamp(1, ((layers.w / 165.0) as usize).clamp(1, 3));
        let from = app.walk.scroll.min(n.saturating_sub(rows * cols));
        let mut order: Vec<Option<usize>> = (0..app.tags.len()).map(Some).collect();
        order.sort_by_key(|i| i.map(|i| words::split(&app.tags[i]).0));
        order.extend((!typed.is_empty()).then_some(None));
        let count = match n {
            0 => String::new(),
            _ if n > rows * cols => format!("{} TO {} OF {n}, ROLL THE WHEEL", from + 1, from + rows * cols),
            _ => n.to_string(),
        };
        if cols == 1 || layers.w > 420.0 {
            out.push(say(title.right(title.w * 0.46), count, Face::Bold, 14.0, ink::AMBER));
        }
        out.push(say(title, "LAYERS: WHAT YOU WILL HEAR", Face::Bold, 14.0, ink::DIM));
        if n == 0 {
            out.push(say(layers, "Empty. Every word you press on the left becomes a layer here.", Face::Text, 15.0, ink::FAINT));
        }
        let high = (layers.h / if cols > 1 { rows } else { n.max(1) } as f32).min(36.0);
        for (at, layer) in order.into_iter().skip(from).take(rows * cols).enumerate() {
            let wide = layers.w / cols as f32;
            let mut row = Rect::new(layers.x + (at / rows) as f32 * wide, layers.y + (at % rows) as f32 * high, wide, high);
            let about = |text: &str| if cols > 1 { String::new() } else { text.to_string() };
            let Some(i) = layer else {
                let word = cut(typed, if cols > 1 { 20 } else { 34 });
                let t = Tile { word, about: about("TYPED"), colour: PEACH, lit: false, dead: false, left: true };
                out.push(Widget { at: row.inset(1.5), act: Act::Page(Page::Make), look: Look::Tile(t) });
                continue;
            };
            let (q, h, w) = words::split(&app.tags[i]);
            let off = row.right(if cols > 1 { 30.0 } else { 40.0 });
            let t = Tile {
                word: format!("{h} {w}").trim().into(),
                about: about(if q < 5 { QUESTIONS[q].layer } else { "YOUR OWN" }),
                colour: COLOURS[q.min(5)],
                lit: app.walk.layer == Some(i),
                dead: false,
                left: true,
            };
            out.push(Widget { at: row.inset(1.5), act: Act::Guide(Guide::Layer(i)), look: Look::Tile(t) });
            out.push(key(off.inset(1.5), Act::Guide(Guide::Off(i)), "X", false, Tone::Red, false));
        }
        r.top(6.0);
        let mut style = r.top(r.h * 0.44);
        let text = app.style_text();
        out.push(say(style.top(20.0), format!("BOX 1, THE SOUND: {} OF {LETTERS} LETTERS", text.chars().count()), Face::Bold, 14.0, ink::AMBER));
        let mut text = if text.is_empty() { "Suno gets your layers here, as one line.".into() } else { text };
        if !app.avoid.is_empty() {
            text += &format!("\nWITHOUT: {}", app.avoid.join(", "));
        }
        out.push(Widget { at: style, act: Act::Nothing, look: Look::Sheet(text) });
        r.top(6.0);
        let title = match app.sing {
            Sing::Suno => "BOX 2, THE WORDS: FILLED IN FOR YOU",
            Sing::Mine | Sing::Claude => "BOX 2, THE WORDS: PARTS GREEN, DIRECTIONS BLUE",
            Sing::Nobody => "BOX 2, THE WORDS: NONE, NOBODY SINGS",
        };
        out.push(say(r.top(20.0), title, Face::Bold, 14.0, ink::AMBER));
        let sheet = app.sung_script();
        // From the part in hand on, so it is always the piece being worked on that shows.
        let from: usize = if app.walk.step < DIRECTIONS || app.walk.part < 2 {
            0
        } else {
            let parts = app.song_parts();
            words::script(&parts[..(app.walk.part - 1).min(parts.len())]).lines().count()
        };
        let sheet = sheet.lines().skip(from).collect::<Vec<_>>().join("\n");
        out.push(Widget {
            at: r,
            act: Act::Nothing,
            look: Look::Sheet(if sheet.trim().is_empty() { "The shape and the words go here.".into() } else { sheet }),
        });
    }

    pub fn draw_tile(&self, p: &mut Painter, r: Rect, t: &Tile) {
        let c = if t.dead { ink::EDGE } else { t.colour };
        p.solid(r, Solid::new(BRASS, 5.0, 1.2).sunk().frame(2.6));
        p.fill(r.inset(1.1), 4.2, (9, 7, 6), 1.0);
        let cap = r.inset(1.9);
        let on = if t.lit {
            1.0
        } else if t.dead {
            0.05
        } else {
            0.30
        };
        p.solid(cap, Solid::new(Stuff::Lens(c, on), 3.8, 2.6));
        if t.lit {
            p.outline(cap, 4.0, 1.6, ink::TEXT, 0.9);
        }
        let text = if t.lit {
            ink::VOID
        } else if t.dead {
            ink::FAINT
        } else {
            ink::TEXT
        };
        let fit = |p: &Painter, face, size: f32, s: &str, room: f32| size.min(size * room / p.fonts.width(face, size, 0.0, s).max(1.0));
        if t.left {
            let base = r.y + r.h / 2.0 + 5.0;
            let w = p.fonts.width(Face::Text, 12.0, 0.0, &t.about);
            p.text(r.x + r.w - 10.0 - w, base - 1.0, Face::Text, 12.0, 0.0, if t.lit { ink::VOID } else { c }, &t.about);
            let size = fit(p, Face::Bold, 16.0, &t.word, r.w - w - 36.0);
            return p.text(r.x + 12.0, base, Face::Bold, size, 0.0, text, &t.word);
        }
        let size = fit(p, Face::Bold, 16.0, &t.word, r.w - 12.0);
        if t.about.is_empty() || r.h < 32.0 {
            return p.label(r, Face::Bold, size, 0.0, text, &t.word);
        }
        let mid = r.y + r.h / 2.0;
        p.label(Rect::new(r.x, mid - 19.0, r.w, 20.0), Face::Bold, size, 0.0, text, &t.word);
        let room = ((r.w - 8.0) / p.fonts.width(Face::Text, 12.0, 0.0, "0")) as usize;
        p.label(Rect::new(r.x, mid + 1.0, r.w, 16.0), Face::Text, 12.0, 0.0, if t.lit { ink::VOID } else { ink::DIM }, &cut(&t.about, room));
    }

    /// A box as Suno gets it, to look at.
    pub fn draw_sheet(&self, p: &mut Painter, r: Rect, text: &str) {
        glass(p, r, false);
        let size = 14.0;
        let cols = ((r.w - 16.0) / p.fonts.width(Face::Mono, size, 0.0, "0")) as usize;
        let mut y = r.y + 6.0;
        for line in text.split('\n') {
            for l in crate::editor::wrap(line, cols) {
                if y + size * 1.3 > r.y + r.h - 2.0 {
                    return p.text(r.x + r.w - 26.0, r.y + r.h - 6.0, Face::Bold, 14.0, 0.0, ink::AMBER, "..");
                }
                script_line(p, r.x + 8.0, y + size, size, line, l);
                y += size * 1.35;
            }
        }
    }
}

/// A row of the script. `[Intro: whispered]` is a part and then a direction, so it has both colours.
pub fn script_line(p: &mut Painter, x: f32, y: f32, size: f32, line: &str, row: std::ops::Range<usize>) {
    let split = words::mark(line).filter(|m| words::names_a_part(m)).and_then(|_| line.find(':')).filter(|c| row.contains(c));
    let Some(c) = split else {
        let color = if line.contains(':') && row.start > 0 && line_colour(line) == PART { DIRECTION } else { line_colour(line) };
        return p.text(x, y, Face::Mono, size, 0.0, color, &line[row]);
    };
    let front = &line[row.start..c + 1];
    p.text(x, y, Face::Mono, size, 0.0, PART, front);
    let x = x + p.fonts.width(Face::Mono, size, 0.0, front);
    p.text(x, y, Face::Mono, size, 0.0, DIRECTION, &line[c + 1..row.end]);
}

/// Parts of the song and directions look alike in the words. They shouldn't.
pub fn line_colour(line: &str) -> Rgb {
    match words::mark(line) {
        Some(m) if words::names_a_part(m) => PART,
        Some(_) => DIRECTION,
        None if line.starts_with('#') => ink::FAINT,
        None if line.trim_start().starts_with('[') => PART,
        None => ink::TEXT,
    }
}
