//! Drawing, all on the processor. Sizes are in desk units; `scale` turns them into pixels,
//! which is why everything on the desk grows and shrinks together, smoothly.

use crate::material::{BRASS, Solid, Stuff};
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

/// The colours of lamps and letters. What things are made of is in `material.rs`. Red is only ever a
/// stop or a fault.
pub mod ink {
    use super::Rgb;
    pub const VOID: Rgb = (13, 12, 11);
    pub const GLASS: Rgb = (22, 21, 18);
    pub const STEEL_DARK: Rgb = (52, 55, 48);
    pub const EDGE: Rgb = (112, 107, 93);
    pub const PHOSPHOR: Rgb = (96, 200, 128);
    pub const BRIGHT: Rgb = (172, 240, 186);
    pub const LOW: Rgb = (34, 78, 58);
    pub const TEXT: Rgb = (246, 236, 212);
    pub const DIM: Rgb = (194, 186, 165);
    pub const FAINT: Rgb = (158, 151, 133);
    pub const BRASS: Rgb = (168, 138, 82);
    pub const AMBER: Rgb = (255, 166, 62);
    pub const RED: Rgb = (212, 54, 34);
    pub const BLUE: Rgb = (104, 178, 224);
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
    /// Every letter as wide as the next: only where a person writes, and in the log.
    Mono,
    /// What is on the keys and the plates.
    Bold,
    /// The letters over the door of a picture house, for the names of things.
    Tube,
    /// Everything that is read.
    Text,
    /// Mono, for what Claude writes in heavy letters.
    Thick,
    /// Only the signs that no other face has.
    Signs,
}

impl Face {
    /// How large a face is drawn, so that all of them look the same size beside each other.
    fn fit(self) -> f32 {
        match self {
            Face::Mono | Face::Thick | Face::Signs => 1.0,
            Face::Bold => 1.10,
            Face::Tube => 0.84,
            Face::Text => 1.09,
        }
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
    faces: [fontdue::Font; 6],
    /// How wide each letter of each face is, at size 1.
    wide: [Vec<f32>; 6],
    /// Keys and caps that were worked out before, see `material.rs`.
    pub made: RefCell<HashMap<String, std::rc::Rc<Pixmap>>>,
    cache: RefCell<HashMap<(Face, char, u32, u8), Glyph>>,
}

impl Fonts {
    pub fn new() -> Fonts {
        let load = |b: &[u8]| fontdue::Font::from_bytes(b, fontdue::FontSettings::default()).expect("built-in font");
        let faces = [
            load(include_bytes!("../../../assets/fonts/IBMPlexMono-Regular.ttf")),
            load(include_bytes!("../../../assets/fonts/BarlowSemiCondensed-SemiBold.ttf")),
            load(include_bytes!("../../../assets/fonts/Limelight-Regular.ttf")),
            load(include_bytes!("../../../assets/fonts/Barlow-Medium.ttf")),
            load(include_bytes!("../../../assets/fonts/IBMPlexMono-Bold.ttf")),
            load(include_bytes!("../../../assets/fonts/DejaVuSansMono.ttf")),
        ];
        let wide =
            [0, 1, 2, 3, 4, 5].map(|f: usize| (0..256u32).map(|c| faces[f].metrics(char::from(c as u8), 100.0).advance_width / 100.0).collect());
        Fonts { faces, wide, made: RefCell::default(), cache: RefCell::default() }
    }

    /// A sign that a face doesn't have comes from the one that has most of them.
    fn holds(&self, face: Face, c: char) -> &fontdue::Font {
        let own = &self.faces[face as usize];
        if own.lookup_glyph_index(c) != 0 {
            return own;
        }
        [Face::Mono, Face::Signs].map(|f| &self.faces[f as usize]).into_iter().find(|f| f.lookup_glyph_index(c) != 0).unwrap_or(own)
    }

    /// Letters are kept from page to page. Only a window that was dragged through many sizes leaves
    /// more of them than are worth keeping.
    pub fn tidy(&self) {
        let mut all = self.cache.borrow_mut();
        if all.len() > 4000 {
            all.clear();
        }
    }

    pub fn width(&self, face: Face, size: f32, spacing: f32, text: &str) -> f32 {
        let wide = &self.wide[face as usize];
        let one = |c: char| wide.get(c as usize).copied().unwrap_or_else(|| self.holds(face, c).metrics(c, 100.0).advance_width / 100.0);
        text.chars().map(|c| one(c) * size * face.fit() + spacing).sum()
    }

    /// Text broken into lines no wider than this, between words.
    pub fn lines(&self, face: Face, size: f32, text: &str, room: f32) -> Vec<std::ops::Range<usize>> {
        let mut out = Vec::new();
        let (mut start, mut end) = (0, 0);
        for (i, w) in text.split_inclusive([' ', '\n']).scan(0, |at, w| Some((std::mem::replace(at, *at + w.len()), w))) {
            if end > start && self.width(face, size, 0.0, &text[start..i + w.trim_end().len()]) > room {
                out.push(start..end);
                start = i;
            }
            end = i + w.trim_end().len();
            if w.ends_with('\n') {
                out.push(start..end);
                (start, end) = (i + w.len(), i + w.len());
            }
        }
        if end > start || out.is_empty() {
            out.push(start..end);
        }
        out
    }

    /// The width of a figure, which is about that of any letter. Text that is broken into lines counts
    /// with this one.
    pub fn advance(&self, face: Face, size: f32) -> f32 {
        self.wide[face as usize]['0' as usize] * size * face.fit()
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

    /// A slotted brass screw, let into the plate.
    pub fn screw(&mut self, (x, y): (f32, f32), seed: u32) {
        self.halo(Rect::new(x - 4.0, y - 3.4, 8.0, 8.0), 4.0, 2.0, ink::VOID, 0.55);
        self.round((x, y), 4.0, 2.6, BRASS);
        let a = seed as f32 * 1.7;
        let (dx, dy) = (a.cos() * 2.9, a.sin() * 2.9);
        self.line((x - dx, y - dy), (x + dx, y + dy), 1.1, (34, 22, 10), 0.95);
        self.line((x - dx, y - dy + 0.7), (x + dx, y + dy + 0.7), 0.4, (255, 226, 160), 0.5);
    }

    /// A small lamp behind coloured glass, in a turned brass ring.
    pub fn jewel(&mut self, c: (f32, f32), radius: f32, light: Rgb, lit: bool) {
        self.round(c, radius + 1.9, 1.5, BRASS);
        self.disc(c, radius + 0.4, ink::VOID, ink::VOID, 1.0);
        self.round(c, radius, radius * 0.6, Stuff::Lens(light, if lit { 1.0 } else { 0.12 }));
        self.disc((c.0 - radius * 0.32, c.1 - radius * 0.42), radius * 0.26, (255, 252, 240), (255, 252, 240), 0.05);
        if lit {
            self.disc(c, radius * 2.6, light, light, 0.0);
        }
    }

    /// A ribbed bakelite knob with a turned metal cap, and a white line that says where it stands.
    pub fn knob(&mut self, c: (f32, f32), radius: f32, from: (f32, f32), to: (f32, f32)) {
        self.halo(Rect::new(c.0 - radius + 1.0, c.1 - radius + 4.0, radius * 2.0, radius * 2.0), radius, radius * 0.22 + 1.0, (0, 0, 0), 0.6);
        let at = |r: f32| Rect::new(c.0 - r, c.1 - r, r * 2.0, r * 2.0);
        let ribs = if radius > 12.0 { 36.0 } else { 18.0 };
        self.solid(at(radius), Solid::new(Stuff::Bakelite((58, 52, 48)), radius, radius * 0.30).ribs(ribs));
        self.round(c, radius * 0.72, 1.2, BRASS);
        self.round(c, radius * 0.66, radius * 0.10, Stuff::Spun((176, 174, 168)));
        self.line(from, to, (radius * 0.13).clamp(1.8, 3.2), (24, 18, 14), 1.0);
        self.line(from, to, (radius * 0.07).clamp(1.0, 1.8), (255, 244, 214), 1.0);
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
        self.ink(x, base, face, size, spacing, c, 1.0, text);
    }

    /// Letters that were cut into the surface and filled with paint.
    #[allow(clippy::too_many_arguments)]
    pub fn engraved(&mut self, x: f32, base: f32, face: Face, size: f32, spacing: f32, c: Rgb, text: &str) {
        let dark = c.0 < 90;
        let (edge, by, k) = if dark { ((255, 250, 226), 0.8, 0.45) } else { (ink::VOID, -0.9, 0.85) };
        self.ink(x, base + by, face, size, spacing, edge, k, text);
        self.ink(x, base, face, size, spacing, c, 1.0, text);
    }

    /// Letters that shine by themselves, behind glass.
    #[allow(clippy::too_many_arguments)]
    pub fn neon(&mut self, x: f32, base: f32, face: Face, size: f32, spacing: f32, c: Rgb, text: &str) {
        for (far, k) in [(size * 0.13, 0.10), (size * 0.06, 0.16)] {
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                self.ink(x + a.cos() * far, base + a.sin() * far, face, size, spacing, c, k, text);
            }
        }
        self.ink(x, base, face, size, spacing, blend(c, (255, 250, 232), 0.55), 1.0, text);
    }

    /// Letters stand at thirds of a pixel, so that the room between them is even.
    #[allow(clippy::too_many_arguments)]
    fn ink(&mut self, x: f32, base: f32, face: Face, size: f32, spacing: f32, c: Rgb, alpha: f32, text: &str) {
        let px = (size * face.fit() * self.scale).max(1.0);
        let (mut pen, y) = self.at(x, base);
        let mut cache = self.fonts.cache.borrow_mut();
        let (w, h) = (self.pix.width() as i32, self.pix.height() as i32);
        let data = self.pix.data_mut();
        let alpha = (alpha * 256.0) as u32;
        for ch in text.chars() {
            let thirds = (pen * 3.0).round() as i32;
            let (whole, part) = (thirds.div_euclid(3), thirds.rem_euclid(3));
            let g = cache.entry((face, ch, (px * 8.0) as u32, part as u8)).or_insert_with(|| {
                let (m, fine) = self.fonts.holds(face, ch).rasterize_subpixel(ch, px);
                // Three samples to a pixel, moved along by the part and added up again.
                let wide = m.width + 1;
                let mut ink = vec![0; wide * m.height];
                for (row, from) in ink.chunks_exact_mut(wide.max(1)).zip(fine.chunks_exact((m.width * 3).max(1))) {
                    for (i, o) in row.iter_mut().enumerate() {
                        let sum: u32 = (0..3)
                            .map(|k| (i * 3 + k) as i32 - part)
                            .filter(|k| *k >= 0)
                            .filter_map(|k| from.get(k as usize))
                            .map(|v| u32::from(*v))
                            .sum();
                        *o = (sum / 3) as u8;
                    }
                }
                Glyph { w: wide, h: m.height, left: m.xmin, top: -(m.ymin + m.height as i32), advance: m.advance_width, ink }
            });
            let (gx, gy) = (whole + g.left, y.round() as i32 + g.top);
            for row in 0..g.h as i32 {
                let py = gy + row;
                if py < 0 || py >= h {
                    continue;
                }
                for col in 0..g.w as i32 {
                    let px = gx + col;
                    let a = u32::from(g.ink[(row * g.w as i32 + col) as usize]) * alpha / 256;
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

    /// Goes over every pixel of a box that is in the picture, with its place in desk units. A large
    /// one is shared among four threads.
    pub fn pixels(&mut self, r: Rect, each: impl Fn(f32, f32, &mut [u8]) + Copy + Send) {
        let (a, b) = (self.at(r.x, r.y), self.at(r.x + r.w, r.y + r.h));
        let (w, h) = (self.pix.width() as i32, self.pix.height() as i32);
        let (left, right) = ((a.0.floor() as i32).max(0), (b.0.ceil() as i32).min(w));
        let (top, low) = ((a.1.floor() as i32).max(0), (b.1.ceil() as i32).min(h));
        if left >= right || top >= low {
            return;
        }
        let (one, origin) = (1.0 / self.scale, self.origin);
        let line = move |y: i32, row: &mut [u8]| {
            let v = (y as f32 + 0.5 + origin.1) * one;
            for (i, p) in row[left as usize * 4..right as usize * 4].chunks_exact_mut(4).enumerate() {
                each(((left + i as i32) as f32 + 0.5 + origin.0) * one, v, &mut p[..3]);
            }
        };
        let wide = w as usize * 4;
        let rows = &mut self.pix.data_mut()[top as usize * wide..low as usize * wide];
        // A small key isn't worth waking anybody for.
        if (right - left) * (low - top) < 60_000 {
            return rows.chunks_exact_mut(wide).enumerate().for_each(|(i, r)| line(top + i as i32, r));
        }
        let part = ((low - top) as usize).div_ceil(4);
        std::thread::scope(|s| {
            for (n, some) in rows.chunks_mut(part * wide).enumerate() {
                s.spawn(move || some.chunks_exact_mut(wide).enumerate().for_each(|(i, r)| line(top + (n * part + i) as i32, r)));
            }
        });
    }

    /// A drawing, made to fit. Each point is the mean of what lies under it, so fine lines stay whole.
    pub fn picture(&mut self, r: Rect, from: &Pixmap) {
        let (w, h) = (from.width() as f32, from.height() as f32);
        let step = 1.0 / self.scale / 4.0;
        self.pixels(r, move |x, y, old| {
            let mut sum = [0u32; 3];
            for i in 0..16 {
                let (dx, dy) = ((i % 4) as f32 - 1.5, (i / 4) as f32 - 1.5);
                let px = ((x + dx * step - r.x) / r.w * w).clamp(0.0, w - 1.0) as usize;
                let py = ((y + dy * step - r.y) / r.h * h).clamp(0.0, h - 1.0) as usize;
                let at = (py * w as usize + px) * 4;
                sum.iter_mut().zip(&from.data()[at..at + 3]).for_each(|(s, v)| *s += u32::from(*v));
            }
            old.iter_mut().zip(sum).for_each(|(o, s)| *o = (s / 16) as u8);
        });
    }

    /// A picture made before, put down on whole pixels.
    pub fn stamp(&mut self, (x, y): (f32, f32), from: &Pixmap) {
        let (x, y) = self.at(x, y);
        let (x, y) = (x.round() as i32, y.round() as i32);
        let (w, h) = (self.pix.width() as i32, self.pix.height() as i32);
        let (fw, fh) = (from.width() as i32, from.height() as i32);
        let (left, right) = (x.max(0), (x + fw).min(w));
        if left >= right {
            return;
        }
        for py in y.max(0)..(y + fh).min(h) {
            let a = ((py - y) * fw + left - x) as usize * 4;
            let b = (py * w + left) as usize * 4;
            let n = (right - left) as usize * 4;
            let (src, to) = (&from.data()[a..a + n], &mut self.pix.data_mut()[b..b + n]);
            for (s, o) in src.chunks_exact(4).zip(to.chunks_exact_mut(4)) {
                let through = 255 - u32::from(s[3]);
                if through == 0 {
                    o[..3].copy_from_slice(&s[..3]);
                } else {
                    (0..3).for_each(|i| o[i] = (u32::from(s[i]) + u32::from(o[i]) * through / 255).min(255) as u8);
                }
            }
        }
    }

    /// One line in the middle of a box, made smaller if it has to be.
    pub fn label(&mut self, r: Rect, face: Face, size: f32, spacing: f32, c: Rgb, text: &str) {
        let (x, y, size, spacing) = self.middle(r, face, size, spacing, text);
        self.text(x, y, face, size, spacing, c, text);
    }

    /// Where a line goes to stand in the middle of a box, and how large it can be.
    pub fn middle(&self, r: Rect, face: Face, size: f32, spacing: f32, text: &str) -> (f32, f32, f32, f32) {
        let wide = (self.fonts.width(face, size, spacing, text) - spacing).max(0.1);
        let fit = (r.w / wide).min(1.0);
        (r.x + (r.w - wide * fit) / 2.0, r.y + r.h / 2.0 + size * fit * face.fit() * 0.35, size * fit, spacing * fit)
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
