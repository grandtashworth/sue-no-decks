//! What LEVELS looks like: a fader for each side and each player.

use crate::app::{Act, App};
use crate::desk::{Desk, Look, Tone, Widget, key};
use crate::levels::{ALL, Levels, Lv, SIDES};
use crate::paint::{Face, Rect, ink};
use crate::plug_desk::Line;

impl Desk {
    pub fn levels(&self, app: &App, [mut sides, mut all, mut end]: [Rect; 3], out: &mut Vec<Widget>) {
        let l = &app.levels;
        let fader = |mut at: Rect, i: usize, dead: bool, out: &mut Vec<Widget>| {
            let off = at.right(76.0);
            out.push(key(off.inset(2.0), Act::Levels(Lv::Off(i)), if l.off[i] { "SILENT" } else { "ON" }, !l.off[i] && !dead, Tone::Green, dead));
            let (v, most) = (l.at[i], Levels::most(i));
            let value = if l.off[i] { "SILENT".into() } else { format!("{:.0} %", v * 100.0) };
            let line = Line { name: Levels::name(i).into(), value, turn: if l.off[i] { 0.0 } else { v / most }, normal: 1.0 / most };
            out.push(Widget { at: at.inset(2.0), act: Act::Levels(Lv::Fader(i)), look: Look::PlugDial(Box::new(line)) });
        };
        let words = |at, text: String, size, color| Widget {
            at,
            act: Act::Nothing,
            look: Look::Words { text, face: Face::Text, size, color, middle: false },
        };
        let high = (sides.h / 2.0).min(52.0);
        for i in 0..SIDES {
            fader(sides.top(high), i, false, out);
        }
        if l.parts.is_none() {
            let go = all.top(52.0).inset(2.0);
            let none = app.track.is_none();
            let (label, lit) = match &l.work {
                Some(w) => (format!("{}  {:.0} %   PRESS TO STOP", w.step.to_uppercase(), w.done * 100.0), true),
                None if l.making => ("NEARLY THERE..".into(), true),
                None => ("TAKE IT APART, SO EVERY PLAYER GETS A FADER".into(), false),
            };
            out.push(key(go, Act::Levels(Lv::Split), &label, lit, Tone::Amber, none || l.making));
            all.top(4.0);
        }
        let high = (all.h / (ALL - SIDES) as f32).min(52.0);
        for i in SIDES..ALL {
            fader(all.top(high), i, l.parts.is_none(), out);
        }
        let row = end.top(end.h.min(50.0));
        out.push(key(row.cell(0, 3, 1).inset(2.0), Act::Levels(Lv::Plain), "ALL AS IT WAS", false, Tone::Green, l.plain()));
        let label = if l.keeping { "SAVING.." } else { "SAVE IT AS A NEW SONG" };
        out.push(key(row.cell(1, 3, 1).inset(2.0), Act::Levels(Lv::Keep), label, l.keeping, Tone::Amber, app.track.is_none()));
        out.push(key(row.cell(2, 3, 1).inset(2.0), Act::Levels(Lv::Open), "BACK", false, Tone::Green, false));
        end.top(2.0);
        if end.h > 20.0 {
            out.push(words(end.inset(4.0), "Press PLAY at the bottom, and move the faders while you listen.".into(), 15.0, ink::DIM));
        }
    }
}
