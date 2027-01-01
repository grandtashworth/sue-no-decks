//! A song put together from pads: blocks on lanes, all of them on the beat.

use crate::audio::{Clip, RATE};
use crate::band::{Band, Luck};
use crate::fx::Effect;
use crate::kit::{KIT, frames};
use crate::meter::{self, Clock, LOUD, Meter, Part, Span, Turn};
use crate::pedals::Rig;
use crate::shelf::{self, Shelf};
use crate::{Fault, beat, files, kit, mood, real, recipe};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const LANES: [&str; 6] = ["DRUMS", "BASS", "CHORDS", "LEAD", "SONG", "EXTRA"];
/// Who plays in it: what the kit has on the first four lines, and the person's own pads.
pub const PLAYERS: [&str; 5] = ["DRUMS", "BASS", "CHORDS", "LEAD", "MY PADS"];
/// Where the sound of a pad is kept as it is before the pedals and the stage.
pub const DRY: usize = 1000;
/// The kit takes the first row.
pub const SLOTS: usize = 24;
/// Eight minutes at 128. Enough for a song, and it keeps a slip of the mouse from filling the memory.
pub const MOST: usize = 1024;

/// A sound of the person's own, on a pad.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pad {
    pub slot: usize,
    pub name: String,
    pub file: PathBuf,
    pub beats: usize,
    /// It is a whole number of beats, so it follows the speed of the song.
    pub fits: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub pad: usize,
    pub lane: usize,
    /// In counts of the time signature there, which are beats in 4/4. A block longer than its sound plays
    /// it again.
    pub at: usize,
    pub beats: usize,
}

impl Block {
    pub fn end(&self) -> usize {
        self.at + self.beats
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Song {
    pub bpm: f32,
    pub quiet: Vec<usize>,
    pub pads: Vec<Pad>,
    pub blocks: Vec<Block>,
    /// The parts of the song, in order: where each begins, its time signature, speed, loudness and touch.
    pub parts: Vec<Part>,
    /// What kind of music the kit plays. Empty is the desk's own plain one.
    pub music: String,
    /// From 0, as people play it, to 3.
    pub weird: usize,
    /// Which of the many ways to play it.
    pub seed: u32,
    /// Also the packs that nobody knows the owner of. Not for a song to publish.
    pub mine: bool,
    /// Sounds out of the person's own songs come first.
    pub own: bool,
    /// How it should feel. Empty is however the kind of music usually does.
    pub mood: String,
    /// How the notes are played. Empty is as in the kind of music.
    pub style: String,
    /// What it goes through. Empty is as in the kind of music.
    pub effects: String,
    /// What the strings are struck with, by a name from `touch::HANDS`. Empty is whatever suits.
    pub hand: String,
    /// The pedals and the place of each of the `PLAYERS`, as far as somebody chose them.
    pub rigs: Vec<Rig>,
}

impl Default for Song {
    fn default() -> Self {
        Song {
            bpm: 100.0,
            quiet: vec![],
            pads: vec![],
            blocks: vec![],
            parts: vec![],
            music: String::new(),
            weird: 0,
            seed: 1,
            mine: false,
            own: false,
            mood: String::new(),
            style: String::new(),
            effects: String::new(),
            hand: String::new(),
            rigs: vec![],
        }
    }
}

pub type Sounds = HashMap<usize, Arc<Clip>>;

impl Song {
    /// Name, home lane and length of whatever is on a pad.
    pub fn pad(&self, slot: usize) -> Option<(&str, usize, usize)> {
        match KIT.get(slot) {
            Some(k) => Some((k.0, k.1, self.long(slot, self.home()))),
            None => self.pads.iter().find(|p| p.slot == slot).map(|p| (p.name.as_str(), 4, p.beats)),
        }
    }

    pub fn rig(&self, player: usize) -> Rig {
        self.rigs.get(player).cloned().unwrap_or_default()
    }

    pub fn set_rig(&mut self, player: usize, r: Rig) {
        self.rigs.resize(self.rigs.len().max(PLAYERS.len()), Rig::default());
        self.rigs[player.min(PLAYERS.len() - 1)] = r;
        if self.rigs.iter().all(Rig::is_idle) {
            self.rigs.clear();
        }
    }

    /// Who plays what is on a pad.
    pub fn player(slot: usize) -> usize {
        KIT.get(slot).map_or(4, |k| k.1.min(3))
    }

    pub fn from(&self) -> shelf::From {
        match (self.mine, self.own) {
            (true, _) => shelf::From::All,
            (_, true) => shelf::From::Own,
            _ => shelf::From::Free,
        }
    }

    /// The time signature it begins in. A pad pressed by itself plays in that.
    pub fn home(&self) -> Meter {
        self.parts.iter().min_by_key(|p| p.at).map_or(Meter::default(), |p| p.meter)
    }

    /// How many counts there are in once through a pad, in this time signature.
    pub fn long(&self, slot: usize, m: Meter) -> usize {
        match KIT.get(slot) {
            Some(_) => recipe::named(&self.music).map_or(kit::bars(slot), |r| r.bars(slot)) * m.bar(),
            // A sound of one's own keeps its length. An eighth is half a beat of it.
            None => self.pads.iter().find(|p| p.slot == slot).map_or(1, |p| p.beats) * usize::from(m.unit) / 4,
        }
        .max(1)
    }

    /// The parts with where each ends. There is always one, and the last goes on for ever.
    pub fn spans(&self) -> Vec<Span> {
        let end = self.end();
        let mut parts = self.parts.clone();
        parts.sort_by_key(|p| p.at);
        parts.dedup_by_key(|p| p.at);
        match parts.first() {
            Some(p) if p.at == 0 => {}
            // What comes before the first one is counted as it is.
            Some(p) => parts.insert(0, Part { at: 0, name: String::new(), ..Part { meter: p.meter, ..Part::default() } }),
            None => parts.push(Part::default()),
        }
        let next: Vec<usize> = parts.iter().skip(1).map(|p| p.at).collect();
        parts
            .into_iter()
            .enumerate()
            .map(|(i, part)| Span { from: part.at, to: next.get(i).copied().unwrap_or(end.max(part.at + 1)), part })
            .collect()
    }

    pub fn clock(&self) -> Clock {
        Clock::new(&self.spans(), self.bpm)
    }

    /// The part a count is in, and its place among them.
    pub fn span(&self, at: f32) -> (usize, Span) {
        let all = self.spans();
        let i = all.iter().rposition(|s| s.from as f32 <= at + 0.01).unwrap_or(0);
        (i, all[i].clone())
    }

    /// Where every bar begins, up to a count.
    pub fn bars(&self, to: usize) -> Vec<usize> {
        let all = self.spans();
        let last = all.len() - 1;
        all.iter()
            .enumerate()
            .flat_map(|(i, s)| (s.from..if i == last { to.max(s.from) } else { s.to.min(to) }).step_by(s.part.meter.bar()))
            .collect()
    }

    /// The nearest place where a bar begins.
    pub fn near(&self, at: f32) -> usize {
        let bar = self.span(at).1.part.meter.bar();
        self.bars(at.max(0.0) as usize + 2 * bar + 1)
            .into_iter()
            .min_by(|a, b| (*a as f32 - at).abs().total_cmp(&(*b as f32 - at).abs()))
            .unwrap_or(0)
    }

    /// The parts, written down one by one, so that they can be changed.
    fn own_parts(&mut self) {
        self.parts = self.spans().into_iter().map(|s| s.part).collect();
    }

    /// Change how a part is played.
    pub fn set_part(&mut self, i: usize, f: impl FnOnce(&mut Part)) {
        self.own_parts();
        if let Some(p) = self.parts.get_mut(i) {
            let (at, meter) = (p.at, p.meter);
            f(p);
            (p.at, p.meter) = (at, meter);
        }
    }

    /// Another time signature for a part. It keeps its number of bars, and all after it moves along.
    pub fn set_meter(&mut self, i: usize, m: Meter) {
        self.own_parts();
        let spans = self.spans();
        let Some(s) = spans.get(i).filter(|s| s.part.meter != m) else { return };
        let (old, new) = (s.part.meter.bar(), m.bar());
        let (from, to) = (s.from, if i + 1 == spans.len() { MOST } else { s.to });
        let bars = (to - from).div_ceil(old);
        let by = (bars * new) as isize - (to - from) as isize;
        // A place in the part stays in its bar, as far into it as there is room.
        let place = |at: usize, most: usize| match at {
            at if at <= from => at,
            at if at >= to => (at as isize + by) as usize,
            at => from + (at - from) / old * new + ((at - from) % old).min(most),
        };
        for b in &mut self.blocks {
            let end = place(b.end(), new);
            b.at = place(b.at, new - 1);
            b.beats = end.saturating_sub(b.at).max(1);
        }
        for p in self.parts.iter_mut().filter(|p| p.at >= to) {
            p.at = (p.at as isize + by) as usize;
        }
        self.parts[i].meter = m;
        // Shorter bars can leave two blocks on one place, and longer ones can go too far.
        let all = std::mem::take(&mut self.blocks);
        all.into_iter().filter(|b| b.at < MOST).for_each(|b| _ = self.put(b));
        self.parts.retain(|p| p.at < MOST);
    }

    /// A new part from the bar nearest to a place, played as the one it was in. Its number, or none if one
    /// begins there already.
    pub fn split(&mut self, at: f32) -> Option<usize> {
        let at = self.near(at);
        self.own_parts();
        let (i, s) = self.span(at as f32);
        if s.from == at {
            return None;
        }
        let have: Vec<&str> = self.parts.iter().map(|p| p.name.as_str()).collect();
        let from = meter::NAMES.iter().position(|n| *n == s.part.name).map_or(0, |n| n + 1);
        let name = meter::NAMES.iter().cycle().skip(from).take(meter::NAMES.len()).find(|n| !have.contains(n)).copied().unwrap_or("PART");
        self.parts.insert(i + 1, Part { at, name: name.into(), speed_to: None, loud_to: None, ..s.part });
        Some(i + 1)
    }

    /// Take the border away: the part goes on as the one before it.
    pub fn join(&mut self, i: usize) {
        if i == 0 || i >= self.spans().len() {
            return;
        }
        let m = self.spans()[i - 1].part.meter;
        self.set_meter(i, m);
        self.own_parts();
        self.parts.remove(i);
    }

    /// The loudest a part gets is as loud as the song can be. The others stay below it.
    fn top(&self) -> f32 {
        let end = self.end();
        self.spans()
            .iter()
            .filter(|s| s.from < end.max(1))
            .flat_map(|s| [Some(s.part.loud), s.part.loud_to])
            .flatten()
            .map(|l| LOUD[l.min(5)].2)
            .fold(0.0, f32::max)
    }

    /// Every time a block goes through its sound: from where to where, and how it is played there. A sound
    /// begins anew where a part does.
    pub fn turns(&self, b: &Block) -> Vec<(usize, usize, Turn)> {
        let spans = self.spans();
        let (mut out, mut at) = (vec![], b.at);
        while at < b.end() {
            let i = spans.iter().rposition(|s| s.from <= at).unwrap_or(0);
            let (s, p) = (&spans[i], &spans[i].part);
            let part_end = if i + 1 == spans.len() { usize::MAX } else { s.to };
            let to = (at + self.long(b.pad, p.meter)).min(b.end()).min(part_end);
            let on = |c: usize| ((c - s.from) as f32 / (s.to - s.from) as f32).min(1.0);
            let way = |from: f32, end: f32| [at, to].map(|c| from + (end - from) * on(c));
            let db = |l: usize| LOUD[l.min(LOUD.len() - 1)].2;
            let speed = way(p.speed, p.speed_to.unwrap_or(p.speed)).map(|v| (v * self.bpm).max(20.0));
            let loud = way(db(p.loud), db(p.loud_to.unwrap_or(p.loud)));
            out.push((at, to, Turn { meter: p.meter, bpm: speed, db: loud, touch: p.touch, long: (to - at) as f32 * p.meter.count() }));
            at = to;
        }
        out
    }

    pub fn end(&self) -> usize {
        self.blocks.iter().map(Block::end).max().unwrap_or(0)
    }

    pub fn free(&self) -> Option<usize> {
        (KIT.len()..SLOTS).find(|s| self.pad(*s).is_none())
    }

    /// Lay a block down. Whatever is in its way on the lane makes room.
    pub fn put(&mut self, b: Block) -> usize {
        let b = Block { lane: b.lane.min(LANES.len() - 1), at: b.at.min(MOST - 1), beats: b.beats.clamp(1, MOST), ..b };
        let b = Block { beats: b.beats.min(MOST - b.at), ..b };
        let mut kept = Vec::with_capacity(self.blocks.len() + 2);
        for o in self.blocks.drain(..) {
            if o.lane != b.lane || o.end() <= b.at || o.at >= b.end() {
                kept.push(o);
                continue;
            }
            if o.at < b.at {
                kept.push(Block { beats: b.at - o.at, ..o });
            }
            if o.end() > b.end() {
                kept.push(Block { at: b.end(), beats: o.end() - b.end(), ..o });
            }
        }
        kept.push(b);
        self.blocks = kept;
        self.blocks.len() - 1
    }

    /// Take a pad away, with the blocks made from it.
    pub fn clear(&mut self, slot: usize) {
        self.pads.retain(|p| p.slot != slot);
        self.blocks.retain(|b| b.pad != slot);
    }

    /// A whole song from what is on the pads, to change from there. The same seed gives the same song.
    pub fn surprise(&mut self, seed: u32) {
        let mut luck = Luck::new(seed);
        let mut pick = move |n: usize| luck.next(n);
        self.seed = seed;
        // Their own songs on the pads have set the speed already.
        if let Some(r) = recipe::named(&self.music).filter(|_| self.pads.is_empty()) {
            self.bpm = f32::from(r.bpm.0) + pick(usize::from(r.bpm.2 - r.bpm.0) + 1) as f32;
            self.bpm = (self.bpm * mood::named(&self.mood).map_or(1.0, |m| m.fast)).round().clamp(56.0, 200.0);
        }
        // The time signature somebody chose stays, and so does the way they want it played.
        let was = self.spans()[0].part.clone();
        let m = was.meter;
        let bar = m.bar();
        self.blocks.clear();
        self.parts.clear();
        let own: Vec<(usize, usize)> = self.pads.iter().map(|p| (p.slot, self.long(p.slot, m))).collect();
        let (beat, other) = if pick(2) == 0 { (0, 1) } else { (1, 0) };
        let (bass, bass2) = if pick(2) == 0 { (4, 5) } else { (5, 4) };
        // Intro, build, main, break, main again, end: how many bars, and what plays.
        let short = pick(2) * 4;
        let plan: [(&str, usize, &[&str]); 6] = [
            ("INTRO", 4 + short, &["chords", "own"]),
            ("BUILD", 4, &["chords", "hats", "bass", "own"]),
            ("MAIN", 8, &["beat", "bass", "chords", "lead", "own"]),
            ("BREAK", 4, &["chords", "lead", "own", "fill"]),
            ("MAIN AGAIN", 8 + short, &["beat2", "hats2", "bass2", "chords", "lead", "own"]),
            ("END", 4, &["chords", "own"]),
        ];
        // A blues goes round and round, and nobody cuts it in the middle.
        let form = recipe::named(&self.music).map_or(0, |r| r.kin.form.len());
        let plan = if form == 0 {
            plan
        } else {
            let n = form.max(8) * if form == 4 { 2 } else { 1 };
            [
                ("INTRO", 4, &["chords", "lead", "own"][..]),
                ("FIRST TIME ROUND", n, &["beat", "bass", "chords", "own"]),
                ("SECOND TIME ROUND", n, &["beat", "bass", "chords", "lead", "own"]),
                ("DOWN LOW", n, &["hats", "bass", "lead", "own", "fill"]),
                ("LAST TIME ROUND", n, &["beat", "hats2", "bass", "chords", "lead", "own"]),
                ("END", 4, &["chords", "own"]),
            ]
        };
        let mut at = 0;
        // Machines keep their time to the end. People slow down, and begin softly.
        let hands = !matches!(recipe::family(&self.music), "" | "TECHNO" | "HOUSE" | "DRUM AND BASS" | "SYNTHWAVE" | "INDUSTRIAL" | "HIP HOP");
        for (part, (name, bars, plays)) in plan.into_iter().enumerate() {
            let beats = bars * bar;
            let (loud, loud_to) = match part {
                0 => (2, None),
                1 => (2, Some(3)),
                3 => (2, Some(3)),
                4 => (4, None),
                5 => (3, Some(1)),
                _ => (3, None),
            };
            let speed_to = (part == 5 && hands).then_some(0.8);
            self.parts.push(Part { at, name: name.into(), meter: m, loud, loud_to, speed_to, touch: was.touch, ..Part::default() });
            for p in plays {
                let mut lay = |pad, lane, at, beats| {
                    self.put(Block { pad, lane, at, beats });
                };
                match *p {
                    "beat" => lay(beat, 0, at, beats),
                    "beat2" => lay(if pick(3) == 0 { other } else { beat }, 0, at, beats),
                    "hats" => lay(2, 0, at, beats),
                    "hats2" => lay(2, 5, at + beats / 2, beats / 2),
                    "fill" => lay(3, 0, at + beats - bar, bar),
                    // The kit is in A minor, and somebody's song most likely isn't. Beside it only
                    // the drums are sure to sound right.
                    "own" if !own.is_empty() => {
                        let (a, b) = (own[pick(own.len())], own[pick(own.len())]);
                        let (mut t, mut n) = (at, 0);
                        while t < at + beats {
                            // A A A B, the way most songs answer themselves.
                            let (slot, long) = if n % 4 == 3 { b } else { a };
                            let long = long.min(at + beats - t);
                            lay(slot, 4, t, long);
                            (t, n) = (t + long, n + 1);
                        }
                    }
                    "bass" if own.is_empty() => lay(bass, 1, at, beats),
                    "bass2" if own.is_empty() => lay(bass2, 1, at, beats),
                    "chords" if own.is_empty() => lay(6, 2, at, beats),
                    "lead" if own.is_empty() && (part != 2 || form > 0 || pick(2) == 0) => lay(7, 3, at, beats),
                    _ => {}
                }
            }
            at += beats;
        }
        self.blocks.sort_by_key(|b| (b.lane, b.at));
    }

    /// Whether the eight sounds of the kit would be the same.
    pub fn sounds_like(&self, o: &Song) -> bool {
        (&self.music, self.weird, self.seed, self.mine, self.own, &self.mood, &self.style, &self.effects, &self.hand)
            == (&o.music, o.weird, o.seed, o.mine, o.own, &o.mood, &o.style, &o.effects, &o.hand)
    }

    fn band(&self) -> Option<Band> {
        // Without a kind of music the desk plays what it makes by sums. Nobody recorded that, so while only
        // real sounds are wanted, a band plays there too.
        let r = recipe::named(&self.music).or_else(|| recipe::named("POP").filter(|_| shelf::real_only() && self.music.is_empty()))?;
        Some(
            Band::new(
                r,
                self.weird.min(3),
                mood::named(&self.mood),
                self.seed,
                &Shelf::read(&shelf::folder(), self.from()),
                || real::font(self.mine),
                &self.hand,
            )
            .paced(self.bpm)
            .styled(&self.style)
            .through(&self.effects),
        )
    }

    /// Who recorded the sounds the desk plays in it.
    pub fn credits(&self) -> Vec<String> {
        if self.blocks.iter().all(|b| b.pad >= KIT.len()) {
            return vec![];
        }
        self.band().map_or(vec![], |b| b.credits.into_iter().collect())
    }

    /// Every pad's sound, at the speed of the song.
    /// `have` are sounds made before, and the song they were for.
    pub fn sounds(&self, root: &Path, have: Option<(&Song, &Sounds)>) -> (Sounds, Vec<Fault>) {
        let have = have.filter(|h| h.0.bpm == self.bpm);
        let same = have.filter(|h| h.0.sounds_like(self) || (h.0.music.is_empty() && self.music.is_empty()));
        // What a player's own pedals and place replace of what the music usually has.
        let without = |s: &Song, i: usize| {
            let r = s.rig(Song::player(i));
            [(!r.board.is_empty()).then_some([Effect::Amp, Effect::Dirt]), r.back.is_some().then_some([Effect::Room, Effect::Hall])]
                .into_iter()
                .flatten()
                .flatten()
                .collect::<Vec<_>>()
        };
        let usual = Turn::plain(self.home(), self.bpm);
        let made = |i: usize| {
            let h = same.filter(|h| h.0.home() == self.home() && without(h.0, i) == without(self, i))?;
            h.1.get(&(DRY + i)).or(h.1.get(&i)).cloned()
        };
        // Looked through again each time, so a pack that was just put there is found.
        let band = std::sync::OnceLock::new();
        let band = || band.get_or_init(|| self.band()).as_ref();
        let mut out: Sounds = (0..KIT.len()).filter_map(|i| Some((i, made(i)?))).collect();
        let need: Vec<usize> = (0..KIT.len()).filter(|i| !out.contains_key(i)).collect();
        out.extend(together(&need, |i| {
            let c = band().map_or_else(|| kit::play(*i, &usual), |b| b.turn(*i, &usual, &without(self, *i)));
            (*i, Arc::new(c))
        }));
        let mut faults = Vec::new();
        for p in &self.pads {
            if let Some(s) = have.filter(|h| h.0.pads.contains(p)).and_then(|h| h.1.get(&(DRY + p.slot)).or(h.1.get(&p.slot))) {
                out.insert(p.slot, s.clone());
                continue;
            }
            match Clip::load(&root.join(&p.file)) {
                Ok(c) => {
                    let want = frames(p.beats as f32, self.bpm);
                    out.insert(p.slot, Arc::new(if p.fits { c.stretch_to(want) } else { c }));
                }
                Err(f) => faults.push(f),
            }
        }
        faults.extend(self.make_turns(root, have, &mut out, &without, &band, None));
        // How each pad is played by itself, and every way it is played in the song.
        let all: Vec<usize> = out.keys().copied().collect();
        for (i, key) in all.into_iter().map(|k| (k & 0xFFF, k)) {
            let r = self.rig(Song::player(i));
            let Some(dry) = out.get(&key).filter(|_| !r.is_idle()).cloned() else { continue };
            // Only what changed goes through its pedals again.
            let done = have.filter(|h| h.0.rig(Song::player(i)) == r).and_then(|h| Some((h.1.get(&(DRY + key))?, h.1.get(&key)?)));
            let wet = match done.filter(|d| Arc::ptr_eq(d.0, &dry)) {
                Some(d) => d.1.clone(),
                None => {
                    let fits = key < SLOTS && (i < KIT.len() || self.pads.iter().any(|p| p.slot == i && p.fits));
                    Arc::new(r.run(&dry, 0.75 * 60.0 / self.bpm, fits))
                }
            };
            out.insert(DRY + key, dry);
            out.insert(key, wet);
        }
        (out, faults)
    }

    /// Every way the pads are played in the song. Those that were made before are taken from there.
    fn make_turns<'b>(
        &self,
        root: &Path,
        have: Option<(&Song, &Sounds)>,
        out: &mut Sounds,
        without: &(impl Fn(&Song, usize) -> Vec<Effect> + Sync),
        band: &(impl Fn() -> Option<&'b Band> + Sync),
        only: Option<(f64, f64)>,
    ) -> Vec<Fault> {
        let mut faults = vec![];
        let mut want: HashMap<usize, (usize, Turn)> = HashMap::new();
        let clock = self.clock();
        for b in self.blocks.iter().filter(|b| self.pad(b.pad).is_some()) {
            let heard = |at: usize, t: &Turn| {
                only.is_none_or(|(from, to)| {
                    let begins = clock.at(at as f32);
                    begins < to && begins + t.frame(t.long) as f64 / RATE as f64 > from
                })
            };
            want.extend(self.turns(b).into_iter().filter(|(at, _, t)| heard(*at, t)).map(|(_, _, t)| (t.key(b.pad), (b.pad, t))));
        }
        let same = have.filter(|h| h.0.sounds_like(self) && h.0.bpm == self.bpm || h.0.music.is_empty() && self.music.is_empty());
        want.retain(|key, (pad, _)| {
            let h = match pad {
                p if *p < KIT.len() => same.filter(|h| without(h.0, *p) == without(self, *p)),
                p => have.filter(|h| h.0.pads.iter().find(|x| x.slot == *p) == self.pads.iter().find(|x| x.slot == *p)),
            };
            match h.and_then(|h| h.1.get(&(DRY + key)).or(h.1.get(key))) {
                Some(c) => {
                    out.insert(*key, c.clone());
                    false
                }
                None => true,
            }
        });
        // A sound of one's own at its own speed, to fit to any other.
        let mut files: HashMap<usize, Clip> = HashMap::new();
        for p in self.pads.iter().filter(|p| want.values().any(|w| w.0 == p.slot)) {
            match Clip::load(&root.join(&p.file)) {
                Ok(c) => _ = files.insert(p.slot, c),
                Err(f) if out.contains_key(&p.slot) => faults.push(f),
                Err(_) => {}
            }
        }
        let mut todo: Vec<(usize, (usize, Turn))> = want.into_iter().collect();
        todo.sort_by_key(|t| (t.1.0, t.0));
        let made = together(&todo, |(key, (pad, t))| {
            let mut c = match self.pads.iter().find(|p| p.slot == *pad) {
                Some(p) => files.get(pad).map_or_else(Clip::default, |c| own_turn(c, p, t)),
                None => band().map_or_else(|| kit::play(*pad, t), |b| b.turn(*pad, t, &without(self, *pad))),
            };
            // What rings after the end, as far as it can be heard.
            let last = c.frames.iter().rposition(|f| f[0].abs().max(f[1].abs()) > 1e-4).map_or(0, |l| l + 1);
            c.frames.truncate(last.max(t.frame(t.long)));
            (*key, Arc::new(c))
        });
        out.extend(made);
        faults
    }

    /// Only what is heard in the first `long` seconds from a count, so that it can begin while the rest is
    /// made. Nothing if there are pedals, or if hardly anything has to be made.
    pub fn first(&self, root: &Path, have: Option<(&Song, &Sounds)>, at: f32, long: f64) -> Option<Sounds> {
        if self.blocks.is_empty() || !self.rigs.is_empty() || have.is_some_and(|h| !h.0.rigs.is_empty()) {
            return None;
        }
        let from = self.clock().at(at);
        if self.clock().at(self.end() as f32) < from + long {
            return None;
        }
        let have = have.filter(|h| h.0.bpm == self.bpm);
        let mut out =
            have.filter(|h| h.0.sounds_like(self) && h.0.pads == self.pads && h.0.home() == self.home()).map(|h| h.1.clone()).unwrap_or_default();
        let band = std::sync::OnceLock::new();
        self.make_turns(root, have, &mut out, &|_, _| vec![], &|| band.get_or_init(|| self.band()).as_ref(), Some((from, from + long)));
        Some(out)
    }

    /// Whether every way the pads are played in it is among these.
    pub fn ready(&self, sounds: &Sounds) -> bool {
        self.blocks.iter().filter(|b| self.pad(b.pad).is_some()).all(|b| self.turns(b).iter().all(|t| sounds.contains_key(&t.2.key(b.pad))))
    }

    pub fn render(&self, sounds: &Sounds) -> Clip {
        let mut c = self.play(|pad| sounds.get(&pad));
        c.frames.iter_mut().for_each(|f| *f = f.map(rounded));
        c
    }

    /// Each lane by itself, all as long as the song: its number, its sound, and whether it is silenced.
    /// Together they are the song. Lanes with nothing on them are left out.
    pub fn lanes(&self, sounds: &Sounds) -> Vec<(usize, Clip, bool)> {
        let only = |lane: usize| Song { quiet: (0..LANES.len()).filter(|l| *l != lane).collect(), ..self.clone() };
        let used = (0..LANES.len()).filter(|l| self.blocks.iter().any(|b| b.lane == *l));
        let mut all: Vec<_> = used.map(|l| (l, only(l).play(|pad| sounds.get(&pad)), self.quiet.contains(&l))).collect();
        // A file holds no more than full. One that would be more takes the others down with it.
        let top = all.iter().flat_map(|a| a.1.frames.iter().flatten()).fold(1f32, |m, v| m.max(v.abs()));
        all.iter_mut().flat_map(|a| a.1.frames.iter_mut()).for_each(|f| *f = f.map(|v| v / top));
        let long = all.iter().map(|a| a.1.frames.len()).max().unwrap_or(0);
        all.iter_mut().for_each(|a| a.1.frames.resize(long, [0.0; 2]));
        all
    }

    /// One player without their pedals and place, and everybody else as they are. Together they are the
    /// song, once the first one has gone through the pedals.
    pub fn apart(&self, sounds: &Sounds, player: usize) -> [Clip; 2] {
        let theirs = |key: usize| Song::player(key & 0xFFF) == player;
        [self.play(|p| sounds.get(&(DRY + p)).or(sounds.get(&p)).filter(|_| theirs(p))), self.play(|p| sounds.get(&p).filter(|_| !theirs(p)))]
    }

    fn play<'a>(&self, sound: impl Fn(usize) -> Option<&'a Arc<Clip>>) -> Clip {
        let clock = self.clock();
        let down = 0.7 * 10f32.powf(-self.top() / 20.0);
        let mut out = vec![[0f32; 2]; clock.frame(self.end() as f32)];
        let whole = out.len();
        // Short enough not to be heard, long enough not to click.
        let soft = RATE as usize / 250;
        for b in self.blocks.iter().filter(|b| !self.quiet.contains(&b.lane)) {
            for (at, to, turn) in self.turns(b) {
                let Some(s) = sound(turn.key(b.pad)).filter(|s| !s.is_empty()) else { continue };
                let (from, end) = (clock.frame(at as f32), clock.frame(to as f32));
                if b.pad < KIT.len() {
                    // Its last notes ring into whatever comes next, and after the end of the song.
                    let need = from + s.frames.len();
                    if out.len() < need {
                        out.resize(need, [0.0; 2]);
                    }
                    out[from..need].iter_mut().zip(&s.frames).for_each(|(o, f)| *o = [o[0] + f[0] * down, o[1] + f[1] * down]);
                    continue;
                }
                let n = (end - from).min(s.frames.len());
                for (i, (o, f)) in out[from..from + n].iter_mut().zip(&s.frames).enumerate() {
                    let g = down * (i as f32 / soft as f32).min(1.0) * ((n - i) as f32 / soft as f32).min(1.0);
                    *o = [o[0] + f[0] * g, o[1] + f[1] * g];
                }
            }
        }
        let last = out.iter().rposition(|f| f[0].abs().max(f[1].abs()) > 2e-4).map_or(0, |l| l + 1);
        out.truncate(last.max(whole));
        Clip { frames: out }
    }
}

/// A sound of the person's own where the song is at that speed and as loud as there. One that follows the
/// speed does so beat by beat.
fn own_turn(c: &Clip, p: &Pad, t: &Turn) -> Clip {
    let mut out = if !p.fits {
        c.clone()
    } else if t.bpm[0] == t.bpm[1] {
        c.stretch_to(t.frame(p.beats as f32))
    } else {
        // All of it at the speed in the middle, and then each beat a little faster or slower.
        let even = c.stretch_to(frames(p.beats as f32, (t.bpm[0] * t.bpm[1]).sqrt()));
        let one = even.frames.len() as f32 / p.beats.max(1) as f32;
        // They overlap a little, so that no joint is heard.
        let over = RATE as usize / 100;
        let mut f: Vec<[f32; 2]> = vec![];
        for b in 0..p.beats {
            let part = even.slice((b as f32 * one) as usize..(((b + 1) as f32 * one) as usize + over).min(even.frames.len()));
            let part = part.stretch_to(t.frame(b as f32 + 1.0) - t.frame(b as f32) + over).frames;
            let at = f.len().saturating_sub(over);
            for (i, v) in part.iter().enumerate() {
                let k = i as f32 / over as f32;
                match f.get_mut(at + i) {
                    Some(o) => *o = [0, 1].map(|c| o[c] * (1.0 - k) + v[c] * k),
                    None => f.push(*v),
                }
            }
        }
        f.truncate(t.frame(p.beats as f32));
        Clip { frames: f }
    };
    t.swell(&mut out.frames);
    out
}

/// Several at once, on half of the computer: the old sounds may be playing meanwhile.
fn together<T: Sync, R: Send>(all: &[T], make: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let hands = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4).min(all.len());
    std::thread::scope(|s| {
        let work = || std::iter::from_fn(|| all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))).map(&make).collect::<Vec<_>>();
        let hands: Vec<_> = (0..hands).map(|_| s.spawn(work)).collect();
        hands.into_iter().flat_map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    })
}

/// Many loud sounds add up to more than full. The top is rounded off, not chopped.
pub fn rounded(v: f32) -> f32 {
    if v.abs() < 0.7 { v } else { v.signum() * (0.7 + 0.28 * ((v.abs() - 0.7) / 0.28).tanh()) }
}

/// How many beats a sound is at this speed, and whether it is near enough to be fitted to them.
pub fn measure(clip: &Clip, bpm: f32) -> (usize, bool) {
    let long = clip.seconds() * bpm / 60.0;
    let near = [1.0f32, 2.0, 4.0, 8.0, 16.0, 32.0].into_iter().find(|b| (long / b - 1.0).abs() < 0.12);
    match near {
        Some(b) => (b as usize, true),
        None => ((long.ceil() as usize).max(1), false),
    }
}

/// Find the beat of a song and cut it into pieces of two bars. Speed, then where each begins and
/// its sound.
pub fn chop(clip: &Clip, most: usize) -> Result<(f32, Vec<(f32, Clip)>), Fault> {
    // The beat needs no fine sound, so an average of what falls in each step will do.
    let step = RATE as f32 / beat::RATE as f32;
    let mono: Vec<f32> = (0..((clip.frames.len() as f64 / f64::from(step)) as usize).saturating_sub(1))
        .map(|i| {
            let part = &clip.frames[(i as f64 * f64::from(step)) as usize..][..2];
            part.iter().map(|f| f[0] + f[1]).sum::<f32>() / 4.0
        })
        .collect();
    let beats = beat::beats(&mono);
    let edge = |b: f32| ((b.max(0.0) * RATE as f32) as usize).min(clip.frames.len());
    let mut all: Vec<(f32, Clip, f32)> = beats
        .windows(9)
        .step_by(8)
        .filter(|w| w[0] >= -0.05 && w[8] <= clip.seconds() + 0.05)
        .map(|w| {
            let c = clip.slice(edge(w[0])..edge(w[8]));
            let loud = (c.frames.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>() / c.frames.len().max(1) as f32).sqrt();
            (w[0].max(0.0), c, loud)
        })
        .collect();
    let top = all.iter().map(|a| a.2).fold(0.0, f32::max);
    all.retain(|a| a.2 > top * 0.2 && a.2 > 1e-3);
    if all.is_empty() {
        return Err(Fault::deck("No steady beat was found in that, or it is shorter than two bars. ADD A SOUND puts it on a pad as it is"));
    }
    let mut long: Vec<f32> = beats.windows(9).map(|w| w[8] - w[0]).collect();
    long.sort_by(f32::total_cmp);
    let bpm = (60.0 * 8.0 / long[long.len() / 2] * 10.0).round() / 10.0;
    // From all over the song, so the pads aren't eight times its intro.
    let n = all.len().min(most);
    let picked: Vec<usize> = (0..n).map(|i| (i * all.len() + all.len() / 2) / n).map(|i| i.min(all.len() - 1)).collect();
    Ok((bpm, picked.into_iter().map(|i| (all[i].0, all[i].1.clone())).collect()))
}

/// Keep a piece as a file of its own, and give it a pad.
pub fn keep(root: &Path, stem: &str, clip: &Clip) -> Result<PathBuf, Fault> {
    let path = files::free(&root.join("samples"), &files::safe_name(stem), ".wav");
    clip.save(&path)?;
    Ok(path.strip_prefix(root).unwrap_or(&path).to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How long somebody waits after SURPRISE ME.
    #[test]
    #[ignore = "measures the person's own library"]
    fn how_long() {
        shelf::only_real(true);
        let t = std::time::Instant::now();
        Shelf::read(&shelf::folder(), shelf::From::Free);
        println!("the shelf {:?}", t.elapsed());
        for music in ["", "CHICAGO BLUES", "BOOM BAP", "JAZZ"] {
            let mut s = Song { music: music.into(), ..Song::default() };
            s.surprise(7);
            let t = std::time::Instant::now();
            let band = s.band();
            let one = t.elapsed();
            drop(band);
            let t = std::time::Instant::now();
            let n = s.sounds(Path::new("/"), None).0.len();
            println!("{music}: the band {one:?}, all of it {:?} for {n}", t.elapsed());
        }
    }

    #[test]
    fn blocks_make_room_for_each_other() {
        let mut s = Song::default();
        s.put(Block { pad: 0, lane: 0, at: 0, beats: 16 });
        s.put(Block { pad: 3, lane: 0, at: 4, beats: 4 });
        s.put(Block { pad: 4, lane: 1, at: 4, beats: 4 });
        let mut on: Vec<_> = s.blocks.iter().filter(|b| b.lane == 0).map(|b| (b.at, b.beats, b.pad)).collect();
        on.sort_unstable();
        assert_eq!(on, [(0, 4, 0), (4, 4, 3), (8, 8, 0)]);
        assert_eq!(s.blocks.len(), 4);
        s.put(Block { pad: 0, lane: 9, at: 99_999, beats: 99_999 });
        assert!(s.end() <= MOST);
    }

    #[test]
    fn a_surprise_is_a_whole_song_and_it_can_be_heard() {
        let mut tried = std::collections::HashSet::new();
        for seed in 0..12 {
            let mut s = Song::default();
            s.surprise(seed);
            assert!((28 * 4..=44 * 4).contains(&s.end()), "{}", s.end());
            for (i, a) in s.blocks.iter().enumerate() {
                for b in &s.blocks[i + 1..] {
                    assert!(a.lane != b.lane || a.end() <= b.at || b.end() <= a.at, "{a:?} {b:?}");
                }
            }
            tried.insert(format!("{:?}", s.blocks));
        }
        assert!(tried.len() > 5, "only {} different songs", tried.len());
        let mut s = Song::default();
        s.surprise(3);
        let (sounds, faults) = s.sounds(Path::new("/"), None);
        assert!(faults.is_empty());
        let mix = s.render(&sounds);
        let long = s.clock().at(s.end() as f32);
        assert!((0.0..5.0).contains(&(f64::from(mix.seconds()) - long)), "the last notes ring");
        let mix = mix.slice(0..s.clock().frame(s.end() as f32));
        assert!(mix.peaks(s.end() / 4).iter().all(|p| *p > 0.02 && *p <= 0.98), "{:?}", mix.peaks(s.end() / 4));
        // With sounds of one's own there is no part where nothing plays either.
        let mut own = Song { pads: vec![Pad { slot: 9, name: "x".into(), file: "x".into(), beats: 8, fits: true }], ..Song::default() };
        for seed in 0..12 {
            own.surprise(seed);
            let gap = (0..own.end()).step_by(4).find(|at| !own.blocks.iter().any(|b| b.at <= *at && b.end() > *at && b.pad == 9));
            assert_eq!(gap, None, "seed {seed}");
        }
        // One player and all the others are the whole song.
        let [one, rest] = s.apart(&sounds, 1);
        let off = |(m, (a, b)): (&[f32; 2], (&[f32; 2], &[f32; 2]))| (m[0] - rounded(a[0] + b[0])).abs();
        assert!(one.peaks(1)[0] > 0.05 && rest.peaks(1)[0] > 0.05);
        assert!(mix.frames.iter().zip(one.frames.iter().zip(&rest.frames)).map(off).fold(0.0, f32::max) < 1e-5);
        // Every lane off is silence.
        s.quiet = (0..LANES.len()).collect();
        assert_eq!(s.render(&sounds).peaks(1)[0], 0.0);
    }

    /// A song with one block of a pad in each of these parts.
    fn parts(pad: usize, all: &[(usize, Part)]) -> Song {
        let mut s = Song { bpm: 120.0, ..Song::default() };
        let mut at = 0;
        for (long, p) in all {
            s.parts.push(Part { at, ..p.clone() });
            s.put(Block { pad, lane: 0, at, beats: *long });
            at += long;
        }
        s
    }

    fn strong(c: &Clip, from: f64, to: f64) -> f32 {
        let at = |t: f64| ((t * f64::from(RATE)) as usize).min(c.frames.len());
        let f = &c.frames[at(from)..at(to)];
        (f.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>() / f.len().max(1) as f32).sqrt()
    }

    #[test]
    fn a_song_changes_its_time_signature_and_every_bar_begins_where_it_should() {
        let m = |n: &str| Meter::named(n).unwrap();
        let p = |n: &str| Part { meter: m(n), ..Part::default() };
        let s = parts(0, &[(8, p("4/4")), (12, p("6/8")), (14, p("7/8")), (6, p("3/4"))]);
        assert_eq!(s.bars(40), [0, 4, 8, 14, 20, 27, 34, 37, 40][..8]);
        let c = s.clock();
        assert_eq!([8.0, 20.0, 34.0, 40.0].map(|k| (c.at(k) * 1000.0).round()), [4000.0, 7000.0, 10500.0, 13500.0]);
        let (sounds, _) = s.sounds(Path::new("/"), None);
        let mix = s.render(&sounds);
        for bar in s.bars(39) {
            let t = c.at(bar as f32);
            // The kick: low, so what comes just before is much weaker once the hats are gone.
            let mut low = [0f32; 2];
            let mut kick = |t: f64| {
                let at = (t * f64::from(RATE)) as usize;
                let mut top = 0f32;
                for f in &mix.frames[at..at + 1500] {
                    low[0] += (f[0] - low[0]) * 0.02;
                    low[1] += (low[0] - low[1]) * 0.02;
                    top = top.max(low[1].abs());
                }
                top
            };
            assert!(kick(t) > 0.1, "a kick at bar {bar}: {}", kick(t));
        }
    }

    #[test]
    fn it_gets_louder_faster_and_shorter_where_it_says_so() {
        let grows = parts(4, &[(32, Part { loud: 1, loud_to: Some(4), ..Part::default() })]);
        let (sounds, _) = grows.sounds(Path::new("/"), None);
        let mix = grows.render(&sounds);
        let bars: Vec<f32> = (0..8).map(|b| 20.0 * strong(&mix, f64::from(b) * 2.0, f64::from(b) * 2.0 + 2.0).log10()).collect();
        // Another root in every bar, so the same ones are compared.
        assert!((0..4).all(|b| (bars[b + 4] - bars[b] - 8.5).abs() < 1.5), "{bars:?}");
        let run = parts(0, &[(16, Part { speed: 1.0, speed_to: Some(1.5), ..Part::default() })]);
        assert!((run.clock().at(16.0) - 6.49).abs() < 0.02, "{}", run.clock().at(16.0));
        let (sounds, _) = run.sounds(Path::new("/"), None);
        assert!(sounds.values().any(|c| (6.4..11.0).contains(&c.seconds())));
        let short = |touch| {
            let s = parts(4, &[(16, Part { touch, ..Part::default() })]);
            let mix = s.render(&s.sounds(Path::new("/"), None).0);
            let loud = mix.frames.chunks(480).filter(|c| c.iter().any(|f| f[0].abs() > 0.03)).count();
            loud as f32 / mix.frames.chunks(480).count() as f32
        };
        let [a, b, c] = [meter::Touch::Staccato, meter::Touch::Usual, meter::Touch::Legato].map(short);
        assert!(a < 0.7 * b && b <= c + 0.01, "{a} {b} {c}");
        // The last bass note isn't chopped off at the end of the song.
        let s = parts(6, &[(16, Part::default())]);
        let mix = s.render(&s.sounds(Path::new("/"), None).0);
        assert!(mix.seconds() > 8.0);
    }

    #[test]
    fn another_time_signature_keeps_the_bars() {
        let mut s = Song::default();
        s.surprise(5);
        let before = s.clone();
        let bars = s.bars(s.end()).len();
        let two = s.parts[2].at;
        s.set_meter(1, Meter::named("7/8").unwrap());
        assert_eq!(s.bars(s.end()).len(), bars);
        assert_eq!(s.parts[2].at, s.parts[1].at + (two - before.parts[1].at) / 4 * 7);
        assert!(s.blocks.iter().filter(|b| b.at == s.parts[2].at).count() == before.blocks.iter().filter(|b| b.at == two).count());
        s.set_meter(1, Meter::default());
        assert_eq!((&s.blocks, &s.parts), (&before.blocks, &before.parts), "there and back");
        // A fill at the end of a part is still the last bar of it.
        for m in meter::METERS {
            let mut s = before.clone();
            (0..6).for_each(|i| s.set_meter(i, m));
            let fill = s.blocks.iter().find(|b| b.pad == 3).unwrap();
            assert_eq!((fill.beats, fill.end()), (m.bar(), s.parts[4].at), "{}", m.name());
        }
    }

    #[test]
    fn parts_are_made_and_taken_away() {
        let mut s = Song::default();
        s.put(Block { pad: 0, lane: 0, at: 0, beats: 64 });
        assert_eq!(s.split(17.0), Some(1));
        assert_eq!(s.split(16.0), None, "one begins there already");
        s.set_part(1, |p| (p.loud, p.speed, p.at) = (5, 1.2, 999));
        assert_eq!((s.parts.len(), s.parts[1].at, s.parts[1].loud), (2, 16, 5));
        s.set_meter(1, Meter::named("3/4").unwrap());
        assert_eq!(s.end(), 16 + 12 * 3);
        s.join(1);
        assert_eq!((s.parts.len(), s.end()), (1, 64));
        s.join(0);
        assert_eq!(s.spans().len(), 1);
    }

    #[test]
    fn a_player_has_pedals_and_a_place_of_their_own() {
        let mut s = Song::default();
        let (first, _) = s.sounds(Path::new("/"), None);
        let was = s.clone();
        s.set_rig(1, Rig { board: "VERMIN 7 4".into(), back: Some(8.0), side: -5.0 });
        let (now, _) = s.sounds(Path::new("/"), Some((&was, &first)));
        assert!(Arc::ptr_eq(&now[&0], &first[&0]), "the drums are as they were");
        assert_eq!(now[&4].frames.len(), first[&4].frames.len());
        let side = |c: &Clip, s: usize| c.frames.iter().map(|f| f[s] * f[s]).sum::<f32>();
        assert!(side(&now[&4], 0) > side(&now[&4], 1) * 20.0, "the bass stands on the left");
        let (again, _) = s.sounds(Path::new("/"), Some((&s, &now)));
        assert!(Arc::ptr_eq(&again[&4], &now[&4]), "what is there isn't made again");
        let old = s.clone();
        s.set_rig(1, Rig::default());
        assert!(s.rigs.is_empty());
        let (back, _) = s.sounds(Path::new("/"), Some((&old, &again)));
        assert_eq!(back[&4].frames, first[&4].frames, "and off again");
        // Pedals reach what is played in the song too.
        let mut song = Song { rigs: vec![], ..Song::default() };
        song.put(Block { pad: 4, lane: 1, at: 0, beats: 16 });
        song.set_rig(1, Rig { board: String::new(), back: None, side: -5.0 });
        let mix = song.render(&song.sounds(Path::new("/"), None).0);
        assert!(side(&mix, 0) > side(&mix, 1) * 5.0);
    }

    #[test]
    fn a_song_is_chopped_on_the_beat() {
        // The kit's own beat, with half a second of nothing before it.
        let bar = kit::make(0, 110.0);
        let mut c = Clip { frames: vec![[0.0; 2]; RATE as usize / 2] };
        (0..3).for_each(|_| c.frames.extend(&bar.frames));
        let (bpm, all) = chop(&c, 8).unwrap();
        assert!((bpm - 110.0).abs() < 1.0, "{bpm}");
        assert!((3..=8).contains(&all.len()), "{}", all.len());
        for (at, piece) in &all {
            let beat = (at - 0.5) * 110.0 / 60.0;
            assert!((beat - beat.round()).abs() < 0.1, "a piece begins {beat} beats in");
            assert_eq!(measure(piece, bpm), (8, true));
        }
        assert!(chop(&Clip { frames: vec![[0.0; 2]; RATE as usize * 8] }, 8).is_err(), "silence has no beat");
        assert!(chop(&Clip::default(), 8).is_err());
    }

    #[test]
    fn a_sound_is_fitted_to_the_beat_without_changing_its_pitch() {
        let tone = Clip { frames: (0..RATE * 2).map(|i| [(i as f32 * 440.0 * std::f32::consts::TAU / RATE as f32).sin() * 0.5; 2]).collect() };
        for want in [80_000, 110_000] {
            let c = tone.stretch_to(want);
            assert_eq!(c.frames.len(), want);
            let mid = &c.frames[want / 4..want * 3 / 4];
            let ups = mid.windows(2).filter(|w| w[0][0] < 0.0 && w[1][0] >= 0.0).count();
            let hz = ups as f32 * RATE as f32 / mid.len() as f32;
            assert!((hz - 440.0).abs() < 6.0, "{hz}");
        }
    }

    #[test]
    fn the_beginning_is_ready_first_and_is_the_same_song() {
        let mut s = Song::default();
        s.surprise(7);
        s.set_meter(1, Meter { counts: 3, unit: 4 });
        let first = s.first(Path::new(""), None, 0.0, 15.0).unwrap();
        let (all, _) = s.sounds(Path::new(""), Some((&s, &first)));
        assert!(first.len() * 2 < all.len(), "{} of {}", first.len(), all.len());
        assert!(s.ready(&all) && !s.ready(&first));
        let (a, b, n) = (s.render(&first), s.render(&all), 14 * RATE as usize);
        assert!(b.frames[..n].iter().any(|f| f[0].abs() > 0.01));
        assert_eq!(a.frames[..n], b.frames[..n]);
        s.rigs.push(Rig::default());
        assert!(s.first(Path::new(""), None, 0.0, 15.0).is_none(), "with pedals all of it is made at once");
    }
}
