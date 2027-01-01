//! Sue-No-Decks: one window, everything on it. See `sue-no-decks --help`.

mod apart;
mod apart_desk;
mod app;
mod bench;
mod bench_desk;
mod booth;
mod booth_desk;
mod casting;
mod casting_desk;
mod charts;
mod charts_desk;
mod desk;
mod ear;
mod editor;
mod explain;
mod flow;
mod guide;
mod guide_desk;
mod install;
mod jam;
mod jam_desk;
mod levels;
mod levels_desk;
mod like;
mod like_desk;
mod loops_desk;
mod maker;
mod material;
mod mixer;
mod mixer_desk;
mod notepad;
mod pace;
mod pages;
mod paint;
mod patterns;
mod plug;
mod plug_desk;
mod records;
mod records_desk;
mod rolo;
mod songbook;
mod sound;
mod speakers;
mod stomp;
mod stomp_desk;
mod strip;
mod studio;
mod suno;
mod talk;
mod talk_desk;
mod tour;
mod tracks;
mod tracks_desk;
mod update;

use apart::Apart;
use app::{Act, App, Event, Field, KNOBS, Op, Post};
use decks_core::Fault;
use decks_core::project::Window as Size;
use desk::{Desk, Widget};
use editor::Go;
use paint::{Fonts, Painter, Rect};
use std::cell::Cell;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use stomp::Stomp;
use talk::Talk;
use tiny_skia::Pixmap;
use tracks::Tk;
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{CursorIcon, Icon, UserAttentionType, Window, WindowId};

const HELP: &str = "\
Sue-No-Decks: a one-window audio desk for Suno

  sue-no-decks                    open the desk for the folder you are in
  sue-no-decks --project FOLDER   open it for another folder
  sue-no-decks replay SHEET.json [FOLDER]
                                play a song again on recorded instruments (docs/song-sheet.md)
  sue-no-decks music update       get the list of your own music from your music player
  sue-no-decks music WORDS        look something up in it
  sue-no-decks patterns SONG [--mine]
                                take a song apart: beats, fills, riffs, and single sounds. SONG is
                                an audio file, a song sheet, or a folder that is already split.
                                --mine says that it is your own song
  sue-no-decks pattern FILE.txt [--move N] [--music KIND] [--style NAME] [--effects NAME] [--pressure N] [--hand NAME] [--turn N]
                                make sound, tab, sheet music and MIDI of a pattern you changed.
                                --style says how it is played: JAZZ, ROMANTIC, STRAIGHT.. or ALL.
                                --effects is a set (DUB, BIG HALL, DRY..) a list: ECHO 3, HALL 2, or pedals: VERMIN 7 4 > MARTIAL LAW (in quotes)
  sue-no-decks remix SONG FOLDER [--music KIND] [--style NAME] [--effects NAME] [--pressure N] [--hand NAME] [--turn N]
                                swap every instrument for one from your sounds
  sue-no-decks script SONG [NEW.txt] [--time 6/8] [--mend] [--music KIND]
                                write a song down note by note, as text you can change (docs/song-script.md).
                                SONG is a song sheet, a split folder, or a script. --mend puts
                                right what is surely a mistake, --time gives it another time
  sue-no-decks check SCRIPT.txt   hold the score against the rules of music
  sue-no-decks regenerate SCRIPT.txt FOLDER
                                play the song as the script has it now
  sue-no-decks player NAME FOLDER --what TEXT
                                put a new version of a player on the page PLAYERS, to be judged there
  sue-no-decks chart SONG.MG1 [OUT.wav] [--feel SWING|BOSSA|BALLAD|STRAIGHT|CALM] [--up N] [--rounds N] [--bpm N] [--no-tune]
                                the chords of a Band-in-a-Box song, and the desk's band playing it
  sue-no-decks rap VOICE.wav OUT.wav [--beat FILE] [--at SECONDS] [--lead NAME] [--chorus NAME].. [--behind WORDS].. [--where INTRO]
                                a voice made into many, over a beat, with sounds behind it (the page RAP BOOTH)
  sue-no-decks songbook FOLDER.. TO [--execute]
                                sort chord charts and guitar tabs by artist, for the page SONGBOOK
  sue-no-decks install            put it in your applications menu
  sue-no-decks mcp                the desk as an MCP server, for Claude Code
  sue-no-decks statusline         a Claude Code status line that also feeds the desk's gauges
  sue-no-decks --snapshot FILE    draw the desk to a PNG without opening a window
             [--size WxH] [--demo] [--page 0-20] [--step 0-10]
  sue-no-decks --icon FILE        write the icon as a PNG
  sue-no-decks --version
";

/// Between two pictures while something moves.
const FRAME: Duration = Duration::from_millis(33);
const SETTLE: Duration = Duration::from_millis(120);
/// How long a key stays down at least.
const TAP: Duration = Duration::from_millis(110);

/// What is on the screen, kept so that only what changed is drawn.
struct View {
    desk: Desk,
    back: Pixmap,
    wall: Pixmap,
    frame: Pixmap,
    shown: Vec<Widget>,
    gate: bool,
    page: pages::Page,
    /// Whether that page has its other division.
    tall: bool,
    /// The key that is held down, by its place.
    down: Option<Rect>,
    kept: Vec<((pages::Page, bool), Pixmap)>,
}

type Patch = (u32, u32, u32, u32);

impl View {
    /// What the view before this one had worked out and still holds is taken over from it.
    fn new(app: &App, fonts: &Fonts, w: u32, h: u32, was: Option<View>) -> Option<View> {
        fonts.tidy();
        let mut desk = Desk::new(w, h, app.page);
        let (mut wall, mut frame, mut kept) = (None, None, Vec::new());
        if let Some(v) = was {
            desk.peaks = v.desk.peaks;
            if (v.back.width(), v.back.height()) == (w, h) {
                frame = Some(v.frame);
                wall = Some(v.wall).filter(|_| v.desk.scale == desk.scale);
                // The plates of the last few pages, for going to and fro.
                if !v.gate && app.project.is_some() {
                    kept = v.kept;
                    kept.retain(|k| k.0 != (v.page, v.tall));
                    kept.insert(0, ((v.page, v.tall), v.back));
                    kept.truncate(4);
                }
            }
        }
        let wall = match wall {
            Some(x) => x,
            None => desk.wall(Pixmap::new(w, h)?, fonts),
        };
        let back = match kept.iter().position(|k| k.0 == (app.page, desk::tall(app))) {
            Some(i) => kept.remove(i).1,
            None => desk.chrome(app, wall.clone(), fonts),
        };
        // The old picture stays until the new one is drawn over it.
        let frame = frame.unwrap_or_else(|| back.clone());
        Some(View {
            desk,
            frame,
            back,
            wall,
            shown: Vec::new(),
            gate: app.project.is_none(),
            page: app.page,
            tall: desk::tall(app),
            down: None,
            kept,
        })
    }

    /// Bring the frame up to date. `None` means all of it changed.
    fn update(&mut self, app: &App, fonts: &Fonts, down: Option<Rect>) -> Option<Vec<Patch>> {
        let next = self.desk.widgets(app, fonts);
        let same = next.len() == self.shown.len() && next.iter().zip(&self.shown).all(|(a, b)| a.at == b.at);
        if !same {
            self.frame.data_mut().copy_from_slice(self.back.data());
            self.shown.clear();
        }
        let size = (self.frame.width(), self.frame.height());
        let mut changed = Vec::new();
        for (i, w) in next.iter().enumerate() {
            let (held, was) = (down == Some(w.at), self.down == Some(w.at));
            if held == was && self.shown.get(i).is_some_and(|s| s.look == w.look) {
                continue;
            }
            let (x, y, pw, ph) = self.desk.pixels(w, size);
            let Some(rect) = tiny_skia::IntRect::from_xywh(x as i32, y as i32, pw, ph) else { continue };
            let Some(part) = self.back.clone_rect(rect) else { continue };
            let mut p = Painter::new(part, fonts, self.desk.scale, (x as f32, y as f32));
            self.desk.draw(app, w, &mut p);
            if held {
                desk::pushed(&mut p, w.at);
            }
            p.onto(&mut self.frame);
            changed.push((x, y, pw, ph));
        }
        (self.shown, self.down) = (next, down);
        same.then_some(changed)
    }
}

enum Drag {
    None,
    Text(Field),
    /// Which deck, and where the mouse went down, on the desk and in the sound.
    Wave(usize, f32, usize),
    Knob(usize, f32, f32),
    /// Whose speed, where the mouse went down, and where the dial was. A slider has its room instead.
    Speed(usize, f32, f32),
    Slide(usize, Rect),
    /// Which pad, and where the mouse went down.
    Pad(usize, (f32, f32)),
    /// Which block, how far into it the hand is, and whether it holds the edge.
    Block(usize, f32, bool),
    /// Which box and dial, where the mouse went down, and where the dial was.
    Dial(usize, usize, f32, f32),
    /// A clip on a track: which, how far into it the hand is, whether it holds the edge, where the
    /// mouse went down, and the table before, until it has moved.
    Clip(usize, f32, bool, (f32, f32), Option<Box<decks_core::tracks::Table>>),
    /// Picked sounds on their way to the tracks.
    Sounds((f32, f32), bool),
    /// How loud a track is.
    Level(usize, Rect),
    /// A dial of a plugin.
    Plug(usize, Rect),
    /// How loud a part of the rap is.
    Booth(usize, Rect),
    Wild(Rect),
    Like(Rect),
    Fader(usize, Rect),
    Pan(usize, Rect),
    /// A stretch to hear again and again, from here.
    Round(Rect, f32, f32),
    /// The stage, where the mouse went down, and whether it is still there.
    Stage(Rect, (f32, f32), bool),
    /// Text in the talk with Claude is being marked.
    Mark,
    /// Claude follows the mouse itself.
    Follow,
}

struct Shell {
    app: App,
    fonts: Fonts,
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    view: Option<View>,
    mouse: (f32, f32),
    keys: ModifiersState,
    drag: Drag,
    clicked: Option<(Instant, Act, (f32, f32))>,
    clipboard: Option<arboard::Clipboard>,
    /// The key that was pressed, when, and whether the hand is still on it.
    down: Option<(Rect, Instant, bool)>,
    launched: bool,
    /// When the window last changed size, until the desk has been redrawn for it.
    resized: Option<Instant>,
    /// The size the surface was last given. A window that is snapped to the edge of the screen and
    /// back has its old size again, and the surface doesn't.
    surfaced: (u32, u32),
    next: Option<Instant>,
    /// Set when the deck itself asked to draw. A request without it comes from the screen, which
    /// has lost the picture: the window was minimised or covered.
    asked: Cell<bool>,
    fatal: Option<String>,
    /// Somebody is being shown around.
    tour: Option<tour::Tour>,
}

impl Shell {
    fn redraw(&self) {
        if let Some(w) = &self.window {
            self.asked.set(true);
            w.request_redraw();
        }
    }

    fn show_around(&mut self) {
        if self.app.project.is_none() || self.tour.is_some() {
            return;
        }
        if self.app.recorder.is_some() {
            return self.app.fault(Fault::deck("Recording. Stop that first"));
        }
        self.tour = Some(tour::Tour::new(self.app.page));
        self.redraw();
    }

    fn tour_go(&mut self, g: tour::Go) {
        if self.tour.as_mut().is_some_and(|t| !t.go(g)) {
            self.tour_over();
        }
        self.redraw();
    }

    fn tour_over(&mut self) {
        self.tour = None;
        (self.app.hover, self.down) = (None, None);
        self.redraw();
        self.asked.set(false); // draw all of it: the pointer was over it
    }

    fn paint(&mut self) -> Result<(), String> {
        let lost = !self.asked.replace(false);
        let (Some(window), Some(surface)) = (&self.window, &mut self.surface) else { return Ok(()) };
        let size = window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else { return Ok(()) };
        let app = self.tour.as_ref().map_or(&self.app, |t| &t.app);
        let (page, tall) = (app.page, desk::tall(app));
        let stale = self.view.as_ref().is_none_or(|v| {
            (v.frame.width(), v.frame.height()) != (w.get(), h.get()) || v.gate != self.app.project.is_none() || v.page != page || v.tall != tall
        });
        let other = self.surfaced != (w.get(), h.get());
        if other {
            surface.resize(w, h).map_err(|e| e.to_string())?;
            self.surfaced = (w.get(), h.get());
        }
        // While the edge is being dragged the last picture is stretched, which keeps up with the
        // hand. The desk is drawn again, sharp, as soon as the size settles.
        if stale
            && self.resized.is_some_and(|t| t.elapsed() < SETTLE)
            && let Some(v) = &self.view
        {
            let mut out = surface.buffer_mut().map_err(|e| e.to_string())?;
            let (fw, fh) = (v.frame.width() as usize, v.frame.height() as usize);
            let (nw, nh) = (w.get() as usize, h.get() as usize);
            let across: Vec<usize> = (0..nw).map(|x| x * fw / nw * 4).collect();
            let data = v.frame.data();
            for (y, row) in out.chunks_exact_mut(nw).enumerate() {
                let line = &data[y * fh / nh * fw * 4..][..fw * 4];
                for (o, &x) in row.iter_mut().zip(&across) {
                    *o = u32::from(line[x]) << 16 | u32::from(line[x + 1]) << 8 | u32::from(line[x + 2]);
                }
            }
            return out.present().map_err(|e| e.to_string());
        }
        self.resized = None;
        if stale {
            let was = self.view.as_ref().map(|v| v.desk.scale);
            let app = self.tour.as_ref().map_or(&self.app, |t| &t.app);
            self.view = View::new(app, &self.fonts, w.get(), h.get(), self.view.take());
            // Pages have scales of their own, and the mouse hasn't moved.
            if let (Some(a), Some(b)) = (was, self.view.as_ref().map(|v| v.desk.scale)) {
                self.mouse = (self.mouse.0 * a / b, self.mouse.1 * a / b);
                self.app.hover = None;
            }
        }
        let Some(view) = &mut self.view else { return Ok(()) };
        let changed = match &self.tour {
            Some(t) => view.update(&t.app, &self.fonts, t.pushed()),
            None => view.update(&self.app, &self.fonts, self.down.map(|d| d.0)),
        };
        // The pointer and its words are over all of it, so the desk itself stays whole beneath them.
        let over = self.tour.as_mut().map(|t| {
            t.find(&view.shown);
            let mut p = Painter::new(view.frame.clone(), &self.fonts, view.desk.scale, (0.0, 0.0));
            t.draw(&mut p, &view.desk, self.mouse);
            p.pix
        });
        let mut out = surface.buffer_mut().map_err(|e| e.to_string())?;
        let whole = vec![(0, 0, w.get(), h.get())];
        // Only trust what is already in the buffer when it is the frame before this one.
        let parts = match changed {
            Some(c) if over.is_none() && !stale && !other && !lost && out.age() == 1 => c,
            _ => whole,
        };
        if parts.is_empty() {
            return Ok(());
        }
        let wide = w.get() as usize;
        let data = over.as_ref().unwrap_or(&view.frame).data();
        for &(x, y, pw, ph) in &parts {
            for row in y as usize..(y + ph) as usize {
                let (a, b) = (row * wide + x as usize, row * wide + (x + pw) as usize);
                for (o, p) in out[a..b].iter_mut().zip(data[a * 4..b * 4].chunks_exact(4)) {
                    *o = u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2]);
                }
            }
        }
        let damage: Vec<_> = parts
            .iter()
            .filter_map(|&(x, y, w, h)| Some(softbuffer::Rect { x, y, width: NonZeroU32::new(w)?, height: NonZeroU32::new(h)? }))
            .collect();
        window.pre_present_notify();
        out.present_with_damage(&damage).map_err(|e| e.to_string())?;
        if stale {
            self.launched = true;
            self.remember_size();
        }
        Ok(())
    }

    /// The size is only written down once the desk has really been on the screen.
    fn remember_size(&mut self) {
        let Some(w) = &self.window else { return };
        let screen = w.current_monitor().map_or(PhysicalSize::new(0, 0), |m| m.size());
        let s = w.inner_size();
        if screen.width == 0 || w.is_maximized() || w.fullscreen().is_some() {
            return;
        }
        let size = Some(Size { width: s.width, height: s.height, screen_width: screen.width, screen_height: screen.height });
        if self.app.config.window != size {
            self.app.config.window = size;
            if let Err(f) = self.app.config.save() {
                self.app.fault(f);
            }
        }
        if let Some(p) = &mut self.app.project
            && p.prefs.window != size
        {
            p.prefs.window = size;
            self.app.changed.get_or_insert_with(Instant::now);
        }
    }

    fn under(&self) -> Option<Widget> {
        self.view.as_ref()?.shown.iter().find(|w| w.act != Act::Nothing && w.at.has(self.mouse)).cloned().map(|mut w| {
            // A box is one picture with several things to press in it.
            if let Act::Stomp(Stomp::Box(i)) = w.act {
                let dials = self.app.board().get(i).map_or(0, |p| p.dials.len());
                w.act = Act::Stomp(stomp_desk::part(w.at, i, dials, self.mouse));
            }
            w
        })
    }

    fn field_at(&self, f: Field) -> Option<Rect> {
        self.view.as_ref()?.shown.iter().find(|w| w.act == Act::Focus(f)).map(|w| w.at)
    }

    fn letter(&mut self, f: Field) -> Option<usize> {
        let at = self.field_at(f)?;
        let mouse = self.mouse;
        Some(self.view.as_ref()?.desk.letter(at, f, self.app.field(f), mouse, &self.fonts))
    }

    fn frame_at(&self, d: usize) -> usize {
        let at = self.view.as_ref().and_then(|v| v.shown.iter().find(|w| w.act == Act::Wave(d))).map_or(Rect::default(), |w| w.at);
        let t = ((self.mouse.0 - at.x) / at.w.max(1.0)).clamp(0.0, 1.0);
        (f64::from(t) * self.app.decks[d].clip.frames.len() as f64) as usize
    }

    /// The line of the song under the mouse, and the beat. `strict` is false once a drag is going on,
    /// when a hand that slips off the side still means the nearest place.
    fn beat_at(&self, strict: bool) -> Option<(usize, f32)> {
        let v = self.view.as_ref()?;
        let rows = v.shown.iter().filter_map(|w| match w.act {
            Act::Row(i) => Some((i, w.at)),
            _ => None,
        });
        let (x, y) = self.mouse;
        let (i, r) = rows.min_by(|a, b| {
            let off = |r: &Rect| (y - r.y - r.h / 2.0).abs();
            off(&a.1).total_cmp(&off(&b.1))
        })?;
        if (y - r.y - r.h / 2.0).abs() > r.h || (strict && !r.has(self.mouse)) {
            return None;
        }
        Some((i, ((x - r.x) / r.w).clamp(0.0, 1.0) * self.app.bench.span() as f32))
    }

    /// Whole bars, or beats with SHIFT.
    fn snap(&self, beat: f32) -> usize {
        if self.keys.shift_key() { beat.round().max(0.0) as usize } else { self.app.bench.song.near(beat) }
    }

    /// How near a block's edge the mouse has to be, in beats.
    fn edge(&self) -> f32 {
        let wide = self.view.as_ref().and_then(|v| v.shown.iter().find(|w| w.act == Act::Row(0))).map_or(1.0, |w| w.at.w);
        12.0 / wide * self.app.bench.span() as f32
    }

    /// Draw it now, and not when everything else is done.
    fn show(&mut self) {
        self.asked.set(true);
        if let Err(e) = self.paint() {
            self.fatal = Some(e);
        }
    }

    fn release(&mut self) {
        if let Some(d) = &mut self.down {
            d.2 = false;
        }
        let was = std::mem::replace(&mut self.drag, Drag::None);
        if let Drag::Like(_) = was {
            self.app.like_stays();
        }
        if let Drag::Wild(_) = was {
            self.app.settings_stay();
        }
        if let Drag::Booth(..) = was {
            self.app.booth_let_go();
        }
        if let (Drag::Follow, Some((at, _)), Some(run)) = (&was, self.square(), &self.app.talking.run) {
            run.mouse(0, at, false);
        }
        if let Drag::Sounds(from, had) = was {
            let moved = (self.mouse.0 - from.0).abs() + (self.mouse.1 - from.1).abs() > 8.0;
            match self.under().map(|w| (w.act, w.at)) {
                Some((Act::Tracks(a @ (Tk::Row(_) | Tk::Times)), at)) if moved => {
                    let t = self.app.snapped(Desk::time_at(&self.app, at, self.mouse.0), self.keys.shift_key());
                    let on = match a {
                        Tk::Row(i) if self.app.tracks.table.tracks[i].stem.is_none() => tracks::Onto::Track(i),
                        _ => tracks::Onto::Own,
                    };
                    self.app.add_chosen(t, on);
                }
                // A click on one that was picked lets it go.
                Some((act @ Act::Tracks(Tk::Clip(_)), _)) if had && !moved => self.app.press(act),
                _ => {}
            }
        }
        if let Some(g) = self.app.bench.ghost.take() {
            match was {
                Drag::Pad(..) => self.app.drop_block(g, None),
                Drag::Block(i, ..) => self.app.drop_block(g, Some(i)),
                _ => {}
            }
        }
    }

    fn press(&mut self) {
        // Two quick presses: the second is meant for the page the first one opened.
        if self.view.as_ref().is_some_and(|v| v.page != self.app.page || v.tall != desk::tall(&self.app)) {
            self.show();
        }
        let Some(w) = self.under() else {
            self.app.focus = None;
            return;
        };
        let now = Instant::now();
        // Twice in one place. Two quick clicks along a wave are two clicks.
        let near = |p: (f32, f32)| (p.0 - self.mouse.0).abs() < 5.0 && (p.1 - self.mouse.1).abs() < 5.0;
        let twice = self.clicked.is_some_and(|(t, a, p)| a == w.act && near(p) && now - t < Duration::from_millis(350));
        self.clicked = Some((now, w.act, self.mouse));
        if let Some(why) = desk::dark(&self.app, &w) {
            self.app.focus = None;
            return self.app.say(decks_core::console::Origin::Deck, decks_core::console::Level::Info, why);
        }
        // First the key goes down, then it does what it says. Some of that takes a moment.
        if desk::moves(&w.look) {
            self.down = Some((w.at, now, true));
            self.show();
        }
        if !matches!(w.act, Act::Focus(_) | Act::Console) {
            self.app.focus = None;
        }
        match w.act {
            Act::Focus(f) => {
                self.app.focus = Some(f);
                let at = self.letter(f).unwrap_or(0);
                let e = self.app.field(f);
                if twice {
                    e.go(Go::WordLeft, false, 80);
                    e.go(Go::WordRight, true, 80);
                } else {
                    e.at = at;
                    if !self.keys.shift_key() {
                        e.anchor = at;
                    }
                    self.drag = Drag::Text(f);
                }
            }
            Act::Wave(d) => {
                let at = self.frame_at(d);
                self.app.active = d;
                if twice {
                    self.app.act(Act::Deck(d, Op::All));
                } else {
                    if self.keys.shift_key() {
                        let cut = self.app.decks[d].selection();
                        let from = if cut.is_empty() { self.app.line(d) } else { cut.start };
                        self.app.decks[d].mark = (from, at);
                    }
                    self.app.seek(d, at);
                    self.drag = Drag::Wave(d, self.mouse.0, at);
                }
            }
            Act::Knob(k) => {
                if twice {
                    self.turn(k, None);
                } else {
                    self.drag = Drag::Knob(k, self.mouse.1, *(KNOBS[k].get)(&mut self.app.voice));
                }
            }
            Act::Speed(d) => {
                if twice {
                    self.app.set_speed(d, 1.0);
                } else if matches!(w.look, desk::Look::Slide { .. }) {
                    let at = desk::track(w.at);
                    self.drag = Drag::Slide(d, at);
                    self.slide(d, at);
                } else {
                    self.drag = Drag::Speed(d, self.mouse.1, pace::turn(self.app.speed(d)));
                }
            }
            // The first click on a folder has opened it already. The second must not go into
            // whatever is now under the mouse.
            Act::File(i) if twice => {
                if self.app.files.picked == Some(i) {
                    self.app.act(Act::FileOpen);
                }
            }
            Act::Strip => {
                let t = ((self.mouse.0 - w.at.x) / w.at.w).clamp(0.0, 1.0);
                if let Some((_, long)) = self.app.apart.picture {
                    self.app.play_whole(t * long);
                }
            }
            Act::Apart(Apart::Loop(i)) => {
                self.app.act(w.act);
                if twice {
                    let (from, long) = loops_desk::window(&self.app);
                    let t = from + ((self.mouse.0 - w.at.x) / w.at.w).clamp(0.0, 1.0) * long;
                    if let Some(n) = loops_desk::loop_at(&self.app, i, t) {
                        self.app.act(Act::Apart(Apart::Pick(n)));
                    }
                }
            }
            Act::Grid => {
                if let Some((step, pitch)) = self.app.apart.shown().and_then(|p| apart_desk::cell(p, w.at, self.mouse)) {
                    self.app.press_step(step, pitch);
                }
            }
            Act::Stomp(Stomp::Dial(i, k)) => {
                let Some((now, new)) = self.app.board().get(i).and_then(|p| Some((*p.dials.get(k)?, p.model.dials.get(k)?.1))) else { return };
                if twice {
                    self.app.turn_dial(i, k, new, true);
                } else {
                    self.drag = Drag::Dial(i, k, self.mouse.1, now);
                }
            }
            Act::Stage => {
                if twice {
                    let r = decks_core::pedals::Rig { back: None, side: 0.0, ..self.app.rig() };
                    self.app.set_rig(r, true);
                } else if let Some(who) = stomp_desk::who_at(&self.app, w.at, self.mouse).filter(|n| *n != self.app.stomps.from) {
                    self.app.act(Act::Stomp(Stomp::From(who)));
                    self.drag = Drag::Stage(w.at, self.mouse, true);
                } else {
                    self.drag = Drag::Stage(w.at, self.mouse, true);
                }
            }
            Act::Record(records::Re::Song(_)) if twice => self.app.act(Act::Record(records::Re::Here)),
            Act::Apart(Apart::Row(_)) if twice && self.app.apart.searching() => self.app.act(Act::Apart(Apart::Take)),
            Act::Apart(Apart::Pick(_)) if twice => self.app.act(Act::Apart(Apart::Play)),
            Act::Plug(plug::Plug::Dial(i)) => {
                if twice {
                    self.app.plain_plug(i);
                } else {
                    let at = plug_desk::track(w.at);
                    self.drag = Drag::Plug(i, at);
                    self.app.turn_plug(i, (self.mouse.0 - at.x) / at.w);
                }
            }
            Act::Write(maker::Wr::Wild) => {
                let at = plug_desk::track(w.at);
                self.drag = Drag::Wild(at);
                self.app.set_wild(if twice { 0.3 } else { (self.mouse.0 - at.x) / at.w });
            }
            Act::Levels(levels::Lv::Fader(i)) => {
                let at = plug_desk::track(w.at);
                self.drag = Drag::Fader(i, at);
                self.app.set_fader(i, if twice { 1.0 / levels::Levels::most(i) } else { (self.mouse.0 - at.x) / at.w });
            }
            Act::Like(like::Li::Much) => {
                let at = plug_desk::track(w.at);
                self.drag = Drag::Like(at);
                self.app.set_like(if twice { 0.8 } else { (self.mouse.0 - at.x) / at.w });
            }
            Act::Booth(booth::Bo::Level(i)) => {
                if twice {
                    self.app.booth_plain(i);
                } else {
                    let at = plug_desk::track(w.at);
                    self.drag = Drag::Booth(i, at);
                    self.app.booth_level(i, (self.mouse.0 - at.x) / at.w);
                }
            }
            Act::Booth(booth::Bo::Lane(_)) => self.app.booth_seek((self.mouse.0 - w.at.x - 3.0) / (w.at.w - 6.0)),
            Act::Note(notepad::Np::Copy) => {
                let t = self.app.note_text();
                self.copy(t);
                self.app.press(w.act);
            }
            Act::Show => self.show_around(),
            Act::Mixer(mixer::Mx::Whole) => {
                let t = Desk::time_at(&self.app, w.at, self.mouse.0);
                self.app.go_table(t);
            }
            Act::Mixer(mixer::Mx::Pan(i)) => {
                let before = self.app.tracks.table.clone();
                self.app.keep_undo(before);
                if twice {
                    self.app.set_pan(i, 0.5);
                } else {
                    self.drag = Drag::Pan(i, w.at);
                    self.app.set_pan(i, (self.mouse.0 - w.at.x) / w.at.w);
                }
            }
            Act::Tracks(Tk::Level(i)) => {
                if twice {
                    self.app.change_table(|t| t.tracks[i].level = 0.0);
                } else {
                    let before = self.app.tracks.table.clone();
                    self.app.keep_undo(before);
                    self.drag = Drag::Level(i, w.at);
                    self.app.set_level(i, (self.mouse.0 - w.at.x) / w.at.w);
                }
            }
            Act::Tracks(Tk::Times) => {
                let t = Desk::time_at(&self.app, w.at, self.mouse.0);
                self.app.go_table(t);
                self.drag = Drag::Round(w.at, self.mouse.0, t);
            }
            Act::Tracks(Tk::Row(i)) => {
                let t = Desk::time_at(&self.app, w.at, self.mouse.0);
                let edge = 12.0 / w.at.w * self.app.tracks.shown().1;
                self.app.tracks.track = Some(i);
                self.app.tracks.piece = None;
                match self.app.tracks.under(i, t, edge) {
                    Some((k, edge)) => {
                        self.app.tracks.piece = Some(k);
                        let grab = t - self.app.tracks.table.pieces[k].at;
                        self.drag = Drag::Clip(k, grab, edge, self.mouse, Some(Box::new(self.app.tracks.table.clone())));
                    }
                    None => self.app.go_table(t),
                }
            }
            Act::Tracks(Tk::Clip(i)) => {
                // Dragging takes all that are picked along, and this one.
                let had = self.app.tracks.chosen.contains(&i);
                if !had {
                    self.app.press(w.act);
                }
                self.drag = Drag::Sounds(self.mouse, had);
            }
            Act::Pad(i) => {
                self.app.tap(i);
                if self.app.bench.song.pad(i).is_some() {
                    self.drag = Drag::Pad(i, self.mouse);
                }
            }
            Act::Ruler => {
                let t = ((self.mouse.0 - w.at.x) / w.at.w).clamp(0.0, 1.0);
                let to = self.snap(t * self.app.bench.span() as f32);
                self.app.go_to(to as f32);
            }
            Act::Row(lane) => {
                let Some((_, beat)) = self.beat_at(true) else { return };
                match self.app.bench.block(lane, beat, self.edge()) {
                    Some((i, edge)) => {
                        self.app.bench.picked = Some(i);
                        self.app.bench.held = Some(self.app.bench.song.blocks[i].pad);
                        self.drag = Drag::Block(i, beat - self.app.bench.song.blocks[i].at as f32, edge);
                    }
                    None => {
                        self.app.bench.picked = None;
                        let at = self.app.bench.song.bars(beat as usize + 1).last().copied().unwrap_or(0);
                        match self.app.bench.held.filter(|_| twice).and_then(|s| self.app.new_block(s, Some(lane), at)) {
                            Some(b) => self.app.drop_block(b, None),
                            None => self.app.go_to(at as f32),
                        }
                    }
                }
            }
            Act::Song(_) if twice && self.app.listing.is_none() => self.app.act(Act::SongPlay),
            Act::Seek => {
                let t = ((self.mouse.0 - w.at.x - 8.0) / (w.at.w - 16.0).max(1.0)).clamp(0.0, 1.0);
                self.app.jump(t);
            }
            Act::Talk(Talk::Screen) => {
                let (Some((at, right)), Some(run)) = (self.square(), &self.app.talking.run) else { return };
                if run.follows() && !self.keys.shift_key() {
                    run.mouse(0, at, true);
                    self.drag = Drag::Follow;
                } else {
                    use alacritty_terminal::selection::SelectionType::{Semantic, Simple};
                    run.mark(at, right, Some(if twice { Semantic } else { Simple }));
                    self.drag = Drag::Mark;
                }
            }
            act => self.app.press(act),
        }
        if let Some(t) = self.app.copying.take() {
            self.copy(t);
        }
    }

    /// Which letter of the talk with Claude is under the mouse, and whether it is over its right half.
    fn square(&self) -> Option<((usize, usize), bool)> {
        let v = self.view.as_ref()?;
        Some(v.desk.squares(v.desk.glass()?, &self.fonts).hit(self.mouse))
    }

    /// Keys for Claude, except the few that belong to the desk.
    fn talk_key(&mut self, key: &Key, typed: Option<&str>) {
        let Some(run) = &self.app.talking.run else { return };
        let (ctrl, shift) = (self.keys.control_key(), self.keys.shift_key());
        let letter = match key {
            Key::Character(c) if ctrl => c.to_lowercase(),
            _ => String::new(),
        };
        match (key, letter.as_str()) {
            // With nothing marked CTRL+C goes to Claude, where it stops what is going on.
            (_, "c") => match run.marked() {
                Some(t) => self.copy(t),
                None if shift => {}
                None => run.send(vec![3]),
            },
            // A picture on the clipboard isn't text, and Claude fetches that by itself.
            (_, "v") => match self.clipboard.as_mut().and_then(|c| c.get_text().ok()).filter(|t| !t.is_empty()) {
                Some(t) => run.paste(&t),
                None => run.send(vec![0x16]),
            },
            (Key::Named(n @ (NamedKey::PageUp | NamedKey::PageDown)), _) if shift => run.wheel(if *n == NamedKey::PageUp { 20 } else { -20 }, (0, 0)),
            _ => run.send(talk::code(key, typed, self.keys, run.app_cursor())),
        }
    }

    /// The slider goes where the mouse is. Close to its own speed it stops there.
    fn slide(&mut self, d: usize, at: Rect) {
        let v = pace::at_turn((self.mouse.0 - at.x) / at.w);
        self.app.set_speed(d, if (v - 1.0).abs() < 0.015 { 1.0 } else { v });
    }

    fn turn(&mut self, k: usize, to: Option<f32>) {
        let s = &KNOBS[k];
        *(s.get)(&mut self.app.voice) = to.unwrap_or(0.0).clamp(s.low, s.high);
        self.app.changed.get_or_insert_with(Instant::now);
    }

    fn moved(&mut self) {
        match self.drag {
            Drag::None => {
                let over = self.under().map(|w| w.act);
                if over != self.app.hover {
                    self.app.hover = over;
                    self.redraw();
                }
                let icon = match self.under().map(|w| w.act) {
                    Some(Act::Focus(_) | Act::Talk(Talk::Screen)) => CursorIcon::Text,
                    Some(Act::Wave(_)) => CursorIcon::Crosshair,
                    Some(Act::Knob(_)) => CursorIcon::NsResize,
                    Some(Act::Speed(_)) if self.under().is_some_and(|w| matches!(w.look, desk::Look::Slide { .. })) => CursorIcon::EwResize,
                    Some(Act::Speed(_)) => CursorIcon::NsResize,
                    Some(Act::Row(l)) => match self.beat_at(true).and_then(|(_, b)| self.app.bench.block(l, b, self.edge())) {
                        Some((_, true)) => CursorIcon::EwResize,
                        Some(_) => CursorIcon::Grab,
                        None => CursorIcon::Crosshair,
                    },
                    Some(
                        Act::Tracks(Tk::Level(_))
                        | Act::Plug(plug::Plug::Dial(_))
                        | Act::Booth(booth::Bo::Level(_))
                        | Act::Mixer(mixer::Mx::Pan(_))
                        | Act::Write(maker::Wr::Wild)
                        | Act::Like(like::Li::Much)
                        | Act::Levels(levels::Lv::Fader(_)),
                    ) => CursorIcon::EwResize,
                    Some(Act::Tracks(Tk::Row(i))) => {
                        let at = self.under().map_or(Rect::default(), |w| w.at);
                        let edge = 12.0 / at.w.max(1.0) * self.app.tracks.shown().1;
                        match self.app.tracks.under(i, Desk::time_at(&self.app, at, self.mouse.0), edge) {
                            Some((_, true)) => CursorIcon::EwResize,
                            Some(_) => CursorIcon::Grab,
                            None => CursorIcon::Crosshair,
                        }
                    }
                    Some(Act::Stomp(Stomp::Dial(..))) => CursorIcon::NsResize,
                    Some(Act::Stage) => CursorIcon::Grab,
                    Some(Act::Stomp(Stomp::Box(_)) | Act::Console) | None => CursorIcon::Default,
                    Some(_) => CursorIcon::Pointer,
                };
                if let Some(w) = &self.window {
                    w.set_cursor(icon);
                }
                return;
            }
            Drag::Text(f) => {
                if let Some(at) = self.letter(f) {
                    self.app.field(f).at = at;
                    self.reveal(f);
                }
            }
            Drag::Wave(d, x, from) => {
                // A click that shakes a little is still a click.
                if (self.mouse.0 - x).abs() < 3.0 {
                    return;
                }
                self.drag = Drag::Wave(d, f32::MIN, from);
                self.app.decks[d].mark = (from, self.frame_at(d));
            }
            Drag::Pad(i, from) => {
                if (self.mouse.0 - from.0).abs() + (self.mouse.1 - from.1).abs() < 8.0 {
                    return;
                }
                let new = self.beat_at(false).and_then(|(lane, b)| self.app.new_block(i, Some(lane), self.snap(b - 2.0)));
                if new == self.app.bench.ghost {
                    return;
                }
                self.app.bench.ghost = new;
            }
            Drag::Block(i, grab, edge) => {
                let (Some((lane, beat)), Some(b)) = (self.beat_at(false), self.app.bench.song.blocks.get(i).copied()) else { return };
                let new = if edge {
                    let bar = self.app.bench.song.span(b.at as f32).1.part.meter.bar();
                    let least = if self.keys.shift_key() { 1 } else { bar.min(b.beats) };
                    decks_core::song::Block { beats: self.snap(beat).saturating_sub(b.at).max(least), ..b }
                } else {
                    decks_core::song::Block { lane, at: self.snap(beat - grab), ..b }
                };
                let new = Some(new).filter(|n| *n != b);
                if new == self.app.bench.ghost {
                    return;
                }
                self.app.bench.ghost = new;
            }
            Drag::Clip(i, grab, edge, from, ref mut before) => {
                if before.is_some() && (self.mouse.0 - from.0).abs() + (self.mouse.1 - from.1).abs() < 5.0 {
                    return;
                }
                let before = before.take();
                let rows = self.view.iter().flat_map(|v| &v.shown).filter_map(|w| match w.act {
                    Act::Tracks(Tk::Row(i)) => Some((i, w.at)),
                    _ => None,
                });
                let off = |r: &Rect| (self.mouse.1 - r.y - r.h / 2.0).abs();
                let Some((track, at)) = rows.min_by(|a, b| off(&a.1).total_cmp(&off(&b.1))) else { return };
                let (t, free) = (Desk::time_at(&self.app, at, self.mouse.0), self.keys.shift_key());
                if let Some(b) = before {
                    self.app.keep_undo(*b);
                }
                let to = self.app.snapped(if edge { t } else { t - grab }, free);
                let own = self.app.tracks.table.tracks[track].stem.is_none();
                let Some(p) = self.app.tracks.table.pieces.get_mut(i) else { return };
                let was = p.clone();
                if edge {
                    p.long = (to - p.at).max(0.05);
                } else {
                    p.at = to;
                    // The song's own tracks are its own.
                    p.track = if own { track } else { p.track };
                }
                if *p == was {
                    return;
                }
                self.app.tracks.track = Some(p.track);
                self.app.table_moved();
            }
            Drag::Sounds(..) => return,
            Drag::Plug(i, at) => self.app.turn_plug(i, (self.mouse.0 - at.x) / at.w),
            Drag::Booth(i, at) => self.app.booth_level(i, (self.mouse.0 - at.x) / at.w),
            Drag::Wild(at) => self.app.set_wild((self.mouse.0 - at.x) / at.w),
            Drag::Like(at) => self.app.set_like((self.mouse.0 - at.x) / at.w),
            Drag::Fader(i, at) => self.app.set_fader(i, (self.mouse.0 - at.x) / at.w),
            Drag::Pan(i, at) => self.app.set_pan(i, (self.mouse.0 - at.x) / at.w),
            Drag::Level(i, at) => self.app.set_level(i, (self.mouse.0 - at.x) / at.w),
            Drag::Round(at, x, from) => {
                if (self.mouse.0 - x).abs() < 6.0 {
                    return;
                }
                let free = self.keys.shift_key();
                let t = Desk::time_at(&self.app, at, self.mouse.0);
                let (a, b) = (self.app.snapped(from.min(t), free), self.app.snapped(from.max(t), free));
                if self.app.tracks.round != Some((a, b)) {
                    self.app.table_round(Some((a, b)));
                }
            }
            Drag::Dial(i, k, y, start) => {
                let fine = if self.keys.shift_key() { 80.0 } else { 16.0 };
                let to = start + (y - self.mouse.1) / fine;
                // The first bit of a turn is what UNDO goes back to.
                let first = self.app.board().get(i).and_then(|p| p.dials.get(k)).is_some_and(|d| *d == start);
                self.app.turn_dial(i, k, to, first);
            }
            Drag::Stage(at, from, first) => {
                if first && (self.mouse.0 - from.0).abs() + (self.mouse.1 - from.1).abs() < 4.0 {
                    return;
                }
                let (back, side) = stomp_desk::stand_at(at, self.mouse);
                self.app.stand(back, side, first);
                self.drag = Drag::Stage(at, from, false);
            }
            Drag::Mark | Drag::Follow => {
                let (Some((at, right)), Some(run)) = (self.square(), &self.app.talking.run) else { return };
                if matches!(self.drag, Drag::Mark) {
                    run.mark(at, right, None);
                } else {
                    run.mouse(32, at, true);
                }
            }
            Drag::Slide(d, at) => self.slide(d, at),
            Drag::Speed(d, y, start) => {
                let fine = if self.keys.shift_key() { 1600.0 } else { 320.0 };
                self.app.set_speed(d, pace::at_turn(start + (y - self.mouse.1) / fine));
            }
            Drag::Knob(k, y, start) => {
                let fine = if self.keys.shift_key() { 800.0 } else { 160.0 };
                let to = start + (y - self.mouse.1) / fine * (KNOBS[k].high - KNOBS[k].low);
                self.turn(k, Some(to));
            }
        }
        self.redraw();
    }

    fn wheel(&mut self, lines: f32) {
        let Some(w) = self.under() else { return };
        let step = |at: usize, by: f32| if by > 0.0 { at.saturating_sub(by.ceil() as usize) } else { at + (-by).ceil() as usize };
        match w.act {
            Act::Focus(f) => {
                let Some(v) = &self.view else { return };
                let (cols, room) = v.desk.grid(w.at, f, &self.fonts);
                let e = self.app.field(f);
                if !e.single {
                    e.scroll = step(e.scroll, lines * 3.0).min(e.rows(cols).len().saturating_sub(room));
                }
            }
            Act::Talk(Talk::Screen) => {
                let (Some((at, _)), Some(run)) = (self.square(), &self.app.talking.run) else { return };
                let n = (lines * 3.0).round() as i32;
                run.wheel(if n == 0 { lines.signum() as i32 } else { n }, at);
            }
            Act::Console => {
                let all = self.app.console.iter().map(|e| 1 + e.text.len() / 60).sum::<usize>();
                self.app.console_back = step(self.app.console_back, -lines * 3.0).min(all.saturating_sub(5));
            }
            Act::File(_) => {
                let most = self.app.files.all.len().saturating_sub(1);
                self.app.files.scroll = step(self.app.files.scroll, lines * 3.0).min(most);
            }
            Act::Apart(Apart::Row(_)) => {
                let most = self.app.apart.rows().saturating_sub(1);
                self.app.apart.scroll.0 = step(self.app.apart.scroll.0, lines * 3.0).min(most);
            }
            Act::Apart(Apart::Pick(_)) => {
                let most = self.app.apart.patterns.len().saturating_sub(1);
                self.app.apart.scroll.1 = step(self.app.apart.scroll.1, lines * 3.0).min(most);
            }
            Act::Tracks(Tk::Clip(_)) => {
                let most = self.app.tracks.shelf.len().saturating_sub(1);
                self.app.tracks.back = step(self.app.tracks.back, lines * 3.0).min(most);
            }
            Act::Tracks(Tk::Times) => self.app.press(Act::Tracks(Tk::Zoom(lines > 0.0))),
            Act::Tracks(Tk::Row(_) | Tk::Track(_) | Tk::Quiet(_) | Tk::Solo(_) | Tk::Level(_)) => {
                if self.keys.shift_key() || self.keys.control_key() {
                    if self.keys.control_key() {
                        self.app.press(Act::Tracks(Tk::Zoom(lines > 0.0)));
                    } else if let Some((from, long)) = self.app.tracks.view {
                        self.app.tracks.view = Some(((from - lines.signum() * long / 8.0).max(0.0), long));
                    }
                } else {
                    let most = self.app.tracks.table.tracks.len().saturating_sub(1);
                    self.app.tracks.scroll = step(self.app.tracks.scroll, lines).min(most);
                }
            }
            Act::Booth(booth::Bo::Row(_)) => {
                let b = &mut self.app.booth;
                let most = if b.takes { b.now.takes.len() } else { b.beats.len() }.saturating_sub(1);
                b.scroll = step(b.scroll, lines * 3.0).min(most);
            }
            Act::Chart(charts::Std::Row(_)) => {
                let most = self.app.charts.rows().saturating_sub(1);
                self.app.charts.scroll = step(self.app.charts.scroll, lines * 3.0).min(most);
            }
            Act::Chart(charts::Std::Bar(_)) => {
                let most = self.app.charts.now.as_ref().map_or(0, |w| w.bars().div_ceil(charts::ROW).saturating_sub(1));
                self.app.charts.down = step(self.app.charts.down, lines).min(most);
            }
            Act::Jam(jam::Ja::Quiet(_) | jam::Ja::Role(_) | jam::Ja::Level(..) | jam::Ja::Off(_)) => {
                let b = &mut self.app.band;
                b.down = step(b.down.min(b.jam.band.len()), lines).min(b.jam.band.len());
            }
            Act::Record(records::Re::Artist(_)) => {
                let most = self.app.records.found(&self.app.apart.search.text).len().saturating_sub(1);
                self.app.records.left = step(self.app.records.left, lines * 3.0).min(most);
            }
            Act::Record(records::Re::Song(_)) => {
                let most = self.app.record_list().len().saturating_sub(1);
                self.app.records.down = step(self.app.records.down, lines * 3.0).min(most);
            }
            Act::Like(like::Li::Row(_)) => {
                let l = &mut self.app.like;
                l.down = step(l.down, lines).min(l.all.len().saturating_sub(1));
            }
            Act::Rolo(rolo::Ro::Row(_) | rolo::Ro::Star(_)) => {
                let r = &mut self.app.rolo;
                r.down = step(r.down, lines * 3.0).min(r.shown.len().saturating_sub(rolo::ROWS));
            }
            Act::Plug(plug::Plug::Row(_)) => {
                let most = self.app.plugs.shown().len().saturating_sub(1);
                self.app.plugs.scroll = step(self.app.plugs.scroll, lines * 3.0).min(most);
            }
            Act::Plug(plug::Plug::Dial(i)) => self.app.nudge_plug(i, lines > 0.0),
            Act::Guide(guide::Guide::Layer(_) | guide::Guide::Off(_)) => {
                let most = self.app.tags.len();
                self.app.walk.scroll = step(self.app.walk.scroll, lines * 3.0).min(most);
            }
            Act::Song(_) => {
                let most = self.app.songs().len().saturating_sub(1);
                self.app.song_scroll = step(self.app.song_scroll, lines * 3.0).min(most);
            }
            Act::Stomp(Stomp::Dial(i, k)) => {
                if let Some(v) = self.app.board().get(i).and_then(|p| p.dials.get(k)).copied() {
                    self.app.turn_dial(i, k, v + lines.signum() * 0.5, true);
                }
            }
            Act::Speed(d) => self.app.set_speed(d, self.app.speed(d) + lines.signum() / 100.0),
            Act::Knob(k) => {
                let now = *(KNOBS[k].get)(&mut self.app.voice);
                self.turn(k, Some(now + lines * (KNOBS[k].high - KNOBS[k].low) / 48.0));
            }
            _ => return,
        }
        self.redraw();
    }

    fn reveal(&mut self, f: Field) {
        if let (Some(at), Some(v)) = (self.field_at(f), &self.view) {
            let (cols, lines) = v.desk.grid(at, f, &self.fonts);
            self.app.field(f).reveal(cols, lines);
        }
    }

    fn copy(&mut self, text: String) {
        if text.is_empty() {
            return;
        }
        if let Some(c) = &mut self.clipboard
            && let Err(e) = c.set_text(text)
        {
            self.app.fault(Fault::deck(format!("Can't copy: {e}")));
        }
    }

    /// The keys of the box of sounds. Whoever isn't searching turns to a letter by typing it.
    fn card_key(&mut self, key: &Key) -> bool {
        use rolo::Ro;
        let free = self.app.focus.is_none() && !self.keys.control_key();
        let a = match key {
            Key::Named(NamedKey::ArrowDown) => Ro::Flip(true),
            Key::Named(NamedKey::ArrowUp) => Ro::Flip(false),
            Key::Named(NamedKey::Enter) => Ro::Play,
            Key::Named(NamedKey::ArrowRight) if free => Ro::Flip(true),
            Key::Named(NamedKey::ArrowLeft) if free => Ro::Flip(false),
            Key::Named(NamedKey::Space) if free => Ro::Play,
            Key::Character(c) if free && c == "*" => Ro::Fav,
            Key::Character(c) if free => match c.to_ascii_uppercase().bytes().next() {
                Some(l @ b'A'..=b'Z') => Ro::Letter(usize::from(l - b'A')),
                _ => return false,
            },
            _ => return false,
        };
        self.app.press(Act::Rolo(a));
        true
    }

    /// The keys of the tabs. What is typed always goes into the note.
    fn note_key(&mut self, key: &Key) -> bool {
        self.app.focus.get_or_insert(Field::Note);
        let shift = self.keys.shift_key();
        let a = match key {
            Key::Named(NamedKey::Enter) if self.app.focus == Some(Field::NoteName) => {
                self.app.focus = Some(Field::Note);
                return true;
            }
            _ if !self.keys.control_key() => return false,
            Key::Named(NamedKey::Tab) => notepad::Np::Turn(!shift),
            Key::Character(c) if c.eq_ignore_ascii_case("t") => notepad::Np::New,
            Key::Character(c) if c.eq_ignore_ascii_case("w") => notepad::Np::Close,
            _ => return false,
        };
        self.app.press(Act::Note(a));
        true
    }

    fn key(&mut self, key: &Key, typed: Option<&str>) {
        if let (Key::Named(NamedKey::F2), true) = (key, self.app.project.is_some()) {
            return self.app.flip();
        }
        if let Key::Named(NamedKey::F1) = key {
            return self.show_around();
        }
        if let (Key::Named(NamedKey::F3), true) = (key, self.app.project.is_some()) {
            return self.app.flip_notes();
        }
        if let (Key::Named(NamedKey::F4), true) = (key, self.app.project.is_some()) {
            return self.app.flip_sounds();
        }
        if let (Key::Named(NamedKey::F5), true) = (key, self.app.project.is_some()) {
            return self.app.flip_list();
        }
        if let (Key::Named(NamedKey::F6), true) = (key, self.app.project.is_some()) {
            return self.app.flip_band();
        }
        if self.app.page == pages::Page::Sounds && self.card_key(key) {
            return;
        }
        if self.app.page == pages::Page::Notepad && self.note_key(key) {
            return;
        }
        if self.app.page == pages::Page::Claude {
            return self.talk_key(key, typed);
        }
        let (ctrl, shift) = (self.keys.control_key(), self.keys.shift_key());
        let letter = match key {
            Key::Character(c) if ctrl => c.to_lowercase(),
            _ => String::new(),
        };
        let Some(f) = self.app.focus else {
            let d = self.app.active;
            if let Key::Named(NamedKey::Escape) = key {
                return self.app.act(Act::Hush);
            }
            // Space is PLAY, on every page the one at the bottom. While words are tapped in, it is the beat.
            if *key == Key::Named(NamedKey::Space) && !self.app.booth.tapping.as_ref().is_some_and(|_| self.app.page == pages::Page::Booth) {
                return self.app.press(Act::Go);
            }
            if self.app.page == pages::Page::Pedals {
                match key {
                    _ if letter == "z" => self.app.press(Act::Stomp(Stomp::Undo)),
                    _ => {}
                }
                return;
            }
            if self.app.page == pages::Page::Booth {
                match key {
                    Key::Named(NamedKey::Space) => self.app.booth(booth::Bo::Hit),
                    Key::Named(NamedKey::Home) => self.app.press(Act::Booth(booth::Bo::Start)),
                    _ if letter.is_empty() && *key == Key::Character("r".into()) => self.app.press(Act::Booth(booth::Bo::Rec)),
                    _ => {}
                }
                return;
            }
            if matches!(
                self.app.page,
                pages::Page::Songbook
                    | pages::Page::Plugins
                    | pages::Page::Players
                    | pages::Page::Band
                    | pages::Page::Like
                    | pages::Page::Records
                    | pages::Page::Levels
            ) {
                return;
            }
            if mixer::has_tracks(self.app.page) {
                let a = match (key, letter.as_str()) {
                    (Key::Named(NamedKey::Home), _) => Tk::Start,
                    (Key::Named(NamedKey::ArrowLeft), _) => Tk::Back,
                    (Key::Named(NamedKey::ArrowRight), _) => Tk::On,
                    (Key::Named(NamedKey::Delete | NamedKey::Backspace), _) => Tk::Remove,
                    (_, "z") => Tk::Undo,
                    (_, "d") => Tk::Copy,
                    (_, "s") => Tk::Save,
                    _ => return,
                };
                return self.app.press(Act::Tracks(a));
            }
            if self.app.page == pages::Page::Apart {
                match key {
                    Key::Named(NamedKey::ArrowLeft) => self.app.press(Act::Apart(Apart::Back)),
                    Key::Named(NamedKey::ArrowRight) => self.app.press(Act::Apart(Apart::On)),
                    _ if letter == "z" => self.app.press(Act::Apart(Apart::Undo)),
                    _ => {}
                }
                return;
            }
            if d == 4 {
                let step = self.app.walk.step;
                match key {
                    Key::Named(NamedKey::ArrowRight | NamedKey::Enter) if step < guide::LAST => self.app.guide(guide::Guide::Next),
                    Key::Named(NamedKey::ArrowLeft | NamedKey::Backspace) => self.app.guide(guide::Guide::Back),
                    Key::Character(c) if c == "+" => self.app.guide(guide::Guide::More),
                    _ => {}
                }
                return;
            }
            if d == 2 {
                match key {
                    Key::Named(NamedKey::ArrowUp) => self.app.press(Act::SongStep(true)),
                    Key::Named(NamedKey::ArrowDown) => self.app.press(Act::SongStep(false)),
                    _ => {}
                }
                return;
            }
            if d == bench::SONG {
                use bench::Make;
                let make = match (key, letter.as_str()) {
                    (Key::Named(NamedKey::Enter), _) => Make::Add,
                    (Key::Named(NamedKey::Delete | NamedKey::Backspace), _) => Make::Remove,
                    (Key::Named(NamedKey::Home), _) => return self.app.go_to(0.0),
                    (Key::Named(n @ (NamedKey::ArrowLeft | NamedKey::ArrowRight)), _) => {
                        let by = if *n == NamedKey::ArrowLeft { -4.0 } else { 4.0 };
                        return self.app.go_to(self.app.beat() + by);
                    }
                    (_, "z") => Make::Undo,
                    (_, "d") => Make::Copy,
                    (_, "s") => Make::Save,
                    (Key::Character(c), "") => {
                        if let Some(i) = bench::KEYS.concat().find(&c.to_lowercase())
                            && self.app.bench.song.pad(i).is_some()
                        {
                            self.app.tap(i);
                        }
                        return;
                    }
                    _ => return,
                };
                return self.app.make(make);
            }
            // Keys for the decks only where a deck can be seen.
            if !matches!(self.app.page, pages::Page::Cut | pages::Page::Notes | pages::Page::Voice | pages::Page::Whole) {
                return;
            }
            let d = if self.app.page == pages::Page::Cut || self.app.page == pages::Page::Whole { d } else { 0 };
            match (key, letter.as_str()) {
                (Key::Named(NamedKey::Delete), _) => self.app.press(Act::Deck(d, Op::Cut)),
                (_, "z") => self.app.press(Act::Deck(d, Op::Undo)),
                (Key::Named(n @ (NamedKey::ArrowLeft | NamedKey::ArrowRight)), _) => {
                    let by = decks_core::audio::RATE as usize * if shift { 10 } else { 2 };
                    let at = self.app.line(d);
                    let to = if *n == NamedKey::ArrowLeft { at.saturating_sub(by) } else { at + by };
                    self.app.seek(d, to.min(self.app.decks[d].clip.frames.len()));
                }
                (Key::Named(NamedKey::Home), _) => self.app.seek(d, 0),
                (Key::Character(c), "") => match c.to_lowercase().as_str() {
                    "i" => self.app.press(Act::Deck(d, Op::In)),
                    "o" => self.app.press(Act::Deck(d, Op::Out)),
                    "k" => self.app.press(Act::Deck(d, Op::Keep)),
                    "p" => self.app.press(Act::Deck(d, Op::PlayCut)),
                    _ => {}
                },
                (_, "a") => self.app.press(Act::Deck(d, Op::All)),
                (_, "s") => self.app.press(Act::Deck(d, Op::Save)),
                _ => {}
            }
            return;
        };
        let Some(at) = self.field_at(f) else { return };
        let Some(cols) = self.view.as_ref().map(|v| v.desk.grid(at, f, &self.fonts).0) else { return };
        let before = self.app.field(f).text.clone();
        let e = self.app.field(f);
        match key {
            Key::Named(n) => {
                let go = match n {
                    NamedKey::ArrowLeft => Some(if ctrl { Go::WordLeft } else { Go::Left }),
                    NamedKey::ArrowRight => Some(if ctrl { Go::WordRight } else { Go::Right }),
                    NamedKey::ArrowUp => Some(Go::Up),
                    NamedKey::ArrowDown => Some(Go::Down),
                    NamedKey::Home => Some(Go::Home),
                    NamedKey::End => Some(Go::End),
                    _ => None,
                };
                if let Some(go) = go {
                    e.go(go, shift, cols);
                }
                match n {
                    NamedKey::Escape => self.app.focus = None,
                    NamedKey::Backspace => e.erase(if ctrl { Go::WordLeft } else { Go::Left }),
                    NamedKey::Delete => e.erase(if ctrl { Go::WordRight } else { Go::Right }),
                    NamedKey::Enter if f == Field::Idea => self.app.write(maker::Wr::Idea),
                    NamedKey::Enter if f == Field::Own => self.app.own_word(),
                    NamedKey::Enter if f == Field::Thought => self.app.booth(booth::Bo::Think),
                    NamedKey::Enter if !e.single => e.insert("\n"),
                    NamedKey::Tab => {
                        let order = [
                            Field::Title,
                            Field::Script,
                            Field::Idea,
                            Field::Style,
                            Field::Wish,
                            Field::Part,
                            Field::Own,
                            Field::Search,
                            Field::Plugins,
                            Field::Charts,
                            Field::Sounds,
                            Field::Thought,
                            Field::Music,
                            Field::Say,
                            Field::Patch,
                            Field::Note,
                            Field::NoteName,
                        ]
                        .map(|f| self.field_at(f).is_some().then_some(f));
                        let order: Vec<Field> = order.into_iter().flatten().collect();
                        let i = order.iter().position(|o| *o == f).unwrap_or(0);
                        self.app.focus = order.get((i + if shift { order.len().saturating_sub(1) } else { 1 }) % order.len().max(1)).copied();
                    }
                    NamedKey::Space => e.insert(" "),
                    _ => {}
                }
            }
            _ if ctrl => match letter.as_str() {
                "a" => (e.anchor, e.at) = (0, e.text.len()),
                "z" => e.undo(),
                "c" => {
                    let t = e.selected().to_string();
                    self.copy(t);
                }
                "x" => {
                    let t = e.selected().to_string();
                    if !t.is_empty() {
                        e.insert("");
                    }
                    self.copy(t);
                }
                "v" => match self.clipboard.as_mut().map(|c| c.get_text()) {
                    Some(Ok(t)) => self.app.field(f).insert(&t.replace("\r\n", "\n")),
                    _ => self.app.fault(Fault::deck("There is no text to paste")),
                },
                _ => {}
            },
            _ => {
                if let Some(t) = typed {
                    e.insert(t);
                }
            }
        }
        if self.app.field(f).text != before {
            if f == Field::Music {
                self.app.look_up();
                self.app.records_sought();
            } else if f == Field::Charts {
                self.app.charts.sift();
            } else if f == Field::Sounds {
                self.app.rolo.sift();
            } else if f == Field::Plugins {
                self.app.plugs.scroll = 0;
            } else if f == Field::Search {
                self.app.song_scroll = 0;
            } else if matches!(f, Field::Note | Field::NoteName) {
                self.app.notepad.touched();
            } else if f == Field::Part {
                self.app.part_typed();
            } else if !matches!(f, Field::Own | Field::Say | Field::Thought | Field::Idea) {
                self.app.edited();
            }
        }
        self.reveal(f);
    }
}

impl ApplicationHandler<Event> for Shell {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let monitor = el.primary_monitor().or_else(|| el.available_monitors().next());
        let (screen, corner) = monitor.map_or((PhysicalSize::new(1920, 1080), PhysicalPosition::new(0, 0)), |m| (m.size(), m.position()));
        let saved = self.app.project.as_ref().and_then(|p| p.prefs.window).or(self.app.config.window);
        let size = Size::choose(saved, screen.width, screen.height);
        let middle = PhysicalPosition::new(corner.x + (screen.width - size.width) as i32 / 2, corner.y + (screen.height - size.height) as i32 / 2);
        let mut looks = Window::default_attributes()
            .with_title("Sue-No-Decks")
            .with_inner_size(PhysicalSize::new(size.width, size.height))
            .with_min_inner_size(PhysicalSize::new(640, 360))
            .with_position(middle)
            .with_window_icon(install::icon(64).and_then(|p| Icon::from_rgba(p.data().to_vec(), 64, 64).ok()));
        #[cfg(target_os = "linux")]
        {
            looks = winit::platform::x11::WindowAttributesExtX11::with_name(looks, "sue-no-decks", "sue-no-decks");
            looks = winit::platform::wayland::WindowAttributesExtWayland::with_name(looks, "sue-no-decks", "sue-no-decks");
        }
        let opened = el.create_window(looks).map_err(|e| e.to_string()).and_then(|w| {
            let w = Rc::new(w);
            let c = softbuffer::Context::new(w.clone()).map_err(|e| e.to_string())?;
            let s = softbuffer::Surface::new(&c, w.clone()).map_err(|e| e.to_string())?;
            Ok((w, s))
        });
        match opened {
            Ok((w, s)) => {
                w.set_ime_allowed(true);
                (self.window, self.surface) = (Some(w), Some(s));
                self.redraw();
            }
            Err(e) => {
                self.fatal = Some(e);
                el.exit();
            }
        }
    }

    fn user_event(&mut self, _: &ActiveEventLoop, e: Event) {
        self.app.hear(e);
        if let Some(t) = self.app.copying.take() {
            self.copy(t);
        }
        if std::mem::take(&mut self.app.raise)
            && let Some(w) = &self.window
        {
            w.set_minimized(false);
            w.focus_window();
            w.request_user_attention(Some(UserAttentionType::Informational));
        }
        self.redraw();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        match e {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.paint() {
                    self.fatal = Some(e);
                    el.exit();
                }
            }
            WindowEvent::Occluded(false) => {
                self.redraw();
                self.asked.set(false); // back in sight: draw all of it
            }
            WindowEvent::Resized(_) => {
                if self.launched {
                    self.resized = Some(Instant::now());
                }
                self.redraw();
            }
            WindowEvent::CursorMoved { position, .. } if self.tour.is_some() => {
                let s = self.view.as_ref().map_or(1.0, |v| v.desk.scale);
                self.mouse = (position.x as f32 / s, position.y as f32 / s);
                self.redraw();
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } if self.tour.is_some() => {
                let g = self.tour.as_ref().zip(self.view.as_ref()).and_then(|(t, v)| t.under(&v.desk, self.mouse));
                if let (ElementState::Pressed, Some(g)) = (state, g) {
                    self.tour_go(g);
                } else if state == ElementState::Released {
                    self.drag = Drag::None;
                }
            }
            WindowEvent::KeyboardInput { event, .. } if self.tour.is_some() => {
                match event.logical_key {
                    // Letting go of a key is no news, and nobody else hears of it.
                    _ if event.state != ElementState::Pressed => {}
                    Key::Named(NamedKey::Escape | NamedKey::F1) => self.tour_go(tour::Go::Stop),
                    Key::Named(NamedKey::Space) => self.tour_go(tour::Go::Pause),
                    Key::Named(NamedKey::ArrowRight | NamedKey::Enter) => self.tour_go(tour::Go::Next),
                    Key::Named(NamedKey::ArrowLeft) => self.tour_go(tour::Go::Back),
                    Key::Named(NamedKey::PageDown) => self.tour_go(tour::Go::Page),
                    _ => {}
                }
            }
            WindowEvent::MouseWheel { .. } | WindowEvent::DroppedFile(_) | WindowEvent::Ime(_) if self.tour.is_some() => {}
            WindowEvent::ModifiersChanged(m) => self.keys = m.state(),
            WindowEvent::CursorMoved { position, .. } => {
                let s = self.view.as_ref().map_or(1.0, |v| v.desk.scale);
                self.mouse = (position.x as f32 / s, position.y as f32 / s);
                self.moved();
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                match state {
                    ElementState::Pressed => self.press(),
                    ElementState::Released => self.release(),
                }
                self.redraw();
            }
            WindowEvent::MouseWheel { delta, .. } => self.wheel(match delta {
                MouseScrollDelta::LineDelta(_, y) => y,
                MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
            }),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                self.key(&event.logical_key, event.text.as_deref());
                self.redraw();
            }
            WindowEvent::Ime(winit::event::Ime::Commit(t)) => {
                if let (pages::Page::Claude, Some(run)) = (self.app.page, &self.app.talking.run) {
                    run.send(t.into_bytes());
                } else if let Some(f) = self.app.focus {
                    self.app.field(f).insert(&t);
                    self.app.edited();
                    self.redraw();
                }
            }
            WindowEvent::DroppedFile(p) => {
                let d = match self.under().map(|w| w.act) {
                    Some(Act::Wave(d) | Act::Deck(d, _)) => d,
                    _ => self.app.active.min(1),
                };
                if let (pages::Page::Claude, Some(run)) = (self.app.page, &self.app.talking.run) {
                    run.paste(&format!("'{}' ", p.display()));
                } else if self.app.project.is_some() && mixer::has_tracks(self.app.page) {
                    let (at, on) = match self.under().map(|w| (w.act, w.at)) {
                        Some((Act::Tracks(Tk::Row(_) | Tk::Times), r)) => (Desk::time_at(&self.app, r, self.mouse.0), tracks::Onto::Own),
                        _ => (self.app.song_line().0, tracks::Onto::Own),
                    };
                    let at = self.app.snapped(at, self.keys.shift_key());
                    self.app.add_sounds(vec![p], at, on);
                } else if self.app.project.is_some() && self.app.page == pages::Page::Apart {
                    self.app.take_apart(p, true);
                } else if self.app.project.is_some() && self.app.page == pages::Page::Build {
                    self.app.fill_pads(p, false);
                } else if self.app.project.is_some() {
                    self.app.open_on(d, p);
                }
                self.redraw();
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if self.tour.as_mut().is_some_and(|t| !t.tick()) {
            self.tour_over();
        }
        if let Some(t) = self.resized {
            if t.elapsed() >= SETTLE {
                self.redraw();
            }
            return el.set_control_flow(ControlFlow::WaitUntil(t + SETTLE));
        }
        if let Some((_, since, held)) = self.down
            && !held
        {
            // Even the shortest tap is seen.
            if since.elapsed() < TAP {
                return el.set_control_flow(ControlFlow::WaitUntil(since + TAP));
            }
            self.down = None;
            self.redraw();
        }
        let moving = self.app.moving();
        // Drawing ends here again, so without this a moving picture would be drawn as fast as it can be.
        if moving && let Some(t) = self.next.filter(|t| *t > Instant::now() && *t < Instant::now() + FRAME * 2) {
            return el.set_control_flow(ControlFlow::WaitUntil(t));
        }
        if self.app.project.is_some() {
            let wait = self.app.tick();
            let wait = self.tour.as_ref().map_or(wait, |t| wait.min(t.wait()));
            // Finding nothing changed costs next to nothing, and then nothing is drawn.
            let now = Instant::now();
            let due = self.next.is_none_or(|t| now >= t);
            if moving || due {
                self.redraw();
            }
            self.next = Some(now + wait);
            el.set_control_flow(ControlFlow::WaitUntil(now + wait));
        } else {
            el.set_control_flow(ControlFlow::Wait);
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.app.quit();
        (self.surface, self.clipboard, self.view) = (None, None, None);
        self.window = None;
    }
}

fn fail(text: impl std::fmt::Display) -> ! {
    // A fault says whose it is already.
    let text = text.to_string();
    eprintln!("{}{text}", if text.starts_with('[') { "" } else { "[DECK] " });
    std::process::exit(1)
}

/// Play a song again on recorded instruments. Without a folder: only say which.
fn replay(args: &[String]) -> Result<(), decks_core::Fault> {
    use decks_core::{Fault, replay};
    let (sheet, folder) = match args {
        [s] => (s, None),
        [s, f] => (s, Some(PathBuf::from(f))),
        _ => return Err(Fault::deck("sue-no-decks replay SHEET.json [FOLDER]")),
    };
    let sheet = replay::read(sheet.as_ref())?;
    let r = replay::play(&sheet, &decks_core::shelf::folder(), folder.is_some(), |what| eprintln!("  {what}"))?;
    let mut text = format!("{}\n\n", sheet.title);
    for p in &r.players {
        match &p.with {
            Ok(w) => {
                let notes = if sheet.score.is_some() { format!(", {} notes", p.notes) } else { String::new() };
                text += &format!("{}: {w}{notes}. Or: {}\n", p.name, p.others.join("; "));
            }
            Err(why) => text += &format!("{}: not played. {why}\n", p.name),
        }
    }
    if let Some(dir) = folder {
        text = patterns::save(&r, &sheet.title, &dir)?;
    }
    print!("{text}");
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let after =
        |flag: &str| args.iter().position(|a| a == flag).map(|i| args.get(i + 1).cloned().unwrap_or_else(|| fail(format!("{flag} needs a value"))));
    let version = env!("CARGO_PKG_VERSION");
    // Only real sounds, unless somebody said otherwise.
    let marks = decks_core::rolo::Marks::read(&decks_core::data_dir().join("favourites.json"));
    decks_core::shelf::only_real(!marks.is_ok_and(|m| m.machines));
    match args.first().map(String::as_str) {
        Some("mcp") => return decks_link::claude::serve(version),
        Some("statusline") => return statusline(),
        Some("--icon") => {
            let file = after("--icon").unwrap_or_default();
            let png = install::icon(256).and_then(|p| p.encode_png().ok()).unwrap_or_else(|| fail("no icon"));
            return decks_core::write_file(file.as_ref(), &png, false).unwrap_or_else(|e| fail(e));
        }
        Some("replay") => return replay(args.get(1..).unwrap_or_default()).unwrap_or_else(|f| fail(f)),
        Some("player") => {
            let what = args.iter().position(|a| a == "--what").and_then(|i| args.get(i + 1)).map_or("", String::as_str);
            let (Some(name), Some(from)) = (args.get(1), args.get(2)) else {
                fail(Fault::deck("player NAME FOLDER --what \"what is different\""));
            };
            return match decks_core::cast::add(&decks_core::cast::folder(), name, from.as_ref(), what) {
                Ok(n) => println!("Version {n} of {name} is on the page PLAYERS"),
                Err(f) => fail(f),
            };
        }
        Some(c @ ("music" | "patterns" | "pattern" | "remix")) => {
            return patterns::command(c, args.get(1..).unwrap_or_default()).unwrap_or_else(|f| fail(f));
        }
        Some(c @ ("script" | "check" | "regenerate")) => {
            return patterns::script(c, args.get(1..).unwrap_or_default()).unwrap_or_else(|f| fail(f));
        }
        Some("beats") => {
            let (Some(family), Some(out)) = (args.get(1), args.get(2)) else { fail(Fault::deck("beats \"HIP HOP\" FOLDER [HOW MANY OF EACH]")) };
            let many = args.get(3).and_then(|n| n.parse().ok()).unwrap_or(3);
            return match decks_core::beats::write(family, many, out.as_ref(), |s| println!("{s}")) {
                Ok(n) => println!("{n} beats"),
                Err(f) => fail(f),
            };
        }
        Some("songbook") => return songbook::command(args.get(1..).unwrap_or_default()).unwrap_or_else(|f| fail(f)),
        Some("rap") => return booth::command(args.get(1..).unwrap_or_default()).unwrap_or_else(|f| fail(f)),
        Some("chart") => return charts::command(args.get(1..).unwrap_or_default()).unwrap_or_else(|f| fail(f)),
        Some("install") => return install::install().unwrap_or_else(|f| fail(f)),
        Some("--version" | "-V") => return println!("sue-no-decks {version}"),
        Some("--help" | "-h") => return print!("{HELP}"),
        Some(a) if !["--project", "--snapshot", "--size", "--demo", "--page", "--step"].contains(&a) => {
            fail(format!("I don't know \"{a}\".\n\n{HELP}"))
        }
        _ => {}
    }
    if let Some(file) = after("--snapshot") {
        let size = after("--size").unwrap_or_else(|| "1600x900".into());
        let size = size.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
        let (w, h) = size.unwrap_or_else(|| fail("--size looks like 1600x900"));
        return install::snapshot(
            &file,
            w,
            h,
            args.iter().any(|a| a == "--demo"),
            after("--page").and_then(|p| p.parse().ok()).unwrap_or(0),
            after("--step").and_then(|p| p.parse().ok()).unwrap_or(0),
        )
        .unwrap_or_else(|f| fail(f));
    }
    let folder = after("--project").map_or_else(|| std::env::current_dir().unwrap_or_default(), PathBuf::from);
    let folder: PathBuf = folder.canonicalize().unwrap_or_else(|e| fail(format!("{}: {e}", folder.display())));

    let el = EventLoop::<Event>::with_user_event().build().unwrap_or_else(|e| fail(e));
    let proxy = Mutex::new(el.create_proxy());
    let post: Post = Arc::new(move |e| {
        if let Ok(p) = proxy.lock() {
            let _ = p.send_event(e);
        }
    });
    let mut app = App::new(folder, post);
    if let Err(f) = app.notepad.open(decks_core::data_dir().join("notepad.json")) {
        app.fault(f);
    }
    app.begin();
    app.set_loud();
    app.find_plugs();
    // So that the first song doesn't wait for somebody to look through the whole library.
    std::thread::spawn(|| {
        decks_core::shelf::Shelf::read(&decks_core::shelf::folder(), decks_core::shelf::From::Free);
    });
    let mut shell = Shell {
        app,
        fonts: Fonts::new(),
        window: None,
        surface: None,
        view: None,
        mouse: (-1.0, -1.0),
        keys: ModifiersState::empty(),
        drag: Drag::None,
        clicked: None,
        clipboard: arboard::Clipboard::new().ok(),
        down: None,
        launched: false,
        resized: None,
        surfaced: (0, 0),
        next: None,
        asked: Cell::new(false),
        fatal: None,
        tour: None,
    };
    if let Err(e) = el.run_app(&mut shell) {
        fail(e);
    }
    if let Some(e) = shell.fatal {
        fail(format!("The window could not be opened: {e}"));
    }
}

/// Claude Code hands its status line the only copy of its limits; keep one for the desk.
fn statusline() {
    let v = serde_json::from_reader(std::io::stdin()).unwrap_or_default();
    let limits = decks_core::limits::Limits::from_statusline(&v);
    limits.save();
    println!("{}", limits.line());
}
