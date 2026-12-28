//! Drawing, all on the processor. Sizes are in desk units; `scale` turns them into pixels,
//! which is why everything on the desk grows and shrinks together, smoothly.

use std::cell::RefCell;
use std::collections::HashMap;
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LinearGradient, Paint, PathBuilder, Pixmap, Point, RadialGradient, SpreadMode, Stroke, Transform,
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn has(&self, (x, y): (f32, f32)) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    /// The part of this that is inside another.
    pub fn within(&self, o: Rect) -> Rect {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        Rect::new(x, y, ((self.x + self.w).min(o.x + o.w) - x).max(0.1), ((self.y + self.h).min(o.y + o.h) - y).max(0.1))
    }
    pub fn inset(&self, d: f32) -> Rect {
        Rect::new(self.x + d, self.y + d, (self.w - 2.0 * d).max(0.0), (self.h - 2.0 * d).max(0.0))
    }
    /// Take a strip off the top, leaving the rest here.
    pub fn top(&mut self, h: f32) -> Rect {
        let r = Rect { h, ..*self };
        self.y += h;
        self.h -= h;
        r
    }
    pub fn bottom(&mut self, h: f32) -> Rect {
        self.h -= h;
        Rect::new(self.x, self.y + self.h, self.w, h)
    }
    pub fn left(&mut self, w: f32) -> Rect {
        let r = Rect { w, ..*self };
        self.x += w;
        self.w -= w;
        r
    }
    pub fn right(&mut self, w: f32) -> Rect {
        self.w -= w;
        Rect::new(self.x + self.w, self.y, w, self.h)
    }
    /// Cell `i` of a grid with `cols` columns and `rows` rows.
    pub fn cell(&self, i: usize, cols: usize, rows: usize) -> Rect {
        let (w, h) = (self.w / cols as f32, self.h / rows.max(1) as f32);
        Rect::new(self.x + (i % cols) as f32 * w, self.y + (i / cols) as f32 * h, w, h)
    }
}

pub type Rgb = (u8, u8, u8);

/// The materials: enamel, bakelite, brass, rust, glass and lamps. Red is only ever a stop or a fault.
pub mod ink {
    use super::Rgb;
    pub const VOID: Rgb = (13, 12, 11);
    pub const GLASS: Rgb = (22, 21, 18);
    /// Field grey enamel, as it was put on machines that were meant to outlast everybody.
    pub const STEEL: Rgb = (78, 82, 72);
    pub const STEEL_DARK: Rgb = (52, 55, 48);
    pub const EDGE: Rgb = (112, 107, 93);
    pub const PHOSPHOR: Rgb = (132, 182, 92);
    pub const BRIGHT: Rgb = (190, 226, 142);
    pub const LOW: Rgb = (58, 78, 42);
    pub const TEXT: Rgb = (236, 229, 210);
    pub const DIM: Rgb = (194, 186, 165);
    pub const FAINT: Rgb = (158, 151, 133);
    pub const BRASS: Rgb = (168, 138, 82);
    pub const RUST: Rgb = (122, 64, 34);
    pub const AMBER: Rgb = (240, 172, 82);
    pub const RED: Rgb = (212, 54, 34);
    pub const BLUE: Rgb = (134, 172, 190);
}

fn p_fill(p: &mut Painter, r: Rect, c: Rgb, a: f32) {
    p.fill(r, 0.6, c, a);
}

pub fn blend(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let m = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t) as u8;
    (m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

fn color(c: Rgb, a: f32) -> Color {
    let f = |v| f32::from(v) / 255.0;
    Color::from_rgba(f(c.0), f(c.1), f(c.2), a.clamp(0.0, 1.0)).unwrap_or(Color::BLACK)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    Mono,
    Bold,
    /// The letters of a cockpit, for names on the panels and for what the instruments show.
    Tube,
}

impl Face {
    /// These are wide letters, drawn smaller so that a name takes no more room than it is given.
    fn fit(self) -> f32 {
        if self == Face::Tube { 0.72 } else { 1.0 }
    }
}

struct Glyph {
    w: usize,
    h: usize,
    left: i32,
    top: i32,
    advance: f32,
    ink: Vec<u8>,
}

pub struct Fonts {
    faces: [fontdue::Font; 3],
    cache: RefCell<HashMap<(Face, char, u32), Glyph>>,
}

impl Fonts {
    pub fn new() -> Fonts {
        let load = |b: &[u8]| fontdue::Font::from_bytes(b, fontdue::FontSettings::default()).expect("built-in font");
        Fonts {
            faces: [
                load(include_bytes!("../../../assets/fonts/IBMPlexMono-Regular.ttf")),
                load(include_bytes!("../../../assets/fonts/IBMPlexMono-Bold.ttf")),
                load(include_bytes!("../../../assets/fonts/B612Mono-Bold.otf")),
            ],
            cache: RefCell::default(),
        }
    }

    /// Letters are kept from page to page. Only a window that was dragged through many sizes leaves
    /// more of them than are worth keeping.
    pub fn tidy(&self) {
        let mut all = self.cache.borrow_mut();
        if all.len() > 4000 {
            all.clear();
        }
    }

    /// All three faces are monospaced, so one width does for every letter.
    pub fn width(&self, face: Face, size: f32, spacing: f32, text: &str) -> f32 {
        text.chars().count() as f32 * (self.advance(face, size) + spacing)
    }

    pub fn advance(&self, face: Face, size: f32) -> f32 {
        self.faces[face as usize].metrics('0', size * face.fit()).advance_width
    }
}

/// A piece of the window being drawn. Nothing can spill outside it.
pub struct Painter<'a> {
    pub pix: Pixmap,
    pub fonts: &'a Fonts,
    pub scale: f32,
    origin: (f32, f32),
}

impl<'a> Painter<'a> {
    pub fn new(pix: Pixmap, fonts: &'a Fonts, scale: f32, origin: (f32, f32)) -> Self {
        Painter { pix, fonts, scale, origin }
    }

    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (x * self.scale - self.origin.0, y * self.scale - self.origin.1)
    }

    fn shape(&self, r: Rect, radius: f32) -> Option<tiny_skia::Path> {
        let (x, y) = self.at(r.x, r.y);
        let (w, h) = (r.w * self.scale, r.h * self.scale);
        let q = (radius * self.scale).min(w / 2.0).min(h / 2.0);
        if q < 0.5 {
            return tiny_skia::Rect::from_xywh(x, y, w, h).map(PathBuilder::from_rect);
        }
        let mut p = PathBuilder::new();
        p.move_to(x + q, y);
        p.line_to(x + w - q, y);
        p.quad_to(x + w, y, x + w, y + q);
        p.line_to(x + w, y + h - q);
        p.quad_to(x + w, y + h, x + w - q, y + h);
        p.line_to(x + q, y + h);
        p.quad_to(x, y + h, x, y + h - q);
        p.line_to(x, y + q);
        p.quad_to(x, y, x + q, y);
        p.close();
        p.finish()
    }

    fn put(&mut self, path: Option<tiny_skia::Path>, paint: &Paint) {
        if let Some(p) = path {
            self.pix.fill_path(&p, paint, FillRule::Winding, Transform::identity(), None);
        }
    }

    pub fn fill(&mut self, r: Rect, radius: f32, c: Rgb, a: f32) {
        let mut paint = Paint::default();
        paint.set_color(color(c, a));
        paint.anti_alias = true;
        // Thousands of these are plain boxes, the bars of a wave for one.
        if radius * self.scale < 0.5 {
            let (x, y) = self.at(r.x, r.y);
            return self.plain((x, y, x + r.w * self.scale, y + r.h * self.scale), a, |_| c);
        }
        self.put(self.shape(r, radius), &paint);
    }

    /// Top to bottom.
    pub fn shade(&mut self, r: Rect, radius: f32, from: Rgb, to: Rgb) {
        let (a, b) = (self.at(r.x, r.y), self.at(r.x, r.y + r.h));
        let stops = vec![GradientStop::new(0.0, color(from, 1.0)), GradientStop::new(1.0, color(to, 1.0))];
        let Some(shader) = LinearGradient::new(Point::from_xy(a.0, a.1), Point::from_xy(b.0, b.1), stops, SpreadMode::Pad, Transform::identity())
        else {
            return;
        };
        let paint = Paint { shader, anti_alias: true, ..Default::default() };
        let q = (radius * self.scale).max(1.0);
        let (w, h) = (self.pix.width() as i32, self.pix.height() as i32);
        let (left, right) = (((a.0 + q).ceil() as i32).max(0), ((a.0 + r.w * self.scale - q).floor() as i32).min(w));
        let (top, low) = (((a.1 + q).ceil() as i32).max(0), ((b.1 - q).floor() as i32).min(h));
        if (right - left).max(0) * (low - top).max(0) < 60_000 {
            return self.put(self.shape(r, radius), &paint);
        }
        // On a large plate every line is one colour from side to side. Only the ends with the round
        // corners need a path.
        let (x0, x1) = (a.0, a.0 + r.w * self.scale);
        let mix = |a: u8, b: u8, t: f32| (f32::from(a) + (f32::from(b) - f32::from(a)) * t.clamp(0.0, 1.0)).round() as u8;
        let at = move |y: i32| {
            let t = (y as f32 + 0.5 - a.1) / (b.1 - a.1);
            (mix(from.0, to.0, t), mix(from.1, to.1, t), mix(from.2, to.2, t))
        };
        if radius * self.scale < 0.5 {
            return self.plain((x0, a.1, x1, b.1), 1.0, at);
        }
        self.plain((x0, top as f32, x1, low as f32), 1.0, at);
        for (edge, flat, q) in [(a.1, top as f32, q), (b.1, low as f32, q)] {
            let mut p = PathBuilder::new();
            let bend = if edge < flat { edge + q } else { edge - q };
            p.move_to(x0, flat);
            p.line_to(x0, bend);
            p.quad_to(x0, edge, x0 + q, edge);
            p.line_to(x1 - q, edge);
            p.quad_to(x1, edge, x1, bend);
            p.line_to(x1, flat);
            p.close();
            self.put(p.finish(), &paint);
        }
    }

    /// A box in pixels, each line in one colour, with soft edges where it covers only part of a pixel.
    fn plain(&mut self, (x0, y0, x1, y1): (f32, f32, f32, f32), alpha: f32, color: impl Fn(i32) -> Rgb) {
        let (w, h) = (self.pix.width() as i32, self.pix.height() as i32);
        let (left, right) = ((x0.floor() as i32).max(0), (x1.ceil() as i32).min(w));
        let (top, low) = ((y0.floor() as i32).max(0), (y1.ceil() as i32).min(h));
        let covered = |i: i32, a: f32, b: f32| ((i as f32 + 1.0).min(b) - (i as f32).max(a)).clamp(0.0, 1.0);
        let data = self.pix.data_mut();
        for y in top..low {
            let (c, down) = (color(y), covered(y, y0, y1) * alpha);
            let c = [c.0, c.1, c.2, 255];
            let row = &mut data[(y * w + left) as usize * 4..][..(right - left).max(0) as usize * 4];
            for (i, p) in row.chunks_exact_mut(4).enumerate() {
                let k = down * covered(left + i as i32, x0, x1);
                if k > 0.998 {
                    p.copy_from_slice(&c);
                } else {
                    p.iter_mut().zip(c).for_each(|(o, c)| *o = (f32::from(*o) + (f32::from(c) - f32::from(*o)) * k + 0.5) as u8);
                }
            }
        }
    }

    pub fn outline(&mut self, r: Rect, radius: f32, width: f32, c: Rgb, a: f32) {
        let mut paint = Paint::default();
        paint.set_color(color(c, a));
        // The straight sides of a large plate are four thin boxes. Only its corners bend.
        let (q, thick) = (radius * self.scale, (width * self.scale).max(1.0));
        if r.w.min(r.h) * self.scale > 160.0 && q >= 0.5 {
            let (l, t) = self.at(r.x, r.y);
            let (r, b) = (l + r.w * self.scale, t + r.h * self.scale);
            let (l, t, r, b, half) = (l + thick / 2.0, t + thick / 2.0, r - thick / 2.0, b - thick / 2.0, thick / 2.0);
            for side in [
                (l + q, t - half, r - q, t + half),
                (l + q, b - half, r - q, b + half),
                (l - half, t + q, l + half, b - q),
                (r - half, t + q, r + half, b - q),
            ] {
                self.plain(side, a, |_| c);
            }
            let stroke = Stroke { width: thick, ..Default::default() };
            for (x, y, dx, dy) in [(l, t, q, q), (r, t, -q, q), (l, b, q, -q), (r, b, -q, -q)] {
                let mut p = PathBuilder::new();
                p.move_to(x, y + dy);
                p.quad_to(x, y, x + dx, y);
                if let Some(p) = p.finish() {
                    self.pix.stroke_path(&p, &paint, &stroke, Transform::identity(), None);
                }
            }
            return;
        }
        if let Some(p) = self.shape(r.inset(width / 2.0), radius) {
            let stroke = Stroke { width: (width * self.scale).max(1.0), ..Default::default() };
            self.pix.stroke_path(&p, &paint, &stroke, Transform::identity(), None);
        }
    }

    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), width: f32, c: Rgb, alpha: f32) {
        let (a, b) = (self.at(a.0, a.1), self.at(b.0, b.1));
        let mut p = PathBuilder::new();
        p.move_to(a.0, a.1);
        p.line_to(b.0, b.1);
        let mut paint = Paint::default();
        paint.set_color(color(c, alpha));
        if let Some(p) = p.finish() {
            let stroke = Stroke { width: width * self.scale, line_cap: LineCap::Round, ..Default::default() };
            self.pix.stroke_path(&p, &paint, &stroke, Transform::identity(), None);
        }
    }

    /// A disc lit from the upper left, or a soft light when `edge` is see-through.
    pub fn disc(&mut self, (x, y): (f32, f32), radius: f32, centre: Rgb, edge: Rgb, edge_alpha: f32) {
        let (cx, cy) = self.at(x, y);
        let r = radius * self.scale;
        let lit = if edge_alpha < 1.0 { (cx, cy) } else { (cx - r * 0.35, cy - r * 0.4) };
        let stops =
            vec![GradientStop::new(0.0, color(centre, if edge_alpha < 1.0 { 0.55 } else { 1.0 })), GradientStop::new(1.0, color(edge, edge_alpha))];
        let reach = if edge_alpha < 1.0 { r } else { r * 1.4 };
        let Some(shader) =
            RadialGradient::new(Point::from_xy(lit.0, lit.1), Point::from_xy(lit.0, lit.1), reach, stops, SpreadMode::Pad, Transform::identity())
        else {
            return;
        };
        let paint = Paint { shader, anti_alias: true, ..Default::default() };
        self.put(PathBuilder::from_circle(cx, cy, r), &paint);
    }

    /// Dirt and rubbed patches on a painted face. The same on every drawing of the same place.
    pub fn wear(&mut self, r: Rect, seed: u32, strength: i32) {
        let (a, b) = (self.at(r.x, r.y), self.at(r.x + r.w, r.y + r.h));
        let (w, h) = (self.pix.width() as i32, self.pix.height() as i32);
        let hash = move |x: i32, y: i32| {
            let n = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_246_822_519);
            let n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
            ((n >> 15) & 255) as f32 / 255.0
        };
        let soft = |v: f32| v * v * (3.0 - 2.0 * v);
        let step = 26.0 * self.scale;
        let (x0, y0) = (self.origin.0 as i32, self.origin.1 as i32);
        let (left, right) = ((a.0.round() as i32).max(0), (b.0.round() as i32).min(w));
        let (top, low) = ((a.1.round() as i32).max(0), (b.1.round() as i32).min(h));
        if left >= right || top >= low {
            return;
        }
        // Two clouds, a coarse one and a fine one. Which lump of each a column is in, and how far, is
        // the same for every line, and between two lumps it is a straight mix.
        const CLOUDS: [(f32, f32, f32); 2] = [(1.0, 1.0, 0.55), (3.1, 2.3, 0.25)];
        let across = CLOUDS.map(|(k, ..)| {
            let at = |x: i32| (x + x0) as f32 / step * k;
            let first = at(left).floor() as i32;
            let all: Vec<(usize, f32)> = (left..right).map(|x| ((at(x).floor() as i32 - first) as usize, soft(at(x) - at(x).floor()))).collect();
            (first, all)
        });
        let across = &across;
        let line = move |y: i32, row: &mut [u8]| {
            let lumps = [0, 1].map(|c| {
                let gy = (y + y0) as f32 / step * CLOUDS[c].1;
                let (j, v) = (gy.floor() as i32, soft(gy - gy.floor()));
                let (first, all) = &across[c];
                let n = all.last().map_or(0, |l| l.0 as i32 + 2);
                (*first..first + n).map(|i| (hash(i, j) * (1.0 - v) + hash(i, j + 1) * v) * CLOUDS[c].2).collect::<Vec<f32>>()
            });
            for (k, p) in row[left as usize * 4..right as usize * 4].chunks_exact_mut(4).enumerate() {
                let cloud = |c: usize| {
                    let (i, u) = across[c].1[k];
                    lumps[c][i] + (lumps[c][i + 1] - lumps[c][i]) * u
                };
                let n = cloud(0) + cloud(1) + hash(left + k as i32 + x0, y + y0) * 0.20 - 0.56;
                let d = (n * strength as f32) as i32;
                p[..3].iter_mut().for_each(|v| *v = (i32::from(*v) + d).clamp(0, 255) as u8);
            }
        };
        let wide = w as usize * 4;
        let rows = &mut self.pix.data_mut()[top as usize * wide..low as usize * wide];
        // A small key isn't worth waking anybody for.
        if (right - left) * (low - top) < 200_000 {
            return rows.chunks_exact_mut(wide).enumerate().for_each(|(i, r)| line(top + i as i32, r));
        }
        let each = ((low - top) as usize).div_ceil(4);
        std::thread::scope(|s| {
            for (n, part) in rows.chunks_mut(each * wide).enumerate() {
                s.spawn(move || part.chunks_exact_mut(wide).enumerate().for_each(|(i, r)| line(top + (n * each + i) as i32, r)));
            }
        });
    }

    /// Where the paint has come off, mostly at the edges, down to the metal and what grows on it.
    pub fn chips(&mut self, r: Rect, seed: u32, count: usize) {
        let mut n = seed.wrapping_mul(2_654_435_761) ^ 0x5bd1_e995;
        let mut next = || {
            n ^= n << 13;
            n ^= n >> 17;
            n ^= n << 5;
            (n >> 8) as f32 / (1 << 24) as f32
        };
        for _ in 0..count {
            let (along, side, size, kind) = (next(), next(), 0.7 + next().powi(3) * 2.6, next());
            let d = 1.0 + next().powi(3) * 7.0;
            let (x, y) = match (side * 4.0) as u32 {
                0 => (r.x + along * r.w, r.y + d),
                1 => (r.x + along * r.w, r.y + r.h - d),
                2 => (r.x + d, r.y + along * r.h),
                _ => (r.x + r.w - d, r.y + along * r.h),
            };
            let (x, y) = (x.clamp(r.x + 2.0, r.x + r.w - 3.0), y.clamp(r.y + 2.0, r.y + r.h - 3.0));
            let long = size * (1.0 + kind * 1.8);
            let at = Rect::new(x, y, long, size).within(r);
            p_fill(self, at, (38, 25, 17), 0.75);
            p_fill(
                self,
                Rect::new(at.x + 0.4, at.y + 0.5, (at.w - 0.6).max(0.4), (at.h - 0.6).max(0.4)),
                if kind > 0.45 { (150, 143, 128) } else { (116, 66, 36) },
                0.8,
            );
        }
    }

    /// A slotted screw, and the rust that has run down from it.
    pub fn screw(&mut self, (x, y): (f32, f32), seed: u32) {
        for i in 0..5 {
            let k = i as f32;
            let long = 3.0 + ((seed * 7 + i * 13) % 11) as f32;
            self.fill(Rect::new(x - 2.4 + k * 1.1, y + 1.0, 1.2, long), 0.6, ink::RUST, 0.20);
        }
        self.disc((x, y + 0.8), 4.4, (20, 18, 15), (20, 18, 15), 1.0);
        self.disc((x, y), 3.7, (164, 155, 134), (66, 58, 47), 1.0);
        let a = seed as f32 * 1.7;
        self.line((x - a.cos() * 2.5, y - a.sin() * 2.5), (x + a.cos() * 2.5, y + a.sin() * 2.5), 1.0, (22, 19, 15), 1.0);
    }

    /// A small lamp behind coloured glass.
    pub fn jewel(&mut self, c: (f32, f32), radius: f32, light: Rgb, lit: bool) {
        self.disc((c.0, c.1 + 0.8), radius + 2.4, (12, 11, 10), (12, 11, 10), 1.0);
        self.disc(c, radius + 1.8, (170, 163, 146), (60, 56, 48), 1.0);
        if lit {
            self.disc(c, radius * 3.0, light, light, 0.0);
            self.disc(c, radius, blend(light, (255, 250, 230), 0.72), light, 1.0);
        } else {
            self.disc(c, radius, blend(light, (12, 10, 8), 0.55), blend(light, (12, 10, 8), 0.86), 1.0);
        }
    }

    /// A bakelite knob with a ribbed skirt, and a white line that says where it stands.
    pub fn knob(&mut self, c: (f32, f32), radius: f32, from: (f32, f32), to: (f32, f32)) {
        self.disc((c.0 + 1.0, c.1 + 3.0), radius + 1.0, (6, 5, 5), (6, 5, 5), 1.0);
        self.disc(c, radius, (72, 67, 60), (17, 15, 14), 1.0);
        for i in 0..24 {
            let a = i as f32 * std::f32::consts::TAU / 24.0;
            let (x, y) = (a.cos(), a.sin());
            self.line((c.0 + x * radius * 0.84, c.1 + y * radius * 0.84), (c.0 + x * radius * 0.97, c.1 + y * radius * 0.97), 1.1, (8, 7, 6), 0.75);
        }
        self.disc((c.0, c.1 + 0.8), radius * 0.77, (10, 9, 8), (10, 9, 8), 1.0);
        self.disc(c, radius * 0.75, (92, 86, 77), (28, 25, 23), 1.0);
        self.line(from, to, 2.4, (240, 233, 212), 1.0);
    }

    /// Light spilling round a lit thing.
    pub fn glow(&mut self, r: Rect, radius: f32, c: Rgb) {
        for i in 1..=4 {
            let d = i as f32;
            self.outline(Rect::new(r.x - d, r.y - d, r.w + 2.0 * d, r.h + 2.0 * d), radius + d, 1.2, c, 0.22 / d);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, x: f32, base: f32, face: Face, size: f32, spacing: f32, c: Rgb, text: &str) {
        let px = (size * face.fit() * self.scale).max(1.0);
        let (mut pen, y) = self.at(x, base);
        let mut cache = self.fonts.cache.borrow_mut();
        let (w, h) = (self.pix.width() as i32, self.pix.height() as i32);
        let data = self.pix.data_mut();
        for ch in text.chars() {
            let g = cache.entry((face, ch, (px * 8.0) as u32)).or_insert_with(|| {
                let (m, ink) = self.fonts.faces[face as usize].rasterize(ch, px);
                Glyph { w: m.width, h: m.height, left: m.xmin, top: -(m.ymin + m.height as i32), advance: m.advance_width, ink }
            });
            let (gx, gy) = (pen.round() as i32 + g.left, y.round() as i32 + g.top);
            for row in 0..g.h as i32 {
                let py = gy + row;
                if py < 0 || py >= h {
                    continue;
                }
                for col in 0..g.w as i32 {
                    let px = gx + col;
                    let a = u32::from(g.ink[(row * g.w as i32 + col) as usize]);
                    if a == 0 || px < 0 || px >= w {
                        continue;
                    }
                    let i = ((py * w + px) * 4) as usize;
                    for (d, s) in data[i..i + 3].iter_mut().zip([c.0, c.1, c.2]) {
                        *d = ((u32::from(s) * a + u32::from(*d) * (255 - a)) / 255) as u8;
                    }
                }
            }
            pen += g.advance + spacing * self.scale;
        }
    }

    /// One line in the middle of a box, made smaller if it has to be.
    pub fn label(&mut self, r: Rect, face: Face, size: f32, spacing: f32, c: Rgb, text: &str) {
        let wide = self.fonts.width(face, size, spacing, text) - spacing;
        let fit = (r.w / wide).min(1.0);
        let (size, spacing) = (size * fit, spacing * fit);
        self.text(r.x + (r.w - wide * fit) / 2.0, r.y + r.h / 2.0 + size * face.fit() * 0.35, face, size, spacing, c, text);
    }

    pub fn onto(self, frame: &mut Pixmap) {
        // It began as a piece of the housing, so nothing shines through and it can just be copied.
        let (x, y) = (self.origin.0 as usize * 4, self.origin.1 as usize);
        let (from, to) = (self.pix.width() as usize * 4, frame.width() as usize * 4);
        for (a, b) in self.pix.data().chunks_exact(from).zip(frame.data_mut().chunks_exact_mut(to).skip(y)) {
            b[x..x + from].copy_from_slice(a);
        }
    }
}
