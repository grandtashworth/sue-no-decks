//! What is on the desk, and what every control does. No drawing and no window here.

use crate::editor::Editor;
use crate::sound::{self, Mic, Player, Recorder};
use crate::suno::{self, Job, News};
use decks_core::audio::{Clip, Voice};
use decks_core::ledger::Ledger;
use decks_core::limits::Limits;
use decks_core::patch::{self, Material, Tool};
use decks_core::project::{Config, Project};
use decks_core::{Entry, Fault, Level, Origin, board};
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
    Loaded(usize, Result<(Clip, PathBuf), Fault>),
    Voiced(usize, u64, Clip),
    Picked(Pick, Option<PathBuf>),
    Fault(Fault),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    Audio(usize),
    Folder,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field {
    Title,
    Script,
    Style,
    Patch,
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
    FadeIn,
    FadeOut,
    Level,
    Reverse,
    Voice,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Nothing,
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
    Pull,
    Console,
}

#[derive(Default)]
pub struct Deck {
    pub clip: Arc<Clip>,
    pub name: String,
    pub path: Option<PathBuf>,
    /// Where a drag began and where it is now, in frames.
    pub mark: (usize, usize),
    pub version: u64,
    undo: Vec<Arc<Clip>>,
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
        self.undo.push(std::mem::replace(&mut self.clip, Arc::new(clip)));
        // Old versions are kept for undo, up to about 400 MB.
        while self.undo.len() > 1 && self.undo.iter().map(|c| c.frames.len() * 8).sum::<usize>() > 400 << 20 {
            self.undo.remove(0);
        }
        self.touched();
    }
    fn touched(&mut self) {
        self.version += 1;
        self.path = None;
        let n = self.clip.frames.len();
        self.mark = (self.mark.0.min(n), self.mark.1.min(n));
    }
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
    pub patch: Editor,
    pub focus: Option<Field>,
    pub decks: [Deck; 2],
    pub active: usize,
    pub voice: Voice,
    pub tags: Vec<String>,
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
    pub song: Option<String>,
    pub ledger: Ledger,
    pub limits: Limits,
    pub changed: Option<Instant>,
    pub raise: bool,
    warned: [u8; 2],
    waiting: Option<Sender<Value>>,
    jobs: Option<Sender<Job>>,
    socket: Option<PathBuf>,
    post: Post,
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
            patch: Editor::page(""),
            focus: None,
            decks: Default::default(),
            active: 0,
            voice: Voice::default(),
            tags: Vec::new(),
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
        if self.console.len() > 1000 {
            self.console.drain(..200);
        }
        self.console_back = 0;
    }

    pub fn fault(&mut self, f: Fault) {
        self.say(f.origin, Level::Fault, f.text);
    }

    fn deck_says(&mut self, text: impl Into<String>) {
        self.say(Origin::Deck, Level::Info, text);
    }

    /// Open the folder if it is a project. If not, the desk asks about it.
    pub fn begin(&mut self) {
        match Project::open(&self.folder) {
            Ok(Some(p)) => self.enter(p),
            Ok(None) => {}
            Err(f) => self.fault(f),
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
        (self.voice, self.tags, self.channel) = (p.prefs.voice, p.prefs.tags.clone(), p.prefs.mic_channel);
        self.mics = sound::mics();
        self.mic = self.mics.iter().position(|m| m.id == p.prefs.mic).unwrap_or(0);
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
        self.project = Some(p);
        let jobs = suno::start(self.config.credentials(), self.post.clone());
        let _ = jobs.send(Job::Connect);
        self.jobs = Some(jobs);
        self.wire = Wire::Waiting;
        self.tick();
    }

    fn touch(&mut self) {
        self.changed.get_or_insert_with(Instant::now);
    }

    pub fn save(&mut self) {
        self.changed = None;
        let near = |root: &Path, d: &Deck| d.path.as_ref().map(|p| p.strip_prefix(root).map_or_else(|_| p.clone(), Path::to_path_buf));
        let Some(p) = &mut self.project else { return };
        p.prefs.title = self.title.text.clone();
        p.prefs.script = self.script.text.clone();
        p.prefs.style = self.style.text.clone();
        p.prefs.tags = self.tags.clone();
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
        if self.recorder.is_some() {
            self.stop_recording();
        }
        for i in 0..2 {
            if self.decks[i].path.is_none() && !self.decks[i].clip.is_empty() {
                self.keep(i);
            }
        }
        self.save();
        if let Some(s) = self.socket.take() {
            let _ = std::fs::remove_file(s);
        }
    }

    /// Regular housekeeping. Returns when it next needs to run.
    pub fn tick(&mut self) -> Duration {
        if self.player.as_ref().is_some_and(Player::done) {
            self.player = None;
        }
        if self.recorder.as_ref().is_some_and(Recorder::ended) {
            self.stop_recording();
            self.fault(Fault::deck("The microphone stopped by itself"));
        }
        if self.changed.is_some_and(|t| t.elapsed() > Duration::from_secs(2)) {
            self.save();
        }
        self.limits = Limits::load();
        for (i, (name, g)) in [("5-hour", self.limits.five_hour), ("weekly", self.limits.week)].into_iter().enumerate() {
            let used = g.map_or(0.0, |g| g.used);
            let step = [75.0, 90.0, 100.0].iter().filter(|s| used >= **s).count() as u8;
            if step > self.warned[i] {
                self.say(Origin::Claude, Level::Warn, format!("{used:.0}% of the {name} Claude allowance is used"));
            }
            self.warned[i] = step;
        }
        if self.player.is_some() || self.recorder.is_some() {
            Duration::from_millis(33)
        } else if self.changed.is_some() {
            Duration::from_secs(1)
        } else {
            Duration::from_secs(10)
        }
    }

    pub fn style_text(&self) -> String {
        board::style(&self.tags, &self.style.text)
    }

    pub fn field(&mut self, f: Field) -> &mut Editor {
        match f {
            Field::Title => &mut self.title,
            Field::Script => &mut self.script,
            Field::Style => &mut self.style,
            Field::Patch => &mut self.patch,
        }
    }

    /// Something that would be sent has changed, so the safety goes back on.
    pub fn edited(&mut self) {
        self.armed = false;
        self.touch();
    }

    // ---- the controls ---------------------------------------------------------

    pub fn act(&mut self, act: Act) {
        match act {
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
                if self.tags.iter().any(|t| t == word) {
                    self.tags.retain(|t| t != word);
                } else {
                    self.tags.push(word.into());
                }
                self.edited();
            }
            Act::Deck(d, op) => {
                self.active = d;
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
                self.touch();
            }
            Act::Channel => {
                let n = self.mics.get(self.mic).map_or(1, |m| m.channels);
                self.channel = (self.channel + 1) % (n + 1);
                self.touch();
            }
            Act::Tool(i) => self.choose(i),
            Act::Documented(i) => {
                let name = board::DOCUMENTED[i];
                self.deck_says(format!("{name}: Suno lists this. Sign in and the board shows the real controls"));
            }
            Act::Arm => {
                if self.tool.and_then(|i| self.tools.get(i)).is_none() {
                    self.fault(Fault::deck("Pick something on the Suno board first"));
                } else {
                    self.armed = !self.armed;
                    if self.armed {
                        self.say(Origin::Deck, Level::Warn, "Armed for one shot. FIRE may cost credits. Any change disarms it");
                    }
                }
            }
            Act::Fire => {
                if let Err(f) = self.fire() {
                    self.fault(f);
                }
            }
            Act::Pull => match (self.song.clone(), &self.project) {
                (Some(url), Some(p)) => {
                    let end = [".wav", ".flac", ".m4a"].into_iter().find(|e| url.contains(e)).unwrap_or(".mp3");
                    let to = p.take("suno").with_extension(&end[1..]);
                    self.job(Job::Fetch(url, to));
                    self.deck_says("Fetching the song to deck B");
                }
                _ => self.fault(Fault::deck("Suno hasn't given a link to a song yet")),
            },
            Act::Nothing | Act::Focus(_) | Act::Wave(_) | Act::Knob(_) | Act::Console => {}
        }
    }

    fn job(&mut self, j: Job) {
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(j);
        }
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
        let mut m = Material { title: self.title.text.clone(), script: self.script.text.clone(), style: self.style_text(), ..Default::default() };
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
            return Err(Fault::deck(format!("Safety is on. {} may cost credits: a person has to press ARM first", tool.name)));
        }
        for (i, name) in ["@file-a", "@file-b"].iter().enumerate() {
            if self.patch.text.contains(name) && self.decks[i].path.is_none() && !self.decks[i].clip.is_empty() {
                self.keep(i);
            }
        }
        let args = patch::resolve(&tool, &self.patch.text, &self.material()?)?;
        self.armed = false;
        self.firing = true;
        self.deck_says(format!("Sent {} to Suno", tool.name));
        self.job(Job::Fire { tool, args });
        Ok(())
    }

    fn pick(&mut self, what: Pick) {
        let post = self.post.clone();
        let from = self.project.as_ref().map_or(&self.folder, |p| &p.root).join("");
        std::thread::spawn(move || {
            use std::process::Command;
            let folder = what == Pick::Folder;
            let mut z = Command::new("zenity");
            z.args(["--file-selection", "--title=Sue-No-Decks"]).arg(format!("--filename={}", from.display()));
            if folder {
                z.arg("--directory");
            } else {
                z.arg("--file-filter=Audio | *.wav *.mp3 *.flac *.ogg *.m4a *.aac *.aif *.aiff *.WAV *.MP3 *.FLAC");
            }
            let mut k = Command::new("kdialog");
            k.arg(if folder { "--getexistingdirectory" } else { "--getopenfilename" }).arg(&from);
            let out = z.output().or_else(|_| k.output());
            match out {
                Ok(o) => {
                    let path = String::from_utf8_lossy(&o.stdout).trim_end_matches('\n').to_string();
                    post(Event::Picked(what, (o.status.success() && !path.is_empty()).then(|| path.into())));
                }
                Err(_) => post(Event::Fault(Fault::deck("No file window here: install zenity, or drop the file on the deck"))),
            }
        });
    }

    pub fn load(&mut self, d: usize, path: PathBuf) {
        self.deck_says(format!("Loading {} to deck {}", path.file_name().unwrap_or_default().to_string_lossy(), ["A", "B"][d]));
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

    fn stop_recording(&mut self) {
        let Some(r) = self.recorder.take() else { return };
        let (d, clip) = (r.deck, r.stop());
        if clip.is_empty() {
            return self.fault(Fault::deck("Nothing was recorded. Check the input and its channel"));
        }
        let quiet = clip.peaks(1)[0] < 0.001;
        self.decks[d].change(clip);
        self.decks[d].mark = (0, 0);
        self.decks[d].name = "MIC".into();
        // A performance can't be repeated, so it is on disk before anything else happens.
        self.keep(d);
        if quiet {
            self.say(Origin::Deck, Level::Warn, "That take is silent. Try another input channel");
        }
    }

    pub fn operate(&mut self, d: usize, op: Op) -> Result<(), Fault> {
        let playing = self.player.take().is_some();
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
        if now.is_empty() && !matches!(op, Op::Load | Op::Rec | Op::Splice | Op::Undo) {
            return Err(Fault::deck(format!("Deck {} is empty", ["A", "B"][d])));
        }
        if sel.is_empty() && matches!(op, Op::Trim | Op::Cut) {
            return Err(Fault::deck("Drag across the wave to choose a part first"));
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
            Op::Play => {
                let end = if sel.is_empty() { now.frames.len() } else { sel.end };
                let from = if sel.start >= end { 0 } else { sel.start };
                self.player = Some(Player::start(d, &now, from, end)?);
            }
            Op::Save => self.keep(d),
            Op::Undo => {
                let deck = &mut self.decks[d];
                deck.clip = deck.undo.pop().ok_or_else(|| Fault::deck("Nothing to undo"))?;
                deck.touched();
            }
            Op::All => self.decks[d].mark = (0, self.decks[d].clip.frames.len()),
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
                self.decks[d].mark = (sel.start, sel.start);
            }
            Op::Splice => {
                let other = &self.decks[1 - d];
                if other.clip.is_empty() {
                    return Err(Fault::deck(format!("Deck {} is empty, so there is nothing to splice in", ["B", "A"][d])));
                }
                let part = other.clip.slice(other.span());
                let mut c = Clip::clone(&now);
                c.splice(sel.start, &part);
                self.decks[d].change(c);
                if self.decks[d].name.is_empty() {
                    self.decks[d].name = "SPLICE".into();
                }
            }
            Op::FadeIn => clip(&|c| c.fade(span.clone(), false)),
            Op::FadeOut => clip(&|c| c.fade(span.clone(), true)),
            Op::Level => clip(&|c| c.normalise(span.clone())),
            Op::Reverse => clip(&|c| c.reverse(span.clone())),
            Op::Voice => {
                let (post, voice, v, mut c) = (self.post.clone(), self.voice, self.decks[d].version, Clip::clone(&now));
                self.deck_says(format!("Voice rack is working on deck {}", ["A", "B"][d]));
                std::thread::spawn(move || {
                    c.voice(span, &voice);
                    post(Event::Voiced(d, v, c));
                });
            }
        }
        if !matches!(op, Op::Load | Op::Rec | Op::Play | Op::Save | Op::All | Op::Voice) {
            self.edited();
        }
        Ok(())
    }

    // ---- what comes back ------------------------------------------------------

    pub fn hear(&mut self, e: Event) {
        match e {
            Event::Fault(f) => self.fault(f),
            Event::Picked(_, None) => {}
            Event::Picked(Pick::Audio(d), Some(p)) => self.load(d, p),
            Event::Picked(Pick::Folder, Some(p)) => {
                self.folder = p;
                self.begin();
            }
            Event::Loaded(_, Err(f)) => self.fault(f),
            Event::Loaded(d, Ok((clip, path))) => {
                self.say(Origin::Deck, Level::Good, format!("Deck {}: {:.1} s loaded", ["A", "B"][d], clip.seconds()));
                if self.player.as_ref().is_some_and(|p| p.deck == d) {
                    self.player = None;
                }
                let deck = &mut self.decks[d];
                deck.change(clip);
                deck.mark = (0, 0);
                deck.name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                deck.path = Some(path);
                self.edited();
            }
            Event::Voiced(d, v, clip) => {
                if self.decks[d].version == v {
                    self.decks[d].change(clip);
                    self.say(Origin::Deck, Level::Good, "Voice rack done. UNDO brings the old sound back");
                    self.edited();
                } else {
                    self.fault(Fault::deck("The deck changed while the voice rack worked, so its result was dropped"));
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
            }
            News::Credits(Err(f)) => self.fault(f),
            News::Credits(Ok(n)) => {
                if self.credits != Some(n)
                    && let Err(f) = self.ledger.add(&project, "", None, Some(n))
                {
                    self.fault(f);
                }
                self.credits = Some(n);
            }
            News::Fetched(Ok(p)) => self.load(1, p),
            News::Fetched(Err(f)) => self.fault(f),
            News::Fired { tool, before, after, result } => {
                self.firing = false;
                self.credits = after.or(self.credits);
                if !tool.read_only
                    && let Err(f) = self.ledger.add(&project, &tool.name, before, after)
                {
                    self.fault(f);
                }
                let cost = before.zip(after).map(|(b, a)| b - a);
                let reply = match result {
                    Ok(a) => {
                        self.song = song_link(&a.value).or(self.song.take());
                        self.say(Origin::Suno, Level::Good, a.text.chars().take(1500).collect::<String>());
                        json!({ "suno": a.text, "credits_used": cost, "credits_left": self.credits })
                    }
                    Err(f) => {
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
        if matches!(verb, "write" | "audio" | "patch" | "fire") {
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
                    if let Some(t) = tags.iter().find(|t| !board::BANKS.iter().any(|b| b.words.contains(&t.as_str()))) {
                        return Err(Fault::deck(format!("There is no \"{t}\" button on the board. Put it in style")));
                    }
                    self.tags = tags;
                }
                for (k, f) in [("title", Field::Title), ("script", Field::Script), ("style", Field::Style)] {
                    if let Some(t) = text(k) {
                        self.field(f).set(t);
                    }
                }
                self.edited();
                "Written on the deck.".into()
            }
            "audio" => self.claude_audio(ask)?,
            "tools" => {
                if self.wire != Wire::On {
                    return Err(Fault::deck("Not signed in to Suno. Ask the person to press SIGN IN on the deck"));
                }
                let one = |t: &Tool| json!({ "name": t.name, "about": t.about, "may_cost_credits": !t.read_only, "measured_cost": self.ledger.cost(&t.name).map(|c| c.0) });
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
                self.choose(i);
                if let Some(a) = ask["arguments"].as_object() {
                    self.patch = Editor::page(&patch::from_args(a));
                }
                let args = patch::resolve(&self.tools[i], &self.patch.text, &self.material()?)?;
                json!({ "will_send": patch::preview(&args), "patch": self.patch.text, "needs_arming": !self.tools[i].read_only, "measured_cost": self.ledger.cost(n).map(|c| c.0) })
            }
            "fire" => {
                self.fire()?;
                return Ok(None);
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
                self.load(d, path);
                return Ok("Loading. deck_status shows when it is there.".into());
            }
            "stop" => {
                self.player = None;
                return Ok("Stopped.".into());
            }
            "save" => Op::Save,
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
        self.decks[d].mark = if whole { (0, 0) } else { (at("from", 0), at("to", if op == Op::Splice { at("from", 0) } else { n })) };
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
        self.operate(d, op)?;
        Ok(json!({ "deck": self.deck_status(d) }))
    }

    fn deck_status(&self, d: usize) -> Value {
        let k = &self.decks[d];
        let s = |f: usize| f as f32 / decks_core::audio::RATE as f32;
        json!({ "name": k.name, "seconds": k.clip.seconds(), "selection": [s(k.selection().start), s(k.selection().end)], "saved_as": k.path })
    }

    fn status(&self) -> Value {
        let gauge = |g: Option<decks_core::limits::Gauge>| g.map(|g| g.used);
        json!({
            "project": self.project.as_ref().map(|p| &p.root),
            "title": self.title.text, "script": self.script.text, "tags": self.tags, "style": self.style.text,
            "style_sent": self.style_text(),
            "decks": { "a": self.deck_status(0), "b": self.deck_status(1) },
            "playing": self.player.is_some(), "recording": self.recorder.is_some(),
            "suno": { "signed_in": self.wire == Wire::On, "credits_left": self.credits, "credits_spent_today": self.ledger.spent_today(),
                      "tool": self.tool.and_then(|i| self.tools.get(i)).map(|t| &t.name), "patch": self.patch.text, "armed": self.armed, "waiting": self.firing },
            "claude_used_percent": { "five_hour": gauge(self.limits.five_hour), "week": gauge(self.limits.week) },
            "board": board::BANKS.iter().map(|b| (b.name.to_string(), json!(b.words))).collect::<serde_json::Map<_, _>>(),
        })
    }
}

/// The first link to a sound file anywhere in an answer.
fn song_link(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => s
            .split(|c: char| c.is_whitespace() || "\"'<>()[]\\".contains(c))
            .find(|w| {
                let path = w.split(['?', '#']).next().unwrap_or("");
                w.starts_with("https://") && [".mp3", ".wav", ".m4a", ".flac"].iter().any(|e| path.ends_with(e))
            })
            .map(String::from),
        Value::Array(a) => a.iter().find_map(song_link),
        Value::Object(o) => o.values().find_map(song_link),
        _ => None,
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
    fn finds_the_song() {
        let v = json!({ "content": [{ "text": "Ready: https://x.example/a.mp3?t=1 enjoy" }] });
        assert_eq!(song_link(&v).unwrap(), "https://x.example/a.mp3?t=1");
        assert!(song_link(&json!("https://suno.com/song/1")).is_none());
    }
}
