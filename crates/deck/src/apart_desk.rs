//! What the page for taking a song apart looks like.

use crate::apart::{Apart, whose};
use crate::app::{Act, App, Field};
use crate::bench_desk::{MINT, PINK, SKY, VIOLET};
use crate::desk::{Desk, Look, Tone, Widget, glass, key, speed_line};
use crate::paint::{Face, Fonts, Painter, Rect, blend, ink};
use decks_core::pattern::{Pattern, row};
use decks_score::{BAR, Kind};

/// The most rows that can still be read and hit with a mouse.
const ROWS: usize = 20;
/// Room for the names of the rows.
const NAMES: f32 = 78.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    kind: Kind,
    steps: usize,
    /// The name of each row, and what is on each step: nothing, soft, normal, loud, or ringing on.
    rows: Vec<(String, Vec<u8>)>,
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
        Grid { kind: p.kind, steps: p.steps, rows: p.rows(ROWS).into_iter().map(line).collect(), at: at.filter(|a| *a < long) }
    }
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

fn clock(s: f32) -> String {
    format!("{}:{:02}", s as u32 / 60, s as u32 % 60)
}

fn words(at: Rect, text: impl Into<String>) -> Widget {
    Widget { at, act: Act::Nothing, look: Look::Words { text: text.into(), face: Face::Mono, size: 13.0, color: ink::DIM, middle: false } }
}

impl Desk {
    pub fn apart(&self, app: &App, fonts: &Fonts, [songs, found, hear, remix]: [Rect; 4], out: &mut Vec<Widget>) {
        self.apart_songs(app, fonts, songs, out);
        self.apart_found(app, found, out);
        self.apart_hear(app, hear, out);
        self.apart_remix(app, remix, out);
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
                        "No song has all those words."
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
        out.push(words(r.top(26.0), title));
        let lines = (r.h / 24.0).max(1.0) as usize;
        let from = a.scroll.1.min(a.patterns.len().saturating_sub(lines));
        for i in 0..lines {
            let at = r.cell(i, 1, lines);
            out.push(match a.patterns.get(from + i) {
                Some((_, p)) => {
                    let times = p.places.len().max(1);
                    let facts = format!("{} BAR{} {times:>2}x", p.bars, if p.bars == 1 { " " } else { "S" });
                    let look = Look::Song { title: p.name.clone(), facts, hear: "", picked: a.picked == Some(from + i), playing: false };
                    Widget { at, act: Act::Apart(Apart::Pick(from + i)), look }
                }
                None => words(at, if i == 0 && a.open.is_some() { "No patterns were found in this one." } else { "" }),
            });
        }
    }

    fn apart_hear(&self, app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        let a = &app.apart;
        let Some(p) = a.shown() else {
            return out.push(words(r, "Pick a pattern. It shows as a grid here: a row for each drum or note, a square for each step. You can click the squares to change it."));
        };
        let run = app.player.as_ref().is_some_and(|p| p.deck == crate::apart::TAPE);
        let mut put = |at: Rect, act, label: &str, lit, dead| out.push(key(at.inset(2.0), Act::Apart(act), label, lit, Tone::Green, dead));
        let last = r.bottom(38.0);
        let use_it = [
            (Apart::Pad, "PUT IT ON A PAD", false),
            (Apart::Save, "SAVE MY VERSION", !a.changed()),
            (Apart::Tab, "OPEN AS TAB", p.kind == Kind::Voice),
            (Apart::Sheet, "OPEN AS SHEET MUSIC", false),
        ];
        for (i, (act, label, dead)) in use_it.into_iter().enumerate() {
            put(last.cell(i, 4, 1), act, label, false, dead);
        }
        let row = r.bottom(38.0);
        let change = [
            (Apart::Move(false), "NOTES DOWN", p.kind == Kind::Drums),
            (Apart::Move(true), "NOTES UP", p.kind == Kind::Drums),
            (Apart::Undo, "UNDO", !a.can_undo()),
            (Apart::Deck, "TO DECK A", false),
        ];
        for (i, (act, label, dead)) in change.into_iter().enumerate() {
            put(row.cell(i, 4, 1), act, label, false, dead);
        }
        let mut top = r.top(42.0);
        let w = top.w;
        put(top.left(w * 0.16), Apart::Play, if run { "STOP" } else { "PLAY" }, run, false);
        put(top.left(w * 0.27), Apart::Real(true), "AS IN THE SONG", !a.other, a.new_notes());
        put(top.left(w * 0.31), Apart::Real(false), if a.making { "ONE MOMENT.." } else { "OTHER INSTRUMENTS" }, a.other, false);
        put(top, Apart::Another, "TRY OTHERS", false, false);
        speed_line(app, crate::pace::PATTERN, r.bottom(34.0), out);
        r.top(4.0);
        r.bottom(4.0);
        let where_ = p.places.first().map_or(String::new(), |x| format!(", first heard clearly at {}", clock(x.0)));
        let changed = if a.changed() { " CHANGED" } else { "" };
        out.push(words(r.bottom(22.0), format!("{}{changed}: {:.0} beats a minute{where_}", p.name, p.bpm)));
        let look = Look::Grid(Box::new(Grid::new(p, app.step_now())));
        out.push(Widget { at: r, act: Act::Grid, look });
    }

    fn apart_remix(&self, app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        let a = &app.apart;
        let mut row = r.top(44.0);
        let dead = a.open.is_none() || a.job.is_some();
        let mut set = |mut row: Rect, down, up, name, value: &str| {
            out.push(key(row.left(38.0).inset(2.0), Act::Apart(down), "<", false, Tone::Green, false));
            out.push(key(row.right(38.0).inset(2.0), Act::Apart(up), ">", false, Tone::Green, false));
            out.push(Widget { at: row.inset(2.0), act: Act::Nothing, look: Look::Readout { name, value: value.into(), tone: Tone::Green } });
        };
        let any = |v: &'static str, or| if v.is_empty() { or } else { v };
        set(row.left(row.w * 0.5), Apart::Music(false), Apart::Music(true), "INSTRUMENTS FOR", any(a.music(), "ANY"));
        set(row, Apart::Style(false), Apart::Style(true), "PLAYED LIKE", any(a.style, "AS THE MUSIC"));
        let mut row = r.top(44.0);
        set(row.left(row.w * 0.5), Apart::Effects(false), Apart::Effects(true), "EFFECTS", any(a.effects, "AS THE MUSIC"));
        out.push(key(row.inset(2.0), Act::Apart(Apart::Remix), "SWAP EVERY INSTRUMENT", false, Tone::Green, dead));
        if r.h > 20.0 {
            out.push(words(r, "The same song, played by others. The voice stays. It comes on deck B when it is ready."));
        }
    }

    pub fn draw_grid(&self, p: &mut Painter, r: Rect, g: &Grid) {
        glass(p, r, false);
        let long = g.rows.first().map_or(1, |l| l.1.len()).max(1);
        let c = match g.kind {
            Kind::Drums => PINK,
            Kind::Bass => MINT,
            Kind::Voice => VIOLET,
            _ => SKY,
        };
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
            p.text(r.x + 7.0, y + h / 2.0 + size * 0.36, Face::Mono, size, 0.0, if used { ink::TEXT } else { ink::FAINT }, &name.to_uppercase());
            for (i, v) in line.iter().enumerate() {
                let at = Rect::new(x(i) + 0.7, y + 1.2, w - 1.4, h - 2.4);
                match v {
                    0 => p.fill(Rect::new(x(i) + w / 2.0 - 0.8, y + h / 2.0 - 0.8, 1.6, 1.6), 0.0, ink::EDGE, 0.7),
                    4 => p.fill(Rect::new(x(i) - 0.7, y + h * 0.36, w, h * 0.28), 0.0, blend(c, ink::VOID, 0.45), 1.0),
                    v => p.fill(at, 2.0, blend(c, ink::VOID, [0.0, 0.55, 0.25, 0.0][usize::from(*v)]), 1.0),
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
