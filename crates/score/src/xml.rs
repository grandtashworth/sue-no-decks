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

/// A script as sheet music, with its own time, loudness, accents, short and held notes, slurs and
/// the names of the parts of the song.
pub fn script(s: &crate::script::Script) -> String {
    use crate::script::{LOUD, Mark, Q, bar, beat};
    let mut o = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE score-partwise PUBLIC \"-//Recordare//DTD MusicXML 4.0 Partwise//EN\" \"http://www.musicxml.org/dtds/partwise.dtd\">\n<score-partwise version=\"4.0\">\n",
    );
    let _ = writeln!(
        o,
        "<work><work-title>{}</work-title></work>\n<identification><creator type=\"composer\">{}</creator><encoding><software>Sue-No-Decks</software></encoding></identification>\n<part-list>",
        safe(&s.title),
        safe(&s.artist)
    );
    for (i, l) in s.lines.iter().enumerate() {
        let _ = write!(o, "<score-part id=\"P{0}\"><part-name>{1}</part-name>", i + 1, safe(&l.name));
        let used: std::collections::BTreeSet<u8> = l.notes.iter().map(|n| n.pitch).filter(|_| l.drums()).collect();
        for d in &used {
            let _ = write!(o, "<score-instrument id=\"P{}-I{d}\"><instrument-name>{}</instrument-name></score-instrument>", i + 1, drum_name(*d));
        }
        for d in &used {
            let _ = write!(
                o,
                "<midi-instrument id=\"P{}-I{d}\"><midi-channel>10</midi-channel><midi-unpitched>{}</midi-unpitched></midi-instrument>",
                i + 1,
                d + 1
            );
        }
        o.push_str("</score-part>\n");
    }
    o.push_str("</part-list>\n");
    let (long, one, bars) = (bar(s.time), beat(s.time), s.bars());
    for (i, l) in s.lines.iter().enumerate() {
        let _ = writeln!(o, "<part id=\"P{}\">", i + 1);
        let kind = l.says.get("kind").map_or("", |k| k);
        let mut mid: Vec<u8> = l.notes.iter().map(|n| n.pitch).collect();
        mid.sort_unstable();
        let mid = mid.get(mid.len() / 2).copied().unwrap_or(60);
        let (mut level, mut slur) = (usize::MAX, false);
        for b in 0..bars {
            let _ = writeln!(o, "<measure number=\"{}\">", b + 1);
            if b == 0 {
                let clef = match kind {
                    "drums" => "<sign>percussion</sign>",
                    "guitar" => "<sign>G</sign><line>2</line><clef-octave-change>-1</clef-octave-change>",
                    "bass" => "<sign>F</sign><line>4</line><clef-octave-change>-1</clef-octave-change>",
                    _ if mid < 57 => "<sign>F</sign><line>4</line>",
                    _ => "<sign>G</sign><line>2</line>",
                };
                let _ = writeln!(
                    o,
                    "<attributes><divisions>{Q}</divisions><key><fifths>{}</fifths><mode>{}</mode></key><time><beats>{}</beats><beat-type>{}</beat-type></time><clef>{clef}</clef></attributes>",
                    if l.drums() { 0 } else { s.key.0 },
                    if s.key.1 { "minor" } else { "major" },
                    s.time.0,
                    s.time.1
                );
                if i == 0 {
                    let unit = match one * 2 / Q {
                        3 => "<beat-unit>quarter</beat-unit><beat-unit-dot/>",
                        4 => "<beat-unit>half</beat-unit>",
                        1 => "<beat-unit>eighth</beat-unit>",
                        _ => "<beat-unit>quarter</beat-unit>",
                    };
                    let _ = writeln!(
                        o,
                        "<direction placement=\"above\"><direction-type><metronome>{unit}<per-minute>{:.0}</per-minute></metronome></direction-type><sound tempo=\"{:.1}\"/></direction>",
                        s.bpm,
                        s.bpm * one as f32 / Q as f32
                    );
                }
            }
            if let Some(f) = s.form.iter().find(|f| f.1 == b + 1).filter(|_| i == 0) {
                let _ =
                    writeln!(o, "<direction placement=\"above\"><direction-type><rehearsal>{}</rehearsal></direction-type></direction>", safe(&f.0));
            }
            let all = s.cut(l, b as u32 * long, (b as u32 + 1) * long);
            // Three of a triplet stand under one bracket.
            let mut three = 0;
            for (k, (len, value, on)) in all.iter().enumerate() {
                let triplet = value.ends_with('t');
                let (begin, end) = if triplet {
                    let begin = three == 0;
                    three += len;
                    let end = three >= Q && three.is_multiple_of(Q) || all.get(k + 1).is_none_or(|n| !n.1.ends_with('t'));
                    three = if end { 0 } else { three };
                    (begin, end)
                } else {
                    (false, false)
                };
                let kind = value.trim_end_matches(['.', 't']);
                let name = ["whole", "half", "quarter", "eighth", "16th", "32nd"][match kind {
                    "1" => 0,
                    "2" => 1,
                    "4" => 2,
                    "8" => 3,
                    "16" => 4,
                    _ => 5,
                }];
                let mut shape = format!("<voice>1</voice><type>{name}</type>");
                shape += if value.ends_with('.') { "<dot/>" } else { "" };
                let ratio =
                    if triplet { "<time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification>" } else { "" };
                let tuplet = format!("{}{}", if begin { "<tuplet type=\"start\"/>" } else { "" }, if end { "<tuplet type=\"stop\"/>" } else { "" });
                if on.is_empty() {
                    let marks = if tuplet.is_empty() { String::new() } else { format!("<notations>{tuplet}</notations>") };
                    let _ = writeln!(o, "<note><rest/><duration>{len}</duration>{shape}{ratio}{marks}</note>");
                    continue;
                }
                if let Some(v) = on.iter().filter(|n| !n.1).map(|n| n.0.loud).reduce(f32::max) {
                    let is = (0..8).min_by(|a, b| (LOUD[*a].1 - v).abs().total_cmp(&(LOUD[*b].1 - v).abs())).unwrap_or(4);
                    if is != level {
                        let _ = writeln!(
                            o,
                            "<direction placement=\"below\"><direction-type><dynamics><{}/></dynamics></direction-type></direction>",
                            LOUD[is].0
                        );
                        level = is;
                    }
                }
                let mut seen = Vec::new();
                for (n, was, goes) in on {
                    let place = drum(n.pitch);
                    // Two drums on one line can only be written once.
                    if l.drums() && seen.contains(&place) {
                        continue;
                    }
                    seen.push(place);
                    let first = seen.len() == 1;
                    o.push_str(if first { "<note>" } else { "<note><chord/>" });
                    let (mut ties, mut marks) = (String::new(), String::new());
                    if l.drums() {
                        let _ =
                            write!(o, "<unpitched><display-step>{}</display-step><display-octave>{}</display-octave></unpitched>", place.0, place.1);
                    } else {
                        let (step, a, oct) = spell(n.pitch, s.key.0);
                        let alter = if a == 0 { String::new() } else { format!("<alter>{a}</alter>") };
                        let _ = write!(o, "<pitch><step>{step}</step>{alter}<octave>{oct}</octave></pitch>");
                    }
                    for (_, t) in [(*was, "stop"), (*goes, "start")].iter().filter(|t| t.0) {
                        let _ = write!(ties, "<tie type=\"{t}\"/>");
                        let _ = write!(marks, "<tied type=\"{t}\"/>");
                    }
                    if first {
                        if slur && !was {
                            marks += "<slur type=\"stop\"/>";
                            slur = false;
                        }
                        if n.slur && !goes {
                            marks += "<slur type=\"start\"/>";
                            slur = true;
                        }
                        marks += &tuplet;
                        marks += match n.mark {
                            _ if *was => "",
                            Mark::Plain => "",
                            Mark::Short => "<articulations><staccato/></articulations>",
                            Mark::Accent => "<articulations><accent/></articulations>",
                            Mark::Hammer => "<articulations><accent/><staccato/></articulations>",
                            Mark::Held => "<articulations><tenuto/></articulations>",
                        };
                    }
                    let _ = write!(o, "<duration>{len}</duration>{ties}");
                    if l.drums() {
                        let _ = write!(o, "<instrument id=\"P{}-I{}\"/>", i + 1, n.pitch);
                    }
                    let _ = write!(o, "{shape}{ratio}{}", if l.drums() && place.2 { "<notehead>x</notehead>" } else { "" });
                    if !marks.is_empty() {
                        let _ = write!(o, "<notations>{marks}</notations>");
                    }
                    o.push_str("</note>\n");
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
