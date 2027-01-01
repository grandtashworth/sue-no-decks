//! `sue-no-decks-plug list`                 every plugin here that changes a sound, as JSON, with its dials
//! `sue-no-decks-plug run FILE ID IN OUT.wav [--set NAME=VALUE].. [--dial NUMBER=VALUE].. [--loop]`
//!
//! `sue-no-decks-plug play FILE ID IN.mid OUT.wav [--track NUMBER].. [--dial NUMBER=VALUE].. [--try SECONDS]`
//!
//! Sends a sound through a plugin, or has an instrument play a MIDI file. The plugin is one that somebody installed for any other music program. It is a
//! program of its own, because a plugin is other people's code: when one crashes, the desk goes on.
//! With `--try` it begins at the first note and plays no longer than that.
//! With `--loop` the sound is a loop, and what rings on after its end is there at its beginning.

mod windows;

use clack_extensions::audio_ports::{AudioPortInfoBuffer, PluginAudioPorts};
use clack_extensions::latency::PluginLatency;
use clack_extensions::params::{ParamInfoBuffer, ParamInfoFlags, PluginParams};
use clack_extensions::render::{PluginRender, RenderMode};
use clack_host::events::Match;
use clack_host::events::event_types::{MidiEvent, NoteOffEvent, NoteOnEvent, ParamValueEvent};
use clack_host::prelude::*;
use decks_core::audio::{Clip, Frame, RATE};
use serde_json::{Value, json};
use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

type Any<T> = Result<T, Box<dyn std::error::Error>>;

/// Frames that a plugin gets at a time.
const PIECE: usize = 512;
/// The longest a sound may ring on, in seconds.
const TAIL: usize = 12;

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// The only place where somebody else's code is let in. Its first act can be anything at all, which
/// is why this whole program is apart from the desk.
#[allow(unsafe_code)]
fn open(file: &Path) -> Any<PluginEntry> {
    // SAFETY: nothing can vouch for a plugin. It runs in a process that has nothing to lose.
    unsafe { PluginEntry::load(file) }.map_err(|e| format!("{} can't be opened: {e}", file.display()).into())
}

fn wake(entry: &PluginEntry, id: &str) -> Any<PluginInstance<()>> {
    let host = HostInfo::new("Sue-No-Decks", "Sue-No-Decks", "https://github.com/grandtashworth/sue-no-decks", env!("CARGO_PKG_VERSION"))?;
    Ok(PluginInstance::<()>::new(|()| (), |()| (), entry, &CString::new(id)?, &host)?)
}

struct Dial {
    id: ClapId,
    name: String,
    low: f64,
    high: f64,
    normal: f64,
    steps: bool,
    /// What comes after the number, such as " dB".
    unit: String,
    /// What each step is called.
    names: Vec<String>,
}

/// "-6.00 dB" at -6 is a number with " dB" after it. If the number is another one, it isn't known how it is counted.
fn unit(says: &str, value: f64) -> String {
    let says = says.trim();
    let end = says.find(|c: char| !(c.is_ascii_digit() || "+-.".contains(c))).unwrap_or(says.len());
    let same = says[..end].parse::<f64>().is_ok_and(|n| (n - value).abs() <= 0.01 * value.abs().max(1.0));
    let rest = says[end..].trim();
    if same && !rest.is_empty() && rest.len() < 8 { format!(" {rest}") } else { String::new() }
}

fn dials(p: &mut PluginInstance<()>) -> Vec<Dial> {
    let h = p.plugin_handle();
    let Some(ext) = h.get_extension::<PluginParams>() else { return vec![] };
    let mut all = vec![];
    for i in 0..ext.count(&h) {
        let mut b = ParamInfoBuffer::new();
        let Some(d) = ext.get_info(&h, i, &mut b) else { continue };
        if d.flags.intersects(ParamInfoFlags::IS_HIDDEN | ParamInfoFlags::IS_READONLY) {
            continue;
        }
        let says = |v: f64| {
            let mut said = [0u8; 64];
            ext.value_to_text(&h, d.id, v, &mut said).map(|t| text(t)).unwrap_or_default()
        };
        let steps = d.flags.contains(ParamInfoFlags::IS_STEPPED);
        let many = (d.max_value - d.min_value).round();
        // Steps that are only numbers need no names.
        let names: Vec<String> =
            if steps && (1.0..=40.0).contains(&many) { (0..=many as usize).map(|i| says(d.min_value + i as f64)).collect() } else { vec![] };
        let names = if names.iter().any(|n| n.is_empty() || n.parse::<f64>().is_ok()) { vec![] } else { names };
        all.push(Dial {
            id: d.id,
            name: text(d.name),
            low: d.min_value,
            high: d.max_value,
            normal: d.default_value,
            steps,
            unit: unit(&says(d.default_value), d.default_value),
            names,
        });
    }
    all
}

/// How many channels its ports have, in and out.
fn ports(p: &mut PluginInstance<()>) -> [Vec<usize>; 2] {
    let h = p.plugin_handle();
    let Some(ext) = h.get_extension::<PluginAudioPorts>() else { return [vec![2], vec![2]] };
    [true, false].map(|into| {
        let mut b = AudioPortInfoBuffer::new();
        (0..ext.count(&h, into)).filter_map(|i| ext.get(&h, i, into, &mut b).map(|p| p.channel_count as usize)).collect()
    })
}

/// What is in one file.
fn look(file: &Path) -> Any<Value> {
    let entry = open(file)?;
    let factory = entry.get_plugin_factory().ok_or("there are no plugins in it")?;
    let mut all = vec![];
    for d in factory.plugin_descriptors() {
        let Some(id) = d.id().map(|i| i.to_string_lossy().into_owned()) else { continue };
        let Ok(mut p) = wake(&entry, &id) else { continue };
        let [i, o] = ports(&mut p);
        let dials: Vec<Value> = dials(&mut p)
            .iter()
            .map(|d| json!({ "id": d.id.get(), "name": d.name, "low": d.low, "high": d.high, "normal": d.normal, "steps": d.steps, "unit": d.unit, "names": d.names }))
            .collect();
        let say = |c: Option<&std::ffi::CStr>| c.map(|c| c.to_string_lossy().into_owned()).unwrap_or_default();
        all.push(json!({
            "id": id, "file": file, "name": say(d.name()), "by": say(d.vendor()), "about": say(d.description()),
            "features": d.features().map(|f| f.to_string_lossy().into_owned()).collect::<Vec<_>>(),
            // What takes no sound makes one: those are played with `play`.
            "changes_sound": i.first().is_some_and(|n| *n > 0) && o.first().is_some_and(|n| *n > 0),
            "plays": d.features().any(|f| f.to_bytes() == b"instrument") && o.first().is_some_and(|n| *n > 0), "dials": dials,
        }));
    }
    Ok(all.into())
}

/// Where plugins are kept, by the standard.
fn places() -> Vec<PathBuf> {
    let own = std::env::var_os("CLAP_PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
    let home = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".clap"));
    own.into_iter().chain(home).chain(["/usr/lib/clap".into(), "/usr/local/lib/clap".into()]).collect()
}

fn files(dir: &Path, end: &str, deep: usize, out: &mut Vec<PathBuf>) {
    let mut all: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    all.sort();
    for p in all {
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case(end)) && p.is_file() {
            out.push(p);
        } else if p.is_dir() && deep > 0 {
            files(&p, end, deep - 1, out);
        }
    }
}

/// Every file is looked at by a process of its own, which gets half a minute at most, and four at a
/// time. After each a line says how many are done, for the valves on the desk.
fn list() -> Any<Value> {
    let mut all = vec![];
    places().iter().for_each(|d| files(d, "clap", 3, &mut all));
    windows::places().iter().for_each(|d| files(d, "dll", 3, &mut all));
    all.dedup();
    let me = std::env::current_exe()?;
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    println!("{}", json!({ "done": 0, "of": all.len() }));
    let work = || {
        let mut mine = vec![];
        loop {
            let i = next.fetch_add(1, Relaxed);
            let Some(f) = all.get(i) else { return mine };
            mine.push((i, look_apart(&me, f)));
            println!("{}", json!({ "done": done.fetch_add(1, Relaxed) + 1, "of": all.len() }));
        }
    };
    let mut said: Vec<(usize, Option<Vec<Value>>)> = std::thread::scope(|s| {
        let four: Vec<_> = (0..4).map(|_| s.spawn(work)).collect();
        four.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
    });
    said.sort_by_key(|s| s.0);
    let (mut good, mut bad) = (vec![], vec![]);
    for (i, s) in said {
        match s {
            Some(a) => good.extend(a),
            None => bad.push(&all[i]),
        }
    }
    Ok(json!({ "plugins": good, "broken": bad }))
}

fn look_apart(me: &Path, f: &Path) -> Option<Vec<Value>> {
    let mut child = Command::new(me).arg("look").arg(f).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let out = child.stdout.take();
    let read = std::thread::spawn(move || out.and_then(|o| std::io::read_to_string(o).ok()).unwrap_or_default());
    let from = Instant::now();
    let done = loop {
        match child.try_wait().ok()? {
            Some(s) => break s.success(),
            None if from.elapsed() > Duration::from_secs(30) => {
                child.kill().ok()?;
                child.wait().ok()?;
                break false;
            }
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    };
    // Plugins may chat on the same line out: only the last line is ours.
    let said = read.join().unwrap_or_default();
    match serde_json::from_str(said.lines().last().filter(|_| done)?).ok()? {
        Value::Array(a) => Some(a),
        _ => None,
    }
}

/// A dial by its name, whatever the letters' size, or by its number: names can be there twice.
fn turned(dials: &[Dial], (set, number): &(String, bool)) -> Any<ParamValueEvent> {
    let (name, value) = set.rsplit_once('=').ok_or_else(|| format!("{set} isn't NAME=VALUE"))?;
    let is = |d: &&Dial| if *number { d.id.get().to_string() == name } else { d.name.eq_ignore_ascii_case(name.trim()) };
    let d = dials.iter().find(is).ok_or_else(|| {
        format!("There is no dial called {name}. There are: {}", dials.iter().map(|d| d.name.as_str()).collect::<Vec<_>>().join(", "))
    })?;
    let v: f64 = value.trim().parse()?;
    if !(d.low..=d.high).contains(&v) {
        return Err(format!("{} goes from {} to {}", d.name, d.low, d.high).into());
    }
    Ok(ParamValueEvent::new(0, d.id, Pckn::match_all(), v))
}

/// What an instrument is told, and in which frame.
type Told = (usize, [u8; 3]);

/// A MIDI file, or only some of its tracks. They come 20 ms late: a note at the very beginning is
/// swallowed by some, because they are only just switched on.
fn notes(file: &Path, tracks: &[usize], most: Option<usize>) -> Any<Vec<Told>> {
    let all = decks_score::midi::messages(&std::fs::read(file)?).ok_or("That isn't a MIDI file")?;
    let all = all.into_iter().filter(|m| tracks.is_empty() || tracks.contains(&m.track));
    let told: Vec<Told> = all.map(|m| ((m.at.max(0.0) * RATE as f32) as usize, m.bytes)).collect();
    let mut told = if let Some(most) = most { piece(&told, most) } else { told };
    told.iter_mut().for_each(|t| t.0 += LEAD);
    if !told.iter().any(starts) { Err("There are no notes in it".into()) } else { Ok(told) }
}
const LEAD: usize = RATE as usize / 50;

fn starts((_, [s, _, hard]): &Told) -> bool {
    s >> 4 == 9 && *hard > 0
}

/// `most` frames from the first note on. What was set before it, such as a filter, is set at once, and
/// what still sounds at the end is let go.
fn piece(told: &[Told], most: usize) -> Vec<Told> {
    let first = told.iter().find(|t| starts(t)).map_or(0, |t| t.0);
    let mut out: Vec<Told> = told.iter().map(|t| (t.0.saturating_sub(first), t.1)).take_while(|t| t.0 < most).collect();
    let mut on = std::collections::BTreeSet::new();
    for t in &out {
        let key = (t.1[0] & 15, t.1[1]);
        match t.1[0] >> 4 {
            8 | 9 if !starts(t) => drop(on.remove(&key)),
            9 => drop(on.insert(key)),
            _ => {}
        }
    }
    out.extend(on.into_iter().map(|(ch, key)| (most, [0x80 | ch, key, 0])));
    out
}

fn tell(b: &mut EventBuffer, at: u32, [s, x, y]: [u8; 3]) {
    let key = Pckn::new(0u16, u16::from(s & 15), u16::from(x), Match::All);
    match (s >> 4, y) {
        (9, 1..) => b.push(&NoteOnEvent::new(at, key, f64::from(y) / 127.0)),
        (8 | 9, _) => b.push(&NoteOffEvent::new(at, key, 0.0)),
        _ => b.push(&MidiEvent::new(at, 0, [s, x, y])),
    }
}

/// How long the two ends of a loop of `n` frames are blended.
fn blend(n: usize) -> usize {
    (RATE as usize / 4).min(n / 4)
}

/// `made` is once round and `blend` more. Many effects drift by themselves, so what comes after the end
/// isn't what was there at the beginning: the beginning grows out of it.
fn join(made: &mut Vec<Frame>, n: usize) {
    let over = made.split_off(n.min(made.len()));
    let long = over.len() as f32;
    for (i, (f, o)) in made.iter_mut().zip(over).enumerate() {
        let k = i as f32 / long;
        *f = [f[0] * k + o[0] * (1.0 - k), f[1] * k + o[1] * (1.0 - k)];
    }
}

fn through(file: &Path, id: &str, sound: &[Frame], told: &[Told], sets: &[(String, bool)], round: bool) -> Any<Vec<Frame>> {
    let entry = open(file)?;
    let mut p = wake(&entry, id)?;
    let [ins, outs] = ports(&mut p);
    if outs.is_empty() || ins.is_empty() && told.is_empty() {
        return Err("That plugin makes sounds of its own from notes, and doesn't change one".into());
    }
    let known = dials(&mut p);
    let turns = sets.iter().map(|s| turned(&known, s)).collect::<Any<Vec<_>>>()?;
    {
        let h = p.plugin_handle();
        if let Some(r) = h.get_extension::<PluginRender>() {
            // Slower and better, where it has that. It may say no.
            let _ = r.set(&h, RenderMode::Offline);
        }
    }
    let set = PluginAudioConfiguration { sample_rate: f64::from(RATE), min_frames_count: 1, max_frames_count: PIECE as u32 };
    let stopped = p.activate(|(), ()| (), set)?;
    let late = {
        let h = p.plugin_handle();
        h.get_extension::<PluginLatency>().map_or(0, |l| l.get(&h) as usize)
    };
    let n = sound.len();
    // A loop goes through until what rang on from the end is there at the beginning. The last turn counts.
    let turns_round = if round { (TAIL * RATE as usize).div_ceil(n.max(1)).clamp(1, 24) } else { 0 };
    let skip = turns_round * n + late;
    let most = if round { skip + n + blend(n) } else { late + n + TAIL * RATE as usize };
    let wide = |all: &[usize]| all.iter().map(|c| vec![[0f32; PIECE]; *c]).collect::<Vec<_>>();
    let (mut i, mut o) = (wide(&ins), wide(&outs));
    let (mut to, mut from) = (AudioPorts::with_capacity(ins.iter().sum(), ins.len()), AudioPorts::with_capacity(outs.iter().sum(), outs.len()));
    let mut made: Vec<Frame> = Vec::with_capacity(most);
    let mut run = stopped.start_processing().map_err(|_| "The plugin wouldn't start")?;
    let (mut heard, mut first) = (EventBuffer::new(), EventBuffer::new());
    turns.iter().for_each(|t| first.push(t));
    let (mut told, mut quiet) = (told.iter().peekable(), 0);
    while made.len() < most {
        let at = made.len();
        for k in 0..PIECE {
            let x = at + k;
            let f = if round { sound[x % n] } else { sound.get(x).copied().unwrap_or_default() };
            // Only its first way in: a second one is for another sound to listen to.
            match i.first_mut().map_or(&mut [][..], Vec::as_mut_slice) {
                [m] => m[k] = (f[0] + f[1]) / 2.0,
                [l, r, ..] => (l[k], r[k]) = (f[0], f[1]),
                [] => {}
            }
        }
        let input = to.with_input_buffers(i.iter_mut().map(|p| AudioPortBuffer {
            latency: 0,
            channels: AudioPortBufferType::f32_input_only(p.iter_mut().map(|c| InputChannel::variable(c.as_mut_slice()))),
        }));
        let mut output = from.with_output_buffers(
            o.iter_mut()
                .map(|p| AudioPortBuffer { latency: 0, channels: AudioPortBufferType::f32_output_only(p.iter_mut().map(|c| c.as_mut_slice())) }),
        );
        while let Some((t, m)) = told.next_if(|t| t.0 < at + PIECE) {
            tell(&mut first, t.saturating_sub(at) as u32, *m);
        }
        run.process(&input, &mut output, &InputEvents::from_buffer(&first), &mut OutputEvents::from_buffer(&mut heard), Some(at as u64), None)?;
        heard.clear();
        first.clear();
        let mut top = 0f32;
        for k in 0..PIECE {
            let f = match o[0].as_slice() {
                [m] => [m[k]; 2],
                [l, r, ..] => [l[k], r[k]],
                [] => [0.0; 2],
            };
            if f.iter().any(|v| !v.is_finite()) {
                return Err("The plugin gave back something that isn't sound".into());
            }
            top = top.max(f[0].abs()).max(f[1].abs());
            made.push(f);
        }
        // It has rung out: half a second below what 16 bits can hold.
        quiet = if top < 1e-5 { quiet + PIECE } else { 0 };
        if !round && made.len() > late + n && quiet > RATE as usize / 2 {
            break;
        }
    }
    p.deactivate(run.stop_processing());
    made.truncate(most);
    made.drain(..skip.min(made.len()));
    if round {
        join(&mut made, n);
    }
    let end = if round { n } else { made.iter().rposition(|f| f[0].abs().max(f[1].abs()) > 1e-5).map_or(n, |i| (i + 1).max(n)) };
    made.resize(end, [0.0; 2]);
    Ok(made)
}

/// A file can hold no more than 1. What is louder is turned down as a whole, not cut off.
fn save(mut frames: Vec<Frame>, to: &Path) -> Any<Value> {
    let top = frames.iter().flatten().fold(0f32, |t, v| t.max(v.abs()));
    let down = if top > 0.99 { top / 0.99 } else { 1.0 };
    if down > 1.0 {
        frames.iter_mut().flatten().for_each(|v| *v /= down);
    }
    Clip { frames }.save(to).map_err(|f| f.to_string())?;
    Ok(json!({ "turned_down": 20.0 * down.log10() }))
}

fn work() -> Any<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["list"] => println!("{}", list()?),
        ["look", file] => {
            let file = Path::new(file);
            println!("\n{}", if windows::is(file) { windows::look(file)? } else { look(file)? });
        }
        [what @ ("run" | "play"), file, id, from, to, rest @ ..] => {
            let (mut sets, mut tracks, mut most) = (vec![], vec![], None);
            let mut round = false;
            let mut rest = rest.iter();
            while let Some(a) = rest.next() {
                match *a {
                    "--loop" => round = true,
                    "--set" | "--dial" => sets.push((rest.next().ok_or("--set needs NAME=VALUE")?.to_string(), *a == "--dial")),
                    "--track" if *what == "play" => tracks.push(rest.next().ok_or("--track needs a number, from 0")?.parse()?),
                    "--try" if *what == "play" => {
                        most = Some(rest.next().ok_or("--try needs seconds")?.parse::<usize>()?.clamp(1, 3600) * RATE as usize)
                    }
                    a => return Err(format!("I don't know {a}").into()),
                }
            }
            // For an instrument the sound is silence, as long as the notes last.
            let (c, told) = if *what == "play" {
                let told = notes(from.as_ref(), &tracks, most)?;
                (Clip { frames: vec![[0.0; 2]; told.last().map_or(0, |t| t.0 + 1)] }, told)
            } else {
                (Clip::load(from.as_ref()).map_err(|f| f.to_string())?, vec![])
            };
            let frames = if windows::is(file.as_ref()) {
                windows::through(file.as_ref(), &c.frames, &told, &sets, round)?
            } else {
                through(file.as_ref(), id, &c.frames, &told, &sets, round)?
            };
            // The notes came a little late, for the instrument's sake only.
            let lead = if told.is_empty() { 0 } else { LEAD.min(frames.len()) };
            println!("\n{}", save(frames[lead..].to_vec(), to.as_ref())?);
        }
        _ => {
            return Err(
                "sue-no-decks-plug list | run FILE ID IN OUT.wav [--set NAME=VALUE].. [--loop] | play FILE ID IN.mid OUT.wav [--track NUMBER].. [--try SECONDS]"
                    .into(),
            );
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = work() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

#[test]
fn a_unit_is_only_believed_beside_the_right_number() {
    assert_eq!(
        (unit("-6.00 dB", -6.0), unit("50 %", 0.5), unit("off", 0.0), unit("4.000000", 4.0)),
        (" dB".into(), String::new(), String::new(), String::new())
    );
}

#[test]
fn a_loop_that_drifts_still_closes() {
    let n = RATE as usize;
    // It gets louder all the time, and what comes after the end is louder still.
    let mut made: Vec<Frame> = (0..n + blend(n)).map(|i| [i as f32 / n as f32; 2]).collect();
    join(&mut made, n);
    assert_eq!(made.len(), n);
    assert!((made[0][0] - made[n - 1][0]).abs() < 0.001, "{} after {}", made[0][0], made[n - 1][0]);
    let step = made.windows(2).map(|w| (w[1][0] - w[0][0]).abs()).fold(0f32, f32::max);
    assert!(step < 0.001, "and nothing jumps on the way: {step}");
}

#[test]
fn a_piece_begins_at_the_first_note_and_lets_go_at_its_end() {
    let (filter, a, b) = ([0xb0, 76, 9], [0x90, 60, 90], [0x90, 64, 90]);
    let told = [(0, filter), (900, a), (950, [0x90, 60, 0]), (980, b), (2000, [0x80, 64, 0])];
    assert_eq!(piece(&told, 100), [(0, filter), (0, a), (50, [0x90, 60, 0]), (80, b), (100, [0x80, 64, 0])]);
    assert_eq!(piece(&told, 5000).len(), 5, "all of it, when it is short");
}
