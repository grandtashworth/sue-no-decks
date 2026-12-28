//! What the page for pedals looks like: painted boxes with real dials on a board, a shelf of them,
//! and the stage.

use crate::app::{Act, App};
use crate::desk::{Desk, Look, Tone, Widget, draw_key, glass, key};
use crate::paint::{Face, Painter, Rect, Rgb, blend, ink};
use crate::stomp::{FROM, Hear, OWN, PATTERN, Stomp};
use decks_core::pedals::{MODELS, MOST, Sort};
use decks_core::song::PLAYERS;

/// A box on the board, as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Stompbox {
    model: usize,
    dials: Vec<f32>,
    on: bool,
    place: usize,
    count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    /// Name, how far back, how far to the side, and whether it is the one that is shown.
    all: Vec<(&'static str, f32, f32, bool)>,
}

/// Room for the three small keys over a box.
const TOOLS: f32 = 24.0;
const FOOT: f32 = 42.0;
/// How many boxes stand side by side on the shelf.
const ACROSS: usize = 12;

/// Somebody or something that can go through pedals, and what it goes through.
#[derive(Clone, Debug, PartialEq)]
pub struct RigCard {
    name: &'static str,
    /// Which box, and whether it is on.
    boxes: Vec<(usize, bool)>,
    lit: bool,
    sounds: bool,
}

fn body(r: Rect) -> Rect {
    Rect::new(r.x + 8.0, r.y + TOOLS + 2.0, r.w - 16.0, r.h - TOOLS - 4.0)
}

/// Where dial `k` of `n` is. Many are sliders beside each other, the rest are round.
fn dial(r: Rect, k: usize, n: usize) -> Rect {
    let mut b = body(r).inset(6.0);
    b.bottom(FOOT + 36.0);
    match n {
        5.. => b.cell(k, n, 1),
        4 => b.cell(k, 2, 2),
        3 if k == 2 => {
            let low = b.cell(2, 2, 2);
            Rect { x: b.x + b.w / 4.0, ..low }
        }
        3 => b.cell(k, 2, 2),
        n => {
            let high = b.h.min(110.0);
            Rect { y: b.y + (b.h - high) / 2.0, h: high, ..b }.cell(k, n, 1)
        }
    }
}

/// What the mouse is on: a dial, the switch, one of the keys over it, or just the box.
pub fn part(r: Rect, i: usize, dials: usize, at: (f32, f32)) -> Stomp {
    let mut top = r;
    let tools = top.top(TOOLS);
    if tools.has(at) {
        return [Stomp::Left(i), Stomp::Off(i), Stomp::Right(i)][(((at.0 - r.x) / r.w * 3.0) as usize).min(2)];
    }
    if at.1 > r.y + r.h - FOOT - 2.0 {
        return Stomp::Foot(i);
    }
    (0..dials).find(|k| dial(r, *k, dials).has(at)).map_or(Stomp::Box(i), |k| Stomp::Dial(i, k))
}

/// The floor, seen from where one listens: wide in front, narrow at the back wall.
fn floor(r: Rect) -> (Rect, f32, f32) {
    (r, r.y + r.h * 0.34, r.y + r.h - 24.0)
}

fn spot(r: Rect, back: f32, side: f32) -> (f32, f32) {
    let (r, far, near) = floor(r);
    // Further steps look smaller the further away they are.
    let t = (back / 10.0).powf(0.8);
    let half = r.w * (0.43 - 0.19 * t);
    (r.x + r.w / 2.0 + side / 5.0 * half, near + (far - near) * t)
}

/// The other way round: how far back and to the side the mouse is.
pub fn stand_at(r: Rect, (x, y): (f32, f32)) -> (f32, f32) {
    let (r, far, near) = floor(r);
    let t = ((near - y) / (near - far)).clamp(0.0, 1.0);
    let half = r.w * (0.43 - 0.19 * t);
    (t.powf(1.0 / 0.8) * 10.0, ((x - r.x - r.w / 2.0) / half * 5.0).clamp(-5.0, 5.0))
}

/// Who is under the mouse, by their place in what can go through the pedals.
pub fn who_at(app: &App, r: Rect, at: (f32, f32)) -> Option<usize> {
    let near = |s: (f32, f32)| (s.0 - at.0).hypot(s.1 - at.1);
    let all = app.on_stage();
    // Where two stand in one place, it is the one that was picked before.
    if all.iter().any(|a| a.3 && near(spot(r, a.1, a.2)) < 20.0) {
        return None;
    }
    let (d, name) = all.iter().map(|a| (near(spot(r, a.1, a.2)), a.0)).min_by(|a, b| a.0.total_cmp(&b.0))?;
    let from = PLAYERS.iter().position(|p| *p == name)? + OWN;
    (d < 20.0 && app.stomps.from >= OWN).then_some(from)
}

impl Desk {
    pub fn pedals(&self, app: &App, [what, board, shelf, stage]: [Rect; 4], out: &mut Vec<Widget>) {
        let s = &app.stomps;
        let mut r = what;
        // The band of the song first, then everything that stands by itself.
        let mut last = r.bottom(34.0);
        r.bottom(2.0);
        let mut high = r.top(r.h * 0.58);
        let mut low = r;
        for (row, name, all) in [(&mut high, "YOUR SONG", OWN..FROM.len()), (&mut low, "OTHERS", 0..OWN)] {
            let at = row.left(74.0);
            let look = Look::Words { text: name.into(), face: Face::Bold, size: 12.0, color: ink::DIM, middle: false };
            out.push(Widget { at, act: Act::Nothing, look });
            let n = all.len();
            for (k, i) in all.enumerate() {
                let rig = RigCard { name: FROM[i], boxes: app.boxes(i), lit: s.from == i, sounds: app.sounds(i) };
                out.push(Widget { at: row.cell(k, n, 1).inset(2.0), act: Act::Stomp(Stomp::From(i)), look: Look::Rig(Box::new(rig)) });
            }
        }
        let mut put = |at: Rect, a: Stomp, label: &str, lit, dead| out.push(key(at.inset(2.0), Act::Stomp(a), label, lit, Tone::Green, dead));
        let w = last.w;
        let band = app.with_band();
        let run = app.plays_rig() || app.running();
        let label = if run {
            "STOP"
        } else if s.making {
            "WAIT.."
        } else {
            "PLAY"
        };
        put(last.left(w * 0.11), Stomp::Play, label, run, false);
        put(last.left(w * 0.19), Stomp::Band, "EVERYBODY", band, app.bench.song.blocks.is_empty());
        put(last.left(w * 0.19), Stomp::Alone, &format!("ONLY {}", FROM[s.from]), !band, false);
        last.left(w * 0.015);
        put(last.left(w * 0.13), Stomp::Hear(Hear::With), "WITH PEDALS", s.hear == Hear::With, false);
        put(last.left(w * 0.11), Stomp::Hear(Hear::Without), "WITHOUT", s.hear == Hear::Without, false);
        let pattern = s.from == PATTERN;
        put(last.left(w * 0.11), Stomp::Hear(Hear::Song), "AS RECORDED", s.hear == Hear::Song, !pattern);
        let fits = pattern && app.apart.shown().is_some_and(|p| crate::stomp::can_match(p.kind));
        let label = if s.matching.is_some() { "STOP LOOKING" } else { "MATCH THE SONG" };
        put(last, Stomp::Match, label, s.matching.is_some(), !fits);

        let mut r = board;
        let mut top = r.top(35.0);
        let w = top.w;
        put(top.left(40.0), Stomp::Board(false), "<", false, false);
        let name = top.left(w * 0.22);
        put(top.left(40.0), Stomp::Board(true), ">", false, false);
        let idle = app.rig().is_idle();
        let bare = app.rig().board.is_empty();
        let keys = [
            (Stomp::Keep, "SAVE THIS BOARD", bare),
            (Stomp::Undo, "UNDO", !s.can_undo()),
            (Stomp::Clear, "CLEAR", idle),
            (Stomp::Deck, if s.from == 1 { "TO DECK A" } else { "TO DECK B" }, false),
            (Stomp::Pad, "PUT IT ON A PAD", s.from > 1 && s.from != PATTERN),
        ];
        for (i, (a, label, dead)) in keys.into_iter().enumerate() {
            put(top.cell(i, 5, 1), a, label, false, dead);
        }
        let look = Look::Readout { name: "THE BOARD", value: app.board_name(), tone: Tone::Green };
        out.push(Widget { at: name.inset(2.0), act: Act::Nothing, look });
        r.top(3.0);
        let all = app.board();
        // Few boxes are larger, but never so large that one looks like another thing.
        let wide = (r.w / all.len().max(1) as f32).min(190.0).max(r.w / MOST as f32);
        let mut row = Rect { x: r.x + (r.w - wide * all.len() as f32) / 2.0, w: wide * all.len() as f32, ..r };
        if all.is_empty() {
            let text = "No pedals. Press one on the shelf below, or choose a board with < and >.".into();
            let look = Look::Words { text, face: Face::Mono, size: 16.0, color: ink::DIM, middle: true };
            out.push(Widget { at: Rect { h: 60.0, y: r.y + r.h / 2.0 - 30.0, ..r }, act: Act::Nothing, look });
        }
        let count = all.len();
        for (i, p) in all.into_iter().enumerate() {
            let model = MODELS.iter().position(|m| m.name == p.model.name).unwrap_or(0);
            let look = Look::Stompbox(Box::new(Stompbox { model, dials: p.dials, on: p.on, place: i, count }));
            out.push(Widget { at: row.left(wide), act: Act::Stomp(Stomp::Box(i)), look });
        }

        let rows = MODELS.len().div_ceil(ACROSS);
        for i in 0..MODELS.len() {
            out.push(Widget { at: shelf.cell(i, ACROSS, rows).inset(2.0), act: Act::Stomp(Stomp::Add(i)), look: Look::Shelf(i, count >= MOST) });
        }
        out.push(Widget { at: stage, act: Act::Stage, look: Look::Stage(Box::new(Stage { all: app.on_stage() })) });
    }

    pub fn draw_rig(&self, p: &mut Painter, r: Rect, c: &RigCard) {
        draw_key(p, r, "", "", c.lit, Tone::Green, false);
        let ink_ = if c.lit { ink::VOID } else { ink::TEXT };
        let mut at = Rect::new(r.x + 14.0, r.y + 4.0, r.w - 20.0, r.h - 8.0);
        // A low card has its boxes beside its name, a high one below.
        let mut head = if r.h > 40.0 { at.top(at.h * 0.44) } else { at.left(at.w * 0.40) };
        let lamp = head.right(16.0);
        p.jewel((lamp.x + 8.0, lamp.y + lamp.h / 2.0), 4.5, (120, 214, 90), c.sounds);
        let size = 15.0f32.min(head.w / p.fonts.width(Face::Bold, 1.0, 0.0, c.name).max(0.1));
        p.text(head.x, head.y + head.h / 2.0 + size * 0.35, Face::Bold, size, 0.0, ink_, c.name);
        let row = at.inset(1.0);
        if c.boxes.is_empty() {
            p.text(row.x, row.y + row.h / 2.0 + 4.0, Face::Mono, 11.5, 0.0, if c.lit { ink::VOID } else { ink::DIM }, "no pedals");
            return;
        }
        let wide = (row.w / c.boxes.len() as f32).min(74.0);
        for (k, (i, on)) in c.boxes.iter().enumerate() {
            let m = &MODELS[*i];
            let b = Rect::new(row.x + k as f32 * wide, row.y, wide - 2.5, row.h);
            p.fill(b, 3.0, ink::VOID, 1.0);
            p.shade(b.inset(1.0), 2.5, blend(m.paint, (255, 244, 220), 0.14), blend(m.paint, ink::VOID, 0.25));
            let room = ((b.w - 5.0) / p.fonts.width(Face::Bold, 11.0, 0.0, "0")) as usize;
            let name: String = short(m.name).chars().take(room).collect();
            p.label(b, Face::Bold, 11.0, 0.0, lettering(m.paint), &name);
            if !on {
                p.fill(b, 3.0, ink::VOID, 0.62);
                p.line((b.x + 2.0, b.y + b.h - 3.0), (b.x + b.w - 2.0, b.y + 3.0), 1.4, ink::DIM, 0.9);
            }
        }
    }

    pub fn draw_shelf(&self, p: &mut Painter, r: Rect, i: usize, dead: bool) {
        let m = &MODELS[i];
        enclosure(p, r, 4.0, m.paint, i as u32, if dead { 0.5 } else { 0.0 });
        let text = lettering(m.paint);
        let lines = two_lines(m.name, 14);
        let size = 12.0f32.min((r.w - 14.0) / (lines.iter().map(|l| l.len()).max().unwrap_or(1) as f32 * 0.61));
        let high = size * 1.12;
        let top = r.y + r.h / 2.0 - high * (lines.len() as f32 - 1.0) / 2.0;
        for (k, l) in lines.iter().enumerate() {
            let at = Rect::new(r.x + 6.0, top + k as f32 * high - high / 2.0, r.w - 12.0, high);
            p.label(at, Face::Bold, size, 0.0, if dead { ink::FAINT } else { text }, l);
        }
    }

    pub fn draw_stompbox(&self, p: &mut Painter, r: Rect, s: &Stompbox) {
        let m = &MODELS[s.model];
        let b = body(r);
        let text = lettering(m.paint);
        // The cable from the one before, and on to the next.
        let y = b.y + b.h * 0.52;
        for (from, on, x) in [(r.x, s.place > 0, b.x), (b.x + b.w, s.place + 1 < s.count, b.x + b.w)] {
            if on {
                p.fill(Rect::new(from, y - 3.0, 8.0, 7.0), 0.0, (14, 13, 12), 1.0);
                p.fill(Rect::new(from, y - 2.0, 8.0, 1.4), 0.0, (96, 90, 80), 0.7);
            }
            p.shade(Rect::new(x - 3.5, y - 7.0, 7.0, 15.0), 1.5, (168, 162, 148), (70, 66, 58));
        }
        for (k, (label, dead)) in [("<", s.place == 0), ("X", false), (">", s.place + 1 == s.count)].into_iter().enumerate() {
            let at = Rect::new(r.x, r.y, r.w, TOOLS).cell(k, 3, 1).inset(2.0);
            p.fill(at, 2.0, (22, 21, 19), 1.0);
            p.outline(at, 2.0, 1.0, ink::EDGE, 0.6);
            p.label(at, Face::Bold, 13.0, 0.0, if dead { blend(ink::FAINT, ink::VOID, 0.6) } else { ink::TEXT }, label);
        }
        // Its shadow on the board.
        p.fill(Rect::new(b.x + 3.0, b.y + 5.0, b.w, b.h - 1.0), 7.0, ink::VOID, 0.55);
        let big = matches!(m.sort, Sort::Amp | Sort::Speaker);
        enclosure(p, b, if big { 3.0 } else { 7.0 }, m.paint, s.model as u32 * 31 + s.place as u32, 0.0);
        if m.sort == Sort::Speaker {
            // The cloth, with the cone showing through it.
            let c = Rect::new(b.x + 8.0, b.y + 8.0, b.w - 16.0, b.h - FOOT - 42.0);
            p.fill(c, 3.0, ink::VOID, 0.75);
            let (cx, cy, q) = (c.x + c.w / 2.0, c.y + c.h / 2.0, c.w.min(c.h) * 0.46);
            p.disc((cx, cy), q, (46, 44, 40), (16, 15, 14), 1.0);
            p.disc((cx, cy), q * 0.36, (66, 62, 56), (24, 23, 21), 1.0);
            let mut x = c.x + 2.0;
            while x < c.x + c.w - 1.0 {
                p.fill(Rect::new(x, c.y + 1.0, 1.0, c.h - 2.0), 0.0, (104, 96, 80), 0.20);
                x += 3.0;
            }
            let mut y = c.y + 2.0;
            while y < c.y + c.h - 1.0 {
                p.fill(Rect::new(c.x + 1.0, y, c.w - 2.0, 1.0), 0.0, (104, 96, 80), 0.14);
                y += 3.0;
            }
        } else if m.sort == Sort::Amp {
            // A panel of old brass behind the dials.
            let c = Rect::new(b.x + 6.0, b.y + 6.0, b.w - 12.0, b.h - FOOT - 42.0);
            p.shade(c, 2.0, (150, 126, 78), (104, 84, 48));
            p.wear(c, s.model as u32 + 5, 26);
            p.outline(c, 2.0, 1.0, (52, 42, 24), 0.9);
        }
        let n = s.dials.len();
        let brass = m.sort == Sort::Amp;
        for (k, v) in s.dials.iter().enumerate() {
            let at = dial(r, k, n);
            let name = m.dials[k].0;
            let legend = if brass {
                (26, 20, 10)
            } else if m.sort == Sort::Speaker {
                ink::TEXT
            } else {
                text
            };
            if n > 4 {
                slider(p, at, name, *v, legend);
            } else {
                knob(p, at, name, *v, legend, m.sort == Sort::Speaker);
            }
        }
        // The name, as it was once printed on.
        let plate = Rect::new(b.x + 5.0, b.y + b.h - FOOT - 34.0, b.w - 10.0, 32.0);
        let lines = two_lines(m.name, 15);
        let size = 14.5f32.min((plate.w - 2.0) / (lines.iter().map(|l| l.len()).max().unwrap_or(1) as f32 * 0.61));
        for (k, l) in lines.iter().enumerate() {
            let y = plate.y + plate.h / 2.0 + (k as f32 - (lines.len() as f32 - 1.0) / 2.0) * size * 1.12;
            p.label(Rect::new(plate.x, y - size / 2.0, plate.w, size), Face::Bold, size, 0.0, text, l);
        }
        // The switch, and the light that says whether it is on.
        let y = b.y + b.h - FOOT / 2.0 - 1.0;
        let lamp = (b.x + b.w * 0.24, y);
        p.jewel(lamp, 5.0, (206, 58, 34), s.on);
        let c = (b.x + b.w * 0.56, y);
        p.disc((c.0 + 1.0, c.1 + 2.0), 15.5, ink::VOID, ink::VOID, 1.0);
        p.disc(c, 14.5, (126, 122, 112), (44, 42, 38), 1.0);
        for i in 0..6 {
            let a = i as f32 * std::f32::consts::PI / 3.0;
            p.line((c.0 + a.cos() * 11.5, c.1 + a.sin() * 11.5), (c.0 + a.cos() * 14.0, c.1 + a.sin() * 14.0), 1.4, (24, 23, 21), 0.7);
        }
        p.disc((c.0, c.1 + 1.0), 9.5, (22, 21, 19), (22, 21, 19), 1.0);
        p.disc(c, 8.5, (222, 218, 206), (92, 88, 80), 1.0);
        if !s.on {
            p.fill(b, 7.0, ink::VOID, 0.32);
        }
    }

    pub fn draw_stage(&self, p: &mut Painter, r: Rect, s: &Stage) {
        glass(p, r, false);
        let ground = |back: f32, side: f32| spot(r, back, side);
        let dark = (40, 36, 30);
        for back in 0..=5 {
            let b = back as f32 * 2.0;
            p.line(ground(b, -5.0), ground(b, 5.0), 1.0, blend(ink::EDGE, dark, b / 14.0), 0.9);
        }
        for side in -2..=2 {
            let s = side as f32 * 2.5;
            p.line(ground(0.0, s), ground(10.0, s), 1.0, ink::EDGE, 0.45);
        }
        // The back wall.
        let (a, b) = (ground(10.0, -5.0), ground(10.0, 5.0));
        p.shade(Rect::new(a.0, r.y + 5.0, b.0 - a.0, a.1 - r.y - 5.0), 0.0, (20, 19, 17), (38, 35, 30));
        p.text(r.x + 8.0, r.y + 16.0, Face::Mono, 11.0, 0.0, ink::DIM, "FAR AWAY");
        p.label(Rect::new(r.x, r.y + r.h - 16.0, r.w, 13.0), Face::Mono, 11.0, 0.0, ink::DIM, "YOU LISTEN HERE");
        let mut all = s.all.clone();
        // Whoever is in front hides whoever is behind.
        all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.3.cmp(&b.3)));
        for (n, (name, back, side, mine)) in all.into_iter().enumerate() {
            let (x, y) = ground(back, side);
            let k = 1.15 - back * 0.045;
            let c = if mine { ink::BRIGHT } else { blend(ink::DIM, ink::VOID, back * 0.04) };
            p.fill(Rect::new(x - 11.0 * k, y - 2.0, 22.0 * k, 5.0 * k), 3.0, ink::VOID, 0.6);
            p.fill(Rect::new(x - 6.0 * k, y - 17.0 * k, 12.0 * k, 18.0 * k), 5.0 * k, c, 1.0);
            p.disc((x, y - 22.0 * k), 5.0 * k, c, blend(c, ink::VOID, 0.4), 1.0);
            let w = p.fonts.width(Face::Bold, 12.0, 0.0, name);
            // Names go to either side in turn, because many stand in the middle.
            let left = if n % 2 == 0 { (x + 12.0 * k).min(r.x + r.w - w - 5.0) } else { (x - 12.0 * k - w).max(r.x + 5.0) };
            p.fill(Rect::new(left - 2.0, y - 15.0, w + 4.0, 15.0), 2.0, ink::VOID, 0.7);
            p.text(left, y - 3.5, Face::Bold, 12.0, 0.0, if mine { ink::BRIGHT } else { ink::TEXT }, name);
        }
    }
}

/// Black or bone letters, whichever can be read on this paint.
fn lettering(c: Rgb) -> Rgb {
    let light = 0.3 * f32::from(c.0) + 0.59 * f32::from(c.1) + 0.11 * f32::from(c.2);
    if light > 112.0 { (18, 16, 13) } else { (232, 225, 205) }
}

/// The one word by which a box is known.
fn short(name: &str) -> &str {
    name.split(' ').max_by_key(|w| (w.len(), std::cmp::Reverse(name.find(w)))).unwrap_or(name)
}

fn two_lines(name: &str, long: usize) -> Vec<String> {
    if name.len() <= long {
        return vec![name.into()];
    }
    let mid = name.len() as f32 / 2.0;
    let at = name.match_indices(' ').map(|m| m.0).min_by(|a, b| (*a as f32 - mid).abs().total_cmp(&(*b as f32 - mid).abs()));
    at.map_or(vec![name.into()], |i| vec![name[..i].into(), name[i + 1..].into()])
}

/// A cast box that has been painted once and kicked for thirty years.
fn enclosure(p: &mut Painter, r: Rect, round: f32, paint: Rgb, seed: u32, faded: f32) {
    let c = blend(paint, ink::STEEL_DARK, faded);
    p.fill(r, round, (12, 11, 10), 1.0);
    let face = r.inset(1.0);
    p.shade(face, round, blend(c, (255, 244, 220), 0.16), blend(c, (10, 8, 6), 0.34));
    p.line((face.x + round, face.y + 1.0), (face.x + face.w - round, face.y + 1.0), 1.0, (255, 246, 224), 0.34);
    p.line((face.x + 1.0, face.y + round), (face.x + 1.0, face.y + face.h - round), 1.0, (255, 246, 224), 0.14);
    p.wear(face.inset(round * 0.4), seed, 20);
    p.chips(face, seed, (r.w * r.h / 2600.0) as usize + 3);
}

fn knob(p: &mut Painter, r: Rect, name: &str, v: f32, legend: Rgb, plate: bool) {
    let rad = ((r.h - 17.0).min(r.w) / 2.0 - 5.0).min(26.0);
    let c = (r.x + r.w / 2.0, r.y + (r.h - 14.0) / 2.0);
    let angle = |t: f32| (0.75 + 1.5 * t) * std::f32::consts::PI;
    let on = |t: f32, d: f32| (c.0 + angle(t).cos() * d, c.1 + angle(t).sin() * d);
    if plate {
        p.fill(Rect::new(r.x + 2.0, r.y + r.h - 16.0, r.w - 4.0, 15.0), 2.0, ink::VOID, 0.8);
    }
    for i in 0..=10 {
        let t = i as f32 / 10.0;
        p.line(on(t, rad + 2.0), on(t, rad + 4.5), 1.3, legend, 0.85);
    }
    p.knob(c, rad, on(v / 10.0, rad * 0.30), on(v / 10.0, rad * 0.90));
    p.label(Rect::new(r.x, r.y + r.h - 15.0, r.w, 13.0), Face::Bold, 11.0, 0.0, legend, name);
}

fn slider(p: &mut Painter, r: Rect, name: &str, v: f32, legend: Rgb) {
    let slot = Rect::new(r.x + r.w / 2.0 - 1.5, r.y + 4.0, 3.0, r.h - 26.0);
    for i in 0..=10 {
        let y = slot.y + slot.h * i as f32 / 10.0;
        p.line((slot.x - 4.0, y), (slot.x + 7.0, y), if i == 5 { 1.6 } else { 0.8 }, legend, 0.5);
    }
    p.fill(slot, 1.0, ink::VOID, 1.0);
    let y = slot.y + slot.h * (1.0 - v / 10.0);
    p.fill(Rect::new(slot.x - 5.5, y - 5.0, 14.0, 12.0), 2.0, ink::VOID, 0.6);
    p.shade(Rect::new(slot.x - 5.5, y - 6.0, 14.0, 11.0), 1.5, (214, 208, 190), (120, 114, 100));
    p.line((slot.x - 4.0, y - 0.5), (slot.x + 7.0, y - 0.5), 1.2, (28, 25, 20), 1.0);
    p.label(Rect::new(r.x - 1.0, r.y + r.h - 15.0, r.w + 2.0, 13.0), Face::Bold, 11.0, 0.0, legend, name);
}

#[test]
fn a_dial_a_switch_and_a_place_on_the_stage_are_hit_where_they_are_drawn() {
    let r = Rect::new(300.0, 200.0, 152.0, 262.0);
    let mid = |r: Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
    for m in MODELS {
        let n = m.dials.len();
        for k in 0..n {
            let d = dial(r, k, n);
            assert_eq!(part(r, 4, n, mid(d)), Stomp::Dial(4, k), "{}", m.name);
            assert!(d.w > 16.0 && d.h > 50.0 && d.y + d.h <= r.y + r.h - FOOT - 40.0, "{} {d:?}", m.name);
        }
    }
    assert_eq!(part(r, 1, 2, (376.0, 440.0)), Stomp::Foot(1));
    assert_eq!((part(r, 1, 2, (310.0, 205.0)), part(r, 1, 2, (440.0, 205.0))), (Stomp::Left(1), Stomp::Right(1)));
    let s = Rect::new(10.0, 20.0, 460.0, 160.0);
    for (b, x) in [(0.0, 0.0), (10.0, -5.0), (4.0, 3.0)] {
        let (back, side) = stand_at(s, spot(s, b, x));
        assert!((back - b).abs() < 0.05 && (side - x).abs() < 0.05, "{b} {x}: {back} {side}");
    }
}
