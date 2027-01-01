//! A whole song as a recording, made on this computer without the internet: a music model plans it, and a
//! second one plays it, drums, guitars, voice and room together. Both are programs of their own, in the
//! person's data folder. Without them the desk's own band plays, as before.

use crate::app::{App, Event};
use crate::like::Li;
use crate::maker::{COMPUTER, WriteNews};
use crate::pages::{Page, Sing};
use decks_core::audio::{Clip, RATE};
use decks_core::write::{self, Want};
use decks_core::{Fault, data_dir, files, state_dir, voices, words};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// How long a song can be, in seconds.
pub const LONG: [u16; 5] = [45, 90, 120, 180, 240];
/// Kinds of music for somebody who said nothing.
const ANY: [&str; 12] = [
    "slow electric blues",
    "warm soul with a tight band",
    "1970s hard rock",
    "peaceful acoustic folk",
    "jazz quartet in a small club",
    "heavy doom rock",
    "funk with horns",
    "piano and strings, tender",
    "desert blues",
    "country rock",
    "reggae with an organ",
    "ambient, calm and healing",
];
/// Who plans a song, and who plays it, by a part of the model's name. FINE plays it in fifty steps and
/// not in eight: it takes several times as long, and strokes and cymbals are clearer.
const PLANS: &str = "-lm-";
const PLAYS: &str = "turbo";
const FINE: &str = "-sft";
/// Megabytes a model needs beside its own size: for its memory of the song, the words and the sound.
const BESIDE: u64 = 1500;
/// And what is left for everything else that is open.
const OTHERS: u64 = 1100;

/// A song on its way.
pub struct Job {
    stop: Arc<AtomicBool>,
    pub playing: bool,
    since: Instant,
    guess: f32,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

pub struct Taken {
    clip: Clip,
    name: String,
    pace: f32,
    fine: bool,
    /// What it was made from, for when it is to be sung again.
    of: Made,
}

/// Kept beside a recording.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Made {
    style: String,
    words: String,
}

impl Made {
    fn beside(song: &Path) -> PathBuf {
        song.with_extension("song.json")
    }
}

pub enum TakeNews {
    /// It is still at it. True: the plan is ready, and now it is played.
    Step(Arc<AtomicBool>, bool),
    Done(Arc<AtomicBool>, Result<Box<Taken>, Fault>),
}

/// The person's own, or what came with the program.
fn bin() -> PathBuf {
    let own = data_dir().join("studio/bin");
    if own.is_dir() { own } else { decks_core::came_with("lib", "studio").unwrap_or(own) }
}

fn models() -> PathBuf {
    let own = data_dir().join("studio/models");
    if own.is_dir() { own } else { decks_core::came_with("share", "studio").unwrap_or(own) }
}

/// Everything that is needed is on this computer.
pub fn here() -> bool {
    !cfg!(test)
        && ["ace-lm", "ace-synth"].iter().all(|f| bin().join(f).is_file())
        && [PLANS, PLAYS].iter().all(|k| best(&sizes(), k, u64::MAX).is_some())
}

/// The slow player with the clearer sound is here as well.
pub fn fine_here() -> bool {
    !cfg!(test) && best(&sizes(), FINE, u64::MAX).is_some()
}

/// Every model there is, and how many megabytes it has.
fn sizes() -> Vec<(String, u64)> {
    let all = std::fs::read_dir(models()).into_iter().flatten().flatten();
    all.filter_map(|e| Some((e.file_name().into_string().ok()?, std::fs::metadata(e.path()).ok()?.len() >> 20)))
        .filter(|m| m.0.ends_with(".gguf"))
        .collect()
}

/// The largest model of a kind that fits in the free memory, because of two the larger one is the better.
/// The two kinds are never in memory together. If none fits, the smallest.
fn best(all: &[(String, u64)], kind: &str, free: u64) -> Option<(String, u64)> {
    let mut of: Vec<&(String, u64)> = all.iter().filter(|m| m.0.starts_with("acestep-") && m.0.contains(kind)).collect();
    of.sort_by_key(|m| m.1);
    of.iter().rev().find(|m| m.1.saturating_add(BESIDE + OTHERS) <= free).or(of.first()).map(|m| (*m).clone())
}

/// Memory nobody uses, in megabytes.
fn free() -> u64 {
    let text = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let line = text.lines().find_map(|l| l.strip_prefix("MemAvailable:"));
    line.and_then(|l| l.split_whitespace().next()?.parse::<u64>().ok()).map_or(u64::MAX, |k| k / 1024)
}

/// What the models are told, in the words they were taught with. A band's sound is said by what it is like,
/// never by its name.
fn told(w: &Want, like: &str) -> String {
    let style = if w.style.trim().is_empty() { ANY[w.seed as usize % ANY.len()].to_string() } else { w.style.trim().replace('\n', ", ") };
    let who = if sung(w) == "[Instrumental]" { String::new() } else { voices::told(w.from, w.singer) };
    let mut out = if who.is_empty() { style.clone() } else { format!("{who}. {style}") };
    if write::machines(&style).is_none() {
        out += ". Played live by real musicians in one room, expressive, every stroke heard, wide dynamics, uncompressed, recorded on tape";
    }
    if !like.is_empty() {
        out += &format!(". {like}");
    }
    out += match w.wild {
        0 | 1 => ". Calm and simple",
        2..=5 => "",
        6..=8 => ". Adventurous, with unexpected turns",
        _ => ". Experimental, strange and surprising",
    };
    if !w.ideas.is_empty() {
        out += &format!(". The song is about: {}", w.ideas.join("; "));
    }
    if !w.avoid.is_empty() {
        out += &format!(". Without {}", w.avoid.join(", "));
    }
    out
}

/// Own words are sung. Ideas without words: the model makes up the words. Nothing: nobody sings.
fn sung(w: &Want) -> &str {
    match (words::has_words(&w.script), w.ideas.is_empty()) {
        (true, _) => &w.script,
        (_, false) => "",
        _ => "[Instrumental]",
    }
}

fn run(program: &str, request: &Path, more: &[&str], stop: &AtomicBool, mut tick: impl FnMut()) -> Result<(), Fault> {
    let bin = bin();
    let log = request.with_extension(format!("{program}.log"));
    let out = std::fs::File::create(&log).map_err(|e| Fault::deck(format!("{}: {e}", log.display())))?;
    let err = out.try_clone().map_err(Fault::deck)?;
    // If the desk goes, so does this.
    let mut c = match Path::new("/usr/bin/setpriv").exists() {
        true => {
            let mut c = Command::new("/usr/bin/setpriv");
            c.args(["--pdeathsig", "KILL", "nice", "-n", "10"]).arg(bin.join(program));
            c
        }
        false => Command::new(bin.join(program)),
    };
    c.arg("--models").arg(models()).arg("--request").arg(request).args(more).env("LD_LIBRARY_PATH", &bin);
    let mut run = c.stdin(Stdio::null()).stdout(out).stderr(err).spawn().map_err(|e| Fault::deck(format!("The studio didn't start: {e}")))?;
    let mut n = 0;
    loop {
        if let Some(s) = run.try_wait().map_err(Fault::deck)? {
            if s.success() {
                return Ok(());
            }
            let said = std::fs::read_to_string(&log).unwrap_or_default();
            let last = said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("it said nothing").to_string();
            return Err(Fault::deck(format!("The song couldn't be made: {}. AT ONCE still works", crate::desk::cut(last.trim(), 160))));
        }
        if stop.load(Relaxed) {
            let _ = run.kill();
            let _ = run.wait();
            return Err(Fault::deck("Stopped"));
        }
        std::thread::sleep(Duration::from_millis(100));
        n += 1;
        if n % 10 == 0 {
            tick();
        }
    }
}

/// The models often end a song early and leave silence behind it.
fn trimmed(mut c: Clip) -> Clip {
    let loud = |f: &[f32; 2]| f[0].abs().max(f[1].abs()) > 0.003;
    let end = c.frames.iter().rposition(loud).map_or(0, |i| i + 1);
    let end = (end + RATE as usize / 2).min(c.frames.len());
    c.frames.truncate(end);
    let from = end.saturating_sub(RATE as usize / 2);
    c.fade(from..end, true);
    c
}

fn take(w: &Want, like: &str, long: u16, (planner, player): (&str, &str), stop: &AtomicBool, mut step: impl FnMut(bool)) -> Result<Taken, Fault> {
    let since = Instant::now();
    let room = state_dir().join(format!("studio-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&room);
    std::fs::create_dir_all(&room).map_err(|e| Fault::deck(format!("{}: {e}", room.display())))?;
    let ask = room.join("song.json");
    let fine = player.contains(FINE);
    let mut v = json!({
        "lm_model": planner, "synth_model": player, "caption": told(w, like), "lyrics": sung(w), "vocal_language": w.from.map_or("en", |o| o.code),
        "duration": long, "inference_steps": if fine { 50 } else { 8 }, "guidance_scale": 1.0, "shift": if fine { 1.0 } else { 3.0 }, "seed": w.seed >> 1, "output_format": "wav24"
    });
    if let Some(b) = write::speed(&w.style.to_lowercase()) {
        v["bpm"] = json!(b.round() as u32);
    }
    let r = std::fs::write(&ask, v.to_string())
        .map_err(Fault::deck)
        .and_then(|_| run("ace-lm", &ask, &["--max-seq", if long > 120 { "4096" } else { "3072" }], stop, || step(false)))
        .and_then(|_| {
            step(true);
            run("ace-synth", &room.join("song0.json"), &[], stop, || step(true))
        })
        .and_then(|_| Clip::load(&room.join("song00.wav")));
    // The planner may have made up the words.
    let plan = std::fs::read(room.join("song0.json")).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
    let words = plan.and_then(|p| p["lyrics"].as_str().map(str::to_string)).unwrap_or_else(|| sung(w).to_string());
    let _ = std::fs::remove_dir_all(&room);
    let clip = trimmed(r?);
    if clip.seconds() < 5.0 {
        return Err(Fault::deck("What came was silent. Press MAKE again for another"));
    }
    let name = if w.title.is_empty() { title(&w.style) } else { w.title.clone() };
    let of = Made { style: w.style.clone(), words };
    Ok(Taken { clip, name, pace: since.elapsed().as_secs_f32() / f32::from(long), fine, of })
}

/// A name out of the words for the sound.
fn title(style: &str) -> String {
    let short: Vec<&str> = style.split([',', '\n']).map(str::trim).filter(|s| !s.is_empty()).take(2).collect();
    let text = if short.is_empty() { "A surprise".into() } else { short.join(", ") };
    let mut c = text.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).take(48).collect())
}

pub fn clock(seconds: f32) -> String {
    format!("{}:{:02}", seconds as u32 / 60, seconds as u32 % 60)
}

impl App {
    /// THIS COMPUTER makes a whole recording, and not a song for the band.
    pub fn records(&self) -> bool {
        self.config.maker == COMPUTER && self.maker.studio && !self.config.at_once
    }

    pub fn song_long(&self) -> u16 {
        self.config.song_long.unwrap_or(LONG[1])
    }

    /// How long it takes to make, measured on this computer the last time.
    pub fn record_wait(&self) -> f32 {
        let pace = if self.maker.fine && self.config.fine { self.config.pace_fine.unwrap_or(7.0) } else { self.config.pace.unwrap_or(2.0) };
        pace * f32::from(self.song_long())
    }

    /// The band whose sound a new recording gets, if one was picked.
    pub fn song_like(&self) -> Option<usize> {
        let name = self.config.song_like.as_ref()?;
        self.like.all.iter().position(|b| b.name == *name)
    }

    pub fn next_song_like(&mut self) {
        self.open_likes();
        let n = self.song_like().map_or(0, |i| i + 1);
        self.config.song_like = self.like.all.get(n).map(|b| b.name.clone());
        if self.like.all.is_empty() {
            self.deck_says("No band has been learned yet. BAND SOUND learns one from its records");
        }
        self.settings_stay();
    }

    pub fn record_song(&mut self, w: Want) {
        if self.maker.job.take().is_some() {
            return self.deck_says("Stopped. Nothing was kept");
        }
        let (all, free) = (sizes(), free());
        let pick = |kind| best(&all, kind, free).zip(best(&all, kind, u64::MAX));
        let fine = self.maker.fine && self.config.fine;
        let (Some((planner, plans)), Some((player, plays))) = (pick(PLANS), pick(if fine { FINE } else { PLAYS })) else { return };
        let need = planner.1.max(player.1) + BESIDE;
        if free < need {
            return self.fault(Fault::deck(format!(
                "This needs {:.1} GB of free memory and there are {:.1}. Close something big, or press AT ONCE",
                need as f32 / 1000.0,
                free as f32 / 1000.0
            )));
        }
        if planner != plans || player != plays {
            self.deck_says("There isn't enough free memory for the biggest models, so the next ones down make this song");
        }
        let like = self.song_like().and_then(|i| self.like.all.get(i)).map_or(String::new(), |b| b.about.clone());
        let (stop, long, post) = (Arc::new(AtomicBool::new(false)), self.song_long(), self.post.clone());
        self.maker.job = Some(Job { stop: stop.clone(), playing: false, since: Instant::now(), guess: self.record_wait() });
        std::thread::spawn(move || {
            let r = take(&w, &like, long, (&planner.0, &player.0), &stop, |playing| {
                post(Event::Write(WriteNews::Take(TakeNews::Step(stop.clone(), playing))))
            });
            post(Event::Write(WriteNews::Take(TakeNews::Done(stop, r.map(Box::new)))));
        });
    }

    pub fn take_news(&mut self, n: TakeNews) {
        let which = match &n {
            TakeNews::Step(w, _) | TakeNews::Done(w, _) => w,
        };
        let Some(job) = self.maker.job.as_mut().filter(|j| Arc::ptr_eq(&j.stop, which)) else { return };
        let r = match n {
            TakeNews::Step(_, playing) => {
                job.playing = playing;
                return self.touch();
            }
            TakeNews::Done(_, r) => r,
        };
        self.maker.job = None;
        let t = match r {
            Ok(t) => *t,
            Err(f) => return self.fault(f),
        };
        *(if t.fine { &mut self.config.pace_fine } else { &mut self.config.pace }) = Some(t.pace);
        self.settings_stay();
        if let Err(f) = self.keep_take(t) {
            self.fault(f);
        }
    }

    fn keep_take(&mut self, t: Taken) -> Result<(), Fault> {
        let root = self.project.as_ref().map(|p| p.root.join("takes")).ok_or_else(|| Fault::deck("Open a project first"))?;
        std::fs::create_dir_all(&root).map_err(|e| Fault::deck(format!("{}: {e}", root.display())))?;
        let path = files::free(&root, &files::safe_name(&t.name), ".wav");
        let title = path.file_stem().map_or(t.name, |n| n.to_string_lossy().into_owned());
        t.clip.save(&path)?;
        let of = serde_json::to_vec_pretty(&t.of).map_err(Fault::deck)?;
        decks_core::write_file(&Made::beside(&path), &of, false).map_err(|e| Fault::deck(format!("Can't keep its words: {e}")))?;
        self.maker.taken = Some(title.clone());
        // Whoever waits for it hears it. Whoever does something else isn't interrupted.
        let waits = self.at_the_maker() && self.recorder.is_none();
        if waits {
            self.player = None;
        }
        self.made(&path, title, t.clip);
        if !waits {
            return Ok(());
        }
        let Some(i) = self.song_like() else {
            self.play_song();
            return Ok(());
        };
        self.turn(Page::Like);
        self.like.down = 0;
        self.like_act(Li::Row(i));
        self.like_act(Li::From(0));
        self.like_act(Li::Play);
        Ok(())
    }

    pub fn record_next(&self) -> String {
        if let Some(j) = &self.maker.job {
            let what = if j.playing { "Playing and recording it" } else { "Writing it" };
            let left = j.guess - j.since.elapsed().as_secs_f32();
            let when = if left > 3.0 { format!("about {} to go", clock(left)) } else { "nearly there".into() };
            return format!("{what}: {when}. You can do something else meanwhile.");
        }
        match &self.maker.taken {
            Some(t) => format!("\"{t}\" is in your player and in the project. Make another, or give it a band's sound."),
            None => format!("Press MAKE THE SONG. It takes about {}, and then it plays.", clock(self.record_wait())),
        }
    }

    /// What it will do about words.
    pub fn record_sings(&self) -> &'static str {
        match self.wordsmith() {
            Sing::Nobody | Sing::Suno => "Nobody sings.",
            _ if self.words_here() => "Your words are sung.",
            _ if !self.maker.ideas.is_empty() => "It makes up words from your ideas, and sings them.",
            _ => "No words yet, so nobody sings.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_told_what_was_said_and_never_more_silence_than_music() {
        let w = Want { style: "slow blues, 70 bpm".into(), wild: 3, ..Want::default() };
        assert!(told(&w, "").starts_with("slow blues, 70 bpm. Played live"));
        assert!(!told(&Want { style: "techno".into(), wild: 3, ..Want::default() }, "").contains("musicians"));
        assert_eq!(sung(&w), "[Instrumental]");
        assert_eq!(sung(&Want { ideas: vec!["a bus".into()], ..w.clone() }), "", "the model writes them");
        assert_eq!(sung(&Want { script: "[Verse]\nhey you".into(), ..w }), "[Verse]\nhey you");
        let mut frames = vec![[0.2; 2]; RATE as usize * 6];
        frames.resize(RATE as usize * 13, [0.0; 2]);
        assert!((trimmed(Clip { frames }).seconds() - 6.5).abs() < 0.01);
        let from = voices::find("FRENCH");
        let w = Want { style: "jazz".into(), from, singer: 2, ..Want::default() };
        assert!(!told(&w, "").contains("singer"), "nobody sings, so nobody is from anywhere");
        assert!(told(&Want { script: "[Verse]\noh la la".into(), ..w }, "").starts_with("Female singer from France"));
        assert_eq!(title("slow blues, sad, violin"), "Slow blues, sad");
        assert_eq!(title(""), "A surprise");
    }

    #[test]
    fn the_best_models_that_fit_make_the_song() {
        let all: Vec<(String, u64)> = [
            ("acestep-5Hz-lm-1.7B", 1900),
            ("acestep-5Hz-lm-4B", 4300),
            ("acestep-v15-turbo", 2400),
            ("acestep-v15-xl-turbo-Q5", 3400),
            ("acestep-v15-xl-turbo-Q8", 5100),
            ("acestep-v15-xl-sft", 5200),
            ("vae", 300),
        ]
        .map(|(n, s)| (n.to_string(), s))
        .into();
        let two = |free| [PLANS, PLAYS].map(|k| best(&all, k, free).unwrap().0);
        assert_eq!(two(u64::MAX), ["acestep-5Hz-lm-4B", "acestep-v15-xl-turbo-Q8"]);
        assert_eq!(two(6900), ["acestep-5Hz-lm-4B", "acestep-v15-xl-turbo-Q5"]);
        assert_eq!(two(6100), ["acestep-5Hz-lm-1.7B", "acestep-v15-xl-turbo-Q5"]);
        assert_eq!(two(1000), ["acestep-5Hz-lm-1.7B", "acestep-v15-turbo"], "and then it says how much is missing");
        assert!(best(&all[6..], PLAYS, u64::MAX).is_none());
    }

    #[test]
    fn stopping_is_one_press_and_late_news_is_nobodys() {
        let mut a = App::new("/nonexistent".into(), Arc::new(|_| {}));
        a.act(crate::app::Act::Page(Page::Make));
        a.maker.studio = true;
        assert!(a.records() && !a.written());
        let stop = Arc::new(AtomicBool::new(false));
        a.maker.job = Some(Job { stop: stop.clone(), playing: false, since: Instant::now(), guess: 90.0 });
        a.take_news(TakeNews::Step(stop.clone(), true));
        assert!(a.maker.job.as_ref().is_some_and(|j| j.playing) && a.record_next().contains("to go"));
        a.act(crate::app::Act::Write(crate::maker::Wr::Make));
        assert!(a.maker.job.is_none() && stop.load(Relaxed));
        a.take_news(TakeNews::Done(stop, Err(Fault::deck("Stopped"))));
        a.config.at_once = true;
        a.act(crate::app::Act::Write(crate::maker::Wr::Make));
        assert!(a.written(), "the band is still there");
    }
}
