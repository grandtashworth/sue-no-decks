//! Building a song from pads: what every key and drag on that page does.

use crate::app::{App, Event, Pick};
use crate::pages::Page;
use crate::sound::Player;
use decks_core::audio::{Clip, RATE};
use decks_core::kit::{KIT, frames};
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
    Chop,
    Sound,
    Empty,
}

#[derive(Default)]
pub struct Bench {
    pub song: Song,
    /// The mood the words for Suno had last.
    pub felt: &'static str,
    pub sounds: Sounds,
    pub shapes: HashMap<usize, Vec<f32>>,
    /// The song the sounds were made for.
    tuned: Option<Song>,
    pub tuning: bool,
    pub chopping: bool,
    /// Play as soon as the sounds are there.
    wanted: bool,
    /// Pressed while the sounds were being made, so it is done after.
    later: Option<Make>,
    mix: Option<Arc<Clip>>,
    pub held: Option<usize>,
    pub picked: Option<usize>,
    /// The line, in beats.
    pub at: f32,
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

impl App {
    /// Where the song is, in beats.
    pub fn beat(&self) -> f32 {
        match self.player.as_ref().filter(|p| p.deck == SONG) {
            Some(p) => p.at() as f32 * self.bench.song.bpm / 60.0 / RATE as f32,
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
                let long = b.song.pad(k.pad).map_or(1, |p| p.2).max(1) as f32;
                let v = b.loud(k.pad, frames((now - k.at as f32) % long, b.song.bpm));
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
        if b.tuning
            || b.tuned.as_ref().is_some_and(|t| t.bpm == b.song.bpm && t.pads == b.song.pads && t.rigs == b.song.rigs && t.sounds_like(&b.song))
        {
            return;
        }
        b.tuning = true;
        let (song, have, sounds, post) = (b.song.clone(), b.tuned.clone(), b.sounds.clone(), self.post.clone());
        let root = self.project.as_ref().map(|p| p.root.clone()).unwrap_or_default();
        std::thread::spawn(move || {
            let (sounds, faults) = song.sounds(&root, have.as_ref().map(|h| (h, &sounds)));
            post(Event::Sounds(song, sounds, faults));
        });
    }

    pub fn tuned(&mut self, song: Song, sounds: Sounds, faults: Vec<Fault>) {
        let beat = self.beat();
        let running = self.running();
        let steady = self.bench.tuned.as_ref().is_some_and(|t| t.bpm == song.bpm);
        let b = &mut self.bench;
        b.shapes = sounds.iter().filter(|s| *s.0 < SLOTS).map(|(k, c)| (*k, c.peaks(SHAPE))).collect();
        (b.sounds, b.tuning, b.mix) = (sounds, false, None);
        b.tuned = Some(song);
        faults.into_iter().for_each(|f| self.fault(f));
        // Something changed while it worked.
        self.tune();
        if self.bench.tuning {
            return;
        }
        if running {
            self.bench.at = beat;
            // At the same speed it goes on without a gap.
            if steady && !self.bench.song.blocks.is_empty() {
                let mix = self.mix();
                if self.player.as_mut().is_some_and(|p| p.swap(&mix)) {
                    self.bench.wanted = false;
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
        let mix = self.mix();
        let end = mix.frames.len();
        let from = frames(self.bench.at, self.bench.song.bpm);
        let from = if from >= end { 0 } else { from };
        self.player = None;
        match Player::start(SONG, &mix, from, end) {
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
        self.bench.at = beat.clamp(0.0, MOST as f32);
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
            let mix = self.mix();
            if !self.player.as_mut().is_some_and(|p| p.swap(&mix)) {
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
        let (_, home, beats) = self.bench.song.pad(slot)?;
        Some(Block { pad: slot, lane: lane.unwrap_or(home), at, beats })
    }

    /// A change that every sound is made again for. The line is kept in beats, so it stays at the
    /// same place in the song.
    fn retune(&mut self, change: impl FnOnce(&mut Song)) {
        let mut next = self.bench.song.clone();
        change(&mut next);
        if next.bpm == self.bench.song.bpm {
            // The old sounds go on until the new ones are there.
            return self.change_song(|s| *s = next);
        }
        let change = |s: &mut Song| *s = next;
        let running = self.pause();
        self.change_song(change);
        self.bench.wanted |= running;
        if running && !self.bench.tuning {
            self.run();
        }
    }

    fn about_music(&self) -> String {
        let s = &self.bench.song;
        match recipe::named(&s.music) {
            None => "The desk's own plain sounds".into(),
            Some(r) if !s.mood.is_empty() => format!("{}, {}, at {:.0} beats a minute", r.name, s.mood, s.bpm),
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
        if self.bench.song.music.is_empty() && matches!(m, Make::Style(_) | Make::Effects(_) | Make::Weird(_) | Make::Mine) {
            return self.fault(Fault::deck("PLAIN has only the desk's own sounds. Pick a KIND OF MUSIC first"));
        }
        match m {
            Make::Play => {
                if !self.pause() {
                    self.run();
                }
            }
            Make::Start => {
                self.pause();
                self.bench.at = 0.0;
                self.run();
            }
            Make::Surprise => {
                let seed = decks_suno::random().map_or(1, |s| s.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b.into())));
                self.pause();
                self.bench.finger = None;
                self.change_song(|s| {
                    // Only a mood was picked: any kind of music that has it will do.
                    if let Some(m) = mood::named(&s.mood).filter(|_| s.music.is_empty()) {
                        s.music = m.kinds[seed as usize % m.kinds.len()].into();
                    }
                    s.surprise(seed);
                });
                (self.bench.at, self.bench.picked) = (0.0, None);
                self.say(Origin::Deck, Level::Good, format!("{}. Drag its blocks about, or press SURPRISE ME for another", self.about_music()));
                self.run();
            }
            Make::Music(up) => {
                let n = RECIPES.len() + 1;
                let at = RECIPES.iter().position(|r| r.name == self.bench.song.music).map_or(0, |i| i + 1);
                let at = (at + if up { 1 } else { n - 1 }) % n;
                self.retune(|s| {
                    s.music = at.checked_sub(1).map_or(String::new(), |i| RECIPES[i].name.into());
                    if let Some(r) = recipe::named(&s.music).filter(|_| s.pads.is_empty()) {
                        s.bpm = r.bpm.1.into();
                    }
                });
                self.say(Origin::Deck, Level::Info, self.about_music());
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

    pub fn song_status(&self) -> Value {
        let s = &self.bench.song;
        let pads: Vec<_> = (0..SLOTS)
            .filter_map(|i| {
                s.pad(i).map(|(name, lane, beats)| json!({ "pad": i, "name": name, "lane": LANES[lane], "beats": beats, "kit": i < KIT.len() }))
            })
            .collect();
        let blocks: Vec<_> = s.blocks.iter().map(|b| json!({ "pad": b.pad, "lane": LANES[b.lane], "at": b.at, "beats": b.beats })).collect();
        let kinds: Vec<_> = RECIPES.iter().map(|r| r.name).collect();
        json!({ "music": s.music, "weird": s.weird, "private_sounds": s.mine, "own_samples": s.own, "effects": s.effects, "players": self.stomp_status(), "pedals": decks_core::pedals::MODELS.iter().map(|m| format!("{}: {}", m.name, m.dials.iter().map(|d| d.0).collect::<Vec<_>>().join(", "))).collect::<Vec<_>>(), "effect_sets": fx::SETS.iter().map(|s| s.0).collect::<Vec<_>>(), "style": s.style, "styles": touch::STYLES.iter().map(|s| s.name).collect::<Vec<_>>(), "mood": s.mood, "moods": MOODS.iter().map(|m| m.name).collect::<Vec<_>>(), "kinds_of_music": kinds, "bpm": s.bpm, "beats": s.end(), "seconds": s.end() as f32 * 60.0 / s.bpm, "pads": pads, "blocks": blocks,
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
                s.parts.clear();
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
}
