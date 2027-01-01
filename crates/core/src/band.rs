//! The eight sounds of the kit played by a band: what a kind of music does, with a choice made by
//! luck and as much oddness as was asked for. The same settings always give the same sounds.

use crate::audio::{Clip, Frame, RATE, resample};
use crate::fx;
use crate::gm;
use crate::kit::{self, Tape};
use crate::meter::{Meter, Touch, Turn};
use crate::mood::Mood;
use crate::pressure;
use crate::real::{self, Font};
use crate::recipe::{Comp, Low, Made, Recipe, Voice};
use crate::rudiments;
use crate::shelf::{self, Kind, Shelf};
use crate::touch::{self, Hand, How, Sound, Style};
use std::collections::{BTreeSet, HashMap};
use std::f32::consts::TAU;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub struct Luck(u64);

impl Luck {
    pub fn new(seed: u32) -> Luck {
        let mut l = Luck(u64::from(seed) ^ 0x5DEE_CE66);
        l.next(1);
        l
    }

    pub fn next(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % n.max(1)
    }

    fn part(&mut self) -> f32 {
        self.next(1000) as f32 / 1000.0
    }
}

type Drum = Option<Clip>;

pub struct Band {
    r: &'static Recipe,
    weird: usize,
    seed: u32,
    minor: bool,
    turn: [u8; 4],
    kick: Vec<usize>,
    snare: Vec<usize>,
    hat: Vec<usize>,
    bass: Vec<usize>,
    chords: Voice,
    lead: Voice,
    drums: [Drum; 6],
    odd: Vec<Clip>,
    strums: Vec<Drum>,
    font: Option<Font>,
    /// The bass, the chords and the lead, a note every few steps, where there is a recording of them.
    real: [Vec<(i32, Clip)>; 3],
    /// The same instruments played short, and pulled off the neck, where somebody recorded that.
    short: [Vec<(i32, Clip)>; 3],
    pop: [Vec<(i32, Clip)>; 3],
    /// What strings are struck with, by a name from `touch::HANDS`.
    hand: &'static str,
    /// The usual speed of the song, and how loud each sound comes out at that.
    pace: f32,
    levels: Mutex<HashMap<usize, f32>>,
    /// Which recorded instruments play the bass, the chords and the lead.
    who: [i32; 3],
    /// Which sounds of the person's own are in it.
    pub used: Vec<String>,
    /// A lead made here, unless somebody else took its place.
    made: Option<Made>,
    /// How they play.
    style: &'static Style,
    /// What everything goes through. None is as in the kind of music.
    rack: Option<fx::Rack>,
    /// Who made them.
    pub credits: BTreeSet<String>,
}

/// The basses that suit a kind of music, by the pack they are in and how they are played.
fn bassist(music: &str) -> &'static str {
    match music {
        "JAZZ" | "BLUES" | "FOLK" | "COUNTRY" => "double bass/bass/pizz|meatbass/bass/pizz|ergo/bass/pizz",
        "ROCK" | "METAL" | "PUNK" | "INDUSTRIAL" => "growlybass/bass/notes|bass/darkblack|electric bass yr/bass/pick|swagbass",
        "FUNK" => "swagbass|fashionbass|electric bass yr/bass/finger",
        "POP" | "REGGAE" => "fashionbass|pastabass|big little|bass/babyblue|electric bass yr/bass/finger",
        "DARKWAVE" => "bass/darkblack|electric bass yr/bass/pick",
        _ if shelf::real_only() => "swagbass|fashionbass|fingered bass/bass/fingered sustain|jazz bass/bass/jazz bass finger",
        _ => "synth bass|lately bass|caveman cosmonaut",
    }
}

/// Where a drum falls. Songs of a kind agree on the strong places and differ on the rest, so the
/// weaker ones come and go with luck.
fn groove(of: &[u8; 16], l: &mut Luck, low: usize, high: usize, weird: usize) -> Vec<usize> {
    let most = f32::from(*of.iter().max().unwrap_or(&1)).max(1.0);
    let line = (low + l.next(high - low)) as f32;
    let sway = 6 + weird * 14;
    (0..16).filter(|i| f32::from(of[*i]) * 100.0 / most + l.next(sway * 2) as f32 - sway as f32 > line).collect()
}

/// The notes over a root that fit the key.
fn chord(minor: bool, step: u8, seventh: bool) -> Vec<f32> {
    let small = if minor { matches!(step, 0 | 5 | 7) } else { matches!(step, 2 | 4 | 9) };
    let mut c = vec![0.0, if small { 3.0 } else { 4.0 }, 7.0];
    if seventh {
        c.push(if !small && matches!(step, 0 | 5 | 3 | 8) { 11.0 } else { 10.0 });
    }
    c
}

/// Who plays what, by number in General MIDI. The strange voices get strange instruments.
fn cast(r: &Recipe, chords: Voice, lead: Voice, l: &mut Luck) -> [i32; 3] {
    let own = |l: &'static [i32], v: Voice, usual: Voice| Some(l).filter(|l| !l.is_empty() && v == usual);
    let low = r.kin.bass.map(|b| [b.1]);
    let bass: &[i32] = match r.family() {
        "JAZZ" | "BLUES" | "FOLK" | "COUNTRY" => &[32],
        "ROCK" | "METAL" | "PUNK" | "INDUSTRIAL" => &[34, 33],
        "FUNK" => &[33, 36],
        "POP" | "REGGAE" | "DARKWAVE" => &[33],
        _ => &[38, 39],
    };
    let one = |v: Voice| -> &[i32] {
        match v {
            Voice::Drive => &[29, 30],
            Voice::Pluck => match r.family() {
                "FOLK" | "COUNTRY" => &[25, 24, 105],
                "HOUSE" | "DRUM AND BASS" => &[11, 80],
                _ => &[27, 28],
            },
            Voice::Strum => &[25],
            Voice::Keys => {
                if matches!(r.family(), "POP" | "HOUSE") {
                    &[0, 1]
                } else {
                    &[4, 5]
                }
            }
            Voice::Organ => &[16, 17, 18],
            Voice::Pad => &[48, 50, 89],
            Voice::Buzz => &[81, 87],
            Voice::Bell => &[14, 9, 108, 12],
        }
    };
    // A tune often goes to somebody who doesn't play the chords.
    let solo: &[i32] = match r.family() {
        "JAZZ" => &[66, 56, 11, 26],
        "BLUES" => &[29, 22, 26],
        "FOLK" => &[73, 40, 25],
        "REGGAE" | "FUNK" => &[56, 66, 16],
        "COUNTRY" => &[25, 40, 22],
        _ => &[],
    };
    let mut pick = |from: &[i32]| from[l.next(from.len())];
    let tune = own(r.kin.lead, lead, r.lead).unwrap_or(if solo.is_empty() || lead != r.lead { one(lead) } else { solo });
    [pick(low.as_ref().map_or(bass, |b| &b[..])), pick(own(r.kin.chords, chords, r.chords).unwrap_or(one(chords))), pick(tune)]
}

/// A at the bottom of a bass.
const LOW: f32 = 33.0;

/// How an instrument plays when it has the chords, or when there is no recording of it.
fn voice(program: i32, r: &Recipe) -> Voice {
    match program {
        29 | 30 => Voice::Drive,
        24..=28 if r.comp == Comp::Strum => Voice::Strum,
        24..=28 => Voice::Pluck,
        0..=7 => Voice::Keys,
        134 => Voice::Keys,
        131..=133 | 135 => Voice::Pluck,
        8..=15 => Voice::Bell,
        16..=20 => Voice::Organ,
        40..=54 | 88..=95 => Voice::Pad,
        _ => Voice::Buzz,
    }
}

/// How the hands work on an instrument with this number in General MIDI.
fn hand(program: i32) -> Hand {
    match program {
        0..=7 => Hand::Keys,
        8..=15 | 45..=47 | 108 => Hand::Bell,
        16..=21 | 23 => Hand::Organ,
        24..=31 | 104..=107 => Hand::Guitar,
        32..=37 => Hand::Bass,
        40..=44 | 48..=51 => Hand::Bowed,
        52..=54 | 88..=95 => Hand::Pad,
        22 | 56..=79 | 130 => Hand::Wind,
        131..=133 | 135 => Hand::Guitar,
        134 => Hand::Keys,
        _ => Hand::Synth,
    }
}

/// A note every few steps, and the ones between made out of the nearest.
struct Few<'a> {
    from: &'a [(i32, Clip)],
    short: &'a [(i32, Clip)],
    pop: &'a [(i32, Clip)],
    ready: HashMap<(i32, touch::Take), Arc<Vec<Frame>>>,
}

impl<'a> touch::Sounds for Few<'a> {
    fn get(&mut self, key: i32, _: f32, take: touch::Take) -> Option<Sound> {
        let near = |l: &'a [(i32, Clip)]| l.iter().min_by_key(|l| (l.0 - key).abs()).filter(|l| (l.0 - key).abs() < 6);
        let other = match take {
            touch::Take::Short => near(self.short),
            touch::Take::Pop => near(self.pop),
            _ => None,
        };
        let short = other.is_some() && take == touch::Take::Short;
        let (own, c) = other.or_else(|| self.from.iter().min_by_key(|l| (l.0 - key).abs()))?;
        let take = if other.is_some() { take } else { touch::Take::Long };
        let wave = self.ready.entry((key, take)).or_insert_with(|| Arc::new(resample(&c.frames, 2f64.powf(f64::from(key - own) / 12.0))));
        Some(Sound { wave: wave.clone(), hard: pressure::USUAL, shakes: false, short })
    }
}

impl Band {
    /// Played in another style than the kind of music usually is.
    pub fn styled(mut self, name: &str) -> Band {
        self.style = touch::named(name).unwrap_or(self.style);
        self
    }

    /// At another speed than its kind of music usually has.
    pub fn paced(mut self, bpm: f32) -> Band {
        self.pace = bpm;
        self
    }

    /// Sent through other effects than usual.
    pub fn through(mut self, effects: &str) -> Band {
        self.rack = fx::known(effects).unwrap_or_default();
        self
    }

    pub fn new(
        r: &'static Recipe,
        weird: usize,
        mood: Option<&'static Mood>,
        seed: u32,
        shelf: &Shelf,
        font: impl FnOnce() -> Option<(Font, PathBuf)>,
        hand: &str,
    ) -> Band {
        let r = if shelf::real_only() { crate::recipe::natural(r) } else { r };
        let mut l = Luck::new(seed);
        let minor = l.next(100) < mood.map_or(r.minor, |m| m.minor) as usize;
        let mut turns: Vec<_> = r.turns.iter().filter(|t| t.0 == minor).collect();
        if turns.is_empty() {
            turns = r.turns.iter().collect();
        }
        let &(minor, mut turn) = turns[l.next(turns.len())];
        if weird > 1 {
            let scale: [u8; 7] = if minor { [0, 2, 3, 5, 7, 8, 10] } else { [0, 2, 4, 5, 7, 9, 10] };
            turn[1 + l.next(3)] = scale[l.next(7)];
        }
        const ODD: [Voice; 4] = [Voice::Bell, Voice::Buzz, Voice::Organ, Voice::Pad];
        let swap = |v: Voice, l: &mut Luck| if l.next(3) < weird { ODD[l.next(4)] } else { v };
        let (mut chords, mut lead) = (swap(r.chords, &mut l), swap(r.lead, &mut l));
        // The mood brings its own people. Half the time the chords stay with the kind of music.
        let guests = mood.map(|m| {
            let c = (l.next(2) == 0).then(|| m.chords[l.next(m.chords.len())]);
            (c, m.lead[l.next(m.lead.len())])
        });
        if let Some((c, t)) = guests {
            chords = c.map_or(chords, |c| voice(c, r));
            lead = voice(t, r);
        }
        let kick = groove(&r.kick, &mut l, 32, 62, weird);
        let snare = groove(&r.snare, &mut l, 48, 74, weird);
        let hat = groove(&r.hat, &mut l, 35, 88, weird);
        let mut bass = groove(&r.bass, &mut l, 45, 85, weird);
        if !bass.contains(&0) && r.heard > 0 {
            bass.insert(0, 0);
        }
        let mut used = Vec::new();
        let mut credits = BTreeSet::new();
        let mut near: Option<String> = None;
        let mut take = |k: Kind, l: &mut Luck, not: &dyn Fn(&shelf::Sound) -> bool| {
            let like = if matches!(k, Kind::Strum(..)) {
                "_down"
            } else if weird > 2 {
                ""
            } else {
                mood.map(|m| m.drums).filter(|d| !d.is_empty()).unwrap_or(r.like)
            };
            let felt = mood.map_or(String::new(), |m| m.name.to_lowercase());
            let near_by = near.as_deref().filter(|_| weird < 2 && !matches!(k, Kind::Strum(..)));
            let mut found = shelf.pick(k, like, near_by, &felt, l.next(1 << 20))?;
            for _ in 0..12 {
                if !not(found.0) {
                    break;
                }
                found = shelf.pick(k, like, near_by, &felt, l.next(1 << 20))?;
            }
            let (s, c) = found;
            near.get_or_insert_with(|| s.tags.clone());
            credits.extend(shelf::credit(&s.path));
            used.push(s.path.file_stem().unwrap_or_default().to_string_lossy().into_owned());
            Some(c)
        };
        let hands = if r.kin.clap { Kind::Clap } else { Kind::Snare };
        let mut drums = [Kind::Kick, hands, Kind::Hat, Kind::Open, Kind::Crash, Kind::Tom].map(|k| {
            // A stick on the rim is a snare to who sorted them, and far too thin to carry hip hop.
            let thin = |s: &shelf::Sound| k == Kind::Snare && r.family() == "HIP HOP" && s.tags.contains("rim");
            take(k, &mut l, &thin)
        });
        // The bass is what rings. A kick that rings as well only fights with it, so it keeps its knock.
        if let (Some(_), Some(c)) = (r.kin.deep, &mut drums[0]) {
            let ring = |i: usize| (-(i as f32 / RATE as f32 - 0.06).max(0.0) / 0.035).exp();
            c.frames.iter_mut().enumerate().for_each(|(i, f)| *f = f.map(|v| v * ring(i)));
            c.frames.truncate(RATE as usize * 2 / 5);
        }
        if r.family() == "HIP HOP" {
            let all = |c: &Clip| c.frames.iter().map(|f| (f[0] * f[0] + f[1] * f[1]) / 2.0).sum::<f32>();
            let kick = drums[0].as_ref().map_or(RATE as f32 / 60.0, all);
            // Whatever pack they are from: a hat is a tick and a clap is a crack. Some are nearly endless noise.
            for (i, long, most) in [(1, 0.22, 0.8), (2, 0.07, 0.25), (3, 0.3, 0.5), (4, 1.0, 1.0)] {
                let Some(c) = &mut drums[i] else { continue };
                let fade = |i: usize| (-(i as f32 / RATE as f32 - long).max(0.0) / (long * 0.5)).exp();
                c.frames.iter_mut().enumerate().for_each(|(i, f)| *f = f.map(|v| v * fade(i)));
                // Never more than this much of the kick.
                let g = (most * kick / all(c).max(1e-6)).sqrt().min(1.0);
                c.frames.iter_mut().for_each(|f| *f = f.map(|v| v * g));
            }
        }
        let odd = (0..weird * 2).filter_map(|_| take(Kind::Odd, &mut l, &|_| false)).collect();
        let strums = if chords == Voice::Strum && r.kin.form.is_empty() {
            turn.iter().map(|s| take(Kind::Strum((9 + s) % 12, chord(minor, *s, false)[1] == 3.0), &mut l, &|_| false)).collect()
        } else {
            vec![]
        };
        let mut who = cast(r, chords, lead, &mut l);
        if let Some((c, t)) = guests {
            who = [who[0], c.unwrap_or(who[1]), t];
        }
        if shelf::real_only() {
            who = who.map(gm::natural);
        }
        let low = if weird > 2 { "" } else { mood.map_or(r.kin.bass.map_or(bassist(r.family()), |b| b.0), |m| m.bass) };
        // A chord is held by three or four of these at once, and the tune goes highest.
        let heavy = if chords == Voice::Drive { 0 } else { 12 };
        // Who chose the hand gets a bass that was played with it.
        let hand = touch::HANDS.iter().find(|h| h.0 == hand).map_or("", |h| h.0);
        let low = match hand {
            "FINGERS" => "bass/finger|swagbass|fashionbass|meatbass/bass/pizz",
            "PICK" => "bass/pick",
            "SLAP" => "slap bass/bass/slap",
            "PALM MUTED" => "bass/pick|growlybass/bass/notes",
            _ => low,
        };
        let made = r.kin.made.filter(|_| guests.is_none() && lead == r.lead);
        let here = [r.kin.deep.is_some(), false, made.is_some()];
        let mut beside: [[Vec<(i32, Clip)>; 2]; 3] = Default::default();
        let mut k = 0;
        let real =
            [(low, true, 28..=54), (gm::wanted(who[1]).as_str(), false, 40 + heavy..=62 + heavy), (gm::wanted(who[2]).as_str(), false, 57..=88)].map(
                |(like, any, reach)| {
                    let luck = l.next(1 << 20);
                    let set = if here[k] { vec![] } else { shelf.instrument(like, any, reach, luck) };
                    credits.extend(set.first().and_then(|n| shelf::credit(&n.1.path)));
                    used.extend(set.first().map(|n| n.1.tags.clone()));
                    if let Some((dir, _)) = set.first().and_then(|n| n.1.tags.rsplit_once('/')) {
                        let up = dir.rsplit_once('/').map_or("", |d| d.0).to_string();
                        beside[k] = [&["stac", "staccato", "mute", "muted"][..], &["pop"]].map(|names| {
                            let like = names.iter().map(|n| format!("{up}/{n}")).find(|d| shelf.has(d));
                            like.map_or(vec![], |d| shelf.beside(&d, seed as usize))
                        });
                    }
                    k += 1;
                    set.into_iter().map(|(n, _, c)| (n, c)).collect::<Vec<_>>()
                },
            );
        // It is big, so only where somebody has nothing else to play on.
        let font = if real.iter().zip(here).any(|(r, here)| r.is_empty() && !here) { font() } else { None };
        let font = font.map(|(f, path)| {
            let name = || path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            credits.insert(
                shelf::credit(&path).unwrap_or_else(|| if name().starts_with("FluidR3") { "FluidR3, by Frank Wen. MIT".into() } else { name() }),
            );
            f
        });
        let [a, b, c] = beside;
        let ([s0, p0], [s1, p1], [s2, p2]) = (a, b, c);
        Band {
            short: [s0, s1, s2],
            pop: [p0, p1, p2],
            hand,
            pace: f32::from(r.bpm.1),
            levels: Mutex::default(),
            real,
            credits,
            font,
            who,
            r,
            weird,
            seed,
            minor,
            turn,
            kick,
            snare,
            hat,
            bass,
            chords,
            lead,
            drums,
            odd,
            strums,
            used,
            made,
            style: touch::style_for("", r.name),
            rack: None,
        }
    }

    pub fn key(&self) -> &'static str {
        if self.minor { "A MINOR" } else { "A MAJOR" }
    }

    /// An ordinary bar, and none of the others have a second half that comes late.
    fn at(&self, m: Meter, s: usize) -> f32 {
        if m.unit == 8 { s as f32 / 4.0 } else { self.step(s) }
    }

    fn swings(&self) -> bool {
        self.r.kin.shuffle.unwrap_or(matches!(self.r.family(), "BLUES" | "JAZZ" | "REGGAE"))
    }

    /// A sixteenth in beats. Blues and jazz lean on the first of every two.
    fn step(&self, s: usize) -> f32 {
        match s % 4 {
            2 | 3 if self.swings() => (s / 4) as f32 + 2.0 / 3.0,
            _ => s as f32 / 4.0,
        }
    }

    fn hit(&self, t: &mut Tape, i: usize, beat: f32, loud: f32) {
        match (&self.drums[i], i) {
            (Some(c), 0) => t.clip(beat, c, 0.85 * loud, 0.0, 1.0, "kick"),
            (Some(c), 1) => t.clip(beat, c, 0.62 * loud, 0.0, 1.0, "snare"),
            (Some(c), 2 | 3) => t.clip(beat, c, 0.24 * loud, 0.25, 1.0, "hat"),
            (Some(c), 4) => t.clip(beat, c, 0.34 * loud, -0.2, 1.0, "crash"),
            (Some(c), _) => t.clip(beat, c, 0.6 * loud, -0.3, 1.0, "tom"),
            (None, 0) => t.kick(beat),
            (None, 1 | 5) => t.snare(beat, 0.9 * loud),
            (None, _) => t.hat(beat, loud, i > 2),
        }
    }

    /// How far above the key this bar is.
    fn on(&self, bar: usize) -> u8 {
        let form = self.r.kin.form;
        if form.is_empty() { self.turn[bar % 4] } else { form[bar % form.len()] }
    }

    /// The chord of a bar. In a blues every chord wants to go on, so all of them have the small seventh.
    fn over(&self, bar: usize, seventh: bool) -> Vec<f32> {
        if self.r.family() != "BLUES" {
            return chord(self.minor, self.on(bar), seventh);
        }
        let mut c = vec![0.0, if self.minor && matches!(self.on(bar), 0 | 5) { 3.0 } else { 4.0 }, 7.0];
        c.extend(seventh.then_some(10.0));
        c
    }

    fn root(&self, bar: usize) -> f32 {
        let s = f32::from(self.on(bar));
        LOW + if s > 7.0 { s - 12.0 } else { s }
    }

    fn play(t: &mut Tape, v: Voice, beat: f32, beats: f32, note: f32, loud: f32, pan: f32) {
        if t.real(beat, beats, note, (loud * 2.2).clamp(0.45, 0.95)) {
            return;
        }
        let hz = 440.0 * 2f32.powf((note - 69.0) / 12.0);
        let hold = t.hold(beat, beats);
        let gate = move |t: f32, up: f32, down: f32| (t / up).min(1.0) * ((hold + down - t) / down).clamp(0.0, 1.0);
        let sine = move |t: f32, k: f32| (TAU * (hz * k * t).fract()).sin();
        match v {
            Voice::Drive => t.string(beat, beats, note, loud * 1.3, 1.0, pan),
            Voice::Pluck => t.string(beat, beats.max(0.9), note, loud * 1.1, 0.75, pan),
            Voice::Strum => t.string(beat, beats.max(1.2), note, loud, 0.95, pan),
            Voice::Buzz => {
                t.string(beat, beats, note, loud * 0.7, 1.2, pan - 0.2);
                t.string(beat, beats, note + 0.12, loud * 0.7, 1.2, pan + 0.2);
            }
            Voice::Keys => t.add(beat, hold + 0.25, pan, |t, _| {
                let ping = 0.35 * sine(t, 14.0) * (-22.0 * t).exp();
                loud * (TAU * hz * t + 1.3 * sine(t, 1.0) * (-3.0 * t).exp() + ping).sin() * (-1.4 * t).exp() * gate(t, 0.003, 0.25)
            }),
            Voice::Organ => t.add(beat, hold + 0.05, pan, |t, _| {
                let shake = 1.0 + 0.12 * (TAU * 6.1 * t).sin();
                loud * 0.5 * shake * (sine(t, 1.0) + 0.7 * sine(t, 2.0) + 0.5 * sine(t, 3.0) + 0.25 * sine(t, 4.0)) * gate(t, 0.006, 0.05)
            }),
            Voice::Pad => {
                for (off, p) in [(-0.08, -0.6), (0.07, 0.6)] {
                    let hz = 440.0 * 2f32.powf((note + off - 69.0) / 12.0);
                    let up = (hold * 0.3).min(0.6);
                    t.add(beat, hold + 0.5, p, |t, _| {
                        let s = |k: f32| (TAU * (hz * k * t).fract()).sin() / k;
                        loud * 0.8
                            * (s(1.0) + 0.8 * s(2.0) + 0.5 * s(3.0) + 0.3 * s(5.0))
                            * (t / up).min(1.0)
                            * ((hold + 0.5 - t) / 0.5).clamp(0.0, 1.0)
                    });
                }
            }
            Voice::Bell => t.add(beat, hold + 0.9, pan, |t, _| {
                loud * (TAU * hz * t + 2.2 * (-4.0 * t).exp() * sine(t, 3.51)).sin() * (-2.2 * t).exp() * gate(t, 0.002, 0.9)
            }),
        }
    }

    fn low(t: &mut Tape, beat: f32, beats: f32, note: f32, loud: f32, bright: f32) {
        if !t.real(beat, beats, note, loud * 2.0) {
            t.string(beat, beats, note, loud, bright, 0.0);
        }
    }

    /// A bass, by somebody who plays one, or the deep drum of a machine tuned to the note.
    #[expect(clippy::too_many_arguments, reason = "a note and what is round it")]
    fn under(&self, t: &mut Tape, beat: f32, beats: f32, note: f32, loud: f32, bright: f32, from: Option<f32>) {
        if self.r.kin.deep.is_none() {
            return Self::low(t, beat, beats, note, loud, bright);
        }
        let hz = |n: f32| 440.0 * 2f32.powf((n - 69.0) / 12.0);
        let (to, from, hold) = (hz(note), hz(from.unwrap_or(note)), t.hold(beat, beats));
        // Beside loud synths it has to be rougher to be heard.
        let push = if self.r.chords == Voice::Buzz { 7.0 } else { 3.8 };
        let mut turns = 0.0;
        t.add(beat, hold + 0.09, 0.0, |t, _| {
            let slid = to + (from - to) * (-t * 16.0).exp();
            turns = (turns + slid * (1.0 + 2.4 * (-t * 55.0).exp()) / RATE as f32).fract();
            // Pushed until it has overtones, or a telephone would play nothing at all.
            let v = (push * (TAU * turns).sin() + 0.4).tanh() - 0.38;
            loud * v * (0.35 + 0.65 * (-1.6 * t).exp()) * (t / 0.002).min(1.0) * ((hold + 0.09 - t) / 0.09).clamp(0.0, 1.0)
        });
    }

    /// Hats that run: a beat, or half of one, in three, four, six or eight, louder and louder.
    fn runs(&self, t: &mut Tape, b: f32, l: &mut Luck) {
        if self.r.kin.rolls == 0 {
            return;
        }
        for k in 0..t.turn.meter.quarters() as usize {
            if l.next(100) < usize::from(self.r.kin.rolls) {
                let (many, long) = [(3, 0.5), (4, 0.5), (6, 1.0), (8, 1.0), (3, 1.0)][l.next(5)];
                let from = b + k as f32 + (1.0 - long) * l.next(2) as f32;
                // One in three stays as it is. The others climb or fall while they run.
                let bend = [0.0, 5.0, -5.0][l.next(3)];
                for i in 1..many {
                    let k = i as f32 / many as f32;
                    let (at, loud) = (from + long * k, 0.4 + 0.5 * k);
                    match &self.drums[2] {
                        Some(c) => t.clip(at, c, 0.24 * loud, 0.25, 2f32.powf(bend * k / 12.0), "hat"),
                        None => self.hit(t, 2, at, loud),
                    }
                }
            }
        }
    }

    /// Everything steps aside for the kick, down to this much of itself, and is back after so many beats.
    fn duck(&self, f: &mut [Frame], turn: &Turn, bars: usize, down: f32, back: f32) {
        let m = turn.meter;
        let kicks = m.fit(&self.kick, false);
        let mut gain = vec![1f32; f.len()];
        for b in (0..bars).flat_map(|bar| kicks.iter().map(move |k| bar as f32 * m.quarters() + self.at(m, k.0))) {
            // Down within two thousandths of a second, or the wave is cut and clicks.
            let (at, soft) = (turn.frame(b), RATE as usize / 500);
            let long = turn.frame(b + back).saturating_sub(at).max(1);
            for (i, g) in gain.iter_mut().enumerate().skip(at.saturating_sub(soft)).take(soft + long) {
                let k = if i < at { (at - i) as f32 / soft as f32 } else { (i - at) as f32 / long as f32 };
                *g = g.min(down + (1.0 - down) * k * k * (3.0 - 2.0 * k));
            }
        }
        f.iter_mut().zip(gain).for_each(|(f, g)| *f = f.map(|v| v * g));
    }

    /// A note of a lead that is made here.
    fn sing(t: &mut Tape, how: Made, beat: f32, beats: f32, note: f32, from: f32) {
        let hz = |n: f32| 440.0 * 2f32.powf((n - 69.0) / 12.0);
        let hold = t.hold(beat, beats);
        let mut p = 0.0;
        match how {
            Made::Whine => {
                let (to, from) = (hz(note + 12.0), hz(from + 12.0));
                t.add(beat, hold + 0.06, 0.1, |t, _| {
                    let shake = 1.0 + 0.006 * (TAU * 5.6 * t).sin() * ((t - 0.18) * 4.0).clamp(0.0, 1.0);
                    p = (p + (to + (from - to) * (-t * 22.0).exp()) * shake / RATE as f32).fract();
                    let s = |k: f32| (TAU * p * k).sin();
                    0.2 * (s(1.0) + 0.42 * s(2.0) + 0.22 * s(3.0) + 0.1 * s(4.0)) * (t / 0.012).min(1.0) * ((hold + 0.06 - t) / 0.06).clamp(0.0, 1.0)
                });
            }
            Made::Cow => {
                let to = hz(note + 12.0);
                t.add(beat, 0.5, -0.1, |t, _| {
                    // Two that don't agree, as in the machine.
                    let s = |k: f32| (3.0 * (TAU * (to * k * t).fract()).sin()).tanh();
                    0.2 * (s(1.0) + 0.7 * s(1.504)) * (0.75 * (-26.0 * t).exp() + 0.25 * (-6.5 * t).exp())
                });
            }
        }
    }

    /// What the player of this pad makes of the notes. The grid swings already where the music does.
    /// Planned as if the speed never changed, and then put where the song has got to by then.
    fn strokes(&self, who: usize, turn: &Turn, notes: &[real::Note]) -> (Hand, Vec<touch::Stroke>) {
        let bpm = turn.bpm[0];
        let hand = match (who, hand(self.who[who])) {
            // A synth plays the bass in dance music, whatever its number says.
            (0, _) if self.who[0] < 38 => Hand::Bass,
            (_, h) => h,
        };
        let s = |f: usize| f as f32 / RATE as f32;
        let notes: Vec<_> = notes
            .iter()
            .map(|n| decks_score::Note { start: s(n.at), end: s(n.at + n.long), pitch: n.key.clamp(0, 127) as u8, loud: n.loud.min(1.0) })
            .collect();
        let dirty = (29..=30).contains(&self.who[who]);
        let how = How {
            style: match turn.touch {
                Touch::Staccato => touch::apart(self.style),
                Touch::Legato => touch::joined(self.style),
                _ => self.style,
            },
            bpm: Some(bpm),
            swung: self.swings() || turn.meter.unit == 8,
            bar: turn.meter.quarters(),
            free: true,
            dirty,
            seed: self.seed ^ who as u32,
            struck: None,
            mutes: (self.hand == "PALM MUTED").then_some(true),
            felt: None,
            press: 1.0,
            did: None,
        };
        let more = pressure::brighter(hand.kind()) / 10.0;
        let mut all = touch::plan(&notes, hand, &how);
        for s in &mut all {
            let beat = s.at * bpm / 60.0;
            let db = turn.db(beat);
            if db != 0.0 {
                s.tone = Some((pressure::db(s.loud) - pressure::db(pressure::USUAL) + db) * more);
            }
            if turn.bpm[0] != turn.bpm[1] {
                let to = |t: f32| turn.frame(t * bpm / 60.0) as f32 / RATE as f32;
                (s.at, s.end) = (to(s.at), to(s.end));
            }
        }
        (hand, all)
    }

    fn play_real(&self, who: usize, t: &mut Tape, notes: &[real::Note]) {
        let (hand, strokes) = self.strokes(who, &t.turn, notes);
        let mut out = Vec::new();
        touch::play(
            &strokes,
            (hand, hand.kind()),
            &mut Few { from: &self.real[who], short: &self.short[who], pop: &self.pop[who], ready: HashMap::new() },
            |_| 0,
            |l| l,
            &mut out,
        );
        // What still rings at the end goes on at the start.
        let end = t.f.len();
        for (i, o) in out.into_iter().enumerate() {
            let f = &mut t.f[i % end];
            *f = [f[0] + o[0], f[1] + o[1]];
        }
    }

    pub fn make(&self, i: usize, bpm: f32) -> Clip {
        self.make_without(i, bpm, &[])
    }

    /// Leaving out some of what it usually goes through, because the person has their own for that.
    pub fn make_without(&self, i: usize, bpm: f32, without: &[fx::Effect]) -> Clip {
        self.turn(i, &Turn::plain(Meter::default(), bpm), without)
    }

    /// The same at one place in a song: in its time signature, at its speed, as loud as it is there. What
    /// is loud or soft against the rest is measured where all of it is neither.
    pub fn turn(&self, i: usize, turn: &Turn, without: &[fx::Effect]) -> Clip {
        let usual = Turn::plain(Meter::default(), self.pace);
        let known = self.levels.lock().ok().and_then(|l| l.get(&i).copied());
        let g = known.unwrap_or_else(|| {
            let f = self.raw(i, &usual, without);
            // By how loud it is over time, not at its peak, or the bass buries the drums.
            // A tall wooden bass has nearly all of itself at the bottom, and a blues has little above it.
            let wood = if i == 4 && self.r.family() == "BLUES" { 0.76 } else { 1.0 };
            let want = wood * [0.19, 0.17, 0.065, 0.2, 0.18, 0.16, 0.11, 0.11][i];
            let (sum, top) = f.iter().fold((0f32, 0f32), |(s, m), f| (s + f[0] * f[0] + f[1] * f[1], m.max(f[0].abs()).max(f[1].abs())));
            let g = (want / (sum / 2.0 / f.len() as f32).sqrt().max(1e-4)).min(0.92 / top.max(1e-4));
            if let Ok(mut l) = self.levels.lock() {
                l.insert(i, g);
            }
            g
        });
        let mut c = Clip { frames: self.raw(i, turn, without) };
        c.frames.iter_mut().for_each(|f| *f = f.map(|v| v * g));
        turn.swell(&mut c.frames);
        c
    }

    fn raw(&self, i: usize, turn: &Turn, without: &[fx::Effect]) -> Vec<Frame> {
        let (m, bars, long, bpm) = (turn.meter, self.r.bars(i), turn.meter.quarters(), turn.bpm[0]);
        let mut t = Tape::of(bars as f32 * long, turn, 7 + i as u32);
        let round = turn.frame(bars as f32 * long).min(t.f.len());
        // What is made here needs nobody to play it.
        let here = (matches!(i, 4 | 5) && self.r.kin.deep.is_some()) || (i == 7 && self.made.is_some());
        let font = self.font.as_ref().filter(|_| i > 3 && !here);
        // Which of the three plays this one.
        let own = i.checked_sub(4).map(|k| k.saturating_sub(1)).filter(|k| !here && !self.real[*k].is_empty());
        t.notes = (font.is_some() || own.is_some()).then(Vec::new);
        // Its own luck for each sound, so one doesn't depend on how the others were made.
        let mut l = Luck::new(self.seed ^ (i as u32 + 1).wrapping_mul(0x9E37_79B9));
        for bar in 0..bars {
            let b = bar as f32 * long;
            match i {
                0 | 1 => self.drum_bar(&mut t, i == 1, bar, b, &mut l),
                2 => {
                    for (s, _) in m.fit(&self.hat, true) {
                        let tap = m.taps().iter().any(|t| t.0 == s);
                        self.hit(&mut t, 2, b + self.at(m, s), 0.75 + 0.35 * f32::from(u8::from(tap)));
                    }
                    self.runs(&mut t, b, &mut l);
                }
                3 if self.drums[1].is_some() && self.sticks() && l.next(4) > 0 => self.set_piece(&mut t, bpm, &mut l),
                3 => {
                    // A roll that grows, and comes down over the toms.
                    let steps = m.steps();
                    for s in 0..steps {
                        let i = if s >= steps / 2 && s % 2 == 0 { 5 } else { 1 };
                        if s % 2 == 0 || s >= steps / 2 || l.next(3) == 0 {
                            self.hit(&mut t, i, b + s as f32 / 4.0, 0.3 + 0.64 * s as f32 / steps as f32);
                        }
                    }
                    m.taps().iter().for_each(|k| self.hit(&mut t, 0, b + k.0 as f32 / 4.0, 0.9));
                }
                4 => self.bass_bar(&mut t, bar, b, &mut l),
                5 => (0..m.steps() / 2).for_each(|k| {
                    let up = if l.next(5) == 0 { 12.0 } else { 0.0 };
                    let tap = m.taps().iter().any(|t| t.0 == k * 2);
                    self.under(&mut t, b + k as f32 / 2.0, 0.4, self.root(bar) + up, 0.36, if tap { 0.9 } else { 0.5 }, None);
                }),
                6 => self.chord_bar(&mut t, bar, b, &mut l),
                _ => {}
            }
        }
        if i == 7 {
            self.tune(&mut t, &mut l);
        }
        // Real guitars are recorded through a real amplifier.
        let real = match (font, t.notes.take()) {
            (_, Some(n)) if own.is_some() && !n.is_empty() => {
                self.play_real(own.unwrap_or(0), &mut t, &n);
                true
            }
            (Some(f), Some(n)) if !n.is_empty() => {
                let who = i.saturating_sub(5);
                let f32s = |s: f32| (s * RATE as f32) as usize;
                let n: Vec<_> = (self.strokes(who, turn, &n).1.iter())
                    .map(|s| real::Note {
                        at: f32s(s.at),
                        long: f32s(s.end - s.at),
                        key: s.key,
                        loud: s.loud * 10f32.powf(turn.db(s.at * bpm / 60.0) / 60.0),
                    })
                    .collect();
                real::play(f, gm::number(self.who[who]), &n, &mut t.f).is_some()
            }
            _ => false,
        };
        match i {
            6 if self.chords == Voice::Drive && !real => t.drive(5.0),
            7 => {
                if self.lead == Voice::Drive && !real {
                    t.drive(4.0);
                }
                if self.weird > 2 && l.next(2) == 0 {
                    t.f[..round].reverse();
                }
            }
            _ => {}
        }
        let who = i.checked_sub(4).map(|k| k.saturating_sub(1));
        let rack = self.rack.clone().unwrap_or_else(|| {
            let hand = who.map(|w| if w == 0 { Hand::Bass } else { hand(self.who[w]) });
            let rough = if who.is_some_and(|w| (29..=30).contains(&self.who[w])) { 4.0 } else { 1.0 };
            fx::usual(hand, i == 7, rough, self.r.name)
        });
        let rack: fx::Rack = rack.into_iter().filter(|r| !without.contains(&r.0)).collect();
        fx::run_loop(&mut t.f, &rack, 0.75 * 60.0 / bpm);
        match i {
            4 if self.r.kin.deep.is_some() => self.duck(&mut t.f, turn, bars, 0.4, 0.07 * bpm / 60.0),
            6 if self.r.kin.pump => self.duck(&mut t.f, turn, bars, 0.25, 0.6),
            _ => {}
        }
        t.f
    }

    /// Eight bars that go round, ready to rap over: all of it, and then the drums, the bass and the rest
    /// alone. The second half runs and slides in other places.
    pub fn beat(&mut self, bpm: f32) -> [Clip; 4] {
        let seed = self.seed;
        let whole = self.r.bars(6).max(8);
        let mut round = |i: usize| {
            let mut f = self.make(i, bpm).frames;
            for n in 1..whole / self.r.bars(i) {
                self.seed = seed.wrapping_add(if i < 5 { 7919 * n as u32 } else { 0 });
                f.extend(self.make(i, bpm).frames);
            }
            self.seed = seed;
            // Three times four bars and twelve at once aren't rounded the same.
            f.resize(kit::frames(whole as f32 * 4.0, bpm), [0.0; 2]);
            f
        };
        let gain = |f: Vec<Frame>, g: f32| f.into_iter().map(|x| x.map(|v| v * g)).collect::<Vec<_>>();
        let (mut drums, mut bass) = (gain(round(0), 0.8), gain(round(4), 0.62));
        let mut tune = gain(round(6), 0.66);
        tune.iter_mut().zip(gain(round(7), 0.56)).for_each(|(a, b)| *a = [a[0] + b[0], a[1] + b[1]]);
        // Before it goes round again everything below holds its breath for a beat, every second time.
        if seed % 2 == 1 && self.r.family() == "HIP HOP" {
            let n = drums.len();
            let (from, soft) = (n - kit::frames(1.0, bpm), RATE as usize / 100);
            for f in [&mut drums, &mut bass] {
                f[from..].iter_mut().enumerate().for_each(|(i, x)| *x = x.map(|v| v * (1.0 - i as f32 / soft as f32).max(0.0)));
            }
        }
        let all: Vec<Frame> = (0..drums.len()).map(|i| [0, 1].map(|c| drums[i][c] + bass[i][c] + tune[i][c])).collect();
        // The parts are as loud as they are in the whole, so that they can be put together again.
        let mut out = [all, drums, bass, tune].map(|f| Clip { frames: f.into_iter().map(|x| x.map(|v| (v * 1.3).tanh())).collect() });
        let top = out.iter().map(|c| c.peaks(1)[0]).fold(1e-4, f32::max);
        out.iter_mut().flat_map(|c| &mut c.frames).for_each(|f| *f = f.map(|v| v * 0.93 / top));
        out
    }

    /// Whether somebody with two sticks plays this kind of music.
    fn sticks(&self) -> bool {
        matches!(self.r.family(), "ROCK" | "METAL" | "PUNK" | "BLUES" | "JAZZ" | "FOLK" | "COUNTRY" | "FUNK" | "POP" | "REGGAE")
    }

    /// A fill made of rudiments, with the hands and the weights they have. The strong strokes of the first
    /// half go to the toms, and a roll leads into what comes next.
    fn set_piece(&self, t: &mut Tape, bpm: f32, l: &mut Luck) {
        let of = |name: &str| &rudiments::ALL[rudiments::named(name).unwrap_or(0)];
        let first = of(["PARADIDDLE", "PARADIDDLE", "SINGLE STROKE FOUR", "FLAM ACCENT"][l.next(4)]);
        let last = of(["OPEN FIVE", "OPEN SEVEN", "OPEN NINE"][l.next(3)]);
        let m = t.turn.meter;
        let ends = m.quarters() - 0.25 - last.beats();
        let mut at = 0.0;
        while at + first.beats() < ends {
            for s in first.strokes(bpm) {
                let tom = s.job == rudiments::Job::Accent && at + s.at >= 1.0;
                self.hit(t, if tom { 5 } else { 1 }, (at + s.at).max(0.0), s.loud);
            }
            // The next one begins on a beat.
            at = (at + first.beats() + 0.01).ceil();
        }
        for s in last.strokes(bpm) {
            self.hit(t, 1, (ends + s.at).max(0.0), s.loud);
        }
        m.taps().iter().for_each(|k| self.hit(t, 0, k.0 as f32 / 4.0, 0.9));
    }

    fn drum_bar(&self, t: &mut Tape, half: bool, bar: usize, b: f32, l: &mut Luck) {
        let m = t.turn.meter;
        let (taps, steps) = (m.taps(), m.steps());
        if half {
            // Half as fast: the snare once a bar.
            let kicks: Vec<_> = self.kick.iter().copied().filter(|s| *s < 4 || *s > 9).collect();
            m.fit(&kicks, false).iter().for_each(|s| self.hit(t, 0, b + self.at(m, s.0), 1.0));
            self.hit(t, 1, b + taps[taps.len() / 2].0 as f32 / 4.0, 1.0);
            taps.iter().for_each(|k| self.hit(t, 2, b + k.0 as f32 / 4.0, 0.9));
        } else {
            m.fit(&self.kick, false).iter().for_each(|(s, was)| self.hit(t, 0, b + self.at(m, *s), if was % 4 == 0 { 1.0 } else { 0.88 }));
            // In a waltz the second beat is lighter than the third.
            let light = taps.len() == 3;
            let snare = if bar % 2 == 1 && !self.r.kin.answer.is_empty() { self.r.kin.answer } else { &self.snare };
            for (s, was) in m.fit(snare, false) {
                self.hit(
                    t,
                    1,
                    b + self.at(m, s),
                    if was % 8 != 4 && self.r.snare[was % 16] < 90 {
                        0.7
                    } else if light && was == 4 {
                        0.55
                    } else {
                        1.0
                    },
                );
            }
            for (s, was) in m.fit(&self.hat, true) {
                let open = bar % 2 == 1 && s + 2 >= steps;
                self.hit(t, if open { 3 } else { 2 }, b + self.at(m, s), 0.65 + 0.35 * f32::from(u8::from(was % 4 == 0)));
            }
            self.runs(t, b, l);
        }
        if bar == 0 {
            self.hit(t, 4, b, 0.8);
        }
        if bar == 3 && !half {
            (steps - 3..steps).filter(|_| l.next(3) > 0).for_each(|s| self.hit(t, 1, b + s as f32 / 4.0, 0.5));
        }
        for c in &self.odd {
            let at = l.next(steps) as f32 / 4.0;
            t.clip(b + at, c, 0.32, l.part() * 1.4 - 0.7, 0.7 + l.part() * self.weird as f32 * 0.35, "");
        }
    }

    fn bass_bar(&self, t: &mut Tape, bar: usize, b: f32, l: &mut Luck) {
        let m = t.turn.meter;
        let (root, next) = (self.root(bar), self.root(bar + 1));
        if self.low_blues(t, bar, b, l) {
            return;
        }
        if self.r.name == "JAZZ" || self.r.kin.low == Low::Walk {
            // Walking: the chord, then a step below or above where it goes.
            let c = self.over(bar, true);
            let taps = m.taps();
            for (k, (at, long, _)) in taps.iter().enumerate() {
                let n = match k {
                    0 => root,
                    k if k + 1 == taps.len() => next + if l.next(2) == 0 { 1.0 } else { -1.0 },
                    k => root + c[1 + (k + 1) % 2 + l.next(2)],
                };
                Self::low(t, b + *at as f32 / 4.0, *long as f32 / 4.0 * 0.9, n, 0.42, 0.45);
            }
            return;
        }
        let on = m.fit(&self.bass, false);
        let mut last = None;
        for (k, (s, _)) in on.iter().enumerate() {
            let to = on.get(k + 1).map_or(m.steps(), |o| o.0);
            let long = ((to - s) as f32 / 4.0).min(1.5) * 0.9;
            let up = match l.next(12) {
                0 => 7.0,
                1 => 12.0,
                _ => 0.0,
            };
            let note = root + if *s == 0 { 0.0 } else { up };
            // It slides from where the last one was, or from an octave above.
            let from = self.r.kin.deep.filter(|d| l.next(100) < usize::from(*d)).and(last).map(|n: f32| if n == note { n + 12.0 } else { n });
            last = Some(note);
            self.under(t, b + self.at(m, *s), long, note, 0.42, if self.r.chords == Voice::Drive { 0.9 } else { 0.6 }, from);
        }
    }

    fn chord_bar(&self, t: &mut Tape, bar: usize, b: f32, l: &mut Luck) {
        let (v, m) = (self.chords, t.turn.meter);
        let root = self.root(bar) + if v == Voice::Drive { 12.0 } else { 24.0 };
        let heavy = v == Voice::Drive;
        let notes: Vec<f32> =
            if heavy { vec![0.0, 7.0, 12.0] } else { self.over(bar, self.r.kin.sevenths || matches!(self.r.family(), "JAZZ" | "BLUES" | "FUNK")) };
        if self.under_blues(t, bar, b, l) {
            return;
        }
        if let (Voice::Strum, Some(Some(c))) = (v, self.strums.get(bar)) {
            const DOWN: [(usize, f32); 6] = [(0, 1.0), (4, 0.7), (6, 0.5), (10, 0.6), (12, 0.8), (14, 0.5)];
            for (s, was) in m.fit(&DOWN.map(|d| d.0), false) {
                let loud = DOWN.iter().find(|d| d.0 == was).map_or(0.6, |d| d.1);
                t.clip(b + s as f32 / 4.0, c, 0.4 * loud, 0.0, 1.0, "guitar");
            }
            return;
        }
        let on = |of: &[usize], long: f32| m.fit(of, false).iter().map(|s| (s.0 as f32 / 4.0, long)).collect::<Vec<_>>();
        let when: Vec<(f32, f32)> = match self.r.comp {
            Comp::Hold => vec![(0.0, m.quarters() - 0.1)],
            Comp::Eights => m.fit(&self.bass, false).iter().filter(|s| s.0 % 2 == 0).map(|s| (s.0 as f32 / 4.0, 0.42)).collect(),
            Comp::Off => on(&[2, 6, 10, 14], 0.2),
            Comp::Strum => on(&[0, 4, 6, 10, 12, 14], 0.9),
            Comp::Stabs => on(&[[0, 6], [2, 10], [6, 14], [0, 10]][l.next(4)], 0.45),
            // The rest have a hand of their own.
            _ => on(&[4, 12], 0.3),
        };
        for (k, long) in when {
            for (n, up) in notes.iter().enumerate() {
                // A hand crosses the strings one after another.
                let late = if v == Voice::Strum && t.notes.is_none() { n as f32 * 0.02 } else { 0.0 };
                Self::play(t, v, b + k + late, long, root + up, 0.16, (n as f32 - 1.0) * 0.35);
            }
        }
    }

    /// What the low strings do in a blues, where that isn't what everybody does.
    fn low_blues(&self, t: &mut Tape, bar: usize, b: f32, l: &mut Luck) -> bool {
        let (m, root) = (t.turn.meter, self.root(bar));
        let third = self.over(bar, false)[1];
        // On the last bar of a round everybody goes to the fifth together.
        let notes: Vec<(usize, f32, f32)> = match self.r.kin.low {
            Low::Eight => {
                let up =
                    if bar.is_multiple_of(2) { [0.0, third, 7.0, 9.0, 10.0, 9.0, 7.0, third] } else { [0.0, 0.0, third, third, 7.0, 7.0, 9.0, 9.0] };
                up.iter().enumerate().map(|(k, n)| (k * 2, 0.44, *n)).collect()
            }
            Low::Two => {
                let mut v = vec![(0, 1.7, 0.0), (8, 1.7, if l.next(4) == 0 { -5.0 } else { 7.0 })];
                if l.next(4) == 0 {
                    v.push((14, 0.4, if self.root(bar + 1) > root { 4.0 } else { -2.0 }));
                }
                v
            }
            Low::Rhumba => vec![(0, 1.3, 0.0), (6, 1.3, third), (12, 0.9, 7.0)],
            Low::Drone => {
                let end = [0.0, 10.0, 7.0, 3.0][l.next(4)] - 12.0;
                vec![(0, 0.9, 0.0), (4, 0.45, 0.0), (6, 0.45, 0.0), (8, 0.9, 0.0), (12, 0.45, 0.0), (14, 0.4, if bar % 2 == 1 { end } else { 0.0 })]
            }
            Low::Usual | Low::Walk => return false,
        };
        for (at, was) in m.fit(&notes.iter().map(|n| n.0).collect::<Vec<_>>(), false) {
            if let Some((_, long, n)) = notes.iter().find(|n| n.0 == was) {
                let up = if root + n < 28.0 { 12.0 } else { 0.0 };
                Self::low(t, b + self.at(m, at), *long, root + n + up, if was % 8 == 0 { 0.44 } else { 0.38 }, 0.5);
            }
        }
        true
    }

    /// What goes on under a blues: boogies, chops, picking and riffs.
    fn under_blues(&self, t: &mut Tape, bar: usize, b: f32, l: &mut Luck) -> bool {
        let (v, m) = (self.chords, t.turn.meter);
        let c = self.over(bar, true);
        let keys = v == Voice::Keys;
        // Where a hand on the low strings is, and one in the middle.
        let (low, mid) = (self.root(bar) + 12.0, self.root(bar) + 24.0);
        let mut all: Vec<(usize, f32, f32, f32)> = vec![];
        match self.r.comp {
            Comp::Boogie if keys => {
                // The left hand has the bass, so the right one answers it.
                for s in [[2, 6, 10, 14], [0, 6, 8, 14], [2, 4, 10, 12]][l.next(3)] {
                    all.extend(c[1..].iter().map(|n| (s, 0.35, mid + n, if s % 4 == 2 { 0.17 } else { 0.14 })));
                }
            }
            Comp::Boogie => {
                let round = if bar % 2 == 1 { [7.0, 9.0, 10.0, 9.0] } else { [7.0, 9.0, 7.0, 9.0] };
                for s in 0..8 {
                    let loud = if s % 2 == 0 { 0.19 } else { 0.13 };
                    all.extend([0.0, round[s / 2]].map(|n| (s * 2, if s % 2 == 0 { 0.6 } else { 0.28 }, low + n, loud)));
                }
            }
            Comp::Chop => {
                for s in [4, 12] {
                    all.extend(c.iter().map(|n| (s, 0.22, mid + n, 0.17)));
                }
                if l.next(3) == 0 {
                    all.extend(c[1..].iter().map(|n| (14, 0.18, mid + n, 0.11)));
                }
            }
            Comp::Pick => {
                for (k, n) in [0.0, 12.0, 7.0, 12.0].into_iter().enumerate() {
                    all.push((k * 4, 0.8, low + n, 0.17));
                }
                for s in [2, 6, 8, 10, 14] {
                    if l.next(4) > 0 {
                        all.push((s, 0.8, mid + c[1 + l.next(3)] + if l.next(3) == 0 { 12.0 } else { 0.0 }, 0.13));
                    }
                }
            }
            Comp::Riff => {
                // The same every time, or it isn't one. Its own for every seed.
                let mut own = Luck::new(self.seed ^ 0x51DE);
                let small = [0.0, 3.0, 5.0, 7.0, 10.0, 12.0];
                all.push((0, 0.8, low, 0.2));
                for s in [3, 4, 6, 8, 10, 11, 14] {
                    if own.next(5) > 1 {
                        all.push((s, 0.4, low + small[own.next(6)], if s % 4 == 0 { 0.18 } else { 0.14 }));
                    }
                }
                if v == Voice::Drive {
                    all.push((0, 0.8, low + 7.0, 0.18));
                }
            }
            _ => return false,
        }
        let steps: Vec<usize> = all.iter().map(|n| n.0).collect::<BTreeSet<_>>().into_iter().collect();
        for (at, was) in m.fit(&steps, false) {
            for (_, long, n, loud) in all.iter().filter(|n| n.0 == was) {
                Self::play(t, v, b + self.at(m, at), *long, *n, *loud, 0.1);
            }
        }
        true
    }

    /// The tune of a blues: a line, the same line again over the next chord, and another that ends it. Each
    /// is over before its bars are, and somebody else could answer.
    fn call(&self, t: &mut Tape, l: &mut Luck) {
        // Between the small third and the large one is where the blues is.
        const SCALE: [f32; 6] = [0.0, 3.0, 5.0, 6.0, 7.0, 10.0];
        // How a line can go, in half beats: when it starts, and for how long.
        const WAYS: [&[(usize, usize)]; 6] = [
            &[(3, 1), (4, 1), (5, 1), (6, 3), (10, 1), (11, 1), (12, 5)],
            &[(0, 2), (3, 1), (4, 2), (7, 1), (8, 4)],
            &[(1, 1), (2, 1), (3, 1), (4, 3), (8, 1), (9, 1), (10, 1), (11, 1), (12, 4)],
            &[(0, 5), (6, 1), (7, 1), (8, 6)],
            &[(1, 1), (2, 2), (4, 1), (5, 2), (8, 1), (9, 2), (11, 1), (12, 4)],
            &[(0, 1), (1, 1), (2, 1), (4, 1), (5, 1), (6, 1), (8, 6)],
        ];
        let m = t.turn.meter;
        let half = m.steps() / 2;
        let base = 69.0 + if self.who[2] == 130 || self.who[2] == 40 { 0.0 } else { -12.0 };
        let note = |s: i32| SCALE[s.rem_euclid(6) as usize] + 12.0 * s.div_euclid(6) as f32;
        let line = |l: &mut Luck, end: i32| {
            let way = WAYS[l.next(WAYS.len())];
            let mut at = [6, 8, 10, 11][l.next(4)];
            let mut out: Vec<(usize, usize, i32)> = vec![];
            for (k, (from, long)) in way.iter().enumerate() {
                let left = (way.len() - 1 - k) as i32;
                out.push((*from, *long, if left == 0 { end } else { at }));
                // Mostly down, now and then the same again, and home in time.
                at += [-1, -1, -2, 0, 0, 1, 2][l.next(7)];
                at = at.clamp(end - 1, end + 1 + left * 2).clamp(-2, 13);
            }
            out
        };
        let bars = self.r.kin.form.len();
        let lines = bars.div_ceil(4);
        // It ends at home, or on what leads there.
        let end = if l.next(3) == 0 { 4 } else { 6 };
        let first = line(l, end);
        let ends = [0, 6][l.next(2)];
        let last = line(l, ends);
        for n in 0..lines {
            let home = n + 1 == lines;
            let what = if home { &last } else { &first };
            for (k, (from, long, s)) in what.iter().enumerate() {
                let bar = n * 4 + from / 8;
                let (s8, in_bar) = (from % 8, bar % bars);
                let at = m.fit(&[s8 * 2], false).first().map_or(0, |s| s.0.min(half * 2 - 1));
                let mut key = note(*s);
                // Over the chord of the key the last long note may smile.
                if *long > 3 && !self.minor && self.on(in_bar) == 0 && (key - 3.0).rem_euclid(12.0) == 0.0 {
                    key += 1.0;
                }
                // The second time isn't quite the first: nobody repeats themselves exactly.
                if n == 1 && k == 0 && l.next(2) == 0 {
                    continue;
                }
                Self::play(
                    t,
                    self.lead,
                    bar as f32 * m.quarters() + self.at(m, at),
                    *long as f32 / 2.0 * 0.94,
                    base + key,
                    if *long > 2 { 0.36 } else { 0.28 },
                    0.0,
                );
            }
            // A word in the gap, from the same mouth.
            if l.next(5) > 1 && n * 4 + 3 < bars {
                let b = (n * 4 + 3) as f32 * m.quarters();
                for (k, s) in [[7, 6, 4], [4, 5, 6], [2, 1, 0]][l.next(3)].into_iter().enumerate() {
                    Self::play(t, self.lead, b + self.at(m, k * 2), if k == 2 { 1.2 } else { 0.44 }, base + note(s), 0.24, 0.0);
                }
            }
        }
    }

    /// Four bars that say something, say it again, and answer.
    fn tune(&self, t: &mut Tape, l: &mut Luck) {
        if !self.r.kin.form.is_empty() {
            return self.call(t, l);
        }
        let scale: [f32; 5] = if self.minor { [0.0, 3.0, 5.0, 7.0, 10.0] } else { [0.0, 2.0, 4.0, 7.0, 9.0] };
        let mut idea = Vec::new();
        let (mut at, mut step) = (0usize, 5 + l.next(3) as i32);
        let m = t.turn.meter;
        let steps = m.steps();
        while at + 2 < steps {
            let long = if m.threes() { [2, 2, 2, 4, 6] } else { [2, 2, 3, 4, 6] }[l.next(5)].min(steps - at);
            if l.next(5) > 0 {
                idea.push((at, long, step));
            }
            step = (step + [-2, -1, -1, 1, 1, 2][l.next(6)] + if l.next(8) < self.weird { 4 } else { 0 }).clamp(2, 11);
            at += long;
        }
        let mut last = None;
        for bar in 0..4 {
            let c = self.over(bar, false);
            for (k, (at, long, step)) in idea.iter().enumerate() {
                let step = step + if bar == 3 { -(k as i32 % 3) } else { 0 };
                let mut n = scale[(step.rem_euclid(5)) as usize] + 12.0 * (step.div_euclid(5)) as f32;
                // What starts a bar belongs to its chord.
                if *at % if m.threes() { 6 } else { 8 } == 0 {
                    let tones = (-1..4).flat_map(|o| c.iter().map(move |x| x + f32::from(self.on(bar)) + 12.0 * o as f32));
                    n = tones.min_by(|a, b| (a - n).abs().total_cmp(&(b - n).abs())).unwrap_or(n);
                }
                let (at, long) = (bar as f32 * m.quarters() + self.at(m, *at), *long as f32 / 4.0 * 0.92);
                match self.made {
                    Some(how) => Self::sing(t, how, at, long, 57.0 + n, last.replace(57.0 + n).unwrap_or(57.0 + n)),
                    None => Self::play(t, self.lead, at, long, 57.0 + n, 0.3, 0.0),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::KIT;
    use crate::kit::frames;
    use crate::recipe::RECIPES;

    fn plays(weird: usize) {
        // Fast, so there is less of it to make, and four at once.
        let bpm = 240.0;
        let next = std::sync::atomic::AtomicUsize::new(0);
        let work = || {
            while let Some((k, r)) = Some(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)).and_then(|k| Some((k, RECIPES.get(k)?))) {
                assert!(r.bpm.0 <= r.bpm.1 && r.bpm.1 <= r.bpm.2 && !r.turns.is_empty(), "{}", r.name);
                let band = Band::new(r, weird, None, 40 + k as u32, &Shelf::default(), || None, "").paced(bpm);
                assert!(!band.kick.is_empty() && !band.hat.is_empty(), "{} has no beat", r.name);
                for (i, (name, ..)) in KIT.iter().enumerate() {
                    let c = band.make(i, bpm);
                    assert_eq!(c.frames.len(), frames(r.bars(i) as f32 * 4.0, bpm));
                    let top = c.peaks(1)[0];
                    assert!((0.1..0.98).contains(&top) && c.frames.iter().all(|f| f[0].is_finite()), "{} {name} peaks at {top}", r.name);
                }
            }
        };
        std::thread::scope(|t| (0..4).for_each(|_| drop(t.spawn(work))));
    }

    #[test]
    fn a_family_is_told_apart() {
        use crate::recipe::{family, next, sort, sorts};
        let mut all: Vec<_> = RECIPES.iter().map(|r| r.name).collect();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), RECIPES.len());
        for r in &RECIPES {
            assert!(r.kin.of.is_empty() || (family(r.kin.of) == r.kin.of && r.kin.about.len() > 30), "{}", r.name);
            assert!(r.kin.touch.is_empty() || touch::named(r.kin.touch).is_some(), "{}", r.name);
            assert_eq!(fx::read(r.kin.fx).unwrap().is_empty(), r.kin.fx.is_empty(), "{}", r.name);
        }
        assert_eq!((next("TRAP", true), next("HIP HOP", true), next("", true)), ("SYNTHWAVE", "SYNTHWAVE", "ROCK"));
        assert_eq!((sort("HIP HOP", true), sort("ROCK", true)), (Some("GANGSTA RAP"), None));
        let (mut at, n) = ("TRAP", sorts("TRAP").len());
        (0..n).for_each(|_| at = sort(at, false).unwrap());
        assert_eq!(at, "TRAP");
    }

    /// Eight bars of every one of a family, one file each, to listen to: `FAMILY="HIP HOP" OUT=folder cargo
    /// test --release -p decks-core -- --ignored a_taste`.
    #[test]
    #[ignore = "for listening"]
    fn a_taste_of_every_one() {
        let (of, out) = (std::env::var("FAMILY").unwrap(), PathBuf::from(std::env::var("OUT").unwrap()));
        crate::shelf::only_real(of == "BLUES");
        let shelf = Shelf::read(&crate::shelf::folder(), crate::shelf::From::Free);
        let all = crate::recipe::sorts(&of);
        std::thread::scope(|t| {
            for (k, part) in all.chunks(all.len().div_ceil(4)).enumerate() {
                let shelf = &shelf;
                let out = &out;
                t.spawn(move || {
                    for (i, r) in part.iter().enumerate() {
                        let band = Band::new(r, 0, None, 11 + (k * 10 + i) as u32, shelf, || real::font(true), "");
                        let bpm = f32::from(r.bpm.1);
                        let pads = [(0, 0.8), (4, 0.62), (6, 0.5), (7, 0.42)].map(|(i, g)| (i, band.make(i, bpm), g));
                        let n = pads[2].1.frames.len();
                        // A blues is long enough once round, and its tune is what it is about.
                        let whole = r.bars(6) > 4;
                        let mut f = vec![[0f32; 2]; if whole { n } else { n * 2 }];
                        for (i, c, g) in &pads {
                            // The tune comes in the second time.
                            for (o, x) in f.iter_mut().zip(c.frames.iter().cycle()).skip(if *i == 7 && !whole { n } else { 0 }) {
                                *o = [o[0] + x[0] * g, o[1] + x[1] * g];
                            }
                        }
                        f.iter_mut().for_each(|x| *x = x.map(|v| (v * 1.1).tanh() * 0.9));
                        println!("{}: {} BPM, {:?}, {:?}", r.name, r.bpm.1, band.who, band.used);
                        // Every player alone as well, to measure.
                        if std::env::var_os("ALONE").is_some() {
                            for (i, c, _) in &pads {
                                c.save(&out.join(format!("{} {}.wav", r.name, KIT[*i].0))).unwrap();
                            }
                        }
                        Clip { frames: f }.save(&out.join(format!("{}.wav", r.name))).unwrap();
                    }
                });
            }
        });
    }

    #[test]
    fn a_beat_goes_round_and_makes_room_for_the_kick() {
        let r = crate::recipe::named("JERSEY CLUB").unwrap();
        let mut band = Band::new(r, 0, None, 2, &Shelf::default(), || None, "");
        // Only the ducking, on something that is always the same.
        let turn = Turn::plain(Meter::default(), 120.0);
        let mut f = vec![[1f32; 2]; turn.frame(4.0)];
        band.duck(&mut f, &turn, 1, 0.4, 0.14);
        let at = |beat: f32| f[turn.frame(beat)][0];
        assert!((at(1.0) - 0.4).abs() < 0.01 && at(1.5) > 0.99 && at(0.9) > 0.99, "{} {} {}", at(1.0), at(1.5), at(0.9));
        assert!(f.windows(2).all(|w| (w[0][0] - w[1][0]).abs() < 0.02), "it clicks");
        let [all, drums, bass, tune] = band.beat(138.0);
        let n = kit::frames(16.0, 138.0) * 2;
        for (c, name) in [(&all, "all"), (&drums, "drums"), (&bass, "bass"), (&tune, "tune")] {
            assert_eq!(c.frames.len(), n, "{name}");
            assert!((0.05..0.94).contains(&c.peaks(1)[0]), "{name}: {}", c.peaks(1)[0]);
        }
        assert_ne!(drums.frames[..n / 2], drums.frames[n / 2..], "the second half is the first again");
    }

    #[test]
    fn a_deep_bass_is_in_tune_and_slides() {
        let r = crate::recipe::named("UK DRILL").unwrap();
        let band = Band::new(r, 0, None, 1, &Shelf::default(), || None, "");
        let ups = |from: Option<f32>| {
            let mut t = Tape::new(4.0, 60.0, 1);
            band.under(&mut t, 0.0, 2.0, 45.0, 0.4, 0.5, from);
            let count = |a: usize, b: usize| t.f[a..b].windows(2).filter(|w| w[0][0] < 0.0 && w[1][0] >= 0.0).count();
            (count(0, RATE as usize / 10), count(RATE as usize / 2, RATE as usize * 3 / 2))
        };
        let (plain, slid) = (ups(None), ups(Some(57.0)));
        assert!((109..=111).contains(&plain.1) && (109..=111).contains(&slid.1), "{plain:?} {slid:?}");
        assert!(slid.0 > plain.0 + 2, "{plain:?} {slid:?}");
    }

    #[test]
    fn every_kind_of_music_plays() {
        plays(0);
    }

    #[test]
    fn every_kind_of_music_plays_strangely() {
        plays(3);
    }

    #[test]
    fn a_fill_is_made_of_rudiments() {
        let click = Arc::new(Clip { frames: (0..960).map(|i| [if i < 48 { 0.8 } else { 0.0 }; 2]).collect() });
        let fill = |music: &str, seed: u32| {
            let mut b = Band::new(crate::recipe::named(music).unwrap(), 0, None, seed, &Shelf::default(), || None, "");
            b.drums[1] = Some(Clip::clone(&click));
            b.drums[5] = Some(Clip::clone(&click));
            let mut t = Tape::new(4.0, 110.0, 1);
            b.set_piece(&mut t, 110.0, &mut Luck::new(seed));
            (b.sticks(), t.f)
        };
        for seed in 0..12 {
            let (sticks, f) = fill("ROCK", seed);
            // The first of each stroke, and how hard it is.
            let on: Vec<f32> = (1..f.len()).filter(|i| f[*i][0] - f[i - 1][0] > 0.05).map(|i| f[i][0]).collect();
            assert!(sticks && on.len() > 8, "{seed}: {} strokes", on.len());
            let (low, high) = on.iter().fold((9f32, 0f32), |m, v| (m.0.min(*v), m.1.max(*v)));
            assert!(high > 1.4 * low, "{seed}: every stroke is as hard, {low} {high}");
        }
        assert!(!fill("TECHNO", 1).0, "a machine has no hands");
    }

    #[test]
    fn a_mood_changes_the_key_and_who_plays() {
        let none = Shelf::default();
        for m in &crate::mood::MOODS {
            assert!(m.kinds.iter().all(|k| crate::recipe::named(k).is_some()), "{}", m.name);
            let r = crate::recipe::named(m.kinds[0]).unwrap();
            let all: Vec<_> = (0..40).map(|s| Band::new(r, 0, Some(m), s, &none, || None, "")).collect();
            assert!(all.iter().all(|b| m.lead.contains(&b.who[2])), "{}", m.name);
            // Only where the kind of music has turns of chords in both keys can there be a choice.
            if r.turns.iter().any(|t| t.0) && r.turns.iter().any(|t| !t.0) {
                let minor = all.iter().filter(|b| b.minor).count() * 100 / all.len();
                assert!(minor.abs_diff(m.minor.into()) < 30, "{}: {minor} in a hundred are minor", m.name);
            }
            assert!(all[0].make(7, 200.0).peaks(1)[0] > 0.1);
        }
    }

    /// Only where the free instruments are installed. They are too big to keep with the tests.
    #[test]
    fn recorded_instruments_play_the_right_note() {
        let Some((font, _)) = real::font(true) else { return };
        let notes = [real::Note { at: 0, long: RATE as usize, key: 69, loud: 0.8 }];
        let mut out = vec![[0f32; 2]; RATE as usize * 2];
        real::play(&font, 73, &notes, &mut out).unwrap();
        // A flute on A: 440 turns a second.
        let part: Vec<f32> = out[12_000..36_000].iter().map(|f| f[0]).collect();
        let like = |hz: f32| {
            let (s, c) = part.iter().enumerate().fold((0f32, 0f32), |(s, c), (i, v)| {
                let (a, b) = (TAU * hz * i as f32 / RATE as f32).sin_cos();
                (s + v * a, c + v * b)
            });
            s.hypot(c)
        };
        assert!(like(440.0) > 5.0 * like(415.3).max(like(466.2)), "{} {} {}", like(415.3), like(440.0), like(466.2));
        assert!(out[RATE as usize + 40_000..].iter().all(|f| f[0].abs() < 0.05), "the note never ended");
    }

    #[test]
    fn a_real_bass_plays_the_right_note() {
        // One note, a low A at 55 turns a second. A C is three steps up, at 65.4.
        let a = Clip { frames: (0..RATE as usize * 2).map(|i| [(TAU * 55.0 * i as f32 / RATE as f32).sin(); 2]).collect() };
        let mut band = Band::new(&RECIPES[0], 0, None, 1, &Shelf::default(), || None, "").styled("STRAIGHT");
        band.real[0] = vec![(33, a)];
        let mut t = Tape::new(4.0, 60.0, 1);
        band.play_real(0, &mut t, &[real::Note { at: 0, long: RATE as usize, key: 36, loud: 1.0 }]);
        let ups = t.f[..RATE as usize].windows(2).filter(|w| w[0][0] < 0.0 && w[1][0] >= 0.0).count();
        assert!((64..=66).contains(&ups), "{ups}");
        assert!(t.f[RATE as usize * 11 / 10..].iter().all(|f| f[0] == 0.0), "it was not stopped");
        assert!(band.make(4, 120.0).peaks(1)[0] > 0.1);
    }

    #[test]
    fn the_same_seed_is_the_same_song() {
        let two = |seed| Band::new(&RECIPES[0], 1, None, seed, &Shelf::default(), || None, "").make(0, 200.0).frames;
        assert_eq!(two(9), two(9));
        assert_ne!(two(9), two(10));
    }

    #[test]
    fn a_groove_keeps_what_the_music_is_known_for() {
        let none = Shelf::default();
        let share = |name: &str, f: fn(&Band) -> bool| {
            (0..100).filter(|s| f(&Band::new(crate::recipe::named(name).unwrap(), 0, None, *s, &none, || None, ""))).count()
        };
        for r in ["ROCK", "POP", "FUNK", "HOUSE", "HIP HOP"] {
            assert!(share(r, |b| b.snare.contains(&4) && b.snare.contains(&12) && b.kick.contains(&0)) == 100, "{r}");
        }
        assert_eq!(share("HOUSE", |b| b.kick == [0, 4, 8, 12]), 100);
        assert!(share("METAL", |b| b.minor) > 60 && share("POP", |b| b.minor) < 40);
        assert!(share("PUNK", |b| b.snare.len() > 3) > 10 && share("POP", |b| b.snare.len() > 3) < 5);
    }

    /// Not a check but something to listen to: a song of every kind, with your own packs.
    /// `LISTEN=/some/folder cargo test -p decks-core -- --ignored listen --nocapture`
    #[test]
    #[ignore = "writes files to listen to"]
    fn listen() {
        let Ok(to) = std::env::var("LISTEN") else { return };
        let t = std::time::Instant::now();
        let shelf = Shelf::read(&crate::shelf::folder(), crate::shelf::From::Free);
        let count = |k: Kind| shelf.0.iter().filter(|s| s.kind == k).count();
        println!(
            "{} sounds in {:.1?}: {:?}",
            shelf.0.len(),
            t.elapsed(),
            [Kind::Kick, Kind::Snare, Kind::Clap, Kind::Hat, Kind::Open, Kind::Crash, Kind::Tom, Kind::Odd].map(|k| (k, count(k)))
        );
        let moods = crate::mood::MOODS.iter().map(|m| (crate::recipe::named(m.kinds[0]).unwrap(), 0, m.name));
        for (r, weird, mood) in RECIPES.iter().map(|r| (r, 0, "")).chain([(&RECIPES[3], 3, ""), (&RECIPES[9], 2, "")]).chain(moods) {
            let mut s = crate::song::Song { music: r.name.into(), weird, mood: mood.into(), ..Default::default() };
            s.surprise(77);
            let t = std::time::Instant::now();
            let (sounds, _) = s.sounds(std::path::Path::new("/"), None);
            let took = t.elapsed();
            let b = Band::new(r, weird, crate::mood::named(mood), s.seed, &shelf, || None, "");
            let loud = |c: &Clip| 20.0 * (c.frames.iter().map(|f| f[0] * f[0]).sum::<f32>() / c.frames.len() as f32).sqrt().max(1e-6).log10();
            let all: Vec<_> = (0..KIT.len()).map(|i| format!("{} {:.0}", KIT[i].0, loud(&sounds[&i]))).collect();
            let c = s.render(&sounds);
            println!(
                "{} {weird}: {} bpm {} {:?} {:?}/{:?} {took:.1?} all {:.0} dB | {} | {}",
                r.name,
                s.bpm,
                b.key(),
                b.turn,
                b.chords,
                b.lead,
                loud(&c),
                all.join(" "),
                b.used.join(", ")
            );
            c.save(&std::path::Path::new(&to).join(format!(
                "{}{}.wav",
                if mood.is_empty() { String::new() } else { format!("MOOD {mood} - ") },
                if weird == 0 { r.name.to_string() } else { format!("{} {weird}", r.name) }
            )))
            .unwrap();
        }
    }
}
