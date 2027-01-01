//! Building a song from pads: what every key and drag on that page does.

use crate::app::{App, Event, Pick};
use crate::pages::Page;
use crate::sound::Player;
use decks_core::audio::{Clip, RATE};
use decks_core::kit::KIT;
use decks_core::meter::{self, Clock, LOUD, Meter, Part};
use decks_core::mood::{self, MOODS};
use decks_core::recipe::{self, RECIPES};
use decks_core::song::{self, Block, LANES, MOST, Pad, SLOTS, Song, Sounds};
use decks_core::{Fault, Level, Origin, files, words};
use decks_core::{fx, touch};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The song in the player's own numbering, after the two decks and the Suno song. Pads follow it.
pub const SONG: usize = 3;
const PADS: usize = 4;
/// What the pads are on a keyboard.
pub const KEYS: [&str; 3] = ["12345678", "qwertyui", "asdfghjk"];
/// Points in the small graph of a sound.
const SHAPE: usize = 96;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Make {
    Play,
    Start,
    Surprise,
    /// Another kind of music, up or down the list, and how odd.
    Music(bool),
    /// Which one of that kind.
    Sort(bool),
    Weird(bool),
    Mine,
    Mood(bool),
    /// How the notes are played.
    Style(bool),
    /// What they go through.
    Effects(bool),
    Add,
    Copy,
    Remove,
    Undo,
    Slower,
    Faster,
    Again,
    ToDeck,
    /// Every lane on a track of its own.
    ToTracks,
    Save,
    /// As it is, into the player.
    Keep,
    /// The keys and dials for those who want to go into it.
    More,
    /// The part the line is in: its time signature, speed, loudness and touch, and where those are when it
    /// ends.
    Meter(bool),
    Pace(bool),
    PaceEnd(bool),
    Loud(bool),
    LoudEnd(bool),
    Touch(bool),
    Name(bool),
    NewPart,
    JoinPart,
    /// A bar of clicks before it plays.
    Count,
    /// What the strings are struck with.
    Hand(bool),
    Chop,
    Sound,
    Empty,
}

/// So many seconds of a song are made before it begins to play. The rest has that long to be ready.
const FIRST: f64 = 15.0;

#[derive(Default)]
pub struct Bench {
    pub song: Song,
    /// The mood the words for Suno had last.
    pub felt: &'static str,
    pub sounds: Sounds,
    /// Those of the beginning, while it plays and the rest is being made.
    pub first: Option<Sounds>,
    pub shapes: HashMap<usize, Vec<f32>>,
    /// The song the sounds were made for.
    pub tuned: Option<Song>,
    pub tuning: bool,
    pub chopping: bool,
    /// Play as soon as the sounds are there.
    wanted: bool,
    /// Pressed while the sounds were being made, so it is done after.
    later: Option<Make>,
    mix: Option<Arc<Clip>>,
    pub held: Option<usize>,
    pub picked: Option<usize>,
    /// The line, in counts.
    pub at: f32,
    /// The time the sound that plays keeps. The song may have changed since it was made.
    heard: Clock,
    /// The part somebody is working on. None: the one the line is in.
    part: Option<usize>,
    pub count: bool,
    /// PLAY was pressed, and it isn't only going on after a change.
    pressed: bool,
    pub finger: Option<Player>,
    /// Where a dragged block would land.
    pub ghost: Option<Block>,
    undo: Vec<Song>,
}

pub struct New {
    pub name: String,
    pub file: PathBuf,
    pub beats: usize,
    pub fits: bool,
}

impl Bench {
    /// How many beats fit on the page: all of the song, and room to go on.
    pub fn span(&self) -> usize {
        ((self.song.end() + 16).div_ceil(16) * 16).clamp(64, MOST)
    }

    /// The block under a beat, and whether that is its right-hand edge.
    pub fn block(&self, lane: usize, beat: f32, edge: f32) -> Option<(usize, bool)> {
        let i = self.song.blocks.iter().position(|b| b.lane == lane && beat >= b.at as f32 && beat < b.end() as f32)?;
        let b = self.song.blocks[i];
        Some((i, b.end() as f32 - beat < edge.min(b.beats as f32 / 3.0)))
    }

    fn loud(&self, slot: usize, from: usize) -> f32 {
        let Some(c) = self.sounds.get(&slot).filter(|c| !c.is_empty()) else { return 0.0 };
        let a = from.min(c.frames.len());
        c.frames[a..(a + RATE as usize / 25).min(c.frames.len())].iter().fold(0f32, |m, f| m.max(f[0].abs()))
    }
}

impl Bench {
    /// Pressed, and the sounds aren't there yet.
    pub fn waits(&self) -> bool {
        self.wanted
    }
}

impl App {
    /// Where the song is, in beats.
    pub fn beat(&self) -> f32 {
        match self.player.as_ref().filter(|p| p.deck == SONG) {
            Some(p) => self.bench.heard.count(p.at() as f64 / f64::from(RATE)),
            None => self.bench.at,
        }
    }

    pub fn running(&self) -> bool {
        self.player.as_ref().is_some_and(|p| p.deck == SONG)
    }

    /// How loud each block's sound is at this moment, by lane, and which pads are sounding.
    pub fn meters(&self) -> ([f32; LANES.len()], HashMap<usize, f32>) {
        let (mut lanes, mut pads) = ([0f32; LANES.len()], HashMap::new());
        let b = &self.bench;
        if self.running() {
            let now = self.beat();
            for k in b.song.blocks.iter().filter(|k| now >= k.at as f32 && now < k.end() as f32 && !b.song.quiet.contains(&k.lane)) {
                let Some((from, _, turn)) = b.song.turns(k).into_iter().rfind(|t| t.0 as f32 <= now) else { continue };
                let v = b.loud(turn.key(k.pad), b.heard.frame(now).saturating_sub(b.heard.frame(from as f32)));
                lanes[k.lane] = lanes[k.lane].max(v);
                pads.insert(k.pad, v);
            }
        }
        if let Some(p) = &b.finger {
            pads.insert(p.deck - PADS, b.loud(p.deck - PADS, p.at()));
        }
        (lanes, pads)
    }

    fn free_to_play(&mut self) -> bool {
        if self.recorder.is_some() {
            self.fault(Fault::deck("Recording. Press STOP REC first"));
        }
        self.recorder.is_none()
    }

    /// Hear a pad, over the song if it is running. The same pad again stops it.
    pub fn tap(&mut self, slot: usize) {
        if self.bench.song.pad(slot).is_none() {
            return self.make(Make::Sound);
        }
        self.bench.held = Some(slot);
        let same = self.bench.finger.take().is_some_and(|p| p.deck == PADS + slot);
        if same || !self.free_to_play() {
            return;
        }
        let Some(c) = self.bench.sounds.get(&slot).cloned() else { return self.tune() };
        match Player::start(PADS + slot, &c, 0, c.frames.len()) {
            Ok(p) => self.bench.finger = Some(p),
            Err(f) => self.fault(f),
        }
    }

    /// Get the sounds ready for the speed and the pads as they are now.
    pub fn tune(&mut self) {
        let b = &mut self.bench;
        let same =
            |t: &Song| t.bpm == b.song.bpm && t.pads == b.song.pads && t.rigs == b.song.rigs && t.home() == b.song.home() && t.sounds_like(&b.song);
        // A sound that can't be read stays missing, and isn't asked for again until something changes.
        let done = b.tuned.as_ref().is_some_and(|t| *t == b.song || same(t) && b.song.ready(&b.sounds));
        if b.tuning || done {
            return;
        }
        b.tuning = true;
        let (song, have, sounds, post) = (b.song.clone(), b.tuned.clone(), b.sounds.clone(), self.post.clone());
        let root = self.project.as_ref().map(|p| p.root.clone()).unwrap_or_default();
        let still = !self.running();
        let at = self.bench.at;
        std::thread::spawn(move || {
            let had = have.as_ref().map(|h| (h, &sounds));
            let first = still.then(|| song.first(&root, had, at, FIRST)).flatten();
            if let Some(f) = &first {
                post(Event::First(song.clone(), f.clone()));
            }
            // What was made for the beginning isn't made again.
            let had = first.as_ref().map(|f| (&song, f)).or(had);
            let (sounds, faults) = song.sounds(&root, had);
            post(Event::Sounds(song, sounds, faults));
        });
    }

    /// The beginning can be heard already. What comes later is put in while it plays.
    pub fn first_heard(&mut self, song: Song, sounds: Sounds) {
        let b = &mut self.bench;
        if !b.tuning || !b.wanted || song != b.song || self.running() {
            return;
        }
        let b = &mut self.bench;
        (b.wanted, b.mix, b.first) = (false, Some(Arc::new(song.render(&sounds))), Some(sounds));
        self.start();
        self.bench.mix = None;
    }

    pub fn tuned(&mut self, song: Song, sounds: Sounds, faults: Vec<Fault>) {
        let beat = self.beat();
        let running = self.running();
        let b = &mut self.bench;
        let clock = song.clock();
        b.shapes = sounds.iter().filter(|s| *s.0 < SLOTS).map(|(k, c)| (*k, c.peaks(SHAPE))).collect();
        (b.sounds, b.first, b.tuning, b.mix) = (sounds, None, false, None);
        b.tuned = Some(song);
        faults.into_iter().for_each(|f| self.fault(f));
        // Something changed while it worked.
        self.tune();
        if self.bench.tuning {
            return;
        }
        if running {
            self.bench.at = beat;
            // Where the time stays as it was it goes on without a gap.
            if self.bench.heard.like(&clock, beat) && !self.bench.song.blocks.is_empty() {
                let mix = self.mix();
                if self.player.as_mut().is_some_and(|p| p.swap(&mix)) {
                    (self.bench.heard, self.bench.wanted) = (clock, false);
                    if let Some(m) = self.bench.later.take() {
                        self.make(m);
                    }
                    return;
                }
            }
        }
        if running || std::mem::take(&mut self.bench.wanted) {
            self.run();
        }
        if let Some(m) = self.bench.later.take() {
            self.make(m);
        }
    }

    pub fn mix(&mut self) -> Arc<Clip> {
        let b = &mut self.bench;
        b.mix.get_or_insert_with(|| Arc::new(b.song.render(&b.sounds))).clone()
    }

    fn run(&mut self) {
        if !self.free_to_play() {
            return;
        }
        if self.bench.song.blocks.is_empty() {
            return self.fault(Fault::deck("There is no song yet. Drag a pad down, or press SURPRISE ME"));
        }
        if self.bench.tuning || self.bench.sounds.is_empty() {
            self.bench.wanted = true;
            return self.tune();
        }
        self.start();
    }

    fn start(&mut self) {
        let mix = self.mix();
        let end = mix.frames.len();
        let clock = self.bench.song.clock();
        let from = clock.frame(self.bench.at);
        let from = if from >= end || self.bench.at >= self.bench.song.end() as f32 { 0 } else { from };
        // Going on after a change isn't counted in again.
        let lead = (self.bench.count && std::mem::take(&mut self.bench.pressed)).then(|| {
            let at = if from == 0 { 0.0 } else { self.bench.at };
            let m = self.bench.song.span(at).1.part.meter;
            meter::count_in(m.bar(), 60.0 / clock.bpm(at) * m.count())
        });
        self.bench.heard = clock;
        self.player = None;
        match Player::after(SONG, &mix, from, end, lead) {
            Ok(p) => self.player = Some(p),
            Err(f) => self.fault(f),
        }
    }

    fn pause(&mut self) -> bool {
        let at = self.beat();
        let was = self.player.take_if(|p| p.deck == SONG).is_some();
        if was {
            self.bench.at = at;
        }
        was
    }

    pub fn go_to(&mut self, beat: f32) {
        (self.bench.at, self.bench.part) = (beat.clamp(0.0, MOST as f32), None);
        if self.running() {
            self.run();
        }
    }

    /// Change the song. It can be undone, and if it is playing the change is heard at once.
    pub fn change_song(&mut self, f: impl FnOnce(&mut Song)) {
        let before = self.bench.song.clone();
        f(&mut self.bench.song);
        if self.bench.song != before {
            self.bench.undo.push(before);
            if self.bench.undo.len() > 200 {
                self.bench.undo.remove(0);
            }
            self.after_change();
        }
    }

    pub fn after_change(&mut self) {
        self.bench.mix = None;
        self.changed.get_or_insert_with(std::time::Instant::now);
        self.tune();
        if self.bench.song.blocks.is_empty() {
            self.pause();
            self.bench.at = 0.0;
        } else if self.running() && !self.bench.tuning {
            let (mix, clock, beat) = (self.mix(), self.bench.song.clock(), self.beat());
            let like = self.bench.heard.like(&clock, beat);
            if like && self.player.as_mut().is_some_and(|p| p.swap(&mix)) {
                self.bench.heard = clock;
            } else {
                self.pause();
                self.run();
            }
        }
    }

    /// Put a block down, taking away the one it came from.
    pub fn drop_block(&mut self, b: Block, from: Option<usize>) {
        let mut at = 0;
        self.change_song(|s| {
            if let Some(i) = from {
                s.blocks.remove(i);
            }
            at = s.put(b);
        });
        self.bench.picked = Some(at);
    }

    pub fn quiet(&mut self, lane: usize) {
        self.change_song(|s| if s.quiet.contains(&lane) { s.quiet.retain(|q| *q != lane) } else { s.quiet.push(lane) });
    }

    /// What a pad would be if it were put down here.
    pub fn new_block(&self, slot: usize, lane: Option<usize>, at: usize) -> Option<Block> {
        let (_, home, _) = self.bench.song.pad(slot)?;
        let beats = self.bench.song.long(slot, self.bench.song.span(at as f32).1.part.meter);
        Some(Block { pad: slot, lane: lane.unwrap_or(home), at, beats })
    }

    /// A change that every sound is made again for. The line is kept in beats, so it stays at the
    /// same place in the song.
    fn retune(&mut self, change: impl FnOnce(&mut Song)) {
        // The old sounds go on until the new ones are there.
        self.change_song(change);
    }

    /// The part that is worked on: the one picked last, or the one the line is in.
    pub fn part(&self) -> (usize, Part) {
        let all = self.bench.song.spans();
        let i = self.bench.part.filter(|i| *i < all.len()).unwrap_or_else(|| self.bench.song.span(self.beat()).0);
        (i, all[i].part.clone())
    }

    /// Change the part that is worked on. It stays that one while the song plays on.
    fn change_part(&mut self, f: impl FnOnce(&mut Part)) {
        let i = self.part().0;
        self.bench.part = Some(i);
        self.change_song(|s| s.set_part(i, f));
    }

    /// The first of them is none: it stays as it began.
    fn end_step<T: PartialEq + Copy>(all: &[T], now: Option<T>, up: bool) -> Option<T> {
        let n = all.len() + 1;
        let at = now.and_then(|v| all.iter().position(|a| *a == v)).map_or(0, |i| i + 1);
        ((at + if up { 1 } else { n - 1 }) % n).checked_sub(1).map(|i| all[i])
    }

    fn music(&mut self, name: &'static str) {
        self.retune(|s| {
            s.music = name.into();
            if let Some(r) = recipe::named(name).filter(|_| s.pads.is_empty()) {
                s.bpm = r.bpm.1.into();
            }
        });
        self.say(Origin::Deck, Level::Info, self.about_music());
    }

    fn about_music(&self) -> String {
        let s = &self.bench.song;
        match recipe::named(&s.music) {
            None => "The desk's own plain sounds".into(),
            Some(r) if !s.mood.is_empty() => format!("{}, {}, at {:.0} beats a minute", r.name, s.mood, s.bpm),
            Some(r) if !r.kin.about.is_empty() => format!("{} at {:.0} beats a minute. {}", r.name, s.bpm, r.kin.about),
            Some(r) if r.heard == 0 => format!("{} at {:.0} beats a minute, the way it is usually made", r.name, s.bpm),
            Some(r) => format!("{} at {:.0} beats a minute, from what {} songs of that kind do", r.name, s.bpm, r.heard),
        }
    }

    pub fn set_mood(&mut self, name: &str) {
        let was = self.bench.song.clone();
        self.retune(|s| {
            s.mood = name.into();
            if let Some(m) = mood::named(name).filter(|_| s.music.is_empty()) {
                s.music = m.kinds[0].into();
            }
            // A sad song is slower. Only where nobody's own sounds have set the speed.
            let by = |n: &str| mood::named(n).map_or(1.0, |m| m.fast);
            if s.pads.is_empty() {
                let usual = if was.music == s.music { s.bpm / by(&was.mood) } else { recipe::named(&s.music).map_or(s.bpm, |r| r.bpm.1.into()) };
                s.bpm = (usual * by(name)).round().clamp(56.0, 200.0);
            }
        });
        self.say(Origin::Deck, Level::Info, self.about_music());
    }

    /// A feeling picked for Suno is the mood of the song on the pads too. Only when it changes, so
    /// a mood picked on the pads stays while the words are written.
    pub fn feel(&mut self) {
        let now = self.tags.iter().find_map(|t| mood::named(&words::split(t).2)).map_or("", |m| m.name);
        if now != self.bench.felt {
            self.bench.felt = now;
            // A song somebody laid out keeps its sound, whatever Suno is told.
            if self.bench.song.blocks.is_empty() {
                self.set_mood(now);
            }
        }
    }

    pub fn make(&mut self, m: Make) {
        let picked = self.bench.picked.filter(|i| *i < self.bench.song.blocks.len());
        if self.bench.song.music.is_empty() && matches!(m, Make::Style(_) | Make::Effects(_) | Make::Weird(_) | Make::Mine | Make::Hand(_)) {
            return self.fault(Fault::deck("PLAIN is always the same. Pick a KIND OF MUSIC first"));
        }
        match m {
            Make::Play => {
                if !self.pause() {
                    self.bench.pressed = true;
                    self.run();
                }
            }
            Make::Start => {
                self.pause();
                (self.bench.at, self.bench.part, self.bench.pressed) = (0.0, None, true);
                self.run();
            }
            Make::Count => self.bench.count ^= true,
            Make::Meter(up) => {
                let (i, p) = self.part();
                let m = p.meter.next(up);
                self.bench.part = Some(i);
                self.change_song(|s| s.set_meter(i, m));
                let how = match m {
                    m if m.threes() => format!("{} taps of three to a bar", m.counts / 3),
                    m if m.unit == 8 => format!("{} eighths to a bar, so it is always a little early", m.counts),
                    m => format!("{} beats to a bar", m.counts),
                };
                self.say(
                    Origin::Deck,
                    Level::Info,
                    format!("{} is in {} now: {how}. It keeps its bars, and what follows moves along", self.part_name(), m.name()),
                );
            }
            Make::Pace(up) => self.change_part(|p| p.speed = meter::faster(p.speed, up)),
            Make::PaceEnd(up) => self.change_part(|p| {
                let all: Vec<f32> = meter::SPEEDS.into_iter().filter(|s| *s != p.speed).collect();
                // From where it is now: the next one up is a little faster, the next one down a little slower.
                p.speed_to = match p.speed_to {
                    None => Some(meter::faster(p.speed, up)),
                    now => Some(meter::faster(now.unwrap_or(p.speed), up)),
                }
                .filter(|s| all.contains(s));
            }),
            Make::Loud(up) => self.change_part(|p| p.loud = if up { (p.loud + 1).min(LOUD.len() - 1) } else { p.loud.saturating_sub(1) }),
            Make::LoudEnd(up) => self.change_part(|p| {
                let all: Vec<usize> = (0..LOUD.len()).filter(|l| *l != p.loud).collect();
                p.loud_to = Self::end_step(&all, p.loud_to.filter(|l| *l != p.loud), up);
            }),
            Make::Touch(up) => self.change_part(|p| p.touch = p.touch.next(up)),
            Make::Name(up) => self.change_part(|p| {
                let (n, at) = (meter::NAMES.len(), meter::NAMES.iter().position(|n| *n == p.name));
                p.name = meter::NAMES[at.map_or(if up { 0 } else { n - 1 }, |i| (i + if up { 1 } else { n - 1 }) % n)].into();
            }),
            Make::NewPart => {
                let at = self.beat();
                let mut new = None;
                self.change_song(|s| new = s.split(at));
                match new {
                    Some(i) => {
                        self.bench.part = Some(i);
                        self.say(
                            Origin::Deck,
                            Level::Good,
                            format!("{} begins here. Now give it a time, a speed and a loudness of its own", self.part_name()),
                        );
                    }
                    None => self.fault(Fault::deck("A part begins here already. Move the line to where the new one should start")),
                }
            }
            Make::JoinPart => {
                let (i, _) = self.part();
                if i == 0 {
                    return self.fault(Fault::deck("This is the first part, so there is none before it to join"));
                }
                self.change_song(|s| s.join(i));
                self.bench.part = Some(i - 1);
            }
            Make::Hand(up) => self.retune(|s| s.hand = touch::next_hand(&s.hand, up).into()),
            Make::Surprise => {
                let seed = decks_suno::random().map_or(1, |s| s.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b.into())));
                self.pause();
                (self.bench.finger, self.bench.at) = (None, 0.0);
                self.change_song(|s| {
                    // Only a mood was picked: any kind of music that has it will do.
                    if let Some(m) = mood::named(&s.mood).filter(|_| s.music.is_empty()) {
                        s.music = m.kinds[seed as usize % m.kinds.len()].into();
                    }
                    // Nothing was picked: then any kind there is, on instruments people recorded. The desk's own
                    // plain sounds are only for a computer without any others.
                    if s.music.is_empty() && !cfg!(test) && decks_core::shelf::folder().join("free").is_dir() {
                        let r = &RECIPES[seed as usize % RECIPES.len()];
                        (s.music, s.bpm) = (r.name.into(), r.bpm.1.into());
                    }
                    s.surprise(seed);
                });
                (self.bench.at, self.bench.picked, self.bench.part) = (0.0, None, None);
                self.say(Origin::Deck, Level::Good, format!("{}. Drag its blocks about, or press SURPRISE ME for another", self.about_music()));
                self.run();
            }
            Make::Music(up) => self.music(recipe::next(&self.bench.song.music, up)),
            Make::Sort(up) => {
                if let Some(m) = recipe::sort(&self.bench.song.music, up) {
                    self.music(m);
                }
            }
            Make::Weird(up) => {
                self.retune(|s| s.weird = if up { (s.weird + 1).min(3) } else { s.weird.saturating_sub(1) });
            }
            Make::Mood(up) => {
                let n = MOODS.len() + 1;
                let at = MOODS.iter().position(|m| m.name == self.bench.song.mood).map_or(0, |i| i + 1);
                let at = (at + if up { 1 } else { n - 1 }) % n;
                self.set_mood(at.checked_sub(1).map_or("", |i| MOODS[i].name));
            }
            Make::Style(up) => self.retune(|s| s.style = touch::next(&s.style, up).into()),
            Make::Effects(up) => self.retune(|s| s.effects = fx::next(&s.effects, up).into()),
            Make::Mine => {
                // Free ones, one's own, everything, and round again.
                self.retune(|s| (s.own, s.mine) = (!s.own && !s.mine, s.own && !s.mine));
                let (mine, own) = (self.bench.song.mine, self.bench.song.own);
                self.say(
                    Origin::Deck,
                    Level::Info,
                    if mine {
                        "Also plays your private packs. Nobody knows who owns those, so don't publish a song made with them"
                    } else if own {
                        "Plays drums and notes out of your own songs first, and free packs for the rest. TAKE APART fills that shelf"
                    } else {
                        "Plays only packs whose licence is known. Saving a song also writes down whose they are"
                    },
                );
            }
            Make::Add => {
                let at = self.beat().round() as usize;
                let at = if self.running() { self.bench.song.near(at as f32) } else { at };
                match self.bench.held.and_then(|s| self.new_block(s, None, at)) {
                    Some(b) => {
                        self.drop_block(b, None);
                        if !self.running() {
                            self.bench.at = b.end() as f32;
                        }
                    }
                    None => self.fault(Fault::deck("Press a pad first. Then this puts it in the song at the line")),
                }
            }
            Make::Copy => match picked {
                Some(i) => {
                    let b = self.bench.song.blocks[i];
                    self.drop_block(Block { at: b.end(), ..b }, None);
                }
                None => self.fault(Fault::deck("Click a block in the song first")),
            },
            Make::Remove => match picked {
                Some(i) => {
                    self.change_song(|s| {
                        s.blocks.remove(i);
                    });
                    self.bench.picked = None;
                }
                None => self.fault(Fault::deck("Click a block in the song first")),
            },
            Make::Undo => match self.bench.undo.pop() {
                Some(s) => {
                    // The pedals have an UNDO of their own.
                    let rigs = std::mem::take(&mut self.bench.song.rigs);
                    (self.bench.song, self.bench.picked) = (Song { rigs, ..s }, None);
                    self.after_change();
                }
                None => self.fault(Fault::deck("Nothing to undo")),
            },
            Make::Slower | Make::Faster => {
                let by = if m == Make::Faster { 4.0 } else { -4.0 };
                self.retune(|s| s.bpm = (s.bpm + by).clamp(56.0, 200.0));
            }
            Make::Again => {
                self.change_song(|s| {
                    s.blocks.clear();
                    s.parts.clear();
                });
                self.bench.picked = None;
            }
            Make::ToDeck => {
                if self.bench.song.blocks.is_empty() {
                    return self.fault(Fault::deck("There is no song to take yet"));
                }
                if self.bench.tuning {
                    self.bench.later = Some(m);
                    return self.say(Origin::Deck, Level::Info, "Still making the sounds. This happens as soon as they are ready");
                }
                self.pause();
                let mix = self.mix();
                self.put_on_deck(1, Clip::clone(&mix), "MY SONG");
                self.turn(Page::Cut);
            }
            Make::ToTracks => {
                if self.bench.song.blocks.is_empty() {
                    return self.fault(Fault::deck("There is no song to take yet"));
                }
                if self.bench.tuning || self.bench.sounds.is_empty() {
                    self.bench.later = Some(m);
                    if !self.bench.tuning {
                        self.tune();
                    }
                    return self.say(Origin::Deck, Level::Info, "Still making the sounds. This happens as soon as they are ready");
                }
                self.pause();
                self.song_to_tracks();
            }
            Make::Save => {
                if self.bench.song.blocks.is_empty() {
                    return self.fault(Fault::deck("There is no song to save yet"));
                }
                if self.bench.tuning {
                    self.bench.later = Some(m);
                    return self.say(Origin::Deck, Level::Info, "Still making the sounds. This happens as soon as they are ready");
                }
                self.pick(Pick::Save(SONG));
            }
            Make::Keep => {
                if self.bench.song.blocks.is_empty() {
                    return self.fault(Fault::deck("There is no song to keep yet. SURPRISE ME makes one"));
                }
                if self.bench.tuning || self.bench.sounds.is_empty() {
                    self.bench.later = Some(m);
                    self.tune();
                    return self.say(Origin::Deck, Level::Info, "Still making the sounds. This happens as soon as they are ready");
                }
                if let Err(f) = self.keep_song() {
                    self.fault(f);
                }
            }
            Make::More => {
                self.config.more ^= true;
                if let Err(f) = self.config.save() {
                    self.fault(f);
                }
            }
            Make::Chop => self.pick(Pick::Chop),
            Make::Sound => self.pick(Pick::Pad),
            Make::Empty => match self.bench.held.filter(|s| *s >= KIT.len() && self.bench.song.pad(*s).is_some()) {
                Some(s) => {
                    self.bench.finger = None;
                    self.change_song(|g| g.clear(s));
                    (self.bench.held, self.bench.picked) = (None, None);
                }
                None => self.fault(Fault::deck("Press one of your own pads first. The top row stays")),
            },
        }
    }

    /// What was built, as a song of its own in the player. What is built goes on as it was.
    /// A whole song of this kind of music, at once: what SURPRISE ME does, for somebody who said what they want.
    pub fn loops(&mut self, music: &str, weird: usize, style: &str, seed: u32) {
        self.pause();
        (self.bench.finger, self.bench.at) = (None, 0.0);
        self.change_song(|s| {
            (s.music, s.weird) = (music.into(), weird);
            s.mood = MOODS.iter().find(|m| style.contains(&m.name.to_lowercase())).map_or(String::new(), |m| m.name.into());
            s.surprise(seed);
            if let Some(b) = decks_core::write::speed(style) {
                s.bpm = b;
            }
        });
        (self.bench.at, self.bench.picked, self.bench.part) = (0.0, None, None);
        self.run();
    }

    fn keep_song(&mut self) -> Result<(), Fault> {
        let Some(root) = self.project.as_ref().map(|p| p.root.join("takes")) else {
            return Err(Fault::deck("Open a project first"));
        };
        let (mut clip, s) = (Clip::clone(&self.mix()), &self.bench.song);
        let (kind, by) = (if s.music.is_empty() { "SONG" } else { &s.music }, s.credits());
        let name = format!("My {}", kind.to_lowercase());
        std::fs::create_dir_all(&root).map_err(|e| Fault::deck(format!("{}: {e}", root.display())))?;
        let path = files::free(&root, &files::safe_name(&name), ".wav");
        let title = path.file_stem().map_or(name, |n| n.to_string_lossy().into_owned());
        clip.normalise(0..clip.frames.len());
        clip.save(&path)?;
        if !by.is_empty() {
            self.deck_says(format!("The sounds are by {}", by.join(", ")));
        }
        self.made(&path, title, clip);
        Ok(())
    }

    /// Cut a song into pads, or put a sound on one as it is.
    pub fn fill_pads(&mut self, path: PathBuf, chop: bool) {
        let room = (KIT.len()..SLOTS).filter(|s| self.bench.song.pad(*s).is_none()).count().min(8);
        let Some(root) = self.project.as_ref().map(|p| p.root.clone()) else { return };
        if room == 0 {
            return self.fault(Fault::deck("All your pads are full. Press one, then EMPTY THIS PAD"));
        }
        if self.bench.chopping {
            return self.fault(Fault::deck("Still working on the last one"));
        }
        let name = self.called(&path);
        let stem = Path::new(&name);
        let stem = if files::kind(stem).is_some() { stem.file_stem().unwrap_or_default().to_string_lossy().into_owned() } else { name };
        self.say(Origin::Deck, Level::Info, if chop { format!("Finding the beat in {stem}") } else { format!("Putting {stem} on a pad") });
        self.bench.chopping = true;
        let (bpm, post) = (self.bench.song.bpm, self.post.clone());
        std::thread::spawn(move || {
            let work = || {
                let clip = Clip::load(&path)?;
                if !chop {
                    let (beats, fits) = song::measure(&clip, bpm);
                    return Ok((None, vec![New { name: stem.clone(), file: path.clone(), beats, fits }]));
                }
                let (speed, all) = song::chop(&clip, room)?;
                let mut out = Vec::new();
                for (at, c) in all {
                    let (m, s) = (at as usize / 60, at as usize % 60);
                    let file = song::keep(&root, &format!("{stem} at {m}m{s:02}s"), &c)?;
                    out.push(New { name: format!("{m}:{s:02} {stem}"), file, beats: 8, fits: true });
                }
                Ok((Some(speed), out))
            };
            post(Event::Pads(work()));
        });
    }

    /// Put a piece of a deck on a pad.
    pub fn clip_to_pad(&mut self, name: &str, clip: &Clip) {
        let Some(root) = self.project.as_ref().map(|p| p.root.clone()) else { return };
        let (beats, fits) = song::measure(clip, self.bench.song.bpm);
        match song::keep(&root, name, clip) {
            Ok(file) => self.new_pads(Ok((None, vec![New { name: name.into(), file, beats, fits }]))),
            Err(f) => self.fault(f),
        }
    }

    pub fn new_pads(&mut self, r: Result<(Option<f32>, Vec<New>), Fault>) {
        self.bench.chopping = false;
        let (speed, all) = match r {
            Ok(r) => r,
            Err(f) => return self.fault(f),
        };
        let mut put = Vec::new();
        self.change_song(|s| {
            // The first song on the pads sets the speed. The next ones are fitted to it.
            if let Some(v) = speed.filter(|_| s.pads.is_empty()) {
                s.bpm = v.clamp(56.0, 200.0);
            }
            for n in all {
                if let Some(slot) = s.free() {
                    s.pads.push(Pad { slot, name: n.name, file: n.file, beats: n.beats, fits: n.fits });
                    put.push(slot);
                }
            }
        });
        let Some(first) = put.first() else { return self.fault(Fault::deck("All your pads are full. Press one, then EMPTY THIS PAD")) };
        self.bench.held = Some(*first);
        let keys = KEYS.concat();
        let on: String = put.iter().filter_map(|s| keys.chars().nth(*s)).map(|c| c.to_ascii_uppercase()).collect();
        let speed = speed.map_or(String::new(), |v| format!(", found at {v:.0} beats a minute"));
        self.say(Origin::Deck, Level::Good, format!("{} new pads{speed}. Play them with {on}", put.len()));
    }

    /// What the part that is worked on is called, for a sentence.
    fn part_name(&self) -> String {
        let (i, p) = self.part();
        if p.name.is_empty() { format!("Part {}", i + 1) } else { p.name }
    }

    pub fn song_status(&self) -> Value {
        let s = &self.bench.song;
        let clock = s.clock();
        let parts: Vec<_> = s
            .spans()
            .iter()
            .map(|p| {
                let q = &p.part;
                json!({ "name": q.name, "at": p.from, "to": p.to, "bars": (p.to - p.from).div_ceil(q.meter.bar()), "time": q.meter.name(), "speed": q.speed, "speed_to": q.speed_to,
                    "loud": LOUD[q.loud].0, "loud_to": q.loud_to.map(|l| LOUD[l].0), "touch": q.touch.name(), "seconds": [clock.at(p.from as f32), clock.at(p.to as f32)] })
            })
            .collect();
        let pads: Vec<_> = (0..SLOTS)
            .filter_map(|i| {
                s.pad(i).map(|(name, lane, beats)| json!({ "pad": i, "name": name, "lane": LANES[lane], "beats": beats, "kit": i < KIT.len() }))
            })
            .collect();
        let blocks: Vec<_> = s.blocks.iter().map(|b| json!({ "pad": b.pad, "lane": LANES[b.lane], "at": b.at, "beats": b.beats })).collect();
        let kinds: Vec<_> = RECIPES.iter().map(|r| r.name).collect();
        json!({ "music": s.music, "weird": s.weird, "private_sounds": s.mine, "own_samples": s.own, "effects": s.effects, "players": self.stomp_status(), "pedals": decks_core::pedals::MODELS.iter().map(|m| format!("{}: {}", m.name, m.dials.iter().map(|d| d.0).collect::<Vec<_>>().join(", "))).collect::<Vec<_>>(), "effect_sets": fx::SETS.iter().map(|s| s.0).collect::<Vec<_>>(), "style": s.style, "styles": touch::STYLES.iter().map(|s| s.name).collect::<Vec<_>>(), "mood": s.mood, "moods": MOODS.iter().map(|m| m.name).collect::<Vec<_>>(), "kinds_of_music": kinds, "bpm": s.bpm, "beats": s.end(), "seconds": clock.at(s.end() as f32), "parts": parts, "times": meter::METERS.map(|m| m.name()), "loudness": LOUD.map(|l| l.0), "touches": meter::TOUCHES.map(|t| t.1), "struck_with": s.hand, "count_in": self.bench.count, "pads": pads, "blocks": blocks,
            "playing": self.running(), "getting_ready": self.bench.tuning || self.bench.chopping })
    }

    pub fn claude_build(&mut self, ask: &Value) -> Result<Value, Fault> {
        self.turn(Page::Build);
        if let Some(v) = ask["bpm"].as_f64() {
            self.change_song(|s| s.bpm = (v as f32).clamp(56.0, 200.0));
        }
        if let Some(m) = ask["music"].as_str() {
            let name = if m.is_empty() { "" } else { recipe::named(m).ok_or_else(|| Fault::deck(format!("The desk has no recipe for {m}")))?.name };
            self.retune(|s| s.music = name.into());
        }
        if let Some(m) = ask["mood"].as_str() {
            let name = if m.is_empty() { "" } else { mood::named(m).ok_or_else(|| Fault::deck(format!("The desk has no mood called {m}")))?.name };
            self.set_mood(name);
        }
        if let Some(n) = ask["style"].as_str() {
            let name = touch::known(n)?;
            self.retune(|s| s.style = name.into());
        }
        if let Some(e) = ask["effects"].as_str() {
            fx::known(e)?;
            self.retune(|s| s.effects = e.trim().into());
        }
        self.claude_rigs(&ask["players"])?;
        if let Some(w) = ask["weird"].as_u64() {
            self.retune(|s| s.weird = w.min(3) as usize);
        }
        if let Some(m) = ask["private_sounds"].as_bool() {
            self.retune(|s| s.mine = m);
        }
        if let Some(o) = ask["own_samples"].as_bool() {
            self.retune(|s| s.own = o);
        }
        if let Some(h) = ask["struck_with"].as_str() {
            let name =
                touch::HANDS.iter().find(|x| x.0.eq_ignore_ascii_case(h)).ok_or_else(|| Fault::deck(format!("Nobody strikes a string with {h}")))?.0;
            self.retune(|s| s.hand = name.into());
        }
        if let Some(c) = ask["count_in"].as_bool() {
            self.bench.count = c;
        }
        let parts = match ask["parts"].as_array() {
            Some(list) => Some(list.iter().map(part_of).collect::<Result<Vec<_>, _>>()?),
            None => None,
        };
        // Blocks are counted in the time signatures of the parts, so those come first.
        if let Some(mut all) = parts {
            all.sort_by_key(|p| p.at);
            self.bench.part = None;
            self.change_song(|s| s.parts = all);
        }
        if let Some(list) = ask["blocks"].as_array() {
            let mut all = Vec::new();
            for b in list {
                let n = |k: &str| b[k].as_u64().map(|v| v as usize);
                let pad =
                    n("pad").filter(|p| self.bench.song.pad(*p).is_some()).ok_or_else(|| Fault::deck(format!("There is no pad {}", b["pad"])))?;
                let lane = match b["lane"].as_str() {
                    Some(l) => Some(
                        LANES.iter().position(|x| x.eq_ignore_ascii_case(l)).ok_or_else(|| Fault::deck(format!("There is no line called {l}")))?,
                    ),
                    None => None,
                };
                let new = self.new_block(pad, lane, n("at").unwrap_or(0)).ok_or_else(|| Fault::deck("That pad is empty"))?;
                all.push(Block { beats: n("beats").unwrap_or(new.beats), ..new });
            }
            self.change_song(|s| {
                s.blocks.clear();
                if !ask["parts"].is_array() {
                    s.parts.clear();
                }
                for b in all {
                    s.put(b);
                }
            });
            self.bench.picked = None;
        }
        match ask["action"].as_str() {
            None => {}
            Some("surprise") => self.make(Make::Surprise),
            Some("play") => {
                self.pause();
                self.bench.at = 0.0;
                self.run();
            }
            Some("stop") => {
                self.pause();
                (self.bench.finger, self.bench.wanted) = (None, false);
            }
            Some("undo") => self.make(Make::Undo),
            Some(a @ ("chop" | "add_sound")) => {
                let path = ask["path"].as_str().ok_or_else(|| Fault::deck(format!("{a} needs a path")))?;
                let path = self.project.as_ref().map_or(path.into(), |p| p.root.join(path));
                self.fill_pads(path, a == "chop");
            }
            Some(a) => return Err(Fault::deck(format!("There is no building action called {a}"))),
        }
        Ok(self.song_status())
    }
}

/// A part as Claude writes it, with words for how loud it is.
fn part_of(v: &Value) -> Result<Part, Fault> {
    let wrong = |what: &str, v: &Value| Fault::deck(format!("{v} isn't a {what} the desk knows"));
    let loud = |k: &str| match &v[k] {
        Value::Null => Ok(None),
        l => LOUD
            .iter()
            .position(|x| l.as_str().is_some_and(|l| x.0.eq_ignore_ascii_case(l) || x.1 == l))
            .map(Some)
            .ok_or_else(|| wrong("loudness", l)),
    };
    let speed = |k: &str| v[k].as_f64().map(|s| (s as f32).clamp(0.4, 2.5));
    let touch = match &v["touch"] {
        Value::Null => meter::Touch::Usual,
        t => meter::TOUCHES.iter().find(|x| t.as_str().is_some_and(|t| x.1.eq_ignore_ascii_case(t))).ok_or_else(|| wrong("touch", t))?.0,
    };
    let meter = match &v["time"] {
        Value::Null => Meter::default(),
        t => t.as_str().and_then(Meter::named).ok_or_else(|| wrong("time signature", t))?,
    };
    Ok(Part {
        at: v["at"].as_u64().ok_or_else(|| Fault::deck("Every part needs `at`, the count it begins on"))?.min(MOST as u64 - 1) as usize,
        name: v["name"].as_str().unwrap_or("").to_uppercase(),
        meter,
        speed: speed("speed").unwrap_or(1.0),
        speed_to: speed("speed_to"),
        loud: loud("loud")?.unwrap_or(3),
        loud_to: loud("loud_to")?,
        touch,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Act;

    fn app() -> App {
        let mut a = App::new("/nonexistent".into(), Arc::new(|_| {}));
        // The threads that make sounds answer to nobody here, so none are started.
        a.bench.tuning = true;
        a.turn(Page::Build);
        a
    }

    #[test]
    fn a_feeling_for_suno_is_the_mood_of_the_pads() {
        let mut a = app();
        a.tags.push("very dark".into());
        a.edited();
        assert_eq!((a.bench.song.mood.as_str(), a.bench.song.music.as_str()), ("DARK", "DARKWAVE"));
        a.make(Make::Mood(true));
        a.tags.push("piano".into());
        a.edited();
        assert_eq!(a.bench.song.mood, "AGGRESSIVE", "a mood picked on the pads stays while other words are added");
        let usual = a.bench.song.bpm;
        a.make(Make::Mood(false));
        a.make(Make::Mood(true));
        assert!((a.bench.song.bpm - usual).abs() <= 1.0, "there and back is the same speed");
        a.tags.clear();
        a.edited();
        assert_eq!(a.bench.song.mood, "");
    }

    #[test]
    fn blocks_are_put_copied_moved_and_taken_away() {
        let mut a = app();
        a.make(Make::Add);
        assert!(a.bench.song.blocks.is_empty(), "no pad was pressed");
        a.bench.held = Some(3);
        a.make(Make::Add);
        a.make(Make::Add);
        assert_eq!(a.bench.song.end(), 8, "the line moves on, so the next one follows");
        a.make(Make::Copy);
        assert_eq!(a.bench.song.end(), 12);
        let i = a.bench.picked.unwrap();
        a.drop_block(Block { lane: 5, at: 0, ..a.bench.song.blocks[i] }, Some(i));
        assert_eq!((a.bench.song.end(), a.bench.song.blocks.len()), (8, 3));
        assert_eq!(a.bench.block(5, 1.0, 0.5), Some((a.bench.picked.unwrap(), false)));
        assert!(a.bench.block(5, 3.9, 0.5).unwrap().1, "its edge");
        a.make(Make::Remove);
        assert_eq!(a.bench.song.blocks.len(), 2);
        (0..5).for_each(|_| a.make(Make::Undo));
        assert!(a.bench.song.blocks.is_empty());
    }

    #[test]
    fn claude_builds_a_song_and_a_wrong_pad_changes_nothing() {
        let mut a = app();
        let v =
            a.claude_build(&json!({ "bpm": 90, "blocks": [{ "pad": 0, "at": 0, "beats": 32 }, { "pad": 4, "at": 16, "lane": "extra" }] })).unwrap();
        assert_eq!((v["beats"].as_u64(), v["bpm"].as_f64()), (Some(32), Some(90.0)));
        assert_eq!(v["blocks"][1]["lane"], "EXTRA");
        assert!(a.claude_build(&json!({ "blocks": [{ "pad": 20 }] })).is_err());
        assert_eq!(a.bench.song.blocks.len(), 2);
        a.act(Act::Lane(0));
        assert_eq!(a.bench.song.quiet, [0]);
    }

    #[test]
    fn a_part_gets_its_own_time_speed_and_loudness() {
        let mut a = app();
        a.make(Make::Surprise);
        let (bars, parts) = (a.bench.song.bars(a.bench.song.end()).len(), a.bench.song.parts.len());
        a.bench.at = a.bench.song.parts[2].at as f32;
        a.bench.part = None;
        assert_eq!(a.part().0, 2, "the part the line is in");
        let long = a.bench.song.end();
        a.make(Make::Meter(true));
        assert_eq!(a.part().1.meter.name(), "3/4");
        assert!(a.bench.song.end() < long, "a bar of three is shorter");
        assert_eq!(a.bench.song.bars(a.bench.song.end()).len(), bars, "and there are as many");
        let clock = a.bench.song.clock();
        a.make(Make::Pace(true));
        assert!(a.part().1.speed > 1.0);
        assert!(a.bench.song.clock().at(a.bench.song.end() as f32) < clock.at(a.bench.song.end() as f32), "faster is sooner over");
        let was = a.part().1.loud;
        a.make(Make::Loud(true));
        a.make(Make::LoudEnd(false));
        a.make(Make::Touch(true));
        let p = a.part().1;
        assert!(p.loud > was && p.loud_to.is_some());
        assert_eq!(p.touch.name(), "STACCATO");
        a.make(Make::JoinPart);
        assert_eq!(a.bench.song.parts.len(), parts - 1);
        (0..6).for_each(|_| a.make(Make::Undo));
        assert_eq!((a.bench.song.end(), a.bench.song.parts.len()), (long, parts));
    }

    #[test]
    fn claude_sets_parts_and_a_wrong_time_changes_nothing() {
        let mut a = app();
        let blocks = json!([{ "pad": 0, "at": 0, "beats": 12 }, { "pad": 0, "at": 12, "beats": 14 }]);
        let parts = json!([{ "at": 0, "name": "WALTZ", "time": "3/4", "loud": "WHISPER", "loud_to": "LOUD" }, { "at": 12, "time": "7/8", "speed": 1.2, "touch": "STACCATO" }]);
        let v = a.claude_build(&json!({ "blocks": blocks, "parts": parts, "struck_with": "SLAP", "count_in": true })).unwrap();
        assert_eq!((v["parts"][0]["time"].as_str(), v["parts"][1]["time"].as_str()), (Some("3/4"), Some("7/8")));
        assert_eq!((v["parts"][0]["loud"].as_str(), v["parts"][0]["loud_to"].as_str()), (Some("WHISPER"), Some("LOUD")));
        assert_eq!((v["struck_with"].as_str(), v["count_in"].as_bool()), (Some("SLAP"), Some(true)));
        assert_eq!(a.bench.song.bars(26), [0, 3, 6, 9, 12, 19]);
        assert!(a.claude_build(&json!({ "parts": [{ "at": 0, "time": "13/7" }] })).is_err());
        assert_eq!(a.bench.song.parts.len(), 2);
    }
}
