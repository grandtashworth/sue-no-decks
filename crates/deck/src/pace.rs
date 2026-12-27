//! How fast a deck or a pattern plays. The sound is made again from what it was at its own speed,
//! so turning back and forth never wears it out.

use crate::app::{App, Event};
use crate::sound::Player;
use decks_core::audio::Clip;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const SLOWEST: f32 = 0.25;
pub const FASTEST: f32 = 4.0;
/// The number of the pattern on TAKE APART. 0 and 1 are the decks.
pub const PATTERN: usize = 2;
/// A dial still turning isn't waited for.
const REST: Duration = Duration::from_millis(180);

pub struct Pace {
    pub speed: f32,
    pub tape: bool,
    /// The same sound at its own speed, when it isn't at that now.
    own: Option<Arc<Clip>>,
    /// How the sound on the deck was made.
    made: (f32, bool),
    since: Option<Instant>,
    busy: bool,
}

impl Default for Pace {
    fn default() -> Self {
        Pace { speed: 1.0, tape: false, own: None, made: (1.0, false), since: None, busy: false }
    }
}

impl Pace {
    fn waits(&self) -> bool {
        self.speed != self.made.0 || self.speed != 1.0 && self.tape != self.made.1
    }

    pub fn is_own(&self) -> bool {
        self.own.is_none()
    }

    /// At its own speed, with what the tape key says.
    pub fn at_rest(tape: bool) -> Pace {
        Pace { tape, ..Pace::default() }
    }

    pub fn of(own: Arc<Clip>, how: (f32, bool)) -> Pace {
        Pace { speed: how.0, tape: how.1, own: Some(own), made: how, since: None, busy: false }
    }

    pub fn making(&self) -> bool {
        self.waits()
    }
}

/// Where a speed is on the dial, 0 to 1, with its own speed in the middle.
pub fn turn(speed: f32) -> f32 {
    speed.log2() / 4.0 + 0.5
}

pub fn at_turn(t: f32) -> f32 {
    ((t.clamp(0.0, 1.0) - 0.5) * 4.0).exp2()
}

impl App {
    pub fn speed(&self, d: usize) -> f32 {
        match self.decks.get(d) {
            Some(k) => k.pace.speed,
            None => self.apart.speed(),
        }
    }

    /// Whole percents. It is made once the hand rests.
    pub fn set_speed(&mut self, d: usize, to: f32) {
        let to = (to.clamp(SLOWEST, FASTEST) * 100.0).round() / 100.0;
        let Some(k) = self.decks.get_mut(d) else { return self.pattern_speed(to) };
        if !k.clip.is_empty() && k.pace.speed != to {
            (k.pace.speed, k.pace.since) = (to, Some(Instant::now()));
        }
    }

    pub fn set_tape(&mut self, d: usize) {
        let Some(k) = self.decks.get_mut(d) else { return };
        (k.pace.tape, k.pace.since) = (!k.pace.tape, None);
    }

    pub fn make_speed(&mut self) {
        for d in 0..self.decks.len() {
            let k = &mut self.decks[d];
            if k.pace.busy || !k.pace.waits() || k.pace.since.is_some_and(|t| t.elapsed() < REST) {
                continue;
            }
            k.pace.busy = true;
            let from = k.pace.own.clone().unwrap_or_else(|| k.clip.clone());
            let how = (k.pace.speed, k.pace.tape);
            let post = self.post.clone();
            std::thread::spawn(move || {
                let c = if how.0 == 1.0 { Clip::default() } else { from.at_speed(how.0, how.1) };
                post(Event::Sped(d, from, how, c));
            });
        }
    }

    /// The same, for somebody who can't wait.
    pub fn speed_now(&mut self, d: usize) {
        let k = &self.decks[d];
        if k.pace.waits() {
            let from = k.pace.own.clone().unwrap_or_else(|| k.clip.clone());
            let how = (k.pace.speed, k.pace.tape);
            let c = if how.0 == 1.0 { Clip::default() } else { from.at_speed(how.0, how.1) };
            self.sped(d, &from, how, c);
        }
    }

    pub fn sped(&mut self, d: usize, from: &Arc<Clip>, how: (f32, bool), clip: Clip) {
        let k = &mut self.decks[d];
        let own = k.pace.own.clone().unwrap_or_else(|| k.clip.clone());
        // Something else has come on the deck since.
        if !Arc::ptr_eq(&own, from) {
            return;
        }
        k.pace.busy = false;
        if how != (k.pace.speed, k.pace.tape) || !k.pace.waits() {
            return;
        }
        let playing = self.player.as_ref().filter(|p| p.deck == d).map(|p| (p.at(), p.end));
        let k = &mut self.decks[d];
        let old = k.clip.frames.len().max(1) as f64;
        let was_cut = playing.is_some_and(|p| !k.selection().is_empty() && p.1 == k.selection().end);
        k.at_pace(own, how, clip);
        let by = k.clip.frames.len() as f64 / old;
        let to = |f: usize| (f as f64 * by).round() as usize;
        (k.mark, k.at) = ((to(k.mark.0), to(k.mark.1)), to(playing.map_or(k.at, |p| p.0)));
        if playing.is_some() {
            let end = if was_cut { k.selection().end } else { k.clip.frames.len() };
            let (clip, at) = (k.clip.clone(), k.at.min(end));
            self.player = None;
            match Player::start(d, &clip, at, end) {
                Ok(p) => self.player = Some(p),
                Err(f) => self.fault(f),
            }
        }
        self.edited();
    }
}

#[test]
fn the_dial_has_its_own_speed_in_the_middle() {
    for (speed, t) in [(SLOWEST, 0.0), (0.5, 0.25), (1.0, 0.5), (FASTEST, 1.0)] {
        assert_eq!((turn(speed), at_turn(t)), (t, speed));
    }
}
