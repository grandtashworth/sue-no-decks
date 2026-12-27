//! Holds a song script against the rules a copyist and a teacher of harmony would: can it be
//! played, does it stay in the key, do the players clash, does the same bar say the same thing
//! every time. It finds where a score is probably wrong. It doesn't know if a song is any good.

use crate::script::{Event, Line, Script, bar, beat, name};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub test: &'static str,
    pub line: String,
    /// From 1.
    pub bar: usize,
    pub says: String,
}

#[derive(Clone, Debug)]
pub struct Mark {
    pub test: &'static str,
    pub asks: &'static str,
    /// Of a hundred, and how many notes were looked at. None looked at: it says nothing.
    pub of: f32,
    pub looked: usize,
}

#[derive(Clone, Debug)]
pub struct Report {
    pub marks: Vec<Mark>,
    pub findings: Vec<Finding>,
}

pub const TESTS: [(&str, &str); 7] = [
    ("RANGE", "can the instrument reach the note?"),
    ("HANDS", "can one player play it?"),
    ("KEY", "is it in the key, or passing through?"),
    ("HARMONY", "do the players clash on a beat?"),
    ("LINE", "does a tune move like a tune, without a lone jump of an octave?"),
    ("CRUMBS", "is a note whole, or broken into bits?"),
    ("FORM", "does a bar that comes back say the same again?"),
];

impl Report {
    /// The mean of what could be tested, of a hundred.
    pub fn total(&self) -> f32 {
        let m: Vec<f32> = self.marks.iter().filter(|m| m.looked > 0).map(|m| m.of).collect();
        if m.is_empty() { 0.0 } else { m.iter().sum::<f32>() / m.len() as f32 }
    }

    pub fn text(&self) -> String {
        let mut o = format!("The score: {:.0} of 100. This says how well it is written, not how good the song is.\n\n", self.total());
        for m in &self.marks {
            let of = if m.looked == 0 { "  - ".into() } else { format!("{:>4.0}", m.of) };
            o += &format!("{of}  {:<8} {}\n", m.test, m.asks);
        }
        for m in &self.marks {
            let all: Vec<&Finding> = self.findings.iter().filter(|f| f.test == m.test).collect();
            if !all.is_empty() {
                o += &format!("\n{}, {} place{}\n", m.test, all.len(), if all.len() == 1 { "" } else { "s" });
            }
            all.iter().take(12).for_each(|f| o += &format!("  bar {:<4} {}: {}\n", f.bar, f.line, f.says));
            if all.len() > 12 {
                o += &format!("  and {} more\n", all.len() - 12);
            }
        }
        o
    }
}

/// The lowest and the highest note, by what the player is called, or else by its kind.
fn range(l: &Line) -> (u8, u8) {
    const ALL: [(&str, (u8, u8)); 16] = [
        ("trumpet", (52, 86)),
        ("trombone", (34, 74)),
        ("tuba", (24, 60)),
        ("horn", (34, 79)),
        ("sax", (44, 88)),
        ("flute", (59, 98)),
        ("clarinet", (50, 94)),
        ("oboe", (58, 91)),
        ("violin", (55, 103)),
        ("viola", (48, 91)),
        ("cello", (36, 81)),
        ("music box", (60, 108)),
        ("bass", (21, 67)),
        ("guitar", (27, 88)),
        ("piano", (21, 108)),
        ("organ", (24, 108)),
    ];
    let n = l.name.to_lowercase();
    let kind = l.says.get("kind").map_or("", |k| k);
    (ALL.iter().find(|a| n.contains(a.0)).or_else(|| ALL.iter().find(|a| a.0 == kind)))
        .map_or(if kind == "voice" { (36, 88) } else { (21, 108) }, |a| a.1)
}

/// Plays or sings one note at a time.
pub fn single(l: &Line) -> bool {
    let n = l.name.to_lowercase();
    ["bass", "voice"].contains(&l.says.get("kind").map_or("", |k| k))
        || ["trumpet", "trombone", "tuba", "horn", "sax", "flute", "clarinet", "oboe"].iter().any(|w| n.contains(w))
}

/// Notes of the key, with the raised sixth and seventh a minor key borrows.
fn scale(s: &Script) -> [bool; 12] {
    let major = (i32::from(s.key.0) * 7).rem_euclid(12) as usize;
    let mut all = [false; 12];
    [0, 2, 4, 5, 7, 9, 11].iter().for_each(|i| all[(major + i) % 12] = true);
    if s.key.1 {
        [6, 8].iter().for_each(|i| all[(major + i) % 12] = true);
    }
    all
}

/// Where each note goes on from: the one before it, and the one after.
fn beside(n: &[Event], i: usize) -> (Option<&Event>, Option<&Event>) {
    (n[..i].iter().rev().find(|m| m.at < n[i].at), n[i + 1..].iter().find(|m| m.at > n[i].at))
}

/// Jumps away about an octave and back again, all by itself.
fn astray(n: &[Event], i: usize, one: u32) -> Option<i32> {
    let (Some(a), Some(b)) = beside(n, i) else { return None };
    let near = n[i].at - a.at <= 2 * one && b.at - n[i].at <= 2 * one;
    let (x, y) = (i32::from(n[i].pitch) - i32::from(a.pitch), i32::from(n[i].pitch) - i32::from(b.pitch));
    (near && x.signum() == y.signum() && x.abs().min(y.abs()) >= 9 && (x.abs() - 12).abs().max((y.abs() - 12).abs()) <= 5).then(|| -12 * x.signum())
}

/// The same note again at once, and too short to be meant: what is left of a note cut in two.
fn crumb(n: &[Event], i: usize) -> bool {
    let (Some(a), b) = beside(n, i) else { return false };
    let short = |e: &Event| e.long <= 12;
    // Three quick ones after another are a figure.
    let run = b.is_some_and(|b| b.pitch == n[i].pitch && short(b) && b.at == n[i].at + n[i].long);
    a.pitch == n[i].pitch
        && a.at + a.long == n[i].at
        && short(&n[i])
        && !run
        && !(short(a) && i > 1 && n[i - 2].pitch == a.pitch && short(&n[i - 2]))
        && n[i].mark != crate::script::Mark::Accent
}

type Bar = BTreeMap<(u32, u8), Event>;

fn bars(l: &Line, long: u32, many: usize) -> Vec<Bar> {
    let mut out = vec![Bar::new(); many];
    for n in &l.notes {
        if let Some(b) = out.get_mut((n.at / long) as usize) {
            b.insert((n.at % long, n.pitch), *n);
        }
    }
    out
}

/// For each bar, the others that say nearly the same.
fn alike(all: &[Bar]) -> Vec<Vec<usize>> {
    let same = |a: &Bar, b: &Bar| {
        let both = a.keys().filter(|k| b.contains_key(k)).count();
        a.len().min(b.len()) >= 3 && both as f32 >= 0.7 * a.len().max(b.len()) as f32
    };
    (0..all.len()).map(|i| (0..all.len()).filter(|j| *j == i || same(&all[i], &all[*j])).collect()).collect()
}

/// What nearly all bars like this one have and it hasn't, and what it alone has.
fn odd(all: &[Bar], like: &[usize], b: usize) -> (Vec<Event>, Vec<(u32, u8)>) {
    if like.len() < 4 {
        return (vec![], vec![]);
    }
    let mut votes: BTreeMap<(u32, u8), usize> = BTreeMap::new();
    like.iter().flat_map(|j| all[*j].keys()).for_each(|k| *votes.entry(*k).or_default() += 1);
    let most = |v: usize| v * 4 >= like.len() * 3;
    let missing = votes
        .iter()
        .filter(|(k, v)| most(**v) && !all[b].contains_key(k))
        .filter_map(|(k, _)| like.iter().find_map(|j| all[*j].get(k)).copied())
        .collect();
    let extra = all[b].keys().filter(|k| votes[k] == 1).copied().collect();
    (missing, extra)
}

pub fn check(s: &Script) -> Report {
    let (long, one, many) = (bar(s.time), beat(s.time), s.bars());
    let mut found: Vec<Finding> = Vec::new();
    let mut looked = [0usize; 7];
    let key = scale(s);
    let tuned: Vec<&Line> = s.lines.iter().filter(|l| !l.drums()).collect();
    for l in &tuned {
        let mut say =
            |t: usize, at: u32, says: String| found.push(Finding { test: TESTS[t].0, line: l.name.clone(), bar: (at / long) as usize + 1, says });
        let (low, high) = range(l);
        let n = &l.notes;
        let alone = single(l);
        for i in 0..n.len() {
            let e = &n[i];
            looked[0] += 1;
            if !(low..=high).contains(&e.pitch) {
                say(0, e.at, format!("{} is outside {} to {}", name(e.pitch), name(low), name(high)));
            }
            if i == 0 || n[i - 1].at != e.at {
                looked[1] += 1;
                let on: Vec<u8> = n.iter().filter(|m| m.at <= e.at && m.at + m.long > e.at).map(|m| m.pitch).collect();
                if alone && on.len() > 1 {
                    say(1, e.at, format!("{} notes at once on an instrument that plays one", on.len()));
                } else if on.len() > 6 && l.name.to_lowercase().contains("guitar") {
                    say(1, e.at, format!("{} notes on six strings", on.len()));
                }
            }
            looked[2] += 1;
            if !key[e.pitch as usize % 12] {
                // Between two notes a step away it is on its way somewhere.
                let step = |m: Option<&Event>| m.is_some_and(|m| m.pitch.abs_diff(e.pitch) <= 2);
                let (a, b) = beside(n, i);
                if !(e.long < one && (step(a) || step(b))) {
                    say(2, e.at, format!("{} isn't in {}", name(e.pitch), crate::script::key_name(s.key)));
                }
            }
            if alone {
                looked[4] += 1;
                if astray(n, i, one).is_some() {
                    say(4, e.at, format!("{} jumps away and back", name(e.pitch)));
                }
            }
            looked[5] += 1;
            if crumb(n, i) {
                say(5, e.at, format!("{} again after no time at all", name(e.pitch)));
            }
        }
    }
    // On every beat: a semitone between two players that both hold it.
    for t in (0..many as u32 * long).step_by(one as usize) {
        let on: Vec<(&str, u8)> = tuned
            .iter()
            .flat_map(|l| l.notes.iter().filter(|n| n.at <= t && n.at + n.long >= t + one / 2).map(|n| (l.name.as_str(), n.pitch)))
            .collect();
        if on.iter().map(|x| x.0).collect::<BTreeSet<_>>().len() < 2 {
            continue;
        }
        looked[3] += 1;
        let clash = on.iter().enumerate().find_map(|(i, a)| {
            on[i + 1..].iter().find(|b| a.0 != b.0 && matches!((i32::from(a.1) - i32::from(b.1)).rem_euclid(12), 1 | 11)).map(|b| (a, b))
        });
        if let Some((a, b)) = clash {
            found.push(Finding {
                test: TESTS[3].0,
                line: a.0.into(),
                bar: (t / long) as usize + 1,
                says: format!("{} against {} of {}", name(a.1), name(b.1), b.0),
            });
        }
    }
    for l in &s.lines {
        let all = bars(l, long, many);
        let like = alike(&all);
        for (b, like) in like.iter().enumerate() {
            if like.len() < 4 {
                continue;
            }
            looked[6] += all[b].len();
            let (missing, extra) = odd(&all, like, b);
            let mut say = |says: String| found.push(Finding { test: TESTS[6].0, line: l.name.clone(), bar: b + 1, says });
            missing.iter().for_each(|m| say(format!("{} is missing, which {} bars like it have", name(m.pitch), like.len() - 1)));
            extra.iter().for_each(|m| say(format!("{} is in none of the {} bars like it", name(m.1), like.len() - 1)));
        }
    }
    let marks = (TESTS.iter().enumerate())
        .map(|(i, (test, asks))| {
            let bad = found.iter().filter(|f| f.test == *test).count() as f32;
            Mark { test, asks, of: 100.0 * (1.0 - bad / looked[i].max(1) as f32).max(0.0), looked: looked[i] }
        })
        .collect();
    Report { marks, findings: found }
}

/// Put right what the song itself contradicts, and leave the rest to a person. Returns what was
/// done. Notes broken into bits are left alone: on paper they look just like notes struck twice,
/// and only the recording knows which they are.
pub fn mend(s: &mut Script) -> Vec<Finding> {
    let (long, one, many) = (bar(s.time), beat(s.time), s.bars());
    let mut did = Vec::new();
    for l in &mut s.lines {
        let who = l.name.clone();
        let mut say =
            |test: usize, at: u32, says: String| did.push(Finding { test: TESTS[test].0, line: who.clone(), bar: (at / long) as usize + 1, says });
        l.notes.sort_by_key(|n| (n.at, n.pitch));
        if !l.drums() {
            let (low, high) = range(l);
            for n in &mut l.notes {
                let was = n.pitch;
                while n.pitch < low && n.pitch + 12 <= high {
                    n.pitch += 12;
                }
                while n.pitch > high && n.pitch >= low + 12 {
                    n.pitch -= 12;
                }
                if n.pitch != was {
                    say(0, n.at, format!("{} became {}", name(was), name(n.pitch)));
                }
            }
            if single(l) {
                // One at a time: a note ends where the next begins, and of two struck together the louder stays.
                let mut out: Vec<Event> = Vec::new();
                for n in &l.notes {
                    if let Some(o) = out.last_mut() {
                        if o.at == n.at && l.says.get("kind").is_some_and(|k| k == "voice") {
                            // Two singers on one line.
                        } else if o.at == n.at {
                            say(1, n.at, format!("one of {} and {} went", name(o.pitch), name(n.pitch)));
                            if (n.loud, n.long) > (o.loud, o.long) {
                                *o = *n;
                            }
                            continue;
                        }
                        o.long = o.long.min(n.at - o.at);
                    }
                    out.push(*n);
                }
                l.notes = out;
                // An octave that is a habit of the line is meant: only what is rare is a slip.
                let slips: Vec<(usize, i32)> = (0..l.notes.len()).filter_map(|i| Some((i, astray(&l.notes, i, one)?))).collect();
                if slips.len() * 12 <= l.notes.len() {
                    for (i, by) in slips {
                        let was = l.notes[i].pitch;
                        l.notes[i].pitch = (i32::from(was) + by) as u8;
                        say(4, l.notes[i].at, format!("{} became {}", name(was), name(l.notes[i].pitch)));
                    }
                }
            }
        }
        // The song corrects itself: what three of four like bars say, the odd one says too.
        let all = bars(l, long, many);
        let like = alike(&all);
        for (b, like) in like.iter().enumerate() {
            let (missing, extra) = odd(&all, like, b);
            let start = b as u32 * long;
            for m in missing {
                let at = start + m.at % long;
                // Another note in its place is the mistake. In a space that is free it was missed.
                let wrong = extra.iter().find(|x| x.0 == m.at % long).copied();
                if let Some(x) = wrong {
                    if let Some(n) = l.notes.iter_mut().find(|n| n.at == at && n.pitch == x.1) {
                        n.pitch = m.pitch;
                        say(6, at, format!("{} became {}", name(x.1), name(m.pitch)));
                    }
                } else {
                    l.notes.push(Event { at, ..m });
                    say(6, at, format!("{} put in", name(m.pitch)));
                }
            }
        }
        l.notes.sort_by_key(|n| (n.at, n.pitch));
        l.notes.dedup_by(|b, a| a.at == b.at && a.pitch == b.pitch);
    }
    did
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::HEAD;

    fn read(t: &str) -> Script {
        Script::read(&format!("{HEAD}\nkey: C major\n{t}")).unwrap()
    }

    #[test]
    fn a_clean_score_passes_and_every_fault_is_found() {
        let clean = read("== bass\nkind: bass\n1-6 | C2/4 E2/4 G2/4 C2/4\n== organ\nkind: keys\n1-6 | [C4 E4 G4]/1\n");
        let r = check(&clean);
        assert!(r.findings.is_empty() && r.total() > 99.9, "{}", r.text());
        let mut c = clean.clone();
        assert!(mend(&mut c).is_empty() && c == clean);
        let bad = read(
            "== bass\nkind: bass\n1-4 | C2/4 E2/4 G2/4 C2/4\n5 | C2/4 E2/4 A2/4 C2/4\n6 | C2/4 D3/4 D2/4 C2/4\n7 | C2/2 C2/16 r/16 r/8 r/4\n\
             8 | C7/1\n9 | [C2 G2]/1\n== organ\nkind: keys\n1-7 | [C4 E4 G4]/1\n8 | F#4/1\n9 | [C4 B4]/1\n",
        );
        let r = check(&bad);
        for t in TESTS {
            assert!(r.findings.iter().any(|f| f.test == t.0), "{} found nothing\n{}", t.0, r.text());
        }
        let mut m = bad.clone();
        let did = mend(&mut m);
        let at = |b: u32, q: u32| m.lines[0].notes.iter().find(|n| n.at == (b - 1) * 192 + q * 48).map(|n| n.pitch);
        assert_eq!((at(5, 2), at(9, 0).is_some()), (Some(43), true), "{did:?}");
        assert!(check(&m).total() > r.total());
    }
}
