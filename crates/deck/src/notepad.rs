//! The notepad: tabs to write down what comes to mind. It belongs to the person and not to a project, so it
//! is the same wherever the desk is open. Everything is saved while it is typed, and what is closed is kept.

use crate::app::{Act, App, Field};
use crate::desk::{Desk, Look, Tone, Widget, cut, key};
use crate::editor::Editor;
use crate::pages::Page;
use crate::paint::{Face, Fonts, Rect, ink};
use decks_core::Fault;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Np {
    New,
    /// One of those that are shown.
    Tab(usize),
    /// Further left or right in the row of tabs.
    Turn(bool),
    /// The tab itself goes left or right.
    Shift(bool),
    Mark(usize),
    /// Into the words of the song.
    Words,
    /// On the stack of ideas that Claude writes from.
    Stack,
    Copy,
    Close,
    Back,
}

pub const MARKS: [&str; 6] = ["Verse", "Hook", "Bridge", "Ad-lib", "Intro", "Outro"];
/// How many tabs there is room for.
const SHOWN: usize = 7;

/// How a note is written down.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Note {
    id: u64,
    name: String,
    text: String,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    open: Vec<Note>,
    at: usize,
    closed: Vec<Note>,
}

#[derive(Clone, Debug)]
pub struct Tab {
    id: u64,
    pub name: Editor,
    pub text: Editor,
}

impl Tab {
    fn new(n: Note) -> Tab {
        Tab { id: n.id, name: Editor::line(&n.name), text: Editor::page(&n.text) }
    }

    fn note(&self) -> Note {
        Note { id: self.id, name: self.name.text.clone(), text: self.text.text.clone() }
    }

    fn empty(&self) -> bool {
        self.name.text.trim().is_empty() && self.text.text.trim().is_empty()
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    /// Its name, or what it begins with.
    pub fn title(&self) -> String {
        let first = |t: &str| t.lines().map(str::trim).find(|l| !l.is_empty()).map(String::from);
        first(&self.name.text).or_else(|| first(&self.text.text)).unwrap_or_else(|| "NEW".into())
    }
}

pub struct Notepad {
    pub tabs: Vec<Tab>,
    pub at: usize,
    closed: Vec<Note>,
    file: Option<PathBuf>,
    /// What the file was like when it was last seen.
    seen: Option<SystemTime>,
    dirty: Option<Instant>,
    /// The page before this one.
    pub back: Page,
}

fn fresh() -> Note {
    let id = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
    Note { id, ..Note::default() }
}

fn read(file: &Path) -> Result<Option<Kept>, Fault> {
    match std::fs::read(file) {
        Ok(b) => serde_json::from_slice(&b).map(Some).map_err(|e| Fault::deck(format!("{}: {e}", file.display()))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Fault::deck(format!("{}: {e}", file.display()))),
    }
}

impl Default for Notepad {
    fn default() -> Notepad {
        Notepad { tabs: vec![Tab::new(fresh())], at: 0, closed: vec![], file: None, seen: None, dirty: None, back: Page::Start }
    }
}

impl Notepad {
    /// Where the notes are. Without it nothing is written down.
    pub fn open(&mut self, file: PathBuf) -> Result<(), Fault> {
        self.file = Some(file.clone());
        let r = self.look();
        if r.is_err() {
            // It can't be read, and it must not be written over.
            let aside = file.with_extension(format!("{}.unread", fresh().id));
            if std::fs::rename(&file, &aside).is_err() {
                self.file = None;
            }
        }
        r
    }

    fn time(&self) -> Option<SystemTime> {
        std::fs::metadata(self.file.as_ref()?).and_then(|m| m.modified()).ok()
    }

    /// Read it again if another desk wrote in it.
    fn look(&mut self) -> Result<(), Fault> {
        let Some(file) = &self.file else { return Ok(()) };
        let time = self.time();
        if self.dirty.is_some() || time.is_none() || time == self.seen {
            return Ok(());
        }
        if let Some(k) = read(file)? {
            let open: Vec<Tab> = k.open.into_iter().map(Tab::new).collect();
            if !open.is_empty() {
                (self.at, self.tabs) = (k.at.min(open.len() - 1), open);
            }
            self.closed = k.closed;
        }
        self.seen = time;
        Ok(())
    }

    pub fn touched(&mut self) {
        self.dirty.get_or_insert_with(Instant::now);
    }

    pub fn saved(&self) -> bool {
        self.dirty.is_none()
    }

    pub fn save(&mut self) -> Result<(), Fault> {
        let Some(file) = self.file.clone().filter(|_| self.dirty.is_some()) else { return Ok(()) };
        // What another desk wrote meanwhile isn't lost: notes unknown here are added, and where both
        // wrote in the same one, the other's words are kept with the closed ones.
        if self.time() != self.seen
            && let Some(k) = read(&file)?
        {
            for n in k.open.into_iter().chain(k.closed) {
                let own = self.tabs.iter().find(|t| t.id == n.id).map(Tab::note).or_else(|| self.closed.iter().find(|c| c.id == n.id).cloned());
                match own {
                    None => self.closed.push(n),
                    Some(o) if !o.text.contains(n.text.trim()) => self.closed.push(Note { id: fresh().id, ..n }),
                    Some(_) => {}
                }
            }
        }
        let k = Kept { open: self.tabs.iter().map(Tab::note).collect(), at: self.at, closed: self.closed.clone() };
        let bad = |e: std::io::Error| Fault::deck(format!("The notepad can't be saved: {e}"));
        if let Some(d) = file.parent() {
            std::fs::create_dir_all(d).map_err(bad)?;
        }
        // All of it or nothing, even if the power goes.
        let new = file.with_extension("new");
        let mut f = std::fs::File::create(&new).map_err(bad)?;
        std::io::Write::write_all(&mut f, &serde_json::to_vec_pretty(&k).unwrap_or_default()).map_err(bad)?;
        f.sync_all().map_err(bad)?;
        std::fs::rename(&new, &file).map_err(bad)?;
        (self.dirty, self.seen) = (None, self.time());
        Ok(())
    }

    fn close(&mut self) {
        let t = self.tabs.remove(self.at);
        if !t.empty() {
            self.closed.push(t.note());
        }
        if self.tabs.is_empty() {
            self.tabs.push(Tab::new(fresh()));
        }
        self.at = self.at.min(self.tabs.len() - 1);
    }

    /// The first tab that is shown.
    fn first(&self) -> usize {
        if self.tabs.len() <= SHOWN { 0 } else { self.at.saturating_sub(SHOWN / 2).min(self.tabs.len() - SHOWN) }
    }

    pub fn demo(&mut self) {
        let note = |id, name: &str, text: &str| Tab::new(Note { id, name: name.into(), text: text.into() });
        self.tabs = vec![
            note(
                1,
                "Cold harbour",
                "[Verse]\nCold harbour, warm light in the window\nI count every wave that the wind throws\n\n[Hook]\nHold on, hold on, the tide comes in slow\n",
            ),
            note(2, "", "a beat like a slow train, far away"),
            note(3, "One-liners", "I don't chase the clock, I wind it\n"),
        ];
        self.at = 0;
        self.closed = vec![Note { id: 4, ..Default::default() }];
    }
}

impl App {
    /// Between the notepad and the page before it.
    pub fn flip_notes(&mut self) {
        let to = if self.page == Page::Notepad { self.notepad.back } else { Page::Notepad };
        self.turn(to);
    }

    /// The page is turned.
    pub fn notes_turned(&mut self, from: Page, to: Page) {
        if to == Page::Notepad {
            if from != to {
                self.notepad.back = from;
            }
            if let Err(f) = self.notepad.look() {
                self.fault(f);
            }
            // One can write at once.
            self.focus = Some(Field::Note);
        } else if from == Page::Notepad {
            self.save_notes();
        }
    }

    pub fn save_notes(&mut self) {
        if let Err(f) = self.notepad.save() {
            // Not every moment again.
            self.notepad.dirty = Some(Instant::now() + Duration::from_secs(20));
            self.fault(f);
        }
    }

    pub fn tick_notes(&mut self) {
        if self.notepad.dirty.is_some_and(|t| t.elapsed() > Duration::from_secs(1)) {
            self.save_notes();
        }
    }

    pub fn note(&mut self, a: Np) {
        let n = &mut self.notepad;
        let last = n.tabs.len() - 1;
        match a {
            Np::New => {
                // One that is still empty will do.
                n.at = n.tabs.iter().position(Tab::empty).unwrap_or_else(|| {
                    n.tabs.push(Tab::new(fresh()));
                    n.tabs.len() - 1
                });
            }
            Np::Tab(i) => n.at = (n.first() + i).min(last),
            Np::Turn(on) => n.at = (n.at + if on { 1 } else { last }) % (last + 1),
            Np::Shift(on) => {
                let to = if on { (n.at + 1).min(last) } else { n.at.saturating_sub(1) };
                n.tabs.swap(n.at, to);
                n.at = to;
            }
            Np::Mark(i) => {
                let e = &mut n.tabs[n.at].text;
                let start = e.selection().start;
                let lead = if start == 0 || e.text[..start].ends_with('\n') { "" } else { "\n" };
                e.insert(&format!("{lead}[{}]\n", MARKS[i.min(5)]));
            }
            Np::Words => {
                let e = &n.tabs[n.at].text;
                let some = if e.selection().is_empty() { e.text.trim() } else { e.selected().trim() }.to_string();
                if some.is_empty() {
                    return self.fault(Fault::deck("There is nothing in this note yet"));
                }
                let end = self.script.text.len();
                (self.script.at, self.script.anchor) = (end, end);
                let lead = if self.script.text.trim().is_empty() { "" } else { "\n\n" };
                self.script.insert(&format!("{lead}{some}\n"));
                self.edited();
                self.sing = crate::pages::Sing::Mine;
                self.turn(Page::Make);
                return self.deck_says("Your lines are at the end of the words of the song. The note stays as it is");
            }
            Np::Stack => {
                let e = &n.tabs[n.at].text;
                let some = if e.selection().is_empty() { e.text.trim() } else { e.selected().trim() }.to_string();
                return self.stack(&some);
            }
            // The window has the clipboard.
            Np::Copy => {}
            Np::Close => n.close(),
            Np::Back => {
                let Some(old) = n.closed.pop() else { return };
                n.tabs.push(Tab::new(old));
                n.at = n.tabs.len() - 1;
            }
        }
        self.notepad.touched();
        self.focus = Some(Field::Note);
    }

    pub fn note_text(&self) -> String {
        let e = &self.notepad.tabs[self.notepad.at].text;
        if e.selection().is_empty() { e.text.clone() } else { e.selected().into() }
    }
}

pub fn about(app: &App, a: Np) -> String {
    match a {
        Np::New => "A new tab. CTRL+T does the same.".into(),
        Np::Tab(i) => {
            let n = &app.notepad;
            format!("Opens \"{}\".", n.tabs.get(n.first() + i).map_or("it".into(), Tab::title))
        }
        Np::Turn(on) => format!("The {} tab. CTRL+TAB goes on to the next.", if on { "next" } else { "previous" }),
        Np::Shift(on) => format!("Moves this tab to the {}.", if on { "right" } else { "left" }),
        Np::Mark(i) => format!("Writes [{}] where you are, so you can tell the parts apart. Suno understands it too.", MARKS[i.min(5)]),
        Np::Words => "Adds what you marked, or the whole note, to the words on MAKE A SONG. Nothing is sent.".into(),
        Np::Stack => "Puts what you marked, or the whole note, on the stack of ideas on MAKE A SONG. Claude writes from those when you say so, and nothing else of your notes goes anywhere.".into(),
        Np::Copy => "Copies what you marked, or the whole note, to paste it anywhere.".into(),
        Np::Close => "Closes this tab. What is in it is kept, and OPEN THE LAST CLOSED brings it back.".into(),
        Np::Back => "Brings back the tab that was closed last, with all that was in it.".into(),
    }
}

impl Desk {
    pub fn notepad(&self, app: &App, fonts: &Fonts, [mut r, mut side]: [Rect; 2], out: &mut Vec<Widget>) {
        let n = &app.notepad;
        let tab = &n.tabs[n.at];
        let mut put = |at: Rect, a, label: &str, lit, tone, dead| out.push(key(at.inset(2.0), Act::Note(a), label, lit, tone, dead));
        let mut row = r.top(38.0);
        put(row.right(row.w * 0.1), Np::New, "+ NEW", false, Tone::Amber, false);
        if n.tabs.len() > SHOWN {
            put(row.left(36.0), Np::Turn(false), "<", false, Tone::Green, false);
            put(row.right(36.0), Np::Turn(true), ">", false, Tone::Green, false);
        }
        for (i, t) in n.tabs.iter().enumerate().skip(n.first()).take(SHOWN) {
            put(row.cell(i - n.first(), SHOWN, 1), Np::Tab(i - n.first()), &cut(&t.title().to_uppercase(), 15), i == n.at, Tone::Green, false);
        }
        let h = 38.0;
        put(side.top(h), Np::Words, "ADD TO THE SONG'S WORDS", false, Tone::Blue, tab.text.text.trim().is_empty());
        let mut row = side.top(h);
        put(row.left(row.w * 0.36), Np::Copy, "COPY", false, Tone::Green, tab.text.text.is_empty());
        put(row, Np::Stack, "ONTO THE IDEA STACK", false, Tone::Blue, tab.text.text.trim().is_empty());
        side.top(8.0);
        let marks = side.top(h * 3.0);
        for (i, m) in MARKS.iter().enumerate() {
            put(marks.cell(i, 2, 3), Np::Mark(i), &m.to_uppercase(), false, Tone::Green, false);
        }
        side.top(8.0);
        let row = side.top(h);
        put(row.cell(0, 2, 1), Np::Shift(false), "< MOVE TAB", false, Tone::Green, n.at == 0);
        put(row.cell(1, 2, 1), Np::Shift(true), "MOVE TAB >", false, Tone::Green, n.at + 1 == n.tabs.len());
        put(side.top(h), Np::Close, "CLOSE THIS TAB", false, Tone::Green, n.tabs.len() == 1 && tab.empty());
        put(side.top(h), Np::Back, "OPEN THE LAST CLOSED", false, Tone::Green, n.closed.is_empty());
        side.top(6.0);
        let text = if n.saved() { "All of it is saved." } else { "Saving.." };
        let text =
            format!("{text} Everything is saved while you type, and is the same in every project. F3 brings you here from any page, and back.");
        out.push(Widget { at: side, act: Act::Nothing, look: Look::Words { text, face: Face::Text, size: 14.0, color: ink::DIM, middle: false } });
        r.top(3.0);
        out.push(self.text(r.top(34.0), Field::NoteName, &tab.name, app.focus == Some(Field::NoteName), "A name for it, if you like", fonts));
        r.top(4.0);
        let hint = "Write down whatever comes to you. A line, a rhyme, half an idea.";
        out.push(self.text(r, Field::Note, &tab.text, app.focus == Some(Field::Note), hint, fonts));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_that_is_written_down_is_ever_lost() {
        let dir = std::env::temp_dir().join(format!("decks-notes-{}", std::process::id()));
        let file = dir.join("notepad.json");
        let app = || {
            let mut a = App::new("/nonexistent".into(), std::sync::Arc::new(|_| {}));
            a.notepad.open(file.clone()).unwrap();
            a
        };
        let mut a = app();
        a.turn(Page::Notepad);
        assert_eq!(a.focus, Some(Field::Note));
        a.field(Field::Note).insert("a line at three in the night");
        a.notepad.touched();
        a.note(Np::New);
        a.field(Field::Note).insert("second");
        a.field(Field::NoteName).insert("Hooks");
        a.notepad.touched();
        a.flip_notes();
        assert!(a.notepad.saved() && a.page != Page::Notepad);
        // The desk is closed and opened again.
        let mut b = app();
        let titles = |a: &App| a.notepad.tabs.iter().map(Tab::title).collect::<Vec<_>>();
        assert_eq!((titles(&b), b.notepad.at), (vec!["a line at three in the night".into(), "Hooks".into()], 1));
        // A closed one comes back, also later.
        b.note(Np::Close);
        b.save_notes();
        let mut b = app();
        assert_eq!(titles(&b).len(), 1);
        b.note(Np::Back);
        assert_eq!(b.field(Field::Note).text, "second");
        b.save_notes();
        // Two desks write at the same time.
        let mut c = app();
        std::thread::sleep(Duration::from_millis(20));
        b.note(Np::New);
        b.field(Field::Note).insert("from one");
        b.save_notes();
        c.note(Np::New);
        c.field(Field::Note).insert("from the other");
        c.save_notes();
        let all = std::fs::read_to_string(&file).unwrap();
        assert!(["from one", "from the other", "second", "three in the night"].iter().all(|t| all.contains(t)), "{all}");
        // Into the song, after what is there.
        c.script.set("[Intro]");
        c.note(Np::Words);
        assert_eq!((c.script.text.as_str(), c.page), ("[Intro]\n\nfrom the other\n", Page::Make));
        // A file that can't be read is put aside and not written over.
        std::fs::write(&file, "{ not notes").unwrap();
        let mut d = App::new("/nonexistent".into(), std::sync::Arc::new(|_| {}));
        assert!(d.notepad.open(file.clone()).is_err());
        assert!(std::fs::read_dir(&dir).unwrap().flatten().any(|f| std::fs::read_to_string(f.path()).unwrap() == "{ not notes"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
