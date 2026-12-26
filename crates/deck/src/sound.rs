//! Hearing and recording. Nothing is open unless it is in use.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use decks_core::{
    Fault,
    audio::{Clip, Frame, RATE},
};
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

pub struct Player {
    pub deck: usize,
    pub end: usize,
    pos: Arc<AtomicUsize>,
    lost: Arc<AtomicBool>,
    _stream: cpal::Stream,
}

impl Player {
    pub fn start(deck: usize, clip: &Arc<Clip>, from: usize, end: usize) -> Result<Player, Fault> {
        let device = cpal::default_host().default_output_device().ok_or_else(|| Fault::deck("No speakers or headphones found"))?;
        let bad = |e: &dyn std::fmt::Display| Fault::deck(format!("Can't play: {e}"));
        let config = device.default_output_config().map_err(|e| bad(&e))?;
        let (rate, ch) = (config.sample_rate().0, usize::from(config.channels()));
        // At the desk's own rate nothing is copied, so playing starts at once from anywhere.
        let (part, first, last) = if rate == RATE {
            (clip.clone(), from, end.min(clip.frames.len()))
        } else {
            let frames = decks_core::audio::resample(&clip.slice(from..end).frames, f64::from(RATE) / f64::from(rate));
            let n = frames.len();
            (Arc::new(Clip { frames }), 0, n)
        };
        let (pos, lost) = (Arc::new(AtomicUsize::new(from)), Arc::new(AtomicBool::new(false)));
        let (p, l) = (pos.clone(), lost.clone());
        let mut i = 0usize;
        let wanted = cpal::StreamConfig { channels: ch as u16, sample_rate: cpal::SampleRate(rate), buffer_size: cpal::BufferSize::Default };
        let stream = device.build_output_stream(
            &wanted,
            move |out: &mut [f32], _| {
                for o in out.chunks_mut(ch) {
                    let f = part.frames[..last].get(first + i).copied().unwrap_or_default();
                    o.fill(0.0);
                    if ch == 1 {
                        o[0] = (f[0] + f[1]) / 2.0
                    } else {
                        o[..2].copy_from_slice(&f)
                    }
                    i += 1;
                }
                p.store(from + (i as u64 * u64::from(RATE) / u64::from(rate)) as usize, Relaxed);
            },
            move |_| l.store(true, Relaxed),
            None,
        );
        let stream = stream.map_err(|e| bad(&e))?;
        stream.play().map_err(|e| bad(&e))?;
        Ok(Player { deck, end, pos, lost, _stream: stream })
    }

    pub fn at(&self) -> usize {
        self.pos.load(Relaxed).min(self.end)
    }
    pub fn done(&self) -> bool {
        self.at() >= self.end || self.lost.load(Relaxed)
    }
}

/// A microphone or line in, as the sound server names it.
#[derive(Clone, Debug, PartialEq)]
pub struct Mic {
    pub id: String,
    pub name: String,
    pub channels: usize,
    /// The device's own names for its channels. Without them the server matches by guesswork,
    /// and whatever it can't match is silence.
    map: String,
}

/// Every real input. The sound server is asked first, because it can share a device that is in use.
pub fn mics() -> Vec<Mic> {
    let ask = |args: &[&str]| Command::new("pactl").args(args).env("LC_ALL", "C").output().ok().filter(|o| o.status.success());
    let mut found = Vec::new();
    if let Some(o) = ask(&["-f", "json", "list", "sources"]) {
        let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap_or_default();
        for s in v.as_array().into_iter().flatten() {
            let id = s["name"].as_str().unwrap_or_default();
            if id.is_empty() || s["properties"]["device.class"] == "monitor" || id.ends_with(".monitor") {
                continue;
            }
            // "s32le 20ch 48000Hz"
            let spec = s["sample_specification"].as_str().unwrap_or("");
            let channels = spec.split(' ').find_map(|p| p.strip_suffix("ch")?.parse().ok()).unwrap_or(2);
            let map = s["channel_map"].as_str().unwrap_or_default().to_string();
            found.push(Mic { id: id.into(), name: s["description"].as_str().unwrap_or(id).into(), channels, map });
        }
    }
    if found.is_empty()
        && let Some(d) = cpal::default_host().default_input_device()
        && let Ok(c) = d.default_input_config()
    {
        found.push(Mic {
            id: String::new(),
            name: d.name().unwrap_or_else(|_| "Default input".into()),
            channels: c.channels().into(),
            map: String::new(),
        });
    }
    found
}

pub struct Recorder {
    pub deck: usize,
    frames: Arc<Mutex<Vec<Frame>>>,
    level: Arc<AtomicU32>,
    ended: Arc<AtomicBool>,
    source: Source,
}

enum Source {
    Server(Child, Option<std::thread::JoinHandle<()>>),
    Direct(#[allow(dead_code)] cpal::Stream),
}

fn pick(all: &[f32], channel: usize) -> Frame {
    match channel {
        0 => [all[0], *all.get(1).unwrap_or(&all[0])],
        n => [*all.get(n - 1).unwrap_or(&0.0); 2],
    }
}

impl Recorder {
    pub fn start(deck: usize, mic: &Mic, channel: usize) -> Result<Recorder, Fault> {
        let (frames, level) = (Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicU32::new(0)));
        let ended = Arc::new(AtomicBool::new(false));
        let ch = mic.channels.max(1);
        let (f, l) = (frames.clone(), level.clone());
        let keep = move |samples: &[f32]| {
            let new: Vec<Frame> = samples.chunks_exact(ch).map(|c| pick(c, channel)).collect();
            let top = new.iter().flatten().fold(0f32, |m, s| m.max(s.abs()));
            l.store(top.max(f32::from_bits(l.load(Relaxed)) * 0.85).to_bits(), Relaxed);
            f.lock().unwrap_or_else(|e| e.into_inner()).extend(new);
        };
        let source = if mic.id.is_empty() {
            let bad = |e: &dyn std::fmt::Display| Fault::deck(format!("Can't record: {e}"));
            let device = cpal::default_host().default_input_device().ok_or_else(|| Fault::deck("No microphone found"))?;
            let config = cpal::StreamConfig { channels: ch as u16, sample_rate: cpal::SampleRate(RATE), buffer_size: cpal::BufferSize::Default };
            let e = ended.clone();
            let stream = device.build_input_stream(&config, move |s: &[f32], _| keep(s), move |_| e.store(true, Relaxed), None);
            let stream = stream.map_err(|e| bad(&e))?;
            stream.play().map_err(|e| bad(&e))?;
            Source::Direct(stream)
        } else {
            let mut parec = Command::new("parec");
            if !mic.map.is_empty() {
                parec.arg(format!("--channel-map={}", mic.map));
            }
            let mut child = parec
                .args(["--raw", "--format=float32le", "--no-remix", "--latency-msec=30", "--client-name=Sue-No-Decks"])
                .arg(format!("--rate={RATE}"))
                .arg(format!("--channels={ch}"))
                .arg(format!("--device={}", mic.id))
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| Fault::deck(format!("Can't record: parec (pulseaudio-utils) didn't start: {e}")))?;
            let mut out = child.stdout.take().ok_or_else(|| Fault::deck("Can't record"))?;
            let e = ended.clone();
            let t = std::thread::spawn(move || {
                let whole = ch * 4;
                let (mut buf, mut have) = (vec![0u8; whole * 1024], 0);
                while let Ok(n) = out.read(&mut buf[have..]) {
                    if n == 0 {
                        break;
                    }
                    have += n;
                    let used = have / whole * whole;
                    let s: Vec<f32> = buf[..used].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
                    keep(&s);
                    buf.copy_within(used..have, 0);
                    have -= used;
                }
                e.store(true, Relaxed);
            });
            Source::Server(child, Some(t))
        };
        Ok(Recorder { deck, frames, level, ended, source })
    }

    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.load(Relaxed))
    }
    pub fn seconds(&self) -> f32 {
        self.frames.lock().map_or(0.0, |f| f.len() as f32 / RATE as f32)
    }
    pub fn ended(&self) -> bool {
        self.ended.load(Relaxed)
    }

    pub fn stop(mut self) -> Clip {
        if let Source::Server(child, thread) = &mut self.source {
            let _ = child.kill();
            let _ = child.wait();
            if let Some(t) = thread.take() {
                let _ = t.join();
            }
        }
        Clip { frames: std::mem::take(&mut *self.frames.lock().unwrap_or_else(|e| e.into_inner())) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn one_channel_is_picked_from_many() {
        assert_eq!(pick(&[0.1, 0.2, 0.3], 0), [0.1, 0.2]);
        assert_eq!(pick(&[0.1, 0.2, 0.3], 3), [0.3, 0.3]);
        assert_eq!(pick(&[0.1], 0), [0.1, 0.1]);
    }

    /// Needs a sound server, so it only runs when asked: `cargo test -p sue-no-decks -- --ignored`.
    /// Records from a made-up input with four channels, and plays only silence.
    #[test]
    #[ignore]
    fn records_and_plays() {
        struct Gone(Vec<String>);
        impl Drop for Gone {
            fn drop(&mut self) {
                for m in self.0.iter().rev() {
                    let _ = Command::new("pactl").args(["unload-module", m]).status();
                }
            }
        }
        let mut made = Gone(Vec::new());
        let map = "channel_map=front-left,front-right,rear-left,rear-right";
        for args in [
            ["module-null-sink", "sink_name=decks_test", "channels=4", map].as_slice(),
            &["module-remap-source", "master=decks_test.monitor", "source_name=decks_test_in", "channels=4", map, "remix=no"],
        ] {
            let o = Command::new("pactl").arg("load-module").args(args).output().unwrap();
            assert!(o.status.success());
            made.0.push(String::from_utf8(o.stdout).unwrap().trim().into());
        }
        // A tone on the third channel only.
        let raw: Vec<u8> = (0..RATE * 4).flat_map(|i| [0.0, 0.0, (i as f32 * 0.03).sin() * 0.5, 0.0f32]).flat_map(f32::to_le_bytes).collect();
        let file = std::env::temp_dir().join(format!("tone-{}.raw", std::process::id()));
        std::fs::write(&file, raw).unwrap();
        let mut tone = Command::new("pacat")
            .args(["--raw", "--format=float32le", "--rate=48000", "--channels=4", "--device=decks_test", "--no-remix"])
            .arg(format!("--channel-map={}", &map[12..]))
            .arg(&file)
            .spawn()
            .unwrap();
        let mic = mics().into_iter().find(|m| m.id == "decks_test_in").expect("the input is listed");
        assert_eq!(mic.channels, 4);
        let take = |ch| {
            let r = Recorder::start(0, &mic, ch).unwrap();
            std::thread::sleep(Duration::from_millis(1200));
            assert!(!r.ended());
            r.stop()
        };
        let (third, first) = (take(3), take(1));
        let _ = tone.kill();
        let _ = tone.wait();
        std::fs::remove_file(file).unwrap();
        assert!(third.seconds() > 0.6, "{}", third.seconds());
        assert!(third.peaks(1)[0] > 0.3 && first.peaks(1)[0] < 0.01, "{:?} {:?}", third.peaks(1), first.peaks(1));

        let quiet = Clip { frames: vec![[0.0; 2]; RATE as usize / 2] };
        let p = Player::start(0, &Arc::new(quiet.clone()), 0, quiet.frames.len()).unwrap();
        std::thread::sleep(Duration::from_millis(250));
        assert!(p.at() > 0 && !p.done());
        std::thread::sleep(Duration::from_millis(900));
        assert!(p.done());
    }
}
