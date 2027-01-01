//! One plain sentence for every control: where it works, what it costs, what it does.
//! Shown while the mouse is over it, before anything is pressed.

use crate::app::{Act, App, Field, KNOBS, Op, PLACES};
use crate::bench::Make;
use crate::guide::Guide;
use crate::pages::{CARDS, CHANGES, Page, STAGES};
use decks_core::files::Kind;
use decks_core::price::{self, Kind as Cost};
use decks_core::words::{QUESTIONS, SHAPES};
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
        Act::Page(p) => here(match p {
            Page::Start => "Back to the first page, with all the jobs on it.",
            Page::Claude => STAGES[6].2,
            Page::Notepad => STAGES[7].2,
            Page::Sounds => STAGES[8].2,
            Page::Band => STAGES[9].2,
            Page::Whole => "The decks and all of Suno's own tools at once. Pads and blocks are on BUILD A SONG.",
            p => CARDS.iter().find(|c| c.0 == p)?.1,
        }),
        Act::Step(i) => here(STAGES[i].2),
        Act::Talk(t) => here(crate::talk::about(app, t)),
        Act::Cast(a) => here(crate::casting::about(app, a)),
        Act::Take(Page::Change) => here("Takes this song to the page where you say what should be different."),
        Act::Take(Page::Cut) => here("Puts this song on deck A, ready for cutting."),
        Act::Cue(_) => here("Puts this direction in the words, on a line of its own. It isn't sung: it says how the next lines should sound."),
        Act::Guide(g) => here(match g {
            Guide::Step(_) => "Goes straight to this question. You can do them in any order, and leave any of them out.".into(),
            Guide::Back => "Back one question. Nothing is lost.".into(),
            Guide::Next => "On to the next question. It's fine to leave this one empty: Suno decides what you don't say.".into(),
            Guide::What(i) => {
                let q = &QUESTIONS[app.walk.step.min(5)];
                let (w, about) = q.what.get(i).copied().unwrap_or(("", ""));
                if about.is_empty() {
                    format!("Adds \"{w}\" to the sound box. Press it again to take it out.")
                } else {
                    format!("\"{w}\": {about}. Goes in the sound box. Press it again to take it out.")
                }
            }
            Guide::How(_) => {
                "Goes in front of the word you pressed last. Press it again to take it off. For an earlier one, press its layer on the right first."
                    .into()
            }
            Guide::More => "Shows the next page of them. What you have picked stays picked.".into(),
            Guide::Any => "Adds one by luck. Press it as often as you like. The X on the right takes one away.".into(),
            Guide::Layer(_) => {
                "Press to change this layer. The words for it come up on the left. Roll the wheel when there are more than fit.".into()
            }
            Guide::Off(_) => "Takes this layer away.".into(),
            Guide::Avoid(_) => "Tells Suno to leave this out. Press again to allow it.".into(),
            Guide::Hear => {
                "Plays one of your own songs that has this word in its style, so you hear what it can do. Each press plays another. Uses no download."
                    .into()
            }
            Guide::Shape(i) => format!("Puts these parts in the words box: {}. Words you wrote already are kept.", SHAPES[i].2.replace('|', ", ")),
            Guide::Part(_) => "Pick this part of the song, to give it directions or write its words.".into(),
            Guide::Sung(_) | Guide::Band(_) => "Goes behind the name of the part, inside its brackets. Suno follows it often, not always.".into(),
            Guide::Sound(_) => "Puts this on a line of its own in the part, in brackets. It isn't sung. Suno follows it often, not always.".into(),
            Guide::Sing(0) => "Suno makes up words that fit. Your shape and directions go with it.".into(),
            Guide::Sing(1) => "Suno sings what you write.".into(),
            Guide::Sing(_) => "Only instruments.".into(),
            Guide::Fix(..) => "Suno gets this spelling, so it sings the right sound. Your own words don't change.".into(),
            Guide::FixOff(_) => "Suno gets the word as you wrote it.".into(),
            Guide::Blank if app.can_unblank() => "Brings back everything as it was before START BLANK.".into(),
            Guide::Blank => "Clears the layers and the words, to begin again. While it is empty, the same key brings them back.".into(),
            Guide::Claude => "Copies a request to paste to Claude. With the plugin it can write the words straight into this song.".into(),
        }),
        Act::Take(Page::Build) => here("Finds this song's beat, cuts it into pieces of two bars and puts up to 8 of them on pads."),
        Act::Pad(i) => match app.bench.song.pad(i) {
            Some(_) => here("Press to hear it, press again to stop. Drag it down to put it in the song. The letter on it works too."),
            None => here("An empty pad. Press it to put a sound on it. CHOP A SONG fills several at once."),
        },
        Act::Apart(a) => here(crate::apart::about(app, a)),
        Act::Tracks(a) => here(crate::tracks::about(app, a)),
        Act::Hush => here("Stops whatever is heard, from any page. It goes on from the same place next time."),
        Act::Stomp(a) => here(crate::stomp::about(app, a)),
        Act::Stage => here(
            "Where the player stands. Drag down to bring them to the front, up to send them to the back of the room, sideways for left and right. Click another to pick them. Double-click puts one back.",
        ),
        Act::Speed(d) => here(format!(
            "How fast {} plays. Drag, or use the mouse wheel for single steps. Double-click for its own speed. What you cut, keep or save is at this speed.",
            if d == crate::pace::PATTERN { "this pattern" } else { ["deck A", "deck B"][d] }
        )),
        Act::SpeedStep(_, up) => here(if up { "One hundredth faster." } else { "One hundredth slower." }),
        Act::Tape(_) => {
            here("Lit: only the speed changes, never the pitch. Off: slower is also lower and faster is higher, as on a tape or a record.")
        }
        Act::Strip => here("The whole song. The marks are where the picked pattern was heard. Click anywhere to play the song from there."),
        Act::Grid => here(
            "Each square is a step, each row a drum or a note. Click one for a note, again for louder, softer, and gone. A rudiment shows every stroke with its hand, as high as it is hard. The bright line is where it is playing.",
        ),
        Act::Lane(_) => here("Turns this line off or on, to hear the song without it."),
        Act::Row(_) => {
            here("Drag a block to move it, or its right edge for longer or shorter. SHIFT gives finer steps. Double-click adds the last pad.")
        }
        Act::Ruler => here("Click to go to this place in the song, or on a part to change it with the keys above. The numbers count bars."),
        Act::Make(m) => here(match m {
            Make::Play => "Plays the song from the line, or pauses it. You can go on changing it while it plays. The space bar does the same.",
            Make::Start => "Plays the song from the beginning.",
            Make::Surprise => {
                "Lays out a whole song from your pads and plays it. It takes the place of the song below. Each press gives another one. UNDO brings back the last."
            }
            Make::Music(_) => {
                "What the first eight pads play. The beats, speeds and chords come from what real songs of each kind do. Drums from your own packs are used if there are any."
            }
            Make::Sort(_) => {
                "Which one of that kind. HIP HOP has boom bap, G-funk, trap, drill and many more. Every one has its own drums, bass, speed and players."
            }
            Make::Weird(_) => {
                "From how people really play it, to odd beats, wrong instruments and things that fall over. Your song stays, only its sounds change."
            }
            Make::Style(_) => {
                "How the bass, chords and lead are played: how notes flow into each other, swing, slide, shake and ring. The notes stay the same. STRAIGHT is a machine."
            }
            Make::Effects(_) => {
                "What the drums, bass, chords and lead go through: pedals, amplifier, echo, room. AS THE MUSIC gives each what it usually has in that kind of music. DRY is the bare recording."
            }
            Make::Mood(_) => {
                "How it should feel. The drums, the bass, the tune, the speed and the key are picked to suit it. A FEELING picked in STEP BY STEP sets this too."
            }
            Make::Mine => {
                "FREE SOUNDS: packs whose licence is known. MY SAMPLES: out of your own songs first. ALL SOUNDS: private packs too, only for songs you keep to yourself."
            }
            Make::Add => "Puts the pad you pressed last into the song at the line. ENTER does the same.",
            Make::Copy => "Puts another one of the picked block right after it, in the place of what is there. CTRL+D does the same.",
            Make::Remove => "Takes the picked block out of the song. DELETE does the same.",
            Make::Undo => "Takes back the last change to the song. CTRL+Z does the same.",
            Make::Slower | Make::Faster => {
                "The speed of the song. Beats and loops follow it and keep their pitch. A sound that isn't a whole number of beats stays as it is."
            }
            Make::Name(_) => {
                "What this part is called. The keys in this row change the part with the bright name: the one the line is in, or the one you changed last. Click on a part to go there."
            }
            Make::Meter(_) => {
                "The time signature of this part: how many beats there are in a bar. 3/4 is a waltz, 6/8 and 12/8 roll along in threes, 5/4 and 7/8 limp. The band plays it again that way. The part keeps its number of bars, and all after it moves along. While it plays you hear it in a moment."
            }
            Make::Pace(_) => {
                "How fast this part goes, in beats a minute. The rest of the song stays as it is. SLOWER and FASTER above change all of it."
            }
            Make::PaceEnd(_) => {
                "Gets faster or slower on the way, bit by bit, until it has this speed where the part ends. STAYS: it doesn't change."
            }
            Make::Loud(_) => {
                "How loud this part is played, from a WHISPER to VERY LOUD, with its sign in written music. The players do it with their hands, so soft is also darker and loud is also brighter."
            }
            Make::LoudEnd(_) => "Gets louder or softer on the way, bit by bit, until it is this loud where the part ends. STAYS: it doesn't change.",
            Make::Touch(_) => {
                "STACCATO: short notes with air between them. LEGATO: every note held until the next, and grown out of it. ACCENTED: hit hard where the foot taps. The drums only follow ACCENTED."
            }
            Make::NewPart => "A new part begins at the bar nearest to the line. Then it can have its own time, speed, loudness and touch.",
            Make::JoinPart => "Takes this border away: the part goes on just like the one before it. The blocks stay.",
            Make::Count => "Lit: a bar of clicks before the song plays, in the time and at the speed of the part it begins in.",
            Make::Hand(_) => {
                "What the strings are struck with. FINGERS, PICK and SLAP pick a bass that somebody recorded that way. PALM MUTED is for the guitars too. WHAT SUITS leaves it to the kind of music."
            }
            Make::Again => "Takes every block away. The pads stay, and UNDO brings the song back.",
            Make::ToTracks => {
                "Opens the song on ALL TRACKS, each player on a track of their own: to set how loud each one is, and to sing or play over it. Press it again after a change here, and what you did there stays."
            }
            Make::ToDeck => "Puts the finished song on deck B, for cutting, fading or sending to Suno.",
            Make::Save => "Asks for a name and place. End the name in .wav, .mp3 or .flac. CTRL+S does the same.",
            Make::Keep => "Puts the song in your player as it sounds now, and saves it in the project. You can go on changing this one.",
            Make::More => {
                "Shows the rest of the keys and dials, here and on ALL TRACKS: speed and loudness by part, how it is played, effects, saving under a name. Again to put them away."
            }
            Make::Chop => "Pick a song. Its beat is found, and up to 8 pieces of two bars go on your pads. The song itself stays as it is.",
            Make::Sound => {
                "Pick a sound and put it on a pad. If it is nearly a whole number of beats, it is fitted to them. Dropping a file here does the same."
            }
            Make::Empty => "Takes the sound off the pad you pressed last, and its blocks out of the song. The file stays.",
        }),
        Act::Take(_) => here("Puts this song on deck A, ready to be written down as notes."),
        Act::Sing(3) => here(
            "Put ideas on a stack, as many as you like, and Claude writes the words from them. You can change every line. It needs the internet.",
        ),
        Act::Sing(1) if !app.by_suno() => here("Your words decide the parts of the song: a verse, a chorus, a bridge. You sing them yourself."),
        Act::Sing(0) => here("You only say what the song should sound like and be about. Suno makes up the words and the title."),
        Act::Sing(1) => here("Suno sings what you write in the box."),
        Act::Sing(_) => here("Only instruments."),
        Act::Change(i) => here(CHANGES[i].2),
        Act::SignIn => online("FREE", "Opens Suno's own sign-in page in your browser. The deck never sees your password."),
        Act::Balance => online("FREE", "Reads your balance from Suno again."),
        Act::Focus(f) => here(match f {
            Field::Title => "The song's title. Goes to Suno only when you SEND something that uses it.",
            Field::Script => "The words. Everything typed here stays here until you SEND.",
            Field::Idea => {
                "One idea at a time: a line, a feeling, a memory, something somebody said. ENTER puts it on the stack. Claude writes from all of them."
            }
            Field::Style => "Describe the song you want Suno to make, in any words you like. They go with the keys you picked.",
            Field::Wish => "What should be different, in your own words. For example: slower, with a cello, and let a woman sing it.",
            Field::Part => "The words of this one part. They go in the words box with the rest.",
            Field::Own => "Any word you like. Press ENTER to use it. Suno has no fixed list.",
            Field::Note => "Your own notes. They stay on this computer, and nobody gets them unless you copy or add them somewhere.",
            Field::NoteName => "What the tab is called. Without a name it is called what it begins with.",
            Field::Say => "What is wrong with this player, in your own words. It is kept with the version.",
            Field::Music => "Finds songs in your own collection: artist, title, album, year or kind of music.",
            Field::Thought => {
                "Rain on a tin roof, a siren far away, a huge crowd going mad: anything you like. Press ENTER, and it is behind your voice."
            }
            Field::Sounds => "Looks through every drawer at once, by name, pack or kind. Favourites come first.",
            Field::Charts => "Finds songs by any words of their title.",
            Field::Plugins => "Finds plugins by name, maker or what they do. It looks through all of them.",
            Field::Search => "Finds songs in the list by title, style or model as you type.",
            Field::Patch => {
                "The settings of the picked Suno tool. @script, @style, @title and @song stand for what is on the desk. Lines starting with # are off."
            }
        }),
        Act::Section(i) => here(format!("Puts a [{}] mark into the script where the cursor is.", board::SECTIONS[i])),
        Act::Tag(b, i) => here(format!(
            "A shortcut: adds or removes the word \"{}\" in what Suno is told. It isn't a Suno setting. A feeling also sets the MOOD in BUILD A SONG, as long as no song is laid out there.",
            board::BANKS[b].words[i]
        )),
        Act::Wave(d) => here(format!(
            "Deck {}. Click to move the line and play from there. Drag to mark a cut. Left and right move two seconds. You can also drop a sound file here.",
            ab(d)
        )),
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
            Op::Play => format!(
                "Plays deck {} from the line, and pauses there on a second press. Space does the same. Click the graph to move the line.",
                ab(d)
            ),
            Op::ToPad => "Puts a copy of the marked cut on a pad, to build a song with. It is kept in samples as well.".into(),
            Op::PlayCut => "Plays only the marked cut, to hear if it starts and ends well. Key P.".into(),
            Op::In => "Marks where the cut starts: here, at the line. Works while it plays. Key I.".into(),
            Op::Out => "Marks where the cut ends: here, at the line. Works while it plays. Key O.".into(),
            Op::Keep => "Copies the marked cut into the project's samples folder. The sound on the deck stays whole. Key K.".into(),
            Op::Lay => format!("Puts deck {}'s cut, or all of it, over this deck at the line, so both play together.", ab(1 - d)),
            Op::Save => {
                format!("Saves deck {}: a window asks for the name and the place. End the name in .wav, .mp3 or .flac. Ctrl+S does the same.", ab(d))
            }
            Op::Undo => "Takes back the last change to this deck.".into(),
            Op::All => "Marks the whole sound as the cut. Press again to clear the mark.".into(),
            Op::Eject => "Empties this deck. UNDO brings it back.".into(),
            Op::Trim => "Drops everything but the cut from this deck. The file it came from is never changed.".into(),
            Op::Cut => "Removes the cut from this deck and joins the ends without a click.".into(),
            Op::Splice => format!("Puts deck {}'s cut, or all of it, into this one at its white line. What comes after moves along.", ab(1 - d)),
            Op::FadeIn => "Fades in over the marked cut. With nothing marked: over all of it, from beginning to end.".into(),
            Op::FadeOut => "Fades out over the marked cut. With nothing marked: over all of it, from beginning to end.".into(),
            Op::Level => "Makes the marked cut, or all of it, as loud as it can be: its loudest point comes just under full.".into(),
            Op::Reverse => "Turns the marked cut, or all of it, backwards.".into(),
            Op::Voice => format!(
                "Puts deck {}'s marked cut, or all of it, through the knobs above. Press again after turning one: it starts from the sound as it was before.",
                ab(d)
            ),
        }),
        Act::Knob(i) => here(format!(
            "{} Heard after APPLY.",
            match KNOBS[i].name {
                "LOW CUT" => "Removes rumble below this pitch. Drag up or down; double-click for off.",
                "GATE" => "Closes the gaps between phrases, so room noise goes. Drag up or down.",
                "WARMTH" => "More or less body, around 220 Hz.",
                "PRESENCE" => "More or less bite and clearness, around 3.5 kHz.",
                "SQUEEZE" => "Evens out loud and quiet.",
                "PITCH" => "Moves the voice up or down in semitones. The length stays the same.",
                _ => "Louder or quieter.",
            }
        )),
        Act::Rest => here("Puts every knob back to doing nothing. The sound on the decks stays as it is: UNDO there takes the rack off."),
        Act::Mic => here("Which input is recorded, here and on every other page. Press for the next one."),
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
                    "HERE" | "FREE" if app.listing.is_some() => ("FREE", "Press it to play it."),
                    "HERE" => ("FREE", "Its sound is on this computer. Double-click to play."),
                    "FREE" => ("FREE", "You have downloaded it before, so playing it here is free. Double-click to play."),
                    _ => ("FREE TO PICK", "Not downloaded: hear it free with OPEN ON SUNO, or unlock it with DOWNLOAD."),
                };
                online(price, format!("\"{}\". {how}", s.title))
            }
            None => return None,
        },
        Act::List => here(if app.listing.is_some() {
            "Back to the page you came from. F5 does the same."
        } else {
            "Choose what plays: all your songs, and one press plays one. LIST again takes you back here. F5 does the same."
        }),
        Act::Go => match app.shown() {
            Some(o) => here(format!("{}: plays it, or stops it there. The space bar does the same.", o.title)),
            None => here("Plays the song in the player, or pauses it. The space bar does the same."),
        },
        Act::Halt => here("Stops, and goes back to the start."),
        Act::Choose(false) => here("PLAY is for what you are making on this page."),
        Act::Choose(true) => here("PLAY is for your songs. PREV, NEXT and LIST choose which."),
        Act::SongPlay => match song.map(|s| hear(app, s)) {
            Some("1 DL") => online(
                "FREE",
                format!("{name} isn't downloaded and Suno gives no sound for it here, so this only says so. OPEN ON SUNO plays it free."),
            ),
            _ => online("FREE", format!("Plays {name} here. Space does the same after you pick a song.")),
        },
        Act::SongStop => here("Stops and goes back to the start."),
        Act::Hop(back) => here(if back {
            "Plays the song you heard before this one. Again for the one before that."
        } else {
            "Plays what comes next. After PREV it goes back the way you came."
        }),
        Act::SongStep(back) => here(if back { "The song above in the list." } else { "The song below in the list." }),
        Act::Seek => here("Click anywhere to jump there."),
        Act::Loud(up) => here(if up {
            "Everything you hear from the desk, louder. What you save or record stays as it is."
        } else {
            "Everything you hear from the desk, quieter. What you save or record stays as it is."
        }),
        Act::Plug(a) => here(crate::plug::about(app, a)),
        Act::Booth(a) => here(crate::booth::about(app, a)),
        Act::Mixer(a) => here(crate::mixer::about(app, a)),
        Act::Show => here(crate::tour::about(app.page)),
        Act::Note(a) => here(crate::notepad::about(app, a)),
        Act::Rolo(a) => here(crate::rolo::about(app, a)),
        Act::Jam(a) => here(crate::jam::about(app, a)),
        Act::Like(a) => here(crate::like::about(app, a)),
        Act::Levels(a) => here(crate::levels::about(app, a)),
        Act::Record(a) => here(crate::records::about(app, a)),
        Act::Write(a @ crate::maker::Wr::Words) => online("YOUR CLAUDE PLAN", crate::maker::about(app, a)),
        Act::Write(a @ crate::maker::Wr::Make) if app.config.maker == crate::maker::CLAUDE => online("YOUR CLAUDE PLAN", crate::maker::about(app, a)),
        Act::Write(a) => here(crate::maker::about(app, a)),
        Act::Chart(a) => here(crate::charts::about(app, a)),
        Act::Valves => here(crate::plug::valves(app)),
        Act::Later => here(
            "A new version is installed, and the desk goes on as it is. Close it and open it again when it suits you. Press this to put the notice away.",
        ),
        Act::SongWide => here(format!(
            "Makes a stereo version of {name} and saves it as a new file, which goes in the player. The low end stays in the middle. A song that is stereo already gets a little wider. The one you have stays as it is."
        )),
        Act::Speakers => here(app.speakers.0.map_or_else(String::new, |s| {
            let why = if s.uneven() { "so you hear only a part of every song" } else { "which is past full, so loud parts get cut off" };
            format!("This computer has its left speaker at {}% and the right one at {}%, {why}. This sets both to {}%.", s.left, s.right, s.even())
        })),
        Act::SongOff => here(format!("Takes {name} off the list of what plays next. The file itself stays.")),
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
        Act::File(i) => {
            let f = app.files.all.get(i)?;
            here(match f.kind {
                Kind::Folder => format!("Opens the folder {}.", f.name),
                Kind::Sound => format!("{}. Double-click to put it on deck A.", f.name),
                Kind::Score => format!("{}. Double-click to open it in a music program.", f.name),
            })
        }
        Act::Place(i) => here(match PLACES[i] {
            "UP" => "The folder above this one.",
            "PROJECT" => "This project's own folder.",
            "SAMPLES" => "The cuts you kept.",
            "PARTS" => {
                "Songs split into parts, with their scores: Guitar Pro for TuxGuitar, MusicXML for notation, MIDI and WAV for mixing programs."
            }
            "TAKES" => "Recordings and saved edits.",
            _ => "Your home folder.",
        }),
        Act::FileOpen => here("Opens the picked file: a sound on deck A, tab in TuxGuitar, notation in MuseScore, anything else in its own program."),
        Act::FileDeck(d) => here(format!("Puts the picked sound on deck {}. The file itself is never changed.", ab(d))),
        Act::Score(true) => here(if app.ear_asked {
            "Press again to fetch the splitter, 136 MB, once, and begin. It comes from huggingface.co, and nothing of yours is sent.".to_string()
        } else {
            format!(
                "Splits deck {} into voice, guitar, bass, piano, drums and the rest, and writes the notes of each. On this computer, up to four times as long as the music lasts. Suno asks 10 to 50 credits for parts and 10 for notes.",
                ab(app.on())
            )
        }),
        Act::Score(false) => here(format!(
            "Writes the notes of deck {} as one instrument. For a part already split, or one guitar. Seconds, not minutes.",
            ab(app.on())
        )),
        Act::ScoreStop => here("Stops listening. What was split so far is thrown away the next time."),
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
                let go = if p.kind == Cost::Free || app.armed { "Sends this to Suno now." } else { "Unlock it first." };
                online(&p.tag, format!("{go} {}", p.why))
            }
            None => online("NOTHING YET", "Pick something on the Suno board first."),
        },
    })
}
