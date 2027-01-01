//! Both speakers play. A sound with one side only is put on both, and one without any width gets it: what
//! is left of it in a room, a little different on each side, and nothing of it in the middle. Played on one
//! speaker it is exactly what it was.

use crate::audio::{Frame, RATE};
use crate::fx;

/// What a sound is like from left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sides {
    /// Next to nothing on one side.
    One,
    /// The same on both.
    Mono,
    Stereo,
}

pub fn sides(x: &[Frame]) -> Sides {
    let sum = |c: usize| x.iter().map(|f| f64::from(f[c]).powi(2)).sum::<f64>();
    let (l, r) = (sum(0), sum(1));
    if l.max(r) <= 0.0 {
        Sides::Mono
    } else if l.min(r) < l.max(r) * 1e-4 {
        Sides::One
    } else if fx::width(x) < -32.0 {
        Sides::Mono
    } else {
        Sides::Stereo
    }
}

/// A sound that is on one side only comes out of both speakers. Any other is left alone.
pub fn both(x: &mut [Frame]) -> bool {
    if sides(x) != Sides::One {
        return false;
    }
    let left = x.iter().map(|f| f64::from(f[0]).powi(2) - f64::from(f[1]).powi(2)).sum::<f64>() > 0.0;
    x.iter_mut().for_each(|f| *f = [f[usize::from(!left)]; 2]);
    true
}

/// How far the sides should be below the middle, in dB: as on most records.
const WANT: f32 = -9.0;

/// A wide version. One that has sides already gets a little more of its own.
pub fn widen(x: &mut [Frame]) {
    both(x);
    if sides(x) == Sides::Stereo {
        let more = (WANT + 3.0 - fx::width(x)).clamp(0.0, 6.0);
        fx::sides(x, 10f32.powf(more / 20.0));
        return fit(x);
    }
    let rate = RATE as f32;
    // Without the low end, which stays in the middle, where it is strongest.
    let (low, mut a, mut b) = (1.0 - (-std::f32::consts::TAU * 250.0 / rate).exp(), 0f32, 0f32);
    let dry: Vec<f32> = x
        .iter()
        .map(|f| {
            let m = (f[0] + f[1]) * 0.5;
            a += low * (m - a);
            let h = m - a;
            b += low * (h - b);
            h - b
        })
        .collect();
    // Two dozen soft copies within a thirtieth of a second, some of them upside down: too close together
    // to be heard as an echo, and too uneven to ring.
    let mut n = 0x2545_f491_u32;
    let mut dice = || {
        n ^= n << 13;
        n ^= n >> 17;
        n ^= n << 5;
        n as f32 / u32::MAX as f32
    };
    let taps: Vec<(usize, f32)> = (0..24)
        .map(|i| {
            let t = 0.002 + 0.030 * (i as f32 + dice()) / 24.0;
            ((t * rate) as usize, (-t / 0.014).exp() * if dice() < 0.5 { -1.0 } else { 1.0 })
        })
        .collect();
    let side: Vec<f32> = (0..dry.len()).map(|i| taps.iter().filter(|t| t.0 <= i).map(|t| dry[i - t.0] * t.1).sum()).collect();
    let power = |v: &mut dyn Iterator<Item = f32>| v.map(|s| f64::from(s * s)).sum::<f64>();
    let (m, s) = (power(&mut x.iter().map(|f| (f[0] + f[1]) * 0.5)), power(&mut side.iter().copied()));
    if s <= 0.0 {
        return;
    }
    let g = ((m / s).sqrt() as f32 * 10f32.powf(WANT / 20.0)).min(1.0);
    x.iter_mut().zip(&side).for_each(|(f, s)| *f = [f[0] + s * g, f[1] - s * g]);
    fit(x);
}

/// Never over the top: all of it a little softer instead.
fn fit(x: &mut [Frame]) {
    let top = x.iter().flatten().fold(0f32, |a, s| a.max(s.abs()));
    if top > 0.98 {
        x.iter_mut().flatten().for_each(|s| *s *= 0.98 / top);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tune(l: f32, r: f32) -> Vec<Frame> {
        (0..RATE as usize * 4)
            .map(|i| {
                let t = i as f32 / RATE as f32;
                let v: f32 = [80.0, 330.0, 771.0, 1903.0, 5200.0].iter().map(|h| (std::f32::consts::TAU * h * t).sin() * 0.09).sum();
                let v = v * (-4.0 * (t * 2.0).fract()).exp();
                [v * l, v * r]
            })
            .collect()
    }

    #[test]
    fn one_side_comes_out_of_both() {
        for (l, r) in [(1.0, 0.0), (0.0, 1.0), (1.0, 0.003)] {
            let mut x = tune(l, r);
            assert_eq!(sides(&x), Sides::One);
            assert!(both(&mut x));
            assert_eq!(x, tune(1.0, 1.0));
        }
        // somebody put it more to one side, and meant it
        let mut x = tune(1.0, 0.2);
        assert!(!both(&mut x));
        assert_eq!(x, tune(1.0, 0.2));
    }

    #[test]
    fn mono_gets_two_sides_and_is_the_same_on_one_speaker() {
        let was = tune(1.0, 1.0);
        let mut x = was.clone();
        widen(&mut x);
        assert_eq!(sides(&x), Sides::Stereo);
        assert!((-12.0..-7.0).contains(&fx::width(&x)), "{}", fx::width(&x));
        let power = |c: usize| x.iter().map(|f| f[c] * f[c]).sum::<f32>();
        let lean = 10.0 * (power(0) / power(1)).log10();
        assert!(lean.abs() < 1.5, "it leans by {lean} dB");
        for (a, b) in x.iter().zip(&was) {
            assert!(((a[0] + a[1]) * 0.5 - b[0]).abs() < 1e-5);
        }
    }

    #[test]
    fn stereo_gets_no_louder_than_it_may() {
        let mut x: Vec<Frame> = tune(2.5, 2.5).iter().zip(tune(1.0, 1.0).iter().skip(900)).map(|(a, b)| [a[0] + b[0], a[1] - b[0]]).collect();
        widen(&mut x);
        assert!(x.iter().flatten().all(|s| s.abs() <= 0.981));
        widen(&mut Vec::new());
    }
}
