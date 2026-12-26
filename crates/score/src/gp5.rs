//! Guitar Pro 5, which TuxGuitar, Guitar Pro and MuseScore open. The format has no public
//! description; this is what those programs write and read. All numbers are little-endian.

use crate::{BAR, Kind, Score, Song, value};

#[derive(Default)]
struct Out(Vec<u8>);

impl Out {
    fn int(&mut self, n: i32) {
        self.0.extend(n.to_le_bytes());
    }

    fn ints(&mut self, n: &[i32]) {
        n.iter().for_each(|n| self.int(*n));
    }

    /// Old programs read these as one byte a letter.
    fn latin(text: &str) -> Vec<u8> {
        text.chars().map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?')).take(200).collect()
    }

    fn text(&mut self, text: &str) {
        let t = Self::latin(text);
        self.int(t.len() as i32 + 1);
        self.0.push(t.len() as u8);
        self.0.extend(t);
    }

    fn fixed(&mut self, text: &str, room: usize) {
        let mut t = Self::latin(text);
        t.truncate(room);
        self.0.push(t.len() as u8);
        t.resize(room, 0);
        self.0.extend(t);
    }
}

pub fn gp5(song: &Song) -> Vec<u8> {
    let score = song.write();
    let mut o = Out::default();
    o.fixed("FICHIER GUITAR PRO v5.00", 30);
    for t in [&song.title, "", &song.artist, "", "", "", "", "Sue-No-Decks", ""] {
        o.text(t);
    }
    o.int(1);
    o.text("Written down by ear, by a computer. Check it before you trust it.");
    o.int(0); // lyrics: none
    for _ in 0..5 {
        o.ints(&[1, 0]);
    }
    o.ints(&[210, 297, 10, 10, 15, 10, 100]);
    o.0.extend([0xff, 0x01]);
    for t in [
        "%TITLE%",
        "%SUBTITLE%",
        "%ARTIST%",
        "%ALBUM%",
        "Words by %WORDS%",
        "Music by %MUSIC%",
        "Words & Music by %WORDSMUSIC%",
        "Copyright %COPYRIGHT%",
        "All Rights Reserved",
        "Page %N%/%P%",
        "",
    ] {
        o.text(t);
    }
    o.int(score.tempo.round() as i32);
    o.0.push(score.key as u8);
    o.int(0);
    // Each part has a channel of its own; the tenth is always the drums.
    let mut free = (0..64).filter(|c| c % 16 != 9);
    let channels: Vec<i32> = score.staves.iter().map(|s| if s.part.kind == Kind::Drums { 9 } else { free.next().unwrap_or(0) }).collect();
    for c in 0..64 {
        let part = channels.iter().position(|x| *x == c).map(|i| score.staves[i].part);
        o.int(part.map_or(25, |p| p.kind.program().into()));
        o.0.extend([13, 8, 0, 0, 0, 0, 0, 0]);
    }
    o.0.extend([0xff; 38]); // no codas or segnos
    o.int(0);
    let bars = score.staves.first().map_or(0, |s| s.bars.len());
    o.ints(&[bars as i32, score.staves.len() as i32]);
    for i in 0..bars {
        if i > 0 {
            o.0.push(0);
        }
        // The first bar says the time and the key; the rest carry on.
        if i == 0 {
            o.0.extend([0x43, BAR as u8, 4, score.key as u8, score.minor.into(), 2, 2, 2, 2]);
        } else {
            o.0.push(0);
        }
        o.0.extend([0, 0]);
    }
    for (s, ch) in score.staves.iter().zip(&channels) {
        let drums = s.part.kind == Kind::Drums;
        o.0.extend([0, if drums { 0x09 } else { 0x08 }]);
        o.fixed(&s.part.name, 40);
        o.int(if drums { 6 } else { s.tuning.strings.len() as i32 });
        for i in 0..7 {
            o.int(s.tuning.strings.get(i).map_or(if drums && i < 6 { 0 } else { -1 }, |s| i32::from(*s)));
        }
        o.ints(&[1, ch + 1, ch + 1, i32::from(s.tuning.frets).max(24), 0]);
        o.0.extend([255, 80, 80, 0]);
        // Show both notation and tab. The rest is sound settings only Guitar Pro has.
        o.0.extend([3, 0, 0, 0, 0]);
        o.ints(&[0, 0, 0]);
        o.0.extend([0; 12]);
        o.ints(&[-1, 0, 0]);
        o.0.extend([0, 0, 0]);
    }
    o.0.extend([0, 0]);
    for bar in 0..bars {
        for s in &score.staves {
            voice(&mut o, &score, &s.bars[bar]);
            o.int(0); // no second voice
            o.0.push(0);
        }
    }
    o.0
}

fn voice(o: &mut Out, score: &Score, beats: &[crate::Beat]) {
    o.int(beats.len() as i32);
    for b in beats {
        let (v, dotted, triplet) = value(b.len, score.steps);
        let rest = b.notes.is_empty();
        o.0.push(u8::from(dotted) | u8::from(triplet) << 5 | u8::from(rest) << 6);
        if rest {
            o.0.push(2);
        }
        // Whole is -2, half -1, quarter 0, and so on.
        o.0.push((v.trailing_zeros() as i8 - 2) as u8);
        if triplet {
            o.int(3);
        }
        o.0.push(b.notes.iter().fold(0, |bits, n| bits | 1 << (7 - n.string)));
        let mut notes = b.notes.clone();
        notes.sort_by_key(|n| n.string);
        for n in notes {
            let loud = (n.loud * 5.0 + 3.0).clamp(3.0, 8.0) as u8;
            o.0.extend([0x30, if n.tied { 2 } else { 1 }, loud, if n.tied { 0 } else { n.fret }, 0]);
        }
        o.0.extend([0, 0]);
    }
}

#[test]
fn a_guitar_pro_file_begins_as_one() {
    let f = gp5(&crate::tests::song());
    assert_eq!(&f[..25], b"\x18FICHIER GUITAR PRO v5.00");
    assert!(f.windows(12).any(|w| w == b"Cold Harbour"));
}
