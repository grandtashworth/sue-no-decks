//! What the rap booth looks like.

use crate::app::{Act, App, Field};
use crate::booth::{BOOTH, Bo, HIGH, LANES, LOW, Shape, WHERE};
use crate::desk::{Desk, Look, Tone, Widget, cut, glass, key};
use crate::flow::FEELS;
use crate::paint::{Face, Fonts, Painter, Rect, ink};
use crate::plug_desk::Line;
use decks_core::noise;
use decks_core::vox::{self, CHORUSES, LEADS};

/// One timeline, from the beginning to the end.
#[derive(Clone, Debug, PartialEq)]
pub struct Lane {
    note: String,
    shape: Shape,
    /// Where bars begin, as a part of all of it, and the number of every fourth.
    bars: Vec<(f32, usize)>,
    head: u32,
    all: bool,
}

impl Lane {
    /// One sound by itself, without bars.
    pub fn plain(shape: Shape, part: f32) -> Lane {
        Lane { note: String::new(), shape, bars: vec![], head: (part * STEPS) as u32, all: false }
    }
}

const STEPS: f32 = 3000.0;

impl Desk {
    pub fn booth(&self, app: &App, fonts: &Fonts, [mut lanes, mut rec, mut voice, mut mind]: [Rect; 4], out: &mut Vec<Widget>) {
        let b = &app.booth;
        let now = &b.now;
        let words = |at, text: String, size, color| Widget {
            at,
            act: Act::Nothing,
            look: Look::Words { text, face: Face::Text, size, color, middle: false },
        };
        let recording = app.recorder.as_ref().is_some_and(|r| r.deck == BOOTH);
        let runs = !recording && app.player.as_ref().is_some_and(|p| p.deck == BOOTH);

        // The timelines, with a fader beside each.
        let mut keys = lanes.right((lanes.w * 0.12).max(130.0));
        keys.left(6.0);
        let long = b.long();
        let (first, bar) = (now.first(), now.gap() * 4.0);
        let mut bars = vec![];
        if long > 0.0 && now.beat.is_some() {
            // Not so many that they are all one sees.
            let step = [1usize, 2, 4, 8, 16, 32].into_iter().find(|s| long / (bar * *s as f32) < 48.0).unwrap_or(64);
            bars = (0..).step_by(step).map(|i| (first + i as f32 * bar, i + 1)).take_while(|x| x.0 < long).map(|x| (x.0 / long, x.1)).collect();
        }
        let head = if long > 0.0 { (app.booth_line() / long * STEPS).min(STEPS) as u32 } else { 0 };
        // Whoever raps needs the words, large, and only one timeline.
        let whole = lanes;
        if b.flow.on {
            let mut row = lanes.top(34.0);
            let mut put = |at: Rect, a, label: &str, lit, tone, dead| out.push(key(at.inset(2.0), Act::Booth(a), label, lit, tone, dead));
            let w = row.w;
            put(row.right(w * 0.13), Bo::Tap, if b.tapping.is_some() { "DONE" } else { "TAP IT" }, b.tapping.is_some(), Tone::Red, recording);
            let feel = if b.flow.taps.is_empty() { FEELS[b.flow.feel.min(FEELS.len() - 1)].0 } else { "AS TAPPED" };
            put(row.right(w * 0.15), Bo::Feel, feel, !b.flow.taps.is_empty(), Tone::Amber, false);
            put(row.right(w * 0.14), Bo::Beats, &format!("{} BEATS A LINE", b.flow.beats), false, Tone::Green, false);
            put(row.right(w * 0.045), Bo::Bar(true), ">", false, Tone::Green, false);
            let bar = row.right(w * 0.12);
            put(row.right(w * 0.045), Bo::Bar(false), "<", false, Tone::Green, b.flow.bar == 0);
            put(row.left(w * 0.045), Bo::Source(false), "<", false, Tone::Green, false);
            put(row.right(w * 0.045), Bo::Source(true), ">", false, Tone::Green, false);
            let label = |text: String, color| Look::Words { text, face: Face::Bold, size: 13.0, color, middle: true };
            out.push(Widget { at: bar, act: Act::Nothing, look: label(format!("FROM BAR {}", b.flow.bar + 1), ink::PHOSPHOR) });
            let name = cut(&app.booth_words().0, (row.w / fonts.width(Face::Bold, 13.0, 0.0, "N")) as usize);
            out.push(Widget { at: row, act: Act::Nothing, look: label(name, ink::AMBER) });
            lanes.bottom(whole.h / 5.0);
            out.push(Widget { at: lanes.inset(1.5), act: Act::Booth(Bo::Hit), look: Look::Verse(Box::new(app.booth_verse())) });
        }
        for (i, name) in LANES.into_iter().enumerate().filter(|l| !b.flow.on || l.0 == 4) {
            let mut at = whole.cell(i, 1, 5).inset(1.5);
            let mut side = at.left((whole.w * 0.15).max(150.0));
            side.right(4.0);
            if i < 4 {
                let v = now.levels[i];
                let value = if v <= LOW { "OFF".into() } else { format!("{v:+.1} dB") };
                let turn = |v: f32| (v - LOW) / (HIGH - LOW);
                let line = Line { name: name.into(), value, turn: turn(v), normal: turn(0.0) };
                out.push(Widget { at: side, act: Act::Booth(Bo::Level(i)), look: Look::PlugDial(Box::new(line)) });
            } else {
                let text = format!("TOGETHER  {}:{:02}", long as u32 / 60, long as u32 % 60);
                let look = Look::Words { text, face: Face::Bold, size: 14.0, color: ink::AMBER, middle: true };
                out.push(Widget { at: side, act: Act::Nothing, look });
            }
            let note = match i {
                0 => now.beat.as_ref().map_or("NO BEAT".into(), |k| format!("{}   {:.0} BPM", k.name, 60.0 / k.gap)),
                1 => format!("{}   {} ON", LEADS[now.lead].name, now.takes.iter().filter(|t| t.on).count()),
                2 => now.chorus.iter().map(|c| CHORUSES[*c].name).collect::<Vec<_>>().join(" + "),
                3 => now.behind.iter().filter(|x| x.on).map(|x| x.words.as_str()).collect::<Vec<_>>().join(" + "),
                _ => String::new(),
            };
            let lane = Lane { note, shape: b.done.shapes[i].clone(), bars: bars.clone(), head, all: i == 4 };
            out.push(Widget { at, act: Act::Booth(Bo::Lane(i)), look: Look::BoothLane(Box::new(lane)) });
        }
        let empty = now.beat.is_none() && now.takes.is_empty() && now.behind.is_empty();
        let mut put = |at: Rect, a, label: &str, lit, tone, dead| out.push(key(at.inset(2.0), Act::Booth(a), label, lit, tone, dead));
        let play = if runs {
            "PAUSE"
        } else if b.waits() {
            "WAIT.."
        } else {
            "PLAY"
        };
        put(keys.cell(0, 1, 5), Bo::Lyrics, "LYRICS", b.flow.on, Tone::Amber, false);
        put(keys.cell(1, 1, 5), Bo::Play, play, runs, Tone::Green, empty || recording);
        put(keys.cell(2, 1, 5), Bo::Start, "TO THE START", false, Tone::Green, empty || recording);
        put(keys.cell(3, 1, 5), Bo::Keep, "KEEP IT", false, Tone::Amber, empty || recording);
        put(keys.cell(4, 1, 5), Bo::Tracks, "ALL TRACKS", false, Tone::Amber, empty || recording);

        // A beat, and a microphone.
        let row = rec.top(33.0);
        put(row.cell(0, 2, 1), Bo::List(false), "BEATS", !b.takes, Tone::Green, false);
        put(row.cell(1, 2, 1), Bo::List(true), &format!("MY TAKES {}", now.takes.len()), b.takes, Tone::Green, false);
        put(rec.bottom(58.0), Bo::Rec, if recording { "STOP REC" } else { "RECORD" }, recording, Tone::Red, false);
        let row = rec.bottom(33.0);
        let name = app.mics.get(app.mic).map_or("NO MICROPHONE", |m| m.name.as_str());
        let mut input = row;
        let level = input.right(row.w * 0.46);
        put(level.cell(0, 2, 1), Bo::Nudge(false), "SOONER", false, Tone::Green, now.takes.is_empty());
        put(level.cell(1, 2, 1), Bo::Nudge(true), "LATER", false, Tone::Green, now.takes.is_empty());
        let row = rec.bottom(33.0);
        let bpm = now.beat.as_ref().map_or("NO BPM".into(), |k| format!("{:.0} BPM", 60.0 / k.gap));
        put(row.cell(0, 3, 1), Bo::NoBeat, "NO BEAT", now.beat.is_none(), Tone::Green, false);
        put(row.cell(1, 3, 1), Bo::Double, &bpm, false, Tone::Green, now.beat.is_none());
        put(row.cell(2, 3, 1), Bo::AsVoice, "IT'S A VOICE", false, Tone::Green, b.picked.is_none());
        let room = ((input.w - 20.0) / fonts.width(Face::Bold, 13.0, 0.0, "N")) as usize;
        out.push(key(input.inset(2.0), Act::Mic, &cut(&name.to_uppercase(), room), false, Tone::Green, false));
        rec.top(2.0);
        let lines = (rec.h / 27.0).max(1.0) as usize;
        let n = if b.takes { now.takes.len() } else { b.beats.len() };
        for i in 0..lines {
            let at = rec.cell(i, 1, lines);
            let k = b.scroll + i;
            if k >= n {
                let text = match (i, b.takes, b.looking) {
                    (0, true, _) => "Nothing yet. Press RECORD.",
                    (0, _, true) => "Looking..",
                    (0, ..) => "No sounds in this project yet.",
                    _ => "",
                };
                out.push(words(at, text.into(), 13.0, ink::FAINT));
                continue;
            }
            let look = if b.takes {
                let t = &now.takes[n - 1 - k];
                Look::Song {
                    title: t.name.clone(),
                    facts: format!("{:.1} S", t.at),
                    hear: if t.on { "ON" } else { "" },
                    picked: t.on,
                    playing: false,
                }
            } else {
                let (name, file) = &b.beats[k];
                Look::Song { title: name.clone(), facts: String::new(), hear: "", picked: b.picked.as_ref() == Some(file), playing: false }
            };
            out.push(Widget { at, act: Act::Booth(Bo::Row(i)), look });
        }

        // One voice in front, and all the others.
        let mut put = |at: Rect, a, label: &str, lit, tone, dead| out.push(key(at.inset(2.0), Act::Booth(a), label, lit, tone, dead));
        let high = voice.h / 11.0;
        let front = voice.top(high * 3.0);
        for (i, l) in LEADS.iter().enumerate() {
            put(front.cell(i, 4, 3), Bo::Lead(i), l.name, now.lead == i, Tone::Amber, false);
        }
        let mut row = voice.top(high);
        put(row.left(row.w * 0.1), Bo::Key(false), "<", false, Tone::Green, false);
        let label = row.left(row.w * 0.42);
        put(row.left(row.w * 0.2), Bo::Key(true), ">", false, Tone::Green, false);
        put(row, Bo::Alone, "ONLY ME", now.chorus.is_empty(), Tone::Green, false);
        let groups = voice.top(high * 2.0);
        for (i, g) in vox::GROUPS.iter().enumerate() {
            put(groups.cell(i, 4, 2), Bo::Group(i), g, b.group == i, Tone::Green, false);
        }
        voice.top(4.0);
        for (n, i) in b.choruses().enumerate() {
            put(voice.cell(n, 2, 4), Bo::Chorus(i), CHORUSES[i].name, now.chorus.contains(&i), Tone::Amber, false);
        }
        let look = Look::Words { text: format!("KEY: {}", now.key_name()), face: Face::Bold, size: 15.0, color: ink::PHOSPHOR, middle: true };
        out.push(Widget { at: label, act: Act::Nothing, look });

        // What somebody thinks.
        let mut row = mind.top(34.0);
        let go = row.right(96.0);
        out.push(self.text(
            row.inset(1.0),
            Field::Thought,
            &b.thought,
            app.focus == Some(Field::Thought),
            "What are you thinking? Rain, sirens, a mad crowd..",
            fonts,
        ));
        let mut put = |at: Rect, a, label: &str, lit, tone, dead| out.push(key(at.inset(2.0), Act::Booth(a), label, lit, tone, dead));
        put(go, Bo::Think, "HEAR IT", false, Tone::Amber, b.thought.text.trim().is_empty());
        let mut list = mind.bottom(mind.h * if b.flow.on { 0.46 } else { 0.40 });
        let kinds = mind.top(if b.flow.on { 52.0 } else { 60.0 });
        for (i, g) in noise::GROUPS.iter().enumerate() {
            put(kinds.cell(i, 5, 2), Bo::Kind(i), g, b.kind == i, Tone::Green, false);
        }
        // As large as there is room for.
        let rows = b.sounds().count().div_ceil(4).max(4);
        for (n, i) in b.sounds().enumerate() {
            put(mind.cell(n, 4, rows), Bo::Sound(i), &noise::SOUNDS[i].name().to_uppercase(), false, Tone::Green, false);
        }
        list.top(4.0);
        for i in 0..crate::booth::BEHIND {
            let mut at = list.cell(i, 1, now.behind.len().max(3));
            let Some(x) = now.behind.get(i) else { continue };
            put(at.right(34.0), Bo::Drop(i), "X", false, Tone::Red, false);
            put(at.right((at.w * 0.20).max(74.0)), Bo::Another(i), "ANOTHER", false, Tone::Green, false);
            put(at.right((at.w * 0.36).max(100.0)), Bo::Where(i), WHERE[x.place.min(3)], x.place > 0, Tone::Green, false);
            let room = ((at.w - 18.0) / fonts.width(Face::Bold, 13.0, 0.0, "N")) as usize;
            put(at, Bo::Behind(i), &cut(&x.words.to_uppercase(), room), x.on, Tone::Amber, false);
        }
    }

    pub fn draw_booth_lane(&self, p: &mut Painter, r: Rect, l: &Lane) {
        glass(p, r, l.all);
        let room = Rect::new(r.x + 3.0, r.y + 2.0, r.w - 6.0, r.h - 4.0);
        for (x, n) in &l.bars {
            let x = room.x + room.w * x;
            let strong = (n - 1).is_multiple_of(4);
            p.fill(Rect::new(x, room.y, 1.0, room.h), 0.0, ink::DIM, if strong { 0.34 } else { 0.14 });
            if l.all && strong && x < room.x + room.w - 30.0 {
                p.text(x + 3.0, room.y + 10.0, Face::Bold, 9.0, 0.0, ink::DIM, &n.to_string());
            }
        }
        let (mid, half) = (room.y + room.h * 0.5, room.h * 0.48);
        p.fill(Rect::new(room.x, mid - 0.5, room.w, 1.0), 0.0, ink::DIM, 0.3);
        let wide = room.w / l.shape.len().max(1) as f32;
        let head = room.x + room.w * l.head as f32 / STEPS;
        for (i, (loud, high)) in l.shape.iter().enumerate().filter(|s| s.1.0 > 0.004) {
            let (x, h) = (room.x + i as f32 * wide, (loud.powf(0.7) * half).max(0.6));
            p.fill(Rect::new(x, mid - h, wide.max(0.8), h * 2.0), 0.0, crate::tracks_desk::club(*high), if x < head { 0.95 } else { 0.62 });
        }
        if !l.note.is_empty() {
            let text = cut(&l.note, (room.w * 0.8 / p.fonts.width(Face::Bold, 11.0, 0.0, "n")) as usize);
            let w = p.fonts.width(Face::Bold, 11.0, 0.0, &text);
            p.fill(Rect::new(room.x, room.y, w + 10.0, 15.0).within(room), 2.0, (8, 14, 12), 0.72);
            p.text(room.x + 5.0, room.y + 11.0, Face::Bold, 11.0, 0.0, ink::TEXT, &text);
        }
        p.fill(Rect::new(head.min(room.x + room.w - 2.0), room.y, 2.0, room.h), 0.0, ink::BRIGHT, 0.95);
    }
}
