//! Say what you are thinking, and hear it: "rain on a tin roof, a siren far away, a huge crowd". Every
//! sound here is made by sums, none is a recording, so all of it belongs to whoever thinks of it. A word
//! nobody knows still gives a sound, always the same one.

use crate::audio::{Clip, Frame, RATE};
use crate::fx;
use std::f32::consts::{PI, TAU};

const R: f32 = RATE as f32;

struct Band {
    c: [f32; 3],
    z: [f32; 2],
}

impl Band {
    fn new(hz: f32, q: f32) -> Band {
        let w = TAU * (hz.max(12.0) / R).min(0.45);
        let a = w.sin() / (2.0 * q.max(0.2));
        Band { c: [a / (1.0 + a), -2.0 * w.cos() / (1.0 + a), (1.0 - a) / (1.0 + a)], z: [0.0; 2] }
    }

    fn run(&mut self, x: f32) -> f32 {
        let y = self.c[0] * x + self.z[0];
        let still = |v: f32| if v.abs() < 1e-15 { 0.0 } else { v };
        self.z[0] = still(self.z[1] - self.c[1] * y);
        self.z[1] = still(-self.c[0] * x - self.c[2] * y);
        y
    }
}

/// Where a sound is made.
pub struct Air {
    out: Vec<Frame>,
    seed: u32,
    /// Slower or faster, and how much of it there is.
    fast: f32,
    much: f32,
    /// One beat, in seconds.
    beat: f32,
}

impl Air {
    fn long(&self) -> f32 {
        self.out.len() as f32 / R
    }

    /// 0 to 1.
    fn any(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / (1 << 24) as f32
    }

    fn of(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.any()
    }

    fn side(&mut self) -> f32 {
        self.of(-0.9, 0.9)
    }

    /// Something that begins at `at`: a function of the seconds since then.
    fn put(&mut self, at: f32, long: f32, side: f32, g: f32, mut f: impl FnMut(f32) -> f32) {
        let (l, r) = (((1.0 - side) * PI / 4.0).sin() * g, ((1.0 + side) * PI / 4.0).sin() * g);
        let from = (at * R) as isize;
        let n = (long * R) as isize;
        for i in 0..n {
            // A sound that ends does it softly.
            let v = f(i as f32 / R) * ((n - i) as f32 / 240.0).min(1.0) * ((i + 1) as f32 / 24.0).min(1.0);
            if let Some(o) = usize::try_from(from + i).ok().and_then(|k| self.out.get_mut(k)) {
                *o = [o[0] + v * l, o[1] + v * r];
            }
        }
    }

    /// Noise around a pitch, louder and softer by itself, different on both sides.
    fn bed(&mut self, hz: f32, q: f32, g: f32, sway: f32, deep: f32) {
        for s in 0..2 {
            let (mut b, mut c) = (Band::new(hz, q), Band::new(hz * 1.04, q));
            let (p, w) = (self.any() * TAU, sway * self.fast * self.of(0.8, 1.2));
            for i in 0..self.out.len() {
                let t = i as f32 / R;
                let m = 1.0 - deep * (0.5 + 0.3 * (TAU * w * t + p).sin() + 0.2 * (TAU * w * 2.7 * t + p * 3.0).sin());
                let x = self.any() * 2.0 - 1.0;
                self.out[i][s] += (b.run(x) + c.run(x)) * g * m * q.sqrt();
            }
        }
    }

    /// Something that happens about so many times a second, by chance.
    fn often(&mut self, each: f32, mut f: impl FnMut(&mut Air, f32)) {
        let each = each * self.fast * self.much;
        let mut t = -self.any().max(1e-4).ln() / each * 0.5;
        while t < self.long() {
            f(self, t);
            t += -self.any().max(1e-4).ln() / each;
        }
    }

    /// The same, but steadily.
    fn every(&mut self, gap: f32, loose: f32, mut f: impl FnMut(&mut Air, f32, usize)) {
        let gap = gap / self.fast;
        let mut n = 0;
        while (n as f32) * gap < self.long() {
            let t = n as f32 * gap + self.any() * loose * gap;
            f(self, t, n);
            n += 1;
        }
    }

    fn ping(&mut self, at: f32, hz: f32, fade: f32, g: f32, side: f32) {
        self.put(at, fade * 6.0, side, g, |t| (TAU * hz * t).sin() * (-t / fade).exp());
    }

    /// A push of noise that dies away.
    fn puff(&mut self, at: f32, hz: f32, q: f32, fade: f32, g: f32, side: f32) {
        let mut b = Band::new(hz, q);
        let mut s = self.seed ^ 0x55aa_1234;
        self.any();
        self.put(at, fade * 7.0, side, g * q.sqrt() * 1.6, move |t| {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            b.run((s >> 8) as f32 / (1 << 23) as f32 - 1.0) * (-t / fade).exp()
        });
    }

    /// A deep blow that falls.
    fn thump(&mut self, at: f32, from: f32, to: f32, fade: f32, g: f32, side: f32) {
        let mut p = 0f32;
        self.put(at, fade * 6.0, side, g, move |t| {
            p += (to + (from - to) * (-t / (fade * 0.18)).exp()) / R;
            (TAU * p).sin() * (-t / fade).exp()
        });
    }

    /// A tone whose pitch and strength are functions of time. `rough`: 0 is round, 1 a saw.
    #[expect(clippy::too_many_arguments, reason = "every sound below is a list of these")]
    fn tone(&mut self, at: f32, long: f32, side: f32, g: f32, rough: f32, hz: impl Fn(f32) -> f32, loud: impl Fn(f32) -> f32) {
        let mut p = self.any();
        self.put(at, long, side, g, |t| {
            p = (p + hz(t) / R).fract();
            let round = (TAU * p).sin();
            let saw = (1..9).map(|k| (TAU * p * k as f32).sin() / k as f32).sum::<f32>() * 0.6;
            (round + (saw - round) * rough) * loud(t)
        });
    }

    /// Somebody says something that can't be understood. `open`: 0 mumbles, 1 shouts.
    fn person(&mut self, at: f32, long: f32, pitch: f32, open: f32, g: f32, side: f32) {
        const VOWELS: [[f32; 2]; 6] = [[730.0, 1090.0], [530.0, 1840.0], [270.0, 2290.0], [570.0, 840.0], [300.0, 870.0], [640.0, 1190.0]];
        let mut t0 = at;
        let throat = 0.85 + pitch / 900.0;
        while t0 < at + long {
            let l = self.of(0.09, 0.26) * (1.0 + open * 0.8);
            let v = VOWELS[(self.any() * 5.99) as usize];
            let (mut a, mut b, mut c) = (Band::new(v[0] * throat, 5.0), Band::new(v[1] * throat, 8.0), Band::new(2700.0 * throat, 8.0));
            let (from, to) = (pitch * self.of(0.88, 1.2), pitch * self.of(0.8, 1.15));
            let mut p = 0f32;
            self.put(t0, l, side, g, |t| {
                let k = t / l;
                p += (from + (to - from) * k) / R;
                let push = if p >= 1.0 { 1.0 } else { 0.0 };
                p = p.fract();
                let x = push * 9.0;
                (a.run(x) + b.run(x) * (0.4 + 0.5 * open) + c.run(x) * (0.15 + 0.5 * open)) * (PI * k).sin().powf(0.6)
            });
            if self.any() < 0.4 {
                let h = self.of(2500.0, 6500.0);
                self.puff(t0 + l * 0.9, h, 1.5, 0.02, g * 0.05, side);
            }
            t0 += l * self.of(0.85, if open > 0.7 { 1.1 } else { 1.9 });
        }
    }
}

type Make = fn(&mut Air);

/// A sound that has a name. The first word is how it is called.
pub struct Sound {
    pub words: &'static str,
    pub group: &'static str,
    make: Make,
}

const fn s(group: &'static str, words: &'static str, make: Make) -> Sound {
    Sound { words, group, make }
}

impl Sound {
    pub fn name(&self) -> &'static str {
        self.words.split('|').next().unwrap_or("")
    }
}

pub const GROUPS: [&str; 9] = ["STREET", "WEATHER", "NATURE", "CITY", "PEOPLE", "MACHINES", "RECORDS", "FILM", "DREAMS"];

pub static SOUNDS: &[Sound] = &[
    s("STREET", "hydraulics|lowrider|low rider|bouncing car|hopping car", |a| {
        a.every(1.5, 0.25, |a, t, n| {
            let (s, up) = (if n % 2 == 0 { -0.4 } else { 0.4 }, a.of(0.22, 0.4));
            // The pump, the jolt when it is up, and the springs when it lands.
            a.tone(t, up, s, 0.12, 0.9, move |t| 170.0 + 420.0 * t / up, move |t| (t / 0.02).min(1.0));
            a.puff(t + up, 3200.0, 0.8, 0.06, 0.25, s);
            a.thump(t + up + 0.22, 130.0, 46.0, 0.09, 0.8, s);
            a.puff(t + up + 0.22, 700.0, 1.2, 0.03, 0.3, s);
            a.tone(t + up + 0.26, 0.4, s, 0.05, 0.3, |t| 520.0 + 160.0 * (TAU * 5.0 * t).sin(), |t| (-t / 0.12).exp());
        });
    }),
    s("STREET", "tyre screech|tyres|tires|tire|screeching tyres|screeching tires|skid|burnout|drift", |a| {
        a.every(4.5, 0.3, |a, t, _| {
            let (l, s) = (a.of(1.1, 2.4), a.side() * 0.6);
            for (h, g) in [(880.0, 0.16), (1190.0, 0.11), (1730.0, 0.06)] {
                let w = a.of(6.0, 11.0);
                a.tone(
                    t,
                    l,
                    s,
                    g,
                    0.5,
                    move |t| h * (1.0 - 0.16 * t / l + 0.03 * (TAU * w * t).sin() + 0.02 * (TAU * 47.0 * t).sin()),
                    move |t| (t / 0.05).min(1.0) * (1.0 - t / l).max(0.0).sqrt(),
                );
            }
            a.puff(t, 1500.0, 1.0, l * 0.4, 0.16, s);
        });
    }),
    s("STREET", "car pulls up|pulling up|car stops|idling|parked car", |a| {
        a.every(9.0, 0.05, |a, t, _| {
            let hz = |t: f32| if t < 2.4 { 74.0 - 17.0 * t } else { 32.0 + 1.5 * (TAU * 1.3 * t).sin() };
            a.tone(t, 6.4, -0.2, 0.3, 1.0, hz, |t| (t / 1.8).min(1.0) * (0.75 + 0.25 * (TAU * 13.0 * t).sin()));
            a.puff(t + 0.4, 420.0, 0.6, 0.7, 0.2, -0.4);
            a.tone(t + 1.9, 0.6, 0.0, 0.05, 0.2, |t| 2300.0 - 260.0 * t, |t| (PI * t / 0.6).sin());
            // Somebody gets out.
            a.puff(t + 6.7, 2400.0, 1.0, 0.02, 0.25, 0.1);
            a.thump(t + 7.5, 150.0, 60.0, 0.06, 0.7, 0.1);
            a.puff(t + 7.5, 600.0, 0.8, 0.05, 0.4, 0.1);
        });
    }),
    s("STREET", "car bass|bass from a car|boom car|subwoofer|passing car|trunk", |a| {
        let (b, l) = (a.beat.max(0.3), a.long());
        // It comes, it is here, it goes.
        let near = move |t: f32| 0.25 + 0.75 * (PI * (t / l).clamp(0.0, 1.0)).sin().powi(2);
        a.every(b, 0.0, |a, t, n| {
            if matches!(n % 8, 0 | 3 | 4 | 6) {
                let (g, s) = (near(t), 1.4 * (t / l - 0.5));
                a.thump(t, 95.0, 41.0, 0.24, 0.9 * g, s);
                // The number plate rattles.
                (0..9).for_each(|k| a.puff(t + 0.02 + k as f32 * 0.024, 2100.0, 3.0, 0.005, 0.1 * g * (1.0 - k as f32 / 9.0), s));
            }
        });
        a.bed(210.0, 0.7, 0.03, 0.1, 0.5);
    }),
    s("STREET", "gun cocked|reload|pump action|cocking|loading a gun|locked and loaded", |a| {
        a.every(3.2, 0.2, |a, t, _| {
            for (d, h, g) in [(0.0, 1900.0, 0.5), (0.05, 3300.0, 0.3), (0.24, 1500.0, 0.6), (0.27, 2700.0, 0.4)] {
                a.puff(t + d, h, 2.2, 0.012, g, 0.05);
                a.ping(t + d, h * 1.31, 0.03, g * 0.22, 0.05);
            }
            a.puff(t + 0.12, 1100.0, 0.8, 0.04, 0.14, 0.05);
            a.thump(t + 0.24, 210.0, 110.0, 0.02, 0.4, 0.05);
        });
    }),
    s("STREET", "drive-by|drive by|machine gun|automatic|uzi", |a| {
        a.every(6.5, 0.15, |a, t, _| {
            let many = a.of(6.0, 13.0) as usize;
            a.tone(t, 5.0, 0.0, 0.16, 1.0, |t| 95.0 - 30.0 * (1.0 / (1.0 + (-3.0 * (t - 2.2)).exp())), |t| (PI * t / 5.0).sin().powi(2));
            for k in 0..many {
                let (d, s) = (t + 1.3 + k as f32 * 0.094, -0.7 + 1.4 * k as f32 / many as f32);
                a.puff(d, 1700.0, 0.5, 0.022, 0.9, s);
                a.thump(d, 190.0, 58.0, 0.045, 0.8, s);
                // The houses across the street.
                a.puff(d + 0.17, 700.0, 0.6, 0.09, 0.16, -s);
            }
            a.tone(t + 3.4, 1.4, 0.7, 0.07, 0.5, |t| 1050.0 - 120.0 * t, |t| (PI * t / 1.4).sin());
        });
    }),
    s("STREET", "police radio|walkie talkie|dispatch|scanner|cop radio", |a| {
        a.bed(2100.0, 1.4, 0.012, 0.6, 0.5);
        a.every(3.4, 0.2, |a, t, n| {
            let (l, p) = (a.of(1.2, 2.3), if n % 2 == 0 { 118.0 } else { 205.0 });
            a.puff(t, 2600.0, 1.2, 0.04, 0.4, 0.0);
            a.person(t + 0.1, l, p, 0.5, 0.42, 0.0);
            a.person(t + 0.1, l, p * 2.01, 0.9, 0.14, 0.0);
            a.puff(t + l + 0.2, 2400.0, 1.0, 0.07, 0.45, 0.0);
            a.tone(t + l + 0.36, 0.11, 0.0, 0.1, 0.1, |_| 1210.0, |_| 1.0);
        });
    }),
    s("STREET", "handcuffs|cuffs|arrested|busted", |a| {
        a.every(3.0, 0.15, |a, t, _| {
            for w in [0.0, 0.75] {
                // The teeth of the lock, quicker and quicker.
                for k in 0..11 {
                    let d = t + w + 0.33 * (1.0 - (1.0 - k as f32 / 11.0).powi(2));
                    a.puff(d, 4300.0, 3.0, 0.005, 0.3, 0.15);
                    a.ping(d, 3150.0 + 40.0 * k as f32, 0.014, 0.12, 0.15);
                }
                a.ping(t + w + 0.4, 2480.0, 0.09, 0.2, 0.1);
            }
            (0..4).for_each(|k| a.ping(t + 1.4 + k as f32 * 0.07, 3700.0 - 330.0 * k as f32, 0.07, 0.1, -0.1));
        });
    }),
    s("STREET", "cell door|prison door|jail door|cell|locked up", |a| {
        a.every(6.0, 0.1, |a, t, _| {
            // It rolls, it hits, and the whole corridor hears it.
            (0..26).for_each(|k| a.puff(t + k as f32 * 0.045, 900.0 + 25.0 * k as f32, 1.6, 0.014, 0.16, -0.4 + 0.03 * k as f32));
            let d = t + 1.24;
            a.thump(d, 160.0, 48.0, 0.16, 1.0, 0.2);
            a.puff(d, 1300.0, 0.6, 0.06, 0.8, 0.2);
            for (h, f) in [(213.0, 0.7), (347.0, 0.55), (561.0, 0.4), (911.0, 0.3)] {
                a.ping(d, h, f, 0.16, 0.1);
                a.ping(d + 0.21, h, f, 0.05, -0.6);
            }
            a.puff(d + 0.6, 2300.0, 2.0, 0.015, 0.5, 0.2);
        });
    }),
    s("STREET", "lighter|zippo|smoke|smoking|blunt", |a| {
        a.every(5.5, 0.1, |a, t, _| {
            a.ping(t, 4100.0, 0.03, 0.2, 0.1);
            a.puff(t, 3300.0, 2.5, 0.01, 0.4, 0.1);
            for k in 0..2 {
                (0..7).for_each(|i| a.puff(t + 0.42 + k as f32 * 0.3 + i as f32 * 0.011, 5200.0, 1.4, 0.006, 0.3, 0.1));
            }
            // It burns, and somebody breathes in and out.
            a.puff(t + 0.82, 480.0, 0.6, 0.3, 0.3, 0.1);
            a.puff(t + 1.4, 6100.0, 1.2, 0.22, 0.12, 0.0);
            a.puff(t + 3.1, 1200.0, 0.6, 0.35, 0.26, 0.0);
        });
    }),
    s("STREET", "bottle|bottle smash|bottles|bottle breaking", |a| {
        a.every(4.2, 0.3, |a, t, _| {
            let s = a.side() * 0.7;
            a.puff(t, 5200.0, 0.6, 0.05, 0.9, s);
            a.thump(t, 420.0, 180.0, 0.012, 0.4, s);
            for _ in 0..30 {
                let (d, h, f, g) = (a.any().powi(2) * 0.8, a.of(2200.0, 9000.0), a.of(0.02, 0.1), a.of(0.03, 0.16));
                let near = s + a.of(-0.2, 0.2);
                a.ping(t + d, h, f, g, near);
            }
        });
    }),
    s("STREET", "dice|craps|rolling dice|gambling|gamble", |a| {
        a.every(3.6, 0.1, |a, t, _| {
            // In the hand, thrown, and against the wall.
            (0..13).for_each(|k| {
                let (h, g) = (a.of(1900.0, 3000.0), a.of(0.1, 0.24));
                a.puff(t + k as f32 * 0.075, h, 4.0, 0.006, g, 0.0);
            });
            let mut d = 1.25;
            for k in 0..12 {
                let h = a.of(1300.0, 2300.0);
                a.puff(t + d, h, 3.5, 0.009, 0.62 * 0.86f32.powi(k), 0.06 * k as f32);
                d += 0.17 * 0.8f32.powi(k) + 0.02;
            }
        });
    }),
    s("STREET", "money counter|counting money|stacks|bills|banknotes", |a| {
        a.every(3.0, 0.02, |a, t, _| {
            (0..58).for_each(|k| {
                let h = a.of(3000.0, 3900.0);
                a.puff(t + k as f32 * 0.036, h, 1.2, 0.008, 0.34, 0.0);
            });
            a.tone(t, 2.15, 0.0, 0.05, 0.6, |t| 225.0 + 45.0 * (t * 4.0).min(1.0), |t| (t * 8.0).min(1.0));
            a.tone(t + 2.3, 0.12, 0.0, 0.12, 0.2, |_| 2050.0, |_| 1.0);
        });
    }),
    s("STREET", "spray can|spray|graffiti|spray paint", |a| {
        a.every(4.6, 0.1, |a, t, _| {
            // The ball inside, and then the paint.
            (0..9).for_each(|k| {
                let h = a.of(2300.0, 2700.0);
                a.ping(t + k as f32 * 0.115, h, 0.022, 0.26, if k % 2 == 0 { -0.15 } else { 0.15 });
            });
            for (d, f) in [(1.3, 0.2), (2.1, 0.12), (2.6, 0.32)] {
                a.puff(t + d, 6400.0, 0.7, f, 0.42, d * 0.2 - 0.4);
            }
        });
    }),
    s("STREET", "phone buzzing|phone|burner phone|vibrating phone|text message", |a| {
        a.every(2.6, 0.0, |a, t, _| {
            for d in [0.0, 0.62] {
                a.tone(t + d, 0.42, 0.1, 0.24, 1.0, |_| 158.0, |t| 0.7 + 0.3 * (TAU * 27.0 * t).sin());
                (0..12).for_each(|k| a.puff(t + d + k as f32 * 0.035, 1300.0, 2.0, 0.006, 0.13, 0.1));
            }
        });
    }),
    s("STREET", "basketball|basketball court|hoops|sneakers|court", |a| {
        a.every(0.62, 0.12, |a, t, n| {
            let s = 0.6 * (n as f32 * 0.35).sin();
            a.thump(t, 230.0, 92.0, 0.05, 0.75, s);
            a.ping(t, 480.0, 0.05, 0.12, s);
            if n % 3 == 2 {
                let (h, l) = (a.of(1900.0, 2700.0), a.of(0.07, 0.16));
                a.tone(t + 0.25, l, -s, 0.1, 0.5, move |t| h * (1.0 + 1.4 * t), move |t| (PI * t / l).sin());
            }
            if n % 9 == 8 {
                (0..8).for_each(|k| a.ping(t + 0.3 + k as f32 * 0.03, 3300.0 - 170.0 * k as f32, 0.05, 0.1, 0.5));
            }
        });
    }),
    s("STREET", "air horn|airhorn|reggae horn|sound system", |a| {
        let b = a.beat.max(0.3);
        a.every(b * 8.0, 0.0, |a, t, _| {
            for (d, l) in [(0.0, 0.13), (0.19, 0.13), (0.38, 0.13), (0.57, 0.95)] {
                for (h, g) in [(466.0, 0.2), (587.0, 0.16), (471.0, 0.14)] {
                    a.tone(
                        t + d,
                        l,
                        0.0,
                        g,
                        1.0,
                        move |t| h * (1.0 - 0.10 * (-t * 40.0).exp() - 0.12 * ((t - 0.7).max(0.0) * 4.0)),
                        move |t| (t / 0.008).min(1.0),
                    );
                }
            }
        });
    }),
    s("STREET", "record stab|stab|stabs|orchestra hit|orchestra stab", |a| {
        let b = a.beat.max(0.3);
        a.every(b * 4.0, 0.0, |a, t, n| {
            let up = [1.0, 1.0, 0.944, 1.189][n % 4];
            for (k, h) in [110.0, 220.0, 261.6, 329.6, 440.0, 523.3, 880.0].into_iter().enumerate() {
                a.tone(t, 0.7, 0.5 - k as f32 * 0.16, 0.11, 0.9, move |_| h * up, |t| (-t / 0.17).exp());
            }
            a.puff(t, 2600.0, 0.5, 0.05, 0.4, 0.0);
            a.thump(t, 140.0, 60.0, 0.08, 0.6, 0.0);
        });
    }),
    s("STREET", "hey|hey crowd|shouting hey|gang shout|crew shout|shout", |a| {
        let b = a.beat.max(0.3);
        for _ in 0..(18.0 * a.much) as usize {
            let (p, s, g) = (a.of(125.0, 260.0), a.side(), a.of(0.05, 0.11));
            let (late, l) = (a.of(0.0, 0.035), a.of(0.17, 0.27));
            let mouth = 0.9 + p / 1100.0;
            a.every(b * 2.0, 0.0, |a, t, _| {
                // From E to I, which is all there is to HEY.
                let (mut e, mut i, mut top) = (Band::new(560.0 * mouth, 4.0), Band::new(1900.0 * mouth, 6.0), Band::new(2700.0 * mouth, 7.0));
                let mut q = 0f32;
                a.puff(t + late, 1500.0, 0.7, 0.02, g * 0.5, s);
                a.put(t + b + late, l, s, g * 9.0, move |t| {
                    q += p * (1.12 - 0.3 * t / l) / R;
                    let push = if q >= 1.0 { 1.0 } else { 0.0 };
                    q = q.fract();
                    (e.run(push) + 0.8 * i.run(push) + 0.5 * top.run(push)) * (PI * t / l).sin().sqrt()
                });
            });
        }
    }),
    s("STREET", "tape stop|slow down|power down|power cut|stopping", |a| {
        let b = a.beat.max(0.3);
        a.every(b * 8.0, 0.0, |a, t, _| {
            let l = b * 3.5;
            for (k, h) in [55.0, 220.0, 261.6, 329.6].into_iter().enumerate() {
                a.tone(t, l, 0.3 - 0.2 * k as f32, 0.2, 0.7, move |t| h * (1.0 - t / l).max(0.02).powf(0.7), move |t| (1.0 - t / l).max(0.0).sqrt());
            }
            // The drums on it get slower too.
            let mut d = 0.0;
            for k in 0..7 {
                a.thump(t + d, 130.0 / (1.0 + 0.2 * k as f32), 48.0 / (1.0 + 0.2 * k as f32), 0.09 * (1.0 + 0.3 * k as f32), 0.7, 0.0);
                d += b * 0.25 * (1.0 + 0.28 * k as f32);
            }
        });
    }),
    s("WEATHER", "rain|rainy|raining|drizzle|shower", |a| {
        a.bed(5200.0, 0.5, 0.05, 0.12, 0.3);
        a.bed(1400.0, 0.6, 0.03, 0.2, 0.3);
        a.often(90.0, |a, t| {
            let (h, g, s) = (a.of(1800.0, 7000.0), a.of(0.01, 0.06), a.side());
            a.puff(t, h, 3.0, 0.004, g, s);
        });
    }),
    s("WEATHER", "tin roof|roof|tin|rain on metal|window", |a| {
        a.bed(3000.0, 0.5, 0.03, 0.12, 0.3);
        a.often(60.0, |a, t| {
            let (h, g, s) = (a.of(700.0, 2600.0), a.of(0.01, 0.09), a.side());
            a.ping(t, h, 0.012, g, s);
            a.puff(t, h * 2.0, 2.0, 0.004, g, s);
        });
    }),
    s("WEATHER", "thunder|storm|lightning|stormy", |a| {
        a.bed(90.0, 0.7, 0.05, 0.2, 0.8);
        a.every(7.0, 0.6, |a, t, _| {
            let s = a.side() * 0.6;
            a.puff(t, 2400.0, 0.5, 0.09, 0.5, s);
            for k in 0..9 {
                let (d, h, g) = (a.of(0.0, 0.5) * k as f32, a.of(45.0, 160.0), a.of(0.3, 1.0) / (1.0 + k as f32 * 0.3));
                a.puff(t + d * 0.7, h, 1.0, 0.5, g, s);
            }
        });
    }),
    s("WEATHER", "wind|windy|breeze|gale", |a| {
        a.bed(320.0, 1.2, 0.10, 0.11, 0.9);
        a.bed(620.0, 4.0, 0.05, 0.17, 1.0);
        a.bed(1300.0, 7.0, 0.02, 0.23, 1.0);
    }),
    s("WEATHER", "snow|blizzard|winter|cold|ice|frozen", |a| {
        a.bed(900.0, 2.5, 0.05, 0.13, 0.9);
        a.bed(7000.0, 0.7, 0.02, 0.09, 0.7);
        a.often(5.0, |a, t| {
            let (h, s) = (a.of(3000.0, 9000.0), a.side());
            a.ping(t, h, 0.09, 0.012, s);
        });
    }),
    s("WEATHER", "hail|hailstones", |a| {
        a.often(45.0, |a, t| {
            let (h, g, s) = (a.of(900.0, 4200.0), a.of(0.02, 0.2), a.side());
            a.puff(t, h, 2.0, 0.006, g, s);
        });
    }),
    s("NATURE", "sea|ocean|waves|beach|shore|surf", |a| {
        a.bed(220.0, 0.6, 0.05, 0.05, 0.5);
        a.every(6.5, 0.25, |a, t, _| {
            let s = a.side() * 0.5;
            for (h, g) in [(500.0, 0.3), (1800.0, 0.2), (5200.0, 0.1)] {
                let mut b = Band::new(h, 0.6);
                let mut k = a.seed | 1;
                a.any();
                a.put(t, 6.0, s, g, move |t| {
                    k ^= k << 13;
                    k ^= k >> 17;
                    k ^= k << 5;
                    let up = (t / 2.2).min(1.0).powi(2);
                    b.run((k >> 8) as f32 / (1 << 23) as f32 - 1.0) * up * (-(t - 2.2).max(0.0) / 1.2).exp()
                });
            }
        });
    }),
    s("NATURE", "river|stream|brook|water|waterfall", |a| {
        a.bed(900.0, 0.7, 0.05, 0.4, 0.3);
        a.often(40.0, |a, t| {
            let (h, g, s) = (a.of(350.0, 1700.0), a.of(0.01, 0.04), a.side());
            a.tone(t, 0.06, s, g, 0.0, move |t| h * (1.0 + 6.0 * t), |t| (PI * t / 0.06).sin());
        });
    }),
    s("NATURE", "fire|campfire|burning|flames|fireplace", |a| {
        a.bed(140.0, 0.8, 0.10, 0.6, 0.6);
        a.often(14.0, |a, t| {
            let (h, g, s) = (a.of(900.0, 5000.0), a.of(0.02, 0.3).powi(2) * 4.0, a.side());
            a.puff(t, h, 1.2, 0.004, g, s);
        });
    }),
    s("NATURE", "birds|bird|birdsong|morning|dawn|forest", |a| {
        a.bed(4000.0, 0.6, 0.006, 0.1, 0.5);
        a.often(1.3, |a, t| {
            let (h, s, many, g) = (a.of(2300.0, 5200.0), a.side(), (a.any() * 5.0) as usize + 1, a.of(0.03, 0.12));
            let (up, gap) = (a.of(-0.4, 0.5), a.of(0.08, 0.17));
            for k in 0..many {
                a.tone(
                    t + k as f32 * gap,
                    0.07,
                    s,
                    g,
                    0.0,
                    move |t| h * (1.0 + up * (t / 0.07) + 0.04 * (TAU * 45.0 * t).sin()),
                    |t| (PI * t / 0.07).sin(),
                );
            }
        });
    }),
    s("NATURE", "crickets|cricket|night|summer night|cicadas", |a| {
        for (h, s, r) in [(4100.0, -0.7, 0.62), (4550.0, 0.6, 0.71), (3800.0, 0.1, 0.9)] {
            a.every(r, 0.1, |a, t, _| {
                a.tone(t, 0.3, s, 0.035, 0.0, |_| h, |t| (0.5 + 0.5 * (TAU * 28.0 * t).sin()) * (PI * t / 0.3).sin());
            });
        }
    }),
    s("NATURE", "frogs|frog|swamp|pond", |a| {
        a.often(2.2, |a, t| {
            let (h, s, g) = (a.of(180.0, 420.0), a.side(), a.of(0.05, 0.16));
            a.tone(t, 0.22, s, g, 0.8, move |t| h * (1.0 + 0.6 * t), |t| (0.5 + 0.5 * (TAU * 38.0 * t).sin()) * (PI * t / 0.22).sin());
        });
    }),
    s("NATURE", "wolf|wolves|howl|howling", |a| {
        a.every(6.0, 0.6, |a, t, _| {
            let (h, s, l) = (a.of(300.0, 420.0), a.side(), a.of(2.5, 4.0));
            a.tone(
                t,
                l,
                s,
                0.14,
                0.25,
                move |t| h * (1.0 + 0.7 * (t / 0.5).min(1.0) - 0.35 * (t / l).powi(3) + 0.012 * (TAU * 5.0 * t).sin()),
                move |t| (PI * t / l).sin().sqrt(),
            );
        });
    }),
    s("NATURE", "bees|bee|flies|insects|swarm|mosquito", |a| {
        for k in 0..9 {
            let (h, s, w) = (a.of(170.0, 260.0) * if k % 3 == 0 { 2.0 } else { 1.0 }, a.side(), a.of(0.2, 1.1));
            let l = a.long();
            a.tone(
                0.0,
                l,
                s,
                0.03,
                1.0,
                move |t| h * (1.0 + 0.06 * (TAU * w * t).sin() + 0.02 * (TAU * w * 5.3 * t).sin()),
                move |t| 0.6 + 0.4 * (TAU * w * 0.7 * t).sin(),
            );
        }
    }),
    s("NATURE", "owl|owls", |a| {
        a.every(5.0, 0.5, |a, t, _| {
            let (h, s) = (a.of(330.0, 400.0), a.side());
            for (d, l) in [(0.0, 0.18), (0.35, 0.18), (0.6, 0.6)] {
                a.tone(t + d, l, s, 0.16, 0.05, move |t| h * (1.0 - 0.08 * t), move |t| (PI * t / l).sin());
            }
        });
    }),
    s("NATURE", "whale|whales|deep sea", |a| {
        a.bed(110.0, 0.7, 0.05, 0.05, 0.5);
        a.every(5.5, 0.6, |a, t, _| {
            let (h, s, up, l) = (a.of(140.0, 420.0), a.side(), a.of(-0.5, 0.9), a.of(2.0, 4.0));
            a.tone(t, l, s, 0.16, 0.15, move |t| h * (1.0 + up * (t / l).powi(2) + 0.02 * (TAU * 3.0 * t).sin()), move |t| (PI * t / l).sin());
        });
    }),
    s("NATURE", "drips|drip|cave|dripping|tap", |a| {
        a.bed(120.0, 0.7, 0.02, 0.05, 0.5);
        a.often(1.8, |a, t| {
            let (h, s, g) = (a.of(700.0, 1900.0), a.side(), a.of(0.08, 0.25));
            a.tone(t, 0.09, s, g, 0.0, move |t| h * (1.0 + 7.0 * t), |t| (-t / 0.022).exp());
        });
    }),
    s("NATURE", "dogs|dog|bark|barking", |a| {
        a.often(0.9, |a, t| {
            let (h, s, many) = (a.of(230.0, 420.0), a.side(), (a.any() * 3.0) as usize + 1);
            for k in 0..many {
                a.tone(t + k as f32 * 0.28, 0.14, s, 0.22, 1.0, move |t| h * (1.5 - 4.0 * t), |t| (PI * t / 0.14).sin());
                a.puff(t + k as f32 * 0.28, 1300.0, 1.0, 0.03, 0.12, s);
            }
        });
    }),
    s("CITY", "traffic|city|street|cars|road|highway", |a| {
        a.bed(130.0, 0.6, 0.12, 0.08, 0.5);
        a.bed(700.0, 0.5, 0.03, 0.1, 0.6);
        a.often(0.35, |a, t| {
            let l = a.of(2.5, 5.0);
            let dir = if a.any() < 0.5 { 1.0 } else { -1.0 };
            for (h, g) in [(260.0, 0.3), (1100.0, 0.12)] {
                let mut b = Band::new(h, 0.8);
                let mut k = a.seed | 1;
                a.any();
                let from = (t * R) as usize;
                for i in 0..(l * R) as usize {
                    k ^= k << 13;
                    k ^= k >> 17;
                    k ^= k << 5;
                    let p = i as f32 / R / l;
                    let v = b.run((k >> 8) as f32 / (1 << 23) as f32 - 1.0) * g * (PI * p).sin().powi(4);
                    let s = dir * (2.0 * p - 1.0);
                    if let Some(o) = a.out.get_mut(from + i) {
                        *o = [o[0] + v * (1.0 - s), o[1] + v * (1.0 + s)];
                    }
                }
            }
        });
    }),
    s("CITY", "siren|sirens|police|cops|ambulance", |a| {
        let (l, s) = (a.long(), a.side() * 0.5);
        let f = a.fast;
        a.tone(
            0.0,
            l,
            s,
            0.16,
            0.5,
            move |t| 640.0 * 2f32.powf(1.1 * (0.5 - 0.5 * (TAU * 0.24 * f * t).cos())),
            move |t| 0.5 + 0.5 * (PI * t / l).sin(),
        );
    }),
    s("CITY", "horns|horn|honk|honking|beep", |a| {
        a.often(0.6, |a, t| {
            let (h, s, l, g) = (a.of(300.0, 460.0), a.side(), a.of(0.15, 0.9), a.of(0.05, 0.16));
            a.tone(t, l, s, g, 0.9, move |_| h, |t| (t / 0.02).min(1.0));
            a.tone(t, l, s, g, 0.9, move |_| h * 1.26, |t| (t / 0.02).min(1.0));
        });
    }),
    s("CITY", "helicopter|chopper", |a| {
        a.every(0.085, 0.04, |a, t, n| {
            let s = (n as f32 * 0.03).sin() * 0.7;
            a.puff(t, 170.0, 0.8, 0.018, 0.34, s);
            a.thump(t, 90.0, 55.0, 0.03, 0.22, s);
        });
        a.bed(1500.0, 1.0, 0.02, 0.4, 0.4);
    }),
    s("CITY", "train|subway|metro|railway|underground", |a| {
        a.bed(180.0, 0.6, 0.12, 0.3, 0.3);
        a.bed(2600.0, 3.0, 0.02, 0.5, 0.9);
        a.every(0.95, 0.02, |a, t, _| {
            for d in [0.0, 0.13] {
                a.puff(t + d, 420.0, 1.4, 0.03, 0.4, -0.2);
                a.thump(t + d, 120.0, 70.0, 0.05, 0.3, 0.2);
            }
        });
    }),
    s("CITY", "footsteps|steps|walking|footstep|running", |a| {
        a.every(0.55, 0.05, |a, t, n| {
            let s = if n % 2 == 0 { -0.2 } else { 0.2 };
            a.thump(t, 160.0, 70.0, 0.025, 0.3, s);
            a.puff(t, 1900.0, 0.8, 0.012, 0.2, s);
            a.puff(t + 0.09, 2600.0, 0.8, 0.009, 0.1, s);
        });
    }),
    s("CITY", "drill|construction|jackhammer|building site", |a| {
        a.every(4.0, 0.4, |a, t, _| {
            let (s, n) = (a.side(), (a.of(1.0, 2.6) * 22.0) as usize);
            for k in 0..n {
                a.puff(t + k as f32 / 22.0, 1200.0, 0.7, 0.012, 0.3, s);
                a.thump(t + k as f32 / 22.0, 150.0, 80.0, 0.02, 0.25, s);
            }
        });
        a.often(0.7, |a, t| {
            let s = a.side();
            a.ping(t, 1740.0, 0.12, 0.12, s);
            a.ping(t, 2930.0, 0.08, 0.08, s);
        });
    }),
    s("CITY", "plane|airplane|jet|aeroplane|airport", |a| {
        let l = a.long();
        a.bed(300.0, 0.5, 0.16, 0.03, 0.8);
        a.bed(1200.0, 0.6, 0.06, 0.04, 0.8);
        a.tone(0.0, l, 0.0, 0.03, 0.2, move |t| 900.0 - 300.0 * t / l, move |t| (PI * t / l).sin());
    }),
    s("PEOPLE", "crowd|people|bar|pub|party|chatter|restaurant|audience", |a| {
        a.bed(500.0, 0.6, 0.02, 0.2, 0.4);
        let many = (22.0 * a.much) as usize;
        for _ in 0..many {
            let (p, s, g) = (a.of(95.0, 240.0), a.side(), a.of(0.02, 0.075));
            let mut t = a.of(-1.0, 1.5);
            while t < a.long() {
                let l = a.of(0.7, 2.8);
                a.person(t, l, p, 0.25, g, s);
                t += l + a.of(0.3, 2.0);
            }
        }
    }),
    s("PEOPLE", "cheering|cheer|crowd going mad|crowd going wild|going wild|goal|fans", |a| {
        a.bed(1100.0, 0.7, 0.10, 0.15, 0.5);
        a.bed(2600.0, 0.8, 0.06, 0.2, 0.5);
        for _ in 0..(34.0 * a.much) as usize {
            let (p, s, g) = (a.of(220.0, 520.0), a.side(), a.of(0.02, 0.06));
            let mut t = a.of(-0.5, 1.5);
            while t < a.long() {
                let l = a.of(0.6, 1.8);
                a.person(t, l, p, 1.0, g, s);
                t += l + a.of(0.1, 1.0);
            }
        }
        a.often(1.0, |a, t| {
            let (h, s) = (a.of(1700.0, 2600.0), a.side());
            a.tone(t, 0.5, s, 0.04, 0.0, move |t| h * (1.0 + 0.5 * (PI * t / 0.5).sin()), |t| (PI * t / 0.5).sin());
        });
    }),
    s("PEOPLE", "applause|clapping|claps|ovation", |a| {
        a.often(260.0, |a, t| {
            let (h, g, s) = (a.of(900.0, 2600.0), a.of(0.02, 0.1), a.side());
            a.puff(t, h, 1.3, 0.007, g, s);
        });
    }),
    s("PEOPLE", "laughter|laugh|laughing|haha", |a| {
        a.often(1.4, |a, t| {
            let (p, s, n, g) = (a.of(150.0, 380.0), a.side(), a.of(4.0, 9.0) as usize, a.of(0.04, 0.12));
            for k in 0..n {
                a.person(t + k as f32 * 0.17, 0.07, p * (1.15 - 0.04 * k as f32), 0.8, g, s);
                a.puff(t + k as f32 * 0.17 + 0.08, 1500.0, 0.8, 0.02, g * 0.35, s);
            }
        });
    }),
    s("PEOPLE", "screams|scream|screaming|panic|horror", |a| {
        a.often(0.7, |a, t| {
            let (h, s, l) = (a.of(650.0, 1200.0), a.side(), a.of(0.7, 1.9));
            a.tone(
                t,
                l,
                s,
                0.13,
                0.7,
                move |t| h * (1.0 + 0.25 * (PI * t / l).sin() + 0.03 * (TAU * 31.0 * t).sin()),
                move |t| (PI * t / l).sin().sqrt(),
            );
            a.puff(t, 2800.0, 1.0, l * 0.3, 0.1, s);
        });
    }),
    s("PEOPLE", "heartbeat|heart|pulse|nervous|scared", |a| {
        let b = a.beat.max(0.4);
        a.every(b * 2.0, 0.0, |a, t, _| {
            a.thump(t, 85.0, 44.0, 0.08, 0.7, 0.0);
            a.thump(t + 0.24, 75.0, 40.0, 0.07, 0.45, 0.0);
        });
    }),
    s("PEOPLE", "breathing|breath|breathe|sleep|sleeping", |a| {
        a.every(3.6, 0.05, |a, t, _| {
            for (d, l, h, g) in [(0.0, 1.3, 1900.0, 0.2), (1.6, 1.5, 1000.0, 0.24)] {
                let mut b = Band::new(h, 0.8);
                let mut k = a.seed | 1;
                a.any();
                a.put(t + d, l, 0.0, g, move |t| {
                    k ^= k << 13;
                    k ^= k >> 17;
                    k ^= k << 5;
                    b.run((k >> 8) as f32 / (1 << 23) as f32 - 1.0) * (PI * t / l).sin().powi(2)
                });
            }
        });
    }),
    s("PEOPLE", "children|kids|playground|school|playing", |a| {
        for _ in 0..(12.0 * a.much) as usize {
            let (p, s, g) = (a.of(300.0, 460.0), a.side(), a.of(0.02, 0.07));
            let mut t = a.of(-1.0, 2.0);
            while t < a.long() {
                let (l, o) = (a.of(0.4, 1.4), a.of(0.4, 1.0));
                a.person(t, l, p, o, g, s);
                t += l + a.of(0.5, 2.5);
            }
        }
    }),
    s("PEOPLE", "chant|chanting|protest|army|marching|march", |a| {
        let b = a.beat;
        for _ in 0..(16.0 * a.much) as usize {
            let (p, s, late) = (a.of(95.0, 170.0), a.side(), a.of(0.0, 0.05));
            a.every(b * 2.0, 0.0, |a, t, _| {
                a.person(t + late, b * 0.5, p, 0.8, 0.06, s);
                a.person(t + late + b, b * 0.7, p * 0.9, 0.8, 0.06, s);
            });
        }
        a.every(b, 0.0, |a, t, _| {
            a.thump(t, 130.0, 60.0, 0.05, 0.4, 0.0);
            a.puff(t, 900.0, 0.7, 0.03, 0.2, 0.0);
        });
    }),
    s("PEOPLE", "whispers|whisper|whispering|secrets|voices", |a| {
        for _ in 0..(7.0 * a.much) as usize {
            let s = a.side();
            a.often(4.5, |a, t| {
                let (h, f, g) = (a.of(1400.0, 5200.0), a.of(0.02, 0.07), a.of(0.03, 0.12));
                a.puff(t, h, 2.0, f, g, s);
            });
        }
    }),
    s("MACHINES", "engine|motor|motorbike|motorcycle|truck", |a| {
        let (l, f) = (a.long(), a.fast);
        a.tone(
            0.0,
            l,
            0.0,
            0.26,
            1.0,
            move |t| 42.0 * f * (1.0 + 0.25 * (TAU * 0.13 * t).sin() + 0.02 * (TAU * 7.0 * t).sin()),
            move |t| 0.75 + 0.25 * (TAU * 11.0 * f * t).sin(),
        );
        a.bed(240.0, 1.0, 0.07, 1.5, 0.4);
    }),
    s("MACHINES", "factory|industrial|industry|machine|machines", |a| {
        let b = a.beat;
        a.bed(100.0, 0.8, 0.09, 0.3, 0.3);
        a.every(b, 0.0, |a, t, n| {
            a.thump(t, 140.0, 48.0, 0.12, 0.45, -0.3);
            a.ping(t, 620.0, 0.12, 0.07, -0.3);
            if n % 2 == 1 {
                a.puff(t + b * 0.5, 4200.0, 0.6, 0.12, 0.16, 0.6);
            }
            if n % 4 == 3 {
                a.ping(t + b * 0.25, 1370.0, 0.3, 0.09, 0.4);
                a.ping(t + b * 0.25, 2210.0, 0.2, 0.06, 0.4);
            }
        });
    }),
    s("MACHINES", "clock|ticking|tick|time|watch", |a| {
        a.every(0.5, 0.0, |a, t, n| {
            let h = if n % 2 == 0 { 2900.0 } else { 2300.0 };
            a.puff(t, h, 6.0, 0.006, 0.4, 0.0);
            a.ping(t, h * 0.5, 0.012, 0.1, 0.0);
        });
    }),
    s("MACHINES", "alarm|alert|warning|danger|emergency", |a| {
        a.every(0.7, 0.0, |a, t, _| {
            a.tone(t, 0.3, 0.0, 0.2, 0.9, |_| 880.0, |t| (t / 0.01).min(1.0));
            a.tone(t + 0.35, 0.3, 0.0, 0.2, 0.9, |_| 660.0, |t| (t / 0.01).min(1.0));
        });
    }),
    s("MACHINES", "typing|keyboard|typewriter|office|hacker", |a| {
        a.often(7.0, |a, t| {
            let (h, g, s) = (a.of(1500.0, 3800.0), a.of(0.06, 0.24), a.of(-0.3, 0.3));
            a.puff(t, h, 2.0, 0.006, g, s);
            a.puff(t + 0.05, h * 0.8, 2.0, 0.004, g * 0.4, s);
        });
    }),
    s("MACHINES", "computer|server|servers|electricity|electric|hum|power", |a| {
        let l = a.long();
        for (h, g) in [(50.0, 0.1), (100.0, 0.09), (150.0, 0.03), (300.0, 0.02), (4100.0, 0.003)] {
            a.tone(0.0, l, 0.0, g, 0.0, move |_| h, |_| 1.0);
        }
        a.bed(900.0, 0.5, 0.02, 0.1, 0.1);
        a.often(3.0, |a, t| {
            let (h, s) = (a.of(900.0, 3000.0), a.side());
            a.tone(t, 0.05, s, 0.02, 0.6, move |_| h, |_| 1.0);
        });
    }),
    s("MACHINES", "modem|dial-up|internet|fax|data", |a| {
        a.every(0.25, 0.0, |a, t, n| {
            let h = [1200.0, 2100.0, 1650.0, 980.0][n % 4];
            a.tone(t, 0.22, -0.2, 0.09, 0.3, move |t| if ((t * 90.0) as usize).is_multiple_of(2) { h } else { h * 1.18 }, |_| 1.0);
            if n % 5 > 2 {
                a.puff(t, 2200.0, 0.5, 0.09, 0.2, 0.2);
            }
        });
    }),
    s("MACHINES", "money|cash|coins|coin|rich|cash register", |a| {
        a.often(2.4, |a, t| {
            let s = a.side();
            for k in 0..4 {
                let (h, d) = (a.of(2600.0, 6800.0), a.of(0.0, 0.12) * k as f32);
                a.ping(t + d, h, 0.09, 0.1, s);
            }
        });
        a.every(4.0, 0.2, |a, t, _| {
            a.puff(t, 1500.0, 1.0, 0.03, 0.4, 0.0);
            a.ping(t + 0.12, 2093.0, 0.5, 0.18, 0.0);
            a.ping(t + 0.12, 4186.0, 0.3, 0.1, 0.0);
        });
    }),
    s("MACHINES", "gunshot|gun|shot|shots|shooting|gunfire", |a| {
        a.every(2.4, 0.5, |a, t, _| {
            let s = a.side() * 0.5;
            a.puff(t, 1400.0, 0.4, 0.045, 1.1, s);
            a.thump(t, 190.0, 45.0, 0.09, 0.9, s);
            a.puff(t + 0.06, 500.0, 0.5, 0.35, 0.22, -s);
        });
    }),
    s("MACHINES", "camera|cameras|paparazzi|flash|famous", |a| {
        a.often(3.0, |a, t| {
            let s = a.side();
            a.puff(t, 3600.0, 1.5, 0.007, 0.3, s);
            a.puff(t + 0.07, 2400.0, 1.5, 0.009, 0.24, s);
            a.tone(t + 0.1, 0.5, s, 0.008, 0.0, |t| 6000.0 + 6000.0 * t, |t| (PI * t / 0.5).sin());
        });
    }),
    s("MACHINES", "glass|smash|breaking|shatter|broken", |a| {
        a.every(3.0, 0.5, |a, t, _| {
            let s = a.side() * 0.5;
            a.puff(t, 4200.0, 0.5, 0.05, 0.8, s);
            for _ in 0..40 {
                let (d, h, g) = (a.any().powi(2) * 0.9, a.of(2200.0, 9000.0), a.of(0.02, 0.12));
                a.ping(t + d, h, 0.04, g, s);
            }
        });
    }),
    s("MACHINES", "door|slam|knock|knocking|locked", |a| {
        a.every(3.4, 0.3, |a, t, _| {
            for k in 0..3 {
                a.thump(t + k as f32 * 0.24, 170.0, 95.0, 0.04, 0.5, 0.0);
                a.puff(t + k as f32 * 0.24, 800.0, 1.0, 0.02, 0.3, 0.0);
            }
            a.thump(t + 1.8, 120.0, 45.0, 0.16, 0.9, 0.0);
            a.puff(t + 1.8, 600.0, 0.6, 0.08, 0.7, 0.0);
        });
    }),
    s("MACHINES", "chains|chain|prison|jail|metal", |a| {
        a.often(7.0, |a, t| {
            let (h, s, g) = (a.of(1200.0, 5200.0), a.side(), a.of(0.03, 0.14));
            a.ping(t, h, 0.05, g, s);
            a.ping(t, h * 1.52, 0.04, g * 0.7, s);
        });
        a.every(5.0, 0.3, |a, t, _| {
            for (h, g) in [(210.0, 0.3), (517.0, 0.2), (1130.0, 0.14)] {
                a.ping(t, h, 0.6, g, 0.2);
            }
        });
    }),
    s("MACHINES", "explosion|bomb|explode|war|blast", |a| {
        a.every(5.0, 0.4, |a, t, _| {
            let s = a.side() * 0.4;
            a.puff(t, 700.0, 0.4, 0.3, 1.0, s);
            a.puff(t, 120.0, 0.6, 0.9, 1.0, s);
            a.thump(t, 110.0, 28.0, 0.6, 1.0, 0.0);
            for _ in 0..30 {
                let (d, h) = (a.of(0.3, 2.2), a.of(500.0, 3000.0));
                a.puff(t + d, h, 1.5, 0.02, 0.06, s);
            }
        });
    }),
    s("RECORDS", "vinyl|record|crackle|old record|dusty", |a| {
        a.bed(4000.0, 0.4, 0.008, 0.5, 0.2);
        a.bed(60.0, 1.0, 0.02, 0.55, 0.5);
        a.often(16.0, |a, t| {
            let (h, g, s) = (a.of(1500.0, 6000.0), a.of(0.1, 0.5).powi(3), a.of(-0.5, 0.5));
            a.puff(t, h, 0.8, 0.0014, g * 2.0, s);
        });
    }),
    s("RECORDS", "tape|hiss|cassette|vhs", |a| {
        a.bed(6500.0, 0.4, 0.035, 0.3, 0.2);
        let l = a.long();
        a.tone(0.0, l, 0.0, 0.012, 0.0, |_| 50.0, |_| 1.0);
    }),
    s("RECORDS", "static|radio|untuned|lost signal|signal", |a| {
        a.bed(2500.0, 0.4, 0.09, 1.7, 0.8);
        let l = a.long();
        a.tone(
            0.0,
            l,
            0.1,
            0.03,
            0.1,
            |t| 1400.0 + 900.0 * (TAU * 0.21 * t).sin() + 300.0 * (TAU * 1.3 * t).sin(),
            |t| (0.5 + 0.5 * (TAU * 0.4 * t).sin()).powi(3),
        );
        a.often(0.6, |a, t| {
            let (p, l) = (a.of(110.0, 220.0), a.of(0.4, 1.2));
            a.person(t, l, p, 0.6, 0.04, 0.0);
        });
    }),
    s("RECORDS", "scratch|scratching|turntable|dj", |a| {
        let b = a.beat;
        a.every(b * 2.0, 0.0, |a, t, n| {
            let h = [900.0, 1300.0, 700.0][n % 3];
            for (k, l) in [(0.0, 0.5), (0.5, 0.25), (0.75, 0.25), (1.0, 0.5)] {
                let l = l * b;
                a.tone(t + k * b, l, 0.0, 0.2, 0.9, move |t| h * (0.15 + (PI * t / l).sin()), move |t| (PI * t / l).sin());
                a.puff(t + k * b, h * 2.0, 1.5, l * 0.3, 0.2, 0.0);
            }
        });
    }),
    s("RECORDS", "rewind|spin back|pull up", |a| {
        a.every(3.0, 0.0, |a, t, _| {
            a.tone(t, 1.1, 0.0, 0.2, 0.9, |t| 250.0 + 3200.0 * (t / 1.1).powi(2) + 140.0 * (TAU * 17.0 * t).sin(), |t| (PI * t / 1.1).sin());
            a.puff(t, 3000.0, 0.8, 0.4, 0.3, 0.0);
        });
    }),
    s("FILM", "riser|build up|tension|building up|suspense", |a| {
        let l = a.long();
        for k in 0..5 {
            let d = 1.0 + 0.006 * k as f32;
            let s = a.side();
            a.tone(0.0, l, s, 0.05, 1.0, move |t| 90.0 * d * 2f32.powf(3.2 * (t / l).powf(1.5)), move |t| (t / l).powi(2));
        }
        let mut b = Band::new(900.0, 1.0);
        let mut n = a.seed | 1;
        a.put(0.0, l, 0.0, 0.5, move |t| {
            if ((t * R) as usize).is_multiple_of(256) {
                let z = b.z;
                b = Band::new(300.0 * 2f32.powf(4.6 * t / l), 1.6);
                b.z = z;
            }
            n ^= n << 13;
            n ^= n >> 17;
            n ^= n << 5;
            b.run((n >> 8) as f32 / (1 << 23) as f32 - 1.0) * (t / l).powi(3)
        });
    }),
    s("FILM", "drop|sub drop|bass drop|falling|fall", |a| {
        let l = a.long().min(5.0);
        a.tone(0.0, l, 0.0, 0.7, 0.05, |t| 28.0 + 130.0 * (-t / 0.7).exp(), move |t| (-t / (l * 0.4)).exp());
        a.puff(0.0, 1500.0, 0.5, 0.1, 0.5, 0.0);
    }),
    s("FILM", "impact|hit|boom|big hit|epic", |a| {
        a.every(4.0, 0.0, |a, t, _| {
            a.thump(t, 160.0, 34.0, 0.7, 1.0, 0.0);
            a.puff(t, 900.0, 0.4, 0.14, 0.8, -0.2);
            a.puff(t, 3400.0, 0.5, 0.5, 0.18, 0.3);
            for h in [61.0, 97.0, 146.0] {
                a.ping(t, h, 1.2, 0.2, 0.0);
            }
        });
    }),
    s("FILM", "braam|trailer|inception|brass", |a| {
        a.every(4.0, 0.0, |a, t, _| {
            for (h, s) in [(55.0, 0.0), (55.4, -0.7), (82.5, 0.6), (110.3, -0.3), (165.0, 0.3)] {
                a.tone(t, 3.0, s, 0.17, 1.0, move |_| h, |t| (t / 0.05).min(1.0) * (-t / 1.3).exp());
            }
        });
    }),
    s("FILM", "whoosh|swoosh|pass|fly by|sweep", |a| {
        a.every(1.9, 0.2, |a, t, n| {
            let dir = if n % 2 == 0 { 1.0 } else { -1.0 };
            let mut k = a.seed | 1;
            a.any();
            let mut b = Band::new(400.0, 1.2);
            let from = (t * R) as usize;
            for i in 0..(1.1 * R) as usize {
                let p = i as f32 / R / 1.1;
                if i % 128 == 0 {
                    let z = b.z;
                    b = Band::new(300.0 + 2600.0 * (PI * p).sin().powi(3), 1.2);
                    b.z = z;
                }
                k ^= k << 13;
                k ^= k >> 17;
                k ^= k << 5;
                let v = b.run((k >> 8) as f32 / (1 << 23) as f32 - 1.0) * 0.8 * (PI * p).sin().powi(4);
                let s = dir * (2.0 * p - 1.0);
                if let Some(o) = a.out.get_mut(from + i) {
                    *o = [o[0] + v * (1.0 - s), o[1] + v * (1.0 + s)];
                }
            }
        });
    }),
    s("FILM", "swell|reverse|backwards|suck", |a| {
        a.every(4.0, 0.0, |a, t, _| {
            for h in [220.0, 277.0, 330.0, 441.0, 880.0] {
                let s = a.side();
                a.tone(t, 3.6, s, 0.09, 0.4, move |_| h, |t| ((t - 3.6) / 0.8).exp());
            }
            let mut n = a.seed | 1;
            a.any();
            let mut b = Band::new(4500.0, 0.5);
            a.put(t, 3.6, 0.0, 0.5, move |t| {
                n ^= n << 13;
                n ^= n >> 17;
                n ^= n << 5;
                b.run((n >> 8) as f32 / (1 << 23) as f32 - 1.0) * ((t - 3.6) / 0.5).exp()
            });
        });
    }),
    s("FILM", "drone|dark|darkness|evil|sinister|night city", |a| {
        let l = a.long();
        for (h, s) in [(41.2, 0.0), (41.5, -0.6), (61.9, 0.5), (82.3, -0.3), (87.6, 0.4)] {
            let w = a.of(0.03, 0.12);
            a.tone(0.0, l, s, 0.12, 0.8, move |_| h, move |t| 0.6 + 0.4 * (TAU * w * t + h).sin());
        }
        a.bed(260.0, 2.0, 0.03, 0.07, 1.0);
    }),
    s("FILM", "bells|bell|church|funeral|tower", |a| {
        a.every(3.5, 0.0, |a, t, _| {
            for (k, g, f) in
                [(0.5, 0.2, 3.0), (1.0, 0.25, 2.2), (1.19, 0.15, 1.6), (1.5, 0.12, 1.3), (2.0, 0.16, 1.1), (2.74, 0.08, 0.7), (3.76, 0.05, 0.4)]
            {
                a.ping(t, 220.0 * k, f * 0.6, g, 0.0);
            }
        });
    }),
    s("FILM", "gong|temple|ritual|ancient", |a| {
        a.every(7.0, 0.0, |a, t, _| {
            for k in 0..22 {
                let (h, g, s, f) = (68.0 * (1.0 + k as f32 * 0.47), 0.16 / (1.0 + k as f32 * 0.22), a.side() * 0.6, 2.4 / (1.0 + k as f32 * 0.12));
                a.tone(
                    t,
                    f * 3.0,
                    s,
                    g,
                    0.0,
                    move |t| h * (1.0 + 0.004 * (TAU * 3.1 * t).sin()),
                    move |t| (t / (0.02 + k as f32 * 0.012)).min(1.0) * (-t / f).exp(),
                );
            }
        });
    }),
    s("FILM", "western|desert|duel|heat", |a| {
        a.bed(700.0, 5.0, 0.05, 0.1, 1.0);
        a.every(4.0, 0.0, |a, t, n| {
            let h = [440.0, 330.0, 392.0][n % 3];
            a.tone(t, 1.7, 0.2, 0.16, 0.0, move |t| h * (1.0 + 0.012 * (TAU * 5.5 * t).sin()), |t| (PI * t / 1.7).sin());
        });
        a.every(1.0, 0.1, |a, t, _| {
            for h in [3100.0, 4700.0] {
                a.ping(t, h, 0.05, 0.04, -0.4);
            }
        });
    }),
    s("DREAMS", "stars|shimmer|sparkle|magic|glitter|fairy", |a| {
        const N: [f32; 6] = [1318.5, 1568.0, 1760.0, 2093.0, 2637.0, 3136.0];
        a.often(7.0, |a, t| {
            let (h, s, g) = (N[(a.any() * 5.99) as usize], a.side(), a.of(0.02, 0.07));
            a.ping(t, h, 0.5, g, s);
            a.ping(t, h * 2.01, 0.25, g * 0.4, s);
        });
    }),
    s("DREAMS", "chimes|wind chimes|garden|zen|peace|peaceful|calm", |a| {
        const N: [f32; 5] = [523.3, 659.3, 784.0, 880.0, 1046.5];
        a.often(1.5, |a, t| {
            let (h, s, g) = (N[(a.any() * 4.99) as usize], a.side(), a.of(0.04, 0.12));
            for (k, f) in [(1.0, 1.4), (2.76, 0.7), (5.4, 0.3)] {
                a.ping(t, h * k, f, g / k, s);
            }
        });
    }),
    s("DREAMS", "heaven|angels|light|hope|holy|sky", |a| {
        let l = a.long();
        for h in [261.6, 329.6, 392.0, 493.9, 587.3, 784.0] {
            for d in [0.997, 1.003] {
                let (s, w) = (a.side(), a.of(0.05, 0.2));
                a.tone(0.0, l, s, 0.035, 0.25, move |t| h * d * (1.0 + 0.003 * (TAU * 4.6 * t).sin()), move |t| 0.6 + 0.4 * (TAU * w * t).sin());
            }
        }
    }),
    s("DREAMS", "music box|childhood|toy|lullaby|memory|memories", |a| {
        const N: [f32; 8] = [1046.5, 1318.5, 1568.0, 1318.5, 1760.0, 1568.0, 1318.5, 1174.7];
        a.every(0.42, 0.04, |a, t, n| {
            let h = N[n % 8];
            a.ping(t, h, 0.5, 0.15, 0.1);
            a.ping(t, h * 3.01, 0.1, 0.05, 0.1);
            a.puff(t, 5000.0, 2.0, 0.003, 0.05, 0.1);
        });
    }),
    s("DREAMS", "monster|growl|beast|dragon|creature", |a| {
        a.every(3.4, 0.4, |a, t, _| {
            let (l, s) = (a.of(1.4, 2.8), a.side() * 0.4);
            for d in [1.0, 1.31, 0.52] {
                let h = 62.0 * d;
                a.tone(
                    t,
                    l,
                    s,
                    0.22,
                    1.0,
                    move |t| h * (1.0 + 0.3 * (PI * t / l).sin() + 0.12 * (TAU * 23.0 * t).sin()),
                    move |t| (PI * t / l).sin() * (0.6 + 0.4 * (TAU * 27.0 * t).sin()),
                );
            }
            a.puff(t + 0.2, 500.0, 0.7, l * 0.3, 0.4, s);
        });
    }),
    s("DREAMS", "ghost|ghosts|haunted|spirits|spooky", |a| {
        a.bed(500.0, 6.0, 0.05, 0.12, 1.0);
        a.every(3.8, 0.5, |a, t, _| {
            let (h, s, l) = (a.of(380.0, 900.0), a.side(), a.of(2.2, 3.6));
            a.tone(
                t,
                l,
                s,
                0.09,
                0.05,
                move |t| h * (1.0 + 0.3 * (PI * t / l).sin() + 0.02 * (TAU * 6.0 * t).sin()),
                move |t| (PI * t / l).sin().powi(2),
            );
        });
    }),
    s("DREAMS", "hell|demons|inferno|devil", |a| {
        a.bed(80.0, 0.8, 0.16, 0.3, 0.6);
        a.bed(320.0, 1.0, 0.06, 0.6, 0.7);
        for _ in 0..8 {
            let (p, s) = (a.of(48.0, 85.0), a.side());
            let mut t = a.of(0.0, 2.0);
            while t < a.long() {
                let l = a.of(0.8, 2.2);
                a.person(t, l, p, 0.9, 0.08, s);
                t += l + a.of(0.2, 1.6);
            }
        }
    }),
    s("DREAMS", "spaceship|space|ship|cosmos|galaxy|universe", |a| {
        let l = a.long();
        for (h, w) in [(55.0, 0.07), (110.6, 0.11), (165.3, 0.05), (331.0, 0.13)] {
            let s = a.side();
            a.tone(0.0, l, s, 0.09, 0.3, move |t| h * (1.0 + 0.006 * (TAU * w * 3.0 * t).sin()), move |t| 0.6 + 0.4 * (TAU * w * t).sin());
        }
        a.bed(500.0, 0.8, 0.03, 0.05, 0.4);
        a.often(0.8, |a, t| {
            let (h, s) = (a.of(900.0, 2400.0), a.side());
            a.ping(t, h, 0.2, 0.05, s);
        });
    }),
    s("DREAMS", "laser|lasers|pew|star wars|blaster", |a| {
        a.often(2.6, |a, t| {
            let (h, s) = (a.of(2200.0, 5200.0), a.side());
            a.tone(t, 0.3, s, 0.16, 0.6, move |t| 130.0 + h * (-t / 0.05).exp(), |t| (-t / 0.1).exp());
        });
    }),
    s("DREAMS", "ufo|alien|aliens|flying saucer|martians", |a| {
        let l = a.long();
        a.tone(
            0.0,
            l,
            0.0,
            0.12,
            0.1,
            |t| 700.0 + 260.0 * (TAU * 5.4 * t).sin() + 200.0 * (TAU * 0.2 * t).sin(),
            |t| 0.7 + 0.3 * (TAU * 0.5 * t).sin(),
        );
        a.tone(0.0, l, 0.5, 0.06, 0.2, |t| 1050.0 + 330.0 * (TAU * 7.1 * t).sin(), |t| 0.5 + 0.5 * (TAU * 0.33 * t).sin());
    }),
    s("DREAMS", "robots|robot|bleeps|droid|artificial", |a| {
        a.often(6.0, |a, t| {
            let (h, s, l, up) = (a.of(300.0, 2600.0), a.side(), a.of(0.04, 0.16), a.of(-0.6, 1.2));
            a.tone(t, l, s, 0.1, 0.4, move |t| h * (1.0 + up * t / l), |_| 1.0);
        });
    }),
    s("DREAMS", "glitch|error|broken computer|virus|hacked", |a| {
        a.often(3.0, |a, t| {
            let (h, s, n, gap) = (a.of(120.0, 3600.0), a.side(), a.of(3.0, 14.0) as usize, a.of(0.012, 0.06));
            for k in 0..n {
                if a.any() < 0.3 {
                    a.puff(t + k as f32 * gap, h * 2.0, 1.0, gap * 0.2, 0.3, s);
                } else {
                    a.tone(t + k as f32 * gap, gap * 0.6, s, 0.14, 1.0, move |_| h, |_| 1.0);
                }
            }
        });
    }),
    s("DREAMS", "portal|vortex|black hole|time travel|teleport", |a| {
        let l = a.long();
        for k in 0..6 {
            let p = k as f32 / 6.0;
            a.tone(
                0.0,
                l,
                (p * TAU).sin(),
                0.08,
                0.5,
                move |t| 60.0 * 2f32.powf(((t * 0.22 + p).fract()) * 5.0),
                move |t| (PI * (t * 0.22 + p).fract()).sin().powi(2),
            );
        }
        a.bed(1200.0, 2.0, 0.05, 0.6, 0.9);
    }),
    s("DREAMS", "sonar|submarine|deep", |a| {
        a.bed(90.0, 0.8, 0.06, 0.07, 0.4);
        a.every(3.2, 0.0, |a, t, _| {
            a.ping(t, 1180.0, 0.5, 0.2, 0.0);
            a.ping(t + 0.6, 1180.0, 0.4, 0.05, 0.5);
        });
    }),
    s("DREAMS", "underwater|drowning|under water|bubbles|sinking", |a| {
        a.bed(170.0, 0.7, 0.12, 0.2, 0.6);
        a.often(9.0, |a, t| {
            let (h, s, g) = (a.of(180.0, 800.0), a.side(), a.of(0.03, 0.12));
            a.tone(t, 0.12, s, g, 0.0, move |t| h * (1.0 + 5.0 * t), |t| (PI * t / 0.12).sin());
        });
    }),
    s("DREAMS", "arcade|video game|game|8 bit|nintendo", |a| {
        const N: [f32; 6] = [523.3, 659.3, 784.0, 1046.5, 392.0, 880.0];
        a.often(3.0, |a, t| {
            let (s, i) = (a.side(), (a.any() * 5.99) as usize);
            for k in 0..4 {
                let h = N[(i + k) % 6];
                a.tone(t + k as f32 * 0.06, 0.055, s, 0.08, 1.0, move |_| h, |_| 1.0);
            }
        });
    }),
    s("DREAMS", "madness|insane|crazy|chaos|nightmare|anger|angry|rage", |a| {
        let l = a.long();
        for k in 0..12 {
            let (h, s, w) = (110.0 * 1.0595f32.powi(k * 5 % 23), a.side(), a.of(0.3, 2.5));
            a.tone(
                0.0,
                l,
                s,
                0.04,
                0.8,
                move |t| h * (1.0 + 0.06 * (TAU * w * t).sin()),
                move |t| (0.5 + 0.5 * (TAU * w * 0.6 * t + h).sin()).powi(2),
            );
        }
        a.often(4.0, |a, t| {
            let (h, s) = (a.of(300.0, 5000.0), a.side());
            a.puff(t, h, 3.0, 0.08, 0.2, s);
        });
    }),
    s("DREAMS", "sad|sadness|lonely|alone|loss|grief|tears|empty", |a| {
        let l = a.long();
        a.bed(300.0, 3.0, 0.03, 0.06, 1.0);
        for (k, h) in [220.0, 261.6, 329.6, 196.0].into_iter().enumerate() {
            let s = a.side() * 0.6;
            a.tone(
                0.0,
                l,
                s,
                0.06,
                0.2,
                move |t| h * (1.0 + 0.003 * (TAU * 4.0 * t).sin()),
                move |t| (0.5 + 0.5 * (TAU * 0.06 * t + k as f32 * 1.6).sin()).powi(2),
            );
        }
    }),
];

/// What came of a thought.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heard {
    /// The sounds that were found in it, as they are called.
    pub known: Vec<String>,
    /// Words that were given a sound of their own.
    pub new: Vec<String>,
}

const SMALL: [&str; 44] = [
    "a", "an", "the", "of", "on", "in", "at", "to", "and", "with", "some", "my", "is", "are", "it", "like", "as", "from", "by", "very", "really",
    "that", "this", "over", "under", "for", "i", "me", "we", "you", "somebody", "someone", "going", "sound", "sounds", "noise", "noises", "coming",
    "through", "into", "then", "there", "all", "lots",
];

/// How it is: words that change a sound.
#[derive(Clone, Copy, Debug)]
struct How {
    far: f32,
    fast: f32,
    much: f32,
    level: f32,
    /// 1 comes nearer, -1 goes away.
    grow: f32,
    back: bool,
    effects: &'static str,
}

fn how(words: &[&str], h: &mut How) -> Vec<usize> {
    let mut used = vec![];
    for (i, w) in words.iter().enumerate() {
        match *w {
            "far" | "distant" | "away" | "faraway" | "outside" => h.far = 1.0,
            "close" | "near" | "inside" => h.far = -0.3,
            "slow" | "slowly" | "lazy" => h.fast = 0.55,
            "fast" | "quick" | "quickly" | "frantic" => h.fast = 1.8,
            "loud" | "mad" | "deafening" => h.level = 5.0,
            "quiet" | "soft" | "softly" | "gentle" | "faint" => h.level = -8.0,
            "huge" | "big" | "massive" | "giant" | "enormous" | "heavy" | "thousands" => (h.much, h.level) = (1.8, h.level.max(3.0)),
            "small" | "tiny" | "little" | "light" | "few" => (h.much, h.level) = (0.45, h.level.min(-4.0)),
            "rising" | "growing" | "building" | "approaching" | "nearer" => h.grow = 1.0,
            "fading" | "leaving" | "dying" => h.grow = -1.0,
            "echo" | "echoing" | "echoes" => h.effects = "ECHO 4, HALL 2",
            "hall" | "cathedral" => h.effects = "HALL 5",
            "old" | "telephone" => h.effects = "TAPE 3, RADIO 4",
            "distorted" | "dirty" | "filthy" => h.effects = "DIRT 4",
            "wobbly" | "drunk" | "dizzy" | "high" => h.effects = "TAPE 5, FLANGER 3",
            "reversed" => h.back = true,
            _ => continue,
        }
        used.push(i);
    }
    used
}

/// A sound for a thought. The same words give the same sound; another `turn` gives another one of it.
pub fn think(thought: &str, seconds: f32, beat: f32, turn: u32) -> (Clip, Heard) {
    let n = (seconds.clamp(0.5, 600.0) * R) as usize;
    let mut all = vec![[0f32; 2]; n];
    let mut heard = Heard::default();
    let small = thought.to_lowercase();
    let mut parts: Vec<(Vec<Make>, How, u32)> = vec![];
    for part in small.replace(" and ", ",").replace(" with ", ",").split([',', '.', ';', '+', '\n']) {
        let clean: String = part.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '\'' { c } else { ' ' }).collect();
        let words: Vec<&str> = clean.split_whitespace().collect();
        if words.is_empty() {
            continue;
        }
        let mut h = How { far: 0.0, fast: 1.0, much: 1.0, level: 0.0, grow: 0.0, back: false, effects: "" };
        let mut used: Vec<bool> = vec![false; words.len()];
        let mut makes: Vec<Make> = vec![];
        // The longest names first: "tin roof" before "tin".
        for long in (1..=4usize).rev() {
            for i in 0..(words.len() + 1).saturating_sub(long) {
                if used[i..i + long].contains(&true) {
                    continue;
                }
                let name = words[i..i + long].join(" ");
                let one = name.strip_suffix('s').unwrap_or(&name);
                if let Some(s) = SOUNDS.iter().find(|s| s.words.split('|').any(|w| w == name || w == one)) {
                    used[i..i + long].fill(true);
                    if !heard.known.iter().any(|k| k == s.name()) {
                        heard.known.push(s.name().into());
                        makes.push(s.make);
                    }
                }
            }
        }
        for i in how(&words, &mut h) {
            used[i] = true;
        }
        let mut seed = turn.wrapping_mul(7919);
        for w in &words {
            seed = w.bytes().fold(seed ^ 0x811c_9dc5, |a, b| (a ^ u32::from(b)).wrapping_mul(0x0100_0193));
        }
        for (w, _) in words.iter().zip(&used).filter(|x| !*x.1 && !SMALL.contains(x.0) && x.0.len() > 2) {
            heard.new.push((*w).into());
            if makes.is_empty() || heard.known.is_empty() {
                makes.push(strange);
            }
        }
        if !makes.is_empty() {
            parts.push((makes, h, seed | 1));
        }
    }
    for (makes, h, seed) in parts {
        let mut a = Air { out: vec![[0.0; 2]; n], seed, fast: h.fast, much: h.much, beat };
        for m in makes {
            m(&mut a);
        }
        let mut f = a.out;
        // Every sound as loud as any other, before its words change that.
        let strong = fx::strong(&f).max(1e-6);
        let g = 0.09 / strong * 10f32.powf((h.level - 9.0 * h.far.max(0.0)) / 20.0);
        f.iter_mut().for_each(|x| *x = x.map(|v| v * g));
        if h.back {
            f.reverse();
        }
        if h.far > 0.0 {
            fx::stage(&mut f, &[8.5], 4800, true, fx::wet_at);
        }
        if !h.effects.is_empty() {
            fx::run(&mut f, &fx::read(h.effects).unwrap_or_default(), beat * 0.75);
        }
        if h.grow != 0.0 {
            for (i, x) in f.iter_mut().enumerate() {
                let p = i as f32 / n as f32;
                let g = if h.grow > 0.0 { p } else { 1.0 - p };
                *x = x.map(|v| v * g * g * 1.6);
            }
        }
        all.iter_mut().zip(&f).for_each(|(o, x)| *o = [o[0] + x[0], o[1] + x[1]]);
    }
    let edge = (RATE as usize / 50).min(n / 4).max(1);
    for i in 0..edge {
        let g = i as f32 / edge as f32;
        all[i] = all[i].map(|v| v * g);
        all[n - 1 - i] = all[n - 1 - i].map(|v| v * g);
    }
    for f in &mut all {
        *f = f.map(|v| if v.abs() < 0.6 { v } else { v.signum() * (0.6 + 0.36 * ((v.abs() - 0.6) / 0.36).tanh()) });
    }
    (Clip { frames: all }, heard)
}

/// What a word sounds like that has no sound: always the same for the same word.
fn strange(a: &mut Air) {
    let (l, root) = (a.long(), 55.0 * 2f32.powf((a.any() * 24.0).floor() / 12.0));
    let steps = [0.0, 3.0, 5.0, 7.0, 10.0, 12.0, 15.0, 19.0];
    for _ in 0..4 {
        let (h, s, w, r) = (root * 2f32.powf(steps[(a.any() * 7.99) as usize] / 12.0), a.side(), a.of(0.04, 0.5), a.any());
        a.tone(0.0, l, s, 0.06, r, move |t| h * (1.0 + 0.004 * (TAU * w * 4.0 * t).sin()), move |t| (0.5 + 0.5 * (TAU * w * t + h).sin()).powi(2));
    }
    let (h, q, w) = (a.of(300.0, 5000.0), a.of(0.7, 8.0), a.of(0.05, 1.5));
    a.bed(h, q, 0.04, w, 0.9);
    let (each, high, fade, bent) = (a.of(0.5, 9.0), a.of(300.0, 3000.0), a.of(0.02, 0.6), a.of(-0.7, 1.5));
    a.often(each, |a, t| {
        let (h, s) = (high * a.of(0.6, 1.6), a.side());
        a.tone(t, fade * 4.0, s, 0.05, 0.2, move |t| (h * (1.0 + bent * t)).max(40.0), move |t| (-t / fade).exp());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_has_one_sound_and_every_sound_is_heard() {
        let mut all: Vec<&str> = SOUNDS.iter().flat_map(|s| s.words.split('|')).collect();
        let n = all.len();
        all.sort_unstable();
        let twice: Vec<_> = all.windows(2).filter(|w| w[0] == w[1]).collect();
        assert!(twice.is_empty(), "{twice:?}");
        assert!(n > 300);
        assert!(SOUNDS.iter().all(|s| GROUPS.contains(&s.group)));
        std::thread::scope(|t| {
            for part in SOUNDS.chunks(21) {
                t.spawn(move || {
                    for s in part {
                        let (c, h) = think(s.name(), 3.0, 0.5, 0);
                        assert_eq!(h.known, [s.name()]);
                        assert!(h.new.is_empty(), "{h:?}");
                        let strong = fx::strong(&c.frames);
                        assert!((0.02..0.4).contains(&strong), "{} is {strong}", s.name());
                        assert!(c.frames.iter().flatten().all(|v| v.abs() < 1.0));
                    }
                });
            }
        });
    }

    #[test]
    fn a_thought_is_taken_apart() {
        let (c, h) = think("Rain on a tin roof, far-off sirens and a HUGE crowd going mad with purple", 2.0, 0.5, 0);
        assert_eq!(h.known, ["tin roof", "rain", "siren", "cheering"]);
        assert_eq!(h.new, ["far-off", "purple"]);
        assert_eq!(c.frames.len(), RATE as usize * 2);
        // The same thought is the same sound, and another turn is another.
        let t = |w: &str, n| think(w, 1.0, 0.5, n).0;
        assert_eq!(t("bananas", 0), t("bananas", 0));
        assert_ne!(t("bananas", 0), t("bananas", 1));
        assert_ne!(t("bananas", 0), t("democracy", 0));
        let loud = |c: &Clip| fx::strong(&c.frames);
        assert!(loud(&t("wind far away", 0)) < loud(&t("wind", 0)) * 0.8);
        assert_eq!(loud(&t("the of and", 0)), 0.0);
        think("", 1.0, 0.5, 0);
    }
}
