//! Old Windows plugins (VST 2, 32 bit). Their code can't be let into a 64-bit program, so a small one
//! of 32 bits opens them (crates/plug32). It is packed in here, runs from memory, and once it has the
//! plugin it can only calculate: no files, no network. It is asked once for every sound.

use crate::{Any, TAIL};
use decks_core::audio::{Frame, RATE};
use decks_core::data_dir;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::time::Duration;

static LOADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/plug32"));
/// How late a plugin may be, in frames.
const LATE: usize = RATE as usize / 2;

pub fn is(file: &Path) -> bool {
    file.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll"))
}

/// The desk's own folder for them, those that came with it, and where other programs on Linux keep theirs.
pub fn places() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".vst"));
    std::iter::once(data_dir().join("plugins")).chain(decks_core::came_with("lib", "plugins")).chain(home).collect()
}

/// Ask the plugin something, and get the lines it says and the sound it gives.
fn ask(file: &Path, what: Vec<u8>, most: Duration) -> Any<(Vec<String>, Vec<u8>)> {
    if LOADER.is_empty() {
        return Err("this desk was built without the part that opens Windows plugins".into());
    }
    let mem = std::fs::File::from(rustix::fs::memfd_create("sue-no-decks-plug32", rustix::fs::MemfdFlags::CLOEXEC)?);
    (&mem).write_all(LOADER)?;
    let path = format!("/proc/{}/fd/{}", std::process::id(), mem.as_raw_fd());
    let mut child = Command::new(path).arg(file).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let (mut to, mut from) = (child.stdin.take().ok_or("no way in")?, child.stdout.take().ok_or("no way out")?);
    // If it stops before it has heard everything, its answer says why.
    std::thread::spawn(move || to.write_all(&what));
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut all = vec![];
        let done = from.read_to_end(&mut all).map(|_| all);
        // Nobody listens any more when it took too long.
        let _ = tx.send(done);
    });
    let said = rx.recv_timeout(most);
    if said.is_err() {
        child.kill()?;
    }
    child.wait()?;
    let said = said.map_err(|_| "it didn't finish")??;
    let (mut lines, mut sound, mut at) = (vec![], vec![], 0);
    while let Some(n) = said[at..].iter().position(|b| *b == b'\n') {
        let line = String::from_utf8_lossy(&said[at..at + n]).into_owned();
        at += n + 1;
        match line.split_once('\t') {
            Some(("fail", why)) => return Err(why.into()),
            Some(("sound", n)) => {
                let end = at + n.parse::<usize>()?;
                sound = said.get(at..end).ok_or("it stopped in the middle")?.to_vec();
                at = end;
            }
            _ if line == "end" => return Ok((lines, sound)),
            _ => lines.push(line),
        }
    }
    Err("it stopped by itself".into())
}

pub fn look(file: &Path) -> Any<Value> {
    let all = ask(file, b"look\n".to_vec(), Duration::from_secs(20))?.0;
    let one = |k: &str| all.iter().find_map(|l| l.strip_prefix(k)?.strip_prefix('\t')).unwrap_or("").trim().to_string();
    let stem = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let name = [one("name"), one("product"), stem].into_iter().find(|n| !n.is_empty()).unwrap_or_default();
    let count = |k: &str| one(k).parse::<usize>().unwrap_or(0);
    let dials: Vec<Value> = all.iter().filter_map(|l| dial(l)).collect();
    Ok(json!([{
        "id": name, "file": file, "name": name, "by": one("maker"), "about": "An old Windows plugin.", "features": ["windows"],
        "changes_sound": count("ins") > 0 && count("outs") > 0 && count("synth") == 0,
        "plays": count("synth") > 0 && count("outs") > 0, "dials": dials,
    }]))
}

/// Send a sound through. `sets` are the dials that aren't as they were made, by number.
pub fn through(file: &Path, sound: &[Frame], told: &[crate::Told], sets: &[(String, bool)], round: bool) -> Any<Vec<Frame>> {
    let n = sound.len();
    if n == 0 {
        return Ok(vec![]);
    }
    let tail = TAIL * RATE as usize;
    let turns = if round { tail.div_ceil(n).clamp(1, 24) } else { 0 };
    let all = if round { (turns + 1) * n + crate::blend(n) + LATE } else { n + tail + LATE };
    let mut what = if told.is_empty() { format!("run {}", all * 8) } else { format!("play {all} {}", told.len()) };
    for (set, number) in sets {
        let (i, v) = set.split_once('=').filter(|_| *number).ok_or("the dials of a Windows plugin are set with --dial NUMBER=VALUE")?;
        what += &format!(" {}={}", i.parse::<u32>()?, v.parse::<f32>()?.clamp(0.0, 1.0));
    }
    what.push('\n');
    let mut what = what.into_bytes();
    for (at, m) in told {
        what.extend((*at as u32).to_le_bytes());
        what.extend([m[0], m[1], m[2], 0]);
    }
    for i in 0..if told.is_empty() { all } else { 0 } {
        let f = if round { sound[i % n] } else { sound.get(i).copied().unwrap_or_default() };
        f.iter().for_each(|v| what.extend(v.to_le_bytes()));
    }
    let (said, raw) = ask(file, what, Duration::from_secs(60 + all as u64 / u64::from(RATE)))?;
    let late = said.iter().find_map(|l| l.strip_prefix("late\t")?.parse::<usize>().ok()).unwrap_or(0).min(LATE);
    let number = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let mut made: Vec<Frame> = raw.chunks_exact(8).map(|b| [number(&b[..4]), number(&b[4..])]).collect();
    if made.len() != all || made.iter().flatten().any(|v| !v.is_finite()) {
        return Err("it gave back something that isn't sound".into());
    }
    made.drain(..turns * n + late);
    if round {
        made.truncate(n + crate::blend(n));
        crate::join(&mut made, n);
    } else {
        ring_out(&mut made, n);
    }
    Ok(made)
}

/// An amplifier hisses for ever. What is 70 dB below the loudest is over, and the end of it is faded.
fn ring_out(made: &mut Vec<Frame>, n: usize) {
    let loud = |f: &Frame| f[0].abs().max(f[1].abs());
    let floor = (made.iter().map(loud).fold(0f32, f32::max) * 3e-4).max(1e-5);
    let end = made.iter().rposition(|f| loud(f) > floor).map_or(n, |i| (i + 1).max(n));
    made.truncate(end);
    let fade = (end - n).min(RATE as usize / 4);
    for (i, f) in made[end - fade..].iter_mut().enumerate() {
        let k = 1.0 - i as f32 / fade as f32;
        *f = [f[0] * k, f[1] * k];
    }
}

/// "dial", number, where it is, name, what it says, unit. One without a name does nothing.
fn dial(line: &str) -> Option<Value> {
    let mut p = line.strip_prefix("dial\t")?.split('\t');
    let (id, at, name) = (p.next()?.parse::<u32>().ok()?, p.next()?.parse::<f64>().ok()?, p.next()?.trim());
    let says = p.next().unwrap_or("").trim().to_lowercase();
    let switch = says == "on" || says == "off";
    let names: Vec<&str> = if switch { vec!["OFF", "ON"] } else { vec![] };
    // They all go from 0 to 1, whatever they do.
    (!name.is_empty()).then(|| json!({ "id": id, "name": name, "low": 0.0, "high": 1.0, "normal": at, "steps": switch, "unit": "", "names": names }))
}

#[test]
fn what_a_windows_plugin_says_is_read() {
    let d = dial("dial\t6\t1.000000\tTransGate-GATEON\tOn\t").unwrap();
    assert_eq!((d["id"].as_u64(), d["normal"].as_f64(), d["steps"].as_bool()), (Some(6), Some(1.0), Some(true)));
    assert!(dial("dial\t2\t0.5\t\t\t").is_none() && dial("name\tX").is_none());
    let mut hiss = vec![[0.5; 2]; 100];
    hiss.extend(vec![[1e-4; 2]; 50_000]);
    ring_out(&mut hiss, 100);
    assert_eq!(hiss.len(), 100, "hiss isn't music");
}

/// The loader really starts, and says what is wrong with a file instead of crashing.
#[test]
fn what_is_no_plugin_is_turned_down() {
    if LOADER.is_empty() {
        return;
    }
    let f = std::env::temp_dir().join(format!("no-plugin-{}.dll", std::process::id()));
    for bytes in [&b""[..], b"MZ", &[0x4d, 0x5a].repeat(200), LOADER] {
        std::fs::write(&f, bytes).unwrap();
        let why = look(&f).unwrap_err().to_string();
        assert!(why.contains("isn't a 32-bit Windows plugin"), "{why}");
    }
    std::fs::remove_file(&f).unwrap();
}
