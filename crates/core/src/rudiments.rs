//! Rudiments: the set pieces a drummer builds with. Each stroke has a hand and a job, and the job says how
//! hard it falls: an accent is struck from high up, a tap from low down, the second of a double is the
//! stick coming back by itself, a grace note is let fall, and a buzz is pressed into the skin.
//! The strokes are the ones in every method. How hard each falls is measured on 1150 performances by real
//! drummers (Groove MIDI Dataset, by Google LLC, CC BY 4.0): where five quick strokes land on an accent they
//! have 0.51, 0.56, 0.61 and 0.69 of it, a stick that comes back has 0.88 of the stroke before, and the
//! light notes of a flam and a drag, where they are clearly light, 0.4 and 0.3.

pub struct Rudiment {
    pub name: &'static str,
    /// Slots in a beat.
    pub per: usize,
    /// A slot each: r and l are taps, R and L accents, zr and zl a buzz until the next slot. In front of
    /// it ' is a flam and " a drag, both by the other hand.
    pub play: &'static str,
    /// Grows towards the accent it lands on, as rolls do.
    swell: bool,
    pub say: &'static str,
}

const fn new(name: &'static str, per: usize, play: &'static str, swell: bool, say: &'static str) -> Rudiment {
    Rudiment { name, per, play, swell, say }
}

#[rustfmt::skip]
pub const ALL: [Rudiment; 22] = [
    new("FLAM",               4, "'R", false, "a light note just before the main one, so the two sound as one wide stroke"),
    new("DRAG",               4, "\"R", false, "two light bounces, then the main stroke"),
    new("OPEN FIVE",          8, "r r l l R", true, "two each hand, every stroke heard, and the fifth is the accent"),
    new("CLOSED FIVE",        4, "zr zl R", true, "the same five pressed into the skin: two short buzzes and the accent"),
    new("OPEN SEVEN",         8, "l l r r l l R", true, "three doubles and the accent"),
    new("CLOSED SEVEN",       4, "zl zr zl R", true, "three short buzzes and the accent"),
    new("OPEN NINE",          8, "r r l l r r l l R", true, "four doubles and the accent"),
    new("CLOSED NINE",        4, "zr zl zr zl R", true, "four short buzzes and the accent"),
    new("LONG ROLL, OPEN",    8, "r r l l r r l l r r l l r r l l R", true, "doubles for two beats, growing into the accent"),
    new("LONG ROLL, CLOSED",  4, "zr zl zr zl zr zl zr zl R", true, "a buzz for two beats, growing into the accent"),
    new("SINGLE STROKE ROLL", 8, "r l r l r l r l R", true, "hand to hand, all alike, growing into the accent"),
    new("SINGLE STROKE FOUR", 6, "r l r L", true, "three quick ones into the accent"),
    new("PARADIDDLE",         4, "R l r r L r l l", false, "the accent goes from one hand to the other"),
    new("DOUBLE PARADIDDLE",  6, "R l r l r r L r l r l l", false, "six to an accent, in triplets"),
    new("PARADIDDLE-DIDDLE",  6, "R l r r l l", false, "the same hand leads every time"),
    new("FLAM TAP",           4, "'R r 'L l", false, "a flam and the stick coming back, hand to hand"),
    new("FLAM ACCENT",        3, "'R l r 'L r l", false, "a flam and two taps, in triplets"),
    new("FLAMACUE",           4, "'r L r l 'R", false, "the accent is on the second, and a flam ends it"),
    new("FLAM PARADIDDLE",    4, "'R l r r 'L r l l", false, "a paradiddle with a flam on each accent"),
    new("DRAG TAP",           2, "\"r L \"l R", false, "a drag on the tap, then the accent"),
    new("RATAMACUE",          6, "\"r l r L", true, "a drag, a triplet and the accent"),
    new("DOUBLE RATAMACUE",   6, "\"r . . \"r l r L", true, "a drag more in front of it"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Job {
    Accent,
    Tap,
    /// The stick comes back by itself.
    Back,
    Grace,
    Buzz,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    /// In beats from where it begins. Below 0 for what comes before the first main stroke.
    pub at: f32,
    pub left: bool,
    pub job: Job,
    pub loud: f32,
}

pub fn named(name: &str) -> Option<usize> {
    ALL.iter().position(|r| r.name.eq_ignore_ascii_case(name.trim()))
}

impl Rudiment {
    /// How many beats it takes up to its last stroke.
    pub fn beats(&self) -> f32 {
        (self.play.split(' ').count() - 1) as f32 / self.per as f32
    }

    /// Every touch of the stick. Bounces and grace notes have a speed of their own, whatever the song's.
    pub fn strokes(&self, bpm: f32) -> Vec<Stroke> {
        let (slot, second) = (1.0 / self.per as f32, bpm / 60.0);
        let slots: Vec<&str> = self.play.split(' ').collect();
        let accent = |s: &str| s.ends_with(['R', 'L']);
        let mut out: Vec<Stroke> = Vec::new();
        for (i, s) in slots.iter().enumerate() {
            let Some(hand) = s.chars().last().filter(|c| *c != '.') else { continue };
            let (at, left) = (i as f32 * slot, hand.eq_ignore_ascii_case(&'l'));
            // How near the accent is that this leads to.
            let from = slots[..i].iter().rposition(|s| accent(s)).map_or(0, |p| p + 1);
            let near = slots[i..].iter().position(|s| accent(s)).map_or(0.5, |n| (i - from) as f32 / (n + i - from).max(1) as f32);
            let grows = if self.swell { 0.9 + 0.5 * near } else { 1.0 };
            let same = i > 0 && slots[i - 1].chars().last().is_some_and(|c| c.eq_ignore_ascii_case(&hand));
            // Before the beat, so that the main stroke is on it.
            let grace: &[(f32, f32)] = if s.starts_with('\'') {
                &[(0.027, 0.37)]
            } else if s.starts_with('"') {
                &[(0.09, 0.3), (0.045, 0.27)]
            } else {
                &[]
            };
            for (by, loud) in grace {
                out.push(Stroke { at: at - (by * second).min(slot * by * 9.0), left: !left, job: Job::Grace, loud: *loud });
            }
            if s.starts_with('z') {
                // The stick jumps faster and lower until the other hand takes over.
                let (mut t, mut gap, mut loud) = (0.0, 0.034 * second, 0.46 * grows);
                while t < slot - 0.012 * second {
                    out.push(Stroke { at: at + t, left, job: Job::Buzz, loud });
                    (t, gap, loud) = (t + gap, (gap * 0.9).max(0.02 * second), (loud * 0.86).max(0.14));
                }
                continue;
            }
            let (job, loud) = match (accent(s), same) {
                (true, _) => (Job::Accent, 0.93),
                (_, true) => (Job::Back, 0.475 * grows),
                _ => (Job::Tap, 0.53 * grows),
            };
            // Nobody has two hands that are quite the same.
            out.push(Stroke { at, left, job, loud: loud * if left { 0.96 } else { 1.0 } });
        }
        out.sort_by(|a, b| a.at.total_cmp(&b.at));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_stroke_has_the_pressure_of_its_job() {
        for r in &ALL {
            for bpm in [50.0, 90.0, 140.0, 200.0] {
                let s = r.strokes(bpm);
                let of = |j: Job| s.iter().filter(move |s| s.job == j).map(|s| s.loud);
                let least = of(Job::Accent).fold(1f32, f32::min);
                assert!(s.iter().filter(|s| s.job != Job::Accent).all(|s| s.loud < least - 0.12), "{}", r.name);
                assert!(of(Job::Grace).all(|g| g < 0.4) && s.iter().all(|s| (0.1..=1.0).contains(&s.loud)), "{}", r.name);
                assert!(s.windows(2).all(|w| (w[1].at - w[0].at) * 60.0 / bpm > 0.011), "{} at {bpm}: too close to be two", r.name);
                assert!((s.last().unwrap().at - r.beats()).abs() < 0.3 && s[0].at > -0.31, "{}", r.name);
            }
        }
    }

    #[test]
    fn a_five_has_five_and_a_seven_seven() {
        let many = |n: &str| ALL[named(n).unwrap()].strokes(100.0);
        assert_eq!(
            [many("OPEN FIVE").len(), many("OPEN SEVEN").len(), many("OPEN NINE").len(), many("flam").len(), many("DRAG").len()],
            [5, 7, 9, 2, 3]
        );
        let five = many("OPEN FIVE");
        assert_eq!(five.iter().map(|s| s.left).collect::<Vec<_>>(), [false, false, true, true, false]);
        assert_eq!(five[4].job, Job::Accent);
        let part: Vec<f32> = five.iter().map(|s| s.loud / five[4].loud).collect();
        let real = [0.51, 0.56, 0.61, 0.69, 1.0];
        assert!(part.iter().zip(real).all(|(a, b)| (a - b).abs() < 0.09), "real drummers play {real:?}, and this is {part:?}");
        assert!(five[3].loud < five[2].loud && five[2].loud > five[0].loud, "the stick comes back softer, and the roll grows");
        let closed = many("CLOSED FIVE");
        assert!(closed.len() > five.len() && closed.last().unwrap().at == five[4].at, "pressed, but as long");
        let p: Vec<bool> = many("PARADIDDLE").iter().map(|s| s.job == Job::Accent).collect();
        assert_eq!(p, [true, false, false, false, true, false, false, false]);
    }
}
