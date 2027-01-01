//! What is on the desk, and what every control does. No drawing and no window here.

use crate::apart::{Apart, ApartNews, Taken};
use crate::bench::{Bench, Make, New, SONG};
use crate::casting::{Cast, Casting};
use crate::ear::{self, Said};
use crate::editor::Editor;
use crate::guide::{Guide, Walk};
use crate::pace::Pace;
use crate::pages::{CHANGES, Change, Page, SING, STAGES, Sing};
use crate::sound::{self, Mic, Player, Recorder};
use crate::stomp::{Stomp, StompNews, Stomps};
use crate::suno::{self, Job, Money, News, To};
use decks_core::audio::{Clip, Voice};
use decks_core::files::{self, Entry as File, Kind};
use decks_core::ledger::Ledger;
use decks_core::library::{Heard, Left, Library, Song};
use decks_core::limits::Limits;
use decks_core::mood;
use decks_core::patch::{self, Material, Tool};
use decks_core::price;
use decks_core::project::{Config, Project};
use decks_core::{Entry, Fault, Level, Origin, board, words};
use serde_json::{Value, json};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

pub type Post = Arc<dyn Fn(Event) + Send + Sync>;

pub enum Event {
    Claude(Value, Sender<Value>),
    Suno(News),
    Ear(Said),
    Track(String, Result<Clip, Fault>),
    /// What was in the player before, and where.
    Back(String, usize, Result<Clip, Fault>),
    Speakers(Option<crate::speakers::Speakers>),
    Widened(Result<(PathBuf, String, Clip), Fault>),
    /// Something was made here: put it in the player, and in what plays next.
    Made(PathBuf, String, Result<Clip, Fault>),
    Plug(crate::plug::PlugNews),
    Chart(crate::charts::ChartNews),
    Rolo(crate::rolo::RoloNews),
    Jam(crate::jam::JamNews),
    Like(crate::like::LikeNews),
    Levels(crate::levels::LevelNews),
    Record(crate::records::RecordNews),
    Write(crate::maker::WriteNews),
    Booth(crate::booth::BoothNews),
    /// A new version of the desk was installed, with its number if it is another one.
    Newer(String),
    Loaded(usize, Result<(Clip, PathBuf), Fault>),
    Voiced(usize, u64, Clip),
    /// What is on a deck at another speed: made from what, and how.
    Sped(usize, Arc<Clip>, (f32, bool), Clip),
    /// A deck was saved: which, its version then, and where.
    Saved(usize, u64, Result<PathBuf, Fault>),
    Picked(Pick, Option<PathBuf>),
    /// The pads' sounds, made for this song.
    Sounds(decks_core::song::Song, decks_core::song::Sounds, Vec<Fault>),
    /// Only those that are heard first. The rest is on its way.
    First(decks_core::song::Song, decks_core::song::Sounds),
    /// New sounds for pads, and the speed of the song they came from.
    Pads(Result<(Option<f32>, Vec<New>), Fault>),
    Apart(ApartNews),
    Tracks(crate::tracks::TracksNews),
    /// Sounds to put on the tracks.
    Clips(Vec<PathBuf>),
    Stomp(StompNews),
    /// A version of a player was read, to be heard from here.
    Cast(PathBuf, usize, Result<Clip, Fault>),
    Talk(crate::talk::TalkNews),
    Fault(Fault),
}

/// The version the voice rack made, the sound before, and where in it.
type Treated = (u64, Arc<Clip>, std::ops::Range<usize>);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    /// A folder with the records of a band.
    Band,
    /// A song to take apart.
    Apart,
    /// Sounds for the tracks, many at once.
    Clips,
    Audio(usize),
    Folder,
    /// Where Claude works.
    Talk,
    /// Where to save a deck, and under what name.
    Save(usize),
    /// A song to cut into pads, or a sound for one.
    Chop,
    Pad,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field {
    Title,
    Script,
    /// Something for the stack that Claude writes from.
    Idea,
    Style,
    /// What should be different about a song.
    Wish,
    /// The words of one part of the song.
    Part,
    /// A word that isn't on any key.
    Own,
    Search,
    Plugins,
    Charts,
    Sounds,
    /// What somebody in the rap booth is thinking.
    Thought,
    /// Looks through the person's own collection.
    Music,
    /// What is wrong with a player.
    Say,
    Patch,
    Note,
    NoteName,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Load,
    Rec,
    Play,
    Save,
    Undo,
    All,
    Eject,
    Trim,
    Cut,
    Splice,
    /// The other deck's part over this one, both playing.
    Lay,
    /// Start and end of a cut, at the line.
    In,
    Out,
    /// A copy of the cut, kept as a sample. The sound on the deck stays whole.
    Keep,
    /// The same copy, put on a pad.
    ToPad,
    PlayCut,
    FadeIn,
    FadeOut,
    Level,
    Reverse,
    Voice,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Nothing,
    /// The valves in the head: how far the plugins are.
    Valves,
    Page(Page),
    /// A stage of the work: opens the page of it that was used last.
    Step(usize),
    Cast(Cast),
    Talk(crate::talk::Talk),
    /// Take the picked song to another page.
    Take(Page),
    Guide(Guide),
    /// A direction for the words, put in at the cursor.
    Cue(usize),
    Make(Make),
    /// Taking a song apart, and the grid of a pattern.
    Apart(Apart),
    /// The song on tracks.
    Tracks(crate::tracks::Tk),
    /// Whatever is heard stops, wherever it came from.
    Hush,
    /// Pedals, and the stage.
    Stomp(Stomp),
    Stage,
    Grid,
    /// The picture of the whole song.
    Strip,
    /// How fast it plays: deck A, deck B or the pattern. Then one step slower or faster.
    Speed(usize),
    SpeedStep(usize, bool),
    /// The pitch goes with the speed, as on a tape.
    Tape(usize),
    Pad(usize),
    /// A line of the song: its name, and the line itself.
    Lane(usize),
    Row(usize),
    Ruler,
    Sing(usize),
    Change(usize),
    UseFolder,
    PickFolder,
    Recent(usize),
    SignIn,
    Balance,
    Focus(Field),
    Section(usize),
    Tag(usize, usize),
    Deck(usize, Op),
    Wave(usize),
    Knob(usize),
    Rest,
    Mic,
    Channel,
    Tool(usize),
    Documented(usize),
    Arm,
    Fire,
    Send(usize),
    /// A row of the song list, counted from the top of what the search shows.
    Song(usize),
    SongPlay,
    SongStop,
    /// PLAY and STOP at the bottom, for whatever is named there.
    Go,
    Halt,
    /// What those two are for: the songs, or the page.
    Choose(bool),
    /// Everything that is heard here, louder or quieter.
    Loud(bool),
    /// True goes up the list.
    SongStep(bool),
    /// Back to what was heard before, or on.
    Hop(bool),
    /// All the songs, to choose what plays, and back to the page before.
    List,
    Seek,
    SongOpen,
    SongOff,
    /// A wide version of the picked song, as a new file.
    SongWide,
    /// Both speakers of the computer as loud as each other.
    Speakers,
    /// A new version is there, and the person knows.
    Later,
    Plug(crate::plug::Plug),
    Chart(crate::charts::Std),
    /// The box of sounds.
    Rolo(crate::rolo::Ro),
    /// The band.
    Jam(crate::jam::Ja),
    /// BAND SOUND.
    Like(crate::like::Li),
    Levels(crate::levels::Lv),
    Record(crate::records::Re),
    /// Who makes the song, and go.
    Write(crate::maker::Wr),
    Booth(crate::booth::Bo),
    Mixer(crate::mixer::Mx),
    Note(crate::notepad::Np),
    /// A pointer shows how this page works.
    Show,
    SongGet,
    SongDeck(usize),
    Sync,
    /// A row of the file list.
    File(usize),
    Place(usize),
    FileOpen,
    FileDeck(usize),
    /// Write down the notes; true splits the song into parts first.
    Score(bool),
    ScoreStop,
    Console,
}

/// Folders one key away.
/// How long an answer stays.
const ANSWER: Duration = Duration::from_secs(7);

pub const PLACES: [&str; 6] = ["UP", "PROJECT", "SAMPLES", "PARTS", "TAKES", "HOME"];

#[derive(Default)]
pub struct Files {
    pub dir: PathBuf,
    pub all: Vec<File>,
    pub picked: Option<usize>,
    pub scroll: usize,
    seen: Option<std::time::SystemTime>,
}

impl Files {
    /// Why there is nothing to see.
    pub fn nothing(&self) -> &'static str {
        match self.dir.file_name().and_then(|n| n.to_str()).filter(|_| !self.dir.is_dir()) {
            Some("samples") => "No samples in this project yet. Mark a cut on a deck and press KEEP CUT.",
            Some("parts") => "No parts in this project yet. A WHOLE SONG or ONE INSTRUMENT makes them.",
            Some("takes") => "No takes in this project yet. Recordings and saved edits go here.",
            _ => "Nothing here the desk or a music program can open.",
        }
    }
}

#[derive(Default)]
pub struct Deck {
    pub clip: Arc<Clip>,
    pub name: String,
    pub path: Option<PathBuf>,
    /// Where a drag began and where it is now, in frames.
    pub mark: (usize, usize),
    /// The line: where it plays from, and where things are put in.
    pub at: usize,
    pub version: u64,
    pub pace: Pace,
    undo: Vec<Was>,
}

/// A version of what is on a deck, for undo.
struct Was {
    clip: Arc<Clip>,
    path: Option<PathBuf>,
    pace: Pace,
}

impl Deck {
    pub fn selection(&self) -> Range<usize> {
        let n = self.clip.frames.len();
        self.mark.0.min(self.mark.1).min(n)..self.mark.0.max(self.mark.1).min(n)
    }
    /// The selection, or all of it when nothing is selected.
    fn span(&self) -> Range<usize> {
        let s = self.selection();
        if s.is_empty() { 0..self.clip.frames.len() } else { s }
    }
    fn change(&mut self, clip: Clip) {
        let clip = std::mem::replace(&mut self.clip, Arc::new(clip));
        // What is made at another speed has that as its own speed from then on.
        self.undo.push(Was { clip, path: self.path.take(), pace: std::mem::take(&mut self.pace) });
        // Old versions are kept for undo, up to about 400 MB.
        while self.undo.len() > 1 && self.undo.iter().map(|c| c.clip.frames.len() * 8).sum::<usize>() > 400 << 20 {
            self.undo.remove(0);
        }
        self.touched();
    }
    /// The same sound at another speed. The marks are the caller's to move. Going from one speed to
    /// the next is one step for undo, and going back to its own speed is none.
    pub fn at_pace(&mut self, own: Arc<Clip>, how: (f32, bool), clip: Clip) {
        let same = |w: &Was| Arc::ptr_eq(&w.clip, &own);
        if how.0 == 1.0 {
            let was = self.undo.pop_if(|w| same(w));
            self.clip = own;
            self.pace = Pace::at_rest(how.1);
            self.version += 1;
            self.path = was.and_then(|w| w.path);
            return;
        }
        if self.pace.is_own() {
            let was = Pace::at_rest(how.1);
            self.undo.push(Was { clip: self.clip.clone(), path: self.path.take(), pace: was });
        }
        self.clip = Arc::new(clip);
        self.pace = Pace::of(own, how);
        self.version += 1;
        self.path = None;
    }
    fn touched(&mut self) {
        self.version += 1;
        self.path = None;
        let n = self.clip.frames.len();
        self.mark = (self.mark.0.min(n), self.mark.1.min(n));
        self.at = self.at.min(n);
    }
}

pub struct Track {
    pub id: String,
    pub title: String,
    pub clip: Arc<Clip>,
    /// Where to carry on after a pause.
    pub at: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wire {
    Out,
    Waiting,
    On,
}

pub struct KnobSpec {
    pub name: &'static str,
    pub low: f32,
    pub high: f32,
    pub get: fn(&mut Voice) -> &mut f32,
    pub show: fn(f32) -> String,
}

pub const KNOBS: [KnobSpec; 7] = [
    KnobSpec {
        name: "LOW CUT",
        low: 0.0,
        high: 400.0,
        get: |v| &mut v.low_cut,
        show: |v| if v < 20.0 { "OFF".into() } else { format!("{v:.0} HZ") },
    },
    KnobSpec { name: "GATE", low: 0.0, high: 1.0, get: |v| &mut v.gate, show: |v| format!("{:.0} %", v * 100.0) },
    KnobSpec { name: "WARMTH", low: -12.0, high: 12.0, get: |v| &mut v.warmth, show: |v| format!("{v:+.1} DB") },
    KnobSpec { name: "PRESENCE", low: -12.0, high: 12.0, get: |v| &mut v.presence, show: |v| format!("{v:+.1} DB") },
    KnobSpec { name: "SQUEEZE", low: 0.0, high: 1.0, get: |v| &mut v.squeeze, show: |v| format!("{:.0} %", v * 100.0) },
    KnobSpec { name: "PITCH", low: -12.0, high: 12.0, get: |v| &mut v.pitch, show: |v| format!("{v:+.1} ST") },
    KnobSpec { name: "GAIN", low: -24.0, high: 24.0, get: |v| &mut v.gain, show: |v| format!("{v:+.1} DB") },
];

pub struct App {
    pub project: Option<Project>,
    /// The folder waiting for a yes, when there is no project.
    pub folder: PathBuf,
    pub config: Config,
    pub console: Vec<Entry>,
    pub console_back: usize,
    pub title: Editor,
    pub script: Editor,
    pub style: Editor,
    pub wish: Editor,
    pub page: Page,
    pub sing: Sing,
    pub change: Change,
    /// The song picked before this one, for mixing two.
    pub other: Option<String>,
    pub patch: Editor,
    pub focus: Option<Field>,
    pub bench: Bench,
    pub apart: Taken,
    pub tracks: crate::tracks::Tracks,
    /// What the voice rack worked on last, on each deck: the version it made, the sound before, and where.
    treated: [Option<Treated>; 2],
    pub stomps: Stomps,
    pub casting: Casting,
    pub talking: crate::talk::Talking,
    /// The page used last in each stage.
    pub steps: [Page; STAGES.len()],
    pub decks: [Deck; 2],
    pub active: usize,
    pub voice: Voice,
    pub tags: Vec<String>,
    pub avoid: Vec<String>,
    pub respell: Vec<(String, String)>,
    pub walk: Walk,
    pub part: Editor,
    pub own: Editor,
    /// Text on its way to the clipboard.
    pub copying: Option<String>,
    pub player: Option<Player>,
    pub recorder: Option<Recorder>,
    pub mics: Vec<Mic>,
    pub mic: usize,
    pub channel: usize,
    pub wire: Wire,
    pub tools: Vec<Tool>,
    pub tool: Option<usize>,
    pub credits: Option<i64>,
    pub armed: bool,
    pub firing: bool,
    /// The picked song's id.
    pub song: Option<String>,
    pub library: Library,
    /// Made while another song was playing. It comes next.
    fresh: Option<String>,
    heard: Heard,
    left: Left,
    left_at: Instant,
    /// Choosing what plays, and the page to go back to.
    pub listing: Option<Page>,
    /// Being read, to play.
    awaited: Option<String>,
    pub update: crate::update::Update,
    pub plugs: crate::plug::Plugs,
    pub charts: crate::charts::Charts,
    /// The keys at the bottom are for the songs, though the page has something of its own.
    pub strip_song: bool,
    /// How loud the computer has its speakers, and when that was last asked.
    pub speakers: (Option<crate::speakers::Speakers>, Option<Instant>),
    /// A stereo version is being made.
    pub widening: bool,
    pub booth: crate::booth::Booth,
    pub notepad: crate::notepad::Notepad,
    pub rolo: crate::rolo::Rolo,
    pub band: crate::jam::Band,
    pub like: crate::like::Like,
    pub levels: crate::levels::Levels,
    pub records: crate::records::Records,
    pub maker: crate::maker::Maker,
    pub search: Editor,
    pub song_scroll: usize,
    pub syncing: bool,
    /// The song in the player.
    pub track: Option<Track>,
    /// The song that would use up a download, waiting for a second press.
    pub locked: Option<String>,
    pub costs: Value,
    pub downloads: Option<i64>,
    pub files: Files,
    /// The listener, while it works.
    pub ear: Option<ear::Work>,
    /// The splitter isn't here yet, and a second press fetches it.
    pub ear_asked: bool,
    /// What the mouse is over.
    pub hover: Option<Act>,
    /// What the desk said to the last press. It is shown in large letters for a while.
    pub answer: Option<(Instant, Entry)>,
    /// How many lines the log ever had.
    said: usize,
    /// Songs being made, and when to look at them next.
    making: Vec<(String, Instant)>,
    looked: Instant,
    /// When Claude's limits and the folder on show were last read.
    read: Instant,
    /// The last call that got no answer: tool, arguments without the key, and the key.
    lost: Option<(String, Value, String)>,
    sent: Option<(String, Value, String)>,
    pub ledger: Ledger,
    pub limits: Limits,
    pub changed: Option<Instant>,
    pub raise: bool,
    warned: [u8; 2],
    waiting: Option<Sender<Value>>,
    jobs: Option<Sender<Job>>,
    socket: Option<PathBuf>,
    pub(crate) post: Post,
}

/// An MP3 is made by ffmpeg, beside the target, and only moved there when whole.
fn convert(clip: &Clip, path: &Path) -> Result<(), Fault> {
    let end = path.extension().and_then(|e| e.to_str()).unwrap_or("mp3").to_lowercase();
    let dir = path.parent().unwrap_or(Path::new("/"));
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let part = |end: &str| dir.join(format!(".sue-no-decks-{name}.{end}"));
    let (wav, out) = (part("wav"), part(&end));
    let made = clip.save(&wav).and_then(|()| {
        let run = decks_core::audio::ffmpeg()
            .args(["-y", "-i"])
            .arg(&wav)
            .args(["-b:a", "320k"])
            .arg(&out)
            .output()
            .map_err(|e| Fault::deck(format!("Saving as {end} needs ffmpeg: {e}. A name ending in .wav always works")))?;
        if !run.status.success() {
            return Err(Fault::deck(format!("ffmpeg couldn't save it: {}", String::from_utf8_lossy(&run.stderr).trim())));
        }
        std::fs::rename(&out, path).map_err(|e| Fault::deck(format!("Can't save {}: {e}", path.display())))
    });
    let _ = (std::fs::remove_file(&wav), std::fs::remove_file(&out));
    made
}

fn last_mic() -> PathBuf {
    decks_core::data_dir().join("microphone")
}

impl App {
    pub fn new(folder: PathBuf, post: Post) -> App {
        let (config, fault) = match Config::load() {
            Ok(c) => (c, None),
            Err(f) => (Config::default(), Some(f)),
        };
        let mut app = App {
            project: None,
            folder,
            config,
            console: Vec::new(),
            console_back: 0,
            title: Editor::line(""),
            script: Editor::page(""),
            style: Editor::line(""),
            wish: Editor::page(""),
            page: Page::Start,
            sing: Sing::Suno,
            change: Change::Tell,
            other: None,
            patch: Editor::page(""),
            focus: None,
            bench: Bench::default(),
            stomps: Stomps::default(),
            casting: Casting::default(),
            talking: Default::default(),
            steps: STAGES.map(|s| s.1[0]),
            apart: Taken::default(),
            tracks: Default::default(),
            treated: Default::default(),
            decks: Default::default(),
            active: 0,
            voice: Voice::default(),
            tags: Vec::new(),
            avoid: Vec::new(),
            respell: Vec::new(),
            walk: Walk::default(),
            part: Editor::page(""),
            own: Editor::line(""),
            copying: None,
            player: None,
            recorder: None,
            mics: Vec::new(),
            mic: 0,
            channel: 0,
            wire: Wire::Out,
            tools: Vec::new(),
            tool: None,
            credits: None,
            armed: false,
            firing: false,
            song: None,
            library: Library::load(),
            fresh: None,
            heard: Default::default(),
            left: Left::default(),
            left_at: Instant::now(),
            listing: None,
            awaited: None,
            update: crate::update::Update::new(),
            plugs: Default::default(),
            charts: Default::default(),
            strip_song: false,
            speakers: (None, None),
            widening: false,
            booth: Default::default(),
            notepad: Default::default(),
            rolo: Default::default(),
            band: Default::default(),
            maker: Default::default(),
            records: Default::default(),
            like: Default::default(),
            levels: Default::default(),
            search: Editor::line(""),
            song_scroll: 0,
            syncing: false,
            track: None,
            locked: None,
            costs: Value::Null,
            downloads: None,
            files: Files::default(),
            ear: None,
            ear_asked: false,
            hover: None,
            answer: None,
            said: 0,
            making: Vec::new(),
            looked: Instant::now(),
            read: Instant::now().checked_sub(Duration::from_secs(9)).unwrap_or_else(Instant::now),
            lost: None,
            sent: None,
            ledger: Ledger::load(),
            limits: Limits::default(),
            changed: None,
            raise: false,
            warned: [0; 2],
            waiting: None,
            jobs: None,
            socket: None,
            post,
        };
        if let Some(f) = fault {
            app.fault(f);
        }
        app
    }

    pub fn say(&mut self, origin: Origin, level: Level, text: impl Into<String>) {
        self.console.push(Entry::new(origin, level, text));
        self.said += 1;
        if self.console.len() > 1000 {
            self.console.drain(..200);
        }
        self.console_back = 0;
    }

    pub fn fault(&mut self, f: Fault) {
        self.say(f.origin, Level::Fault, f.text);
    }

    /// Do what a key says. If the desk has something to say to that, it is put where it can't be missed:
    /// a press that only shows in the log looks as if it did nothing.
    pub fn press(&mut self, act: Act) {
        let was = self.said;
        self.answer = None;
        self.act(act);
        if let Some(e) = self.console.last().filter(|e| e.origin == Origin::Deck && self.said != was) {
            self.answer = Some((Instant::now(), e.clone()));
        }
    }

    fn keep_mic(&self) {
        // Only a convenience for the next project, so it doesn't matter if this can't be written.
        if let Some(m) = self.mics.get(self.mic) {
            let _ = decks_core::write_file(&last_mic(), format!("{} {}\n", m.id, self.channel).as_bytes(), false);
        }
    }

    pub fn deck_says(&mut self, text: impl Into<String>) {
        self.say(Origin::Deck, Level::Info, text);
    }

    /// Open the folder if it is a project. If not, the desk asks about it.
    pub fn begin(&mut self) {
        match Project::open(&self.folder) {
            Ok(Some(p)) => self.enter(p),
            Ok(None) => {}
            Err(f) => self.fault(f),
        }
        self.player_back();
    }

    /// The player as it was when the desk was closed, or else what is on top of the list. It doesn't start.
    fn player_back(&mut self) {
        if cfg!(test) {
            return;
        }
        self.left = Left::read(&decks_core::data_dir());
        self.heard = self.left.heard.clone();
        let was = Some(self.left.song.clone()).filter(|id| self.library.is_here(id));
        let at = if was.is_some() { self.left.at } else { 0 };
        let Some(id) = was.or_else(|| self.library.next.iter().map(|s| s.id.clone()).find(|id| self.library.is_here(id))) else { return };
        self.song = Some(id.clone());
        let (post, path) = (self.post.clone(), self.library.file(&id));
        std::thread::spawn(move || post(Event::Back(id, at, Clip::load(&path))));
    }

    /// What is in the player, kept for the next time.
    fn leave(&mut self) {
        let Some(t) = self.track.as_ref().filter(|_| !cfg!(test)) else { return };
        let at = self.player.as_ref().filter(|p| p.deck == 2).map_or(t.at, |p| p.at());
        let now = Left { song: t.id.clone(), at, heard: self.heard.clone() };
        if now != self.left {
            self.left = now;
            if let Err(f) = self.left.save(&decks_core::data_dir()) {
                self.fault(f);
            }
        }
    }

    fn enter(&mut self, p: Project) {
        self.config.remember(&p.root);
        if let Err(f) = self.config.save() {
            self.fault(f);
        }
        self.title = Editor::line(&p.prefs.title);
        self.script = Editor::page(&p.prefs.script);
        self.style = Editor::line(&p.prefs.style);
        self.wish = Editor::page(&p.prefs.wish);
        self.bench.song = p.prefs.song.clone();
        (self.avoid, self.respell) = (p.prefs.avoid.clone(), p.prefs.respell.clone());
        self.maker.ideas = p.prefs.ideas.clone();
        self.sing = match (p.prefs.script.trim().is_empty(), p.prefs.ideas.is_empty()) {
            (_, false) => Sing::Claude,
            (true, _) => Sing::Suno,
            _ => Sing::Mine,
        };
        self.maker.on_words = words::has_words(&p.prefs.script);
        (self.voice, self.tags, self.channel) = (p.prefs.voice, p.prefs.tags.clone(), p.prefs.mic_channel);
        // The song on the pads was saved with a mood of its own.
        self.bench.felt = self.tags.iter().find_map(|t| mood::named(&words::split(t).2)).map_or("", |m| m.name);
        self.mics = sound::mics();
        let find = |id: &str| self.mics.iter().position(|m| m.id == id);
        self.mic = match find(&p.prefs.mic) {
            Some(i) => i,
            // A new project begins with the input that was chosen last, in any of them.
            None => {
                let last = std::fs::read_to_string(last_mic()).unwrap_or_default();
                let (id, channel) = last.trim().rsplit_once(' ').unwrap_or_default();
                find(id).inspect(|_| self.channel = channel.parse().unwrap_or(0)).unwrap_or(0)
            }
        };
        self.deck_says(format!("Project {} is on the desk", p.name()));
        for (i, path) in [&p.prefs.deck_a, &p.prefs.deck_b].into_iter().enumerate() {
            if let Some(path) = path {
                self.load(i, p.root.join(path));
            }
        }
        let post = self.post.clone();
        let link = decks_link::listen(&p.root, move |v| {
            let (tx, rx) = std::sync::mpsc::channel();
            post(Event::Claude(v, tx));
            rx.recv().unwrap_or_else(|_| json!({ "fault": "[DECK] The deck was closed" }))
        });
        match link {
            Ok(s) => self.socket = Some(s),
            Err(f) => self.fault(f),
        }
        let root = p.root.clone();
        self.project = Some(p);
        self.go(&root);
        let jobs = suno::start(self.config.credentials(), self.post.clone());
        let _ = jobs.send(Job::Connect);
        self.jobs = Some(jobs);
        self.wire = Wire::Waiting;
        self.tick();
    }

    pub fn touch(&mut self) {
        self.changed.get_or_insert_with(Instant::now);
    }

    pub fn save(&mut self) {
        self.changed = None;
        let near = |root: &Path, d: &Deck| d.path.as_ref().map(|p| p.strip_prefix(root).map_or_else(|_| p.clone(), Path::to_path_buf));
        let Some(p) = &mut self.project else { return };
        p.prefs.title = self.title.text.clone();
        p.prefs.script = self.script.text.clone();
        p.prefs.style = self.style.text.clone();
        p.prefs.wish = self.wish.text.clone();
        p.prefs.ideas = self.maker.ideas.clone();
        p.prefs.song = self.bench.song.clone();
        p.prefs.tags = self.tags.clone();
        (p.prefs.avoid, p.prefs.respell) = (self.avoid.clone(), self.respell.clone());
        p.prefs.voice = self.voice;
        p.prefs.mic = self.mics.get(self.mic).map(|m| m.id.clone()).unwrap_or_default();
        p.prefs.mic_channel = self.channel;
        p.prefs.deck_a = near(&p.root, &self.decks[0]);
        p.prefs.deck_b = near(&p.root, &self.decks[1]);
        if let Err(f) = p.save() {
            self.fault(f);
        }
    }

    /// Keep everything, including edits nobody saved, then let go of the socket.
    pub fn quit(&mut self) {
        self.ear = None;
        self.apart.stop();
        if self.recorder.is_some() {
            self.stop_recording();
        }
        for i in 0..2 {
            if self.decks[i].path.is_none() && !self.decks[i].clip.is_empty() {
                self.keep(i);
            }
        }
        self.save();
        self.save_notes();
        self.save_table();
        self.leave();
        if let Some(s) = self.socket.take() {
            let _ = std::fs::remove_file(s);
        }
    }

    /// Regular housekeeping. Returns when it next needs to run.
    pub fn tick(&mut self) -> Duration {
        self.wire();
        self.follow_sound();
        if self.left_at.elapsed() > Duration::from_secs(5) {
            self.left_at = Instant::now();
            self.leave();
        }
        if let Some(p) = self.player.take_if(|p| p.done()) {
            if let Some(k) = self.decks.get_mut(p.deck) {
                // Back to where it can be heard again.
                let cut = k.selection();
                // On the mix the line stays at the end: that is where the next piece goes.
                k.at = if !cut.is_empty() && p.end == cut.end {
                    cut.start
                } else if p.deck == 1 {
                    p.end
                } else {
                    0
                };
            }
            match p.deck {
                2 => {
                    self.track.iter_mut().for_each(|t| t.at = 0);
                    self.play_on();
                }
                SONG => self.bench.at = 0.0,
                crate::apart::WHOLE => self.apart.song_at = 0.0,
                _ => {}
            }
        }
        self.bench.finger.take_if(|p| p.done());
        let mut stopped = None;
        for p in [&mut self.player, &mut self.bench.finger] {
            if p.as_mut().is_some_and(Player::stuck) {
                match p.take().map(|p| p.again()) {
                    Some(Ok(n)) => *p = Some(n),
                    Some(Err(f)) => stopped = Some(f),
                    None => {}
                }
            }
        }
        if let Some(f) = stopped {
            self.fault(f);
        }
        // Songs take a minute or two to make, so look now and then, for ten minutes at most.
        self.making.retain(|m| m.1.elapsed() < Duration::from_secs(600));
        if !self.making.is_empty() && self.looked.elapsed() > Duration::from_secs(15) {
            self.looked = Instant::now();
            self.job(Job::Check(self.making.iter().map(|m| m.0.clone()).collect()));
        }
        if self.recorder.as_ref().is_some_and(Recorder::ended) {
            self.stop_recording();
            self.fault(Fault::deck("The microphone stopped by itself"));
        }
        self.singing();
        self.rapping();
        if self.player.is_some() && self.speakers.1.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
            self.speakers.1 = Some(Instant::now());
            let post = self.post.clone();
            std::thread::spawn(move || post(Event::Speakers(crate::speakers::look())));
        }
        self.make_speed();
        self.tick_table();
        self.tick_chart();
        self.tick_band();
        self.tick_notes();
        self.tick_plug();
        self.tick_levels();
        if self.changed.is_some_and(|t| t.elapsed() > Duration::from_secs(2)) {
            self.save();
        }
        if self.read.elapsed() > Duration::from_secs(1) {
            (self.limits, self.read) = (Limits::load(), Instant::now());
            if let Some(file) = self.update.look() {
                let post = self.post.clone();
                std::thread::spawn(move || post(Event::Newer(crate::update::number(&file))));
            }
            self.look();
            self.look_cast();
        }
        for (i, (name, g)) in [("5-hour", self.limits.five_hour), ("weekly", self.limits.week)].into_iter().enumerate() {
            let used = g.map_or(0.0, |g| g.used);
            let step = [75.0, 90.0, 100.0].iter().filter(|s| used >= **s).count() as u8;
            if step > self.warned[i] {
                self.say(Origin::Claude, Level::Warn, format!("{used:.0}% of the {name} Claude allowance is used"));
            }
            self.warned[i] = step;
        }
        // The answer to the last press makes way again.
        let shown = self.answer.as_ref().map(|a| ANSWER.saturating_sub(a.0.elapsed()));
        if shown == Some(Duration::ZERO) {
            self.answer = None;
        }
        let wait = if self.moving() {
            crate::FRAME
        } else if self.changed.is_some() || self.tracks.unsaved() || !self.notepad.saved() {
            Duration::from_secs(1)
        } else if self.ear.is_some() {
            Duration::from_secs(2)
        } else if !self.making.is_empty() {
            Duration::from_secs(5)
        } else {
            Duration::from_secs(10)
        };
        shown.filter(|s| *s > Duration::ZERO).map_or(wait, |s| wait.min(s))
    }

    pub fn set_loud(&self) {
        // In even steps for the ear.
        let part = f32::from(10 - self.config.quieter.min(10)) / 10.0;
        crate::sound::set_loud(part * part);
    }

    /// What is heard, if it isn't the song in the player.
    pub fn other_sound(&self) -> Option<String> {
        let p = self.player.as_ref().filter(|p| p.deck != 2)?;
        Some(match p.deck {
            d @ (0 | 1) => {
                let name = self.decks[d].path.as_ref().and_then(|p| p.file_stem()).map(|n| format!(": {}", n.to_string_lossy()));
                format!("DECK {}{}", ["A", "B"][d], name.unwrap_or_default())
            }
            crate::bench::SONG => "The song you are building".into(),
            crate::charts::CHART => self.charts.now.as_ref().map_or("The band".into(), |w| format!("The band: {}", w.chart.title)),
            crate::booth::BOOTH => "Your rap".into(),
            crate::jam::BAND => self.band_name(),
            crate::like::LIKE => self.like_name(),
            crate::plug::PLUG => "A sound through the plugin".into(),
            crate::apart::WHOLE => "The song that was taken apart".into(),
            _ => "What you are trying out".into(),
        })
    }

    /// Jump to a part of whatever is heard, or of the song in the player.
    pub fn jump(&mut self, part: f32) {
        if let Some(p) = self.player.as_ref().filter(|p| p.deck != 2) {
            match p.jump(part) {
                Ok(p) => self.player = Some(p),
                Err(f) => self.fault(f),
            }
            return;
        }
        if self.shown().is_some() {
            return self.place(part);
        }
        let Some(track) = &mut self.track else { return };
        track.at = (f64::from(part) * track.clip.frames.len() as f64) as usize;
        let to = track.at;
        if self.player.is_some() {
            self.play_track(to);
        }
    }

    /// The keys at the bottom go with what is heard.
    pub fn follow_sound(&mut self) {
        if let Some(p) = &self.player {
            self.strip_song = p.deck == 2;
        }
    }

    pub fn sounding(&self) -> bool {
        self.player.is_some() || self.bench.finger.is_some()
    }

    /// Stop what is heard, and go on from there next time.
    fn hush(&mut self) {
        self.bench.finger = None;
        self.table_stays();
        let Some(at) = self.player.as_ref().map(|p| (p.deck, p.at())) else { return };
        match at.0 {
            d @ (0 | 1) => self.decks[d].at = at.1,
            2 => self.track.iter_mut().for_each(|t| t.at = at.1),
            SONG => self.bench.at = self.beat(),
            crate::apart::WHOLE => self.apart.song_at = self.song_line().0,
            crate::jam::BAND => self.band.at = at.1 as f32 / decks_core::audio::RATE as f32,
            crate::like::LIKE => self.like.at = at.1 as f32 / decks_core::audio::RATE as f32,
            crate::booth::BOOTH => self.booth.at = at.1 as f32 / decks_core::audio::RATE as f32,
            _ => {}
        }
        self.player = None;
    }

    /// Something is heard or recorded, so the picture has to keep up.
    pub fn moving(&self) -> bool {
        self.player.is_some() || self.recorder.is_some() || self.bench.finger.is_some() || self.plugs_warm()
    }

    pub fn style_text(&self) -> String {
        words::style(&self.tags, &self.style.text)
    }

    /// The words with the tricky ones written as they sound. Only Suno gets this.
    pub fn sung_script(&self) -> String {
        words::sung(&self.script.text, &self.respell)
    }

    pub fn field(&mut self, f: Field) -> &mut Editor {
        match f {
            Field::Title => &mut self.title,
            Field::Script => &mut self.script,
            Field::Idea => &mut self.maker.idea,
            Field::Style => &mut self.style,
            Field::Wish => &mut self.wish,
            Field::Part => &mut self.part,
            Field::Own => &mut self.own,
            Field::Search => &mut self.search,
            Field::Plugins => &mut self.plugs.search,
            Field::Charts => &mut self.charts.search,
            Field::Sounds => &mut self.rolo.search,
            Field::Thought => &mut self.booth.thought,
            Field::Music => &mut self.apart.search,
            Field::Say => &mut self.casting.words,
            Field::Patch => &mut self.patch,
            Field::Note => {
                let n = &mut self.notepad;
                &mut n.tabs[n.at].text
            }
            Field::NoteName => {
                let n = &mut self.notepad;
                &mut n.tabs[n.at].name
            }
        }
    }

    /// Something that would be sent has changed, so the safety goes back on.
    pub fn edited(&mut self) {
        self.armed = false;
        self.feel();
        // Whoever starts writing means to write the words.
        if self.focus == Some(Field::Script) && self.wordsmith() != Sing::Claude && !self.script.text.trim().is_empty() {
            self.sing = Sing::Mine;
        }
        self.touch();
    }

    // ---- the controls ---------------------------------------------------------

    pub fn act(&mut self, act: Act) {
        self.act_on(act);
        self.follow_sound();
    }

    fn act_on(&mut self, act: Act) {
        match act {
            Act::Page(p) => self.turn(p),
            Act::Step(i) => self.turn(self.steps[i]),
            Act::Cast(a) => self.cast(a),
            Act::Talk(t) => self.talk(t),
            Act::Take(p) => self.take(p),
            Act::Guide(g) => self.guide(g),
            Act::Cue(i) => {
                let start = self.script.selection().start;
                let lead = if start == 0 || self.script.text[..start].ends_with('\n') { "" } else { "\n" };
                self.script.insert(&format!("{lead}[{}]\n", board::CUES[i]));
                self.focus = Some(Field::Script);
                self.edited();
            }
            Act::Make(m) => self.make(m),
            Act::Apart(a) => self.apart(a),
            Act::Tracks(a) => self.table(a),
            Act::Hush => self.hush(),
            Act::Stomp(a) => self.stomp(a),
            Act::SpeedStep(d, up) => {
                let now = (self.speed(d) * 100.0).round();
                self.set_speed(d, (now + if up { 1.0 } else { -1.0 }) / 100.0);
            }
            Act::Tape(d) => self.set_tape(d),
            Act::Pad(i) => self.tap(i),
            Act::Lane(i) => self.quiet(i),
            Act::Sing(i) => {
                self.sing = SING[i].0;
                self.armed = false;
            }
            Act::Change(i) => {
                self.change = CHANGES[i].0;
                self.armed = false;
            }
            Act::UseFolder => match Project::create(&self.folder) {
                Ok(p) => self.enter(p),
                Err(f) => self.fault(f),
            },
            Act::PickFolder => self.pick(Pick::Folder),
            Act::Recent(i) => {
                if let Some(r) = self.config.recent.get(i).cloned() {
                    self.folder = r;
                    self.begin();
                }
            }
            Act::SignIn if self.wire == Wire::On => self.say(Origin::Deck, Level::Good, "You are signed in to Suno"),
            Act::SignIn => {
                let Some(jobs) = self.jobs.clone() else { return };
                self.wire = Wire::Waiting;
                self.deck_says("Suno's sign-in page is opening in your browser");
                suno::sign_in(self.config.credentials(), jobs, self.post.clone());
            }
            Act::Balance => self.job(Job::Balance),
            Act::Section(i) => {
                let mark = format!("[{}]\n", board::SECTIONS[i]);
                let start = self.script.selection().start;
                let text = &self.script.text[..start];
                let lead = if text.is_empty() || text.ends_with("\n\n") {
                    ""
                } else if text.ends_with('\n') {
                    "\n"
                } else {
                    "\n\n"
                };
                self.script.insert(&format!("{lead}{mark}"));
                self.focus = Some(Field::Script);
                self.edited();
            }
            Act::Tag(b, i) => {
                let word = board::BANKS[b].words[i];
                if self.tags.iter().any(|t| words::split(t).2 == word) {
                    self.tags.retain(|t| words::split(t).2 != word);
                } else {
                    self.tags.push(word.into());
                    if word == "no vocals" {
                        self.sing = Sing::Nobody;
                    }
                }
                self.edited();
            }
            Act::Deck(d, op) => {
                // What goes into the mix comes from the other one, and work goes on there.
                if !matches!(op, Op::Splice | Op::Lay) || self.page == Page::Whole {
                    self.active = d;
                }
                if let Err(f) = self.operate(d, op) {
                    self.fault(f);
                }
            }
            Act::Rest => {
                self.voice = Voice::default();
                self.touch();
            }
            Act::Mic => {
                let was = self.mics.get(self.mic).map(|m| m.id.clone());
                self.mics = sound::mics();
                let at = self.mics.iter().position(|m| Some(&m.id) == was.as_ref()).map_or(0, |i| i + 1);
                self.mic = at % self.mics.len().max(1);
                match self.mics.get(self.mic).cloned() {
                    Some(m) => {
                        self.channel = usize::from(m.channels != 2);
                        self.deck_says(format!("Input: {}", m.name));
                    }
                    None => self.fault(Fault::deck("No microphone or line in found")),
                }
                self.keep_mic();
                self.touch();
            }
            Act::Channel => {
                let n = self.mics.get(self.mic).map_or(1, |m| m.channels);
                self.channel = (self.channel + 1) % (n + 1);
                self.keep_mic();
                self.touch();
            }
            Act::Tool(i) => self.choose(i),
            Act::Documented(i) => {
                let name = board::DOCUMENTED[i];
                self.deck_says(format!("{name}: Suno lists this. Sign in and the board shows the real controls"));
            }
            Act::Arm => {
                if !self.armed
                    && let Err(need) = self.plug_in()
                {
                    return self.fault(Fault::deck(need));
                }
                if self.tool.and_then(|i| self.tools.get(i)).is_none() {
                    self.fault(Fault::deck("Pick something on the Suno board first"));
                } else {
                    self.armed = !self.armed;
                    if self.armed {
                        self.say(Origin::Deck, Level::Warn, "Armed for one SEND. Any change puts the safety back on");
                    }
                }
            }
            Act::Fire => {
                if let Err(f) = self.fire() {
                    self.fault(f);
                }
            }
            Act::Send(d) => {
                let (name, clip) = (self.decks[d].name.clone(), self.decks[d].clip.clone());
                if clip.is_empty() {
                    return self.fault(Fault::deck(format!("Deck {} is empty", ["A", "B"][d])));
                }
                let title = if self.title.text.trim().is_empty() { name } else { self.title.text.clone() };
                match clip.wav() {
                    Ok(wav) => {
                        self.deck_says(format!("Uploading deck {} to Suno as \"{title}\"", ["A", "B"][d]));
                        self.job(Job::Upload { title, wav });
                    }
                    Err(f) => self.fault(f),
                }
            }
            Act::Song(i) => {
                let song = self.songs().get(i).map(|s| s.id.clone());
                if song != self.song {
                    self.other = std::mem::replace(&mut self.song, song);
                }
                (self.locked, self.armed, self.active) = (None, false, 2);
                // Whoever came to choose what plays has chosen.
                let now = self.awaited.as_ref().or(self.track.as_ref().filter(|_| self.player.as_ref().is_some_and(|p| p.deck == 2)).map(|t| &t.id));
                if self.listing.is_some()
                    && let Some(id) = self.song.clone().filter(|id| now != Some(id))
                {
                    if self.library.is_here(&id) {
                        self.play_this(id);
                    } else {
                        self.play_song();
                    }
                }
            }
            Act::SongStep(back) => self.step(back),
            Act::Hop(back) => self.hop(back),
            Act::List => self.flip_list(),
            Act::SongPlay => self.play_song(),
            Act::Go => self.play(),
            Act::Halt => self.halt(),
            Act::Choose(songs) => self.play_for(songs),
            Act::SongStop => {
                if self.player.as_ref().is_some_and(|p| p.deck == 2) {
                    self.player = None;
                }
                if let Some(t) = &mut self.track {
                    t.at = 0;
                }
            }
            Act::Loud(up) => {
                let now = self.config.quieter;
                self.config.quieter = if up { now.saturating_sub(1) } else { (now + 1).min(10) };
                self.set_loud();
                // Tests leave the person's own settings alone.
                if cfg!(not(test))
                    && let Err(f) = self.config.save()
                {
                    self.fault(f);
                }
            }
            Act::Plug(a) => self.plug(a),
            Act::Chart(a) => self.chart(a),
            Act::Rolo(a) => self.rolo(a),
            Act::Jam(a) => self.jam(a),
            Act::Like(a) => self.like_act(a),
            Act::Levels(a) => self.levels_act(a),
            Act::Record(a) => self.records_act(a),
            Act::Write(a) => self.write(a),
            Act::Booth(a) => self.booth(a),
            Act::Mixer(a) => self.mixer(a),
            Act::Note(a) => self.note(a),
            // The window does that.
            Act::Show => {}
            Act::Later => self.update.ready = None,
            Act::Valves => self.act(Act::Page(Page::Plugins)),
            Act::SongOff => {
                let Some(id) = self.song.take_if(|id| self.library.is_mine(id)) else { return };
                self.armed = false;
                if self.track.as_ref().is_some_and(|t| t.id == id) {
                    self.player.take_if(|p| p.deck == 2);
                    self.track = None;
                }
                match self.library.not_next(&id) {
                    Ok(()) => self.deck_says("Off the list. The file is still in its folder"),
                    Err(f) => self.fault(f),
                }
            }
            Act::SongWide => self.widen(),
            Act::Speakers => {
                let Some(s) = self.speakers.0 else { return };
                let to = s.even();
                if crate::speakers::set(to) {
                    self.speakers.0 = crate::speakers::look();
                    self.say(Origin::Deck, Level::Good, format!("Both speakers are at {to}% now. They were at {}% and {}%", s.left, s.right));
                } else {
                    self.fault(Fault::deck("The computer didn't let the desk change its speakers. Its own sound settings can"));
                }
            }
            Act::SongOpen => match self.picked().map(|s| s.url.clone()) {
                Some(url) if url.starts_with("https://suno.com/") => {
                    if let Err(e) = suno::browse(&url) {
                        self.fault(Fault::deck(format!("Can't open your browser: {e}")));
                    }
                }
                _ => self.fault(Fault::deck("Pick a song in the list first")),
            },
            Act::SongGet => {
                let sure = self.locked.is_some() && self.locked == self.song;
                self.want(To::Keep, sure);
            }
            Act::SongDeck(d) => self.want(To::Deck(d), false),
            Act::Sync => {
                self.deck_says("Reading your whole song list from Suno");
                self.sync(true);
            }
            Act::File(i) => {
                let Some(f) = self.files.all.get(i) else { return };
                if f.kind == Kind::Folder {
                    let to = f.path.clone();
                    self.go(&to);
                } else {
                    self.files.picked = Some(i);
                }
            }
            Act::Place(i) => {
                let Some(root) = self.project.as_ref().map(|p| p.root.clone()) else { return };
                let to = match PLACES[i] {
                    "UP" => self.files.dir.parent().unwrap_or(&self.files.dir).to_path_buf(),
                    "PROJECT" => root,
                    "HOME" => std::env::var_os("HOME").map(PathBuf::from).unwrap_or(root),
                    name => root.join(name.to_lowercase()),
                };
                if to.is_dir() || matches!(PLACES[i], "UP" | "PROJECT" | "HOME") {
                    self.go(&to);
                } else {
                    // Shown as the empty place it is. What is made later turns up here by itself.
                    self.files = Files { dir: to, all: vec![], picked: None, scroll: 0, seen: None };
                    self.deck_says(self.files.nothing());
                }
            }
            Act::FileOpen => match self.file().cloned() {
                Some(f) if f.kind == Kind::Sound => self.open_on(0, f.path),
                Some(f) => match ear::open(&f.path) {
                    Ok(p) => self.deck_says(format!("Opening {} with {p}", f.name)),
                    Err(e) => self.fault(e),
                },
                None => self.fault(Fault::deck("Pick a file in the list first")),
            },
            Act::FileDeck(d) => match self.file().cloned() {
                Some(f) if f.kind == Kind::Sound => {
                    self.active = d;
                    self.open_on(d, f.path);
                }
                Some(f) => self.fault(Fault::deck(format!("{} is a score, not a sound. OPEN shows it in a music program", f.name))),
                None => self.fault(Fault::deck("Pick a sound in the list first")),
            },
            Act::Score(split) => {
                if let Err(f) = self.score(self.on(), split, true) {
                    self.fault(f);
                }
            }
            Act::ScoreStop => {
                if self.ear.take().is_some() {
                    self.deck_says("Stopped listening");
                }
            }
            Act::Speed(_)
            | Act::Nothing
            | Act::Grid
            | Act::Stage
            | Act::Strip
            | Act::Row(_)
            | Act::Ruler
            | Act::Focus(_)
            | Act::Wave(_)
            | Act::Knob(_)
            | Act::Seek
            | Act::Console => {}
        }
    }

    /// The deck last worked on, or A while the song player has the keys.
    pub fn on(&self) -> usize {
        // Only deck A is on that page.
        if self.active < 2 && self.page != Page::Notes { self.active } else { 0 }
    }

    pub fn file(&self) -> Option<&File> {
        self.files.all.get(self.files.picked?)
    }

    pub fn go(&mut self, dir: &Path) {
        match files::list(dir) {
            Ok(all) => {
                let seen = std::fs::metadata(dir).and_then(|m| m.modified()).ok();
                self.files = Files { dir: dir.to_path_buf(), all, picked: None, scroll: 0, seen };
            }
            Err(f) => self.fault(f),
        }
    }

    /// Show what has come or gone in the folder on show.
    fn look(&mut self) {
        let now = std::fs::metadata(&self.files.dir).and_then(|m| m.modified()).ok();
        if self.files.dir.as_os_str().is_empty() || now == self.files.seen {
            return;
        }
        let was = self.file().map(|f| f.path.clone());
        if let Ok(all) = files::list(&self.files.dir) {
            self.files.picked = was.and_then(|w| all.iter().position(|f| f.path == w));
            self.files.all = all;
        }
        self.files.seen = now;
    }

    /// Where a deck is: the line, or the sound itself while it plays.
    pub fn line(&self, d: usize) -> usize {
        self.player.as_ref().filter(|p| p.deck == d).map_or(self.decks[d].at, Player::at)
    }

    /// Move the line. If the deck is playing it carries on from there.
    pub fn seek(&mut self, d: usize, to: usize) {
        self.decks[d].at = to;
        if self.player.as_ref().is_some_and(|p| p.deck == d)
            && let Err(f) = self.roll(d, false)
        {
            self.fault(f);
        }
    }

    /// Play from the line: to the end of the cut when only the cut is wanted, else to the end.
    pub fn roll(&mut self, d: usize, cut: bool) -> Result<(), Fault> {
        let k = &self.decks[d];
        let end = if cut { k.selection().end } else { k.clip.frames.len() };
        let from = if k.at >= end { 0 } else { k.at };
        self.player = None;
        self.player = Some(Player::start(d, &k.clip, from, end)?);
        Ok(())
    }

    /// Set the listener to work on a deck: its cut, or all of it.
    fn score(&mut self, d: usize, split: bool, person: bool) -> Result<(), Fault> {
        if self.ear.is_some() {
            return Err(Fault::deck("Already listening to something. Press STOP first"));
        }
        let k = &self.decks[d];
        if k.clip.is_empty() {
            return Err(Fault::deck(format!("Deck {} is empty. Load a song first", ["A", "B"][d])));
        }
        if split && !ear::model().is_file() && !(person && self.ear_asked) {
            let ask = format!("Splitting needs a free helper file of {} MB, fetched once from huggingface.co.", ear::MODEL_MB);
            if !person {
                return Err(Fault::deck(format!("{ask} Ask the person to press SPLIT + SCORE on the desk for that")));
            }
            self.ear_asked = true;
            self.say(Origin::Deck, Level::Warn, format!("{ask} Press again to fetch it and begin"));
            return Ok(());
        }
        let Some(p) = &self.project else { return Err(Fault::deck("Open a project first")) };
        let name = Path::new(&k.name);
        let title = if files::kind(name).is_some() { name.file_stem().unwrap_or_default().to_string_lossy().into_owned() } else { k.name.clone() };
        let order = ear::Order { clip: k.clip.slice(k.span()), title, parts: p.root.join("parts"), split };
        let what = if k.selection().is_empty() { "all" } else { "the cut" };
        let post = self.post.clone();
        self.deck_says(format!(
            "Listening to {what} of deck {}. It can take four times as long as the music lasts, and you can carry on meanwhile",
            ["A", "B"][d]
        ));
        self.ear_asked = false;
        self.ear = Some(ear::start(order, move |s| post(Event::Ear(s))));
        Ok(())
    }

    fn money(&mut self, m: Money) {
        self.credits = Some(m.credits);
        self.downloads = m.downloads.or(self.downloads);
    }

    /// What the search shows, newest first.
    pub fn songs(&self) -> Vec<&Song> {
        self.library.find(&self.search.text)
    }

    pub fn picked(&self) -> Option<&Song> {
        self.library.get(self.song.as_ref()?)
    }

    fn sync(&mut self, all: bool) {
        if self.syncing || !self.tools.iter().any(|t| t.name == "library-list") {
            return;
        }
        let songs = &self.library.songs;
        let known = songs.iter().map(|s| s.id.clone()).collect();
        let unlocked = songs.iter().filter(|s| s.unlocked).map(|s| s.id.clone()).collect();
        self.job(Job::Library { known, unlocked, all: all || songs.is_empty() });
        self.syncing = true;
    }

    /// PREV and NEXT of the player. They always play.
    fn hop(&mut self, back: bool) {
        let now = self.awaited.clone().or_else(|| self.track.as_ref().map(|t| t.id.clone()));
        let here = |id: &str| self.library.is_here(id);
        let list: Vec<String> = self.library.find("").iter().filter(|s| here(&s.id)).map(|s| s.id.clone()).collect();
        let at = now.as_ref().and_then(|n| list.iter().position(|s| s == n));
        let to = if back {
            self.heard.back(now.as_deref(), here).or_else(|| {
                let above = at.and_then(|i| list.get(i.checked_sub(1)?)).or(now.as_ref().filter(|n| here(n))).or(list.first())?;
                self.heard.first(above);
                Some(above.clone())
            })
        } else {
            self.heard.on(here).or_else(|| self.fresh.take().filter(|s| here(s))).or_else(|| list.get(at.map_or(0, |i| i + 1)).cloned())
        };
        match to {
            Some(id) => self.play_this(id),
            None => self.deck_says("That was the last one on this computer"),
        }
    }

    /// To the songs, where one press plays, and back.
    pub fn flip_list(&mut self) {
        if let Some(back) = self.listing.take() {
            return self.turn(back);
        }
        let from = self.page;
        if from != Page::Songs {
            self.turn(Page::Songs);
        }
        self.listing = Some(from);
        // What plays now is in sight.
        let now = self.track.as_ref().and_then(|t| self.songs().iter().position(|s| s.id == t.id));
        self.song_scroll = now.unwrap_or(0).saturating_sub(4);
    }

    fn play_this(&mut self, id: String) {
        self.player.take_if(|p| p.deck == 2);
        self.heard.plays(&id);
        (self.song, self.locked, self.armed) = (Some(id.clone()), None, false);
        self.active = 2;
        self.use_song(&id, To::Play);
    }

    fn step(&mut self, back: bool) {
        let songs = self.songs();
        let at = songs.iter().position(|s| Some(&s.id) == self.song.as_ref());
        let playing = self.player.as_ref().is_some_and(|p| p.deck == 2);
        let here = |i: &usize| self.library.is_here(&songs[*i].id) || songs[*i].unlocked;
        let near = match at {
            None => 0,
            Some(i) if back => i.saturating_sub(1),
            Some(i) => (i + 1).min(songs.len().saturating_sub(1)),
        };
        // Whoever is listening means the next one that can be heard.
        let to = match at.filter(|_| playing) {
            Some(i) if back => (0..i).rev().find(here),
            Some(i) => (i + 1..songs.len()).find(here),
            None => None,
        }
        .unwrap_or(near);
        let Some(next) = songs.get(to).map(|s| (s.id.clone(), here(&to))) else { return };
        (self.song, self.locked, self.armed) = (Some(next.0), None, false);
        self.song_scroll = self.song_scroll.min(to).max((to + 1).saturating_sub(6));
        if playing {
            self.player = None;
            if next.1 {
                self.play_song();
            } else {
                self.say(
                    Origin::Deck,
                    Level::Info,
                    "That one isn't on this computer, so it stopped. OPEN ON SUNO plays it free, DOWNLOAD brings it here",
                );
            }
        }
    }

    /// Get the picked song's sound, from here if it is here.
    pub fn want(&mut self, to: To, confirm: bool) {
        let Some(id) = self.song.clone() else { return self.fault(Fault::deck("Pick a song in the list first")) };
        if self.library.is_here(&id) {
            return self.use_song(&id, to);
        }
        if self.wire != Wire::On {
            return self.fault(Fault::deck("That song isn't on this computer, and Suno isn't connected"));
        }
        self.deck_says("Asking Suno for the song");
        self.job(Job::Song { file: self.library.file(&id), id, confirm, to });
    }

    fn use_song(&mut self, id: &str, to: To) {
        let path = self.library.file(id);
        match to {
            To::Keep => {}
            To::Deck(d) => self.load(d, path),
            To::Pads => self.fill_pads(path, true),
            To::Play => {
                self.awaited = Some(id.to_string());
                let (post, id) = (self.post.clone(), id.to_string());
                std::thread::spawn(move || post(Event::Track(id, Clip::load(&path))));
            }
        }
    }

    pub fn play_song(&mut self) {
        self.active = 2;
        if self.song.is_none() {
            self.song = self.library.next.first().map(|s| s.id.clone());
        }
        if let Some(p) = self.player.take_if(|p| p.deck == 2) {
            if let Some(t) = &mut self.track {
                t.at = p.at();
            }
            // The same key pauses, unless another song has been picked since.
            if self.track.as_ref().map(|t| &t.id) == self.song.as_ref() {
                return;
            }
        }
        match &self.track {
            Some(t) if Some(&t.id) == self.song.as_ref() => self.play_track(t.at),
            _ => self.want(To::Play, false),
        }
    }

    /// The picked song with two sides, as a file of its own. The one it is made from stays as it is.
    fn widen(&mut self) {
        let Some(song) = self.picked().cloned() else { return self.deck_says("Pick a song first") };
        if self.widening {
            return self.deck_says("One is being made already");
        }
        if !self.library.is_here(&song.id) {
            return self.deck_says("This song isn't on this computer yet. Fetch it first");
        }
        let Some(p) = &self.project else { return self.fault(Fault::deck("Open a project first")) };
        let (from, root, title, post) = (self.library.file(&song.id), p.root.join("takes"), format!("{}, stereo", song.title), self.post.clone());
        self.widening = true;
        self.deck_says(format!("Making \"{title}\""));
        std::thread::spawn(move || {
            let make = || {
                let mut c = Clip::load(&from)?;
                decks_core::stereo::widen(&mut c.frames);
                std::fs::create_dir_all(&root).map_err(|e| Fault::deck(format!("{}: {e}", root.display())))?;
                let path = decks_core::files::free(&root, &decks_core::files::safe_name(&title), ".wav");
                c.save(&path)?;
                Ok((path, title, c))
            };
            post(Event::Widened(make()));
        });
    }

    /// On top of what plays next, and in the player. Whoever is listening isn't interrupted: it
    /// comes when that is over.
    pub fn made(&mut self, file: &Path, title: String, mut clip: Clip) {
        decks_core::stereo::both(&mut clip.frames);
        let id = match self.library.play_next(file, &title, f64::from(clip.seconds())) {
            Ok(id) => id,
            Err(f) => return self.fault(f),
        };
        if self.player.as_ref().is_some_and(|p| p.deck == 2) {
            self.fresh = Some(id);
            return self.say(Origin::Deck, Level::Good, format!("\"{title}\" plays next"));
        }
        (self.song, self.locked, self.armed) = (Some(id.clone()), None, false);
        (self.active, self.song_scroll, self.fresh) = (2, 0, None);
        self.track = Some(Track { id, title: title.clone(), clip: clip.into(), at: 0 });
        let how = if self.shown().is_some() { "MY SONGS, at the bottom, is for that" } else { "Press PLAY at the bottom, or Space" };
        self.say(Origin::Deck, Level::Good, format!("\"{title}\" is in the player. {how}"));
    }

    /// A song is over. What was made meanwhile comes now, or else the next one down.
    fn play_on(&mut self) {
        let Some(over) = self.track.as_ref().map(|t| t.id.clone()) else { return };
        let fresh = self.fresh.take().filter(|id| self.library.is_here(id));
        let on = fresh.or_else(|| self.heard.on(|id| self.library.is_here(id)));
        let Some(id) = on.or_else(|| self.library.after(&over).map(|s| s.id.clone())) else { return };
        self.play_this(id);
    }

    pub fn play_track(&mut self, from: usize) {
        if self.recorder.is_some() {
            return self.fault(Fault::deck("Recording. Press STOP first"));
        }
        let Some(t) = &self.track else { return };
        self.heard.plays(&t.id);
        let end = t.clip.frames.len();
        self.player = None;
        match Player::start(2, &t.clip, from.min(end), end) {
            Ok(p) => self.player = Some(p),
            Err(f) => self.fault(f),
        }
    }

    fn job(&mut self, j: Job) {
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(j);
        }
    }

    /// Songs are being made.
    pub fn busy(&self) -> bool {
        !self.making.is_empty()
    }

    fn choose(&mut self, i: usize) {
        self.tool = Some(i);
        self.armed = false;
        self.patch = Editor::page(&patch::lines(&self.tools[i]));
        (self.patch.at, self.patch.anchor) = (0, 0);
        let about: String = self.tools[i].about.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(400).collect();
        let about = if about.is_empty() { self.tools[i].title.clone() } else { about };
        self.say(Origin::Suno, Level::Info, format!("{}: {about}", self.tools[i].name));
    }

    fn material(&self) -> Result<Material, Fault> {
        let mut m = Material {
            title: self.title.text.clone(),
            script: self.sung_script(),
            style: self.style_text(),
            // What was made here has no number at Suno.
            song: self.song.clone().filter(|id| !self.library.is_mine(id)).unwrap_or_default(),
            key: decks_suno::random()?,
            ..Default::default()
        };
        for (i, d) in self.decks.iter().enumerate() {
            // Making a WAV of a whole song is not free, so only when it is plugged in.
            let used = [["@deck-a", "@file-a"], ["@deck-b", "@file-b"]][i].iter().any(|t| self.patch.text.contains(t));
            if used && !d.clip.is_empty() {
                m.audio[i] = Some((d.clip.wav()?, d.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default()));
            }
        }
        Ok(m)
    }

    fn fire(&mut self) -> Result<(), Fault> {
        if self.firing {
            return Err(Fault::deck("Still waiting for Suno to answer the last one"));
        }
        let tool = self.tool.and_then(|i| self.tools.get(i)).cloned().ok_or_else(|| Fault::deck("Pick something on the Suno board first"))?;
        if !tool.read_only && !self.armed {
            return Err(Fault::deck(format!("Safety is on. {} changes or may cost something: a person has to unlock it first", tool.name)));
        }
        for (i, name) in ["@file-a", "@file-b"].iter().enumerate() {
            if self.patch.text.contains(name) && self.decks[i].path.is_none() && !self.decks[i].clip.is_empty() {
                self.keep(i);
            }
        }
        let mut m = self.material()?;
        // Suno makes one thing per key. If the last answer was lost, the same call keeps its key,
        // so sending it again fetches what was made and doesn't pay for another.
        let bare = |v: &Value| {
            let mut v = v.clone();
            v.as_object_mut().map(|o| o.remove("idempotency_key"));
            v
        };
        let mut args = patch::resolve(&tool, &self.patch.text, &m)?;
        if let Some((_, _, key)) = self.lost.take_if(|l| l.0 == tool.name && l.1 == bare(&args)) {
            m.key = key;
            args = patch::resolve(&tool, &self.patch.text, &m)?;
            self.deck_says("The last answer was lost, so this asks for the same songs again. Suno charges once per key");
        }
        self.sent = Some((tool.name.clone(), bare(&args), args["idempotency_key"].as_str().unwrap_or("").into()));
        self.armed = false;
        self.firing = true;
        self.deck_says(format!("Sent {} to Suno", tool.name));
        self.job(Job::Fire { tool, args });
        Ok(())
    }

    pub fn pick(&mut self, what: Pick) {
        let post = self.post.clone();
        let mut from = self.project.as_ref().map_or(&self.folder, |p| &p.root).join("");
        if let Pick::Save(d) = what {
            let name = match self.decks.get(d) {
                Some(k) => k.name.clone(),
                None if d == crate::apart::WHOLE && self.tracks.table.song.is_some() => format!("{} my version", self.tracks.table.title),
                None if self.title.text.trim().is_empty() => "my song".into(),
                None => self.title.text.trim().into(),
            };
            let name = Path::new(&name);
            let stem = if files::kind(name).is_some() { name.file_stem().unwrap_or_default().to_string_lossy() } else { name.to_string_lossy() };
            from.push("takes");
            let _ = std::fs::create_dir_all(&from);
            from = files::free(&from, &files::safe_name(&stem), ".wav");
        }
        std::thread::spawn(move || {
            use std::process::Command;
            let folder = matches!(what, Pick::Folder | Pick::Talk | Pick::Band);
            let save = matches!(what, Pick::Save(_));
            let mut z = Command::new("zenity");
            let many = what == Pick::Clips;
            if many {
                z.args(["--multiple", "--separator=\n"]);
            }
            z.args(["--file-selection", "--title=Sue-No-Decks"]).arg(format!("--filename={}", from.display()));
            if save {
                z.args(["--save", "--confirm-overwrite", "--title=Save as .wav, .mp3 or .flac"]);
            } else if folder {
                z.arg("--directory");
            } else {
                let all: Vec<String> = decks_core::files::SOUNDS.iter().map(|e| format!("*.{e} *.{}", e.to_uppercase())).collect();
                z.arg(format!("--file-filter=Sound and film | {}", all.join(" "))).arg("--file-filter=Every file | *");
            }
            let mut k = Command::new("kdialog");
            k.arg(if folder {
                "--getexistingdirectory"
            } else if save {
                "--getsavefilename"
            } else {
                "--getopenfilename"
            })
            .arg(&from);
            if many {
                k.args(["--multiple", "--separate-output"]);
            }
            let out = z.output().or_else(|_| k.output());
            match out {
                Ok(o) => {
                    let path = String::from_utf8_lossy(&o.stdout).trim_end_matches('\n').to_string();
                    if many {
                        let all: Vec<PathBuf> = path.lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect();
                        return if o.status.success() && !all.is_empty() {
                            post(Event::Clips(all))
                        };
                    }
                    post(Event::Picked(what, (o.status.success() && !path.is_empty()).then(|| path.into())));
                }
                Err(_) => post(Event::Fault(Fault::deck("No file window here: install zenity, or drop the file on the deck"))),
            }
        });
    }

    /// Write a deck to the file the person named. The ending of the name says what kind.
    fn save_as(&mut self, d: usize, mut path: PathBuf) {
        let end = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if !["wav", "mp3", "flac"].contains(&end.as_str()) {
            // Nobody was asked about this name, so it must not land on another file.
            let stem = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            path = files::free(path.parent().unwrap_or(Path::new("/")), &stem, ".wav");
        }
        let (clip, version) = match self.decks.get(d) {
            Some(k) => (k.clip.clone(), k.version),
            None if d == crate::apart::WHOLE => (Arc::default(), 0),
            None => (self.mix(), 0),
        };
        // A song the desk played itself, with other people's sounds.
        let mut thanks = if d == SONG { self.bench.song.credits() } else { vec![] };
        let tracks = (d == crate::apart::WHOLE).then(|| self.tracks.mix());
        if tracks.is_some() {
            thanks = self.tracks.table.thanks();
            if let Some(o) = self.apart.open.as_ref().filter(|o| Some(&o.dir) == self.tracks.table.song.as_ref()).and_then(|o| o.other.clone()) {
                self.say(Origin::Deck, Level::Warn, format!("The song is by {o}. For yourself only: don't publish it or send it to Suno"));
            }
        }
        let post = self.post.clone();
        self.deck_says(format!("Saving {}", path.display()));
        std::thread::spawn(move || {
            let clip = tracks.map_or(clip, |t| Arc::new(t.render()));
            let done = if end == "mp3" { convert(&clip, &path) } else { clip.save(&path) };
            if done.is_ok() && !thanks.is_empty() {
                let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                let to = files::free(path.parent().unwrap_or(Path::new("/")), &stem, " credits.txt");
                let text = format!(
                    "The sounds in {stem} were recorded by these people. Put their names with it when you publish it.\n\n{}\n",
                    thanks.join("\n")
                );
                if let Err(e) = std::fs::write(&to, text) {
                    post(Event::Saved(d, version, Err(Fault::deck(format!("The song is saved, but not {}: {e}", to.display())))));
                }
            }
            post(Event::Saved(d, version, done.map(|()| path)));
        });
    }

    /// A library song goes by its title. Anything else goes by its file name.
    pub fn called(&self, path: &Path) -> String {
        let id = path.file_stem().unwrap_or_default().to_string_lossy();
        match self.library.get(&id) {
            Some(s) if self.library.file(&id) == path && !s.title.is_empty() => s.title.clone(),
            _ => path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        }
    }

    /// Something made on another page.
    pub fn put_on_deck(&mut self, d: usize, clip: Clip, name: &str) {
        self.decks[d].change(clip);
        (self.decks[d].mark, self.decks[d].at) = ((0, 0), 0);
        self.decks[d].name = name.into();
        self.edited();
    }

    /// Is this deck on the page that is open?
    fn sees(&self, d: usize) -> bool {
        match self.page {
            Page::Whole | Page::Cut => true,
            Page::Notes | Page::Voice => d == 0,
            _ => false,
        }
    }

    /// Somebody wants to hear this file. Where the decks aren't in sight it goes in the player as well, which
    /// is at the bottom of every page: nobody has to know where a deck is.
    pub fn open_on(&mut self, d: usize, path: PathBuf) {
        if self.sees(d) {
            return self.load(d, path);
        }
        self.deck_says(format!("Opening {}", self.called(&path)));
        // PLAY is for this one now, also on a page with music of its own. What is heard goes on.
        if self.player.is_none() {
            self.strip_song = true;
        }
        let title = self.called(&path);
        let title = Path::new(&title).file_stem().filter(|_| path.ends_with(&title)).map_or(title.clone(), |s| s.to_string_lossy().into_owned());
        let post = self.post.clone();
        std::thread::spawn(move || match Clip::load(&path) {
            Ok(c) => {
                post(Event::Loaded(d, Ok((c.clone(), path.clone()))));
                post(Event::Made(path, title, Ok(c)));
            }
            Err(f) => post(Event::Loaded(d, Err(f))),
        });
    }

    pub fn load(&mut self, d: usize, path: PathBuf) {
        self.deck_says(format!("Loading {} to deck {}", self.called(&path), ["A", "B"][d]));
        let post = self.post.clone();
        std::thread::spawn(move || post(Event::Loaded(d, Clip::load(&path).map(|c| (c, path)))));
    }

    fn keep(&mut self, d: usize) {
        let Some(p) = &self.project else { return };
        let path = p.take(["deck-a", "deck-b"][d]);
        match self.decks[d].clip.save(&path) {
            Ok(()) => {
                self.say(Origin::Deck, Level::Good, format!("Saved takes/{}", path.file_name().unwrap_or_default().to_string_lossy()));
                self.decks[d].path = Some(path);
                self.touch();
            }
            Err(f) => self.fault(f),
        }
    }

    pub fn stop_recording(&mut self) {
        let Some(r) = self.recorder.take() else { return };
        if r.deck == crate::apart::WHOLE {
            return self.sung(r);
        }
        if r.deck == crate::booth::BOOTH {
            return self.rapped(r);
        }
        let (d, clip) = (r.deck, r.stop());
        if clip.is_empty() {
            return self.fault(Fault::deck("Nothing was recorded. Check the input and its channel"));
        }
        let quiet = clip.peaks(1)[0] < 0.001;
        self.decks[d].change(clip);
        (self.decks[d].mark, self.decks[d].at) = ((0, 0), 0);
        self.decks[d].name = "MIC".into();
        // A performance can't be repeated, so it is on disk before anything else happens.
        self.keep(d);
        if quiet {
            self.say(Origin::Deck, Level::Warn, "That take is silent. Try another input channel");
        }
    }

    pub fn operate(&mut self, d: usize, op: Op) -> Result<(), Fault> {
        // Whatever happens to a deck happens at the speed it shows.
        if !matches!(op, Op::Load | Op::Rec) {
            (0..2).for_each(|d| self.speed_now(d));
        }
        let line = self.line(d);
        let playing = self.player.as_ref().is_some_and(|p| p.deck == d);
        // Marking and keeping go on while the tape runs. Everything else stops it where it is.
        let goes_on = matches!(op, Op::In | Op::Out | Op::Keep | Op::ToPad | Op::All | Op::Save) && self.recorder.is_none();
        // Another deck or song isn't meant, unless this one is to be heard or recorded now.
        let stops = playing && op != Op::Load || matches!(op, Op::Play | Op::PlayCut | Op::Rec);
        let on = playing && matches!(op, Op::FadeIn | Op::FadeOut | Op::Level | Op::Reverse | Op::Undo);
        if !goes_on
            && stops
            && let Some(p) = self.player.take()
            && let Some(k) = self.decks.get_mut(p.deck)
        {
            k.at = p.at();
        }
        if self.recorder.is_some() {
            let stop = matches!(op, Op::Rec | Op::Play);
            if stop {
                self.stop_recording();
                return Ok(());
            }
            return Err(Fault::deck("Recording. Press STOP first"));
        }
        let (sel, span) = (self.decks[d].selection(), self.decks[d].span());
        let now = self.decks[d].clip.clone();
        if now.is_empty() && !matches!(op, Op::Load | Op::Rec | Op::Splice | Op::Lay | Op::Undo) {
            return Err(Fault::deck(format!("Deck {} is empty", ["A", "B"][d])));
        }
        if sel.is_empty() && matches!(op, Op::Trim | Op::Cut | Op::Keep | Op::ToPad | Op::PlayCut) {
            return Err(Fault::deck("Mark a cut first: drag across the wave, or press CUT STARTS and CUT ENDS as it plays"));
        }
        let mut clip = |f: &dyn Fn(&mut Clip)| {
            let mut c = Clip::clone(&now);
            f(&mut c);
            self.decks[d].change(c);
        };
        match op {
            Op::Load => self.pick(Pick::Audio(d)),
            Op::Rec => {
                let mic = self.mics.get(self.mic).ok_or_else(|| Fault::deck("No microphone or line in found. Press INPUT to look again"))?;
                self.recorder = Some(Recorder::start(d, mic, self.channel)?);
            }
            Op::Play if playing => {}
            Op::Play => self.roll(d, false)?,
            Op::PlayCut => {
                self.decks[d].at = sel.start;
                self.roll(d, true)?;
            }
            Op::In => {
                let k = &mut self.decks[d];
                k.mark = (line, if sel.end > line { sel.end } else { line });
            }
            Op::Out => {
                let k = &mut self.decks[d];
                k.mark = (sel.start.min(line), line);
            }
            Op::Keep => {
                let Some(p) = &self.project else { return Err(Fault::deck("Open a project first")) };
                let name = Path::new(&self.decks[d].name);
                let stem = if files::kind(name).is_some() { name.file_stem().unwrap_or_default().to_string_lossy() } else { name.to_string_lossy() };
                // Where it is in the song itself, however fast this is.
                let speed = self.decks[d].pace.speed;
                let s = (sel.start as f32 * speed) as usize / decks_core::audio::RATE as usize;
                let how = if speed == 1.0 { String::new() } else { format!(" speed {:.0}", speed * 100.0) };
                let stem = files::safe_name(&format!("{stem} at {}m{:02}s{how}", s / 60, s % 60));
                let path = files::free(&p.root.join("samples"), &stem, ".wav");
                let part = now.slice(sel.clone());
                part.save(&path)?;
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                self.say(Origin::Deck, Level::Good, format!("Kept {:.1} s as samples/{name}", part.seconds()));
                self.look();
            }
            Op::ToPad => {
                let name = Path::new(&self.decks[d].name);
                let stem = if files::kind(name).is_some() { name.file_stem().unwrap_or_default().to_string_lossy() } else { name.to_string_lossy() };
                let stem = stem.into_owned();
                self.clip_to_pad(&stem, &now.slice(sel.clone()));
                self.look();
            }
            Op::Save => self.pick(Pick::Save(d)),
            Op::Undo => {
                let deck = &mut self.decks[d];
                let was = deck.undo.pop().ok_or_else(|| Fault::deck("Nothing to undo"))?;
                (deck.clip, deck.pace) = (was.clip, was.pace);
                deck.touched();
                deck.path = was.path;
            }
            Op::All => {
                let n = now.frames.len();
                self.decks[d].mark = if sel == (0..n) { (0, 0) } else { (0, n) };
            }
            Op::Eject => {
                clip(&|c| *c = Clip::default());
                self.decks[d].name.clear();
            }
            Op::Trim => {
                clip(&|c| *c = c.slice(sel.clone()));
                self.decks[d].mark = (0, 0);
            }
            Op::Cut => {
                clip(&|c| c.cut(sel.clone()));
                self.decks[d].mark = (0, 0);
                self.decks[d].at = sel.start;
            }
            Op::Splice | Op::Lay => {
                let other = &self.decks[1 - d];
                if other.clip.is_empty() {
                    return Err(Fault::deck(format!("Deck {} is empty, so there is nothing to put in", ["B", "A"][d])));
                }
                let part = other.clip.slice(other.span());
                let mut c = Clip::clone(&now);
                if op == Op::Lay {
                    c.lay(line, &part);
                } else {
                    c.splice(line, &part);
                }
                self.decks[d].change(c);
                // The next piece goes after this one.
                self.decks[d].at = line + part.frames.len();
                self.decks[d].touched();
                if self.decks[d].name.is_empty() {
                    self.decks[d].name = "MIX".into();
                }
            }
            Op::FadeIn => clip(&|c| c.fade(span.clone(), false)),
            Op::FadeOut => clip(&|c| c.fade(span.clone(), true)),
            Op::Level => clip(&|c| c.normalise(span.clone())),
            Op::Reverse => clip(&|c| c.reverse(span.clone())),
            Op::Voice => {
                // Always from the sound as it was before the rack, so that turning a knob and pressing
                // again doesn't add up.
                let v = self.decks[d].version;
                let base = self.treated[d].take().filter(|t| t.0 == v && t.2 == span).map_or(now.clone(), |t| t.1);
                self.treated[d] = Some((v, base.clone(), span.clone()));
                let (post, voice, mut c) = (self.post.clone(), self.voice, Clip::clone(&base));
                self.deck_says(format!("Voice rack is working on deck {}", ["A", "B"][d]));
                std::thread::spawn(move || {
                    c.voice(span, &voice);
                    post(Event::Voiced(d, v, c));
                });
            }
        }
        if !matches!(op, Op::Load | Op::Rec | Op::Play | Op::PlayCut | Op::In | Op::Out | Op::Keep | Op::ToPad | Op::Save | Op::All | Op::Voice) {
            self.edited();
        }
        if on && !self.decks[d].clip.is_empty() {
            self.roll(d, false)?;
        }
        Ok(())
    }

    // ---- what comes back ------------------------------------------------------

    pub fn hear(&mut self, e: Event) {
        match e {
            Event::Fault(f) => self.fault(f),
            Event::Apart(n) => self.apart_news(n),
            Event::Tracks(n) => self.tracks_news(n),
            Event::Clips(all) => {
                let at = self.snapped(self.song_line().0, false);
                self.add_sounds(all, at, crate::tracks::Onto::Own);
            }
            Event::Stomp(n) => self.stomp_news(n),
            Event::Talk(n) => self.talk_news(n),
            Event::Cast(file, at, clip) => self.cast_news(file, at, clip),
            Event::Picked(_, None) => {}
            Event::Picked(Pick::Clips, Some(_)) => {}
            Event::Picked(Pick::Apart, Some(p)) => self.take_apart(p, true),
            Event::Picked(Pick::Audio(d), Some(p)) => self.open_on(d, p),
            Event::Picked(Pick::Save(d), Some(p)) => self.save_as(d, p),
            Event::Picked(w @ (Pick::Chop | Pick::Pad), Some(p)) => self.fill_pads(p, w == Pick::Chop),
            Event::Sounds(song, sounds, faults) => self.tuned(song, sounds, faults),
            Event::First(song, sounds) => self.first_heard(song, sounds),
            Event::Pads(r) => {
                self.new_pads(r);
                self.look();
            }
            Event::Saved(_, _, Err(f)) => self.fault(f),
            Event::Saved(d, version, Ok(p)) => {
                self.say(Origin::Deck, Level::Good, format!("Saved {}", p.display()));
                let name = self.called(&p);
                let Some(k) = self.decks.get_mut(d) else { return self.look() };
                let whole = !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp3"));
                // An MP3 has lost a little, so the deck itself still counts as not saved.
                if k.version == version && whole {
                    (k.name, k.path) = (name, Some(p));
                    self.touch();
                }
                self.look();
            }
            Event::Picked(Pick::Band, Some(p)) => self.learn_band(p),
            Event::Picked(Pick::Talk, Some(p)) => self.talk_in(Some(p)),
            Event::Picked(Pick::Folder, Some(p)) => {
                self.folder = p;
                self.begin();
            }
            Event::Track(_, Err(f)) => {
                self.awaited = None;
                self.fault(f);
            }
            Event::Made(_, _, Err(f)) => self.fault(f),
            Event::Plug(n) => self.plug_news(n),
            Event::Chart(n) => self.chart_news(n),
            Event::Rolo(n) => self.rolo_news(n),
            Event::Jam(n) => self.band_news(n),
            Event::Like(n) => self.like_news(n),
            Event::Levels(n) => self.level_news(n),
            Event::Record(n) => self.record_news(n),
            Event::Write(n) => self.write_news(n),
            Event::Booth(n) => self.booth_news(n),
            Event::Newer(n) => {
                let text = format!(
                    "A new version{} is installed. It is there when you close the desk and open it again",
                    if n.is_empty() { n.clone() } else { format!(", {n},") }
                );
                self.say(Origin::Deck, Level::Good, text);
                self.update.ready = Some(n);
            }
            Event::Made(file, title, Ok(clip)) => self.made(&file, title, clip),
            // Whoever has begun with something else already keeps that.
            Event::Back(id, at, Ok(mut clip)) if self.track.is_none() && self.awaited.is_none() => {
                decks_core::stereo::both(&mut clip.frames);
                let title = self.library.get(&id).map(|s| s.title.clone()).unwrap_or_default();
                let at = if at < clip.frames.len() { at } else { 0 };
                self.track = Some(Track { id, title, clip: clip.into(), at });
            }
            Event::Back(..) => {}
            Event::Speakers(s) => self.speakers.0 = s,
            Event::Widened(r) => {
                self.widening = false;
                match r {
                    Ok((path, title, clip)) => self.made(&path, title, clip),
                    Err(f) => self.fault(f),
                }
            }
            // Somebody has pressed on meanwhile, and waits for another.
            Event::Track(id, Ok(_)) if self.awaited.as_ref().is_some_and(|a| *a != id) => {}
            Event::Track(id, Ok(mut clip)) => {
                // Both speakers play, also when the file has something on one side only.
                decks_core::stereo::both(&mut clip.frames);
                self.awaited = None;
                let title = self.library.get(&id).map(|s| s.title.clone()).unwrap_or_default();
                self.track = Some(Track { id, title, clip: clip.into(), at: 0 });
                self.play_track(0);
            }
            Event::Loaded(_, Err(f)) => self.fault(f),
            Event::Loaded(d, Ok((clip, path))) => {
                self.say(Origin::Deck, Level::Good, format!("Deck {}: {:.1} s loaded", ["A", "B"][d], clip.seconds()));
                if self.player.as_ref().is_some_and(|p| p.deck == d) {
                    self.player = None;
                }
                let name = self.called(&path);
                let deck = &mut self.decks[d];
                deck.change(clip);
                (deck.mark, deck.at) = ((0, 0), 0);
                deck.name = name;
                deck.path = Some(path);
                self.edited();
            }
            Event::Sped(d, from, how, clip) => self.sped(d, &from, how, clip),
            Event::Voiced(d, v, clip) => {
                if self.decks[d].version == v {
                    self.decks[d].change(clip);
                    let now = self.decks[d].version;
                    self.treated[d].iter_mut().for_each(|t| t.0 = now);
                    self.say(
                        Origin::Deck,
                        Level::Good,
                        "Voice rack done. Turn a knob and press again: it starts from the sound as it was. UNDO brings the old sound back",
                    );
                    self.edited();
                } else {
                    self.fault(Fault::deck("The deck changed while the voice rack worked, so its result was dropped"));
                }
            }
            Event::Ear(Said::Step(step, done)) => {
                if let Some(w) = &mut self.ear {
                    (w.step, w.done) = (step, done);
                }
            }
            Event::Ear(Said::Done(r)) => {
                self.ear = None;
                match r {
                    Ok((folder, heard)) => {
                        self.say(
                            Origin::Deck,
                            Level::Good,
                            format!("Written down: {heard}. It is a draft by ear, so check it. The files are in the list"),
                        );
                        self.go(&folder);
                    }
                    Err(f) => self.fault(f),
                }
            }
            Event::Suno(n) => self.news(n),
            Event::Claude(ask, reply) => self.claude(&ask, reply),
        }
    }

    fn news(&mut self, n: News) {
        let project = self.project.as_ref().map(Project::name).unwrap_or_default();
        match n {
            News::Out(f) => {
                self.wire = Wire::Out;
                match f {
                    Some(f) => self.fault(f),
                    None => self.deck_says("Not signed in to Suno yet. Everything local works; press SIGN IN for the rest"),
                }
            }
            News::Tools(t) => {
                self.wire = Wire::On;
                self.say(Origin::Suno, Level::Good, format!("Connected. {} tools on the board, exactly as Suno lists them", t.len()));
                (self.tools, self.tool, self.armed) = (t, None, false);
                // The board keeps one order, whatever order Suno sends.
                self.tools.sort_by_key(|t| board::place(&t.name));
                self.sync(false);
            }
            News::Credits(Err(f)) => self.fault(f),
            News::Credits(Ok(m)) => {
                if self.credits != Some(m.credits)
                    && let Err(f) = self.ledger.add(&project, "", None, Some(m.credits))
                {
                    self.fault(f);
                }
                self.money(m);
            }
            News::Costs(v) => self.costs = v,
            News::Songs(songs) => {
                for s in &songs {
                    if self.making.iter().any(|m| m.0 == s.id) {
                        self.making.retain(|m| m.0 != s.id);
                        self.song = Some(s.id.clone());
                        self.say(Origin::Suno, Level::Good, format!("\"{}\" is ready, {}. It is at the top of your songs", s.title, s.clock()));
                    }
                }
                self.library.merge(songs);
                if !self.syncing
                    && let Err(f) = self.library.save()
                {
                    self.fault(f);
                }
            }
            News::Synced(r) => {
                self.syncing = false;
                match r {
                    Ok(all) => {
                        if let Some(all) = all {
                            self.library.keep(&all);
                        }
                        self.say(Origin::Deck, Level::Good, format!("{} songs in your library", self.library.songs.len()));
                    }
                    Err(f) => self.fault(f),
                }
                if let Err(f) = self.library.save() {
                    self.fault(f);
                }
            }
            News::Locked(id) => {
                let left = self.downloads.map_or(String::new(), |n| format!(" You have {n} left."));
                let title = self.library.get(&id).map(|s| s.title.clone()).unwrap_or_default();
                self.say(
                    Origin::Suno,
                    Level::Warn,
                    format!("\"{title}\" would use 1 download.{left} Press USE 1 DOWNLOAD if you want that, or OPEN ON SUNO to hear it free"),
                );
                self.locked = Some(id);
            }
            News::Got(id, _, Err(f)) => {
                self.making.retain(|m| m.0 != id);
                self.fault(f);
            }
            News::Got(id, to, Ok(())) => {
                self.library.arrived(&id);
                self.locked = None;
                if let Err(f) = self.library.save() {
                    self.fault(f);
                }
                self.say(Origin::Deck, Level::Good, "The song is on this computer now");
                self.use_song(&id, to);
            }
            News::Uploaded(Ok(id)) => {
                self.say(Origin::Suno, Level::Good, "Upload received. Suno is checking it");
                self.making.push((id, Instant::now()));
            }
            News::Uploaded(Err(f)) => self.fault(f),
            News::Fired { tool, before, after, result } => {
                self.firing = false;
                if let Some(m) = after {
                    self.money(m);
                }
                let (before, after) = (before.map(|m| m.credits), after.map(|m| m.credits));
                let sent = self.sent.take();
                if !tool.read_only
                    && let Err(f) = self.ledger.add(&project, &tool.name, before, after)
                {
                    self.fault(f);
                }
                let cost = before.zip(after).map(|(b, a)| b - a);
                let reply = match result {
                    Ok(a) => {
                        let d = a.data();
                        if tool.name.starts_with("audio-") || tool.name == "speech-create" {
                            let ids = d["clip_ids"].as_array().cloned().unwrap_or_default();
                            self.making.extend(ids.iter().filter_map(Value::as_str).map(|i| (i.to_string(), Instant::now())));
                        }
                        // Making a voice and buying credits happen on Suno's own pages.
                        if let Some(url) = d["url"].as_str().filter(|u| u.starts_with("https://suno.com/"))
                            && matches!(tool.name.as_str(), "voices-start" | "account-upgrade")
                        {
                            let _ = suno::browse(url);
                        }
                        self.say(Origin::Suno, Level::Good, a.text.chars().take(1500).collect::<String>());
                        json!({ "suno": a.text, "credits_used": cost, "credits_left": self.credits })
                    }
                    Err(f) => {
                        if f.origin == Origin::Line {
                            self.lost = sent.filter(|s| !s.2.is_empty());
                        }
                        let v = json!({ "fault": f.to_string() });
                        self.fault(f);
                        v
                    }
                };
                match cost {
                    Some(c) => self.say(Origin::Deck, Level::Info, format!("{} used {c} credits. {} left", tool.name, self.credits.unwrap_or(0))),
                    None if !tool.read_only => self.say(Origin::Deck, Level::Warn, "The balance couldn't be read, so this cost isn't known"),
                    None => {}
                }
                if let Some(w) = self.waiting.take() {
                    let _ = w.send(reply);
                }
            }
        }
    }

    // ---- Claude at the desk ---------------------------------------------------

    fn claude(&mut self, ask: &Value, reply: Sender<Value>) {
        let answer = match self.asked(ask) {
            Ok(Some(v)) => v,
            // Fired: the answer goes out when Suno's comes in.
            Ok(None) => {
                self.waiting = Some(reply);
                return;
            }
            Err(f) => {
                let v = json!({ "fault": f.to_string() });
                self.fault(f);
                v
            }
        };
        let _ = reply.send(answer);
    }

    fn asked(&mut self, ask: &Value) -> Result<Option<Value>, Fault> {
        let text = |k: &str| ask[k].as_str();
        let verb = text("do").unwrap_or("");
        if matches!(verb, "write" | "audio" | "build" | "tracks" | "patch" | "fire") {
            self.say(Origin::Claude, Level::Info, format!("{verb} {}", text("action").or(text("tool")).unwrap_or("")).trim_end());
        }
        Ok(Some(match verb {
            "raise" => {
                self.raise = true;
                "ok".into()
            }
            "status" => self.status(),
            "write" => {
                if let Some(tags) = ask["tags"].as_array() {
                    let tags: Vec<String> = tags.iter().filter_map(Value::as_str).map(String::from).collect();
                    if let Some(t) = tags.iter().find(|t| !words::known(t)) {
                        return Err(Fault::deck(format!("There is no \"{t}\" button on the board. Put it in style")));
                    }
                    self.tags = tags;
                }
                if let Some(a) = ask["leave_out"].as_array() {
                    self.avoid = a.iter().filter_map(Value::as_str).map(String::from).collect();
                }
                if let Some(a) = ask["sung_as"].as_object() {
                    self.respell = a.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect();
                }
                for (k, f) in [("title", Field::Title), ("script", Field::Script), ("style", Field::Style)] {
                    if let Some(t) = text(k) {
                        self.field(f).set(t);
                    }
                }
                self.edited();
                self.show_part();
                "Written on the deck.".into()
            }
            "audio" => self.claude_audio(ask)?,
            "build" => self.claude_build(ask)?,
            "tracks" => self.claude_tracks(ask)?,
            "tools" => {
                if self.wire != Wire::On {
                    return Err(Fault::deck("Not signed in to Suno. Ask the person to press SIGN IN on the deck"));
                }
                let one = |t: &Tool| json!({ "name": t.name, "about": t.about, "needs_arming": !t.read_only, "price": price::of(t, &self.costs, &self.ledger).why });
                match text("name") {
                    None => self.tools.iter().map(one).collect(),
                    Some(n) => {
                        let t = self.tools.iter().find(|t| t.name == n).ok_or_else(|| Fault::deck(format!("Suno has no tool called {n}")))?;
                        let mut v = one(t);
                        v["parameters"] = t.schema.clone();
                        v
                    }
                }
            }
            "patch" => {
                let n = text("tool").unwrap_or("");
                let i = self.tools.iter().position(|t| t.name == n).ok_or_else(|| Fault::deck(format!("Suno has no tool called {n}")))?;
                // What Claude sets up has to be where the person can see all of it.
                self.turn(Page::Whole);
                self.choose(i);
                if let Some(a) = ask["arguments"].as_object() {
                    self.patch = Editor::page(&patch::from_args(a));
                }
                let args = patch::resolve(&self.tools[i], &self.patch.text, &self.material()?)?;
                json!({ "will_send": patch::preview(&args), "patch": self.patch.text, "needs_arming": !self.tools[i].read_only, "price": price::of(&self.tools[i], &self.costs, &self.ledger).why })
            }
            "fire" => {
                self.fire()?;
                return Ok(None);
            }
            "library" => {
                if let Some(id) = text("pick") {
                    let id = self.library.get(id).ok_or_else(|| Fault::deck("There is no song with that id in the library"))?.id.clone();
                    // Put it where the person can see it.
                    self.search = Editor::line("");
                    self.song_scroll = self.songs().iter().position(|s| s.id == id).unwrap_or(0).saturating_sub(2);
                    (self.song, self.locked, self.armed) = (Some(id), None, false);
                }
                match text("action") {
                    Some("play") => self.play_song(),
                    Some("stop") => self.act(Act::SongStop),
                    Some("deck_a") => self.want(To::Deck(0), false),
                    Some("deck_b") => self.want(To::Deck(1), false),
                    _ => {}
                }
                let n = ask["limit"].as_u64().unwrap_or(20).min(200) as usize;
                let found = self.library.find(text("search").unwrap_or(""));
                let songs: Vec<Value> = found
                    .iter()
                    .take(n)
                    .map(|s| {
                        json!({ "id": s.id, "title": s.title, "made": s.created_at, "length": s.clock(), "model": s.model, "style": s.style,
                            "liked": s.liked, "hear": crate::explain::hear(self, s), "url": s.url })
                    })
                    .collect();
                json!({ "found": found.len(), "songs": songs })
            }
            "console" => {
                let n = ask["lines"].as_u64().unwrap_or(20).clamp(1, 200) as usize;
                let from = self.console.len().saturating_sub(n);
                self.console[from..].iter().map(|e| Value::from(format!("{} [{}] {}", e.time, e.origin.label(), e.text))).collect()
            }
            v => return Err(Fault::deck(format!("The deck doesn't know how to {v}"))),
        }))
    }

    fn claude_audio(&mut self, ask: &Value) -> Result<Value, Fault> {
        let d = usize::from(ask["deck"].as_str() == Some("b"));
        let op = match ask["action"].as_str().unwrap_or("") {
            "load" => {
                let path = PathBuf::from(ask["path"].as_str().ok_or_else(|| Fault::deck("load needs a path"))?);
                let path = self.project.as_ref().map_or(path.clone(), |p| p.root.join(&path));
                let seen = self.sees(d);
                if seen {
                    self.active = d;
                }
                self.open_on(d, path);
                return Ok(if seen {
                    "Loading. The person sees that deck on this page, and PLAY at the bottom plays it."
                } else {
                    "Loading. The person can't see the decks on this page, so it goes in the player at the bottom too. Tell them: press PLAY at the bottom. Don't name a deck."
                }
                .into());
            }
            "next" => {
                let path = PathBuf::from(ask["path"].as_str().ok_or_else(|| Fault::deck("next needs a path"))?);
                let path = self.project.as_ref().map_or(path.clone(), |p| p.root.join(&path));
                if !path.is_file() {
                    return Err(Fault::deck(format!("There is no file {}", path.display())));
                }
                let title = ask["title"].as_str().map(str::trim).filter(|t| !t.is_empty());
                let title = title.map_or_else(|| path.file_stem().unwrap_or_default().to_string_lossy().into_owned(), str::to_string);
                let post = self.post.clone();
                std::thread::spawn(move || {
                    let clip = Clip::load(&path);
                    post(Event::Made(path, title, clip));
                });
                return Ok("It goes in the player and on top of what plays next. deck_status shows both.".into());
            }
            "stereo" => {
                if self.picked().is_none_or(|s| !self.library.is_here(&s.id)) {
                    return Err(Fault::deck("Pick a song that is on this computer first, with `next` or deck_library"));
                }
                self.act(Act::SongWide);
                return Ok(
                    "A stereo version of the picked song is being made. It goes in the player at the bottom, and is saved as a new file.".into()
                );
            }
            "stop" => {
                self.player = None;
                self.act(Act::ScoreStop);
                return Ok("Stopped.".into());
            }
            // No window for Claude: it goes into the takes folder under the date.
            "save" => {
                if self.decks[d].clip.is_empty() {
                    return Err(Fault::deck(format!("Deck {} is empty", ["A", "B"][d])));
                }
                self.keep(d);
                return Ok(json!({ "deck": self.deck_status(d) }));
            }
            "speed" => {
                let v = ask["speed"].as_f64().ok_or_else(|| Fault::deck("speed needs a number in percent: 100 is as it was"))?;
                if self.decks[d].clip.is_empty() {
                    return Err(Fault::deck(format!("Deck {} is empty", ["A", "B"][d])));
                }
                if ask["tape"].as_bool().is_some_and(|t| t != self.decks[d].pace.tape) {
                    self.set_tape(d);
                }
                self.set_speed(d, v as f32 / 100.0);
                self.speed_now(d);
                return Ok(json!({ "deck": self.deck_status(d) }));
            }
            "keep" => Op::Keep,
            "lay" => Op::Lay,
            "split_and_score" | "score" => {
                self.decks[d].mark = (0, 0);
                self.score(d, ask["action"] == "split_and_score", false)?;
                return Ok("Listening. deck_status shows how far it is under listening; the files go in the project's parts folder.".into());
            }
            "trim" => Op::Trim,
            "cut" => Op::Cut,
            "splice" => Op::Splice,
            "fade_in" => Op::FadeIn,
            "fade_out" => Op::FadeOut,
            "normalise" => Op::Level,
            "reverse" => Op::Reverse,
            "voice" => Op::Voice,
            "undo" => Op::Undo,
            "play" => Op::Play,
            a => return Err(Fault::deck(format!("There is no audio action called {a}"))),
        };
        let n = self.decks[d].clip.frames.len();
        let at = |k: &str, or: usize| ask[k].as_f64().map_or(or, |s| ((s.max(0.0) * f64::from(decks_core::audio::RATE)) as usize).min(n));
        let whole = ask["from"].is_null() && ask["to"].is_null();
        self.decks[d].mark = if whole { (0, 0) } else { (at("from", 0), at("to", n)) };
        if matches!(op, Op::Splice | Op::Lay) {
            self.decks[d].mark = (0, 0);
        }
        if !ask["from"].is_null() {
            self.decks[d].at = at("from", 0);
        }
        if op == Op::Voice && ask["voice"].is_object() {
            let mut v = Voice::default();
            for k in &KNOBS {
                let key = k.name.to_lowercase().replace(' ', "_");
                if let Some(x) = ask["voice"][&key].as_f64() {
                    *(k.get)(&mut v) = (x as f32).clamp(k.low, k.high);
                }
            }
            self.voice = v;
        }
        self.player = None;
        let op = if op == Op::Play && !self.decks[d].selection().is_empty() { Op::PlayCut } else { op };
        self.operate(d, op)?;
        Ok(json!({ "deck": self.deck_status(d) }))
    }

    fn deck_status(&self, d: usize) -> Value {
        let k = &self.decks[d];
        let s = |f: usize| f as f32 / decks_core::audio::RATE as f32;
        json!({ "name": k.name, "seconds": k.clip.seconds(), "speed": (k.pace.speed * 100.0).round(), "selection": [s(k.selection().start), s(k.selection().end)], "saved_as": k.path })
    }

    fn status(&self) -> Value {
        let gauge = |g: Option<decks_core::limits::Gauge>| g.map(|g| g.used);
        json!({
            "project": self.project.as_ref().map(|p| &p.root),
            "files": { "folder": self.files.dir, "picked": self.file().map(|f| &f.name) },
            "levels": (0..crate::levels::ALL).map(|i| (crate::levels::Levels::name(i).to_string(), json!(self.levels.gain(i)))).collect::<serde_json::Map<_, _>>(), "levels_ready": self.levels.parts.is_some(), "speakers": self.speakers.0.map(|s| json!({ "left": s.left, "right": s.right, "wrong": s.wrong() })), "page": format!("{:?}", self.page).to_lowercase(), "next": self.next().1, "players": self.stomp_status(), "approvals": self.cast_status(), "band": self.band.jam.names(), "ideas": self.maker.ideas, "song_maker": { "who": crate::maker::MAKERS[usize::from(self.config.maker.min(2))].0, "wild": self.config.wild.unwrap_or(3), "title": self.band.jam.title },
            "title": self.title.text, "script": self.script.text, "tags": self.tags, "leave_out": self.avoid, "sung_as": self.respell, "style": self.style.text,
            "style_sent": self.style_text(),
            "decks": { "a": self.deck_status(0), "b": self.deck_status(1) },
            "listening": self.ear.as_ref().map(|e| json!({ "step": e.step, "done": e.done })),
            "playing": self.player.is_some(), "recording": self.recorder.is_some(),
            "suno": { "signed_in": self.wire == Wire::On, "credits_left": self.credits, "credits_spent_today": self.ledger.spent_today(),
                      "tool": self.tool.and_then(|i| self.tools.get(i)).map(|t| &t.name), "patch": self.patch.text, "armed": self.armed, "waiting": self.firing },
            "play_key": self.shown().map_or_else(|| self.track.as_ref().map(|t| t.title.clone()), |o| Some(o.title)),
            "in_player": self.track.as_ref().map(|t| &t.title), "plays_next": self.library.next.iter().map(|s| &s.title).collect::<Vec<_>>(),
            "song_picked": self.picked().map(|s| json!({ "id": s.id, "title": s.title })), "downloads_left": self.downloads,
            "claude_used_percent": { "five_hour": gauge(self.limits.five_hour), "week": gauge(self.limits.week) },
            "board": board::BANKS.iter().map(|b| (b.name.to_string(), json!(b.words))).collect::<serde_json::Map<_, _>>(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut a = App::new("/nonexistent".into(), Arc::new(|_| {}));
        let tool = |n: &str, free: bool| {
            Tool::from_mcp(&json!({ "name": n, "annotations": { "readOnlyHint": free }, "inputSchema": { "required": ["lyrics"], "properties": { "lyrics": { "type": "string" } } } })).unwrap()
        };
        a.tools = vec![tool("make", false), tool("look", true)];
        a.wire = Wire::On;
        a.script.set("words");
        a
    }

    fn ask(a: &mut App, v: Value) -> Result<Option<Value>, Fault> {
        a.asked(&v)
    }

    #[test]
    fn claude_cannot_spend_unless_a_person_arms_it() {
        let mut a = app();
        let v = ask(&mut a, json!({ "do": "patch", "tool": "make", "arguments": { "lyrics": "@script" } })).unwrap().unwrap();
        assert_eq!(v["will_send"]["lyrics"], "words", "the answer shows what is really sent");
        assert!(ask(&mut a, json!({ "do": "fire" })).unwrap_err().text.contains("Safety is on"));
        assert!(ask(&mut a, json!({ "do": "arm" })).is_err(), "there is no such request");
        a.act(Act::Arm);
        ask(&mut a, json!({ "do": "write", "script": "other words" })).unwrap();
        assert!(!a.armed, "what was armed is not what would be sent");
        a.act(Act::Arm);
        assert!(ask(&mut a, json!({ "do": "fire" })).unwrap().is_none());
        assert!(!a.armed && a.firing, "one shot only");
        a.firing = false;
        assert!(ask(&mut a, json!({ "do": "fire" })).is_err());
        ask(&mut a, json!({ "do": "patch", "tool": "look" })).unwrap();
        assert!(ask(&mut a, json!({ "do": "fire" })).unwrap().is_none(), "looking is free");
    }

    #[test]
    fn slicing_splicing_and_undo() {
        let mut a = app();
        a.decks[0].change(Clip { frames: vec![[0.5; 2]; 48_000] });
        assert!(a.operate(0, Op::Cut).is_err(), "nothing selected");
        ask(&mut a, json!({ "do": "audio", "deck": "a", "action": "trim", "from": 0.25, "to": 0.75 })).unwrap();
        assert_eq!(a.decks[0].clip.seconds(), 0.5);
        a.operate(1, Op::Splice).unwrap();
        assert_eq!(a.decks[1].clip.seconds(), 0.5);
        a.operate(0, Op::Undo).unwrap();
        assert_eq!(a.decks[0].clip.seconds(), 1.0);
    }

    #[test]
    fn a_cut_is_kept_at_the_speed_the_deck_shows() {
        let mut a = app();
        a.decks[0].change(Clip { frames: vec![[0.5; 2]; 96_000] });
        a.decks[0].path = Some("saved.wav".into());
        a.decks[0].mark = (24_000, 72_000);
        let was = a.decks[0].undo.len();
        a.set_speed(0, 0.5);
        a.set_speed(0, 0.8);
        // Nobody waited for it to be made.
        a.operate(0, Op::Trim).unwrap();
        assert!((a.decks[0].clip.seconds() - 1.25).abs() < 0.001, "{}", a.decks[0].clip.seconds());
        assert_eq!(a.speed(0), 1.0, "that is its own speed now");
        a.operate(0, Op::Undo).unwrap();
        assert_eq!((a.speed(0), a.decks[0].clip.seconds()), (0.8, 2.5));
        a.set_speed(0, 1.0);
        a.speed_now(0);
        assert_eq!((a.decks[0].clip.seconds(), a.decks[0].undo.len()), (2.0, was));
        assert_eq!(a.decks[0].path, Some("saved.wav".into()), "back as it was, so there is nothing to save");
        let r = ask(&mut a, json!({ "do": "audio", "deck": "a", "action": "speed", "speed": 200, "tape": true })).unwrap().unwrap();
        assert_eq!((r["deck"]["seconds"].as_f64(), a.decks[0].pace.tape), (Some(1.0), true));
    }
}
