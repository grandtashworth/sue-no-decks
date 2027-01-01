//! STEP BY STEP: one question at a time. The answers go into the same boxes the other pages
//! show, so whoever answers them learns what those boxes are for.

use crate::app::{App, Field};
use crate::editor::Editor;
use crate::explain::hear;
use crate::pages::{SING, Sing};
use decks_core::words::{self, BAND, Part, QUESTIONS, SHAPES, SOUNDS, SUNG, Tricky};
use decks_core::{Fault, Level, Origin};

pub const STEPS: [&str; 11] =
    ["MUSIC", "FEELING", "INSTRUMENTS", "VOICE", "LANGUAGE", "LEAVE OUT", "SHAPE", "DIRECTIONS", "WORDS", "TRICKY WORDS", "MAKE IT"];
const VOICE: usize = 3;
pub const AVOID: usize = 5;
pub const SHAPE: usize = 6;
pub const DIRECTIONS: usize = 7;
pub const WORDS: usize = 8;
pub const TRICKY: usize = 9;
pub const LAST: usize = 10;
/// The letters Suno takes for the sound. The only end to how many layers there can be.
pub const LETTERS: usize = 1000;
/// The words of a question that are on show at once.
pub const SHEET: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Guide {
    Step(usize),
    Back,
    Next,
    /// A word of this question, and the word in front of it.
    What(usize),
    How(usize),
    /// The next words of this question, where there are more than fit.
    More,
    /// Leave it to luck.
    Any,
    Layer(usize),
    Off(usize),
    Avoid(usize),
    Hear,
    Shape(usize),
    Part(usize),
    Sung(usize),
    Band(usize),
    Sound(usize),
    Sing(usize),
    /// Which tricky word, and which way to write it.
    Fix(usize, usize),
    FixOff(usize),
    Blank,
    Claude,
}

/// Everything START BLANK clears, so that it can come back.
struct Kept {
    tags: Vec<String>,
    style: String,
    avoid: Vec<String>,
    script: String,
    respell: Vec<(String, String)>,
    title: String,
    sing: Sing,
}

#[derive(Default)]
pub struct Walk {
    pub step: usize,
    /// The layer being worked on.
    pub layer: Option<usize>,
    /// Which words of the question are on show, when there are more than fit.
    pub sheet: usize,
    /// The first layer in sight, when there are very many.
    pub scroll: usize,
    pub part: usize,
    kept: Vec<Kept>,
}

impl App {
    /// The layer in hand: which, what is in front, and its word. Only if it belongs to the question on show.
    pub fn in_hand(&self) -> Option<(usize, String, String)> {
        let at = self.walk.layer?;
        let (q, how, word) = words::split(self.tags.get(at)?);
        (q == self.walk.step || q == 5).then_some((at, how, word))
    }

    pub fn song_parts(&self) -> Vec<Part> {
        words::parts(&self.script.text)
    }

    fn set_parts(&mut self, parts: &[Part]) {
        self.script.set(&words::script(parts));
        self.edited();
        self.show_part();
    }

    /// Put the words of the part in hand into their own box.
    pub fn show_part(&mut self) {
        let parts = self.song_parts();
        self.walk.part = self.walk.part.min(parts.len().saturating_sub(1));
        self.part.set(parts.get(self.walk.part).map_or("", |p| &p.body));
    }

    /// The part's own box was typed in, so the script changes with it.
    pub fn part_typed(&mut self) {
        let mut parts = self.song_parts();
        if parts.is_empty() {
            parts.push(Part { name: "Verse 1".into(), ..Part::default() });
        }
        let i = self.walk.part.min(parts.len() - 1);
        parts[i].body = self.part.text.clone();
        self.script.set(&words::script(&parts));
        if words::has_words(&self.script.text) && self.wordsmith() != Sing::Claude {
            self.sing = Sing::Mine;
        }
        self.edited();
    }

    /// One more layer. Those that are there stay.
    fn lay(&mut self, phrase: String) {
        if let Some(at) = self.tags.iter().position(|t| *t == phrase) {
            self.walk.layer = Some(at);
            return;
        }
        let mut tags = self.tags.clone();
        // Somebody sings, or nobody does.
        if phrase == "no vocals" {
            tags.retain(|t| words::split(t).0 != VOICE);
        } else if words::split(&phrase).0 == VOICE {
            tags.retain(|t| t != "no vocals");
        }
        tags.push(phrase);
        if self.put(tags) {
            self.walk.layer = Some(self.tags.len() - 1);
        }
    }

    /// These are the layers now, if Suno's box has room for them.
    fn put(&mut self, tags: Vec<String>) -> bool {
        if words::style(&tags, &self.style.text).chars().count() > LETTERS {
            self.fault(Fault::deck("Suno takes 1000 letters for the sound, and they are used up. Take a layer away with its X first"));
            return false;
        }
        let silent = |t: &[String]| t.iter().any(|t| t == "no vocals");
        if silent(&tags) {
            self.sing = Sing::Nobody;
        } else if silent(&self.tags) && self.sing == Sing::Nobody {
            self.sing = Sing::Suno;
        }
        self.tags = tags;
        self.edited();
        true
    }

    /// How many sheets of words this question has.
    pub fn sheets(&self) -> usize {
        QUESTIONS.get(self.walk.step).map_or(1, |q| q.what.len().div_ceil(SHEET))
    }

    fn step_to(&mut self, step: usize) {
        (self.walk.step, self.walk.sheet) = (step.min(LAST), 0);
        self.own.set("");
        (self.focus, self.armed) = (None, false);
        // Coming back to a question means going on with its answer.
        self.walk.layer = if step < 5 { self.tags.iter().rposition(|t| words::split(t).0 == step) } else { None };
        self.show_part();
    }

    /// The person's own songs with this word in their style that can be played here for nothing.
    pub fn alike(&self) -> Vec<&decks_core::library::Song> {
        let Some((_, _, word)) = self.in_hand() else { return vec![] };
        let word = word.strip_prefix("sung in ").unwrap_or(&word).to_lowercase();
        self.library.songs.iter().filter(|s| hear(self, s) != "1 DL" && s.style.to_lowercase().contains(&word)).collect()
    }

    pub fn tricky(&self) -> Vec<Tricky> {
        let mut all = words::tricky(&self.script.text);
        // What was fixed by hand is on the list as well.
        for (w, to) in &self.respell {
            if !all.iter().any(|t| t.0.eq_ignore_ascii_case(w)) {
                all.insert(0, (w.clone(), vec![(to.clone(), "your own".into())]));
            }
        }
        all
    }

    pub fn respelled(&self, word: &str) -> Option<&str> {
        self.respell.iter().find(|r| r.0.eq_ignore_ascii_case(word)).map(|r| r.1.as_str())
    }

    /// ENTER in the box for a word of one's own.
    pub fn own_word(&mut self) {
        let text = self.own.text.trim().to_string();
        if text.is_empty() {
            return;
        }
        match self.walk.step {
            0..5 => text.split(',').map(str::trim).filter(|t| !t.is_empty()).for_each(|t| self.lay(t.into())),
            AVOID if self.avoid.contains(&text) => {}
            AVOID => {
                self.avoid.push(text);
                self.edited();
            }
            TRICKY => match text.split_once('=') {
                Some((a, b)) if !a.trim().is_empty() && !b.trim().is_empty() => {
                    let (a, b) = (a.trim().to_string(), b.trim().to_string());
                    self.respell.retain(|r| !r.0.eq_ignore_ascii_case(&a));
                    self.respell.push((a, b));
                    self.edited();
                }
                _ => return self.fault(Fault::deck("Write the word, an equals sign, and how it sounds. For example: Linux = Linnux")),
            },
            _ => {}
        }
        self.own.set("");
    }

    pub fn guide(&mut self, g: Guide) {
        match g {
            Guide::Step(i) => {
                if self.page != crate::pages::Page::Guide {
                    self.turn(crate::pages::Page::Guide);
                }
                self.step_to(i);
            }
            Guide::Back => self.step_to(self.walk.step.saturating_sub(1)),
            Guide::Next => {
                // Nothing to spell when the words aren't here.
                let skip = self.walk.step == WORDS && !self.words_here();
                self.step_to(self.walk.step + if skip { 2 } else { 1 });
            }
            Guide::What(i) => {
                let Some((word, _)) = QUESTIONS.get(self.walk.step).and_then(|q| q.what.get(i)) else { return };
                match self.tags.iter().position(|t| words::split(t).2 == *word && words::split(t).0 == self.walk.step) {
                    // The same one again takes it away.
                    Some(at) => self.guide(Guide::Off(at)),
                    None => self.lay((*word).into()),
                }
            }
            Guide::How(i) => {
                let Some(how) = QUESTIONS.get(self.walk.step).and_then(|q| q.how.get(i)) else { return };
                match self.in_hand() {
                    Some((at, h, w)) => {
                        let mut tags = self.tags.clone();
                        tags[at] = if h == *how { w } else { format!("{how} {w}") };
                        self.put(tags);
                    }
                    None => self.fault(Fault::deck("Press a word above first. Then this goes in front of it")),
                }
            }
            Guide::More => self.walk.sheet = (self.walk.sheet + 1) % self.sheets(),
            Guide::Any => {
                let Some(q) = QUESTIONS.get(self.walk.step) else { return };
                let luck = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos() as usize / 1000);
                // Never silence, and never a language nobody asked for.
                let there = |w: &str| w == "no vocals" || self.tags.iter().any(|t| words::split(t).2 == w);
                let new: Vec<usize> = (0..if q.layer == "LANGUAGE" { 1 } else { q.what.len() }).filter(|i| !there(q.what[*i].0)).collect();
                let Some(at) = new.get(luck % new.len().max(1)).copied() else { return };
                let word = q.what[at].0;
                self.walk.sheet = at / SHEET;
                let how = q.how[luck / 97 % q.how.len()];
                if q.layer == "LANGUAGE" || how.split(' ').any(|h| word.contains(h)) {
                    self.lay(word.into())
                } else {
                    self.lay(format!("{how} {word}"))
                }
            }
            Guide::Layer(i) => {
                let Some(t) = self.tags.get(i) else { return };
                let (q, _, word) = words::split(t);
                if q < 5 && q != self.walk.step {
                    self.step_to(q);
                }
                if let Some(at) = QUESTIONS.get(q).and_then(|q| q.what.iter().position(|w| w.0 == word)) {
                    self.walk.sheet = at / SHEET;
                }
                self.walk.layer = Some(i);
            }
            Guide::Off(i) => {
                if i < self.tags.len() {
                    let mut tags = self.tags.clone();
                    tags.remove(i);
                    self.walk.layer = None;
                    self.put(tags);
                }
            }
            Guide::Avoid(i) => {
                let word = QUESTIONS[AVOID].what[i].0;
                match self.avoid.iter().position(|a| a == word) {
                    Some(at) => drop(self.avoid.remove(at)),
                    None => self.avoid.push(word.into()),
                }
                self.edited();
            }
            Guide::Hear => {
                if self.player.as_ref().is_some_and(|p| p.deck == 2) {
                    self.player = None;
                    return;
                }
                let all: Vec<String> = self.alike().iter().map(|s| s.id.clone()).collect();
                // A different one each time.
                let at = self.song.as_ref().and_then(|s| all.iter().position(|a| a == s)).map_or(0, |i| i + 1);
                let Some(id) = all.get(at % all.len().max(1)) else {
                    return self.fault(Fault::deck("None of the songs you can play here has this word in its style"));
                };
                let title = self.library.get(id).map(|s| s.title.clone()).unwrap_or_default();
                self.song = Some(id.clone());
                self.say(Origin::Deck, Level::Info, format!("One of yours with this in its style: \"{title}\""));
                self.play_song();
                self.active = 4;
            }
            Guide::Shape(i) => {
                let new = words::reshape(&self.script.text, SHAPES[i].2);
                self.script.set(&new);
                self.walk.part = 0;
                self.edited();
                self.show_part();
            }
            Guide::Part(i) => {
                self.walk.part = i;
                self.show_part();
            }
            Guide::Sung(_) | Guide::Band(_) | Guide::Sound(_) => {
                let mut parts = self.song_parts();
                let at = self.walk.part;
                let Some(p) = parts.get_mut(at).filter(|p| !p.name.is_empty()) else {
                    return self.fault(Fault::deck("Pick a shape first, in the step before this one. Then each part can have its own directions"));
                };
                match g {
                    Guide::Sound(i) => {
                        let cue = format!("[{}]", SOUNDS[i]);
                        if p.body.lines().any(|l| l.trim() == cue) {
                            p.body = p.body.lines().filter(|l| l.trim() != cue).collect::<Vec<_>>().join("\n");
                        } else {
                            p.body = format!("{cue}\n{}", p.body);
                        }
                    }
                    _ => {
                        let word = match g {
                            Guide::Sung(i) => SUNG[i],
                            Guide::Band(i) => BAND[i],
                            _ => return,
                        };
                        match p.how.iter().position(|h| h == word) {
                            Some(i) => drop(p.how.remove(i)),
                            None => p.how.push(word.into()),
                        }
                    }
                }
                self.set_parts(&parts);
            }
            Guide::Sing(i) => {
                self.sing = SING[i].0;
                self.armed = false;
                if self.sing == Sing::Mine {
                    self.focus = Some(Field::Part);
                } else if self.sing == Sing::Claude {
                    self.focus = Some(Field::Idea);
                }
            }
            Guide::Fix(i, j) => {
                let Some((word, ways)) = self.tricky().into_iter().nth(i) else { return };
                let Some((to, _)) = ways.into_iter().nth(j) else { return };
                let was = self.respelled(&word) == Some(&to);
                self.respell.retain(|r| !r.0.eq_ignore_ascii_case(&word));
                if !was {
                    self.respell.push((word, to));
                }
                self.edited();
            }
            Guide::FixOff(i) => {
                if let Some((word, _)) = self.tricky().get(i) {
                    self.respell.retain(|r| !r.0.eq_ignore_ascii_case(word));
                    self.edited();
                }
            }
            Guide::Blank => {
                // The key brings the last one back only while there is nothing here to lose.
                let back = self.can_unblank();
                let now = Kept {
                    tags: std::mem::take(&mut self.tags),
                    style: std::mem::take(&mut self.style.text),
                    avoid: std::mem::take(&mut self.avoid),
                    script: std::mem::take(&mut self.script.text),
                    respell: std::mem::take(&mut self.respell),
                    title: std::mem::take(&mut self.title.text),
                    sing: std::mem::replace(&mut self.sing, Sing::Suno),
                };
                if let Some(k) = if back { self.walk.kept.pop() } else { None } {
                    (self.tags, self.avoid, self.respell, self.sing) = (k.tags, k.avoid, k.respell, k.sing);
                    (self.style, self.script, self.title) = (Editor::line(&k.style), Editor::page(&k.script), Editor::line(&k.title));
                } else {
                    (self.style, self.script, self.title) = (Editor::line(""), Editor::page(""), Editor::line(""));
                    self.walk.kept.push(now);
                }
                self.edited();
                self.step_to(0);
            }
            Guide::Claude => {
                let shape = if self.song_parts().is_empty() {
                    "Use a simple shape: verse, chorus, verse, chorus."
                } else {
                    "Keep the parts and directions that are there."
                };
                self.copying = Some(format!(
                    "Please write the words for my song on the deck. Look at it with deck_status first. {shape} Ask me one short question about what the song is about, then write the words into the script with deck_write. Short lines, plain words."
                ));
                self.say(Origin::Deck, Level::Good, "Copied. Paste it to Claude, and the words appear here when it has written them");
            }
        }
    }

    /// Nothing is worth keeping, or it has just been put away.
    pub fn can_unblank(&self) -> bool {
        !self.walk.kept.is_empty() && self.nothing_yet()
    }

    pub fn nothing_yet(&self) -> bool {
        self.tags.is_empty() && self.style.text.trim().is_empty() && self.script.text.trim().is_empty() && self.avoid.is_empty()
    }

    pub fn guide_next(&self) -> (usize, String) {
        let s = self.walk.step;
        let sound = !self.style_text().is_empty();
        let text = match s {
            0 if !sound => "Press the kind of music you want. You can't get this wrong: everything can be changed.".into(),
            0..5 if self.in_hand().is_some() => {
                let (_, h, w) = self.in_hand().unwrap_or_default();
                let more = if h.is_empty() && !QUESTIONS[s].how.is_empty() {
                    format!("What kind of {w}? Or press more words, as many as you like. Then NEXT.")
                } else {
                    format!("\"{h} {w}\". Press more words, as many as you like, or NEXT.").replace("\" ", "\"")
                };
                if s == 0 { format!("{more} This is already enough to make a song.") } else { more }
            }
            0..5 => format!("{} Press as many as you like, or press NEXT and it is decided for you.", QUESTIONS[s].ask),
            AVOID => "Press what you don't want to hear, or press NEXT.".into(),
            SHAPE if self.song_parts().is_empty() => {
                "Press a shape. SIMPLE SONG is a good first one. Or press NEXT and it is decided for you.".into()
            }
            SHAPE => "The parts are on the right now. Press NEXT to say how each one should sound.".into(),
            DIRECTIONS => "Pick a part, then press how it should sound. One or two for each part is plenty. Or press NEXT.".into(),
            WORDS if self.sing == Sing::Mine => "Write one part at a time. Then press NEXT.".into(),
            WORDS if self.wordsmith() == Sing::Claude => self.ideas_next(),
            WORDS => "Who writes the words? Press one, then NEXT.".into(),
            TRICKY => "Suno may sing these wrong. Press the way that is right, or press NEXT.".into(),
            _ if !self.by_suno() => return (1, self.write_next().1),
            _ => return (1, self.make_next()),
        };
        (1, text)
    }

    fn make_next(&self) -> String {
        match self.recipe() {
            Some(Err((_, need))) => need,
            _ if self.armed => "Unlocked for one go. Press the second key to send it, or the first to lock it again.".into(),
            _ if self.busy() => "Suno is making it. In a minute or two it is at the top of MY SONGS.".into(),
            _ => "Look at what Suno will be told, and what it costs. Then press UNLOCK, and the key after it.".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Act;
    use crate::pages::Page;

    fn app() -> App {
        let mut a = App::new("/nonexistent".into(), std::sync::Arc::new(|_| {}));
        a.library = Default::default();
        a.act(Act::Page(Page::Guide));
        a
    }

    fn press(a: &mut App, word: &str) {
        let q = &QUESTIONS[a.walk.step];
        match q.what.iter().position(|w| w.0 == word) {
            Some(i) => a.guide(Guide::What(i)),
            None => a.guide(Guide::How(q.how.iter().position(|h| *h == word).unwrap())),
        }
    }

    #[test]
    fn every_word_adds_and_the_same_one_again_takes_it_away() {
        let mut a = app();
        press(&mut a, "slow");
        assert!(a.tags.is_empty(), "nothing to put it in front of");
        press(&mut a, "blues");
        press(&mut a, "slow");
        press(&mut a, "folk");
        assert_eq!(a.tags, ["slow blues", "folk"], "another word is one more");
        a.guide(Guide::Step(2));
        press(&mut a, "cello");
        press(&mut a, "mournful");
        press(&mut a, "piano");
        assert_eq!(a.style_text(), "slow blues, folk, mournful cello, piano");
        a.guide(Guide::Layer(2));
        press(&mut a, "mournful");
        assert_eq!(a.tags[2], "cello", "one from before is changed by its layer");
        press(&mut a, "cello");
        assert_eq!(a.tags, ["slow blues", "folk", "piano"]);
        a.own.set("nose flute, musical saw");
        a.own_word();
        assert_eq!(a.style_text(), "slow blues, folk, piano, nose flute, musical saw");
        a.guide(Guide::Step(3));
        press(&mut a, "duet");
        press(&mut a, "no vocals");
        assert_eq!((a.sing, a.tags.contains(&"duet".into())), (Sing::Nobody, false));
        press(&mut a, "raspy");
        assert_eq!((a.sing, a.tags.contains(&"no vocals".into())), (Sing::Suno, false), "somebody sings after all");
    }

    #[test]
    fn a_song_has_as_many_instruments_as_one_wants() {
        let mut a = app();
        a.guide(Guide::Step(2));
        let all = QUESTIONS[2].what;
        for i in 0..40 {
            a.guide(Guide::What(i));
        }
        assert_eq!(a.tags.len(), 40);
        assert!(all[..40].iter().all(|w| a.style_text().contains(w.0)));
        // Every sheet, and round again.
        assert_eq!(a.sheets(), 4);
        (0..4).for_each(|_| a.guide(Guide::More));
        assert_eq!((a.walk.sheet, a.tags.len()), (0, 40));
        a.guide(Guide::Layer(30));
        assert_eq!(a.walk.sheet, 1, "its word is in sight");
        // Only Suno's own box ends it, and says so.
        (40..all.len()).for_each(|i| a.guide(Guide::What(i)));
        assert!(a.tags.len() > 60 && a.style_text().len() <= LETTERS, "{}", a.tags.len());
    }

    #[test]
    fn the_other_pages_show_the_same_song() {
        let mut a = app();
        a.guide(Guide::Shape(0));
        a.guide(Guide::Part(1));
        a.guide(Guide::Sung(0));
        a.guide(Guide::Sound(0));
        a.guide(Guide::Step(WORDS));
        a.part.set(&format!("{}\nHello there", a.part.text));
        a.part_typed();
        assert!(a.script.text.contains("[Verse 1: whispered]\n[Crowd cheering]\nHello there\n"), "{}", a.script.text);
        assert_eq!(a.sing, Sing::Mine);
        a.act(Act::Page(Page::Make));
        a.script.set("[Verse 1]\nChanged there\n");
        a.act(Act::Page(Page::Guide));
        assert_eq!(a.part.text, "Changed there");
        a.guide(Guide::Sound(0));
        a.guide(Guide::Sound(0));
        assert_eq!(a.script.text, "[Verse 1]\nChanged there\n");
    }

    #[test]
    fn starting_blank_can_be_taken_back() {
        let mut a = app();
        press(&mut a, "blues");
        a.script.set("[Verse 1]\nmine\n");
        a.guide(Guide::Blank);
        assert!(a.nothing_yet() && a.can_unblank());
        a.guide(Guide::Blank);
        assert_eq!((a.tags[0].as_str(), a.script.text.as_str()), ("blues", "[Verse 1]\nmine\n"));
        assert!(!a.can_unblank());
    }

    #[test]
    fn a_tricky_word_is_fixed_for_suno_only() {
        let mut a = app();
        a.script.set("[Verse 1]\nI read Linux\n");
        a.guide(Guide::Step(TRICKY));
        a.guide(Guide::Fix(0, 0));
        a.own.set("Linux = Linnux");
        a.own_word();
        assert_eq!(a.sung_script(), "[Verse 1]\nI red Linnux\n");
        assert!(a.script.text.contains("read Linux"));
        assert_eq!(a.tricky().len(), 2);
        a.guide(Guide::FixOff(0));
        assert_eq!(a.respell.len(), 1);
    }

    #[test]
    fn a_new_song_is_never_thrown_away_for_an_old_one() {
        let mut a = App::new("/nonexistent".into(), std::sync::Arc::new(|_| {}));
        a.script.set("the first");
        a.guide(Guide::Blank);
        a.script.set("the second");
        a.guide(Guide::Blank);
        assert_eq!(a.script.text, "", "it clears, as it says");
        a.guide(Guide::Blank);
        assert_eq!(a.script.text, "the second");
    }
}
