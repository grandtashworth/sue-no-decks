//! What BAND SOUND looks like.

use crate::app::{Act, App};
use crate::desk::{Desk, Look, Tone, Widget, cut, key};
use crate::like::{FROM, Li, near};
use crate::paint::{Face, Fonts, Rect, ink};
use crate::plug_desk::Line;
use decks_core::likeness::ALL;

/// The least a band's row can be.
const ROW: f32 = 58.0;

pub fn rows(r: Rect) -> usize {
    (r.h / ROW).max(1.0) as usize
}

impl Desk {
    pub fn likes(&self, app: &App, fonts: &Fonts, [mut list, mut what, mut hear]: [Rect; 3], out: &mut Vec<Widget>) {
        let l = &app.like;
        let words =
            |at, text: String, face, size, color| Widget { at, act: Act::Nothing, look: Look::Words { text, face, size, color, middle: false } };
        let go = list.bottom(46.0);
        if l.busy() && (l.learning.is_some() || l.reading) {
            out.push(key(go.inset(2.0), Act::Like(Li::Stop), "STOP LISTENING", true, Tone::Red, l.reading));
        } else {
            out.push(key(go.inset(2.0), Act::Like(Li::Learn), "LEARN A BAND FROM ITS RECORDS", l.all.is_empty(), Tone::Amber, l.busy()));
        }
        list.bottom(6.0);
        if l.all.is_empty() {
            let text = "Give the desk a folder with a band's records, and it measures how they sound: how the drums hit, how rough the guitars are, how deep the bass goes. From then on, any song of yours can sound like that.";
            out.push(words(list.top(150.0), text.into(), Face::Text, 16.0, ink::DIM));
        }
        let many = rows(list);
        let from = l.down.min(l.all.len().saturating_sub(many));
        for i in 0..many.min(l.all.len()) {
            let b = &l.all[from + i];
            let mut at = Rect { h: ROW.min(list.h / many as f32), y: list.y + i as f32 * ROW.min(list.h / many as f32), ..list };
            out.push(key(at.top(32.0).inset(2.0), Act::Like(Li::Row(i)), &b.name, l.pick == from + i, Tone::Green, false));
            let room = (at.w / fonts.width(Face::Text, 13.0, 0.0, "n")) as usize;
            out.push(words(at.inset(4.0), cut(&b.about, room), Face::Text, 13.0, ink::DIM));
        }

        let source = what.top(40.0);
        for (i, name) in FROM.iter().enumerate() {
            out.push(key(source.cell(i, 3, 1).inset(2.0), Act::Like(Li::From(i)), name, l.from == i, Tone::Green, false));
        }
        what.top(4.0);
        let name = app.like_source().unwrap_or_else(|| "Nothing there yet".into());
        let room = |size: f32, w: f32| (w / fonts.width(Face::Bold, size, 0.0, "n")) as usize;
        out.push(words(what.top(28.0), cut(&name, room(18.0, what.w)), Face::Bold, 18.0, ink::AMBER));
        what.top(4.0);
        if let Some(w) = &l.work {
            out.push(words(what.top(30.0), format!("{}  {:.0} %", w.step, w.done * 100.0), Face::Text, 16.0, ink::TEXT));
        } else if l.making {
            out.push(words(what.top(30.0), "One player after the other..".into(), Face::Text, 16.0, ink::TEXT));
        } else if let Some(m) = l.made.as_ref().filter(|_| app.like_source().is_some()) {
            let high = (what.h / m.done.len().max(1) as f32).min(34.0);
            for d in &m.done {
                let mut at = what.top(high);
                let name = if d.part == ALL { "ALL OF IT".into() } else { d.part.to_uppercase() };
                out.push(words(at.left(120.0), name, Face::Bold, 15.0, ink::BRIGHT));
                let far = format!("{:.0} dB OFF BEFORE, {:.0} NOW", d.before, d.after);
                out.push(words(at.left(235.0f32.min(at.w * 0.5)), far, Face::Text, 14.0, ink::TEXT));
                out.push(words(at, near(d).into(), Face::Text, 14.0, ink::DIM));
            }
        } else {
            let text = "Every player gets the sound that player had on the records: the tone, how hard it hits, the amplifier and the room. Then they are set as loud as that band had them.";
            out.push(words(what.top(66.0), text.into(), Face::Text, 16.0, ink::DIM));
        }

        let much = l.much();
        let line = Line { name: "AS IT WAS".into(), value: format!("{:.0} %   ALL THE WAY", much * 100.0), turn: much, normal: 0.8 };
        out.push(Widget { at: hear.top(46.0).inset(2.0), act: Act::Like(Li::Much), look: Look::PlugDial(Box::new(line)) });
        hear.top(4.0);
        let row = hear.top(hear.h.min(52.0));
        let runs = app.plays_like();
        let none = l.all.is_empty() || app.like_source().is_none();
        let label = match (runs, l.waits() && !l.keeps()) {
            (true, _) => "PAUSE",
            (_, true) => "WAIT..",
            _ => "PLAY",
        };
        let mut put = |i, a, label: &str, lit, tone, dead| out.push(key(row.cell(i, 4, 1).inset(2.0), Act::Like(a), label, lit, tone, dead));
        put(0, Li::Play, label, runs, Tone::Green, none);
        put(1, Li::With(false), "AS IT WAS", l.bare, Tone::Blue, none);
        put(2, Li::With(true), "THEIR SOUND", !l.bare, Tone::Blue, none);
        put(3, Li::Keep, if l.keeps() { "SAVING.." } else { "KEEP IT" }, l.keeps(), Tone::Amber, none);
    }
}
