//! Who makes the song: this computer, which needs no internet, Claude, or Suno. The first two write it for the
//! desk's own band, so afterwards it can be changed, kept and put on tracks like everything the band plays.

use crate::app::{Act, App, Event, Field};
use crate::bench::Make;
use crate::desk::{Desk, Look, Tone, Widget, cut, key};
use crate::editor::Editor;
use crate::guide::LAST;
use crate::jam::Ja;
use crate::pages::{Page, SING, Sing};
use crate::paint::{Face, Fonts, Rect, ink};
use crate::plug_desk::Line;
use decks_core::jam::Jam;
use decks_core::voices::{self, Origin};
use decks_core::write::{self, Want};
use decks_core::{Fault, data_dir, words};
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

pub const MAKERS: [(&str, &str); 3] = [("THIS COMPUTER", "FREE, NO INTERNET"), ("CLAUDE", "YOUR CLAUDE PLAN"), ("SUNO", "ABOUT 10 CREDITS")];
pub const COMPUTER: u8 = 0;
pub const CLAUDE: u8 = 1;
pub const SUNO: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wr {
    Who(usize),
    Wild,
    Make,
    Before,
    /// The typed idea goes on the stack, one is taken off, the next ones are shown.
    Idea,
    Drop(usize),
    Older,
    /// Claude writes the words from the stack.
    Words,
    /// The words are shown, or the ideas.
    Show(bool),
    /// The band at once, or a whole recording. How long it is, and whose sound it has.
    AtOnce(bool),
    Long,
    Like,
    /// Slower, and clearer.
    Fine,
    /// Where the singer comes from: the page for it, its kinds, one of them, and who sings.
    Voice,
    Group(usize),
    Origin(usize),
    Singer(u8),
}

pub enum WriteNews {
    Answered(Arc<AtomicBool>, Result<Box<(Jam, String)>, Fault>),
    Worded(Arc<AtomicBool>, Result<(String, String), Fault>),
    Take(crate::studio::TakeNews),
}

pub struct Maker {
    /// Claude is writing. True means nobody waits for it any more.
    asking: Option<Arc<AtomicBool>>,
    wording: Option<Arc<AtomicBool>>,
    pub idea: Editor,
    pub ideas: Vec<String>,
    down: usize,
    pub on_words: bool,
    /// The singers are shown where the words were, and which kind of them.
    pub on_voice: bool,
    pub group: usize,
    /// A song that came while another page was open.
    ready: Option<Jam>,
    /// The last one is made of loops, and stands on BUILD A SONG. And how it was before each song.
    pub loops: bool,
    before: Vec<bool>,
    /// Whole recordings can be made here. The one on its way, and the last one.
    pub studio: bool,
    pub fine: bool,
    pub job: Option<crate::studio::Job>,
    pub taken: Option<String>,
}

impl Default for Maker {
    fn default() -> Maker {
        Maker {
            asking: None,
            wording: None,
            idea: Editor::line(""),
            ideas: vec![],
            down: 0,
            on_words: false,
            on_voice: false,
            group: 0,
            ready: None,
            loops: false,
            before: vec![],
            studio: crate::studio::here(),
            fine: crate::studio::fine_here(),
            job: None,
            taken: None,
        }
    }
}

impl Maker {
    pub fn writes(&self) -> bool {
        self.wording.is_some()
    }

    pub fn waits(&self) -> bool {
        self.asking.is_some()
    }
}

/// One question to Claude Code, which can touch nothing here: no tools, no settings, an empty folder.
fn claude(question: &str, lost: &str, stop: &AtomicBool) -> Result<String, Fault> {
    let program = crate::talk::find().ok_or_else(|| Fault::deck(format!("Claude Code isn't on this computer. {lost}")))?;
    let folder = data_dir().join("songwriter");
    std::fs::create_dir_all(&folder).map_err(|e| Fault::deck(format!("{}: {e}", folder.display())))?;
    let mut c = Command::new(program);
    c.args([
        "-p",
        "--output-format",
        "json",
        "--tools",
        "",
        "--strict-mcp-config",
        "--setting-sources",
        "",
        "--no-session-persistence",
        "--effort",
        "low",
    ]);
    c.args(["--system-prompt", "You are a songwriter and arranger. You answer with one JSON object and nothing else."]);
    for n in crate::talk::marks(std::env::vars_os().filter_map(|v| v.0.into_string().ok())) {
        c.env_remove(n);
    }
    // Without a connection it says so soon, instead of trying for minutes.
    c.env("CLAUDE_CODE_MAX_RETRIES", "2").current_dir(folder);
    let mut run = c
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| Fault::deck(format!("Claude Code didn't start: {e}")))?;
    if let Some(mut to) = run.stdin.take() {
        // If it ended already, what it said tells why.
        let _ = to.write_all(question.as_bytes());
    }
    let out = run.stdout.take();
    let said = std::thread::spawn(move || {
        let mut text = String::new();
        out.map(|mut o| o.read_to_string(&mut text));
        text
    });
    let since = Instant::now();
    while run.try_wait().map_err(Fault::deck)?.is_none() {
        let late = since.elapsed() > Duration::from_secs(300);
        if stop.load(Relaxed) || late {
            let _ = run.kill();
            let _ = run.wait();
            return Err(Fault::deck(if late { format!("Claude took longer than five minutes. {lost}") } else { "Stopped".into() }));
        }
        std::thread::sleep(Duration::from_millis(80));
    }
    let said = said.join().unwrap_or_default();
    let v: serde_json::Value = serde_json::from_str(&said).unwrap_or_default();
    let text = v["result"].as_str().unwrap_or("").to_string();
    if v["is_error"] == false && !text.is_empty() {
        return Ok(text);
    }
    let why = if text.is_empty() { "it gave no answer".to_string() } else { cut(text.trim(), 160) };
    Err(Fault::deck(format!("Claude can't be asked now: {why}. {lost}")))
}

impl App {
    pub fn by_suno(&self) -> bool {
        self.config.maker >= SUNO
    }

    /// The names of the three keys for the words: it depends on who makes the song.
    pub fn sing_name(&self, i: usize) -> &'static str {
        match (self.config.maker, SING[i].0) {
            (COMPUTER | CLAUDE, Sing::Nobody) => "NO WORDS",
            _ => SING[i].1,
        }
    }

    /// A song that was written is what the band has in hand now.
    pub fn written(&self) -> bool {
        !self.by_suno() && !self.records() && !self.maker.loops && !self.band.jam.title.is_empty()
    }

    pub fn looped(&self) -> bool {
        !self.by_suno() && !self.records() && self.maker.loops && !self.bench.song.blocks.is_empty()
    }

    /// Where the singer of a recording comes from.
    pub fn origin(&self) -> Option<&'static Origin> {
        self.config.song_voice.as_deref().and_then(voices::find)
    }

    fn wanted(&self) -> Want {
        let seed = decks_suno::random().map_or(1, |s| s.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b.into())));
        Want {
            style: self.style_text(),
            script: if matches!(self.wordsmith(), Sing::Mine | Sing::Claude) { self.script.text.clone() } else { String::new() },
            ideas: if self.wordsmith() == Sing::Claude { self.maker.ideas.clone() } else { vec![] },
            title: self.title.text.trim().into(),
            avoid: self.avoid.clone(),
            wild: self.config.wild.unwrap_or(3),
            seed,
            from: self.origin(),
            singer: self.config.singer,
        }
    }

    pub fn write(&mut self, a: Wr) {
        match a {
            Wr::Who(i) => {
                self.config.maker = i.min(MAKERS.len() - 1) as u8;
                self.armed = false;
                self.settings_stay();
            }
            Wr::Wild => {}
            Wr::AtOnce(on) => {
                self.config.at_once = on;
                self.settings_stay();
            }
            Wr::Long => {
                let all = crate::studio::LONG;
                let i = all.iter().position(|l| *l == self.song_long()).map_or(1, |i| (i + 1) % all.len());
                self.config.song_long = Some(all[i]);
                self.settings_stay();
            }
            Wr::Like => self.next_song_like(),
            Wr::Fine => {
                self.config.fine = !self.config.fine;
                self.settings_stay();
            }
            Wr::Idea => {
                let text = self.maker.idea.text.trim().to_string();
                self.maker.idea.set("");
                self.stack(&text);
                self.focus = Some(Field::Idea);
            }
            Wr::Drop(i) => {
                if i < self.maker.ideas.len() {
                    // Back in the line, to say it otherwise or to throw it away.
                    let text = self.maker.ideas.remove(i);
                    self.maker.idea.set(&text);
                    self.focus = Some(Field::Idea);
                    self.touch();
                }
            }
            Wr::Older => self.maker.down += 1,
            Wr::Voice => {
                self.maker.on_voice = !self.maker.on_voice;
                if let Some(o) = self.origin() {
                    self.maker.group = o.group;
                }
            }
            Wr::Group(g) => self.maker.group = g,
            Wr::Origin(i) => {
                let Some(o) = voices::ORIGINS.get(i) else { return };
                let same = self.origin() == Some(o);
                self.config.song_voice = (!same).then(|| o.name.to_string());
                self.settings_stay();
            }
            Wr::Singer(i) => {
                self.config.singer = i;
                self.settings_stay();
            }
            Wr::Show(words) => self.maker.on_words = words,
            Wr::Words => {
                if let Some(stop) = self.maker.wording.take() {
                    stop.store(true, Relaxed);
                    return self.deck_says("Not waiting for Claude's words any more");
                }
                if !self.maker.idea.text.trim().is_empty() {
                    self.write(Wr::Idea);
                }
                let want = self.wanted();
                if want.ideas.is_empty() && want.style.is_empty() && want.title.is_empty() {
                    return self.fault(Fault::deck("The stack is empty. Put an idea on it first, or press some words for the sound"));
                }
                let stop = Arc::new(AtomicBool::new(false));
                self.maker.wording = Some(stop.clone());
                let post = self.post.clone();
                std::thread::spawn(move || {
                    let r = claude(&write::ask_words(&want), "I WRITE THEM works without the internet", &stop).and_then(|t| write::read_words(&t));
                    post(Event::Write(WriteNews::Worded(stop, r)));
                });
            }
            Wr::Before => {
                let Some(was) = self.maker.before.pop() else { return };
                let act = if self.maker.loops { Act::Make(Make::Undo) } else { Act::Jam(Ja::Undo) };
                self.maker.loops = was;
                self.act(act);
            }
            Wr::Make if self.by_suno() => {}
            Wr::Make if self.records() => {
                let want = self.wanted();
                self.record_song(want);
            }
            Wr::Make if self.maker.waits() => {
                if let Some(stop) = self.maker.asking.take() {
                    stop.store(true, Relaxed);
                }
                self.deck_says("Not waiting for Claude any more");
            }
            Wr::Make => {
                let want = self.wanted();
                if self.config.maker == COMPUTER {
                    self.maker.before.push(self.maker.loops);
                    let Some(kind) = write::machines(&want.style) else {
                        self.maker.loops = false;
                        return self.take_song(write::song(&want), true);
                    };
                    self.maker.loops = true;
                    return self.loops(kind, usize::from(want.wild) * 3 / 10, &want.style.to_lowercase(), want.seed);
                }
                let stop = Arc::new(AtomicBool::new(false));
                self.maker.asking = Some(stop.clone());
                let (post, too) = (self.post.clone(), self.wordsmith() == Sing::Claude && !words::has_words(&self.script.text));
                std::thread::spawn(move || {
                    let r = claude(&write::ask(&want, too), "THIS COMPUTER makes one without the internet", &stop)
                        .and_then(|t| write::read(&t, want.seed));
                    post(Event::Write(WriteNews::Answered(stop, r.map(Box::new))));
                });
            }
        }
    }

    /// From 0, calm, to 10, wild, by where the hand is on the line.
    pub fn set_wild(&mut self, turn: f32) {
        self.config.wild = Some((turn.clamp(0.0, 1.0) * 10.0).round() as u8);
    }

    pub fn settings_stay(&mut self) {
        if !cfg!(test)
            && let Err(f) = self.config.save()
        {
            self.fault(f);
        }
    }

    /// One more thing for Claude to write from.
    pub fn stack(&mut self, idea: &str) {
        if idea.is_empty() {
            return;
        }
        if self.maker.ideas.iter().any(|i| i == idea) {
            return self.deck_says("That is on the stack already");
        }
        self.maker.ideas.push(idea.into());
        (self.maker.down, self.maker.on_words) = (0, false);
        self.sing = Sing::Claude;
        self.armed = false;
        self.touch();
        let n = self.maker.ideas.len();
        self.deck_says(format!(
            "{n} {} on the stack. WRITE THE WORDS, on MAKE A SONG, makes a song text of them",
            if n == 1 { "idea" } else { "ideas" }
        ));
    }

    /// Claude's words go where the person's own would be, to change them. CTRL+Z there brings back the old ones.
    fn words_came(&mut self, words: &str) {
        self.script.set(words);
        self.sing = Sing::Claude;
        self.maker.on_words = true;
        self.edited();
    }

    /// Who writes the words, for whoever makes the song now.
    pub fn wordsmith(&self) -> Sing {
        match (self.sing, self.config.maker) {
            (Sing::Suno, COMPUTER) => Sing::Nobody,
            (Sing::Suno, CLAUDE) => Sing::Claude,
            (s, _) => s,
        }
    }

    /// There are words on this computer, whoever wrote them.
    pub fn words_here(&self) -> bool {
        self.wordsmith() == Sing::Mine || self.wordsmith() == Sing::Claude && words::has_words(&self.script.text)
    }

    pub fn ideas_next(&self) -> String {
        let m = &self.maker;
        if m.writes() {
            "Claude is writing the words. That takes a quarter of a minute or so.".into()
        } else if words::has_words(&self.script.text) {
            "The words are there. Change any line you like, or put on more ideas and have them written again.".into()
        } else if m.ideas.is_empty() {
            "Type an idea and press ENTER. A line, a feeling, a memory. Then the next one.".into()
        } else {
            "More ideas, as many as come. Then press WRITE THE WORDS.".into()
        }
    }

    pub fn write_news(&mut self, n: WriteNews) {
        let (which, r) = match n {
            WriteNews::Take(n) => return self.take_news(n),
            WriteNews::Answered(which, r) => (which, r),
            WriteNews::Worded(which, r) => {
                if self.maker.wording.as_ref().is_some_and(|a| Arc::ptr_eq(a, &which)) {
                    self.maker.wording = None;
                    match r {
                        Ok((title, words)) => {
                            if self.title.text.trim().is_empty() {
                                self.title.set(&title);
                            }
                            self.words_came(&words);
                            self.deck_says("Claude's words are in. Change what you like. CTRL+Z in them brings back what was there");
                        }
                        Err(f) => self.fault(f),
                    }
                }
                return;
            }
        };
        if !self.maker.asking.as_ref().is_some_and(|a| Arc::ptr_eq(a, &which)) {
            return;
        }
        self.maker.asking = None;
        let (song, words) = match r {
            Ok(x) => *x,
            Err(f) => return self.fault(f),
        };
        // Nobody's own words are written over.
        if words::has_words(&words) && !words::has_words(&self.script.text) {
            self.words_came(&words);
        }
        if matches!(self.page, Page::Make | Page::Guide) {
            self.maker.before.push(self.maker.loops);
            self.maker.loops = false;
            return self.take_song(song, true);
        }
        // Somebody does something else now, and that isn't taken out of their hands.
        self.deck_says(format!("Claude's song is ready: {}. It is on MAKE A SONG", song.title));
        self.maker.ready = Some(song);
    }

    pub fn maker_turned(&mut self, to: Page) {
        // A new recording can have a band's sound, so the bands have to be known here as well.
        if matches!(to, Page::Make | Page::Guide) {
            self.open_likes();
        }
        if to == Page::Make
            && let Some(j) = self.maker.ready.take()
        {
            self.maker.before.push(self.maker.loops);
            self.maker.loops = false;
            self.take_song(j, false);
        }
    }

    pub fn write_next(&self) -> (usize, String) {
        let b = &self.band;
        if self.maker.waits() {
            return (3, "Claude is composing it. That takes about half a minute, and you can do something else meanwhile.".into());
        }
        if self.maker.writes() || self.wordsmith() == Sing::Claude && !self.maker.ideas.is_empty() && !self.words_here() {
            return (2, self.ideas_next());
        }
        if self.records() {
            return (3, self.record_next());
        }
        if self.written() {
            let n = if self.plays_band().is_some() { "It plays now." } else { "PLAY is at the bottom." };
            return (3, format!("\"{}\" is ready. {n} KEEP IT if you like it, or make another.", b.jam.title));
        }
        if self.looped() {
            return (3, "It is made of loops and machines. KEEP IT if you like it, or make another.".into());
        }
        let first = if self.style_text().is_empty() { "Press some words for the sound, or none for a surprise." } else { "Good." };
        (if self.style_text().is_empty() { 1 } else { 3 }, format!("{first} Then press MAKE THE SONG, and it plays."))
    }
}

pub fn about(app: &App, a: Wr) -> String {
    match a {
        Wr::Who(0) if app.maker.studio => "This computer makes the song, as a whole recording or with the desk's own band. It needs no internet: it works in an airport or on a plane, and costs nothing.".into(),
        Wr::Who(0) => "This computer writes the song and the desk's own band plays it, at once and as often as you like. It needs no internet: it works in an airport or on a plane. Nobody sings.".into(),
        Wr::Who(1) => "Claude composes it: chords, melodies, words if you want them, and who plays. The desk's own band plays it. It needs the internet and takes about half a minute of your Claude plan. Nobody sings.".into(),
        Wr::Who(_) => "Suno makes the whole song, with a singer. It needs the internet and costs credits.".into(),
        Wr::Wild => "Drag it. To the left the song does what most songs do, and to the right it does what nobody expects: strange chords, odd shapes, and people who never played together. Double-click puts it back.".into(),
        Wr::Idea => "Puts what you typed on the stack. ENTER does the same.".into(),
        Wr::Drop(i) => format!("Takes it off the stack and back into the line above, to say it otherwise: {}", cut(app.maker.ideas.get(i).map_or("", String::as_str), 120)),
        Wr::Older => "Shows more of the stack. Claude gets all of it.".into(),
        Wr::Words if app.maker.writes() => "Claude is writing. Press to stop waiting for it.".into(),
        Wr::Words => "Claude writes the words from everything on the stack, in the sound you picked. It uses a little of your Claude plan. Press it again for other words.".into(),
        Wr::Show(true) => "The words of the song, to read and change.".into(),
        Wr::Show(false) => "What Claude writes the words from.".into(),
        Wr::AtOnce(false) => "A whole recording: everybody plays together in one room, and somebody sings if there are words. The computer needs a few minutes for it, and no internet.".into(),
        Wr::AtOnce(true) => "The desk's own band plays it a second later. Good for trying things out, and you can change who plays.".into(),
        Wr::Long => format!("How long the song is. Press for the next length. This one takes about {} to make.", crate::studio::clock(app.record_wait())),
            Wr::Fine if app.maker.fine => format!(
                "Plays it in many small steps. Strokes and cymbals are clearer and less squashed, most of all with loud guitars. This song takes about {} that way; press it again for the quick way.",
                crate::studio::clock(app.record_wait())
            ),
            Wr::Fine => "The slower player with the clearer sound isn't on this computer.".into(),
        Wr::Like => "Whose sound the song gets, from the bands on BAND SOUND. Press for the next band, and after the last one for nobody's.".into(),
        Wr::Voice if app.maker.on_voice => "Back to the words.".into(),
        Wr::Voice => "Who sings, and where they come from: an accent of English, or another language. It is a wish: the computer's singer comes close to some and not to others.".into(),
        Wr::Group(g) => format!("Singers from here: {}.", voices::ORIGINS.iter().filter(|o| o.group == g).map(|o| o.name.to_lowercase()).collect::<Vec<_>>().join(", ")),
        Wr::Origin(i) => voices::ORIGINS.get(i).map_or(String::new(), |o| {
            if o.tongue.is_empty() {
                format!("English, as it is sung here: {}. Press it again for no wish.", o.name.to_lowercase())
            } else {
                format!("Sung in {0}, so the words have to be in {0} too. If Claude writes them, they will be.", o.tongue)
            }
        }),
        Wr::Singer(i) => format!("Who sings: {}.", voices::SINGERS[usize::from(i).min(3)].to_lowercase()),
        Wr::Make if app.maker.job.is_some() => "Stops it. Nothing is kept.".into(),
        Wr::Make if app.records() => "Makes a whole recording, puts it in your player and plays it. It is saved in the project.".into(),
        Wr::Before => "Back to the song you had before this one.".into(),
        Wr::Make if app.maker.waits() => "Claude is writing. Press to stop waiting for it.".into(),
        Wr::Make => "Makes a new song from what you said, and plays it. Press it again for another. THE ONE BEFORE goes back.".into(),
    }
}

fn how_wild(w: u8) -> &'static str {
    match w {
        0 | 1 => "Calm: simple chords everybody knows, few people, no surprises.",
        2..=4 => "The way most good songs go.",
        5..=7 => "Bolder: chords you don't see coming, and a guest or two.",
        8 | 9 => "Wild: strange shapes, sudden turns, an odd crowd.",
        _ => "Anything can happen.",
    }
}

impl Desk {
    pub fn makers(app: &App, r: Rect, out: &mut Vec<Widget>) {
        for (i, (name, price)) in MAKERS.into_iter().enumerate() {
            let look = Look::Key { label: name.into(), tag: price.into(), lit: usize::from(app.config.maker) == i, tone: Tone::Green, dead: false };
            out.push(Widget { at: r.cell(i, 3, 1).inset(2.0), act: Act::Write(Wr::Who(i)), look });
        }
    }

    /// The box where the song is made, whoever makes it.
    pub fn song_maker(app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        if app.by_suno() {
            return Self::make(app, r, "MAKE THE SONG", out);
        }
        if app.config.maker == COMPUTER && app.maker.studio {
            let two = r.top(36.0);
            for (i, (name, at_once)) in [("A RECORDING", false), ("AT ONCE", true)].into_iter().enumerate() {
                let act = Act::Write(Wr::AtOnce(at_once));
                out.push(key(two.cell(i, 2, 1).inset(2.0), act, name, app.config.at_once == at_once, Tone::Blue, false));
            }
        }
        if app.records() {
            return Self::recording(app, r, out);
        }
        let mut words = |at, text: String, face, size, color| {
            out.push(Widget { at, act: Act::Nothing, look: Look::Words { text, face, size, color, middle: false } })
        };
        let wild = app.config.wild.unwrap_or(3);
        let slide = r.top(46.0).inset(2.0);
        let go = r.bottom(52.0).inset(2.0);
        let more = r.bottom(70.0);
        r.bottom(6.0);
        let (b, loops) = (&app.band, app.looped());
        let done = app.written() || loops;
        if !done && !app.maker.waits() {
            words(r.top(38.0), how_wild(wild).into(), Face::Text, 14.0, ink::DIM);
        }
        r.top(4.0);
        if app.maker.waits() {
            words(r, "Claude is writing your song. About half a minute.".into(), Face::Text, 16.0, ink::AMBER);
        } else if loops {
            let s = &app.bench.song;
            words(r.top(26.0), format!("{}, {:.0} BEATS A MINUTE", s.music, s.bpm), Face::Bold, 17.0, ink::BRIGHT);
            let mut text = "Loops and machines, as this music has them. BUILD A SONG shows every piece.".to_string();
            if app.words_here() || !write::named(&app.style_text()).is_empty() {
                text += " Your words and the instruments you pressed have no part in it.";
            }
            words(r, text, Face::Text, 14.0, ink::TEXT);
        } else if done {
            words(r.top(26.0), cut(&b.jam.title, (r.w / 11.0) as usize), Face::Bold, 19.0, ink::BRIGHT);
            let mut names: Vec<String> = vec![];
            for p in &b.jam.form {
                match names.last_mut() {
                    Some(l) if l.split(" x").next() == Some(p.name.as_str()) => {
                        let n = l.split(" x").nth(1).and_then(|n| n.parse().ok()).unwrap_or(1) + 1;
                        *l = format!("{} x{n}", p.name);
                    }
                    _ => names.push(p.name.clone()),
                }
            }
            let shape = if names.is_empty() { format!("{}, {} times round", b.jam.music, b.jam.rounds) } else { names.join(" - ") };
            let room = (r.w / 7.6) as usize;
            let half = r.top(r.h / 2.0);
            let lines = |h: f32| ((h / 19.0) as usize).max(1);
            words(half, cut(&shape.to_lowercase(), room * lines(half.h)), Face::Text, 14.0, ink::TEXT);
            words(r, cut(&write::cast(&b.jam), room * lines(r.h)), Face::Text, 14.0, ink::DIM);
        } else {
            let who = if app.config.maker == COMPUTER { "This computer writes it" } else { "Claude writes it" };
            words(
                r,
                format!("{who}, and the band plays it on real instruments. Say what you want in 1, or nothing for a surprise."),
                Face::Text,
                15.0,
                ink::DIM,
            );
        }
        let line = Line { name: "CALMER".into(), value: format!("{wild} OF 10   WILDER"), turn: f32::from(wild) / 10.0, normal: 0.3 };
        out.push(Widget { at: slide, act: Act::Write(Wr::Wild), look: Look::PlugDial(Box::new(line)) });
        let mut put = |i, act, label: &str, lit, tone, dead| out.push(key(more.cell(i, 2, 2).inset(2.0), act, label, lit, tone, dead));
        let keep = if loops { Act::Make(Make::Keep) } else { Act::Jam(Ja::Keep) };
        put(0, keep, if b.keeps() { "KEEPING" } else { "KEEP IT" }, b.keeps(), Tone::Green, !done);
        put(1, Act::Write(Wr::Before), "THE ONE BEFORE", false, Tone::Green, app.maker.before.is_empty());
        let (open, name) = if loops { (Page::Build, "CHANGE IT") } else { (Page::Band, "CHANGE WHO PLAYS") };
        put(2, Act::Page(open), name, false, Tone::Green, !done);
        put(3, if loops { Act::Make(Make::ToTracks) } else { Act::Jam(Ja::Tracks) }, "TO ALL TRACKS", false, Tone::Green, !done);
        let label = if app.maker.waits() {
            "STOP WAITING"
        } else if done {
            "MAKE ANOTHER SONG"
        } else {
            "MAKE THE SONG"
        };
        out.push(key(go, Act::Write(Wr::Make), label, true, Tone::Amber, false));
    }

    /// The same box for a whole recording.
    fn recording(app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        let wild = app.config.wild.unwrap_or(3);
        let line = Line { name: "CALMER".into(), value: format!("{wild} OF 10   WILDER"), turn: f32::from(wild) / 10.0, normal: 0.3 };
        out.push(Widget { at: r.top(46.0).inset(2.0), act: Act::Write(Wr::Wild), look: Look::PlugDial(Box::new(line)) });
        let go = r.bottom(52.0).inset(2.0);
        let more = r.bottom(70.0);
        let voice = r.bottom(35.0).inset(2.0);
        let label = format!("VOICE: {}", voices::label(app.origin(), app.config.singer));
        out.push(key(voice, Act::Write(Wr::Voice), &label, app.maker.on_voice, Tone::Blue, false));
        let (busy, taken) = (app.maker.job.is_some(), app.maker.taken.is_some());
        let mut put = |i, act, label: &str, lit, dead| out.push(key(more.cell(i, 2, 2).inset(2.0), act, label, lit, Tone::Green, dead));
        put(0, Act::Write(Wr::Long), &format!("LENGTH {}", crate::studio::clock(f32::from(app.song_long()))), false, busy);
        let like = app.config.song_like.as_deref().filter(|_| app.song_like().is_some());
        put(1, Act::Write(Wr::Like), &format!("SOUND: {}", like.map_or("ITS OWN".into(), |l| cut(l, 16))), like.is_some(), busy);
        put(
            2,
            Act::Write(Wr::Fine),
            if app.config.fine { "FINE, AND SLOW" } else { "QUICK" },
            app.config.fine && app.maker.fine,
            busy || !app.maker.fine,
        );
        put(3, Act::Page(Page::Apart), "TAKE APART", false, !taken);
        r.top(4.0);
        r.bottom(4.0);
        let color = if busy { ink::AMBER } else { ink::TEXT };
        let text = if busy { app.record_next() } else { format!("{} {}", app.record_next(), app.record_sings()) };
        out.push(Widget { at: r, act: Act::Nothing, look: Look::Words { text, face: Face::Text, size: 15.0, color, middle: false } });
        let label = if busy {
            "STOP"
        } else if taken {
            "MAKE ANOTHER SONG"
        } else {
            "MAKE THE SONG"
        };
        out.push(key(go, Act::Write(Wr::Make), label, true, Tone::Amber, false));
    }

    /// Who writes the words: those there are for whoever makes the song.
    pub fn singers(app: &App, r: Rect, act: fn(usize) -> Act, out: &mut Vec<Widget>) {
        let all: &[usize] = if app.by_suno() { &[0, 3, 1, 2] } else { &[3, 1, 2] };
        let short = r.w < 560.0;
        for (n, i) in all.iter().enumerate() {
            let name = app.sing_name(*i);
            let name = if short { name.trim_end_matches(" THEM") } else { name };
            out.push(key(r.cell(n, all.len(), 1).inset(2.0), act(*i), name, app.wordsmith() == SING[*i].0, Tone::Green, false));
        }
    }

    /// The stack Claude writes from, and what came of it.
    pub fn ideas(&self, app: &App, fonts: &Fonts, mut r: Rect, out: &mut Vec<Widget>) {
        let m = &app.maker;
        let has = words::has_words(&app.script.text);
        let tabs = r.top(32.0);
        let label = format!("MY IDEAS ({})", m.ideas.len());
        out.push(key(tabs.cell(0, 2, 1).inset(2.0), Act::Write(Wr::Show(false)), &label, !m.on_words, Tone::Blue, false));
        out.push(key(
            tabs.cell(1, 2, 1).inset(2.0),
            Act::Write(Wr::Show(true)),
            if has { "THE WORDS" } else { "THE WORDS (NONE YET)" },
            m.on_words,
            Tone::Blue,
            false,
        ));
        r.top(4.0);
        if m.on_words {
            // To read and to change, so all the room is for the words.
            out.push(self.text(r.top(30.0), Field::Title, &app.title, app.focus == Some(Field::Title), "Title", fonts));
            r.top(4.0);
            return out.push(self.text(
                r,
                Field::Script,
                &app.script,
                app.focus == Some(Field::Script),
                "The words come here. You can change every line.",
                fonts,
            ));
        }
        let mut line = r.top(32.0);
        out.push(key(line.right(88.0).inset(2.0), Act::Write(Wr::Idea), "STACK IT", false, Tone::Green, m.idea.text.trim().is_empty()));
        out.push(self.text(line.inset(1.0), Field::Idea, &m.idea, app.focus == Some(Field::Idea), "An idea, then ENTER. Then the next one", fonts));
        let go = r.bottom(40.0);
        out.push(key(go.cell(0, 2, 1).inset(2.0), Act::Page(Page::Notepad), "FROM MY NOTEPAD", false, Tone::Green, false));
        let label = if m.writes() {
            "STOP WAITING"
        } else if has {
            "WRITE THEM AGAIN"
        } else {
            "WRITE THE WORDS"
        };
        out.push(key(go.cell(1, 2, 1).inset(2.0), Act::Write(Wr::Words), label, true, Tone::Amber, false));
        r.top(4.0);
        r.bottom(4.0);
        let mut say = |at, text: String, size, color| {
            out.push(Widget { at, act: Act::Nothing, look: Look::Words { text, face: Face::Text, size, color, middle: false } })
        };
        if m.writes() {
            say(r.top(26.0), "Claude is writing the words..".into(), 16.0, ink::AMBER);
        }
        let n = m.ideas.len();
        if n == 0 {
            return say(r, "Everything that comes to mind, one thing at a time: a line, a name, a feeling, how it should end. Claude writes the words from all of it.".into(), 15.0, ink::DIM);
        }
        const HIGH: f32 = 27.0;
        let fit = (r.h / HIGH) as usize;
        let more = n > fit;
        let shown = if more { fit.saturating_sub(1).max(1) } else { n };
        // The newest on top, as on any stack.
        let sheets = n.div_ceil(shown);
        let from = m.down % sheets * shown;
        for i in (0..n).rev().skip(from).take(shown) {
            let mut row = r.top(HIGH);
            let off = row.right(34.0);
            let text = m.ideas[i].lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" / ");
            row.left(6.0);
            out.push(Widget {
                at: row,
                act: Act::Nothing,
                look: Look::Words { text: cut(&text, (row.w / 7.9) as usize), face: Face::Text, size: 15.0, color: ink::BRIGHT, middle: false },
            });
            out.push(key(off.inset(1.5), Act::Write(Wr::Drop(i)), "X", false, Tone::Red, false));
        }
        if more {
            let label = format!("{} OF {n} IDEAS, SHOW THE NEXT", shown.min(n - from));
            out.push(key(r.top(HIGH).inset(1.5), Act::Write(Wr::Older), &label, false, Tone::Green, false));
        }
    }

    /// Who sings, and where they come from. It stands where the words were.
    pub fn voices(app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        let m = &app.maker;
        let who = r.top(34.0);
        let n = voices::SINGERS.len();
        for (i, name) in voices::SINGERS.iter().enumerate() {
            let act = Act::Write(Wr::Singer(i as u8));
            let name = if r.w < 520.0 { name.trim_end_matches(" TOGETHER") } else { name };
            out.push(key(who.cell(i, n, 1).inset(2.0), act, name, usize::from(app.config.singer) == i, Tone::Green, false));
        }
        r.top(4.0);
        let tabs = r.top(34.0);
        for (i, name) in voices::GROUPS.iter().enumerate() {
            let name = if r.w < 520.0 { name.split(" +").next().unwrap_or(name) } else { name };
            out.push(key(tabs.cell(i, voices::GROUPS.len(), 1).inset(2.0), Act::Write(Wr::Group(i)), name, m.group == i, Tone::Blue, false));
        }
        r.top(4.0);
        let end = r.bottom(40.0);
        r.bottom(4.0);
        out.push(key(end.inset(2.0), Act::Write(Wr::Voice), "BACK TO THE WORDS", false, Tone::Green, false));
        let all = voices::ORIGINS.iter().enumerate().filter(|o| o.1.group == m.group);
        let many = all.clone().count();
        // Where the panel is low, more beside each other, so that every name can still be read.
        let across = (3..6).find(|n| r.h / many.div_ceil(*n).max(1) as f32 >= 22.5).unwrap_or(5);
        let rows = many.div_ceil(across).max(1);
        let grid = Rect { h: r.h.min(rows as f32 * 38.0), ..r };
        for (n, (i, o)) in all.enumerate() {
            let at = grid.cell(n, across, rows).inset(2.0);
            out.push(key(at, Act::Write(Wr::Origin(i)), o.name, app.origin() == Some(o), Tone::Green, false));
        }
    }

    /// What stands where the words go, when nobody here writes them.
    pub fn no_words(&self, app: &App, mut r: Rect, out: &mut Vec<Widget>) {
        let text = match app.wordsmith() {
            Sing::Suno => {
                "Suno makes up the words and a title from what you say in 1. So say there what the song is about as well: \"a slow blues about a harbour where nobody works any more\"."
            }
            _ if app.by_suno() => "Only instruments, nobody sings.",
            _ if app.records() => {
                "Only instruments, nobody sings. With words of your own, or of Claude's, a voice made by this computer sings them. For your own voice, make it without words and record yourself in the RAP BOOTH."
            }
            _ => {
                "Only instruments. With words of your own, or of Claude's, those decide the parts of the song: verse, chorus, bridge. The band can't sing them, but you can: TO ALL TRACKS, and record your voice over it."
            }
        };
        r.top(8.0);
        out.push(Widget {
            at: r,
            act: Act::Nothing,
            look: Look::Words { text: text.into(), face: Face::Text, size: 16.0, color: ink::DIM, middle: false },
        });
    }
}

impl App {
    /// The last question of STEP BY STEP, or the page where it is all at once.
    pub fn at_the_maker(&self) -> bool {
        self.page == Page::Make || self.page == Page::Guide && self.walk.step == LAST
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_computer_makes_a_song_at_once_and_the_one_before_comes_back() {
        let mut a = App::new("/nonexistent".into(), Arc::new(|_| {}));
        a.act(Act::Page(Page::Make));
        assert!(!a.by_suno() && !a.written() && a.recipe().is_none(), "nothing goes to Suno unless somebody picks it");
        a.style.set("folk, violin");
        a.act(Act::Write(Wr::Make));
        let one = a.band.jam.clone();
        assert!(a.written() && one.band.iter().any(|m| m.who == "VIOLIN"));
        assert_eq!(a.shown().map(|o| o.act), Some(Act::Jam(Ja::Play)), "PLAY at the bottom is for this song");
        a.act(Act::Write(Wr::Make));
        assert_ne!(a.band.jam, one);
        a.act(Act::Write(Wr::Before));
        assert_eq!(a.band.jam, one);
        a.style.set("techno");
        a.act(Act::Write(Wr::Make));
        assert!(a.looped() && a.bench.song.music == "TECHNO");
        assert_eq!(a.shown().map(|o| o.act), Some(Act::Make(Make::Play)));
        a.act(Act::Write(Wr::Before));
        assert!(a.written() && a.band.jam == one);
        a.act(Act::Jam(Ja::New));
        assert!(!a.written(), "SOMETHING NEW is a tune again");
    }

    #[test]
    fn claudes_song_waits_until_somebody_comes_back_for_it() {
        let mut a = App::new("/nonexistent".into(), Arc::new(|_| {}));
        a.act(Act::Page(Page::Make));
        let which = Arc::new(AtomicBool::new(false));
        let song = || Ok(Box::new((write::song(&Want { style: "jazz".into(), title: "Mine".into(), ..Want::default() }), "[Verse]\nhey".into())));
        a.write_news(WriteNews::Answered(which.clone(), song()));
        assert!(!a.written(), "nobody asked");
        a.maker.asking = Some(which.clone());
        a.act(Act::Page(Page::Band));
        a.write_news(WriteNews::Answered(which, song()));
        assert!(a.band.jam.title.is_empty());
        a.act(Act::Page(Page::Make));
        assert_eq!(a.band.jam.title, "Mine");
        assert_eq!((a.script.text.as_str(), a.words_here()), ("[Verse]\nhey", true));
    }

    #[test]
    fn ideas_pile_up_and_become_words_for_whoever_makes_the_song() {
        let mut a = App::new("/nonexistent".into(), Arc::new(|_| {}));
        a.act(Act::Page(Page::Make));
        for i in ["the last bus", "her red coat", "the last bus", " "] {
            a.maker.idea.set(i);
            a.act(Act::Write(Wr::Idea));
        }
        assert_eq!(a.maker.ideas, ["the last bus", "her red coat"]);
        assert_eq!((a.wordsmith(), a.words_here()), (Sing::Claude, false));
        a.act(Act::Write(Wr::Drop(0)));
        assert_eq!((a.maker.ideas.len(), a.maker.idea.text.as_str()), (1, "the last bus"));
        a.script.set("[Verse]\nmine\n");
        let which = Arc::new(AtomicBool::new(false));
        a.maker.wording = Some(which.clone());
        a.write_news(WriteNews::Worded(which, Ok(("Coat".into(), "[Verse]\nred\n".into()))));
        assert_eq!((a.title.text.as_str(), a.script.text.as_str(), a.maker.on_words), ("Coat", "[Verse]\nred\n", true));
        a.script.undo();
        assert_eq!(a.script.text, "[Verse]\nmine\n", "what was there comes back");
        a.act(Act::Write(Wr::Who(2)));
        a.style.set("soul");
        assert_eq!(a.wordsmith(), Sing::Claude, "Suno sings them as well");
    }
}
