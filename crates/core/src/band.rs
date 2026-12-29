//! The eight sounds of the kit played by a band: what a kind of music does, with a choice made by
//! luck and as much oddness as was asked for. The same settings always give the same sounds.

use crate::audio::{Clip, Frame, RATE, resample};
use crate::fx;
use crate::kit::{self, Tape};
use crate::meter::{Meter, Touch, Turn};
use crate::mood::Mood;
use crate::pressure;
use crate::real::{self, Font};
use crate::recipe::{Comp, Recipe, Voice};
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
    /// How they play.
    style: &'static Style,
    /// What everything goes through. None is as in the kind of music.
    rack: Option<fx::Rack>,
    /// Who made them.
    pub credits: BTreeSet<String>,
}

/// Where to find a recording of an instrument that General MIDI has a number for. Empty: the
/// SoundFont plays it.
fn player(program: i32) -> &'static str {
    match program {
        0 | 1 => "salamander piano|upright piano|old piano",
        4 | 5 => "rhodes/|e-pianos/|fm piano",
        6 => "harpsichord",
        11 => "vibraphone",
        12 => "marimba",
        19 => "pipe organ|renaissance organ",
        22 => "harmonica",
        24 => "spanish guitar",
        25 => "emilyguitar|shinyguitar/guitar/acoustic",
        26 => "electric guitar jazz",
        27 | 28 => "electric guitar clean|black and green guitars/guitar/green/ord|shinyguitar/guitar/electric",
        29 | 30 => "electric guitar distorted",
        40 => "solo violin arco",
        42 => "cello section susvib",
        46 => "/harp ",
        48 => "violin section susvib|viola section susvib",
        50 => "synth strings",
        52 => "pad choir",
        56 => "trumpet sus",
        60 => "horn sus",
        62 | 63 => "synth brass",
        65 | 66 => "tenor saxophone vibrato|tenor saxophone non",
        68 => "oboe vib|oboe sus",
        70 => "bassoon vib|bassoon sus",
        73 => "flute susvib|flute susnv",
        80 => "square/|calliope/",
        81 | 87 => "cowsynth|string cyborgs|goblins",
        88..=95 => "sweep pad|pad bowed|new age|soundtrack",
        105 => "ganjo",
        _ => "",
    }
}

/// The basses that suit a kind of music, by the pack they are in and how they are played.
fn bassist(music: &str) -> &'static str {
    match music {
        "JAZZ" | "BLUES" | "FOLK" | "COUNTRY" => "double bass/bass/pizz|meatbass/bass/pizz|ergo/bass/pizz",
        "ROCK" | "METAL" | "PUNK" | "INDUSTRIAL" => "growlybass/bass/notes|bass/darkblack|electric bass yr/bass/pick|swagbass",
        "FUNK" => "swagbass|fashionbass|electric bass yr/bass/finger",
        "POP" | "REGGAE" => "fashionbass|pastabass|big little|bass/babyblue|electric bass yr/bass/finger",
        "DARKWAVE" => "bass/darkblack|electric bass yr/bass/pick",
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
    let bass: &[i32] = match r.name {
        "JAZZ" | "BLUES" | "FOLK" | "COUNTRY" => &[32],
        "ROCK" | "METAL" | "PUNK" | "INDUSTRIAL" => &[34, 33],
        "FUNK" => &[33, 36],
        "POP" | "REGGAE" | "DARKWAVE" => &[33],
        _ => &[38, 39],
    };
    let one = |v: Voice| -> &[i32] {
        match v {
            Voice::Drive => &[29, 30],
            Voice::Pluck => match r.name {
                "FOLK" | "COUNTRY" => &[25, 24, 105],
                "HOUSE" | "DRUM AND BASS" => &[11, 80],
                _ => &[27, 28],
            },
            Voice::Strum => &[25],
            Voice::Keys => {
                if matches!(r.name, "POP" | "HOUSE") {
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
    let solo: &[i32] = match r.name {
        "JAZZ" => &[66, 56, 11, 26],
        "BLUES" => &[29, 22, 26],
        "FOLK" => &[73, 40, 25],
        "REGGAE" | "FUNK" => &[56, 66, 16],
        "COUNTRY" => &[25, 40, 22],
        _ => &[],
    };
    let mut pick = |from: &[i32]| from[l.next(from.len())];
    [pick(bass), pick(one(chords)), pick(if solo.is_empty() || lead != r.lead { one(lead) } else { solo })]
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
        22 | 56..=79 => Hand::Wind,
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
        let mut take = |k: Kind, l: &mut Luck| {
            let like = if matches!(k, Kind::Strum(..)) {
                "_down"
            } else if weird > 2 {
                ""
            } else {
                mood.map(|m| m.drums).filter(|d| !d.is_empty()).unwrap_or(r.like)
            };
            let felt = mood.map_or(String::new(), |m| m.name.to_lowercase());
            let (s, c) = shelf.pick(k, like, near.as_deref().filter(|_| weird < 2 && !matches!(k, Kind::Strum(..))), &felt, l.next(1 << 20))?;
            near.get_or_insert_with(|| s.tags.clone());
            credits.extend(shelf::credit(&s.path));
            used.push(s.path.file_stem().unwrap_or_default().to_string_lossy().into_owned());
            Some(c)
        };
        let drums = [Kind::Kick, Kind::Snare, Kind::Hat, Kind::Open, Kind::Crash, Kind::Tom].map(|k| take(k, &mut l));
        let odd = (0..weird * 2).filter_map(|_| take(Kind::Odd, &mut l)).collect();
        let strums = if chords == Voice::Strum {
            turn.iter().map(|s| take(Kind::Strum((9 + s) % 12, chord(minor, *s, false)[1] == 3.0), &mut l)).collect()
        } else {
            vec![]
        };
        let mut who = cast(r, chords, lead, &mut l);
        if let Some((c, t)) = guests {
            who = [who[0], c.unwrap_or(who[1]), t];
        }
        let low = if weird > 2 { "" } else { mood.map_or(bassist(r.name), |m| m.bass) };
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
        let mut beside: [[Vec<(i32, Clip)>; 2]; 3] = Default::default();
        let mut k = 0;
        let real =
            [(low, true, 28..=54), (player(who[1]), false, 40 + heavy..=62 + heavy), (player(who[2]), false, 57..=88)].map(|(like, any, reach)| {
                let set = shelf.instrument(like, any, reach, l.next(1 << 20));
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
            });
        // It is big, so only where somebody has nothing else to play on.
        let font = if real.iter().any(Vec::is_empty) { font() } else { None };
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
        matches!(self.r.name, "BLUES" | "JAZZ" | "REGGAE")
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

    fn root(&self, bar: usize) -> f32 {
        let s = f32::from(self.turn[bar % 4]);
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
            let want = [0.19, 0.17, 0.065, 0.2, 0.18, 0.16, 0.11, 0.11][i];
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
        let (m, bars, long, bpm) = (turn.meter, kit::bars(i), turn.meter.quarters(), turn.bpm[0]);
        let mut t = Tape::of(bars as f32 * long, turn, 7 + i as u32);
        let round = turn.frame(bars as f32 * long).min(t.f.len());
        let font = self.font.as_ref().filter(|_| i > 3);
        // Which of the three plays this one.
        let own = i.checked_sub(4).map(|k| k.saturating_sub(1)).filter(|k| !self.real[*k].is_empty());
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
                    Self::low(&mut t, b + k as f32 / 2.0, 0.4, self.root(bar) + up, 0.36, if tap { 0.9 } else { 0.5 });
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
                real::play(f, self.who[who], &n, &mut t.f).is_some()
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
        t.f
    }

    /// Whether somebody with two sticks plays this kind of music.
    fn sticks(&self) -> bool {
        matches!(self.r.name, "ROCK" | "METAL" | "PUNK" | "BLUES" | "JAZZ" | "FOLK" | "COUNTRY" | "FUNK" | "POP" | "REGGAE")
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
            for (s, was) in m.fit(&self.snare, false) {
                self.hit(
                    t,
                    1,
                    b + self.at(m, s),
                    if was % 8 != 4 {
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
        if self.r.name == "JAZZ" {
            // Walking: the chord, then a step below or above where it goes.
            let c = chord(self.minor, self.turn[bar % 4], true);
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
        for (k, (s, _)) in on.iter().enumerate() {
            let to = on.get(k + 1).map_or(m.steps(), |o| o.0);
            let long = ((to - s) as f32 / 4.0).min(1.5) * 0.9;
            let up = match l.next(12) {
                0 => 7.0,
                1 => 12.0,
                _ => 0.0,
            };
            Self::low(
                t,
                b + self.at(m, *s),
                long,
                root + if *s == 0 { 0.0 } else { up },
                0.42,
                if self.r.chords == Voice::Drive { 0.9 } else { 0.6 },
            );
        }
    }

    fn chord_bar(&self, t: &mut Tape, bar: usize, b: f32, l: &mut Luck) {
        let (v, m) = (self.chords, t.turn.meter);
        let root = self.root(bar) + if v == Voice::Drive { 12.0 } else { 24.0 };
        let heavy = v == Voice::Drive;
        let notes: Vec<f32> =
            if heavy { vec![0.0, 7.0, 12.0] } else { chord(self.minor, self.turn[bar % 4], matches!(self.r.name, "JAZZ" | "BLUES" | "FUNK")) };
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
        };
        for (k, long) in when {
            for (n, up) in notes.iter().enumerate() {
                // A hand crosses the strings one after another.
                let late = if v == Voice::Strum && t.notes.is_none() { n as f32 * 0.02 } else { 0.0 };
                Self::play(t, v, b + k + late, long, root + up, 0.16, (n as f32 - 1.0) * 0.35);
            }
        }
    }

    /// Four bars that say something, say it again, and answer.
    fn tune(&self, t: &mut Tape, l: &mut Luck) {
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
        for bar in 0..4 {
            let c = chord(self.minor, self.turn[bar], false);
            for (k, (at, long, step)) in idea.iter().enumerate() {
                let step = step + if bar == 3 { -(k as i32 % 3) } else { 0 };
                let mut n = scale[(step.rem_euclid(5)) as usize] + 12.0 * (step.div_euclid(5)) as f32;
                // What starts a bar belongs to its chord.
                if *at % if m.threes() { 6 } else { 8 } == 0 {
                    let tones = (-1..4).flat_map(|o| c.iter().map(move |x| x + f32::from(self.turn[bar]) + 12.0 * o as f32));
                    n = tones.min_by(|a, b| (a - n).abs().total_cmp(&(b - n).abs())).unwrap_or(n);
                }
                Self::play(t, self.lead, bar as f32 * m.quarters() + self.at(m, *at), *long as f32 / 4.0 * 0.92, 57.0 + n, 0.3, 0.0);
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
        let none = Shelf::default();
        // Fast, so there is less of it to make.
        let bpm = 200.0;
        for (k, r) in RECIPES.iter().enumerate() {
            assert!(r.bpm.0 <= r.bpm.1 && r.bpm.1 <= r.bpm.2 && !r.turns.is_empty(), "{}", r.name);
            let band = Band::new(r, weird, None, 40 + k as u32, &none, || None, "").paced(bpm);
            assert!(!band.kick.is_empty() && !band.hat.is_empty(), "{} has no beat", r.name);
            for (i, (name, _, beats)) in KIT.iter().enumerate() {
                let c = band.make(i, bpm);
                assert_eq!(c.frames.len(), frames(*beats as f32, bpm));
                let top = c.peaks(1)[0];
                assert!((0.1..0.98).contains(&top) && c.frames.iter().all(|f| f[0].is_finite()), "{} {name} peaks at {top}", r.name);
            }
        }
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
