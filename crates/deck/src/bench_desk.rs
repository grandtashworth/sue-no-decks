//! What the page for building a song looks like.

use crate::app::{Act, App};
use crate::bench::{KEYS, Make};
use crate::desk::{Desk, Look, Tone, Widget, cut, glass, key};
use crate::material::{BRASS, Solid, Stuff};
use crate::paint::{Face, Painter, Rect, Rgb, blend, ink};
use decks_core::kit::KIT;
use decks_core::song::{LANES, SLOTS};

/// Red, amber and plain green mean something on this desk, so sounds have other colours.
pub const PINK: Rgb = (204, 118, 146);
pub const MINT: Rgb = (102, 172, 140);
pub const SKY: Rgb = (108, 150, 190);
pub const VIOLET: Rgb = (162, 124, 176);
pub const CYAN: Rgb = (56, 208, 226);
const LIME: Rgb = (190, 222, 84);
pub const PEACH: Rgb = (255, 160, 136);
const OWN: [Rgb; 8] = [CYAN, LIME, PEACH, VIOLET, MINT, PINK, SKY, (236, 226, 150)];

pub fn colour(slot: usize) -> Rgb {
    match KIT.get(slot) {
        Some(k) => [PINK, MINT, SKY, VIOLET][k.1.min(3)],
        None => OWN[slot % OWN.len()],
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    slot: usize,
    name: String,
    beats: String,
    /// How loud it is now, in steps, or silent.
    level: Option<u8>,
    held: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    lane: usize,
    span: usize,
    /// Pad, where from, how long, the pad's own length, and its name.
    blocks: Vec<(usize, usize, usize, usize, String)>,
    picked: Option<usize>,
    /// The line, in steps too small to see.
    head: u32,
    /// Which blocks are sounding.
    hot: Vec<bool>,
    ghost: Option<(usize, usize, usize)>,
    quiet: bool,
    /// Counts up when the sounds change, for the small graphs.
    ready: usize,
}

/// Steps per beat the line moves in.
const FINE: f32 = 32.0;

impl Desk {
    pub fn pads(&self, app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        let b = &app.bench;
        let mut side = r.right(250.0);
        side.left(12.0);
        let own = b.held.is_some_and(|s| s >= KIT.len() && b.song.pad(s).is_some());
        let plain = b.song.music.is_empty();
        let mut set = |mut row: Rect, down, up, name, value: String| {
            // The desk's own plain sounds have no players who could do it another way.
            let dead = plain && matches!(down, Make::Style(_) | Make::Effects(_) | Make::Weird(_));
            out.push(key(row.left(38.0).inset(2.0), Act::Make(down), "<", false, Tone::Green, dead));
            out.push(key(row.right(38.0).inset(2.0), Act::Make(up), ">", false, Tone::Green, dead));
            out.push(Widget { at: row.inset(2.0), act: Act::Nothing, look: Look::Readout { name, value, tone: Tone::Green } });
        };
        let music = if b.song.music.is_empty() { "PLAIN".into() } else { b.song.music.clone() };
        set(side.top(37.0), Make::Music(false), Make::Music(true), "KIND OF MUSIC", music);
        let mood = if b.song.mood.is_empty() { "ANY".into() } else { b.song.mood.clone() };
        set(side.top(37.0), Make::Mood(false), Make::Mood(true), "MOOD", mood);
        let style = if b.song.style.is_empty() { "AS THE MUSIC".into() } else { b.song.style.clone() };
        set(side.top(37.0), Make::Style(false), Make::Style(true), "PLAYED LIKE", style);
        let effects = if b.song.effects.is_empty() { "AS THE MUSIC".into() } else { b.song.effects.clone() };
        set(side.top(37.0), Make::Effects(false), Make::Effects(true), "EFFECTS", effects);
        set(side.top(37.0), Make::Weird(false), Make::Weird(true), "HOW WEIRD", ["NOT", "A BIT", "STRANGE", "VERY"][b.song.weird.min(3)].into());
        side.top(3.0);
        let keys = [
            (Make::Chop, if b.chopping { "LISTENING.." } else { "CHOP A SONG.." }, b.chopping, false),
            (Make::Sound, "ADD A SOUND..", false, false),
            (Make::Empty, "EMPTY THIS PAD", false, !own),
            (
                Make::Mine,
                if b.song.mine {
                    "FROM: ALL PACKS"
                } else if b.song.own {
                    "FROM: MY SONGS"
                } else {
                    "FROM: FREE PACKS"
                },
                !b.song.mine && !plain,
                plain,
            ),
        ];
        for (i, (m, name, lit, dead)) in keys.into_iter().enumerate() {
            out.push(key(side.cell(i, 2, 2).inset(3.0), Act::Make(m), name, lit, Tone::Green, dead));
        }
        let (_, levels) = app.meters();
        for slot in 0..SLOTS {
            let tile = Tile {
                slot,
                name: b.song.pad(slot).map_or(String::new(), |p| p.0.into()),
                beats: b.song.pad(slot).map_or(String::new(), |p| {
                    if p.2 % 4 == 0 { format!("{} BARS", p.2 / 4) } else { format!("{} BEATS", p.2) }.replace("1 BARS", "1 BAR")
                }),
                level: levels.get(&slot).map(|v| (v.min(1.0) * 10.0) as u8),
                held: b.held == Some(slot),
            };
            out.push(Widget { at: r.cell(slot, 8, 3).inset(3.0), act: Act::Pad(slot), look: Look::Pad(tile) });
        }
    }

    pub fn timeline(&self, app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        let b = &app.bench;
        let none = b.song.blocks.is_empty();
        let picked = b.picked.is_some();
        let run = app.running();
        let mut bar = r.top(42.0);
        let speed = bar.right(220.0);
        let keys = [
            (Make::Play, if run { "PAUSE" } else { "PLAY SONG" }, run, none),
            (Make::Start, "FROM THE START", false, none),
            (Make::Surprise, "SURPRISE ME", none, false),
            (Make::Add, "ADD AT THE LINE", false, b.held.is_none()),
            (Make::Copy, "COPY BLOCK", false, !picked),
            (Make::Remove, "REMOVE BLOCK", false, !picked),
            (Make::Undo, "UNDO", false, false),
            (Make::Again, "CLEAR THE SONG", false, none),
            (Make::ToTracks, "TO ALL TRACKS", false, none),
            (Make::ToDeck, "TO CUT + REMIX", false, none),
            (Make::Save, "SAVE SONG AS..", false, none),
        ];
        let n = keys.len();
        for (i, (m, name, lit, dead)) in keys.into_iter().enumerate() {
            out.push(key(bar.cell(i, n, 1).inset(2.0), Act::Make(m), name, lit, Tone::Green, dead));
        }
        out.push(key(speed.cell(0, 3, 1).inset(2.0), Act::Make(Make::Slower), "SLOWER", false, Tone::Green, false));
        let value = format!("{:.0}", b.song.bpm);
        out.push(Widget {
            at: speed.cell(1, 3, 1).inset(2.0),
            act: Act::Nothing,
            look: Look::Readout { name: "BEATS/MIN", value, tone: Tone::Green },
        });
        out.push(key(speed.cell(2, 3, 1).inset(2.0), Act::Make(Make::Faster), "FASTER", false, Tone::Green, false));
        r.top(6.0);
        let (levels, _) = app.meters();
        let head = (app.beat() * FINE) as u32;
        let span = b.span();
        let mut ruler = r.top(24.0);
        ruler.left(104.0);
        let end = b.song.end() as f32 * 60.0 / b.song.bpm;
        let clock = |s: f32| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
        let now = app.beat() * 60.0 / b.song.bpm;
        out.push(Widget {
            at: ruler,
            act: Act::Ruler,
            look: Look::Ruler { span, head, text: format!("{} OF {}", clock(now), clock(end)), parts: b.song.parts.clone() },
        });
        r.top(3.0);
        for (lane, name) in LANES.iter().enumerate() {
            let mut at = r.cell(lane, 1, LANES.len());
            at.h -= 3.0;
            let label = at.left(100.0);
            let quiet = b.song.quiet.contains(&lane);
            out.push(Widget { at: label, act: Act::Lane(lane), look: Look::Lane { name, quiet, level: (levels[lane].min(1.0) * 12.0) as u8 } });
            at.left(4.0);
            let mine = |i: usize| b.song.blocks[i].lane == lane;
            let beat = app.beat();
            let on = |k: &decks_core::song::Block| run && !quiet && beat >= k.at as f32 && beat < k.end() as f32;
            let row = Row {
                hot: b.song.blocks.iter().filter(|k| k.lane == lane).map(on).collect(),
                lane,
                span,
                blocks: b
                    .song
                    .blocks
                    .iter()
                    .filter(|k| k.lane == lane)
                    .map(|k| {
                        let (name, _, long) = b.song.pad(k.pad).unwrap_or(("", 0, k.beats));
                        (k.pad, k.at, k.beats, long, name.to_string())
                    })
                    .collect(),
                picked: b.picked.filter(|i| *i < b.song.blocks.len() && mine(*i)).map(|i| b.song.blocks[i].at),
                head,
                ghost: b.ghost.filter(|g| g.lane == lane).map(|g| (g.pad, g.at, g.beats)),
                quiet,
                ready: b.shapes.len() + usize::from(b.tuning),
            };
            out.push(Widget { at, act: Act::Row(lane), look: Look::Row(Box::new(row)) });
        }
    }

    pub fn draw_pad(&self, p: &mut Painter, r: Rect, t: &Tile) {
        let c = colour(t.slot);
        let letter = KEYS[t.slot / 8][t.slot % 8..=t.slot % 8].to_uppercase();
        p.solid(r, Solid::new(BRASS, 6.0, 1.4).sunk().frame(3.0));
        p.fill(r.inset(1.3), 5.0, (9, 7, 6), 1.0);
        let cap = r.inset(2.2);
        if t.name.is_empty() {
            p.solid(cap, Solid::new(Stuff::Bakelite((38, 33, 31)), 4.5, 3.0));
            p.text(r.x + 10.0, r.y + 20.0, Face::Bold, 14.0, 0.0, ink::FAINT, &letter);
            return p.label(r, Face::Text, 13.0, 0.0, ink::FAINT, "EMPTY");
        }
        let hot = t.level.map_or(0.0, |v| 0.35 + f32::from(v) * 0.065);
        p.solid(cap, Solid::new(Stuff::Lens(c, 0.34 + hot * 0.66), 4.5, 3.4));
        p.outline(cap, 5.0, if t.held { 2.4 } else { 1.0 }, if t.held { ink::TEXT } else { c }, if t.held { 1.0 } else { 0.25 });
        let dark = hot > 0.55;
        let text = if dark { ink::VOID } else { ink::TEXT };
        p.text(r.x + 10.0, r.y + 20.0, Face::Bold, 15.0, 0.0, if dark { ink::VOID } else { ink::TEXT }, &letter);
        let w = p.fonts.width(Face::Text, 12.0, 0.0, &t.beats);
        p.text(r.x + r.w - 9.0 - w, r.y + 19.0, Face::Text, 12.0, 0.0, text, &t.beats);
        let room = ((r.w - 18.0) / p.fonts.width(Face::Bold, 15.0, 0.0, "0")) as usize;
        p.text(r.x + 10.0, r.y + r.h - 11.0, Face::Bold, 15.0, 0.0, text, &cut(&t.name, room));
    }

    pub fn draw_ruler(&self, p: &mut Painter, r: Rect, span: usize, head: u32, text: &str, parts: &[(usize, String)]) {
        glass(p, r, false);
        // Say every bar, or every fourth when there are many.
        let step = if span > 128 { 16 } else { 4 };
        for beat in (0..span).step_by(step) {
            let x = r.x + r.w * beat as f32 / span as f32;
            p.line((x, r.y + 3.0), (x, r.y + r.h - 3.0), 1.0, ink::EDGE, 0.8);
            p.text(x + 4.0, r.y + 16.0, Face::Text, 12.0, 0.0, ink::DIM, &(beat / 4 + 1).to_string());
        }
        for (at, name) in parts.iter().filter(|p| p.0 < span) {
            let x = r.x + r.w * *at as f32 / span as f32;
            let w = p.fonts.width(Face::Bold, 13.0, 0.0, name) + 14.0;
            p.fill(Rect::new(x + 1.0, r.y + 2.0, w, r.h - 4.0), 2.0, ink::LOW, 1.0);
            p.text(x + 8.0, r.y + 16.5, Face::Bold, 13.0, 0.0, ink::TEXT, name);
        }
        let x = r.x + r.w * head as f32 / FINE / span as f32;
        p.fill(Rect::new(x - 5.0, r.y + 2.0, 10.0, r.h - 4.0).within(r), 2.0, ink::TEXT, 1.0);
        let w = p.fonts.width(Face::Bold, 13.0, 0.0, text) + 12.0;
        let at = Rect::new(r.x + r.w - w - 2.0, r.y + 2.0, w, r.h - 4.0);
        p.fill(at, 2.0, ink::VOID, 0.9);
        p.label(at, Face::Bold, 13.0, 0.0, ink::BRIGHT, text);
    }

    pub fn draw_lane(&self, p: &mut Painter, r: Rect, name: &str, quiet: bool, level: u8) {
        p.fill(r, 4.0, (9, 7, 6), 1.0);
        p.solid(r.inset(1.0), Solid::new(Stuff::Bakelite((66, 54, 46)), 3.0, 2.0));
        let lit = !quiet && level > 0;
        p.text(r.x + 10.0, r.y + r.h / 2.0 + 1.0, Face::Bold, 14.0, 0.0, if quiet { ink::FAINT } else { ink::TEXT }, name);
        if quiet {
            return p.text(r.x + 10.0, r.y + r.h - 5.0, Face::Text, 11.0, 0.0, ink::AMBER, "OFF");
        }
        let w = (r.w - 20.0) / 12.0;
        for i in 0..12 {
            let on = lit && i < usize::from(level);
            p.fill(
                Rect::new(r.x + 10.0 + i as f32 * w, r.y + r.h - 11.0, w - 1.5, 5.0),
                0.0,
                if on { ink::BRIGHT } else { ink::LOW },
                if on { 1.0 } else { 0.4 },
            );
        }
    }

    pub fn draw_row(&self, app: &App, p: &mut Painter, r: Rect, w: &Row) {
        // While a song plays only the line moves, many times a second. The rest is kept.
        let still = Row { head: 0, ..w.clone() };
        let mut kept = self.rows.borrow_mut();
        match &kept[w.lane] {
            Some((row, pix)) if *row == still && (pix.width(), pix.height()) == (p.pix.width(), p.pix.height()) => {
                p.pix.data_mut().copy_from_slice(pix.data())
            }
            _ => {
                self.draw_blocks(app, p, r, w);
                kept[w.lane] = Some((still, p.pix.clone()));
            }
        }
        let x = r.x + r.w * w.head as f32 / FINE / w.span as f32;
        p.fill(Rect::new(x - 1.0, r.y + 1.0, 2.0, r.h - 2.0).within(r), 0.0, ink::TEXT, 1.0);
    }

    fn draw_blocks(&self, app: &App, p: &mut Painter, r: Rect, w: &Row) {
        glass(p, r, w.ghost.is_some());
        let x = |beat: f32| r.x + r.w * beat / w.span as f32;
        for beat in (4..w.span).step_by(4) {
            let strong = beat % 16 == 0;
            p.fill(Rect::new(x(beat as f32), r.y + 2.0, 1.0, r.h - 4.0), 0.0, ink::EDGE, if strong { 0.55 } else { 0.22 });
        }
        for ((pad, at, beats, long, name), hot) in w.blocks.iter().zip(&w.hot) {
            let hot = *hot;
            let c = if w.quiet { ink::EDGE } else { colour(*pad) };
            let b = Rect::new(x(*at as f32) + 1.0, r.y + 2.5, x((at + beats) as f32) - x(*at as f32) - 2.0, r.h - 5.0);
            p.fill(b, 4.0, blend(c, ink::VOID, if hot { 0.42 } else { 0.66 }), 1.0);
            // The sound itself, once for each time it goes round.
            if let Some(shape) = app.bench.shapes.get(pad) {
                let mid = b.y + b.h * 0.62;
                let step = 3.0;
                let each = r.w * *long as f32 / w.span as f32;
                for i in 0..((b.w - 4.0) / step) as usize {
                    let d = i as f32 * step;
                    let v = shape[((d % each / each * shape.len() as f32) as usize).min(shape.len() - 1)];
                    let h = (v * b.h * 0.33).max(0.6);
                    p.fill(Rect::new(b.x + 2.0 + d, mid - h, 1.8, h * 2.0), 0.0, c, if hot { 0.95 } else { 0.6 });
                }
                for i in 1..beats.div_ceil(*long) {
                    p.fill(Rect::new(x((at + i * long) as f32), b.y + 3.0, 1.0, b.h - 6.0), 0.0, ink::VOID, 0.8);
                }
            }
            let on = w.picked == Some(*at);
            p.outline(b, 4.0, if on { 2.2 } else { 1.0 }, if on { ink::TEXT } else { c }, if on { 1.0 } else { 0.8 });
            let room = ((b.w - 10.0) / p.fonts.width(Face::Bold, 12.0, 0.0, "0")) as usize;
            if room > 2 {
                p.text(b.x + 6.0, b.y + 12.5, Face::Bold, 12.0, 0.0, ink::TEXT, &cut(name, room));
            }
            if on {
                p.fill(Rect::new(b.x + b.w - 6.0, b.y + 8.0, 3.0, b.h - 16.0), 1.0, ink::TEXT, 1.0);
            }
        }
        if w.blocks.is_empty() && w.lane == 2 && app.bench.song.blocks.is_empty() && w.ghost.is_none() {
            p.label(r, Face::Bold, 17.0, 0.0, ink::DIM, "DRAG A PAD DOWN HERE, OR PRESS SURPRISE ME TO GET A WHOLE SONG AND CHANGE IT");
        }
        if let Some((pad, at, beats)) = w.ghost {
            let b = Rect::new(x(at as f32) + 1.0, r.y + 2.5, x((at + beats).min(w.span) as f32) - x(at as f32) - 2.0, r.h - 5.0);
            p.fill(b, 4.0, colour(pad), 0.45);
            p.outline(b, 4.0, 2.0, ink::TEXT, 1.0);
        }
    }
}
