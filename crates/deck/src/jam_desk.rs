//! What THE BAND looks like.

use crate::app::{Act, App};
use crate::charts::glow;
use crate::charts_desk::Light;
use crate::desk::{Desk, Look, Tone, Widget, cut, key};
use crate::jam::{Ja, key_name};
use crate::paint::{Face, Rect, ink};
use decks_core::jam::{BANDS, FAMILIES, WHO};

/// The least a member's row can be.
const ROW: f32 = 29.0;
/// The least room a member needs from left to right.
const WIDE: f32 = 420.0;

/// How many rows and columns of members there is room for.
pub fn seats(r: Rect, many: usize) -> (usize, usize) {
    let lines = (r.h / ROW).max(1.0) as usize;
    (lines, many.div_ceil(lines).clamp(1, (r.w / WIDE).max(1.0) as usize))
}

impl Desk {
    pub fn band(&self, app: &App, [mut who, mut stage, play]: [Rect; 3], out: &mut Vec<Widget>) {
        let b = &app.band;
        let j = &b.jam;
        let words = |at, text: &str, size, color| Widget {
            at,
            act: Act::Nothing,
            look: Look::Words { text: text.into(), face: Face::Text, size, color, middle: false },
        };
        let mut put = |at: Rect, a, label: &str, lit, tone, dead| out.push(key(at.inset(2.0), Act::Jam(a), label, lit, tone, dead));
        // Whole bands first: one press, and there is something to play.
        let ready = who.top((who.h * 0.24).clamp(84.0, 130.0));
        let called = b.called();
        for (i, k) in BANDS.iter().enumerate() {
            put(ready.cell(i, 4, 3), Ja::Call(i), k.0, called == Some(i), Tone::Amber, false);
        }
        who.top(8.0);
        let tabs = who.top(60.0);
        for (i, f) in FAMILIES.iter().enumerate() {
            put(tabs.cell(i, 4, 2), Ja::Family(i), f, b.family == i, Tone::Blue, false);
        }
        who.top(4.0);
        let mine: Vec<usize> = (0..WHO.len()).filter(|i| WHO[*i].family == b.family).collect();
        let rows = mine.len().div_ceil(3).max(8);
        for (n, i) in mine.into_iter().enumerate() {
            let w = &WHO[i];
            let many = j.band.iter().filter(|m| m.who == w.name).count();
            let label = if many > 1 { format!("{} x{many}", w.name) } else { w.name.into() };
            put(who.cell(n, 3, rows), Ja::Join(i), &label, many > 0, Tone::Green, false);
        }

        let mut top = stage.top(34.0);
        put(top.right(120.0), Ja::Clear, "EMPTY STAGE", false, Tone::Green, j.band.is_empty());
        put(top.right(90.0), Ja::Undo, "UNDO", false, Tone::Green, !b.can_undo());
        let (lines, columns) = seats(stage, j.band.len());
        let from = b.down.min(j.band.len().div_ceil(columns).saturating_sub(lines));
        let hidden = j.band.len() > lines * columns;
        let count = match j.band.len() {
            0 => "Nobody yet".into(),
            1 => "1 player".into(),
            n if hidden => format!("{n} players, wheel for more"),
            n => format!("{n} players"),
        };
        out.push(words(top.inset(6.0), &count, 15.0, ink::DIM));
        if j.band.is_empty() {
            stage.top(12.0);
            let text = "The stage is empty. Press any instrument on the left and somebody comes with it. Press as many as you like, and the same one again for another. Then PLAY.";
            out.push(words(stage, text, 16.0, ink::DIM));
        }
        let now = app.plays_band().zip(b.made.as_ref());
        // Down the first column, and then the next.
        for (i, name) in j.names().into_iter().enumerate() {
            let (m, column) = (&j.band[i], i / (lines + from).max(1));
            // With one screen full they stand in columns. With more they go by rows.
            let (row, column) = if hidden { (i / columns, i % columns) } else { (i - column * lines, column) };
            if row < from || row >= from + lines {
                continue;
            }
            let mut at = stage.cell((row - from) * columns + column, columns, lines);
            at.h = at.h.min(38.0);
            at.w -= 6.0;
            let light = now.and_then(|(t, made)| Some(glow(made.who.get(i)?, t))).unwrap_or(0.0);
            let mut keys = at.right(274.0);
            out.push(Widget { at: at.inset(2.0), act: Act::Jam(Ja::Quiet(i)), look: Look::Light(Light::new(cut(&name, 24), light, m.quiet)) });
            let mut put = |at: Rect, a, label: &str, lit, tone| out.push(key(at.inset(2.0), Act::Jam(a), label, lit, tone, false));
            put(keys.left(106.0), Ja::Role(i), m.role.name(), false, Tone::Green);
            put(keys.left(54.0), Ja::Quiet(i), "MUTE", m.quiet, Tone::Red);
            put(keys.left(28.0), Ja::Level(i, false), "-", false, Tone::Green);
            let level = keys.left(28.0);
            put(keys.left(28.0), Ja::Level(i, true), "+", false, Tone::Green);
            put(keys, Ja::Off(i), "X", false, Tone::Red);
            let text = if m.level == 0 { "0".into() } else { format!("{:+}", m.level) };
            out.push(Widget {
                at: level,
                act: Act::Nothing,
                look: Look::Words { text, face: Face::Bold, size: 14.0, color: ink::PHOSPHOR, middle: true },
            });
        }

        let mut play = Rect { h: play.h.min(130.0), ..play };
        let dials = play.top(play.h * 0.45);
        let bpm = match (j.bpm, b.made.as_ref().filter(|_| now.is_some())) {
            (Some(b), _) => format!("{b:.0}"),
            (_, Some(m)) => format!("{:.0}", m.take.bpm),
            _ => "ANY".into(),
        };
        type Set = (fn(bool) -> Ja, &'static str, String);
        let sets: [Set; 4] = [
            (Ja::Music, "KIND OF MUSIC", j.music.clone()),
            (Ja::Speed, "BEATS A MINUTE", bpm),
            (Ja::Key, "KEY", key_name(j.key).into()),
            if j.form.is_empty() { (Ja::Rounds, "TIMES ROUND", j.rounds.to_string()) } else { (Ja::Rounds, "PARTS", j.form.len().to_string()) },
        ];
        for (i, (a, name, value)) in sets.into_iter().enumerate() {
            let mut at = dials.cell(i, 4, 1);
            out.push(key(at.left(38.0).inset(2.0), Act::Jam(a(false)), "<", false, Tone::Green, false));
            out.push(key(at.right(38.0).inset(2.0), Act::Jam(a(true)), ">", false, Tone::Green, false));
            out.push(Widget { at: at.inset(2.0), act: Act::Nothing, look: Look::Readout { name, value, tone: Tone::Green } });
        }
        let none = j.band.is_empty();
        let label = match (now.is_some(), b.waits() && !b.keeps()) {
            (true, _) => "PAUSE",
            (_, true) => "WAIT..",
            _ => "PLAY",
        };
        let w = play.w;
        let mut put = |at: Rect, a, label: &str, lit, tone, dead| out.push(key(at.inset(2.0), Act::Jam(a), label, lit, tone, dead));
        put(play.left(w * 0.28), Ja::Play, label, now.is_some(), Tone::Green, none);
        put(play.left(w * 0.30), Ja::New, "SOMETHING NEW", false, Tone::Amber, none);
        put(play.left(w * 0.19), Ja::Keep, if b.keeps() { "SAVING.." } else { "KEEP IT" }, b.keeps(), Tone::Amber, none);
        put(play, Ja::Tracks, "TO ALL TRACKS", b.laying, Tone::Green, none || b.laying);
    }
}
