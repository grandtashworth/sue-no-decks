//! The C library that came with Windows (msvcrt), as far as plugins use it. Its arithmetic hands
//! numbers over inside the calculator, which no ordinary function can take, so there are a few bytes
//! of machine code around each.

use crate::pe::{text, u32_at};

type One = extern "C" fn(f64) -> f64;
type Two = extern "C" fn(f64, f64) -> f64;

fn one(name: &str) -> Option<One> {
    macro_rules! f {
        ($e:expr) => {{
            extern "C" fn g(x: f64) -> f64 {
                let f: fn(f64) -> f64 = $e;
                f(x)
            }
            Some(g as One)
        }};
    }
    match name {
        "sin" => f!(f64::sin),
        "cos" => f!(f64::cos),
        "tan" => f!(f64::tan),
        "asin" => f!(f64::asin),
        "acos" => f!(f64::acos),
        "atan" => f!(f64::atan),
        "sinh" => f!(f64::sinh),
        "cosh" => f!(f64::cosh),
        "tanh" => f!(f64::tanh),
        "exp" => f!(f64::exp),
        "log" => f!(f64::ln),
        "log10" => f!(f64::log10),
        "sqrt" => f!(f64::sqrt),
        "floor" => f!(f64::floor),
        "ceil" => f!(f64::ceil),
        "fabs" => f!(f64::abs),
        _ => None,
    }
}

fn two(name: &str) -> Option<Two> {
    extern "C" fn pow(x: f64, y: f64) -> f64 {
        x.powf(y)
    }
    extern "C" fn fmod(x: f64, y: f64) -> f64 {
        x % y
    }
    extern "C" fn atan2(x: f64, y: f64) -> f64 {
        x.atan2(y)
    }
    match name {
        "pow" => Some(pow),
        "fmod" => Some(fmod),
        "atan2" => Some(atan2),
        _ => None,
    }
}

/// The machine code of a function that calculates.
pub fn code(name: &str) -> Option<Vec<u8>> {
    if name == "_ftol" {
        // The number on top becomes a whole one, in two halves.
        return Some(vec![0x83, 0xec, 0x08, 0xdd, 0x0c, 0x24, 0x58, 0x5a, 0xc3]);
    }
    let inside = name.strip_prefix("_CI");
    let short = inside.unwrap_or(name);
    let (f, both) = one(short).map(|f| (f as *const () as u32, false)).or_else(|| two(short).map(|f| (f as *const () as u32, true)))?;
    let mut c = vec![0x55, 0x89, 0xe5, 0x83, 0xe4, 0xf0, 0x83, 0xec, 0x10];
    match (inside.is_some(), both) {
        (true, false) => c.extend([0xdd, 0x1c, 0x24]),
        (true, true) => c.extend([0xdd, 0x5c, 0x24, 0x08, 0xdd, 0x1c, 0x24]),
        (false, false) => c.extend([0xdd, 0x45, 0x08, 0xdd, 0x1c, 0x24]),
        (false, true) => c.extend([0xdd, 0x45, 0x08, 0xdd, 0x1c, 0x24, 0xdd, 0x45, 0x10, 0xdd, 0x5c, 0x24, 0x08]),
    }
    c.push(0xb8);
    c.extend(f.to_le_bytes());
    c.extend([0xff, 0xd0, 0xc9, 0xc3]);
    Some(c)
}

/// What sprintf writes. `args` is where the first value lies.
pub fn format(how: &str, mut args: u32) -> String {
    let mut out = String::new();
    let mut c = how.chars().peekable();
    let mut next = |n: u32| {
        args += n;
        args - n
    };
    while let Some(ch) = c.next() {
        if ch != '%' {
            out.push(ch);
            continue;
        }
        let mut spec = String::new();
        while let Some(x) = c.next_if(|x| "0123456789.-+ #lh".contains(*x)) {
            spec.push(x);
        }
        let (wide, digits) = spec.split_once('.').map_or((spec.as_str(), None), |(a, b)| (a, b.trim_matches(['l', 'h']).parse::<usize>().ok()));
        let real = |a: u32| f64::from_bits(u64::from(u32_at(a)) | u64::from(u32_at(a + 4)) << 32);
        let mut t = match c.next() {
            Some('d' | 'i') => (u32_at(next(4)) as i32).to_string(),
            Some('u') => u32_at(next(4)).to_string(),
            Some('x') => format!("{:x}", u32_at(next(4))),
            Some('X') => format!("{:X}", u32_at(next(4))),
            Some('c') => char::from(u32_at(next(4)) as u8).to_string(),
            Some('s') => text(u32_at(next(4))).chars().take(digits.unwrap_or(usize::MAX)).collect(),
            Some('f' | 'F') => format!("{:.*}", digits.unwrap_or(6).min(30), real(next(8))),
            Some('g' | 'G' | 'e' | 'E') => real(next(8)).to_string(),
            Some(x) => x.to_string(),
            None => String::new(),
        };
        if wide.contains('+') && !t.starts_with('-') {
            t.insert(0, '+');
        }
        let room = wide.trim_start_matches(['-', '+', ' ', '#']).trim_end_matches(['l', 'h']);
        let n = room.parse::<usize>().unwrap_or(0).min(200);
        let missing = n.saturating_sub(t.len());
        match (wide.contains('-'), room.starts_with('0')) {
            (true, _) => t.extend(std::iter::repeat_n(' ', missing)),
            (_, true) => t.insert_str(usize::from(t.starts_with(['-', '+'])), &"0".repeat(missing)),
            _ => t.insert_str(0, &" ".repeat(missing)),
        }
        out += &t;
    }
    out
}
