//! Taking songs apart into patterns and samples, and putting other instruments in, from the
//! command line. The desk's own page uses the same functions.

use crate::ear;
use decks_core::audio::Clip;
use decks_core::mine::{self, Raw};
use decks_core::pattern::Pattern;
use decks_core::project::Config;
use decks_core::recipe::RECIPES;
use decks_core::{Fault, files, fx, music, replay, shelf, touch, write_file};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc;
use std::time::Duration;

/// Where songs from the collection are split. It can be made again, so it isn't in a project.
fn split() -> PathBuf {
    decks_core::data_dir().join("split")
}

/// Whatever a song comes as, made ready to take apart. The second is whose it is, if that isn't
/// the person themselves.
pub fn open(from: &Path, mine: bool, stop: &AtomicBool, say: impl Fn(&str, f32)) -> Result<(Raw, Option<String>), Fault> {
    let sheet = from.extension().is_some_and(|e| e.eq_ignore_ascii_case("json"));
    if from.is_dir() || sheet {
        // A sheet is written by the one whose song it is. A folder doesn't say.
        let other = (!mine && !sheet).then(|| "somebody".to_string());
        return Ok((mine::raw(from)?, other));
    }
    if files::kind(from) != Some(files::Kind::Sound) {
        return Err(Fault::deck(format!("{} isn't a sound, a song sheet or a folder that was split", from.display())));
    }
    let place = Config::load()?.music.unwrap_or_default();
    let all = music::load().unwrap_or_default();
    let full = from.canonicalize().unwrap_or_else(|_| from.to_path_buf());
    let known = music::whose(&all, &place, &full);
    let title = known.map_or_else(|| from.file_stem().unwrap_or_default().to_string_lossy().into_owned(), |t| format!("{} - {}", t.artist, t.title));
    let other = (!mine && !known.is_some_and(|t| place.is_mine(&t.artist))).then(|| known.map_or("somebody".into(), |t| t.artist.clone()));
    // A bought song can be picked as a file of one's own too. The file itself says by whom it is.
    let other = other.or_else(|| Clip::artist(from).filter(|a| !place.mine.is_empty() && !place.is_mine(a)));
    let (tx, rx) = mpsc::channel();
    let order = ear::Order { clip: Clip::load(from)?, title, parts: split(), split: true };
    let _work = ear::start(order, move |s| {
        let _ = tx.send(s);
    });
    loop {
        if stop.load(Relaxed) {
            return Err(Fault::deck("Stopped"));
        }
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(ear::Said::Step(step, done)) => say(&step, done),
            Ok(ear::Said::Done(r)) => return Ok((mine::raw(&r?.0)?, other)),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(_) => return Err(Fault::deck("The listener stopped without an answer")),
        }
    }
}

/// The shelf a song's samples go on: the person's own, or one that says whose they are.
pub fn shelf_for(other: Option<&str>) -> PathBuf {
    if other.is_none() { mine::folder() } else { shelf::folder().join("others") }
}

fn value<'a>(args: &'a [String], k: &str) -> Option<&'a str> {
    args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).map(String::as_str)
}

fn kind_of_music(args: &[String]) -> Result<String, Fault> {
    let Some(m) = value(args, "--music") else { return Ok(String::new()) };
    let all: Vec<&str> = RECIPES.iter().map(|r| r.name).collect();
    all.iter()
        .find(|r| r.eq_ignore_ascii_case(m))
        .map(|r| r.to_string())
        .ok_or_else(|| Fault::deck(format!("I don't know {m}. It can be {}", all.join(", "))))
}

/// How it is played.
fn style(args: &[String]) -> Result<&'static str, Fault> {
    touch::known(value(args, "--style").unwrap_or_default())
}

/// What it goes through: a set, or a list such as "ECHO 3, HALL 2".
fn effects(args: &[String]) -> Result<&str, Fault> {
    let e = value(args, "--effects").unwrap_or_default();
    // A set, a list, or a whole board of pedals.
    match decks_core::pedals::read(e) {
        Some(b) => b.map(|_| e),
        None => fx::known(e).map(|_| e),
    }
}

fn number(args: &[String], k: &str) -> Result<i32, Fault> {
    value(args, k).map_or(Ok(0), |v| v.parse().map_err(|_| Fault::deck(format!("{k} needs a number, not {v}"))))
}

pub fn command(what: &str, args: &[String]) -> Result<(), Fault> {
    let say = |s: &str| eprintln!("  {s}");
    let last = std::cell::RefCell::new(String::new());
    let step = |s: &str, _| {
        if last.replace(s.into()) != s {
            say(s);
        }
    };
    let on = AtomicBool::new(false);
    let first = args.first().filter(|a| !a.starts_with("--"));
    match what {
        "music" => {
            let words: Vec<&str> = args.iter().map(String::as_str).collect();
            if words == ["update"] {
                let place = Config::load()?.music.filter(|p| !p.index.is_empty());
                let place = place.ok_or_else(|| {
                    Fault::deck(format!("Say where your music is, under [music] in {}: index and folder", Config::path().display()))
                })?;
                let all = music::read(&decks_suno::index(&place.index)?)?;
                music::keep(&all)?;
                let gone = all.iter().step_by((all.len() / 500).max(1)).filter(|t| !place.folder.join(&t.file).is_file()).count();
                println!("{} songs in the list. Of 500 looked for in {}, {gone} are missing", all.len(), place.folder.display());
                return Ok(());
            }
            let all = music::load()?;
            let folder = Config::load()?.music.unwrap_or_default().folder;
            let found = music::search(&all, &words.join(" "));
            for t in found.iter().take(40) {
                println!("{} - {} ({} {})\n    {}", t.artist, t.title, t.year, t.album, folder.join(&t.file).display());
            }
            println!("{} found{}", found.len(), if found.len() > 40 { ", the first 40 shown" } else { "" });
        }
        "patterns" => {
            let from = first.ok_or_else(|| Fault::deck("sue-no-decks patterns SONG [--mine]"))?;
            let (raw, other) = open(from.as_ref(), args.iter().any(|a| a == "--mine"), &on, step)?;
            let (dir, all, got) = mine::gather(&raw, &shelf_for(other.as_deref()), other.as_deref(), say)?;
            for p in &all {
                let (a, _) = p.places[0];
                println!(
                    "{:<28} {} bar{}  {:>5.1} bpm  played {:>2}x  clearest at {}:{:04.1}",
                    p.name,
                    p.bars,
                    if p.bars == 1 { " " } else { "s" },
                    p.bpm,
                    p.places.len(),
                    a as u32 / 60,
                    a % 60.0
                );
            }
            println!("\n{} patterns, {} loops, {} drum sounds and {} notes, in {}", got.patterns, got.loops, got.hits, got.notes, dir.display());
            if let Some(o) = other {
                println!(
                    "This is by {o}, so it is on the shelf OTHERS. To study and practise with: don't publish it or send it to Suno. If it is your own song, add --mine"
                );
            }
        }
        "pattern" => {
            let file: &Path = first
                .ok_or_else(|| {
                    Fault::deck("sue-no-decks pattern FILE.txt [--move N] [--music KIND] [--style NAME | --style ALL] [--effects NAME] [--turn N]")
                })?
                .as_ref();
            let text = std::fs::read_to_string(file).map_err(|e| Fault::deck(format!("I can't read {}: {e}", file.display())))?;
            let mut p = Pattern::read(&text)?;
            let by = number(args, "--move")?;
            if by != 0 {
                p = p.moved(by);
                p.name = format!("{} {by:+}", p.name);
            }
            let (music, turn) = (kind_of_music(args)?, number(args, "--turn")?.max(0) as usize);
            let every = value(args, "--style").is_some_and(|s| s.eq_ignore_ascii_case("all"));
            let (clip, by) = p.play(&shelf::folder(), &music, (if every { "" } else { style(args)? }, effects(args)?), turn)?;
            // Next to the one it was made from, and never over it.
            let stem = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let dir = files::free(file.parent().unwrap_or(Path::new(".")), &format!("{stem} made"), "");
            p.save(&dir)?;
            clip.save(&dir.join(format!("{}.wav", files::safe_name(&p.name))))?;
            // The same notes on the same instrument, in every way of playing there is.
            for s in touch::STYLES.iter().filter(|_| every) {
                say(s.name);
                p.play(&shelf::folder(), &music, (s.name, effects(args)?), turn)?.0.save(&dir.join(format!(
                    "{} - {}.wav",
                    files::safe_name(&p.name),
                    s.name
                )))?;
            }
            write_file(&dir.join("sounds by.txt"), format!("{}\n", by.join("\n")).as_bytes(), false).map_err(Fault::deck)?;
            println!("{} beats at {} a minute, in {}\n{}", p.beats(), p.bpm, dir.display(), by.join("\n"));
        }
        _ => {
            let (Some(from), Some(to)) = (first, args.get(1).filter(|a| !a.starts_with("--"))) else {
                return Err(Fault::deck("sue-no-decks remix SONG FOLDER [--music KIND] [--style NAME] [--effects NAME] [--turn N]"));
            };
            let (raw, other) = open(from.as_ref(), args.iter().any(|a| a == "--mine"), &on, step)?;
            let r = replay::remix(
                &raw.song,
                &raw.tracks,
                &shelf::folder(),
                &kind_of_music(args)?,
                (style(args)?, effects(args)?),
                number(args, "--turn")?.max(0) as usize,
                say,
            )?;
            print!("{}", save(&r, &raw.song.title, to.as_ref())?);
            if let Some(o) = other {
                println!("The tune is still by {o}. A remix of it is to practise with, unless they agree");
            }
        }
    }
    Ok(())
}

/// Write a song that was played again: every track, both mixes, and who played what.
pub fn save(r: &replay::Replay, title: &str, dir: &Path) -> Result<String, Fault> {
    let mut text = format!("{title}\n\n");
    for p in &r.players {
        match &p.with {
            Ok(w) => text += &format!("{}: {w}, {} notes. Or: {}\n", p.name, p.notes, p.others.join("; ")),
            Err(why) => text += &format!("{}: not played. {why}\n", p.name),
        }
    }
    std::fs::create_dir_all(dir.join("tracks")).map_err(|e| Fault::deck(format!("{}: {e}", dir.display())))?;
    for (name, clip) in r.tracks.iter().chain(&r.voices) {
        clip.save(&dir.join("tracks").join(format!("{}.wav", files::safe_name(name))))?;
    }
    let (bare, full) = r.mixes();
    bare.save(&dir.join("without voice.wav"))?;
    if let Some(c) = full {
        c.save(&dir.join("with voice.wav"))?;
    }
    if !r.argued.is_empty() {
        text += &format!("\nHOW THE JUDGES CHOSE\n{}\n", r.argued.join("\n"));
    }
    text += &format!("\nWHAT IT GOES THROUGH\n{}\n", r.effects.join("\n"));
    text += &format!("\nTHE SOUNDS ARE BY\n{}\n", r.credits.join("\n"));
    let file = dir.join("who plays what.txt");
    write_file(&file, text.as_bytes(), false).map_err(|e| Fault::deck(format!("{}: {e}", file.display())))?;
    Ok(text)
}
