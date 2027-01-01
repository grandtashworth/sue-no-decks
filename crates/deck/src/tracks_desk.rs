//! What the page with all tracks looks like.

use crate::apart::WHOLE;
use crate::app::{Act, App};
use crate::bench::Make;
use crate::bench_desk::{CYAN, MINT, PEACH, PINK, SKY, VIOLET};
use crate::desk::{Desk, Look, Tone, Widget, cut, glass, key};
use crate::mixer::{self, Mx};
use crate::paint::{Face, Painter, Rect, Rgb, blend, ink};
use crate::tracks::{Snap, Tk};
use decks_core::audio::RATE;
use decks_core::ring::Ring;
use decks_core::tracks::{FINE, LEVELS, Mark, Reel, Track};
use decks_score::Kind;
use std::sync::Arc;

/// Room for the name of a track and its keys.
pub const HEAD: f32 = 330.0;
/// The least a row can be and still be read and hit.
const LEAST: f32 = 42.0;

fn color(t: &Track, i: usize) -> Rgb {
    match t.kind {
        Some(Kind::Drums) => PINK,
        Some(Kind::Bass) => MINT,
        Some(Kind::Voice) => VIOLET,
        Some(_) => SKY,
        None => [CYAN, PEACH, (190, 222, 84), (236, 226, 150)][i % 4],
    }
}

/// A sound that is drawn, told apart by which one it is and not by what is in it.
#[derive(Clone, Debug)]
pub struct Wave(Arc<Reel>);

impl PartialEq for Wave {
    fn eq(&self, o: &Wave) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Block {
    /// In seconds: where, for how long, and where in the sound it begins.
    at: f32,
    long: f32,
    from: f32,
    name: String,
    picked: bool,
    wave: Option<Wave>,
    ring: Option<Ring>,
    /// It is there again, by itself.
    ghost: bool,
}

/// A beat of a clip, and whether the song has one there too.
#[derive(Clone, Debug, PartialEq)]
struct Beat {
    at: f32,
    bar: bool,
    good: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    color: Rgb,
    heard: bool,
    picked: bool,
    /// From when and how much of the song is shown.
    view: (f32, f32),
    blocks: Vec<Block>,
    marks: Vec<Mark>,
    /// Where bars begin.
    bars: Vec<f32>,
    /// The line, in parts of the row too small to see.
    head: Option<u32>,
    note: String,
    numbers: Vec<usize>,
    beats: Vec<Beat>,
    /// Low is warm and high is cold.
    club: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Times {
    pub view: (f32, f32),
    pub line: Option<u32>,
    pub round: Option<(f32, f32)>,
    pub text: String,
}

impl Row {
    #[allow(clippy::too_many_arguments)]
    pub fn of(app: &App, i: usize, track: &Track, view: (f32, f32), long: f32, bars: Vec<f32>, head: Option<u32>) -> Row {
        let t = &app.tracks;
        let picked = t.track == Some(i);
        let mut blocks: Vec<Block> = vec![];
        let wave = |r: &Arc<Reel>| Some(Wave(r.clone()));
        if let Some(f) = &track.stem {
            let r = t.reel(track);
            blocks.push(Block {
                at: 0.0,
                long: r.map_or(long, |r| r.seconds()),
                from: 0.0,
                name: String::new(),
                picked: false,
                wave: r.and_then(wave),
                ..Default::default()
            });
            // Where something else is played instead.
            let over = t.table.pieces.iter().filter(|p| p.over.as_ref() == Some(f) && t.table.heard(p.track));
            blocks.extend(over.map(|p| Block { at: p.at, long: p.long, from: 0.0, name: "-".into(), picked: false, ..Default::default() }));
        }
        for (k, p) in t.table.pieces.iter().enumerate().filter(|p| p.1.track == i) {
            if p.at < view.0 + view.1 && p.end() > view.0 {
                let wave = t.reels.get(&p.file).and_then(wave);
                blocks.push(Block {
                    at: p.at,
                    long: p.long,
                    from: p.from,
                    name: p.name.clone(),
                    picked: t.piece == Some(k),
                    wave,
                    ring: p.ring,
                    ..Default::default()
                });
            }
        }
        Row {
            color: color(track, i),
            heard: t.table.heard(i),
            picked,
            view,
            blocks,
            marks: track.marks.clone(),
            bars,
            head,
            note: if track.stem.as_ref().is_some_and(|f| !t.reels.contains_key(f)) {
                "READING..".into()
            } else if track.by.is_some() && !t.learned(track) {
                "OTHERS ARE LEARNING THIS. IT PLAYS ON MEANWHILE..".into()
            } else {
                String::new()
            },
            ..Row::default()
        }
    }

    /// All tracks together.
    pub fn whole(all: Option<&Arc<Reel>>, long: f32, view: (f32, f32), bars: &[(f32, usize)], head: Option<u32>) -> Row {
        let block = |r: &Arc<Reel>| Block { long: r.seconds().min(long.max(0.1)), wave: Some(Wave(r.clone())), ..Default::default() };
        let blocks = all.map(block).into_iter().collect();
        let (bars, numbers) = bars.iter().copied().unzip();
        Row { heard: true, view, blocks, bars, numbers, head, club: true, ..Row::default() }
    }

    /// With the beats of every clip, when it comes again, and in the colours of what is high and low.
    pub fn as_on_the_mixer(&mut self, app: &App, i: usize) {
        let t = &app.tracks;
        self.club = true;
        let (from, to) = (self.view.0, self.view.0 + self.view.1);
        for p in t.table.pieces.iter().filter(|p| p.track == i) {
            let own = mixer::marks(&t.table, p);
            // One that is far away would be only a smear.
            let step = own.len().min((self.view.1 / p.tempo.map_or(1.0, |t| t.gap.max(0.1))) as usize) / 220 + 1;
            let step = if step > 1 { step.next_multiple_of(4) } else { 1 };
            let first = own.iter().position(|b| b.1).unwrap_or(0) % step;
            let marks = own.into_iter().skip(first).step_by(step).filter(|b| (from..to).contains(&b.0));
            self.beats.extend(marks.map(|(at, bar)| Beat { at, bar, good: mixer::off(&t.table, at) <= mixer::CLOSE }));
            for at in t.table.again(p, t.stems()).into_iter().filter(|at| *at < to && at + p.long > from) {
                let wave = t.reels.get(&p.file).map(|r| Wave(r.clone()));
                self.blocks.push(Block {
                    at,
                    long: p.long,
                    from: p.from,
                    name: "again".into(),
                    wave,
                    ring: p.ring,
                    ghost: true,
                    ..Default::default()
                });
            }
        }
        for (b, p) in self
            .blocks
            .iter_mut()
            .filter(|b| !b.name.is_empty() && b.name != "-" && !b.ghost)
            .zip(t.table.pieces.iter().filter(|p| p.track == i && p.at < to && p.end() > from))
        {
            if let Some(t) = p.tempo {
                b.name = format!("{:.1}  {}", t.bpm(), b.name);
            }
        }
    }
}

pub const STEPS: f32 = 4000.0;

pub fn clock(s: f32) -> String {
    format!("{}:{:02}", s as u32 / 60, s as u32 % 60)
}

pub fn words(at: Rect, text: impl Into<String>) -> Widget {
    Widget { at, act: Act::Nothing, look: Look::Words { text: text.into(), face: Face::Text, size: 13.0, color: ink::DIM, middle: false } }
}

impl Desk {
    pub fn tracks(&self, app: &App, [list, mut r]: [Rect; 2], out: &mut Vec<Widget>) {
        self.tracks_list(app, list, out);
        let t = &app.tracks;
        let (line, _) = app.song_line();
        let runs = app.player.as_ref().is_some_and(|p| p.deck == WHOLE);
        let none = t.table.tracks.is_empty();
        let row = r.top(42.0);
        let play = if runs {
            "PAUSE"
        } else if app.table_waits() {
            "WAIT.."
        } else {
            "PLAY"
        };
        let snap = match t.snap {
            Snap::Beat => "SNAP TO: BEAT",
            Snap::Bar => "SNAP TO: BAR",
            Snap::Free => "SNAP TO: NOTHING",
        };
        let clip = t.piece.is_none();
        let own = t.track.and_then(|i| t.table.tracks.get(i)).is_some_and(|t| t.stem.is_some());
        let away = (Tk::Remove, if clip { "REMOVE TRACK" } else { "REMOVE CLIP" }, clip && (t.track.is_none() || own));
        // What everybody needs is always there, and the rest when it is asked for.
        let more = app.config.more;
        let mut row = row;
        let label = if more { "FEWER KEYS" } else { "MORE KEYS" };
        out.push(key(row.right(130.0).inset(2.0), Act::Make(Make::More), label, more, Tone::Green, false));
        let label = if t.keeping { "SAVING.." } else { "KEEP IT" };
        out.push(key(row.right(130.0).inset(2.0), Act::Mixer(Mx::Keep), label, t.keeping, Tone::Amber, none));
        let mut put = |at: Rect, a, label: &str, lit, dead| out.push(key(at.inset(2.0), Act::Tracks(a), label, lit, Tone::Green, dead));
        let keys = [
            (Tk::Play, play, runs, none),
            (Tk::Start, "TO THE START", false, none),
            (Tk::Back, "< 5 SECONDS", false, none),
            (Tk::On, "5 SECONDS >", false, none),
            (Tk::Loop, "ROUND + ROUND", t.round.is_some(), none),
            (Tk::Undo, "UNDO", false, !t.can_undo()),
            (Tk::Copy, "COPY CLIP", false, clip),
            (away.0, away.1, false, away.2),
        ];
        for (i, (a, label, lit, dead)) in keys.into_iter().enumerate() {
            put(row.cell(i, 8, 1), a, label, lit, dead);
        }
        if more {
            let row = r.top(38.0);
            let rings = t.piece.and_then(|i| t.table.pieces.get(i)).is_some_and(|p| p.ring.is_some());
            let keys = [
                (Tk::Zoom(false), "ZOOM OUT", t.view.is_none()),
                (Tk::Zoom(true), "ZOOM IN", none),
                (Tk::Snap, snap, false),
                (Tk::Split, "CUT CLIP AT LINE", none),
                (Tk::Fit, "FIT CLIP TO BEAT", clip),
                (Tk::Ring, if rings { "STOP LOOPING" } else { "LOOP, NO SEAM" }, clip),
                (
                    Tk::Blank,
                    if t.table.song.is_some() { "WITHOUT A SONG" } else { "BACK TO THE SONG" },
                    t.table.song.is_none() && app.apart.open.is_none(),
                ),
                (Tk::Save, "SAVE SONG AS..", none),
            ];
            for (i, (a, label, dead)) in keys.into_iter().enumerate() {
                put(row.cell(i, 8, 1), a, label, a == Tk::Ring && rings, dead);
            }
        }
        let mut row = r.top(38.0);
        let w = row.w;
        let tape = app.on_tape();
        let wait = app.player.as_ref().filter(|_| tape.is_some()).map_or(0.0, |p| p.counting());
        let rec = tape.map_or("RECORD OVER IT".into(), |t| {
            if wait > 0.0 { format!("GET READY.. {}", wait.ceil()) } else { format!("STOP REC {}", clock(t.0)) }
        });
        out.push(key(row.left(w * 0.17).inset(2.0), Act::Tracks(Tk::Rec), &rec, tape.is_some(), Tone::Red, false));
        let mic = app.mics.get(app.mic);
        let name = mic.map_or("NONE FOUND".into(), |m| cut(&m.name.replace(" Analog Stereo", "").to_uppercase(), 24));
        out.push(key(row.left(w * 0.25).inset(2.0), Act::Mic, &format!("INPUT: {name}"), false, Tone::Green, tape.is_some()));
        let ch = if app.channel == 0 { "CHANNELS 1+2".into() } else { format!("CHANNEL {}", app.channel) };
        out.push(key(row.left(w * 0.13).inset(2.0), Act::Channel, &ch, false, Tone::Green, mic.is_none() || tape.is_some()));
        out.push(key(row.left(w * 0.12).inset(2.0), Act::Tracks(Tk::Count), "COUNT IN", t.count(), Tone::Green, tape.is_some()));
        // As loud as it can be is 0.
        let level = tape.map_or("NOT RECORDING".into(), |t| if t.1 < 0.001 { "SILENT".into() } else { format!("{:.0} dB", 20.0 * t.1.log10()) });
        let tone = if tape.is_some_and(|t| t.1 > 0.98) { Tone::Red } else { Tone::Green };
        out.push(Widget { at: row.left(w * 0.16).inset(2.0), act: Act::Nothing, look: Look::Readout { name: "MICROPHONE", value: level, tone } });
        out.push(key(row.inset(2.0), Act::Tracks(Tk::Each), if t.writing { "WRITING.." } else { "SAVE EACH TRACK" }, t.writing, Tone::Green, none));
        // Who plays the picked track.
        let how = if more { r.bottom(42.0) } else { Rect::default() };
        let mut row = r.bottom(42.0);
        let i = t.track.filter(|i| app.can_swap(*i));
        let by = i.and_then(|i| t.table.tracks[i].by.clone());
        let w = row.w;
        let learning = by.is_some() && i.is_some_and(|i| !t.learned(&t.table.tracks[i]));
        let name = i.map_or(String::new(), |i| t.table.tracks[i].name.clone());
        out.push(Widget {
            at: row.left(w * 0.34).inset(2.0),
            act: Act::Nothing,
            look: Look::Readout {
                name: "WHO PLAYS",
                value: if t.track.is_none() {
                    "PICK A TRACK".into()
                } else if name.is_empty() {
                    "ITS OWN SOUND".into()
                } else {
                    cut(&name, 30)
                },
                tone: Tone::Green,
            },
        });
        let mut put = |at: Rect, a, label: &str, lit, dead| out.push(key(at.inset(2.0), Act::Tracks(a), label, lit, Tone::Green, dead));
        put(row.left(w * 0.22), Tk::Own, "AS IN THE SONG", i.is_some() && by.is_none(), i.is_none());
        put(row.left(w * 0.22), Tk::Others, if learning { "LEARNING IT.." } else { "OTHER INSTRUMENTS" }, by.is_some(), i.is_none());
        put(row, Tk::Another, "TRY OTHERS", false, i.is_none());
        let by = by.unwrap_or_default();
        let or = |v: &str, or: &str| if v.is_empty() { or.to_string() } else { v.to_string() };
        let sets = [
            (Tk::Music as fn(bool) -> Tk, "INSTRUMENTS FOR", or(&by.music, "ANY")),
            (Tk::Style, "PLAYED LIKE", or(&by.style, "AS THE MUSIC")),
            (Tk::Effects, "EFFECTS", or(&by.effects, "AS THE MUSIC")),
            (Tk::Press, "PRESSURE", or(&by.press, "AS IN THE SONG")),
            (Tk::Hand, "STRUCK WITH", or(&by.hand, "WHAT SUITS")),
        ];
        for (n, (act, name, value)) in sets.into_iter().enumerate().filter(|_| more) {
            let mut at = how.cell(n, 5, 1);
            out.push(key(at.left(34.0).inset(2.0), Act::Tracks(act(false)), "<", false, Tone::Green, i.is_none()));
            out.push(key(at.right(34.0).inset(2.0), Act::Tracks(act(true)), ">", false, Tone::Green, i.is_none()));
            out.push(Widget { at: at.inset(2.0), act: Act::Nothing, look: Look::Readout { name, value, tone: Tone::Green } });
        }
        r.bottom(4.0);
        r.top(4.0);
        let view = t.shown();
        let part = |s: f32| (view.0..=view.0 + view.1).contains(&s).then(|| ((s - view.0) / view.1 * STEPS) as u32);
        let mut top = r.top(26.0);
        let lines = (((r.h - 3.0) / LEAST) as usize).max(1);
        let all = t.table.tracks.len();
        let from = t.scroll.min(all.saturating_sub(lines));
        let many = if all > lines { format!("{}-{} OF {all}, WHEEL FOR MORE", from + 1, from + lines) } else { format!("{all} TRACKS") };
        let title = if t.table.title.is_empty() { "NO SONG".into() } else { cut(&t.table.title.to_uppercase(), if all > lines { 17 } else { 34 }) };
        out.push(words(top.left(HEAD), format!("{title} - {many}")));
        let long = t.long();
        let text = format!("{} OF {}", clock(line), clock(long));
        out.push(Widget { at: top, act: Act::Tracks(Tk::Times), look: Look::Times(Times { view, line: part(line), round: t.round, text }) });
        r.top(3.0);
        if none {
            return out.push(words(r, "Nothing here yet. Click sounds in the list on the left, as many as you like, and press EACH ON ITS OWN TRACK. Or open a song in TAKE APART: its instruments come here by themselves."));
        }
        let shown = t.table.tracks.len().min(lines).max(6.min(lines));
        let bars: Vec<f32> = t.table.bar_times().into_iter().filter(|b| (view.0..view.0 + view.1).contains(b)).collect();
        // Not so many that they hide what is on them.
        let every = bars.len().div_ceil(60).max(1);
        let bars: Vec<f32> = bars.into_iter().step_by(every).collect();
        for n in 0..shown {
            let mut at = r.cell(n, 1, shown);
            at.h -= 3.0;
            let i = from + n;
            let Some(track) = t.table.tracks.get(i) else { break };
            let mut head = at.left(HEAD);
            at.left(4.0);
            let picked = t.track == Some(i);
            let mut name = track.name.clone();
            if track.by.is_some() {
                name = format!("* {name}");
            }
            let look = Look::Song { title: cut(&name, 17), facts: String::new(), hear: "", picked, playing: false };
            out.push(Widget { at: head.left(142.0), act: Act::Tracks(Tk::Track(i)), look });
            out.push(key(head.left(52.0).inset(2.0), Act::Tracks(Tk::Quiet(i)), "MUTE", track.quiet, Tone::Amber, false));
            out.push(key(head.left(52.0).inset(2.0), Act::Tracks(Tk::Solo(i)), "SOLO", track.solo, Tone::Green, false));
            let db = if track.level <= LEVELS.0 {
                "OFF".into()
            } else if track.level == 0.0 {
                "0".into()
            } else {
                format!("{:+.1}", track.level)
            };
            out.push(Widget {
                at: head.inset(2.0),
                act: Act::Tracks(Tk::Level(i)),
                look: Look::Level(((track.level - LEVELS.0) / (LEVELS.1 - LEVELS.0) * 200.0) as u32, db),
            });
            let row = Row::of(app, i, track, view, long, bars.clone(), part(line));
            out.push(Widget { at, act: Act::Tracks(Tk::Row(i)), look: Look::Track(Box::new(row)) });
        }
    }

    pub fn tracks_list(&self, app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        let t = &app.tracks;
        let mut put = |at: Rect, a, label: &str, lit, dead| out.push(key(at.inset(2.0), Act::Tracks(a), label, lit, Tone::Green, dead));
        let row = r.top(38.0);
        put(row.cell(0, 2, 1), Tk::Shelf(false), "OUT OF THIS SONG", !t.project, t.table.song.is_none());
        put(row.cell(1, 2, 1), Tk::Shelf(true), "MY PROJECT", t.project, false);
        let n = t.chosen.len();
        let row = r.bottom(38.0);
        put(row, Tk::Files, "ADD FILES FROM ANYWHERE..", false, false);
        put(r.bottom(38.0), Tk::Add(false), "ONE AFTER ANOTHER, ON ONE TRACK", false, n == 0);
        put(r.bottom(38.0), Tk::Add(true), "EACH ON ITS OWN TRACK", n > 0, n == 0);
        let row = r.bottom(38.0);
        let mut row2 = row;
        put(row2.right(row.w * 0.4), Tk::All, if n == 0 { "PICK ALL" } else { "PICK NONE" }, false, t.shelf.is_empty());
        out.push(words(row2.inset(4.0), if n == 0 { "Click to hear and pick.".into() } else { format!("{n} PICKED. ADD AT THE LINE:") }));
        r.top(3.0);
        r.bottom(3.0);
        let lines = (r.h / 24.0).max(1.0) as usize;
        let from = t.back.min(t.shelf.len().saturating_sub(lines));
        for i in 0..lines {
            let at = r.cell(i, 1, lines);
            let n = from + i;
            out.push(match t.shelf.get(n) {
                Some((name, _)) => {
                    let title = name.rsplit_once('.').map_or(name.as_str(), |n| n.0).to_string();
                    let look = Look::Song {
                        title,
                        facts: if t.chosen.contains(&n) { "PICKED".into() } else { String::new() },
                        hear: "",
                        picked: t.chosen.contains(&n),
                        playing: false,
                    };
                    Widget { at, act: Act::Tracks(Tk::Clip(n)), look }
                }
                None if i > 0 => words(at, ""),
                None if t.project => words(at, "No sounds in this project yet."),
                None => words(at, "Nothing was taken out of a song yet."),
            });
        }
    }

    /// When it is under the mouse, in seconds.
    pub fn time_at(app: &App, r: Rect, x: f32) -> f32 {
        let (from, long) = app.tracks.shown();
        from + ((x - r.x) / r.w).clamp(0.0, 1.0) * long
    }

    pub fn draw_level(&self, p: &mut Painter, r: Rect, at: u32, text: &str) {
        glass(p, r, false);
        let x = r.x + r.w * at as f32 / 200.0;
        p.fill(Rect::new(r.x + 2.0, r.y + 3.0, (x - r.x - 2.0).max(0.0), r.h - 6.0), 1.0, blend(ink::PHOSPHOR, ink::VOID, 0.55), 1.0);
        let zero = r.x + r.w * -LEVELS.0 / (LEVELS.1 - LEVELS.0);
        p.fill(Rect::new(zero, r.y + 2.0, 1.0, r.h - 4.0), 0.0, ink::EDGE, 0.9);
        p.fill(Rect::new(x - 1.5, r.y + 2.0, 3.0, r.h - 4.0).within(r), 0.0, ink::TEXT, 1.0);
        p.label(r, Face::Bold, 13.0, 0.0, ink::TEXT, text);
    }

    pub fn draw_times(&self, p: &mut Painter, r: Rect, t: &Times) {
        glass(p, r, false);
        let (from, long) = t.view;
        let x = |s: f32| r.x + (s - from) / long * r.w;
        let room = long / r.w * 70.0;
        let step = [1.0f32, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0].into_iter().find(|s| *s >= room).unwrap_or(300.0);
        let mut s = (from / step).ceil() * step;
        while s < from + long {
            p.line((x(s), r.y + 3.0), (x(s), r.y + r.h - 3.0), 1.0, ink::EDGE, 0.8);
            p.text(x(s) + 4.0, r.y + r.h / 2.0 + 4.5, Face::Text, 12.0, 0.0, ink::DIM, &clock(s));
            s += step;
        }
        if let Some((a, b)) = t.round {
            let (a, b) = (x(a).clamp(r.x, r.x + r.w), x(b).clamp(r.x, r.x + r.w));
            p.fill(Rect::new(a, r.y + 2.0, (b - a).max(1.0), r.h - 4.0), 2.0, ink::BRIGHT, 0.4);
        }
        if let Some(l) = t.line {
            p.fill(Rect::new(r.x + r.w * l as f32 / STEPS - 5.0, r.y + 2.0, 10.0, r.h - 4.0).within(r), 2.0, ink::TEXT, 1.0);
        }
        let w = p.fonts.width(Face::Bold, 13.0, 0.0, &t.text) + 12.0;
        let at = Rect::new(r.x + r.w - w - 2.0, r.y + 2.0, w, r.h - 4.0);
        p.fill(at, 2.0, ink::VOID, 0.9);
        p.label(at, Face::Bold, 13.0, 0.0, ink::BRIGHT, &t.text);
    }

    pub fn draw_track(&self, act: Act, p: &mut Painter, r: Rect, w: &Row) {
        // While it plays only the line moves. The rest is kept.
        let still = Row { head: None, ..w.clone() };
        let n = match act {
            Act::Tracks(Tk::Row(i)) => i,
            Act::Mixer(Mx::Whole) => usize::MAX,
            _ => 0,
        };
        let mut kept = self.tracks_kept.borrow_mut();
        match kept.get(&n) {
            Some((row, pix)) if *row == still && (pix.width(), pix.height()) == (p.pix.width(), p.pix.height()) => {
                p.pix.data_mut().copy_from_slice(pix.data());
            }
            _ => {
                draw_blocks(p, r, w);
                if kept.len() > 60 {
                    kept.clear();
                }
                kept.insert(n, (still, p.pix.clone()));
            }
        }
        if let Some(h) = w.head {
            p.fill(Rect::new(r.x + r.w * h as f32 / STEPS - 1.0, r.y + 1.0, 2.0, r.h - 2.0).within(r), 0.0, ink::TEXT, 1.0);
        }
    }
}

/// Low is warm and high is cold, as on the decks in a club.
pub fn club(h: f32) -> Rgb {
    const RAMP: [Rgb; 4] = [(226, 104, 56), (236, 178, 84), (120, 214, 150), (120, 190, 236)];
    let at = (h.clamp(0.0, 1.0) * 3.0).min(2.999);
    let i = at as usize;
    blend(RAMP[i], RAMP[i + 1], at.fract())
}

fn draw_blocks(p: &mut Painter, r: Rect, w: &Row) {
    glass(p, r, w.picked);
    let (from, long) = w.view;
    let x = |s: f32| r.x + (s - from) / long * r.w;
    for b in &w.bars {
        p.fill(Rect::new(x(*b), r.y + 2.0, 1.0, r.h - 4.0).within(r), 0.0, ink::EDGE, 0.3);
    }
    let c = if w.heard { w.color } else { ink::EDGE };
    for b in &w.blocks {
        let (a, z) = (x(b.at).max(r.x + 1.0), x(b.at + b.long).min(r.x + r.w - 1.0));
        if z <= a {
            continue;
        }
        let at = Rect::new(a, r.y + 2.5, z - a, r.h - 5.0);
        let song = b.name.is_empty();
        if b.name == "-" {
            // The song's own is silent here.
            p.fill(at, 0.0, ink::VOID, 0.82);
            continue;
        }
        p.fill(at, 3.0, blend(c, ink::VOID, if song { 0.86 } else { 0.64 }), 1.0);
        if let Some(Wave(reel)) = b.wave.as_ref().filter(|w| !w.0.shape.is_empty()) {
            let (step, mid) = (2.5, at.y + at.h * if song { 0.5 } else { 0.62 });
            let all = reel.shape.len();
            for i in 0..(at.w / step) as usize {
                let t = (a + i as f32 * step - x(b.at)) / r.w * long + b.from;
                // Where the sound is by then, if it goes round.
                let t = b.ring.map_or(t, |r| r.place((t.max(0.0) * RATE as f32) as usize) as f32 / RATE as f32);
                let near = ((t * FINE as f32) as usize) % all;
                let far = (near + ((step / r.w * long * FINE as f32) as usize).max(1)).min(all);
                let v = reel.shape[near..far].iter().copied().fold(0f32, f32::max).min(1.0);
                let h = (v * at.h * if song { 0.46 } else { 0.34 }).max(0.6);
                let c = match reel.tone.get((near + far) / 2) {
                    Some(t) if w.club && w.heard => club(f32::from(*t) / 255.0),
                    _ => c,
                };
                let strong = if b.ghost { 0.5 } else { 1.0 };
                p.fill(Rect::new(a + i as f32 * step, mid - h, 1.7, h * 2.0), 0.0, c, strong * if w.heard { 0.85 } else { 0.4 });
            }
        }
        if song {
            continue;
        }
        if b.ghost {
            p.outline(at, 3.0, 1.0, c, 0.45);
            continue;
        }
        // Where it begins again.
        if let Some(r) = b.ring.filter(|r| r.to > r.from) {
            let (first, turn) = (r.to as f32 / RATE as f32 - b.from, r.long() as f32 / RATE as f32);
            for t in (0..400).map(|n| first + n as f32 * turn).skip_while(|t| *t <= 0.0).take_while(|t| *t < b.long) {
                p.fill(Rect::new(x(b.at + t) - 1.0, at.y + 2.0, 2.0, at.h - 4.0).within(at), 0.0, ink::TEXT, 0.75);
            }
        }
        p.outline(at, 3.0, if b.picked { 2.4 } else { 1.0 }, if b.picked { ink::TEXT } else { c }, 1.0);
        let room = ((at.w - 10.0) / p.fonts.width(Face::Bold, 12.0, 0.0, "0")).max(0.0) as usize;
        if room > 2 {
            p.text(at.x + 6.0, at.y + 12.5, Face::Bold, 12.0, 0.0, ink::TEXT, &cut(&b.name, room));
        }
    }
    for (b, n) in w.bars.iter().zip(&w.numbers) {
        if x(*b) < r.x + r.w - 26.0 {
            p.text(x(*b) + 3.0, r.y + 12.0, Face::Bold, 11.0, 0.0, ink::DIM, &n.to_string());
        }
    }
    // Its own beats along the bottom.
    for b in &w.beats {
        let h = if b.bar { 9.0 } else { 5.0 };
        let c = if b.good { ink::BRIGHT } else { ink::RED };
        p.fill(Rect::new(x(b.at) - 0.8, r.y + r.h - 3.0 - h, if b.bar { 2.2 } else { 1.4 }, h).within(r), 0.0, c, 0.95);
    }
    // What is played when: the higher the note, the higher its line.
    let (low, high) = w.marks.iter().fold((u8::MAX, 0), |m, k| (m.0.min(k.note), m.1.max(k.note)));
    for m in &w.marks {
        let (a, z) = (x(m.at).max(r.x + 2.0), x(m.at + m.long).min(r.x + r.w - 2.0));
        if z <= a {
            continue;
        }
        let up = if high > low { f32::from(m.note - low) / f32::from(high - low) } else { 0.5 };
        let y = r.y + r.h - 8.0 - up * (r.h - 26.0).max(0.0);
        let at = Rect::new(a, y - 1.5, (z - a - 1.0).max(2.0), 3.5);
        p.fill(at, 1.5, blend(c, ink::TEXT, 0.45), if w.heard { 0.8 } else { 0.35 });
        p.fill(Rect::new(a, y - 3.0, 2.0, 6.5), 0.5, ink::TEXT, if w.heard { 1.0 } else { 0.4 });
        // Only when one looks closely is there room for the name.
        if z - a > 60.0 && r.h > 70.0 && long < 60.0 {
            p.text(a + 5.0, y - 4.0, Face::Text, 11.0, 0.0, ink::TEXT, &m.name);
        }
    }
    if !w.note.is_empty() {
        p.label(r, Face::Text, 13.0, 0.0, ink::DIM, &w.note);
    }
}
