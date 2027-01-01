//! A MIDI file. Notes keep the timing they were played with, and the tempo follows the song
//! bar by bar, so the parts line up with the separated sound in a mixing program.

use crate::{BAR, Kind, Note, Song};

const TICKS: f32 = 480.0;

fn number(out: &mut Vec<u8>, n: u32) {
    let mut bytes = vec![(n & 127) as u8];
    let mut n = n >> 7;
    while n > 0 {
        bytes.push((n & 127) as u8 | 128);
        n >>= 7;
    }
    out.extend(bytes.iter().rev());
}

fn track(mut events: Vec<(u32, u8, Vec<u8>)>, out: &mut Vec<u8>) {
    // At the same moment, notes end before others start.
    events.sort_by_key(|e| (e.0, e.1));
    let (mut body, mut now) = (Vec::new(), 0);
    for (at, _, bytes) in events {
        number(&mut body, at - now);
        body.extend(bytes);
        now = at;
    }
    body.extend([0, 0xff, 0x2f, 0]);
    out.extend(b"MTrk");
    out.extend((body.len() as u32).to_be_bytes());
    out.extend(body);
}

fn named(kind: u8, text: &str) -> Vec<u8> {
    let mut b = vec![0xff, kind];
    number(&mut b, text.len() as u32);
    b.extend(text.as_bytes());
    b
}

pub fn midi(song: &Song) -> Vec<u8> {
    let score = song.write();
    let parts: Vec<_> = song.parts.iter().filter(|p| !p.notes.is_empty()).collect();
    let mut out = Vec::from(b"MThd\0\0\0\x06\0\x01");
    out.extend((parts.len() as u16 + 1).to_be_bytes());
    out.extend((TICKS as u16).to_be_bytes());

    // The sound starts before its first bar, so an opening bar of its own makes up the time.
    let lead = song.beats.first().copied().unwrap_or(0.0).max(0.0);
    let shift = if lead > 0.02 { BAR as f32 } else { 0.0 };
    let tick = |t: f32| {
        let b = song.beat(t);
        let b = if t < lead && shift > 0.0 { t / lead * shift } else { b + shift };
        (b.max(0.0) * TICKS).round() as u32
    };
    let tempo = |beat: f32, seconds: f32| {
        let us = (seconds * 1e6).clamp(1000.0, 16_777_215.0) as u32;
        ((beat * TICKS) as u32, 1, vec![0xff, 0x51, 3, (us >> 16) as u8, (us >> 8) as u8, us as u8])
    };
    let mut first = vec![
        (0, 0, named(3, &song.title)),
        (0, 0, vec![0xff, 0x58, 4, BAR as u8, 2, 24, 8]),
        (0, 0, vec![0xff, 0x59, 2, score.key as u8, score.minor.into()]),
    ];
    if shift > 0.0 {
        first.push(tempo(0.0, lead / shift));
    }
    for (i, bar) in song.beats.windows(BAR + 1).step_by(BAR).enumerate() {
        first.push(tempo((i * BAR) as f32 + shift, (bar[BAR] - bar[0]) / BAR as f32));
    }
    track(first, &mut out);

    let mut free = (0..16u8).filter(|c| *c != 9).cycle();
    for p in parts {
        let ch = if p.kind == Kind::Drums { 9 } else { free.next().unwrap_or(0) };
        let mut events = vec![(0, 0, named(3, &p.name)), (0, 1, vec![0xc0 | ch, p.kind.program()])];
        for n in &p.notes {
            let a = tick(n.start);
            events.push((a, 3, vec![0x90 | ch, n.pitch & 127, (n.loud * 100.0 + 25.0).clamp(1.0, 127.0) as u8]));
            events.push((tick(n.end).max(a + 1), 2, vec![0x80 | ch, n.pitch & 127, 0]));
        }
        track(events, &mut out);
    }
    out
}

#[test]
fn a_midi_file_with_every_part() {
    let song = crate::tests::song();
    let m = midi(&song);
    assert_eq!(&m[..14], b"MThd\0\0\0\x06\0\x01\0\x05\x01\xe0");
    assert_eq!(m.windows(4).filter(|w| w == b"MTrk").count(), 5);
    // The song starts a second in: one bar of four beats at a quarter of a second each.
    assert!(m.windows(6).any(|w| w == [0xff, 0x51, 3, 0x03, 0xd0, 0x90]), "250000 microseconds a beat");
}

/// One line of a MIDI file, with its times in seconds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub name: String,
    /// Which track of the file it is in, from 0.
    pub track: usize,
    pub drums: bool,
    pub notes: Vec<Note>,
}

/// One message for an instrument: notes, bends, pedals, wheels, everything that has a channel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Message {
    /// Seconds from the beginning.
    pub at: f32,
    /// Which track of the file it is in, from 0.
    pub track: usize,
    pub bytes: [u8; 3],
}

/// Read a MIDI file: any number of tracks and any number of speeds. `None` if it isn't one.
pub fn read(file: &[u8]) -> Option<Vec<Track>> {
    Some(both(file)?.0)
}

/// Everything in it that an instrument has to be told, in the order of time.
pub fn messages(file: &[u8]) -> Option<Vec<Message>> {
    Some(both(file)?.1)
}

fn both(file: &[u8]) -> Option<(Vec<Track>, Vec<Message>)> {
    let word = |at: usize| file.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let half = |at: usize| file.get(at..at + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
    if file.get(..4)? != b"MThd" {
        return None;
    }
    let per_beat = half(12)?;
    if per_beat == 0 || per_beat & 0x8000 != 0 {
        return None; // counted in film frames, which nobody uses for songs
    }
    // Ticks first: a change of speed in one track counts for all of them.
    let (mut speeds, mut raw) = (vec![(0u32, 500_000u32)], Vec::new());
    let mut at = 8 + word(4)?;
    while let (Some(id), Some(long)) = (file.get(at..at + 4), word(at + 4)) {
        let body = file.get(at + 8..(at + 8).checked_add(long)?)?;
        if id == b"MTrk" {
            raw.push(events(body, &mut speeds)?);
        }
        at += 8 + long;
    }
    speeds.sort_by_key(|s| s.0);
    let time = |tick: u32| {
        let (mut t, mut from, mut speed) = (0f64, 0, 500_000);
        for &(k, s) in speeds.iter().take_while(|s| s.0 <= tick) {
            t += f64::from(k - from) * f64::from(speed);
            (from, speed) = (k, s);
        }
        ((t + f64::from(tick - from) * f64::from(speed)) / f64::from(per_beat) / 1e6) as f32
    };
    let (mut out, mut told) = (Vec::new(), Vec::new());
    for (track, (name, notes, all)) in raw.into_iter().enumerate() {
        told.extend(all.into_iter().map(|(tick, bytes)| Message { at: time(tick), track, bytes }));
        for drums in [false, true] {
            let mut notes: Vec<Note> = (notes.iter().filter(|n| (n.0 == 9) == drums))
                .map(|&(_, pitch, loud, a, b)| Note { start: time(a), end: time(b), pitch, loud: f32::from(loud) / 127.0 })
                .collect();
            notes.sort_by(|a, b| a.start.total_cmp(&b.start));
            if !notes.is_empty() {
                out.push(Track { name: name.clone(), track, drums, notes });
            }
        }
    }
    // Those at the same time stay in the order of the file.
    told.sort_by(|a: &Message, b| a.at.total_cmp(&b.at));
    Some((out, told))
}

/// A track before its speeds are known: its name, its notes, and all that is told, by ticks.
type Chunk = (String, Vec<Raw>, Vec<(u32, [u8; 3])>);
/// Channel, pitch, how hard, and the ticks it starts and ends at.
type Raw = (u8, u8, u8, u32, u32);

fn events(b: &[u8], speeds: &mut Vec<(u32, u32)>) -> Option<Chunk> {
    let (mut i, mut tick, mut status, mut name) = (0, 0u32, 0, String::new());
    let mut on: Vec<(u8, u8, u8, u32)> = Vec::new();
    let (mut notes, mut all): (Vec<Raw>, _) = (Vec::new(), Vec::new());
    let number = |i: &mut usize| {
        let mut n = 0u32;
        for _ in 0..4 {
            let c = *b.get(*i)?;
            *i += 1;
            n = n << 7 | u32::from(c & 127);
            if c < 128 {
                break;
            }
        }
        Some(n)
    };
    while i < b.len() {
        tick = tick.checked_add(number(&mut i)?)?;
        if b.get(i)? & 0x80 != 0 {
            status = b[i];
            i += 1;
        }
        if matches!(status, 0xF0 | 0xF7 | 0xFF) {
            let kind = if status == 0xFF { *b.get(i)? } else { 0 };
            i += usize::from(status == 0xFF);
            let long = number(&mut i)? as usize;
            let data = b.get(i..i + long)?;
            match (status, kind, data) {
                (0xFF, 3, _) => name = String::from_utf8_lossy(data).into_owned(),
                (0xFF, 0x51, &[x, y, z]) => speeds.push((tick, u32::from_be_bytes([0, x, y, z]))),
                _ => {}
            }
            i += long;
            continue;
        }
        let (ch, x) = (status & 15, *b.get(i)?);
        let y = if matches!(status >> 4, 0xC | 0xD) { 0 } else { *b.get(i + 1)? };
        i += if matches!(status >> 4, 0xC | 0xD) { 1 } else { 2 };
        if status >> 4 >= 8 {
            all.push((tick, [status, x & 127, y & 127]));
        }
        if matches!(status >> 4, 8 | 9) {
            // The same note struck again ends the one before.
            if let Some(k) = on.iter().position(|n| (n.0, n.1) == (ch, x)) {
                let n = on.remove(k);
                notes.push((n.0, n.1, n.2, n.3, tick));
            }
            if status >> 4 == 9 && y > 0 {
                on.push((ch, x, y, tick));
            }
        }
    }
    notes.extend(on.into_iter().map(|n| (n.0, n.1, n.2, n.3, tick)));
    Some((name, notes, all))
}

#[test]
fn a_file_read_back_has_the_same_notes() {
    let song = crate::tests::song();
    let back = read(&midi(&song)).unwrap();
    for p in &song.parts {
        let t = back.iter().find(|t| t.name == p.name && t.drums == (p.kind == crate::Kind::Drums)).unwrap();
        assert_eq!(t.notes.len(), p.notes.len(), "{}", p.name);
        let mut was: Vec<_> = p.notes.iter().map(|n| (n.start, n.pitch)).collect();
        was.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (a, b) in t.notes.iter().zip(&was) {
            assert!((a.start - b.0).abs() < 0.03, "{} at {} not {}", a.pitch, a.start, b.0);
        }
    }
    let told = messages(&midi(&song)).unwrap();
    let struck = told.iter().filter(|m| m.bytes[0] >> 4 == 9 && m.bytes[2] > 0).count();
    assert_eq!(struck, song.parts.iter().map(|p| p.notes.len()).sum::<usize>());
    assert!(told.is_sorted_by(|a, b| a.at <= b.at));
    assert!(read(b"not a song").is_none() && read(&midi(&song)[..60]).is_none());
}
