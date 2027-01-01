//! Which recorded instrument plays what a tab asks for. A tab gives a number from General MIDI for
//! every part: 25 is a steel guitar, 66 a tenor saxophone. Here each of them has a real one.

use crate::replay::{Feel, Player, drum};
use crate::{Fault, replay};
use decks_score::hands::{Did, Hands};
use decks_score::{Kind, Note, Part};
use std::collections::BTreeMap;
use std::path::Path;

/// A real instrument for some numbers: from, to, what it is, how much dirt, how loud it is in a band in
/// dB, and where its recordings are, the best first. `;` stands between players who share the notes, the
/// lowest first, as a string section does.
type Real = (u8, u8, &'static str, f32, f32, &'static [&'static str]);

const STEEL: &[&str] = &["Steel Guitar/guitar/steel acoustic", "Shinyguitar/guitar/acoustic", "Emilyguitar/guitar/notes"];
const CLEAN: &[&str] = &["Black And Green Guitars/guitar/green/ord", "Electric Guitar Clean/guitar/notes"];
const DIRTY: &[&str] = &["Black And Green Guitars/guitar/black/ord", "Electric Guitar (straight in)/guitar/direct"];
const VIOLIN: &[&str] = &["Solo Violin/strings/solo violin sustain", "Chamber Orchestra/strings/solo violin arco vib"];
const BOWS: &[&str] = &["Cellos/strings/cello section sustain;Violas/strings/viola section sustain;Violins/strings/violin section sustain"];
const BRASS: &[&str] = &["Trombone/wind/trombone sustain;Trumpet/wind/trumpet sustain"];
const GLOCK: &[&str] = &["Versilian Community Library/keys/glock"];
const FLUTE: &[&str] = &["Flute/wind/flute vibrato", "Chamber Orchestra/wind/flute susvib"];
const PIPE: &[&str] = &["Versilian Community Library/wind/tenor recorder susvib"];
const SQUEEZE: &[&str] = &["Accordion/organ/accordion"];
const AH: &[&str] = &["Choir/voices/choir men ah;Choir/voices/choir women ah", "Singer/voices/singer sustain"];
const OO: &[&str] = &["Choir/voices/choir men oo;Choir/voices/choir women oo", "Singer/voices/singer sustain"];

#[rustfmt::skip]
const REAL: &[Real] = &[
    (0, 1, "a grand piano", 1.0, -3.0, &["Studio Piano/keys/studio piano", "Salamander Piano/keys/notes"]),
    (2, 2, "an electric grand", 1.0, -3.0, &["E-Pianos/keys/cp80"]),
    (3, 3, "an old piano", 1.0, -3.0, &["Upright Piano/keys/notes", "Old Piano/keys/notes"]),
    (4, 4, "a Rhodes electric piano", 1.0, -4.0, &["Rhodes/keys/notes"]),
    (5, 5, "an electric piano with reeds", 1.0, -4.0, &["E-Pianos/keys/pianet"]),
    (6, 6, "a harpsichord", 1.0, -5.0, &["Versilian Community Library/keys/harpsichord  flemish"]),
    (7, 7, "an electric piano with reeds", 1.5, -4.0, &["E-Pianos/keys/pianet"]),
    (8, 10, "bells", 1.0, -9.0, GLOCK),
    (11, 11, "a vibraphone", 1.0, -5.0, &["Vibraphone/keys/vibraphone soft"]),
    (12, 12, "a marimba", 1.0, -4.0, &["Versilian Community Library/keys/marimba"]),
    (13, 13, "a xylophone", 1.0, -6.0, &["Xylophone/keys/xylophone medium"]),
    (14, 14, "tubular bells", 1.0, -7.0, &["Versilian Community Library/keys/tubular bells 2"]),
    (15, 15, "a hammered dulcimer", 1.0, -4.0, &["Eastern Winds/keys/khim dulcimer", "Hungarian Zither/guitar/zither melody"]),
    // Nobody gives away the recordings of a Hammond, and the packs called so are made of sums. Pipes and reeds are real.
    (16, 16, "a pipe organ", 1.5, -6.0, &["Versilian Community Library/organ/pipe organ quiet"]),
    (17, 18, "a harmonium", 1.5, -6.0, &["World Strings and Winds/organ/harmonium", "Accordion/organ/accordion"]),
    (19, 19, "a church organ", 1.0, -6.0, &["Versilian Community Library/organ/pipe organ loud"]),
    (20, 20, "a small organ", 1.0, -6.0, &["Versilian Community Library/organ/renaissance organ 8"]),
    (21, 21, "an accordion", 1.0, -5.0, SQUEEZE),
    (22, 22, "a harmonica", 1.5, -2.0, &["Harmonica/organ/harmonica vibrato"]),
    (23, 23, "an accordion", 1.0, -5.0, SQUEEZE),
    (24, 24, "a nylon guitar", 1.0, -1.0, &["Nylon Guitar/guitar/nylon spanish", "Spanish Guitar/guitar/notes"]),
    (25, 25, "a steel guitar, acoustic", 1.0, -1.0, STEEL),
    (26, 26, "an archtop guitar", 1.5, -1.0, &["Archtop Guitar (by the microphone)/guitar/archtop air", "Electric Guitar Jazz/guitar/notes"]),
    (27, 28, "a clean electric guitar", 1.5, -2.0, CLEAN),
    (29, 29, "an electric guitar, overdriven", 3.8, -3.0, DIRTY),
    (30, 30, "an electric guitar, distorted", 4.6, -3.0, DIRTY),
    (31, 31, "a clean electric guitar", 1.5, -2.0, CLEAN),
    (32, 32, "an upright bass", 1.0, -4.0, &["Upright Bass/bass/upright sustain", "Meatbass/bass/pizz"]),
    (33, 33, "a fingered bass", 2.0, -4.0, &["Fingered Bass/bass/fingered sustain", "Jazz Bass/bass/jazz bass finger"]),
    (34, 34, "a picked bass", 2.5, -4.0, &["Jazz Bass/bass/jazz bass pick", "Picked Bass/bass/picked"]),
    (35, 35, "a round bass", 1.5, -4.0, &["Jazz Bass/bass/jazz bass vintage", "Fingered Bass/bass/fingered sustain"]),
    (36, 37, "a slapped bass", 2.0, -4.0, &["BMC Slap Bass/bass/slap", "Jazz Bass/bass/jazz bass pick"]),
    (38, 39, "a fingered bass", 2.0, -4.0, &["Fingered Bass/bass/fingered sustain", "Jazz Bass/bass/jazz bass finger"]),
    (40, 40, "a violin", 1.0, -2.0, VIOLIN),
    (41, 41, "violas", 1.0, -3.0, &["Violas/strings/viola section sustain"]),
    (42, 42, "a cello", 1.0, -2.0, &["Solo Cello/strings/solo cello sustain"]),
    (43, 43, "a contrabass with a bow", 1.0, -3.0, &["Contrabass/strings/contrabass sustain"]),
    (44, 44, "strings that tremble", 1.0, -5.0, &["Cellos/strings/cello section tremolo;Violas/strings/viola section tremolo;Violins/strings/violin section tremolo"]),
    (45, 45, "plucked strings", 1.0, -4.0, &["Cellos/strings/cello section pizz;Violas/strings/viola section pizz;Violins/strings/violin section pizz"]),
    (46, 46, "a harp", 1.0, -4.0, &["Concert Harp/strings/harp"]),
    (47, 47, "timpani", 1.0, -3.0, &["Timpani/keys/timpani hit"]),
    (48, 51, "a string section", 1.0, -6.0, BOWS),
    (52, 52, "a choir", 1.0, -3.0, AH),
    (53, 54, "a choir", 1.0, -3.0, OO),
    (55, 55, "a string section", 1.0, -3.0, &["Cellos/strings/cello section spiccato;Violas/strings/viola section spiccato;Violins/strings/violin section spiccato"]),
    (56, 56, "a trumpet", 1.0, -2.0, &["Trumpet/wind/trumpet sustain"]),
    (57, 57, "a trombone", 1.0, -2.0, &["Trombone/wind/trombone sustain"]),
    (58, 58, "a tuba", 1.0, -2.0, &["Tuba/wind/tuba sustain"]),
    (59, 59, "a muted trumpet", 1.0, -3.0, &["Trumpet/wind/trumpet harmon"]),
    (60, 60, "a horn", 1.0, -3.0, &["French Horn/wind/horn sustain"]),
    (61, 63, "a brass section", 1.0, -4.0, BRASS),
    (64, 64, "a soprano saxophone", 1.0, -2.0, &["Solo Saxophones/wind/soprano saxophone sustain"]),
    (65, 65, "an alto saxophone", 1.0, -2.0, &["Solo Saxophones/wind/alto saxophone sustain", "Alto Saxophone/wind/alto saxophone sustain"]),
    (66, 66, "a tenor saxophone", 1.0, -2.0, &["Solo Saxophones/wind/tenor saxophone sustain", "Tenor Saxophone/wind/tenor saxophone vibrato"]),
    (67, 67, "a baritone saxophone", 1.0, -2.0, &["Solo Saxophones/wind/baritone saxophone sustain"]),
    (68, 68, "an oboe", 1.0, -3.0, &["Oboe/wind/oboe vibrato"]),
    (69, 69, "a cor anglais", 1.0, -3.0, &["Philharmonia/wind/cor anglais", "Oboe/wind/oboe vibrato"]),
    (70, 70, "a bassoon", 1.0, -3.0, &["Bassoon/wind/bassoon vibrato"]),
    (71, 71, "a clarinet", 1.0, -3.0, &["Clarinet/wind/clarinet sustain"]),
    (72, 73, "a flute", 1.0, -3.0, FLUTE),
    (74, 74, "a recorder", 1.0, -4.0, &["Versilian Community Library/wind/alto recorder susvib"]),
    (75, 75, "pan pipes", 1.0, -4.0, &["Eastern Winds/wind/pan flute", "Versilian Community Library/wind/tenor recorder susvib"]),
    (76, 76, "a low recorder", 1.0, -4.0, PIPE),
    (77, 77, "a bamboo flute", 1.0, -4.0, &["Eastern Winds/wind/beixiao", "World Strings and Winds/wind/bansuri", "Versilian Community Library/wind/tenor recorder susvib"]),
    (78, 78, "a high recorder", 1.0, -5.0, &["Versilian Community Library/wind/soprano recorder sustain"]),
    (79, 79, "an ocarina", 1.0, -4.0, &["Versilian Community Library/wind/ocarina typical"]),
    // From here on General MIDI has machines. Somebody who can hold and bend a note plays them.
    (80, 81, "a violin", 1.0, -3.0, VIOLIN),
    (82, 83, "a flute", 1.0, -4.0, FLUTE),
    (84, 84, "a violin", 1.0, -3.0, VIOLIN),
    (85, 85, "a choir", 1.0, -3.0, AH),
    (86, 87, "a violin", 1.0, -3.0, VIOLIN),
    (88, 90, "a string section", 1.0, -7.0, BOWS),
    (91, 91, "a choir", 1.0, -6.0, AH),
    (92, 97, "a string section", 1.0, -7.0, BOWS),
    (98, 98, "bells", 1.0, -9.0, GLOCK),
    (99, 99, "a nylon guitar", 1.0, -2.0, &["Nylon Guitar/guitar/nylon spanish"]),
    (100, 100, "bells", 1.0, -9.0, GLOCK),
    (101, 101, "a string section", 1.0, -7.0, BOWS),
    (102, 102, "a vibraphone", 1.0, -6.0, &["Vibraphone/keys/vibraphone soft"]),
    (103, 103, "a string section", 1.0, -7.0, BOWS),
    (104, 104, "a sitar", 1.0, -2.0, &["World Strings and Winds/guitar/sitar", "Hungarian Zither/guitar/zither melody"]),
    (105, 105, "a banjo", 1.0, -2.0, &["World Strings and Winds/guitar/banjo", "Philharmonia/guitar/banjo", "Ganjo/guitar/notes"]),
    (106, 106, "a taisho koto", 1.0, -2.0, &["Eastern Winds/guitar/taisho koto", "Hungarian Zither/guitar/zither melody"]),
    (107, 107, "a guzheng", 1.0, -3.0, &["Guzheng/guitar/guzheng", "World Strings and Winds/guitar/guzheng", "Versilian Community Library/guitar/dan tranh"]),
    (108, 108, "a thumb piano", 1.0, -4.0, &["Versilian Community Library/keys/kalimba"]),
    (109, 109, "bagpipes", 1.0, -3.0, &["Bagpipe/wind/bagpipe"]),
    (110, 110, "a fiddle", 1.0, -2.0, VIOLIN),
    (111, 111, "an oboe", 1.0, -3.0, &["Oboe/wind/oboe vibrato"]),
    (112, 112, "bells", 1.0, -9.0, GLOCK),
    (113, 113, "agogo bells", 1.0, -6.0, &["Things/percussion/agogo/060"]),
    (114, 114, "a steel drum", 1.0, -4.0, &["Steel Drum/keys/steel drum"]),
    (115, 115, "a wood block", 1.0, -6.0, &["Things/percussion/wood block/060"]),
    (116, 116, "a taiko", 1.0, -3.0, &["Things/percussion/taiko/060"]),
    (117, 118, "a tom", 1.0, -3.0, &["Things/percussion/tom/060"]),
    (119, 119, "a cymbal backwards", 1.0, -6.0, &["Things/percussion/cymbal backwards/060"]),
    (120, 120, "fingers on the strings", 1.0, -12.0, &["Things/percussion/fret noise/060"]),
    (121, 121, "a breath", 1.0, -10.0, &["Things/percussion/breath/060"]),
    (122, 122, "the sea", 1.0, -8.0, &["Things/percussion/sea/060"]),
    (123, 123, "birds", 1.0, -10.0, &["Things/percussion/birds/060"]),
    (124, 124, "a telephone", 1.0, -8.0, &["Things/percussion/telephone/060"]),
    (125, 125, "a helicopter", 1.0, -8.0, &["Things/percussion/helicopter/060"]),
    (126, 126, "applause", 1.0, -8.0, &["Things/percussion/applause/060"]),
    // Nobody gave these a number, and a blues can't do without them.
    (130, 130, "a blues harp", 2.0, -2.0, &["Blues Harp Hohner/organ/blues harp hohner", "Blues Harp Lee Oskar/organ/blues harp lee oskar", "Harmonica/organ/harmonica vibrato"]),
    (131, 131, "a slide guitar", 1.0, -1.0, &["Old Steel Guitar/guitar/old steel"]),
    (132, 132, "an electric steel guitar", 1.5, -2.0, &["Slide Guitar/guitar/electric steel", "Old Steel Guitar/guitar/old steel"]),
    (133, 133, "a blues guitar", 2.0, -2.0, &["Blues Deluxe Guitar/guitar/blues deluxe", "Electric Guitar Clean/guitar/notes"]),
    (134, 134, "an upright piano", 1.0, -3.0, &["Schulmann Upright/keys/schulmann upright", "Upright Piano/keys/notes"]),
    (135, 135, "an oud, which is a cousin of the lutes of Mali", 1.0, -3.0, &["World Strings and Winds/guitar/oud"]),
    // The rest of the world, for THE BAND. No tab asks for these.
    (136, 136, "a ukulele", 1.0, -2.0, &["Ukulele/guitar/notes", "Old Ukulele/guitar/ukulele"]),
    (137, 137, "a mandolin", 1.0, -2.0, &["Philharmonia/guitar/mandolin"]),
    (139, 139, "an erhu", 1.0, -2.0, &["Erhu/strings/erhu sus"]),
    (140, 140, "a gayageum", 1.0, -2.0, &["World Strings and Winds/guitar/gayageum"]),
    (141, 141, "a qanun", 1.0, -3.0, &["World Strings and Winds/guitar/qanun"]),
    (142, 142, "a saz", 1.0, -2.0, &["World Strings and Winds/guitar/baglama"]),
    (143, 143, "a dan tranh", 1.0, -3.0, &["Versilian Community Library/guitar/dan tranh"]),
    (144, 144, "a zither", 1.0, -3.0, &["Hungarian Zither/guitar/zither melody"]),
    (145, 145, "a lyre", 1.0, -3.0, &["Lyre/guitar/lyre finger"]),
    (147, 147, "a handpan", 1.0, -3.0, &["Hang/keys/hang", "World Strings and Winds/keys/handpan"]),
    (148, 148, "an mbira", 1.0, -4.0, &["Versilian Community Library/keys/mbira"]),
    (149, 149, "an angklung", 1.0, -5.0, &["World Strings and Winds/keys/angklung"]),
    (153, 153, "musical glasses", 1.0, -7.0, &["Musical Glasses/keys/musical glasses"]),
    (154, 154, "crotales", 1.0, -10.0, &["University of Iowa/keys/crotales"]),
    (155, 155, "hand chimes", 1.0, -6.0, &["Versilian Community Library/keys/hand chimes"]),
    (156, 156, "a vibraphone with a bow", 1.0, -6.0, &["University of Iowa/keys/vibraphone bow"]),
    (157, 157, "a bass clarinet", 1.0, -3.0, &["University of Iowa/wind/bass clarinet", "Philharmonia/wind/bass clarinet"]),
    (158, 158, "a contrabassoon", 1.0, -3.0, &["Philharmonia/wind/contrabassoon"]),
    (160, 160, "an alto flute", 1.0, -3.0, &["University of Iowa/wind/alto flute vib"]),
    (161, 161, "a bass flute", 1.0, -3.0, &["University of Iowa/wind/bass flute"]),
    (163, 163, "a daegeum", 1.0, -3.0, &["Daegeum/wind/daegeum"]),
    (164, 164, "a bansuri", 1.0, -3.0, &["World Strings and Winds/wind/bansuri", "Bamboo Flute/wind/bamboo flute"]),
    (167, 167, "a viola", 1.0, -3.0, &["University of Iowa/strings/viola", "Ircam Orchestra/strings/viola"]),
    (127, 127, "a gun", 1.0, -6.0, &["Things/percussion/gun/060"]),
];

/// The amplifier somebody with this instrument brings along, and the room it stands in. Each was measured
/// on songs of its kind until no part of the tone stuck out: with one loud stack for everyone, two thirds
/// of a blues guitar were between 2 and 4 kHz.
fn board(program: u8, lead: bool) -> Option<&'static str> {
    Some(match program {
        27 | 28 | 31 => "THE LONG HUG 3 4 > TEA AND VOLTS 2 5 6 5 > LONELY TWELVE 5 5 > BROOM CUPBOARD 2.5",
        29 => "BLUE MONDAY 3.5 4 > TEA AND VOLTS 4 5 6 5 > LONELY TWELVE 6 4 > BROOM CUPBOARD 2.5",
        30 if lead => "THE LONG HUG 5 4 > GREEN WITH ENVY 4 4 > MARTIAL LAW 6 5 7 4 > FOUR TWELVES AND A FUNERAL 5 2 > BROOM CUPBOARD 3",
        30 => "SHUT UP 3 > GREEN WITH ENVY 1.5 4 > WRECK-TIFIER 5.5 5.5 6 4.5 > FOUR TWELVES AND A FUNERAL 6 2 > BROOM CUPBOARD 1.5",
        _ => return None,
    })
}

/// Where the recordings of this instrument are, as `Shelf::instrument` looks for them.
pub(crate) fn wanted(program: i32) -> String {
    let Some(real) = REAL.iter().find(|r| (i32::from(r.0)..=i32::from(r.1)).contains(&program)) else { return String::new() };
    real.5.iter().map(|n| n.rsplit(';').next().unwrap_or(n).to_lowercase()).collect::<Vec<_>>().join("|")
}

/// The number a SoundFont knows it by.
pub(crate) fn number(program: i32) -> i32 {
    match program {
        130 => 22,
        131 => 25,
        132 | 133 => 27,
        134 => 3,
        135 => 46,
        p => p,
    }
}

/// The nearest that somebody can hold in their hands, for a number that stands for a machine.
pub(crate) fn natural(program: i32) -> i32 {
    match program {
        38 | 39 => 33,
        50 | 51 | 88..=90 | 92..=97 | 99 | 101 | 103 => 48,
        54 | 85 | 91 => 52,
        62 | 63 => 61,
        80 | 84 | 86 => 40,
        81 | 87 => 65,
        82 | 83 => 73,
        98 | 100 | 102 => 11,
        p => p,
    }
}

/// One seat in the band: who sits there, what they play, how loud and with what hands.
pub(crate) struct Chair {
    pub player: Player,
    pub part: Part,
    pub did: Vec<Did>,
    /// How much louder than the others, in dB.
    pub level: f32,
}

fn player(name: &str, kind: &str, role: &str, describe: &str, rough: f32, with: &str) -> Player {
    Player {
        name: name.into(),
        kind: kind.into(),
        role: role.into(),
        sound: Feel { bright: 3.0, rings: 3.5, rough },
        describe: describe.into(),
        parts: vec![],
        tracks: vec![name.into()],
        loud: 3.0,
        with: Some(with.into()),
        effects: None,
        depth: None,
        side: 0.0,
        turn: 0,
        hand: String::new(),
    }
}

/// How loud each drum is beside the kick when a kit stands in a room, in dB. A hat is never as loud as
/// a snare, however loud it was recorded.
fn beside(pitch: u8) -> f32 {
    match pitch {
        35 | 36 => 0.0,
        38 | 40 => -1.0,
        37 | 39 => -6.0,
        42 => -14.0,
        44 => -17.0,
        46 => -11.0,
        41 | 43 | 45 | 47 | 48 | 50 => -3.0,
        49 | 57 => -6.0,
        52 | 55 => -8.0,
        51 | 59 => -13.0,
        53 => -14.0,
        _ => -11.0,
    }
}

/// A drum of the kit, or of whoever has one like it.
fn skin(all: &BTreeMap<String, Vec<i32>>, kit: &str, pitch: u8) -> Option<String> {
    // The same drum by other numbers.
    let like: &[u8] = match pitch {
        35 => &[36],
        36 => &[35],
        38 => &[40],
        40 => &[38],
        41 => &[43],
        43 => &[41, 45],
        47 => &[45, 48],
        48 => &[47, 50],
        50 => &[48],
        44 => &[42],
        49 => &[57],
        52 | 55 => &[57, 49],
        57 => &[49],
        59 => &[51],
        51 | 53 => &[59, 51],
        _ => &[],
    };
    [(kit, kit.split(' ').next().unwrap_or_default()), ("Jazz Kit", "jazz"), ("Hand Percussion", "hands")].iter().find_map(|(pack, short)| {
        std::iter::once(&pitch).chain(like).find_map(|k| {
            let kind = drum(*k);
            [kind, "percussion", "clap"].iter().map(|d| format!("free/{pack}/{d}/{}/{k:03}", short.to_lowercase())).find(|n| all.contains_key(n))
        })
    })
}

fn some(name: String, kind: Kind, both: Vec<(Note, Did)>) -> (Part, Vec<Did>) {
    let (notes, did) = both.into_iter().unzip();
    (Part { name, kind, notes }, did)
}

/// Everybody who plays this part. A drummer is as many as there are drums, and a string section is three.
/// `None` if none of these recordings are here.
pub(crate) fn chairs(root: &Path, p: &Part, h: &Hands, hard: bool, alone: bool) -> Result<Option<Vec<Chair>>, Fault> {
    let all = replay::instruments(root)?;
    let both = || p.notes.iter().copied().zip(h.did.iter().cloned());
    let mut out = vec![];
    if h.drums {
        let kit = if hard { "Rock Kit" } else { "Jazz Kit" };
        let mut skins: BTreeMap<u8, Vec<(Note, Did)>> = BTreeMap::new();
        both().for_each(|n| skins.entry(n.0.pitch).or_default().push(n));
        for (pitch, notes) in skins {
            let Some(with) = skin(&all, kit, pitch) else { continue };
            let name = format!("{} {pitch}", p.name);
            let (part, did) = some(name.clone(), Kind::Drums, notes);
            let mut player = player(&name, drum(pitch), "drums", "", 3.0, &with);
            // As the drummer sees them.
            player.side = match pitch {
                42 | 44 | 46 => -1.5,
                48 | 50 => -1.0,
                41 | 43 => 1.8,
                45 | 47 => 0.6,
                49 | 55 => -2.2,
                51..=53 | 57 | 59 => 2.2,
                _ => 0.0,
            };
            out.push(Chair { player, part, did, level: beside(pitch) + h.level });
        }
        return Ok((!out.is_empty()).then_some(out));
    }
    let Some(real) = REAL.iter().find(|r| (r.0..=r.1).contains(&h.program)) else { return Ok(None) };
    let here = |names: &str| names.split(';').map(|n| format!("free/{n}")).filter(|n| all.contains_key(n)).collect::<Vec<_>>();
    // Whoever has to be stretched least, and of those the one that is named first.
    let far = |with: &[String]| {
        let keys = || with.iter().flat_map(|w| &all[w]);
        let off = |n: &Note| keys().map(|k| (k - i32::from(n.pitch)).abs()).min().unwrap_or(99);
        (p.notes.iter().map(|n| (off(n) - 3).max(0) as f32).sum::<f32>() / p.notes.len().max(1) as f32).round() as i32
    };
    let Some(with) = real.5.iter().map(|n| here(n)).filter(|w| !w.is_empty()).min_by_key(|w| far(w) / 3) else { return Ok(None) };
    let line = p.notes.windows(2).filter(|n| n[1].start - n[0].start < 0.03).count() * 5 < p.notes.len();
    let dirty = real.3 >= 3.5;
    // One guitar that plays chords is recorded twice, and has both sides to itself.
    let role = if dirty && line {
        "lead"
    } else if dirty && alone {
        "chords"
    } else {
        "part"
    };
    // Each note goes to whoever has it nearest, and of two the lower one.
    let middle = |w: &String| all[w].iter().sum::<i32>() / all[w].len().max(1) as i32;
    let mut shares: Vec<Vec<(Note, Did)>> = vec![vec![]; with.len()];
    for n in both() {
        let k = i32::from(n.0.pitch);
        let own = (0..with.len()).min_by_key(|i| {
            let out = all[&with[*i]].iter().map(|x| (x - k).abs()).min().unwrap_or(99);
            ((out - 2).max(0) * 10, (middle(&with[*i]) - k).abs())
        });
        if let Some(i) = own {
            shares[i].push(n);
        }
    }
    for (i, (with, notes)) in with.iter().zip(shares).enumerate().filter(|s| !s.1.1.is_empty()) {
        let kind = with.split('/').nth(2).unwrap_or_default();
        let name = if i == 0 { p.name.clone() } else { format!("{} {}", p.name, i + 1) };
        let (part, did) = some(name.clone(), p.kind, notes);
        let mut player = player(&name, kind, role, real.2, real.3, with);
        // Nobody is on one side only, and a bass hardly at all: in headphones that hurts.
        player.side = h.side * if kind == "bass" { 1.0 } else { 3.5 };
        player.effects = board(h.program, role == "lead").map(Into::into);
        out.push(Chair { player, part, did, level: real.4 + h.level + if role == "lead" { 1.0 } else { 0.0 } });
    }
    Ok((!out.is_empty()).then_some(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_number_has_one_real_instrument() {
        for n in 0..=127u8 {
            for lead in [false, true] {
                assert!(board(n, lead).is_none_or(|b| crate::pedals::read(b).is_some_and(|b| b.is_ok())), "{n}");
            }
            assert_eq!(REAL.iter().filter(|r| (r.0..=r.1).contains(&n)).count(), 1, "{n}");
        }
    }
}
