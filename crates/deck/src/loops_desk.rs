//! Everybody at once: every instrument of the song that was taken apart, with the notes and the loops
//! it plays just now. The picture turns over by itself, eight bars at a time, as the song goes on.

use crate::apart::{Apart, WHOLE};
use crate::app::{Act, App};
use crate::bench_desk::{MINT, PINK, SKY, VIOLET};
use crate::desk::{Desk, Look, Tone, Widget, cut, glass, key};
use crate::paint::{Face, Painter, Rect, blend, ink};
use crate::tracks::Tk;
use decks_score::{BAR, Kind, Note};
use std::sync::Arc;

/// How many bars are seen at once.
const BARS: usize = 8;
/// Room for a name and its key.
const HEAD: f32 = 218.0;
const STEPS: f32 = 1400.0;

/// The notes of one instrument, told apart by which they are and not one by one.
#[derive(Clone, Debug, Default)]
pub struct Notes(pub Arc<Vec<Note>>);

impl PartialEq for Notes {
    fn eq(&self, o: &Notes) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Loops {
    kind: Kind,
    /// From when and how much of the song is shown.
    view: (f32, f32),
    bars: Vec<f32>,
    /// From, to, its name, and whether it is the one that is picked.
    loops: Vec<(f32, f32, String, bool)>,
    notes: Notes,
    heard: bool,
    picked: bool,
    head: Option<u32>,
    note: &'static str,
}

/// From when, and for how long: the eight bars around the line.
pub fn window(app: &App) -> (f32, f32) {
    let (line, long) = (app.song_line().0, app.tracks.long().max(app.apart.picture.as_ref().map_or(0.0, |p| p.1)).max(1.0));
    let beats = &app.tracks.table.beats;
    // Before the first beat and after the last, and for a song without any: sixteen seconds.
    let (first, last) = (beats.first().copied().unwrap_or(f32::MAX), beats.last().copied().unwrap_or(0.0));
    if line < first || line >= last {
        let zero = if line < first { 0.0 } else { last };
        let from = zero + ((line - zero) / 16.0).floor() * 16.0;
        let to = if line < first { (from + 16.0).min(first) } else { from + 16.0 };
        return (from, (to.min(long.max(from + 1.0)) - from).max(1.0));
    }
    let n = beats.partition_point(|b| *b <= line).saturating_sub(1) / (BAR * BARS) * (BAR * BARS);
    let to = beats.get(n + BAR * BARS).copied().unwrap_or(last);
    (beats[n], (to - beats[n]).max(1.0))
}

/// Which loop of this instrument is played at this moment.
pub fn loop_at(app: &App, track: usize, t: f32) -> Option<usize> {
    let name = &app.tracks.table.tracks.get(track)?.name;
    app.apart.patterns.iter().position(|(_, p)| plays(name, &p.name) && p.places.iter().any(|x| (x.0..x.1).contains(&t)))
}

/// Whether a pattern came from this track: "BASS RIFF 2" from "BASS", or from "BASS + SYNTH".
pub fn plays(track: &str, pattern: &str) -> bool {
    let part = pattern.split(" MINE").next().unwrap_or("").rsplitn(3, ' ').nth(2).unwrap_or("");
    track.split(" + ").any(|n| n == part)
}

impl Desk {
    /// The rows of the whole band, and what can be done with the one that is picked.
    pub fn everybody(&self, app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        let words = |at: Rect, text: &str| Widget {
            at,
            act: Act::Nothing,
            look: Look::Words { text: text.into(), face: Face::Text, size: 13.0, color: ink::DIM, middle: false },
        };
        let t = &app.tracks;
        let rows: Vec<usize> = (0..t.table.tracks.len()).filter(|i| t.table.tracks[*i].stem.is_some()).collect();
        if rows.is_empty() {
            return out.push(words(r, "Pick a song on the left. Every instrument in it shows here, with the loops it plays as the song goes on."));
        }
        let pick = t.track.filter(|i| rows.contains(i));
        let can = pick.is_some_and(|i| app.can_swap(i));
        let by = pick.and_then(|i| t.table.tracks[i].by.as_ref());
        let row = r.bottom(38.0);
        let mut put = |at: Rect, a, label: &str, lit, dead| out.push(key(at.inset(2.0), Act::Tracks(a), label, lit, Tone::Green, dead));
        put(row.cell(0, 3, 1), Tk::Own, "AS IN THE SONG", can && by.is_none(), !can);
        put(row.cell(1, 3, 1), Tk::Others, "OTHER INSTRUMENTS", can && by.is_some(), !can);
        put(row.cell(2, 3, 1), Tk::Another, "TRY OTHERS", false, !can);
        let says = match pick {
            None => "Click an instrument to pick it, or press its SWAP. Double-click a loop to see its notes large and change them.".into(),
            Some(i) if !can => format!("{}: a voice stays as it is. Click another one to swap it.", t.table.tracks[i].name),
            Some(i) => format!("{} is picked. These keys and the ones below change who plays it, while the song goes on.", t.table.tracks[i].name),
        };
        out.push(words(r.bottom(24.0), &says));
        r.top(4.0);
        let view = window(app);
        let (line, _) = app.song_line();
        let runs = app.player.as_ref().is_some_and(|p| p.deck == WHOLE);
        let bars: Vec<f32> = t.table.beats.iter().step_by(BAR).copied().filter(|b| *b >= view.0 && *b < view.0 + view.1).collect();
        let high = (r.h / rows.len() as f32).min(104.0);
        for i in rows {
            let mut at = r.top(high);
            at.h -= 3.0;
            let track = &t.table.tracks[i];
            let mut head = at.left(HEAD);
            at.left(4.0);
            let swap = head.right(66.0);
            let coming = track.by.is_some() && !t.learned(track) && !t.soon(track, line);
            let who = match &track.by {
                None if track.kind == Some(Kind::Voice) => "THE SINGER".into(),
                None => "AS IN THE SONG".into(),
                Some(_) if coming => "ONE MOMENT..".into(),
                Some(_) => t.who(track).to_uppercase(),
            };
            let picked = pick == Some(i);
            let look = Look::Who { name: track.name.clone(), who, picked, other: track.by.is_some() };
            out.push(Widget { at: head, act: Act::Apart(Apart::Who(i)), look });
            let swap = Rect { y: swap.y + (swap.h - swap.h.min(40.0)) / 2.0, h: swap.h.min(40.0), ..swap };
            out.push(key(swap.inset(2.0), Act::Apart(Apart::Swap(i)), "SWAP", track.by.is_some(), Tone::Green, !app.can_swap(i)));
            let mut loops = vec![];
            for (n, (_, p)) in app.apart.patterns.iter().enumerate().filter(|p| plays(&track.name, &p.1.1.name)) {
                for x in p.places.iter().filter(|x| x.0 < view.0 + view.1 && x.1 > view.0) {
                    // The row says whose it is already.
                    let name = p.name.rsplitn(3, ' ').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" ");
                    loops.push((x.0, x.1, name, app.apart.picked == Some(n)));
                }
            }
            let look = Look::Loops(Box::new(Loops {
                kind: track.kind.unwrap_or(Kind::Other),
                view,
                bars: bars.clone(),
                loops,
                notes: app.apart.notes.get(&track.name).cloned().unwrap_or_default(),
                heard: t.table.heard(i),
                picked,
                head: (runs || line > 0.0).then(|| ((line - view.0) / view.1 * STEPS).max(0.0) as u32),
                note: if !t.table.heard(i) { "SILENT: SEE MUTE AND SOLO ON ALL TRACKS" } else { "" },
            }));
            out.push(Widget { at, act: Act::Apart(Apart::Loop(i)), look });
        }
    }

    pub fn draw_who(&self, p: &mut Painter, r: Rect, name: &str, who: &str, picked: bool, other: bool) {
        p.fill(r, 2.0, if picked { ink::LOW } else { ink::GLASS }, 0.95);
        if picked {
            p.fill(Rect { w: 3.0, ..r }, 0.0, ink::PHOSPHOR, 1.0);
        }
        let fit = |face, size, text: &str| {
            let mut n = text.chars().count();
            while n > 3 && p.fonts.width(face, size, 0.0, &cut(text, n)) > r.w - 16.0 {
                n -= 1;
            }
            cut(text, n)
        };
        let (name, who) = (fit(Face::Bold, 14.0, name), fit(Face::Text, 12.0, who));
        // Two lines, or on a low row one beside the other would be too much: then only the name.
        let two = r.h >= 34.0;
        let base = r.y + r.h / 2.0 + if two { -2.0 } else { 5.0 };
        p.text(r.x + 10.0, base, Face::Bold, 14.0, 0.0, ink::TEXT, &name);
        if two {
            p.text(r.x + 10.0, base + 16.0, Face::Text, 12.0, 0.0, if other { ink::BRIGHT } else { ink::DIM }, &who);
        }
    }

    pub fn draw_loops(&self, act: Act, p: &mut Painter, r: Rect, l: &Loops) {
        // Only the line moves, until the picture turns over.
        let still = Loops { head: None, ..l.clone() };
        let n = if let Act::Apart(Apart::Loop(i)) = act { i } else { 0 };
        let mut kept = self.loops_kept.borrow_mut();
        match kept.get(&n) {
            Some((was, pix)) if *was == still && (pix.width(), pix.height()) == (p.pix.width(), p.pix.height()) => {
                p.pix.data_mut().copy_from_slice(pix.data());
            }
            _ => {
                draw_still(p, r, l);
                kept.insert(n, (still, p.pix.clone()));
            }
        }
        if let Some(h) = l.head {
            p.fill(Rect::new(r.x + r.w * h as f32 / STEPS - 1.0, r.y + 1.0, 2.0, r.h - 2.0).within(r), 0.0, ink::TEXT, 1.0);
        }
    }
}

fn draw_still(p: &mut Painter, r: Rect, l: &Loops) {
    glass(p, r, l.picked);
    let own = match l.kind {
        Kind::Drums => PINK,
        Kind::Bass => MINT,
        Kind::Voice => VIOLET,
        _ => SKY,
    };
    let c = if l.heard { own } else { ink::EDGE };
    let x = |s: f32| r.x + (s - l.view.0) / l.view.1 * r.w;
    for b in &l.bars {
        p.fill(Rect::new(x(*b), r.y + 2.0, 1.0, r.h - 4.0).within(r), 0.0, ink::EDGE, 0.45);
    }
    let named = r.h >= 40.0;
    let top = if named { 18.0 } else { 3.0 };
    for (from, to, name, picked) in &l.loops {
        let (a, z) = (x(*from).max(r.x + 1.0), x(*to).min(r.x + r.w - 1.0));
        if z - a < 2.0 {
            continue;
        }
        let at = Rect::new(a + 0.5, r.y + 2.0, z - a - 1.0, r.h - 4.0);
        p.fill(at, 3.0, blend(c, ink::VOID, 0.74), 1.0);
        p.outline(at, 3.0, if *picked { 2.0 } else { 1.0 }, if *picked { ink::TEXT } else { c }, if *picked { 1.0 } else { 0.7 });
        let room = ((at.w - 8.0) / p.fonts.width(Face::Bold, 12.0, 0.0, "0")).max(0.0) as usize;
        if named && room > 3 {
            p.text(at.x + 5.0, at.y + 12.5, Face::Bold, 12.0, 0.0, ink::TEXT, &cut(name, room));
        }
    }
    let shown = || l.notes.0.iter().filter(|n| n.start < l.view.0 + l.view.1 && n.end > l.view.0);
    let mut pitches: Vec<u8> = shown().map(|n| n.pitch).collect();
    pitches.sort_unstable();
    pitches.dedup();
    let (Some(low), Some(high)) = (pitches.first().copied(), pitches.last().copied()) else {
        let text = if l.note.is_empty() { "nothing to play here" } else { l.note };
        return p.label(r, Face::Text, 12.5, 0.0, ink::FAINT, text);
    };
    let drums = l.kind == Kind::Drums;
    // Drums have a row for each one that is struck, the others stand as high as they sound.
    let rows = if drums { pitches.len() } else { usize::from(high - low) + 1 }.max(5) as f32;
    let room = r.h - top - 5.0;
    let h = (room / rows).clamp(1.6, 9.0);
    for n in shown() {
        let up = if drums { pitches.iter().position(|q| *q == n.pitch).unwrap_or(0) } else { usize::from(n.pitch - low) } as f32;
        let y = r.y + top + (room - h) * (1.0 - up / (rows - 1.0));
        let (a, z) = (x(n.start).max(r.x + 1.0), if drums { x(n.start) + 4.0 } else { x(n.end) - 1.0 });
        p.fill(Rect::new(a, y, (z - a).max(2.0), h).within(r), 1.0, blend(c, ink::VOID, 0.35 * (1.0 - n.loud.clamp(0.0, 1.0))), 1.0);
    }
    if !l.note.is_empty() {
        p.label(r, Face::Text, 12.5, 0.0, ink::TEXT, l.note);
    }
}

#[test]
fn a_loop_belongs_to_the_instrument_that_plays_it() {
    assert!(plays("BASS", "BASS RIFF 2") && plays("BASS + SYNTH", "SYNTH RIFF 1") && plays("BASS", "BASS RIFF 2 MINE 1"));
    assert!(!plays("BASS", "BASS GUITAR RIFF 2") && !plays("DRUMS", "BASS RIFF 2"));
}
