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

/// The materials: steel, glass, phosphor, tape and lamps. Red is only ever a stop or a fault.
pub mod ink {
    use super::Rgb;
    pub const VOID: Rgb = (4, 5, 5);
    pub const GLASS: Rgb = (7, 9, 10);
    pub const STEEL: Rgb = (33, 37, 40);
    pub const STEEL_DARK: Rgb = (19, 22, 24);
    pub const EDGE: Rgb = (74, 81, 86);
    pub const PHOSPHOR: Rgb = (0, 196, 55);
    pub const BRIGHT: Rgb = (88, 255, 128);
    pub const LOW: Rgb = (20, 92, 42);
    pub const TEXT: Rgb = (227, 231, 223);
    pub const DIM: Rgb = (169, 179, 166);
    pub const FAINT: Rgb = (138, 148, 131);
    pub const TAPE: Rgb = (200, 160, 0);
    pub const AMBER: Rgb = (240, 166, 64);
    pub const RED: Rgb = (224, 38, 27);
    pub const BLUE: Rgb = (120, 170, 190);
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
    Tube,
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
                load(include_bytes!("../../../assets/fonts/VT323-Regular.ttf")),
            ],
            cache: RefCell::default(),
        }
    }

    pub fn clear(&self) {
        self.cache.borrow_mut().clear();
    }

    /// All three faces are monospaced, so one width does for every letter.
    pub fn width(&self, face: Face, size: f32, spacing: f32, text: &str) -> f32 {
        text.chars().count() as f32 * (self.advance(face, size) + spacing)
    }

    pub fn advance(&self, face: Face, size: f32) -> f32 {
        self.faces[face as usize].metrics('0', size).advance_width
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
        self.put(self.shape(r, radius), &paint);
    }

    pub fn outline(&mut self, r: Rect, radius: f32, width: f32, c: Rgb, a: f32) {
        let mut paint = Paint::default();
        paint.set_color(color(c, a));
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

    /// Light spilling round a lit thing.
    pub fn glow(&mut self, r: Rect, radius: f32, c: Rgb) {
        for i in 1..=4 {
            let d = i as f32;
            self.outline(Rect::new(r.x - d, r.y - d, r.w + 2.0 * d, r.h + 2.0 * d), radius + d, 1.2, c, 0.22 / d);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, x: f32, base: f32, face: Face, size: f32, spacing: f32, c: Rgb, text: &str) {
        let px = (size * self.scale).max(1.0);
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
        self.text(r.x + (r.w - wide * fit) / 2.0, r.y + r.h / 2.0 + size * 0.34, face, size, spacing, c, text);
    }

    /// Fine grain, so big steel faces don't look like plastic.
    pub fn grain(&mut self, strength: i32) {
        let w = self.pix.width();
        for (i, p) in self.pix.data_mut().chunks_exact_mut(4).enumerate() {
            let (x, y) = (i as u32 % w, i as u32 / w);
            // Stretched sideways: brushed metal.
            let mut n = (x / 7).wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263);
            n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
            let d = ((n >> 16) & 15) as i32 * strength / 15 - strength / 2;
            p[..3].iter_mut().for_each(|v| *v = (i32::from(*v) + d).clamp(0, 255) as u8);
        }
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
