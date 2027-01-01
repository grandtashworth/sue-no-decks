//! Are both speakers as loud as each other? The computer can have one of them turned down, and then half of
//! every song is missing, whatever the desk plays. The desk looks while something plays, and one key evens it.

use std::process::Command;

/// What the louder side is turned down to when they are evened: nobody is to be startled.
const MOST: u32 = 65;

/// How loud the computer has each side, in percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Speakers {
    pub left: u32,
    pub right: u32,
}

impl Speakers {
    /// One side is missing, or it is turned up so far past full that loud parts get cut off.
    pub fn wrong(self) -> bool {
        self.uneven() || self.left.max(self.right) > 110
    }

    pub fn uneven(self) -> bool {
        self.left.abs_diff(self.right) > 12
    }

    pub fn even(self) -> u32 {
        self.left.max(self.right).min(MOST)
    }
}

/// The one the sound goes to.
fn name() -> String {
    std::env::var("PULSE_SINK").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "@DEFAULT_SINK@".into())
}

fn ask(args: &[&str]) -> Option<String> {
    let o = Command::new("pactl").args(args).env("LC_ALL", "C").output().ok().filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&o.stdout).into_owned())
}

/// "Volume: front-left: 7935 /  12% / -55.02 dB,   front-right: 65536 / 100% / 0.00 dB"
fn told(text: &str) -> Option<Speakers> {
    let of = |side: &str| text.split_once(side)?.1.split('/').nth(1)?.trim().strip_suffix('%')?.parse().ok();
    Some(Speakers { left: of("front-left:")?, right: of("front-right:")? })
}

pub fn look() -> Option<Speakers> {
    told(&ask(&["get-sink-volume", &name()])?)
}

pub fn set(to: u32) -> bool {
    ask(&["set-sink-volume", &name(), &format!("{to}%")]).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_computers_answer_is_understood() {
        let s = told("Volume: front-left: 7935 /  12% / -55.02 dB,   front-right: 65536 / 100% / 0.00 dB\n        balance 0.88").unwrap();
        assert_eq!(s, Speakers { left: 12, right: 100 });
        assert!(s.wrong() && s.even() == 65);
        assert!(!Speakers { left: 40, right: 45 }.wrong());
        assert!(Speakers { left: 150, right: 150 }.wrong());
        assert_eq!(Speakers { left: 10, right: 30 }.even(), 30);
        // one loudspeaker, or none
        assert_eq!(told("Volume: mono: 65536 / 100% / 0.00 dB"), None);
        assert_eq!(told(""), None);
    }
}
