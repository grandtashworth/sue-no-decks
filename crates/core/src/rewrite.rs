//! A song as a script, and a changed script as a song again. What nobody touched is played just as
//! it was, to the millisecond; what was changed is played as it is written.

use crate::audio::Clip;
use crate::listen;
use crate::mine::{self, Raw};
use crate::replay::{self, Keep, Replay, Section, Sheet};
use crate::{Fault, files, write_file};
use decks_score::proof::{self, Finding, Mark, Report};
use decks_score::script::{self, Line, Script, bar};
use decks_score::{Kind, Note, Part, Song, Track};
use std::path::{Path, PathBuf};

/// What the text says about each player, by the names it has there.
const SAYS: [&str; 9] = ["describe", "with", "loud", "bright", "rings", "rough", "depth", "side", "effects"];

/// The song and the sheet a script starts from. The sheet is made up if nobody wrote one.
fn base(from: &Path, music: &str) -> Result<(Raw, Sheet), Fault> {
    let mut raw = mine::raw(from)?;
    let sheet = if from.is_dir() { replay::sheet(&raw.song, raw.tracks.clone(), music, 0, "") } else { replay::read(from)? };
    // The listener puts a deep line an octave wrong now and then. The script should say what is right.
    for p in raw.song.parts.iter_mut().filter(|p| p.kind != Kind::Drums) {
        let Some((_, s)) = sheet.stems.iter().find(|s| s.0.eq_ignore_ascii_case(&p.name)) else { continue };
        let by = replay::octave(&p.notes, &Clip::load(s)?);
        p.notes.iter_mut().for_each(|n| n.pitch = (i32::from(n.pitch) + by).clamp(0, 127) as u8);
    }
    Ok((raw, sheet))
}

fn write(from: &Path, raw: &Raw, sheet: &Sheet) -> Result<Script, Fault> {
    let time = script::time(&sheet.time).unwrap_or((4, 4));
    // The listener counts quarters.
    let time = if time.1 == 4 { time } else { (4, 4) };
    let form: Vec<(String, f32, f32)> = sheet.parts.iter().map(|p| (p.name.replace(',', " "), p.from, p.to)).collect();
    let mut s = Script::of(&raw.song, time, &form);
    let full = from.canonicalize().unwrap_or_else(|_| from.to_path_buf());
    for (k, v) in
        [("source", full.display().to_string()), ("music", sheet.music.clone()), ("style", sheet.style.clone()), ("effects", sheet.effects.clone())]
    {
        if !v.is_empty() {
            s.says.insert(k.into(), v);
        }
    }
    // Everybody is described once, by the first line they play.
    for p in &sheet.instruments {
        let Some(l) = s.lines.iter_mut().find(|l| replay::on(p, &l.name)) else { continue };
        let n = |v: f32| format!("{v}");
        let all = [
            Some(p.describe.clone()),
            p.with.clone(),
            Some(n(p.loud)),
            Some(n(p.sound.bright)),
            Some(n(p.sound.rings)),
            Some(n(p.sound.rough)),
            p.depth.map(n),
            Some(n(p.side)),
            p.effects.clone(),
        ];
        for (k, v) in SAYS.iter().zip(all) {
            if let Some(v) = v.filter(|v| !v.is_empty()) {
                l.says.insert(format!("{}, {k}", p.name.to_lowercase()), v.replace('\n', " "));
            }
        }
    }
    // As it reads back, so that it can be compared with what a person makes of it.
    Script::read(&s.text()).map_err(Fault::deck)
}

pub fn of(from: &Path, music: &str) -> Result<Script, Fault> {
    let (raw, sheet) = base(from, music)?;
    write(from, &raw, &sheet)
}

pub fn open(file: &Path) -> Result<Script, Fault> {
    let t = std::fs::read_to_string(file).map_err(|e| Fault::deck(format!("I can't read {}: {e}", file.display())))?;
    Script::read(&t).map_err(|e| Fault::deck(format!("{}: {e}", file.display())))
}

/// The script, and beside it the same as sheet music and as MIDI.
pub fn keep(s: &Script, to: &Path) -> Result<(), Fault> {
    let put = |p: &Path, b: &[u8]| write_file(p, b, false).map_err(|e| Fault::deck(format!("Can't write {}: {e}", p.display())));
    put(to, s.text().as_bytes())?;
    put(&to.with_extension("musicxml"), s.musicxml().as_bytes())?;
    put(&to.with_extension("mid"), &decks_score::midi(&s.song()))
}

/// The script of a song on the shelf in one time or another, written if it isn't there yet.
/// What a person changed in the first one goes along into the next.
pub fn shelved(dir: &Path, time: (u8, u8)) -> Result<PathBuf, Fault> {
    let first = dir.join("script.txt");
    if !first.is_file() {
        keep(&of(dir, "")?, &first)?;
    }
    let s = open(&first)?;
    if s.time == time {
        return Ok(first);
    }
    let to = dir.join(format!("script in {}-{}.txt", time.0, time.1));
    if !to.is_file() {
        keep(&s.in_time(time), &to)?;
    }
    Ok(to)
}

/// What the players do now, and which of it is new.
fn notes(now: &Script, was: &Script, raw: &Raw) -> (Vec<Track>, Vec<Note>) {
    let mut edited = Vec::new();
    let same_paper = now.time == was.time;
    let tracks = (now.lines.iter())
        .map(|l| {
            let before = was.lines.iter().find(|o| o.name == l.name);
            let played = raw.song.parts.iter().find(|p| p.name == l.name).map_or(&[][..], |p| &p.notes);
            let near = |t: f32, pitch: Option<u8>| {
                (played.iter())
                    .filter(|n| pitch.is_none_or(|p| if l.drums() { script::drum(n.pitch) == script::drum(p) } else { n.pitch == p }))
                    .filter(|n| (n.start - t).abs() < 0.12)
                    .min_by(|a, b| (a.start - t).abs().total_cmp(&(b.start - t).abs()))
            };
            let mut out: Vec<Note> = Vec::new();
            for (e, mut n) in l.notes.iter().zip(now.heard(l)) {
                let kept = same_paper && before.is_some_and(|b| b.notes.contains(e));
                match near(n.start, Some(e.pitch)).filter(|_| kept) {
                    Some(o) => out.push(*o),
                    None => {
                        // Another note at the same moment is still played at that moment.
                        if let Some(o) = near(n.start, None).filter(|_| same_paper) {
                            n.end += o.start - n.start;
                            n.start = o.start;
                        }
                        n.start = n.start.max(0.0);
                        n.end = n.end.max(n.start + 0.03);
                        out.push(n);
                        edited.push(n);
                    }
                }
            }
            out.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
            out.dedup_by(|b, a| a.start == b.start && a.pitch == b.pitch);
            Track { name: l.name.clone(), drums: l.drums(), notes: out, ..Track::default() }
        })
        .collect();
    (tracks, edited)
}

fn tell(sheet: &mut Sheet, now: &Script, was: &Script) -> Result<Vec<String>, Fault> {
    let mut did = Vec::new();
    for (k, to) in [("music", &mut sheet.music), ("style", &mut sheet.style), ("effects", &mut sheet.effects)] {
        let v = now.says.get(k).cloned().unwrap_or_default();
        if v != was.says.get(k).cloned().unwrap_or_default() {
            did.push(format!("{k}: {v}"));
            *to = v;
        }
    }
    for l in &now.lines {
        let before = was.lines.iter().find(|o| o.name == l.name);
        let gone = before.into_iter().flat_map(|b| b.says.keys()).filter(|k| !l.says.contains_key(*k));
        for k in l.says.keys().chain(gone) {
            let v = l.says.get(k).map_or("", |v| v);
            if before.is_some_and(|b| b.says.get(k).map_or("", |v| v) == v) || k == "kind" {
                continue;
            }
            let bad = |why: &str| Fault::deck(format!("{}, \"{k}: {v}\": {why}", l.name));
            let (who, what) = k.rsplit_once(", ").ok_or_else(|| bad("say who it is about, as in \"trumpet, loud: 4\""))?;
            let p = sheet.instruments.iter_mut().find(|p| p.name.eq_ignore_ascii_case(who)).ok_or_else(|| bad("nobody here has that name"))?;
            let n = || v.parse::<f32>().map_err(|_| bad("that should be a number"));
            let some = (!v.is_empty()).then(|| v.to_string());
            match what {
                "describe" => p.describe = v.into(),
                "with" => p.with = some,
                "effects" => p.effects = some,
                "depth" => p.depth = if v.is_empty() { None } else { Some(n()?) },
                "loud" => p.loud = n()?,
                "bright" => p.sound.bright = n()?,
                "rings" => p.sound.rings = n()?,
                "rough" => p.sound.rough = n()?,
                "side" => p.side = n()?,
                _ => return Err(bad(&format!("I know {}", SAYS.join(", ")))),
            }
            did.push(format!("{k}: {v}"));
        }
    }
    Ok(did)
}

/// Play the song as the script has it now. `work` is a folder for what is made on the way.
pub fn regenerate(now: &Script, root: &Path, work: &Path, mut done: impl FnMut(&str)) -> Result<(Replay, Vec<String>), Fault> {
    let from = now.says.get("source").ok_or_else(|| Fault::deck("The script doesn't say which song it is of (source: ...)"))?;
    let (mut raw, mut sheet) = base(from.as_ref(), now.says.get("music").map_or("", |m| m))?;
    let was = write(from.as_ref(), &raw, &sheet)?;
    let mut did = tell(&mut sheet, now, &was)?;
    let mut was_heard = was.clone();
    let faster = now.bpm / was.bpm;
    let timed = now.clock.len() > 1 && (now.time != was.time || now.clock == was.clock);
    let mut now = now.clone();
    if (faster - 1.0).abs() > 0.002 && timed {
        // Another tempo: the song's own tracks go along, and so the voice stays.
        done(&format!("the song's own tracks at {:.0} beats a minute", now.bpm));
        did.push(format!("tempo: {:.1}", now.bpm));
        let dir = work.join("song at this tempo");
        std::fs::create_dir_all(&dir).map_err(|e| Fault::deck(format!("{}: {e}", dir.display())))?;
        let quick = |name: &str, f: &PathBuf| -> Result<PathBuf, Fault> {
            let to = dir.join(format!("{}.wav", files::safe_name(name)));
            Clip::load(f)?.at_speed(faster, false).save(&to)?;
            Ok(to)
        };
        for (k, f) in &mut sheet.stems {
            *f = quick(k, f)?;
        }
        if let Some(a) = &mut sheet.audio {
            *a = quick("whole song", a)?;
        }
        sheet.parts.iter_mut().for_each(|p| (p.from, p.to) = (p.from / faster, p.to / faster));
        sheet.keep.iter_mut().for_each(|p| (p.from, p.to) = (p.from / faster, p.to / faster));
        raw.song.parts.iter_mut().flat_map(|p| &mut p.notes).for_each(|n| (n.start, n.end) = (n.start / faster, n.end / faster));
        for s in [&mut now, &mut was_heard] {
            s.clock.iter_mut().for_each(|t| *t /= faster);
        }
        sheet.bpm = now.bpm;
    } else if !timed {
        // Bars of another length: nothing of the recording fits any more, not even the voice.
        did.push("the bars have another length, so the song's own voice can't stay in".into());
        sheet.stems.clear();
        sheet.keep.clear();
        sheet.audio = None;
        sheet.bpm = now.bpm;
    }
    if now.time != was.time {
        did.push(format!("time: {}/{}", now.time.0, now.time.1));
        sheet.time = format!("{}/{}", now.time.0, now.time.1);
    }
    if !timed || now.form != was.form && now.time == was.time {
        let long = bar(now.time) as f32;
        sheet.parts = now
            .form
            .iter()
            .map(|(n, a, b)| Section { name: n.clone(), from: now.when((a - 1) as f32 * long), to: now.when(*b as f32 * long) })
            .collect();
    }
    let (tracks, edited) = notes(&now, &was_heard, &raw);
    let gone: usize =
        was.lines.iter().map(|b| b.notes.iter().filter(|e| !now.lines.iter().any(|l| l.name == b.name && l.notes.contains(e))).count()).sum();
    did.push(format!("{} notes are new or changed, {gone} of the old ones aren't there any more", edited.len()));
    if now.time == was.time && now.lines.iter().any(|l| replay::voice(&l.name) && was.lines.iter().any(|o| o.name == l.name && o.notes != l.notes)) {
        did.push("the voice is the song's own, so changed notes in its line aren't heard".into());
    }
    did.iter().for_each(|d| done(d));
    // What stays from the recording would be the old notes.
    sheet.keep.retain(|k: &Keep| replay::voice(&k.track) || !edited.iter().any(|n| k.from <= n.start && n.start < k.to));
    sheet.edited = edited;
    sheet.written = true;
    Ok((replay::perform(&sheet, tracks, root, true, done)?, did))
}

/// The track of the song that has this line and nothing else, if there is one.
fn own<'a>(l: &Line, all: &Script, raw: &'a Raw) -> Option<&'a PathBuf> {
    let f = raw.tracks.get(&l.name)?;
    let shared = all.lines.iter().any(|o| o.name != l.name && raw.tracks.get(&o.name) == Some(f));
    (!shared && !l.drums() && !replay::voice(&l.name) && proof::single(l)).then_some(f)
}

/// Hold a script against the rules of music, and against the recording: a wrong note can be very
/// good music, and only the recording knows that it is wrong.
pub fn check(s: &Script) -> Report {
    let mut r = proof::check(s);
    let Some(raw) = s.says.get("source").and_then(|f| mine::raw(f.as_ref()).ok()) else { return r };
    let long = bar(s.time);
    let (mut sum, mut looked) = (0.0, 0);
    let mut found = Vec::new();
    for l in &s.lines {
        let Some(c) = own(l, s, &raw).and_then(|f| Clip::load(f).ok()) else { continue };
        let t = listen::Track::new(&c.frames);
        for (e, n) in l.notes.iter().zip(s.heard(l)) {
            let Some(sure) = t.sure(&n) else {
                looked += 1;
                found.push(Finding {
                    test: SOUND.0,
                    line: l.name.clone(),
                    bar: (e.at / long) as usize + 1,
                    says: format!("{}, but the recording is silent there", script::name(e.pitch)),
                });
                continue;
            };
            looked += 1;
            // Measured on a song whose true notes are known: nine of ten right ones are above this, and
            // nine of ten wrong ones below.
            sum += if sure >= 0.92 { 1.0 } else { 0.0 };
            if sure < 0.75 {
                let best = t.best(&n).map_or(String::new(), script::name);
                found.push(Finding {
                    test: SOUND.0,
                    line: l.name.clone(),
                    bar: (e.at / long) as usize + 1,
                    says: format!("{}, but it sounds like {best}", script::name(e.pitch)),
                });
            }
        }
    }
    r.marks.insert(0, Mark { test: SOUND.0, asks: SOUND.1, of: 100.0 * sum / looked.max(1) as f32, looked });
    r.findings.extend(found);
    r
}

/// Put right what the ear got wrong. A line with a track to itself is read again from the sound; the
/// rest only where the song contradicts itself. This is for notes that were heard by a program:
/// it does harm to notes that were right.
pub fn mend(s: &mut Script) -> Result<Vec<String>, Fault> {
    let mut did = Vec::new();
    if let Some(raw) = s.says.get("source").and_then(|f| mine::raw(f.as_ref()).ok()) {
        for i in 0..s.lines.len() {
            // Tried and measured on a bass. Other lines have to be tried before they are trusted.
            if s.lines[i].says.get("kind").is_none_or(|k| k != "bass") {
                continue;
            }
            let Some(f) = own(&s.lines[i], s, &raw) else { continue };
            let old = s.heard(&s.lines[i]);
            let mut keys: Vec<u8> = old.iter().map(|n| n.pitch).collect();
            keys.sort_unstable();
            if keys.len() < 8 {
                continue;
            }
            let (low, high) = (keys[keys.len() / 50], keys[keys.len() * 49 / 50]);
            let loud = |t: f32| old.iter().min_by(|a, b| (a.start - t).abs().total_cmp(&(b.start - t).abs())).map_or(0.6, |n| n.loud);
            let new = listen::Track::new(&Clip::load(f)?.frames).line(low.saturating_sub(3), high + 3, loud);
            did.push(format!("{}: {} notes, read again from its own track, are {}", s.lines[i].name, old.len(), new.len()));
            let part = Part { name: s.lines[i].name.clone(), kind: Kind::Bass, notes: new };
            let song = Song { title: String::new(), artist: String::new(), beats: raw.song.beats.clone(), parts: vec![part] };
            s.lines[i].notes = Script::of(&song, s.time, &[]).lines.pop().map(|l| l.notes).unwrap_or_default();
        }
    }
    let all = proof::mend(s);
    for (test, _) in proof::TESTS {
        let n = all.iter().filter(|d| d.test == test).count();
        if n > 0 {
            did.push(format!("{test}: {n} put right"));
        }
    }
    Ok(did)
}

pub const SOUND: (&str, &str) = ("SOUND", "does the recording have this note? (lines with a track to themselves)");

#[cfg(test)]
mod tests {
    use super::*;

    fn raw() -> Raw {
        // Played by a person: a little beside the grid.
        let n = |b: f32, p: u8| Note { start: 1.0 + b * 0.5 + 0.013, end: 1.0 + b * 0.5 + 0.44, pitch: p, loud: 0.713 };
        let song = Song {
            title: "T".into(),
            artist: String::new(),
            beats: (0..17).map(|i| 1.0 + i as f32 * 0.5).collect(),
            parts: vec![Part { name: "Bass".into(), kind: Kind::Bass, notes: (0..16).map(|i| n(i as f32, 36 + (i % 4) as u8)).collect() }],
        };
        Raw { song, tracks: Default::default() }
    }

    #[test]
    fn only_what_was_changed_is_played_otherwise() {
        let r = raw();
        let sheet = replay::sheet(&r.song, Default::default(), "ROCK", 0, "");
        let was = write(Path::new("/nowhere"), &r, &sheet).unwrap();
        let (t, e) = notes(&was, &was, &r);
        assert!(e.is_empty());
        assert_eq!(t[0].notes, r.song.parts[0].notes, "untouched, it is what was played");
        let mut now = Script::read(&was.text().replacen("D2/4", "E2/4", 1)).unwrap();
        let (t, e) = notes(&now, &was, &r);
        // The other three bars say "= 1", so they change along.
        assert_eq!((e.len(), t[0].notes.len()), (4, 16), "{}", now.text());
        assert_eq!((e[0].pitch, e[0].start), (40, r.song.parts[0].notes[2].start));
        // And what is said about a player.
        let mut s = sheet.clone();
        assert!(tell(&mut s, &was, &was).unwrap().is_empty());
        let who = sheet.instruments[0].name.to_lowercase();
        now.lines[0].says.insert(format!("{who}, loud"), "5".into());
        tell(&mut s, &now, &was).unwrap();
        assert_eq!(s.instruments[0].loud, 5.0);
        now.lines[0].says.insert("nobody, loud".into(), "5".into());
        assert!(tell(&mut s, &now, &was).is_err());
    }
}
