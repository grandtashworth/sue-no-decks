//! What the page with the plugins looks like.

use crate::app::{Act, App, Field};
use crate::desk::{Desk, Look, Tone, Widget, cut, glass, key};
use crate::material::{Solid, Stuff};
use crate::paint::{Face, Fonts, Painter, Rect, ink};
use crate::plug::{DIALS, FROM, KINDS, Plug, one_line};

/// A dial of a plugin, as a line to drag along.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub name: String,
    pub value: String,
    pub turn: f32,
    pub normal: f32,
}

/// Where on it the hand can be.
pub fn track(r: Rect) -> Rect {
    Rect::new(r.x + 12.0, r.y, r.w - 24.0, r.h)
}

impl Desk {
    pub fn plugins(&self, app: &App, fonts: &Fonts, [mut list, mut dials, hear]: [Rect; 3], out: &mut Vec<Widget>) {
        let s = &app.plugs;
        let words =
            |at, text: String, face, size, color| Widget { at, act: Act::Nothing, look: Look::Words { text, face, size, color, middle: false } };
        let kinds = list.top(93.0);
        for (i, k) in KINDS.iter().enumerate() {
            let lit = s.kind == i && s.search.text.trim().is_empty();
            out.push(key(kinds.cell(i, 3, 3).inset(2.0), Act::Plug(Plug::Kind(i)), k, lit, Tone::Green, false));
        }
        let label = if s.looking { "LOOKING" } else { "LOOK AGAIN" };
        out.push(key(kinds.cell(KINDS.len(), 3, 3).inset(2.0), Act::Plug(Plug::Look), label, s.looking, Tone::Green, false));
        list.top(3.0);
        let find = list.top(30.0).inset(1.0);
        out.push(self.text(find, Field::Plugins, &s.search, app.focus == Some(Field::Plugins), "Search all plugins", fonts));
        list.top(4.0);
        let shown = s.shown();
        let lines = (list.h / 27.0).max(1.0) as usize;
        let from = s.scroll.min(shown.len().saturating_sub(1));
        for i in 0..lines {
            let at = list.cell(i, 1, lines);
            let Some(k) = shown.get(from + i) else {
                let text = match (i, s.looking, s.all.is_empty()) {
                    (0, true, true) => "Looking for plugins..",
                    (0, false, true) => "There are none on this computer yet.",
                    (0, ..) if shown.is_empty() => "None of them fits.",
                    _ => "",
                };
                out.push(words(at, text.into(), Face::Text, 13.0, ink::FAINT));
                continue;
            };
            let p = &s.all[*k];
            let picked = s.picked == Some(*k);
            let look = Look::Song {
                title: p.name.clone(),
                facts: if p.windows() { "WINDOWS".into() } else { String::new() },
                hear: "",
                picked,
                playing: picked && app.player.as_ref().is_some_and(|p| p.deck == crate::plug::PLUG),
            };
            out.push(Widget { at, act: Act::Plug(Plug::Row(i)), look });
        }

        match s.plugin() {
            None => {
                dials.top(12.0);
                let text = "Plugins are made by other people, for any music program: halls, echoes, compressors, and instruments that play notes. Pick one on the left and its dials are here.\n\nEach runs apart from the desk, so one that crashes takes nothing with it.";
                out.push(words(dials, text.into(), Face::Text, 16.0, ink::DIM));
            }
            Some(p) => {
                let mut top = dials.top(36.0);
                let sheets = s.sheets();
                out.push(key(
                    top.right(150.0f32.min(top.w * 0.2)).inset(2.0),
                    Act::Plug(Plug::Normal),
                    "AS IT WAS MADE",
                    false,
                    Tone::Green,
                    p.dials.is_empty(),
                ));
                if sheets > 1 {
                    out.push(key(top.right(42.0).inset(2.0), Act::Plug(Plug::More(true)), ">", false, Tone::Green, false));
                    let look =
                        Look::Words { text: format!("{} OF {sheets}", s.sheet + 1), face: Face::Bold, size: 13.0, color: ink::DIM, middle: true };
                    out.push(Widget { at: top.right(76.0), act: Act::Nothing, look });
                    out.push(key(top.right(42.0).inset(2.0), Act::Plug(Plug::More(false)), "<", false, Tone::Green, false));
                }
                let room = |size: f32, w: f32| (w / fonts.width(Face::Bold, size, 0.0, "n")) as usize;
                out.push(words(top, cut(&p.name, room(18.0, top.w)), Face::Bold, 18.0, ink::AMBER));
                let about = dials.top(24.0);
                out.push(words(about, one_line(&p.about, room(13.0, about.w)), Face::Text, 13.0, ink::DIM));
                dials.top(4.0);
                if p.dials.is_empty() {
                    out.push(words(dials, "It has no dials. It does one thing.".into(), Face::Text, 16.0, ink::DIM));
                }
                let (now, rows) = (s.values(), DIALS / 2);
                let high = (dials.h / rows as f32).min(74.0);
                let grid = Rect { h: high * rows as f32, ..dials };
                for (n, (i, d)) in p.dials.iter().enumerate().skip(s.sheet * DIALS).take(DIALS).enumerate() {
                    let line = Line {
                        name: d.name.clone(),
                        value: d.says(now[i]),
                        turn: (d.turn(now[i]) * 1000.0).round() / 1000.0,
                        normal: d.turn(d.normal),
                    };
                    // Down the first column, then down the second.
                    let at = grid.cell(n % rows * 2 + n / rows, 2, rows).inset(3.0);
                    out.push(Widget { at, act: Act::Plug(Plug::Dial(i)), look: Look::PlugDial(Box::new(line)) });
                }
            }
        }

        let (none, plays) = (s.plugin().is_none(), s.instrument());
        if plays {
            let mut at = Rect { h: hear.h.min(168.0), ..hear }.cell(0, 1, 3);
            let one = s.notes.len() < 2;
            out.push(key(at.left(44.0).inset(2.0), Act::Plug(Plug::Notes(false)), "<", false, Tone::Green, one));
            out.push(key(at.right(44.0).inset(2.0), Act::Plug(Plug::Notes(true)), ">", false, Tone::Green, one));
            let letters = ((at.w - 12.0) / fonts.width(Face::Bold, 15.0, 0.0, "n")) as usize;
            let look = Look::Words { text: cut(&s.meant().name, letters), face: Face::Bold, size: 15.0, color: ink::BRIGHT, middle: true };
            out.push(Widget { at, act: Act::Nothing, look });
        }
        let mut put = |at: Rect, a, label: &str, lit, tone, dead| out.push(key(at.inset(2.0), Act::Plug(a), label, lit, tone, dead));
        let row = |i| Rect { h: hear.h.min(168.0), ..hear }.cell(i, 1, 3);
        for (i, f) in FROM.iter().enumerate().filter(|_| !plays) {
            put(row(0).cell(i, 3, 1), Plug::From(i), f, s.from == i, Tone::Green, false);
        }
        let run = app.player.as_ref().is_some_and(|p| p.deck == crate::plug::PLUG);
        let label = match (run, s.wanted) {
            (true, _) => "STOP",
            (_, true) => "WAIT..",
            _ => "PLAY",
        };
        put(row(1).cell(0, 3, 1), Plug::Play, label, run, Tone::Green, none);
        put(row(1).cell(1, 3, 1), Plug::With(true), "WITH IT", s.with || plays, Tone::Green, plays);
        put(row(1).cell(2, 3, 1), Plug::With(false), "WITHOUT IT", !s.with && !plays, Tone::Green, plays);
        let mut last = row(2);
        put(last.left(last.w / 3.0), Plug::Loop, "IT IS A LOOP", s.round && !plays, Tone::Green, plays);
        put(last, Plug::Keep, if s.keeping { "MAKING IT.." } else { "KEEP IT, AND PUT IT IN THE PLAYER" }, s.keeping, Tone::Amber, none || s.keeping);
    }

    pub fn draw_plug_dial(&self, p: &mut Painter, r: Rect, l: &Line) {
        glass(p, r, false);
        let room = track(r);
        let wide = p.fonts.width(Face::Bold, 14.0, 0.0, &l.value);
        let letters = ((room.w - wide - 14.0) / p.fonts.width(Face::Text, 13.0, 0.0, "n")).max(3.0) as usize;
        let base = r.y + (r.h * 0.40).clamp(13.5, 24.0);
        p.text(room.x, base, Face::Text, 13.0, 0.0, ink::TEXT, &cut(&l.name, letters));
        p.text(room.x + room.w - wide, base, Face::Bold, 14.0, 0.0, ink::BRIGHT, &l.value);
        let y = r.y + r.h - (r.h * 0.26).min(16.0);
        let at = |t: f32| room.x + room.w * t.clamp(0.0, 1.0);
        p.fill(Rect::new(room.x, y - 1.5, room.w, 3.0), 1.0, ink::EDGE, 0.9);
        p.fill(Rect::new(room.x, y - 1.5, at(l.turn) - room.x, 3.0), 1.0, ink::PHOSPHOR, 0.9);
        // Where it was made to be.
        p.fill(Rect::new(at(l.normal) - 0.75, y - 6.0, 1.5, 12.0), 0.0, ink::AMBER, 0.8);
        p.solid(Rect::new(at(l.turn) - 5.0, y - 7.0, 10.0, 14.0).within(r), Solid::new(Stuff::Metal((214, 206, 190)), 2.0, 2.6));
    }
}
