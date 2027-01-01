//! Claude Code itself, running inside the desk. What it writes goes through a terminal that has no
//! window of its own; `talk_desk.rs` shows it. Nothing here can arm or send anything.

use crate::app::{App, Event, Post};
use crate::pages::Page;
use alacritty_terminal::Term;
use alacritty_terminal::event::{Event as Said, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Config, TermMode, viewport_to_point};
use alacritty_terminal::tty::{self, Options, Shell};
use decks_core::{Fault, Level, Origin};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use winit::keyboard::{Key, ModifiersState, NamedKey};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Talk {
    New,
    /// The last talk in this folder.
    Last,
    /// Claude shows the older ones and the person picks.
    Older,
    /// Another folder for Claude to work in, and back to the deck's own.
    Folder,
    Home,
    /// Where one reads and types.
    Screen,
}

/// What the terminal tells the desk. The number says which talk it was: an old one may still speak.
#[derive(Debug)]
pub enum TalkNews {
    Wake,
    Bell,
    Copy(String),
    Over(usize, Option<String>),
}

#[derive(Clone)]
pub struct Ear {
    post: Post,
    number: usize,
    to: Arc<OnceLock<EventLoopSender>>,
    /// Something new is on the screen and the desk was told. Once is enough until it has looked.
    told: Arc<AtomicBool>,
    failed: Arc<Mutex<Option<String>>>,
}

impl EventListener for Ear {
    fn send_event(&self, e: Said) {
        let back = |t: String| self.to.get().map(|to| to.send(Msg::Input(t.into_bytes().into())));
        let news = match e {
            Said::Wakeup if !self.told.swap(true, Relaxed) => TalkNews::Wake,
            Said::Bell => TalkNews::Bell,
            Said::ClipboardStore(_, t) => TalkNews::Copy(t),
            Said::PtyWrite(t) => return drop(back(t)),
            // Claude asks how dark the paper is, to choose its colours.
            Said::ColorRequest(i, say) => {
                let (r, g, b) = crate::talk_desk::asked(i);
                return drop(back(say(alacritty_terminal::vte::ansi::Rgb { r, g, b })));
            }
            Said::ChildExit(s) if !s.success() => {
                *self.failed.lock().unwrap_or_else(|e| e.into_inner()) = Some(s.to_string());
                return;
            }
            Said::Exit => TalkNews::Over(self.number, self.failed.lock().unwrap_or_else(|e| e.into_inner()).take()),
            _ => return,
        };
        (self.post)(Event::Talk(news));
    }
}

struct Size(usize, usize);

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.1
    }
    fn screen_lines(&self) -> usize {
        self.1
    }
    fn columns(&self) -> usize {
        self.0
    }
}

pub struct Running {
    pub term: Arc<FairMutex<Term<Ear>>>,
    ear: Ear,
    size: Cell<(usize, usize)>,
}

#[derive(Default)]
pub struct Talking {
    pub run: Option<Running>,
    count: usize,
    /// Claude rang while another page was open.
    pub calls: bool,
    /// The page to go back to.
    back: Page,
}

/// Where Claude Code is. A desk that was opened from the menu doesn't know every place the person's
/// own terminal does.
pub fn find() -> Option<PathBuf> {
    let (home, path) = (std::env::var_os("HOME").unwrap_or_default(), std::env::var_os("PATH").unwrap_or_default());
    program(home.as_ref(), &path)
}

fn program(home: &Path, path: &std::ffi::OsStr) -> Option<PathBuf> {
    let known: Vec<PathBuf> = std::env::split_paths(path).collect();
    let more = [home.join(".local/bin"), home.join(".claude/local"), "/usr/local/bin".into(), home.join(".npm-global/bin")];
    known.into_iter().chain(more).map(|d| d.join("claude")).find(|p| p.is_file())
}

/// What must not be handed on when the desk itself was opened by a Claude: that one's own marks,
/// or the new one takes itself for a part of it.
pub fn marks(names: impl Iterator<Item = String>) -> Vec<String> {
    let all: Vec<String> = names.collect();
    let inside = all.iter().any(|n| n == "CLAUDECODE");
    all.into_iter().filter(|n| inside && (n == "CLAUDECODE" || n.starts_with("CLAUDE_"))).collect()
}

impl Running {
    /// A screen with nobody behind it yet.
    fn screen(post: Post, number: usize) -> Running {
        let ear = Ear { post, number, to: Arc::default(), told: Arc::default(), failed: Arc::default() };
        let size = (120, 30);
        let term = Term::new(Config::default(), &Size(size.0, size.1), ear.clone());
        Running { term: Arc::new(FairMutex::new(term)), ear, size: Cell::new(size) }
    }

    fn start(post: Post, number: usize, claude: &Path, args: &[&str], folder: &Path, deck: &Path) -> std::io::Result<Running> {
        let me = Running::screen(post, number);
        let mut all: Vec<String> = Vec::new();
        for n in marks(std::env::vars_os().filter_map(|v| v.0.into_string().ok())) {
            all.extend(["-u".into(), n]);
        }
        all.push(claude.to_string_lossy().into_owned());
        all.extend(args.iter().map(|a| a.to_string()));
        let mut env = std::collections::HashMap::from([
            ("TERM".to_string(), "xterm-256color".to_string()),
            ("COLORTERM".into(), "truecolor".into()),
            ("TERM_PROGRAM".into(), "sue-no-decks".into()),
            // Whatever folder Claude works in, its hands reach this desk.
            (decks_link::DESK.into(), deck.to_string_lossy().into_owned()),
        ]);
        // The plugin starts this program by its name.
        let path = std::env::var_os("PATH").unwrap_or_default();
        let near = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
        let known: Vec<PathBuf> = std::env::split_paths(&path).collect();
        let more = claude.parent().map(Path::to_path_buf).into_iter().chain(near).filter(|d| !known.contains(d));
        if let Ok(p) = std::env::join_paths(known.iter().cloned().chain(more)) {
            env.insert("PATH".into(), p.to_string_lossy().into_owned());
        }
        let how = Options { shell: Some(Shell::new("env".into(), all)), working_directory: Some(folder.into()), drain_on_exit: true, env };
        let pty = tty::new(&how, me.window(), 0)?;
        let run = EventLoop::new(me.term.clone(), me.ear.clone(), pty, true, false)?;
        let _ = me.ear.to.set(run.channel());
        run.spawn();
        Ok(me)
    }

    fn window(&self) -> WindowSize {
        let (c, r) = self.size.get();
        WindowSize { num_lines: r as u16, num_cols: c as u16, cell_width: 8, cell_height: 16 }
    }

    /// The desk has room for this much. It is called for every picture, and mostly nothing changed.
    pub fn fit(&self, cols: usize, rows: usize) {
        let new = (cols.max(20), rows.max(4));
        if self.size.replace(new) == new {
            return;
        }
        self.term.lock().resize(Size(new.0, new.1));
        self.tell(Msg::Resize(self.window()));
    }

    fn tell(&self, m: Msg) {
        if let Some(to) = self.ear.to.get() {
            let _ = to.send(m);
        }
    }

    pub fn looked(&self) {
        self.ear.told.store(false, Relaxed);
    }

    pub fn send(&self, bytes: Vec<u8>) {
        if bytes.is_empty() {
            return;
        }
        {
            let mut t = self.term.lock();
            t.selection = None;
            t.scroll_display(Scroll::Bottom);
        }
        self.tell(Msg::Input(bytes.into()));
    }

    /// Text from somewhere else. It is marked as pasted, so that Claude doesn't take the end of a
    /// line for ENTER, and it can't take the mark off itself.
    pub fn paste(&self, text: &str) {
        let text: String = text.replace("\r\n", "\n").chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect();
        let marked = self.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        self.send(if marked { format!("\x1b[200~{text}\x1b[201~") } else { text.replace('\n', "\r") }.into_bytes());
    }

    pub fn app_cursor(&self) -> bool {
        self.term.lock().mode().contains(TermMode::APP_CURSOR)
    }

    /// Whether Claude follows the mouse itself.
    pub fn follows(&self) -> bool {
        self.term.lock().mode().intersects(TermMode::MOUSE_MODE)
    }

    /// Button 0 is the left one, 32 is a move with it down, 64 and 65 are the wheel.
    pub fn mouse(&self, button: u8, (col, row): (usize, usize), down: bool) {
        let mode = *self.term.lock().mode();
        if button == 32 && !mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION) {
            return;
        }
        if mode.contains(TermMode::SGR_MOUSE) {
            let end = if down { 'M' } else { 'm' };
            self.tell(Msg::Input(format!("\x1b[<{button};{};{}{end}", col + 1, row + 1).into_bytes().into()));
        }
    }

    pub fn wheel(&self, lines: i32, at: (usize, usize)) {
        let mode = *self.term.lock().mode();
        if mode.intersects(TermMode::MOUSE_MODE) {
            for _ in 0..lines.unsigned_abs() {
                self.mouse(if lines > 0 { 64 } else { 65 }, at, true);
            }
        } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
            let key: &[u8] = if lines > 0 { b"\x1b[A" } else { b"\x1b[B" };
            self.tell(Msg::Input(key.repeat(lines.unsigned_abs() as usize).into()));
        } else {
            self.term.lock().scroll_display(Scroll::Delta(lines));
        }
    }

    /// Mark text with the mouse: where it begins, then where the hand is.
    pub fn mark(&self, (col, row): (usize, usize), right: bool, begin: Option<SelectionType>) {
        let mut t = self.term.lock();
        let p = viewport_to_point(t.grid().display_offset(), Point::new(row, Column(col)));
        let side = if right { Side::Right } else { Side::Left };
        match (begin, &mut t.selection) {
            (Some(kind), s) => *s = Some(Selection::new(kind, p, side)),
            (None, Some(s)) => s.update(p, side),
            _ => {}
        }
    }

    /// The text that is marked. Taking it takes the mark away.
    pub fn marked(&self) -> Option<String> {
        let mut t = self.term.lock();
        let text = t.selection_to_string().filter(|s| !s.is_empty());
        t.selection = None;
        text
    }

    fn last_words(&self) -> String {
        let t = self.term.lock();
        let end = Point::new(Line(t.screen_lines() as i32 - 1), t.last_column());
        let all = t.bounds_to_string(Point::new(Line(0), Column(0)), end);
        all.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("").to_string()
    }

    fn show(&self, text: &str) {
        let mut p: alacritty_terminal::vte::ansi::Processor = Default::default();
        p.advance(&mut *self.term.lock(), text.as_bytes());
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.tell(Msg::Shutdown);
    }
}

/// What a key says to a program in a terminal.
pub fn code(key: &Key, typed: Option<&str>, m: ModifiersState, app_cursor: bool) -> Vec<u8> {
    let (ctrl, alt, shift) = (m.control_key(), m.alt_key(), m.shift_key());
    let held = 1 + u8::from(shift) + 2 * u8::from(alt) + 4 * u8::from(ctrl);
    let esc = |b: &[u8]| if alt { [b"\x1b", b].concat() } else { b.to_vec() };
    let arrow = |c: char| match held {
        1 if app_cursor => format!("\x1bO{c}"),
        1 => format!("\x1b[{c}"),
        n => format!("\x1b[1;{n}{c}"),
    };
    let tilde = |n: u8| if held == 1 { format!("\x1b[{n}~") } else { format!("\x1b[{n};{held}~") };
    let f = |c: char| if held == 1 { format!("\x1bO{c}") } else { format!("\x1b[1;{held}{c}") };
    match key {
        Key::Named(n) => match n {
            // A new line that isn't sent yet, the way Claude knows it from other terminals.
            NamedKey::Enter if shift || ctrl || alt => b"\x1b\r".to_vec(),
            NamedKey::Enter => b"\r".to_vec(),
            NamedKey::Tab if shift => b"\x1b[Z".to_vec(),
            NamedKey::Tab => b"\t".to_vec(),
            NamedKey::Escape => b"\x1b".to_vec(),
            NamedKey::Backspace if ctrl => b"\x17".to_vec(),
            NamedKey::Backspace => esc(b"\x7f"),
            NamedKey::Space if ctrl => vec![0],
            NamedKey::Space => esc(b" "),
            NamedKey::ArrowUp => arrow('A').into(),
            NamedKey::ArrowDown => arrow('B').into(),
            NamedKey::ArrowRight => arrow('C').into(),
            NamedKey::ArrowLeft => arrow('D').into(),
            NamedKey::Home => arrow('H').into(),
            NamedKey::End => arrow('F').into(),
            NamedKey::Insert => tilde(2).into(),
            NamedKey::Delete => tilde(3).into(),
            NamedKey::PageUp => tilde(5).into(),
            NamedKey::PageDown => tilde(6).into(),
            NamedKey::F1 => f('P').into(),
            NamedKey::F3 => f('R').into(),
            NamedKey::F4 => f('S').into(),
            NamedKey::F5 => tilde(15).into(),
            NamedKey::F6 => tilde(17).into(),
            NamedKey::F7 => tilde(18).into(),
            NamedKey::F8 => tilde(19).into(),
            NamedKey::F9 => tilde(20).into(),
            NamedKey::F10 => tilde(21).into(),
            NamedKey::F11 => tilde(23).into(),
            NamedKey::F12 => tilde(24).into(),
            _ => Vec::new(),
        },
        Key::Character(c) if ctrl => match c.to_lowercase().bytes().next() {
            Some(b @ (b'a'..=b'z' | b'[' | b'\\' | b']' | b'^' | b'_')) => esc(&[b & 0x1f]),
            Some(b'/' | b'-') => esc(&[0x1f]),
            _ => Vec::new(),
        },
        Key::Character(c) => esc(typed.unwrap_or(c).as_bytes()),
        // A letter that was put together from two keys.
        _ => typed.map(|t| t.as_bytes().to_vec()).unwrap_or_default(),
    }
}

pub fn about(app: &App, t: Talk) -> String {
    let at = app.talk_folder().display().to_string();
    match t {
        Talk::New => format!("Starts Claude Code here, in {at}. It uses your own Claude account, and it can see and work this desk."),
        Talk::Last => format!("Goes on with the last talk you had in {at}, wherever you had it."),
        Talk::Older => format!("Shows every talk you had in {at}. Pick one with the arrow keys and ENTER."),
        Talk::Folder => "Another folder for Claude to work in. The deck stays where it is.".into(),
        Talk::Home => "Claude works in the deck's own folder again.".into(),
        Talk::Screen => {
            "This is Claude Code. Type, and ENTER sends. Drag to mark text, CTRL+C copies it, CTRL+V pastes. F2 goes to your music and back.".into()
        }
    }
}

impl App {
    /// The folder Claude works in.
    pub fn talk_folder(&self) -> PathBuf {
        let Some(p) = &self.project else { return self.folder.clone() };
        p.prefs.claude.clone().filter(|f| f.is_dir()).unwrap_or_else(|| p.root.clone())
    }

    pub fn talk_next(&self) -> String {
        if self.talking.run.is_some() {
            "Write to Claude below. It keeps working while you are on another page. F2 goes to your music and back.".into()
        } else {
            "Claude Code can sit in here with you. Start a new talk, or go on with one you had.".into()
        }
    }

    /// Between Claude and the page before it.
    pub fn flip(&mut self) {
        let to = if self.page == Page::Claude { self.talking.back } else { Page::Claude };
        self.turn(to);
    }

    /// The page is being turned from this one.
    pub fn talk_turned(&mut self, from: Page, to: Page) {
        if to == Page::Claude {
            self.talking.calls = false;
            if from != Page::Claude {
                self.talking.back = from;
            }
        }
    }

    pub fn talk(&mut self, t: Talk) {
        let args: &[&str] = match t {
            Talk::New => &[],
            Talk::Last => &["--continue"],
            Talk::Older => &["--resume"],
            Talk::Folder => return self.pick(crate::app::Pick::Talk),
            Talk::Home => return self.talk_in(None),
            Talk::Screen => return,
        };
        if self.talking.run.is_some() {
            return;
        }
        let Some(p) = &self.project else { return };
        let Some(claude) = find() else {
            return self.fault(Fault::deck("Claude Code isn't on this computer. How to get it: https://claude.com/claude-code"));
        };
        self.talking.count += 1;
        match Running::start(self.post.clone(), self.talking.count, &claude, args, &self.talk_folder(), &p.root) {
            Ok(r) => (self.talking.run, self.hover) = (Some(r), None),
            Err(e) => self.fault(Fault::deck(format!("Claude Code didn't start: {e}"))),
        }
    }

    pub fn talk_in(&mut self, folder: Option<PathBuf>) {
        if let Some(p) = &mut self.project {
            p.prefs.claude = folder.filter(|f| *f != p.root);
            self.changed.get_or_insert_with(std::time::Instant::now);
        }
    }

    pub fn talk_news(&mut self, n: TalkNews) {
        match n {
            TalkNews::Wake => {
                if let Some(r) = &self.talking.run {
                    r.looked();
                }
            }
            TalkNews::Bell => self.talking.calls = self.page != Page::Claude,
            TalkNews::Copy(t) => self.copying = Some(t),
            TalkNews::Over(n, _) if n != self.talking.count => {}
            TalkNews::Over(_, failed) => {
                let Some(r) = self.talking.run.take() else { return };
                self.talking.calls = false;
                match failed {
                    Some(how) => {
                        let why = r.last_words();
                        let why = if why.is_empty() { how } else { why };
                        self.fault(Fault::deck(format!("Claude Code stopped. The last thing it said: {why}")));
                    }
                    None => self.say(Origin::Deck, Level::Info, "Claude Code has finished. GO ON picks the talk up again."),
                }
            }
        }
    }

    /// A talk that never took place, for a picture of the page.
    pub fn talk_demo(&mut self) {
        let r = Running::screen(self.post.clone(), 0);
        r.show(DEMO);
        self.talking.run = Some(r);
    }
}

const DEMO: &str = "\r\n\x1b[38;2;215;119;87m ▐▛███▜▌\x1b[0m   \x1b[1mClaude Code\x1b[0m\r\n\x1b[38;2;215;119;87m▝▜█████▛▘\x1b[0m  \x1b[2m~/music/cold-harbour\x1b[0m\r\n\x1b[38;2;215;119;87m  ▘▘ ▝▝\x1b[0m\r\n\r\n\
\x1b[48;2;55;55;55m❯ the second verse is weaker than the first. can you hear why?                    \x1b[0m\r\n\r\n\
⏺ I looked at the words and at what is on deck A.\r\n\r\n\
\x1b[38;2;78;186;101m⏺\x1b[0m \x1b[1mdeck\x1b[0m - deck_status (MCP)\r\n  ⎿  2 decks, 8 songs, script: Cold Harbour\r\n\r\n\
⏺ The first verse has a \x1b[1mcrane\x1b[0m and a \x1b[1mpilot house\x1b[0m: things one can see. The second only says how it feels.\r\n  I would give it one thing to look at, and keep the last line as it is:\r\n\r\n\
\x1b[48;2;34;92;43m    The tide clock on the harbour wall                    \x1b[0m\r\n\x1b[48;2;34;92;43m    has said a quarter past since spring                  \x1b[0m\r\n\r\n\
\x1b[38;2;215;119;87m✻ Listening…\x1b[0m \x1b[2m(esc to interrupt)\x1b[0m\r\n\r\n\
\x1b[2m╭────────────────────────────────────────────────────────────────────────────────╮\x1b[0m\r\n\x1b[2m│\x1b[0m ❯ put it in the script, and play me the chorus after it                        \x1b[2m│\x1b[0m\r\n\x1b[2m╰────────────────────────────────────────────────────────────────────────────────╯\x1b[0m\x1b[A\x1b[25D";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_say_what_a_terminal_says() {
        let none = ModifiersState::empty();
        let (ctrl, shift, alt) = (ModifiersState::CONTROL, ModifiersState::SHIFT, ModifiersState::ALT);
        let c = |s: &str| Key::Character(s.into());
        assert_eq!(code(&c("é"), Some("é"), none, false), "é".as_bytes());
        assert_eq!(code(&c("c"), Some("\u{3}"), ctrl, false), [3]);
        assert_eq!(code(&c("b"), Some("b"), alt, false), b"\x1bb");
        assert_eq!(code(&Key::Named(NamedKey::Enter), Some("\r"), none, false), b"\r");
        assert_eq!(code(&Key::Named(NamedKey::Enter), Some("\r"), shift, false), b"\x1b\r");
        assert_eq!(code(&Key::Named(NamedKey::Tab), None, shift, false), b"\x1b[Z");
        assert_eq!(code(&Key::Named(NamedKey::ArrowUp), None, none, true), b"\x1bOA");
        assert_eq!(code(&Key::Named(NamedKey::ArrowLeft), None, ctrl, false), b"\x1b[1;5D");
        assert!(code(&Key::Named(NamedKey::Shift), None, shift, false).is_empty());
    }

    #[test]
    fn claude_is_found_where_a_menu_would_not_look() {
        let home = std::env::temp_dir().join(format!("talk-{}", std::process::id()));
        let at = home.join(".local/bin/claude");
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, "").unwrap();
        assert_eq!(program(&home, "/nowhere:/nothing".as_ref()), Some(at));
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_desk_opened_by_claude_does_not_hand_its_marks_on() {
        let names = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>().into_iter();
        assert!(marks(names(&["PATH", "CLAUDE_CODE_USE_BEDROCK"])).is_empty(), "what a person set stays");
        assert_eq!(marks(names(&["PATH", "CLAUDECODE", "CLAUDE_CODE_SESSION_ID"])), ["CLAUDECODE", "CLAUDE_CODE_SESSION_ID"]);
    }

    #[test]
    fn a_program_is_heard_answered_and_seen_to_end() {
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = Mutex::new(tx);
        let post: Post = Arc::new(move |e| drop(tx.lock().unwrap().send(e)));
        let here = std::env::temp_dir();
        let r = Running::start(post, 7, Path::new("sh"), &["-c", "read x; echo heard $x in $SUE_NO_DECKS_DESK; exit 3"], &here, Path::new("/a/deck"))
            .unwrap();
        r.fit(60, 10);
        r.paste("a\x1b[201~b\n");
        loop {
            match rx.recv_timeout(std::time::Duration::from_secs(10)).expect("it never ended") {
                Event::Talk(TalkNews::Over(n, failed)) => break assert!(n == 7 && failed.is_some()),
                Event::Talk(_) => r.looked(),
                _ => panic!("something else"),
            }
        }
        assert_eq!(r.last_words(), "heard a[201~b in /a/deck");
        r.mark((0, 1), false, Some(SelectionType::Semantic));
        assert_eq!(r.marked().as_deref(), Some("heard"));
        assert_eq!(r.marked(), None);
    }
}
