//! SHOW ME: a pointer that goes over the desk, presses things and says what they do. It has a desk of its own
//! with a made-up song on it, so nothing of the person's is touched, sent or saved, and the real desk goes on.

use crate::apart::Apart;
use crate::app::{Act, App, Field, Op};
use crate::bench::Make;
use crate::booth::Bo;
use crate::casting::Cast;
use crate::charts::Std;
use crate::desk::{Desk, Widget};
use crate::explain::explain;
use crate::guide::Guide;
use crate::jam::Ja;
use crate::levels::Lv;
use crate::like::Li;
use crate::mixer::Mx;
use crate::notepad::Np;
use crate::pages::{PAGES, Page};
use crate::paint::{Face, Fonts, Painter, Rect, blend, ink};
use crate::plug::Plug;
use crate::records::Re;
use crate::rolo::Ro;
use crate::stomp::{Hear, Stomp};
use crate::talk::Talk;
use crate::tracks::Tk;
use decks_core::moves::MOVES;
use std::sync::Arc;
use std::time::{Duration, Instant};

type Run = fn(&mut App);
type Line = (Act, &'static str, Option<Run>);

/// The pointer is there, the key goes down, and it comes up again: in seconds from the beginning of a step.
const THERE: f32 = 0.9;
const DOWN: f32 = 1.15;
const UP: f32 = 1.45;

fn fx(a: &mut App, name: &str) {
    if let Some(i) = MOVES.iter().position(|m| m.name == name).filter(|_| !a.moves().has(name)) {
        a.mixer(Mx::Move(i));
    }
}

/// The main things of each page, in the order one works.
pub static CHAPTERS: &[(Page, &[Line])] = &[
    (
        Page::Start,
        &[
            (
                Act::Step(0),
                "Hello. I'll show you around on a made-up song, so nothing of yours is touched. PAUSE stops me, NEXT goes on, STOP ends it.",
                None,
            ),
            (Act::Step(1), "The work goes from left to right. First you get a song: one you have, one that Suno makes, or one you build.", None),
            (Act::Step(2), "Then you can take it apart: who plays what, and every note of it.", None),
            (Act::Step(3), "Here you come in: your voice, and who plays the instruments.", None),
            (Act::Step(4), "And here it is mixed and finished. You can begin at any of the four.", None),
            (Act::Go, "The player is at the bottom of every page. It plays what you are making there, or your songs. Its name is beside it.", None),
            (Act::Loud(true), "This makes everything louder for you. It never changes what you save.", None),
            (Act::Step(7), "Got an idea? NOTEPAD, or F3 on any page. Write it down and press F3 again.", None),
            (
                Act::Step(6),
                "And here is Claude. Say what you want in your own words, and it works on this desk with you. F2 goes there and back.",
                None,
            ),
        ],
    ),
    (
        Page::Songs,
        &[
            (Act::Focus(Field::Search), "MY SONGS: everything from your Suno account. Type here to find one.", None),
            (Act::Song(1), "Click a song to pick it. Double-click plays it. The word in front says whether that is free.", None),
            (Act::Take(Page::Cut), "Then say where to take it. This one is for cutting pieces out.", None),
            (Act::Take(Page::Build), "This one finds its beat and chops it into pieces for the pads.", None),
        ],
    ),
    (
        Page::Guide,
        &[
            (
                Act::Guide(Guide::What(5)),
                "STEP BY STEP asks one easy question at a time. Which kind of music? Press a word, or as many as you like.",
                Some(|a| a.guide(Guide::What(5))),
            ),
            (Act::Guide(Guide::Hear), "Not sure what a word does? This plays one of your own songs that has it.", None),
            (Act::Guide(Guide::Next), "Then the next question. You can leave any of them out. At the end you have a song.", None),
        ],
    ),
    (
        Page::Make,
        &[
            (
                Act::Write(crate::maker::Wr::Who(0)),
                "Who makes the song? This computer needs no internet. Claude composes. Suno sings.",
                Some(|a| a.act(Act::Write(crate::maker::Wr::Who(0)))),
            ),
            (Act::Tag(0, 11), "MAKE A SONG is the quick way. Press words for the sound..", Some(|a| a.act(Act::Tag(0, 11)))),
            (Act::Focus(Field::Style), "..or write it in your own words.", None),
            (Act::Sing(1), "Write words if you like. They decide the parts of the song.", None),
            (Act::Focus(Field::Script), "Yours go in here. Words in square brackets, like [Verse], are the parts of the song.", None),
            (Act::Write(crate::maker::Wr::Wild), "Drag this: calm is what you know, wild is what nobody expects.", None),
            (Act::Write(crate::maker::Wr::Make), "And this makes it, and plays it. Press it again for another one.", None),
        ],
    ),
    (
        Page::Build,
        &[
            (Act::Pad(0), "BUILD A SONG: every pad is a sound. Press one to hear it.", None),
            (Act::Make(Make::Surprise), "The easiest start: this lays out a whole song for you. Don't like it? Press it again.", None),
            (Act::Row(0), "The song. Each block is a sound. Drag it to move it, and drag its right edge to make it longer.", None),
            (Act::Make(Make::Music(true)), "Which kind of music the band plays. Below it: how it feels, and how it is played.", None),
            (Act::Make(Make::Chop), "This turns a song you have into pads of your own.", None),
            (Act::Make(Make::Play), "Play it, and go on changing it while you listen.", None),
            (Act::Make(Make::Keep), "When you like it, this puts it in your player.", None),
            (Act::Make(Make::More), "There is more behind this: parts, loudness, effects, and every player on a track of its own.", None),
        ],
    ),
    (
        Page::Apart,
        &[
            (Act::Apart(Apart::Row(0)), "TAKE APART splits a song into its instruments. Pick one here..", None),
            (Act::Apart(Apart::Take), "..and press this. It takes a few minutes, and you can go on working.", None),
            (Act::Apart(Apart::Who(0)), "Then you see every instrument, and what it plays right now.", None),
            (Act::Apart(Apart::Swap(0)), "SWAP gives its part to somebody else, while the song plays on.", None),
            (Act::Apart(Apart::Song), "This plays the whole song, with everything you changed in it.", None),
            (Act::Apart(Apart::Table), "And this opens the song on ALL TRACKS.", None),
        ],
    ),
    (
        Page::Tracks,
        &[
            (Act::Tracks(Tk::Clip(0)), "ALL TRACKS: your song, one instrument to a line. Pick sounds in this list to put with it.", None),
            (Act::Tracks(Tk::Add(true)), "This gives each of them a track of its own.", None),
            (Act::Tracks(Tk::Quiet(0)), "MUTE silences a track. Mute the singer, and it's karaoke.", Some(|a| a.tracks.table.tracks[0].quiet = true)),
            (Act::Tracks(Tk::Level(1)), "How loud a track is. Drag it.", Some(|a| a.set_level(1, 0.5))),
            (Act::Tracks(Tk::Rec), "RECORD OVER IT: the song plays and you sing or rap. Every try is kept as a new take. Wear headphones.", None),
            (Act::Tracks(Tk::Undo), "Something went wrong? UNDO, on this page and on most of the others.", None),
            (Act::Mixer(Mx::Keep), "Puts what you hear in your player, as one song.", None),
        ],
    ),
    (
        Page::Notes,
        &[
            (Act::File(5), "GET THE NOTES writes down what is played. Pick a song in the list..", None),
            (Act::FileDeck(0), "..and put it on the deck.", None),
            (Act::Score(true), "Then this writes guitar tab, sheet music and MIDI for every instrument. It is a good draft, not perfect.", None),
        ],
    ),
    (
        Page::Songbook,
        &[
            (Act::Focus(Field::Charts), "SONGBOOK: thousands of songs as chords or guitar tab. Type an artist or a title.", None),
            (Act::Chart(Std::Row(0)), "Everyone who has songs here. Press a name, then a song, and its bars are in the middle.", None),
            (Act::Chart(Std::Key(true)), "Too low for your voice? This puts it higher, band and all.", None),
            (Act::Chart(Std::Feel(4)), "And this is how the band plays it. CALM is strings and a harp, without drums.", None),
            (Act::Chart(Std::Play), "The band plays within a moment. A line goes along with it, and everyone who plays has a light.", None),
            (Act::Chart(Std::Bar(2)), "Press any bar to hear it from there.", None),
        ],
    ),
    (
        Page::Booth,
        &[
            (Act::Booth(Bo::Row(0)), "RAP BOOTH: first, a beat. The desk finds its speed by itself.", None),
            (Act::Booth(Bo::Rec), "RECORD: four clicks, and then it's you. Wear headphones. Press it again to stop. Every take is kept.", None),
            (Act::Booth(Bo::Lead(2)), "How your own voice sounds. IN YOUR FACE is loud and close.", None),
            (Act::Booth(Bo::Chorus(0)), "The voices around you are all made out of yours. Switch on as many as you like, also while it plays.", None),
            (Act::Booth(Bo::Group(3)), "And there are more kinds of them: doubles, a crew, a choir, robots.", Some(|a| a.booth.group = 3)),
            (
                Act::Focus(Field::Thought),
                "Now say what you are thinking. Anything. Press ENTER, and it is heard behind your voice.",
                Some(|a| a.booth.thought.set("a thunderstorm far away, slow bells")),
            ),
            (Act::Booth(Bo::Lane(0)), "Every part has its own timeline. Amber is low, blue is high. The bottom one is all of it.", None),
            (
                Act::Booth(Bo::Lyrics),
                "LYRICS: your words, large, with a ball that bounces on the beat. They come from your NOTEPAD or the song.",
                Some(|a| a.booth.flow.on = true),
            ),
            (Act::Booth(Bo::Tap), "TAP IT: rap it in your head and press SPACE on every word. Then the ball goes the way you do.", None),
            (Act::Booth(Bo::Keep), "KEEP IT makes a song of it and puts it in your player.", None),
        ],
    ),
    (
        Page::Voice,
        &[
            (Act::Deck(0, Op::Rec), "MY VOICE: record yourself, singing or talking.", None),
            (Act::Knob(4), "These knobs clean it up. SQUEEZE makes loud and quiet more alike.", None),
            (Act::Deck(0, Op::Voice), "APPLY puts the recording through the knobs. UNDO takes it back.", None),
        ],
    ),
    (
        Page::Players,
        &[
            (Act::Cast(Cast::Who(2)), "PLAYERS: the desk's own musicians. Pick one that you want to judge.", None),
            (Act::Cast(Cast::Hear(0)), "Hear a real one first..", None),
            (Act::Cast(Cast::Hear(1)), "..and then ours, playing the same tune.", None),
            (Act::Cast(Cast::No), "Not good enough? Say why, and send it back. Claude makes a better one.", None),
        ],
    ),
    (
        Page::Pedals,
        &[
            (Act::Stomp(Stomp::From(8)), "PEDALS: first, who goes through them.", None),
            (Act::Stomp(Stomp::Add(20)), "Press a box on the shelf to put it on the board.", None),
            (Act::Stomp(Stomp::Box(0)), "Turn its dials up and down with the mouse, and step on its switch.", None),
            (Act::Stomp(Stomp::Hear(Hear::Without)), "Compare it with the bare sound whenever you like.", None),
            (Act::Stage, "And this is the stage. Drag a player closer, or to the back of the room.", None),
        ],
    ),
    (
        Page::Mixer,
        &[
            (Act::Tracks(Tk::Clip(1)), "MIXER: loops, beats and voices, all on one beat. Pick your sounds here.", None),
            (Act::Tracks(Tk::Add(true)), "Each gets a track. The first one with a beat sets the speed of the song.", None),
            (
                Act::Tracks(Tk::Row(4)),
                "Each has its own timeline. The small marks at the bottom are its beats: green fits the song, red doesn't.",
                None,
            ),
            (
                Act::Mixer(Mx::AlignAll),
                "So press this. All of them go to the same beat, at the same pitch. This is the most important key here.",
                None,
            ),
            (Act::Mixer(Mx::Every(4)), "A short clip can come back by itself, here every 8 bars.", Some(|a| a.mixer(Mx::Every(4)))),
            (Act::Tracks(Tk::Track(3)), "Now pick a track..", Some(|a| (a.tracks.track, a.tracks.piece) = (Some(3), None))),
            (
                Act::Mixer(Mx::Place(0)),
                "..and choose how it comes in. For example, it can open up slowly.",
                Some(|a| {
                    a.mixer(Mx::Place(0));
                    fx(a, "FILTER OPENS");
                }),
            ),
            (
                Act::Mixer(Mx::Place(1)),
                "What happens to it all along. PUMP moves it with the beat, as in a club.",
                Some(|a| {
                    a.mixer(Mx::Place(1));
                    fx(a, "PUMP");
                }),
            ),
            (
                Act::Mixer(Mx::Place(2)),
                "And how it leaves. TAPE STOPS sounds as if somebody pulled the plug.",
                Some(|a| {
                    a.mixer(Mx::Place(2));
                    fx(a, "TAPE STOPS");
                }),
            ),
            (Act::Mixer(Mx::Pan(4)), "Further left, or further right.", Some(|a| a.set_pan(4, 0.8))),
            (Act::Mixer(Mx::Whole), "Down here is everything together, with the bars numbered. Click to jump there.", None),
            (Act::Mixer(Mx::Keep), "KEEP IT, and the mix is a song in your player.", None),
        ],
    ),
    (
        Page::Cut,
        &[
            (Act::Wave(0), "CUT + REMIX: two decks. On the left one, drag over the bit you like.", None),
            (Act::Deck(0, Op::PlayCut), "Hear only that bit.", None),
            (Act::Deck(1, Op::Splice), "Put it into your mix on the other deck. Your file stays as it is.", None),
            (Act::Speed(0), "Slower or faster, with or without the pitch.", None),
        ],
    ),
    (
        Page::Plugins,
        &[
            (Act::Plug(Plug::Row(0)), "PLUGINS: halls, echoes and other machines from all kinds of music programs. Pick one.", None),
            (Act::Plug(Plug::From(2)), "What should go through it? This takes the song in your player.", None),
            (Act::Plug(Plug::Dial(3)), "Turn its dials while it plays.", None),
            (Act::Plug(Plug::With(false)), "Hear it without, to compare.", None),
            (Act::Plug(Plug::Kind(6)), "And these are instruments. They play MIDI files.", None),
        ],
    ),
    (
        Page::Levels,
        &[
            (Act::Levels(Lv::Open), "LEVELS is beside the song, on every page. The same key takes you back.", None),
            (Act::Levels(Lv::Fader(0)), "How loud each side is. Drag it while the song plays.", None),
            (Act::Levels(Lv::Fader(2)), "And how loud each player is: more drums, less guitar.", None),
            (Act::Levels(Lv::Off(6)), "Or silence one.", None),
            (Act::Levels(Lv::Keep), "This saves it as a new song. The one you have stays as it is.", None),
        ],
    ),
    (
        Page::Records,
        &[
            (Act::Focus(Field::Music), "MY RECORDS: everything on your Brennan. Type a name or a song.", None),
            (Act::Record(Re::Artist(0)), "Or press an artist, for all you have of them.", None),
            (Act::Record(Re::Here), "Hear it on this computer..", None),
            (Act::Record(Re::There), "..or let the Brennan play it.", None),
            (Act::Record(Re::Learn), "And this learns how the band sounds, so your own songs can sound like that.", None),
        ],
    ),
    (
        Page::Like,
        &[
            (Act::Like(Li::Row(0)), "BAND SOUND: press a band, and your song gets their sound. The drums, the amplifiers, the room.", None),
            (Act::Like(Li::From(0)), "What should sound like that? The song in the player, THE BAND, or all your tracks.", None),
            (Act::Like(Li::Play), "Press PLAY.", None),
            (Act::Like(Li::With(false)), "And hear it as it was, while it plays, to compare.", None),
            (Act::Like(Li::Much), "This is how much of it you want.", None),
            (Act::Like(Li::Learn), "Any band you have records of can be learned. Only numbers are kept, and nothing leaves this computer.", None),
        ],
    ),
    (
        Page::Change,
        &[
            (Act::Change(0), "CHANGE A SONG asks Suno for another version of a song you have.", None),
            (Act::Focus(Field::Wish), "Say it as you would to a person. The old song stays as it is.", None),
        ],
    ),
    (
        Page::Band,
        &[
            (Act::Jam(Ja::Family(5)), "THE BAND: for when you feel something and want to hear it. F6 brings you here from any page.", None),
            (Act::Jam(Ja::Call(0)), "The quickest start: a whole band that is ready.", Some(|a| a.jam(Ja::Call(0)))),
            (Act::Jam(Ja::Family(4)), "Or your own. Pick a kind of instrument..", Some(|a| a.jam(Ja::Family(4)))),
            (Act::Jam(Ja::Join(50)), "..and press whoever you want, as many as you like. Again for a second one.", Some(|a| a.jam(Ja::Join(50)))),
            (Act::Jam(Ja::Role(5)), "What each of them is for: the tune, chords, the bass or long notes. Press it for something else.", None),
            (Act::Jam(Ja::New), "Then this. They play at once, and every press is another piece.", None),
            (Act::Jam(Ja::Keep), "And this keeps the one you love, in your player.", None),
        ],
    ),
    (
        Page::Sounds,
        &[
            (Act::Rolo(Ro::Drawer(3)), "SOUNDS: every sound you have, in drawers. F4 brings you here from any page.", None),
            (
                Act::Rolo(Ro::Real),
                "While this is lit, everything was recorded, here and in the songs you build. Press it for synths and machines too.",
                None,
            ),
            (Act::Rolo(Ro::Letter(12)), "Turn to a letter, as in a box of cards. Or just type it.", Some(|a| a.rolo(Ro::Letter(12)))),
            (Act::Rolo(Ro::Row(4)), "Press a sound, and you hear it. The arrow keys go to the next one.", None),
            (Act::Rolo(Ro::Star(4)), "The star keeps it. All your stars are in the first drawer, in every project.", Some(|a| a.rolo(Ro::Star(4)))),
            (Act::Rolo(Ro::Pad), "Then use it: on a pad, in the mixer, or behind your rap.", None),
        ],
    ),
    (
        Page::Notepad,
        &[
            (
                Act::Focus(Field::Note),
                "NOTEPAD: just type. It is saved while you do.",
                Some(|a| a.field(Field::Note).insert("The clock gave up, I kept the time\n")),
            ),
            (Act::Note(Np::New), "Another idea, another tab.", Some(|a| a.note(Np::New))),
            (Act::Note(Np::Mark(1)), "These mark the parts of a song.", Some(|a| a.note(Np::Mark(1)))),
            (Act::Note(Np::Words), "And this adds your lines to the words of a song.", None),
        ],
    ),
    (
        Page::Claude,
        &[(
            Act::Talk(Talk::Screen),
            "CLAUDE lives here. Ask for a sound, a change to the desk, or what a key does. It sees the page you are on.",
            None,
        )],
    ),
    (
        Page::Whole,
        &[
            (
                Act::Tool(1),
                "WHOLE DESK has everything at once, with all of Suno's own tools. You never need it: it's for when you know your way around.",
                None,
            ),
            (Act::Step(0), "That's all. Point at any key to read what it does. Press SHOW ME on any page to see that one again. Have fun.", None),
        ],
    ),
];

struct Step {
    page: Page,
    act: Act,
    text: String,
    run: Option<Run>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Go {
    Back,
    Pause,
    Next,
    Page,
    Every,
    Stop,
}

const KEYS: [Go; 6] = [Go::Back, Go::Pause, Go::Next, Go::Page, Go::Every, Go::Stop];

pub struct Tour {
    pub app: App,
    steps: Vec<Step>,
    at: usize,
    since: Instant,
    /// How far into the step it was when it was paused.
    held: Option<Duration>,
    /// Where the pointer comes from, and where it goes.
    from: (f32, f32),
    to: Option<Rect>,
    ran: bool,
}

/// The desk of the tour. Nothing in it leads anywhere: not to a file, a sound or Suno.
fn stage() -> App {
    let mut a = App::new("/dev/null/cold-harbour".into(), Arc::new(|_| {}));
    crate::install::fill(&mut a, false);
    if let Some(p) = &mut a.project {
        p.root = "/dev/null/cold-harbour".into();
    }
    a.like.demo();
    a.levels.demo();
    a.records.demo();
    a.casting.demo();
    a.talk_demo();
    a.guide(Guide::Step(0));
    (a.hover, a.focus) = (None, None);
    a
}

fn steps(page: Page) -> impl Iterator<Item = Step> {
    let all = CHAPTERS.iter().filter(move |c| c.0 == page);
    all.flat_map(|(page, l)| l.iter().map(|(act, text, run)| Step { page: *page, act: *act, text: (*text).into(), run: *run }))
}

/// What is alike is shown once: the first pad and not all sixteen.
fn alike(a: Act) -> String {
    format!("{a:?}").chars().filter(|c| !c.is_ascii_digit()).collect()
}

impl Tour {
    /// From the first page it goes through all of them, from any other only through that one.
    pub fn new(page: Page) -> Tour {
        let steps = if page == Page::Start { CHAPTERS.iter().flat_map(|c| steps(c.0)).collect() } else { steps(page).collect() };
        let mut t = Tour { app: stage(), steps, at: 0, since: Instant::now(), held: None, from: (800.0, 450.0), to: None, ran: false };
        t.enter();
        t
    }

    fn enter(&mut self) {
        let page = self.steps[self.at].page;
        if self.app.page != page {
            // Not turned as a person does it: that would look for things on the disk.
            self.app.page = page;
            self.app.steps[crate::pages::stage(page)] = page;
        }
        self.app.focus = None;
        if let Some(r) = self.to.take() {
            self.from = middle(r);
        }
        (self.since, self.ran) = (Instant::now(), false);
        self.held = self.held.map(|_| Duration::from_secs_f32(UP));
    }

    fn time(&self) -> f32 {
        self.held.unwrap_or_else(|| self.since.elapsed()).as_secs_f32()
    }

    /// As long as it takes to read it without hurrying.
    fn long(&self) -> f32 {
        UP + 1.6 + self.steps[self.at].text.chars().count() as f32 * 0.068
    }

    /// How soon it has to be drawn again.
    pub fn wait(&self) -> Duration {
        Duration::from_millis(if self.held.is_some() {
            500
        } else if self.time() < UP + 0.2 {
            33
        } else {
            150
        })
    }

    /// Go on by itself. False: it is over.
    pub fn tick(&mut self) -> bool {
        if self.time() >= DOWN && !self.ran {
            self.ran = true;
            let s = &self.steps[self.at];
            if let Act::Focus(f) = s.act {
                self.app.focus = Some(f);
            }
            if let Some(run) = s.run {
                run(&mut self.app);
            }
            // Whatever it did, this is still the page.
            self.app.page = self.steps[self.at].page;
        }
        self.held.is_some() || self.time() < self.long() || self.go(Go::Next)
    }

    pub fn go(&mut self, g: Go) -> bool {
        let last = self.steps.len() - 1;
        let page = self.steps[self.at].page;
        match g {
            Go::Stop => return false,
            Go::Pause => match self.held.take() {
                Some(d) => self.since = Instant::now().checked_sub(d).unwrap_or_else(Instant::now),
                None => self.held = Some(self.since.elapsed()),
            },
            Go::Back => {
                self.at = self.at.saturating_sub(1);
                self.enter();
            }
            Go::Next if self.at == last => return false,
            Go::Next => {
                self.at += 1;
                self.enter();
            }
            Go::Page => match self.steps.iter().skip(self.at).position(|s| s.page != page) {
                Some(n) => {
                    self.at += n;
                    self.enter();
                }
                None => {
                    // It was only about this page. Then the one after it.
                    let i = CHAPTERS.iter().position(|c| c.0 == page).unwrap_or(0);
                    let Some(next) = CHAPTERS.get(i + 1) else { return false };
                    self.at = self.steps.len();
                    self.steps.extend(steps(next.0));
                    self.enter();
                }
            },
            Go::Every => self.every_key(),
        }
        true
    }

    /// All the other keys of this page as well, right after this step.
    fn every_key(&mut self) {
        let page = self.steps[self.at].page;
        let end = self.steps.iter().rposition(|s| s.page == page).map_or(self.at, |i| i + 1);
        let mut seen: std::collections::HashSet<String> = self.steps.iter().filter(|s| s.page == page).map(|s| alike(s.act)).collect();
        let fonts = Fonts::new();
        let head = |w: &Widget| {
            matches!(w.act, Act::Step(_) | Act::Page(_) | Act::Valves | Act::SignIn | Act::Balance | Act::Later | Act::Show | Act::Hush)
                || page != Page::Start
                    && matches!(
                        w.act,
                        Act::Go
                            | Act::Halt
                            | Act::Choose(_)
                            | Act::Hop(_)
                            | Act::List
                            | Act::Loud(_)
                            | Act::Seek
                            | Act::Speakers
                            | Act::Levels(Lv::Open)
                    )
        };
        let mut more = vec![];
        for w in Desk::new(1600, 900, page).widgets(&self.app, &fonts) {
            if head(&w) || !seen.insert(alike(w.act)) {
                continue;
            }
            if let Some(n) = explain(&self.app, w.act) {
                more.push(Step { page, act: w.act, text: n.text, run: None });
            }
        }
        if !more.is_empty() {
            self.at = end;
            self.steps.splice(end..end, more);
            self.enter();
        }
    }

    /// The key that is being pressed at the moment.
    pub fn pushed(&self) -> Option<Rect> {
        self.to.filter(|_| (DOWN..UP).contains(&self.time()))
    }

    /// Look where the thing is that this is about.
    pub fn find(&mut self, shown: &[Widget]) {
        let act = self.steps[self.at].act;
        if let Some(w) = shown.iter().find(|w| w.act == act) {
            self.to = Some(w.at);
        }
    }

    /// Where the words are: at the bottom, unless that is what they are about.
    fn sheet(&self, desk: &Desk) -> Rect {
        let k = desk.w / 1600.0;
        let h = 132.0 * k;
        let low = Rect::new(8.0 * k, desk.h - h - 6.0 * k, desk.w - 16.0 * k, h);
        match self.to {
            // Above what it points at, and never over it.
            Some(t) if t.y + t.h > low.y => Rect { y: (low.y - h * 1.35).min(t.y - h - 8.0 * k).max(8.0 * k), ..low },
            _ => low,
        }
    }

    fn keys(&self, desk: &Desk) -> [(Go, Rect, String); 6] {
        let mut row = self.sheet(desk).inset(8.0 * desk.w / 1600.0);
        row = row.bottom(38.0 * desk.w / 1600.0);
        std::array::from_fn(|i| {
            let label = match KEYS[i] {
                Go::Back => "< BACK",
                Go::Pause => {
                    if self.held.is_some() {
                        "GO ON"
                    } else {
                        "PAUSE"
                    }
                }
                Go::Next => "NEXT >",
                Go::Page => "NEXT PAGE >>",
                Go::Every => "EVERY KEY OF THIS PAGE",
                Go::Stop => "STOP",
            };
            (KEYS[i], row.cell(i, 6, 1).inset(2.0), label.to_string())
        })
    }

    pub fn under(&self, desk: &Desk, at: (f32, f32)) -> Option<Go> {
        self.keys(desk).into_iter().find(|k| k.1.has(at)).map(|k| k.0)
    }

    /// Over everything else.
    pub fn draw(&self, p: &mut Painter, desk: &Desk, mouse: (f32, f32)) {
        let k = desk.w / 1600.0;
        let t = self.time();
        let s = &self.steps[self.at];
        if let Some(r) = self.to {
            // What it is about has a light around it, and the rest is a little darker.
            let (x, y) = (r.x - 5.0 * k, r.y - 5.0 * k);
            let (w, h) = (r.w + 10.0 * k, r.h + 10.0 * k);
            let dim = 0.38 * (t / THERE).min(1.0);
            p.fill(Rect::new(0.0, 0.0, desk.w, y.max(0.0)), 0.0, ink::VOID, dim);
            p.fill(Rect::new(0.0, y + h, desk.w, (desk.h - y - h).max(0.0)), 0.0, ink::VOID, dim);
            p.fill(Rect::new(0.0, y.max(0.0), x.max(0.0), h), 0.0, ink::VOID, dim);
            p.fill(Rect::new(x + w, y.max(0.0), (desk.w - x - w).max(0.0), h), 0.0, ink::VOID, dim);
            p.outline(Rect::new(x, y, w, h), 6.0 * k, 3.0 * k, ink::AMBER, 0.95);
            let u = (t / THERE).clamp(0.0, 1.0);
            let u = u * u * (3.0 - 2.0 * u);
            let to = middle(r);
            let at = (self.from.0 + (to.0 - self.from.0) * u, self.from.1 + (to.1 - self.from.1) * u);
            if (DOWN..UP + 0.25).contains(&t) {
                let u = (t - DOWN) / (UP + 0.25 - DOWN);
                let d = (10.0 + 26.0 * u) * k;
                p.outline(Rect::new(at.0 - d, at.1 - d, d * 2.0, d * 2.0), d, 3.0 * k, ink::BRIGHT, 1.0 - u);
            }
            pointer(p, at, k);
        }
        let r = self.sheet(desk);
        p.fill(r, 8.0 * k, (14, 16, 20), 0.98);
        p.outline(r, 8.0 * k, 2.0 * k, ink::AMBER, 0.9);
        let mut top = r.inset(8.0 * k);
        top.bottom(38.0 * k);
        let side = top.left(150.0 * k);
        let name = PAGES.iter().find(|x| x.0 == s.page).map_or("", |x| x.1);
        let name = if s.page == Page::Start { "WELCOME" } else { name };
        p.label(Rect { h: side.h * 0.6, ..side }, Face::Bold, 17.0 * k, 0.0, ink::AMBER, name);
        let count = format!("{} OF {}", self.at + 1, self.steps.len());
        p.label(Rect::new(side.x, side.y + side.h * 0.55, side.w, side.h * 0.4), Face::Text, 13.0 * k, 0.0, ink::DIM, &count);
        top.left(14.0 * k);
        // As large as there is room for.
        let size =
            [21.0, 19.0, 17.0, 15.0, 13.0].into_iter().find(|z| p.fonts.lines(Face::Text, z * k, &s.text, top.w).len() as f32 * z * 1.3 * k <= top.h);
        let size = size.unwrap_or(12.0) * k;
        let lines = p.fonts.lines(Face::Text, size, &s.text, top.w);
        let mut y = top.y + (top.h - lines.len() as f32 * size * 1.3).max(0.0) * 0.5 + size;
        for l in lines {
            p.text(top.x, y, Face::Text, size, 0.0, ink::TEXT, s.text[l].trim_end());
            y += size * 1.3;
        }
        for (g, at, label) in self.keys(desk) {
            let lit = g == Go::Pause && self.held.is_some();
            let near = at.has(mouse);
            let c = if g == Go::Stop { ink::RED } else { ink::AMBER };
            p.fill(at, 4.0 * k, blend(if lit { ink::AMBER } else { (44, 40, 36) }, ink::TEXT, if near { 0.18 } else { 0.0 }), 1.0);
            p.outline(at, 4.0 * k, 1.2 * k, c, if near { 1.0 } else { 0.55 });
            p.label(at, Face::Bold, 15.0 * k, 0.0, if lit { ink::VOID } else { ink::TEXT }, &label);
        }
        // How much of this step is left.
        let part = ((t - UP) / (self.long() - UP)).clamp(0.0, 1.0);
        p.fill(Rect::new(r.x + 8.0 * k, r.y + 3.0 * k, (r.w - 16.0 * k) * part, 2.5 * k), 1.0, ink::AMBER, 0.8);
    }
}

fn middle(r: Rect) -> (f32, f32) {
    // On a long thing not over its words.
    (r.x + r.w * if r.w > 400.0 { 0.3 } else { 0.6 }, r.y + r.h * if r.h > 200.0 { 0.35 } else { 0.62 })
}

/// An arrow that nobody takes for their own.
fn pointer(p: &mut Painter, (x, y): (f32, f32), k: f32) {
    let k = k * 1.5;
    for i in 0..24 {
        let y0 = i as f32;
        // The left edge goes straight down, the right one slants, and the bottom goes back in.
        let right = y0 * 0.72;
        let left = if y0 > 17.0 { (y0 - 17.0) * 1.9 } else { 0.0 };
        if right > left {
            p.fill(Rect::new(x - 1.6 * k, y + y0 * k - 1.0 * k, (right + 3.4) * k, 1.7 * k), 0.0, ink::VOID, 0.9);
        }
    }
    for i in 0..22 {
        let y0 = i as f32;
        let right = y0 * 0.70;
        let left = if y0 > 16.0 { (y0 - 16.0) * 2.0 } else { 0.0 };
        if right > left {
            p.fill(Rect::new(x + left * k, y + y0 * k, (right - left) * k, 1.4 * k), 0.0, ink::AMBER, 1.0);
        }
    }
}

pub fn about(page: Page) -> &'static str {
    if page == Page::Start {
        "New here? A pointer goes over every page, presses things and says what they do, on a made-up song. Yours stay as they are. F1 does the same."
    } else {
        "A pointer shows how this page works, on a made-up song. Yours stay as they are. F1 does the same. On START it goes through all pages."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_it_talks_about_is_there_and_it_comes_to_an_end() {
        let fonts = Fonts::new();
        let mut t = Tour::new(Page::Start);
        let mut pages = vec![];
        let mut n = 0;
        loop {
            let s = &t.steps[t.at];
            let (page, act, text) = (s.page, s.act, s.text.clone());
            if pages.last() != Some(&page) {
                pages.push(page);
            }
            for size in [(1600, 900), (1200, 1400), (2880, 1620)] {
                let desk = Desk::new(size.0, size.1, page);
                let shown = desk.widgets(&t.app, &fonts);
                assert!(shown.iter().any(|w| w.act == act), "{page:?}: {act:?} isn't there for \"{text}\"");
                t.find(&shown);
                let (sheet, to) = (t.sheet(&desk), t.to.unwrap());
                assert!(sheet.y > 0.0 && sheet.y + sheet.h <= desk.h);
                assert!(to.h > desk.h * 0.4 || to.y + to.h <= sheet.y || to.y >= sheet.y + sheet.h, "{page:?}: the words are over {act:?}");
            }
            // The key goes down, and the thing happens.
            t.since = Instant::now().checked_sub(Duration::from_secs_f32(DOWN + 0.05)).unwrap();
            assert!(t.tick() && t.ran && t.app.page == page);
            n += 1;
            if !t.go(Go::Next) {
                break;
            }
        }
        assert!(n > 80, "{n}");
        assert!(PAGES.iter().all(|p| pages.contains(&p.0)), "not every page is shown");
        assert_eq!(pages.len(), PAGES.len(), "it goes back and forth");
    }

    #[test]
    fn it_pauses_goes_back_and_shows_every_key() {
        for (page, _) in PAGES {
            let mut t = Tour::new(page);
            let few = t.steps.len();
            t.go(Go::Pause);
            assert!(t.held.is_some() && t.tick());
            assert!(t.go(Go::Every) && t.go(Go::Back) && t.steps.len() >= few, "{page:?}");
            t.go(Go::Pause);
            assert!(t.held.is_none() && !t.go(Go::Stop));
        }
        let mut t = Tour::new(Page::Mixer);
        t.go(Go::Every);
        assert!(t.steps.len() > 30, "{}", t.steps.len());
        assert!(t.go(Go::Page) && t.steps[t.at].page == Page::Cut);
    }
}
