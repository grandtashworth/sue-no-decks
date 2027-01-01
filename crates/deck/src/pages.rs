//! What a person came to do. Each page shows only what that job needs, in order, and says what
//! to do next. The whole desk is one of them.

use crate::app::{Act, App, Wire};
use decks_core::{patch, words};
use serde_json::{Map, Value, json};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Page {
    #[default]
    Start,
    Songs,
    Guide,
    Make,
    Build,
    Apart,
    Tracks,
    Notes,
    Players,
    Pedals,
    Plugins,
    Songbook,
    Booth,
    Mixer,
    Cut,
    Change,
    Voice,
    Whole,
    Claude,
    Notepad,
    Sounds,
    Band,
    Like,
    Records,
    Levels,
}

pub const PAGES: [(Page, &str); 25] = [
    (Page::Start, "START"),
    (Page::Songs, "MY SONGS"),
    (Page::Guide, "STEP BY STEP"),
    (Page::Make, "MAKE A SONG"),
    (Page::Build, "BUILD A SONG"),
    (Page::Apart, "TAKE APART"),
    (Page::Tracks, "ALL TRACKS"),
    (Page::Notes, "GET THE NOTES"),
    (Page::Songbook, "SONGBOOK"),
    (Page::Players, "PLAYERS"),
    (Page::Pedals, "PEDALS"),
    (Page::Booth, "RAP BOOTH"),
    (Page::Mixer, "MIXER"),
    (Page::Plugins, "PLUGINS"),
    (Page::Cut, "CUT + REMIX"),
    (Page::Change, "CHANGE A SONG"),
    (Page::Voice, "MY VOICE"),
    (Page::Whole, "WHOLE DESK"),
    (Page::Claude, "CLAUDE"),
    (Page::Notepad, "NOTEPAD"),
    (Page::Sounds, "SOUNDS"),
    (Page::Band, "THE BAND"),
    (Page::Like, "BAND SOUND"),
    (Page::Records, "MY RECORDS"),
    (Page::Levels, "LEVELS"),
];

/// The work from beginning to end: what each stage is called, its pages, and what it is for.
pub const STAGES: [(&str, &[Page], &str); 10] = [
    ("START", &[Page::Start], "The first page, with every job on it in the order of the work."),
    (
        "1  GET A SONG",
        &[Page::Songs, Page::Guide, Page::Make, Page::Build, Page::Records],
        "Where it begins: a song you have, one that Suno makes, or one you build yourself.",
    ),
    ("2  GET ITS NOTES", &[Page::Apart, Page::Tracks, Page::Notes, Page::Songbook], "Takes the song apart: who plays what, note by note."),
    (
        "3  PLAYERS + VOICE",
        &[Page::Booth, Page::Voice, Page::Players, Page::Pedals],
        "Who is heard: you, with as many voices as you like, and the instruments of this desk.",
    ),
    (
        "4  FINISH IT",
        &[Page::Mixer, Page::Cut, Page::Plugins, Page::Change, Page::Like, Page::Levels],
        "Cut, mix, let Suno change it if you want, and give it the sound of a band you love.",
    ),
    ("WHOLE DESK", &[Page::Whole], "The decks and all of Suno's own tools at once."),
    ("CLAUDE", &[Page::Claude], "Claude Code, here in the desk. F2 goes there and back."),
    ("NOTEPAD", &[Page::Notepad], "For ideas and lines, the moment they come. F3 goes there from any page, and back."),
    ("SOUNDS", &[Page::Sounds], "Every sound you have, in drawers from A to Z. F4 goes there from any page, and back."),
    (
        "THE BAND",
        &[Page::Band],
        "Pick any instruments, as many as you like, press PLAY, and they play together. F6 goes there from any page, and back.",
    ),
];

pub fn stage(p: Page) -> usize {
    STAGES.iter().position(|s| s.1.contains(&p)).unwrap_or(0)
}

/// The start page: what each job is, in plain words, and what it costs.
pub const CARDS: [(Page, &str, &str); 20] = [
    (
        Page::Band,
        "Pick any instruments, as many as you like. Press PLAY, and people play together at once. For when you feel something and want to hear it.",
        "FREE",
    ),
    (Page::Songs, "Everything in your Suno account, to look through and listen to.", "FREE"),
    (Page::Guide, "New here? One easy question at a time, and at the end you have a song.", "FREE OR CREDITS"),
    (Page::Make, "Say what it should sound like. This computer, Claude or Suno makes it.", "FREE OR CREDITS"),
    (Page::Build, "Play sounds on pads and put the pieces together on the beat.", "FREE"),
    (Page::Songbook, "Thousands of songs as chords or guitar tab: any key, played by the desk's own band.", "FREE"),
    (Page::Apart, "Take riffs and beats out of a song, change them, or swap every instrument.", "FREE"),
    (Page::Tracks, "Your song on tracks: sing over it, set the levels, and add clips of your own.", "FREE"),
    (Page::Notes, "Guitar tab, sheet music and MIDI, every instrument on its own.", "FREE"),
    (Page::Booth, "Rap over a beat. Your voice becomes a crew, a choir or a demon, with anything you think of behind it.", "FREE"),
    (Page::Players, "One instrument at a time: hear it beside a real one, and say when it is right.", "FREE"),
    (Page::Pedals, "Pedals and amplifiers for each player, and who stands near or far.", "FREE"),
    (Page::Like, "Make any song sound like a certain band. Learned from your records.", "FREE"),
    (Page::Records, "Everything on your Brennan: hear it here or there, and learn how a band sounds.", "FREE"),
    (Page::Levels, "How loud each side is, and each player of the song in the player, while it plays.", "FREE"),
    (Page::Mixer, "Loops, beats and voices, all on one beat, each with its own way to come in and leave.", "FREE"),
    (Page::Cut, "Cut out the bits you like and put them together. Your files stay as they are.", "FREE"),
    (Page::Plugins, "Send a sound through halls and echoes, or have old instruments play your MIDI files.", "FREE"),
    (Page::Change, "Say what should be different: slower, another singer, longer.", "ABOUT 10 CREDITS"),
    (Page::Voice, "Record yourself, clean it up, and teach Suno your voice.", "FREE TO RECORD"),
];

/// Who writes the words of a new song.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sing {
    Suno,
    Mine,
    Nobody,
    /// From the ideas on the stack.
    Claude,
}

pub const SING: [(Sing, &str); 4] =
    [(Sing::Suno, "SUNO WRITES THEM"), (Sing::Mine, "I WRITE THEM"), (Sing::Nobody, "NO SINGING"), (Sing::Claude, "CLAUDE WRITES THEM")];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Tell,
    Longer,
    Join,
    Mix,
}

pub const CHANGES: [(Change, &str, &str); 4] = [
    (Change::Tell, "CHANGE SOMETHING", "Say it in your own words below. The old song stays as it is."),
    (Change::Longer, "MAKE IT LONGER", "Suno goes on from the end. You get the new part by itself."),
    (Change::Join, "JOIN THE PARTS", "Pick a part made with MAKE IT LONGER to get the whole song."),
    (Change::Mix, "MIX TWO SONGS", "Pick one song, then another. Suno blends them into one."),
];

/// The Suno tool a page uses, and what it would be told. Or what is still missing, and in which
/// step of the page.
pub type Recipe = Result<(usize, Map<String, Value>), (usize, String)>;

impl App {
    pub fn turn(&mut self, page: Page) {
        // What was armed belongs to the page it was armed on.
        self.talk_turned(self.page, page);
        let from = self.page;
        (self.page, self.armed, self.focus, self.hover) = (page, false, None, None);
        self.steps[stage(page)] = page;
        self.notes_turned(from, page);
        self.rolo_turned(from, page);
        self.band_turned(from, page);
        self.listing = None;
        self.strip_song = self.player.as_ref().is_some_and(|p| p.deck == 2);
        self.active = match page {
            Page::Songs | Page::Change => 2,
            Page::Build => 3,
            Page::Guide => 4,
            _ => 0,
        };
        self.show_part();
        if page == Page::Build {
            self.tune();
        }
        if page == Page::Apart {
            self.open_shelves();
        }
        if crate::mixer::has_tracks(page) {
            self.open_table();
        }
        if page == Page::Players {
            self.open_cast();
        } else {
            self.player.take_if(|p| p.deck == crate::casting::HEARD);
        }
        if page == Page::Booth {
            self.open_booth();
        } else {
            self.leave_booth();
        }
        if page == Page::Songbook {
            self.open_charts();
        } else {
            self.hush_chart();
        }
        if page == Page::Like {
            self.open_likes();
        } else {
            self.player.take_if(|p| p.deck == crate::like::LIKE);
        }
        if page == Page::Plugins {
            self.open_plugs();
        } else {
            self.hush_plug();
        }
        if page == Page::Pedals {
            self.open_boards();
            self.tune();
            self.pick_up();
            self.wire();
        }
        self.maker_turned(page);
        self.records_turned(page);
        if page != Page::Pedals {
            crate::stomp::silence(self);
        }
    }

    /// `None` on pages that send nothing to Suno by themselves.
    pub fn recipe(&self) -> Option<Recipe> {
        let (step, tool, args) = match self.page {
            Page::Make | Page::Guide if !self.by_suno() => return None,
            Page::Make | Page::Guide => {
                if self.style_text().is_empty() {
                    return Some(Err((1, "Say what the song should sound like: type it, or press some words.".into())));
                }
                let mut a = match self.sing {
                    Sing::Suno => match words::brief(&self.style_text(), &self.script.text, &self.avoid) {
                        b if b == self.style_text() => json!({ "description": "@style" }),
                        b => json!({ "description": b }),
                    },
                    Sing::Claude if !words::has_words(&self.script.text) => {
                        return Some(Err((2, "Put your ideas on the stack, one at a time. Then press WRITE THE WORDS.".into())));
                    }
                    Sing::Mine if !words::has_words(&self.script.text) => {
                        return Some(Err((2, "Write the words, or let SUNO or CLAUDE write them.".into())));
                    }
                    Sing::Mine | Sing::Claude => json!({ "style": "@style", "lyrics": "@script" }),
                    Sing::Nobody => json!({ "style": "@style", "instrumental": true }),
                };
                // Its own box, where Suno has one. When Suno writes the words, the description says it.
                let not = self
                    .tools
                    .iter()
                    .find(|t| t.name == "audio-create")
                    .and_then(|t| t.schema["properties"].as_object()?.keys().find(|k| k.contains("negative")).cloned());
                if let Some(k) = not.filter(|_| self.sing != Sing::Suno && !self.avoid.is_empty()) {
                    a[k] = self.avoid.join(", ").into();
                }
                // When Suno writes the song it gives it a name as well.
                if self.sing != Sing::Suno && !self.title.text.trim().is_empty() {
                    a["title"] = "@title".into();
                }
                (3, "audio-create", a)
            }
            Page::Change => {
                let Some(song) = self.picked() else {
                    return Some(Err((1, "Pick the song you want to change, in the list.".into())));
                };
                if song.file.is_some() {
                    return Some(Err((1, "That one was made here, and Suno doesn't know it. Pick one of your Suno songs.".into())));
                }
                match self.change {
                    Change::Tell if self.wish.text.trim().is_empty() => {
                        return Some(Err((2, format!("Type what should be different about \"{}\".", song.title))));
                    }
                    Change::Tell => (3, "audio-create", json!({ "description": self.wish.text.trim(), "reference_audio_ids": [song.id] })),
                    Change::Longer if song.duration < 1.0 => {
                        return Some(Err((1, "Suno hasn't said how long this song is. Press REFRESH, or pick another.".into())));
                    }
                    Change::Longer => (3, "audio-extensions-create", json!({ "id": "@song", "continue_at": song.duration.floor() as i64 })),
                    Change::Join => (3, "audio-full-song", json!({ "id": "@song" })),
                    Change::Mix => match self.other.as_ref().filter(|o| **o != song.id && !self.library.is_mine(o)) {
                        Some(o) => (3, "audio-mashups-create", json!({ "id": "@song", "additional_audio_id": o })),
                        None => return Some(Err((1, format!("\"{}\" is one. Now pick the song to mix it with.", song.title)))),
                    },
                }
            }
            Page::Voice => (3, "voices-start", json!({})),
            _ => return None,
        };
        if self.wire != Wire::On {
            return Some(Err((step, "Sign in to Suno to go on. Its own page opens in your browser.".into())));
        }
        let Some(i) = self.tools.iter().position(|t| t.name == tool) else {
            return Some(Err((step, format!("Suno doesn't offer this to your account at the moment ({tool})."))));
        };
        let mut args = args.as_object().cloned().unwrap_or_default();
        if self.tools[i].schema["properties"].get("idempotency_key").is_some() {
            args.insert("idempotency_key".into(), "@new-key".into());
        }
        Some(Ok((i, args)))
    }

    /// Put the page's own call on the patch bay, so that what gets armed is what the page shows.
    pub fn plug_in(&mut self) -> Result<(), String> {
        match self.recipe() {
            None => Ok(()),
            Some(Err((_, need))) => Err(need),
            Some(Ok((i, args))) => {
                self.tool = Some(i);
                self.patch = crate::editor::Editor::page(&patch::from_args(&args));
                Ok(())
            }
        }
    }

    /// What Suno would be told, in words a person uses.
    pub fn told(&self, args: &Map<String, Value>) -> Vec<(&'static str, String)> {
        let name = |id: &str| self.library.get(id).map_or("a song".to_string(), |s| format!("\"{}\"", s.title));
        let mut out = Vec::new();
        for (k, v) in args {
            let text = v.as_str().unwrap_or("");
            out.push(match k.as_str() {
                "description" if self.page == Page::Change => ("CHANGE", text.into()),
                "description" | "style" => ("SOUND", if text == "@style" { self.style_text() } else { text.into() }),
                "lyrics" => {
                    let lines = self.script.text.lines().filter(|l| !l.trim().is_empty() && words::mark(l).is_none()).count();
                    let odd = self.respell.iter().filter(|r| words::sung(&self.script.text, std::slice::from_ref(r)) != self.script.text).count();
                    let odd = if odd == 0 { String::new() } else { format!(", {odd} spelled the way they sound") };
                    ("WORDS", format!("yours, {lines} lines{odd}"))
                }
                k if k.contains("negative") => ("WITHOUT", text.into()),
                "instrumental" => ("WORDS", "none, no singing".into()),
                "title" => ("TITLE", self.title.text.trim().into()),
                "id" => ("SONG", name(self.song.as_deref().unwrap_or(""))),
                "additional_audio_id" => ("WITH", name(text)),
                "reference_audio_ids" => ("SONG", name(v[0].as_str().unwrap_or(""))),
                "continue_at" => ("FROM", format!("{} seconds, its end", v)),
                _ => continue,
            });
        }
        if matches!(self.page, Page::Make | Page::Guide) && self.sing == Sing::Suno {
            out.push(("WORDS", "Suno writes them".into()));
        }
        out
    }

    /// The step the person is at, and what to do now.
    pub fn next(&self) -> (usize, String) {
        let empty = |d: usize| self.decks[d].clip.is_empty();
        let say = |n, t: &str| (n, t.to_string());
        if self.recorder.is_some() {
            if self.page == Page::Booth {
                return self.booth_next();
            }
            return say(1, "Recording. Press STOP REC when you have finished.");
        }
        if self.firing {
            return say(3, "Suno is working on it.");
        }
        match self.page {
            Page::Start => say(
                0,
                "Something in your head? THE BAND plays it this minute. The rest goes from left to right. New here? SHOW ME, on the right, takes you round.",
            ),
            Page::Claude => (0, self.talk_next()),
            Page::Notepad => say(0, "Write it down before it is gone. + NEW is another tab. F3 takes you back to where you were."),
            Page::Sounds if self.rolo.card().is_none() => say(0, "Open a drawer, or search all of them. A sound plays as soon as you press it."),
            Page::Sounds => say(1, "Press a sound to hear it, or go through them with the arrow keys. The star keeps the ones you love."),
            Page::Whole => say(0, "Everything at once. The keys above show one job at a time."),
            Page::Build => {
                let b = &self.bench;
                if b.chopping {
                    say(1, "Finding the beat and cutting it up. The pieces land on the pads.")
                } else if b.ghost.is_some() {
                    say(2, "Let go where you want it.")
                } else if self.running() {
                    say(2, "It's playing. Move blocks and press pads while you listen. SURPRISE ME is another one, KEEP IT is for when you like it.")
                } else if b.song.blocks.is_empty() && b.held.is_none() {
                    say(1, "Press SURPRISE ME and you hear a whole song. Or press a pad, and drag the ones you like down.")
                } else if b.song.blocks.is_empty() {
                    say(2, "Like it? Drag that pad down onto a line. Or press SURPRISE ME to get a whole song.")
                } else {
                    say(2, "PLAY to hear it. Drag blocks to move them, and drag their right edge to make them longer.")
                }
            }
            Page::Guide => self.guide_next(),
            Page::Apart => self.apart_next(),
            Page::Tracks => self.tracks_next(),
            Page::Mixer => self.mixer_next(),
            Page::Players => self.cast_next(),
            Page::Pedals => self.stomp_next(),
            Page::Songbook => self.chart_next(),
            Page::Band => self.band_next(),
            Page::Like => self.like_next(),
            Page::Records => self.records_next(),
            Page::Levels => self.levels_next(),
            Page::Booth => self.booth_next(),
            Page::Plugins => self.plug_next(),
            Page::Make if !self.by_suno() => self.write_next(),
            Page::Make | Page::Change | Page::Voice => {
                if self.page == Page::Voice && empty(0) {
                    return say(1, "Press REC MIC and sing or talk for half a minute. Or go straight to 3: Suno's page can record you too.");
                }
                match self.recipe() {
                    Some(Err((n, need))) => (n, need),
                    _ if self.armed => say(3, "Unlocked for one go. Press the second key to send it, or the first to lock it again."),
                    _ if self.page == Page::Voice => {
                        say(2, "Turn the knobs and press APPLY. Each time it starts from the sound as it was. Then go on to 3.")
                    }
                    _ if self.busy() => {
                        (if self.page == Page::Make { 4 } else { 1 }, "Suno is making it. In a minute or two it is at the top of the list.".into())
                    }
                    _ => say(3, "Look at what will be sent and what it costs. Then press UNLOCK, and the key after it."),
                }
            }
            Page::Songs => match self.picked() {
                _ if self.listing.is_some() => say(1, "Press a song, and it plays. LIST takes you back to where you were."),
                None => say(1, "Pick a song in the list."),
                Some(s) => (2, format!("\"{}\": what do you want to do with it?", s.title)),
            },
            Page::Cut => {
                if empty(0) {
                    say(1, "Double-click a sound in the list, drop a file here, or take one of your songs from MY SONGS.")
                } else if self.decks[0].selection().is_empty() {
                    say(2, "Press PLAY. Press CUT STARTS and CUT ENDS around a bit you like, or drag across the graph.")
                } else if empty(1) {
                    say(2, "HEAR CUT to check it. Then ADD TO MIX to put it in your mix, or KEEP CUT to save it for later.")
                } else {
                    say(3, "PLAY your mix. Click in its graph to choose where the next cut goes. SAVE AS when you like it.")
                }
            }
            Page::Notes => match &self.ear {
                _ if empty(0) => say(1, "Double-click a song in the list, drop a file here, or take one of your songs from MY SONGS."),
                Some(w) => (3, format!("{}. You can go to another page meanwhile.", w.step)),
                None if self.has_notes() => say(4, "The notes are in the list on the left. Pick one marked TAB or NOTE and press OPEN."),
                None => say(3, "Press A WHOLE SONG or ONE INSTRUMENT. To do only a bit of it, mark that bit first."),
            },
        }
    }

    /// The list shows the scores of the song on deck A.
    fn has_notes(&self) -> bool {
        let name = std::path::Path::new(&self.decks[0].name);
        let stem =
            if decks_core::files::kind(name).is_some() { name.file_stem().unwrap_or_default().to_string_lossy() } else { name.to_string_lossy() };
        let ours = self.files.dir.file_name().is_some_and(|d| d.to_string_lossy().starts_with(&decks_core::files::safe_name(&stem)));
        ours && self.files.all.iter().any(|f| f.kind == decks_core::files::Kind::Score)
    }

    /// Take the picked song to another page.
    pub fn take(&mut self, page: Page) {
        match page {
            Page::Change => {}
            Page::Build => self.want(crate::suno::To::Pads, false),
            _ => self.act(Act::SongDeck(0)),
        }
        self.turn(page);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use decks_core::{board, library::Song, patch::Tool};

    fn app(page: Page) -> App {
        let mut a = App::new("/nonexistent".into(), std::sync::Arc::new(|_| {}));
        a.library = Default::default();
        let song = |id: &str| Song { id: id.into(), title: id.to_uppercase(), duration: 61.7, ..Default::default() };
        a.library.merge(vec![song("one"), song("two")]);
        a.wire = Wire::On;
        a.config.maker = crate::maker::SUNO;
        let props = json!({ "properties": { "idempotency_key": { "type": "string" } } });
        a.tools = board::TOOLS
            .iter()
            .map(|t| Tool { name: t.0.into(), title: String::new(), about: String::new(), schema: props.clone(), read_only: false })
            .collect();
        a.turn(page);
        a
    }

    fn sent(a: &App) -> (String, Value) {
        let (i, args) = a.recipe().unwrap().unwrap();
        (a.tools[i].name.clone(), args.into())
    }

    #[test]
    fn a_new_song_asks_for_what_is_missing_and_never_mixes_sunos_two_ways() {
        let mut a = app(Page::Make);
        assert_eq!(a.recipe().unwrap().unwrap_err().0, 1);
        a.style.set("slow blues");
        // Suno refuses a description together with a style, words or a title of one's own.
        assert_eq!(sent(&a), ("audio-create".into(), json!({ "description": "@style", "idempotency_key": "@new-key" })));
        a.sing = Sing::Mine;
        assert_eq!(a.recipe().unwrap().unwrap_err().0, 2);
        a.script.set("la la");
        a.title.set("La");
        assert_eq!(sent(&a).1, json!({ "style": "@style", "lyrics": "@script", "title": "@title", "idempotency_key": "@new-key" }));
        a.sing = Sing::Nobody;
        assert!(sent(&a).1.get("lyrics").is_none() && sent(&a).1["instrumental"] == true);
    }

    #[test]
    fn a_song_is_changed_in_plain_words() {
        let mut a = app(Page::Change);
        assert_eq!(a.recipe().unwrap().unwrap_err().0, 1);
        a.song = Some("one".into());
        assert_eq!(a.recipe().unwrap().unwrap_err().0, 2);
        a.wish.set("slower");
        assert_eq!(sent(&a).1["reference_audio_ids"], json!(["one"]));
        a.change = Change::Longer;
        assert_eq!(sent(&a).1["continue_at"], 61);
        a.change = Change::Mix;
        assert_eq!(a.recipe().unwrap().unwrap_err().0, 1);
        a.other = Some("two".into());
        assert_eq!(sent(&a).1["additional_audio_id"], "two");
    }

    #[test]
    fn turning_the_page_or_changing_a_word_puts_the_safety_back_on() {
        let mut a = app(Page::Make);
        a.act(Act::Arm);
        assert!(!a.armed, "nothing to send yet");
        a.style.set("slow blues");
        a.act(Act::Arm);
        assert!(a.armed && a.patch.text.contains("description = @style"), "{}", a.patch.text);
        a.act(Act::Page(Page::Change));
        assert!(!a.armed);
        a.act(Act::Page(Page::Make));
        a.act(Act::Arm);
        a.act(Act::Sing(2));
        assert!(!a.armed);
    }
}
