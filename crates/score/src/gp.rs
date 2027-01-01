//! Tabs of Guitar Pro 1 to 4 (.gtp, .gp3, .gp4), and what can be had from them: every note with its string
//! and its fret, the parts, the repeats, and the speed. The format has no public description. This is
//! what those files look like from outside; nothing of any other program is in it.

use crate::{Kind, Note, Part, Song};

/// Ticks in a quarter note: every note value there is comes out whole.
pub const Q: u32 = 5040;

/// A bend, or the bar of a guitar: places from 0 to 60 along the note, and how far, 50 to a half note.
pub type Curve = Vec<(u8, i16)>;

/// What the hands do with one note besides striking it, as it is written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hand {
    pub bend: Curve,
    /// The next note on this string is hammered on or pulled off.
    pub hammer: bool,
    /// 1 slides to the next note, 2 does that without striking it, 3 and 4 slide away down and up,
    /// -1 and -2 come from below and from above.
    pub slide: i8,
    pub ring: bool,
    pub short: bool,
    pub palm: bool,
    pub shake: bool,
    /// Struck again and again: how many times in a quarter note.
    pub again: u8,
    /// A harmonic: 1 is a natural one, more is made with the hand that picks.
    pub harmonic: u8,
    /// To and fro with this fret, so many times in a quarter note.
    pub trill: Option<(u8, u8)>,
    /// A quick note before it: its fret, how it gets from there (1 slides, 2 bends, 3 hammers), and how
    /// long it is, in parts of a quarter note.
    pub grace: Option<(u8, u8, u8)>,
}

/// What a hand does with everything it strikes at once.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Whole {
    /// The bar of the guitar.
    pub bar: Curve,
    pub shake: bool,
    /// It comes up out of nothing.
    pub swell: bool,
    /// 1 taps on the neck, 2 slaps, 3 pulls the string.
    pub tap: u8,
    /// The hand goes down over the strings, or up: 1 is quick, 6 takes a quarter note. 0 is not said.
    pub down: u8,
    pub up: u8,
    /// Another instrument from here on, General MIDI from 0, and how loud from 0 to 16.
    pub program: Option<u8>,
    pub volume: Option<u8>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fret {
    /// From the top, 0 for the highest.
    pub string: u8,
    pub fret: u8,
    pub dead: bool,
    /// It goes on from the one before, and isn't struck.
    pub tied: bool,
    pub loud: f32,
    pub hand: Hand,
}

/// Notes struck together, or a rest, in ticks from the beginning of its bar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stroke {
    pub at: u32,
    pub long: u32,
    pub notes: Vec<Fret>,
    pub whole: Whole,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub name: String,
    pub drums: bool,
    /// MIDI numbers of the open strings, the highest first.
    pub strings: Vec<u8>,
    /// General MIDI, from 0.
    pub program: u8,
    /// How loud from 0 to 16, and where it stands: 0 is left, 8 the middle, 16 right.
    pub volume: u8,
    pub side: u8,
    pub bars: Vec<Vec<Stroke>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bar {
    pub time: (u8, u8),
    /// What is written over it, such as "Chorus".
    pub part: String,
    /// It goes round from here.
    pub open: bool,
    /// How often it goes back at its end.
    pub back: u8,
    /// Which times round it is played, one bit for each. 0 is always.
    pub only: u8,
    /// New speeds inside it.
    pub speeds: Vec<(u32, f32)>,
}

impl Bar {
    pub fn long(&self) -> u32 {
        Q * 4 * u32::from(self.time.0) / u32::from(self.time.1)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tab {
    pub title: String,
    pub artist: String,
    pub bpm: f32,
    /// Eighths are written even and played long and short.
    pub swung: bool,
    pub bars: Vec<Bar>,
    pub lines: Vec<Line>,
}

struct In<'a>(&'a [u8]);

impl In<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }

    fn byte(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    fn int(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    /// A number that can't be more than `most`: a damaged file asks for millions.
    fn count(&mut self, most: usize) -> Option<usize> {
        usize::try_from(self.int()?).ok().filter(|n| *n <= most)
    }

    fn latin(b: &[u8]) -> String {
        b.iter().map(|c| char::from(*c)).filter(|c| !c.is_control()).collect::<String>().trim().to_string()
    }

    /// A text with its length before it, and that length and one more before that.
    fn text(&mut self) -> Option<String> {
        let all = self.count(100_000)?;
        let long = usize::from(self.byte()?);
        let b = self.take(all.saturating_sub(1))?;
        Some(Self::latin(&b[..long.min(b.len())]))
    }

    /// A text in a place of a fixed size.
    fn fixed(&mut self, room: usize) -> Option<String> {
        let long = usize::from(self.byte()?);
        let b = self.take(room)?;
        Some(Self::latin(&b[..long.min(room)]))
    }
}

pub fn read(file: &[u8]) -> Option<Tab> {
    parse(&mut In(file))
}

fn parse(i: &mut In) -> Option<Tab> {
    let version = i.fixed(30)?;
    let v4 = match version.split_once(" v").map(|v| v.1.as_bytes().first().copied()) {
        Some(Some(b'3')) => false,
        Some(Some(b'4')) => true,
        Some(Some(b'1' | b'2')) => {
            let v = version.split_once(" v")?.1;
            // Some only say 1, and are as the last of them.
            return old(i, if v == "1" { "1.04" } else { v });
        }
        _ => return None,
    };
    let mut head = vec![];
    for _ in 0..8 {
        head.push(i.text()?);
    }
    for _ in 0..i.count(10_000)? {
        i.text()?;
    }
    // Triplets feel: eighths are played swung.
    let swung = i.byte()? == 1;
    if v4 {
        i.int()?;
        for _ in 0..5 {
            i.int()?;
            let n = i.count(1_000_000)?;
            i.take(n)?;
        }
    }
    let bpm = i.int()? as f32;
    i.int()?;
    if v4 {
        i.byte()?;
    }
    let mut programs = vec![];
    for _ in 0..64 {
        let program = i.int()?.clamp(0, 127) as u8;
        let more = i.take(8)?;
        programs.push((program, more[0].min(16), more[1].min(16)));
    }
    let (bars, lines) = (i.count(5000)?, i.count(256)?);
    if !(10.0..=600.0).contains(&bpm) || bars == 0 || lines == 0 {
        return None;
    }
    let mut t = Tab { title: head.swap_remove(0), artist: std::mem::take(&mut head[2]), bpm, swung, ..Tab::default() };
    let mut time = (4, 4);
    for _ in 0..bars {
        let f = i.byte()?;
        let mut b = Bar::default();
        if f & 1 != 0 {
            time.0 = i.byte()?;
        }
        if f & 2 != 0 {
            time.1 = i.byte()?;
        }
        if !(1..=64).contains(&time.0) || !matches!(time.1, 1 | 2 | 4 | 8 | 16 | 32) {
            return None;
        }
        b.time = time;
        b.open = f & 4 != 0;
        if f & 8 != 0 {
            b.back = i.byte()?;
        }
        if f & 0x10 != 0 {
            b.only = i.byte()?;
        }
        if f & 0x20 != 0 {
            b.part = i.text()?;
            i.int()?;
        }
        if f & 0x40 != 0 {
            i.take(2)?;
        }
        t.bars.push(b);
    }
    for _ in 0..lines {
        let f = i.byte()?;
        let name = i.fixed(40)?;
        let many = i.count(7)?;
        let mut strings = vec![];
        for k in 0..7 {
            let n = i.int()?;
            if k < many {
                strings.push(n.clamp(0, 127) as u8);
            }
        }
        i.int()?;
        let channel = i.int()?;
        i.take(16)?;
        let drums = f & 1 != 0 || channel == 10;
        let (program, volume, side) = usize::try_from(channel - 1).ok().and_then(|c| programs.get(c)).copied().unwrap_or((25, 13, 8));
        t.lines.push(Line { name, drums, strings, program, volume, side, bars: vec![] });
    }
    for bar in 0..bars {
        for l in 0..lines {
            let (mut at, mut all) = (0, vec![]);
            for _ in 0..i.count(1000)? {
                let s = stroke(i, v4, at, &mut t.bars[bar].speeds)?;
                at = s.at + s.long;
                all.push(s);
            }
            t.lines[l].bars.push(all);
        }
    }
    Some(t)
}

/// Guitar Pro 1 and 2. Everything has its place, and every note says how long it is, 480 to a quarter.
fn old(i: &mut In, version: &str) -> Option<Tab> {
    // The first had one part, and the second no channels yet.
    let (one, two) = (version < "1.03", version >= "2");
    let mut words = vec![];
    for room in [100, 50, 100] {
        i.byte()?;
        words.push(i.fixed(room)?);
    }
    let bpm = i.int()? as f32;
    i.take(if one { 4 } else { 8 })?;
    let lines = if one { 1 } else { 8 };
    let mut t = Tab { title: words.swap_remove(0), artist: words.pop()?, bpm, ..Tab::default() };
    for _ in 0..lines {
        let mut strings = vec![];
        for _ in 0..i.count(8)? {
            strings.push(i.int()?.clamp(0, 127) as u8);
        }
        t.lines.push(Line {
            name: String::new(),
            drums: !strings.is_empty() && strings.iter().all(|s| *s == 0),
            strings,
            program: 25,
            volume: 13,
            side: 8,
            bars: vec![],
        });
    }
    let bars = i.count(5000)?;
    if !(10.0..=600.0).contains(&bpm) || bars == 0 {
        return None;
    }
    for l in &mut t.lines {
        l.program = i.int()?.clamp(0, 127) as u8;
        if !one {
            i.int()?;
            i.byte()?;
            l.name = i.fixed(40)?;
            i.take(21)?;
        }
    }
    if !one {
        i.take(10)?;
    }
    for _ in 0..bars {
        let time = (i.byte()?, i.byte()?);
        if !(1..=64).contains(&time.0) || !matches!(time.1, 1 | 2 | 4 | 8 | 16 | 32) {
            return None;
        }
        i.take(8)?;
        let mut many = vec![];
        for _ in 0..lines {
            many.push(i.count(1000)?);
            i.take(8)?;
        }
        let f = i.byte()?;
        let mut b = Bar { time, open: f & 1 != 0, ..Bar::default() };
        if f & 2 != 0 {
            b.back = i.byte()?;
        }
        if f & 4 != 0 {
            b.only = i.byte()?;
        }
        for (l, n) in t.lines.iter_mut().zip(many) {
            let (mut at, mut all) = (0, vec![]);
            for _ in 0..n {
                let s = old_stroke(i, version < "1.04", two, at, &mut b.speeds)?;
                at = s.at + s.long;
                all.push(s);
            }
            l.bars.push(all);
        }
        t.bars.push(b);
    }
    Some(t)
}

fn old_stroke(i: &mut In, names: bool, two: bool, at: u32, speeds: &mut Vec<(u32, f32)>) -> Option<Stroke> {
    let long = i.count(480 * 8)? as u32 * (Q / 240) / 2;
    if !(-2..=5).contains(&(i.byte()? as i8)) {
        return None;
    }
    let f = i.byte()?;
    let more = if two { i.byte()? } else { 0 };
    if more & 2 != 0 {
        let what = i.byte()?;
        if what & 0x20 != 0 {
            let speed = i.int()?;
            i.byte()?;
            if (10..=600).contains(&speed) {
                speeds.push((at, speed as f32));
            }
        }
        i.take(usize::from(what & 1) + 2 * (what & 0x1e).count_ones() as usize)?;
    }
    if f & 0x20 != 0 {
        i.byte()?;
    }
    if f & 4 != 0 && i.byte()? == 3 {
        i.take(8)?;
    }
    if more & 1 != 0 {
        i.take(2)?;
    }
    if f & 2 != 0 {
        if names {
            i.take(12)?;
        } else {
            let n = i.byte()?;
            i.take(usize::from(n) + 1)?;
            // 12 is a chord with only a name, and perhaps a picture of it.
            if i.int()? != 12 {
                i.take(60)?;
            } else if i.int()? != 0 {
                i.take(24)?;
            }
        }
    }
    if f & 1 != 0 {
        let n = i.byte()?;
        i.take(n.into())?;
    }
    let mut notes = vec![];
    if f & 0x48 != 0 {
        return Some(Stroke { at, long, ..Stroke::default() });
    }
    let (which, how) = (i.byte()?, i.byte()?);
    let graces = if two { i.byte()? } else { 0 };
    for string in 0..8 {
        let bit = 0x80u8 >> string;
        if which & bit != 0 {
            let fret = i.byte()?;
            let loud = if two { i.byte()? } else { 6 };
            let mut hand = Hand::default();
            if how & bit != 0 && matches!(i.byte()?, 5 | 6) {
                i.take(8)?;
                // How far isn't clear, and a whole note is what nearly all of them are.
                hand.bend = vec![(0, 0), (15, 100), (60, 100)];
            }
            // The first two bits are for strings that nobody had yet.
            if let Some(string) = u8::checked_sub(string, 2) {
                notes.push(Fret { string, fret: fret % 100, dead: fret >= 100, tied: false, loud: f32::from(loud.clamp(1, 8)) / 8.0, hand });
            }
        }
        if graces & bit != 0 {
            i.take(3)?;
        }
    }
    Some(Stroke { at, long, notes, whole: Whole::default() })
}

fn stroke(i: &mut In, v4: bool, at: u32, speeds: &mut Vec<(u32, f32)>) -> Option<Stroke> {
    let f = i.byte()?;
    let empty = f & 0x40 != 0 && i.byte()? == 0;
    // Whole is -2, half -1, quarter 0.
    let value = i.byte()? as i8;
    if !(-2..=5).contains(&value) {
        return None;
    }
    let mut long = (Q * 4) >> (value + 2);
    if f & 1 != 0 {
        long += long / 2;
    }
    if f & 0x20 != 0 {
        let n = u32::try_from(i.int()?).ok().filter(|n| (1..=64).contains(n))?;
        let instead = match n {
            3 => 2,
            5..=7 => 4,
            9..=15 => 8,
            n => n,
        };
        long = long * instead / n;
    }
    if f & 2 != 0 {
        chord(i, v4)?;
    }
    if f & 4 != 0 {
        i.text()?;
    }
    let mut whole = Whole::default();
    // In the third version a harmonic is written for the whole hand.
    let mut harmonic = 0;
    if f & 8 != 0 {
        let a = i.byte()?;
        let b = if v4 { i.byte()? } else { 0 };
        whole.shake = a & 3 != 0;
        whole.swell = a & 0x10 != 0;
        if !v4 {
            harmonic = if a & 4 != 0 { 1 } else { u8::from(a & 8 != 0) * 2 };
        }
        if a & 0x20 != 0 {
            whole.tap = i.byte()?;
            if !v4 {
                let far = i.int()?;
                if whole.tap == 0 {
                    let far = -far.clamp(0, 600) as i16;
                    whole.bar = vec![(0, 0), (30, far), (60, 0)];
                }
            }
        }
        if b & 4 != 0 {
            whole.bar = bend(i)?;
        }
        if a & 0x40 != 0 {
            (whole.down, whole.up) = (i.byte()?.min(6), i.byte()?.min(6));
        }
        if b & 2 != 0 {
            i.byte()?;
        }
    }
    if f & 0x10 != 0 {
        let set: Vec<i8> = i.take(7)?.iter().map(|b| *b as i8).collect();
        let speed = i.int()?;
        i.take(set[1..].iter().filter(|v| **v >= 0).count())?;
        whole.program = u8::try_from(set[0]).ok();
        whole.volume = u8::try_from(set[1]).ok().map(|v| v.min(16));
        if speed >= 0 {
            i.byte()?;
            if (10..=600).contains(&speed) {
                speeds.push((at, speed as f32));
            }
        }
        if v4 {
            i.byte()?;
        }
    }
    let which = i.byte()?;
    let mut notes = vec![];
    for string in 0..7 {
        if which & (0x40 >> string) != 0 {
            let mut n = note(i, v4, string)?;
            n.hand.harmonic = n.hand.harmonic.max(harmonic);
            notes.push(n);
        }
    }
    Some(Stroke { at, long: if empty { 0 } else { long }, notes, whole })
}

fn note(i: &mut In, v4: bool, string: u8) -> Option<Fret> {
    let f = i.byte()?;
    let kind = if f & 0x20 != 0 { i.byte()? } else { 1 };
    if f & 1 != 0 {
        i.take(2)?;
    }
    let loud = if f & 0x10 != 0 { i.byte()? } else { 6 };
    let fret = if f & 0x20 != 0 { i.byte()? } else { 0 };
    if f & 0x80 != 0 {
        i.take(2)?;
    }
    let mut hand = Hand::default();
    if f & 8 != 0 {
        let a = i.byte()?;
        let b = if v4 { i.byte()? } else { 0 };
        if a & 1 != 0 {
            hand.bend = bend(i)?;
        }
        hand.hammer = a & 2 != 0;
        hand.slide = i8::from(!v4 && a & 4 != 0);
        hand.ring = a & 8 != 0;
        if a & 0x10 != 0 {
            let g = i.take(4)?;
            hand.grace = Some((g[0], g[2], g[3].clamp(1, 4)));
        }
        (hand.short, hand.palm, hand.shake) = (b & 1 != 0, b & 2 != 0, b & 0x40 != 0);
        if b & 4 != 0 {
            hand.again = 2 << i.byte()?.clamp(1, 3);
        }
        if b & 8 != 0 {
            hand.slide = (i.byte()? as i8).clamp(-2, 4);
        }
        if b & 0x10 != 0 {
            hand.harmonic = i.byte()?;
        }
        if b & 0x20 != 0 {
            let t = i.take(2)?;
            hand.trill = Some((t[0].min(99), 2 << t[1].clamp(1, 3)));
        }
    }
    let loud = f32::from(loud.clamp(1, 8)) / 8.0;
    Some(Fret { string, fret: fret.min(99), dead: kind == 3, tied: kind == 2, loud: if f & 2 != 0 { (loud + 0.12).min(1.0) } else { loud }, hand })
}

fn bend(i: &mut In) -> Option<Curve> {
    i.take(5)?;
    let n = i.count(1000)?;
    let mut out = vec![];
    for _ in 0..n {
        let (at, far) = (i.int()?, i.int()?);
        i.byte()?;
        out.push((at.clamp(0, 60) as u8, far.clamp(-1200, 600) as i16));
    }
    Some(out)
}

fn chord(i: &mut In, v4: bool) -> Option<()> {
    if i.byte()? & 1 == 0 {
        i.text()?;
        if i.int()? != 0 {
            i.take(24)?;
        }
    } else {
        i.take(if v4 { 106 } else { 124 })?;
    }
    Some(())
}

impl Tab {
    /// How many parts play something, and how many notes they have.
    pub fn full(&self) -> (usize, usize) {
        let many = |l: &Line| l.bars.iter().flatten().map(|s| s.notes.len()).sum::<usize>();
        let all: Vec<usize> = self.lines.iter().map(many).filter(|n| *n > 0).collect();
        (all.len(), all.iter().sum())
    }

    /// The bars in the order they are played, with every repeat.
    pub fn order(&self) -> Vec<usize> {
        let (mut out, mut from, mut round, mut i) = (vec![], 0, 0u32, 0);
        // How often each place has sent us back already.
        let mut gone = vec![0u8; self.bars.len()];
        while let Some(b) = self.bars.get(i) {
            // Two that send each other back would never end.
            if out.len() > 4 * self.bars.len() + 400 {
                break;
            }
            if b.open && from != i {
                (from, round) = (i, 0);
            }
            if b.only == 0 || b.only & (1 << round.min(7)) != 0 {
                out.push(i);
                if gone[i] < b.back {
                    gone[i] += 1;
                    round += 1;
                    i = from;
                    continue;
                }
                if b.back > 0 {
                    (from, round) = (i + 1, 0);
                }
            }
            i += 1;
        }
        out
    }

    /// When every bar of `order` begins, in seconds, and the end.
    pub fn clock(&self, order: &[usize]) -> Vec<f32> {
        let mut t = Time { at: 0.0, bpm: self.bpm };
        let mut out = vec![0.0];
        for b in order {
            t.bar(&self.bars[*b], &[]);
            out.push(t.at as f32);
        }
        out
    }

    /// Where the music is at which moment: seconds, and the place in `order` with the part of that bar.
    /// The speed can be another one halfway through a bar, so every bar has several.
    pub fn line(&self, order: &[usize]) -> Vec<(f32, f32)> {
        let mut t = Time { at: 0.0, bpm: self.bpm };
        let mut out = vec![];
        for (i, b) in order.iter().enumerate() {
            let (bar, all) = (&self.bars[*b], self.bars[*b].long().max(1));
            let ticks: Vec<u32> = (0..all).step_by(Q as usize / 4).collect();
            out.extend(t.bar(bar, &ticks).into_iter().zip(ticks).map(|(s, k)| (s, i as f32 + k as f32 / all as f32)));
        }
        out.push((t.at as f32, order.len() as f32));
        out
    }

    /// Where a moment of a bar goes when eighths are played long and short.
    pub(crate) fn swing(&self, tick: u32) -> u32 {
        if self.swung && tick % Q == Q / 2 { tick + Q / 6 } else { tick }
    }

    /// Every part as notes in seconds, moved by some half notes: as it is written, and no more.
    pub fn song(&self, by: i32) -> Song {
        let order = self.order();
        let mut parts: Vec<Part> = vec![];
        for (k, l) in self.lines.iter().enumerate() {
            let mut t = Time { at: 0.0, bpm: self.bpm };
            let (mut notes, mut open): (Vec<Note>, [Option<usize>; 7]) = (vec![], [None; 7]);
            for b in &order {
                let empty = vec![];
                let bar = l.bars.get(*b).unwrap_or(&empty);
                let ticks: Vec<u32> = bar.iter().flat_map(|s| [self.swing(s.at), self.swing(s.at + s.long)]).collect();
                let when = t.bar(&self.bars[*b], &ticks);
                for (s, w) in bar.iter().zip(when.chunks(2)) {
                    for n in &s.notes {
                        let string = usize::from(n.string);
                        if let Some(i) = open[string].filter(|_| n.tied) {
                            notes[i].end = w[1];
                            continue;
                        }
                        let Some(base) = l.strings.get(string).map(|s| i32::from(*s)).or(l.drums.then_some(0)) else { continue };
                        let key = base + i32::from(n.fret);
                        let key = if l.drums { key } else { key + by }.clamp(0, 127) as u8;
                        let end = if n.dead { w[0] + (w[1] - w[0]).min(0.06) } else { w[1] };
                        if end > w[0] {
                            open[string] = Some(notes.len());
                            notes.push(Note { start: w[0], end, pitch: key, loud: if n.dead { n.loud * 0.6 } else { n.loud } });
                        }
                    }
                }
            }
            if notes.is_empty() {
                continue;
            }
            notes.sort_by(|a, b| a.start.total_cmp(&b.start));
            let name = l.called(k, &parts);
            parts.push(Part { name, kind: l.kind().0, notes });
        }
        let mut beats = vec![];
        let mut t = Time { at: 0.0, bpm: self.bpm };
        for b in &order {
            let bar = &self.bars[*b];
            let ticks: Vec<u32> = (0..bar.long().div_ceil(Q)).map(|i| i * Q).collect();
            beats.extend(t.bar(bar, &ticks));
        }
        beats.push(t.at as f32);
        Song { title: self.title.clone(), artist: self.artist.clone(), beats, parts }
    }
}

impl Line {
    /// What plays it, and for the rest a word for it.
    pub fn kind(&self) -> (Kind, &'static str) {
        let name = self.name.to_lowercase();
        match self.program {
            _ if self.drums => (Kind::Drums, ""),
            _ if ["vocal", "voice", "chant", "voix", "sing"].iter().any(|w| name.contains(w)) => (Kind::Voice, ""),
            0..=23 => (Kind::Keys, ""),
            24..=31 => (Kind::Guitar, ""),
            32..=39 => (Kind::Bass, ""),
            52..=54 => (Kind::Voice, ""),
            56 | 59 => (Kind::Other, "trumpet"),
            57 => (Kind::Other, "trombone"),
            58 => (Kind::Other, "tuba"),
            60..=63 => (Kind::Other, "horn"),
            64..=67 => (Kind::Other, "sax"),
            68..=71 => (Kind::Other, "clarinet"),
            72..=79 => (Kind::Other, "flute"),
            104..=107 => (Kind::Guitar, ""),
            _ => (Kind::Other, "strings"),
        }
    }

    /// A name nobody of `parts` has yet. `k` is which line it is.
    pub(crate) fn called(&self, k: usize, parts: &[Part]) -> String {
        let (kind, sort) = self.kind();
        let mut name = if self.name.is_empty() { format!("track {}", k + 1) } else { self.name.clone() };
        // Who plays it is found by the name.
        if kind == Kind::Other && !name.to_lowercase().contains(sort) {
            name = format!("{name} ({sort})");
        }
        if parts.iter().any(|p| p.name == name) {
            name = format!("{name} {}", k + 1);
        }
        let first = name.clone();
        for i in 2.. {
            if !parts.iter().any(|p| p.name == name) {
                break;
            }
            name = format!("{first}, {i}");
        }
        name
    }

    pub fn dirty(&self) -> bool {
        matches!(self.program, 29 | 30)
    }
}

/// Goes through the bars, and knows how fast it is now.
pub(crate) struct Time {
    pub at: f64,
    pub bpm: f32,
}

impl Time {
    /// When these ticks of the bar are, in seconds. Then it stands at the next bar.
    pub fn bar(&mut self, b: &Bar, ticks: &[u32]) -> Vec<f32> {
        let mut speeds = b.speeds.clone();
        speeds.sort_by_key(|s| s.0);
        let mut steps = vec![(0u32, self.at, self.bpm)];
        for (tick, bpm) in speeds.into_iter().filter(|s| s.0 < b.long()) {
            let (from, at, was) = steps[steps.len() - 1];
            steps.push((tick, at + second(tick - from, was), bpm));
        }
        let when = |t: u32| {
            let s = steps.iter().rev().find(|s| s.0 <= t).unwrap_or(&steps[0]);
            s.1 + second(t - s.0, s.2)
        };
        let out = ticks.iter().map(|t| when(*t) as f32).collect();
        (self.at, self.bpm) = (when(b.long()), steps[steps.len() - 1].2);
        out
    }
}

fn second(ticks: u32, bpm: f32) -> f64 {
    f64::from(ticks) / f64::from(Q) * 60.0 / f64::from(bpm)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(t: &str) -> Vec<u8> {
        [&(t.len() as i32 + 1).to_le_bytes()[..], &[t.len() as u8], t.as_bytes()].concat()
    }

    /// One guitar, three bars: the first and second go round twice, with a second ending in the third.
    fn file(v4: bool) -> Vec<u8> {
        let mut b = vec![24];
        b.extend(if v4 { b"FICHIER GUITAR PRO v4.06" } else { b"FICHIER GUITAR PRO v3.00" });
        b.extend([0; 6]);
        for t in ["Our Own", "", "Nobody", "", "", "", "", ""] {
            b.extend(text(t));
        }
        b.extend(1i32.to_le_bytes());
        b.extend(text("a word"));
        b.push(0);
        if v4 {
            b.extend([0; 4 + 5 * 8]);
        }
        b.extend(120i32.to_le_bytes());
        b.extend(vec![0; if v4 { 5 } else { 4 }]);
        for c in 0..64i32 {
            b.extend((if c == 1 { 33i32 } else { 27 }).to_le_bytes());
            b.extend([0; 8]);
        }
        b.extend([3, 0, 0, 0, 2, 0, 0, 0]);
        b.extend([7, 3, 4]); // 3/4, goes round from here
        b.extend([0x28, 1]);
        b.extend(text("Chorus"));
        b.extend([0; 4]);
        b.push(0);
        for (name, channel, strings) in [("Lead", 1i32, &[64i32, 59, 55, 50, 45, 40][..]), ("Bass", 2, &[43, 38, 33, 28])] {
            b.extend([0, name.len() as u8]);
            b.extend(name.as_bytes());
            b.extend(vec![0; 40 - name.len()]);
            b.extend((strings.len() as i32).to_le_bytes());
            (0..7).for_each(|i| b.extend(strings.get(i).unwrap_or(&-1).to_le_bytes()));
            [1, channel, channel, 24, 0, 0].iter().for_each(|n: &i32| b.extend(n.to_le_bytes()));
        }
        let effects: &[u8] = if v4 { &[8, 0x11, 0x2c] } else { &[8, 0x11] };
        for bar in 0..3 {
            // A quarter with a bend and a grace note, dotted eighth, and what it is tied to; a chord with a new speed.
            b.extend(3i32.to_le_bytes());
            b.extend([0, 0, 0x40, 0x20 | effects[0], 1, 3]);
            b.extend(&effects[1..]);
            b.extend([1, 100, 0, 0, 0, 1, 0, 0, 0]);
            b.extend([0; 9]);
            b.extend([0; 4]);
            b.extend(vec![0; if v4 { 4 } else { 0 }]);
            b.extend([1, 1, 0x40, 0x30, 2, 8, 0]);
            b.extend([0x10, 0, 255, 255, 5, 255, 255, 255, 255]);
            b.extend((if bar == 2 { 60i32 } else { -1 }).to_le_bytes());
            b.push(0);
            b.extend(vec![0; if bar == 2 { 1 } else { 0 }]);
            b.extend(vec![0; usize::from(v4)]);
            b.extend([0x60, 0x20, 1, 0, 0x20, 3, 5]);
            // The bass rests.
            b.extend(1i32.to_le_bytes());
            b.extend([0x41, 2, 0xff, 0]);
        }
        b
    }

    #[test]
    fn a_tab_of_both_versions_is_read_and_played() {
        for v4 in [false, true] {
            let t = read(&file(v4)).unwrap();
            assert_eq!((t.title.as_str(), t.artist.as_str(), t.bpm, t.bars.len()), ("Our Own", "Nobody", 120.0, 3));
            assert_eq!((t.bars[2].time, t.bars[1].part.as_str()), ((3, 4), "Chorus"));
            assert_eq!(t.lines.iter().map(|l| l.kind().0).collect::<Vec<_>>(), [Kind::Guitar, Kind::Bass]);
            assert_eq!(t.order(), [0, 1, 0, 1, 2]);
            let s = t.song(2);
            assert_eq!(s.parts.len(), 1, "who only rests isn't there");
            let n = &s.parts[0].notes;
            assert_eq!(n.len(), 15);
            assert_eq!((n[0].pitch, n[0].start, n[0].end), (69, 0.0, 0.875), "the tie makes it longer");
            assert_eq!((n[1].pitch, n[2].pitch), (66, 66));
            assert!((n[3].start - 1.5).abs() < 1e-4 && n[2].end - n[2].start < 0.07, "{n:?}");
            // Slower from the last chord on.
            assert_eq!(t.clock(&t.order()).len(), 6);
            assert!((t.clock(&t.order())[5] - (6.0 + 0.875 + 1.25)).abs() < 1e-3, "{:?}", t.clock(&t.order()));
        }
    }

    /// Two bars of the first version, and of the second.
    fn oldest(two: bool) -> Vec<u8> {
        let mut b = vec![24];
        b.extend(if two { b"FICHIER GUITAR PRO v2.21" } else { b"FICHIER GUITARE PRO v1.0" });
        b.extend([0; 6]);
        if !two {
            b[0] = 25;
            b[25] = b'2';
        }
        for (t, room) in [("Our Own", 100), ("Nobody", 50), ("", 100)] {
            b.extend([room as u8 + 1, t.len() as u8]);
            b.extend(t.as_bytes());
            b.extend(vec![0; room - t.len()]);
        }
        b.extend(120i32.to_le_bytes());
        b.extend(vec![0; if two { 8 } else { 4 }]);
        let lines = if two { 8 } else { 1 };
        for _ in 0..lines {
            [6, 64, 59, 55, 50, 45, 40].iter().for_each(|n: &i32| b.extend(n.to_le_bytes()));
        }
        b.extend([2, 0, 0, 0]);
        for _ in 0..lines {
            b.extend([25, 0, 0, 0]);
            b.extend(vec![0; if two { 67 } else { 0 }]);
        }
        b.extend(vec![0; if two { 10 } else { 0 }]);
        for bar in 0..2 {
            b.extend([3, 4]);
            b.extend([0; 8]);
            for l in 0..lines {
                b.extend((if l == 0 { 2i32 } else { 0 }).to_le_bytes());
                b.extend([0; 8]);
            }
            b.extend([[2, 1], [1, 0]][bar]);
            b.truncate(b.len() - bar);
            // An A of two strings with a bend, then a dead one.
            b.extend([0xe0, 1, 0, 0, 0, 0]);
            b.extend(if two { &[0, 0x30, 0x20, 0x08, 5, 6, 5][..] } else { &[0x30, 0x20, 5, 5] });
            b.extend([0; 8]);
            b.extend(if two { &[7, 6, 1, 1, 1][..] } else { &[7] });
            b.extend([0xf0, 0, 0, 0, 1, 0]);
            b.extend(if two { &[0, 0x20, 0, 0, 100, 6][..] } else { &[0x20, 0, 100] });
        }
        b
    }

    #[test]
    fn the_oldest_tabs_are_read() {
        for two in [false, true] {
            let t = read(&oldest(two)).unwrap();
            assert_eq!((t.title.as_str(), t.artist.as_str(), t.bpm, t.order()), ("Our Own", "Nobody", 120.0, vec![0, 0, 1]));
            let s = t.song(0);
            let n = &s.parts[0].notes;
            assert_eq!((s.parts.len(), n.len()), (1, 9));
            assert_eq!((n[0].pitch, n[1].pitch, n[0].end, n[3].start), (69, 66, 0.5, 1.5));
            assert!((n[2].end - 0.56).abs() < 1e-3);
            let b = oldest(two);
            assert!((0..b.len()).all(|n| read(&b[..n]).is_none()));
        }
    }

    #[test]
    fn endings_are_for_their_own_time_round() {
        let bar = |open, back, only| Bar { time: (4, 4), open, back, only, ..Bar::default() };
        let t = Tab { bars: vec![bar(false, 0, 0), bar(true, 0, 0), bar(false, 1, 1), bar(false, 0, 2), bar(false, 0, 0)], ..Tab::default() };
        assert_eq!(t.order(), [0, 1, 2, 1, 3, 4]);
    }

    #[test]
    fn damaged_files_are_refused() {
        let b = file(true);
        assert!((0..b.len()).all(|n| read(&b[..n]).is_none()));
        for i in 0..b.len() {
            for x in [0, 1, 127, 255] {
                let mut b = b.clone();
                b[i] = x;
                if let Some(t) = read(&b) {
                    t.song(0);
                    t.band(0, &[]);
                }
            }
        }
        assert!(read(b"MThd").is_none());
    }

    /// `TABS=/a/folder cargo test --release every_tab -- --ignored --nocapture`
    #[test]
    #[ignore = "needs tabs"]
    fn every_tab_of_a_folder() {
        let Some(root) = std::env::var_os("TABS") else { return };
        let (mut dirs, mut files) = (vec![std::path::PathBuf::from(root)], vec![]);
        while let Some(d) = dirs.pop() {
            for p in std::fs::read_dir(d).unwrap().flatten().map(|e| e.path()) {
                if p.is_dir() { dirs.push(p) } else { files.push(p) }
            }
        }
        let mut count: std::collections::BTreeMap<(String, &str), usize> = Default::default();
        for f in &files {
            let b = std::fs::read(f).unwrap();
            let v = In(&b).fixed(30).unwrap_or_default().split_once(" v").map_or("?".into(), |v| v.1.chars().take(4).collect::<String>());
            let how = match read(&b) {
                None => "not read",
                Some(t) => {
                    // A wrong place in the file gives nonsense: bars that are too long, frets nobody has.
                    let all = t.lines.iter().flat_map(|l| l.bars.iter().zip(&t.bars));
                    let (mut n, mut off) = (0, 0);
                    for (s, b) in all.filter(|x| !x.0.is_empty()) {
                        n += 1;
                        off += usize::from(s.iter().map(|s| s.at + s.long).max() > Some(b.long() + Q / 8));
                    }
                    if t.song(0).parts.is_empty() {
                        "empty"
                    } else if off * 5 > n {
                        "odd bars"
                    } else {
                        "good"
                    }
                }
            };
            if how == "not read" && count.get(&(v.clone(), how)).copied().unwrap_or(0) < 6 {
                let mut i = In(&b);
                parse(&mut i);
                let at = b.len() - i.0.len();
                println!(
                    "{v} {} at {at:#x}: {:02x?} >> {:02x?}",
                    f.file_name().unwrap().display(),
                    &b[at.saturating_sub(40)..at],
                    &i.0[..i.0.len().min(16)]
                );
            }
            *count.entry((v, how)).or_default() += 1;
        }
        println!("{count:#?}");
    }

    /// What there is in a folder of tabs: `TABS=/a/folder cargo test --release what_hands -- --ignored --nocapture`
    #[test]
    #[ignore = "needs tabs"]
    fn what_hands_do_in_a_folder() {
        let Some(root) = std::env::var_os("TABS") else { return };
        let (mut dirs, mut files) = (vec![std::path::PathBuf::from(root)], vec![]);
        while let Some(d) = dirs.pop() {
            for p in std::fs::read_dir(d).unwrap().flatten().map(|e| e.path()) {
                if p.is_dir() { dirs.push(p) } else { files.push(p) }
            }
        }
        type Count<K> = std::collections::BTreeMap<K, usize>;
        let (mut does, mut tops, mut plays): (Count<&str>, Count<i16>, Count<u8>) = Default::default();
        for t in files.iter().filter_map(|f| read(&std::fs::read(f).ok()?)) {
            let mut here = std::collections::BTreeSet::new();
            for l in &t.lines {
                *plays.entry(if l.drums { 200 } else { l.program }).or_default() += l.bars.iter().flatten().map(|s| s.notes.len()).sum::<usize>();
                for s in l.bars.iter().flatten() {
                    let w = &s.whole;
                    for (k, on) in [
                        ("BAR", !w.bar.is_empty()),
                        ("SHAKE ALL", w.shake),
                        ("SWELL", w.swell),
                        ("TAP", w.tap > 0),
                        ("STRUM", w.up + w.down > 0),
                        ("CHANGES", w.program.is_some()),
                    ] {
                        *does.entry(k).or_default() += usize::from(on);
                    }
                    for n in &s.notes {
                        let h = &n.hand;
                        *does.entry("NOTES").or_default() += 1;
                        if let Some(m) = h.bend.iter().map(|b| b.1).max() {
                            *tops.entry(m).or_default() += 1;
                        }
                        for (k, on) in [
                            ("bend", !h.bend.is_empty()),
                            ("hammer", h.hammer),
                            ("slide", h.slide != 0),
                            ("ring", h.ring),
                            ("short", h.short),
                            ("palm", h.palm),
                            ("shake", h.shake),
                            ("again", h.again > 0),
                            ("harmonic", h.harmonic > 0),
                            ("trill", h.trill.is_some()),
                            ("grace", h.grace.is_some()),
                            ("dead", n.dead),
                            ("not usual loudness", (n.loud - 0.75).abs() > 0.01),
                        ] {
                            *does.entry(k).or_default() += usize::from(on);
                            if on {
                                here.insert(k);
                            }
                        }
                    }
                }
            }
            *does.entry("SONGS").or_default() += 1;
            *does.entry("songs with any of it").or_default() += usize::from(!here.is_empty());
        }
        println!("{does:#?}");
        let mut t: Vec<_> = tops.into_iter().collect();
        t.sort_by_key(|t| std::cmp::Reverse(t.1));
        println!("bends {:?}", &t[..t.len().min(12)]);
        let mut p: Vec<_> = plays.into_iter().collect();
        p.sort_by_key(|t| std::cmp::Reverse(t.1));
        println!("who {p:?}");
    }
}
