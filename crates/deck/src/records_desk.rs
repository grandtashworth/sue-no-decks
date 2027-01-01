//! What MY RECORDS looks like.

use crate::app::{Act, App, Field};
use crate::desk::{Desk, Look, Tone, Widget, cut, key};
use crate::paint::{Face, Fonts, Rect, ink};
use crate::records::Re;

const ROW: f32 = 28.0;

pub fn rows(h: f32) -> usize {
    (h / ROW).max(1.0) as usize
}

impl Desk {
    pub fn records(&self, app: &App, fonts: &Fonts, [mut who, mut what, mut there]: [Rect; 3], out: &mut Vec<Widget>) {
        let r = &app.records;
        let words =
            |at, text: String, face, size, color| Widget { at, act: Act::Nothing, look: Look::Words { text, face, size, color, middle: false } };
        let wide = |w: f32, size: f32| (w / fonts.width(Face::Text, size, 0.0, "n")) as usize;
        out.push(self.text(who.top(32.0), Field::Music, &app.apart.search, app.focus == Some(Field::Music), "Search your music", fonts));
        who.top(4.0);
        let fresh = who.bottom(36.0);
        out.push(key(
            fresh.inset(2.0),
            Act::Record(Re::Fresh),
            if r.renewing { "GETTING IT.." } else { "GET THE LIST AGAIN" },
            false,
            Tone::Green,
            app.config.music.is_none(),
        ));
        who.bottom(4.0);
        let found = r.found(&app.apart.search.text);
        if found.is_empty() {
            let text = if app.apart.search.text.is_empty() {
                "Your music is listed here when the Brennan has been asked for it once."
            } else {
                "Nobody is called that. The songs with these words are on the right."
            };
            out.push(words(who.top(44.0), text.into(), Face::Text, 14.0, ink::DIM));
        }
        let from = r.left.min(found.len().saturating_sub(1));
        for (i, (name, n)) in found.iter().skip(from).take(rows(who.h)).enumerate() {
            let at = who.top(ROW);
            let label = format!("{}  ({n})", cut(name, wide(at.w, 15.0).saturating_sub(12)));
            out.push(key(at.inset(1.5), Act::Record(Re::Artist(i)), &label, r.who.as_ref().is_some_and(|w| w == name), Tone::Green, false));
        }

        let go = what.bottom(48.0);
        what.bottom(4.0);
        let list = app.record_list();
        let none = app.record().is_none();
        let mut put = |i, a, label: &str, lit, tone, dead| out.push(key(go.cell(i, 3, 1).inset(2.0), Act::Record(a), label, lit, tone, dead));
        put(0, Re::Here, if r.fetching { "FETCHING IT.." } else { "HEAR IT HERE" }, r.fetching, Tone::Green, none);
        put(1, Re::There, "ON THE BRENNAN", false, Tone::Blue, none || !matches!(r.now, Some(Ok(_))));
        let learn = r.got.map_or("LEARN THEIR SOUND".into(), |(n, of)| format!("{n} OF {of} RECORDS"));
        put(2, Re::Learn, &learn, r.got.is_some(), Tone::Amber, none);
        if list.is_empty() {
            let text = "Press an artist, or search for a song. Everything on your Brennan is here.";
            out.push(words(what.top(44.0), text.into(), Face::Text, 15.0, ink::DIM));
        }
        let from = r.down.min(list.len().saturating_sub(1));
        for (i, t) in list.iter().skip(from).take(rows(what.h)).enumerate() {
            let at = what.top(ROW);
            let room = wide(at.w, 15.0).saturating_sub(8);
            let about = if r.who.is_some() { format!("{} {}", t.year, t.album) } else { t.artist.clone() };
            let label = cut(&format!("{}   -   {}", t.title, about.trim()), room);
            out.push(key(at.inset(1.5), Act::Record(Re::Song(i)), &label, r.song == from + i, Tone::Green, false));
        }

        let keys = there.bottom(50.0);
        let up = matches!(r.now, Some(Ok(_)));
        let (title, more, color) = match &r.now {
            Some(Ok(n)) if n.title.is_empty() => ("Nothing plays".into(), String::new(), ink::DIM),
            Some(Ok(n)) => (n.title.clone(), format!("{}, {}{}", n.artist, n.album, if n.plays { "" } else { "  (PAUSED)" }), ink::AMBER),
            Some(Err(())) => ("The Brennan doesn't answer".into(), "It is switched off, or this computer isn't at home.".into(), ink::DIM),
            None => ("Looking for the Brennan..".into(), String::new(), ink::DIM),
        };
        out.push(words(there.top(26.0), cut(&title, (there.w / fonts.width(Face::Bold, 18.0, 0.0, "n")) as usize), Face::Bold, 18.0, color));
        out.push(words(there.top(22.0), cut(&more, wide(there.w, 14.0)), Face::Text, 14.0, ink::TEXT));
        let (plays, loud) = match &r.now {
            Some(Ok(n)) => (n.plays, format!("LOUD {}", n.volume)),
            _ => (false, "LOUD".into()),
        };
        let mut put = |i, a, label: &str, lit, dead| out.push(key(keys.cell(i, 6, 1).inset(2.0), Act::Record(a), label, lit, Tone::Green, dead));
        put(0, Re::Prev, "PREV", false, !up);
        put(1, Re::Pause, if plays { "PAUSE" } else { "PLAY" }, plays, !up);
        put(2, Re::Next, "NEXT", false, !up);
        put(3, Re::Loud(false), "-", false, !up);
        put(5, Re::Loud(true), "+", false, !up);
        out.push(Widget {
            at: keys.cell(4, 6, 1).inset(2.0),
            act: Act::Nothing,
            look: Look::Words { text: loud, face: Face::Bold, size: 14.0, color: ink::TEXT, middle: true },
        });
    }
}
