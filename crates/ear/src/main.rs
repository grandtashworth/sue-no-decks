//! `sue-no-decks-ear SONG FOLDER [--model FILE] [--again] [--kind K] [--title T] [--artist A]`
//!
//! Splits a song into its parts and writes down the notes of each. The desk runs this as a
//! program of its own, so it can be stopped, it stays out of the way, and its memory is given
//! back when it ends. It says how far it is as one line of JSON at a time. Without a model it
//! listens to it as one instrument, `--kind` guitar, bass, keys, voice, drums or other.

mod beat;
mod drums;
mod pitch;
mod split;
mod strokes;

use decks_core::audio::{Clip, RATE, resample};
use decks_score::{Kind, Part, Song};
use serde_json::json;
use std::fs::File;
use std::path::{Path, PathBuf};

pub type Any<T> = Result<T, Box<dyn std::error::Error>>;

/// The model's name for a part, ours, and what it is.
const PARTS: [(&str, &str, Kind); 6] = [
    ("drums", "Drums", Kind::Drums),
    ("bass", "Bass", Kind::Bass),
    ("other", "Other", Kind::Other),
    ("vocals", "Vocals", Kind::Voice),
    ("guitar", "Guitar", Kind::Guitar),
    ("piano", "Piano", Kind::Keys),
];

fn say(step: &str, done: f32) {
    println!("{}", json!({ "step": step, "done": done }));
}

fn mono(clip: &Clip, rate: u32) -> Vec<f32> {
    let step = f64::from(RATE) / f64::from(rate);
    // Take away what the lower rate can't hold, or it comes back as notes that aren't there.
    let mut frames = clip.frames.clone();
    if step > 1.5 {
        let n = step.round() as usize * 2 + 1;
        let shape: Vec<f32> = (0..n).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * (i as f32 + 1.0) / (n as f32 + 1.0)).cos()).collect();
        let all: f32 = shape.iter().sum();
        let src = &clip.frames;
        for (i, f) in frames.iter_mut().enumerate() {
            let mut sum = [0.0; 2];
            for (k, w) in shape.iter().enumerate() {
                if let Some(s) = (i + k).checked_sub(n / 2).and_then(|j| src.get(j)) {
                    sum[0] += s[0] * w;
                    sum[1] += s[1] * w;
                }
            }
            *f = [sum[0] / all, sum[1] / all];
        }
    }
    resample(&frames, step).iter().map(|f| (f[0] + f[1]) * 0.5).collect()
}

fn loudness(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

/// Splitting takes about 2 GB and every processor, so only one song on this computer is split at a time. The next one
/// waits until the file is let go, which also happens if the program before it is stopped.
fn turn(at: &Path) -> Any<File> {
    std::fs::create_dir_all(at.parent().unwrap_or(Path::new("/")))?;
    let lock = File::options().create(true).append(true).open(at)?;
    if lock.try_lock().is_err() {
        say("Waiting for another song to be split", 0.0);
        lock.lock()?;
    }
    Ok(lock)
}

fn run() -> Any<()> {
    let mut again = false;
    let (mut free, mut model, mut title, mut artist, mut alone) = (Vec::new(), None, String::new(), String::new(), Kind::Guitar);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut next = || args.next().ok_or(format!("{a} needs something after it"));
        match a.as_str() {
            "--model" => model = Some(PathBuf::from(next()?)),
            "--title" => title = next()?,
            "--artist" => artist = next()?,
            "--again" => again = true,
            "--kind" => alone = serde_json::from_value(next()?.into())?,
            _ => free.push(PathBuf::from(a)),
        }
    }
    let [file, folder] = free.as_slice() else { return Err("usage: sue-no-decks-ear SONG FOLDER [--model FILE] [--title T] [--artist A]".into()) };
    std::fs::create_dir_all(folder)?;
    let env = ort::init().with_telemetry(false).build()?;
    say("Reading the song", 0.0);
    let clip = Clip::load(file).map_err(|f| f.to_string())?;
    let whole = mono(&clip, beat::RATE);

    // Parts already split can be written down again without the slow half of the work.
    let ready = again && PARTS.iter().all(|p| folder.join(format!("{}.wav", p.0)).is_file());
    if let Some(m) = model.as_ref().filter(|_| !ready) {
        let _turn = turn(&decks_core::data_dir().join("split.lock"))?;
        split::split(&env, m, &clip, folder, |d| say("Splitting it into parts", d))?;
    }
    let loud = loudness(&whole);
    drop(clip);

    say("Finding the beat", 0.0);
    let mut beats = beat::beats(&whole);
    let mut ear = pitch::Ear::new(&env)?;
    let mut parts = Vec::new();
    if model.is_none() {
        let clip = Clip::load(file).map_err(|f| f.to_string())?;
        let notes = if alone == Kind::Drums {
            drums::hits(&mono(&clip, drums::RATE))
        } else {
            ear.notes(&mono(&clip, pitch::RATE), alone, |d| say("Writing down the notes", d))?
        };
        let name = PARTS.iter().find(|p| p.2 == alone).map_or("Song", |p| p.1);
        parts.push(Part { name: name.into(), kind: alone, notes });
    } else {
        for (i, (from, name, kind)) in PARTS.into_iter().enumerate() {
            let done = |d: f32| say("Writing down the notes", (i as f32 + d) / PARTS.len() as f32);
            done(0.0);
            let stem = Clip::load(&folder.join(format!("{from}.wav"))).map_err(|f| f.to_string())?;
            // Next to nothing in it: the song has no such part, only leaks from the others.
            if loudness(&mono(&stem, beat::RATE)) < loud * 0.08 {
                continue;
            }
            let notes = if kind == Kind::Drums { drums::hits(&mono(&stem, drums::RATE)) } else { ear.notes(&mono(&stem, pitch::RATE), kind, done)? };
            if notes.len() > 3 {
                parts.push(Part { name: name.into(), kind, notes });
            }
        }
        pitch::one_owner(&mut parts);
        // Until here loud meant sure. From here on it means how hard it was played.
        for p in &mut parts {
            let from = PARTS.iter().find(|k| k.1 == p.name).map_or("", |k| k.0);
            let stem = Clip::load(&folder.join(format!("{from}.wav"))).map_err(|f| f.to_string())?;
            decks_core::pressure::mark(&stem.frames, &mut p.notes, p.kind);
        }
        // A singer first, then guitars: the order people expect to read.
        parts.sort_by_key(|p| [Kind::Voice, Kind::Guitar, Kind::Keys, Kind::Other, Kind::Bass, Kind::Drums].iter().position(|k| *k == p.kind));
    }
    beat::first_of_bar(&mut beats, &parts);
    let song = Song { title, artist, beats, parts };
    std::fs::write(folder.join("notes.json"), serde_json::to_vec(&song)?)?;
    std::fs::write(folder.join("song.mid"), decks_score::midi(&song))?;
    say("Done", 1.0);
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

#[test]
fn a_second_song_waits_for_the_first() {
    let at = std::env::temp_dir().join(format!("decks-turn-{}.lock", std::process::id()));
    let first = turn(&at).unwrap();
    let (tell, told) = std::sync::mpsc::channel();
    let to = at.clone();
    let second = std::thread::spawn(move || tell.send(turn(&to).is_ok()).unwrap());
    assert!(told.recv_timeout(std::time::Duration::from_millis(300)).is_err(), "two at once");
    drop(first);
    assert!(told.recv_timeout(std::time::Duration::from_secs(5)).unwrap());
    second.join().unwrap();
    std::fs::remove_file(at).unwrap();
}
