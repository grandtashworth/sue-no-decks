//! Effects: what stands between an instrument and the record. Pedals, an amplifier, a compressor, the
//! room. A recorded note by itself sounds like a shop; with these it sounds like somebody's song.
//!
//! Which ones an instrument gets comes from the words on its sheet, or from the kind of music. With
//! the song's own track beside it, how much of each is measured there.

use crate::audio::{Frame, RATE};
use crate::touch::Hand;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Squeeze,
    Dirt,
    Amp,
    Wah,
    Chorus,
    Phaser,
    Flanger,
    Tremolo,
    Tape,
    Crush,
    Radio,
    Wide,
    Echo,
    Room,
    Hall,
}

/// In the order a signal goes through them, whatever order they are asked for in.
pub const EFFECTS: [(Effect, &str); 15] = [
    (Effect::Squeeze, "SQUEEZE"),
    (Effect::Wah, "WAH"),
    (Effect::Dirt, "DIRT"),
    (Effect::Amp, "AMP"),
    (Effect::Phaser, "PHASER"),
    (Effect::Flanger, "FLANGER"),
    (Effect::Chorus, "CHORUS"),
    (Effect::Tremolo, "TREMOLO"),
    (Effect::Crush, "CRUSH"),
    (Effect::Tape, "TAPE"),
    (Effect::Radio, "RADIO"),
    (Effect::Wide, "WIDE"),
    (Effect::Echo, "ECHO"),
    (Effect::Room, "ROOM"),
    (Effect::Hall, "HALL"),
];

/// Effects and how much of each, from 0 to 5.
pub type Rack = Vec<(Effect, f32)>;

/// "ECHO 3, HALL 2" and the like.
pub fn read(text: &str) -> Result<Rack, crate::Fault> {
    let mut out = Rack::new();
    for one in text.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let (name, much) = one.rsplit_once(' ').and_then(|(n, m)| Some((n.trim(), m.parse::<f32>().ok()?))).unwrap_or((one, 3.0));
        let Some(e) = EFFECTS.iter().find(|e| e.1.eq_ignore_ascii_case(name)) else {
            let all: Vec<_> = EFFECTS.iter().map(|e| e.1).collect();
            return Err(crate::Fault::deck(format!("There is no effect called \"{name}\". There are {}", all.join(", "))));
        };
        put(&mut out, e.0, much.clamp(0.0, 5.0));
    }
    Ok(out)
}

pub fn text(rack: &Rack) -> String {
    let name = |e: Effect| EFFECTS.iter().find(|x| x.0 == e).map_or("", |x| x.1);
    let all: Vec<_> =
        EFFECTS.iter().filter_map(|(e, _)| rack.iter().find(|r| r.0 == *e && r.1 > 0.0)).map(|(e, m)| format!("{} {m:.0}", name(*e))).collect();
    if all.is_empty() { "none".into() } else { all.join(", ") }
}

fn put(rack: &mut Rack, e: Effect, much: f32) {
    rack.retain(|r| r.0 != e);
    rack.push((e, much));
}

/// Whole sets, for everybody in a song. The empty one is as in the kind of music.
pub const SETS: [(&str, &str); 10] = [
    ("DRY", ""),
    ("SMALL ROOM", "SQUEEZE 2, ROOM 3"),
    ("BIG HALL", "SQUEEZE 1, WIDE 2, HALL 4"),
    ("GARAGE", "SQUEEZE 3, DIRT 3, ROOM 4"),
    ("DUB", "SQUEEZE 2, TAPE 2, ECHO 5, HALL 2"),
    ("DREAM", "CHORUS 4, WIDE 3, ECHO 3, HALL 4"),
    ("SPACE", "PHASER 4, ECHO 4, HALL 4"),
    ("OLD TAPE", "SQUEEZE 2, TAPE 5, ROOM 1"),
    ("RADIO", "SQUEEZE 4, DIRT 2, RADIO 5"),
    ("BROKEN", "DIRT 4, CRUSH 4, FLANGER 3, ECHO 2"),
];

pub fn next(now: &str, up: bool) -> &'static str {
    let n = SETS.len() + 1;
    let at = SETS.iter().position(|s| s.0 == now).map_or(0, |i| i + 1);
    let at = (at + if up { 1 } else { n - 1 }) % n;
    at.checked_sub(1).map_or("", |i| SETS[i].0)
}

/// A set by its name, or a list of effects. None: as in the kind of music.
pub fn known(text: &str) -> Result<Option<Rack>, crate::Fault> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    if let Some(s) = SETS.iter().find(|s| s.0.eq_ignore_ascii_case(text.trim())) {
        return read(s.1).map(Some);
    }
    read(text).map(Some).map_err(|f| {
        let all: Vec<_> = SETS.iter().map(|s| s.0).collect();
        crate::Fault::deck(format!("{}. Or a whole set: {}", f.text, all.join(", ")))
    })
}

/// What an instrument usually goes through in a kind of music. By the book, not measured.
pub fn usual(hand: Option<Hand>, lead: bool, rough: f32, music: &str) -> Rack {
    use Effect::*;
    let own = crate::recipe::named(music).map_or("", |r| r.kin.fx);
    let music = crate::recipe::family(music);
    let hard = matches!(music, "ROCK" | "METAL" | "PUNK" | "INDUSTRIAL");
    let dance = matches!(music, "HOUSE" | "TECHNO" | "SYNTHWAVE" | "DRUM AND BASS");
    let far = matches!(music, "DARKWAVE" | "SYNTHWAVE");
    let mut r: Rack = match hand {
        // The drums.
        None => vec![
            (Squeeze, if hard || dance { 3.0 } else { 2.0 }),
            (
                Room,
                if hard {
                    3.0
                } else if dance {
                    1.0
                } else {
                    2.0
                },
            ),
        ],
        Some(Hand::Bass) => vec![(Squeeze, 3.0), (Dirt, if hard { 2.0 } else { 0.0 })],
        Some(Hand::Guitar) if rough >= 3.5 => vec![(Room, 1.5), (Echo, if lead { 2.0 } else { 0.0 })],
        Some(Hand::Guitar) => match music {
            "FUNK" => vec![(Squeeze, 4.0), (Wah, if lead { 3.0 } else { 0.0 }), (Room, 1.0)],
            "REGGAE" => vec![(Squeeze, 2.0), (Echo, 2.0), (Room, 2.0)],
            "BLUES" | "COUNTRY" => vec![(Squeeze, 2.0), (Dirt, 1.0), (Tremolo, if lead { 0.0 } else { 1.5 }), (Room, 3.0)],
            "DARKWAVE" | "SYNTHWAVE" | "POP" => vec![(Squeeze, 2.0), (Chorus, 3.0), (Echo, 2.0), (Hall, 2.0)],
            _ => vec![(Squeeze, 2.0), (Room, 2.0)],
        },
        Some(Hand::Organ) => vec![(Chorus, 1.5), (Room, 3.0)],
        Some(Hand::Synth) => vec![(Chorus, 2.0), (Echo, if lead { 3.0 } else { 1.0 }), (Hall, if far { 3.0 } else { 1.5 })],
        Some(Hand::Pad) => vec![(Chorus, 2.0), (Wide, 2.0), (Hall, 4.0)],
        Some(Hand::Bowed | Hand::Wind) => vec![(Squeeze, 1.0), (Hall, 3.0)],
        Some(Hand::Bell) => vec![(Echo, 1.0), (Hall, 3.0)],
        Some(Hand::Keys) => vec![(Squeeze, if hard || dance { 3.0 } else { 1.5 }), (Room, 2.0), (Hall, if far { 2.0 } else { 0.0 })],
    };
    match music {
        "HIP HOP" => put(&mut r, Tape, 2.0),
        "INDUSTRIAL" if hand.is_some() => put(&mut r, Crush, 1.5),
        _ => {}
    }
    for (e, much) in read(own).unwrap_or_default() {
        put(&mut r, e, much);
    }
    r
}

/// What the words about an instrument say it goes through.
pub fn told(words: &[String], rack: &mut Rack) {
    use Effect::*;
    const WORDS: [(&[&str], Effect); 14] = [
        (&["echo", "delay", "slapback"], Echo),
        (&["hall", "church", "cathedral", "reverb", "far", "distant"], Hall),
        (&["room", "roomy", "space"], Room),
        (&["chorus-pedal", "shimmer", "detuned"], Chorus),
        (&["phaser", "phased", "swirl"], Phaser),
        (&["flang"], Flanger),
        (&["tremolo", "pulsing", "throb"], Tremolo),
        (&["wah"], Wah),
        (&["fuzz", "overdriven", "gritty", "dirt", "growl"], Dirt),
        (&["squeezed", "compressed", "pumping", "squashed"], Squeeze),
        (&["lo-fi", "tape", "warped", "wobbly"], Tape),
        (&["bitcrush", "crushed", "8-bit", "chiptune"], Crush),
        (&["telephone", "radio", "megaphone", "tinny"], Radio),
        (&["wide", "doubled", "both"], Wide),
    ];
    for (l, e) in WORDS {
        if words.iter().any(|w| l.iter().any(|k| w.starts_with(k))) {
            let now = rack.iter().find(|r| r.0 == e).map_or(0.0, |r| r.1);
            put(rack, e, now.max(3.0));
        }
    }
    if words.iter().any(|w| w == "dry") {
        rack.retain(|r| !matches!(r.0, Hall | Echo));
        rack.iter_mut().filter(|r| r.0 == Room).for_each(|r| r.1 = r.1.min(1.0));
    }
}

/// So small that a processor gets slow with it.
fn still(v: f32) -> f32 {
    if v.abs() < 1e-15 { 0.0 } else { v }
}

/// How much one step of a simple filter takes of the new value.
pub(crate) fn pole(hz: f32) -> f32 {
    1.0 - (-TAU * hz / RATE as f32).exp()
}

/// How loud something is where it plays.
pub fn strong(frames: &[Frame]) -> f32 {
    let blocks: Vec<f32> = frames.chunks(4800).map(|c| c.iter().map(|f| (f[0] * f[0] + f[1] * f[1]) * 0.5).sum::<f32>() / c.len() as f32).collect();
    let top = blocks.iter().copied().fold(0f32, f32::max);
    let on: Vec<f32> = blocks.into_iter().filter(|b| *b > top * 0.003).collect();
    (on.iter().sum::<f32>() / on.len().max(1) as f32).sqrt()
}

/// Frames that share one step of a compressor.
pub const STEP: usize = 32;

/// What a compressor does to a mix, as a gain for every few frames, so that all the tracks of a group
/// can go down together.
pub fn squeeze(mix: &[Frame], much: f32) -> Vec<f32> {
    let k = (much / 5.0).clamp(0.0, 1.0);
    let line = 20.0 * strong(mix).max(1e-6).log10() + 6.0 - 13.0 * k;
    let ratio = 1.0 - 1.0 / (1.0 + 5.0 * k);
    let (up, down) = (1.0 - (-(STEP as f32) / (0.004 * RATE as f32)).exp(), 1.0 - (-(STEP as f32) / (0.11 * RATE as f32)).exp());
    let mut now = 0f32;
    let mut out: Vec<f32> = mix
        .chunks(STEP)
        .map(|c| {
            let top = c.iter().map(|f| f[0].abs().max(f[1].abs())).fold(1e-9f32, f32::max);
            let over = (20.0 * top.log10() - line).max(0.0) * ratio;
            now += (over - now) * if over > now { up } else { down };
            10f32.powf(-now / 20.0)
        })
        .collect();
    // It hears what comes a little before it plays it, or every stroke would slip through.
    let early = 9.min(out.len());
    out.drain(..early);
    out.extend(vec![1.0; early + 1]);
    out
}

pub fn ride(frames: &mut [Frame], gains: &[f32], step: usize) {
    for (i, f) in frames.iter_mut().enumerate() {
        let (k, part) = (i / step, (i % step) as f32 / step as f32);
        let a = gains.get(k).or(gains.last()).copied().unwrap_or(1.0);
        let g = a + (gains.get(k + 1).copied().unwrap_or(a) - a) * part;
        *f = [f[0] * g, f[1] * g];
    }
}

/// A line of memory that is read a little back, between its frames too.
pub(crate) struct Line(Vec<Frame>, usize);

/// Everything comes out a little later.
struct Wait(Vec<Frame>, usize);

impl Wait {
    fn new(frames: usize) -> Wait {
        Wait(vec![[0.0; 2]; frames], 0)
    }
    fn step(&mut self, f: Frame) -> Frame {
        let Some(old) = self.0.get_mut(self.1) else { return f };
        let out = std::mem::replace(old, f);
        self.1 = (self.1 + 1) % self.0.len();
        out
    }
}

/// Something that sound runs through. It remembers what came before, so it makes no difference whether
/// it gets a song at once or in small pieces while it plays.
pub(crate) type Unit = Box<dyn FnMut(&mut [Frame]) + Send>;

impl Line {
    pub(crate) fn new(seconds: f32) -> Line {
        Line(vec![[0.0; 2]; (seconds * RATE as f32) as usize + 4], 0)
    }
    pub(crate) fn push(&mut self, f: Frame) {
        self.1 = (self.1 + 1) % self.0.len();
        self.0[self.1] = f.map(still);
    }
    pub(crate) fn back(&self, frames: f32, side: usize) -> f32 {
        let (k, part) = (frames as usize, frames.fract());
        let n = self.0.len();
        let at = |k: usize| self.0[(self.1 + n * 2 - k) % n][side];
        at(k) + (at(k + 1) - at(k)) * part
    }
}

/// Two copies that drift: a chorus when they are far behind, a flanger when they are close and fed back.
/// `i`: how many frames have gone by, for everything that turns.
pub(crate) fn drift(behind: f32, deep: f32, rate: f32, back: f32, wet: f32, mut i: usize) -> Unit {
    let r = RATE as f32;
    let mut l = Line::new((behind + deep) * 1.1 + 0.002);
    let mut last = [0f32; 2];
    Box::new(move |frames| {
        for f in frames {
            l.push([f[0] + last[0] * back, f[1] + last[1] * back]);
            let turn = TAU * (rate * i as f32 / r).fract();
            for s in 0..2 {
                // The sides drift apart, and that is what makes it wide.
                last[s] = l.back((behind + deep * 0.5 * (1.0 + (turn + s as f32 * 1.7).sin())) * r, s);
                f[s] = f[s] * (1.0 - wet * 0.35) + last[s] * wet;
            }
            i += 1;
        }
    })
}

pub(crate) fn phaser(k: f32, hz: f32, mut i: usize) -> Unit {
    let mut z = [[0f32; 2]; 6];
    let mut back = [0f32; 2];
    Box::new(move |frames| {
        for f in frames {
            let turn = (TAU * (hz * i as f32 / RATE as f32).fract()).sin();
            for s in 0..2 {
                let hz = 700.0 * 2f32.powf(turn * if s == 0 { 1.4 } else { 1.1 });
                let a = (1.0 - TAU * hz * 0.5 / RATE as f32) / (1.0 + TAU * hz * 0.5 / RATE as f32);
                let mut x = f[s] + back[s] * 0.35 * k;
                for z in &mut z {
                    let y = -a * x + z[s];
                    z[s] = still(x + a * y);
                    x = y;
                }
                back[s] = x;
                f[s] = (f[s] + x * k) / (1.0 + 0.4 * k);
            }
            i += 1;
        }
    })
}

/// A filter that opens when it is played hard. `strong`: how loud the sound is where it plays.
fn wah(k: f32, strong: f32) -> Unit {
    let loud = strong.max(1e-6) * 1.6;
    let (mut env, mut low, mut band) = (0f32, [0f32; 2], [0f32; 2]);
    Box::new(move |frames| {
        for f in frames {
            let a = f[0].abs().max(f[1].abs()) / loud;
            env += (a - env) * if a > env { 0.004 } else { 0.0003 };
            let g = 2.0 * (std::f32::consts::PI * (350.0 + 1900.0 * env.min(1.0)) / RATE as f32).sin();
            for s in 0..2 {
                low[s] = still(low[s] + g * band[s]);
                let high = f[s] - low[s] - 0.35 * band[s];
                band[s] = still(band[s] + g * high);
                f[s] = f[s] * (1.0 - k * 0.8) + band[s] * k;
            }
        }
    })
}

fn dirt(frames: &mut [Frame], k: f32) {
    let g = (1.0 + 7.0 * k * k) / strong(frames).max(1e-6) * 0.35;
    let (dark, thin) = (pole(5500.0), pole(120.0));
    let (mut z, mut low) = ([0f32; 2], [0f32; 2]);
    for f in frames.iter_mut() {
        for s in 0..2 {
            // The lowest part stays clean, or a bass loses its ground.
            low[s] = still(low[s] + (f[s] - low[s]) * thin);
            let hot = ((f[s] - low[s] * 0.7) * g + 0.15).tanh() - 0.149;
            z[s] = still(z[s] + (hot / g * (1.0 + k) - z[s]) * dark);
            f[s] = f[s] * (1.0 - k * 0.7) + z[s] * k;
        }
    }
}

fn tape(k: f32, strong: f32, mut i: usize) -> Unit {
    let mut l = Line::new(0.02);
    let g = 0.5 / strong.max(1e-6) * (0.5 + k);
    let dark = pole(14_000.0 - 9000.0 * k);
    let (mut z, r) = ([0f32; 2], RATE as f32);
    Box::new(move |frames| {
        for f in frames {
            l.push(*f);
            let t = i as f32 / r;
            // It turns a little unevenly, slowly and quickly.
            let sway = 0.004 + k * (0.0011 * (TAU * (0.6 * t).fract()).sin() + 0.00012 * (TAU * (6.3 * t).fract()).sin());
            for s in 0..2 {
                let x = (l.back(sway * r, s) * g).tanh() / g;
                z[s] = still(z[s] + (x - z[s]) * dark);
                f[s] = z[s];
            }
            i += 1;
        }
    })
}

/// `back`: how much of each repeat comes again. `cross`: from one side to the other.
pub(crate) fn repeats(gap: f32, back: f32, wet: f32, dull: f32, cross: bool) -> Unit {
    let gap = gap.clamp(0.05, 1.2) * RATE as f32;
    let mut l = Line::new(1.25);
    let (dark, thin) = (pole(dull), pole(180.0));
    let (mut z, mut low) = ([0f32; 2], [0f32; 2]);
    Box::new(move |frames| {
        for f in frames {
            let b = [l.back(gap, 0), l.back(gap, 1)];
            for s in 0..2 {
                z[s] = still(z[s] + (b[s] - z[s]) * dark);
                low[s] = still(low[s] + (z[s] - low[s]) * thin);
            }
            let b = [z[0] - low[0], z[1] - low[1]];
            // From one side to the other, and duller each time.
            l.push(if cross { [f[0] * 0.9 + b[1] * back + f[1] * 0.1, f[1] * 0.4 + b[0] * back] } else { [f[0] + b[0] * back, f[1] + b[1] * back] });
            *f = [f[0] + b[0] * wet, f[1] + b[1] * wet];
        }
    })
}

/// The sound of a room and nothing else: eight walls that pass it on to each other.
pub(crate) struct Space {
    walls: [Vec<f32>; 8],
    at: [usize; 8],
    keep: [f32; 8],
    damp: f32,
    z: [f32; 8],
    early: [(Vec<f32>, usize); 4],
    wait: Wait,
    thin: f32,
    low: [f32; 2],
}

impl Space {
    /// `seconds` is how long it takes to die away.
    pub(crate) fn new(seconds: f32, size: f32, dark: f32) -> Space {
        const WALLS: [f32; 8] = [0.0297, 0.0371, 0.0411, 0.0437, 0.0533, 0.0617, 0.0683, 0.0797];
        let long = WALLS.map(|w| ((w * size) * RATE as f32) as usize | 1);
        Space {
            walls: long.map(|n| vec![0f32; n]),
            at: [0; 8],
            keep: long.map(|n| 10f32.powf(-3.0 * n as f32 / RATE as f32 / seconds)),
            damp: pole(dark),
            z: [0.0; 8],
            // Two scatterers for each side, so a click doesn't come back as clicks.
            early: [211, 337, 241, 379].map(|n| (vec![0f32; ((n as f32) * size.max(0.6)) as usize + 1], 0)),
            wait: Wait::new((0.012 * size * RATE as f32) as usize),
            thin: pole(160.0),
            low: [0.0; 2],
        }
    }

    pub(crate) fn small() -> Space {
        Space::new(0.55, 0.55, 5500.0)
    }

    pub(crate) fn big() -> Space {
        Space::new(2.1, 1.25, 4200.0)
    }

    pub(crate) fn step(&mut self, f: Frame) -> Frame {
        let f = self.wait.step(f);
        let mut x = [0f32; 2];
        for s in 0..2 {
            // No rumble in the room.
            self.low[s] = still(self.low[s] + (f[s] - self.low[s]) * self.thin);
            x[s] = f[s] - self.low[s];
            for (line, p) in &mut self.early[s * 2..s * 2 + 2] {
                let old = line[*p];
                let y = old - 0.6 * x[s];
                line[*p] = still(x[s] + 0.6 * y);
                *p = (*p + 1) % line.len();
                x[s] = y;
            }
        }
        let mut v: [f32; 8] = std::array::from_fn(|k| self.walls[k][self.at[k]]);
        let out = [v[0] - v[2] + v[4] - v[6], v[1] - v[3] + v[5] - v[7]].map(|s| s * 0.35);
        for ((v, z), keep) in v.iter_mut().zip(&mut self.z).zip(&self.keep) {
            *z = still(*z + (*v * keep - *z) * self.damp);
            *v = *z;
        }
        // Every wall hears all the others.
        for step in [1, 2, 4] {
            for k in 0..8 {
                if k & step == 0 {
                    (v[k], v[k + step]) = (v[k] + v[k + step], v[k] - v[k + step]);
                }
            }
        }
        for k in 0..8 {
            self.walls[k][self.at[k]] = v[k] * 0.353_553_4 + x[k % 2];
            self.at[k] = (self.at[k] + 1) % self.walls[k].len();
        }
        out
    }

    /// So much of the room added to the sound itself.
    pub(crate) fn unit(mut self, g: f32) -> Unit {
        Box::new(move |frames| {
            for f in frames {
                let w = self.step(*f);
                *f = [f[0] + w[0] * g, f[1] + w[1] * g];
            }
        })
    }

    fn all(mut self, dry: &[Frame]) -> Vec<Frame> {
        dry.iter().map(|f| self.step(*f)).collect()
    }
}

/// The room alone, for a whole sound. `seconds` is how long it takes to die away.
pub fn space(dry: &[Frame], seconds: f32, size: f32, dark: f32) -> Vec<Frame> {
    Space::new(seconds, size, dark).all(dry)
}

/// A small room or a big one, as long as `space` wants it.
pub fn small(dry: &[Frame]) -> Vec<Frame> {
    Space::small().all(dry)
}

pub fn big(dry: &[Frame]) -> Vec<Frame> {
    Space::big().all(dry)
}

/// How much of the room is heard of somebody who stands this far back, beside themselves.
pub fn wet_at(z: f32) -> f32 {
    0.03 * 2f32.powf(z.clamp(0.0, 10.0) * 0.5)
}

/// Where somebody stands, for a sound that goes by.
pub(crate) struct Spot {
    wait: Wait,
    room: Space,
    l: Line,
    dark: f32,
    dull: [f32; 2],
}

impl Spot {
    /// `back`: about how far back they stand, all in all.
    pub(crate) fn new(back: f32, hall: bool) -> Spot {
        Spot {
            // Near the microphone there is a moment before the room answers.
            wait: Wait::new(((26.0 - 2.4 * back).max(2.0) * 0.001 * RATE as f32) as usize),
            room: if hall { Space::big() } else { Space::small() },
            l: Line::new(0.04),
            dark: pole(3000.0),
            dull: [0.0; 2],
        }
    }

    pub(crate) fn step(&mut self, f: Frame, z: f32, wet: f32) -> Frame {
        // The floor, the ceiling and two walls.
        const WALLS: [(f32, usize, f32); 4] = [(0.0061, 0, 0.5), (0.0093, 1, 0.45), (0.0148, 1, -0.35), (0.0197, 0, -0.3)];
        let room = self.room.step(self.wait.step(f.map(|v| v * wet)));
        self.l.push(f);
        let k = z / 10.0;
        let mut y = [0f32; 2];
        for s in 0..2 {
            self.dull[s] = still(self.dull[s] + (f[s] - self.dull[s]) * self.dark);
            // Two sides that stand far away look like one.
            y[s] = f[s] + (self.dull[s] - f[s]) * k * 0.55;
        }
        let (m, d) = ((y[0] + y[1]) * 0.5, (y[0] - y[1]) * 0.5 * (1.0 - 0.6 * k));
        y = [m + d, m - d];
        for (late, s, g) in WALLS {
            y[s] += self.l.back(late * RATE as f32, 1 - s) * g * k * 0.7;
        }
        [y[0] + room[0], y[1] + room[1]]
    }
}

/// Put a player on the stage: 0 has their mouth at the microphone, 10 stands against the back wall.
/// `z` is where they are, for every `every` frames. All stand in the same room, which is what makes
/// it a place: whoever is far away has less treble, softer edges, the walls close behind them and more
/// of the room than of themselves. `wet` says how much of it, by how far back they are.
pub fn stage(frames: &mut [Frame], z: &[f32], every: usize, hall: bool, wet: impl Fn(f32) -> f32) {
    let mut spot = Spot::new(z.iter().sum::<f32>() / z.len().max(1) as f32, hall);
    for (i, f) in frames.iter_mut().enumerate() {
        let (k, part) = (i / every, (i % every) as f32 / every as f32);
        let a = z.get(k).or(z.last()).copied().unwrap_or(0.0);
        let far = a + (z.get(k + 1).copied().unwrap_or(a) - a) * part;
        *f = spot.step(*f, far, wet(far));
    }
}

/// Make the sides more, or less, different. From one that has no sides, a second take is made.
pub fn sides(frames: &mut [Frame], by: f32) {
    frames.iter_mut().for_each(|f| {
        let (m, s) = ((f[0] + f[1]) * 0.5, (f[0] - f[1]) * 0.5 * by);
        *f = [m + s, m - s];
    });
}

/// Those effects that can be played through as the sound goes by. `strong` is how loud it is where it
/// plays, `i` how many frames have gone by.
pub(crate) fn unit(e: Effect, k: f32, gap: f32, strong: f32, mut i: usize) -> Option<Unit> {
    Some(match e {
        Effect::Squeeze | Effect::Dirt | Effect::Amp => return None,
        Effect::Wah => wah(k, strong),
        Effect::Chorus => drift(0.012, 0.0045, 0.55, 0.0, 0.25 + 0.5 * k, i),
        Effect::Flanger => drift(0.0008, 0.0045, 0.22, 0.3 + 0.4 * k, 0.4 + 0.5 * k, i),
        Effect::Phaser => phaser(0.4 + 0.6 * k, 0.35, i),
        Effect::Tremolo => tremble(k * 0.45, 5.2, i),
        Effect::Tape => tape(k, strong, i),
        Effect::Crush => {
            let (hold, deep) = (1 + (k * 11.0) as usize, strong.max(1e-6) * 0.02 * 2f32.powf(k * 4.0));
            let mut now = [0f32; 2];
            i = 0;
            Box::new(move |frames| {
                for f in frames {
                    if i.is_multiple_of(hold) {
                        now = f.map(|x| (x / deep).round() * deep);
                    }
                    *f = std::array::from_fn(|s| f[s] + (now[s] - f[s]) * (0.3 + 0.7 * k));
                    i += 1;
                }
            })
        }
        Effect::Radio => {
            let (lo, hi) = (pole(200.0 + 350.0 * k), pole(9000.0 - 6200.0 * k));
            let mut z = [[0f32; 2]; 4];
            Box::new(move |frames| {
                for f in frames {
                    for s in 0..2 {
                        for (n, z) in z.iter_mut().enumerate() {
                            z[s] = still(z[s] + (f[s] - z[s]) * if n < 2 { lo } else { hi });
                            f[s] = if n < 2 { f[s] - z[s] } else { z[s] };
                        }
                    }
                }
            })
        }
        Effect::Wide => {
            let mut l = Line::new(0.03);
            Box::new(move |frames| {
                for f in frames {
                    l.push(*f);
                    let sway = (0.013 + 0.002 * (TAU * (0.3 * i as f32 / RATE as f32).fract()).sin()) * RATE as f32;
                    let late = (l.back(sway, 0) + l.back(sway, 1)) * 0.5 * k * 0.6;
                    *f = [f[0] + late, f[1] - late];
                    i += 1;
                }
            })
        }
        Effect::Echo => repeats(gap, 0.2 + 0.35 * k, 0.12 + 0.38 * k, 3200.0, true),
        Effect::Room => Space::small().unit(0.55 * k),
        Effect::Hall => Space::big().unit(0.5 * k),
    })
}

/// Louder and softer, in time.
pub(crate) fn tremble(deep: f32, hz: f32, mut i: usize) -> Unit {
    Box::new(move |frames| {
        for f in frames {
            let g = 1.0 - deep * (1.0 + (TAU * (hz * i as f32 / RATE as f32).fract()).sin());
            *f = [f[0] * g, f[1] * g];
            i += 1;
        }
    })
}

/// Send a track through its effects. `gap` is the time of an echo, in seconds.
pub fn run(frames: &mut [Frame], rack: &Rack, gap: f32) {
    for (e, _) in EFFECTS {
        let Some(k) = rack.iter().find(|r| r.0 == e).map(|r| r.1 / 5.0).filter(|k| *k > 0.0) else { continue };
        match e {
            Effect::Squeeze => {
                let g = squeeze(frames, k * 5.0);
                ride(frames, &g, STEP);
            }
            Effect::Dirt => dirt(frames, k),
            Effect::Amp => {
                frames.iter_mut().for_each(|f| *f = [(f[0] + f[1]) * 0.5; 2]);
                crate::pedals::run(frames, &crate::pedals::usual(k * 5.0, false, false), gap);
            }
            e => {
                let loud = strong(frames);
                if let Some(mut u) = unit(e, k, gap, loud, 0) {
                    u(frames);
                }
            }
        }
    }
}

/// The same for a loop: what rings at its end goes on at its start.
pub fn run_loop(frames: &mut [Frame], rack: &Rack, gap: f32) {
    let mut twice = [&*frames, &*frames].concat();
    run(&mut twice, rack, gap);
    let n = frames.len();
    frames.copy_from_slice(&twice[n..]);
}

/// Loud and soft moments: how far the peaks stand out, and how much is how far below, in dB.
pub fn shape(frames: &[Frame]) -> [f32; 7] {
    let of = |v: f32| (20.0 * (v / strong(frames).max(1e-9)).max(1e-9).log10()).max(-32.0);
    let mut tops: Vec<f32> = frames.chunks(48).map(|c| c.iter().map(|f| f[0].abs().max(f[1].abs())).fold(0.0, f32::max)).collect();
    let mut all: Vec<f32> = curve(frames, RATE as usize / 100).into_iter().map(f32::sqrt).collect();
    if all.is_empty() {
        return [0.0; 7];
    }
    tops.sort_by(f32::total_cmp);
    all.sort_by(f32::total_cmp);
    let at = |v: &[f32], p: usize| of(v[(v.len() * p / 1000).min(v.len() - 1)]);
    [at(&tops, 995), at(&all, 980), at(&all, 900), at(&all, 750), at(&all, 600), at(&all, 450), at(&all, 300)]
}

pub fn unlike(a: &[f32; 7], b: &[f32; 7]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b).abs()).sum::<f32>() / 7.0
}

/// How different the sides are, in dB against the middle.
pub fn width(frames: &[Frame]) -> f32 {
    let (m, s) = frames.iter().fold((1e-9f64, 1e-12f64), |(m, s), f| (m + f64::from(f[0] + f[1]).powi(2), s + f64::from(f[0] - f[1]).powi(2)));
    (10.0 * (s / m).log10()) as f32
}

/// How loud each tenth of a second is, squared.
pub fn curve(frames: &[Frame], step: usize) -> Vec<f32> {
    frames.chunks(step).map(|c| c.iter().map(|f| (f[0] * f[0] + f[1] * f[1]) * 0.5).sum::<f32>() / c.len() as f32).collect()
}

/// How much of a room is needed so that the new track dies away like the old one. Looks only at the
/// moments just after something stopped in the new one. None if there are too few of them.
pub fn wet(was: &[Frame], dry: &[Frame], room: &[Frame]) -> Option<f32> {
    const PART: usize = RATE as usize / 50;
    let (was, dry, room) = (curve(was, PART), curve(dry, PART), curve(room, PART));
    let mean = |v: &[f32]| {
        let top = v.iter().copied().fold(0f32, f32::max);
        let on: Vec<f32> = v.iter().copied().filter(|x| *x > top * 0.003).collect();
        on.iter().sum::<f32>() / on.len().max(1) as f32
    };
    let (old, new) = (mean(&was).max(1e-12), mean(&dry).max(1e-12));
    let mut all = Vec::new();
    for i in 25..dry.len().min(was.len()).min(room.len()) {
        let before = dry[i - 25..i - 4].iter().copied().fold(0f32, f32::max);
        // Quiet for four looks, and loud not long before.
        if before > new * 0.3 && dry[i - 4..=i].iter().all(|d| *d < new * 0.002) && room[i] > new * 1e-6 {
            all.push(((was[i] / old).min(0.2) / (room[i] / new)).sqrt());
        }
    }
    if all.len() < 25 {
        return None;
    }
    all.sort_by(f32::total_cmp);
    Some(all[all.len() / 2])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(seconds: f32, until: f32) -> Vec<Frame> {
        (0..(seconds * RATE as f32) as usize)
            .map(|i| {
                let t = i as f32 / RATE as f32;
                let e = if t < until { (t / 0.005).min(1.0) } else { 0.0 };
                [(TAU * (220.0 * t).fract()).sin() * 0.4 * e; 2]
            })
            .collect()
    }

    fn part(f: &[Frame], a: f32, b: f32) -> f32 {
        let x = &f[(a * RATE as f32) as usize..(b * RATE as f32) as usize];
        (x.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>() / x.len() as f32 / 2.0).sqrt()
    }

    #[test]
    fn whoever_stands_further_back_sounds_further_back() {
        let mut near = tone(1.5, 0.5);
        let mut back = near.clone();
        stage(&mut near, &[1.0], 4800, true, wet_at);
        stage(&mut back, &[9.0], 4800, true, wet_at);
        let tail = |f: &[Frame]| part(f, 0.7, 1.2) / part(f, 0.1, 0.4);
        assert!(tail(&back) > tail(&near) * 3.0, "{} {}", tail(&near), tail(&back));
        // Walking away while playing.
        let mut walks = tone(3.0, 2.9);
        stage(&mut walks, &[0.0, 10.0], RATE as usize * 3, false, wet_at);
        assert!(walks.iter().flatten().all(|v| v.is_finite()));
    }

    #[test]
    fn every_effect_is_heard_and_none_runs_away() {
        let mut dry = tone(3.0, 1.0);
        dry[9600..14_400].iter_mut().for_each(|f| *f = f.map(|x| x * 2.4));
        for (e, name) in EFFECTS {
            for much in [1.0, 5.0] {
                let mut f = dry.clone();
                run(&mut f, &vec![(e, much)], 0.3);
                assert!(f.iter().flatten().all(|x| x.is_finite() && x.abs() < 3.0), "{name} {much}");
                let off = f.iter().zip(&dry).map(|(a, b)| (a[0] - b[0]).abs()).fold(0f32, f32::max);
                assert!(off > 0.003, "{name} {much} does nothing");
                assert!(part(&f, 2.9, 3.0) < 0.08, "{name} {much} never ends: {}", part(&f, 2.9, 3.0));
            }
            let mut f = dry.clone();
            run(&mut f, &vec![(e, 0.0)], 0.3);
            assert_eq!(f, dry, "{name} at nothing");
        }
    }

    #[test]
    fn a_hall_rings_longer_than_a_room_and_both_have_sides() {
        let dry = tone(3.0, 0.5);
        let (s, b) = (small(&dry), big(&dry));
        assert!(part(&b, 1.4, 1.5) > 8.0 * part(&s, 1.4, 1.5));
        assert!(part(&b, 0.6, 0.7) > 0.01 && part(&s, 0.55, 0.6) > 0.01);
        assert!(width(&b) > -12.0 && width(&dry) < -60.0);
    }

    #[test]
    fn a_compressor_brings_the_loud_and_the_soft_together() {
        let mut f = tone(2.0, 2.0);
        f.iter_mut().enumerate().filter(|(i, _)| i / 4800 % 5 == 0).for_each(|(_, f)| *f = f.map(|x| x * 2.4));
        let was = shape(&f)[0];
        run(&mut f, &vec![(Effect::Squeeze, 5.0)], 0.3);
        assert!(shape(&f)[0] < was - 1.5, "{was} {}", shape(&f)[0]);
    }

    #[test]
    fn the_room_of_a_song_is_measured() {
        let mut dry = vec![[0f32; 2]; RATE as usize * 6];
        for k in 0..6 {
            dry[k * 48_000..k * 48_000 + 14_400].copy_from_slice(&tone(0.3, 0.3));
        }
        let room = small(&dry);
        for much in [0.1, 0.4] {
            let mut song = dry.clone();
            song.iter_mut().zip(&room).for_each(|(f, w)| *f = [f[0] + w[0] * much, f[1] + w[1] * much]);
            let is = wet(&song, &dry, &room).unwrap();
            assert!((is / much - 1.0).abs() < 0.25, "{much}: {is}");
        }
    }

    #[test]
    fn effects_are_written_as_words() {
        assert_eq!(text(&read("hall 2, Echo 4").unwrap()), "ECHO 4, HALL 2");
        assert!(read("banana").unwrap_err().to_string().contains("CHORUS"));
        assert!(SETS.iter().all(|s| read(s.1).is_ok()));
        assert_eq!(known("dry").unwrap(), Some(vec![]));
        assert_eq!(next("", true), "DRY");
        assert_eq!(next("DRY", false), "");
        let mut r = usual(Some(Hand::Guitar), true, 5.0, "METAL");
        told(&["echo".into(), "dry".into()], &mut r);
        assert!(r.iter().all(|r| r.0 != Effect::Echo));
    }
}
