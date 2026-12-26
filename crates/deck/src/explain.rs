//! One plain sentence for every control: where it works, what it costs, what it does.
//! Shown while the mouse is over it, before anything is pressed.

use crate::app::{Act, App, Field, KNOBS, Op};
use decks_core::price::{self, Kind};
use decks_core::{board, library::Song};

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    /// True when it reaches Suno, false when it stays on this computer.
    pub online: bool,
    pub price: String,
    pub text: String,
}

fn here(text: impl Into<String>) -> Note {
    Note { online: false, price: "FREE".into(), text: text.into() }
}

fn online(price: &str, text: impl Into<String>) -> Note {
    Note { online: true, price: price.into(), text: text.into() }
}

/// How a song can be heard, as shown in the list.
pub fn hear(app: &App, s: &Song) -> &'static str {
    if app.library.is_here(&s.id) {
        "HERE"
    } else if s.unlocked {
        "FREE"
    } else {
        "1 DL"
    }
}

pub fn explain(app: &App, act: Act) -> Option<Note> {
    let ab = |d: usize| ["A", "B"][d];
    let song = app.song.as_ref().and_then(|id| app.library.get(id));
    let name = song.map_or("the picked song".into(), |s| format!("\"{}\"", s.title));
    let downloads = app.downloads.map_or("your".into(), |n| format!("your {n} remaining"));
    Some(match act {
        Act::Nothing | Act::Console | Act::UseFolder | Act::PickFolder | Act::Recent(_) => return None,
        Act::SignIn => online("FREE", "Opens Suno's own sign-in page in your browser. The deck never sees your password."),
        Act::Balance => online("FREE", "Reads your balance from Suno again."),
        Act::Focus(f) => here(match f {
            Field::Title => "The song's title. Goes to Suno only when you SEND something that uses it.",
            Field::Script => "The words. Everything typed here stays here until you SEND.",
            Field::Style => "Style in your own words, added after the keys you picked.",
            Field::Search => "Finds songs in the list by title, style or model as you type.",
            Field::Patch => {
                "The settings of the picked Suno tool. @script, @style, @title and @song stand for what is on the desk. Lines starting with # are off."
            }
        }),
        Act::Section(i) => here(format!("Puts a [{}] mark into the script where the cursor is.", board::SECTIONS[i])),
        Act::Tag(b, i) => here(format!("Adds or removes \"{}\" in the style. Suno reads it as a plain word.", board::BANKS[b].words[i])),
        Act::Wave(d) => here(format!("Deck {}. Drag to select a part, double-click for all of it. You can also drop a sound file here.", ab(d))),
        Act::Deck(d, op) => here(match op {
            Op::Load => format!("Choose a sound file from this computer for deck {}.", ab(d)),
            Op::Rec if app.recorder.is_some() => "Stops recording and saves the take.".into(),
            Op::Rec => match app.mics.get(app.mic) {
                Some(m) => {
                    let ch = if app.channel == 0 { "channels 1 and 2".into() } else { format!("channel {}", app.channel) };
                    format!(
                        "Starts recording {} ({ch}) onto deck {}, straight away. Press again to stop. Saved in the project's takes folder. UNDO brings back what was there.",
                        m.name,
                        ab(d)
                    )
                }
                None => "Would record a microphone, but none is found. Press INPUT to look again.".into(),
            },
            Op::Play => format!("Plays deck {}: the selected part, or all of it. Space does the same.", ab(d)),
            Op::Save => format!("Saves deck {} as a WAV in the project's takes folder.", ab(d)),
            Op::Undo => "Takes back the last change to this deck.".into(),
            Op::All => "Selects the whole wave.".into(),
            Op::Eject => "Empties this deck. UNDO brings it back.".into(),
            Op::Trim => "Keeps the selected part and drops the rest.".into(),
            Op::Cut => "Removes the selected part and joins the ends without a click.".into(),
            Op::Splice => format!("Puts deck {}'s selected part in here, at the amber line.", ab(1 - d)),
            Op::FadeIn => "Fades in over the selected part.".into(),
            Op::FadeOut => "Fades out over the selected part.".into(),
            Op::Level => "Brings the loudest point up to just under full.".into(),
            Op::Reverse => "Turns the selected part backwards.".into(),
            Op::Voice => format!("Runs the rack's settings over deck {}'s selected part, or all of it.", ab(d)),
        }),
        Act::Knob(i) => here(match KNOBS[i].name {
            "LOW CUT" => "Removes rumble below this pitch. Drag up or down; double-click for off.",
            "GATE" => "Closes the gaps between phrases, so room noise goes. Drag up or down.",
            "WARMTH" => "More or less body, around 220 Hz.",
            "PRESENCE" => "More or less bite and clearness, around 3.5 kHz.",
            "SQUEEZE" => "Evens out loud and quiet.",
            "PITCH" => "Moves the voice up or down in semitones. The length stays the same.",
            _ => "Louder or quieter.",
        }),
        Act::Rest => here("Puts every knob back to doing nothing."),
        Act::Mic => here("Which input REC MIC listens to. Press for the next one."),
        Act::Channel => here("Which channel of that input. Press for the next one."),
        Act::Send(d) => online(
            "FREE",
            format!(
                "Uploads deck {} to your Suno library, where it can be covered or extended. Suno charges nothing for uploads and may refuse music it recognises.",
                ab(d)
            ),
        ),
        Act::Song(i) => match app.songs().get(i) {
            Some(s) => {
                let (price, how) = match hear(app, s) {
                    "HERE" => ("FREE", "Its sound is on this computer. Double-click to play."),
                    "FREE" => ("FREE", "You have downloaded it before, so playing it here is free. Double-click to play."),
                    _ => ("FREE TO PICK", "Not downloaded: hear it free with OPEN ON SUNO, or unlock it with DOWNLOAD."),
                };
                online(price, format!("\"{}\". {how}", s.title))
            }
            None => return None,
        },
        Act::SongPlay => match song.map(|s| hear(app, s)) {
            Some("1 DL") => online(
                "FREE",
                format!("{name} isn't downloaded and Suno gives no sound for it here, so this only says so. OPEN ON SUNO plays it free."),
            ),
            _ => online("FREE", format!("Plays {name} here. Space does the same after you pick a song.")),
        },
        Act::SongStop => here("Stops and goes back to the start."),
        Act::SongStep(back) => here(if back { "The song above in the list." } else { "The song below in the list." }),
        Act::Seek => here("Click anywhere to jump there."),
        Act::SongOpen => online("FREE", format!("Opens {name} on suno.com in your browser, where any song can be played.")),
        Act::SongGet => match song.map(|s| hear(app, s)) {
            Some("HERE") => here(format!("{name} is already on this computer.")),
            Some("FREE") => online("FREE", format!("Fetches {name}. You have downloaded it before, so it is free.")),
            _ if app.locked == app.song && app.song.is_some() => {
                online("1 DOWNLOAD", format!("Uses one of {downloads} downloads to unlock {name} for good. No song credits."))
            }
            _ => online("ASKS FIRST", format!("Asks Suno whether {name} is free to fetch. If not, the key changes and waits for a second press.")),
        },
        Act::SongDeck(d) => online("FREE", format!("Puts {name} on deck {} to slice and splice. It has to be downloaded.", ab(d))),
        Act::Sync => online("FREE", "Reads your whole song list from Suno again. New songs are found by themselves when the deck opens."),
        Act::Tool(i) => {
            let t = app.tools.get(i)?;
            let p = price::of(t, &app.costs, &app.ledger);
            // Suno starts with a heading of a few words, then sentences. The first sentence says it best.
            let lines: Vec<&str> = t.about.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
            let about = lines.get(1).or(lines.first()).copied().unwrap_or(&t.name);
            let first = about.split_once(". ").map_or(about, |a| a.0);
            online(&p.tag, format!("{}. {} Picking it sends nothing.", first.chars().take(150).collect::<String>().trim_end_matches('.'), p.why))
        }
        Act::Documented(_) => online("SIGN IN", "Suno lists this. Sign in and the real controls and prices appear."),
        Act::Arm => here("Takes the safety off for one SEND. Any change puts it back on. Claude can't press this."),
        Act::Fire => match app.tool.and_then(|i| app.tools.get(i)) {
            Some(t) => {
                let p = price::of(t, &app.costs, &app.ledger);
                let go = if p.kind == Kind::Free || app.armed { "Sends this to Suno now." } else { "Press ARM first." };
                online(&p.tag, format!("{go} {}", p.why))
            }
            None => online("NOTHING YET", "Pick something on the Suno board first."),
        },
    })
}
