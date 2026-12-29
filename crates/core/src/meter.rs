//! What changes in the course of a song: its time signature, how fast it goes, how loud it is and how the
//! notes are touched. A part of a song has one of each, and may be on its way to another.
//!
//! Places in a song are counts, whole numbers: the beats a person would count aloud. In 3/4 a count is a
//! quarter note, in 6/8 an eighth. How long one lasts is up to the part it is in.

use crate::audio::{Clip, Frame, RATE};
use serde::{Deserialize, Serialize};
use std::hash::{Hash, Hasher};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Meter {
    pub counts: u8,
    pub unit: u8,
}

const fn new(counts: u8, unit: u8) -> Meter {
    Meter { counts, unit }
}

pub const METERS: [Meter; 10] = [new(4, 4), new(3, 4), new(6, 8), new(12, 8), new(2, 4), new(5, 4), new(7, 4), new(5, 8), new(7, 8), new(9, 8)];

impl Default for Meter {
    fn default() -> Meter {
        METERS[0]
    }
}

impl From<Meter> for String {
    fn from(m: Meter) -> String {
        format!("{}/{}", m.counts, m.unit)
    }
}

impl TryFrom<String> for Meter {
    type Error = String;
    fn try_from(s: String) -> Result<Meter, String> {
        Meter::named(&s).ok_or_else(|| {
            let all: Vec<String> = METERS.iter().map(|m| m.name()).collect();
            format!("The desk doesn't play in {s}. It knows {}", all.join(", "))
        })
    }
}

impl Meter {
    pub fn named(s: &str) -> Option<Meter> {
        METERS.into_iter().find(|m| m.name() == s.trim())
    }

    pub fn name(self) -> String {
        self.into()
    }

    pub fn next(self, up: bool) -> Meter {
        METERS[step(METERS.iter().position(|m| *m == self), METERS.len(), up)]
    }

    pub fn bar(self) -> usize {
        self.counts.into()
    }

    /// Quarter notes in a count.
    pub fn count(self) -> f32 {
        4.0 / f32::from(self.unit)
    }

    /// Quarter notes in a bar.
    pub fn quarters(self) -> f32 {
        self.count() * f32::from(self.counts)
    }

    /// Sixteenths in a bar.
    pub fn steps(self) -> usize {
        self.bar() * 16 / usize::from(self.unit)
    }

    /// The foot taps every three counts, and not every two.
    pub fn threes(self) -> bool {
        self.unit == 8 && self.counts.is_multiple_of(3)
    }

    /// What the foot taps in a bar: where each tap begins, how many sixteenths it lasts, and which of the
    /// four beats of an ordinary bar it does the work of.
    pub fn taps(self) -> Vec<(usize, usize, usize)> {
        let (long, does): (&[usize], &[usize]) = match (self.counts, self.unit) {
            (2, 4) => (&[4, 4], &[0, 1]),
            (3, 4) => (&[4, 4, 4], &[0, 1, 3]),
            (5, 4) => (&[4; 5], &[0, 1, 2, 2, 3]),
            (7, 4) => (&[4; 7], &[0, 1, 2, 3, 0, 1, 3]),
            (6, 8) => (&[6, 6], &[0, 1]),
            (9, 8) => (&[6; 3], &[0, 1, 3]),
            (12, 8) => (&[6; 4], &[0, 1, 2, 3]),
            (5, 8) => (&[4, 6], &[0, 1]),
            // An ordinary bar that lost its last eighth.
            (7, 8) => (&[4, 4, 4, 2], &[0, 1, 2, 3]),
            _ => (&[4; 4], &[0, 1, 2, 3]),
        };
        let mut at = 0;
        long.iter()
            .zip(does)
            .map(|(l, d)| {
                at += l;
                (at - l, *l, *d)
            })
            .collect()
    }

    /// What is played on some sixteenths of an ordinary bar, in this one: where, and which sixteenth it was.
    /// `even`: it runs through, as a hi-hat does, so in threes it has three to a tap.
    pub fn fit(self, of: &[usize], even: bool) -> Vec<(usize, usize)> {
        let mut out = vec![];
        for (at, long, does) in self.taps() {
            for s in of.iter().filter(|s| *s / 4 == does) {
                match (s % 4, long) {
                    (p, 6) => {
                        out.push((at + [0, 2, 4, 5][p], *s));
                        if even && p == 2 {
                            out.push((at + 2, *s));
                        }
                    }
                    (p, long) if p < long => out.push((at + p, *s)),
                    _ => {}
                }
            }
        }
        out.sort_unstable();
        out.dedup_by_key(|o| o.0);
        out
    }
}

/// How loud, in dB from the usual. The marks are those of written music.
pub const LOUD: [(&str, &str, f32); 6] =
    [("WHISPER", "pp", -16.0), ("VERY SOFT", "p", -10.0), ("SOFT", "mp", -5.0), ("USUAL", "mf", 0.0), ("LOUD", "f", 3.0), ("VERY LOUD", "ff", 6.0)];

/// How the notes are touched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Touch {
    /// As the kind of music does.
    #[default]
    #[serde(rename = "")]
    Usual,
    /// Short, with air between the notes.
    Staccato,
    /// Each note held until the next.
    Legato,
    /// Every tap of the foot is hit hard, and the rest stays behind.
    Accented,
}

pub const TOUCHES: [(Touch, &str); 4] =
    [(Touch::Usual, "AS THE MUSIC"), (Touch::Staccato, "STACCATO"), (Touch::Legato, "LEGATO"), (Touch::Accented, "ACCENTED")];

impl Touch {
    pub fn name(self) -> &'static str {
        TOUCHES.iter().find(|t| t.0 == self).map_or("", |t| t.1)
    }
    pub fn next(self, up: bool) -> Touch {
        TOUCHES[step(TOUCHES.iter().position(|t| t.0 == self), TOUCHES.len(), up)].0
    }
}

/// How fast against the rest of the song.
pub const SPEEDS: [f32; 19] = [0.5, 0.6, 0.67, 0.75, 0.8, 0.85, 0.9, 0.94, 0.97, 1.0, 1.03, 1.06, 1.1, 1.15, 1.2, 1.25, 1.33, 1.5, 2.0];

fn step(at: Option<usize>, n: usize, up: bool) -> usize {
    (at.unwrap_or(0) + if up { 1 } else { n - 1 }) % n
}

/// The next speed up or down. It stops at the ends.
pub fn faster(now: f32, up: bool) -> f32 {
    let near = |v: &&f32| if up { **v > now + 0.005 } else { **v < now - 0.005 };
    if up { SPEEDS.iter().find(near) } else { SPEEDS.iter().rev().find(near) }.copied().unwrap_or(now)
}

/// The names parts of songs have, in the order they mostly come.
pub const NAMES: [&str; 12] = ["INTRO", "VERSE", "BUILD", "CHORUS", "MAIN", "BREAK", "BRIDGE", "SOLO", "VERSE 2", "MAIN AGAIN", "LAST CHORUS", "END"];

/// A part of a song, from a count on until the next part.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Written")]
pub struct Part {
    pub at: usize,
    pub name: String,
    pub meter: Meter,
    /// Against the speed of the song, and where that has got to when the part ends.
    pub speed: f32,
    pub speed_to: Option<f32>,
    /// A place in `LOUD`, and the same.
    pub loud: usize,
    pub loud_to: Option<usize>,
    pub touch: Touch,
}

impl Default for Part {
    fn default() -> Part {
        Part { at: 0, name: String::new(), meter: Meter::default(), speed: 1.0, speed_to: None, loud: 3, loud_to: None, touch: Touch::Usual }
    }
}

/// Projects from before 0.30 have only a place and a name.
#[derive(Deserialize)]
#[serde(untagged)]
enum Written {
    Old(usize, String),
    New {
        at: usize,
        #[serde(default)]
        name: String,
        #[serde(default)]
        meter: Meter,
        speed: Option<f32>,
        speed_to: Option<f32>,
        loud: Option<usize>,
        loud_to: Option<usize>,
        #[serde(default)]
        touch: Touch,
    },
}

impl From<Written> for Part {
    fn from(w: Written) -> Part {
        let fast = |s: f32| if s.is_finite() { s.clamp(0.4, 2.5) } else { 1.0 };
        match w {
            Written::Old(at, name) => Part { at, name, ..Part::default() },
            Written::New { at, name, meter, speed, speed_to, loud, loud_to, touch } => Part {
                at,
                name,
                meter,
                speed: fast(speed.unwrap_or(1.0)),
                speed_to: speed_to.map(fast),
                loud: loud.unwrap_or(3).min(LOUD.len() - 1),
                loud_to: loud_to.map(|l| l.min(LOUD.len() - 1)),
                touch,
            },
        }
    }
}

/// A part, and where it ends.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub from: usize,
    pub to: usize,
    pub part: Part,
}

/// How long some quarter notes take while the speed goes evenly from one to another, in seconds.
/// `x` of `long`; past the end it goes on as fast as it was then.
pub fn seconds(bpm: [f32; 2], long: f32, x: f32) -> f64 {
    let ([a, b], x, long) = (bpm.map(f64::from), f64::from(x), f64::from(long));
    if (a - b).abs() < 0.01 || long <= 0.0 {
        return x * 60.0 / a;
    }
    let (within, k) = (x.min(long), (b - a) / long);
    60.0 / k * (1.0 + k * within / a).ln() + (x - within) * 60.0 / b
}

/// The other way round.
fn quarters(bpm: [f32; 2], long: f32, t: f64) -> f64 {
    let whole = seconds(bpm, long, long);
    let [a, b] = bpm.map(f64::from);
    if (a - b).abs() < 0.01 || long <= 0.0 {
        t * a / 60.0
    } else if t > whole {
        f64::from(long) + (t - whole) * b / 60.0
    } else {
        let k = (b - a) / f64::from(long);
        a / k * ((k * t / 60.0).exp() - 1.0)
    }
}

/// Turns places in a song into moments, and back.
#[derive(Clone, Debug, Default)]
pub struct Clock(Vec<(Span, [f32; 2], f64)>);

impl Clock {
    pub fn new(spans: &[Span], bpm: f32) -> Clock {
        let mut t = 0.0;
        Clock(
            spans
                .iter()
                .map(|s| {
                    let fast = [s.part.speed, s.part.speed_to.unwrap_or(s.part.speed)].map(|v| (v * bpm).max(20.0));
                    let one = (s.clone(), fast, t);
                    let long = (s.to - s.from) as f32 * s.part.meter.count();
                    t += seconds(fast, long, long);
                    one
                })
                .collect(),
        )
    }

    fn long(s: &Span) -> f32 {
        (s.to - s.from) as f32 * s.part.meter.count()
    }

    /// When a count is.
    pub fn at(&self, count: f32) -> f64 {
        let Some((s, bpm, t)) = self.0.iter().rev().find(|s| s.0.from as f32 <= count).or(self.0.first()) else { return 0.0 };
        t + seconds(*bpm, Clock::long(s), (count - s.from as f32) * s.part.meter.count())
    }

    pub fn frame(&self, count: f32) -> usize {
        (self.at(count) * f64::from(RATE)).round().max(0.0) as usize
    }

    /// Which count it is at a moment.
    pub fn count(&self, seconds: f64) -> f32 {
        let Some((s, bpm, t)) = self.0.iter().rev().find(|s| s.2 <= seconds).or(self.0.first()) else { return 0.0 };
        s.from as f32 + quarters(*bpm, Clock::long(s), seconds - t) as f32 / s.part.meter.count()
    }

    /// Whether a count is at the same moment in both, and time goes on the same way there.
    pub fn like(&self, o: &Clock, count: f32) -> bool {
        [count, count + 1.0].iter().all(|c| (self.at(*c) - o.at(*c)).abs() < 0.002)
    }

    /// Quarter notes a minute at a count.
    pub fn bpm(&self, count: f32) -> f32 {
        let Some((s, [a, b], _)) = self.0.iter().rev().find(|s| s.0.from as f32 <= count).or(self.0.first()) else { return 100.0 };
        a + (b - a) * ((count - s.from as f32) / (s.to - s.from).max(1) as f32).clamp(0.0, 1.0)
    }
}

/// Once through what is on a pad, as it is played at one place in the song.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    pub meter: Meter,
    /// Quarter notes a minute where it begins and where it ends.
    pub bpm: [f32; 2],
    /// Louder or softer than usual in dB, the same way.
    pub db: [f32; 2],
    pub touch: Touch,
    /// It ends after so many quarter notes, and what was struck by then rings on. 0: it goes round for ever.
    pub long: f32,
}

impl Turn {
    /// The usual way: round and round, neither loud nor soft.
    pub fn plain(meter: Meter, bpm: f32) -> Turn {
        Turn { meter, bpm: [bpm; 2], db: [0.0; 2], touch: Touch::Usual, long: 0.0 }
    }

    /// When a quarter note of it falls, in frames.
    pub fn frame(&self, quarter: f32) -> usize {
        (seconds(self.bpm, self.long, quarter) * f64::from(RATE)).round().max(0.0) as usize
    }

    /// How much louder than usual it is there, in dB.
    pub fn db(&self, quarter: f32) -> f32 {
        let k = if self.long > 0.0 { (quarter / self.long).clamp(0.0, 1.0) } else { 0.0 };
        self.db[0] + (self.db[1] - self.db[0]) * k
    }

    /// How hard this moment is hit against the rest, when every tap of the foot is.
    pub fn hard(&self, quarter: f32) -> f32 {
        if self.touch != Touch::Accented {
            return 1.0;
        }
        let at = (quarter + 0.02).rem_euclid(self.meter.quarters()) * 4.0;
        if self.meter.taps().iter().any(|t| (at - t.0 as f32).abs() < 0.2) { 1.25 } else { 0.7 }
    }

    /// Louder and softer, as the song is on its way there.
    pub fn swell(&self, f: &mut [Frame]) {
        if self.db == [0.0; 2] {
            return;
        }
        const STEP: usize = 256;
        let at = |i: usize| 10f32.powf(self.db(quarters(self.bpm, self.long, i as f64 / f64::from(RATE)) as f32) / 20.0);
        let mut from = at(0);
        for (k, part) in f.chunks_mut(STEP).enumerate() {
            let to = at((k + 1) * STEP);
            part.iter_mut().enumerate().for_each(|(i, f)| *f = f.map(|v| v * (from + (to - from) * i as f32 / STEP as f32)));
            from = to;
        }
    }

    /// A number for this way of playing it, to find its sound again. Never one that a pad has by itself.
    pub fn key(&self, pad: usize) -> usize {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let fine = |v: f32| (v * 100.0).round() as i32;
        (self.meter, self.bpm.map(fine), self.db.map(fine), self.touch, fine(self.long)).hash(&mut h);
        (h.finish() as usize | 1 << 20) & !0xFFF | pad
    }
}

/// A bar of clicks that lead in: so many, so many seconds apart. The first is higher. A bar that is over
/// too soon is counted twice, and very quick counts are thinned out.
pub fn count_in(many: usize, gap: f32) -> Clip {
    let (many, gap) = (many.max(1), gap.clamp(0.05, 2.0));
    let every = if gap >= 0.24 {
        1
    } else if many.is_multiple_of(3) {
        3
    } else {
        2
    };
    let bars = if many as f32 * gap < 1.4 { 2 } else { 1 };
    let at = |k: usize| (k as f32 * gap * RATE as f32) as usize;
    let mut f = vec![[0f32; 2]; at(many * bars)];
    for k in (0..many * bars).filter(|k| (k % many).is_multiple_of(every)) {
        let (hz, loud) = if k.is_multiple_of(many) { (1760.0, 0.5) } else { (1175.0, 0.36) };
        for (i, o) in f.iter_mut().skip(at(k)).take(RATE as usize / 20).enumerate() {
            let t = i as f32 / RATE as f32;
            *o = [(std::f32::consts::TAU * hz * t).sin() * loud * (t / 0.001).min(1.0) * (-t * 90.0).exp(); 2];
        }
    }
    Clip { frames: f }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_meter_has_taps_that_fill_its_bar() {
        let of: Vec<usize> = (0..16).collect();
        for m in METERS {
            let taps = m.taps();
            assert_eq!(taps.iter().map(|t| t.1).sum::<usize>(), m.steps(), "{}", m.name());
            assert_eq!(m.steps() as f32 / 4.0, m.quarters(), "{}", m.name());
            assert!(m.fit(&of, true).iter().all(|s| s.0 < m.steps()));
            assert_eq!(m.fit(&[0], false)[0].0, 0, "{} begins on its first beat", m.name());
            assert_eq!(Meter::named(&m.name()), Some(m));
        }
        assert_eq!(METERS[0].fit(&[0, 4, 10, 15], false).iter().map(|s| s.0).collect::<Vec<_>>(), [0, 4, 10, 15]);
        // Six eighths, all of them, and the snare on the fourth.
        assert_eq!(new(6, 8).fit(&[0, 2, 4, 6], true).iter().map(|s| s.0).collect::<Vec<_>>(), [0, 2, 4, 6, 8, 10]);
        assert_eq!(new(6, 8).fit(&[4, 12], false), [(6, 4)]);
    }

    #[test]
    fn a_clock_goes_both_ways_through_every_change() {
        let part = |at, meter: Meter, speed, speed_to| Part { at, meter, speed, speed_to, ..Part::default() };
        let spans = [
            Span { from: 0, to: 16, part: part(0, new(4, 4), 1.0, None) },
            Span { from: 16, to: 37, part: part(16, new(7, 8), 1.0, Some(1.5)) },
            Span { from: 37, to: 61, part: part(37, new(6, 8), 1.5, Some(0.5)) },
        ];
        let c = Clock::new(&spans, 120.0);
        assert!((c.at(16.0) - 8.0).abs() < 1e-6, "sixteen beats at 120 are eight seconds");
        assert!((c.at(18.0) - c.at(16.0) - 0.5).abs() < 0.02, "two eighths are one beat");
        let mut last = -1.0;
        for i in 0..140 {
            let at = i as f32 * 0.5;
            assert!(c.at(at) > last, "time only goes on");
            last = c.at(at);
            assert!((c.count(last) - at).abs() < 0.01, "{at}: {}", c.count(last));
        }
        assert_eq!((c.bpm(0.0), c.bpm(37.0), c.bpm(99.0)), (120.0, 180.0, 60.0));
        // A count is as long as the speed there says, also on the way.
        let at = 26.5;
        let one = (c.at(at + 0.05) - c.at(at - 0.05)) * 10.0;
        assert!((60.0 / one / 2.0 - f64::from(c.bpm(at))).abs() < 0.2, "{one}");
        // One turn on its own keeps the time the song has there.
        let t = Turn { meter: new(7, 8), bpm: [120.0, 180.0], db: [-7.0, 4.0], touch: Touch::Usual, long: 10.5 };
        assert!((t.frame(10.5) as f64 / f64::from(RATE) - (c.at(37.0) - c.at(16.0))).abs() < 1e-3);
        assert_eq!((t.db(0.0), t.db(10.5), t.db(50.0)), (-7.0, 4.0, 4.0));
        assert!(t.key(3) != Turn::plain(new(4, 4), 120.0).key(3) && t.key(3) & 0xFFF == 3);
    }

    #[test]
    fn songs_from_before_keep_their_parts() {
        let p: Vec<Part> =
            serde_json::from_str(r#"[[0,"INTRO"],{"at":16,"name":"MAIN","meter":"6/8","speed":1.1,"loud":9,"touch":"STACCATO"}]"#).unwrap();
        assert_eq!((p[0].name.as_str(), p[0].meter, p[0].speed, p[0].loud), ("INTRO", METERS[0], 1.0, 3));
        assert_eq!((p[1].meter, p[1].touch, p[1].loud), (new(6, 8), Touch::Staccato, 5));
        assert_eq!(serde_json::from_str::<Vec<Part>>(&serde_json::to_string(&p).unwrap()).unwrap(), p);
        assert!(serde_json::from_str::<Part>(r#"{"at":0,"meter":"13/16"}"#).is_err());
    }

    #[test]
    fn it_is_counted_in() {
        let clicks = |c: Clip| {
            let on = |i: &usize| c.frames[*i][0].abs() > 0.02 && c.frames[i.saturating_sub(900)..*i].iter().all(|f| f[0].abs() < 0.02);
            ((0..c.frames.len()).filter(on).count(), c.seconds())
        };
        assert_eq!(clicks(count_in(4, 0.5)), (4, 2.0));
        assert_eq!(clicks(count_in(6, 0.15)), (4, 1.8), "two bars, and two taps in each");
        assert_eq!(clicks(count_in(3, 0.6)).0, 3);
    }

    #[test]
    fn speeds_go_up_and_down_and_stop() {
        assert_eq!((faster(1.0, true), faster(1.0, false), faster(2.0, true), faster(0.5, false)), (1.03, 0.97, 2.0, 0.5));
    }
}
