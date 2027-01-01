//! The rap booth: a beat, somebody's own voice over it, that voice made into a crew or a choir, and what
//! they are thinking behind it. Every recording is on disk before anything is done to it, and stays as it was.

use crate::app::{App, Event};
use crate::editor::Editor;
use crate::flow::{self, BEATS, FEELS, Flow};
use crate::pages::Page;
use crate::sound::{Player, Recorder};
use crate::tracks::{TracksNews, frame, late, sounds_in};
use decks_core::audio::{Clip, Frame, RATE};
use decks_core::noise::{self, SOUNDS};
use decks_core::tracks::Reel;
use decks_core::vox::{self, CHORUSES, Key, LEADS, Line};
use decks_core::{Fault, Level, Origin, beat, files, fx, meter};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The number of the player and of the recorder that this page has.
pub const BOOTH: usize = 2005;
/// Points in the picture of a timeline.
pub const POINTS: usize = 700;
/// The most that is behind a song at the same time.
pub const BEHIND: usize = 5;
pub const LANES: [&str; 5] = ["BEAT", "VOICE", "CHORUS", "BEHIND", "TOGETHER"];
pub const WHERE: [&str; 4] = ["ALL THE WAY", "INTRO", "OUTRO", "EVERY 8 BARS"];
const NOTES: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
/// How far a fader goes, in dB.
pub const LOW: f32 = -30.0;
pub const HIGH: f32 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bo {
    /// The beats, or the takes.
    List(bool),
    Row(usize),
    NoBeat,
    /// The picked sound is somebody's voice, not a beat.
    AsVoice,
    Double,
    Rec,
    Play,
    Start,
    Nudge(bool),
    Keep,
    Tracks,
    Lead(usize),
    Key(bool),
    Group(usize),
    Chorus(usize),
    Alone,
    Kind(usize),
    Sound(usize),
    Think,
    Behind(usize),
    Where(usize),
    Another(usize),
    Drop(usize),
    Level(usize),
    Lane(usize),
    /// The words that are rapped, instead of the timelines.
    Lyrics,
    /// Another place the words come from.
    Source(bool),
    /// The bar the words begin in.
    Bar(bool),
    /// How many beats a line lasts.
    Beats,
    Feel,
    /// Tap along to say when each word comes, and one tap.
    Tap,
    Hit,
}

pub struct Beat {
    pub name: String,
    pub file: PathBuf,
    pub clip: Arc<Clip>,
    /// Seconds from one beat to the next.
    pub gap: f32,
    pub first: f32,
}

/// The same one, and not only one that sounds the same.
impl PartialEq for Beat {
    fn eq(&self, o: &Beat) -> bool {
        self.file == o.file && self.gap == o.gap && self.first == o.first
    }
}

#[derive(Clone)]
pub struct Take {
    pub name: String,
    pub file: PathBuf,
    clip: Arc<Clip>,
    pub at: f32,
    pub on: bool,
}

impl PartialEq for Take {
    fn eq(&self, o: &Take) -> bool {
        self.file == o.file && self.at == o.at && self.on == o.on
    }
}

/// A thought behind the song.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Behind {
    pub words: String,
    pub turn: u32,
    pub place: usize,
    pub on: bool,
}

/// What it should sound like.
#[derive(Clone, PartialEq)]
pub struct Wish {
    pub beat: Option<Arc<Beat>>,
    pub takes: Vec<Take>,
    pub lead: usize,
    pub key: Key,
    pub chorus: Vec<usize>,
    pub behind: Vec<Behind>,
    pub levels: [f32; 4],
}

impl Default for Wish {
    fn default() -> Wish {
        Wish { beat: None, takes: vec![], lead: 2, key: Key { note: 9, minor: true }, chorus: vec![3], behind: vec![], levels: [0.0; 4] }
    }
}

/// A timeline to look at: how loud it is, and how high, from its beginning to its end.
pub type Shape = Arc<Vec<(f32, f32)>>;

/// How it sounds. What didn't change is used again.
#[derive(Clone, Default)]
pub struct Cooked {
    takes: Vec<(PathBuf, u32)>,
    voice: Option<(Arc<Clip>, Arc<Line>)>,
    stems: HashMap<String, Arc<Clip>>,
    /// The beat, the voice, the chorus and what is behind, each as loud as it is heard.
    pub lanes: [Arc<Clip>; 4],
    pub mix: Arc<Clip>,
    pub shapes: [Shape; 5],
}

pub enum BoothNews {
    Beats(Vec<(String, PathBuf)>),
    Beat(Result<(Beat, Key), Fault>),
    Voice(PathBuf, Result<Clip, Fault>),
    Opened(Box<(Wish, Flow, Vec<Fault>)>),
    Cooked(Box<(Wish, Cooked)>),
}

#[derive(Clone, Copy, PartialEq)]
enum Want {
    Play,
    Keep,
    Tracks,
}

/// Somebody is rapping.
struct Roll {
    from: f32,
    rolled: bool,
    ahead: Vec<f32>,
}

#[derive(Default)]
pub struct Booth {
    asked: bool,
    pub looking: bool,
    pub beats: Vec<(String, PathBuf)>,
    pub takes: bool,
    pub scroll: usize,
    pub picked: Option<PathBuf>,
    pub reading: bool,
    pub now: Wish,
    pub done: Cooked,
    made: Option<Wish>,
    pub busy: bool,
    want: Option<Want>,
    pub group: usize,
    pub kind: usize,
    pub thought: Editor,
    /// Where it plays from, in seconds.
    pub at: f32,
    roll: Option<Roll>,
    pub flow: Flow,
    /// When each word was tapped, as far as somebody got.
    pub tapping: Option<Vec<f32>>,
}

/// What is kept in the project.
#[derive(Serialize, Deserialize)]
struct Saved {
    beat: Option<(PathBuf, f32, f32)>,
    takes: Vec<(String, PathBuf, f32, bool)>,
    lead: usize,
    note: i32,
    minor: bool,
    /// By name, because the list will grow.
    chorus: Vec<String>,
    behind: Vec<Behind>,
    levels: [f32; 4],
    #[serde(default)]
    flow: Flow,
}

impl Wish {
    fn heard(&self) -> impl Iterator<Item = &Take> {
        self.takes.iter().filter(|t| t.on)
    }

    pub fn gap(&self) -> f32 {
        self.beat.as_ref().map_or(0.6, |b| b.gap)
    }

    pub fn first(&self) -> f32 {
        self.beat.as_ref().map_or(0.0, |b| b.first)
    }

    pub fn key_name(&self) -> String {
        format!("{} {}", NOTES[self.key.note.rem_euclid(12) as usize], if self.key.minor { "MINOR" } else { "MAJOR" })
    }

    fn long(&self) -> f32 {
        let beat = self.beat.as_ref().map_or(0.0, |b| b.clip.seconds());
        let voice = self.heard().map(|t| t.at + t.clip.seconds() + 1.5).fold(0f32, f32::max);
        match beat.max(voice) {
            0.0 if self.behind.iter().any(|b| b.on) => 32.0 * self.gap(),
            l => l,
        }
    }

    /// Everything, using what was made for the last one.
    pub fn cook(&self, was: &Cooked) -> Cooked {
        let n = frame(self.long());
        let takes: Vec<_> = self.heard().map(|t| (t.file.clone(), t.at.to_bits())).collect();
        let (voice, same) = if takes == was.takes { (was.voice.clone(), true) } else { (self.voice(), false) };
        let mut out = Cooked { takes, voice, ..Cooked::default() };
        let (gap, key) = (self.gap(), self.key);
        let k = format!("{}{}{gap}", key.note, key.minor);
        let mut stem = |name: String, voiced: bool, make: &dyn Fn() -> Clip| {
            let c = was.stems.get(&name).filter(|_| same || !voiced).cloned().unwrap_or_else(|| make().into());
            out.stems.insert(name, c.clone());
            c
        };
        let (mut lead, mut chorus) = (vec![[0f32; 2]; n], vec![[0f32; 2]; n]);
        if let Some((v, line)) = &out.voice {
            let how = &LEADS[self.lead.min(LEADS.len() - 1)];
            lay(&mut lead, 0, &stem(format!("lead {} {k}", how.name), true, &|| vox::lead(v, line, how, key, gap)).frames, 1.0);
            for c in self.chorus.iter().filter_map(|c| CHORUSES.get(*c)) {
                lay(&mut chorus, 0, &stem(format!("chorus {} {k}", c.name), true, &|| vox::chorus(v, line, c, key, gap)).frames, 1.0);
            }
        }
        let mut behind = vec![[0f32; 2]; n];
        for b in self.behind.iter().filter(|b| b.on) {
            // The bars are where something at an interval belongs.
            let bar = gap * 4.0;
            let seconds = match b.place {
                0 => self.long().min(40.0),
                3 => bar * 2.0,
                _ => (bar * 4.0).min(self.long()),
            };
            let c = stem(format!("{} {} {seconds} {gap}", b.words, b.turn), false, &|| noise::think(&b.words, seconds, gap, b.turn).0);
            put_behind(&mut behind, &c.frames, b.place, frame(self.first()), frame(bar));
        }
        let mut beat = vec![[0f32; 2]; n];
        if let Some(b) = &self.beat {
            lay(&mut beat, 0, &b.clip.frames, 0.13 / fx::strong(&b.clip.frames).max(1e-3));
        }
        // What is around the voice makes a little room for it while it speaks.
        let mut talk = 0f32;
        for i in 0..n {
            let v = lead[i][0].abs().max(lead[i][1].abs());
            talk += (v - talk) * if v > talk { 0.004 } else { 0.00006 };
            let room = (talk * 6.0).min(1.0);
            beat[i] = beat[i].map(|v| v * (1.0 - 0.18 * room));
            behind[i] = behind[i].map(|v| v * 0.8 * (1.0 - 0.35 * room));
        }
        let mut all = [beat, lead, chorus, behind];
        let mut mix = vec![[0f32; 2]; n];
        for (l, level) in all.iter_mut().zip(self.levels) {
            let g = if level <= LOW { 0.0 } else { 10f32.powf(level / 20.0) };
            l.iter_mut().for_each(|f| *f = f.map(|v| v * g));
            lay(&mut mix, 0, l, 1.0);
        }
        // Never more than full, and round at the edge instead of broken.
        let soft = |v: f32| if v.abs() < 0.72 { v } else { v.signum() * (0.72 + 0.26 * ((v.abs() - 0.72) / 0.26).tanh()) };
        mix.iter_mut().for_each(|f| *f = f.map(soft));
        let shapes = [&all[0], &all[1], &all[2], &all[3], &mix].map(|f| shape(f).into());
        out.lanes = all.map(|frames| Clip { frames }.into());
        out.mix = Clip { frames: mix }.into();
        out.shapes = shapes;
        out
    }

    /// All takes that are on, as one voice, and how high it is.
    fn voice(&self) -> Option<(Arc<Clip>, Arc<Line>)> {
        let end = self.heard().map(|t| frame(t.at) + t.clip.frames.len()).max()?;
        let mut f = vec![[0f32; 2]; end];
        for t in self.heard() {
            let mut c = Clip::clone(&t.clip);
            let (n, edge) = (c.frames.len(), (RATE as usize / 100).min(c.frames.len() / 2));
            c.fade(0..edge, false);
            c.fade(n - edge..n, true);
            lay(&mut f, frame(t.at), &c.frames, 0.14 / fx::strong(&c.frames).max(1e-3));
        }
        let line = vox::pitch(&vox::mono(&f));
        Some((Clip { frames: f }.into(), line.into()))
    }

    fn saved(&self, flow: &Flow) -> Saved {
        Saved {
            beat: self.beat.as_ref().map(|b| (b.file.clone(), b.gap, b.first)),
            takes: self.takes.iter().map(|t| (t.name.clone(), t.file.clone(), t.at, t.on)).collect(),
            lead: self.lead,
            note: self.key.note,
            minor: self.key.minor,
            chorus: self.chorus.iter().filter_map(|c| Some(CHORUSES.get(*c)?.name.to_string())).collect(),
            behind: self.behind.clone(),
            levels: self.levels,
            flow: flow.clone(),
        }
    }
}

fn lay(onto: &mut [Frame], at: usize, f: &[Frame], g: f32) {
    for (o, x) in onto.iter_mut().skip(at).zip(f) {
        *o = [o[0] + x[0] * g, o[1] + x[1] * g];
    }
}

/// Behind all of it, before it, after it, or leading into every eighth bar.
fn put_behind(onto: &mut [Frame], f: &[Frame], place: usize, first: usize, bar: usize) {
    let (n, m) = (onto.len(), f.len());
    if m == 0 || n == 0 {
        return;
    }
    let edge = (RATE as usize * 2).min(m / 4).max(1);
    let mut one = |at: usize, up: usize, down: usize| {
        for (i, x) in f.iter().enumerate() {
            let Some(o) = onto.get_mut(at + i) else { break };
            let g = (i as f32 / up.max(1) as f32).min((m - i) as f32 / down.max(1) as f32).min(1.0);
            // Two that cross are as loud as one.
            let g = (g * std::f32::consts::FRAC_PI_2).sin();
            *o = [o[0] + x[0] * g, o[1] + x[1] * g];
        }
    };
    match place {
        0 => {
            let mut at = 0;
            while at < n {
                one(at, if at == 0 { 480 } else { edge }, if at + m >= n { 480 } else { edge });
                at += if m >= n { n } else { m - edge };
            }
        }
        1 => one(0, 480, m / 2),
        2 => one(n.saturating_sub(m), m / 4, m / 3),
        _ => {
            let mut to = first + bar * 8;
            while to < n {
                one(to.saturating_sub(m), m / 2, 480);
                to += bar * 8;
            }
        }
    }
}

/// How loud and how high each piece of a timeline is. Low is 0 and high is 1.
pub fn shape(f: &[Frame]) -> Vec<(f32, f32)> {
    let each = f.len().div_ceil(POINTS).max(1);
    let of = |c: &[Frame]| {
        let (mut top, mut all, mut turns, mut was) = (0f32, 0f32, 0f32, 0f32);
        for x in c {
            let v = (x[0] + x[1]) * 0.5;
            top = top.max(v.abs());
            all += v * v;
            turns += (v - was) * (v - was);
            was = v;
        }
        let hz = (turns / all.max(1e-9)).sqrt() * RATE as f32 / std::f32::consts::TAU;
        let round = |v: f32| (v * 200.0).round() / 200.0;
        (round(top.min(1.0)), round(((hz.max(60.0) / 150.0).log2() / 5.0).clamp(0.0, 1.0)))
    };
    f.chunks(each).map(of).collect()
}

/// A sound file as a beat: how fast it is and where its first beat falls, and its key.
fn read_beat(file: &Path) -> Result<(Beat, Key), Fault> {
    let clip = Clip::load(file)?;
    if clip.seconds() < 1.0 {
        return Err(Fault::deck("That is too short to rap over"));
    }
    // A stretch of it is enough to count by.
    let some = &clip.frames[..clip.frames.len().min(RATE as usize * 90)];
    let step = f64::from(RATE) / f64::from(beat::RATE);
    let slow: Vec<f32> = decks_core::audio::resample(some, step).iter().map(|f| (f[0] + f[1]) * 0.5).collect();
    let all = beat::beats(&slow);
    let mut gaps: Vec<f32> = all.windows(2).map(|w| w[1] - w[0]).collect();
    gaps.sort_by(f32::total_cmp);
    let gap = match gaps.len() {
        0..4 => 0.6,
        // The middle one is right to a hundredth, and all of them together to far less.
        n => {
            let mid = gaps[n / 2];
            let near: Vec<f32> = gaps.into_iter().filter(|g| (g / mid - 1.0).abs() < 0.12).collect();
            near.iter().sum::<f32>() / near.len() as f32
        }
    };
    let first = all.first().map_or(0.0, |f| f.rem_euclid(gap));
    let key = vox::key_of(&vox::mono(some));
    let name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    Ok((Beat { name, file: file.into(), clip: clip.into(), gap, first }, key))
}

impl Booth {
    pub fn demo(&mut self) {
        (self.asked, self.beats) =
            (true, vec![("Night Shift, a beat with quite a long name that goes on".into(), "n.wav".into()), ("Boom".into(), "b.wav".into())]);
        self.picked = Some("n.wav".into());
        let clip = Arc::new(Clip { frames: vec![[0.0; 2]; RATE as usize * 40] });
        self.now.beat = Some(Beat { name: "Night Shift".into(), file: "n.wav".into(), clip: clip.clone(), gap: 0.667, first: 0.2 }.into());
        self.now.takes =
            (1..4).map(|i| Take { name: format!("TAKE {i}"), file: format!("{i}.wav").into(), clip: clip.clone(), at: 0.0, on: i == 3 }).collect();
        self.now.chorus = vec![0, 3];
        for (i, w) in ["rain on a tin roof, sirens far away", "a huge crowd going mad"].into_iter().enumerate() {
            self.now.behind.push(Behind { words: w.into(), turn: 0, place: i * 2, on: true });
        }
        let wave = |a: f32, b: f32, on: f32| -> Shape {
            let one = |i: usize| {
                let t = i as f32 / POINTS as f32;
                let g = if (t * on).fract() < 0.7 || on == 0.0 { 1.0 } else { 0.03 };
                (g * a * (0.45 + 0.55 * (t * 211.0).sin().abs() * (t * 37.0).cos().abs()), (b + 0.35 * (t * 90.0).sin()).clamp(0.0, 1.0))
            };
            (0..POINTS).map(one).collect::<Vec<_>>().into()
        };
        self.done.shapes = [wave(0.8, 0.3, 0.0), wave(0.7, 0.5, 9.0), wave(0.4, 0.6, 4.5), wave(0.2, 0.8, 0.0), wave(0.95, 0.45, 0.0)];
        self.done.mix = clip;
        self.made = Some(self.now.clone());
        self.at = 13.0;
    }

    /// The sounds of the group that is shown, as places in all of them.
    pub fn sounds(&self) -> impl Iterator<Item = usize> {
        let g = noise::GROUPS[self.kind.min(noise::GROUPS.len() - 1)];
        (0..SOUNDS.len()).filter(move |i| SOUNDS[*i].group == g)
    }

    pub fn choruses(&self) -> impl Iterator<Item = usize> {
        let g = self.group;
        (0..CHORUSES.len()).filter(move |i| CHORUSES[*i].group == g)
    }

    pub fn waits(&self) -> bool {
        self.want == Some(Want::Play)
    }

    pub fn long(&self) -> f32 {
        self.done.mix.seconds()
    }
}

impl App {
    fn booth_root(&mut self) -> Option<PathBuf> {
        let root = self.project.as_ref().map(|p| p.root.clone());
        if root.is_none() {
            self.fault(Fault::deck("Open a project first"));
        }
        root
    }

    pub fn open_booth(&mut self) {
        if cfg!(test) {
            return;
        }
        let Some(root) = self.project.as_ref().map(|p| p.root.clone()) else { return };
        // New sounds may have come since the last time.
        if !std::mem::replace(&mut self.booth.looking, true) {
            let (root, post) = (root.clone(), self.post.clone());
            std::thread::spawn(move || {
                let mut all = vec![];
                for d in ["takes", "songs", "beats"] {
                    sounds_in(&root.join(d), "", 2, &mut all);
                }
                // A name with a date first: the newest on top.
                all.sort_by(|a, b| b.0.cmp(&a.0));
                post(Event::Booth(BoothNews::Beats(all)));
            });
        }
        if std::mem::replace(&mut self.booth.asked, true) {
            return;
        }
        let post = self.post.clone();
        std::thread::spawn(move || {
            let Some(s) = std::fs::read(root.join("tracks/booth.json")).ok().and_then(|b| serde_json::from_slice::<Saved>(&b).ok()) else { return };
            let mut bad = vec![];
            let mut read = |f: &Path| Clip::load(f).map_err(|e| bad.push(e)).ok();
            let beat = s.beat.and_then(|(file, gap, first)| {
                let name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                Some(Arc::new(Beat { name, clip: read(&file)?.into(), file, gap: gap.clamp(0.1, 3.0), first: first.max(0.0) }))
            });
            let takes = s
                .takes
                .into_iter()
                .filter_map(|(name, file, at, on)| Some(Take { name, clip: read(&file)?.into(), file, at: at.max(0.0), on }))
                .collect();
            let chorus = s.chorus.iter().filter_map(|n| CHORUSES.iter().position(|c| c.name == n)).collect();
            let key = Key { note: s.note.rem_euclid(12), minor: s.minor };
            let levels = s.levels.map(|l| l.clamp(LOW, HIGH));
            let w = Wish { beat, takes, lead: s.lead.min(LEADS.len() - 1), key, chorus, behind: s.behind, levels };
            post(Event::Booth(BoothNews::Opened(Box::new((w, s.flow, bad)))));
        });
    }

    /// Another page: nobody is recorded or heard here any more.
    pub fn leave_booth(&mut self) {
        if self.recorder.as_ref().is_some_and(|r| r.deck == BOOTH) {
            self.stop_recording();
        }
        self.booth.want.take_if(|w| *w == Want::Play);
        self.hush_booth();
    }

    fn hush_booth(&mut self) {
        if let Some(p) = self.player.take_if(|p| p.deck == BOOTH) {
            self.booth.at = if p.done() { 0.0 } else { p.at() as f32 / RATE as f32 };
        }
    }

    /// Where the line is, in seconds.
    pub fn booth_line(&self) -> f32 {
        self.player.as_ref().filter(|p| p.deck == BOOTH).map_or(self.booth.at, |p| p.at() as f32 / RATE as f32)
    }

    /// The moment that comes out of the speakers now, also while it is still counted.
    pub fn booth_heard(&self) -> f32 {
        let Some(p) = self.player.as_ref().filter(|p| p.deck == BOOTH) else { return self.booth.at };
        self.booth_line() - p.counting() - p.late()
    }

    /// Where words to rap can come from: the song's own, and every tab of the notepad.
    fn sources(&self) -> Vec<(Option<u64>, String, String)> {
        let song = (None, "WORDS OF THE SONG".to_string(), self.script.text.clone());
        let tabs = self.notepad.tabs.iter().map(|t| (Some(t.id()), format!("NOTEPAD: {}", t.title().to_uppercase()), t.text.text.clone()));
        std::iter::once(song).chain(tabs).collect()
    }

    /// Where the words come from now, and the words.
    pub fn booth_words(&self) -> (String, String) {
        let mut all = self.sources();
        let i = all.iter().position(|s| s.0 == self.booth.flow.note).unwrap_or(0);
        let (_, name, text) = all.swap_remove(i);
        (name, text)
    }

    /// If there is nothing to say where the words come from, they come from the first place where there is.
    fn find_words(&mut self) -> bool {
        let some = |t: &str| !flow::lines(t).is_empty();
        if some(&self.booth_words().1) {
            return true;
        }
        let first = self.sources().into_iter().find(|s| some(&s.2));
        first.map(|s| self.booth.flow.note = s.0).is_some()
    }

    /// The words with the ball, at this moment.
    pub fn booth_verse(&self) -> flow::Verse {
        let (b, text) = (&self.booth, self.booth_words().1);
        let gap = b.now.gap();
        let mut f = b.flow.clone();
        if let Some(t) = &b.tapping {
            // Only what was tapped just now, and the ball waits for the next tap.
            (f.taps, f.of) = (t.clone(), text.clone());
        }
        let all = flow::words(&text, &f, gap, b.now.first());
        let mut v = flow::verse(&all, self.booth_heard(), gap);
        if let Some(t) = &b.tapping {
            v = flow::waiting(&all, t.len());
        }
        if all.is_empty() {
            v.hint = "No words here yet. Write them on NOTEPAD (F3), one line for each bar, and pick that tab with > above.".into();
        }
        v
    }

    /// Somebody taps along, or has enough of it. What was tapped is kept.
    fn tap_done(&mut self) {
        let Some(taps) = self.booth.tapping.take() else { return };
        if taps.is_empty() {
            return;
        }
        let n = taps.len();
        self.booth.flow.of = self.booth_words().1;
        self.booth.flow.taps = taps;
        self.deck_says(format!("The ball lands on {n} words just as you tapped them. Any other key of HOW puts it back on the beat"));
        self.booth_changed();
    }

    /// Something is different: keep it, and make it sound that way.
    fn booth_changed(&mut self) {
        if let Some(root) = self.project.as_ref().map(|p| p.root.clone()).filter(|_| !cfg!(test)) {
            let kept = serde_json::to_vec_pretty(&self.booth.now.saved(&self.booth.flow)).map_err(Fault::deck).and_then(|b| {
                std::fs::create_dir_all(root.join("tracks")).map_err(Fault::deck)?;
                decks_core::write_file(&root.join("tracks/booth.json"), &b, false).map_err(Fault::deck)
            });
            if let Err(f) = kept {
                self.fault(f);
            }
        }
        self.cook_booth();
    }

    fn cook_booth(&mut self) {
        let b = &mut self.booth;
        if b.made.as_ref() == Some(&b.now) || std::mem::replace(&mut b.busy, true) {
            return;
        }
        let (now, was, post) = (b.now.clone(), b.done.clone(), self.post.clone());
        std::thread::spawn(move || {
            let c = now.cook(&was);
            post(Event::Booth(BoothNews::Cooked(Box::new((now, c)))));
        });
    }

    fn booth_wants(&mut self, w: Want) {
        if self.booth.now.long() == 0.0 {
            return self.fault(Fault::deck("There is nothing yet. Pick a beat, record your voice, or type what should be behind it"));
        }
        self.booth.want = Some(w);
        self.cook_booth();
        self.serve_booth();
    }

    /// Do what was asked for, when it is ready.
    fn serve_booth(&mut self) {
        let b = &mut self.booth;
        if b.made.as_ref() != Some(&b.now) {
            return;
        }
        match b.want.take() {
            None => {}
            Some(Want::Play) => self.play_booth(),
            Some(Want::Keep) => self.keep_booth(),
            Some(Want::Tracks) => self.booth_to_tracks(),
        }
    }

    fn play_booth(&mut self) {
        let (mix, at) = (self.booth.done.mix.clone(), frame(self.booth.at));
        let from = if at + RATE as usize / 5 > mix.frames.len() { 0 } else { at };
        self.player = None;
        match Player::start(BOOTH, &mix, from, mix.frames.len()) {
            Ok(p) => self.player = Some(p),
            Err(f) => self.fault(f),
        }
    }

    fn booth_title(&self) -> String {
        self.booth.now.beat.as_ref().map_or("My voice".into(), |b| format!("{} (with my voice)", b.name))
    }

    fn keep_booth(&mut self) {
        let Some(root) = self.booth_root() else { return };
        let (title, clip) = (self.booth_title(), self.booth.done.mix.clone());
        let path = files::free(&root.join("takes"), &files::safe_name(&title), ".wav");
        match clip.save(&path) {
            Ok(()) => self.made(&path, title, Clip::clone(&clip)),
            Err(f) => self.fault(f),
        }
    }

    /// Each on a track of its own, on the page for that.
    fn booth_to_tracks(&mut self) {
        let Some(root) = self.booth_root() else { return };
        let (lanes, gap, first, post) = (self.booth.done.lanes.clone(), self.booth.now.gap(), self.booth.now.first(), self.post.clone());
        self.lay_table(None);
        self.turn(Page::Tracks);
        std::thread::spawn(move || {
            let make = || {
                let dir = root.join("built");
                std::fs::create_dir_all(&dir).map_err(|e| Fault::deck(format!("{}: {e}", dir.display())))?;
                let mut out = vec![];
                for (name, c) in LANES.iter().zip(&lanes).filter(|l| fx::strong(&l.1.frames) > 1e-5) {
                    let to = files::free(&dir, name, ".wav");
                    c.save(&to)?;
                    out.push((name.to_string(), to, Reel::new(c), false));
                }
                Ok(out)
            };
            let many = ((lanes[0].seconds() - first) / gap).max(0.0) as usize + 1;
            let beats: Vec<f32> = (0..many).map(|i| first + i as f32 * gap).collect();
            let bars = beats.iter().step_by(4).copied().collect();
            post(Event::Tracks(TracksNews::Built(make(), (beats, bars), vec![])));
        });
    }

    fn rap(&mut self) {
        if self.recorder.is_some() {
            return self.stop_recording();
        }
        if self.booth_root().is_none() {
            return;
        }
        self.hush_booth();
        self.tap_done();
        self.player = None;
        self.booth.want = None;
        // Who has words wants to read them now.
        if !self.booth.flow.seen && self.find_words() {
            (self.booth.flow.on, self.booth.flow.seen) = (true, true);
            self.booth_changed();
        }
        let b = &mut self.booth;
        if b.now.beat.as_ref().is_some_and(|k| b.at + 0.5 > k.clip.seconds()) {
            b.at = 0.0;
        }
        let mic = self.mics.get(self.mic).ok_or_else(|| Fault::deck("No microphone or line in found. Press INPUT to look again"));
        match mic.and_then(|m| Recorder::start(BOOTH, m, self.channel)) {
            Err(f) => self.fault(f),
            Ok(r) => {
                self.recorder = Some(r);
                self.booth.roll = Some(Roll { from: self.booth.at, rolled: false, ahead: vec![] });
            }
        }
    }

    /// The beat waits for the microphone. Then one watches how far apart the two are.
    pub fn rapping(&mut self) {
        let Some(have) = self.recorder.as_ref().filter(|r| r.deck == BOOTH).map(Recorder::seconds) else { return };
        let (Some(t), Some(b)) = (&mut self.booth.roll, &self.booth.now.beat) else { return };
        if !t.rolled {
            if have > 0.0 {
                t.rolled = true;
                match Player::after(BOOTH, &b.clip, frame(t.from), b.clip.frames.len(), Some(meter::count_in(4, b.gap))) {
                    Ok(p) => self.player = Some(p),
                    Err(f) => {
                        self.stop_recording();
                        self.fault(f);
                    }
                }
            }
            return;
        }
        match &self.player {
            Some(p) => {
                let at = p.at() as f32 / RATE as f32;
                if at > t.from + 0.05 {
                    t.ahead.push(at - p.late() - have);
                }
            }
            None => self.stop_recording(),
        }
    }

    /// A take is finished: on disk first, then over the beat, where it was rapped.
    pub fn rapped(&mut self, r: Recorder) {
        let Some(mut t) = self.booth.roll.take() else { return };
        let mut clip = r.stop();
        self.player.take_if(|p| p.deck == BOOTH);
        t.ahead.sort_by(f32::total_cmp);
        let mut at = t.from;
        if let (Some(b), Some(a)) = (&self.booth.now.beat, t.ahead.get(t.ahead.len() / 2)) {
            let begins = a - late();
            // The last beat of the count is kept: many lines begin before the bar.
            let first = (t.from - b.gap).max(0.0);
            clip.frames.drain(..frame(first - begins).min(clip.frames.len()));
            at = begins.max(first);
        } else if self.booth.now.beat.is_some() {
            // Stopped while it was counted.
            clip.frames.clear();
        }
        if clip.is_empty() {
            return self.fault(Fault::deck("Nothing was recorded. Wait for the four clicks, and check the input and its channel"));
        }
        one_side(&mut clip);
        let Some(path) = self.project.as_ref().map(|p| p.take("voice")) else { return };
        if let Err(f) = clip.save(&path) {
            return self.fault(f);
        }
        let top = clip.peaks(1)[0];
        let name = self.add_take(path, clip, at);
        if top < 0.001 {
            self.say(Origin::Deck, Level::Warn, format!("{name} is silent. Try another INPUT or CHANNEL"));
        } else if top > 0.99 {
            self.say(Origin::Deck, Level::Warn, format!("{name} is kept, but it was too loud in places. Turn the microphone down a little"));
        } else {
            self.say(Origin::Deck, Level::Good, format!("{name} is kept. Press PLAY to hear it with everything on"));
        }
    }

    /// Those it is sung over are switched off, and never thrown away.
    fn add_take(&mut self, file: PathBuf, clip: Clip, at: f32) -> String {
        let b = &mut self.booth;
        let end = at + clip.seconds();
        for t in &mut b.now.takes {
            let (a, z) = (t.at, t.at + t.clip.seconds());
            if z.min(end) - a.max(at) > 0.5 * (z - a).min(end - at) {
                t.on = false;
            }
        }
        let name = format!("TAKE {}", b.now.takes.len() + 1);
        b.now.takes.push(Take { name: name.clone(), file, clip: clip.into(), at, on: true });
        (b.takes, b.scroll) = (true, 0);
        self.booth_changed();
        name
    }

    pub fn booth_level(&mut self, i: usize, part: f32) {
        let to = LOW + (HIGH - LOW) * part.clamp(0.0, 1.0);
        self.booth.now.levels[i.min(3)] = if to.abs() < 0.7 { 0.0 } else { (to * 2.0).round() / 2.0 };
        self.cook_booth();
    }

    pub fn booth_plain(&mut self, i: usize) {
        self.booth.now.levels[i.min(3)] = 0.0;
        self.booth_changed();
    }

    /// The hand let go of a fader.
    pub fn booth_let_go(&mut self) {
        self.booth_changed();
    }

    pub fn booth_seek(&mut self, part: f32) {
        if self.recorder.is_some() {
            return;
        }
        let long = self.booth.long();
        let to = part.clamp(0.0, 1.0) * long;
        // Onto the bar, so that whoever records from there is counted in properly.
        let (first, bar) = (self.booth.now.first(), self.booth.now.gap() * 4.0);
        let to = if self.booth.now.beat.is_some() { (first + ((to - first) / bar).round() * bar).clamp(0.0, long) } else { to };
        let runs = self.player.as_ref().is_some_and(|p| p.deck == BOOTH);
        self.player.take_if(|p| p.deck == BOOTH);
        self.booth.at = to;
        if runs {
            self.play_booth();
        }
    }

    fn put_thought(&mut self, words: String) {
        let b = &mut self.booth;
        if b.now.behind.len() >= BEHIND {
            return self.fault(Fault::deck(format!("There are {BEHIND} behind it already. Take one away with X first")));
        }
        b.now.behind.push(Behind { words, turn: 0, place: 0, on: true });
        self.booth_changed();
    }

    pub fn booth(&mut self, a: Bo) {
        let b = &mut self.booth;
        let recording = self.recorder.is_some();
        match a {
            Bo::List(takes) => (b.takes, b.scroll) = (takes, 0),
            Bo::Group(i) => b.group = i,
            Bo::Kind(i) => b.kind = i,
            Bo::Lyrics => {
                b.flow.on = !b.flow.on;
                b.flow.seen = true;
                if b.flow.on {
                    self.find_words();
                }
                self.tap_done();
                self.booth_changed();
            }
            Bo::Source(on) => {
                let all = self.sources();
                let i = all.iter().position(|s| s.0 == self.booth.flow.note).unwrap_or(0);
                self.booth.tapping = None;
                self.booth.flow.note = all[(i + if on { 1 } else { all.len() - 1 }) % all.len()].0;
                self.booth_changed();
            }
            Bo::Bar(on) => {
                let bar = b.flow.bar;
                b.flow.bar = if on { (bar + 1).min(400) } else { bar.saturating_sub(1) };
                b.flow.taps.clear();
                self.booth_changed();
            }
            Bo::Beats => {
                let i = BEATS.iter().position(|n| *n == b.flow.beats).map_or(0, |i| i + 1);
                b.flow.beats = BEATS[i % BEATS.len()];
                b.flow.taps.clear();
                self.booth_changed();
            }
            Bo::Feel => {
                b.flow.feel = if b.flow.taps.is_empty() { (b.flow.feel + 1) % FEELS.len() } else { b.flow.feel };
                b.flow.taps.clear();
                self.booth_changed();
            }
            Bo::Tap => {
                if b.tapping.is_some() {
                    return self.tap_done();
                }
                if flow::lines(&self.booth_words().1).is_empty() {
                    return self.fault(Fault::deck("There are no words to tap along to. Write some on NOTEPAD, and pick that tab with >"));
                }
                if recording {
                    return self.fault(Fault::deck("Recording. Press STOP REC first"));
                }
                self.hush_booth();
                let b = &mut self.booth;
                // One bar before the words begin, to get into it.
                b.at = (b.now.first() + (b.flow.bar as f32 * 4.0 - 4.0) * b.now.gap()).max(0.0);
                b.tapping = Some(vec![]);
                self.booth_wants(Want::Play);
            }
            Bo::Hit => {
                let at = self.booth_heard();
                let plays = self.player.as_ref().is_some_and(|p| p.deck == BOOTH);
                let many = flow::lines(&self.booth_words().1).iter().map(Vec::len).sum::<usize>();
                let Some(t) = self.booth.tapping.as_mut().filter(|_| plays) else { return };
                t.push(at.max(0.0));
                if t.len() >= many {
                    self.tap_done();
                }
            }
            Bo::Lane(_) | Bo::Level(_) => {}
            Bo::Rec => self.rap(),
            _ if recording => self.fault(Fault::deck("Recording. Press STOP REC first")),
            Bo::Row(i) if b.takes => {
                // The newest is on top.
                let n = b.now.takes.len();
                let Some(t) = n.checked_sub(b.scroll + i + 1).and_then(|k| b.now.takes.get_mut(k)) else { return };
                t.on ^= true;
                self.booth_changed();
            }
            Bo::Row(i) => {
                let Some((_, file)) = b.beats.get(b.scroll + i).cloned() else { return };
                (b.picked, b.reading) = (Some(file.clone()), true);
                let post = self.post.clone();
                std::thread::spawn(move || post(Event::Booth(BoothNews::Beat(read_beat(&file)))));
            }
            Bo::NoBeat => {
                (b.now.beat, b.picked) = (None, None);
                self.booth_changed();
            }
            Bo::AsVoice => {
                let Some(file) = b.picked.clone() else { return self.fault(Fault::deck("Pick a recording in the list first")) };
                b.reading = true;
                let post = self.post.clone();
                std::thread::spawn(move || {
                    let c = Clip::load(&file);
                    post(Event::Booth(BoothNews::Voice(file, c)));
                });
            }
            Bo::Double => {
                let Some(k) = &b.now.beat else { return self.fault(Fault::deck("Pick a beat first")) };
                // Twice as fast, and from there back to half of it.
                let gap = if k.gap < 0.43 { k.gap * 2.0 } else { k.gap * 0.5 };
                let first = k.first.rem_euclid(gap);
                b.now.beat = Some(Beat { name: k.name.clone(), file: k.file.clone(), clip: k.clip.clone(), gap, first }.into());
                self.booth_changed();
            }
            Bo::Play => {
                if self.player.as_ref().is_some_and(|p| p.deck == BOOTH) {
                    return self.hush_booth();
                }
                self.booth_wants(Want::Play);
            }
            Bo::Start => self.booth_seek(0.0),
            Bo::Nudge(later) => {
                if b.now.heard().next().is_none() {
                    return self.fault(Fault::deck("There is no take that is on"));
                }
                b.now.takes.iter_mut().filter(|t| t.on).for_each(|t| t.at = (t.at + if later { 0.01 } else { -0.01 }).max(0.0));
                self.booth_changed();
            }
            Bo::Keep => self.booth_wants(Want::Keep),
            Bo::Tracks => self.booth_wants(Want::Tracks),
            Bo::Lead(i) => {
                b.now.lead = i;
                self.booth_changed();
            }
            Bo::Key(up) => {
                let k = &mut b.now.key;
                let n = (k.note * 2 + i32::from(k.minor) + if up { 1 } else { -1 }).rem_euclid(24);
                *k = Key { note: n / 2, minor: n % 2 == 1 };
                self.booth_changed();
            }
            Bo::Chorus(i) => {
                if b.now.chorus.contains(&i) {
                    b.now.chorus.retain(|c| *c != i)
                } else {
                    b.now.chorus.push(i)
                }
                self.booth_changed();
            }
            Bo::Alone => {
                b.now.chorus.clear();
                self.booth_changed();
            }
            Bo::Sound(i) => {
                // Into the words, so that more can be said about it.
                let t = b.thought.text.trim().trim_end_matches(',').to_string();
                let name = SOUNDS.get(i).map_or("", |s| s.name());
                b.thought.set(&if t.is_empty() { name.to_string() } else { format!("{t}, {name}") });
            }
            Bo::Think => {
                let words = b.thought.text.trim().to_string();
                if words.is_empty() {
                    return self.fault(Fault::deck("Type what you are thinking first: rain on a tin roof, a siren far away"));
                }
                b.thought.set("");
                let heard = noise::think(&words, 0.5, 0.6, 0).1;
                self.put_thought(words);
                if !heard.new.is_empty() {
                    self.deck_says(format!("I didn't know {}, so it got a sound of its own", heard.new.join(", ")));
                }
            }
            Bo::Behind(i) | Bo::Where(i) | Bo::Another(i) | Bo::Drop(i) => {
                let Some(x) = b.now.behind.get_mut(i) else { return };
                match a {
                    Bo::Behind(_) => x.on ^= true,
                    Bo::Where(_) => x.place = (x.place + 1) % WHERE.len(),
                    Bo::Another(_) => (x.turn, x.on) = (x.turn + 1, true),
                    _ => _ = b.now.behind.remove(i),
                }
                self.booth_changed();
            }
        }
    }

    pub fn booth_news(&mut self, n: BoothNews) {
        match n {
            BoothNews::Beats(all) => (self.booth.beats, self.booth.looking) = (all, false),
            BoothNews::Beat(r) => {
                self.booth.reading = false;
                match r {
                    // Another one was picked while this was read.
                    Ok((b, _)) if self.booth.picked.as_ref() != Some(&b.file) => {}
                    Ok((b, key)) => {
                        (self.booth.now.beat, self.booth.now.key, self.booth.at) = (Some(b.into()), key, 0.0);
                        self.booth_changed();
                    }
                    Err(f) => self.fault(f),
                }
            }
            BoothNews::Voice(file, r) => {
                self.booth.reading = false;
                match r {
                    Ok(c) if !c.is_empty() => {
                        // Then it isn't the beat as well.
                        self.booth.now.beat.take_if(|b| b.file == file);
                        let name = self.add_take(file, c, 0.0);
                        self.deck_says(format!("It is {name} now, from the beginning of the beat"));
                    }
                    Ok(_) => self.fault(Fault::deck("There is nothing in that recording")),
                    Err(f) => self.fault(f),
                }
            }
            BoothNews::Opened(b) => {
                let (w, flow, bad) = *b;
                if self.booth.flow == Flow::default() {
                    self.booth.flow = flow;
                }
                bad.into_iter().for_each(|f| self.fault(f));
                // Whoever was quicker than the disk is right.
                if self.booth.now == Wish::default() {
                    self.booth.picked = w.beat.as_ref().map(|b| b.file.clone());
                    self.booth.now = w;
                    self.cook_booth();
                }
            }
            BoothNews::Cooked(b) => {
                (self.booth.made, self.booth.done) = (Some(b.0), b.1);
                self.booth.busy = false;
                // What is heard goes on where it is, in the new way.
                let mix = self.booth.done.mix.clone();
                if self.recorder.is_none()
                    && let Some(p) = self.player.as_mut().filter(|p| p.deck == BOOTH)
                    && !p.swap(&mix)
                {
                    self.booth.at = p.at() as f32 / RATE as f32;
                    self.play_booth();
                }
                self.cook_booth();
                self.serve_booth();
            }
        }
    }

    pub fn booth_next(&self) -> (usize, String) {
        let b = &self.booth;
        let say = |n, t: &str| (n, t.to_string());
        if self.recorder.is_some() {
            return match self.player.as_ref().map(Player::counting) {
                Some(s) if s > 0.0 => say(2, "Four clicks, and then it's you."),
                _ => say(2, "Go. Press STOP REC when you have finished."),
            };
        }
        if b.reading {
            return say(2, "Listening to it: how fast it is, and in what key.");
        }
        if b.now.beat.is_none() && b.now.takes.is_empty() {
            return say(2, "Pick a beat in the list and press RECORD. Wear headphones, or the microphone hears the beat too.");
        }
        if b.now.heard().next().is_none() {
            return say(2, "Press RECORD. Four clicks, and then it's you. Do as many takes as you like, all of them are kept.");
        }
        if b.busy {
            return say(3, "Making your voices.");
        }
        if b.now.behind.is_empty() {
            return say(4, "Try the voices in 3 while it plays. Then type what you are thinking in 4, and hear it behind you.");
        }
        say(1, "Change anything while it plays. KEEP IT when it's epic, or ALL TRACKS to move every part by itself.")
    }
}

/// One microphone on the first of two inputs would only be in the left ear.
fn one_side(clip: &mut Clip) {
    let side = |k: usize| clip.frames.iter().fold(0f32, |m, f| m.max(f[k].abs()));
    let (l, r) = (side(0), side(1));
    if l.max(r) > 30.0 * l.min(r) {
        let k = usize::from(r > l);
        clip.frames.iter_mut().for_each(|f| *f = [f[k]; 2]);
    }
}

pub fn about(app: &App, a: Bo) -> String {
    let b = &app.booth;
    match a {
        Bo::List(false) => "The sounds of your project, to rap over. KEEP IT on any page puts one there.".into(),
        Bo::List(true) => "Everything you recorded here. Those that are lit are heard.".into(),
        Bo::Row(_) if b.takes => "Switches this take on or off. None is ever thrown away.".into(),
        Bo::Row(i) => b.beats.get(b.scroll + i).map_or("A sound of your project.".into(), |x| format!("Raps go over this one: {}.", x.0)),
        Bo::NoBeat => "Record without a beat, with nothing in your ears.".into(),
        Bo::AsVoice => "The picked sound is a voice you recorded somewhere else: use it as a take.".into(),
        Bo::Double => "How fast the beat is. If the clicks are half as fast as you count, or twice, press it.".into(),
        Bo::Rec => "Four clicks, then the beat from where the line is, and you. The recording is kept just as it was.".into(),
        Bo::Play => "Everything together, from the line. Space does the same.".into(),
        Bo::Start => "Puts the line at the beginning.".into(),
        Bo::Nudge(l) => format!("Moves your voice a hundredth of a second {}, if it isn't quite on the beat.", if l { "later" } else { "earlier" }),
        Bo::Keep => "Saves all of it as a new song in the project, and puts it in your player.".into(),
        Bo::Tracks => "Puts the beat, the voice, the chorus and what is behind on tracks of their own, on ALL TRACKS.".into(),
        Bo::Lead(i) => LEADS[i.min(LEADS.len() - 1)].about.into(),
        Bo::Key(_) => "The key that tuned voices and harmonies sing in. It is guessed from the beat: change it if they sound wrong.".into(),
        Bo::Group(i) => format!("Shows the voices called {}.", vox::GROUPS[i.min(7)].to_lowercase()),
        Bo::Chorus(i) => format!("{} Made from your own voice.", CHORUSES[i.min(CHORUSES.len() - 1)].about),
        Bo::Alone => "No other voices, only yours.".into(),
        Bo::Kind(i) => format!("Shows the sounds called {}.", noise::GROUPS[i.min(noise::GROUPS.len() - 1)].to_lowercase()),
        Bo::Sound(i) => {
            format!("Puts \"{}\" in the box. Add words of your own, like far away, huge, slow, rising.", SOUNDS.get(i).map_or("", |s| s.name()))
        }
        Bo::Think => "Makes what you typed into sound, behind your voice. A word it doesn't know gets a sound of its own.".into(),
        Bo::Behind(i) => b.now.behind.get(i).map_or("Something behind the song.".into(), |x| format!("\"{}\": switches it on or off.", x.words)),
        Bo::Where(_) => "Where it is heard: all the way, only at the beginning or the end, or leading into every eighth bar.".into(),
        Bo::Another(_) => "The same words, another time: no two are alike.".into(),
        Bo::Drop(_) => "Takes it away.".into(),
        Bo::Level(i) => format!("How loud {} is. Drag it. Twice puts it back.", LANES[i.min(3)].to_lowercase()),
        Bo::Lane(4) => "All of it together. Press anywhere to go to that bar.".into(),
        Bo::Lyrics => "Your words, large, with a ball that bounces from one to the next on the beat. Again for the timelines.".into(),
        Bo::Source(_) => "Where the words come from: the song's own, or any tab of your NOTEPAD.".into(),
        Bo::Bar(l) => format!("The words begin one bar {}. Put them after the intro.", if l { "later" } else { "earlier" }),
        Bo::Beats => "How long every line lasts. Four beats are one bar.".into(),
        Bo::Feel if !b.flow.taps.is_empty() => "The ball goes as you tapped it. Press to put it back on the beat.".into(),
        Bo::Feel => FEELS[b.flow.feel.min(FEELS.len() - 1)].1.into(),
        Bo::Tap => "Your own flow: the beat plays, and you press SPACE on every word as you would rap it. Press again when you have enough.".into(),
        Bo::Hit => "Your words. While you tap, press here or SPACE on each of them.".into(),
        Bo::Lane(i) => format!("The {} by itself. Amber is low and blue is high. Press anywhere to go to that bar.", LANES[i.min(3)].to_lowercase()),
    }
}

/// `sue-no-decks rap VOICE.wav OUT.wav [--beat FILE] [--lead NAME] [--chorus NAME] [--behind "RAIN, SIRENS"]`
pub fn command(args: &[String]) -> Result<(), Fault> {
    let how = "sue-no-decks rap VOICE.wav OUT.wav [--beat FILE] [--at SECONDS] [--lead NAME] [--chorus NAME].. [--behind WORDS].. [--where PLACE]";
    let bad = |a: &str| Fault::deck(format!("I don't understand {a}. {how}"));
    let names = |all: Vec<&str>| Fault::deck(format!("There is no such one. There are: {}", all.join(", ")));
    let mut files = vec![];
    let mut w = Wish { chorus: vec![], ..Wish::default() };
    let mut at = 0.0;
    let mut rest = args.iter();
    while let Some(a) = rest.next() {
        let mut value = || rest.next().ok_or_else(|| bad(a));
        match a.as_str() {
            "--beat" => {
                let (b, key) = read_beat(value()?.as_ref())?;
                (w.beat, w.key) = (Some(b.into()), key);
            }
            "--at" => at = value()?.parse::<f32>().ok().filter(|a| (0.0..3600.0).contains(a)).ok_or_else(|| bad(a))?,
            "--lead" => {
                let v = value()?;
                let found = LEADS.iter().position(|l| l.name.eq_ignore_ascii_case(v));
                w.lead = found.ok_or_else(|| names(LEADS.iter().map(|l| l.name).collect()))?;
            }
            "--chorus" => {
                let v = value()?;
                let found = CHORUSES.iter().position(|c| c.name.eq_ignore_ascii_case(v));
                w.chorus.push(found.ok_or_else(|| names(CHORUSES.iter().map(|c| c.name).collect()))?);
            }
            "--behind" => w.behind.push(Behind { words: value()?.clone(), turn: 0, place: 0, on: true }),
            "--where" => {
                let v = value()?;
                let place = WHERE.iter().position(|p| p.eq_ignore_ascii_case(v)).ok_or_else(|| names(WHERE.to_vec()))?;
                w.behind.last_mut().ok_or_else(|| bad(a))?.place = place;
            }
            f if files.len() < 2 && !f.starts_with("--") => files.push(PathBuf::from(f)),
            _ => return Err(bad(a)),
        }
    }
    let [voice, to] = &files[..] else { return Err(Fault::deck(how)) };
    w.takes.push(Take { name: "TAKE 1".into(), file: voice.clone(), clip: Clip::load(voice)?.into(), at, on: true });
    let c = w.cook(&Cooked::default());
    c.mix.save(to)?;
    println!("{:.0} beats a minute, {}, {:.0} seconds in {}", 60.0 / w.gap(), w.key_name(), c.mix.seconds(), to.display());
    for (name, l) in LANES.iter().zip(&c.lanes) {
        println!("  {name:<8} {:.3}", fx::strong(&l.frames));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(seconds: f32, hz: f32, g: f32) -> Clip {
        let one = |i: usize| [(i as f32 / RATE as f32 * hz * std::f32::consts::TAU).sin() * g; 2];
        Clip { frames: (0..frame(seconds)).map(one).collect() }
    }

    fn loud(c: &Clip, a: f32, b: f32) -> f32 {
        c.frames[frame(a)..frame(b)].iter().fold(0f32, |m, f| m.max(f[0].abs()))
    }

    #[test]
    fn takes_choruses_and_thoughts_become_one_song() {
        let mut a = App::new("/nonexistent".into(), Arc::new(|_| {}));
        a.booth(Bo::Play);
        assert!(a.console.last().unwrap().text.contains("nothing yet"));
        a.booth.now.beat = Some(Beat { name: "b".into(), file: "b".into(), clip: tone(12.0, 90.0, 0.3).into(), gap: 0.25, first: 0.0 }.into());
        a.booth.busy = true;
        assert_eq!(a.add_take("1".into(), tone(2.0, 200.0, 0.2), 1.0), "TAKE 1");
        a.add_take("2".into(), tone(2.0, 220.0, 0.2), 6.0);
        a.add_take("3".into(), tone(2.0, 240.0, 0.2), 1.2);
        // The third was rapped over the first.
        assert_eq!(a.booth.now.takes.iter().map(|t| t.on).collect::<Vec<_>>(), [false, true, true]);
        a.booth.now.lead = 0;
        a.booth(Bo::Alone);
        let one = a.booth.now.cook(&Cooked::default());
        assert_eq!(one.mix.frames.len(), frame(12.0));
        assert!(loud(&one.lanes[1], 0.0, 1.1) < 1e-3 && loud(&one.lanes[1], 1.5, 3.0) > 0.05 && loud(&one.lanes[1], 4.0, 5.9) < 1e-3);
        assert!(loud(&one.lanes[2], 0.0, 12.0) == 0.0 && one.shapes.iter().all(|s| s.len() <= POINTS));
        a.booth(Bo::Chorus(0));
        a.booth.thought.set("thunder and bananas");
        a.booth(Bo::Think);
        assert!(a.console.last().unwrap().text.contains("bananas"));
        for _ in 0..3 {
            a.booth(Bo::Where(0));
        }
        a.booth_level(0, 0.0);
        let two = a.booth.now.cook(&one);
        assert!(loud(&two.lanes[2], 1.5, 3.0) > 0.01 && loud(&two.lanes[0], 0.0, 12.0) == 0.0);
        // Before the ninth bar, and not at the beginning.
        assert!(loud(&two.lanes[3], 7.0, 8.0) > 0.005 && loud(&two.lanes[3], 0.0, 5.9) == 0.0);
        // The lead didn't change, so it isn't made again.
        assert!(two.stems.iter().any(|s| one.stems.get(s.0).is_some_and(|o| Arc::ptr_eq(o, s.1))));
        assert!(two.mix.frames.iter().flatten().all(|v| v.abs() < 1.0));
        let kept = serde_json::to_string(&a.booth.now.saved(&Flow { bar: 3, ..Flow::default() })).unwrap();
        let s: Saved = serde_json::from_str(&kept).unwrap();
        assert_eq!(s.flow.bar, 3);
        // One from before there were words is read as well.
        let old = kept.replace(",\"flow\"", ",\"else\"");
        assert_eq!(serde_json::from_str::<Saved>(&old).unwrap().flow, Flow::default());
        assert_eq!((s.takes.len(), s.chorus, s.behind.len()), (3, vec!["TIGHT DOUBLE".to_string()], 1));
    }

    #[test]
    fn words_come_from_where_there_are_some_and_are_tapped() {
        let mut a = App::new("/nonexistent".into(), Arc::new(|_| {}));
        a.booth(Bo::Lyrics);
        assert!(a.booth.flow.on && !a.booth_verse().hint.is_empty());
        a.booth(Bo::Tap);
        assert!(a.booth.tapping.is_none() && a.console.last().unwrap().text.contains("no words"));
        a.script.set("[Hook]\nmoney on the table\ncold harbour");
        let v = a.booth_verse();
        assert_eq!((v.rows[0].len(), v.rows[1].len(), v.hint.as_str()), (4, 2, ""));
        a.booth(Bo::Bar(true));
        a.booth(Bo::Beats);
        assert_eq!((a.booth.flow.bar, a.booth.flow.beats), (1, 8));
        a.booth.tapping = Some(vec![1.0, 1.4, 1.6]);
        assert!(a.booth_verse().tapping);
        a.booth(Bo::Tap);
        let w = flow::words(&a.booth_words().1, &a.booth.flow, 0.5, 0.0);
        assert_eq!((w[0].at, w[2].at), (1.0, 1.6));
        // Another line length has nothing to do with what was tapped.
        a.booth(Bo::Beats);
        assert!(a.booth.flow.taps.is_empty());
    }

    #[test]
    fn a_beat_is_counted_and_what_is_behind_never_has_a_hole() {
        let dir = std::env::temp_dir().join(format!("decks-booth-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut c = tone(20.0, 220.0, 0.05);
        let click = meter::count_in(4, 60.0 / 92.0);
        let mut at = 0.1f32;
        while at < 18.0 {
            c.lay(frame(at), &click.slice(0..4800));
            at += 60.0 / 92.0;
        }
        c.save(&dir.join("x.wav")).unwrap();
        let (b, _) = read_beat(&dir.join("x.wav")).unwrap();
        assert!((60.0 / b.gap - 92.0).abs() < 1.5, "{}", 60.0 / b.gap);
        std::fs::remove_dir_all(dir).unwrap();
        let mut f = vec![[0f32; 2]; 100_000];
        put_behind(&mut f, &vec![[1.0; 2]; 30_000], 0, 0, 1000);
        assert!(f[1000..99_000].iter().all(|v| (0.9..1.5).contains(&v[0])));
        for p in 1..4 {
            put_behind(&mut f, &vec![[1.0; 2]; 200_000], p, 0, 1000);
            put_behind(&mut [], &[[1.0; 2]], p, 0, 1000);
        }
    }
}
