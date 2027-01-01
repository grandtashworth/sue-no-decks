//! From an idea to what Suno is told. Suno has no fixed list of words and no fixed list of
//! bracket marks: it reads plain language. So this is a vocabulary that works, not all there is.

use crate::board::{BANKS, SECTIONS};

pub struct Question {
    /// Its key along the top.
    pub name: &'static str,
    /// What a layer from here is called.
    pub layer: &'static str,
    pub ask: &'static str,
    pub about: &'static str,
    /// A word, and what it sounds like.
    pub what: &'static [(&'static str, &'static str)],
    /// Words that go in front of it.
    pub how: &'static [&'static str],
    pub tip: &'static str,
}

/// In the order they are asked. The first five make the sound.
pub const QUESTIONS: [Question; 6] = [
    Question {
        name: "MUSIC",
        layer: "MUSIC",
        ask: "What kind of music?",
        about: "This matters most. One is enough, and two or three make a mix.",
        what: &[
            ("rock", "guitars and a big beat"),
            ("pop", "catchy and polished"),
            ("hip hop", "beats to rap over"),
            ("country", "stories and twang"),
            ("folk", "simple and acoustic"),
            ("blues", "slow, sad, honest"),
            ("jazz", "loose and clever"),
            ("soul", "big warm feelings"),
            ("metal", "heavy and loud"),
            ("punk", "fast, rough, angry"),
            ("house", "steady dance beat"),
            ("techno", "hard machine dance"),
            ("drum and bass", "very fast drums"),
            ("dubstep", "huge wobbling bass"),
            ("synthwave", "80s neon night drive"),
            ("trip hop", "slow smoky beats"),
            ("ambient", "floating, no beat"),
            ("darkwave", "cold and gloomy"),
            ("industrial", "metal and machines"),
            ("classical", "an orchestra"),
        ],
        how: &["slow", "upbeat", "dark", "dreamy", "heavy", "acoustic", "old-school", "modern", "80s", "raw", "epic", "gentle"],
        tip: "People found: what you say first counts most, so this always goes first.",
    },
    Question {
        name: "FEELING",
        layer: "FEELING",
        ask: "How should it feel?",
        about: "Think of the moment you'd play it.",
        what: &[
            ("hopeful", "it will be all right"),
            ("melancholic", "sad but beautiful"),
            ("dark", "shadows and trouble"),
            ("aggressive", "in your face"),
            ("hypnotic", "goes round and round"),
            ("cinematic", "like a film"),
            ("lo-fi", "old tape, cosy"),
            ("distorted", "rough and broken up"),
            ("slow", "takes its time"),
            ("mid-tempo", "walking speed"),
            ("fast", "running speed"),
            ("minor key", "the sad-sounding notes"),
        ],
        how: &["slightly", "very", "quietly", "warmly", "playfully", "nervously"],
        tip: "You can type a speed as well, for example: 104 bpm. Few people do, and it works well.",
    },
    Question {
        name: "INSTRUMENTS",
        layer: "INSTRUMENT",
        ask: "What do you want to hear playing?",
        about: "Press as many as you like. Press one again to take it out. MORE INSTRUMENTS has the rest.",
        what: &[
            ("acoustic guitar", "campfire strumming"),
            ("electric guitar", "rock and riffs"),
            ("slide guitar", "crying, southern"),
            ("bass guitar", "deep, holds it up"),
            ("sub bass", "felt, not heard"),
            ("808", "booming bass"),
            ("live drums", "a real drummer"),
            ("drum machine", "tight and robotic"),
            ("percussion", "shakers and bongos"),
            ("piano", "clear and emotional"),
            ("organ", "church, or old soul"),
            ("analog synth", "warm retro buzz"),
            ("modular synth", "bleeps and wires"),
            ("pads", "soft cloud of sound"),
            ("strings", "a sweep of violins"),
            ("cello", "low and sad"),
            ("violin", "high, singing"),
            ("brass", "bold trumpets"),
            ("saxophone", "smoky, late night"),
            ("flute", "light and airy"),
            ("harmonica", "lonely, dusty road"),
            ("banjo", "bright plucking"),
            ("choir", "many voices, huge"),
            ("vocoder", "a singing robot"),
            ("electric piano", "soft, 70s soul"),
            ("Hammond organ", "whirling, gritty"),
            ("church organ", "huge, solemn"),
            ("harpsichord", "old, plucked keys"),
            ("clavinet", "funky, percussive"),
            ("celesta", "tiny music box"),
            ("accordion", "breathy, cosy cafe"),
            ("harp", "rippling, heavenly"),
            ("nylon guitar", "soft Spanish touch"),
            ("twelve-string guitar", "wide and shimmering"),
            ("pedal steel", "weeping, country"),
            ("mandolin", "quick, sparkling"),
            ("ukulele", "small and sunny"),
            ("upright bass", "woody, walking"),
            ("slap bass", "popping and funky"),
            ("fretless bass", "gliding, singing"),
            ("trumpet", "bold and bright"),
            ("trombone", "big and sliding"),
            ("French horn", "noble, far away"),
            ("tuba", "deep, oompah"),
            ("clarinet", "smooth, woody"),
            ("bass clarinet", "dark and velvety"),
            ("oboe", "thin, longing"),
            ("bassoon", "deep, a bit comic"),
            ("orchestra", "everybody at once"),
            ("string quartet", "four players, close"),
            ("viola", "darker violin"),
            ("double bass", "deepest strings"),
            ("horn section", "punchy soul stabs"),
            ("piccolo", "tiny, very high"),
            ("pan flute", "airy, mountains"),
            ("tin whistle", "Irish and cheerful"),
            ("bagpipes", "loud, Highland"),
            ("fiddle", "dancing folk violin"),
            ("hammered dulcimer", "bright, rippling"),
            ("hurdy-gurdy", "droning, medieval"),
            ("sitar", "buzzing, Indian"),
            ("tabla", "talking hand drums"),
            ("tanpura", "endless soft drone"),
            ("oud", "dark Arabic lute"),
            ("bouzouki", "bright, Greek"),
            ("balalaika", "fast, Russian"),
            ("koto", "plucked, Japanese"),
            ("shamisen", "sharp, Japanese"),
            ("shakuhachi", "breathy bamboo"),
            ("erhu", "crying, Chinese"),
            ("guzheng", "flowing, Chinese"),
            ("pipa", "quick Chinese lute"),
            ("congas", "warm Latin drums"),
            ("bongos", "small, quick drums"),
            ("cajon", "wooden box beat"),
            ("djembe", "deep African drum"),
            ("taiko drums", "thundering"),
            ("timpani", "rolling orchestra"),
            ("tambourine", "jingling"),
            ("shakers", "soft, steady sand"),
            ("handclaps", "people clapping"),
            ("finger snaps", "cool and sparse"),
            ("cowbell", "you know this one"),
            ("steel drums", "sunny Caribbean"),
            ("marimba", "warm wooden bars"),
            ("vibraphone", "glowing, jazzy"),
            ("xylophone", "dry, bony"),
            ("glockenspiel", "little bright bells"),
            ("kalimba", "gentle thumb piano"),
            ("tubular bells", "church tower"),
            ("gongs", "a slow metal wave"),
            ("singing bowls", "calm, ringing"),
            ("didgeridoo", "deep earthy drone"),
            ("theremin", "ghostly, wavering"),
            ("Mellotron", "old tape strings"),
            ("turntable scratches", "a DJ at work"),
        ],
        how: &["warm", "soft", "heavy", "distorted", "bright", "haunting", "mournful", "driving", "plucked", "funky", "muted", "soaring"],
        tip: "Have as many as you want. Suno listens most to the first few, so start with the ones that matter most to you.",
    },
    Question {
        name: "VOICE",
        layer: "VOICE",
        ask: "Who is singing?",
        about: "Who, and how they sound. Press as many as you like.",
        what: &[
            ("male vocals", "a man sings"),
            ("female vocals", "a woman sings"),
            ("duet", "two take turns"),
            ("harmonies", "voices in layers"),
            ("gospel choir", "a church full"),
            ("deep voice", "low, from the chest"),
            ("raspy", "rough, lived-in"),
            ("whispered", "close to your ear"),
            ("spoken word", "talks, doesn't sing"),
            ("falsetto", "very high and light"),
            ("growl", "metal roar"),
            ("no vocals", "only instruments"),
        ],
        how: &["soft", "powerful", "raspy", "smooth", "young", "old", "breathy", "warm", "emotional", "clean", "deep", "gravelly"],
        tip: "We found: words like \"rowdy\" and \"chant\" can make it shout and never sing. \"Clean\" brings the singing back.",
    },
    Question {
        name: "LANGUAGE",
        layer: "LANGUAGE",
        ask: "Which language, or accent?",
        about: "Skip this for ordinary English. Write the words in that language too.",
        what: &[
            ("sung in English", ""),
            ("sung in Spanish", ""),
            ("sung in French", ""),
            ("sung in German", ""),
            ("sung in Italian", ""),
            ("sung in Portuguese", ""),
            ("sung in Polish", ""),
            ("sung in Serbian", ""),
            ("sung in Hindi", ""),
            ("sung in Japanese", ""),
            ("sung in Korean", ""),
            ("sung in Latin", ""),
            ("British accent", ""),
            ("Irish accent", ""),
            ("Scottish accent", ""),
            ("Southern US accent", ""),
            ("Jamaican accent", ""),
            ("Australian accent", ""),
        ],
        how: &["slight", "strong", "old-fashioned"],
        tip: "People found: one language for each part of the song goes best. Accents are a request, and Suno doesn't always follow.",
    },
    Question {
        name: "LEAVE OUT",
        layer: "LEAVE OUT",
        ask: "Anything you don't want?",
        about: "Press as many as you like, or none.",
        what: &[
            ("shouting", "keeps it sung"),
            ("crowd noise", "no audience"),
            ("choir", "no extra voices"),
            ("autotune", "no robot singing"),
            ("guitar solo", "no showing off"),
            ("rap", "singing only"),
            ("pop", "less polished"),
            ("electronic", "real instruments"),
            ("heavy drums", "keeps it gentle"),
            ("long intro", "starts sooner"),
            ("spoken word", "no talking"),
            ("fade out", "a proper ending"),
        ],
        how: &[],
        tip: "People found: Suno drifts towards pop when it isn't sure. Leaving pop out helps to stop that.",
    },
];

/// Which question a word belongs to, what is in front of it, and the word. Anything unknown is
/// somebody's own word, and comes last.
pub fn split(phrase: &str) -> (usize, String, String) {
    let p = phrase.trim();
    let mut best: Option<(usize, &str)> = None;
    for (i, q) in QUESTIONS[..5].iter().enumerate() {
        for (w, _) in q.what {
            let fits = p.strip_suffix(w).is_some_and(|front| front.is_empty() || front.ends_with(' '));
            // "Deep voice" is one thing, not a voice that is deep. An adjective may be a word of
            // another question as well, so what has nothing in front of it wins.
            if fits && best.is_none_or(|b| w.len() > b.1.len()) {
                best = Some((i, w));
            }
        }
    }
    if let Some((i, w)) = best {
        return (i, p[..p.len() - w.len()].trim().into(), w.into());
    }
    let how = QUESTIONS.iter().flat_map(|q| q.how).find_map(|h| p.strip_prefix(h)?.strip_prefix(' ').map(|rest| (*h, rest)));
    match how {
        Some((h, rest)) => (5, h.into(), rest.trim().into()),
        None => (5, String::new(), p.into()),
    }
}

/// The style box: the kind of music first, because what comes first counts most.
pub fn style(layers: &[String], typed: &str) -> String {
    let mut all: Vec<(usize, &str)> = layers.iter().map(|l| (split(l).0, l.trim())).collect();
    all.sort_by_key(|a| a.0);
    all.push((9, typed.trim()));
    all.into_iter().map(|a| a.1).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ")
}

/// Whether the style keys on the desk know a word.
pub fn known(phrase: &str) -> bool {
    split(phrase).0 < 5 || BANKS.iter().any(|b| b.words.contains(&phrase))
}

// ---- parts and directions ------------------------------------------------------

/// A part of a song: `[Verse 1: whispered]`, then its lines. Directions such as
/// `[Crowd cheering]` are lines of the part they stand in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub name: String,
    pub how: Vec<String>,
    pub body: String,
}

/// What is inside a line that is nothing but a mark.
pub fn mark(line: &str) -> Option<&str> {
    line.trim().strip_prefix('[')?.strip_suffix(']').filter(|m| !m.contains([']', '[']))
}

/// Whether a mark names a part of the song. If not, it says how something should sound.
pub fn names_a_part(mark: &str) -> bool {
    const MORE: [&str; 9] = ["post-chorus", "refrain", "breakdown", "instrumental", "end", "prechorus", "buildup", "coda", "pre chorus"];
    let base = mark.split([':', '|', ',']).next().unwrap_or("").split(" - ").next().unwrap_or("").trim();
    let base = base.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ').to_lowercase();
    // "Final Chorus" and "Trumpet Solo" are parts. A sentence that ends in one isn't.
    let last = base.rsplit(' ').next().unwrap_or("");
    let is = |w: &str| SECTIONS.iter().any(|s| s.eq_ignore_ascii_case(w)) || MORE.contains(&w);
    is(&base) || (is(last) && base.split(' ').count() <= 3)
}

pub fn parts(script: &str) -> Vec<Part> {
    let mut out = vec![Part::default()];
    for line in script.lines() {
        match mark(line).filter(|m| names_a_part(m)) {
            Some(m) => {
                let cut = m.find([':', '|', ',']).map(|i| (i, i + 1)).or_else(|| m.find(" - ").map(|i| (i, i + 3)));
                let (name, how) = cut.map_or((m, ""), |(a, b)| (&m[..a], &m[b..]));
                let how = how.split([',', '|']).map(str::trim).filter(|h| !h.is_empty()).map(String::from).collect();
                out.push(Part { name: name.trim().into(), how, body: String::new() });
            }
            None => {
                let body = &mut out.last_mut().expect("there is always one").body;
                body.push_str(line);
                body.push('\n');
            }
        }
    }
    for p in &mut out {
        p.body = p.body.trim_matches('\n').into();
    }
    if out[0].body.trim().is_empty() {
        out.remove(0);
    }
    out
}

pub fn script(parts: &[Part]) -> String {
    let one = |p: &Part| {
        let head = match (p.name.is_empty(), p.how.is_empty()) {
            (true, _) => String::new(),
            (_, true) => format!("[{}]\n", p.name),
            _ => format!("[{}: {}]\n", p.name, p.how.join(", ")),
        };
        let body = p.body.trim_matches('\n');
        if body.is_empty() { head } else { format!("{head}{body}\n") }
    };
    parts.iter().map(one).collect::<Vec<_>>().join("\n")
}

/// Whether anybody has written a line to sing.
pub fn has_words(script: &str) -> bool {
    script.lines().any(|l| !l.trim().is_empty() && mark(l).is_none())
}

/// Ready shapes: a name, what it is good for, and the parts.
pub const SHAPES: [(&str, &str, &str); 6] = [
    ("SIMPLE SONG", "Verse and chorus, twice. A good first one.", "Intro|Verse 1|Chorus|Verse 2|Chorus|Outro|End"),
    ("SHORT AND CATCHY", "Straight to the good bit. Under two minutes.", "Hook|Verse 1|Chorus|Chorus|End"),
    ("TELL A STORY", "More verses, so more room for what happens.", "Intro|Verse 1|Verse 2|Chorus|Verse 3|Chorus|Outro|End"),
    (
        "QUIET, THEN HUGE",
        "Starts small and ends enormous.",
        "Intro: quiet|Verse 1: soft|Pre-Chorus: building|Chorus: powerful|Verse 2|Bridge: quiet|Final Chorus: full band, powerful|Outro|End",
    ),
    ("TALK, THEN SING", "Somebody speaks first, then the song starts.", "Intro: spoken|Verse 1|Chorus|Verse 2|Chorus|Outro: spoken|End"),
    (
        "FOR DANCING",
        "Builds up, drops, and does it again.",
        "Intro|Build: rising|Drop: full energy|Verse 1|Build: rising|Drop: full energy|Outro|End",
    ),
];

/// Put a script into another shape. Words that are there already stay with a part of their own
/// kind, and words with no place left go before the end. None are lost.
pub fn reshape(old: &str, shape: &str) -> String {
    let mut had = parts(old);
    let kind = |n: &str| n.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ').to_lowercase();
    let mut new: Vec<Part> = shape
        .split('|')
        .map(|s| {
            let (name, how) = s.split_once(": ").unwrap_or((s, ""));
            let at = had.iter().position(|h| h.name == name).or_else(|| had.iter().position(|h| kind(&h.name) == kind(name)));
            let body = at.map(|i| had.remove(i).body).unwrap_or_default();
            Part { name: name.into(), how: how.split(", ").filter(|h| !h.is_empty()).map(String::from).collect(), body }
        })
        .collect();
    let end = new.iter().position(|p| matches!(p.name.as_str(), "Outro" | "End")).unwrap_or(new.len());
    let left: Vec<Part> = had.into_iter().filter(|h| !h.body.trim().is_empty()).collect();
    new.splice(end..end, left);
    script(&new)
}

/// How a part is sung, what the band does, and sounds that happen in it.
pub const SUNG: [&str; 12] = [
    "whispered",
    "soft",
    "powerful",
    "spoken",
    "spoken over pub noise",
    "rapped",
    "call and response",
    "harmonies",
    "choir",
    "robot voice",
    "deep voice",
    "a cappella",
];
pub const BAND: [&str; 12] = [
    "quiet",
    "building",
    "full band",
    "drums only",
    "piano only",
    "no drums",
    "guitars crash in",
    "music stops",
    "half speed",
    "faster",
    "strings",
    "heavy",
];
pub const SOUNDS: [&str; 12] = [
    "Crowd cheering",
    "Crowd laughing",
    "Crowd booing",
    "Gang shouts",
    "Clapping",
    "Laughter",
    "Rain",
    "Thunder",
    "Church organ",
    "Sleigh bells",
    "Air raid siren",
    "Silence",
];

/// What to write in a part, for somebody looking at an empty box.
pub fn advice(name: &str) -> &'static str {
    let n = name.to_lowercase();
    let has = |w: &str| n.contains(w);
    if has("pre-chorus") {
        "Two lines that make you want the chorus."
    } else if has("chorus") || has("hook") || has("refrain") {
        "The bit everybody remembers. Say the main thing in 2 to 4 short lines, the same every time."
    } else if has("verse") {
        "Tell what happens. Four short lines are enough: who, where, and what went wrong."
    } else if has("bridge") {
        "Look at it another way. Two to four lines that sound different from the rest."
    } else if has("intro") {
        "Can stay empty: then the band starts. Or have somebody say a line."
    } else if has("outro") {
        "How it ends. One last line, or empty for only music."
    } else if n == "end" {
        "Leave this empty. It tells Suno to stop here."
    } else {
        "Only music here, so it can stay empty."
    }
}

// ---- words Suno reads wrong ----------------------------------------------------

/// Words with two sounds: how to write each, and which one it is.
const TWO_WAYS: [(&str, [(&str, &str); 2]); 11] = [
    ("read", [("red", "I read it yesterday"), ("reed", "I read every day")]),
    ("live", [("liv", "where I live"), ("lyve", "a live show")]),
    ("lives", [("livs", "she lives here"), ("lyves", "nine lives")]),
    ("lead", [("leed", "lead the way"), ("led", "heavy as lead")]),
    ("tear", [("teer", "a tear in my eye"), ("tair", "tear it up")]),
    ("tears", [("teers", "tears in my eyes"), ("tairs", "tears it up")]),
    ("wind", [("winnd", "the wind blows"), ("wynd", "wind it up")]),
    ("bow", [("boe", "bow and arrow"), ("bough", "take a bow")]),
    ("close", [("cloze", "close the door"), ("klohss", "close to me")]),
    ("bass", [("base", "the bass guitar"), ("bas", "the fish")]),
    ("wound", [("woond", "an open wound"), ("wownd", "wound up tight")]),
];

fn small(n: u32) -> String {
    const ONES: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    match n {
        0..20 => ONES[n as usize].into(),
        20..100 if n.is_multiple_of(10) => TENS[n as usize / 10].into(),
        20..100 => format!("{}-{}", TENS[n as usize / 10], ONES[n as usize % 10]),
        100..1000 if n.is_multiple_of(100) => format!("{} hundred", small(n / 100)),
        100..1000 => format!("{} hundred and {}", small(n / 100), small(n % 100)),
        _ if n.is_multiple_of(1000) => format!("{} thousand", small(n / 1000)),
        _ => format!("{} thousand {}{}", small(n / 1000), if n % 1000 < 100 { "and " } else { "" }, small(n % 1000)),
    }
}

/// A number the way it is said, years included.
fn said(digits: &str) -> Option<String> {
    let n: u32 = digits.parse().ok().filter(|_| digits.len() < 6 && !(digits.len() > 1 && digits.starts_with('0')))?;
    let year = digits.len() == 4 && (1100..2100).contains(&n) && !(2000..2010).contains(&n);
    Some(match (year, n % 100) {
        (false, _) => small(n),
        (_, 0) => format!("{} hundred", small(n / 100)),
        (_, r @ 1..10) => format!("{} oh {}", small(n / 100), small(r)),
        (_, r) => format!("{} {}", small(n / 100), small(r)),
    })
}

/// A word that may be sung wrong, and ways to write it: the spelling and what it means.
pub type Tricky = (String, Vec<(String, String)>);

pub fn tricky(script: &str) -> Vec<Tricky> {
    let mut out: Vec<Tricky> = Vec::new();
    for line in script.lines().filter(|l| mark(l).is_none()) {
        // A whole line in capitals is shouting, not initials.
        let loud = !line.chars().any(char::is_lowercase);
        for w in line.split(|c: char| !(c.is_alphanumeric() || c == '\'')).filter(|w| !w.is_empty()) {
            let low = w.to_lowercase();
            let ways = if let Some(t) = TWO_WAYS.iter().find(|t| t.0 == low) {
                t.1.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
            } else if let Some(s) = said(w) {
                vec![(s, "in words".into())]
            } else if !loud && (2..=5).contains(&w.len()) && w.chars().all(|c| c.is_ascii_uppercase()) {
                vec![(w.chars().map(String::from).collect::<Vec<_>>().join("-"), "letter by letter".into())]
            } else {
                continue;
            };
            let word = if w.chars().all(|c| c.is_ascii_uppercase()) { w.to_string() } else { low };
            if !out.iter().any(|o| o.0 == word) {
                out.push((word, ways));
            }
        }
    }
    out
}

/// The script as Suno gets it. The person's own spelling stays as it is everywhere else.
pub fn sung(script: &str, fixes: &[(String, String)]) -> String {
    let mut out = String::with_capacity(script.len());
    for line in script.split_inclusive('\n') {
        if mark(line).is_some() {
            out.push_str(line);
            continue;
        }
        let mut line = line.to_string();
        for (from, to) in fixes.iter().filter(|f| !f.0.trim().is_empty()) {
            // This keeps every byte in its place, so what is found here is there in the line too.
            let (low, want) = (line.to_ascii_lowercase(), from.trim().to_ascii_lowercase());
            let (mut new, mut at) = (String::with_capacity(line.len()), 0);
            for (i, _) in low.match_indices(&want) {
                let edge = |c: Option<char>| !c.is_some_and(|c| c.is_alphanumeric());
                if i < at || !edge(line[..i].chars().next_back()) || !edge(line[i + want.len()..].chars().next()) {
                    continue;
                }
                new.push_str(&line[at..i]);
                let capital = line[i..].starts_with(char::is_uppercase);
                let mut c = to.trim().chars();
                match c.next() {
                    Some(f) if capital => new.extend(f.to_uppercase().chain(c)),
                    Some(f) => new.extend(std::iter::once(f).chain(c)),
                    None => {}
                }
                at = i + want.len();
            }
            new.push_str(&line[at..]);
            line = new;
        }
        out.push_str(&line);
    }
    out
}

/// One description with everything in it, for when Suno writes the words. It takes no script
/// then, so the shape and what to leave out are said in the same breath.
pub fn brief(style: &str, script: &str, avoid: &[String]) -> String {
    let mut out = style.trim().to_string();
    let shape: Vec<String> = parts(script)
        .into_iter()
        .filter(|p| !p.name.is_empty() && p.name != "End")
        .map(|p| {
            let cues: Vec<String> = p.body.lines().filter_map(mark).map(str::to_lowercase).collect();
            let how: Vec<String> = p.how.into_iter().chain(cues).collect();
            if how.is_empty() { p.name.to_lowercase() } else { format!("{} ({})", p.name.to_lowercase(), how.join(", ")) }
        })
        .collect();
    if !shape.is_empty() {
        out += &format!(". Structure: {}", shape.join(", then "));
    }
    if !avoid.is_empty() {
        out += &format!(". Without {}", avoid.join(", "));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layer_is_an_adjective_and_a_word() {
        let s = |p: &str| {
            let (i, h, w) = split(p);
            (i, h, w)
        };
        assert_eq!(s("mournful cello"), (2, "mournful".into(), "cello".into()));
        assert_eq!(s("deep voice"), (3, "".into(), "deep voice".into()));
        assert_eq!(s("raspy male vocals"), (3, "raspy".into(), "male vocals".into()));
        assert_eq!(s("slow blues"), (0, "slow".into(), "blues".into()));
        assert_eq!(s("strong Irish accent"), (4, "strong".into(), "Irish accent".into()));
        assert_eq!(s("haunting musical saw"), (5, "haunting".into(), "musical saw".into()));
        let l = ["female vocals", "warm cello", "nose flute choir band", "dark", "slow blues"].map(String::from);
        assert_eq!(style(&l, "104 bpm "), "slow blues, dark, warm cello, female vocals, nose flute choir band, 104 bpm");
    }

    #[test]
    fn every_style_key_has_a_sound_told_in_words() {
        for b in BANKS {
            for w in b.words {
                assert!(split(w).0 < 5 && split(w).1.is_empty(), "{w} is on the desk but not in the questions");
            }
        }
        for q in QUESTIONS.iter().filter(|q| q.layer != "LANGUAGE") {
            assert!(q.what.iter().all(|w| !w.1.is_empty() && w.1.len() <= if q.what.len() > 20 { 19 } else { 22 }), "{}", q.name);
        }
    }

    #[test]
    fn parts_are_told_from_directions() {
        for m in ["Intro", "Verse 12", "Final Chorus", "Trumpet Solo", "Chorus: loud", "Bridge, quiet", "End", "Twin Guitar Solo"] {
            assert!(names_a_part(m), "{m}");
        }
        for m in ["Spoken, over pub crowd noise", "Crowd cheering", "Guitars crash in", "Spoken", "Silence", "The crowd sings back the last chorus"] {
            assert!(!names_a_part(m), "{m}");
        }
        let text = "[Intro]\n[Spoken, over pub crowd noise]\nRight then\n\n[Verse 1: soft, no drums]\nOne\nTwo\n";
        let p = parts(text);
        assert_eq!((p.len(), p[0].body.as_str(), p[1].how.len()), (2, "[Spoken, over pub crowd noise]\nRight then", 2));
        assert_eq!(script(&p), text);
        assert_eq!(script(&parts("just words\nno marks")), "just words\nno marks\n");
    }

    #[test]
    fn another_shape_loses_no_words() {
        let old = "loose line\n\n[Verse 1]\nfirst\n\n[Chorus]\nla la\n\n[Bridge]\nodd\n\n[Verse 2]\nsecond\n";
        for s in SHAPES {
            let new = reshape(old, s.2);
            for w in ["loose line", "first", "la la", "odd", "second"] {
                assert_eq!(new.matches(w).count(), 1, "{w} in {}:\n{new}", s.0);
            }
            assert!(s.2.split('|').all(names_a_part), "{}", s.2);
            assert!(!has_words(&reshape("", s.2)));
        }
        assert!(reshape(old, SHAPES[0].2).starts_with("[Intro]\n\n[Verse 1]\nfirst\n\n[Chorus]\nla la\n"));
    }

    #[test]
    fn only_suno_gets_the_odd_spelling() {
        let text = "[Read aloud]\nRead the DNS in 1984, 300 times\nBread and READ and a live wire, 2026";
        let found = tricky(text);
        let names: Vec<_> = found.iter().map(|t| t.0.as_str()).collect();
        assert_eq!(names, ["read", "DNS", "1984", "300", "READ", "live", "2026"]);
        let way = |w: &str| found.iter().find(|t| t.0 == w).unwrap().1[0].0.clone();
        assert_eq!(
            (way("DNS"), way("1984"), way("300"), way("2026")),
            ("D-N-S".into(), "nineteen eighty-four".into(), "three hundred".into(), "twenty twenty-six".into())
        );
        assert_eq!(
            (said("1905"), said("2005"), said("1100"), said("007"), said("21450")),
            (
                Some("nineteen oh five".into()),
                Some("two thousand and five".into()),
                Some("eleven hundred".into()),
                None,
                Some("twenty-one thousand four hundred and fifty".into())
            )
        );
        let fix = [("read".into(), "red".into()), ("dns".into(), "D-N-S".into()), ("live wire".into(), "lyve wire".into())];
        assert_eq!(sung(text, &fix), "[Read aloud]\nRed the D-N-S in 1984, 300 times\nBread and Red and a lyve wire, 2026");
        assert_eq!(sung("Ünread, read é", &fix), "Ünread, red é");
        assert!(tricky("WE LIVE IT\nSTOP NOW").iter().all(|t| t.0 != "STOP" && t.0 != "NOW"), "shouting isn't initials");
    }

    #[test]
    fn when_suno_writes_the_words_it_still_hears_the_shape() {
        let b = brief("slow blues", "[Intro: quiet]\n\n[Verse 1]\n[Rain]\nwords\n\n[End]\n", &["shouting".into()]);
        assert_eq!(b, "slow blues. Structure: intro (quiet), then verse 1 (rain). Without shouting");
        assert_eq!(brief("slow blues", "", &[]), "slow blues");
    }
}
