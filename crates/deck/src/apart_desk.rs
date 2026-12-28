//! What the page for taking a song apart looks like.

use crate::apart::{Apart, WHOLE, whose};
use crate::app::{Act, App, Field};
use crate::bench_desk::{MINT, PINK, SKY, VIOLET};
use crate::desk::{Desk, Look, Tone, Widget, glass, key, speed_line};
use crate::paint::{Face, Fonts, Painter, Rect, blend, ink};
use crate::tracks::Tk;
use decks_core::pattern::{Figure, Pattern, row};
use decks_core::rudiments::{self, Job};
use decks_score::{BAR, Kind};
use std::sync::Arc;

/// The most rows that can still be read and hit with a mouse.
const ROWS: usize = 20;
/// Room for the names of the rows.
const NAMES: f32 = 78.0;

/// One stroke of a rudiment as it is drawn: when, how hard, and which hand.
type Beat = (f32, f32, &'static str);

#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    kind: Kind,
    steps: usize,
    /// The name of each row, and what is on each step: nothing, soft, normal, loud, or ringing on.
    rows: Vec<(String, Vec<u8>)>,
    /// Rudiments: the row, and of every stroke the place in steps, how hard, and the letter of its hand.
    figures: Vec<(usize, Vec<Beat>)>,
    at: Option<usize>,
}

impl Grid {
    fn new(p: &Pattern, at: Option<usize>) -> Grid {
        let long = p.long();
        let line = |pitch: u8| {
            let mut l = vec![0u8; long];
            for h in p.hits.iter().filter(|h| h.pitch == pitch && h.at < long) {
                l[h.at] = if h.loud >= 0.75 {
                    3
                } else if h.loud >= 0.4 {
                    2
                } else {
                    1
                };
                l[h.at + 1..(h.at + h.len).min(long)].fill(4);
            }
            (row(p.kind, pitch), l)
        };
        let rows = p.rows(ROWS);
        let strokes = |f: &Figure| {
            let one = |s: rudiments::Stroke| {
                let letter = match (s.job, s.left) {
                    (Job::Grace | Job::Buzz, _) => "",
                    (Job::Accent, true) => "L",
                    (Job::Accent, false) => "R",
                    (_, true) => "l",
                    (_, false) => "r",
                };
                ((f.at as f32 + s.at * p.steps as f32).rem_euclid(long as f32), s.loud, letter)
            };
            rudiments::ALL[f.what].strokes(p.bpm).into_iter().map(one).collect()
        };
        let figures = p.figures.iter().filter_map(|f| Some((rows.iter().position(|r| *r == f.pitch)?, strokes(f)))).collect();
        Grid { kind: p.kind, steps: p.steps, rows: rows.into_iter().map(line).collect(), figures, at: at.filter(|a| *a < long) }
    }
}

/// The whole song, and where in it a pattern is played.
#[derive(Clone, Debug, PartialEq)]
pub struct Strip {
    kind: Kind,
    loud: Arc<Vec<f32>>,
    /// From and to, as parts of the whole.
    marks: Vec<(f32, f32)>,
    /// In thousandths, so it isn't drawn again for less.
    line: u32,
    note: &'static str,
}

/// The step and the note under the mouse.
pub fn cell(p: &Pattern, r: Rect, (x, y): (f32, f32)) -> Option<(usize, u8)> {
    let rows = p.rows(ROWS);
    let (x, y) = ((x - r.x - NAMES) / (r.w - NAMES), (y - r.y) / r.h);
    if !(0.0..1.0).contains(&x) || !(0.0..1.0).contains(&y) {
        return None;
    }
    Some(((x * p.long() as f32) as usize, *rows.get((y * rows.len() as f32) as usize)?))
}

fn color(k: Kind) -> crate::paint::Rgb {
    match k {
        Kind::Drums => PINK,
        Kind::Bass => MINT,
        Kind::Voice => VIOLET,
        _ => SKY,
    }
}

fn clock(s: f32) -> String {
    format!("{}:{:02}", s as u32 / 60, s as u32 % 60)
}

fn words(at: Rect, text: impl Into<String>) -> Widget {
    Widget { at, act: Act::Nothing, look: Look::Words { text: text.into(), face: Face::Text, size: 13.0, color: ink::DIM, middle: false } }
}

impl Desk {
    pub fn apart(&self, app: &App, fonts: &Fonts, [songs, found, hear, remix, song]: [Rect; 5], out: &mut Vec<Widget>) {
        self.apart_songs(app, fonts, songs, out);
        self.apart_found(app, found, out);
        self.apart_hear(app, hear, out);
        self.apart_remix(app, remix, out);
        self.apart_song(app, song, out);
    }

    fn apart_song(&self, app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        let a = &app.apart;
        let long = a.picture.as_ref().map_or(0.0, |p| p.1);
        let part = |t: f32| if long > 0.0 { (t / long).clamp(0.0, 1.0) } else { 0.0 };
        let (at, heard) = app.song_line();
        let run = app.player.as_ref().is_some_and(|p| p.deck == WHOLE);
        let row = r.top(40.0);
        r.top(3.0);
        let label = if run {
            "STOP"
        } else if app.table_waits() {
            "ONE MOMENT.."
        } else {
            "PLAY THE SONG"
        };
        let (none, round) = (a.open.is_none(), app.tracks.round.is_some());
        let keys = [
            (Apart::Song, label, run, none),
            (Apart::Back, "< 5 SECONDS", false, none),
            (Apart::On, "5 SECONDS >", false, none),
            (Apart::Round, "ROUND + ROUND", round, none || a.shown().is_none()),
            (Apart::Stay, "KEEP IT IN THE SONG", app.tracks.trial.is_some(), app.tracks.trial.is_none()),
            (Apart::Table, "ALL TRACKS..", false, none),
        ];
        let mut left = row;
        for ((act, label, lit, dead), w) in keys.into_iter().zip([0.17, 0.14, 0.14, 0.16, 0.23, 0.16]) {
            out.push(key(left.left(row.w * w).inset(2.0), Act::Apart(act), label, lit, Tone::Green, dead));
        }
        let mut side = r.left(142.0);
        r.left(4.0);
        let time = if long > 0.0 { format!("{} OF {}", clock(at), clock(long)) } else { "-".into() };
        out.push(Widget {
            at: side.top(44.0f32.min(side.h)).inset(2.0),
            act: Act::Nothing,
            look: Look::Readout { name: "WHERE IT IS", value: time, tone: Tone::Green },
        });
        let note = if a.open.is_none() {
            "Pick a song. Here you see all of it, and where each pattern is."
        } else if a.picture.is_none() {
            "Reading the song.."
        } else {
            ""
        };
        if r.h > 52.0 {
            let words_ = match a.shown() {
                Some(p) if app.tracks.trying => format!("Playing your {}. The song goes on..", p.name),
                Some(p) if app.tracks.trial.is_some() => format!("Your {} is in the song now, at every mark.", p.name),
                Some(p) if long > 0.0 => {
                    format!("The marks are where {} is played. Click to play from there. What you try is heard in the song.", p.name)
                }
                _ => String::new(),
            };
            out.push(words(r.bottom(20.0), words_));
        }
        let marks = a.shown().map_or(vec![], |p| p.places.iter().map(|x| (part(x.0), part(x.1))).collect());
        let strip = Strip {
            kind: a.shown().map_or(Kind::Other, |p| p.kind),
            loud: a.picture.as_ref().map(|p| p.0.clone()).unwrap_or_default(),
            marks,
            line: if heard || at > 0.0 { (part(at) * 1000.0) as u32 } else { 0 },
            note,
        };
        out.push(Widget { at: r, act: Act::Strip, look: Look::Strip(Box::new(strip)) });
    }

    fn apart_songs(&self, app: &App, fonts: &Fonts, mut r: Rect, out: &mut Vec<Widget>) {
        let a = &app.apart;
        let busy = a.job.is_some();
        let head = r.top(30.0).inset(1.0);
        out.push(self.text(head, Field::Music, &a.search, app.focus == Some(Field::Music), "Search your music", fonts));
        r.top(3.0);
        let keys = r.bottom(36.0);
        let pick = a.searching() && a.row.is_some();
        let cells = [
            (Apart::Take, "TAKE IT APART", pick, Tone::Green, busy || !pick),
            (Apart::File, "MY OWN FILE..", false, Tone::Green, busy),
            (Apart::Stop, "STOP", false, Tone::Red, !busy),
        ];
        let mut row = keys;
        for ((act, label, lit, tone, dead), w) in cells.into_iter().zip([0.40, 0.38, 0.22]) {
            out.push(key(row.left(keys.w * w).inset(2.0), Act::Apart(act), label, lit, tone, dead));
        }
        r.bottom(3.0);
        let foot = r.bottom(34.0);
        out.push(match &a.job {
            Some(j) => {
                let look = Look::Seek { title: j.step.clone(), time: format!("{:.0}%", j.done * 100.0), at: (j.done * 500.0).round() / 500.0 };
                Widget { at: foot, act: Act::Nothing, look }
            }
            None if a.searching() => {
                words(foot, format!("{} found{}", a.found.len(), if a.found.len() == 400 { " or more. Type another word" } else { "" }))
            }
            None => words(foot, "Taken apart before. MINE is yours to use. BY somebody is to practise with."),
        });
        r.bottom(3.0);
        let lines = (r.h / 24.0).max(1.0) as usize;
        let from = a.scroll.0.min(a.rows().saturating_sub(lines));
        for i in 0..lines {
            let at = r.cell(i, 1, lines);
            let n = from + i;
            let look = if a.searching() {
                a.found.get(n).map(|t| {
                    let long = if t.long > 0.0 { clock(t.long) } else { String::new() };
                    let title = format!("{} - {}", t.title, t.artist);
                    Look::Song { title, facts: format!("{} {long:>5}", t.year), hear: "", picked: a.row == Some(n), playing: false }
                })
            } else {
                a.shelves.get(n).map(|s| {
                    let picked = a.open.as_ref().is_some_and(|o| o.dir == s.dir);
                    let mut by: String = whose(s).chars().take(16).collect();
                    by = by.trim_end().into();
                    Look::Song { title: s.title.clone(), facts: by, hear: "", picked, playing: false }
                })
            };
            out.push(match look {
                Some(look) => Widget { at, act: Act::Apart(Apart::Row(n)), look },
                None => words(
                    at,
                    if i > 0 {
                        ""
                    } else if a.searching() {
                        if a.nolist { "No list of your music here. Take MY OWN FILE.." } else { "No song has all those words." }
                    } else {
                        "Nothing yet. Search, or take MY OWN FILE.."
                    },
                ),
            });
        }
    }

    fn apart_found(&self, app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        let a = &app.apart;
        let title = a.open.as_ref().map_or(String::new(), |o| o.title.clone());
        let head = r.top(26.0);
        let dead = a.open.is_none() || a.job.is_some();
        let time = crate::apart::TIMES[a.time];
        let row = r.bottom(38.0);
        out.push(key(row.cell(0, 2, 1).inset(2.0), Act::Apart(Apart::Time), &format!("SCRIPT IN {}/{}", time.0, time.1), false, Tone::Green, dead));
        out.push(key(row.cell(1, 2, 1).inset(2.0), Act::Apart(Apart::Again), "REGENERATE", false, Tone::Green, dead));
        out.push(key(r.bottom(38.0).inset(2.0), Act::Apart(Apart::Script), "OPEN THE SCRIPT", false, Tone::Green, dead));
        out.push(words(r.bottom(40.0), "Or change the whole song, note by note: open its script, save it, regenerate."));
        r.bottom(6.0);
        let lines = (r.h / 24.0).max(1.0) as usize;
        let from = a.scroll.1.min(a.patterns.len().saturating_sub(lines));
        // The bass and the guitars are further down, and nobody would know.
        let more = a.patterns.len() > lines;
        let title = crate::desk::cut(&title, if more { 24 } else { 50 });
        out.push(words(head, if more { format!("{title}: {}-{} of {}, wheel for more", from + 1, from + lines, a.patterns.len()) } else { title }));
        for i in 0..lines {
            let at = r.cell(i, 1, lines);
            out.push(match a.patterns.get(from + i) {
                Some((_, p)) => {
                    let times = p.places.len().max(1);
                    let facts = format!("{} BAR{} {times:>2}x", p.bars, if p.bars == 1 { " " } else { "S" });
                    let facts = if app.heard(from + i) { format!("NOW  {facts}") } else { facts };
                    let look = Look::Song { title: p.name.clone(), facts, hear: "", picked: a.picked == Some(from + i), playing: false };
                    Widget { at, act: Act::Apart(Apart::Pick(from + i)), look }
                }
                None => words(at, if i == 0 && a.open.is_some() { "No patterns were found in this one." } else { "" }),
            });
        }
    }

    fn apart_hear(&self, app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        let a = &app.apart;
        let mut views = r.top(36.0);
        let half = views.left(views.w * 0.5);
        let name = a.shown().map_or("ONE LOOP".into(), |p| format!("ONE LOOP: {}", p.name));
        out.push(key(half.inset(2.0), Act::Apart(Apart::View(true)), "EVERYBODY, AS IT PLAYS", !a.one, Tone::Green, false));
        out.push(key(views.inset(2.0), Act::Apart(Apart::View(false)), &crate::desk::cut(&name, 34), a.one, Tone::Green, a.shown().is_none()));
        r.top(4.0);
        if !a.one {
            return self.everybody(app, r, out);
        }
        let Some(p) = a.shown() else {
            return out.push(words(r, "Pick a pattern. It shows as a grid here: a row for each drum or note, a square for each step. You can click the squares to change it."));
        };
        let run = app.player.as_ref().is_some_and(|p| p.deck == crate::apart::TAPE);
        let mut put = |at: Rect, act, label: &str, lit, dead| out.push(key(at.inset(2.0), Act::Apart(act), label, lit, Tone::Green, dead));
        let last = r.bottom(38.0);
        let use_it = [
            (Apart::Pad, "PUT IT ON A PAD", false),
            (Apart::Save, "SAVE MY VERSION", !a.changed()),
            (Apart::Tab, "AS TAB", p.kind == Kind::Voice),
            (Apart::Sheet, "AS SHEET MUSIC", false),
        ];
        for (i, (act, label, dead)) in use_it.into_iter().enumerate() {
            put(last.cell(i, 4, 1), act, label, false, dead);
        }
        let row = r.bottom(38.0);
        let drums = p.kind == Kind::Drums;
        let figure = a.figure.checked_sub(1).filter(|_| drums).map(|i| &rudiments::ALL[i]);
        let change = [
            (if drums { Apart::Figure(false) } else { Apart::Move(false) }, "NOTES DOWN", false),
            (if drums { Apart::Figure(true) } else { Apart::Move(true) }, "NOTES UP", false),
            (Apart::Undo, "UNDO", !a.can_undo()),
            (Apart::Deck, "TO CUT + REMIX", false),
        ];
        for (i, (act, label, dead)) in change.into_iter().enumerate() {
            let at = row.cell(i, 4, 1);
            match act {
                Apart::Figure(false) => put(Rect { w: 38.0, ..at }, act, "<", false, false),
                Apart::Figure(true) => put(Rect { x: at.x + at.w - 38.0, w: 38.0, ..at }, act, ">", false, false),
                _ => put(at, act, label, false, dead),
            }
        }
        if drums {
            let at = Rect { x: row.x + 38.0, w: row.cell(1, 4, 1).x + row.cell(1, 4, 1).w - row.x - 76.0, ..row }.inset(2.0);
            let value = figure.map_or("ONE STROKE", |f| f.name).into();
            out.push(Widget { at, act: Act::Nothing, look: Look::Readout { name: "A CLICK PUTS DOWN", value, tone: Tone::Green } });
        }
        let mut put = |at: Rect, act, label: &str, lit, dead| out.push(key(at.inset(2.0), Act::Apart(act), label, lit, Tone::Green, dead));
        let mut top = r.top(42.0);
        let w = top.w;
        put(
            top.left(w * 0.16),
            Apart::Play,
            if run {
                "STOP"
            } else if a.making && !a.other {
                "WAIT.."
            } else {
                "PLAY"
            },
            run,
            false,
        );
        put(top.left(w * 0.27), Apart::Real(true), "AS IN THE SONG", !a.other, a.new_notes());
        put(top.left(w * 0.31), Apart::Real(false), if a.making && a.other { "ONE MOMENT.." } else { "OTHER INSTRUMENTS" }, a.other, false);
        put(top, Apart::Another, "TRY OTHERS", false, false);
        speed_line(app, crate::pace::PATTERN, r.bottom(34.0), out);
        r.top(4.0);
        r.bottom(4.0);
        let where_ = p.places.first().map_or(String::new(), |x| format!(", first heard clearly at {}", clock(x.0)));
        let changed = if a.changed() { " CHANGED" } else { "" };
        let about = match figure {
            Some(f) => format!("{}: {}. Click where it begins.", f.name, f.say),
            None => format!("{}{changed}: {:.0} beats a minute{where_}", p.name, p.bpm),
        };
        out.push(words(r.bottom(22.0), about));
        let look = Look::Grid(Box::new(Grid::new(p, app.step_now())));
        out.push(Widget { at: r, act: Act::Grid, look });
    }

    fn apart_remix(&self, app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        let a = &app.apart;
        let mut row = r.top(44.0);
        // With everybody on show it is about the picked instrument, else about the loop.
        let t = &app.tracks;
        let pick = t.track.filter(|i| app.can_swap(*i));
        let by = pick.and_then(|i| t.table.tracks[i].by.clone()).unwrap_or_default();
        let none = !a.one && pick.is_none();
        let dead = a.open.is_none() || a.job.is_some();
        let mut set = |mut row: Rect, down, up, name, value: &str| {
            out.push(key(row.left(38.0).inset(2.0), down, "<", false, Tone::Green, none));
            out.push(key(row.right(38.0).inset(2.0), up, ">", false, Tone::Green, none));
            out.push(Widget { at: row.inset(2.0), act: Act::Nothing, look: Look::Readout { name, value: value.into(), tone: Tone::Green } });
        };
        fn any<'a>(v: &'a str, or: &'a str) -> &'a str {
            if v.is_empty() { or } else { v }
        }
        let act = |one: fn(bool) -> Apart, all: fn(bool) -> Tk, up| if a.one { Act::Apart(one(up)) } else { Act::Tracks(all(up)) };
        let (music, style, effects, press, hand) =
            if a.one { (a.music(), a.style, a.effects, a.press, a.hand) } else { (&*by.music, &*by.style, &*by.effects, &*by.press, &*by.hand) };
        let m = |up| act(Apart::Music, Tk::Music, up);
        set(row.left(row.w * 0.5), m(false), m(true), "INSTRUMENTS FOR", any(music, "ANY"));
        let m = |up| act(Apart::Style, Tk::Style, up);
        set(row, m(false), m(true), "PLAYED LIKE", any(style, "AS THE MUSIC"));
        let mut row = r.top(44.0);
        let m = |up| act(Apart::Effects, Tk::Effects, up);
        set(row.left(row.w * 0.34), m(false), m(true), "EFFECTS", any(effects, "AS THE MUSIC"));
        let m = |up| act(Apart::Press, Tk::Press, up);
        set(row.left(row.w * 0.5), m(false), m(true), "PRESSURE", any(press, "AS IN THE SONG"));
        let m = |up| act(Apart::Hand, Tk::Hand, up);
        set(row, m(false), m(true), "STRUCK WITH", any(hand, "WHAT SUITS"));
        let row = r.top(44.0);
        out.push(key(row.cell(0, 2, 1).inset(2.0), Act::Apart(Apart::All), "SWAP ALL, LIVE", false, Tone::Green, dead));
        out.push(key(row.cell(1, 2, 1).inset(2.0), Act::Apart(Apart::Remix), "MAKE A FILE", false, Tone::Green, dead));
        if r.h > 20.0 {
            out.push(words(r, "< and > change what is picked above. SWAP ALL does the rest, while the song plays."));
        }
    }

    pub fn draw_strip(&self, p: &mut Painter, r: Rect, s: &Strip) {
        glass(p, r, false);
        let c = color(s.kind);
        for m in &s.marks {
            let (from, to) = (r.x + m.0 * r.w, r.x + m.1 * r.w);
            p.fill(Rect::new(from, r.y + 2.0, (to - from).max(2.0), r.h - 4.0).within(r), 0.0, blend(c, ink::VOID, 0.55), 0.8);
        }
        let n = s.loud.len().max(1) as f32;
        for (i, v) in s.loud.iter().enumerate() {
            let x = i as f32 / n;
            let high = (v * (r.h - 12.0)).max(1.0);
            let inside = s.marks.iter().any(|m| (m.0..m.1).contains(&x));
            let at = Rect::new(r.x + x * r.w, r.y + (r.h - high) / 2.0, (r.w / n * 0.7).max(0.8), high);
            p.fill(at, 0.0, if inside { c } else { ink::PHOSPHOR }, if inside { 1.0 } else { 0.55 });
        }
        if !s.note.is_empty() {
            p.label(r, Face::Text, 13.0, 0.0, ink::DIM, s.note);
        } else {
            p.fill(Rect::new(r.x + s.line as f32 / 1000.0 * r.w - 1.0, r.y + 1.0, 2.5, r.h - 2.0).within(r), 0.0, ink::TEXT, 1.0);
        }
    }

    pub fn draw_grid(&self, p: &mut Painter, r: Rect, g: &Grid) {
        glass(p, r, false);
        let long = g.rows.first().map_or(1, |l| l.1.len()).max(1);
        let c = color(g.kind);
        let (w, h) = ((r.w - NAMES) / long as f32, r.h / g.rows.len().max(1) as f32);
        let x = |i: usize| r.x + NAMES + i as f32 * w;
        for (n, (name, line)) in g.rows.iter().enumerate() {
            let y = r.y + n as f32 * h;
            let used = line.iter().any(|v| *v > 0);
            // The black keys of a piano, to find one's way by.
            if name.contains('#') || g.kind == Kind::Drums && n % 2 == 1 {
                p.fill(Rect::new(r.x + NAMES, y, r.w - NAMES, h).within(r), 0.0, ink::EDGE, 0.10);
            }
            let size = (h * 0.72).min(13.0);
            p.text(r.x + 7.0, y + h / 2.0 + size * 0.36, Face::Text, size, 0.0, if used { ink::TEXT } else { ink::FAINT }, &name.to_uppercase());
            for (i, v) in line.iter().enumerate() {
                let at = Rect::new(x(i) + 0.7, y + 1.2, w - 1.4, h - 2.4);
                match v {
                    0 => p.fill(Rect::new(x(i) + w / 2.0 - 0.8, y + h / 2.0 - 0.8, 1.6, 1.6), 0.0, ink::EDGE, 0.7),
                    4 => p.fill(Rect::new(x(i) - 0.7, y + h * 0.36, w, h * 0.28), 0.0, blend(c, ink::VOID, 0.45), 1.0),
                    v => p.fill(at, 2.0, blend(c, ink::VOID, [0.0, 0.55, 0.25, 0.0][usize::from(*v)]), 1.0),
                }
            }
        }
        for (n, strokes) in &g.figures {
            let y = r.y + *n as f32 * h;
            for (at, loud, letter) in strokes {
                // As high as it is hard.
                let high = (h - 2.4) * loud.clamp(0.15, 1.0);
                let wide = if letter.is_empty() { 1.6 } else { (w * 0.42).clamp(2.4, 9.0) };
                let left = r.x + NAMES + at * w + 0.7;
                p.fill(Rect::new(left, y + h - 1.2 - high, wide, high).within(r), 0.0, blend(c, ink::TEXT, 0.35), 1.0);
                if !letter.is_empty() && w > 14.0 {
                    p.text(left + wide + 1.0, y + h - 3.0, Face::Text, (h * 0.62).min(11.0), 0.0, ink::TEXT, letter);
                }
            }
        }
        for i in (0..=long).step_by(g.steps.max(1)) {
            let bar = i % (g.steps * BAR) == 0;
            p.fill(Rect::new(x(i) - 0.5, r.y + 2.0, 1.0, r.h - 4.0).within(r), 0.0, ink::EDGE, if bar { 0.9 } else { 0.35 });
        }
        if let Some(i) = g.at {
            p.fill(Rect::new(x(i), r.y + 1.0, w, r.h - 2.0).within(r), 0.0, ink::TEXT, 0.22);
        }
    }
}

#[test]
fn a_click_lands_on_the_square_it_was_meant_for() {
    let p = Pattern::read("kind: drums\nkick |X...X...X...X...|").unwrap();
    let r = Rect::new(100.0, 50.0, NAMES + 320.0, 220.0);
    assert_eq!(cell(&p, r, (100.0 + NAMES + 81.0, 50.0 + 219.0)), Some((4, 36)), "the kick is the lowest row");
    assert_eq!(cell(&p, r, (100.0 + NAMES + 1.0, 51.0)), Some((0, 49)));
    assert_eq!(cell(&p, r, (110.0, 60.0)), None, "the names aren't steps");
    let g = Grid::new(&p, Some(99));
    assert_eq!((g.rows.len(), g.at, g.rows[10].1[4]), (11, None, 3));
}
