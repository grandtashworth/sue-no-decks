//! The pedalboard: boxes that each do one thing, stacked in any order, as often as one likes.
//!
//! They are made after gear that everybody knows, and named in jest. Every dial goes from 0 to 10.
//! A board can be written down, `VERMIN 7 4 > MARTIAL LAW 8 5 6 6 > FOUR TWELVES AND A FUNERAL 6 5`,
//! and it can be found: `fit` stacks boxes and turns their dials until a note unfolds as it does in a
//! song. An amplified note is a story: the pick bites, the amplifier swells up behind it, and then a
//! thick tone stands there and won't die. `print` writes that story down as numbers.

use crate::Fault;
use crate::audio::{Biquad, Clip, Frame, RATE};
use crate::fx::{self, Effect, Unit};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

/// What sort of thing a box is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    /// Loudness: squeezing, gating, more of this and less of that.
    Shape,
    Drive,
    Amp,
    Speaker,
    /// Things that move.
    Motion,
    /// Echoes and rooms.
    Space,
    /// Things that are broken on purpose.
    Wreck,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Work {
    Hug,
    Hush,
    Sliders,
    Cellar,
    Green,
    Vermin,
    Muffin,
    Stockholm,
    Fuzz,
    Twin,
    Tea,
    Martial,
    Wreck,
    Four,
    Lonely,
    Fridge,
    Wah,
    Phase,
    Flange,
    Chorus,
    Twitch,
    Myself,
    TapeEcho,
    Repay,
    Cupboard,
    Doubt,
    Spring,
    Tape,
    Bits,
    Radio,
}

/// One kind of box.
#[derive(Debug, PartialEq)]
pub struct Model {
    pub name: &'static str,
    pub sort: Sort,
    /// What it does, in one sentence.
    pub does: &'static str,
    /// The colour it is painted in.
    pub paint: (u8, u8, u8),
    /// Each dial and where it stands on a new one.
    pub dials: &'static [(&'static str, f32)],
    work: Work,
}

macro_rules! boxes {
    ($($work:ident $sort:ident $name:literal $paint:tt [$($dial:literal $at:literal),*] $does:literal;)*) => {
        pub const MODELS: &[Model] = &[$(Model { name: $name, sort: Sort::$sort, does: $does, paint: $paint, dials: &[$(($dial, $at)),*], work: Work::$work }),*];
    };
}

boxes! {
    Hug Shape "THE LONG HUG" (150, 46, 34) ["SUSTAIN" 5.0, "ATTACK" 3.0] "Squeezes: soft becomes louder and loud softer, so a note sings on. ATTACK lets the pick through first.";
    Hush Shape "SHUT UP" (52, 54, 58) ["HOW SOON" 4.0] "Closes the door when nobody plays, so there is no hum and rustle between the notes.";
    Sliders Shape "SEVEN DEADLY SLIDERS" (96, 100, 104) ["100" 5.0, "200" 5.0, "400" 5.0, "800" 5.0, "1.6K" 5.0, "3.2K" 5.0, "6.4K" 5.0] "Seven parts of the tone, from thump to hiss, each up or down. 5 leaves it as it is.";
    Cellar Shape "BASEMENT DWELLER" (74, 58, 40) ["BELOW" 5.0] "Adds a voice an octave lower. For one note at a time.";
    Green Drive "GREEN WITH ENVY" (54, 104, 58) ["DRIVE" 5.0, "TONE" 5.0] "Pushes the middle and lets the rest past. In front of a loud amplifier it makes it tight and angry.";
    Vermin Drive "VERMIN" (28, 28, 30) ["DISTORTION" 6.0, "FILTER" 4.0] "Hard and ragged. FILTER takes the teeth out.";
    Muffin Drive "BLUEBERRY MUFFIN" (120, 122, 126) ["SUSTAIN" 7.0, "TONE" 5.0] "A wall of wool that goes on for ever, with a hole in the middle.";
    Stockholm Drive "STOCKHOLM SYNDROME" (26, 24, 24) ["LOW" 8.0, "HIGH" 8.0, "DIST" 8.0] "The chainsaw of the north. All dials up is how it was meant.";
    Fuzz Drive "FUZZY FACE-OFF" (134, 40, 34) ["FUZZ" 7.0] "One tired transistor. Splutters when a note dies.";
    Twin Amp "TWIN DISAPPOINTMENT" (40, 40, 42) ["GAIN" 4.0, "BASS" 5.0, "MIDDLE" 5.0, "TREBLE" 6.0] "An American amplifier that stays clean, however much one begs.";
    Tea Amp "TEA AND VOLTS" (92, 40, 36) ["GAIN" 5.0, "BASS" 4.0, "MIDDLE" 6.0, "TREBLE" 6.0] "A small British one that chimes, and barks when it is hit.";
    Martial Amp "MARTIAL LAW" (30, 28, 24) ["GAIN" 7.0, "BASS" 5.0, "MIDDLE" 6.0, "TREBLE" 5.0] "The loud British one. Rock is what comes out when it is turned up.";
    Wreck Amp "WRECK-TIFIER" (58, 60, 62) ["GAIN" 7.0, "BASS" 6.0, "MIDDLE" 4.0, "TREBLE" 5.0] "The heavy American one: more gain than anybody needs, thick below and bright above.";
    Four Speaker "FOUR TWELVES AND A FUNERAL" (24, 24, 25) ["THUMP" 6.0, "MIC" 5.0] "A big closed cabinet. THUMP is the chest, MIC goes from the dull edge of the cone to its bright middle.";
    Lonely Speaker "LONELY TWELVE" (88, 72, 46) ["THUMP" 4.0, "MIC" 6.0] "One loudspeaker in a box that is open at the back. Airy, and not much below.";
    Fridge Speaker "THE FRIDGE" (44, 46, 50) ["THUMP" 6.0, "MIC" 4.0] "The cabinet for a bass. As heavy as it sounds.";
    Wah Motion "WEEPING INFANT" (32, 32, 34) ["TEARS" 6.0] "A wah that opens by itself when it is played hard.";
    Phase Motion "PHASE NINETY-ISH" (168, 88, 28) ["SPEED" 3.0, "DEPTH" 6.0] "Swirls slowly, like water going down a drain.";
    Flange Motion "ELECTRIC MISTAKE" (62, 66, 90) ["SPEED" 2.0, "DEPTH" 5.0, "COLOUR" 5.0] "A jet that takes off and never lands.";
    Chorus Motion "CHORUS OF DISAPPROVAL" (64, 100, 128) ["SPEED" 3.0, "DEPTH" 5.0] "Several who play the same and don't quite agree.";
    Twitch Motion "NERVOUS TWITCH" (96, 98, 60) ["SPEED" 5.0, "DEPTH" 5.0] "Louder and softer, over and over.";
    Myself Motion "ME AND MYSELF" (84, 70, 92) ["WIDE" 5.0] "The same thing played twice, one on each side.";
    TapeEcho Space "SPACE ECCCHO" (58, 84, 66) ["REPEATS" 4.0, "MIX" 4.0, "WEAR" 4.0] "An old tape echo, in time with the song. WEAR makes each one duller than the last.";
    Repay Space "DELAY REPAY" (110, 114, 118) ["TIME" 5.0, "REPEATS" 4.0, "MIX" 4.0] "Clean repeats. TIME: 5 is in time with the song, 0 a slap on the back of the neck.";
    Cupboard Space "BROOM CUPBOARD" (104, 90, 70) ["MIX" 4.0] "A small room.";
    Doubt Space "CATHEDRAL OF DOUBT" (70, 72, 84) ["MIX" 4.0, "SIZE" 5.0] "A very big one, with nobody in it.";
    Spring Space "SPROING" (120, 108, 82) ["MIX" 4.0] "Two springs in a tin. Don't kick it.";
    Tape Wreck "WOW AND FLUTTER BY" (112, 84, 52) ["WEAR" 5.0] "A tape recorder that has seen better days.";
    Bits Wreck "BIT OF A PROBLEM" (46, 70, 78) ["CRUSH" 4.0] "Too few numbers for the sound, on purpose.";
    Radio Wreck "SHIPPING FORECAST" (86, 78, 58) ["FAR" 5.0] "Heard through a small radio, at sea.";
}

/// One box on a board.
#[derive(Clone, Debug, PartialEq)]
pub struct Pedal {
    pub model: &'static Model,
    pub dials: Vec<f32>,
    pub on: bool,
}

pub type Board = Vec<Pedal>;

/// The most boxes on a board.
pub const MOST: usize = 10;

fn new(work: Work, dials: &[f32]) -> Pedal {
    let model = MODELS.iter().find(|m| m.work == work).unwrap_or(&MODELS[0]);
    Pedal { model, dials: model.dials.iter().enumerate().map(|(i, d)| dials.get(i).copied().unwrap_or(d.1)).collect(), on: true }
}

impl Pedal {
    pub fn new(model: &'static Model) -> Pedal {
        new(model.work, &[])
    }
}

/// "VERMIN 7 4 > MARTIAL LAW 8 5 6 6". Dials that aren't given stand where they stand on a new one.
/// A box in brackets is switched off. None if not a single box is known.
pub fn read(text: &str) -> Option<Result<Board, Fault>> {
    let mut out = Board::new();
    let mut unknown = None;
    for one in text.split('>').map(str::trim).filter(|s| !s.is_empty()) {
        let (off, one) = match one.strip_prefix('(').and_then(|o| o.strip_suffix(')')) {
            Some(o) => (true, o.trim()),
            None => (false, one),
        };
        let words: Vec<&str> = one.split_whitespace().collect();
        let numbers = words.iter().rev().take_while(|w| w.parse::<f32>().is_ok()).count();
        let (name, dials) = words.split_at(words.len() - numbers);
        let name = name.join(" ");
        match MODELS.iter().find(|m| m.name.eq_ignore_ascii_case(&name)) {
            Some(m) => {
                let dials: Vec<f32> = dials.iter().filter_map(|d| d.parse::<f32>().ok()).map(|d| d.clamp(0.0, 10.0)).collect();
                out.push(Pedal { on: !off, ..new(m.work, &dials) });
            }
            None => unknown = Some(name),
        }
    }
    match unknown {
        _ if out.is_empty() => None,
        Some(n) => Some(Err(Fault::deck(format!(
            "There is no pedal called \"{n}\". There are {}",
            MODELS.iter().map(|m| m.name).collect::<Vec<_>>().join(", ")
        )))),
        None if out.len() > MOST => Some(Err(Fault::deck(format!("A board has room for {MOST} pedals")))),
        None => Some(Ok(out)),
    }
}

pub fn text(board: &Board) -> String {
    let one = |p: &Pedal| {
        let dials: String = p.dials.iter().map(|d| format!(" {}", (d * 10.0).round() / 10.0)).collect();
        if p.on { format!("{}{dials}", p.model.name) } else { format!("({}{dials})", p.model.name) }
    };
    board.iter().map(one).collect::<Vec<_>>().join(" > ")
}

/// Boards that come with the desk, for a start.
pub const BOARDS: [(&str, &str); 10] = [
    ("ZJUHM", "SHUT UP 4 > GREEN WITH ENVY 3 6 > WRECK-TIFIER 8 7 4 6 > FOUR TWELVES AND A FUNERAL 7 5 > BROOM CUPBOARD 2"),
    ("SWEDISH SAW", "SHUT UP 5 > STOCKHOLM SYNDROME 9 9 9 > MARTIAL LAW 5 6 6 5 > FOUR TWELVES AND A FUNERAL 7 5"),
    ("STADIUM", "THE LONG HUG 4 4 > MARTIAL LAW 7 5 7 6 > FOUR TWELVES AND A FUNERAL 6 6 > DELAY REPAY 5 3 2 > CATHEDRAL OF DOUBT 3 6"),
    (
        "SOLO THAT CRIES",
        "THE LONG HUG 8 3 > GREEN WITH ENVY 6 5 > MARTIAL LAW 8 4 7 5 > FOUR TWELVES AND A FUNERAL 5 5 > SPACE ECCCHO 4 4 3 > CATHEDRAL OF DOUBT 3 6",
    ),
    ("DOOM", "BLUEBERRY MUFFIN 9 3 > MARTIAL LAW 6 8 5 3 > FOUR TWELVES AND A FUNERAL 9 3 > CATHEDRAL OF DOUBT 3 8"),
    ("CLEAN AND SAD", "THE LONG HUG 5 4 > TWIN DISAPPOINTMENT 3 5 4 6 > LONELY TWELVE 4 7 > CHORUS OF DISAPPROVAL 3 6 > CATHEDRAL OF DOUBT 5 6"),
    ("SURFING ALONE", "TEA AND VOLTS 4 4 5 7 > LONELY TWELVE 4 7 > NERVOUS TWITCH 5 4 > SPROING 7"),
    ("FAT BASS", "THE LONG HUG 7 4 > GREEN WITH ENVY 3 3 > TWIN DISAPPOINTMENT 5 7 5 5 > THE FRIDGE 7 5"),
    ("FUNKY WAH", "THE LONG HUG 6 5 > WEEPING INFANT 7 > TWIN DISAPPOINTMENT 4 4 6 6 > LONELY TWELVE 4 6"),
    ("LOST AT SEA", "ELECTRIC MISTAKE 1 6 5 > SHIPPING FORECAST 5 > WOW AND FLUTTER BY 7 > CATHEDRAL OF DOUBT 7 8"),
];

/// By the book: `rough` from 0, clean, to 5, a wall of them.
pub fn usual(rough: f32, bass: bool, lead: bool) -> Board {
    let k = (rough / 5.0).clamp(0.0, 1.0);
    if bass {
        return vec![
            new(Work::Hug, &[6.0, 4.0]),
            new(Work::Green, &[1.0 + 4.0 * k, 4.0]),
            new(Work::Twin, &[4.0, 6.0, 5.0, 5.0]),
            new(Work::Fridge, &[6.0, 4.0 + k]),
        ];
    }
    if lead {
        return vec![
            new(Work::Hug, &[7.0, 3.0]),
            new(Work::Green, &[3.0 + 3.0 * k, 5.0]),
            new(Work::Martial, &[4.0 + 4.0 * k, 4.0, 7.0, 5.0]),
            new(Work::Four, &[5.0, 5.0]),
        ];
    }
    vec![
        new(Work::Hush, &[3.0]),
        new(Work::Green, &[1.0 + 2.0 * k, 6.0]),
        new(if k > 0.75 { Work::Wreck } else { Work::Martial }, &[3.0 + 5.0 * k, 6.0, 5.0, 5.5]),
        new(Work::Four, &[7.0, 5.0]),
    ]
}

/// What one player goes through, and where on the stage they stand.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rig {
    /// Written down as `read` takes it. Empty: none.
    pub board: String,
    /// 0 is right in front, 10 against the back wall. None: wherever the music puts them.
    pub back: Option<f32>,
    /// From -5, all the way to the left, to 5.
    pub side: f32,
}

impl Rig {
    pub fn is_idle(&self) -> bool {
        *self == Rig::default()
    }

    /// `round`: it is a loop, so what rings at its end goes on at its start.
    pub fn run(&self, dry: &Clip, gap: f32, round: bool) -> Clip {
        let n = dry.frames.len();
        let mut f = if round { [&dry.frames[..], &dry.frames[..]].concat() } else { dry.frames.clone() };
        if let Some(Ok(b)) = read(&self.board) {
            run(&mut f, &b, gap);
        }
        if let Some(z) = self.back {
            place(z)(&mut f);
        }
        aside(&mut f, self.side);
        Clip { frames: f.split_off(f.len() - n) }
    }
}

/// Somebody who stands this far back.
pub(crate) fn place(z: f32) -> Unit {
    let (mut spot, wet) = (fx::Spot::new(z, true), fx::wet_at(z));
    // Whoever walks away gets softer, though less than they would outside.
    let g = db(-0.9 * (z - 3.0));
    Box::new(move |x| x.iter_mut().for_each(|f| *f = spot.step(*f, z, wet).map(|v| v * g)))
}

/// From one side to the other, as loud everywhere.
pub fn aside(f: &mut [Frame], side: f32) {
    if side != 0.0 {
        let k = (side / 5.0).clamp(-1.0, 1.0);
        let (l, r) = ((1.0 - k.max(0.0)).sqrt(), (1.0 + k.min(0.0)).sqrt());
        // What was only on the far side comes along.
        f.iter_mut().for_each(|f| {
            let m = (f[0] + f[1]) * 0.5;
            let near = |v: f32| v + (m - v) * k.abs();
            *f = [near(f[0]) * l, near(f[1]) * r];
        });
    }
}

/// How loud a signal is inside, whatever it was recorded at.
pub(crate) const LINE: f32 = 0.1;

/// Far below what can be heard, and never nothing at all: with numbers that fade towards zero for
/// ever a processor is many times slower.
pub(crate) fn hiss(frames: &mut [Frame], n: &mut u32) {
    frames.iter_mut().for_each(|f| {
        *n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let hiss = (*n >> 16) as f32 * 3e-19 - 1e-14;
        *f = [f[0] + hiss, f[1] + hiss];
    });
}

pub(crate) fn level(f: &mut [Frame], g: f32) {
    f.iter_mut().for_each(|f| *f = [f[0] * g, f[1] * g]);
}

/// Send a sound through a board. It comes out as loud as it went in, so what changes is the sound.
/// `gap` is the time of an echo in step with the song, in seconds.
pub fn run(frames: &mut [Frame], board: &Board, gap: f32) {
    if !board.iter().any(|p| p.on) {
        return;
    }
    let own = loud(frames).max(1e-7);
    level(frames, LINE / own);
    hiss(frames, &mut 1);
    board.iter().for_each(|p| {
        hand_on(p, frames, gap);
    });
    level(frames, own / LINE);
}

/// How loud this is by itself, and how much each box of the board has to be turned up or down to
/// hand on as much as it was given.
pub(crate) fn gains(mut frames: Vec<Frame>, board: &Board, gap: f32) -> (f32, Vec<f32>) {
    let own = loud(&frames);
    level(&mut frames, LINE / own.max(1e-7));
    hiss(&mut frames, &mut 1);
    (own, board.iter().map(|p| hand_on(p, &mut frames, gap)).collect())
}

/// One box of a chain. Each is set so that it hands on about what it was given, as one does on a
/// real board. Says how much that took.
fn hand_on(p: &Pedal, frames: &mut [Frame], gap: f32) -> f32 {
    if !p.on {
        return 1.0;
    }
    step(p, frames, gap);
    if p.model.sort == Sort::Space {
        return 1.0;
    }
    let g = LINE / loud(frames).max(1e-7);
    level(frames, g);
    g
}

/// The same for a loop: what rings at its end goes on at its start.
pub fn run_loop(frames: &mut [Frame], board: &Board, gap: f32) {
    let mut twice = [&*frames, &*frames].concat();
    run(&mut twice, board, gap);
    let n = frames.len();
    frames.copy_from_slice(&twice[n..]);
}

fn pole(hz: f32) -> f32 {
    1.0 - (-TAU * hz / RATE as f32).exp()
}

/// The same at four times the rate.
fn quick(hz: f32) -> f32 {
    1.0 - (-TAU * hz / (RATE as usize * OVER) as f32).exp()
}

fn db(v: f32) -> f32 {
    10f32.powf(v / 20.0)
}

fn bells(all: &[(f32, f32, f32)]) -> impl FnMut(&mut [Frame]) + Send + use<> {
    let mut all: Vec<Biquad> = all.iter().filter(|b| b.1.abs() > 0.2).map(|b| Biquad::bell(b.0, b.1, b.2)).collect();
    move |x| x.iter_mut().for_each(|f| all.iter_mut().for_each(|b| b.run(f)))
}

/// Everything above falls away, `n` times over.
fn dull(hz: f32, n: usize) -> impl FnMut(&mut [Frame]) + Send {
    let (k, mut z) = (pole(hz).min(0.999), vec![[0f32; 2]; n]);
    move |x| {
        for f in x {
            for z in &mut z {
                for s in 0..2 {
                    z[s] += (f[s] - z[s]) * k;
                }
                *f = *z;
            }
        }
    }
}

/// Everything below falls away.
fn thin(hz: f32) -> impl FnMut(&mut [Frame]) + Send {
    let (k, mut z) = (pole(hz), [0f32; 2]);
    move |x| {
        for f in x {
            for s in 0..2 {
                z[s] += (f[s] - z[s]) * k;
                f[s] -= z[s];
            }
        }
    }
}

/// Distort, in the middle or on both sides if they differ. It comes out `LATE` frames later.
fn bend<F: FnMut(f32) -> f32 + Clone + Send>(each: F) -> impl FnMut(&mut [Frame]) + Send {
    let mut left = (Over::new(), each);
    // The other side is only worked out once there is one. Until then it was the same as this one.
    let mut right: Option<(Over, F)> = None;
    let mut one = Vec::new();
    move |x| {
        if right.is_none() && x.iter().any(|f| (f[0] - f[1]).abs() > 1e-6) {
            right = Some(left.clone());
        }
        for (s, o) in [Some(&mut left), right.as_mut()].into_iter().flatten().enumerate() {
            one.clear();
            one.extend(x.iter().map(|f| f[s] / LINE));
            o.0.run(&mut one, &mut o.1);
            x.iter_mut().zip(&one).for_each(|(f, v)| f[s] = v * LINE);
        }
        if right.is_none() {
            x.iter_mut().for_each(|f| f[1] = f[0]);
        }
    }
}

/// How an amplifier is built: the most gain in dB, how much of the lows goes in, how lopsided its
/// valves are, and where its three tone dials sit.
struct Valves {
    most: f32,
    tight: f32,
    lean: f32,
    tones: [f32; 3],
    /// What it does to the tone with all dials in the middle: where, how much, how wide.
    own: &'static [(f32, f32, f32)],
}

/// What a valve does to a wave: straight in the middle, bending towards the ends, and no further.
/// Like `tanh`, which takes a processor five times as long.
fn valve(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

fn amp(d: &[f32], v: Valves) -> Unit {
    let at = |i: usize| d.get(i).copied().unwrap_or(5.0);
    // Treble before the valves and bass after them, or the lows turn to mud.
    let mut thin = thin(v.tight);
    let mut first = bells(&[(v.tones[1] * 1.6, 3.0 + (at(2) - 5.0) * 0.6, 0.5)]);
    let gain = at(0) / 10.0 * v.most;
    let (half, lean) = (db(gain / 2.0), v.lean);
    let (dc, soft) = (quick(35.0), quick(9000.0));
    let (mut z, mut s) = ([0f32; 2], [0f32; 2]);
    // Two valves and a power stage, each with its share.
    let mut bend = bend(move |v| {
        let a = valve(v * half + lean) - valve(lean);
        z[0] += (a - z[0]) * dc;
        s[0] += (a - z[0] - s[0]) * soft;
        let b = valve(s[0] * half * 1.4 - lean * 0.7) + valve(lean * 0.7);
        z[1] += (b - z[1]) * dc;
        s[1] += (b - z[1] - s[1]) * soft;
        valve(s[1] * 1.3)
    });
    let mut own = bells(v.own);
    let mut tones = bells(&[(v.tones[0], (at(1) - 5.0) * 2.2, 0.7), (v.tones[1], (at(2) - 5.0) * 1.8, 0.7), (v.tones[2], (at(3) - 5.0) * 2.0, 0.6)]);
    Box::new(move |x| {
        thin(x);
        first(x);
        bend(x);
        own(x);
        tones(x);
    })
}

/// A whole sound through one box.
fn step(p: &Pedal, x: &mut [Frame], gap: f32) {
    let strong = if p.model.sort == Sort::Wreck || p.model.work == Work::Wah { fx::strong(x) } else { LINE };
    let mut u = unit(p, gap, strong, 0);
    if !matches!(p.model.sort, Sort::Drive | Sort::Amp) {
        return u(x);
    }
    // What comes out late is moved back.
    let mut long = Vec::with_capacity(x.len() + LATE);
    long.extend_from_slice(x);
    long.resize(x.len() + LATE, [0.0; 2]);
    u(&mut long);
    x.copy_from_slice(&long[LATE..]);
}

/// A box that is ready to be played through, as it is set now. `strong`: how loud the sound is that
/// comes in, where it plays. `start`: how many frames have gone by, for everything that turns.
pub(crate) fn unit(p: &Pedal, gap: f32, strong: f32, start: usize) -> Unit {
    let d = |i: usize| p.dials.get(i).copied().unwrap_or(5.0);
    let k = |i: usize| d(i) / 10.0;
    // Those that are among the effects too. All the way down they do nothing.
    let effect = |e: Effect| fx::unit(e, k(0), gap, strong, start).filter(|_| k(0) > 0.0).unwrap_or(Box::new(|_| {}));
    match p.model.work {
        Work::Hug => {
            let (fast, down) = (pole(400.0 * 2f32.powf(-k(1) * 6.0)), pole(2.5));
            let (mut env, hold) = (0f32, k(0) * 0.95);
            Box::new(move |x| {
                for f in x {
                    let a = f[0].abs().max(f[1].abs()) / LINE;
                    env += (a - env) * if a > env { fast } else { down };
                    // Up to 30 dB for a string that is dying away, but never for the noise after it.
                    let door = (env / 0.012).min(1.0);
                    let g = (1.0 / env.max(0.032)).powf(hold) * door * door;
                    *f = [f[0] * g, f[1] * g];
                }
            })
        }
        Work::Hush => {
            let (up, down, line) = (pole(400.0), pole(2.0 + 22.0 * k(0)), 0.02 + 0.12 * k(0));
            let (mut env, mut open, fall) = (0f32, 0f32, pole(12.0));
            Box::new(move |x| {
                for f in x {
                    let a = f[0].abs().max(f[1].abs()) / LINE;
                    env += (a - env) * if a > env { up } else { fall };
                    let to = if env > line { 1.0 } else { 0.0 };
                    open += (to - open) * if to > open { up } else { down };
                    *f = [f[0] * open, f[1] * open];
                }
            })
        }
        Work::Sliders => {
            let all: Vec<_> =
                [100.0, 200.0, 400.0, 800.0, 1600.0, 3200.0, 6400.0].iter().enumerate().map(|(i, hz)| (*hz, (d(i) - 5.0) * 3.0, 1.2)).collect();
            Box::new(bells(&all))
        }
        Work::Cellar => {
            // Every other wave turned over, as the old ones did it.
            let (mut low, mut was, mut flip, mut z) = ([0f32; 2], false, 1f32, [0f32; 2]);
            let (a, b, much) = (pole(180.0), pole(260.0), k(0) * 2.0);
            Box::new(move |x| {
                for f in x {
                    let m = (f[0] + f[1]) * 0.5;
                    low[0] += (m - low[0]) * a;
                    low[1] += (low[0] - low[1]) * a;
                    let up = low[1] > if was { -0.004 } else { 0.004 };
                    if up && !was {
                        flip = -flip;
                    }
                    was = up;
                    z[0] += (low[1].abs() * 2.6 * flip - z[0]) * b;
                    z[1] += (z[0] - z[1]) * b;
                    *f = [f[0] + z[1] * much, f[1] + z[1] * much];
                }
            })
        }
        Work::Green => {
            let g = db(12.0 + 28.0 * k(0));
            let (cut, mut z) = (quick(720.0), 0f32);
            // Only what is above the middle is driven. The rest goes past, clean.
            let mut bend = bend(move |v| {
                z += (v - z) * cut;
                v + valve((v - z) * g * 0.4) * 1.6
            });
            let mut dull = dull(900.0 * 2f32.powf(k(1) * 3.2), 1);
            Box::new(move |x| {
                bend(x);
                dull(x);
            })
        }
        Work::Vermin => {
            let g = db(8.0 + 52.0 * k(0));
            let (mut thin, mut bells) = (thin(70.0), bells(&[(1000.0, 6.0, 0.4)]));
            let (soft, mut z) = (quick(5000.0), 0f32);
            let mut bend = bend(move |v| {
                z += (v * g - z) * soft;
                // Two diodes to the ground: a hard edge.
                let a = z * 0.7;
                a / (1.0 + a.abs().powi(4)).powf(0.25)
            });
            let mut dull = dull(12_000.0 * 2f32.powf(-k(1) * 4.4), 1);
            Box::new(move |x| {
                thin(x);
                bells(x);
                bend(x);
                dull(x);
            })
        }
        Work::Muffin => {
            let g = db(10.0 + 22.0 * k(0));
            let (soft, dc) = (quick(2600.0), quick(60.0));
            let (mut s, mut z) = ([0f32; 2], [0f32; 2]);
            let mut bend = bend(move |v| {
                let mut v = v;
                for i in 0..2 {
                    z[i] += (v - z[i]) * dc;
                    s[i] += ((v - z[i]) * g - s[i]) * soft;
                    v = valve(s[i]);
                }
                v
            });
            // One dial between all lows and all highs, and nothing in the middle for either.
            let (a, b, mut low, mut high) = (pole(400.0), pole(1500.0), [0f32; 2], [0f32; 2]);
            let t = k(1);
            Box::new(move |x| {
                bend(x);
                for f in x {
                    for s in 0..2 {
                        low[s] += (f[s] - low[s]) * a;
                        high[s] += (f[s] - high[s]) * b;
                        f[s] = low[s] * (1.0 - t) * 1.6 + (f[s] - high[s]) * t * 1.6;
                    }
                }
            })
        }
        Work::Stockholm => {
            let g = db(14.0 + 40.0 * k(2));
            let mut thin = thin(60.0);
            let (soft, dc, half) = (quick(6500.0), quick(90.0), g.sqrt());
            let (mut s, mut z) = ([0f32; 2], [0f32; 2]);
            let mut bend = bend(move |v| {
                let mut v = v;
                for i in 0..2 {
                    z[i] += (v - z[i]) * dc;
                    s[i] += ((v - z[i] * 0.8) * half * 1.4 - s[i]) * soft;
                    v = valve(s[i] + 0.1) - 0.0997;
                }
                v
            });
            // Its dials are what it is known for: one hump far below, two beside each other above.
            let mut bells = bells(&[(87.0, 20.0 * (k(0) - 0.3), 1.2), (960.0, 17.0 * (k(1) - 0.3), 1.4), (1280.0, 17.0 * (k(1) - 0.3), 1.4)]);
            let mut dull = dull(6500.0, 1);
            Box::new(move |x| {
                thin(x);
                bend(x);
                bells(x);
                dull(x);
            })
        }
        Work::Fuzz => {
            let g = db(10.0 + 45.0 * k(0));
            let (dc, mut z) = (quick(30.0), 0f32);
            let mut bend = bend(move |v| {
                let a = v * g;
                // Far more room one way than the other, and it starves on small signals.
                let y = if a > 0.0 { valve(a * 1.4) } else { valve((a * 0.5 + 0.05).min(0.0)) * 0.55 };
                z += (y - z) * dc;
                y - z
            });
            let mut dull = dull(4500.0, 1);
            Box::new(move |x| {
                bend(x);
                dull(x);
            })
        }
        Work::Twin => amp(
            &p.dials,
            Valves { most: 20.0, tight: 50.0, lean: 0.12, tones: [100.0, 420.0, 3000.0], own: &[(420.0, -4.0, 0.7), (3500.0, 3.0, 0.7)] },
        ),
        Work::Tea => amp(&p.dials, Valves { most: 34.0, tight: 90.0, lean: 0.25, tones: [120.0, 700.0, 2600.0], own: &[(2300.0, 4.0, 0.8)] }),
        Work::Martial => amp(
            &p.dials,
            Valves { most: 46.0, tight: 110.0, lean: 0.2, tones: [110.0, 650.0, 2600.0], own: &[(650.0, 2.0, 0.6), (2600.0, 2.0, 0.8)] },
        ),
        Work::Wreck => amp(
            &p.dials,
            Valves { most: 60.0, tight: 130.0, lean: 0.14, tones: [95.0, 550.0, 3000.0], own: &[(120.0, 3.0, 0.8), (550.0, -3.0, 0.7)] },
        ),
        Work::Four | Work::Lonely | Work::Fridge => {
            let (cut, thump, own, from): (f32, f32, &[(f32, f32, f32)], f32) = match p.model.work {
                Work::Four => (65.0, 112.0, &[(400.0, -3.0, 0.9), (2700.0, 6.0, 1.0)], 3000.0),
                Work::Lonely => (110.0, 150.0, &[(500.0, 1.5, 0.8), (2300.0, 5.0, 0.9)], 3600.0),
                _ => (35.0, 75.0, &[(350.0, -2.0, 0.8), (1500.0, 2.0, 0.8)], 1900.0),
            };
            let (mut thin, mut own, mut deep) = (thin(cut), bells(own), bells(&[(thump, (k(0) - 0.3) * 14.0, 1.1)]));
            // Four times: a loudspeaker falls off like a cliff.
            let mut dull = dull(from * 2f32.powf(k(1) * 1.5), 4);
            Box::new(move |x| {
                thin(x);
                own(x);
                deep(x);
                dull(x);
            })
        }
        Work::Wah => effect(Effect::Wah),
        Work::Phase => fx::phaser(0.2 + 0.8 * k(1), 0.08 * 2f32.powf(k(0) * 5.5), start),
        Work::Flange => fx::drift(0.0008, 0.0008 + 0.0065 * k(1), 0.05 * 2f32.powf(k(0) * 6.0), 0.75 * k(2), 0.65, start),
        Work::Chorus => fx::drift(0.012, 0.0015 + 0.006 * k(1), 0.2 * 2f32.powf(k(0) * 4.5), 0.0, 0.2 + 0.5 * k(1), start),
        Work::Twitch => fx::tremble(k(1) * 0.5, 1.5 * 2f32.powf(k(0) * 3.0), start),
        Work::Myself => effect(Effect::Wide),
        Work::TapeEcho => fx::repeats(gap, 0.75 * k(0), 0.65 * k(1), 7000.0 * 2f32.powf(-k(2) * 3.0), true),
        Work::Repay => {
            let time = if d(0) < 5.0 { 0.07 + (gap - 0.07).max(0.0) * k(0) * 2.0 } else { gap * (1.0 + (k(0) - 0.5) * 2.0) };
            fx::repeats(time, 0.75 * k(1), 0.65 * k(2), 11_000.0, false)
        }
        Work::Cupboard => effect(Effect::Room),
        Work::Doubt => fx::Space::new(1.0 + 4.0 * k(1), 0.8 + 0.8 * k(1), 4200.0).unit(0.6 * k(0)),
        Work::Spring => {
            let mut room = fx::Space::new(1.4, 0.35, 2600.0);
            // Springs boing: they pass a narrow middle on, and shake.
            let (mut thin, mut bells) = (thin(300.0), bells(&[(1100.0, 6.0, 1.6), (2100.0, 5.0, 2.0)]));
            let mut shake = fx::drift(0.002, 0.0015, 3.1, 0.5, 0.6, start);
            let (g, mut w) = (0.6 * k(0), Vec::new());
            Box::new(move |x| {
                w.clear();
                w.extend(x.iter().map(|f| room.step(*f)));
                thin(&mut w);
                bells(&mut w);
                shake(&mut w);
                x.iter_mut().zip(&w).for_each(|(f, w)| *f = [f[0] + w[0] * g, f[1] + w[1] * g]);
            })
        }
        Work::Tape => effect(Effect::Tape),
        Work::Bits => effect(Effect::Crush),
        Work::Radio => effect(Effect::Radio),
    }
}

const OVER: usize = 4;
const HALF: usize = 8;
const TAPS: usize = HALF * 2 * OVER;

/// Eight sums side by side, which a processor does at once. In one long sum it has to wait for itself.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut s = [0f32; 8];
    for (a, b) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
        for i in 0..8 {
            s[i] += a[i] * b[i];
        }
    }
    s.iter().sum()
}

/// Going up to four times the rate and down again takes this many frames.
const LATE: usize = HALF * 2 - 1;
const BLOCK: usize = 1024;

/// Runs something at four times the rate. A distorted tone makes overtones far above what can be
/// heard, and at the usual rate those fold back down as a ringing that belongs to no note.
#[derive(Clone)]
struct Over {
    /// One row for each of the places between two samples.
    rows: [[f32; HALF * 2]; OVER],
    down: [f32; TAPS],
    old: Vec<f32>,
    fast: Vec<f32>,
}

impl Over {
    fn new() -> Over {
        let table: [f32; TAPS] = std::array::from_fn(|i| {
            let t = (i as f32 + 0.5 - (TAPS / 2) as f32) / OVER as f32;
            let sinc = if t.abs() < 1e-6 { 1.0 } else { (PI * t * 0.92).sin() / (PI * t * 0.92) };
            sinc * (0.5 + 0.5 * (PI * t / HALF as f32).cos())
        });
        let sum: f32 = table.iter().sum::<f32>() / OVER as f32;
        Over {
            rows: std::array::from_fn(|k| std::array::from_fn(|j| table[(HALF * 2 - 1 - j) * OVER + k] / sum)),
            down: table.map(|t| t / sum / OVER as f32),
            old: vec![0f32; HALF * 2 - 1 + BLOCK],
            fast: vec![0f32; TAPS - 1 + BLOCK * OVER],
        }
    }

    /// It comes out `LATE` frames later.
    fn run(&mut self, x: &mut [f32], mut each: impl FnMut(f32) -> f32) {
        let (old, fast) = (&mut self.old, &mut self.fast);
        for x in x.chunks_mut(BLOCK) {
            let m = x.len();
            old[HALF * 2 - 1..HALF * 2 - 1 + m].copy_from_slice(x);
            for i in 0..m {
                let w = &old[i..i + HALF * 2];
                for (k, row) in self.rows.iter().enumerate() {
                    fast[TAPS - 1 + i * OVER + k] = each(dot(w, row));
                }
            }
            for (i, o) in x.iter_mut().enumerate() {
                *o = dot(&fast[i * OVER + OVER - 1..i * OVER + OVER - 1 + TAPS], &self.down);
            }
            old.copy_within(m..m + HALF * 2 - 1, 0);
            fast.copy_within(m * OVER..m * OVER + TAPS - 1, 0);
        }
    }
}

pub(crate) fn loud(x: &[Frame]) -> f32 {
    let all: Vec<f32> = x.chunks(2400).map(|c| c.iter().map(|v| (v[0] * v[0] + v[1] * v[1]) * 0.5).sum::<f32>() / c.len() as f32).collect();
    let top = all.iter().copied().fold(0f32, f32::max);
    let on: Vec<f32> = all.into_iter().filter(|v| *v > top * 0.01).collect();
    (on.iter().sum::<f32>() / on.len().max(1) as f32).sqrt()
}

const SIZE: usize = 2048;
/// When the note is looked at, in seconds after the stroke.
const WHEN: [f32; 6] = [-0.004, 0.03, 0.08, 0.16, 0.28, 0.42];
pub(crate) const LOW: f32 = 65.0;
pub(crate) const MANY: usize = 15;

/// How a note unfolds: how strong each band is at each moment, in dB beside the note as a whole,
/// and how filled up it is between the overtones.
#[derive(Clone, Debug, PartialEq)]
pub struct Print {
    bands: [[f32; MANY]; WHEN.len()],
    grit: [f32; MANY],
}

pub(crate) fn band(hz: f32) -> usize {
    ((hz / LOW).log2() * 2.0).max(0.0) as usize
}

/// One note by itself. None where there is no sound any more, and inside that where it is silent.
fn one(x: &[Frame], fft: &dyn rustfft::Fft<f32>, s: f32) -> Option<Option<Print>> {
    let mut p = Print { bands: [[0.0; MANY]; WHEN.len()], grit: [0.0; MANY] };
    let mut whole = 0f32;
    for (w, when) in WHEN.iter().enumerate() {
        let from = ((s + when).max(0.0) * RATE as f32) as usize;
        let part = x.get(from..from + SIZE)?;
        let mut b: Vec<_> = (part.iter().enumerate())
            .map(|(i, v)| rustfft::num_complex::Complex::new((v[0] + v[1]) * (0.5 - 0.5 * (TAU * i as f32 / SIZE as f32).cos()), 0.0))
            .collect();
        fft.process(&mut b);
        let (mut sum, mut logs, mut count) = ([1e-12f32; MANY], [0f32; MANY], [0f32; MANY]);
        for (i, v) in b[1..SIZE / 2].iter().enumerate() {
            let hz = (i + 1) as f32 * RATE as f32 / SIZE as f32;
            let k = band(hz);
            if hz >= LOW && k < MANY {
                sum[k] += v.norm_sqr();
                logs[k] += (v.norm_sqr() + 1e-12).ln();
                count[k] += 1.0;
            }
        }
        for k in 0..MANY {
            p.bands[w][k] = sum[k];
            if (2..5).contains(&w) && count[k] > 3.0 {
                p.grit[k] += (10.0 / 3.0) * (logs[k] / count[k] - (sum[k] / count[k]).ln()) / std::f32::consts::LN_10;
            }
        }
        if (2..5).contains(&w) {
            whole += sum.iter().sum::<f32>() / 3.0;
        }
    }
    if whole < 1e-7 {
        return Some(None);
    }
    p.bands.iter_mut().flatten().for_each(|v| *v = (10.0 * (*v / whole).log10()).max(-60.0));
    Some(Some(p))
}

/// `strokes`: when they begin.
pub fn print(x: &[Frame], strokes: &[f32]) -> Option<Print> {
    let fft = rustfft::FftPlanner::new().plan_fft_forward(SIZE);
    let mut all: Vec<Print> = Vec::new();
    for s in strokes {
        all.extend(one(x, &*fft, *s)?);
    }
    if all.len() < 3 {
        return None;
    }
    let mid = |f: &dyn Fn(&Print) -> f32| {
        let mut v: Vec<f32> = all.iter().map(f).collect();
        v.sort_by(f32::total_cmp);
        v[v.len() / 2]
    };
    Some(Print {
        bands: std::array::from_fn(|w| std::array::from_fn(|k| mid(&|p| p.bands[w][k]))),
        grit: std::array::from_fn(|k| mid(&|p| p.grit[k])),
    })
}

impl Print {
    /// Only what is above this, beside the whole of that.
    fn above(mut self, hz: f32) -> Print {
        let first = band(hz.max(LOW));
        if first > 0 {
            self.bands.iter_mut().for_each(|b| b[..first].fill(-60.0));
            self.grit[..first].fill(0.0);
            let sum: f32 = self.bands[2..5].iter().flatten().map(|b| 10f32.powf(b / 10.0)).sum::<f32>() / 3.0;
            let by = 10.0 * sum.max(1e-6).log10();
            self.bands.iter_mut().flatten().filter(|b| **b > -60.0).for_each(|b| *b = (*b - by).max(-60.0));
        }
        self
    }

    /// How unlike two notes are, in dB. What is loud counts, what can hardly be heard doesn't.
    pub fn unlike(&self, o: &Print) -> f32 {
        let (mut sum, mut all) = (0f32, 0f32);
        for (a, b) in self.bands.iter().flatten().zip(o.bands.iter().flatten()) {
            let w = ((a.max(*b) + 42.0) / 42.0).clamp(0.0, 1.0);
            sum += (a - b).abs().min(24.0) * w;
            all += w;
        }
        let grit: f32 = self.grit.iter().zip(&o.grit).skip(4).map(|(a, b)| (a - b).abs()).sum::<f32>() / (MANY - 4) as f32;
        sum / all.max(1e-6) + grit * 0.6
    }

    /// How far it has fallen from the bite to the end, in dB.
    pub fn falls(&self) -> f32 {
        let sum = |w: usize| 10.0 * self.bands[w].iter().map(|b| 10f32.powf(b / 10.0)).sum::<f32>().log10();
        sum(1) - sum(5)
    }
}

/// How unlike each other the notes of two sounds are, in dB. None if there are too few to tell.
pub fn unlike(ours: &[Frame], song: &[Frame], strokes: &[f32], floor: f32) -> Option<f32> {
    Some(print(ours, strokes)?.above(floor).unlike(&print(song, strokes)?.above(floor)))
}

/// What `fit` found, and how unlike the song a note was before and after, in dB.
#[derive(Clone, Debug)]
pub struct Fit {
    pub board: Board,
    pub before: f32,
    pub after: f32,
}

/// Which dials of a box `fit` may turn, and how far at first.
fn turns(w: Work, dial: usize) -> f32 {
    match w {
        // Its attack hardly shows in what is measured.
        Work::Hug if dial == 1 => 1.5,
        Work::Hush => 0.0,
        _ => 2.0,
    }
}

/// Stack boxes and turn their dials until `dry` unfolds as the song does. `strokes` are the ones
/// where nobody else on that track plays, or where what they play is below `floor`, in Hz, and so
/// isn't looked at. None if there are too few to tell. The dials are turned on the eight that are most
/// like all of them, and what comes out is judged on all, so that a few odd ones can't decide.
pub fn fit(dry: &[Frame], song: &[Frame], strokes: &[f32], bass: bool, floor: f32) -> Option<Fit> {
    let print = |x: &[Frame], at: &[f32]| print(x, at).map(|p| p.above(floor));
    let whole = print(song, strokes)?;
    let fft = rustfft::FftPlanner::new().plan_fft_forward(SIZE);
    let mut order: Vec<(f32, f32)> =
        strokes.iter().map(|s| (one(song, &*fft, *s).flatten().map_or(99.0, |p| p.above(floor).unlike(&whole)), *s)).collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let strokes: &[f32] = &order.into_iter().map(|o| o.1).collect::<Vec<_>>();
    let most = strokes.len().min(8);
    let want = print(song, &strokes[..most])?;
    // Only what is needed: each stroke with a run-up, one after the other.
    let (early, long) = (0.2f32, 0.2 + WHEN[WHEN.len() - 1] + 0.08);
    let n = (long * RATE as f32) as usize;
    let mut cut: Vec<Frame> = Vec::with_capacity(n * strokes.len());
    for s in strokes {
        let from = ((s - early) * RATE as f32) as isize;
        cut.extend((0..n as isize).map(|i| usize::try_from(from + i).ok().and_then(|i| dry.get(i)).map_or([0.0; 2], |f| [(f[0] + f[1]) * 0.5; 2])));
    }
    let at: Vec<f32> = (0..strokes.len()).map(|i| (i * n) as f32 / RATE as f32 + early).collect();
    // Every box more has to earn its place.
    let g = LINE / loud(&cut).max(1e-7);
    cut.iter_mut().flatten().for_each(|v| *v *= g);
    // From box `i` on, when what comes out of the ones before it is known.
    let after = |x: &[Frame], b: &Board, i: usize| {
        let mut x = x.to_vec();
        for p in &b[i..] {
            hand_on(p, &mut x, 0.3);
        }
        print(&x, &at[..most]).map_or(99.0, |p| p.unlike(&want)) + 0.03 * b.len() as f32
    };
    let some = &cut[..most * n];
    let score = |b: &Board| after(some, b, 0);
    let on_all = |b: &Board| {
        let mut x = cut.clone();
        run(&mut x, b, 0.3);
        print(&x, &at).map_or(99.0, |p| p.unlike(&whole))
    };
    // Note by note. The middle of all notes looks alike for boards that treat each note quite differently.
    let theirs: Vec<Option<Print>> = strokes.iter().map(|s| one(song, &*fft, *s).flatten().map(|p| p.above(floor))).collect();
    let each = |b: &Board| {
        let mut x = cut.clone();
        run(&mut x, b, 0.3);
        let all: Vec<f32> = (at.iter().zip(&theirs)).filter_map(|(t, o)| Some(one(&x, &*fft, *t)??.above(floor).unlike(o.as_ref()?))).collect();
        if all.is_empty() { 99.0 } else { all.iter().sum::<f32>() / all.len() as f32 }
    };
    let before = print(&cut, &at)?.unlike(&whole);

    let drives = [
        None,
        Some((Work::Green, [4.0, 5.0, 0.0])),
        Some((Work::Vermin, [5.0, 4.0, 0.0])),
        Some((Work::Muffin, [6.0, 5.0, 0.0])),
        Some((Work::Stockholm, [7.0, 7.0, 6.0])),
    ];
    let amps: &[(Work, f32)] = if bass {
        &[(Work::Twin, 2.0), (Work::Twin, 7.0), (Work::Martial, 5.0)]
    } else {
        &[(Work::Twin, 4.0), (Work::Tea, 5.0), (Work::Martial, 6.0), (Work::Wreck, 6.0)]
    };
    let cabs: &[Work] = if bass { &[Work::Fridge, Work::Four] } else { &[Work::Four, Work::Lonely] };
    let mut starts: Vec<Board> = Vec::new();
    for d in drives {
        for (a, gain) in amps {
            for c in cabs {
                let mut b = vec![new(Work::Hug, &[4.0, 3.0])];
                b.extend(d.map(|d| new(d.0, &d.1)));
                b.extend([new(*a, &[*gain]), new(*c, &[])]);
                starts.push(b);
            }
        }
    }
    let best = |mut all: Vec<(f32, Board)>, keep: usize| {
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all.truncate(keep);
        all
    };
    // Four at a time, on a computer that has other things to do as well.
    let spread = |all: Vec<Board>, each: &(dyn Fn(Board) -> (f32, Board) + Sync)| -> Vec<(f32, Board)> {
        let size = all.len().div_ceil(4).max(1);
        std::thread::scope(|s| {
            let work: Vec<_> = all.chunks(size).map(|c| s.spawn(move || c.iter().cloned().map(each).collect::<Vec<_>>())).collect();
            work.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
        })
    };
    let turn = |b: Board, rounds: std::ops::Range<usize>| {
        let mut top = (score(&b), b);
        for round in rounds {
            let was = top.0;
            let mut before = some.to_vec();
            for i in 0..top.1.len() {
                for k in 0..top.1[i].dials.len() {
                    let by = turns(top.1[i].model.work, k) * [1.0, 0.75, 0.5, 0.25][round.min(3)];
                    if by == 0.0 {
                        continue;
                    }
                    for way in [by, -by] {
                        let mut any = false;
                        // Go on in a direction as long as it helps.
                        for _ in 0..3 {
                            let mut b = top.1.clone();
                            let to = (b[i].dials[k] + way).clamp(0.0, 10.0);
                            if to == b[i].dials[k] {
                                break;
                            }
                            b[i].dials[k] = to;
                            let s = after(&before, &b, i);
                            if s >= top.0 - 0.004 {
                                break;
                            }
                            (top, any) = ((s, b), true);
                        }
                        if any {
                            break;
                        }
                    }
                }
                hand_on(&top.1[i], &mut before, 0.3);
            }
            if was - top.0 < 0.03 {
                break;
            }
        }
        top
    };
    // A few strokes are enough to see which boxes are out of the question.
    let few = most.min(4);
    let part = print(song, &strokes[..few])?;
    let glance = |b: &Board| {
        let mut x = cut[..few * n].to_vec();
        run(&mut x, b, 0.3);
        print(&x, &at[..few]).map_or(99.0, |p| p.unlike(&part)) + 0.03 * b.len() as f32
    };
    let mut seen: Vec<Option<Work>> = Vec::new();
    let mut first = best(spread(starts, &|b| (glance(&b), b)), usize::MAX);
    first.retain(|b| {
        let w = b.1.iter().map(|p| p.model.work).find(|w| amps.iter().any(|a| a.0 == *w));
        seen.push(w);
        seen.iter().filter(|s| **s == w).count() <= 2
    });
    first.truncate(4);
    // Two different amplifiers are worked out to the end: here they are too close to tell.
    let amp = |b: &Board| b.iter().map(|p| p.model.work).find(|w| amps.iter().any(|a| a.0 == *w));
    let mut second = best(spread(first.into_iter().map(|b| b.1).collect(), &|b| turn(b, 0..1)), usize::MAX);
    let next = 1.min(second.len() - 1);
    let other = second.iter().position(|b| amp(&b.1) != amp(&second[0].1)).unwrap_or(next);
    second.swap(next, other);
    second.truncate(2);
    // The sliders come last, for what no amplifier can do.
    let plain = second.clone();
    let third = second.into_iter().map(|(_, mut b)| {
        b.push(new(Work::Sliders, &[]));
        b
    });
    let last = spread(third.collect(), &|b| turn(b, 1..4)).into_iter().chain(plain).map(|b| b.1).collect();
    let (_, mut b) = best(spread(last, &|b| (each(&b) + 0.03 * b.len() as f32, b)), 1).pop()?;
    let mut s = score(&b);
    // What makes no difference goes back in the cupboard.
    let mut i = 0;
    while i < b.len() && b.len() > 1 {
        let mut less = b.clone();
        less.remove(i);
        let t = score(&less);
        if t <= s + 0.02 {
            (s, b) = (t, less);
        } else {
            i += 1;
        }
    }
    b.iter_mut().flat_map(|p| &mut p.dials).for_each(|d| *d = (*d * 2.0).round() / 2.0);
    let after = on_all(&b);
    Some(Fit { board: b, before, after })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plucked string without an amplifier, over and over.
    fn string(strokes: usize) -> (Vec<Frame>, Vec<f32>) {
        let gap = 0.7;
        let mut out = vec![[0f32; 2]; (RATE as f32 * gap * (strokes as f32 + 1.0)) as usize];
        let at: Vec<f32> = (0..strokes).map(|i| 0.3 + i as f32 * gap).collect();
        for (n, s) in at.iter().enumerate() {
            let hz = [82.4, 98.0, 110.0, 73.4][n % 4];
            for i in 0..(0.62 * RATE as f32) as usize {
                let t = i as f32 / RATE as f32;
                let v: f32 = (1..12)
                    .map(|h| {
                        let h = h as f32;
                        ((TAU * hz * h * t).sin() + (TAU * hz * 1.498 * h * t).sin()) / h * (-t * (1.5 + h * 0.8)).exp()
                    })
                    .sum();
                out[(s * RATE as f32) as usize + i] = [v * 0.1 * (t / 0.002).min(1.0); 2];
            }
        }
        (out, at)
    }

    #[test]
    fn a_board_is_written_down_and_read_again() {
        for (name, t) in BOARDS {
            let b = read(t).unwrap_or_else(|| panic!("{name}")).unwrap();
            assert_eq!(text(&b), t, "{name}");
        }
        let b = read("vermin > (martial law 11) > SPROING").unwrap().unwrap();
        assert_eq!(text(&b), "VERMIN 6 4 > (MARTIAL LAW 10 5 6 5) > SPROING 4");
        assert!(read("ECHO 3, HALL 2").is_none() && read("").is_none());
        assert!(read("VERMIN > TOASTER").unwrap().unwrap_err().text.contains("TOASTER"));
        assert!(MODELS.iter().all(|m| !m.dials.is_empty() && m.name.split(' ').next_back().unwrap().parse::<f32>().is_err()));
    }

    #[test]
    fn every_box_does_something_and_none_explodes() {
        let (x, _) = string(3);
        for m in MODELS {
            let changed = |d: f32| {
                let mut y = x.clone();
                run(&mut y, &vec![new(m.work, &vec![d; m.dials.len()])], 0.3);
                assert!(y.iter().flatten().all(|v| v.is_finite() && v.abs() < 4.0), "{} at {d}", m.name);
                x.iter().zip(&y).map(|(a, b)| (a[0] - b[0]).powi(2)).sum::<f32>() / x.iter().map(|a| a[0] * a[0]).sum::<f32>()
            };
            let (low, high) = (changed(0.0), changed(10.0));
            assert!(high > 0.0001, "{} does nothing: {low} {high}", m.name);
        }
        let mut none = vec![[0f32; 2]; 48_000];
        run(&mut none, &read(BOARDS[0].1).unwrap().unwrap(), 0.3);
        assert!(none.iter().flatten().all(|v| v.abs() < 1e-3), "silence stays silence");
    }

    #[test]
    fn nothing_played_is_nothing_heard() {
        let loud = read("BLUEBERRY MUFFIN 10 9 > WRECK-TIFIER 10 10 9.5 3 > LONELY TWELVE 10 6").unwrap().unwrap();
        // A second of a note, then silence.
        let mut f: Vec<Frame> = (0..RATE as usize * 3).map(|i| [if i < RATE as usize { (i as f32 * 0.03).sin() * 0.1 } else { 0.0 }; 2]).collect();
        run(&mut f, &loud, 0.4);
        let most = f[RATE as usize * 2..].iter().flatten().fold(0f32, |m, x| m.max(x.abs()));
        assert!(most < 1e-4, "it hisses at {most}");
    }

    #[test]
    fn an_amplifier_makes_a_note_stand() {
        let (mut x, at) = string(4);
        let was = print(&x, &at).unwrap().falls();
        run(&mut x, &usual(5.0, false, true), 0.3);
        let now = print(&x, &at).unwrap().falls();
        assert!(now < was - 2.0, "{was} {now}");
    }

    #[test]
    fn four_times_the_rate_changes_nothing_by_itself() {
        let x: Vec<f32> = (0..9600).map(|i| (i as f32 * 0.13).sin()).collect();
        let mut y = x.clone();
        y.extend([0.0; LATE]);
        // In uneven pieces, as a sound card asks for them.
        let mut o = Over::new();
        y.chunks_mut(1500).for_each(|y| o.run(y, |v| v));
        let off = x.iter().zip(&y[LATE..]).skip(200).take(9000).map(|(a, b)| (a - b).abs()).fold(0f32, f32::max);
        assert!(off < 0.03, "{off}");
    }

    #[test]
    fn the_sound_of_a_song_is_found_again() {
        let (dry, at) = string(6);
        let mut song = dry.clone();
        run(&mut song, &read("STOCKHOLM SYNDROME 8 8 8 > MARTIAL LAW 5 7 4 6 > FOUR TWELVES AND A FUNERAL 8 3").unwrap().unwrap(), 0.3);
        let f = fit(&dry, &song, &at, false, 0.0).unwrap();
        println!("{:.2} -> {:.2} {}", f.before, f.after, text(&f.board));
        assert!(f.after < f.before * 0.3 && f.after < 1.5, "{} {}", f.before, f.after);
        assert!(fit(&dry, &song, &at[..2], false, 0.0).is_none(), "two strokes say nothing");
    }
}
