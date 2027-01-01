//! A tab as somebody plays it. The tab says which string is bent, hammered, slid along or held down,
//! and this says when and how far, in seconds and half notes. What no tab says is here too: which way
//! the pick goes, where the weight of a bar is, and that nobody is a clock.

#[cfg(test)]
use crate::gp::Stroke;
use crate::gp::{Curve, Fret, Line, Q, Tab, Time};
use crate::{Kind, Note, Part, Song};

/// How one note is played. There is one for each note of a part, in the same order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Did {
    pub at: f32,
    pub pitch: u8,
    /// Where the string is pulled to: seconds from the start of the note, and half notes. It stays at the last.
    pub path: Vec<(f32, f32)>,
    /// It isn't struck but grows out of the note before, and this is how long that takes.
    pub grown: Option<f32>,
    /// How far it is shaken, in half notes. None: nothing is written.
    pub shake: Option<f32>,
    pub muted: bool,
    pub dead: bool,
    /// Only touched, where the string divides: a bell more than a string.
    pub pure: bool,
    pub swell: bool,
    pub popped: bool,
}

/// Who plays a part, and with what hands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hands {
    /// General MIDI, from 0.
    pub program: u8,
    pub drums: bool,
    /// Which line of the tab this is.
    pub line: usize,
    /// How much louder than usual the writer of the tab has it, in dB, and from -1, left, to 1.
    pub level: f32,
    pub side: f32,
    pub did: Vec<Did>,
}

/// Luck that is the same every time: from -1 to 1.
fn luck(seed: usize, n: usize) -> f32 {
    let mut x = ((seed as u64) << 32 | n as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((x ^ (x >> 31)) >> 40) as f32 / (1u64 << 23) as f32 - 1.0
}

/// How a hand wanders around the beat, in seconds: slowly, as people do, and a little each time.
fn wander(seed: usize, beat: f32, each: f32, n: usize) -> f32 {
    let (i, k) = ((beat / 2.0).floor(), (beat / 2.0).fract());
    let slow = luck(seed, i as usize) * (1.0 - k) + luck(seed, i as usize + 1) * k;
    (slow * 0.6 + luck(seed ^ 0x77, n) * 0.4) * each
}

/// Half notes above the open string that a string divides at, for the fret it is touched at.
fn divides(fret: u8) -> u8 {
    match fret {
        3 => 31,
        4 | 9 | 16 => 28,
        5 | 24 => 24,
        7 | 19 => 19,
        f => f.max(12),
    }
}

/// The weight a place in the bar has.
fn weight(at: u32, bar: u32) -> f32 {
    if at == 0 {
        1.0
    } else if at.is_multiple_of(Q) {
        if bar == 4 * Q && at == 2 * Q { 0.97 } else { 0.94 }
    } else if at.is_multiple_of(Q / 2) {
        0.86
    } else {
        0.8
    }
}

/// What was struck last on a string.
#[derive(Clone, Copy)]
struct Last {
    part: usize,
    note: usize,
    hammer: bool,
    slide: i8,
    ring: bool,
}

struct Making {
    /// The program it is played with. A line that takes another instrument becomes another part.
    program: u8,
    notes: Vec<Note>,
    did: Vec<Did>,
}

fn pulled(c: &Curve, from: f32, long: f32) -> impl Iterator<Item = (f32, f32)> {
    c.iter().map(move |(at, far)| (from + f32::from(*at) / 60.0 * long, f32::from(*far) / 50.0))
}

impl Tab {
    /// Every part as it is played, and by whose hands. The lines in `quiet` are left out.
    pub fn band(&self, by: i32, quiet: &[usize]) -> (Song, Vec<Hands>) {
        let plain = self.song(by);
        let order = self.order();
        let (mut parts, mut hands): (Vec<Part>, Vec<Hands>) = Default::default();
        for (k, l) in self.lines.iter().enumerate().filter(|l| !quiet.contains(&l.0)) {
            for m in self.played(l, k, by, &order) {
                let mut both: Vec<(Note, Did)> = m.notes.into_iter().zip(m.did).filter(|n| n.0.end > n.0.start).collect();
                if both.is_empty() {
                    continue;
                }
                both.sort_by(|a, b| a.0.start.total_cmp(&b.0.start));
                let as_line = Line { program: m.program, bars: vec![], ..l.clone() };
                let name = as_line.called(k, &parts);
                let (notes, did) = both.into_iter().unzip();
                parts.push(Part { name, kind: as_line.kind().0, notes });
                // 13 of 16 is what every new tab begins with.
                let level = (40.0 * (f32::from(l.volume.max(1)) / 13.0).log10()).clamp(-18.0, 4.0);
                hands.push(Hands { program: m.program, drums: l.drums, line: k, level, side: (f32::from(l.side) - 8.0) / 8.0, did });
            }
        }
        (Song { parts, ..plain }, hands)
    }

    fn played(&self, l: &Line, seed: usize, by: i32, order: &[usize]) -> Vec<Making> {
        let kind = l.kind().0;
        let strung = matches!(kind, Kind::Guitar | Kind::Bass);
        // A bow and a breath need a moment before they are heard, so whoever has one begins sooner.
        let slow = !l.drums && matches!(l.program, 40..=43 | 48..=54 | 56..=79);
        let each = match kind {
            Kind::Drums => 0.004,
            Kind::Bass => 0.006,
            _ => 0.009,
        };
        // Where somebody wrote how loud every note is, there is less to add.
        let all = || l.bars.iter().flatten().flat_map(|s| &s.notes);
        let said = all().filter(|n| (n.loud - 0.75).abs() > 0.01).count() * 8 > all().count();
        let weigh = |w: f32| if said { 1.0 - (1.0 - w) * 0.4 } else { w };
        let mut out: Vec<Making> = vec![];
        let mut t = Time { at: 0.0, bpm: self.bpm };
        let mut open: [Option<Last>; 7] = [None; 7];
        let (mut program, mut volume) = (l.program, f32::from(l.volume.max(1)));
        let (first, mut beats, mut count) = (volume, 0f32, 0usize);
        let empty = vec![];
        for b in order {
            let long = self.bars[*b].long();
            let bar = l.bars.get(*b).unwrap_or(&empty);
            let ticks: Vec<u32> = bar.iter().flat_map(|s| [self.swing(s.at), self.swing(s.at + s.long)]).chain([0, long]).collect();
            let when = t.bar(&self.bars[*b], &ticks);
            let whole = when[when.len() - 1] - when[when.len() - 2];
            for (i, (s, w)) in bar.iter().zip(when.chunks(2)).enumerate() {
                program = s.whole.program.filter(|_| !l.drums).unwrap_or(program);
                volume = s.whole.volume.map_or(volume, |v| f32::from(v.max(1)));
                let part = out.iter().position(|m| m.program == program).unwrap_or_else(|| {
                    out.push(Making { program, notes: vec![], did: vec![] });
                    out.len() - 1
                });
                count += 1;
                let beat = beats + s.at as f32 / Q as f32;
                let late = wander(seed, beat, each, count) - if slow { 0.03 } else { 0.0 };
                let now = (w[0] + late).max(0.0);
                let end = w[1] + late;
                if end <= now {
                    continue;
                }
                // Which way the pick goes over the strings, and how long that takes.
                let quarter = 60.0 / t.bpm;
                let dirty = matches!(program, 29 | 30);
                let after = i.checked_sub(1).and_then(|i| bar.get(i)).is_some_and(|p| p.at + p.long == s.at && p.long <= Q / 2);
                let up = s.whole.up > 0
                    || s.whole.down == 0 && after && if s.at % (Q / 2) == 0 { !dirty && s.at % Q != 0 } else { s.at % (Q / 2) >= Q / 4 };
                let over = match s.whole.up.max(s.whole.down) {
                    0 => (if dirty { 0.0022 } else { 0.0045 }) * (s.notes.len().max(1) - 1) as f32,
                    v => quarter / f32::from(32u8 >> (v - 1)),
                }
                .min((end - now) * 0.5);
                let wave = (volume / first).clamp(0.2, 1.6);
                let mut hit = weigh(weight(s.at, long)) * (1.0 + 0.05 * luck(seed ^ 0x31, count));
                if s.whole.tap == 1 {
                    hit *= 0.85;
                }
                let many = s.notes.len();
                let mut struck: Vec<&Fret> = s.notes.iter().collect();
                // The lowest string has the highest number, and a hand that goes down begins there.
                struck.sort_by_key(|n| if up { i32::from(n.string) } else { -i32::from(n.string) });
                for (place, n) in struck.into_iter().enumerate() {
                    let string = usize::from(n.string).min(6);
                    let curve = if n.hand.bend.is_empty() { &s.whole.bar } else { &n.hand.bend };
                    if let Some(o) = open[string].filter(|_| n.tied) {
                        let m = &mut out[o.part];
                        let from = w[0] + late - m.notes[o.note].start;
                        m.notes[o.note].end = end;
                        m.did[o.note].path.extend(pulled(curve, from, end - now));
                        open[string] = Some(Last { hammer: n.hand.hammer, slide: n.hand.slide, ring: n.hand.ring || o.ring, ..o });
                        continue;
                    }
                    let Some(base) = l.strings.get(string).map(|s| i32::from(*s)).or(l.drums.then_some(0)) else { continue };
                    let fret = if n.hand.harmonic == 1 { divides(n.fret) } else { n.fret + if n.hand.harmonic > 1 { 12 } else { 0 } };
                    let key = base + i32::from(fret);
                    let key = if l.drums { key } else { key + by }.clamp(0, 127) as u8;
                    let shift = if strung && many > 1 { over * place as f32 / (many - 1) as f32 } else { 0.0 };
                    let at = now + shift;
                    let mut did =
                        Did { at, pitch: key, dead: n.dead, muted: n.hand.palm, pure: n.hand.harmonic > 0, swell: s.whole.swell, ..Did::default() };
                    let mut loud = n.loud * hit * wave.sqrt();
                    if strung && many > 2 {
                        // The strings a hand comes to last get less of it.
                        loud *= 1.0 - if up { 0.3 } else { 0.12 } * place as f32 / (many - 1) as f32;
                    }
                    if n.dead {
                        loud *= 0.6;
                    }
                    did.popped = s.whole.tap == 3;
                    did.shake = (n.hand.shake || s.whole.shake).then_some(0.45);
                    let lasts = end - at;
                    did.path = pulled(curve, 0.0, lasts).collect();
                    if let Some((o, last)) = open[string].map(|o| (o, out[o.part].notes[o.note])).filter(|_| strung) {
                        let m = &mut out[o.part];
                        if o.ring || last.end > at {
                            // A string can only sound once.
                            m.notes[o.note].end = if o.ring { at.min(last.start + whole * 2.0) } else { at };
                        }
                        let step = f32::from(key) - f32::from(last.pitch);
                        let near = at - last.end < 0.06 && step != 0.0 && step.abs() <= 12.0;
                        if near && o.part == part && !n.dead && !did.muted {
                            if o.slide == 2 {
                                did.grown = Some((0.03 + 0.012 * step.abs()).min(lasts * 0.5));
                            } else if o.hammer {
                                did.grown = Some(0.012);
                            } else if o.slide == 1 {
                                let long = last.end - last.start;
                                let way = (0.04 + 0.012 * step.abs()).min(long * 0.6);
                                let was = m.did[o.note].path.last().map_or(0.0, |p| p.1);
                                m.did[o.note].path.extend([(long - way, was), (long, step)]);
                            }
                            if did.grown.is_some() {
                                loud *= 0.9;
                            }
                        }
                    }
                    match n.hand.slide {
                        -1 | -2 => {
                            let from = if n.hand.slide == -1 { -3.0 } else { 3.0 };
                            did.path.splice(0..0, [(0.0, from), (0.11f32.min(lasts * 0.4), 0.0)]);
                        }
                        3 | 4 => {
                            let way = (lasts * 0.5).min(0.3);
                            let was = did.path.last().map_or(0.0, |p| p.1);
                            did.path.extend([(lasts - way, was), (lasts, if n.hand.slide == 3 { -7.0 } else { 7.0 })]);
                        }
                        _ => {}
                    }
                    if let Some((other, times)) = n.hand.trill {
                        let (far, each) = (f32::from(other) - f32::from(n.fret), quarter / f32::from(times.max(1)));
                        if far != 0.0 && far.abs() <= 7.0 {
                            let turns = ((lasts / each) as usize).min(200);
                            did.path = (0..turns)
                                .flat_map(|i| {
                                    let v = if i % 2 == 1 { far } else { 0.0 };
                                    [(i as f32 * each, v), ((i + 1) as f32 * each - 0.008, v)]
                                })
                                .collect();
                        }
                    }
                    let mut from = at;
                    if let Some((g, how, parts)) = n.hand.grace.filter(|_| !l.drums) {
                        let early = (quarter * f32::from(parts) / 16.0).clamp(0.045, 0.11).min(at);
                        let far = f32::from(g) - f32::from(n.fret);
                        if far.abs() <= 12.0 && early > 0.02 {
                            let glide = match how {
                                1 => early * 0.6,
                                2 => early,
                                _ => 0.008,
                            };
                            did.path.iter_mut().for_each(|p| p.0 += early);
                            did.path.splice(0..0, [(0.0, far), (early - glide, far), (early, 0.0)]);
                            from -= early;
                            did.at = from;
                            did.grown = None;
                        }
                    }
                    let stop = if n.dead {
                        at + (end - at).min(0.06)
                    } else if n.hand.short {
                        at + (end - at) * 0.5
                    } else {
                        end
                    };
                    let m = &mut out[part];
                    let times = if n.hand.again > 0 { (lasts * f32::from(n.hand.again) / quarter).round().clamp(1.0, 200.0) as usize } else { 1 };
                    for i in 0..times {
                        let each = lasts / times as f32;
                        let start = from + each * i as f32;
                        let stop = if times > 1 { start + each } else { stop };
                        let loud = loud * if i % 2 == 1 { 0.86 } else { 1.0 };
                        m.notes.push(Note { start, end: stop, pitch: key, loud: loud.clamp(0.05, 1.0) });
                        m.did.push(Did { at: start, ..did.clone() });
                    }
                    let note = m.notes.len() - 1;
                    if n.hand.ring && strung && !n.dead {
                        // Nobody stops it, until the string is needed again.
                        m.notes[note].end = end.max(at + whole.min(4.0));
                    }
                    open[string] = Some(Last { part, note, hammer: n.hand.hammer, slide: n.hand.slide, ring: n.hand.ring });
                }
            }
            beats += long as f32 / Q as f32;
        }
        if l.drums {
            out.iter_mut().for_each(|m| sticks(&mut m.notes, &m.did, said));
        }
        out
    }
}

/// What a drummer does without anybody writing it: ghosts between the beats, a hat that breathes, and a
/// fill that grows towards its end.
fn sticks(notes: &mut [Note], did: &[Did], said: bool) {
    let much = if said { 0.4 } else { 1.0 };
    let toms = |p: u8| matches!(p, 41 | 43 | 45 | 47 | 48 | 50);
    let mut run = 0;
    for i in 0..notes.len() {
        let n = notes[i];
        debug_assert!(did.len() == notes.len());
        if n.pitch == 46 {
            // Open until the foot or the next stroke shuts it.
            let next = notes[i + 1..].iter().find(|o| matches!(o.pitch, 42 | 44 | 46) && o.start > n.start + 0.02);
            notes[i].end = next.map_or(n.start + 2.5, |o| o.start.min(n.start + 2.5));
        }
        if matches!(n.pitch, 42 | 44) {
            // The hand on the hat goes down and up.
            let before = notes[..i].iter().rev().take(6).find(|o| matches!(o.pitch, 42 | 44));
            if before.is_some_and(|o| n.start - o.start < 0.32 && o.loud > n.loud * 0.93) && n.loud < 0.72 {
                notes[i].loud *= 1.0 - 0.18 * much;
            }
        } else if toms(n.pitch) {
            let near = notes[..i].iter().rev().take(4).any(|o| toms(o.pitch) && n.start - o.start < 0.4);
            run = if near { run + 1 } else { 0 };
            notes[i].loud *= 1.0 - 0.2 * much * (1.0 - (run as f32 / 6.0).min(1.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gp::{Bar, Hand, Whole};

    fn fret(string: u8, fret: u8, hand: Hand) -> Fret {
        Fret { string, fret, loud: 0.75, hand, ..Fret::default() }
    }

    fn tab(program: u8, strokes: Vec<Vec<Fret>>) -> Tab {
        let bar = strokes.into_iter().enumerate().map(|(i, notes)| Stroke { at: i as u32 * Q, long: Q, notes, ..Stroke::default() }).collect();
        let strings = vec![64, 59, 55, 50, 45, 40];
        Tab {
            bpm: 60.0,
            bars: vec![Bar { time: (4, 4), ..Bar::default() }],
            lines: vec![Line { name: "G".into(), strings, program, volume: 13, side: 8, bars: vec![bar], ..Line::default() }],
            ..Tab::default()
        }
    }

    #[test]
    fn what_is_written_is_played() {
        let one = |h: Hand| vec![fret(1, 7, h)];
        let bend = Hand { bend: vec![(0, 0), (30, 100), (60, 0)], hammer: true, ..Hand::default() };
        let t = tab(
            29,
            vec![
                one(bend),
                vec![fret(1, 9, Hand { slide: 2, ..Hand::default() })],
                one(Hand::default()),
                one(Hand { grace: Some((5, 1, 2)), palm: true, ..Hand::default() }),
            ],
        );
        let (song, hands) = t.band(0, &[]);
        let (n, d) = (&song.parts[0].notes, &hands[0].did);
        assert_eq!((n.len(), d.len()), (4, 4));
        // A whole note up in the middle of it, and back.
        assert_eq!(d[0].path.iter().map(|p| p.1).collect::<Vec<_>>(), [0.0, 2.0, 0.0]);
        assert!((d[0].path[1].0 - 0.5).abs() < 0.02);
        assert!(d[1].grown.is_some_and(|g| g < 0.02), "hammered: {:?}", d[1]);
        assert!(d[2].grown.is_some_and(|g| g > 0.04), "slid to: {:?}", d[2]);
        assert!(d[3].grown.is_none() && d[3].muted && d[3].path[0].1 == -2.0, "{:?}", d[3]);
        assert!(n[3].start < 2.97, "a grace note is before the beat");
        // Nobody is a clock, and nobody is late enough to be wrong.
        assert!(n[..3].iter().enumerate().all(|(i, n)| (n.start - i as f32).abs() < 0.012), "{n:?}");
        assert_eq!(t.song(0).parts[0].notes[2].start, 2.0, "as it is written it is on the beat");
    }

    #[test]
    fn a_string_rings_until_it_is_needed_and_a_new_sound_is_another_player() {
        let ring = || Hand { ring: true, ..Hand::default() };
        let mut t = tab(25, vec![vec![fret(5, 0, ring())], vec![fret(4, 2, ring())], vec![fret(5, 3, ring())], vec![fret(0, 0, Hand::default())]]);
        t.lines[0].bars[0][3].whole = Whole { program: Some(30), ..Whole::default() };
        let (song, hands) = t.band(0, &[]);
        assert_eq!(hands.iter().map(|h| h.program).collect::<Vec<_>>(), [25, 30]);
        assert_ne!(song.parts[0].name, song.parts[1].name);
        let n = &song.parts[0].notes;
        assert!((n[0].end - 2.0).abs() < 0.02 && n[1].end > 3.9, "{n:?}");
        assert!(t.band(0, &[0]).0.parts.is_empty(), "who is left out isn't there");
    }

    #[test]
    fn an_open_hat_rings_until_it_is_shut() {
        let note = |start, pitch| Note { start, end: start + 0.1, pitch, loud: 0.8 };
        let mut n = [note(0.0, 46), note(0.5, 38), note(1.0, 42), note(1.5, 46)];
        sticks(&mut n, &vec![Did::default(); 4], false);
        assert_eq!((n[0].end, n[1].end, n[3].end), (1.0, 0.6, 4.0));
    }

    #[test]
    fn a_hand_goes_down_from_the_lowest_string() {
        let chord = || (0..6).map(|s| fret(s, 0, Hand::default())).collect::<Vec<_>>();
        let (song, _) = tab(25, vec![chord()]).band(0, &[]);
        let n = &song.parts[0].notes;
        assert!(n.windows(2).all(|n| n[0].start < n[1].start && n[0].pitch < n[1].pitch), "{n:?}");
        assert!(n[5].start - n[0].start < 0.04);
    }
}
