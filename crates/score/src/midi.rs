//! A MIDI file. Notes keep the timing they were played with, and the tempo follows the song
//! bar by bar, so the parts line up with the separated sound in a mixing program.

use crate::{BAR, Kind, Song};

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
