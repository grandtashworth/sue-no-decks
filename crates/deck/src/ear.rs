//! Running the listener, which splits a song into parts and writes down its notes. It is a
//! program of its own: it can be stopped, it gives way to everything else on the computer, and
//! its memory is given back when it ends.

use decks_core::audio::Clip;
use decks_core::{Fault, files, write_file};
use decks_score::Song;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// HTDemucs with six parts, by Meta, in ONNX form. One fixed version, checked when it arrives.
const MODEL: &str =
    "https://huggingface.co/StemSplitio/htdemucs-6s-onnx/resolve/49df9b6989cf2150840ea65b0bef77a2e471b678/htdemucs_6s_fp16weights.onnx";
const SHA256: &str = "7ce55792e2231c93fbf92de95f5fd5b3a5e6c89f7db690dfd693e8f1dce56869";
pub const MODEL_MB: u64 = 136;

pub fn model() -> PathBuf {
    decks_core::data_dir().join("models/htdemucs-6s.onnx")
}

pub enum Said {
    Step(String, f32),
    /// The folder with the parts and the files, and what was heard.
    Done(Result<(PathBuf, String), Fault>),
}

/// A listener at work. Dropping it stops it.
pub struct Work {
    pub step: String,
    pub done: f32,
    child: Arc<Mutex<Option<Child>>>,
    stop: Arc<AtomicBool>,
}

impl Drop for Work {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(c) = self.child.lock().ok().and_then(|mut c| c.take()).as_mut() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

pub struct Order {
    pub clip: Clip,
    pub title: String,
    pub parts: PathBuf,
    /// Split it first. Otherwise it is taken as one instrument.
    pub split: bool,
}

/// What a sound most likely is, going by its name: parts that were split are named after it.
fn instrument(name: &str) -> &'static str {
    let n = name.to_lowercase();
    let table = [
        ("bass", "bass"),
        ("drum", "drums"),
        ("vocal", "voice"),
        ("voice", "voice"),
        ("mic", "voice"),
        ("piano", "keys"),
        ("key", "keys"),
        ("other", "other"),
    ];
    table.iter().find(|t| n.contains(t.0)).map_or("guitar", |t| t.1)
}

fn program() -> PathBuf {
    let beside = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("sue-no-decks-ear"))).filter(|p| p.is_file());
    beside.unwrap_or_else(|| "sue-no-decks-ear".into())
}

pub fn start(o: Order, say: impl Fn(Said) + Send + 'static) -> Work {
    let work = Work { step: "Starting".into(), done: 0.0, child: Arc::default(), stop: Arc::default() };
    let (child, stop) = (work.child.clone(), work.stop.clone());
    std::thread::spawn(move || {
        let done = listen(&o, &child, &stop, &say);
        if !stop.load(Relaxed) {
            say(Said::Done(done));
        }
    });
    work
}

fn listen(o: &Order, child: &Mutex<Option<Child>>, stop: &AtomicBool, say: &impl Fn(Said)) -> Result<(PathBuf, String), Fault> {
    let model = model();
    if o.split && !model.is_file() {
        decks_suno::download(MODEL, &model, SHA256, |d| {
            say(Said::Step("Fetching the splitter, once".into(), d));
            !stop.load(Relaxed)
        })?;
    }
    let stem = files::safe_name(&o.title);
    let wav = o.clip.wav()?;
    // The same sound goes back to its own folder, and what was already split is used again.
    let same = |d: &Path| std::fs::read(d.join("song.wav")).is_ok_and(|b| b == wav);
    let first = o.parts.join(&stem);
    let folder = if !first.exists() || same(&first) { first } else { files::free(&o.parts, &stem, "") };
    let again = same(&folder);
    write_file(&folder.join("song.wav"), &wav, false).map_err(|e| Fault::deck(format!("Can't write to {}: {e}", folder.display())))?;

    let mut c = Command::new("nice");
    c.args(["-n", "10"]).arg(program()).arg(folder.join("song.wav")).arg(&folder).args(["--title", &o.title]);
    if o.split {
        c.arg("--model").arg(&model);
        if again {
            c.arg("--again");
        }
    } else {
        c.args(["--kind", instrument(&o.title)]);
    }
    let mut run = c
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| Fault::deck(format!("Can't start the listener, sue-no-decks-ear: {e}")))?;
    let (out, mut err) = (run.stdout.take(), run.stderr.take());
    if let Ok(mut slot) = child.lock() {
        *slot = Some(run);
    }
    if stop.load(Relaxed) {
        return Err(Fault::deck("Stopped"));
    }
    for line in out.into_iter().flat_map(|o| BufReader::new(o).lines()).map_while(Result::ok) {
        let v: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
        if let Some(step) = v["step"].as_str() {
            say(Said::Step(step.into(), v["done"].as_f64().unwrap_or(0.0) as f32));
        }
    }
    let mut why = String::new();
    if let Some(e) = &mut err {
        let _ = e.read_to_string(&mut why);
    }
    let ended = child.lock().ok().and_then(|mut c| c.take()).and_then(|mut c| c.wait().ok());
    if !ended.is_some_and(|s| s.success()) {
        let why = why.trim().lines().last().unwrap_or("").to_string();
        let why = if why.is_empty() { "it was closed, perhaps for want of memory".into() } else { why };
        return Err(Fault::deck(format!("The listener stopped: {why}")));
    }
    let notes = std::fs::read(folder.join("notes.json")).map_err(Fault::deck)?;
    let song: Song = serde_json::from_slice(&notes).map_err(Fault::deck)?;
    if song.parts.iter().all(|p| p.notes.is_empty()) {
        return Err(Fault::deck("No notes were heard in that"));
    }
    let save = |end: &str, bytes: &[u8]| write_file(&folder.join(format!("{stem}.{end}")), bytes, false).map_err(Fault::deck);
    save("gp5", &decks_score::gp5(&song))?;
    save("mid", &decks_score::midi(&song))?;
    save("musicxml", decks_score::musicxml(&song).as_bytes())?;
    Ok((folder, summary(&song)))
}

fn summary(song: &Song) -> String {
    let s = song.write();
    const MAJOR: [&str; 13] = ["Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#"];
    const MINOR: [&str; 13] = ["Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#", "G#", "D#"];
    let i = (s.key + 6).clamp(0, 12) as usize;
    let key = if s.minor { format!("{} minor", MINOR[i]) } else { format!("{} major", MAJOR[i]) };
    let parts: Vec<String> = song.parts.iter().map(|p| format!("{} {}", p.name.to_lowercase(), p.notes.len())).collect();
    format!("about {:.0} beats a minute, {key}. Notes: {}", s.tempo, parts.join(", "))
}

/// Open a score with the program made for it, if it is here, or whatever the desktop chooses.
pub fn open(path: &Path) -> Result<&'static str, Fault> {
    let end = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let first: &[&'static str] = match end.as_str() {
        "gp" | "gp3" | "gp4" | "gp5" | "gpx" | "tg" | "ptb" => &["tuxguitar"],
        "musicxml" | "mxl" | "mscz" | "mscx" => &["musescore4", "mscore4", "musescore3", "mscore3", "musescore", "mscore"],
        _ => &[],
    };
    for program in first.iter().copied().chain(["xdg-open"]) {
        let run = Command::new(program).arg(path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        if let Ok(mut c) = run {
            std::thread::spawn(move || c.wait());
            return Ok(program);
        }
    }
    Err(Fault::deck(format!("Nothing here can open {}", path.display())))
}

#[test]
fn a_part_is_known_by_its_name() {
    assert_eq!(["bass", "drums.wav", "My Vocals 2", "riff"].map(instrument), ["bass", "drums", "voice", "guitar"]);
}
