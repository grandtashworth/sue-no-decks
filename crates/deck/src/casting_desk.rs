//! What the page with the players looks like.

use crate::app::{Act, App, Field};
use crate::casting::{Cast, HEARD, WHY};
use crate::desk::{Desk, Look, Tone, Widget, key};
use crate::paint::{Face, Fonts, Rect, ink};
use decks_core::cast::{Member, State};

fn state(m: &Member) -> String {
    match m.state() {
        State::Waiting => "waiting for its turn".into(),
        State::Listen => format!("version {} is here: listen", m.versions[0].number),
        State::Again => "sent back, a new one is coming".into(),
        State::Approved => format!("APPROVED, version {}", m.approved().unwrap_or(0)),
    }
}

impl Desk {
    pub fn players(&self, app: &App, fonts: &Fonts, [who, mut hear, mut say]: [Rect; 3], out: &mut Vec<Widget>) {
        let c = &app.casting;
        let card = |at: Rect, a: Cast, title: String, text: String, lit: bool, dead: bool| Widget {
            at: at.inset(3.0),
            act: Act::Cast(a),
            look: Look::Card { title, text, tag: String::new(), lit, dead },
        };
        let words = |at, text: String, size, color| Widget {
            at,
            act: Act::Nothing,
            look: Look::Words { text, face: Face::Mono, size, color, middle: false },
        };
        let rows = c.all.len().clamp(8, 9);
        for (i, m) in c.all.iter().take(rows).enumerate() {
            out.push(card(who.cell(i, 1, rows), Cast::Who(i), m.name.clone(), state(m), i == c.who, false));
        }
        let Some(m) = c.who() else { return };
        // The tunes, then the real one, then every version under it.
        let tunes = c.tunes();
        let mut top = hear.top(40.0);
        let run = app.player.as_ref().is_some_and(|p| p.deck == HEARD);
        out.push(key(
            top.left(96.0).inset(2.0),
            Act::Cast(Cast::Play),
            if run { "STOP" } else { "PLAY" },
            run,
            Tone::Green,
            m.versions.is_empty() && m.real.is_empty(),
        ));
        for (i, t) in tunes.iter().take(4).enumerate() {
            out.push(key(top.cell(i, tunes.len().clamp(3, 4), 1).inset(2.0), Act::Cast(Cast::Tune(i)), t, i == c.tune, Tone::Green, false));
        }
        hear.top(4.0);
        if m.versions.is_empty() && m.real.is_empty() {
            hear.top(14.0);
            out.push(words(
                hear,
                format!("{}\n\nNothing to hear yet. The players are done one at a time, so nothing is changed that you were happy with.", m.about),
                16.0,
                ink::DIM,
            ));
        } else {
            let high = (hear.h / 5.0).min(84.0);
            let real = hear.top(high);
            if c.file(0).is_some() {
                out.push(card(
                    real,
                    Cast::Hear(0),
                    "A REAL ONE".into(),
                    "Somebody who plays it, recorded. Compare with this.".into(),
                    run && c.row == 0,
                    false,
                ));
            }
            for (i, v) in m.versions.iter().take(4).enumerate() {
                let said = m.last(v.number).map(|s| {
                    if s.yes {
                        "APPROVED. ".to_string()
                    } else {
                        let mut all: Vec<String> = s.why.iter().map(|w| w.to_lowercase()).collect();
                        all.extend(Some(s.words.clone()).filter(|w| !w.is_empty()));
                        format!("You said: {}. ", all.join(", "))
                    }
                });
                let title = if i == 0 { format!("VERSION {}, THE NEWEST", v.number) } else { format!("VERSION {}", v.number) };
                let text = format!("{}{}", said.unwrap_or_default(), v.changed);
                out.push(card(hear.top(high), Cast::Hear(i + 1), title, text, c.row == i + 1, false));
            }
        }
        // What the person thinks of it.
        let none = m.versions.is_empty();
        if m.approved().is_some() {
            out.push(key(say.bottom(48.0).inset(2.0), Act::Cast(Cast::Open), "OPEN IT AGAIN", false, Tone::Green, false));
            say.top(10.0);
            out.push(words(say, format!("{} is approved. Nobody changes it any more.", m.name), 16.0, ink::DIM));
            return;
        }
        let end = say.bottom(56.0);
        out.push(key(end.cell(0, 2, 1).inset(2.0), Act::Cast(Cast::No), "NOT YET", false, Tone::Green, none));
        out.push(key(end.cell(1, 2, 1).inset(2.0), Act::Cast(Cast::Yes), "APPROVED", false, Tone::Green, none));
        let about = c.judged().map_or("There is no version yet.".into(), |v| format!("VERSION {v}. What is wrong with it?"));
        out.push(words(say.top(24.0), about, 15.0, ink::TEXT));
        let keys = say.top((say.h * 0.62).min(5.0 * 40.0));
        for (i, w) in WHY.iter().enumerate() {
            out.push(key(keys.cell(i, 2, WHY.len() / 2).inset(2.0), Act::Cast(Cast::Why(i)), w, c.why[i], Tone::Green, none));
        }
        say.top(6.0);
        say.bottom(6.0);
        out.push(self.text(say.inset(2.0), Field::Say, &c.words, app.focus == Some(Field::Say), "Or say it in your own words", fonts));
    }
}
