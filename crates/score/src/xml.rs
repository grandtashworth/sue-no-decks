//! MusicXML, which MuseScore, Finale, Sibelius, Dorico and most other notation programs open.

use crate::{BAR, Kind, Song, Staff, Written, value};
use std::fmt::Write;

fn safe(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The note's letter, how much it is raised, and its octave, spelt to suit the key.
fn spell(pitch: u8, key: i8) -> (char, i8, i32) {
    const SHARP: [(char, i8); 12] =
        [('C', 0), ('C', 1), ('D', 0), ('D', 1), ('E', 0), ('F', 0), ('F', 1), ('G', 0), ('G', 1), ('A', 0), ('A', 1), ('B', 0)];
    const FLAT: [(char, i8); 12] =
        [('C', 0), ('D', -1), ('D', 0), ('E', -1), ('E', 0), ('F', 0), ('G', -1), ('G', 0), ('A', -1), ('A', 0), ('B', -1), ('B', 0)];
    let (l, a) = if key < 0 { FLAT } else { SHARP }[pitch as usize % 12];
    (l, a, i32::from(pitch) / 12 - 1)
}

/// Where a drum is written on the staff, and whether its head is a cross.
fn drum(pitch: u8) -> (char, u8, bool) {
    match pitch {
        35 | 36 => ('F', 4, false),
        37..=40 => ('C', 5, false),
        41 | 43 => ('A', 4, false),
        45 | 47 => ('D', 5, false),
        48 | 50 => ('E', 5, false),
        44 => ('D', 4, true),
        42 | 46 => ('G', 5, true),
        51 | 53 | 59 => ('F', 5, true),
        _ => ('A', 5, true),
    }
}

pub fn musicxml(song: &Song) -> String {
    let score = song.write();
    let mut o = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE score-partwise PUBLIC \"-//Recordare//DTD MusicXML 4.0 Partwise//EN\" \"http://www.musicxml.org/dtds/partwise.dtd\">\n<score-partwise version=\"4.0\">\n",
    );
    let _ = writeln!(
        o,
        "<work><work-title>{}</work-title></work>\n<identification><creator type=\"composer\">{}</creator><encoding><software>Sue-No-Decks</software></encoding></identification>\n<part-list>",
        safe(&song.title),
        safe(&song.artist)
    );
    for (i, s) in score.staves.iter().enumerate() {
        let (id, name) = (i + 1, safe(&s.part.name));
        let _ = write!(o, "<score-part id=\"P{id}\"><part-name>{name}</part-name>");
        let ch = if s.part.kind == Kind::Drums { 10 } else { [1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 12, 13, 14, 15, 16][i % 15] };
        if s.part.kind == Kind::Drums {
            let used = drums(s);
            for d in &used {
                let _ = write!(o, "<score-instrument id=\"P{id}-I{d}\"><instrument-name>{}</instrument-name></score-instrument>", drum_name(*d));
            }
            for d in &used {
                let _ = write!(
                    o,
                    "<midi-instrument id=\"P{id}-I{d}\"><midi-channel>10</midi-channel><midi-unpitched>{}</midi-unpitched></midi-instrument>",
                    d + 1
                );
            }
        } else {
            let _ = write!(
                o,
                "<score-instrument id=\"P{id}-I1\"><instrument-name>{name}</instrument-name></score-instrument><midi-instrument id=\"P{id}-I1\"><midi-channel>{ch}</midi-channel><midi-program>{}</midi-program></midi-instrument>",
                s.part.kind.program() + 1
            );
        }
        o.push_str("</score-part>\n");
    }
    o.push_str("</part-list>\n");
    for (i, s) in score.staves.iter().enumerate() {
        let _ = writeln!(o, "<part id=\"P{}\">", i + 1);
        for (b, bar) in s.bars.iter().enumerate() {
            let _ = writeln!(o, "<measure number=\"{}\">", b + 1);
            if b == 0 {
                let mode = if score.minor { "minor" } else { "major" };
                let clef = match s.part.kind {
                    Kind::Drums => "<sign>percussion</sign>",
                    // Guitar and bass are written an octave above how they sound.
                    Kind::Guitar => "<sign>G</sign><line>2</line><clef-octave-change>-1</clef-octave-change>",
                    Kind::Bass => "<sign>F</sign><line>4</line><clef-octave-change>-1</clef-octave-change>",
                    _ => "<sign>G</sign><line>2</line>",
                };
                let _ = writeln!(
                    o,
                    "<attributes><divisions>{}</divisions><key><fifths>{}</fifths><mode>{mode}</mode></key><time><beats>{BAR}</beats><beat-type>4</beat-type></time><clef>{clef}</clef></attributes>",
                    score.steps,
                    if s.part.kind == Kind::Drums { 0 } else { score.key }
                );
                if i == 0 {
                    let t = score.tempo.round();
                    let _ = writeln!(
                        o,
                        "<direction placement=\"above\"><direction-type><metronome><beat-unit>quarter</beat-unit><per-minute>{t}</per-minute></metronome></direction-type><sound tempo=\"{t}\"/></direction>"
                    );
                }
            }
            for beat in bar {
                if beat.notes.is_empty() {
                    let _ = writeln!(o, "<note><rest/>{}</note>", length(beat.len, score.steps, ""));
                }
                for (n, w) in beat.notes.iter().enumerate() {
                    note(&mut o, s, i + 1, w, n > 0, beat.len, score.steps, score.key);
                }
            }
            o.push_str("</measure>\n");
        }
        o.push_str("</part>\n");
    }
    o.push_str("</score-partwise>\n");
    o
}

fn drums(s: &Staff) -> std::collections::BTreeSet<u8> {
    s.bars.iter().flatten().flat_map(|b| &b.notes).map(|n| n.pitch).collect()
}

fn drum_name(d: u8) -> &'static str {
    match d {
        35 | 36 => "Bass Drum",
        37..=40 => "Snare",
        42 | 44 => "Hi-hat",
        46 => "Open Hi-hat",
        41 | 43 | 45 | 47 | 48 | 50 => "Tom",
        51 | 53 | 59 => "Ride",
        _ => "Crash",
    }
}

fn length(len: usize, steps: usize, ties: &str) -> String {
    let (v, dotted, triplet) = value(len, steps);
    let name = match v {
        1 => "whole",
        2 => "half",
        4 => "quarter",
        8 => "eighth",
        _ => "16th",
    };
    let dot = if dotted { "<dot/>" } else { "" };
    let three = if triplet { "<time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification>" } else { "" };
    format!("<duration>{len}</duration>{ties}<voice>1</voice><type>{name}</type>{dot}{three}")
}

#[allow(clippy::too_many_arguments)]
fn note(o: &mut String, s: &Staff, id: usize, w: &Written, chord: bool, len: usize, steps: usize, key: i8) {
    o.push_str(if chord { "<note><chord/>" } else { "<note>" });
    let drums = s.part.kind == Kind::Drums;
    let cross = if drums {
        let (l, oct, cross) = drum(w.pitch);
        let _ = write!(o, "<unpitched><display-step>{l}</display-step><display-octave>{oct}</display-octave></unpitched>");
        cross
    } else {
        let (l, a, oct) = spell(w.pitch, key);
        let alter = if a == 0 { String::new() } else { format!("<alter>{a}</alter>") };
        let _ = write!(o, "<pitch><step>{l}</step>{alter}<octave>{oct}</octave></pitch>");
        false
    };
    let (mut ties, mut tied) = (String::new(), String::new());
    for (yes, kind) in [(w.tied, "stop"), (w.on, "start")] {
        if yes && !drums {
            let _ = write!(ties, "<tie type=\"{kind}\"/>");
            let _ = write!(tied, "<tied type=\"{kind}\"/>");
        }
    }
    let mut body = length(len, steps, &ties);
    if drums {
        body = body.replace("<voice>", &format!("<instrument id=\"P{id}-I{}\"/><voice>", w.pitch));
    }
    o.push_str(&body);
    if cross {
        o.push_str("<notehead>x</notehead>");
    }
    let frets = if matches!(s.part.kind, Kind::Guitar | Kind::Bass) {
        format!("<technical><string>{}</string><fret>{}</fret></technical>", w.string, w.fret)
    } else {
        String::new()
    };
    if !tied.is_empty() || !frets.is_empty() {
        let _ = write!(o, "<notations>{tied}{frets}</notations>");
    }
    o.push_str("</note>\n");
}

#[test]
fn notation_is_spelt_for_the_key() {
    assert_eq!(spell(70, -2), ('B', -1, 4));
    assert_eq!(spell(66, 2), ('F', 1, 4));
    let mut song = crate::tests::song();
    song.title = "Rust & <Bones>".into();
    let x = musicxml(&song);
    assert!(x.contains("Rust &amp; &lt;Bones&gt;"));
    assert_eq!(x.matches("<measure ").count(), 8);
    assert_eq!(x.matches("<tie type=\"start\"/>").count(), x.matches("<tie type=\"stop\"/>").count());
}
