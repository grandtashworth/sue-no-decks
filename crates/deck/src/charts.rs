//! The songbook: chord charts, mostly from Band-in-a-Box, and guitar tabs, to look at, to put in another
//! key, and to have played by the desk's own band. The files stay where they are and as they are.

use crate::app::{App, Event};
use crate::editor::Editor;
use crate::pages::Page;
use crate::songbook::{self, Entry};
use crate::sound::Player;
use decks_core::audio::{Clip, Frame, RATE};
use decks_core::stretches::Players;
use decks_core::touch::Way;
use decks_core::{Fault, files, shelf};
use decks_score::chart::{self, Chart, FEELS, Feel};
use decks_score::gp::{self, Tab};
use decks_score::hands::Hands;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

/// The number of the player that this page has.
pub const CHART: usize = 2004;
pub const ROW: usize = 4;
/// Parts that have a key at the same time.
pub const PARTS: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Std {
    /// All of them, only charts, or only tabs.
    Kind(usize),
    /// An artist of the list, or a song of whoever is picked.
    Row(usize),
    /// Back to all the artists.
    Artists,
    /// The first artist with this letter.
    Letter(usize),
    /// A row of bars of the chart: the wheel moves it.
    Bar(usize),
    Key(bool),
    Speed(bool),
    Rounds(bool),
    Time,
    Feel(usize),
    Tune,
    /// A part of a tab, to look at.
    Part(usize),
    /// The parts after those that have a key now.
    More,
    Mute,
    Only,
    Play,
    Keep,
    Notes,
}

/// How a song is played. When anything is different it has to be played again.
#[derive(Clone, Debug, PartialEq)]
pub struct Wish {
    pub chart: Chart,
    pub up: i32,
    pub rounds: usize,
    pub tune: bool,
    pub tab: Option<Tabbed>,
}

/// A tab, and which of its parts is seen and which are left out.
#[derive(Clone, Debug, PartialEq)]
pub struct Tabbed {
    pub all: Arc<Tab>,
    /// The parts that play something.
    pub lines: Vec<usize>,
    pub seen: usize,
    pub quiet: Vec<usize>,
    order: Vec<usize>,
    clock: Vec<f32>,
    /// Where the music is at which moment.
    line: Vec<(f32, f32)>,
}

pub enum ChartNews {
    Found(Vec<Entry>),
    Heard(Arc<Live>, Result<Box<Made>, Fault>),
}

/// The band while it still learns a song. It looks here where somebody listens, and learns that first.
#[derive(Debug, Default)]
pub struct Live {
    pub stop: AtomicBool,
    pub at: AtomicUsize,
}

/// When each note of one player begins and ends, in seconds.
pub type Spans = Vec<(f32, f32)>;

/// A song as far as the band knows it.
pub struct Made {
    wish: Wish,
    clip: Arc<Clip>,
    /// How long one step is, and which of them can be heard already.
    step: f32,
    done: Vec<bool>,
    by: Vec<String>,
    /// Everyone who plays.
    pub who: Arc<Vec<(String, Spans)>>,
}

/// Where the music is at this moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Now {
    pub bar: usize,
    /// From 0 to 1 through the bar.
    pub part: f32,
    pub seconds: f32,
}

impl Made {
    fn whole(&self) -> bool {
        self.done.iter().all(|d| *d)
    }

    fn ready(&self, seconds: f32) -> bool {
        self.done.get((seconds / self.step) as usize).copied().unwrap_or(true)
    }
}

/// What to learn next, from one step up to another, for somebody who listens at step `at`: the first
/// that isn't there yet. The further that is away, the more at a time.
pub fn next(done: &[bool], at: usize, step: f32) -> Option<(usize, usize, f32)> {
    let n = done.len();
    let ahead = (0..n).find(|i| !done[(at + i) % n])?;
    let from = (at + ahead) % n;
    let seconds = ahead as f32 * step;
    let many = ((seconds * 0.8).clamp(5.0, 40.0) / step).ceil() as usize;
    let to = (from + 1..n.min(from + many)).find(|i| done[*i]).unwrap_or(n.min(from + many));
    Some((from, to, seconds))
}

/// How brightly somebody's light burns: brightest when a note begins, and out when nothing sounds.
pub fn glow(all: &Spans, at: f32) -> f32 {
    let i = all.partition_point(|n| n.0 <= at);
    let Some(last) = i.checked_sub(1).map(|i| all[i].0) else { return 0.0 };
    // A long note can still sound under shorter ones that came later.
    let end = all[i.saturating_sub(12)..i].iter().map(|n| n.1).fold(0f32, f32::max);
    let fresh = (-(at - last) * 7.0).exp() * 0.6;
    if end > at { 0.4 + fresh } else { (fresh.max(0.4) * (1.0 - (at - end) / 0.18)).max(0.0) }
}

/// Somebody whose songs are in the list, and which those are, by their place in all of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Artist {
    /// The same for every way to write the name.
    key: String,
    pub name: String,
    pub songs: Vec<usize>,
}

pub const NOBODY: &str = "WITHOUT A NAME";
pub const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";

#[derive(Default)]
pub struct Charts {
    pub all: Vec<Entry>,
    /// What is searched of every song, and who it is by.
    words: Vec<(String, String)>,
    pub artists: Vec<Artist>,
    /// Whose songs are shown, and how far down their name was in the list.
    who: Option<(String, usize)>,
    pub kind: usize,
    pub looking: bool,
    asked: bool,
    pub search: Editor,
    pub scroll: usize,
    /// How many rows of bars are above the first one shown.
    pub down: usize,
    pub picked: Option<PathBuf>,
    pub now: Option<Wish>,
    pub made: Option<Made>,
    /// What the band is learning now.
    live: Option<(Wish, Arc<Live>)>,
    /// From where somebody waits to hear it, in seconds.
    play: Option<f32>,
    keep: bool,
}

/// Where a name stands in the list: The Beatles are with the B.
fn sorted_as(name: &str) -> String {
    let n = name.to_lowercase();
    let n = n.trim_start_matches(|c: char| !c.is_alphanumeric());
    n.strip_prefix("the ").unwrap_or(n).into()
}

impl Charts {
    /// Nobody needs what the band is learning any more.
    fn rest(&mut self) {
        if let Some((_, live)) = self.live.take() {
            live.stop.store(true, Relaxed);
        }
    }

    /// Whoever is picked, or the only one that fits what is searched.
    pub fn artist(&self) -> Option<&Artist> {
        match &self.who {
            Some(w) => self.artists.iter().find(|a| a.key == w.0),
            None if self.artists.len() == 1 => self.artists.first(),
            None => None,
        }
    }

    /// How many rows the list has now.
    pub fn rows(&self) -> usize {
        self.artist().map_or(self.artists.len(), |a| a.songs.len())
    }

    /// Look again which songs fit, after the list or the search is different.
    pub fn sift(&mut self) {
        if self.words.len() != self.all.len() {
            self.words = self.all.iter().map(Entry::words).zip(songbook::whose(&self.all)).collect();
        }
        let want: Vec<String> = self.search.text.split_whitespace().map(str::to_lowercase).collect();
        let kind = |e: &Entry| self.kind == 0 || e.tab == (self.kind == 2);
        let mut by: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, (e, w)) in self.all.iter().zip(&self.words).enumerate() {
            if kind(e) && want.iter().all(|x| w.0.contains(x)) {
                by.entry(&w.1).or_default().push(i);
            }
        }
        let small = |i: &usize| self.all[*i].title.to_lowercase();
        let mut all: Vec<(String, Artist)> = by
            .into_iter()
            .map(|(key, mut songs)| {
                songs.sort_by_cached_key(small);
                // As most of them write it.
                let mut names: HashMap<&str, usize> = HashMap::new();
                songs.iter().for_each(|i| *names.entry(&self.all[*i].artist).or_default() += 1);
                let name = names.into_iter().max_by_key(|n| (n.1, !n.0.contains(','), std::cmp::Reverse(n.0))).map_or("", |n| n.0);
                let name = if key.is_empty() { NOBODY } else { name };
                (sorted_as(name), Artist { key: key.into(), name: name.into(), songs })
            })
            .collect();
        // Whoever has no name comes last.
        all.sort_by(|a, b| (a.1.key.is_empty(), &a.0).cmp(&(b.1.key.is_empty(), &b.0)));
        self.artists = all.into_iter().map(|a| a.1).collect();
        if self.who.as_ref().is_some_and(|w| !self.artists.iter().any(|a| a.key == w.0)) {
            self.who = None;
        }
        self.scroll = 0;
    }

    pub fn waits(&self) -> bool {
        self.play.is_some() || self.keep
    }

    pub fn show(&mut self, file: &Path) {
        self.now = open(file);
    }

    /// Something to look at, without any songs here.
    pub fn demo(&mut self) {
        let one = |t: &str, by: &str, tab| Entry {
            title: t.into(),
            artist: by.into(),
            file: t.into(),
            facts: if tab { "3 PARTS" } else { "Bb MAJOR, TUNE" }.into(),
            tab,
        };
        self.all = vec![
            one("A Song With A Name That Is Longer Than Its Tune And Goes On", "The Harbour Band", false),
            one("Harbour Blues", "Harbour Band, The", true),
            one("Cold Water", "Anybody", true),
        ];
        self.sift();
        let mut c = chart::sample();
        c.title = self.all[0].title.clone();
        self.picked = Some(self.all[0].file.clone());
        self.now = Some(Wish { rounds: 2, up: 0, tune: true, chart: c, tab: None });
        self.asked = true;
    }
}

impl Tabbed {
    /// Which of the parts that play is seen.
    pub fn place(&self) -> usize {
        self.lines.iter().position(|l| *l == self.seen).unwrap_or(0)
    }

    /// Only the part that is seen is heard.
    pub fn only(&self) -> bool {
        self.lines.len() > 1 && self.lines.iter().all(|l| self.quiet.contains(l) != (*l == self.seen))
    }

    pub fn name(&self, line: usize) -> String {
        let l = &self.all.lines[line];
        match l.name.trim() {
            "" if l.drums => "DRUMS".into(),
            "" => format!("PART {}", line + 1),
            n => n.to_uppercase(),
        }
    }
}

impl Wish {
    fn new(chart: Chart) -> Wish {
        Wish { up: 0, rounds: chart.rounds.min(2), tune: !chart.tune.is_empty(), chart, tab: None }
    }

    pub fn of_tab(t: Tab) -> Wish {
        let chart = Chart { title: t.title.clone(), bpm: t.bpm, ..Chart::default() };
        let lines: Vec<usize> = (0..t.lines.len()).filter(|i| t.lines[*i].bars.iter().flatten().any(|s| !s.notes.is_empty())).collect();
        let order = t.order();
        let tab = Tabbed {
            clock: t.clock(&order),
            line: t.line(&order),
            order,
            seen: lines.first().copied().unwrap_or(0),
            lines,
            quiet: vec![],
            all: t.into(),
        };
        Wish { up: 0, rounds: 1, tune: true, chart, tab: Some(tab) }
    }

    /// How many bars there are to look at.
    pub fn bars(&self) -> usize {
        self.tab.as_ref().map_or(self.chart.bars.len(), |t| t.all.bars.len())
    }

    /// The key, or how far a tab was moved.
    pub fn key(&self) -> String {
        match (&self.tab, self.up) {
            (None, _) => self.sheet().key_name(),
            (_, 0) => "AS WRITTEN".into(),
            // The shorter way round.
            (_, n) => format!("{:+} HALF NOTES", if n > 6 { n - 12 } else { n }),
        }
    }

    fn song(&self) -> Result<decks_score::Song, Fault> {
        let Some(t) = &self.tab else { return Ok(self.sheet().song(self.rounds, self.tune)) };
        let mut song = t.all.song(if self.up > 6 { self.up - 12 } else { self.up });
        let mut lines = t.lines.iter();
        song.parts.retain(|_| lines.next().is_none_or(|l| !t.quiet.contains(l)));
        if song.parts.is_empty() {
            return Err(Fault::deck("Every part is muted. Let one of them play"));
        }
        let by = t.all.bpm / self.chart.bpm;
        song.beats.iter_mut().for_each(|b| *b *= by);
        song.parts.iter_mut().flat_map(|p| &mut p.notes).for_each(|n| (n.start, n.end) = (n.start * by, n.end * by));
        Ok(song)
    }

    /// The tab as people play it, at the speed that is asked for.
    fn band(&self, t: &Tabbed) -> (decks_score::Song, Vec<Hands>) {
        let (mut song, mut hands) = t.all.band(if self.up > 6 { self.up - 12 } else { self.up }, &t.quiet);
        let by = t.all.bpm / self.chart.bpm;
        song.beats.iter_mut().for_each(|b| *b *= by);
        song.parts.iter_mut().flat_map(|p| &mut p.notes).for_each(|n| (n.start, n.end) = (n.start * by, n.end * by));
        for d in hands.iter_mut().flat_map(|h| &mut h.did) {
            d.at *= by;
            d.path.iter_mut().for_each(|p| p.0 *= by);
        }
        (song, hands)
    }

    /// The chart as it is asked for.
    pub fn sheet(&self) -> Chart {
        self.chart.moved(self.up)
    }

    /// The desk's own band plays it, on the recorded instruments whose licence is known.
    fn learn(&self, live: &Live, mut each: impl FnMut(Made)) -> Result<(), Fault> {
        let (music, style, effects) = match self.chart.feel {
            Feel::Swing => ("JAZZ", "JAZZ", "SMALL ROOM"),
            Feel::Bossa => ("JAZZ", "BOSSA NOVA", "SMALL ROOM"),
            Feel::Ballad => ("JAZZ", "ROMANTIC", "BIG HALL"),
            Feel::Straight => ("POP", "POP", "SMALL ROOM"),
            Feel::Calm => ("FOLK", "LULLABY", "BIG HALL"),
        };
        let song = self.song()?;
        let mut band = match &self.tab {
            Some(t) => {
                let (song, hands) = self.band(t);
                Players::of_tab(&song, &hands, &shelf::folder(), Way { style: "POP", effects: "SMALL ROOM", ..Way::default() })?
            }
            None => Players::new(&song, &shelf::folder(), music, Way { style, effects, ..Way::default() })?,
        };
        let who = Arc::new(self.who(&song));
        let mut tape: Vec<Frame> = vec![[0.0; 2]; (band.long * RATE as f32) as usize];
        let mut done = vec![false; (band.long / band.step).ceil() as usize];
        // Two are left for the desk itself and for the sound.
        let most = std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(2)).clamp(1, 6);
        loop {
            let at = (live.at.load(Relaxed) as f32 / RATE as f32 / band.step) as usize;
            let Some((from, to, ahead)) = next(&done, at.min(done.len() - 1), band.step) else { return Ok(()) };
            // Once there is enough to listen to, the computer has a rest.
            if !band.play(from, to, &mut tape, if ahead > 20.0 { most.min(3) } else { most }, &live.stop)? {
                return Ok(());
            }
            done[from..to].fill(true);
            // Where it is too much all of it steps back for a moment. Rounding the tops off would roughen everyone.
            let mut clip = Clip { frames: tape.clone() };
            clip.louder(0.0);
            each(Made { wish: self.clone(), clip: Arc::new(clip), step: band.step, done: done.clone(), by: band.credits(), who: who.clone() });
        }
    }

    /// Everyone who plays, and when. Whoever is muted has no notes.
    fn who(&self, song: &decks_score::Song) -> Vec<(String, Spans)> {
        let spans = |p: &decks_score::Part| {
            let mut all: Spans = p.notes.iter().map(|n| (n.start, n.end)).collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            all
        };
        let mut parts = song.parts.iter();
        match &self.tab {
            None => parts.map(|p| (p.name.to_uppercase(), spans(p))).collect(),
            Some(t) => t.lines.iter().map(|l| (t.name(*l), if t.quiet.contains(l) { vec![] } else { parts.next().map_or(vec![], spans) })).collect(),
        }
    }

    /// Whether it would sound the same: which part is looked at doesn't matter.
    fn like(&self, other: &Wish) -> bool {
        let mut other = other.clone();
        if let (Some(a), Some(b)) = (&self.tab, &mut other.tab) {
            b.seen = a.seen;
        }
        *self == other
    }

    /// Where the music is after so many seconds.
    pub fn now(&self, seconds: f32) -> Option<Now> {
        let (place, order) = match &self.tab {
            Some(t) => {
                let there = seconds * self.chart.bpm / t.all.bpm;
                let i = t.line.partition_point(|p| p.0 <= there + 1e-3).checked_sub(1)?;
                let (a, b) = (t.line[i], *t.line.get(i + 1)?);
                (a.1 + (b.1 - a.1) * ((there - a.0) / (b.0 - a.0).max(1e-6)).clamp(0.0, 0.999), t.order.clone())
            }
            None => (seconds * self.chart.bpm / 60.0 / self.chart.time as f32, self.chart.order(self.rounds)),
        };
        Some(Now { bar: *order.get(place as usize)?, part: place.fract(), seconds })
    }

    /// When this bar is heard for the first time, in seconds.
    fn when(&self, bar: usize) -> Option<f32> {
        Some(match &self.tab {
            Some(t) => t.clock[t.order.iter().position(|b| *b == bar)?] * t.all.bpm / self.chart.bpm,
            None => (self.chart.order(self.rounds).iter().position(|b| *b == bar)? * self.chart.time) as f32 * 60.0 / self.chart.bpm,
        })
    }
}

fn open(file: &Path) -> Option<Wish> {
    let small = std::fs::metadata(file).is_ok_and(|m| m.len() < 8_000_000);
    let b = std::fs::read(file).ok().filter(|_| small)?;
    if songbook::tab(file)? { gp::read(&b).map(Wish::of_tab) } else { chart::read(&b).map(Wish::new) }
}

impl App {
    pub fn open_charts(&mut self) {
        // Tests don't look through the computer they run on.
        if self.charts.asked || cfg!(test) {
            return;
        }
        (self.charts.asked, self.charts.looking) = (true, true);
        let (book, project) = (decks_core::shared("songbook"), self.project.as_ref().map(|p| p.root.clone()));
        let post = self.post.clone();
        std::thread::spawn(move || post(Event::Chart(ChartNews::Found(songbook::look(&book, project.as_deref())))));
    }

    pub fn hush_chart(&mut self) {
        self.charts.play = None;
        self.player.take_if(|p| p.deck == CHART);
    }

    pub fn plays_chart(&self) -> Option<usize> {
        self.player.as_ref().filter(|p| p.deck == CHART).map(Player::at)
    }

    /// Where the music is that comes out of the speakers now. The sound card is given it a little earlier.
    pub fn chart_now(&self) -> Option<Now> {
        let p = self.player.as_ref().filter(|p| p.deck == CHART)?;
        self.charts.made.as_ref()?.wish.now((p.at() as f32 / RATE as f32 - p.late()).max(0.0))
    }

    /// Where in the song as it is wanted now somebody listens, when it is still heard as it was.
    fn chart_at(&self) -> Option<f32> {
        let at = self.plays_chart()? as f32 / RATE as f32;
        let (was, now) = (&self.charts.made.as_ref()?.wish, self.charts.now.as_ref()?);
        Some(at * was.chart.bpm / now.chart.bpm)
    }

    /// Do what is waited for, as far as the band knows the song. If it doesn't, it begins to learn it.
    fn next_chart(&mut self) {
        let c = &mut self.charts;
        let Some(now) = c.now.clone() else { return };
        if let Some(m) = c.made.as_ref().filter(|m| m.wish.like(&now))
            && let Some(t) = c.play.take_if(|t| m.ready(*t))
        {
            let clip = m.clip.clone();
            let at = ((t * RATE as f32) as usize).min(clip.frames.len().saturating_sub(1));
            self.player = None;
            match Player::over(CHART, &clip, at) {
                Ok(p) => self.player = Some(p),
                Err(f) => self.fault(f),
            }
        }
        let c = &mut self.charts;
        if let Some(m) = c.made.as_ref().filter(|m| c.keep && m.whole() && m.wish.like(&now)) {
            c.keep = false;
            let (clip, by) = (m.clip.clone(), m.by.clone());
            if let Err(f) = self.keep_chart(&now, &clip, &by) {
                self.fault(f);
            }
        }
        let c = &mut self.charts;
        if !c.waits() {
            return;
        }
        let at = (c.play.unwrap_or(0.0) * RATE as f32) as usize;
        if let Some((_, live)) = c.live.as_ref().filter(|l| l.0.like(&now)) {
            if c.play.is_some() {
                live.at.store(at, Relaxed);
            }
            return;
        }
        c.rest();
        let live = Arc::new(Live { at: at.into(), ..Live::default() });
        c.live = Some((now.clone(), live.clone()));
        let post = self.post.clone();
        std::thread::spawn(move || {
            let r = now.learn(&live, |m| post(Event::Chart(ChartNews::Heard(live.clone(), Ok(m.into())))));
            if let Err(f) = r {
                post(Event::Chart(ChartNews::Heard(live.clone(), Err(f))));
            }
        });
    }

    /// The band learns first what is heard next, and if it was too slow the music waits for it.
    pub fn tick_chart(&mut self) {
        let Some(at) = self.plays_chart() else { return };
        let c = &self.charts;
        let Some(m) = &c.made else { return };
        if m.whole() {
            return;
        }
        let ready = m.ready(at as f32 / RATE as f32 + 0.05);
        if let Some((_, live)) = c.live.as_ref().filter(|l| l.0.like(&m.wish)) {
            live.at.store(at, Relaxed);
        }
        if !ready {
            let at = self.chart_at();
            self.player = None;
            self.charts.play = at;
            self.next_chart();
        }
    }

    fn chart_name(w: &Wish) -> String {
        if w.tab.is_some() {
            return format!("{} (band)", w.chart.title);
        }
        let feel = FEELS.iter().find(|f| f.0 == w.chart.feel).map_or("", |f| f.1);
        let key = w.key();
        let (note, mode) = key.split_once(' ').unwrap_or((&key, ""));
        format!("{} ({note} {}, {})", w.chart.title, mode.to_lowercase(), feel.to_lowercase())
    }

    fn chart_root(&self) -> Result<PathBuf, Fault> {
        self.project.as_ref().map(|p| p.root.clone()).ok_or_else(|| Fault::deck("There is no project open"))
    }

    fn keep_chart(&mut self, w: &Wish, clip: &Arc<Clip>, by: &[String]) -> Result<(), Fault> {
        let title = App::chart_name(w);
        let path = files::free(&self.chart_root()?.join("takes"), &files::safe_name(&title), ".wav");
        // As loud as a file can be, because it stands by itself.
        let mut clip = Clip::clone(clip);
        clip.normalise(0..clip.frames.len());
        clip.save(&path)?;
        self.deck_says(format!("The sounds are by {}. The song has its own writers: ask before you publish it", by.join(", ")));
        self.made(&path, title, clip);
        Ok(())
    }

    /// The notes of every player as a MIDI file in the project, for the instruments on PLUGINS.
    fn chart_notes(&mut self) -> Result<(), Fault> {
        let Some(w) = self.charts.now.clone() else { return Ok(()) };
        let path = files::free(&self.chart_root()?.join("midi"), &files::safe_name(&App::chart_name(&w)), ".mid");
        std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).map_err(Fault::deck)?;
        let notes = decks_score::midi(&w.song()?);
        decks_core::write_file(&path, &notes, false).map_err(Fault::deck)?;
        self.deck_says(format!("The notes of {} are on PLUGINS now, for every player by itself: pick an instrument there", w.chart.title));
        Ok(())
    }

    pub fn chart(&mut self, a: Std) {
        if let Std::Kind(k) = a {
            self.charts.kind = k;
            return self.charts.sift();
        }
        if let Std::Letter(l) = a {
            let c = &mut self.charts;
            let from = &LETTERS[l.min(25)..=l.min(25)].to_lowercase();
            c.scroll = c.artists.iter().position(|a| !a.key.is_empty() && sorted_as(&a.name).as_str() >= from.as_str()).unwrap_or(c.scroll);
            return;
        }
        if a == Std::Artists {
            let c = &mut self.charts;
            if c.who.is_none() && c.artists.len() == 1 {
                // It was the only one that fits, so everyone means without the search.
                c.search.set("");
                c.sift();
            }
            c.scroll = c.who.take().map_or(0, |w| w.1);
            return;
        }
        if let Std::Row(i) = a {
            let c = &mut self.charts;
            let row = c.scroll.min(c.rows().saturating_sub(1)) + i;
            let Some(by) = c.artist() else {
                let Some(key) = c.artists.get(row).map(|a| a.key.clone()) else { return };
                (c.who, c.scroll) = (Some((key, c.scroll)), 0);
                return;
            };
            let Some(e) = by.songs.get(row).map(|k| c.all[*k].clone()) else { return };
            if c.picked.as_ref() == Some(&e.file) {
                return;
            }
            self.hush_chart();
            let Some(mut wish) = open(&e.file) else {
                return self.fault(Fault::deck(format!("{} can't be read any more", e.file.display())));
            };
            wish.chart.title = if e.artist.is_empty() { e.title } else { format!("{} by {}", e.title, e.artist) };
            let c = &mut self.charts;
            c.rest();
            (c.picked, c.now, c.made, c.down, c.keep) = (Some(e.file), Some(wish), None, 0, false);
            return;
        }
        let runs = self.plays_chart().is_some() || self.charts.play.is_some();
        let Some(w) = &mut self.charts.now else {
            return self.fault(Fault::deck("Pick a song in the list first"));
        };
        match a {
            Std::Kind(_) | Std::Row(_) | Std::Artists | Std::Letter(_) => return,
            Std::Bar(k) => {
                let Some(t) = w.when(k) else { return };
                if self.recorder.is_some() {
                    return self.fault(Fault::deck("Recording. Press STOP first"));
                }
                self.charts.play = Some(t);
                return self.next_chart();
            }
            Std::Part(i) => {
                if let Some(t) = &mut w.tab {
                    t.seen = t.lines.get(i).copied().unwrap_or(t.seen);
                }
                return;
            }
            Std::More => {
                if let Some(t) = &mut w.tab {
                    let next = (t.place() / PARTS + 1) * PARTS;
                    t.seen = t.lines.get(next).or(t.lines.first()).copied().unwrap_or(0);
                }
                return;
            }
            Std::Mute => {
                let Some(t) = &mut w.tab else { return };
                if t.quiet.contains(&t.seen) { t.quiet.retain(|q| *q != t.seen) } else { t.quiet.push(t.seen) }
            }
            Std::Only => {
                let Some(t) = &mut w.tab else { return };
                let rest: Vec<usize> = t.lines.iter().copied().filter(|l| *l != t.seen).collect();
                t.quiet = if t.only() { vec![] } else { rest };
            }
            Std::Key(up) => w.up = (w.up + if up { 1 } else { 11 }) % 12,
            Std::Speed(up) => w.chart.bpm = (w.chart.bpm + if up { 4.0 } else { -4.0 }).clamp(30.0, 320.0),
            Std::Rounds(up) => w.rounds = if up { (w.rounds + 1).min(8) } else { (w.rounds - 1).max(1) },
            Std::Time => w.chart.time = if w.chart.time == 3 { 4 } else { 3 },
            Std::Feel(i) => w.chart.feel = FEELS[i.min(FEELS.len() - 1)].0,
            Std::Tune => w.tune = !w.tune && !w.chart.tune.is_empty(),
            Std::Play => {
                if runs {
                    return self.hush_chart();
                }
                if self.recorder.is_some() {
                    return self.fault(Fault::deck("Recording. Press STOP first"));
                }
                self.charts.play = Some(0.0);
                return self.next_chart();
            }
            Std::Keep => {
                self.charts.keep = true;
                return self.next_chart();
            }
            Std::Notes => {
                if let Err(f) = self.chart_notes() {
                    self.fault(f);
                }
                return;
            }
        }
        // Something is different. The old one is heard until the band knows the new one from here on.
        if runs {
            self.charts.play = self.chart_at().or(self.charts.play);
            self.next_chart();
        }
    }

    pub fn chart_news(&mut self, n: ChartNews) {
        match n {
            ChartNews::Found(all) => {
                (self.charts.all, self.charts.looking) = (all, false);
                self.charts.words.clear();
                self.charts.sift();
            }
            ChartNews::Heard(live, r) => {
                // From somebody who was sent home already.
                if !self.charts.live.as_ref().is_some_and(|l| Arc::ptr_eq(&l.1, &live)) {
                    return;
                }
                let made = match r {
                    Ok(m) => *m,
                    Err(f) => {
                        self.charts.rest();
                        self.charts.keep = false;
                        self.hush_chart();
                        return self.fault(f);
                    }
                };
                if made.whole() {
                    self.charts.live = None;
                }
                let same = self.charts.made.as_ref().is_some_and(|m| m.wish.like(&made.wish));
                if let Some(at) = self.chart_at() {
                    // More of what is heard, or what is heard has to become the new one.
                    let on = same && self.player.as_mut().is_some_and(|p| p.swap(&made.clip));
                    if !on {
                        self.charts.play = Some(at);
                    }
                } else if self.page != Page::Songbook {
                    self.charts.play = None;
                }
                // Letting go of the old one is quick here: the player keeps it as long as it needs it.
                self.charts.made = Some(made);
                self.next_chart();
            }
        }
    }

    pub fn chart_next(&self) -> (usize, String) {
        let c = &self.charts;
        let Some(w) = &c.now else {
            return match (c.looking, c.all.is_empty()) {
                (true, _) => (1, "Reading the songs. That takes a few seconds the first time.".into()),
                (_, true) => {
                    (1, "There are no songs here. Put chord charts (.SG1, .MGU ..) or tabs (.GP3, .GP4, .GTP) in your project's folder.".into())
                }
                _ => match c.artist() {
                    Some(a) => (1, format!("{}: {} here. Pick one.", a.name, songs(a.songs.len()))),
                    None => (1, format!("Pick one of {} artists, or type a title or a name.", c.artists.len())),
                },
            };
        };
        if c.waits() && self.plays_chart().is_none() {
            return (3, format!("The band is learning {}.", w.chart.title));
        }
        if self.plays_chart().is_some() {
            return (
                3,
                "The line goes along with the music, and everyone has a light. Press a bar to hear it from there. KEEP IT when you like it.".into(),
            );
        }
        (3, format!("Press PLAY and the band plays {}, {}.", w.chart.title, w.key()))
    }
}

/// So many songs, in words.
pub fn songs(n: usize) -> String {
    if n == 1 { "1 song".into() } else { format!("{n} songs") }
}

pub fn about(app: &App, a: Std) -> String {
    let c = &app.charts;
    let part = c.now.as_ref().and_then(|w| w.tab.as_ref());
    match a {
        Std::Kind(k) => [
            "Chord charts and tabs together.",
            "Only chord charts: the chords of a song, and often its tune.",
            "Only tabs: every note of every instrument, string by string.",
        ][k.min(2)]
        .into(),
        Std::Part(i) => {
            part.and_then(|t| Some(format!("Shows what {} plays.", t.name(*t.lines.get(i)?)))).unwrap_or_else(|| "A part of the song.".into())
        }
        Std::More => "The other parts of this song.".into(),
        Std::Mute => part.map_or(String::new(), |t| {
            format!("The band plays without {}, so that you can play it yourself. Press again to have it back.", t.name(t.seen))
        }),
        Std::Only => part.map_or(String::new(), |t| format!("Only {} is heard, to learn it. Press again for everyone.", t.name(t.seen))),
        Std::Artists => "Back to the list of artists.".into(),
        Std::Letter(l) => format!("Goes to the artists with {}.", &LETTERS[l.min(25)..=l.min(25)]),
        Std::Row(i) if c.artist().is_none() => match c.artists.get(c.scroll + i) {
            Some(a) => format!("{}: {} here. Press to see them.", a.name, songs(a.songs.len())),
            None => "An artist of the list.".into(),
        },
        Std::Row(i) => match c.artist().and_then(|a| a.songs.get(c.scroll + i)).map(|k| &c.all[*k]) {
            Some(e) => format!(
                "{}{}. {}: {}.",
                e.title,
                if e.artist.is_empty() { String::new() } else { format!(" by {}", e.artist) },
                if e.tab { "A guitar tab" } else { "A chord chart" },
                e.facts.to_lowercase()
            ),
            None => "A song of the list.".into(),
        },
        Std::Bar(i) => format!("Bar {}. Press it to hear the song from here. Turn the wheel to see the rest.", i + 1),
        Std::Key(up) => format!("Half a note {}: the chords, the tune and the band all go along.", if up { "higher" } else { "lower" }),
        Std::Speed(up) => format!("Four beats a minute {}.", if up { "faster" } else { "slower" }),
        Std::Rounds(up) => format!("Goes round the chorus once {}.", if up { "more" } else { "less" }),
        Std::Time => "Three beats in a bar, or four. The files don't always say it, so change it if it sounds wrong.".into(),
        Std::Feel(i) => [
            "A walking bass and a ride cymbal.",
            "Soft and even, from Brazil.",
            "Slow, with one chord held at a time.",
            "Even eighths, as in rock and pop.",
            "Strings, a harp and a low bass, without drums. For quiet and focus; slow it down as well.",
        ][i.min(4)]
        .into(),
        Std::Tune => match &c.now {
            Some(w) if w.chart.tune.is_empty() => {
                "There is only an accompaniment in this file. Another one of the same name may have the tune.".into()
            }
            _ => "The tune on a flute, or only the band, to play over it yourself.".into(),
        },
        Std::Play => "The desk's own band plays it. The rest is learned while you listen. Space does the same.".into(),
        Std::Keep => "Saves what the band plays as a new file in the project's takes, and puts it in your player.".into(),
        Std::Notes => "Writes the notes of every player as MIDI into your project. The instruments on PLUGINS can play them.".into(),
    }
}

/// `sue-no-decks chart FILE [OUT.wav] [--feel CALM] [--up 3] [--rounds 2] [--no-tune]`
pub fn command(args: &[String]) -> Result<(), Fault> {
    let how = "sue-no-decks chart FILE [OUT.wav] [--feel SWING|BOSSA|BALLAD|STRAIGHT|CALM] [--up HALF-NOTES] [--rounds N] [--bpm N] [--no-tune]";
    let bad = |a: &str| Fault::deck(format!("I don't understand {a}. {how}"));
    let mut rest = args.iter();
    let file = rest.next().ok_or_else(|| Fault::deck(how))?;
    let mut w = open(file.as_ref()).ok_or_else(|| Fault::deck(format!("{file} isn't a chart or a tab that I can read")))?;
    let mut to = None;
    while let Some(a) = rest.next() {
        let mut value = || rest.next().ok_or_else(|| bad(a));
        match a.as_str() {
            "--feel" => {
                let v = value()?;
                w.chart.feel = FEELS.iter().find(|f| f.1.eq_ignore_ascii_case(v)).ok_or_else(|| bad(v))?.0;
            }
            "--up" => w.up = value()?.parse::<i32>().map_err(|_| bad(a))?,
            "--rounds" => w.rounds = value()?.parse::<usize>().map_err(|_| bad(a))?.clamp(1, 40),
            "--bpm" => w.chart.bpm = value()?.parse::<f32>().map_err(|_| bad(a))?.clamp(30.0, 320.0),
            "--no-tune" => w.tune = false,
            f if to.is_none() && !f.starts_with("--") => to = Some(PathBuf::from(f)),
            _ => return Err(bad(a)),
        }
    }
    let c = w.sheet();
    println!("{}: {}, {} beats a minute", c.title, w.key(), c.bpm);
    for l in w.tab.iter().flat_map(|t| t.lines.iter().map(|l| t.name(*l))) {
        println!("  {l}");
    }
    for (i, row) in c.bars.chunks(4).enumerate() {
        let bar = |b: &[Option<chart::Chord>; 4]| format!("{:<18}", b[..c.time].iter().flatten().map(|x| c.name(*x)).collect::<Vec<_>>().join(" "));
        println!("{:>4} | {}", i * 4 + 1, row.iter().map(bar).collect::<Vec<_>>().join("| "));
    }
    if let Some(to) = to {
        let begun = std::time::Instant::now();
        let mut last = None;
        w.learn(&Live::default(), |m| {
            println!("{:.1} s: {:.0} seconds can be heard", begun.elapsed().as_secs_f32(), m.done.iter().filter(|d| **d).count() as f32 * m.step);
            last = Some(m);
        })?;
        let (clip, by) = last.map(|m| (m.clip, m.by)).ok_or_else(|| Fault::deck("There are no notes in it"))?;
        clip.save(&to)?;
        println!("{:.0} seconds in {}\nThe sounds are by {}", clip.seconds(), to.display(), by.join(", "));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_is_changed_and_its_notes_are_kept() {
        let root = std::env::temp_dir().join(format!("decks-chart-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut a = App::new(root.clone(), Arc::new(|_| {}));
        a.chart(Std::Play);
        assert!(a.charts.live.is_none() && a.console.last().unwrap().text.contains("Pick a song"));
        a.project = Some(decks_core::project::Project::create(&root).unwrap());
        a.charts.demo();
        // By artist first, however the name is written, and then their songs.
        let names = |a: &App| a.charts.artists.iter().map(|x| (x.name.clone(), x.songs.len())).collect::<Vec<_>>();
        assert_eq!(names(&a), [("Anybody".into(), 1), ("The Harbour Band".into(), 2)]);
        assert!(a.charts.artist().is_none());
        a.chart(Std::Letter(7));
        assert_eq!(a.charts.scroll, 1);
        a.chart(Std::Row(0));
        assert_eq!(a.charts.artist().map(|x| x.songs.clone()), Some(vec![0, 1]));
        a.chart(Std::Artists);
        assert_eq!((a.charts.artist(), a.charts.scroll), (None, 1), "back where it was");
        a.charts.search.set("blues harb");
        a.charts.sift();
        assert_eq!(a.charts.artist().map(|x| x.songs.clone()), Some(vec![1]), "only one fits, so the songs are there at once");
        a.chart(Std::Kind(1));
        assert_eq!(a.charts.rows(), 0, "it is a tab");
        for _ in 0..13 {
            a.chart(Std::Key(true));
        }
        let w = a.charts.now.clone().unwrap();
        assert_eq!((w.up, w.sheet().key_name().as_str()), (1, "B MAJOR"));
        a.chart(Std::Feel(4));
        a.chart(Std::Speed(false));
        a.chart(Std::Time);
        let w = a.charts.now.clone().unwrap();
        assert_eq!((w.chart.feel, w.chart.bpm, w.chart.time), (Feel::Calm, 92.0, 3));
        a.chart(Std::Notes);
        let f = std::fs::read_dir(root.join("midi")).unwrap().next().unwrap().unwrap().path();
        let names: Vec<_> = decks_score::read_midi(&std::fs::read(f).unwrap()).unwrap().into_iter().map(|t| t.name).collect();
        assert_eq!(names, ["flute", "strings", "harp", "bass"]);
        // What somebody says who was sent home is no news. From the one who is learning now it is.
        let live = Arc::new(Live::default());
        a.chart_news(ChartNews::Heard(live.clone(), Err(Fault::deck("no sounds"))));
        assert!(!a.console.last().unwrap().text.contains("no sounds"));
        (a.charts.live, a.charts.keep) = (Some((w, live.clone())), true);
        a.chart_news(ChartNews::Heard(live, Err(Fault::deck("no sounds"))));
        assert!(a.charts.live.is_none() && !a.charts.waits() && a.console.last().unwrap().text.contains("no sounds"));
        // A tab: its parts can be muted one by one.
        let note = |at| gp::Stroke { at, long: gp::Q, notes: vec![gp::Fret { fret: 3, loud: 0.7, ..gp::Fret::default() }], ..gp::Stroke::default() };
        let line = |name: &str, n| gp::Line {
            name: name.into(),
            drums: false,
            strings: vec![64],
            program: 25,
            bars: vec![if n { vec![note(0)] } else { vec![] }; 2],
            ..gp::Line::default()
        };
        let bar = gp::Bar { time: (4, 4), ..gp::Bar::default() };
        let t = Tab {
            title: "T".into(),
            bpm: 120.0,
            bars: vec![bar; 2],
            lines: vec![line("one", true), line("none", false), line("two", true)],
            ..Tab::default()
        };
        a.charts.now = Some(Wish::of_tab(t));
        a.chart(Std::Part(1));
        a.chart(Std::Mute);
        a.chart(Std::Speed(false));
        let w = a.charts.now.clone().unwrap();
        let s = w.song().unwrap();
        assert_eq!(s.parts.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["one"]);
        assert!((s.parts[0].notes[1].start - 2.0 * 120.0 / 116.0).abs() < 1e-3);
        a.chart(Std::Mute);
        a.chart(Std::Only);
        assert_eq!(a.charts.now.as_ref().unwrap().song().unwrap().parts[0].name, "two");
        a.chart(Std::Only);
        assert_eq!(a.charts.now.as_ref().unwrap().song().unwrap().parts.len(), 2);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn what_is_heard_next_is_learned_first() {
        let mut done = vec![false; 60];
        // From the middle to the end, then from the beginning, and nothing twice.
        let (mut at, mut begins) = (vec![], vec![]);
        while let Some((a, b, _)) = next(&done, 20, 2.0) {
            assert!(b > a && done[a..b].iter().all(|d| !d));
            done[a..b].fill(true);
            begins.push(a);
            at.push(b - a);
        }
        assert!(done.iter().all(|d| *d));
        assert_eq!((begins[0], at[0]), (20, 3), "six seconds, so that it is there soon");
        assert!(at.len() < 12 && begins.contains(&0), "{begins:?}");
    }

    #[test]
    fn the_line_is_where_the_music_is() {
        // Three bars, the first two twice, and slower from halfway through the second.
        let bar = |open, back, speeds| gp::Bar { time: (4, 4), open, back, speeds, ..gp::Bar::default() };
        let note = |at| gp::Stroke { at, long: gp::Q, notes: vec![gp::Fret { fret: 3, loud: 0.7, ..gp::Fret::default() }], ..gp::Stroke::default() };
        let beats = || (0..4).map(|i| note(i * gp::Q)).collect::<Vec<_>>();
        let t = Tab {
            bpm: 120.0,
            bars: vec![bar(true, 0, vec![(0, 120.0)]), bar(false, 1, vec![(2 * gp::Q, 60.0)]), bar(false, 0, vec![])],
            lines: vec![gp::Line { name: "G".into(), drums: false, strings: vec![64], program: 25, bars: vec![beats(); 3], ..gp::Line::default() }],
            ..Tab::default()
        };
        let mut w = Wish::of_tab(t);
        for bpm in [120.0, 90.0] {
            w.chart.bpm = bpm;
            let song = w.song().unwrap();
            let who = w.who(&song);
            let bars = [0, 1, 0, 1, 2];
            assert_eq!(who[0].1.len(), 20);
            // At the moment each note is struck, the line is on it.
            for (i, n) in who[0].1.iter().enumerate() {
                let now = w.now(n.0 + 0.002).unwrap();
                assert_eq!(now.bar, bars[i / 4], "note {i}");
                assert!((now.part - (i % 4) as f32 / 4.0).abs() < 0.01, "note {i}: {now:?}");
                assert!(glow(&who[0].1, n.0 + 0.002) > 0.9);
            }
            assert!((w.when(2).unwrap() - who[0].1[16].0).abs() < 0.002);
        }
        assert_eq!(glow(&vec![(1.0, 2.0)], 0.5), 0.0);
        assert_eq!(glow(&vec![(1.0, 2.0)], 2.5), 0.0);
    }
}
