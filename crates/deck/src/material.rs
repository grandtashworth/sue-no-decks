//! What the desk is made of. Every surface has a shape and a material, and one lamp, up and to the
//! left, lights them all. Worked out for each pixel on the processor, so a bevel is as sharp on a
//! large screen as on a small one, and there is no picture anywhere that could be stretched.

use crate::paint::{Painter, Rect, Rgb};
use std::sync::LazyLock;

/// The side of the square of grain that all surfaces share. A power of two, so it repeats cheaply.
const N: usize = 512;

struct Grain {
    /// Soft clouds: patina, dirt, old polish.
    cloud: Vec<f32>,
    fine: Vec<f32>,
    /// Long scratches from left to right: brushed metal, and the grain of wood.
    brush: Vec<f32>,
}

static GRAIN: LazyLock<Grain> = LazyLock::new(|| {
    let mut n = 0x9e37_79b9_u32;
    let mut next = move || {
        n ^= n << 13;
        n ^= n >> 17;
        n ^= n << 5;
        (n >> 8) as f32 / (1 << 23) as f32 - 1.0
    };
    let fine: Vec<f32> = (0..N * N).map(|_| next()).collect();
    let mut cloud = vec![0.0; N * N];
    for (cells, loud) in [(6_usize, 0.55), (13, 0.40), (31, 0.28), (71, 0.18)] {
        let lumps: Vec<f32> = (0..cells * cells).map(|_| next()).collect();
        let soft = |v: f32| v * v * (3.0 - 2.0 * v);
        let at: Vec<(usize, f32)> = (0..N).map(|i| i as f32 * cells as f32 / N as f32).map(|v| (v as usize, soft(v.fract()))).collect();
        for (y, (j, v)) in at.iter().enumerate() {
            for (x, (i, u)) in at.iter().enumerate() {
                let l = |a: usize, b: usize| lumps[(b % cells) * cells + a % cells];
                let top = l(*i, *j) + (l(i + 1, *j) - l(*i, *j)) * u;
                let low = l(*i, j + 1) + (l(i + 1, j + 1) - l(*i, j + 1)) * u;
                cloud[y * N + x] += (top + (low - top) * v) * loud;
            }
        }
    }
    let mut brush = vec![0.0; N * N];
    const LONG: usize = 90;
    for y in 0..N {
        let row = &fine[y * N..][..N];
        let mut sum: f32 = row[..LONG].iter().sum();
        for x in 0..N {
            brush[y * N + x] = sum / LONG as f32 * 6.0 + row[x] * 0.12;
            sum += row[(x + LONG) % N] - row[x];
        }
    }
    Grain { cloud, fine, brush }
});

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stuff {
    /// Glossy paint on metal. Where it has worn through, the metal shows.
    Enamel(Rgb),
    /// Metal with a colour of its own, brushed from left to right.
    Metal(Rgb),
    /// Metal turned on a lathe: the light lies on it like the hands of a clock.
    Spun(Rgb),
    Bakelite(Rgb),
    Wood(Rgb),
    /// Coloured glass, and how strongly the lamp behind it burns, from 0 to 1.
    Lens(Rgb, f32),
}

pub const BRASS: Stuff = Stuff::Metal((198, 154, 84));
pub const COPPER: Stuff = Stuff::Metal((190, 112, 74));
pub const GUNMETAL: Stuff = Stuff::Metal((104, 106, 108));

/// A thing with a face and a bevelled edge.
#[derive(Clone, Copy, Debug)]
pub struct Solid {
    pub stuff: Stuff,
    pub radius: f32,
    /// How wide the bend at the edge is.
    pub bevel: f32,
    /// Pressed into the surface instead of standing on it.
    pub sunk: bool,
    /// How much of the edge has been worn away, from 0 to 1.
    pub worn: f32,
    /// Ribs around the edge, for fingers.
    pub ribs: f32,
    pub seed: u32,
    /// Only this much of the edge is drawn, because something else will cover the rest.
    pub only: f32,
}

impl Solid {
    pub fn new(stuff: Stuff, radius: f32, bevel: f32) -> Solid {
        Solid { stuff, radius, bevel, sunk: false, worn: 0.0, ribs: 0.0, seed: 0, only: f32::MAX }
    }
    pub fn sunk(self) -> Solid {
        Solid { sunk: true, ..self }
    }
    pub fn worn(self, worn: f32, seed: u32) -> Solid {
        Solid { worn, seed, ..self }
    }
    /// A frame: only so much of the edge.
    pub fn frame(self, only: f32) -> Solid {
        Solid { only, ..self }
    }
    pub fn ribs(self, ribs: f32) -> Solid {
        Solid { ribs, ..self }
    }
}

/// How far inside a box with round corners a point is, and which way is out.
fn depth(x: f32, y: f32, r: Rect, radius: f32) -> (f32, f32, f32) {
    let (hw, hh) = (r.w / 2.0, r.h / 2.0);
    let q = radius.min(hw).min(hh);
    let (dx, dy) = (x - r.x - hw, y - r.y - hh);
    let (ax, ay) = (dx.abs() - hw + q, dy.abs() - hh + q);
    if ax > 0.0 && ay > 0.0 {
        let long = (ax * ax + ay * ay).sqrt().max(1e-4);
        (q - long, ax / long * dx.signum(), ay / long * dy.signum())
    } else if ax > ay {
        (q - ax, dx.signum(), 0.0)
    } else {
        (q - ay, 0.0, dy.signum())
    }
}

fn ramp(v: f32, a: f32, b: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What a mirror sees in this room when it leans this way: a warm lamp above, a dark wall, and a
/// little of the floor.
fn room(nx: f32, ny: f32) -> f32 {
    let up = -(ny + nx * 0.45);
    0.80 + 0.85 * ramp(up, 0.12, 0.55) - 0.55 * ramp(-up, 0.05, 0.40) + 0.30 * ramp(-up, 0.50, 0.72)
}

const LAMP: (f32, f32, f32) = (-0.40, -0.68, 0.615);

impl Painter<'_> {
    /// Many small things are the same: every key on a page is one of a few sizes. Those are made once
    /// and then copied.
    pub fn solid(&mut self, r: Rect, s: Solid) {
        let k = self.scale;
        let (w, h) = ((r.w * k).round(), (r.h * k).round());
        if s.seed != 0 || w * h > 60_000.0 || w < 24.0 || h < 8.0 {
            return self.carve(r, s);
        }
        let what = format!("{w} {h} {k} {s:?}");
        let made = self.fonts.made.borrow().get(&what).cloned();
        let made = made.unwrap_or_else(|| {
            // On black and on white, and what differs is how much shines through.
            let on = |v: u8| {
                let mut pix = tiny_skia::Pixmap::new(w as u32, h as u32).expect("a small picture");
                pix.data_mut().fill(v);
                let mut p = Painter::new(pix, self.fonts, k, (0.0, 0.0));
                p.carve(Rect::new(0.0, 0.0, w / k, h / k), s);
                p.pix
            };
            let (mut a, b) = (on(0), on(255));
            for (a, b) in a.data_mut().chunks_exact_mut(4).zip(b.data().chunks_exact(4)) {
                a[3] = 255 - b[1].saturating_sub(a[1]);
            }
            let a = std::rc::Rc::new(a);
            let mut all = self.fonts.made.borrow_mut();
            if all.len() > 600 {
                all.clear();
            }
            all.insert(what, a.clone());
            a
        });
        self.stamp((r.x, r.y), &made);
    }

    fn carve(&mut self, r: Rect, s: Solid) {
        let grain = &*GRAIN;
        let (scale, tint) = (self.scale, move |c: Rgb| [f32::from(c.0), f32::from(c.1), f32::from(c.2)]);
        let sx = s.seed.wrapping_mul(2_654_435_761);
        let (off_x, off_y) = ((sx >> 7) as usize % N, (sx >> 19) as usize % N);
        let middle = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        // Grain is in desk units, a little finer, so that it looks the same on every screen.
        let fine_step = 1.7;
        self.pixels(r, move |x, y, old| {
            let (d, gx, gy) = depth(x, y, r, s.radius);
            let cover = (d * scale + 0.5).clamp(0.0, 1.0);
            if cover <= 0.0 || d > s.only {
                return;
            }
            let g = (((y * fine_step) as usize + off_y) & (N - 1)) * N + (((x * fine_step) as usize + off_x) & (N - 1));
            let (cloud, fine) = (grain.cloud[g], grain.fine[g]);
            let bend = if d < s.bevel { 1.0 - d.max(0.0) / s.bevel } else { 0.0 };
            let flat = bend == 0.0;
            let mut lean = bend * if s.sunk { -1.0 } else { 1.0 };
            let (mut nx, mut ny) = (gx, gy);
            if s.ribs > 0.0 && bend > 0.0 {
                let around = (y - middle.1).atan2(x - middle.0);
                let k = (around * s.ribs).sin() * 0.75;
                (nx, ny) = (gx - gy * k, gy + gx * k);
                lean *= 0.9;
            }
            nx *= lean;
            ny *= lean;
            let long = if flat { 1.0 } else { (nx * nx + ny * ny + 1.0).sqrt() };
            let (nx, ny, nz) = (nx / long, ny / long, 1.0 / long);
            let lit = if flat { 1.0 } else { (nx * LAMP.0 + ny * LAMP.1 + nz * LAMP.2).max(0.0) / LAMP.2 };
            // How mirror-like the bend is right here: the half way between the lamp and the eye.
            let half = (nx * -0.222 + ny * -0.378 + nz * 0.899).max(0.0);
            let down = ((y - r.y) / r.h.max(1.0)).clamp(0.0, 1.0);
            let c: [f32; 3] = match s.stuff {
                Stuff::Enamel(c) | Stuff::Bakelite(c) => {
                    let enamel = matches!(s.stuff, Stuff::Enamel(_));
                    let c = tint(c);
                    let shine = if flat { 0.0 } else { half.powi(60) * 105.0 };
                    let soft = if enamel { 9.0 } else { 3.0 };
                    let corner = if d > soft * 5.0 { 1.0 } else { 1.0 - 0.30 * (-d / soft).exp() };
                    let k = (0.30 + 0.70 * lit) * corner * (1.12 - 0.30 * down) + cloud * if enamel { 0.075 } else { 0.03 };
                    let mut c = c.map(|v| v * k + shine + fine * 1.3);
                    if s.worn > 0.0 {
                        let e = cloud * 0.9 + fine * 0.10 + if d > 14.0 { 0.0 } else { s.worn * 1.25 * (-d / 2.4).exp() } - 0.98;
                        if e > 0.0 {
                            let m = room(nx, ny) * (0.86 + grain.brush[g] * 0.10);
                            let to = (e * 14.0).min(1.0);
                            c = [0, 1, 2].map(|i| c[i] + ([156.0, 132.0, 98.0][i] * m - c[i]) * to);
                        } else if e > -0.07 {
                            let to = 1.0 + e / 0.07;
                            c = [0, 1, 2].map(|i| c[i] + ([34.0, 22.0, 14.0][i] - c[i]) * to * 0.75);
                        }
                    }
                    c
                }
                Stuff::Metal(c) => {
                    let c = tint(c);
                    let m = room(nx, ny) * (1.06 - 0.20 * down) + grain.brush[g] * 0.075 + cloud * 0.10;
                    let hot = (m - 1.05).max(0.0) * 150.0;
                    // Tarnish sits where no cloth ever reached.
                    let old = (cloud - 0.25).max(0.0) * 0.5;
                    [c[0] * m * (1.0 - old * 0.6) + hot, c[1] * m * (1.0 - old * 0.35) + hot * 0.92, c[2] * m * (1.0 - old * 0.2) + hot * 0.72]
                        .map(|v| v + fine * 1.5)
                }
                Stuff::Spun(c) => {
                    let c = tint(c);
                    let (dx, dy) = (x - middle.0, y - middle.1);
                    let around = dy.atan2(dx);
                    let rays = ((around - 0.95) * 2.0).cos().max(0.0).powi(5) * 0.85 + ((around + 0.5) * 2.0).cos().max(0.0).powi(12) * 0.30;
                    let ring = ((dx * dx + dy * dy).sqrt() * 5.0).sin() * 0.035;
                    let m = if bend > 0.0 { room(nx, ny) } else { 0.52 + rays + ring };
                    let hot = (m - 1.0).max(0.0) * 130.0;
                    c.map(|v| v * m + hot + fine * 1.5)
                }
                Stuff::Wood(c) => {
                    let c = tint(c);
                    // Grain is stretched along the board and bends a little with the clouds.
                    let bow = (cloud * 9.0) as isize;
                    let w = (((y * 1.1) as isize + bow + off_y as isize) as usize & (N - 1)) * N + (((x * 0.30) as usize + off_x) & (N - 1));
                    let line = grain.brush[w];
                    let pore = (grain.brush[(w + 97 * N) & (N * N - 1)] - 0.35).max(0.0);
                    let k = (0.35 + 0.65 * lit) * (0.92 + line * 0.26 + cloud * 0.18) - pore * 0.30;
                    [c[0] * k, c[1] * k * (1.0 - line * 0.05), c[2] * k].map(|v| v + fine * 1.1)
                }
                Stuff::Lens(c, on) => {
                    let c = tint(c);
                    // The lamp is behind the middle. Glass is darkest where it goes into the metal.
                    let (dx, dy) = ((x - middle.0) / (r.w * 0.5), (y - middle.1 - r.h * 0.06) / (r.h * 0.62));
                    let near = (-(dx * dx * 0.85 + dy * dy * 0.9)).exp();
                    let rim = 1.0 - 0.45 * (-d / 1.8).exp();
                    let body = (0.16 + on * (0.38 + 0.50 * near)) * rim * (1.0 + cloud * 0.05);
                    let white = on * near * near * 50.0;
                    // The window of the room on the upper half, and a thin line of light below.
                    let sheen = ramp(0.46 - down, 0.0, 0.40) * (16.0 + on * 16.0) + half.powi(50) * if bend > 0.0 { 60.0 } else { 0.0 };
                    [c[0] * body + white + sheen, c[1] * body + white * 0.94 + sheen, c[2] * body + white * 0.70 + sheen].map(|v| v + fine)
                }
            };
            for (o, v) in old.iter_mut().zip(c) {
                *o = (f32::from(*o) + (v.clamp(0.0, 255.0) - f32::from(*o)) * cover + 0.5) as u8;
            }
        });
    }

    /// A soft shadow under something, or a soft light round it.
    pub fn halo(&mut self, r: Rect, radius: f32, reach: f32, c: Rgb, strength: f32) {
        let wide = Rect::new(r.x - reach, r.y - reach, r.w + reach * 2.0, r.h + reach * 2.0);
        self.pixels(wide, move |x, y, old| {
            let d = depth(x, y, r, radius).0;
            let k = if d >= 0.0 { 1.0 } else { (1.0 + d / reach).max(0.0) };
            let k = k * k * strength;
            if k > 0.002 {
                for (o, v) in old.iter_mut().zip([c.0, c.1, c.2]) {
                    *o = (f32::from(*o) + (f32::from(v) - f32::from(*o)) * k + 0.5) as u8;
                }
            }
        });
    }

    /// The shadow of something that will stand here: only what can be seen of it.
    pub fn shadow(&mut self, r: Rect, radius: f32, reach: f32, strength: f32) {
        let wide = Rect::new(r.x - reach, r.y - reach, r.w + reach * 2.0, r.h + reach * 2.0);
        self.pixels(wide, move |x, y, old| {
            let d = depth(x, y, r, radius).0;
            if d < 9.0 {
                let k = (1.0 + d.min(0.0) / reach).max(0.0);
                let k = 1.0 - k * k * strength;
                old.iter_mut().for_each(|v| *v = (f32::from(*v) * k) as u8);
            }
        });
    }

    /// Something round, by its middle.
    pub fn round(&mut self, (x, y): (f32, f32), radius: f32, bevel: f32, stuff: Stuff) {
        self.solid(Rect::new(x - radius, y - radius, radius * 2.0, radius * 2.0), Solid::new(stuff, radius, bevel));
    }

    /// Glass over something that shines by itself, sunk into a thin metal frame.
    pub fn window(&mut self, r: Rect, lit: bool) {
        self.solid(r, Solid::new(if lit { Stuff::Metal((150, 214, 150)) } else { BRASS }, 3.5, 1.5).frame(3.0));
        self.fill(r.inset(1.5), 2.5, (8, 8, 9), 1.0);
        self.shade(r.inset(2.0), 2.2, (13, 14, 15), (24, 25, 25));
        self.halo(Rect::new(r.x + 3.0, r.y + 2.0, r.w - 6.0, 1.0), 0.5, 4.0f32.min(r.h * 0.2), (0, 0, 0), 0.55);
    }
}
