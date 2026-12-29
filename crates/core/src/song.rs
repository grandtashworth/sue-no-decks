//! A song put together from pads: blocks on lanes, all of them on the beat.

use crate::audio::{Clip, RATE};
use crate::band::{Band, Luck};
use crate::fx::Effect;
use crate::kit::{KIT, frames};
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
    /// In beats. A block longer than its sound plays it again.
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
    /// What the parts of the song are called, and the beat each begins on.
    pub parts: Vec<(usize, String)>,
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
            rigs: vec![],
        }
    }
}

pub type Sounds = HashMap<usize, Arc<Clip>>;

impl Song {
    /// Name, home lane and length of whatever is on a pad.
    pub fn pad(&self, slot: usize) -> Option<(&str, usize, usize)> {
        match KIT.get(slot) {
            Some(k) => Some(*k),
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
        self.blocks.clear();
        self.parts.clear();
        let own: Vec<(usize, usize)> = self.pads.iter().map(|p| (p.slot, p.beats)).collect();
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
        let mut at = 0;
        for (part, (name, bars, plays)) in plan.into_iter().enumerate() {
            let beats = bars * 4;
            self.parts.push((at, name.into()));
            for p in plays {
                let mut lay = |pad, lane, at, beats| {
                    self.put(Block { pad, lane, at, beats });
                };
                match *p {
                    "beat" => lay(beat, 0, at, beats),
                    "beat2" => lay(if pick(3) == 0 { other } else { beat }, 0, at, beats),
                    "hats" => lay(2, 0, at, beats),
                    "hats2" => lay(2, 5, at + beats / 2, beats / 2),
                    "fill" => lay(3, 0, at + beats - 4, 4),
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
                    "lead" if own.is_empty() && (part != 2 || pick(2) == 0) => lay(7, 3, at, beats),
                    _ => {}
                }
            }
            at += beats;
        }
        self.blocks.sort_by_key(|b| (b.lane, b.at));
    }

    /// Whether the eight sounds of the kit would be the same.
    pub fn sounds_like(&self, o: &Song) -> bool {
        (&self.music, self.weird, self.seed, self.mine, self.own, &self.mood, &self.style, &self.effects)
            == (&o.music, o.weird, o.seed, o.mine, o.own, &o.mood, &o.style, &o.effects)
    }

    fn band(&self) -> Option<Band> {
        let r = recipe::named(&self.music)?;
        Some(
            Band::new(r, self.weird.min(3), mood::named(&self.mood), self.seed, &Shelf::read(&shelf::folder(), self.from()), real::font(self.mine))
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
        let made = |i: usize| {
            let h = same.filter(|h| without(h.0, i) == without(self, i))?;
            h.1.get(&(DRY + i)).or(h.1.get(&i)).cloned()
        };
        // Looked through again each time, so a pack that was just put there is found.
        let band = if (0..KIT.len()).any(|i| made(i).is_none()) { self.band() } else { None };
        let play = |i: usize| band.as_ref().map_or_else(|| kit::make(i, self.bpm), |b| b.make_without(i, self.bpm, &without(self, i)));
        let mut out: Sounds = (0..KIT.len()).map(|i| (i, made(i).unwrap_or_else(|| Arc::new(play(i))))).collect();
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
        for i in 0..SLOTS {
            let r = self.rig(Song::player(i));
            let Some(dry) = out.get(&i).filter(|_| !r.is_idle()).cloned() else { continue };
            // Only what changed goes through its pedals again.
            let done = have.filter(|h| h.0.rig(Song::player(i)) == r).and_then(|h| Some((h.1.get(&(DRY + i))?, h.1.get(&i)?)));
            let wet = match done.filter(|d| Arc::ptr_eq(d.0, &dry)) {
                Some(d) => d.1.clone(),
                None => {
                    let fits = i < KIT.len() || self.pads.iter().any(|p| p.slot == i && p.fits);
                    Arc::new(r.run(&dry, 0.75 * 60.0 / self.bpm, fits))
                }
            };
            out.insert(DRY + i, dry);
            out.insert(i, wet);
        }
        (out, faults)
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
        all
    }

    /// One player without their pedals and place, and everybody else as they are. Together they are the
    /// song, once the first one has gone through the pedals.
    pub fn apart(&self, sounds: &Sounds, player: usize) -> [Clip; 2] {
        let theirs = |pad: usize| Song::player(pad) == player;
        [self.play(|p| sounds.get(&(DRY + p)).or(sounds.get(&p)).filter(|_| theirs(p))), self.play(|p| sounds.get(&p).filter(|_| !theirs(p)))]
    }

    fn play<'a>(&self, sound: impl Fn(usize) -> Option<&'a Arc<Clip>>) -> Clip {
        let place = |beat: usize| frames(beat as f32, self.bpm);
        let mut out = vec![[0f32; 2]; place(self.end())];
        // Short enough not to be heard, long enough not to click.
        let soft = RATE as usize / 250;
        for b in self.blocks.iter().filter(|b| !self.quiet.contains(&b.lane)) {
            let Some(s) = sound(b.pad).filter(|s| !s.is_empty()) else { continue };
            let Some((_, _, beats)) = self.pad(b.pad) else { continue };
            for t in (0..b.beats).step_by(beats.max(1)) {
                let (from, to) = (place(b.at + t), place((b.at + t + beats).min(b.end())));
                let n = (to - from).min(s.frames.len());
                let whole = n == s.frames.len();
                let go_on = whole && b.pad < KIT.len();
                for (i, (o, f)) in out[from..from + n].iter_mut().zip(&s.frames).enumerate() {
                    let first = if go_on && t > 0 { 1.0 } else { (i as f32 / soft as f32).min(1.0) };
                    let last = if go_on && b.at + t + beats < b.end() { 1.0 } else { ((n - i) as f32 / soft as f32).min(1.0) };
                    let g = 0.7 * first * last;
                    *o = [o[0] + f[0] * g, o[1] + f[1] * g];
                }
            }
        }
        Clip { frames: out }
    }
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
        assert_eq!(mix.frames.len(), frames(s.end() as f32, s.bpm));
        assert!(mix.peaks(s.end() / 4).iter().all(|p| *p > 0.05 && *p <= 0.98), "{:?}", mix.peaks(s.end() / 4));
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
}
