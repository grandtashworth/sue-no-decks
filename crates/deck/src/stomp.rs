//! The page for pedals: what a sound goes through, one box after the other, and where on the stage
//! its player stands.

use crate::app::{App, Event};
use crate::bench::{Make, New, SONG};
use crate::sound::Player;
use decks_core::audio::{Clip, RATE};
use decks_core::pedals::{self, BOARDS, Board, MODELS, MOST, Pedal, Rig};
use decks_core::song::{self, DRY, PLAYERS, SLOTS, Song};
use decks_core::{Fault, Level, Origin, replay, shelf};
use decks_score::Kind;
use std::path::PathBuf;
use std::sync::Arc;

/// Its number in the player.
pub const RIG: usize = 2002;
/// What can go through the pedals. After these two come the players of BUILD A SONG.
pub const FROM: [&str; 2 + PLAYERS.len()] = ["DECK A", "PATTERN", PLAYERS[0], PLAYERS[1], PLAYERS[2], PLAYERS[3], PLAYERS[4]];
const PATTERN: usize = 1;
/// How much of deck A goes round while the dials are turned, in seconds.
const LISTEN: usize = 12;
/// Where the players of a built song usually stand, for the picture of the stage.
pub const USUAL: [f32; PLAYERS.len()] = [3.0, 2.0, 4.0, 1.5, 3.0];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Hear {
    #[default]
    With,
    Without,
    /// The sound the song itself had.
    Song,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stomp {
    From(usize),
    Play,
    /// The whole built song, with everybody in it.
    Band,
    Hear(Hear),
    Match,
    Board(bool),
    Keep,
    Clear,
    Undo,
    /// One from the shelf, by its place in `MODELS`.
    Add(usize),
    /// A box on the board, and the parts of it.
    Box(usize),
    Dial(usize, usize),
    Foot(usize),
    Left(usize),
    Right(usize),
    Off(usize),
    Deck,
    Pad,
}

pub enum StompNews {
    /// For which version, the sound without pedals and what it is of, and the sound with them.
    Sound(u64, Result<(Of, Arc<Clip>, Clip), Fault>),
    Song(Of, Result<Clip, Fault>),
    Match(u64, Result<pedals::Fit, Fault>),
}

/// What a sound without pedals was made from. The same again needn't be made again.
#[derive(Clone, Debug, PartialEq)]
pub enum Of {
    Deck(u64, usize, usize),
    Pattern(Box<(decks_core::pattern::Pattern, &'static str, &'static str, usize)>),
    Pad(usize, usize),
}

/// What a thread starts from.
enum Raw {
    Clip(Arc<Clip>),
    Pattern(Box<(decks_core::pattern::Pattern, &'static str, &'static str, usize)>),
}

#[derive(Default)]
pub struct Stomps {
    pub from: usize,
    /// For the deck and the pattern. The players' own are in the song.
    rigs: [Rig; 2],
    pub hear: Hear,
    /// Counts up with every change, so a sound made for an older one is let go.
    version: u64,
    pub making: bool,
    wanted: bool,
    dry: Option<(Of, Arc<Clip>)>,
    wet: Option<(u64, Arc<Clip>)>,
    song: Option<(Of, Arc<Clip>)>,
    /// Which search for pedals is on.
    pub matching: Option<u64>,
    pub said: String,
    undo: Vec<(usize, Rig)>,
    /// The person's own boards: name, and what is on them.
    pub mine: Vec<(String, String)>,
}

impl Stomps {
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Something to look at, without a real song.
    pub fn demo(&mut self) {
        self.from = PATTERN;
        self.rigs[PATTERN] = Rig { board: BOARDS[3].1.into(), back: Some(2.5), side: -1.5 };
    }

    fn touch(&mut self) {
        self.version += 1;
        self.wet = None;
    }

    fn boards(&self) -> Vec<(&str, &str)> {
        BOARDS.into_iter().chain(self.mine.iter().map(|m| (m.0.as_str(), m.1.as_str()))).collect()
    }
}

fn file() -> PathBuf {
    decks_core::config_dir().join("boards.txt")
}

/// One board on a line: its name, "=", and the boxes.
fn read_mine(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| l.split_once('='))
        .filter(|(_, b)| pedals::read(b).is_some_and(|b| b.is_ok()))
        .map(|(n, b)| (n.trim().to_uppercase(), b.trim().to_string()))
        .collect()
}

impl App {
    pub fn open_boards(&mut self) {
        self.stomps.mine = read_mine(&std::fs::read_to_string(file()).unwrap_or_default());
    }

    pub fn rig(&self) -> Rig {
        let s = &self.stomps;
        s.rigs.get(s.from).cloned().unwrap_or_else(|| self.bench.song.rig(s.from - 2))
    }

    pub fn board(&self) -> Board {
        pedals::read(&self.rig().board).and_then(Result::ok).unwrap_or_default()
    }

    /// What this board is called, if it is one with a name.
    pub fn board_name(&self) -> String {
        let now = self.rig().board;
        if now.is_empty() {
            return "NO PEDALS".into();
        }
        self.stomps.boards().iter().find(|b| b.1 == now).map_or("YOUR OWN".into(), |b| b.0.into())
    }

    /// `first`: the beginning of a change, which UNDO goes back to. A dial is turned in many small ones.
    pub fn set_rig(&mut self, r: Rig, first: bool) {
        let was = self.rig();
        if was == r {
            return;
        }
        let from = self.stomps.from;
        if first {
            self.stomps.undo.push((from, was));
            if self.stomps.undo.len() > 200 {
                self.stomps.undo.remove(0);
            }
        }
        match self.stomps.rigs.get_mut(from) {
            Some(own) => *own = r,
            None => {
                self.bench.song.set_rig(from - 2, r);
                self.after_change();
            }
        }
        self.stomps.touch();
        // Whoever turns a dial wants to hear what it does.
        self.stomps.hear = Hear::With;
        if self.plays_rig() {
            self.sound_rig();
        }
    }

    fn set_board(&mut self, b: &Board, first: bool) {
        let r = Rig { board: pedals::text(b), ..self.rig() };
        self.set_rig(r, first);
    }

    pub fn turn_dial(&mut self, i: usize, k: usize, to: f32, first: bool) {
        let mut b = self.board();
        if let Some(d) = b.get_mut(i).and_then(|p| p.dials.get_mut(k)) {
            *d = (to.clamp(0.0, 10.0) * 10.0).round() / 10.0;
            self.set_board(&b, first);
        }
    }

    pub fn plays_rig(&self) -> bool {
        self.player.as_ref().is_some_and(|p| p.deck == RIG)
    }

    /// Which pad stands for a player when they are heard alone.
    fn pad_of(&self, player: usize) -> Option<usize> {
        let s = &self.bench.song;
        let theirs = |i: &usize| Song::player(*i) == player && s.pad(*i).is_some();
        self.bench.held.filter(theirs).or_else(|| s.blocks.iter().map(|b| b.pad).find(theirs)).or_else(|| (0..SLOTS).find(theirs))
    }

    /// What goes through the pedals now, or why there is nothing.
    fn raw(&self) -> Result<(Of, Raw), Fault> {
        match self.stomps.from {
            0 => {
                let k = &self.decks[0];
                if k.clip.is_empty() {
                    return Err(Fault::deck("Deck A is empty. Put a sound on it in CUT + REMIX, or pick something else"));
                }
                let cut = k.selection();
                let n = k.clip.frames.len();
                let (a, b) = if cut.is_empty() { (k.at.min(n.saturating_sub(RATE as usize)), n) } else { (cut.start, cut.end) };
                let b = b.min(a + LISTEN * RATE as usize);
                let of = Of::Deck(k.version, a, b);
                let have = self.stomps.dry.as_ref().filter(|d| d.0 == of).map(|d| d.1.clone());
                Ok((of, Raw::Clip(have.unwrap_or_else(|| k.clip.slice(a..b).into()))))
            }
            PATTERN => {
                let a = &self.apart;
                let p = a.now.clone().ok_or_else(|| Fault::deck("There is no pattern yet. Pick one in TAKE APART first"))?;
                let what = Box::new((p, a.music(), a.style, a.turn));
                let of = Of::Pattern(what.clone());
                Ok(match self.stomps.dry.as_ref().filter(|d| d.0 == of) {
                    Some(d) => (of, Raw::Clip(d.1.clone())),
                    None => (of, Raw::Pattern(what)),
                })
            }
            n => {
                let slot =
                    self.pad_of(n - 2).ok_or_else(|| Fault::deck("You have no pads of your own yet. CHOP A SONG in BUILD A SONG makes some"))?;
                let s = &self.bench.sounds;
                let c = s
                    .get(&(DRY + slot))
                    .or(s.get(&slot))
                    .cloned()
                    .ok_or_else(|| Fault::deck("The sounds are being made. Press PLAY again in a moment"))?;
                Ok((Of::Pad(slot, Arc::as_ptr(&c) as usize), Raw::Clip(c)))
            }
        }
    }

    /// Seconds between echoes that are in step with what plays.
    fn gap(&self) -> f32 {
        let bpm = match self.stomps.from {
            0 => 120.0,
            PATTERN => self.apart.now.as_ref().map_or(120.0, |p| p.bpm),
            _ => self.bench.song.bpm,
        };
        0.75 * 60.0 / bpm.max(30.0)
    }

    /// Play what is chosen, once it is there. If it plays already it goes on in the same place.
    fn sound_rig(&mut self) {
        self.stomps.wanted = true;
        let s = &self.stomps;
        let of = match self.raw() {
            Ok(r) => r,
            Err(f) => {
                self.stomps.wanted = false;
                return self.fault(f);
            }
        };
        let ready = match s.hear {
            Hear::With => s.wet.as_ref().filter(|w| w.0 == s.version && s.dry.as_ref().is_some_and(|d| d.0 == of.0)).map(|w| w.1.clone()),
            Hear::Without => s.dry.as_ref().filter(|d| d.0 == of.0).map(|d| d.1.clone()),
            Hear::Song => s.song.as_ref().filter(|d| d.0 == of.0).map(|d| d.1.clone()),
        };
        if let Some(c) = ready {
            self.stomps.wanted = false;
            let same = self.player.as_mut().filter(|p| p.deck == RIG && p.end == c.frames.len()).is_some_and(|p| p.swap(&c));
            if !same {
                self.player = None;
                match Player::start(RIG, &c, 0, c.frames.len()) {
                    Ok(p) => self.player = Some(p.around()),
                    Err(f) => self.fault(f),
                }
            }
            return;
        }
        if std::mem::replace(&mut self.stomps.making, true) {
            return;
        }
        let (rig, gap, v, song) = (self.rig(), self.gap(), self.stomps.version, self.stomps.hear == Hear::Song);
        let (dir, post) = (self.apart.open.as_ref().map(|o| o.dir.clone()).unwrap_or_default(), self.post.clone());
        std::thread::spawn(move || {
            let (of, raw) = of;
            if song {
                let made = match &of {
                    Of::Pattern(w) => crate::apart::own_sound(&w.0, &dir).map(level),
                    _ => Err(Fault::deck("Only a pattern has a song to compare with")),
                };
                return post(Event::Stomp(StompNews::Song(of, made)));
            }
            let made = match raw {
                Raw::Clip(c) => Ok(c),
                Raw::Pattern(w) => w.0.play(&shelf::folder(), w.1, (w.2, replay::NO_AMP), w.3).map(|c| Arc::new(level(c.0))),
            };
            post(Event::Stomp(StompNews::Sound(
                v,
                made.map(|c| {
                    let wet = rig.run(&c, gap, true);
                    (of, c, wet)
                }),
            )));
        });
    }

    pub fn stomp_news(&mut self, n: StompNews) {
        match n {
            StompNews::Sound(v, r) => {
                self.stomps.making = false;
                match r {
                    Err(f) => {
                        self.stomps.wanted = false;
                        self.fault(f);
                    }
                    Ok((of, dry, wet)) => {
                        self.stomps.dry = Some((of, dry));
                        // One for an older setting is still nearer than nothing, while a dial is turned.
                        self.stomps.wet = Some((v, wet.into()));
                        if std::mem::take(&mut self.stomps.wanted) || self.plays_rig() {
                            self.sound_rig();
                        }
                    }
                }
            }
            StompNews::Song(of, r) => {
                self.stomps.making = false;
                match r {
                    Err(f) => {
                        (self.stomps.wanted, self.stomps.hear) = (false, Hear::With);
                        self.fault(f);
                    }
                    Ok(c) => {
                        self.stomps.song = Some((of, c.into()));
                        if std::mem::take(&mut self.stomps.wanted) {
                            self.sound_rig();
                        }
                    }
                }
            }
            StompNews::Match(n, r) => {
                if self.stomps.matching.take_if(|m| *m == n).is_none() {
                    return;
                }
                match r {
                    Err(f) => self.fault(f),
                    Ok(f) if f.after >= f.before - 0.3 => {
                        self.stomps.said = format!("No pedals bring it nearer. A note is {:.0} dB unlike the song's.", f.before);
                    }
                    Ok(f) => {
                        self.stomps.said = format!("A note was {:.0} dB unlike the song's. With this board it is {:.0}.", f.before, f.after);
                        self.say(Origin::Deck, Level::Good, format!("Found: {}", pedals::text(&f.board)));
                        self.stomps.from = PATTERN;
                        self.set_board(&f.board, true);
                    }
                }
            }
        }
    }

    fn find_pedals(&mut self) {
        let a = &self.apart;
        // As the song plays it, whatever was changed since.
        let Some(p) = a.picked.and_then(|i| a.patterns.get(i)).map(|p| p.1.clone()).filter(|_| self.stomps.from == PATTERN) else {
            return self.fault(Fault::deck("Pick a pattern in TAKE APART first. Its song is what the pedals are matched to"));
        };
        if !can_match(p.kind) {
            return self.fault(Fault::deck("This works for guitars, bass, keys and other things with notes, not for drums or a voice"));
        }
        let (music, style, turn) = (a.music(), a.style, a.turn);
        let (dir, post) = (a.open.as_ref().map(|o| o.dir.clone()).unwrap_or_default(), self.post.clone());
        self.stomps.version += 1;
        let n = self.stomps.version;
        self.stomps.matching = Some(n);
        std::thread::spawn(move || {
            let work = || {
                let song = crate::apart::own_sound(&p, &dir)?;
                let dry = p.play(&shelf::folder(), music, (style, replay::NO_AMP), turn)?.0;
                let mut at: Vec<f32> = p.hits.iter().map(|h| h.at as f32 / p.steps as f32 * 60.0 / p.bpm).collect();
                at.sort_by(f32::total_cmp);
                at.dedup();
                at.retain(|t| *t + 0.42 < song.seconds().min(dry.seconds()));
                // A dozen say as much as a hundred, and sooner.
                let every = at.len().div_ceil(12).max(1);
                let at: Vec<f32> = at.into_iter().step_by(every).collect();
                pedals::fit(&dry.frames, &song.frames, &at, p.kind == Kind::Bass, 0.0)
                    .ok_or_else(|| Fault::deck("This pattern has too few notes to tell. Pick a longer one"))
            };
            post(Event::Stomp(StompNews::Match(n, work())));
        });
    }

    /// All of deck A, or what goes round, as it sounds now.
    fn whole_rig(&mut self, pad: bool) {
        let (rig, gap) = (self.rig(), self.gap());
        let from = self.stomps.from;
        let (_, raw) = match self.raw() {
            Ok(r) => r,
            Err(f) => return self.fault(f),
        };
        let raw = if from == 0 && !pad { Raw::Clip(self.decks[0].clip.clone()) } else { raw };
        let name = match from {
            0 => self.decks[0].name.trim_end_matches(".wav").to_string(),
            PATTERN => self.apart.now.as_ref().map_or(String::new(), |p| p.name.clone()),
            n => FROM[n].into(),
        };
        let name = format!("{name} WITH PEDALS");
        let Some(root) = self.project.as_ref().map(|p| p.root.clone()) else { return };
        let (bpm, post) = (self.bench.song.bpm, self.post.clone());
        let (own, long) = self.apart.now.as_ref().filter(|_| from == PATTERN).map_or((None, None), |p| (Some(p.bpm), Some(p.beats())));
        self.say(Origin::Deck, Level::Info, format!("{name}: a moment.."));
        std::thread::spawn(move || {
            let made = match raw {
                Raw::Clip(c) => Ok(c),
                Raw::Pattern(w) => w.0.play(&shelf::folder(), w.1, (w.2, replay::NO_AMP), w.3).map(|c| Arc::new(level(c.0))),
            };
            let made = made.map(|c| rig.run(&c, gap, from != 0));
            if !pad {
                return post(Event::Loaded(1, made.map(|c| (c, format!("{name}.wav").into()))));
            }
            let keep = |c: Clip| {
                let (beats, fits) = long.map_or_else(|| song::measure(&c, bpm), |b| (b, true));
                Ok((own, vec![New { name: name.clone(), file: song::keep(&root, &name, &c)?, beats, fits }]))
            };
            post(Event::Pads(made.and_then(keep)));
        });
    }

    pub fn stomp(&mut self, a: Stomp) {
        let mut b = self.board();
        match a {
            Stomp::From(i) => {
                let was = self.plays_rig();
                self.stomps.from = i.min(FROM.len() - 1);
                self.stomps.touch();
                (self.stomps.hear, self.stomps.said) = (Hear::With, String::new());
                if i > 1 {
                    self.tune();
                }
                if was {
                    self.player = None;
                    if self.raw().is_ok() {
                        self.sound_rig();
                    }
                }
            }
            Stomp::Play => {
                if self.player.take_if(|p| p.deck == RIG).is_none() {
                    if self.recorder.is_some() {
                        return self.fault(Fault::deck("Recording. Press STOP REC first"));
                    }
                    self.sound_rig();
                }
            }
            Stomp::Band => {
                self.player.take_if(|p| p.deck != SONG);
                self.make(Make::Play);
            }
            Stomp::Hear(h) => {
                self.stomps.hear = h;
                if self.recorder.is_none() {
                    self.sound_rig();
                }
            }
            Stomp::Match if self.stomps.matching.take().is_some() => self.stomps.said = "Stopped looking.".into(),
            Stomp::Match => self.find_pedals(),
            Stomp::Board(up) => {
                let all: Vec<String> = self.stomps.boards().iter().map(|b| b.1.to_string()).collect();
                let now = self.rig().board;
                let at = all.iter().position(|b| *b == now).map_or(0, |i| i + 1);
                let n = all.len() + 1;
                let to = (at + if up { 1 } else { n - 1 }) % n;
                let board = to.checked_sub(1).map_or(String::new(), |i| all[i].clone());
                self.set_rig(Rig { board, ..self.rig() }, true);
            }
            Stomp::Keep => {
                let text = pedals::text(&b);
                let mine = &self.stomps.mine;
                let name = (1..).map(|n| format!("MY BOARD {n}")).find(|n| mine.iter().all(|m| m.0 != *n)).unwrap_or_default();
                // Read again first: another desk may have saved one too.
                let mut all = std::fs::read_to_string(file()).unwrap_or_default();
                if !all.is_empty() && !all.ends_with('\n') {
                    all.push('\n');
                }
                all += &format!("{name} = {text}\n");
                match decks_core::write_file(&file(), all.as_bytes(), false) {
                    Ok(()) => {
                        self.open_boards();
                        self.say(Origin::Deck, Level::Good, format!("Saved as {name}. Give it a better name in {}", file().display()));
                    }
                    Err(e) => self.fault(Fault::deck(format!("Can't save the board: {e}"))),
                }
            }
            Stomp::Clear => self.set_rig(Rig::default(), true),
            Stomp::Undo => {
                if let Some((from, r)) = self.stomps.undo.pop() {
                    self.stomps.from = from;
                    self.set_rig(r, false);
                }
            }
            Stomp::Add(i) => {
                let Some(m) = MODELS.get(i) else { return };
                if b.len() >= MOST {
                    return self.fault(Fault::deck(format!("The board is full: {MOST} pedals. Take one off first")));
                }
                b.insert(place(&b, m), Pedal::new(m));
                self.set_board(&b, true);
            }
            Stomp::Box(_) | Stomp::Dial(..) => {}
            Stomp::Foot(i) => {
                if let Some(p) = b.get_mut(i) {
                    p.on = !p.on;
                    self.set_board(&b, true);
                }
            }
            Stomp::Left(i) if i > 0 && i < b.len() => {
                b.swap(i, i - 1);
                self.set_board(&b, true);
            }
            Stomp::Right(i) if i + 1 < b.len() => {
                b.swap(i, i + 1);
                self.set_board(&b, true);
            }
            Stomp::Left(_) | Stomp::Right(_) => {}
            Stomp::Off(i) => {
                if i < b.len() {
                    b.remove(i);
                    self.set_board(&b, true);
                }
            }
            Stomp::Deck => self.whole_rig(false),
            Stomp::Pad => self.whole_rig(true),
        }
    }

    /// Where everybody stands: name, how far back, how far to the side, and whether it is the one
    /// whose pedals are shown.
    pub fn on_stage(&self) -> Vec<(&'static str, f32, f32, bool)> {
        let from = self.stomps.from;
        if from < 2 {
            let r = self.rig();
            return vec![(FROM[from], r.back.unwrap_or(3.0), r.side, true)];
        }
        let one = |i: usize| {
            let r = self.bench.song.rig(i);
            (PLAYERS[i], r.back.unwrap_or(USUAL[i]), r.side, from == i + 2)
        };
        (0..PLAYERS.len()).filter(|i| *i < 4 || !self.bench.song.pads.is_empty() || from == i + 2).map(one).collect()
    }

    pub fn stand(&mut self, back: f32, side: f32, first: bool) {
        let half = |v: f32| (v * 5.0).round() / 5.0;
        self.set_rig(Rig { back: Some(half(back.clamp(0.0, 10.0))), side: half(side.clamp(-5.0, 5.0)), ..self.rig() }, first);
    }

    pub fn stomp_next(&self) -> (usize, String) {
        let s = &self.stomps;
        if s.matching.is_some() {
            return (1, "Trying pedals until a note unfolds as it does in the song. About a minute. You can go on meanwhile.".into());
        }
        if !s.said.is_empty() {
            return (2, format!("{} Compare it with THE SONG, then turn the dials by ear.", s.said));
        }
        if s.making {
            return (2, "A moment..".into());
        }
        if self.rig().is_idle() && !self.plays_rig() {
            return (1, "Choose what goes through the pedals and press PLAY. Then put pedals on the board, from the shelf below.".into());
        }
        if self.board().is_empty() {
            return (3, "Press a pedal on the shelf to put it on the board. The sound goes through them from left to right.".into());
        }
        (2, "Drag a dial up or down. The switch at the bottom turns a pedal off. Drag the player on the stage nearer or further away.".into())
    }

    pub fn stomp_status(&self) -> serde_json::Value {
        let rigs: serde_json::Map<_, _> = (0..PLAYERS.len())
            .map(|i| {
                let r = self.bench.song.rig(i);
                (PLAYERS[i].to_string(), serde_json::json!({ "pedals": r.board, "back": r.back, "side": r.side }))
            })
            .collect();
        rigs.into()
    }

    /// Claude changes a player: what they go through and where they stand.
    pub fn claude_rigs(&mut self, ask: &serde_json::Value) -> Result<(), Fault> {
        let Some(all) = ask.as_object() else { return Ok(()) };
        let mut new = Vec::new();
        for (name, v) in all {
            let i = PLAYERS.iter().position(|p| p.eq_ignore_ascii_case(name));
            let i = i.ok_or_else(|| Fault::deck(format!("There is no player called {name}. There are {}", PLAYERS.join(", "))))?;
            let mut r = self.bench.song.rig(i);
            if let Some(t) = v["pedals"].as_str() {
                r.board = match pedals::read(t) {
                    Some(b) => pedals::text(&b?),
                    None if t.trim().is_empty() => String::new(),
                    None => return Err(Fault::deck(format!("\"{t}\" has no pedal in it. They are written like {}", BOARDS[0].1))),
                };
            }
            if !v["back"].is_null() {
                r.back = v["back"].as_f64().map(|b| b.clamp(0.0, 10.0) as f32);
            }
            if let Some(s) = v["side"].as_f64() {
                r.side = s.clamp(-5.0, 5.0) as f32;
            }
            new.push((i, r));
        }
        for (i, r) in new {
            self.stomps.undo.push((i + 2, self.bench.song.rig(i)));
            self.bench.song.set_rig(i, r);
        }
        self.after_change();
        self.stomps.touch();
        Ok(())
    }
}

/// Where a new box goes: after the ones that usually come before it, so that it sounds right even
/// if one has never seen a pedal. It can be moved from there.
fn place(b: &Board, m: &pedals::Model) -> usize {
    use pedals::Sort::*;
    let rank = |s| match s {
        Shape => 0,
        Drive => 1,
        Amp => 2,
        Speaker => 3,
        Motion => 4,
        Wreck => 5,
        Space => 6,
    };
    b.iter().rposition(|p| rank(p.model.sort) <= rank(m.sort)).map_or(0, |i| i + 1)
}

pub fn can_match(k: Kind) -> bool {
    !matches!(k, Kind::Drums | Kind::Voice)
}

/// As loud as each other, or the louder one always seems the better one.
fn level(mut c: Clip) -> Clip {
    let g = 0.11 / decks_core::fx::strong(&c.frames).max(1e-5);
    let top = c.frames.iter().flatten().fold(0f32, |m, v| m.max(v.abs()));
    let g = g.min(0.95 / top.max(1e-5));
    c.frames.iter_mut().for_each(|f| *f = [f[0] * g, f[1] * g]);
    c
}

pub fn about(app: &App, a: Stomp) -> String {
    let b = app.board();
    let name = |i: usize| b.get(i).map_or("", |p| p.model.name);
    match a {
        Stomp::From(0) => "What is on deck A goes through the pedals: the cut, or 12 seconds from the line.".into(),
        Stomp::From(1) => "The pattern picked in TAKE APART, played on an instrument from your library.".into(),
        Stomp::From(i) => format!("The pedals and the place of {} in BUILD A SONG. They stay in the song.", FROM[i]),
        Stomp::Play => "Plays it round and round while you turn the dials. SPACE does the same.".into(),
        Stomp::Band => "Plays the song from BUILD A SONG, to hear this player among the others.".into(),
        Stomp::Hear(Hear::With) => "With the pedals, and from where the player stands.".into(),
        Stomp::Hear(Hear::Without) => "The bare sound, to compare.".into(),
        Stomp::Hear(Hear::Song) => "How the song itself sounds here, to compare. Only for a pattern.".into(),
        Stomp::Match => "Measures how a note unfolds in the song, then tries pedals and turns their dials until yours does the same. For a pattern from TAKE APART.".into(),
        Stomp::Board(_) => "Boards that are ready to use, and the ones you saved.".into(),
        Stomp::Keep => "Saves this board with its dials, so you can choose it for other sounds.".into(),
        Stomp::Clear => "Takes all the pedals off and puts the player back where they were. UNDO brings them back.".into(),
        Stomp::Undo => "Takes back the last change to the pedals or the place.".into(),
        Stomp::Add(i) => MODELS.get(i).map_or(String::new(), |m| m.does.into()),
        Stomp::Box(i) => b.get(i).map_or(String::new(), |p| p.model.does.into()),
        Stomp::Dial(i, k) => b.get(i).and_then(|p| Some((p.model.dials.get(k)?.0, p.dials.get(k)?))).map_or(String::new(), |(n, v)| {
            format!("{n} of {} is at {v:.1}. Drag up or down, or use the mouse wheel. SHIFT is finer. Double-click for where it was when new.", name(i))
        }),
        Stomp::Foot(i) => format!("Turns {} off or on. The light says which.", name(i)),
        Stomp::Left(i) => format!("Moves {} one place earlier. The order matters: an echo before a distortion is a mess, after it a hall.", name(i)),
        Stomp::Right(i) => format!("Moves {} one place later.", name(i)),
        Stomp::Off(i) => format!("Takes {} off the board.", name(i)),
        Stomp::Deck => "Puts it on deck B with the pedals on it, to cut or save. All of deck A, if that is what goes through.".into(),
        Stomp::Pad => "Puts it on a pad of BUILD A SONG as you hear it now.".into(),
    }
}

/// The page is turned: what goes round there stops, or nobody would know where to stop it.
pub fn silence(app: &mut App) {
    app.player.take_if(|p| p.deck == RIG);
    app.stomps.wanted = false;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut a = App::new("/nonexistent".into(), Arc::new(|_| {}));
        a.bench.tuning = true;
        a
    }

    #[test]
    fn pedals_are_stacked_moved_and_taken_off() {
        let mut a = app();
        let at = |n: &str| MODELS.iter().position(|m| m.name == n).unwrap();
        a.stomp(Stomp::Add(at("SPROING")));
        a.stomp(Stomp::Add(at("MARTIAL LAW")));
        a.stomp(Stomp::Add(at("VERMIN")));
        a.stomp(Stomp::Add(at("VERMIN")));
        let names = |a: &App| a.board().iter().map(|p| p.model.name).collect::<Vec<_>>();
        assert_eq!(names(&a), ["VERMIN", "VERMIN", "MARTIAL LAW", "SPROING"], "in the order they work best");
        a.stomp(Stomp::Right(2));
        a.stomp(Stomp::Off(0));
        assert_eq!(names(&a), ["VERMIN", "SPROING", "MARTIAL LAW"]);
        a.turn_dial(0, 0, 8.26, true);
        a.turn_dial(0, 0, 99.0, false);
        a.stomp(Stomp::Foot(1));
        assert_eq!(a.rig().board, "VERMIN 10 4 > (SPROING 4) > MARTIAL LAW 7 5 6 5");
        a.stomp(Stomp::Undo);
        a.stomp(Stomp::Undo);
        assert_eq!(a.board()[0].dials, [6.0, 4.0], "all of one turn of a dial");
        (0..20).for_each(|_| a.stomp(Stomp::Add(0)));
        assert_eq!(a.board().len(), MOST);
    }

    #[test]
    fn a_player_of_the_song_keeps_their_pedals_and_place() {
        let mut a = app();
        a.stomp(Stomp::From(3));
        a.stomp(Stomp::Board(true));
        a.stand(8.0, -2.0, true);
        assert_eq!(a.board_name(), "ZJUHM");
        assert_eq!(a.bench.song.rig(1), Rig { board: BOARDS[0].1.into(), back: Some(8.0), side: -2.0 });
        assert_eq!(a.on_stage()[1], ("BASS", 8.0, -2.0, true));
        a.make(Make::Undo);
        assert_eq!(a.bench.song.rig(1).back, Some(8.0), "UNDO of the blocks leaves the pedals alone");
        a.stomp(Stomp::Clear);
        assert!(a.bench.song.rigs.is_empty());
        let ask = serde_json::json!({ "lead": { "pedals": "vermin 9", "back": 7 } });
        a.claude_rigs(&ask).unwrap();
        assert_eq!(a.stomp_status()["LEAD"]["pedals"], "VERMIN 9 4");
        assert!(a.claude_rigs(&serde_json::json!({ "lead": { "pedals": "toaster" } })).is_err());
        assert!(a.claude_rigs(&serde_json::json!({ "triangle": {} })).is_err());
    }

    #[test]
    fn saved_boards_are_read_and_broken_ones_left_out() {
        let all = read_mine("my board 1 = VERMIN 7 4 > SPROING 3\nnonsense\nOTHER = TOASTER 4\n");
        assert_eq!(all, [("MY BOARD 1".to_string(), "VERMIN 7 4 > SPROING 3".to_string())]);
    }
}
