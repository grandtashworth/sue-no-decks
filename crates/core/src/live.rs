//! Pedals that can be stepped on while the sound goes through them.
//!
//! `Rig::run` sends a whole sound through a board and then turns it up or down to be as loud as it was.
//! Here the sound comes by in small pieces and nobody knows yet what follows. So each box is turned to
//! about the right loudness at once, by what just went through it, and then slowly to exactly the
//! right one, as soon as `Levels` has been worked out beside it. A box that is changed starts with the
//! last moments of the sound already in it, or its echoes would be gone.

use crate::audio::{Frame, RATE};
use crate::fx::Unit;
use crate::pedals::{self, Board, LINE, Pedal, Rig, Sort};

/// From the old sound to the new one, short enough to be at once and long enough not to click.
const FADE: usize = RATE as usize / 80;
/// How much of what went by is kept, and how much of it a box needs before it sounds as it should.
const KEPT: usize = RATE as usize * 3 / 2;
const SHORT: usize = RATE as usize * 3 / 10;

/// How loud the boxes of a board have to be for this sound.
#[derive(Clone, Debug)]
pub struct Levels {
    board: Board,
    own: f32,
    gains: Vec<f32>,
}

impl Levels {
    /// `sound`: all of it, or enough to stand for the rest.
    pub fn of(sound: Vec<Frame>, rig: &Rig, gap: f32) -> Levels {
        let board = board(rig);
        let (own, gains) = pedals::gains(sound, &board, gap);
        Levels { board, own, gains }
    }
}

fn board(rig: &Rig) -> Board {
    pedals::read(&rig.board).and_then(Result::ok).unwrap_or_default()
}

/// Pieces from all over a sound, about this many seconds together. Short ones are taken whole.
pub fn some(sound: &[Frame], seconds: f32) -> Vec<Frame> {
    let (part, want) = (RATE as usize / 2, (seconds * RATE as f32) as usize);
    let n = (want / part).max(1);
    if sound.len() <= n * part {
        return sound.to_vec();
    }
    (0..n).flat_map(|i| &sound[(sound.len() - part) * i / (n - 1).max(1)..][..part]).copied().collect()
}

#[derive(Clone, Debug, PartialEq)]
enum What {
    Pedal(Pedal),
    Back(f32),
    Side(f32),
    /// Taken off. It is only still here until its sound is gone.
    Gone,
}

struct Slot {
    what: What,
    unit: Unit,
    gain: f32,
    /// Where the gain is on its way to.
    to: f32,
    /// What was here before, how loud, and how many frames of it are left.
    was: Option<(Unit, f32, usize)>,
    heard: Kept,
}

/// The last moments of a sound.
#[derive(Clone, Default)]
struct Kept(Vec<Frame>);

impl Kept {
    fn push(&mut self, x: &[Frame]) {
        if self.0.len() + x.len() > KEPT * 2 {
            let from = self.0.len().saturating_sub(KEPT);
            self.0.drain(..from);
        }
        self.0.extend_from_slice(x);
    }
    fn last(&self, n: usize) -> &[Frame] {
        &self.0[self.0.len().saturating_sub(n)..]
    }
}

/// A board that a sound goes through as it plays.
pub struct Live {
    slots: Vec<Slot>,
    /// What came out of the last box.
    out: Kept,
    gap: f32,
    /// How loud the sound is by itself, and where that is on its way to.
    own: f32,
    to: f32,
    /// Frames that have gone by.
    count: usize,
    noise: u32,
    room: Vec<Frame>,
}

impl Live {
    /// `own`: how loud the sound is where it plays, see `Levels`.
    pub fn new(first: &Levels, rig: &Rig, gap: f32) -> Live {
        let own = first.own.max(1e-5);
        let mut l = Live { slots: vec![], out: Kept::default(), gap, own, to: own, count: 0, noise: 1, room: vec![] };
        l.set(rig, gap);
        l.slots.iter_mut().for_each(|s| s.was = None);
        l.level(first);
        l.slots.iter_mut().for_each(|s| s.gain = s.to);
        l
    }

    /// Nothing is on its way from one sound to another, so it can be changed.
    pub fn settled(&self) -> bool {
        self.slots.iter().all(|s| s.was.is_none())
    }

    /// Change the board. What isn't different plays on untouched.
    pub fn set(&mut self, rig: &Rig, gap: f32) {
        // Dropped at once if somebody couldn't wait.
        self.slots.retain(|s| s.what != What::Gone);
        let again = std::mem::replace(&mut self.gap, gap) != gap;
        let mut want: Vec<What> = board(rig).into_iter().map(What::Pedal).collect();
        want.extend(rig.back.map(What::Back));
        want.extend((rig.side != 0.0).then_some(What::Side(rig.side)));
        let have: Vec<&What> = self.slots.iter().map(|s| &s.what).collect();
        let alike = |(a, b): &(&What, &&What)| a == *b && !(again && timed(a));
        let first = want.iter().zip(&have).take_while(alike).count();
        let most = want.len().min(have.len()) - first;
        let last = want.iter().rev().zip(have.iter().rev()).take(most).take_while(alike).count();
        let (new, old) = (want.len() - first - last, have.len() - first - last);
        for (i, what) in want.into_iter().enumerate().skip(first).take(new) {
            if i - first >= old {
                let heard = self.slots.get(i).map_or(&self.out, |s| &s.heard).clone();
                self.slots.insert(i, Slot { what: What::Gone, unit: Box::new(|_| {}), gain: 1.0, to: 1.0, was: None, heard });
            }
            self.put(i, what);
        }
        for i in first + new..first + new.max(old) {
            self.put(i, What::Gone);
        }
    }

    /// Another box in the place of this one.
    fn put(&mut self, i: usize, what: What) {
        let long = match &what {
            What::Pedal(p) if !matches!(p.model.sort, Sort::Space | Sort::Motion) => SHORT,
            _ => KEPT,
        };
        let mut warm = self.slots[i].heard.last(long).to_vec();
        let start = self.count - warm.len().min(self.count);
        let mut unit: Unit = match &what {
            What::Pedal(p) if p.on => pedals::unit(p, self.gap, LINE, start),
            What::Back(z) => pedals::place(*z),
            What::Side(s) => {
                let s = *s;
                Box::new(move |x| pedals::aside(x, s))
            }
            _ => Box::new(|_| {}),
        };
        unit(&mut warm);
        // As loud as what came out here until now. In a silence there is nothing to go by.
        let mut gain = 1.0;
        if let What::Pedal(p) = &what
            && p.on
            && p.model.sort != Sort::Space
        {
            let before = pedals::loud(self.slots.get(i + 1).map_or(&self.out, |s| &s.heard).last(SHORT));
            let now = pedals::loud(&warm[warm.len() - warm.len().min(SHORT)..]);
            if before > LINE * 0.03 && now > 1e-6 {
                gain = (before / now).clamp(0.001, 30.0);
            }
        }
        let s = &mut self.slots[i];
        let old = std::mem::replace(&mut s.unit, unit);
        s.was = Some((old, s.gain, FADE));
        (s.what, s.gain, s.to) = (what, gain, gain);
    }

    /// The right loudness for each box, if this is still the same board.
    pub fn level(&mut self, l: &Levels) {
        self.to = l.own.max(1e-5);
        let boxes = || self.slots.iter().filter_map(|s| if let What::Pedal(p) = &s.what { Some(p) } else { None });
        if !boxes().eq(&l.board) {
            return;
        }
        let mut g = l.gains.iter();
        for s in self.slots.iter_mut().filter(|s| matches!(s.what, What::Pedal(_))) {
            s.to = g.next().copied().unwrap_or(1.0);
        }
    }

    /// The next piece. It comes out the same length.
    pub fn run(&mut self, x: &mut [Frame]) {
        let n = x.len();
        // A quarter of a second to the right loudness.
        let near = 1.0 - (-(n as f32) / (0.08 * RATE as f32)).exp();
        let was = self.own;
        self.own += (self.to - was) * near;
        let own = |i: usize| was + (self.own - was) * (i + 1) as f32 / n as f32;
        x.iter_mut().enumerate().for_each(|(i, f)| *f = f.map(|v| v * LINE / own(i)));
        pedals::hiss(x, &mut self.noise);
        for s in &mut self.slots {
            s.heard.push(x);
            if let Some((unit, gain, left)) = &mut s.was {
                self.room.clear();
                self.room.extend_from_slice(x);
                unit(&mut self.room);
                pedals::level(&mut self.room, *gain);
                (s.unit)(x);
                for (i, (f, o)) in x.iter_mut().zip(&self.room).enumerate() {
                    let t = left.saturating_sub(i) as f32 / FADE as f32;
                    *f = std::array::from_fn(|k| f[k] * s.gain * (1.0 - t) + o[k] * t);
                }
                *left = left.saturating_sub(n);
                if *left == 0 {
                    s.was = None;
                }
            } else {
                (s.unit)(x);
                let by = if (s.to - s.gain).abs() < s.to * 1e-4 { s.to - s.gain } else { (s.to - s.gain) * near };
                for (i, f) in x.iter_mut().enumerate() {
                    let g = s.gain + by * (i + 1) as f32 / n as f32;
                    *f = [f[0] * g, f[1] * g];
                }
                s.gain += by;
            }
        }
        self.slots.retain(|s| s.was.is_some() || s.what != What::Gone);
        self.out.push(x);
        self.count += n;
        x.iter_mut().enumerate().for_each(|(i, f)| *f = f.map(|v| v * own(i) / LINE));
    }
}

/// Whether the time between echoes makes a difference to this one.
fn timed(w: &What) -> bool {
    matches!(w, What::Pedal(p) if p.model.sort == Sort::Space)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::Clip;
    use std::f32::consts::TAU;

    fn rig(board: &str) -> Rig {
        Rig { board: board.into(), ..Rig::default() }
    }

    /// Plucked notes, a little different on both sides.
    fn song(seconds: usize) -> Vec<Frame> {
        (0..seconds * RATE as usize)
            .map(|i| {
                let (t, n) = ((i % 24_000) as f32 / RATE as f32, i / 24_000);
                let hz = [82.4, 98.0, 110.0, 146.8][n % 4];
                let v: f32 = (1..9).map(|h| (TAU * hz * h as f32 * t).sin() / h as f32 * (-t * (2.0 + h as f32)).exp()).sum();
                [v * 0.12 * (t / 0.002).min(1.0), v * 0.10 * (t / 0.002).min(1.0)]
            })
            .collect()
    }

    fn play(l: &mut Live, x: &mut [Frame]) {
        x.chunks_mut(256).for_each(|c| l.run(c));
    }

    /// How far apart two sounds are, in dB beside the first.
    fn off(a: &[Frame], b: &[Frame]) -> f32 {
        let (mut d, mut all) = (0f32, 1e-12f32);
        for (a, b) in a.iter().flatten().zip(b.iter().flatten()) {
            d += (a - b).powi(2);
            all += a * a;
        }
        10.0 * (d / all + 1e-12).log10()
    }

    /// The loudest jump from one frame to the next.
    fn jump(x: &[Frame]) -> f32 {
        x.windows(2).map(|w| (w[1][0] - w[0][0]).abs()).fold(0.0, f32::max)
    }

    #[test]
    fn a_whole_song_at_once_sounds_the_same_as_live() {
        let x = song(4);
        for (name, b) in pedals::BOARDS {
            let r = Rig { back: Some(6.0), side: 2.0, ..rig(b) };
            let whole = r.run(&Clip { frames: x.clone() }, 0.4, false).frames;
            let mut l = Live::new(&Levels::of(x.clone(), &r, 0.4), &r, 0.4);
            let mut y = x.clone();
            play(&mut l, &mut y);
            // Each amplifier and distortion comes out 15 frames later.
            let d = (0..=60).step_by(15).map(|late| off(&whole[..whole.len() - 60], &y[late..])).fold(0.0, f32::min);
            assert!(d < -20.0, "{name}: {d} dB");
        }
    }

    #[test]
    fn stepping_on_a_pedal_is_heard_at_once_and_doesnt_click() {
        let x = song(4);
        let half = 2 * RATE as usize + 3000;
        for m in pedals::MODELS {
            // Turned up, because sliders in the middle do nothing.
            let r = rig(&format!("{}{}", m.name, " 8".repeat(m.dials.len())));
            let mut l = Live::new(&Levels::of(x.clone(), &rig(""), 0.4), &rig(""), 0.4);
            let mut y = x.clone();
            play(&mut l, &mut y[..half]);
            assert!(off(&x[..half], &y[..half]) < -80.0, "nothing on the board changes nothing");
            l.set(&r, 0.4);
            let from = half + FADE + 256;
            play(&mut l, &mut y[half..]);
            let after = off(&x[from..from + 9600], &y[from..from + 9600]);
            // A gate only does something where it is quiet.
            assert!(after > -45.0 || m.name == "SHUT UP", "{} isn't heard: {after} dB", m.name);
            assert!(y.iter().flatten().all(|v| v.abs() < 1.5), "{} is too loud", m.name);
            // The join is no rougher than the sound itself is afterwards.
            let (join, rest) = (jump(&y[half - 10..from]), jump(&y[from..]).max(jump(&x)));
            println!("{} join {join:.4} rest {rest:.4} heard {after:.0}", m.name);
            assert!(join <= rest * 1.05, "{} clicks: {join} {rest}", m.name);
            // And off again: exactly as it was.
            l.set(&rig(""), 0.4);
            let mut z = x[..24_000].to_vec();
            play(&mut l, &mut z);
            assert!(off(&x[4800..24_000], &z[4800..]) < -80.0, "{} is still heard", m.name);
        }
    }

    #[test]
    fn an_echo_goes_on_while_another_dial_is_turned_or_its_own() {
        let mut x = song(1);
        x.resize(3 * RATE as usize, [0.0; 2]);
        let (a, at) = ("THE LONG HUG 3 3 > DELAY REPAY 5 8 9", RATE as usize + 9600);
        for b in ["THE LONG HUG 4 3 > DELAY REPAY 5 8 9", "THE LONG HUG 3 3 > DELAY REPAY 5 8 8", "THE LONG HUG 3 3 > VERMIN 5 5 > DELAY REPAY 5 8 9"]
        {
            let l = Levels::of(x.clone(), &rig(a), 0.4);
            let (mut one, mut two) = (Live::new(&l, &rig(a), 0.4), Live::new(&l, &rig(a), 0.4));
            let (mut y, mut z) = (x.clone(), x.clone());
            play(&mut one, &mut y);
            play(&mut two, &mut z[..at]);
            two.set(&rig(b), 0.4);
            play(&mut two, &mut z[at..]);
            let (p, q) = (pedals::loud(&y[at + 9600..]), pedals::loud(&z[at + 9600..]));
            assert!(p > 0.001 && (q / p).log10().abs() < 0.2, "{b}: {p} {q}");
        }
    }

    #[test]
    fn boxes_are_added_moved_and_taken_off_in_the_middle() {
        let x = song(1);
        let mut l = Live::new(&Levels::of(x.clone(), &rig(""), 0.4), &rig(""), 0.4);
        for b in [
            "VERMIN 5 5",
            "VERMIN 5 5 > SPROING 5",
            "SPROING 5 > VERMIN 5 5",
            "SPROING 5 > (VERMIN 5 5)",
            "SHUT UP 3 > SPROING 5 > MARTIAL LAW 5 5 5 5",
            "SPROING 2",
            "",
        ] {
            l.set(&Rig { back: (b.len() > 12).then_some(5.0), ..rig(b) }, 0.4);
            let mut y = x[..9600].to_vec();
            play(&mut l, &mut y);
            assert!(l.settled() && y.iter().flatten().all(|v| v.abs() < 1.0));
            let now: Board = l.slots.iter().filter_map(|s| if let What::Pedal(p) = &s.what { Some(p.clone()) } else { None }).collect();
            assert_eq!(pedals::text(&now), b);
        }
        assert!(l.slots.is_empty());
    }
}
