//! The talk with the plugin (VST 2), written from how such a plugin behaves and not from anybody's kit.

use crate::{pe, win};
use std::io::{BufRead, Read, Write};

const RATE: i32 = 48_000;
const PIECE: usize = 512;
const RINGS: usize = 10;

/// What a plugin hands over: the order and the sizes are the agreement.
#[repr(C)]
struct Plugin {
    magic: u32,
    ask: extern "C" fn(*mut Plugin, i32, i32, i32, *mut u8, f32) -> i32,
    add: u32,
    set: extern "C" fn(*mut Plugin, i32, f32),
    get: extern "C" fn(*mut Plugin, i32) -> f32,
    programs: i32,
    dials: i32,
    ins: i32,
    outs: i32,
    flags: i32,
    host: [i32; 2],
    late: i32,
    unused: [u32; 3],
    own: u32,
    user: u32,
    id: i32,
    version: i32,
    replace: Option<extern "C" fn(*mut Plugin, *const *const f32, *const *mut f32, i32)>,
}

#[repr(C)]
struct Clock {
    at: f64,
    rate: f64,
    nanos: f64,
    beat: f64,
    tempo: f64,
    rest: [f64; 3],
    top: i32,
    bottom: i32,
    more: [i32; 3],
    flags: i32,
}
static mut NOW: Clock = Clock {
    at: 0.0,
    rate: RATE as f64,
    nanos: 0.0,
    beat: 0.0,
    tempo: 120.0,
    rest: [0.0; 3],
    top: 4,
    bottom: 4,
    more: [0; 3],
    flags: 1 << 1 | 1 << 9 | 1 << 10 | 1 << 11 | 1 << 13,
};

/// What it asks of us. The code of the plugin doesn't keep the stack as Linux wants it.
pub fn host(what: i32, to: *mut u8) -> i32 {
    match what {
        1 => 2400,
        // It wants notes: it gets them.
        6 => 1,
        7 => &raw const NOW as i32,
        16 => RATE,
        17 => PIECE as i32,
        23 => 4,
        32 | 33 => {
            let name = b"Sue-No-Decks\0";
            unsafe { std::ptr::copy_nonoverlapping(name.as_ptr(), to, name.len()) };
            1
        }
        34 | 38 => 1,
        41 => win::folder() as i32,
        _ => 0,
    }
}

fn say(p: *mut Plugin, what: i32, i: i32) -> String {
    let mut b = vec![0u8; 4096];
    unsafe { ((*p).ask)(p, what, i, 0, b.as_mut_ptr(), 0.0) };
    let n = b.iter().position(|c| *c == 0).unwrap_or(0).min(200);
    b[..n].iter().map(|c| if *c < 32 { ' ' } else { *c as char }).collect()
}

fn open(file: &str, b: Vec<u8>) -> Result<*mut Plugin, String> {
    win::begin(file, &b);
    let image = pe::load(&b)?;
    let start = image.exports.iter().find(|e| e.0 == "VSTPluginMain").or(image.exports.iter().find(|e| e.0 == "main")).map(|e| e.1);
    let start = start.ok_or("that isn't a VST plugin")?;
    let (base, entry) = (image.base, image.entry);
    win::set_image(image);
    win::shut_in();
    unsafe {
        // As Windows sets it: numbers of 53 bits inside the calculator.
        let word = 0x27fu16;
        std::arch::asm!("fldcw [{}]", in(reg) &word);
        let begin: extern "stdcall" fn(u32, u32, u32) -> i32 = std::mem::transmute(entry);
        if begin(base, 1, 0) == 0 {
            return Err("it doesn't want to start".into());
        }
        let main: extern "C" fn(u32) -> *mut Plugin = std::mem::transmute(start);
        let p = main(win::door("host", "callback"));
        if p.is_null() || (*p).magic != 0x5673_7450 {
            return Err("that isn't a VST plugin".into());
        }
        ((*p).ask)(p, 0, 0, 0, std::ptr::null_mut(), 0.0);
        ((*p).ask)(p, 10, 0, 0, std::ptr::null_mut(), RATE as f32);
        ((*p).ask)(p, 11, 0, PIECE as i32, std::ptr::null_mut(), 0.0);
        Ok(p)
    }
}

fn look(p: *mut Plugin) {
    let q = unsafe { &*p };
    println!("ins\t{}\nouts\t{}\nsynth\t{}\nlate\t{}", q.ins, q.outs, q.flags >> 8 & 1, q.late);
    println!("name\t{}\nproduct\t{}\nmaker\t{}", say(p, 45, 0), say(p, 48, 0), say(p, 47, 0));
    for i in 0..q.dials.min(2000) {
        println!("dial\t{i}\t{:.6}\t{}\t{}\t{}", (q.get)(p, i), say(p, 8, i), say(p, 7, i), say(p, 6, i));
    }
}

#[repr(align(16))]
#[derive(Clone, Copy)]
struct Line([f32; PIECE]);

/// What comes for an instrument: when, and the three bytes of MIDI.
#[repr(C)]
#[derive(Clone, Copy)]
struct Midi {
    kind: i32,
    size: i32,
    after: i32,
    more: [i32; 3],
    bytes: [u8; 4],
    rest: [u8; 4],
}

/// Send a sound through, or have notes played. The sound comes after the line `run BYTES`, the notes
/// after `play FRAMES NOTES`, eight bytes each: the frame, three bytes of MIDI, and nothing. The
/// result goes back after a line "sound BYTES".
fn work(p: *mut Plugin, plays: bool, line: &str, made: &[f32], input: &mut impl Read) -> Result<(), String> {
    let q = unsafe { &*p };
    let ask = |what, v, to| (q.ask)(p, what, 0, v, to, 0.0);
    let nothing = std::ptr::null_mut;
    let mut words = line.split(' ');
    let mut number =
        || words.next().and_then(|n| n.parse::<usize>().ok()).filter(|n| *n < 1 << 28).ok_or("run BYTES [N=V].. | play FRAMES NOTES [N=V]..");
    let long = number()?;
    let mut read = |n: usize| {
        let mut b = vec![0u8; n];
        input.read_exact(&mut b).map(|()| b).map_err(|e| e.to_string())
    };
    let (sound, notes) = if plays { (vec![0u8; long * 8], read(number()? * 8)?) } else { (read(long)?, vec![]) };
    let (ins, outs) = (q.ins as usize, q.outs as usize);
    if ins > 64 || !(1..=64).contains(&outs) || ins == 0 && !plays {
        return Err("it doesn't change a sound".into());
    }
    let replace = q.replace.filter(|_| q.flags >> 4 & 1 == 1).ok_or("it is too old even for this")?;
    // Off and on again: nothing of the last sound may still ring.
    ask(72, 0, nothing());
    ask(12, 0, nothing());
    for (i, v) in made.iter().enumerate() {
        if (q.get)(p, i as i32) != *v {
            (q.set)(p, i as i32, *v);
        }
    }
    for w in words {
        let (i, v) = w.split_once('=').and_then(|(i, v)| Some((i.parse::<i32>().ok()?, v.parse::<f32>().ok()?))).ok_or("a dial is N=V")?;
        if !(0..q.dials).contains(&i) {
            return Err("there is no such dial".into());
        }
        (q.set)(p, i, v);
    }
    let mut out = Vec::with_capacity(sound.len());
    ask(12, 1, nothing());
    ask(71, 0, nothing());
    // As long as a dial may need to be heard everywhere
    (0..RINGS).for_each(|_| win::ring());
    let mut room = vec![Line([0.0; PIECE]); ins + outs];
    let mut notes = notes.chunks_exact(8).peekable();
    for (n, piece) in sound.chunks(PIECE * 8).enumerate() {
        room.iter_mut().for_each(|r| r.0.fill(0.0));
        let long = piece.len() / 8;
        for (i, f) in piece.chunks_exact(8).enumerate().take_while(|_| ins > 0) {
            let (l, r) = (f32::from_le_bytes([f[0], f[1], f[2], f[3]]), f32::from_le_bytes([f[4], f[5], f[6], f[7]]));
            if ins == 1 {
                room[0].0[i] = (l + r) / 2.0;
            } else {
                (room[0].0[i], room[1].0[i]) = (l, r);
            }
        }
        unsafe {
            NOW.at = (n * PIECE) as f64;
            NOW.beat = NOW.at / f64::from(RATE) * 2.0;
        }
        // One rings every 10 ms, and a piece is about that long.
        if n > 0 {
            win::ring();
        }
        let mut now = vec![];
        let at = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
        while let Some(b) = notes.next_if(|b| at(b) < n * PIECE + long) {
            let after = at(b).saturating_sub(n * PIECE) as i32;
            now.push(Midi { kind: 1, size: 32, after, more: [0; 3], bytes: [b[4], b[5], b[6], 0], rest: [0; 4] });
        }
        if !now.is_empty() {
            // How many, nothing, and where each is
            let mut list = vec![now.len() as u32, 0];
            list.extend(now.iter().map(|m| m as *const Midi as u32));
            ask(25, 0, list.as_mut_ptr().cast());
        }
        let at: Vec<*mut f32> = room.iter_mut().map(|r| r.0.as_mut_ptr()).collect();
        replace(p, at.as_ptr() as *const *const f32, at[ins..].as_ptr(), long as i32);
        for i in 0..long {
            out.extend(room[ins].0[i].to_le_bytes());
            out.extend(room[ins + usize::from(outs > 1)].0[i].to_le_bytes());
        }
    }
    println!("late\t{}\nsound\t{}", q.late, out.len());
    std::io::stdout().write_all(&out).map_err(|e| e.to_string())
}

fn answer(r: Result<(), String>) {
    match r {
        Ok(()) => println!("end"),
        Err(e) => println!("fail\t{e}"),
    }
    // Nobody is there any more if this can't be said.
    let _ = std::io::stdout().flush();
}

pub fn serve(file: &str, b: Vec<u8>) {
    let p = match open(file, b) {
        Ok(p) => p,
        Err(e) => win::fail(&e),
    };
    let q = unsafe { &*p };
    let made: Vec<f32> = (0..q.dials.min(2000)).map(|i| (q.get)(p, i)).collect();
    let mut input = std::io::stdin().lock();
    let mut line = String::new();
    while input.read_line(&mut line).is_ok_and(|n| n > 0) {
        let asked = std::mem::take(&mut line);
        answer(match asked.trim_end().split_once(' ') {
            None if asked.trim_end() == "look" => {
                look(p);
                Ok(())
            }
            Some((what @ ("run" | "play"), rest)) => work(p, what == "play", rest, &made, &mut input),
            _ => Err("look | run BYTES [N=V].. | play FRAMES NOTES [N=V]..".into()),
        });
    }
    // Many of these crash when they are closed. All is written, so it just ends here.
    unsafe { libc::_exit(0) }
}
