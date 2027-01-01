//! The mixer: the same tracks as on ALL TRACKS, each with its own beat, put together so that all the beats
//! fall at the same time. A clip can come again every few bars, and every track, and all of it together,
//! has ways to come in, to be, and to leave.

use crate::apart::WHOLE;
use crate::app::{App, Event};
use crate::pages::Page;
use crate::tracks::TracksNews;
use decks_core::audio::{Clip, RATE};
use decks_core::beat::Tempo;
use decks_core::moves::{MOVES, Moves, WHENS};
use decks_core::tracks::{Piece, Reel, Table, warp};
use decks_core::{Fault, Level, Origin, files};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// After how many bars a clip can come again. 0: it doesn't.
pub const EVERY: [usize; 6] = [0, 1, 2, 4, 8, 16];
/// Beats that are this close to each other are heard as one, in seconds.
pub const CLOSE: f32 = 0.018;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mx {
    /// Pick all of it together, instead of a track.
    All,
    /// Its timeline.
    Whole,
    Pan(usize),
    Place(usize),
    Bars,
    Move(usize),
    Plain,
    Align,
    AlignAll,
    Tempo,
    Double,
    Beat(bool),
    Every(usize),
    Keep,
}

/// When the beats of a clip fall in the song, and whether each is the first of a bar.
pub fn beats(p: &Piece) -> Vec<(f32, bool)> {
    let Some(t) = p.tempo.filter(|t| t.gap > 0.05) else { return vec![] };
    let k = ((p.from - t.first) / t.gap - 0.01).ceil() as i32;
    let at = |k: i32| (p.at + t.first + k as f32 * t.gap - p.from, k.rem_euclid(4) == 0);
    (k..k + 4000).map(at).take_while(|b| b.0 < p.end()).collect()
}

/// The same as they are drawn. In a clip that was bent to follow the song they are the song's.
pub fn marks(table: &Table, p: &Piece) -> Vec<(f32, bool)> {
    if !p.warped {
        return beats(p);
    }
    let bars = table.bar_times();
    let there = |b: &&f32| (p.at..p.end()).contains(*b);
    table.beats.iter().filter(there).map(|b| (*b, bars.iter().any(|x| (x - b).abs() < 0.001))).collect()
}

/// How far a moment is from the nearest beat of the song, counting halves and doubles of it as well.
pub fn off(table: &Table, t: f32) -> f32 {
    let b = &table.beats;
    let i = b.partition_point(|x| *x < t);
    let near = |i: usize| b.get(i).map_or(f32::MAX, |x| (x - t).abs());
    let half = match (i.checked_sub(1).and_then(|k| b.get(k)), b.get(i)) {
        (Some(x), Some(y)) => ((x + y) * 0.5 - t).abs(),
        _ => f32::MAX,
    };
    near(i).min(i.checked_sub(1).map_or(f32::MAX, near)).min(half)
}

/// By how much a sound has to be longer to go with the song. Half as fast or twice goes with it too.
fn ratio(gap: f32, own: f32) -> f32 {
    let mut r = gap / own.max(0.01);
    while r > 1.42 {
        r *= 0.5;
    }
    while r < 0.71 {
        r *= 2.0;
    }
    r
}

/// A clip on the beat of the song: as it has to be then, and its sound where that is another one.
fn on_the_beat(table: &Table, p: &Piece, read: &mut impl FnMut(&Path) -> Result<Clip, Fault>) -> Result<(Piece, Option<Clip>), Fault> {
    let t = p.tempo.ok_or_else(|| Fault::deck(format!("{} has no steady beat, so there is nothing to go by. Drag it where you want it", p.name)))?;
    // The speed of the song where the clip is.
    let r = ratio(table.bar_at(p.at).1, t.gap);
    let r = if (r - 1.0).abs() < 0.0004 { 1.0 } else { r };
    let mut new = Piece {
        from: p.from * r,
        long: p.long * r,
        tempo: Some(Tempo { gap: t.gap * r, first: t.first * r }),
        ring: if r == 1.0 { p.ring } else { None },
        ..p.clone()
    };
    let own = beats(&new);
    let Some(k) = own.iter().position(|b| b.1).or((!own.is_empty()).then_some(0)) else { return Ok((p.clone(), None)) };
    new.at += table.snap(own[k].0, own[k].1) - own[k].0;
    if new.at < 0.0 {
        (new.from, new.long, new.at) = (new.from - new.at, new.long + new.at, 0.0);
    }
    // From there on the beats are counted. The nearest one would be a wrong one, as soon as somebody
    // who gets slower and slower is half a beat behind.
    let own = beats(&new);
    let k = own.iter().position(|b| b.1).unwrap_or(0);
    let song = &table.beats;
    let first = song.partition_point(|b| *b < own[k].0 - CLOSE);
    let each = f64::from(t.gap * r / table.bar_at(p.at).1);
    let each = 2f64.powf(each.log2().round());
    let place = |n: f64| {
        let i = first as f64 + (n - k as f64) * each;
        let (last, gap) = (song.len() - 1, table.bar_at(p.at).1);
        if i < 0.0 {
            return song[0] + i as f32 * gap;
        }
        let j = i as usize;
        if j >= last { song[last] + (i - last as f64) as f32 * gap } else { song[j] + (song[j + 1] - song[j]) * i.fract() as f32 }
    };
    // Real people don't keep time like a machine. Then every bar is put in its place by itself.
    let far =
        own.iter().enumerate().filter(|b| place(b.0 as f64) < song[song.len() - 1]).map(|(n, b)| (b.0 - place(n as f64)).abs()).fold(0f32, f32::max);
    if far > CLOSE * 0.6 && p.ring.is_none() && own.len() > 8 {
        let c = read(&p.file)?;
        let at = |s: f32| (s.max(0.0) * RATE as f32) as usize;
        // Which beat of its own a moment is, with a fraction.
        let count = |s: f32| f64::from((s - own[0].0) / (t.gap * r));
        let start = place(count(new.at)).max(0.0);
        let mut marks: Vec<(usize, usize)> = vec![(at(new.from / r), at(start))];
        for (n, (b, _)) in own.iter().enumerate().filter(|b| b.1.1) {
            let (from, to) = (at((new.from + b - new.at) / r), at(place(n as f64)));
            if marks.last().is_none_or(|m| from > m.0 + 4800 && to > m.1 + 4800) {
                marks.push((from, to));
            }
        }
        let end = (new.from + new.long).min(c.seconds() * r);
        marks.push((at(end / r), at(place(count(new.at + end - new.from)))));
        new.at = start;
        let made = warp(&c, &marks);
        // As fast as it is now, on the whole.
        let (a, z) = (own[k].0, place((own.len() - 1) as f64));
        let gap = (z - a) / (own.len() - 1 - k).max(1) as f32;
        (new.from, new.long) = (0.0, made.seconds());
        new.tempo = Some(Tempo { gap, first: (a - new.at).max(0.0) });
        new.warped = true;
        return Ok((new, Some(made)));
    }
    if r == 1.0 {
        return Ok((new, None));
    }
    let c = read(&p.file)?;
    let n = (c.frames.len() as f64 * f64::from(r)) as usize;
    Ok((new, Some(c.stretch_to(n))))
}

impl App {
    /// The moves of the picked track, or of all of it.
    pub fn moves(&self) -> &Moves {
        let t = &self.tracks.table;
        self.tracks.track.and_then(|i| t.tracks.get(i)).map_or(&t.moves, |t| &t.moves)
    }

    fn change_moves(&mut self, f: impl FnOnce(&mut Moves)) {
        let i = self.tracks.track;
        self.change_table(|t| {
            f(match i {
                Some(i) if i < t.tracks.len() => &mut t.tracks[i].moves,
                _ => &mut t.moves,
            });
        });
    }

    pub fn timed(&mut self, file: &Path, tempo: Option<Tempo>) {
        let Some(tempo) = tempo else { return };
        let t = &mut self.tracks;
        let mut first = None;
        for p in t.table.pieces.iter_mut().filter(|p| p.file == file && p.tempo.is_none()) {
            p.tempo = Some(tempo);
            first.get_or_insert((p.at - p.from, p.name.clone()));
        }
        let Some((at, name)) = first else { return };
        t.dirty.get_or_insert_with(Instant::now);
        // Nothing had a beat yet: this one is what the others go by.
        if t.table.beats.is_empty() && t.table.song.is_none() {
            t.table.count_by(Tempo { first: tempo.first + at, ..tempo });
            self.deck_says(format!("The song goes at {:.1} beats a minute now, like {name}", tempo.bpm()));
        }
        self.heard_table();
    }

    /// Put these clips on the beat. Their files stay: what is stretched is a new one.
    fn align(&mut self, all: Vec<Piece>) {
        let Some(root) = self.project.as_ref().map(|p| p.root.join("tracks")) else {
            return self.fault(Fault::deck("Open a project first"));
        };
        if self.tracks.table.beats.is_empty() {
            return self
                .fault(Fault::deck("The song has no beat yet. Pick the clip that the others should go by, and press THE SONG GOES LIKE THIS"));
        }
        if all.is_empty() {
            return self.fault(Fault::deck("There are no clips to put on the beat. The song's own instruments are on it already"));
        }
        if std::mem::replace(&mut self.tracks.aligning, true) {
            return;
        }
        let (table, post) = (self.tracks.table.clone(), self.post.clone());
        std::thread::spawn(move || {
            let (mut done, mut reels, mut faults) = (vec![], vec![], vec![]);
            // Two pieces of one sound that were stretched alike share the file.
            let mut made: HashMap<(PathBuf, u32), PathBuf> = HashMap::new();
            for p in all {
                let mut read = |f: &Path| Clip::load(f);
                let one = on_the_beat(&table, &p, &mut read).and_then(|(mut new, clip)| {
                    let Some(c) = clip else { return Ok(new) };
                    let whole = new.from > 0.0 || c.seconds() > new.long + 0.01;
                    let k = (p.file.clone(), new.tempo.map_or(0, |t| t.gap.to_bits()));
                    if let Some(f) = made.get(&k).filter(|_| whole) {
                        new.file = f.clone();
                        return Ok(new);
                    }
                    std::fs::create_dir_all(&root).map_err(|e| Fault::deck(format!("{}: {e}", root.display())))?;
                    let name = p.name.trim_end_matches(" on the beat");
                    new.file = files::free(&root, &format!("{} on the beat", files::safe_name(name)), ".wav");
                    c.save(&new.file)?;
                    if whole {
                        made.insert(k, new.file.clone());
                    }
                    reels.push((new.file.clone(), Reel::new(&c)));
                    Ok(new)
                });
                match one {
                    Ok(new) => done.push((p, new)),
                    Err(f) => faults.push(f),
                }
            }
            post(Event::Tracks(TracksNews::Aligned(done, reels, faults)));
        });
    }

    pub fn aligned(&mut self, all: Vec<(Piece, Piece)>, reels: Vec<(PathBuf, Reel)>, faults: Vec<Fault>) {
        self.tracks.aligning = false;
        for (f, r) in reels {
            self.tracks.asked.insert(f.clone());
            self.tracks.reels.insert(f, r.into());
        }
        let mut n = 0;
        self.change_table(|t| {
            for (was, new) in all {
                // One that was moved meanwhile stays where it was put.
                if let Some(p) = t.pieces.iter_mut().find(|p| **p == was) {
                    *p = new;
                    n += 1;
                }
            }
        });
        faults.into_iter().for_each(|f| self.fault(f));
        if n > 0 {
            let bpm = self.tracks.table.bpm();
            self.say(
                Origin::Deck,
                Level::Good,
                format!("{n} CLIP{} ON THE BEAT, {bpm:.1} a minute. UNDO brings back how it was", if n == 1 { " IS" } else { "S ARE" }),
            );
        }
    }

    pub fn set_pan(&mut self, i: usize, part: f32) {
        if let Some(t) = self.tracks.table.tracks.get_mut(i) {
            let v = part.clamp(0.0, 1.0) * 2.0 - 1.0;
            t.pan = if v.abs() < 0.08 { 0.0 } else { (v * 20.0).round() / 20.0 };
            self.table_moved();
        }
    }

    /// The picked clip, or the first on the picked track.
    pub fn mixer_clip(&self) -> Option<usize> {
        let t = &self.tracks;
        t.piece.filter(|i| *i < t.table.pieces.len()).or_else(|| {
            let i = t.track?;
            t.table.pieces.iter().position(|p| p.track == i)
        })
    }

    pub fn mixer(&mut self, a: Mx) {
        if self.recorder.is_some() {
            return self.fault(Fault::deck("Recording. Press STOP REC first"));
        }
        let clip = self.mixer_clip();
        let pick = || Fault::deck("Pick a clip first: press it on its timeline");
        match a {
            Mx::All => (self.tracks.track, self.tracks.piece) = (None, None),
            Mx::Whole | Mx::Pan(_) => {}
            Mx::Place(i) => self.tracks.place = i.min(2),
            Mx::Bars => {
                let k = usize::from(self.tracks.place == 2);
                self.change_moves(|m| m.bars[k] = if m.bars[k] >= 16 { 1 } else { m.bars[k] * 2 });
            }
            Mx::Move(i) => {
                let Some(m) = MOVES.get(i) else { return };
                self.change_moves(|x| if x.has(m.name) { x.on.retain(|n| n != m.name) } else { x.on.push(m.name.into()) });
            }
            Mx::Plain => self.change_moves(|m| *m = Moves::default()),
            Mx::Align => {
                let t = &self.tracks;
                let all = match (t.piece, t.track) {
                    (Some(i), _) => t.table.pieces.get(i).into_iter().cloned().collect(),
                    (None, Some(k)) => t.table.pieces.iter().filter(|p| p.track == k).cloned().collect(),
                    _ => return self.fault(pick()),
                };
                self.align(all);
            }
            Mx::AlignAll => {
                // Those without a beat of their own stay where they were put.
                let all = self.tracks.table.pieces.iter().filter(|p| p.tempo.is_some() && p.over.is_none()).cloned().collect();
                self.align(all);
            }
            Mx::Tempo => {
                let Some(p) = clip.map(|i| self.tracks.table.pieces[i].clone()) else { return self.fault(pick()) };
                let Some(t) = p.tempo else { return self.fault(Fault::deck(format!("{} has no steady beat to go by", p.name))) };
                if self.tracks.table.song.is_some() {
                    return self
                        .fault(Fault::deck("This song has a beat of its own, played by people. PUT IT ON THE BEAT makes the clip go with it"));
                }
                self.change_table(|table| table.count_by(Tempo { first: t.first + p.at - p.from, ..t }));
                self.deck_says(format!("The song goes at {:.1} beats a minute now, like {}", t.bpm(), p.name));
            }
            Mx::Double => {
                let Some(i) = clip else { return self.fault(pick()) };
                let file = self.tracks.table.pieces[i].file.clone();
                self.change_table(|t| t.pieces.iter_mut().filter(|p| p.file == file).for_each(|p| p.tempo = p.tempo.map(Tempo::other)));
            }
            Mx::Beat(later) => {
                let Some(i) = clip else { return self.fault(pick()) };
                let gap = self.tracks.table.bar_at(self.tracks.table.pieces[i].at).1;
                self.change_table(|t| t.pieces[i].at = (t.pieces[i].at + if later { gap } else { -gap }).max(0.0));
            }
            Mx::Every(k) => {
                let Some(i) = clip else { return self.fault(pick()) };
                self.change_table(|t| t.pieces[i].every = EVERY[k.min(5)]);
            }
            Mx::Keep => self.keep_mix(),
        }
    }

    fn keep_mix(&mut self) {
        let Some(root) = self.project.as_ref().map(|p| p.root.join("takes")) else {
            return self.fault(Fault::deck("Open a project first"));
        };
        if self.tracks.table.tracks.is_empty() {
            return self.fault(Fault::deck("There is nothing on the tracks yet"));
        }
        if self.tracks.reading() > 0 || self.tracks.soaking() || self.learning().is_some() {
            return self.fault(Fault::deck("Some of it is still being made. Try again in a moment"));
        }
        if self.tracks.fixed || std::mem::replace(&mut self.tracks.keeping, true) {
            return;
        }
        let name = match self.tracks.table.title.as_str() {
            "" | "NO SONG" => "My mix".to_string(),
            t => format!("{t} (mix)"),
        };
        let (mix, thanks, post) = (self.tracks.mix(), self.tracks.table.thanks(), self.post.clone());
        if !thanks.is_empty() {
            self.deck_says(format!("The sounds are by {}", thanks.join(", ")));
        }
        std::thread::spawn(move || {
            let c = mix.render();
            let to = files::free(&root, &files::safe_name(&name), ".wav");
            let r = c.save(&to).map(|()| (to, name, c));
            post(Event::Tracks(TracksNews::Kept(r)));
        });
    }

    /// How loud a track is at this moment, 0 to 1. None: all of it together.
    pub fn loud_now(&self, track: Option<usize>) -> f32 {
        if self.player.as_ref().is_none_or(|p| p.deck != WHOLE) {
            return 0.0;
        }
        let (line, t) = (self.song_line().0, &self.tracks);
        let see = |r: &Reel, at: f32| r.shape.get((at * decks_core::tracks::FINE as f32) as usize).copied().unwrap_or(0.0);
        let Some(i) = track else { return t.all.as_ref().map_or(0.0, |r| see(r, line)) };
        let Some(own) = t.table.tracks.get(i).filter(|_| t.table.heard(i)) else { return 0.0 };
        let mut v = t.reel(own).map_or(0.0, |r| see(r, line));
        for p in t.table.pieces.iter().filter(|p| p.track == i) {
            let Some(r) = t.reels.get(&p.file) else { continue };
            for at in std::iter::once(p.at).chain(t.table.again(p, t.stems())).filter(|at| (*at..at + p.long).contains(&line)) {
                v = v.max(see(r, (line - at + p.from) % r.seconds().max(0.1)));
            }
        }
        (v * 10f32.powf(own.level / 20.0)).min(1.0)
    }

    pub fn mixer_next(&self) -> (usize, String) {
        let t = &self.tracks;
        let say = |n, t: &str| (n, t.to_string());
        if t.table.tracks.is_empty() {
            return say(
                1,
                "Click sounds in the list, as many as you like, and press EACH ON ITS OWN TRACK. The first one with a beat sets the speed.",
            );
        }
        if t.reading() > 0 {
            return say(2, "Reading the sounds.");
        }
        if t.aligning {
            return say(3, "Putting them on the beat.");
        }
        if t.wetting {
            return say(4, "Making the effects. You hear it without them until they are there.");
        }
        let loose = t.table.pieces.iter().filter(|p| !p.warped && beats(p).iter().any(|b| off(&t.table, b.0) > CLOSE)).count();
        if loose > 0 && !t.table.beats.is_empty() {
            return (
                3,
                format!(
                    "{loose} of the clips {} beats that aren't the song's: their marks are red. Press ALL OF THEM.",
                    if loose == 1 { "has" } else { "have" }
                ),
            );
        }
        if t.table.moves.is_empty() && t.table.tracks.iter().all(|t| t.moves.is_empty()) {
            return say(4, "All on the beat. Now pick a track, and how it comes in, what happens to it, and how it leaves.");
        }
        say(2, "Drag clips, faders and sides while it plays. KEEP IT makes a song of it and puts it in your player.")
    }
}

pub fn about(app: &App, a: Mx) -> String {
    let t = &app.tracks;
    let who = t.track.and_then(|i| t.table.tracks.get(i)).map_or("all of it together".to_string(), |t| t.name.clone());
    match a {
        Mx::All => "All of it together: what you pick below is then done to the whole song.".into(),
        Mx::Whole => "All tracks together. Amber is low, blue is high. Press to go there.".into(),
        Mx::Pan(i) => format!("On which side {} stands. Drag it. Twice puts it in the middle.", t.table.tracks.get(i).map_or("it", |t| &t.name)),
        Mx::Place(i) => format!("{}: what happens to {who} then.", ["The beginning", "All the way", "The end"][i.min(2)]),
        Mx::Bars => "How many bars that takes: 1, 2, 4, 8 or 16.".into(),
        Mx::Move(i) => MOVES.get(i).map_or(String::new(), |m| format!("{} Done to {who}.", m.about)),
        Mx::Plain => format!("Takes every effect off {who}."),
        Mx::Align => "Makes the clip as fast as the song, at the same pitch, and puts its first bar on a bar. Its file stays as it is.".into(),
        Mx::AlignAll => "The same for every clip that has a beat.".into(),
        Mx::Tempo => "The song goes as fast as this clip, and the others are put on its beat.".into(),
        Mx::Double => "The marks are on every second beat, or twice as many as there are? This puts it right.".into(),
        Mx::Beat(l) => format!("Moves the clip one beat {}.", if l { "later" } else { "earlier" }),
        Mx::Every(0) => "The clip is heard once.".into(),
        Mx::Every(1) => "The clip comes again in every bar, to the end of the song.".into(),
        Mx::Every(k) => format!("The clip comes again every {} bars, to the end of the song.", EVERY[k.min(5)]),
        Mx::Keep => "Saves the mix as a new song in your project, and puts it in your player.".into(),
    }
}

/// The places of the moves that are shown, in all of them.
pub fn shown(place: usize) -> impl Iterator<Item = usize> {
    let when = WHENS[place.min(2)].0;
    (0..MOVES.len()).filter(move |i| MOVES[*i].when == when)
}

/// The page with all tracks and the mixer show the same.
pub fn has_tracks(p: Page) -> bool {
    matches!(p, Page::Tracks | Page::Mixer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tracks::frame;
    use std::sync::Arc;

    /// A click on every beat, a higher one on the first of four.
    fn clicks(bpm: f32, first: f32, seconds: f32) -> Clip {
        let mut c = Clip { frames: vec![[0.0; 2]; frame(seconds)] };
        for k in 0.. {
            let at = frame(first + k as f32 * 60.0 / bpm);
            if at + 960 >= c.frames.len() {
                break;
            }
            for i in 0..960 {
                let t = i as f32 / RATE as f32;
                let v = (t * std::f32::consts::TAU * if k % 4 == 0 { 70.0 } else { 1800.0 }).sin() * 0.7 * (-t * 160.0).exp();
                c.frames[at + i] = [v; 2];
            }
        }
        c
    }

    fn hits(c: &Clip, from: f32, to: f32) -> Vec<f32> {
        let (a, b) = (frame(from), frame(to).min(c.frames.len()));
        let mut out: Vec<f32> = vec![];
        for i in a..b {
            if c.frames[i][0].abs() > 0.2 && out.last().is_none_or(|l| i as f32 / RATE as f32 - l > 0.1) {
                out.push(i as f32 / RATE as f32);
            }
        }
        out
    }

    fn table(c: &Clip, t: Tempo) -> (Table, Piece) {
        let mut table = Table::default();
        table.count_by(Tempo { gap: 0.5, first: 0.0 });
        (table, Piece { name: "x".into(), file: "x".into(), at: 1.3, long: c.seconds(), tempo: Some(t), ..Default::default() })
    }

    #[test]
    fn a_clip_of_another_speed_falls_on_the_beat() {
        for (bpm, first) in [(97.0, 0.31), (133.0, 0.1), (61.5, 0.2)] {
            let c = clicks(bpm, first, 24.0);
            let t = Reel::new(&c).tempo().unwrap();
            assert!((ratio(60.0 / bpm, t.gap) - 1.0).abs() < 0.002, "{bpm} heard as {}", t.bpm());
            let (table, p) = table(&c, t);
            let (new, made) = on_the_beat(&table, &p, &mut |_| Ok(c.clone())).unwrap();
            let made = made.unwrap();
            let own = hits(&made, new.from, new.from + new.long - 0.5);
            assert!(own.len() > 15);
            for h in own {
                let at = new.at + h - new.from;
                assert!(off(&table, at) < CLOSE, "{bpm}: a click at {at} is {} off", off(&table, at));
            }
        }
    }

    #[test]
    fn it_follows_people_who_are_not_machines() {
        let c = clicks(120.0, 0.0, 30.0);
        let (mut table, p) = table(&c, Tempo { gap: 0.5, first: 0.0 });
        // They slow down all the time.
        let mut at = 0.0;
        table.beats = (0..70)
            .map(|i| {
                let was = at;
                at += 0.49 + i as f32 * 0.0006;
                was
            })
            .collect();
        table.bars.clear();
        let p = Piece { at: 0.0, ..p };
        let (new, made) = on_the_beat(&table, &p, &mut |_| Ok(c.clone())).unwrap();
        let made = made.unwrap();
        let own = hits(&made, 0.0, made.seconds() - 1.0);
        assert!(own.len() > 40);
        let worst = own.iter().map(|h| off(&table, new.at + h)).fold(0f32, f32::max);
        assert!(worst < CLOSE, "{worst}");
    }

    #[test]
    fn a_track_with_moves_is_heard_with_them() {
        let news = Arc::new(std::sync::Mutex::new(vec![]));
        let n = news.clone();
        let mut a = App::new("/nonexistent".into(), Arc::new(move |e| n.lock().unwrap().push(e)));
        a.mixer(Mx::Align);
        a.page = Page::Mixer;
        let c = clicks(120.0, 0.0, 16.0);
        a.tracks.reels.insert("x".into(), Arc::new(Reel::new(&c)));
        a.tracks.asked.insert("x".into());
        a.change_table(|t| {
            t.add(&[("x".into(), "x".into(), 16.0), ("x".into(), "x".into(), 16.0)], 0.0, true);
        });
        let turn = |a: &mut App| {
            for _ in 0..400 {
                let all: Vec<_> = news.lock().unwrap().drain(..).collect();
                for e in all {
                    if let Event::Tracks(n) = e {
                        a.tracks_news(n);
                    }
                }
                if !a.tracks.soaking() && !a.tracks.table.beats.is_empty() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            panic!("it never came");
        };
        turn(&mut a);
        // The first beat that was found is the song's.
        assert!((a.tracks.table.bpm() - 120.0).abs() < 0.5);
        a.tracks.track = Some(1);
        (a.tracks.piece, a.tracks.place) = (None, 0);
        a.mixer(Mx::Move(MOVES.iter().position(|m| m.name == "FADE IN").unwrap()));
        assert!(a.tracks.soaking());
        turn(&mut a);
        let top = |c: &Clip, a: f32, b: f32| c.frames[frame(a)..frame(b)].iter().fold(0f32, |m, f| m.max(f[0].abs()));
        a.change_table(|t| t.tracks[0].quiet = true);
        turn(&mut a);
        let m = a.tracks.mix().render();
        assert!(top(&m, 0.0, 0.4) < 0.02 && top(&m, 12.0, 13.0) > 0.4, "{} {}", top(&m, 0.0, 0.4), top(&m, 12.0, 13.0));
        // The same for all of it, and nothing is left when it is taken away.
        a.mixer(Mx::All);
        a.mixer(Mx::Move(MOVES.iter().position(|m| m.name == "FADE OUT").unwrap()));
        turn(&mut a);
        let m = a.tracks.mix().render();
        assert!(top(&m, 15.4, 15.9) < 0.1, "{}", top(&m, 15.4, 15.9));
        a.mixer(Mx::Plain);
        a.tracks.track = Some(1);
        a.mixer(Mx::Plain);
        a.mixer(Mx::Every(1));
        assert!(!a.tracks.soaking() && a.tracks.table.pieces[1].every == 1);
        let m = a.tracks.mix().render();
        assert!(top(&m, 0.0, 0.4) > 0.2, "{}", top(&m, 0.0, 0.4));
    }
}
