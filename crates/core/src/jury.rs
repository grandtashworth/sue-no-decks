//! Which instruments go together. Every judge here is a small function that hears one thing only,
//! measured on the recordings themselves, with the notes that will really be played. They complain,
//! propose somebody else, and vote. Nothing here has taste: what they can't settle is written down
//! for whoever comes next, a person or Claude.

use crate::audio::{Frame, RATE};
use crate::pedals::{LOW, MANY, band};
use decks_score::Note;
use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::TAU;

/// The judges, in the order they speak.
pub const JUDGES: [&str; 6] = ["CASTING", "TUNER", "TIMING", "SPACE", "HARMONY", "FRONT"];
/// No judge gets more than this out of one vote, however loud.
const SHOUT: f32 = 1.5;
/// This much against, from one judge alone, stops a motion.
const VETO: f32 = 1.0;
/// Less than this isn't worth changing anybody for.
const WORTH: f32 = 0.2;
const TONES: usize = 12;

/// What was measured of one instrument.
#[derive(Clone, Debug, Default)]
pub struct Card {
    pub name: String,
    /// How far from what was asked for: 0 is the nearest there is.
    pub off: f32,
    /// Out of tune, in hundredths of a semitone. None where no clear pitch is heard, as in a drum.
    pub cents: Option<f32>,
    /// Seconds until a note is there.
    pub rises: f32,
    /// How much of a note is gone after half a second, in dB.
    pub falls: f32,
    /// Where its strength is: shares of 1, in half octaves.
    pub bands: [f32; MANY],
    /// How strong each overtone is, beside the strongest.
    pub tones: [f32; TONES],
}

/// Measure a card from a few single notes: what key each is meant to be, and its sound.
pub fn card(name: &str, off: f32, notes: &[(Option<u8>, &[Frame])]) -> Option<Card> {
    let mut c = Card { name: name.into(), off, ..Default::default() };
    let (mut cents, mut rises, mut falls) = (vec![], vec![], vec![]);
    for (key, x) in notes {
        let level: Vec<f32> =
            (x.chunks(RATE as usize / 100)).map(|p| (p.iter().map(|f| (f[0] + f[1]).powi(2)).sum::<f32>() / p.len() as f32).sqrt()).collect();
        let top = level.iter().copied().fold(0f32, f32::max);
        if top < 1e-5 {
            continue;
        }
        rises.push(level.iter().position(|l| *l > top * 0.5).unwrap_or(0) as f32 * 0.01);
        let first = level.iter().position(|l| *l > top * 0.9).unwrap_or(0);
        let late =
            level.get(first + 45..(first + 55).min(level.len())).filter(|l| !l.is_empty()).map_or(0.0, |l| l.iter().sum::<f32>() / l.len() as f32);
        falls.push((20.0 * (top / late.max(top * 0.001)).log10()).max(0.0));
        let from = (first * RATE as usize / 100).min(x.len());
        let part = &x[from..(from + RATE as usize / 2).min(x.len())];
        let b = bands(part);
        c.bands.iter_mut().zip(b).for_each(|(a, b)| *a += b);
        if let Some(key) = key.filter(|_| part.len() > RATE as usize / 5) {
            let hz = 440.0 * 2f32.powf((f32::from(key) - 69.0) / 12.0);
            // A string that is hit hard begins up to 40 hundredths sharp and settles within half a
            // second. That is its bite: only where it settles is it in tune or not.
            let calm = &x[(from + RATE as usize * 2 / 5).min(x.len())..(from + RATE as usize * 9 / 10).min(x.len())];
            let settled = calm.len() > RATE as usize / 5 && level.get(first + 50).is_some_and(|l| *l > top * 0.03);
            let (by, tones) = tune(if settled { calm } else { part }, hz);
            cents.extend(by.map(|c| if settled { c } else { c.signum() * (c.abs() - 25.0).max(0.0) }));
            c.tones.iter_mut().zip(tones).for_each(|(a, b)| *a += b);
        }
    }
    let mid = |v: &mut Vec<f32>| {
        v.sort_by(f32::total_cmp);
        v.get(v.len() / 2).copied()
    };
    c.rises = mid(&mut rises)?;
    c.falls = mid(&mut falls)?;
    c.cents = mid(&mut cents);
    let sum: f32 = c.bands.iter().sum::<f32>().max(1e-12);
    c.bands.iter_mut().for_each(|b| *b /= sum);
    let most = c.tones.iter().copied().fold(1e-12, f32::max);
    c.tones.iter_mut().for_each(|t| *t /= most);
    Some(c)
}

/// Shares of the strength in half octaves.
fn bands(x: &[Frame]) -> [f32; MANY] {
    const SIZE: usize = 8192;
    let mut out = [0f32; MANY];
    let mut b: Vec<_> = (0..SIZE)
        .map(|i| {
            let v = x.get(i).map_or(0.0, |v| v[0] + v[1]);
            rustfft::num_complex::Complex::new(v * (0.5 - 0.5 * (TAU * i as f32 / SIZE.min(x.len().max(1)) as f32).cos()), 0.0)
        })
        .collect();
    rustfft::FftPlanner::new().plan_fft_forward(SIZE).process(&mut b);
    for (i, v) in b[1..SIZE / 2].iter().enumerate() {
        let hz = (i + 1) as f32 * RATE as f32 / SIZE as f32;
        if hz >= LOW && band(hz) < MANY {
            out[band(hz)] += v.norm_sqr();
        }
    }
    let sum: f32 = out.iter().sum::<f32>().max(1e-12);
    out.map(|v| v / sum)
}

/// How strong one tone is in a sound.
fn tone(x: &[Frame], hz: f32) -> f32 {
    let step = rustfft::num_complex::Complex::from_polar(1.0, f64::from(-hz) * std::f64::consts::TAU / f64::from(RATE));
    let mut turn = rustfft::num_complex::Complex::new(1.0f64, 0.0);
    let mut sum = rustfft::num_complex::Complex::new(0.0f64, 0.0);
    for (i, f) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / x.len() as f32).cos();
        sum += turn * f64::from((f[0] + f[1]) * w);
        turn *= step;
    }
    sum.norm() as f32 / x.len() as f32
}

/// How far a note is from the key it should be, if that can be told, and its overtones. By when the
/// sound repeats itself: the overtones of a real string are a little sharp, and aren't out of tune.
fn tune(x: &[Frame], hz: f32) -> (Option<f32>, [f32; TONES]) {
    // Over eight turns a small error is large enough to see.
    const TURNS: f32 = 8.0;
    let mean = x.iter().map(|f| f[0] + f[1]).sum::<f32>() / x.len() as f32;
    let size = (x.len() * 2).next_power_of_two();
    let mut b: Vec<_> = (0..size)
        .map(|i| {
            let w = 0.5 - 0.5 * (TAU * i as f32 / x.len() as f32).cos();
            rustfft::num_complex::Complex::new(x.get(i).map_or(0.0, |f| (f[0] + f[1] - mean) * w), 0.0)
        })
        .collect();
    let mut plan = rustfft::FftPlanner::new();
    plan.plan_fft_forward(size).process(&mut b);
    b.iter_mut().for_each(|v| *v = rustfft::num_complex::Complex::new(v.norm_sqr(), 0.0));
    plan.plan_fft_inverse(size).process(&mut b);
    let turns = RATE as f32 / hz * TURNS;
    // Not quite a semitone to either side.
    let (from, to) = ((turns * 0.95) as usize, (turns * 1.055) as usize + 1);
    let best = (from.max(1)..to.min(size / 2 - 1)).max_by(|a, b_| b[*a].re.total_cmp(&b[*b_].re));
    let by = best.filter(|i| *i > from.max(1) && *i + 1 < to && b[*i].re > b[0].re * 0.25).map(|i| {
        let (l, m, r) = (b[i - 1].re, b[i].re, b[i + 1].re);
        let at = i as f32 + (l - r) / 2.0 / (l - 2.0 * m + r).min(-1e-20);
        1200.0 * (turns / at).log2()
    });
    let real = hz * 2f32.powf(by.unwrap_or(0.0) / 1200.0);
    (by, std::array::from_fn(|h| if real * (h + 1) as f32 > 12_000.0 { 0.0 } else { tone(x, real * (h + 1) as f32) }))
}

/// One player: what it has to play, and who could.
#[derive(Clone, Debug, Default)]
pub struct Seat {
    pub name: String,
    pub role: String,
    pub notes: Vec<Note>,
    pub cards: Vec<Card>,
    /// A person chose this one, so it stays.
    pub fixed: bool,
}

/// What a judge has against somebody.
#[derive(Clone, Debug)]
pub struct Complaint {
    pub judge: usize,
    pub seat: usize,
    pub points: f32,
    pub why: String,
}

/// What came out of it.
#[derive(Clone, Debug, Default)]
pub struct Verdict {
    /// Which card each player gets.
    pub picks: Vec<usize>,
    /// How much was wrong before and after.
    pub before: f32,
    pub after: f32,
    /// What was said, in order.
    pub minutes: Vec<String>,
    /// What nobody could put right.
    pub open: Vec<Complaint>,
}

/// How much of the time two play together, and which notes meet.
type Meet = (f32, Vec<(u8, u8)>);

struct Court<'a> {
    seats: &'a [Seat],
    /// For each two players.
    meet: Vec<Vec<Meet>>,
    grind: RefCell<HashMap<(usize, usize, usize, usize), f32>>,
}

/// How rough two tones are together: nothing in unison, worst about a semitone apart, nothing again
/// from a third on. After Plomp and Levelt's listening tests.
fn rough(a: f32, b: f32) -> f32 {
    let (low, high) = (a.min(b), a.max(b));
    let s = 0.24 / (0.0207 * low + 18.96) * (high - low);
    // 0.18 is the most it can be.
    ((-3.51 * s).exp() - (-5.75 * s).exp()).max(0.0) / 0.18
}

fn hz(key: u8) -> f32 {
    440.0 * 2f32.powf((f32::from(key) - 69.0) / 12.0)
}

impl<'a> Court<'a> {
    fn new(seats: &'a [Seat]) -> Court<'a> {
        let meet = (seats.iter())
            .map(|a| {
                (seats.iter())
                    .map(|b| {
                        let long: f32 = a.notes.iter().map(|n| n.end - n.start).sum::<f32>().max(0.01);
                        let mut both = Vec::new();
                        let mut time = 0f32;
                        for n in &a.notes {
                            let mut most = 0f32;
                            for o in b.notes.iter().filter(|o| o.start < n.end && o.end > n.start) {
                                most = most.max(o.end.min(n.end) - o.start.max(n.start));
                                both.push((n.pitch, o.pitch));
                            }
                            time += most;
                        }
                        // Evenly from the whole song.
                        let step = (both.len() / 40).max(1);
                        ((time / long).min(1.0), both.into_iter().step_by(step).collect())
                    })
                    .collect()
            })
            .collect();
        Court { seats, meet, grind: RefCell::default() }
    }

    fn card(&self, picks: &[usize], i: usize) -> &Card {
        &self.seats[i].cards[picks[i]]
    }

    fn drum(&self, i: usize) -> bool {
        self.seats[i].role == "drums"
    }

    /// How rough the overtones of two instruments are on the notes they play together. The two lowest
    /// tones don't count: a dissonant chord is the composer's business.
    fn grind(&self, picks: &[usize], i: usize, j: usize) -> f32 {
        let at = (i, picks[i], j, picks[j]);
        if let Some(g) = self.grind.borrow().get(&at) {
            return *g;
        }
        let (a, b) = (self.card(picks, i), self.card(picks, j));
        let bent = |c: &Card| 2f32.powf(c.cents.unwrap_or(0.0) / 1200.0);
        let mut sum = 0f32;
        let all = &self.meet[i][j].1;
        for (m, n) in all {
            let (f, g) = (hz(*m) * bent(a), hz(*n) * bent(b));
            let (mut bad, mut most) = (0f32, 1e-6f32);
            for (h, x) in a.tones.iter().enumerate() {
                for (k, y) in b.tones.iter().enumerate() {
                    let (p, q) = (f * (h + 1) as f32, g * (k + 1) as f32);
                    let w = x * y;
                    bad += if h + k > 0 { w * rough(p, q) } else { 0.0 };
                    most += w;
                }
            }
            sum += bad / most;
        }
        let g = sum / all.len().max(1) as f32;
        self.grind.borrow_mut().insert(at, g);
        g
    }

    /// Everything one judge has to say about this band.
    fn hear(&self, judge: usize, picks: &[usize]) -> Vec<Complaint> {
        let n = self.seats.len();
        let mut out = Vec::new();
        let mut say = |seat: usize, points: f32, why: String| {
            if points > 0.01 {
                out.push(Complaint { judge, seat, points: points.min(3.0), why });
            }
        };
        for i in 0..n {
            let (s, c) = (&self.seats[i], self.card(picks, i));
            let notes = s.notes.len().max(1) as f32;
            match judge {
                0 => say(i, c.off * 3.0, format!("{} isn't what was asked for", c.name)),
                1 => {
                    if let Some(by) = c.cents.filter(|_| !self.drum(i)) {
                        say(
                            i,
                            (by.abs() - 8.0).max(0.0) / 10.0,
                            format!("{} is {:.0} hundredths of a semitone {}", c.name, by.abs(), if by < 0.0 { "flat" } else { "sharp" }),
                        );
                    }
                }
                2 if !self.drum(i) => {
                    let slow = s.notes.iter().filter(|n| n.end - n.start < c.rises * 1.5).count() as f32 / notes;
                    say(i, slow * 3.0, format!("{} takes {:.2} s to speak, too slow for {:.0} % of its notes", c.name, c.rises, slow * 100.0));
                    let held = s.notes.iter().filter(|n| n.end - n.start > 1.0).count() as f32 / notes;
                    let gone = ((c.falls - 12.0) / 20.0).clamp(0.0, 1.0);
                    say(i, held * gone * 2.0, format!("{} dies away under its long notes", c.name));
                }
                3 => {
                    for j in 0..n {
                        // Whoever is not in front has to make room. A kick and a hat have other ways.
                        let rank = |k: usize| match self.seats[k].role.as_str() {
                            "lead" => 0,
                            "bass" => 1,
                            "drums" => 2,
                            _ => 3,
                        };
                        if i == j || self.drum(i) && self.drum(j) || (rank(i), i) < (rank(j), j) {
                            continue;
                        }
                        let o = self.card(picks, j);
                        let same: f32 = c.bands.iter().zip(&o.bands).map(|(a, b)| a.min(*b)).sum();
                        let time = self.meet[i][j].0;
                        say(
                            i,
                            time * (same - 0.35).max(0.0) * 3.0,
                            format!("{} covers {}: {:.0} % of both is in the same place", c.name, o.name, same * 100.0),
                        );
                    }
                }
                4 if !self.drum(i) => {
                    for j in 0..i {
                        if !self.drum(j) {
                            say(
                                i,
                                self.meet[i][j].0 * self.grind(picks, i, j) * 6.0,
                                format!("the overtones of {} and {} grind", c.name, self.card(picks, j).name),
                            );
                        }
                    }
                }
                5 if s.role == "lead" => {
                    // Where the ear is keenest, from about 1 to 6 kHz, the lead has to have something of its own.
                    let keen = band(1000.0)..band(6000.0).min(MANY);
                    let own: f32 = keen
                        .map(|k| {
                            let others = (0..n)
                                .filter(|j| *j != i && !self.drum(*j))
                                .map(|j| self.card(picks, j).bands[k] * self.meet[i][j].0)
                                .fold(0f32, f32::max);
                            (c.bands[k] - others).max(0.0)
                        })
                        .sum();
                    say(
                        i,
                        (0.15 - own).max(0.0) * 8.0,
                        format!("{} doesn't stand out: only {:.0} % of it is where the ear is keenest and nobody else is", c.name, own * 100.0),
                    );
                }
                _ => {}
            }
        }
        out
    }

    fn points(&self, picks: &[usize]) -> [f32; JUDGES.len()] {
        std::array::from_fn(|j| self.hear(j, picks).iter().map(|c| c.points).sum())
    }

    /// Who is for and who against, and whether it is carried.
    fn vote(&self, now: &[f32; JUDGES.len()], picks: &[usize]) -> ([f32; JUDGES.len()], bool, f32) {
        let new = self.points(picks);
        let votes: [f32; JUDGES.len()] = std::array::from_fn(|j| (now[j] - new[j]).clamp(-SHOUT, SHOUT));
        let sum = votes.iter().sum::<f32>();
        // It has to be better without the limit too, or they could go round for ever.
        let truly = now.iter().sum::<f32>() - new.iter().sum::<f32>();
        (votes, sum > WORTH && truly > WORTH && votes.iter().all(|v| *v > -VETO), sum)
    }
}

/// Who said yes or no, in words.
fn count(votes: &[f32; JUDGES.len()]) -> String {
    let side = |yes: bool| {
        let l: Vec<String> = votes
            .iter()
            .zip(JUDGES)
            .filter(|(v, _)| if yes { **v > 0.05 } else { **v < -0.05 })
            .map(|(v, n)| format!("{n} {:.1}", v.abs()))
            .collect();
        if l.is_empty() { "nobody".into() } else { l.join(", ") }
    };
    format!("for: {}; against: {}", side(true), side(false))
}

/// Let them argue. Everybody begins with their first card.
pub fn argue(seats: &[Seat]) -> Verdict {
    let mut out = Verdict { picks: vec![0; seats.len()], ..Default::default() };
    if seats.is_empty() || seats.iter().any(|s| s.cards.is_empty()) {
        return out;
    }
    let court = Court::new(seats);
    out.before = court.points(&out.picks).iter().sum();
    for _ in 0..seats.len() * 4 {
        let now = court.points(&out.picks);
        // Each judge brings the worst it has.
        let mut brought: Vec<Complaint> = (0..JUDGES.len())
            .filter_map(|j| {
                court.hear(j, &out.picks).into_iter().filter(|c| !seats[c.seat].fixed && c.points > 0.1).max_by(|a, b| a.points.total_cmp(&b.points))
            })
            .collect();
        brought.sort_by(|a, b| b.points.total_cmp(&a.points));
        let mut best: Option<(f32, Vec<usize>, [f32; JUDGES.len()], &Complaint)> = None;
        let mut stopped: Option<(f32, String)> = None;
        for c in &brought {
            for k in (0..seats[c.seat].cards.len()).filter(|k| *k != out.picks[c.seat]) {
                let mut p = out.picks.clone();
                p[c.seat] = k;
                let (votes, carried, sum) = court.vote(&now, &p);
                if carried && best.as_ref().is_none_or(|b| sum > b.0) {
                    best = Some((sum, p, votes, c));
                } else if !carried && sum > WORTH && stopped.as_ref().is_none_or(|s| sum > s.0) {
                    stopped = Some((sum, format!("{}: {} instead? Stopped. {}", JUDGES[c.judge], seats[c.seat].cards[k].name, count(&votes))));
                }
            }
        }
        // A change that hurts somebody can come right with a second one.
        if best.is_none() {
            for c in &brought {
                for other in (0..seats.len()).filter(|o| *o != c.seat && !seats[*o].fixed) {
                    for k in (0..seats[c.seat].cards.len()).filter(|k| *k != out.picks[c.seat]) {
                        for l in (0..seats[other].cards.len()).filter(|l| *l != out.picks[other]) {
                            let mut p = out.picks.clone();
                            (p[c.seat], p[other]) = (k, l);
                            let (votes, carried, sum) = court.vote(&now, &p);
                            if carried && best.as_ref().is_none_or(|b| sum > b.0) {
                                best = Some((sum, p, votes, c));
                            }
                        }
                    }
                }
            }
        }
        let Some((_, p, votes, c)) = best else {
            out.minutes.extend(stopped.map(|s| s.1));
            break;
        };
        let new: Vec<String> =
            (0..p.len()).filter(|i| p[*i] != out.picks[*i]).map(|i| format!("{} for {}", seats[i].cards[p[i]].name, seats[i].name)).collect();
        out.minutes.push(format!("{}: {}. So {}. {}", JUDGES[c.judge], c.why, new.join(" and "), count(&votes)));
        out.picks = p;
    }
    out.after = court.points(&out.picks).iter().sum();
    out.open = (0..JUDGES.len()).flat_map(|j| court.hear(j, &out.picks)).filter(|c| c.points >= 0.5).collect();
    out.open.sort_by(|a, b| b.points.total_cmp(&a.points));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tone with overtones that fade by `soft`, `late` seconds in coming, `bent` hundredths off.
    fn tone_at(key: u8, soft: f32, late: f32, bent: f32) -> Vec<Frame> {
        let f = hz(key) * 2f32.powf(bent / 1200.0);
        (0..RATE as usize)
            .map(|i| {
                let t = i as f32 / RATE as f32;
                let s: f32 =
                    (1..12).filter(|h| f * (*h as f32) < 16_000.0).map(|h| (TAU * (f * h as f32 * t).fract()).sin() * soft.powi(h - 1)).sum();
                [s * 0.2 * (t / late.max(0.001)).min(1.0); 2]
            })
            .collect()
    }

    fn made(name: &str, off: f32, key: u8, soft: f32, late: f32, bent: f32) -> Card {
        card(name, off, &[(Some(key), &tone_at(key, soft, late, bent))]).unwrap()
    }

    fn seat(name: &str, role: &str, key: u8, long: f32, cards: Vec<Card>) -> Seat {
        let notes = (0..16).map(|i| Note { start: i as f32 * 0.5, end: i as f32 * 0.5 + long, pitch: key, loud: 0.6 }).collect();
        Seat { name: name.into(), role: role.into(), notes, cards, fixed: false }
    }

    #[test]
    fn a_card_says_what_is_there() {
        let c = made("x", 0.0, 57, 0.6, 0.4, -32.0);
        assert!((c.cents.unwrap() + 32.0).abs() <= 4.0, "{c:?}");
        assert!((0.15..0.3).contains(&c.rises), "{c:?}");
        assert!(made("dark", 0.0, 57, 0.2, 0.0, 0.0).tones[3] < made("bright", 0.0, 57, 0.9, 0.0, 0.0).tones[3]);
    }

    #[test]
    fn a_real_string_is_in_tune_although_its_overtones_are_sharp() {
        for key in [28, 40, 57] {
            // As stiff as a thick bass string.
            let x: Vec<Frame> = (0..RATE as usize)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    let part = |h: i32| hz(key) * h as f32 * (1.0 + 0.0003 * (h * h) as f32).sqrt();
                    [(1..12).map(|h| (TAU * (part(h) * t).fract()).sin() * 0.6f32.powi(h - 1)).sum::<f32>() * 0.2; 2]
                })
                .collect();
            let c = card("string", 0.0, &[(Some(key), &x)]).unwrap();
            assert!(c.cents.unwrap().abs() < 6.0, "{key}: {:?}", c.cents);
        }
    }

    #[test]
    fn the_bite_of_a_string_is_not_out_of_tune() {
        let mut at = 0f32;
        let x: Vec<Frame> = (0..RATE as usize * 5 / 4)
            .map(|i| {
                let t = i as f32 / RATE as f32;
                at = (at + hz(31) * 2f32.powf(40.0 * (-t * 8.0).exp() / 1200.0) / RATE as f32).fract();
                [((TAU * at).sin() + 0.5 * (TAU * at * 2.0).sin()) * 0.3 * (-t * 1.5).exp(); 2]
            })
            .collect();
        let c = card("hard", 0.0, &[(Some(31), &x)]).unwrap();
        assert!(c.cents.unwrap().abs() < 6.0, "{c:?}");
    }

    #[test]
    fn whoever_is_out_of_tune_or_too_slow_is_replaced() {
        for (bad, judge) in [(made("bad", 0.0, 57, 0.5, 0.0, 40.0), "TUNER"), (made("bad", 0.0, 57, 0.5, 0.9, 0.0), "TIMING")] {
            let v = argue(&[seat("flute", "chords", 57, 0.2, vec![bad, made("good", 0.1, 57, 0.5, 0.0, 0.0)])]);
            assert_eq!(v.picks, [1], "{v:?}");
            assert!(v.minutes[0].starts_with(judge) && v.after < v.before, "{v:?}");
        }
    }

    #[test]
    fn what_was_asked_for_can_win() {
        // A little out of tune is no reason for something quite different.
        let v = argue(&[seat("flute", "chords", 57, 0.4, vec![made("near", 0.0, 57, 0.5, 0.0, 12.0), made("far", 1.4, 57, 0.5, 0.0, 0.0)])]);
        assert_eq!(v.picks, [0], "{v:?}");
    }

    #[test]
    fn two_in_the_same_place_make_room_and_a_persons_choice_stays() {
        let cards = || vec![made("same", 0.0, 69, 0.8, 0.0, 0.0), made("dark", 0.1, 69, 0.15, 0.0, 0.0)];
        let lead = seat("lead", "lead", 69, 0.4, vec![made("same", 0.0, 69, 0.8, 0.0, 0.0)]);
        let v = argue(&[lead.clone(), seat("pad", "chords", 69, 0.4, cards())]);
        assert_eq!(v.picks, [0, 1], "{v:?}");
        let v = argue(&[lead, Seat { fixed: true, ..seat("pad", "chords", 69, 0.4, cards()) }]);
        assert_eq!(v.picks, [0, 0]);
        assert!(!v.open.is_empty(), "what stays wrong has to be said");
    }

    #[test]
    fn a_discord_is_the_composers_and_a_grind_is_the_instruments() {
        assert!(rough(440.0, 440.0) < 0.01 && rough(440.0, 466.0) > 0.7 && rough(440.0, 660.0) < 0.1);
        let two = |soft: f32| {
            let s = [
                seat("a", "lead", 60, 0.4, vec![made("a", 0.0, 60, soft, 0.0, 0.0)]),
                seat("b", "chords", 64, 0.4, vec![made("b", 0.0, 64, soft, 0.0, 0.0)]),
            ];
            Court::new(&s).grind(&[0, 0], 1, 0)
        };
        assert!(two(0.9) > two(0.2) + 0.01, "{} {}", two(0.9), two(0.2));
    }
}
