//! What a talk with Claude looks like: letters on dark glass, a row at a time.

use crate::app::{Act, App};
use crate::desk::{Desk, Look, Tone, Widget, key};
use crate::paint::{Face, Fonts, Painter, Rect, Rgb, blend, ink};
use crate::talk::Talk;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor};

const SIZE: f32 = 14.0;
/// The glass, where nothing is written on it.
const PAPER: Rgb = (18, 17, 15);
const MARKED: Rgb = (92, 72, 34);

/// The sixteen colours that have a name, in the paints of this desk.
const NAMED: [Rgb; 16] = [
    (30, 27, 24),
    (226, 92, 78),
    (118, 196, 112),
    (222, 172, 84),
    (106, 154, 216),
    (190, 130, 190),
    (98, 188, 184),
    (214, 206, 190),
    (128, 120, 108),
    (255, 128, 110),
    (158, 230, 148),
    (250, 206, 120),
    (150, 192, 246),
    (222, 166, 222),
    (140, 224, 218),
    (250, 244, 228),
];

fn numbered(i: usize) -> Rgb {
    match i {
        0..16 => NAMED[i],
        16..232 => {
            let part = |n: usize| if n == 0 { 0 } else { (55 + n * 40) as u8 };
            (part((i - 16) / 36), part((i - 16) / 6 % 6), part((i - 16) % 6))
        }
        _ => [(8 + (i.min(255) - 232) * 10) as u8; 3].into(),
    }
}

/// A colour Claude asks about: one with a number, the letters, or the paper.
pub fn asked(i: usize) -> Rgb {
    match i {
        0..=255 => numbered(i),
        // 256 is the letters.
        257 => PAPER,
        _ => ink::TEXT,
    }
}

fn paint(c: Color) -> Rgb {
    match c {
        Color::Spec(c) => (c.r, c.g, c.b),
        Color::Indexed(i) => numbered(usize::from(i)),
        Color::Named(NamedColor::Background) => PAPER,
        Color::Named(n) if (n as usize) < 16 => NAMED[n as usize],
        Color::Named(n) if (NamedColor::DimBlack as usize..=NamedColor::DimWhite as usize).contains(&(n as usize)) => {
            blend(NAMED[n as usize - NamedColor::DimBlack as usize], PAPER, 0.4)
        }
        Color::Named(_) => ink::TEXT,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    c: char,
    ink: Rgb,
    back: Option<Rgb>,
    bold: bool,
    under: bool,
    through: bool,
}

const EMPTY: Cell = Cell { c: ' ', ink: ink::TEXT, back: None, bold: false, under: false, through: false };

/// One row of the screen, and where the cursor stands in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    cells: Vec<Cell>,
    cursor: Option<usize>,
}

/// Where the letters stand. A letter begins on a whole pixel, so that lines join up.
#[derive(Clone, Copy)]
pub struct Squares {
    at: Rect,
    pub cols: usize,
    pub rows: usize,
    wide: f32,
    high: f32,
}

impl Squares {
    /// Which letter is under the mouse, and whether it is over the right half of it.
    pub fn hit(&self, (x, y): (f32, f32)) -> ((usize, usize), bool) {
        let (c, r) = (((x - self.at.x) / self.wide).max(0.0), ((y - self.at.y) / self.high).max(0.0));
        let col = (c as usize).min(self.cols - 1);
        ((col, (r as usize).min(self.rows - 1)), c - col as f32 > 0.5)
    }
}

impl Desk {
    pub fn squares(&self, room: Rect, fonts: &Fonts) -> Squares {
        let s = self.scale;
        let wide = (fonts.advance(Face::Mono, SIZE * s)).round().max(1.0) / s;
        let high = (SIZE * 1.32 * s).round().max(1.0) / s;
        let glass = room.inset(9.0);
        let at = Rect { x: (glass.x * s).round() / s, y: (glass.y * s).round() / s, ..glass };
        Squares { at, cols: ((at.w / wide) as usize).max(20), rows: ((at.h / high) as usize).max(4), wide, high }
    }

    pub fn talk(&self, app: &App, fonts: &Fonts, room: Rect, out: &mut Vec<Widget>) {
        let words = |at, text: String, size| Widget {
            at,
            act: Act::Nothing,
            look: Look::Words { text, face: Face::Text, size, color: ink::DIM, middle: false },
        };
        let home = std::env::var("HOME").unwrap_or_default();
        let folder = app.talk_folder().display().to_string();
        let folder = folder.strip_prefix(&home).filter(|_| !home.is_empty()).map_or(folder.clone(), |f| format!("~{f}"));
        let Some(run) = &app.talking.run else {
            let mut r = room.inset(24.0);
            let mut cards = r.top((r.h * 0.42).clamp(130.0, 210.0));
            cards.w = cards.w.min(1300.0);
            for (i, (t, title, text)) in [
                (Talk::Last, "GO ON", "Go on with the last talk you had in this folder."),
                (Talk::New, "NEW TALK", "Begin with an empty page. Claude can see this desk and work it with you."),
                (Talk::Older, "AN OLDER ONE", "See every talk you had in this folder, and pick one."),
            ]
            .into_iter()
            .enumerate()
            {
                let look = Look::Card { title: title.into(), text: text.into(), tag: String::new(), lit: false, dead: false };
                out.push(Widget { at: cards.cell(i, 3, 1).inset(6.0), act: Act::Talk(t), look });
            }
            r.top(26.0);
            out.push(words(r.top(24.0), format!("Claude works in  {folder}"), 17.0));
            r.top(8.0);
            let mut keys = r.top(40.0);
            out.push(key(keys.left(240.0).inset(2.0), Act::Talk(Talk::Folder), "ANOTHER FOLDER..", false, Tone::Green, false));
            let own = app.project.as_ref().is_none_or(|p| p.prefs.claude.is_none());
            out.push(key(keys.left(240.0).inset(2.0), Act::Talk(Talk::Home), "THE DECK'S FOLDER", own, Tone::Green, false));
            r.top(14.0);
            out.push(words(
                r.top(60.0),
                "It is your own Claude Code, with your account, your settings and your plugins. It may write words and cut sound here. Only you can unlock what costs credits.".into(),
                15.0,
            ));
            return;
        };
        let q = self.squares(room, fonts);
        run.fit(q.cols, q.rows);
        let mut rows = vec![Row::default(); q.rows];
        {
            let term = run.term.lock();
            let all = term.renderable_content();
            let down = all.display_offset as i32;
            for c in all.display_iter {
                let Some(row) = rows.get_mut((c.point.line.0 + down).max(0) as usize) else { continue };
                if c.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                    row.cells.push(Cell { back: row.cells.last().and_then(|l| l.back), ..EMPTY });
                    continue;
                }
                let (mut front, mut back) = (paint(c.fg), paint(c.bg));
                if c.flags.contains(Flags::INVERSE) {
                    (front, back) = (back, front);
                }
                if c.flags.contains(Flags::DIM) {
                    front = blend(front, back, 0.42);
                }
                if all.selection.is_some_and(|s| s.contains(c.point)) {
                    back = MARKED;
                }
                row.cells.push(Cell {
                    c: if c.flags.contains(Flags::HIDDEN) { ' ' } else { c.c },
                    ink: front,
                    back: Some(back).filter(|b| *b != PAPER),
                    bold: c.flags.contains(Flags::BOLD),
                    under: c.flags.intersects(Flags::ALL_UNDERLINES),
                    through: c.flags.contains(Flags::STRIKEOUT),
                });
            }
            let at = all.cursor.point;
            if down == 0
                && all.cursor.shape != CursorShape::Hidden
                && let Some(r) = rows.get_mut(at.line.0.max(0) as usize)
            {
                r.cursor = Some(at.column.0);
            }
        }
        for (i, mut row) in rows.into_iter().enumerate() {
            // What nobody can see is no reason to draw a row again.
            while row.cells.last().is_some_and(|c| c.c == ' ' && c.back.is_none() && !c.under) {
                row.cells.pop();
            }
            let at = Rect::new(q.at.x, q.at.y + i as f32 * q.high, q.cols as f32 * q.wide, q.high);
            out.push(Widget { at, act: Act::Talk(Talk::Screen), look: Look::Talk(Box::new(row)) });
        }
        let mut head = Rect::new(room.x + 190.0, room.y - 23.0, room.w - 200.0, 19.0);
        head.w = head.w.max(10.0);
        out.push(words(head, format!("works in  {folder}"), 14.0));
    }

    pub fn draw_talk(&self, p: &mut Painter, r: Rect, row: &Row) {
        // The same width that `squares` came to.
        let wide = p.fonts.advance(Face::Mono, SIZE * self.scale).round().max(1.0) / self.scale;
        let base = r.y + r.h * 0.76;
        let square = |i: usize| Rect::new(r.x + i as f32 * wide, r.y, wide, r.h);
        for (i, c) in row.cells.iter().enumerate() {
            if let Some(b) = c.back {
                p.fill(square(i), 0.0, b, 1.0);
            }
        }
        if let Some(i) = row.cursor {
            p.fill(square(i), 1.0, ink::BRIGHT, 1.0);
        }
        for (i, c) in row.cells.iter().enumerate() {
            let at = square(i);
            let color = if row.cursor == Some(i) { PAPER } else { c.ink };
            if c.c != ' ' && !shape(p, at, c.c, color) {
                let mut b = [0; 4];
                let face = if c.bold { Face::Thick } else { Face::Mono };
                p.text(at.x, base, face, SIZE, 0.0, color, plain(c.c).encode_utf8(&mut b));
            }
            if c.under {
                p.fill(Rect::new(at.x, base + 2.0, at.w, 1.0), 0.0, color, 0.8);
            }
            if c.through {
                p.fill(Rect::new(at.x, base - SIZE * 0.3, at.w, 1.0), 0.0, color, 0.9);
            }
        }
    }
}

/// Signs that no face here has, by the nearest one that is there.
fn plain(c: char) -> char {
    match c {
        '⏺' => '●',
        '⏵' | '⏩' => '▶',
        '⏹' => '■',
        'ℹ' => 'i',
        '⧉' => '❐',
        '⎇' => '⌥',
        '⛁' | '⛀' => '◍',
        '⛶' => '□',
        '⛝' => '☒',
        '\u{1f000}'.. => '◆',
        c => c,
    }
}

/// Lines and blocks are drawn and not written, or there would be gaps between them.
fn shape(p: &mut Painter, r: Rect, c: char, ink: Rgb) -> bool {
    let (mx, my) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let (right, low) = (r.x + r.w, r.y + r.h);
    // Which way lines go from the middle: up, right, down, left. And how thick.
    let arms: Option<([bool; 4], f32)> = match c {
        '─' | '╌' | '┄' => Some(([false, true, false, true], 1.1)),
        '━' => Some(([false, true, false, true], 2.4)),
        '│' | '╎' | '┆' => Some(([true, false, true, false], 1.1)),
        '┃' => Some(([true, false, true, false], 2.4)),
        '┌' => Some(([false, true, true, false], 1.1)),
        '┐' => Some(([false, false, true, true], 1.1)),
        '└' => Some(([true, true, false, false], 1.1)),
        '┘' => Some(([true, false, false, true], 1.1)),
        '├' => Some(([true, true, true, false], 1.1)),
        '┤' => Some(([true, false, true, true], 1.1)),
        '┬' => Some(([false, true, true, true], 1.1)),
        '┴' => Some(([true, true, false, true], 1.1)),
        '┼' => Some(([true; 4], 1.1)),
        _ => None,
    };
    if let Some((to, t)) = arms {
        let h = t / 2.0;
        for (on, a) in to.into_iter().zip([
            Rect::new(mx - h, r.y, t, my + h - r.y),
            Rect::new(mx - h, my - h, right - mx + h, t),
            Rect::new(mx - h, my - h, t, low - my + h),
            Rect::new(r.x, my - h, mx + h - r.x, t),
        ]) {
            if on {
                p.fill(a, 0.0, ink, 1.0);
            }
        }
        return true;
    }
    let block = |x: f32, y: f32, w: f32, h: f32| Rect::new(r.x + r.w * x, r.y + r.h * y, r.w * w, r.h * h);
    let quarters = |p: &mut Painter, which: [bool; 4]| {
        for (on, (x, y)) in which.into_iter().zip([(0.0, 0.0), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5)]) {
            if on {
                p.fill(block(x, y, 0.5, 0.5), 0.0, ink, 1.0);
            }
        }
    };
    match c {
        '╭' | '╮' | '╰' | '╯' => {
            let (down, left) = (matches!(c, '╭' | '╮'), matches!(c, '╮' | '╯'));
            let k = r.w / 2.0;
            let (sx, sy) = (if left { -1.0 } else { 1.0 }, if down { 1.0 } else { -1.0 });
            p.line((mx, my + sy * k), (mx, if down { low } else { r.y }), 1.1, ink, 1.0);
            let at = |i: usize| {
                let a = i as f32 / 6.0 * std::f32::consts::FRAC_PI_2;
                (mx + sx * k * (1.0 - a.cos()), my + sy * k * (1.0 - a.sin()))
            };
            for i in 0..6 {
                p.line(at(i), at(i + 1), 1.1, ink, 1.0);
            }
        }
        '⎿' => {
            p.fill(Rect::new(mx - 0.55, r.y, 1.1, r.h / 2.0), 0.0, ink, 1.0);
            p.fill(Rect::new(mx - 0.55, my - 0.55, right - mx, 1.1), 0.0, ink, 1.0);
        }
        '⏸' => {
            p.fill(block(0.18, 0.28, 0.22, 0.46), 0.0, ink, 1.0);
            p.fill(block(0.60, 0.28, 0.22, 0.46), 0.0, ink, 1.0);
        }
        '█' => p.fill(r, 0.0, ink, 1.0),
        '▀' => p.fill(block(0.0, 0.0, 1.0, 0.5), 0.0, ink, 1.0),
        '▁'..='▇' => {
            let n = (c as u32 - '▁' as u32 + 1) as f32 / 8.0;
            p.fill(block(0.0, 1.0 - n, 1.0, n), 0.0, ink, 1.0);
        }
        '▉'..='▏' => p.fill(block(0.0, 0.0, 1.0 - (c as u32 - '█' as u32) as f32 / 8.0, 1.0), 0.0, ink, 1.0),
        '▐' => p.fill(block(0.5, 0.0, 0.5, 1.0), 0.0, ink, 1.0),
        '▔' => p.fill(block(0.0, 0.0, 1.0, 0.125), 0.0, ink, 1.0),
        '░' => p.fill(r, 0.0, ink, 0.25),
        '▒' => p.fill(r, 0.0, ink, 0.5),
        '▓' => p.fill(r, 0.0, ink, 0.75),
        '▖' => quarters(p, [false, false, true, false]),
        '▗' => quarters(p, [false, false, false, true]),
        '▘' => quarters(p, [true, false, false, false]),
        '▙' => quarters(p, [true, false, true, true]),
        '▚' => quarters(p, [true, false, false, true]),
        '▛' => quarters(p, [true, true, true, false]),
        '▜' => quarters(p, [true, true, false, true]),
        '▝' => quarters(p, [false, true, false, false]),
        '▞' => quarters(p, [false, true, true, false]),
        '▟' => quarters(p, [false, true, true, true]),
        // Eight dots, which turn while Claude thinks.
        '\u{2800}'..='\u{28ff}' => {
            let bits = c as u32 - 0x2800;
            for (i, (x, y)) in [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (0, 3), (1, 3)].into_iter().enumerate() {
                if bits >> i & 1 == 1 {
                    let (x, y) = (r.x + r.w * (0.3 + 0.4 * x as f32), r.y + r.h * (0.22 + 0.17 * y as f32));
                    p.fill(Rect::new(x - 1.0, y - 1.0, 2.0, 2.0), 1.0, ink, 1.0);
                }
            }
        }
        _ => return false,
    }
    true
}

#[test]
fn colours_with_numbers_are_the_ones_everybody_means() {
    assert_eq!(numbered(196), (255, 0, 0));
    assert_eq!(numbered(16), (0, 0, 0));
    assert_eq!(numbered(255), (238, 238, 238));
}
