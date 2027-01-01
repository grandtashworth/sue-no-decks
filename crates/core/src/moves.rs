//! What a mixer does to a track besides loud and soft: how it comes in, what happens to it all along, and
//! how it leaves. Everything goes by the beat of the song. A move is told apart by its name, so what was
//! written down stays right when more of them come.

use crate::audio::{Frame, RATE};
use crate::{fx, noise};
use serde::{Deserialize, Serialize};
use std::f32::consts::{FRAC_PI_2, TAU};

const R: f32 = RATE as f32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum When {
    Intro,
    All,
    Outro,
}

pub const WHENS: [(When, &str); 3] = [(When::Intro, "HOW IT COMES IN"), (When::All, "ALL ALONG"), (When::Outro, "HOW IT LEAVES")];

pub struct Move {
    pub when: When,
    pub name: &'static str,
    pub about: &'static str,
    /// What it is in `fx`, if it is only that.
    rack: &'static str,
}

const fn m(when: When, name: &'static str, rack: &'static str, about: &'static str) -> Move {
    Move { when, name, about, rack }
}

use When::{All, Intro, Outro};

pub static MOVES: &[Move] = &[
    m(Intro, "FADE IN", "", "From nothing to all of it."),
    m(Intro, "FILTER OPENS", "", "Dull at first, as from behind a wall, and then the wall goes away."),
    m(Intro, "THIN AT FIRST", "", "No bass until the moment it really begins."),
    m(Intro, "FROM A RADIO", "", "Small and far on an old radio, and then it is in the room."),
    m(Intro, "SUCKED IN", "", "Its own beginning comes first backwards, out of a big hall."),
    m(Intro, "TAPE STARTS", "", "The machine is switched on, and is up to speed exactly on the beat."),
    m(Intro, "CHOPPED IN", "", "In small pieces that grow together."),
    m(Intro, "OUT OF THE HALL", "", "Only its echo in a cathedral, and it walks towards you."),
    m(Intro, "RISER", "", "A sound that climbs under it until it can't any more."),
    m(Intro, "LAST BEAT SILENT", "", "Everything stops for one beat before it begins. Works on all of them."),
    m(All, "PUMP", "", "Ducks on every beat and comes back, as in a club."),
    m(All, "CHOP", "", "Cut into eighths."),
    m(All, "SIDE TO SIDE", "", "Walks from one ear to the other and back, in four beats."),
    m(All, "SLOW FILTER", "", "Opens and closes over eight bars."),
    m(All, "UNDER WATER", "", "Dull and wobbling, three metres down."),
    m(All, "ECHO", "ECHO 3", "Comes back on the beat."),
    m(All, "ROOM", "ROOM 3", "In a room."),
    m(All, "HALL", "HALL 3", "In a big hall."),
    m(All, "SQUEEZE", "SQUEEZE 4", "Loud and soft closer together: steady, and up front."),
    m(All, "DIRT", "DIRT 3", "Rough at the edges."),
    m(All, "AMP", "AMP 3", "Through a guitar amplifier."),
    m(All, "LO-FI", "CRUSH 1, TAPE 3, RADIO 2", "An old tape somebody found."),
    m(All, "RADIO", "RADIO 4", "Small and narrow."),
    m(All, "PHASER", "PHASER 3", "Slow swirls."),
    m(All, "FLANGER", "FLANGER 3", "A jet flies through it."),
    m(All, "CHORUS", "CHORUS 3", "As if there were more of them."),
    m(All, "WIDE", "WIDE 4", "Further out to both sides."),
    m(Outro, "FADE OUT", "", "From all of it to nothing."),
    m(Outro, "FILTER CLOSES", "", "It gets duller and goes behind the wall."),
    m(Outro, "BASS GOES", "", "Thinner and thinner."),
    m(Outro, "INTO A RADIO", "", "It ends up small and far on an old radio."),
    m(Outro, "TAPE STOPS", "", "The machine is switched off."),
    m(Outro, "ECHO AWAY", "", "It is let go, and its echoes carry on by themselves."),
    m(Outro, "INTO THE HALL", "", "It walks away from you, until only the cathedral is left."),
    m(Outro, "STUTTER", "", "The last beat but few, again and again, faster and faster."),
    m(Outro, "SPIN BACK", "", "A hand pulls the record back."),
    m(Outro, "CRUMBLES", "", "Falls into digital pieces."),
];

/// The moves of a track.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Moves {
    pub on: Vec<String>,
    /// How many bars it takes to come in, and to leave.
    pub bars: [usize; 2],
}

impl Default for Moves {
    fn default() -> Moves {
        Moves { on: vec![], bars: [4, 4] }
    }
}

impl Moves {
    pub fn is_empty(&self) -> bool {
        self.on.is_empty()
    }

    pub fn has(&self, name: &str) -> bool {
        self.on.iter().any(|n| n == name)
    }

    pub fn any(&self, when: When) -> bool {
        MOVES.iter().any(|m| m.when == when && self.has(m.name))
    }

    /// How long after its end it can still be heard, in seconds.
    pub fn tail(&self) -> f32 {
        if ["ECHO AWAY", "INTO THE HALL", "ECHO", "HALL", "ROOM"].iter().any(|n| self.has(n)) { 5.0 } else { 0.0 }
    }

    /// Do all of it. `span` is where the track is heard, `gap` a beat in seconds, and `first` where one falls.
    pub fn run(&self, f: &mut [Frame], span: (usize, usize), gap: f32, first: f32) {
        let gap = gap.clamp(0.15, 3.0);
        let (a, z) = (span.0.min(f.len()), span.1.min(f.len()));
        if z <= a || self.on.is_empty() {
            return;
        }
        let bar = gap * 4.0 * R;
        // A short one doesn't come in and leave at the same time.
        let long = |i: usize| ((self.bars[i] as f32 * bar) as usize).clamp(RATE as usize / 5, ((z - a) / 2).max(RATE as usize / 5)).min(z - a);
        let beat = |i: usize| ((i as f32 / R - first) / gap).rem_euclid(32.0);
        for m in MOVES.iter().filter(|m| self.has(m.name)) {
            match m.when {
                When::All if m.rack.is_empty() => along(m.name, f, gap, &beat),
                When::All => {
                    let was = fx::strong(f);
                    fx::run(f, &fx::read(m.rack).unwrap_or_default(), gap * 0.75);
                    // Changed, and as loud as before.
                    let g = (was / fx::strong(f).max(1e-6)).clamp(0.2, 4.0);
                    f.iter_mut().for_each(|x| *x = x.map(|v| v * g));
                }
                When::Intro => arrive(m.name, f, a, a + long(0), gap),
                When::Outro => leave(m.name, f, z - long(1), z, gap),
            }
        }
    }
}

/// A filter whose pitch can move while it runs: what is below, and what is above.
#[derive(Default, Clone, Copy)]
struct Slope {
    low: Frame,
    band: Frame,
}

impl Slope {
    #[allow(clippy::needless_range_loop)]
    fn run(&mut self, x: Frame, hz: f32) -> (Frame, Frame) {
        let g = (std::f32::consts::PI * (hz / R).min(0.45)).tan();
        let k = 1.2;
        let a = 1.0 / (1.0 + g * (g + k));
        let mut out = ([0.0; 2], [0.0; 2]);
        for s in 0..2 {
            let high = (x[s] - (g + k) * self.band[s] - self.low[s]) * a;
            let band = self.band[s] + g * high;
            let low = self.low[s] + g * band;
            let still = |v: f32| if v.abs() < 1e-15 { 0.0 } else { v };
            self.band[s] = still(band + g * high);
            self.low[s] = still(low + g * band);
            (out.0[s], out.1[s]) = (low, high);
        }
        out
    }
}

fn mix(a: Frame, b: Frame, t: f32) -> Frame {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// From `lo` to `hi`, as an ear hears it.
fn glide(lo: f32, hi: f32, t: f32) -> f32 {
    lo * (hi / lo).powf(t.clamp(0.0, 1.0))
}

/// The sound at a place between two frames.
fn at(f: &[Frame], x: f32) -> Frame {
    let i = x.max(0.0) as usize;
    let get = |i: usize| f.get(i).copied().unwrap_or_default();
    mix(get(i), get(i + 1), x.max(0.0).fract())
}

/// The same on an old radio.
fn radio(f: &[Frame]) -> Vec<Frame> {
    let mut w = f.to_vec();
    fx::run(&mut w, &fx::read("CRUSH 1, RADIO 5").unwrap_or_default(), 0.3);
    let g = (fx::strong(f) / fx::strong(&w).max(1e-6)).min(4.0) * 0.6;
    w.iter_mut().for_each(|x| *x = x.map(|v| v * g));
    w
}

fn along(name: &str, f: &mut [Frame], gap: f32, beat: &dyn Fn(usize) -> f32) {
    let mut slope = Slope::default();
    let mut low = 0f32;
    if name == "UNDER WATER" {
        fx::run(f, &fx::read("CHORUS 4").unwrap_or_default(), 0.3);
    }
    for (i, x) in f.iter_mut().enumerate() {
        let b = beat(i);
        match name {
            "PUMP" => {
                let g = 1.0 - 0.8 * (-(b.fract() * gap) / (gap * 0.28)).exp();
                // Not faster than an ear can take it.
                low += (g - low) * 0.012;
                *x = x.map(|v| v * low);
            }
            "CHOP" => {
                low += (f32::from(u8::from((b * 2.0).fract() < 0.55)) - low) * 0.012;
                *x = x.map(|v| v * low);
            }
            "SIDE TO SIDE" => {
                let s = (TAU * b / 4.0).sin() * 0.85;
                let mid = (x[0] + x[1]) * 0.5;
                let near = mix(*x, [mid, mid], s.abs() * 0.7);
                *x = [near[0] * ((1.0 - s) * FRAC_PI_2 * 0.5).sin() * 1.41, near[1] * ((1.0 + s) * FRAC_PI_2 * 0.5).sin() * 1.41];
            }
            "SLOW FILTER" => *x = slope.run(*x, glide(260.0, 15_000.0, 0.5 - 0.5 * (TAU * b / 32.0).cos())).0,
            _ => *x = slope.run(*x, 520.0 + 160.0 * (TAU * b / 6.0).sin()).0.map(|v| v * 1.4),
        }
    }
}

fn arrive(name: &str, f: &mut [Frame], a: usize, b: usize, gap: f32) {
    let n = b - a;
    let p = |i: usize| i as f32 / n as f32;
    let was = f[a..b].to_vec();
    let edge = ((gap * R) as usize).min(n / 3).max(1);
    // How much of it is as it was, close to the moment where it has to be all.
    let near = |i: usize| ((i + edge) as f32 - n as f32).max(0.0) / edge as f32;
    let mut slope = Slope::default();
    let z = &mut f[a..b];
    match name {
        "FADE IN" => z.iter_mut().enumerate().for_each(|(i, x)| *x = x.map(|v| v * (p(i) * FRAC_PI_2).sin().powi(2))),
        "FILTER OPENS" => z.iter_mut().enumerate().for_each(|(i, x)| *x = mix(slope.run(*x, glide(170.0, 16_000.0, p(i))).0, *x, near(i))),
        "THIN AT FIRST" => {
            z.iter_mut().enumerate().for_each(|(i, x)| *x = mix(slope.run(*x, glide(900.0, 180.0, p(i))).1, *x, near(i).powi(8)));
        }
        "FROM A RADIO" => z.iter_mut().zip(radio(&was)).enumerate().for_each(|(i, (x, w))| *x = mix(w, *x, near(i))),
        "SUCKED IN" => {
            let m = n.min((gap * 8.0 * R) as usize);
            let mut own = f[b..(b + m / 2).min(f.len())].to_vec();
            if own.is_empty() {
                own = was;
            }
            own.resize(m, [0.0; 2]);
            let hall = fx::big(&own);
            for (i, x) in f[a..b].iter_mut().enumerate() {
                // Only what is pulled in is heard, and then it is there.
                *x = x.map(|v| v * near(i).powi(6));
                if let Some(h) = (n - 1 - i < m).then(|| hall.get(n - 1 - i)).flatten() {
                    let g = 2.2 * (1.0 - (n - i) as f32 / m as f32).powi(2);
                    *x = [x[0] + h[0] * g, x[1] + h[1] * g];
                }
            }
        }
        "TAPE STARTS" => {
            let t = n as f32;
            for (i, x) in z.iter_mut().enumerate() {
                let u = i as f32 / t;
                *x = at(&was, t * 0.5 + t * u * u * 0.5).map(|v| v * (u * 4.0).min(1.0));
            }
        }
        "CHOPPED IN" => {
            let mut g = 0f32;
            for (i, x) in z.iter_mut().enumerate() {
                let b = (i as f32 / R / gap * 4.0).fract();
                g += (f32::from(u8::from(b < 0.15 + 0.9 * p(i))) - g) * 0.02;
                *x = x.map(|v| v * g);
            }
        }
        "OUT OF THE HALL" => {
            let hall = fx::big(&was);
            for (i, (x, h)) in z.iter_mut().zip(hall).enumerate() {
                let (d, w) = (p(i).powi(2), (1.0 - p(i)).sqrt() * 1.6);
                *x = [x[0] * d + h[0] * w, x[1] * d + h[1] * w];
            }
        }
        "RISER" => {
            let (r, _) = noise::think("riser", n as f32 / R, gap, 0);
            let g = (fx::strong(&was) / fx::strong(&r.frames).max(1e-6)).clamp(0.2, 3.0) * 0.9;
            z.iter_mut().zip(&r.frames).for_each(|(x, r)| *x = [x[0] + r[0] * g, x[1] + r[1] * g]);
        }
        _ => {
            let last = n.saturating_sub((gap * R) as usize);
            for (i, x) in z.iter_mut().enumerate().skip(last) {
                *x = x.map(|v| v * (1.0 - ((i - last) as f32 / 300.0).min(1.0)).max(1.0 - ((n - i) as f32 / 60.0).min(1.0)));
            }
        }
    }
}

fn leave(name: &str, f: &mut [Frame], a: usize, b: usize, gap: f32) {
    let n = b - a;
    let p = |i: usize| (i as f32 / n as f32).min(1.0);
    let was = f[a..b].to_vec();
    let edge = ((gap * R) as usize).min(n / 3).max(1);
    let gone = |i: usize| (i as f32 / edge as f32).min(1.0);
    let mut slope = Slope::default();
    let z = &mut f[a..b];
    match name {
        "FADE OUT" => z.iter_mut().enumerate().for_each(|(i, x)| *x = x.map(|v| v * (p(i) * FRAC_PI_2).cos().powi(2))),
        "FILTER CLOSES" => z.iter_mut().enumerate().for_each(|(i, x)| *x = mix(*x, slope.run(*x, glide(16_000.0, 130.0, p(i))).0, gone(i))),
        "BASS GOES" => z.iter_mut().enumerate().for_each(|(i, x)| *x = mix(*x, slope.run(*x, glide(120.0, 1400.0, p(i))).1, gone(i))),
        "INTO A RADIO" => z.iter_mut().zip(radio(&was)).enumerate().for_each(|(i, (x, w))| *x = mix(*x, w, gone(i))),
        "TAPE STOPS" => {
            // Not longer than a machine really takes.
            let m = n.min((gap * 8.0 * R) as usize);
            let (from, t) = (n - m, m as f32);
            for (i, x) in z.iter_mut().enumerate().skip(from) {
                let u = (i - from) as f32 / t;
                *x = at(&was, from as f32 + t * (u - u * u * 0.5)).map(|v| v * ((1.0 - u) * 5.0).min(1.0));
            }
        }
        "ECHO AWAY" => {
            let late = ((gap * 0.75 * R) as usize).max(1);
            let mut line = vec![[0f32; 2]; late];
            let mut dull = [0f32; 2];
            for (i, x) in f[a..].iter_mut().enumerate() {
                let dry = if i < n { (1.0 - p(i) * 1.2).max(0.0) } else { 0.0 };
                let e = line[i % late];
                dull = mix(dull, e, 0.35);
                let put = [x[0] * dry + dull[1] * 0.86, x[1] * dry + dull[0] * 0.86];
                line[i % late] = put;
                let wet = p(i);
                *x = [x[0] * dry + e[0] * wet, x[1] * dry + e[1] * wet];
            }
        }
        "INTO THE HALL" => {
            let end = (b + RATE as usize * 5).min(f.len());
            let mut long: Vec<Frame> = was.iter().enumerate().map(|(i, x)| x.map(|v| v * (1.0 - p(i) * p(i)))).collect();
            long.resize(end - a, [0.0; 2]);
            let hall = fx::big(&long);
            for (i, (x, h)) in f[a..end].iter_mut().zip(hall).enumerate() {
                let (d, w) = ((1.0 - p(i)).powi(2), p(i).sqrt() * 1.6);
                *x = [x[0] * d + h[0] * w, x[1] * d + h[1] * w];
            }
        }
        "STUTTER" => {
            let q = (gap * R) as usize;
            let from = n.saturating_sub(q * 4);
            let (mut i, mut step) = (from, 0);
            while i < n {
                // Two of each, and each half as long as the ones before.
                let long = (q >> (step / 2).min(3)).max(200);
                for k in 0..long.min(n - i) {
                    let g = (k as f32 / 96.0).min((long - k) as f32 / 96.0).min(1.0);
                    z[i + k] = was.get(from + k).copied().unwrap_or_default().map(|v| v * g);
                }
                (i, step) = (i + long, step + 1);
            }
        }
        "SPIN BACK" => {
            let m = n.min((gap * 2.0 * R) as usize);
            let (from, t) = (n - m, m as f32);
            for (i, x) in z.iter_mut().enumerate().skip(from) {
                let u = (i - from) as f32 / t;
                // Backwards, soon much faster than it was played.
                *x = at(&was, (from as f32 - t * 2.4 * u * u).rem_euclid(n as f32)).map(|v| v * (1.0 - u).sqrt() * (u * 60.0).min(1.0));
            }
        }
        _ => {
            let mut w = was.clone();
            fx::run(&mut w, &fx::read("CRUSH 5").unwrap_or_default(), 0.3);
            for (i, (x, w)) in z.iter_mut().zip(w).enumerate() {
                *x = mix(*x, w, (p(i) * 2.0).min(1.0)).map(|v| v * (1.0 - p(i).powi(4)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Eight bars of a chord at 120 beats a minute, from the second second on.
    fn song() -> Vec<Frame> {
        let n = RATE as usize * 20;
        let one = |i: usize| {
            let t = i as f32 / R;
            let on = (2.0..18.0).contains(&t);
            let v = [110.0, 554.0, 3300.0].iter().map(|h| (TAU * h * t).sin()).sum::<f32>() * 0.12;
            [if on { v } else { 0.0 }; 2]
        };
        (0..n).map(one).collect()
    }

    fn run(name: &str) -> Vec<Frame> {
        let mut f = song();
        Moves { on: vec![name.into()], bars: [2, 2] }.run(&mut f, (RATE as usize * 2, RATE as usize * 18), 0.5, 0.0);
        f
    }

    fn loud(f: &[Frame], a: f32, b: f32) -> f32 {
        let p = &f[(a * R) as usize..(b * R) as usize];
        (p.iter().map(|x| x[0] * x[0]).sum::<f32>() / p.len() as f32).sqrt()
    }

    #[test]
    fn every_move_changes_its_own_part_and_nothing_else() {
        let dry = song();
        std::thread::scope(|s| {
            for m in MOVES {
                let dry = &dry;
                s.spawn(move || {
                    let f = run(m.name);
                    assert_eq!(f.len(), dry.len());
                    assert!(f.iter().flatten().all(|v| v.is_finite() && v.abs() < 3.0), "{}", m.name);
                    let differs = |a: f32, b: f32| (((a * R) as usize)..((b * R) as usize)).map(|i| (f[i][0] - dry[i][0]).abs()).fold(0f32, f32::max);
                    let (first, mid, last) = (differs(2.0, 6.0), differs(6.1, 13.9), differs(14.0, 18.0));
                    match m.when {
                        Intro => assert!(first > 0.05 && mid < 1e-6 && last < 1e-6, "{}: {first} {mid} {last}", m.name),
                        Outro => assert!(first < 1e-6 && mid < 1e-6 && last > 0.05, "{}: {first} {mid} {last}", m.name),
                        All => assert!(mid > 0.005, "{}: {mid}", m.name),
                    }
                });
            }
        });
        let mut names: Vec<_> = MOVES.iter().map(|m| m.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), MOVES.len());
        assert!(MOVES.iter().filter(|m| m.when == All).all(|m| m.rack.is_empty() || fx::read(m.rack).is_ok()));
    }

    #[test]
    fn they_do_what_they_say() {
        let dry = song();
        let f = run("FADE IN");
        assert!(loud(&f, 2.0, 2.5) < loud(&f, 5.0, 5.5) * 0.1);
        let f = run("TAPE STOPS");
        assert!(loud(&f, 17.9, 18.0) < loud(&f, 15.0, 15.5) * 0.3 && loud(&f, 18.1, 19.0) < 1e-4);
        let f = run("ECHO AWAY");
        assert!(loud(&f, 18.0, 19.0) > 0.005, "the echoes carry on: {}", loud(&f, 18.0, 19.0));
        let f = run("LAST BEAT SILENT");
        assert!(loud(&f, 5.52, 5.98) < 1e-3 && loud(&f, 6.01, 6.4) > 0.1);
        // Softest just after a beat, and loud before the next one.
        let f = run("PUMP");
        assert!(loud(&f, 10.01, 10.06) < loud(&f, 10.4, 10.48) * 0.6);
        // Nothing asked for is nothing changed, and a sound too short for anything is no trouble.
        let mut f = dry.clone();
        Moves::default().run(&mut f, (0, dry.len()), 0.5, 0.0);
        assert_eq!(f, dry);
        for m in MOVES {
            for n in [0, 1, 700, 20_000] {
                let mut f = vec![[0.1; 2]; n];
                Moves { on: vec![m.name.into()], bars: [8, 8] }.run(&mut f, (0, n), 0.5, 0.0);
            }
        }
    }
}
