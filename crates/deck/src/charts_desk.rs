//! What the page with the standards looks like.

use crate::app::{Act, App, Field};
use crate::charts::{CHART, LETTERS, PARTS, ROW, Std, Tabbed, glow, songs};
use crate::desk::{Desk, Look, Tone, Widget, cut, glass, key};
use crate::paint::{Face, Fonts, Painter, Rect, ink};
use decks_score::chart::FEELS;
use decks_score::gp::Q;

/// One bar of a chart.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    /// Its number, and the letter of the part that begins with it.
    number: String,
    /// The chords and the beat each is on, as a part of the bar.
    chords: Vec<(f32, String)>,
    /// Where in the bar the music is, if it is in this one.
    now: Option<f32>,
    /// The chorus begins or ends here.
    edge: [bool; 2],
}

/// One bar of a tab.
#[derive(Clone, Debug, PartialEq)]
pub struct TabBar {
    number: String,
    strings: usize,
    /// From where to where in the bar, on which string from the top, and the number of the fret.
    notes: Vec<(f32, f32, u8, String)>,
    /// Where in the bar the music is, if it is in this one.
    now: Option<f32>,
    /// It goes round from here, and back from here.
    edge: [bool; 2],
}

/// Somebody in the band, and how brightly their light burns.
#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    name: String,
    glow: f32,
    muted: bool,
    seen: bool,
}

/// Lights beside each other, and how high a row of them is.
const LIGHTS: usize = 8;
const LIGHT: f32 = 22.0;

impl Light {
    pub fn new(name: String, glow: f32, muted: bool) -> Light {
        Light { name, glow, muted, seen: false }
    }
}

impl TabBar {
    fn of(t: &Tabbed, k: usize, now: Option<f32>) -> TabBar {
        let (bar, line) = (&t.all.bars[k], &t.all.lines[t.seen]);
        let long = bar.long().max(Q / 8) as f32;
        let mut notes: Vec<(f32, f32, u8, String)> = vec![];
        for s in line.bars.get(k).into_iter().flatten() {
            let end = (s.at + s.long) as f32 / long;
            for n in &s.notes {
                if n.tied {
                    // It is the one before that rings on.
                    if let Some(o) = notes.iter_mut().rev().find(|o| o.2 == n.string) {
                        o.1 = end;
                    }
                    continue;
                }
                notes.push((s.at as f32 / long, end, n.string, if n.dead { "x".into() } else { n.fret.to_string() }));
            }
        }
        let part = if bar.part.is_empty() { String::new() } else { format!("  {}", bar.part) };
        TabBar { number: format!("{}{part}", k + 1), strings: line.strings.len().clamp(1, 7), notes, now, edge: [bar.open, bar.back > 0] }
    }
}

impl Desk {
    pub fn songbook(&self, app: &App, fonts: &Fonts, [mut list, mut sheet, band]: [Rect; 3], out: &mut Vec<Widget>) {
        let c = &app.charts;
        let words =
            |at, text: String, face, size, color| Widget { at, act: Act::Nothing, look: Look::Words { text, face, size, color, middle: false } };
        let find = list.top(30.0).inset(1.0);
        out.push(self.text(find, Field::Charts, &c.search, app.focus == Some(Field::Charts), "Search artists and songs", fonts));
        let kinds = list.top(32.0);
        for (i, name) in ["ALL", "CHORDS", "TABS"].into_iter().enumerate() {
            out.push(key(kinds.cell(i, 3, 1).inset(2.0), Act::Chart(Std::Kind(i)), name, c.kind == i, Tone::Green, false));
        }
        let by = c.artist();
        if let Some(a) = by {
            let mut top = list.top(32.0);
            let back = Act::Chart(Std::Artists);
            out.push(key(top.left(118.0).inset(2.0), back, "< ARTISTS", false, Tone::Amber, false));
            let room = ((top.w - 12.0) / fonts.width(Face::Bold, 14.0, 0.0, "n")) as usize;
            top.left(8.0);
            out.push(words(top, cut(&a.name, room), Face::Bold, 14.0, ink::AMBER));
        } else if c.artists.len() > 1 {
            let grid = list.top(46.0);
            for (i, l) in LETTERS.char_indices() {
                out.push(key(grid.cell(i, 13, 2).inset(1.0), Act::Chart(Std::Letter(i)), &l.to_string(), false, Tone::Green, false));
            }
        }
        list.top(2.0);
        let lines = (list.h / 27.0).max(1.0) as usize;
        let from = c.scroll.min(c.rows().saturating_sub(1));
        for i in 0..lines {
            let at = list.cell(i, 1, lines);
            let act = Act::Chart(Std::Row(i));
            if let Some(a) = c.artists.get(from + i).filter(|_| by.is_none()) {
                let look = Look::Song { title: a.name.clone(), facts: songs(a.songs.len()).to_uppercase(), hear: "", picked: false, playing: false };
                out.push(Widget { at, act, look });
                continue;
            }
            let Some(k) = by.and_then(|a| a.songs.get(from + i)) else {
                let text = match (i, c.looking, c.all.is_empty()) {
                    (0, true, _) => "Reading the songs..",
                    (0, false, true) => "There are no songs here.",
                    (0, ..) if c.artists.is_empty() => "None of them fits.",
                    _ => "",
                };
                out.push(words(at, text.into(), Face::Text, 13.0, ink::FAINT));
                continue;
            };
            let e = &c.all[*k];
            let picked = c.picked.as_ref() == Some(&e.file);
            let playing = picked && app.player.as_ref().is_some_and(|p| p.deck == CHART);
            out.push(Widget { at, act, look: Look::Song { title: e.title.clone(), facts: e.facts.clone(), hear: "", picked, playing } });
        }

        match &c.now {
            None => {
                sheet.top(12.0);
                let text = "The songbook: thousands of songs as chords, many with their tune, and thousands of guitar tabs with every instrument. Pick one on the left and it is here, bar by bar.\n\nPut it in any key, and the desk's own band plays it. Mute your own part, and play or rap over the rest.";
                out.push(words(sheet, text.into(), Face::Text, 16.0, ink::DIM));
            }
            Some(w) => {
                let now = w.sheet();
                let mut top = sheet.top(32.0);
                let mut facts = format!("{}   {:.0} BPM", w.key(), now.bpm);
                if w.tab.is_none() {
                    facts += &format!("   {}/4", now.time);
                }
                let look = Look::Words { text: facts.clone(), face: Face::Bold, size: 15.0, color: ink::PHOSPHOR, middle: true };
                out.push(Widget { at: top.right(fonts.width(Face::Bold, 15.0, 0.0, &facts) + 24.0), act: Act::Nothing, look });
                let room = (top.w / fonts.width(Face::Bold, 18.0, 0.0, "n")) as usize;
                out.push(words(top, cut(&now.title, room), Face::Bold, 18.0, ink::AMBER));
                sheet.top(4.0);
                let at = app.chart_now();
                // Everyone who plays has a light, also those whose notes aren't on the page now.
                let who = c.made.as_ref().filter(|_| at.is_some()).map(|m| m.who.clone());
                let lights: Vec<Light> = match &w.tab {
                    Some(t) => t
                        .lines
                        .iter()
                        .enumerate()
                        .map(|(i, l)| {
                            let spans = who.as_ref().and_then(|w| w.get(i)).zip(at);
                            let glow = spans.map_or(0.0, |(s, at)| glow(&s.1, at.seconds));
                            Light { name: t.name(*l), glow, muted: t.quiet.contains(l), seen: *l == t.seen }
                        })
                        .collect(),
                    None => who
                        .iter()
                        .flat_map(|w| w.iter())
                        .zip(at.iter().cycle())
                        .map(|(s, at)| Light { name: s.0.clone(), glow: glow(&s.1, at.seconds), muted: false, seen: false })
                        .collect(),
                };
                let rows = lights.len().div_ceil(LIGHTS).clamp(1, 3);
                let strip = sheet.top(LIGHT * rows as f32);
                for (i, l) in lights.into_iter().enumerate().take(rows * LIGHTS) {
                    let act = if w.tab.is_some() { Act::Chart(Std::Part(i)) } else { Act::Nothing };
                    out.push(Widget { at: strip.cell(i, LIGHTS, rows).inset(1.0), act, look: Look::Light(l) });
                }
                sheet.top(2.0);
                let all = w.bars().div_ceil(ROW);
                let strings = w.tab.as_ref().map_or(0, |t| t.all.lines[t.seen].strings.len().clamp(4, 7));
                let high = if strings == 0 { 50.0 } else { 26.0 + strings as f32 * 12.0 };
                let fits = ((sheet.h / high) as usize).clamp(1, all.max(1));
                let heard = at.map(|n| n.bar);
                let part_of = |k: usize| at.filter(|n| n.bar == k).map(|n| n.part);
                // The page turns with the music.
                let down = heard.map_or(c.down, |b| (b / ROW).saturating_sub(fits / 2)).min(all - fits.min(all));
                let grid = Rect { h: (sheet.h / fits as f32).min(high * 1.48) * fits as f32, ..sheet };
                for i in 0..fits * ROW {
                    let k = down * ROW + i;
                    if let Some(t) = w.tab.as_ref().filter(|_| k < w.bars()) {
                        let look = Look::TabBar(Box::new(TabBar::of(t, k, part_of(k))));
                        out.push(Widget { at: grid.cell(i, ROW, fits).inset(2.0), act: Act::Chart(Std::Bar(k)), look });
                        continue;
                    }
                    let Some(b) = now.bars.get(k) else { break };
                    let chords = b[..now.time].iter().enumerate().filter_map(|(n, x)| Some((n as f32 / now.time as f32, now.name((*x)?))));
                    let part = now.marks.iter().find(|m| m.0 == k).map_or(String::new(), |m| format!("  {}", m.1));
                    let look = Look::ChartBar(Box::new(Bar {
                        number: format!("{}{part}", k + 1),
                        chords: chords.collect(),
                        now: part_of(k),
                        edge: [k == now.start, k == now.end],
                    }));
                    out.push(Widget { at: grid.cell(i, ROW, fits).inset(2.0), act: Act::Chart(Std::Bar(k)), look });
                }
            }
        }

        let none = c.now.is_none();
        let row = |i| Rect { h: band.h.min(168.0), ..band }.cell(i, 1, 3);
        let mut put = |at: Rect, a, label: &str, lit, tone, dead| out.push(key(at.inset(2.0), Act::Chart(a), label, lit, tone, dead));
        if let Some(t) = c.now.as_ref().and_then(|w| w.tab.as_ref()) {
            let (mute, only) = (t.quiet.contains(&t.seen), t.only());
            let keys = [
                ("LOWER", Std::Key(false), false),
                ("HIGHER", Std::Key(true), false),
                ("SLOWER", Std::Speed(false), false),
                ("FASTER", Std::Speed(true), false),
                ("MUTE IT", Std::Mute, mute),
                ("ONLY IT", Std::Only, only),
            ];
            for (i, (label, a, lit)) in keys.into_iter().enumerate() {
                put(row(0).cell(i, 6, 1), a, label, lit, Tone::Green, false);
            }
            let from = t.place() / PARTS * PARTS;
            let more = t.lines.len() > PARTS;
            let many = PARTS + usize::from(more);
            for (i, l) in t.lines.iter().enumerate().skip(from).take(PARTS) {
                put(row(1).cell(i - from, many, 1), Std::Part(i), &cut(&t.name(*l), 11), *l == t.seen, Tone::Green, false);
            }
            if more {
                put(row(1).cell(PARTS, many, 1), Std::More, "MORE >", false, Tone::Amber, false);
            }
        } else {
            for (i, (label, a)) in [
                ("LOWER", Std::Key(false)),
                ("HIGHER", Std::Key(true)),
                ("SLOWER", Std::Speed(false)),
                ("FASTER", Std::Speed(true)),
                ("LESS", Std::Rounds(false)),
                ("MORE", Std::Rounds(true)),
            ]
            .into_iter()
            .enumerate()
            {
                put(row(0).cell(i, 7, 1), a, label, false, Tone::Green, none);
            }
            let time = c.now.as_ref().map_or(4, |w| w.chart.time);
            put(row(0).cell(6, 7, 1), Std::Time, &format!("{time}/4"), false, Tone::Green, none);
            for (i, (feel, name)) in FEELS.iter().enumerate() {
                put(row(1).cell(i, 6, 1), Std::Feel(i), name, c.now.as_ref().is_some_and(|w| w.chart.feel == *feel), Tone::Green, none);
            }
            let tune = c.now.as_ref().is_some_and(|w| w.tune);
            put(row(1).cell(5, 6, 1), Std::Tune, "TUNE", tune, Tone::Green, c.now.as_ref().is_none_or(|w| w.chart.tune.is_empty()));
        }
        let run = app.player.as_ref().is_some_and(|p| p.deck == CHART);
        let label = match (run, c.waits()) {
            (true, _) => "STOP",
            (_, true) => "WAIT..",
            _ => "PLAY",
        };
        let last = row(2);
        put(last.cell(0, 3, 1), Std::Play, label, run, Tone::Green, none);
        put(last.cell(1, 3, 1), Std::Keep, "KEEP IT", false, Tone::Amber, none);
        put(last.cell(2, 3, 1), Std::Notes, "NOTES TO PLUGINS", false, Tone::Amber, none);
    }

    pub fn draw_bar(&self, p: &mut Painter, r: Rect, b: &Bar) {
        glass(p, r, b.now.is_some());
        p.text(r.x + 7.0, r.y + 13.0, Face::Bold, 11.0, 0.0, ink::DIM, &b.number);
        for (on, x) in [(b.edge[0], r.x + 2.0), (b.edge[1], r.x + r.w - 4.0)] {
            if on {
                p.fill(Rect::new(x, r.y + 3.0, 2.0, r.h - 6.0), 0.0, ink::AMBER, 0.9);
            }
        }
        let room = r.w - 16.0;
        let base = r.y + r.h - (r.h * 0.24).min(16.0);
        for (i, (at, name)) in b.chords.iter().enumerate() {
            let until = b.chords.get(i + 1).map_or(1.0, |n| n.0);
            let wide = (until - at) * room - 4.0;
            // A long name in a short place is written smaller.
            let size = (16.0 * wide / p.fonts.width(Face::Bold, 16.0, 0.0, name).max(1.0)).clamp(9.0, 16.0);
            // Only the chord that is held is bright.
            let on = b.now.is_some_and(|n| n >= *at && n < until);
            p.text(r.x + 8.0 + at * room, base, Face::Bold, size, 0.0, if on { ink::BRIGHT } else { ink::TEXT }, name);
        }
        if let Some(n) = b.now {
            line(p, r.x + 8.0 + n * room, r);
        }
    }
}

/// Where the music is.
fn line(p: &mut Painter, x: f32, r: Rect) {
    p.fill(Rect::new(x - 2.5, r.y + 3.0, 5.0, r.h - 6.0), 2.0, ink::PHOSPHOR, 0.22);
    p.fill(Rect::new(x - 0.75, r.y + 3.0, 1.5, r.h - 6.0), 0.0, ink::PHOSPHOR, 0.95);
}

impl Desk {
    pub fn draw_light(&self, p: &mut Painter, r: Rect, l: &Light) {
        p.fill(r, 3.0, (12, 18, 16), 1.0);
        if l.glow > 0.0 {
            p.fill(r, 3.0, ink::PHOSPHOR, l.glow * 0.4);
        }
        if l.seen {
            p.fill(Rect::new(r.x + 2.0, r.y + r.h - 2.0, r.w - 4.0, 2.0), 0.0, ink::AMBER, 0.9);
        }
        let lamp = Rect::new(r.x + 5.0, r.y + r.h / 2.0 - 3.5, 7.0, 7.0);
        p.fill(lamp, 3.5, ink::DIM, 0.35);
        p.fill(lamp, 3.5, ink::PHOSPHOR, l.glow);
        let size = if r.h > 22.0 { 14.0 } else { 11.0 };
        let name = if l.muted && r.h <= 22.0 { format!("{} OFF", cut(&l.name, 6)) } else { l.name.clone() };
        let room = ((r.w - 20.0) / p.fonts.width(Face::Bold, size, 0.0, "N")) as usize;
        let color = if l.muted {
            ink::FAINT
        } else if l.glow > 0.0 {
            ink::BRIGHT
        } else {
            ink::DIM
        };
        p.text(r.x + 16.0, r.y + r.h / 2.0 + size * 0.36, Face::Bold, size, 0.0, color, &cut(&name, room));
    }

    pub fn draw_tab_bar(&self, p: &mut Painter, r: Rect, b: &TabBar) {
        glass(p, r, b.now.is_some());
        let room = Rect { x: r.x + 10.0, y: r.y + 20.0, w: r.w - 20.0, h: r.h - 26.0 };
        let long = (room.w / p.fonts.width(Face::Bold, 11.0, 0.0, "n")) as usize;
        p.text(r.x + 7.0, r.y + 13.0, Face::Bold, 11.0, 0.0, ink::DIM, &cut(&b.number, long));
        let gap = room.h / b.strings.max(4) as f32;
        let y = |s: usize| room.y + (s as f32 + 0.5) * gap;
        for s in 0..b.strings {
            p.fill(Rect::new(r.x + 3.0, y(s), r.w - 6.0, 1.0), 0.0, ink::DIM, 0.35);
        }
        for (on, x) in [(b.edge[0], r.x + 2.0), (b.edge[1], r.x + r.w - 4.0)] {
            if on {
                p.fill(Rect::new(x, r.y + 3.0, 2.0, r.h - 6.0), 0.0, ink::AMBER, 0.9);
            }
        }
        let size = (gap * 1.05).clamp(9.0, 14.0);
        for (at, end, s, fret) in b.notes.iter().filter(|n| usize::from(n.2) < b.strings) {
            let w = p.fonts.width(Face::Bold, size, 0.0, fret);
            let (x, y) = (room.x + at * (room.w - w), y(usize::from(*s)));
            // The string stops for its number, so that it can be read.
            // While it sounds it is dark on light, which is seen from the corner of an eye.
            let on = b.now.is_some_and(|n| n >= *at && n < *end);
            p.fill(Rect::new(x - 1.5, y - size * 0.4, w + 3.0, size * 0.8), 1.0, if on { ink::AMBER } else { (12, 18, 16) }, 1.0);
            p.text(x, y + size * 0.36, Face::Bold, size, 0.0, if on { (12, 18, 16) } else { ink::TEXT }, fret);
        }
        if let Some(n) = b.now {
            line(p, room.x + n * (room.w - 6.0) + 3.0, r);
        }
    }
}
