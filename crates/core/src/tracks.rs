//! A whole song on tracks: its own instruments, and as many sounds beside them as a person likes.
//! `Table` is what gets saved. `Mix` is the same, ready to be played: it is added up one frame at a
//! time as it is heard, so a change to it never has to be waited for.

use crate::audio::{Clip, Frame, RATE};
use crate::song::rounded;
use crate::{Fault, write_file};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The softest and the loudest a track can be set, in dB. At the softest it is silent.
pub const LEVELS: (f32, f32) = (-30.0, 10.0);
/// Graph points in a second.
pub const FINE: usize = 50;
/// Short enough not to be heard, long enough not to click.
const SOFT: usize = RATE as usize / 250;

/// A sound in half the memory: a song has many tracks.
#[derive(Default)]
pub struct Reel {
    frames: Vec<[i16; 2]>,
    /// How loud it is all along, `FINE` times a second.
    pub shape: Vec<f32>,
    long: usize,
}

impl std::fmt::Debug for Reel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Reel of {:.1} s", self.seconds())
    }
}

impl Reel {
    pub fn new(c: &Clip) -> Reel {
        // Louder than full is kept by the shape only: files don't hold more than full either.
        let short = |v: f32| (v.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        let top = |f: &[Frame]| f.iter().flatten().fold(0f32, |m, v| m.max(v.abs()));
        Reel {
            frames: c.frames.iter().map(|f| f.map(short)).collect(),
            shape: c.frames.chunks(RATE as usize / FINE).map(top).collect(),
            long: c.frames.len(),
        }
    }

    /// Only what it looks like, to draw a page without a real song.
    pub fn picture(shape: Vec<f32>) -> Reel {
        Reel { frames: vec![], long: shape.len() * RATE as usize / FINE, shape }
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    pub fn seconds(&self) -> f32 {
        self.long as f32 / RATE as f32
    }

    /// How loud this stretch is, without its silences.
    pub fn strong(&self, from: f32, to: f32) -> f32 {
        let at = |t: f32| ((t.max(0.0) * RATE as f32) as usize).min(self.len());
        let part: Vec<Frame> = self.frames[at(from)..at(to).max(at(from))].iter().map(|f| f.map(|v| f32::from(v) / 32767.0)).collect();
        crate::fx::strong(&part)
    }
}

/// Which instruments a track is played on instead of the song's own.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct By {
    pub music: String,
    pub style: String,
    pub effects: String,
    /// How much of the pressure in the song is played. Empty is all of it.
    pub press: String,
    /// What strings are struck with, by a name from `touch::HANDS`. Empty is whatever suits.
    pub hand: String,
    pub turn: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub name: String,
    /// In dB.
    pub level: f32,
    pub quiet: bool,
    pub solo: bool,
    /// The file of the song's own track, when it is one of those.
    pub stem: Option<PathBuf>,
    pub by: Option<By>,
    pub kind: Option<decks_score::Kind>,
    /// Whose sounds the other instruments are.
    pub thanks: Vec<String>,
}

/// A sound at a place in the song.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Piece {
    pub track: usize,
    pub name: String,
    pub file: PathBuf,
    /// Where in the song, where in the sound, and for how long, in seconds. Longer than the sound:
    /// it goes round.
    pub at: f32,
    pub from: f32,
    pub long: f32,
    pub level: f32,
    /// The song's own track that is silent meanwhile.
    pub over: Option<PathBuf>,
    /// Whose sounds these are, to thank them.
    pub thanks: Vec<String>,
}

impl Piece {
    pub fn end(&self) -> f32 {
        self.at + self.long
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Table {
    /// The folder of the song that was taken apart, if there is one.
    pub song: Option<PathBuf>,
    pub title: String,
    /// When each beat falls.
    pub beats: Vec<f32>,
    /// When its bars begin, as far as that is known.
    pub bars: Vec<f32>,
    pub tracks: Vec<Track>,
    pub pieces: Vec<Piece>,
}

impl Table {
    /// The song's own tracks, each file once: two guitars that were never told apart are one track.
    pub fn of(dir: &Path) -> Result<Table, Fault> {
        let raw = crate::mine::source(dir)?;
        let mut tracks: Vec<Track> = Vec::new();
        for (name, file) in &raw.tracks {
            match tracks.iter_mut().find(|t| t.stem.as_ref() == Some(file)) {
                Some(t) => t.name += &format!(" + {}", name.to_uppercase()),
                None => tracks.push(Track {
                    name: name.to_uppercase(),
                    stem: Some(file.clone()),
                    kind: raw.song.parts.iter().find(|p| p.name.eq_ignore_ascii_case(name)).map(|p| p.kind),
                    ..Default::default()
                }),
            }
        }
        Ok(Table {
            song: Some(dir.to_path_buf()),
            title: raw.song.title.clone(),
            beats: raw.song.beats.clone(),
            bars: vec![],
            tracks,
            pieces: vec![],
        })
    }

    pub fn load(file: &Path) -> Result<Table, Fault> {
        let b = std::fs::read(file).map_err(|e| Fault::deck(format!("I can't read {}: {e}", file.display())))?;
        serde_json::from_slice(&b).map_err(|e| Fault::deck(format!("{} is damaged, so it was left alone: {e}", file.display())))
    }

    pub fn save(&self, file: &Path) -> Result<(), Fault> {
        let b = serde_json::to_vec_pretty(self).map_err(Fault::deck)?;
        write_file(file, &b, false).map_err(|e| Fault::deck(format!("Can't save {}: {e}", file.display())))
    }

    /// The nearest beat, or the nearest beginning of a bar. Without a song a beat is half a second.
    pub fn snap(&self, t: f32, bars: bool) -> f32 {
        let step = if bars { decks_score::BAR } else { 1 };
        let all = || self.beats.iter().copied().step_by(step);
        let Some(near) = all().min_by(|a, b| (a - t).abs().total_cmp(&(b - t).abs())) else {
            let by = step as f32 * 0.5;
            return ((t / by).round() * by).max(0.0);
        };
        // Before the first beat and after the last there is nothing to hold on to.
        let (first, last) = (self.beats[0], self.beats[self.beats.len() - 1]);
        if t < first - 1.0 || t > last + 1.0 { t.max(0.0) } else { near }
    }

    /// Where the last sound ends that was put there.
    pub fn end(&self) -> f32 {
        self.pieces.iter().map(Piece::end).fold(0.0, f32::max)
    }

    /// Put sounds on the table: name, file and length of each. Each on a track of its own, all at the
    /// same moment, or all on one new track, one after another.
    pub fn add(&mut self, all: &[(String, PathBuf, f32)], at: f32, apart: bool) -> usize {
        let first = self.pieces.len();
        let mut next = at;
        for (i, (name, file, long)) in all.iter().enumerate() {
            if apart || i == 0 {
                let name = if apart { name.to_uppercase() } else { format!("CLIPS {}", self.tracks.iter().filter(|t| t.stem.is_none()).count() + 1) };
                self.tracks.push(Track { name, ..Default::default() });
            }
            let at = if apart { at } else { next };
            let p = Piece { track: self.tracks.len() - 1, name: name.clone(), file: file.clone(), at, long: *long, ..Default::default() };
            next = p.end();
            self.pieces.push(p);
        }
        first
    }

    /// A song built from pads, each lane on a track of its own: name, file, length, and whether it is
    /// silent. Lanes that came from `folder` before are taken out for the new ones, and all that was
    /// done with their tracks since stays: the level, the cuts, and whatever else is on the table.
    pub fn lay(&mut self, folder: &Path, lanes: &[(String, PathBuf, f32, bool)], (beats, bars): (Vec<f32>, Vec<f32>), thanks: &[String]) {
        let lane = |f: &Path| lanes.iter().position(|l| f.file_stem().is_some_and(|s| s.to_string_lossy().split(' ').next() == Some(&l.0)));
        let gone: Vec<usize> = self.pieces.iter().filter(|p| p.file.starts_with(folder) && lane(&p.file).is_none()).map(|p| p.track).collect();
        self.pieces.retain(|p| !p.file.starts_with(folder) || lane(&p.file).is_some());
        for i in (0..self.tracks.len()).rev().filter(|i| gone.contains(i)) {
            if !self.pieces.iter().any(|p| p.track == i) {
                self.remove_track(i);
            }
        }
        let mut old = vec![false; lanes.len()];
        for p in self.pieces.iter_mut().filter(|p| p.file.starts_with(folder)) {
            let Some(i) = lane(&p.file) else { continue };
            // One that nobody cut is as long as the song is now.
            if (p.at, p.from) == (0.0, 0.0) && !old[i] {
                p.long = lanes[i].2;
            }
            (p.file, p.thanks, old[i]) = (lanes[i].1.clone(), thanks.to_vec(), true);
        }
        for (_, (name, file, long, quiet)) in lanes.iter().enumerate().filter(|(i, _)| !old[*i]) {
            let i = self.add(&[(name.clone(), file.clone(), *long)], 0.0, true);
            self.pieces[i].thanks = thanks.to_vec();
            let t = self.pieces[i].track;
            self.tracks[t].quiet = *quiet;
        }
        (self.beats, self.bars) = (beats, bars);
    }

    /// When each bar begins. A song that was only listened to is taken to have four beats in each.
    pub fn bar_times(&self) -> Vec<f32> {
        if self.bars.is_empty() { self.beats.iter().step_by(decks_score::BAR).copied().collect() } else { self.bars.clone() }
    }

    /// How many beats there are in the bar at this moment, and how long one lasts.
    pub fn bar_at(&self, t: f32) -> (usize, f32) {
        let i = self.beats.partition_point(|b| *b <= t + 0.02).saturating_sub(1);
        let i = i.min(self.beats.len().saturating_sub(2));
        let gap = match (self.beats.get(i), self.beats.get(i + 1)) {
            (Some(a), Some(b)) if b - a > 0.05 => b - a,
            _ => 60.0 / self.bpm(),
        };
        let bars = self.bar_times();
        let k = bars.partition_point(|b| *b <= t + 0.02).saturating_sub(1).min(bars.len().saturating_sub(2));
        let many = match (bars.get(k), bars.get(k + 1)) {
            (Some(a), Some(b)) => self.beats.iter().filter(|x| **x > a - 0.01 && **x < b - 0.01).count(),
            _ => 4,
        };
        (many.clamp(1, 16), gap)
    }

    /// How many beats a minute, by most of them.
    pub fn bpm(&self) -> f32 {
        let mut all: Vec<f32> = self.beats.windows(2).map(|w| w[1] - w[0]).filter(|d| *d > 0.05).collect();
        all.sort_by(f32::total_cmp);
        all.get(all.len() / 2).map_or(120.0, |d| 60.0 / d)
    }

    /// Two pieces where there was one. False if the line isn't inside it.
    pub fn split(&mut self, i: usize, at: f32) -> bool {
        let Some(p) = self.pieces.get_mut(i).filter(|p| at > p.at + 0.02 && at < p.end() - 0.02) else { return false };
        let mut rest = p.clone();
        rest.long = p.end() - at;
        rest.from = p.from + at - p.at;
        rest.at = at;
        p.long = at - p.at;
        self.pieces.insert(i + 1, rest);
        true
    }

    pub fn remove_track(&mut self, i: usize) {
        self.tracks.remove(i);
        self.pieces.retain(|p| p.track != i);
        self.pieces.iter_mut().filter(|p| p.track > i).for_each(|p| p.track -= 1);
    }

    /// Whether a track is heard: solo on any of them silences all that haven't got it.
    pub fn heard(&self, i: usize) -> bool {
        let t = &self.tracks[i];
        !t.quiet && t.level > LEVELS.0 && (t.solo || !self.tracks.iter().any(|t| t.solo))
    }

    /// Ready to be played. `sound` finds what was read or made: of a track, or of a piece's file.
    /// What isn't there yet is silent.
    pub fn mix(&self, sound: impl Fn(Ask) -> Option<Arc<Reel>>) -> Mix {
        let at = |t: f32| (f64::from(t.max(0.0)) * f64::from(RATE)).round() as usize;
        let gain = |db: f32| 10f32.powf(db / 20.0);
        let mut m = Mix::default();
        for (i, t) in self.tracks.iter().enumerate() {
            let Some((stem, r)) = t.stem.as_ref().and_then(|f| Some((f, sound(Ask::Track(t))?))) else { continue };
            // It keeps its length when it is silent, so the song doesn't end sooner.
            m.end = m.end.max(r.len());
            if r.is_empty() || !self.heard(i) {
                continue;
            }
            let over = self.pieces.iter().filter(|p| p.over.as_ref() == Some(stem) && self.heard(p.track));
            let holes = over.map(|p| (at(p.at), at(p.end()))).collect();
            m.voices.push(Voice { track: i, at: 0, end: r.len(), from: 0, gain: gain(t.level), holes, sound: r });
        }
        for p in &self.pieces {
            m.end = m.end.max(at(p.end()));
            let Some(r) = sound(Ask::File(&p.file)).filter(|r| !r.is_empty() && self.heard(p.track)) else { continue };
            let level = gain(self.tracks[p.track].level + p.level);
            m.voices.push(Voice { track: p.track, at: at(p.at), end: at(p.end()), from: at(p.from), gain: level, holes: vec![], sound: r });
        }
        m
    }

    /// Everybody whose sounds are in it.
    pub fn thanks(&self) -> Vec<String> {
        let mut all: Vec<String> = self
            .pieces
            .iter()
            .flat_map(|p| p.thanks.clone())
            .chain(self.tracks.iter().filter(|t| t.by.is_some()).flat_map(|t| t.thanks.clone()))
            .collect();
        all.sort();
        all.dedup();
        all
    }
}

/// A sound that a table needs.
#[derive(Clone, Copy)]
pub enum Ask<'a> {
    Track(&'a Track),
    File(&'a Path),
}

struct Voice {
    track: usize,
    at: usize,
    end: usize,
    /// Where in the sound it begins.
    from: usize,
    gain: f32,
    /// Where it is silent, because something else is played there.
    holes: Vec<(usize, usize)>,
    sound: Arc<Reel>,
}

#[derive(Default)]
pub struct Mix {
    voices: Vec<Voice>,
    pub end: usize,
}

impl Mix {
    pub fn frame(&self, i: usize) -> Frame {
        self.sum(i, None).map(rounded)
    }

    fn sum(&self, i: usize, only: Option<usize>) -> Frame {
        let mut out = [0f32; 2];
        for v in self.voices.iter().filter(|v| only.is_none_or(|t| v.track == t)) {
            if i < v.at || i >= v.end {
                continue;
            }
            let mut g = v.gain;
            // Its own beginning has no click in it, and where it was cut there would be one.
            g *= (((i - v.at + 1).min(v.end - i)) as f32 / SOFT as f32).min(1.0);
            for (a, b) in &v.holes {
                if i + SOFT > *a && i < *b + SOFT {
                    let inside = (i + SOFT - a).min(b + SOFT - i) as f32 / SOFT as f32;
                    g *= (1.0 - inside).max(0.0);
                }
            }
            let f = v.sound.frames[(v.from + i - v.at) % v.sound.frames.len()];
            out[0] += f32::from(f[0]) * g / 32767.0;
            out[1] += f32::from(f[1]) * g / 32767.0;
        }
        out
    }

    /// Every track that is heard, by itself and as loud as it is heard, all of them as long as the song.
    /// They go one at a time to `keep`, with what all were turned down by so that none is more than full.
    pub fn each(&self, mut keep: impl FnMut(usize, Clip) -> Result<(), Fault>) -> Result<f32, Fault> {
        let mut all: Vec<usize> = self.voices.iter().map(|v| v.track).collect();
        all.sort_unstable();
        all.dedup();
        let made = |t: usize| (0..self.end).map(|i| self.sum(i, Some(t))).collect::<Vec<_>>();
        let top = all.iter().flat_map(|t| (0..self.end).map(|i| self.sum(i, Some(*t)))).flatten().fold(1f32, |m, v| m.max(v.abs()));
        for t in all {
            let mut c = Clip { frames: made(t) };
            c.frames.iter_mut().for_each(|f| *f = f.map(|v| v / top));
            keep(t, c)?;
        }
        Ok(20.0 * top.log10())
    }

    pub fn stretch(&self, from: usize, to: usize) -> Vec<Frame> {
        (from..to.min(self.end)).map(|i| self.frame(i)).collect()
    }

    pub fn render(&self) -> Clip {
        Clip { frames: self.stretch(0, self.end) }
    }
}

/// A Reaper project with these files on its tracks, all from the start. Its own text format, which is public.
pub fn reaper(all: &[(String, String)], seconds: f32, bpm: f32) -> String {
    let safe = |s: &str| s.replace(['"', '\n', '\r'], "'");
    let mut out = format!("<REAPER_PROJECT 0.1 \"6.0\" 0\n  SAMPLERATE {RATE} 1 0\n  TEMPO {bpm:.3} 4 4\n");
    for (name, file) in all {
        let (name, file) = (safe(name), safe(file));
        out += &format!(
            "  <TRACK\n    NAME \"{name}\"\n    VOLPAN 1 0 -1 -1 1\n    <ITEM\n      POSITION 0\n      LENGTH {seconds:.6}\n      NAME \"{name}\"\n      <SOURCE WAVE\n        FILE \"{file}\"\n      >\n    >\n  >\n"
        );
    }
    out + ">\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_built_song_comes_back_and_nothing_done_since_is_lost() {
        let lane = |n: &str, v: usize, long: f32| (n.to_string(), PathBuf::from(format!("built/{n} {v}.wav")), long, n == "LEAD");
        let mut t = Table::default();
        t.lay("built".as_ref(), &[lane("DRUMS", 1, 8.0), lane("BASS", 1, 8.0), lane("LEAD", 1, 8.0)], (vec![0.0, 0.5, 1.0], vec![]), &["Ann".into()]);
        assert_eq!((t.tracks.len(), t.pieces.len(), t.bpm(), t.tracks[2].quiet), (3, 3, 120.0, true));
        t.tracks[0].level = -6.0;
        t.split(1, 4.0);
        t.add(&[("TAKE 1".into(), "takes/a.wav".into(), 3.0)], 2.0, true);
        t.lay("built".as_ref(), &[lane("DRUMS", 2, 16.0), lane("BASS", 2, 16.0), lane("CHORDS", 2, 16.0)], (vec![0.0, 0.4], vec![]), &[]);
        let names: Vec<&str> = t.tracks.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["DRUMS", "BASS", "TAKE 1", "CHORDS"], "the lead is gone, the voice stays");
        assert_eq!((t.tracks[0].level, t.pieces[0].long), (-6.0, 16.0));
        assert_eq!((t.pieces[2].from, t.pieces[2].long, t.pieces[2].file.as_path()), (4.0, 4.0, Path::new("built/BASS 2.wav")), "its cut stays");
        assert!(t.pieces.iter().all(|p| p.track < 4) && t.pieces[3].track == 2);
    }

    #[test]
    fn every_track_by_itself_adds_up_to_the_song() {
        let mut t = Table::default();
        t.tracks.push(Track { name: "BASS".into(), stem: Some("bass".into()), ..Default::default() });
        t.add(&[("a".into(), "a".into(), 1.0), ("b".into(), "b".into(), 1.0)], 1.0, true);
        t.pieces[0].over = Some("bass".into());
        t.tracks[2].quiet = true;
        let m = t.mix(|a| Some(if matches!(a, Ask::Track(_)) { flat(0.1, 3.0) } else { flat(0.2, 1.0) }));
        let mut all = vec![];
        let down = m.each(|i, c| {
            all.push((i, c));
            Ok(())
        });
        assert_eq!((down, all.iter().map(|a| a.0).collect::<Vec<_>>()), (Ok(0.0), vec![0, 1]), "what is silenced isn't there");
        assert!(all.iter().all(|a| a.1.frames.len() == m.end));
        for i in [0, RATE as usize * 3 / 2, RATE as usize * 5 / 2] {
            assert!((all[0].1.frames[i][0] + all[1].1.frames[i][0] - m.frame(i)[0]).abs() < 1e-4);
        }
        let r = reaper(&[("BASS".into(), "01 BASS.wav".into())], 3.0, 98.0);
        assert!(
            r.contains("TEMPO 98.000 4 4")
                && r.contains("FILE \"01 BASS.wav\"")
                && r.matches('<').count() == r.lines().filter(|l| l.trim() == ">").count()
        );
    }

    fn flat(v: f32, seconds: f32) -> Arc<Reel> {
        Arc::new(Reel::new(&Clip { frames: vec![[v; 2]; (seconds * RATE as f32) as usize] }))
    }

    #[test]
    fn forty_clips_play_against_the_song() {
        let mut t = Table { beats: (0..200).map(|i| i as f32 * 0.5).collect(), ..Default::default() };
        t.tracks.push(Track { name: "GUITAR".into(), stem: Some("guitar".into()), ..Default::default() });
        let clips: Vec<_> = (0..40).map(|i| (format!("clip {i}"), PathBuf::from("clip"), 2.0)).collect();
        assert_eq!(t.add(&clips, 10.0, true), 0);
        assert_eq!((t.tracks.len(), t.pieces.len(), t.end()), (41, 40, 12.0));
        let get = |a: Ask| {
            Some(match a {
                Ask::Track(_) => flat(0.1, 30.0),
                Ask::File(_) => flat(0.01, 2.0),
            })
        };
        let at = |t: &Table, s: f32| t.mix(get).frame((s * RATE as f32) as usize)[0];
        assert!((at(&t, 5.0) - 0.1).abs() < 1e-3 && (at(&t, 11.0) - 0.5).abs() < 1e-3, "all forty at once, and the song");
        assert_eq!(t.mix(get).end, RATE as usize * 30);
        t.tracks[0].quiet = true;
        assert!((at(&t, 11.0) - 0.4).abs() < 1e-3 && at(&t, 5.0) == 0.0);
        t.tracks[3].solo = true;
        assert!((at(&t, 11.0) - 0.01).abs() < 1e-3);
        t.remove_track(3);
        assert_eq!((t.pieces.len(), t.pieces.iter().map(|p| p.track).max()), (39, Some(39)));
        // One after another, on one track.
        let n = t.tracks.len();
        t.add(&clips[..3], 1.0, false);
        assert_eq!((t.tracks.len(), t.pieces[41].at, t.pieces[41].track), (n + 1, 5.0, n));
    }

    #[test]
    fn a_piece_goes_round_is_cut_and_takes_the_place_of_the_song() {
        let ramp = Arc::new(Reel::new(&Clip { frames: (0..RATE).map(|i| [i as f32 / RATE as f32 * 0.5; 2]).collect() }));
        let mut t = Table::default();
        t.tracks.push(Track { stem: Some("bass".into()), ..Default::default() });
        t.add(&[("riff".into(), "riff".into(), 1.0)], 2.0, true);
        t.pieces[0].long = 2.5;
        t.pieces[0].over = Some("bass".into());
        let get = |a: Ask| {
            Some(match a {
                Ask::Track(_) => flat(0.2, 10.0),
                Ask::File(_) => ramp.clone(),
            })
        };
        let at = |t: &Table, s: f32| t.mix(get).frame((s * RATE as f32) as usize)[0];
        assert!((at(&t, 1.0) - 0.2).abs() < 1e-3);
        assert!((at(&t, 2.5) - 0.25).abs() < 1e-3 && (at(&t, 3.5) - 0.25).abs() < 1e-3, "round again, and no bass under it");
        let before = [2.2, 2.9, 3.3, 4.2].map(|s| at(&t, s));
        assert!(t.split(0, 2.7) && !t.split(0, 9.0));
        assert_eq!(before, [2.2, 2.9, 3.3, 4.2].map(|s| at(&t, s)), "a cut by itself changes nothing");
        t.pieces.clear();
        assert!((at(&t, 2.5) - 0.2).abs() < 1e-3, "without it the song is as it was");
    }

    #[test]
    fn places_hold_on_to_the_beat_of_the_song() {
        let t = Table { beats: vec![0.3, 0.8, 1.31, 1.8, 2.3, 2.8], ..Default::default() };
        assert_eq!((t.snap(1.2, false), t.snap(1.2, true), t.snap(9.0, false)), (1.31, 0.3, 9.0));
        assert_eq!(Table::default().snap(1.3, false), 1.5);
    }
}
