//! The words that are going to be rapped, over the beat, with a ball that bounces from one to the next.

use crate::desk::{Desk, cut};
use crate::paint::{Face, Painter, Rect, ink};
use serde::{Deserialize, Serialize};

/// How the words of a line lie on its beats.
pub const FEELS: [(&str, &str); 5] = [
    ("ON THE FOUR", "The last word of every line falls on its last beat, where a rhyme hits hardest."),
    ("ALL THROUGH", "The words fill the whole line evenly, right into the next one."),
    ("TRIPLETS", "Three to a beat, as fast as that goes, and then a rest."),
    ("SIXTEENTHS", "Four to a beat, as fast as that goes, and then a rest."),
    ("LAID BACK", "Like ON THE FOUR, but a little behind the beat."),
];
/// How many beats a line can last.
pub const BEATS: [usize; 4] = [2, 4, 8, 16];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Flow {
    pub on: bool,
    /// They were shown once. From then on they only come when they are asked for.
    pub seen: bool,
    /// The tab of the notepad they are on. None is the words of the song.
    pub note: Option<u64>,
    /// The bar the first line begins in, from 0.
    pub bar: usize,
    pub beats: usize,
    pub feel: usize,
    /// When each word was tapped, in seconds of the beat, and which words these were.
    pub taps: Vec<f32>,
    pub of: String,
}

impl Default for Flow {
    fn default() -> Flow {
        Flow { on: false, seen: false, note: None, bar: 0, beats: 4, feel: 0, taps: vec![], of: String::new() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub line: usize,
    /// In seconds of the beat.
    pub at: f32,
}

/// The lines that are said. What stands in [square brackets] is for whoever reads it.
pub fn lines(text: &str) -> Vec<Vec<String>> {
    let said = |l: &str| {
        let (mut out, mut deep) = (String::new(), 0usize);
        for c in l.chars() {
            match c {
                '[' => deep += 1,
                ']' => deep = deep.saturating_sub(1),
                c if deep == 0 => out.push(c),
                _ => {}
            }
        }
        out.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).map(String::from).collect::<Vec<_>>()
    };
    text.lines().map(said).filter(|l| !l.is_empty()).collect()
}

/// About how many syllables a word has: a long word takes longer to say.
fn syllables(word: &str) -> usize {
    let w: Vec<char> = word.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    let digits = w.iter().filter(|c| c.is_ascii_digit()).count();
    let vowel = |c: char| "aeiouyäöüéèàáíóúåæø".contains(c);
    let mut n = (0..w.len()).filter(|i| vowel(w[*i]) && (*i == 0 || !vowel(w[i - 1]))).count();
    // "Made" is one, and "table" is two.
    if n > 1 && w.last() == Some(&'e') && !(w.len() > 2 && w[w.len() - 2] == 'l' && !vowel(w[w.len() - 3])) && !vowel(w[w.len() - 2]) {
        n -= 1;
    }
    (n + digits).max(1)
}

/// Every word and when it is said. `gap` is one beat and `first` the first of them, in seconds.
pub fn words(text: &str, f: &Flow, gap: f32, first: f32) -> Vec<Word> {
    let mut out = vec![];
    let beats = f.beats.max(1) as f32;
    for (k, line) in lines(text).into_iter().enumerate() {
        let begin = (f.bar * 4) as f32 + k as f32 * beats;
        let all: usize = line.iter().map(|w| syllables(w)).sum();
        // The last word begins as many syllables before the end as it has.
        let last = all - line.last().map_or(1, |w| syllables(w));
        let mut n = 0;
        for w in line {
            let many = syllables(&w);
            let evenly = n as f32 / all as f32 * beats;
            let four = if last == 0 { 0.0 } else { n as f32 / last as f32 * (beats - 1.0) };
            let at = match f.feel {
                1 => evenly,
                2 => (n as f32 / 3.0).min(evenly.max(four)),
                3 => (n as f32 / 4.0).min(evenly.max(four)),
                4 => four + 0.12,
                _ => four,
            };
            out.push(Word { text: w, line: k, at: first + (begin + at) * gap });
            n += many;
        }
    }
    // What was tapped is how it is really said.
    if f.of == text {
        for (w, t) in out.iter_mut().zip(&f.taps) {
            w.at = *t;
        }
        let mut least = f32::MIN;
        for w in &mut out {
            w.at = w.at.max(least);
            least = w.at + 0.02;
        }
    }
    out
}

/// Where the ball is: from which word to which, how far, and how high, both from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ball {
    pub from: usize,
    pub to: usize,
    pub way: f32,
    pub high: f32,
}

pub fn ball(all: &[Word], at: f32, gap: f32) -> Option<Ball> {
    let arc = |p: f32| 4.0 * p * (1.0 - p);
    let stay = |k: usize, beats: f32| {
        let p = beats.rem_euclid(1.0);
        Ball { from: k, to: k, way: 0.0, high: arc(p) * 0.7 }
    };
    let first = all.first()?;
    let Some(k) = all.partition_point(|w| w.at <= at).checked_sub(1) else {
        // It waits on the first word, in time, so that one knows when to begin.
        return Some(stay(0, (at - first.at) / gap));
    };
    let gone = at - all[k].at;
    let Some(next) = all.get(k + 1) else { return (gone < gap * 4.0).then(|| stay(k, gone / gap)) };
    let whole = (next.at - all[k].at).max(1e-3);
    let left = next.at - at;
    // Over a long rest it bounces where it is, and goes on with the last beat.
    if whole > gap * 1.6 && left > gap {
        let before = whole - gap;
        let times = (before / gap).round().max(1.0);
        return Some(stay(k, gone / before * times));
    }
    let p = if whole > gap * 1.6 { 1.0 - left / gap } else { gone / whole };
    Some(Ball { from: k, to: k + 1, way: p, high: arc(p) * (0.45 + (whole / gap).min(1.0) * 0.55) })
}

/// What is drawn: a few lines from the one that is said now, and the ball.
#[derive(Clone, Debug, PartialEq)]
pub struct Verse {
    pub rows: Vec<Vec<String>>,
    /// How many words of the first row were said, and how far everything went up towards the next.
    pub said: usize,
    pub up: f32,
    /// The row and the word it comes from and goes to.
    pub ball: Option<([usize; 2], [usize; 2], f32, f32)>,
    /// What to say when there is nothing to show.
    pub hint: String,
    pub tapping: bool,
}

pub const ROWS: usize = 3;

/// While somebody taps, the ball lies on the word that comes next.
pub fn waiting(all: &[Word], next: usize) -> Verse {
    let at = next.min(all.len().saturating_sub(1));
    let mut v = verse(all, all.get(at).map_or(0.0, |w| w.at), 1.0);
    v.said = v.said.saturating_sub(1);
    v.tapping = true;
    v
}

pub fn verse(all: &[Word], at: f32, gap: f32) -> Verse {
    let b = ball(all, at, gap);
    let now = all.partition_point(|w| w.at <= at).saturating_sub(1);
    let line = all.get(now).map_or(0, |w| w.line);
    let place = |k: usize| [all[k].line.saturating_sub(line), k - all.iter().position(|w| w.line == all[k].line).unwrap_or(0)];
    let rows = (line..line + ROWS).map(|l| all.iter().filter(|w| w.line == l).map(|w| w.text.clone()).collect()).collect();
    let said = all.iter().filter(|w| w.line == line && w.at <= at).count();
    let up = b.filter(|b| all[b.to].line != all[b.from].line).map_or(0.0, |b| b.way * b.way * (3.0 - 2.0 * b.way));
    Verse { rows, said, up, ball: b.map(|b| (place(b.from), place(b.to), b.way, b.high)), hint: String::new(), tapping: false }
}

impl Desk {
    pub fn draw_verse(&self, p: &mut Painter, r: Rect, v: &Verse) {
        crate::desk::glass(p, r, v.tapping);
        if !v.hint.is_empty() {
            p.text(r.x + 14.0, r.y + r.h / 2.0 + 5.0, Face::Text, 15.0, 0.0, ink::DIM, &cut(&v.hint, (r.w / 7.2) as usize));
            return;
        }
        // Room for the ball above the first row, and everything as large as the longest line lets it be.
        let bounce = (r.h * 0.22).clamp(18.0, 44.0);
        let high = (r.h - bounce - 8.0) / 2.6;
        let space = |p: &mut Painter, size: f32| p.fonts.width(Face::Bold, size, 0.0, "n") * 0.62;
        let wide = |p: &mut Painter, row: &[String], size: f32| {
            row.iter().map(|w| p.fonts.width(Face::Bold, size, 0.0, w)).sum::<f32>() + space(p, size) * row.len().saturating_sub(1) as f32
        };
        let longest = v.rows.iter().map(|w| wide(p, w, 20.0)).fold(1.0, f32::max);
        let size = (20.0 * (r.w - 40.0) / longest).min(high * 0.72).clamp(9.0, 46.0);
        let mut middles: Vec<Vec<(f32, f32)>> = vec![];
        for (k, row) in v.rows.iter().enumerate() {
            let y = r.y + bounce + size + 4.0 + (k as f32 - v.up) * high;
            let mut x = r.x + (r.w - wide(p, row, size)) / 2.0;
            let mut mids = vec![];
            for (i, w) in row.iter().enumerate() {
                let long = p.fonts.width(Face::Bold, size, 0.0, w);
                let seen = y < r.y + r.h - 4.0 && y - size > r.y && !(k == 0 && v.up > 0.55);
                if seen {
                    let color = match (k, i + 1) {
                        (0, n) if n == v.said => ink::BRIGHT,
                        (0, n) if n < v.said => ink::PHOSPHOR,
                        (0, _) => ink::TEXT,
                        _ => ink::DIM,
                    };
                    p.text(x, y, Face::Bold, size, 0.0, color, w);
                }
                mids.push((x + long / 2.0, y - size));
                x += long + space(p, size);
            }
            middles.push(mids);
        }
        let spot = |a: [usize; 2]| middles.get(a[0]).and_then(|m| m.get(a[1])).copied();
        if let Some((a, b, way, up)) = v.ball
            && let (Some(a), Some(b)) = (spot(a), spot(b))
        {
            let (x, y) = (a.0 + (b.0 - a.0) * way, a.1 + (b.1 - a.1) * way);
            let ball = (bounce * 0.2).clamp(5.0, 8.0);
            let y = (y - ball - up * (bounce - ball * 2.0)).max(r.y + ball + 2.0);
            p.fill(Rect::new(x - ball * 1.9, y - ball * 1.9, ball * 3.8, ball * 3.8), ball * 1.9, ink::AMBER, 0.22);
            p.fill(Rect::new(x - ball, y - ball, ball * 2.0, ball * 2.0), ball, ink::AMBER, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "[Verse 1]\nI wind the clock\n\nand walk on out (yeah) [quiet]\n- -\nmoney";

    #[test]
    fn words_lie_on_the_beat() {
        assert_eq!(lines(TEXT).iter().map(Vec::len).collect::<Vec<_>>(), [4, 5, 1]);
        assert_eq!(["made", "table", "money", "clock", "the", "808", "syllable"].map(syllables), [1, 2, 2, 1, 1, 3, 3]);
        let mut f = Flow { bar: 2, ..Flow::default() };
        let w = words(TEXT, &f, 0.5, 0.1);
        // Two bars are four seconds. The last word of every line is on its fourth beat.
        assert_eq!(w[0].at, 4.1);
        assert!((w[3].at - (4.1 + 1.5)).abs() < 1e-4 && (w[8].at - (4.1 + 2.0 + 1.5)).abs() < 1e-4);
        for feel in 0..FEELS.len() {
            for beats in BEATS {
                (f.feel, f.beats) = (feel, beats);
                let w = words(TEXT, &f, 0.5, 0.1);
                assert!(w.windows(2).all(|w| w[0].at < w[1].at), "{feel} {beats}: {w:?}");
            }
        }
        // What was tapped goes before everything else, but only for the same words.
        f.taps = vec![5.0, 5.3];
        assert_ne!(words(TEXT, &f, 0.5, 0.1)[1].at, 5.3);
        f.of = TEXT.into();
        let w = words(TEXT, &f, 0.5, 0.1);
        assert!(w[0].at == 5.0 && w[1].at == 5.3 && w.windows(2).all(|w| w[0].at < w[1].at));
    }

    #[test]
    fn the_ball_lands_on_every_word_when_it_is_said() {
        let w = words(TEXT, &Flow { bar: 1, ..Flow::default() }, 0.5, 0.0);
        for (k, x) in w.iter().enumerate() {
            let b = ball(&w, x.at + 0.001, 0.5).unwrap();
            assert!(b.from == k && b.high < 0.08 && b.way < 0.05, "{k}: {b:?}");
            let v = verse(&w, x.at + 0.001, 0.5);
            assert_eq!(v.rows[0][v.said - 1], x.text);
        }
        // Before the first word it bounces there in time: down on every beat, up between.
        assert!(ball(&w, 0.5, 0.5).unwrap().high < 0.01 && ball(&w, 0.75, 0.5).unwrap().high > 0.6);
        // Never a leap: from one moment to the next it moves only a little.
        let mut was = ball(&w, 0.0, 0.5).unwrap();
        for i in 1..9000 {
            let Some(b) = ball(&w, i as f32 / 1000.0, 0.5) else { break };
            assert!((b.high - was.high).abs() < 0.05, "{i}: {was:?} {b:?}");
            was = b;
        }
        assert!(ball(&w, 100.0, 0.5).is_none() && ball(&[], 0.0, 0.5).is_none());
    }
}
