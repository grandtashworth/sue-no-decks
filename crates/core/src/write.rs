//! Songs written without the internet: the shapes and the chords that most songs have, a band that fits the
//! words somebody pressed, and more and more surprises towards the wild end. And the same thing written by
//! Claude, read from its answer.

use crate::band::Luck;
use crate::jam::{BANDS, FAMILIES, Jam, KEYS, MUSIC, Own, Piece, Role, WHO, who};
use crate::{Fault, words};
use serde::Deserialize;

/// What somebody asked for.
#[derive(Clone, Debug, Default)]
pub struct Want {
    /// Every word about the sound, those that were pressed and those that were typed.
    pub style: String,
    /// The words of the song, for its parts.
    pub script: String,
    pub title: String,
    /// What somebody thought of, one thing at a time, for Claude to write from.
    pub ideas: Vec<String>,
    pub avoid: Vec<String>,
    /// 0 is what most songs do, 10 is what none does.
    pub wild: u8,
    pub seed: u32,
    /// Where the singer comes from, and who sings: see `voices`.
    pub from: Option<&'static crate::voices::Origin>,
    pub singer: u8,
}

/// How far each chord is above the key, and which kind it is.
type Turn = &'static [(u8, &'static str)];

/// Turns that hundreds of songs share, the most common ones first.
const MAJOR: [Turn; 8] = [
    &[(0, "maj"), (7, "maj"), (9, "min"), (5, "maj")],
    &[(9, "min"), (5, "maj"), (0, "maj"), (7, "maj")],
    &[(0, "maj"), (9, "min"), (5, "maj"), (7, "maj")],
    &[(0, "maj"), (5, "maj"), (9, "min"), (7, "maj")],
    &[(5, "maj"), (0, "maj"), (7, "maj"), (9, "min")],
    &[(0, "maj"), (5, "maj"), (0, "maj"), (7, "maj")],
    &[(2, "m7"), (7, "7"), (0, "maj7"), (9, "m7")],
    &[(0, "maj"), (4, "min"), (5, "maj"), (7, "maj")],
];
const MINOR: [Turn; 7] = [
    &[(0, "min"), (8, "maj"), (3, "maj"), (10, "maj")],
    &[(0, "min"), (10, "maj"), (8, "maj"), (10, "maj")],
    &[(0, "min"), (5, "min"), (8, "maj"), (7, "7")],
    &[(0, "min"), (5, "min"), (0, "min"), (7, "min")],
    &[(0, "min"), (10, "maj"), (8, "maj"), (7, "7")],
    &[(8, "maj"), (10, "maj"), (0, "min"), (0, "min")],
    &[(0, "min"), (3, "maj"), (10, "maj"), (5, "min")],
];
/// Turns that make people look up.
const ODD: [Turn; 8] = [
    &[(0, "maj"), (4, "7"), (5, "maj"), (5, "min")],
    &[(0, "maj"), (10, "maj"), (5, "maj"), (0, "maj")],
    &[(0, "maj"), (8, "maj"), (10, "maj"), (0, "maj")],
    &[(0, "min"), (1, "maj"), (7, "7"), (0, "min")],
    &[(0, "min"), (6, "hdim7"), (5, "min"), (1, "maj")],
    &[(0, "maj7"), (3, "maj7"), (8, "maj7"), (1, "maj7")],
    &[(0, "min"), (4, "min"), (8, "maj"), (11, "maj")],
    &[(0, "sus4"), (0, "maj"), (3, "maj"), (5, "7")],
];

/// Name, which tune, bars, and how much goes on.
type Shape = &'static [(&'static str, usize, usize, u8)];

const SHAPES: [Shape; 5] = [
    &[
        ("INTRO", 0, 4, 3),
        ("VERSE", 0, 8, 5),
        ("CHORUS", 1, 8, 8),
        ("VERSE", 0, 8, 6),
        ("CHORUS", 1, 8, 8),
        ("BRIDGE", 2, 8, 3),
        ("CHORUS", 1, 8, 9),
        ("CHORUS", 1, 8, 10),
    ],
    &[
        ("INTRO", 0, 4, 3),
        ("VERSE", 0, 8, 4),
        ("VERSE", 0, 8, 5),
        ("CHORUS", 1, 8, 8),
        ("VERSE", 0, 8, 6),
        ("CHORUS", 1, 8, 8),
        ("SOLO", 0, 8, 7),
        ("CHORUS", 1, 8, 10),
    ],
    &[
        ("INTRO", 1, 4, 3),
        ("VERSE", 0, 8, 5),
        ("PRE-CHORUS", 2, 4, 6),
        ("CHORUS", 1, 8, 8),
        ("VERSE", 0, 8, 5),
        ("PRE-CHORUS", 2, 4, 7),
        ("CHORUS", 1, 8, 9),
        ("BREAK", 2, 8, 2),
        ("CHORUS", 1, 8, 10),
    ],
    &[
        ("INTRO", 0, 4, 3),
        ("A", 0, 8, 5),
        ("A", 0, 8, 6),
        ("B", 1, 8, 7),
        ("A", 0, 8, 6),
        ("SOLO", 0, 8, 7),
        ("SOLO", 0, 8, 8),
        ("B", 1, 8, 5),
        ("A", 0, 8, 9),
    ],
    &[("INTRO", 0, 4, 2), ("VERSE", 0, 8, 4), ("CHORUS", 1, 8, 6), ("VERSE", 0, 8, 5), ("CHORUS", 1, 8, 7), ("VERSE", 0, 8, 3), ("CHORUS", 1, 8, 8)],
];

/// Shapes nobody expects.
const STRANGE: [Shape; 4] = [
    &[
        ("CHORUS", 1, 8, 9),
        ("VERSE", 0, 8, 2),
        ("BREAK", 2, 4, 1),
        ("CHORUS", 1, 8, 10),
        ("BRIDGE", 3, 8, 6),
        ("BRIDGE", 2, 8, 3),
        ("CHORUS", 1, 8, 10),
    ],
    &[("INTRO", 2, 8, 1), ("RISE", 0, 8, 4), ("RISE", 0, 8, 7), ("STORM", 1, 8, 10), ("STORM", 3, 8, 10), ("AFTER", 2, 8, 1), ("STORM", 1, 8, 10)],
    &[
        ("VERSE", 0, 6, 5),
        ("CHORUS", 1, 10, 9),
        ("VERSE", 2, 6, 3),
        ("SOLO", 3, 8, 8),
        ("CHORUS", 1, 10, 10),
        ("BREAK", 0, 2, 0),
        ("CHORUS", 1, 6, 10),
    ],
    &[("A", 0, 8, 3), ("B", 1, 8, 5), ("C", 2, 8, 7), ("D", 3, 8, 10), ("C", 2, 4, 6), ("B", 1, 4, 4), ("A", 0, 8, 2)],
];

/// Words people use, the music the band makes of them, and whose band to begin with.
const KINDS: &[(&str, &str, &str)] = &[
    ("blues", "BLUES", "BLUES BAND"),
    ("bossa", "BOSSA NOVA", "RIO"),
    ("latin", "LATIN", "HAVANA"),
    ("salsa", "LATIN", "HAVANA"),
    ("cuban", "LATIN", "HAVANA"),
    ("jazz", "JAZZ", "JAZZ CLUB"),
    ("swing", "JAZZ", "BIG BAND"),
    ("soul", "SOUL", "SOUL REVUE"),
    ("gospel", "SOUL", "SOUL REVUE"),
    ("funk", "FUNK", "SOUL REVUE"),
    ("afrobeat", "AFROBEAT", "SOUL REVUE"),
    ("new orleans", "NEW ORLEANS", "SOUL REVUE"),
    ("hip hop", "HIP HOP", "HIP HOP CREW"),
    ("rap", "HIP HOP", "HIP HOP CREW"),
    ("trip hop", "HIP HOP", "HIP HOP CREW"),
    ("classical", "SONGWRITER", "ORCHESTRA"),
    ("orchestra", "SONGWRITER", "ORCHESTRA"),
    ("cinematic", "SONGWRITER", "ORCHESTRA"),
    ("ambient", "QUIET", "INNER PEACE"),
    ("meditat", "QUIET", "INNER PEACE"),
    ("healing", "QUIET", "INNER PEACE"),
    ("peace", "QUIET", "INNER PEACE"),
    ("folk", "SONGWRITER", "PORCH"),
    ("country", "SONGWRITER", "PORCH"),
    ("bluegrass", "SONGWRITER", "PORCH"),
    ("pop", "SONGWRITER", ""),
    ("rock", "ROCK", "ROCK BAND"),
    ("metal", "ROCK", "ROCK BAND"),
    ("punk", "ROCK", "ROCK BAND"),
];

/// Music that is made of machines or of loops, which nobody in the band has: the kinds BUILD A SONG knows,
/// and what stands in where it has none. None when it is for people to play, or nothing was said.
pub fn machines(style: &str) -> Option<&'static str> {
    const PEOPLE: [&str; 8] = ["ROCK", "POP", "PUNK", "FUNK", "COUNTRY", "FOLK", "JAZZ", "BLUES"];
    const NEAR: [(&str, &str); 4] = [("dubstep", "DRUM AND BASS"), ("electronic", "HOUSE"), ("edm", "HOUSE"), ("rap", "HIP HOP")];
    let text = format!(" {} ", style.to_lowercase().replace([',', '\n'], " "));
    let known =
        crate::recipe::RECIPES.iter().filter(|r| !PEOPLE.contains(&r.name) && !r.name.contains("BLUES")).map(|r| (r.name.to_lowercase(), r.name));
    let all = known.chain(NEAR.iter().map(|n| (n.0.to_string(), n.1)));
    let first = |name: &str| text.find(&format!(" {name} "));
    // What was said first counts most, and "trip hop" is more than "hop".
    let (at, _, name) = all.filter_map(|(n, r)| first(&n).map(|at| (at, std::cmp::Reverse(n.len()), r))).min_by_key(|x| (x.0, x.1))?;
    let people = KINDS.iter().filter(|k| !matches!(k.1, "HIP HOP") && k.0 != "metal").filter_map(|k| first(k.0)).min();
    people.is_none_or(|p| p > at).then_some(name)
}

/// What people call an instrument, and who has it. Synths are nobody's: somebody near them plays instead.
const CALLED: &[(&str, &[&str])] = &[
    ("acoustic guitar", &["STEEL GUITAR"]),
    ("slide guitar", &["SLIDE GUITAR"]),
    ("bass guitar", &["ELECTRIC BASS"]),
    ("electric guitar", &["CLEAN ELECTRIC"]),
    ("distorted guitar", &["DISTORTED GUITAR"]),
    ("sub bass", &["ELECTRIC BASS"]),
    ("808", &["ELECTRIC BASS"]),
    ("double bass", &["UPRIGHT BASS"]),
    ("drum", &["DRUM KIT"]),
    ("percussion", &["CONGAS", "SHAKER"]),
    ("piano", &["GRAND PIANO"]),
    ("electric piano", &["RHODES"]),
    ("organ", &["SMALL ORGAN"]),
    ("synth", &["RHODES"]),
    ("pads", &["STRING SECTION"]),
    ("strings", &["STRING SECTION"]),
    ("brass", &["TRUMPET", "TROMBONE"]),
    ("horns", &["TRUMPET", "TENOR SAX"]),
    ("saxophone", &["TENOR SAX"]),
    ("sax", &["TENOR SAX"]),
    ("choir", &["CHOIR, AH"]),
    ("harmonies", &["CHOIR, OOH"]),
    ("vocoder", &["CHOIR, OOH"]),
    ("guitar", &["CLEAN ELECTRIC"]),
];

/// Whoever is named in this text, every name only once. The longest names are looked for first, so a bass
/// clarinet isn't a clarinet as well.
pub fn named(text: &str) -> Vec<&'static str> {
    let mut text = format!(" {} ", text.to_lowercase().replace([',', '\n', '-'], " "));
    let mut all: Vec<(String, Vec<&'static str>)> = WHO.iter().map(|w| (w.name.to_lowercase().replace(',', ""), vec![w.name])).collect();
    all.extend(CALLED.iter().map(|c| (c.0.to_string(), c.1.to_vec())));
    all.sort_by_key(|a| std::cmp::Reverse(a.0.len()));
    let mut out: Vec<(usize, &'static str)> = vec![];
    for (name, whose) in all {
        if let Some(at) = text.find(&format!(" {name}")) {
            text.replace_range(at + 1..at + 1 + name.len(), &"_".repeat(name.len()));
            out.extend(whose.iter().filter(|w| !out.iter().any(|o| o.1 == **w)).map(|w| (at, *w)).collect::<Vec<_>>());
        }
    }
    out.sort_by_key(|o| o.0);
    out.into_iter().map(|o| o.1).collect()
}

fn says(text: &str, any: &[&str]) -> bool {
    any.iter().any(|w| text.contains(w))
}

/// "104 bpm", if somebody said it.
pub fn speed(text: &str) -> Option<f32> {
    let at = text.find("bpm")?;
    let digits: String = text[..at].trim_end().chars().rev().take_while(char::is_ascii_digit).collect();
    digits.chars().rev().collect::<String>().parse().ok().filter(|b| (40.0..=240.0).contains(b))
}

/// Eight bars and a bit of every turn that is asked for.
fn tune(turn: Turn, key: u8, bars: usize) -> Own {
    let chords = (0..bars).map(|b| (b as f32 * 4.0, (key + turn[b % turn.len()].0) % 12, turn[b % turn.len()].1.to_string())).collect();
    Own { bars, chords, melody: vec![] }
}

/// The parts somebody wrote words for, as parts of a song.
fn form_of(script: &str) -> Vec<Piece> {
    let mut out: Vec<Piece> = vec![];
    for p in words::parts(script) {
        let n = p.name.to_uppercase();
        let (tune, bars, energy) = match n.as_str() {
            n if n.contains("PRE") => (2, 4, 6),
            n if says(n, &["CHORUS", "HOOK", "DROP"]) => (1, 8, 8),
            n if says(n, &["BRIDGE", "BREAK", "INTERLUDE"]) => (2, 8, 3),
            n if n.contains("INTRO") => (0, 4, 3),
            n if n.contains("OUTRO") => (0, 4, 2),
            n if n.contains("BUILD") => (2, 4, 7),
            n if n.contains("SOLO") => (0, 8, 8),
            _ => (0, 8, 5),
        };
        out.push(Piece { name: n, tune, bars, energy, lift: 0 });
    }
    out.truncate(16);
    out
}

/// A song for these words. The same seed is the same song.
pub fn song(w: &Want) -> Jam {
    let mut l = Luck::new(w.seed);
    let text = w.style.to_lowercase();
    let wild = usize::from(w.wild.min(10));
    let chance = |l: &mut Luck, of: usize| l.next(100) < of;
    let asked = named(&text);
    let kind = KINDS.iter().filter_map(|k| text.find(k.0).map(|at| (at, std::cmp::Reverse(k.0.len()), k))).min_by_key(|k| (k.0, k.1)).map(|k| k.2);
    let mut j = Jam { seed: w.seed, title: w.title.trim().to_string(), ..Jam::default() };
    // Nothing was said about the music: then anything, but nothing far from home while it is calm.
    let (music, band) = match kind {
        Some(k) => (k.1, k.2),
        None if says(&text, &["calm", "gentle", "dreamy", "quiet", "sleep", "relax"]) => ("QUIET", "INNER PEACE"),
        None => {
            let b = BANDS[l.next(if wild < 4 { 6 } else { BANDS.len() })];
            (b.1, b.0)
        }
    };
    j.band.clear();
    j.music = music.into();
    let mut people: Vec<&str> = asked.clone();
    let ready: &[&str] =
        BANDS.iter().find(|b| b.0 == band).map_or(&["DRUM KIT", "ELECTRIC BASS", "STEEL GUITAR", "GRAND PIANO", "CLEAN ELECTRIC"], |b| b.2);
    if asked.is_empty() {
        people = ready.to_vec();
        // Hardly anybody is needed to be calm.
        if wild < 2 && people.len() > 7 {
            people.truncate(7);
        }
    }
    // Every job is done by somebody.
    let quiet = music == "QUIET" || says(&text, &["no drums", "without drums"]) || w.avoid.iter().any(|a| a.to_lowercase().contains("drum"));
    for (role, of) in [(Role::Beat, "DRUM KIT"), (Role::Low, "UPRIGHT BASS"), (Role::Chords, "GRAND PIANO"), (Role::Tune, "VIOLIN")] {
        let does = |n: &&str| who(n).is_some_and(|x| x.role == role);
        if role == Role::Beat && quiet {
            people.retain(|n| asked.contains(n) || !does(n) || *n != "DRUM KIT");
        } else if !people.iter().any(does) {
            people.push(ready.iter().copied().find(|n| does(n)).unwrap_or(of));
        }
    }
    // Then people nobody would have asked.
    for _ in 0..wild.saturating_sub(3) / 2 + usize::from(wild > 8) {
        people.push(WHO[l.next(WHO.len())].name);
    }
    let not = |n: &str| w.avoid.iter().any(|a| named(a).contains(&n));
    people.iter().filter(|n| !not(n)).filter_map(|n| who(n)).for_each(|x| j.join(x));

    let kind = crate::jam::music(music);
    let (slow, fast) = kind.pace();
    let mut bpm = slow + (fast - slow) * (0.2 + 0.6 * l.next(100) as f32 / 100.0);
    if says(&text, &["slow", "calm", "gentle"]) {
        bpm = slow;
    } else if says(&text, &["fast", "upbeat", "energetic"]) {
        bpm = fast;
    }
    if wild > 6 && chance(&mut l, 50) {
        bpm *= [0.75, 0.85, 1.2, 1.3][l.next(4)];
    }
    j.bpm = Some(speed(&text).unwrap_or(bpm).round());
    // Keys people sing and play in.
    let key = if wild < 5 { [0, 2, 4, 5, 7, 9][l.next(6)] } else { l.next(12) as u8 };
    (j.key, j.written) = (Some(key), key);

    let parts = form_of(&w.script);
    if music == "BLUES" && parts.len() < 2 && wild < 5 {
        // It has had its own shape for a hundred years, and people played it here from beginning to end.
        (j.rounds, j.key) = (5, None);
        if j.title.is_empty() {
            j.title = title(&mut l);
        }
        return j;
    }
    let minor = says(&text, &["minor", "dark", "melanchol", "sad", "gloom", "darkwave", "aggressive", "metal", "haunt", "lonely", "angry"])
        || chance(&mut l, 25);
    let common: &[Turn] = if minor { &MINOR } else { &MAJOR };
    let reach = (4 + wild).min(common.len());
    let mut had: Vec<Turn> = vec![];
    for t in 0..4 {
        // The verse is always something one knows, unless it is really wild.
        let odd = wild > 3 && chance(&mut l, (wild - 3) * if t == 0 { 6 } else { 12 });
        let pool = if odd { &ODD[..] } else { &common[..reach] };
        let fresh: Vec<Turn> = pool.iter().copied().filter(|p| !had.contains(p)).collect();
        had.push(fresh[l.next(fresh.len())]);
    }
    j.own = had.iter().map(|t| tune(t, key, 12)).collect();
    // The home of the piece has to be in its first tune, or nobody knows where it ends.
    if !j.own[0].chords.iter().any(|c| c.1 == key) {
        j.own[0].chords[0] = (0.0, key, if minor { "min" } else { "maj" }.into());
    }
    j.form = if parts.len() > 1 {
        parts
    } else {
        let strange = wild > 5 && chance(&mut l, (wild - 4) * 16);
        let shape: Shape = if strange { STRANGE[l.next(STRANGE.len())] } else { SHAPES[l.next(if wild < 2 { 2 } else { SHAPES.len() })] };
        shape.iter().map(|s| Piece { name: s.0.into(), tune: s.1, bars: s.2, energy: s.3, lift: 0 }).collect()
    };
    let n = j.form.len();
    for (i, p) in j.form.iter_mut().enumerate() {
        // Calm goes up and down less.
        let e = 5.0 + (f32::from(p.energy) - 5.0) * (0.7 + 0.04 * wild as f32) - if wild < 2 { 1.0 } else { 0.0 };
        p.energy = e.round().clamp(0.0, 10.0) as u8;
        if i + 1 == n && wild > 2 && chance(&mut l, 20 + wild * 5) {
            p.lift = [2, 1, 2, 3][l.next(4)];
        } else if i > 1 && wild > 7 && chance(&mut l, 30) {
            p.lift = [-2, 3, 5, -4][l.next(4)];
        }
    }
    if j.title.is_empty() {
        j.title = title(&mut l);
    }
    j
}

fn title(l: &mut Luck) -> String {
    const A: [&str; 20] = [
        "Slow", "Paper", "Midnight", "Borrowed", "Silver", "Open", "Second", "Quiet", "Salt", "Broken", "Golden", "Distant", "Winter", "Honest",
        "Velvet", "Last", "Northern", "Crooked", "Early", "Hollow",
    ];
    const B: [&str; 20] = [
        "Harbour", "Window", "Train", "Light", "River", "Letter", "Summer", "Stairs", "Moon", "Road", "Garden", "Engine", "Kitchen", "Weather",
        "Signal", "Bridge", "Morning", "Avenue", "Lantern", "Tide",
    ];
    format!("{} {}", A[l.next(A.len())], B[l.next(B.len())])
}

// ---- Claude's songs ----------------------------------------------------------------

/// What Claude is asked for. It writes a song as the band reads one, and nothing else.
pub fn ask(w: &Want, words_too: bool) -> String {
    let people: Vec<String> = (0..FAMILIES.len())
        .map(|f| format!("{}: {}", FAMILIES[f], WHO.iter().filter(|x| x.family == f).map(|x| x.name).collect::<Vec<_>>().join("; ")))
        .collect();
    let music: Vec<&str> = MUSIC.iter().map(|m| m.name).collect();
    let words = if words_too {
        "\"words\": the lyrics, with a line such as [Verse 1] or [Chorus] before each part, the same parts as in form."
    } else {
        "No \"words\"."
    };
    let mut out = format!(
        "Compose an original song for a band of recorded instruments. Answer with one JSON object and nothing else.\n\n\
         Fields:\n\
         \"title\": short.\n\
         \"music\": one of {}. It decides how the drummer plays.\n\
         \"bpm\": number. \"key\": one of {}.\n\
         \"band\": 3 to 14 of {{\"who\": NAME, \"role\": \"beat\"|\"low\"|\"chords\"|\"tune\"|\"long\"}}. Names exactly as listed below; the same one may come twice. Those with \"tune\" take turns at the melody.\n\
         \"tunes\": 2 to 4 of {{\"bars\": 4 to 16, \"chords\": one string for each bar, such as \"Am\" or \"F G\" for two in a bar (kinds: major, m, 7, m7, maj7, sus4, m7b5), \"melody\": list of [beat, length, midi pitch, loudness 0 to 1]}}. Beats count from 0 at the start of the tune, 4 in a bar. Write the melody around midi 60 to 84, singable, with rests to breathe, a motif that comes back, and syncopation where it suits. Fill the whole tune.\n\
         \"form\": the parts in order, 6 to 12 of {{\"name\": \"INTRO\", \"tune\": index into tunes, \"bars\": number, \"energy\": 0 to 10, \"lift\": half notes higher, usually 0}}. Two to four minutes in all. Let the energy rise and fall.\n\
         {words}\n\nInstruments:\n{}\n\n",
        music.join(", "),
        KEYS.join(", "),
        people.join("\n")
    );
    out += &format!("What it should be: {}\n", if w.style.trim().is_empty() { "you choose" } else { w.style.trim() });
    out += &format!("How wild, from 0 (calm, what most songs do) to 10 (nobody has heard anything like it): {}\n", w.wild.min(10));
    out += &stack(w);
    if !w.title.trim().is_empty() {
        out += &format!("Its title: {}\n", w.title.trim());
    }
    if !w.avoid.is_empty() {
        out += &format!("Leave out: {}\n", w.avoid.join(", "));
    }
    if words::has_words(&w.script) || words::mark(w.script.lines().next().unwrap_or("")).is_some() {
        out += &format!("These are its words. Make the parts fit them, and leave them as they are:\n{}\n", w.script.trim());
    }
    out
}

/// The ideas as Claude is told them.
fn stack(w: &Want) -> String {
    let all: Vec<String> = w.ideas.iter().map(|i| i.trim()).filter(|i| !i.is_empty()).map(|i| format!("- {i}\n")).collect();
    if all.is_empty() {
        return String::new();
    }
    format!(
        "Ideas from the person whose song it is, in the order they came. Write from all of them. Lines that already sound like a lyric are theirs: use those as they are, or nearly. Add nothing about their life that isn't here.\n{}",
        all.concat()
    )
}

/// Only the words, from what somebody delivered.
pub fn ask_words(w: &Want) -> String {
    let mut out = "Write the words of an original song. Answer with one JSON object and nothing else: {\"title\": short, \"words\": the lyrics}.\n\
        Put a line such as [Verse 1], [Chorus] or [Bridge] before each part, and nothing else in square brackets. Short lines that are easy to sing or rap, plain words, pictures instead of explanations, rhymes that aren't forced, and a chorus that comes back the same.\n\n"
        .to_string();
    if let Some(o) = w.from {
        out += &crate::voices::for_words(o);
    }
    out += &stack(w);
    if !w.style.trim().is_empty() {
        out += &format!("The music: {}\n", w.style.trim());
    }
    if !w.title.trim().is_empty() {
        out += &format!("Its title: {}\n", w.title.trim());
    }
    let parts: Vec<String> = words::parts(&w.script).into_iter().map(|p| p.name).filter(|n| !n.is_empty()).collect();
    if !parts.is_empty() {
        out += &format!("Its parts, in this order: {}\n", parts.join(", "));
    }
    out
}

/// The title and the words in Claude's answer.
pub fn read_words(text: &str) -> Result<(String, String), Fault> {
    #[derive(Deserialize)]
    struct Said {
        #[serde(default)]
        title: String,
        words: String,
    }
    let bad = || Fault::deck("Claude's answer had no words in it. Press it once more");
    let (from, to) = text.find('{').zip(text.rfind('}')).filter(|x| x.0 < x.1).ok_or_else(bad)?;
    let s: Said = serde_json::from_str(&text[from..=to]).map_err(|_| bad())?;
    if !words::has_words(&s.words) {
        return Err(bad());
    }
    Ok((s.title.trim().chars().take(60).collect(), format!("{}\n", s.words.trim())))
}

#[derive(Deserialize)]
struct Answer {
    title: String,
    music: String,
    bpm: f32,
    key: String,
    band: Vec<Comes>,
    tunes: Vec<Written>,
    form: Vec<Piece>,
    #[serde(default)]
    words: String,
}

#[derive(Deserialize)]
struct Comes {
    who: String,
    role: Option<Role>,
}

#[derive(Deserialize)]
struct Written {
    bars: usize,
    chords: Vec<String>,
    #[serde(default)]
    melody: Vec<(f32, f32, f32, f32)>,
}

/// "F#m7" as its root and one of the kinds the band knows.
pub fn chord(text: &str) -> Option<(u8, String)> {
    let mut c = text.trim().chars();
    let root = [9, 11, 0, 2, 4, 5, 7].get((c.next()? as usize).checked_sub('A' as usize)?)?;
    let rest = c.as_str();
    let (by, rest) = match rest.chars().next() {
        Some('#' | '♯') => (1, &rest[rest.chars().next()?.len_utf8()..]),
        Some('b' | '♭') => (11, &rest[rest.chars().next()?.len_utf8()..]),
        _ => (0, rest),
    };
    let rest = rest.split('/').next().unwrap_or("");
    let kind = match rest {
        r if says(r, &["b5", "dim", "°", "ø"]) => "hdim7",
        r if says(r, &["maj7", "M7", "maj9"]) => "maj7",
        r if r.starts_with("maj") => "maj",
        r if r.starts_with('m') || r.starts_with('-') => {
            if says(r, &["7", "9", "11"]) {
                "m7"
            } else {
                "min"
            }
        }
        r if r.contains("sus") => "sus4",
        r if says(r, &["7", "9", "13"]) => "7",
        _ => "maj",
    };
    Some(((root + by) % 12, kind.into()))
}

/// The song in Claude's answer, and its words if it wrote any.
pub fn read(text: &str, seed: u32) -> Result<(Jam, String), Fault> {
    let bad = |why: String| Fault::deck(format!("Claude wrote something the band can't read ({why}). Press it once more"));
    let (from, to) = text.find('{').zip(text.rfind('}')).filter(|x| x.0 < x.1).ok_or_else(|| bad("no song in it".into()))?;
    let a: Answer = serde_json::from_str(&text[from..=to]).map_err(|e| bad(e.to_string()))?;
    let (key, _) = chord(&a.key.replace(" FLAT", "b")).ok_or_else(|| bad(format!("the key {}", a.key)))?;
    let mut j = Jam { seed, title: a.title.trim().chars().take(60).collect(), key: Some(key), written: key, ..Jam::default() };
    j.bpm = Some(a.bpm.clamp(40.0, 240.0));
    j.music = MUSIC.iter().find(|m| m.name.eq_ignore_ascii_case(&a.music)).map_or("SONGWRITER", |m| m.name).into();
    j.band.clear();
    for c in a.band.iter().take(40) {
        let Some(w) = who(&c.who).or_else(|| named(&c.who).first().and_then(|n| who(n))) else { continue };
        j.join(w);
        // Drums can only be drums, and nobody else can.
        if let (Some(r), Some(m)) = (c.role, j.band.last_mut())
            && w.family != 0
            && r != Role::Beat
        {
            m.role = r;
        }
    }
    if j.band.is_empty() {
        return Err(bad("nobody plays".into()));
    }
    for t in a.tunes.iter().take(8) {
        let bars = t.bars.clamp(1, 32);
        let mut o = Own { bars, ..Own::default() };
        for b in 0..bars {
            let Some(text) = t.chords.get(b % t.chords.len().max(1)) else { return Err(bad("a tune without chords".into())) };
            let all: Vec<_> = text.split([' ', '|']).filter_map(chord).collect();
            let n = all.len().max(1) as f32;
            o.chords.extend(all.into_iter().take(4).enumerate().map(|(i, c)| ((b as f32 + i as f32 / n) * 4.0, c.0, c.1)));
        }
        let long = bars as f32 * 4.0;
        o.melody = (t.melody.iter())
            .filter(|n| n.0 >= 0.0 && n.0 < long && n.1 > 0.0 && n.1.is_finite() && (24.0..=108.0).contains(&n.2))
            .map(|n| (n.0, n.1.min(16.0), n.2.round() as u8, n.3.clamp(0.15, 1.0)))
            .collect();
        o.melody.sort_by(|a, b| a.0.total_cmp(&b.0));
        if o.chords.first().is_none_or(|c| c.0 > 0.0) {
            return Err(bad("chords it doesn't know".into()));
        }
        j.own.push(o);
    }
    j.form = a.form.into_iter().take(24).filter(|p| p.bars > 0).map(|p| Piece { lift: p.lift.clamp(-12, 12), ..p }).collect();
    if j.own.is_empty() || j.form.is_empty() {
        return Err(bad("it has no parts".into()));
    }
    Ok((j, a.words.trim().to_string()))
}

/// Who plays, in a few words: what somebody sees before and after a song is made.
pub fn cast(j: &Jam) -> String {
    j.names().join(", ").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn want(style: &str, wild: u8, seed: u32) -> Want {
        Want { style: style.into(), wild, seed, ..Want::default() }
    }

    #[test]
    fn who_is_named_comes_and_every_job_is_done() {
        assert_eq!(named("mournful cello, bass clarinet and three trumpets"), ["CELLO", "BASS CLARINET", "TRUMPET"]);
        assert_eq!(named("electric guitar, slide guitar"), ["CLEAN ELECTRIC", "SLIDE GUITAR"]);
        for seed in 0..200 {
            let j = song(&want(
                ["slow blues", "jazz, piano, flute", "pop", "", "ambient, harp", "dark rock 97 bpm"][seed as usize % 6],
                (seed % 11) as u8,
                seed,
            ));
            for r in [Role::Low, Role::Chords, Role::Tune] {
                assert!(j.band.iter().any(|m| m.role == r), "nobody has {r:?} in {}", cast(&j));
            }
            assert!(!j.title.is_empty() && (j.own.is_empty() || j.form.iter().all(|p| p.tune < j.own.len() && p.bars <= j.own[p.tune].bars)));
            assert_eq!(
                j,
                song(&want(
                    ["slow blues", "jazz, piano, flute", "pop", "", "ambient, harp", "dark rock 97 bpm"][seed as usize % 6],
                    (seed % 11) as u8,
                    seed
                ))
            );
        }
        let j = song(&want("dark rock 97 bpm", 0, 4));
        assert_eq!((j.bpm, j.music.as_str()), (Some(97.0), "ROCK"));
        let mut w = want("folk", 3, 9);
        w.avoid = vec!["banjo".into()];
        assert!(!song(&w).band.iter().any(|m| m.who == "BANJO"));
    }

    #[test]
    fn machines_are_for_music_of_machines() {
        for (style, kind) in [
            ("techno, dark", Some("TECHNO")),
            ("trip hop", Some("TRIP HOP")),
            ("dark gangsta rap", Some("GANGSTA RAP")),
            ("dubstep", Some("DRUM AND BASS")),
        ] {
            assert_eq!(machines(style), kind, "{style}");
        }
        for style in ["", "delta blues", "jazz with a techno beat", "folk rock", "trapped in a garage", "violin"] {
            assert_eq!(machines(style), None, "{style}");
        }
    }

    #[test]
    fn words_are_written_from_every_idea() {
        let w = Want {
            ideas: vec!["the last bus".into(), " ".into(), "my father's hands".into()],
            script: "[Verse 1]\n\n[Chorus]\n".into(),
            ..Want::default()
        };
        for text in [ask_words(&w), ask(&w, true)] {
            assert!(text.contains("- the last bus\n- my father's hands\n"), "{text}");
        }
        assert!(ask_words(&w).contains("in this order: Verse 1, Chorus"));
        assert_eq!(read_words("{\"title\":\"Bus\",\"words\":\"[Verse 1]\\nhey\"}").unwrap(), ("Bus".into(), "[Verse 1]\nhey\n".into()));
        assert!(read_words("{\"title\":\"Bus\",\"words\":\"[Verse 1]\"}").is_err());
    }

    #[test]
    fn calm_is_what_one_knows_and_wild_is_not() {
        let odd = |wild| {
            (0..60)
                .filter(|s| song(&want("pop", wild, *s)).own.iter().any(|o| ODD.iter().any(|t| tune(t, o.chords[0].1, 12).chords == o.chords)))
                .count()
        };
        assert_eq!(odd(0), 0);
        let many = |wild| (0..60).map(|s| song(&want("pop", wild, s)).band.len()).sum::<usize>();
        assert!(many(10) > many(0) + 100);
    }

    #[test]
    fn the_parts_somebody_wrote_are_the_parts_of_the_song() {
        let mut w = want("folk", 2, 1);
        w.script = "[Verse 1]\nla\n\n[Chorus]\nlo\n\n[Verse 2]\nli\n\n[Chorus]\nlo\n".into();
        let j = song(&w);
        assert_eq!(j.form.iter().map(|p| p.tune).collect::<Vec<_>>(), [0, 1, 0, 1]);
    }

    #[test]
    fn claude_is_read_also_when_it_talks_around_it() {
        let text = r##"Here: {"title":"Low Tide","music":"jazz","bpm":92,"key":"E FLAT","band":[{"who":"grand piano","role":"chords"},{"who":"Upright Bass","role":"low"},{"who":"kazoo"},{"who":"FLUTE","role":"tune"},{"who":"DRUM KIT","role":"tune"}],
            "tunes":[{"bars":4,"chords":["Ebmaj7","Cm7 F7","Fm7","Bb7/D"],"melody":[[2,1,70,0.7],[0,1.5,67,2]]},{"bars":2,"chords":["Ab"]}],
            "form":[{"name":"Intro","tune":0,"bars":4,"energy":3},{"name":"Chorus","tune":1,"bars":2,"energy":9,"lift":2}],"words":"[Verse]\nhm"} Enjoy!"##;
        let (j, words) = read(text, 5).unwrap();
        assert_eq!((j.key, j.band.len(), j.band[3].role, words.as_str()), (Some(3), 4, Role::Beat, "[Verse]\nhm"));
        assert_eq!(
            j.own[0].chords.iter().map(|c| (c.0, c.1, c.2.as_str())).collect::<Vec<_>>(),
            [(0.0, 3, "maj7"), (4.0, 0, "m7"), (6.0, 5, "7"), (8.0, 5, "m7"), (12.0, 10, "7")]
        );
        assert_eq!(j.own[0].melody[0], (0.0, 1.5, 67, 1.0));
        assert!(read("I can't do that", 1).is_err());
        assert!(ask(&want("waltz", 7, 1), true).contains("BASS CLARINET"));
    }
}
