//! What the mixer looks like.

use crate::apart::WHOLE;
use crate::app::{Act, App};
use crate::desk::{Desk, Look, Tone, Widget, cut, glass, key};
use crate::mixer::{EVERY, Mx, shown};
use crate::paint::{Face, Painter, Rect, Rgb, blend, ink};
use crate::tracks::{Snap, Tk};
use crate::tracks_desk::{Row, STEPS, Times, clock, words};
use decks_core::moves::{MOVES, WHENS};
use decks_core::tracks::LEVELS;

/// The least a track can be high.
const LEAST: f32 = 40.0;
/// How many lights a meter has.
const LIGHTS: u32 = 16;

impl Desk {
    pub fn mixer(&self, app: &App, [list, mut r, beat, fx]: [Rect; 4], out: &mut Vec<Widget>) {
        self.tracks_list(app, list, out);
        self.mixer_beat(app, beat, out);
        self.mixer_moves(app, fx, out);
        let t = &app.tracks;
        let none = t.table.tracks.is_empty();
        let runs = app.player.as_ref().is_some_and(|p| p.deck == WHOLE);
        let row = r.top(40.0);
        let play = if runs {
            "PAUSE"
        } else if app.table_waits() {
            "WAIT.."
        } else {
            "PLAY"
        };
        let snap = match t.snap {
            Snap::Beat => "SNAP: BEAT",
            Snap::Bar => "SNAP: BAR",
            Snap::Free => "SNAP: OFF",
        };
        let tk = Act::Tracks;
        let keys = [
            (tk(Tk::Play), play, runs, none),
            (tk(Tk::Start), "TO THE START", false, none),
            (tk(Tk::Back), "< 5 SEC", false, none),
            (tk(Tk::On), "5 SEC >", false, none),
            (tk(Tk::Loop), "ROUND", t.round.is_some(), none),
            (tk(Tk::Zoom(false)), "ZOOM OUT", false, t.view.is_none()),
            (tk(Tk::Zoom(true)), "ZOOM IN", false, none),
            (tk(Tk::Snap), snap, false, false),
            (tk(Tk::Undo), "UNDO", false, !t.can_undo()),
            (Act::Mixer(Mx::Keep), if t.keeping { "SAVING.." } else { "KEEP IT" }, t.keeping, none),
        ];
        for (i, (a, label, lit, dead)) in keys.into_iter().enumerate() {
            out.push(key(row.cell(i, 10, 1).inset(2.0), a, label, lit, Tone::Green, dead));
        }
        r.top(3.0);
        // The name of a track, what turns it down, and the rest for its timeline.
        let head = (r.w * 0.36).clamp(330.0, 430.0);
        let view = t.shown();
        let (line, long) = (app.song_line().0, t.long());
        let part = |s: f32| (view.0..=view.0 + view.1).contains(&s).then(|| ((s - view.0) / view.1 * STEPS) as u32);

        // All of it together, at the bottom.
        let mut all = r.bottom((r.h * 0.2).clamp(52.0, 90.0));
        let mut side = all.left(head);
        all.left(4.0);
        side.right(2.0);
        let vu = side.right(14.0);
        out.push(Widget { at: vu.inset(2.0), act: Act::Nothing, look: Look::Vu(lights(app.loud_now(None))) });
        out.push(key(side.inset(2.0), Act::Mixer(Mx::All), "ALL OF IT TOGETHER", t.track.is_none() && t.piece.is_none(), Tone::Amber, none));
        let bars: Vec<(f32, usize)> = t.table.bar_times().into_iter().zip(1..).filter(|b| (view.0..view.0 + view.1).contains(&b.0)).collect();
        let every = [1usize, 2, 4, 8, 16, 32].into_iter().find(|s| bars.len() / s <= 26).unwrap_or(64);
        let bars: Vec<(f32, usize)> = bars.into_iter().filter(|b| (b.1 - 1).is_multiple_of(every)).collect();
        out.push(Widget {
            at: all,
            act: Act::Mixer(Mx::Whole),
            look: Look::Track(Box::new(Row::whole(t.all.as_ref(), long, view, &bars, part(line)))),
        });
        r.bottom(3.0);

        let mut top = r.top(24.0);
        let lines = ((r.h / LEAST) as usize).max(1);
        let many = t.table.tracks.len();
        let from = t.scroll.min(many.saturating_sub(lines));
        let bpm = if t.table.beats.is_empty() { "NO BEAT YET".into() } else { format!("{:.1} BEATS A MINUTE", t.table.bpm()) };
        let more = if many > lines { format!("{}-{} OF {many}, WHEEL", from + 1, from + lines) } else { format!("{many} TRACKS") };
        out.push(words(top.left(head), format!("{bpm} - {more}")));
        top.left(4.0);
        let text = format!("{} OF {}", clock(line), clock(long));
        out.push(Widget { at: top, act: tk(Tk::Times), look: Look::Times(Times { view, line: part(line), round: t.round, text }) });
        r.top(3.0);
        if none {
            return out.push(words(r, "Nothing here yet. Click sounds in the list on the left, as many as you like, and press EACH ON ITS OWN TRACK. What is on ALL TRACKS is here too."));
        }
        let rows = many.min(lines).max(4.min(lines));
        for n in 0..rows {
            let i = from + n;
            let Some(track) = t.table.tracks.get(i) else { break };
            let mut at = r.cell(n, 1, rows);
            at.h -= 3.0;
            let mut side = at.left(head);
            at.left(4.0);
            side.right(2.0);
            let vu = side.right(14.0);
            let w = side.w;
            let on = if track.moves.is_empty() { String::new() } else { format!("{} FX", track.moves.on.len()) };
            let look = Look::Song { title: track.name.clone(), facts: on, hear: "", picked: t.track == Some(i), playing: false };
            out.push(Widget { at: side.left(w * 0.36), act: tk(Tk::Track(i)), look });
            out.push(key(side.left(w * 0.12).inset(1.5), tk(Tk::Quiet(i)), "MUTE", track.quiet, Tone::Amber, false));
            out.push(key(side.left(w * 0.12).inset(1.5), tk(Tk::Solo(i)), "SOLO", track.solo, Tone::Green, false));
            let db = match track.level {
                l if l <= LEVELS.0 => "OFF".into(),
                0.0 => "0".into(),
                l => format!("{l:+.1}"),
            };
            let level = ((track.level - LEVELS.0) / (LEVELS.1 - LEVELS.0) * 200.0) as u32;
            out.push(Widget { at: side.left(w * 0.23).inset(1.5), act: tk(Tk::Level(i)), look: Look::Level(level, db) });
            out.push(Widget { at: side.inset(1.5), act: Act::Mixer(Mx::Pan(i)), look: Look::Pan((track.pan * 100.0).round() as i32) });
            out.push(Widget { at: vu.inset(2.0), act: Act::Nothing, look: Look::Vu(lights(app.loud_now(Some(i)))) });
            let mut row = Row::of(app, i, track, view, long, bars.iter().map(|b| b.0).collect(), part(line));
            row.as_on_the_mixer(app, i);
            out.push(Widget { at, act: tk(Tk::Row(i)), look: Look::Track(Box::new(row)) });
        }
    }

    /// What makes a clip go with the others.
    fn mixer_beat(&self, app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        let t = &app.tracks;
        let clip = app.mixer_clip().map(|i| &t.table.pieces[i]);
        let h = r.h / 5.0;
        let value = match clip {
            None => "PRESS ONE ON ITS TIMELINE".into(),
            Some(p) => {
                let own = p.tempo.map_or("NO STEADY BEAT".into(), |t| format!("{:.1} A MINUTE", t.bpm()));
                format!("{} - {own}", cut(&p.name.to_uppercase(), 22))
            }
        };
        out.push(Widget { at: r.top(h).inset(2.0), act: Act::Nothing, look: Look::Readout { name: "THE CLIP", value, tone: Tone::Green } });
        let (dead, still) = (clip.is_none(), clip.is_none_or(|p| p.tempo.is_none()));
        let any = t.table.pieces.iter().any(|p| p.tempo.is_some());
        let mx = Act::Mixer;
        let rings = clip.is_some_and(|p| p.ring.is_some());
        let picked = t.piece.is_none();
        let mut keys = |all: &[(Act, &str, bool, bool)]| {
            let row = r.top(h);
            for (i, (a, label, lit, dead)) in all.iter().enumerate() {
                out.push(key(row.cell(i, all.len(), 1).inset(2.0), *a, label, *lit, Tone::Green, *dead));
            }
        };
        let busy = t.aligning;
        keys(&[
            (mx(Mx::Align), if busy { "WAIT.." } else { "PUT IT ON THE BEAT" }, busy, still || t.table.beats.is_empty()),
            (mx(Mx::AlignAll), "ALL OF THEM", false, !any || t.table.beats.is_empty()),
            (mx(Mx::Tempo), "SONG GOES LIKE THIS", false, still || t.table.song.is_some()),
        ]);
        keys(&[
            (mx(Mx::Beat(false)), "< A BEAT", false, dead),
            (mx(Mx::Beat(true)), "A BEAT >", false, dead),
            (mx(Mx::Double), "HALF / DOUBLE", false, still),
            (Act::Tracks(Tk::Ring), if rings { "STOP LOOP" } else { "LOOP IT" }, rings, picked),
        ]);
        let every = clip.map(|p| p.every);
        const NAMES: [&str; 6] = ["ONCE", "EVERY BAR", "EVERY 2", "EVERY 4", "EVERY 8", "EVERY 16"];
        let again: Vec<_> = (0..6).map(|k| (mx(Mx::Every(k)), NAMES[k], every == Some(EVERY[k]), dead)).collect();
        keys(&again);
        keys(&[
            (Act::Tracks(Tk::Split), "CUT AT THE LINE", false, t.table.tracks.is_empty()),
            (Act::Tracks(Tk::Copy), "COPY", false, picked),
            (Act::Tracks(Tk::Remove), "REMOVE", false, picked),
        ]);
    }

    /// How the picked track comes in, what happens to it, and how it leaves.
    fn mixer_moves(&self, app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        let t = &app.tracks;
        let moves = app.moves();
        let none = t.table.tracks.is_empty();
        let h = r.h / 5.0;
        let mut row = r.top(h);
        let who = t.track.and_then(|i| t.table.tracks.get(i)).map_or("ALL OF IT TOGETHER".into(), |t| cut(&t.name.to_uppercase(), 24));
        let w = row.w;
        out.push(Widget {
            at: row.left(w * 0.5).inset(2.0),
            act: Act::Nothing,
            look: Look::Readout { name: "DONE TO", value: if t.wetting { format!("{who}..") } else { who }, tone: Tone::Amber },
        });
        let bars = moves.bars[usize::from(t.place == 2)];
        let text = format!("TAKES {bars} BAR{}", if bars == 1 { "" } else { "S" });
        out.push(key(row.left(w * 0.25).inset(2.0), Act::Mixer(Mx::Bars), &text, false, Tone::Green, none || t.place == 1));
        out.push(key(row.inset(2.0), Act::Mixer(Mx::Plain), "NO EFFECTS", false, Tone::Green, moves.is_empty()));
        let row = r.top(h);
        for (i, (when, name)) in WHENS.into_iter().enumerate() {
            let n = MOVES.iter().filter(|m| m.when == when && moves.has(m.name)).count();
            let name = if n > 0 { format!("{name} ({n})") } else { name.to_string() };
            out.push(key(row.cell(i, 3, 1).inset(2.0), Act::Mixer(Mx::Place(i)), &name, t.place == i, Tone::Blue, false));
        }
        let all: Vec<usize> = shown(t.place).collect();
        let across = all.len().div_ceil(3).max(1);
        for (n, i) in all.into_iter().enumerate() {
            let m = &MOVES[i];
            out.push(key(r.cell(n, across, 3).inset(2.0), Act::Mixer(Mx::Move(i)), m.name, moves.has(m.name), Tone::Amber, none));
        }
    }

    pub fn draw_vu(&self, p: &mut Painter, r: Rect, lit: u32) {
        let each = r.h / LIGHTS as f32;
        for i in 0..LIGHTS {
            let c: Rgb = match i {
                14.. => ink::RED,
                11.. => ink::AMBER,
                _ => ink::PHOSPHOR,
            };
            let at = Rect::new(r.x, r.y + r.h - (i + 1) as f32 * each, r.w, (each - 0.8).max(0.8));
            p.fill(at, 0.0, if i < lit { c } else { blend(c, ink::VOID, 0.82) }, 1.0);
        }
    }

    pub fn draw_pan(&self, p: &mut Painter, r: Rect, pan: i32) {
        glass(p, r, false);
        let mid = r.x + r.w * 0.5;
        let x = mid + (r.w * 0.5 - 4.0) * pan as f32 / 100.0;
        p.fill(Rect::new(mid.min(x), r.y + 3.0, (x - mid).abs(), r.h - 6.0), 0.0, blend(ink::AMBER, ink::VOID, 0.55), 1.0);
        p.fill(Rect::new(mid, r.y + 2.0, 1.0, r.h - 4.0), 0.0, ink::EDGE, 0.9);
        p.fill(Rect::new(x - 1.5, r.y + 2.0, 3.0, r.h - 4.0).within(r), 0.0, ink::TEXT, 1.0);
        let text = match pan {
            0 => "MID".into(),
            v if v < 0 => format!("L {}", -v),
            v => format!("R {v}"),
        };
        p.label(r, Face::Bold, 12.0, 0.0, ink::TEXT, &text);
    }
}

/// In steps of 3 dB, as on a real one.
fn lights(v: f32) -> u32 {
    if v < 0.004 { 0 } else { ((20.0 * v.log10() + 45.0) / 45.0 * LIGHTS as f32).clamp(0.0, LIGHTS as f32) as u32 }
}
