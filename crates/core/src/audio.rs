//! Slicing, splicing and voice work, all on this machine and all free.
//! A clip is always stereo at 48 kHz, so any two clips can be joined.

use crate::Fault;
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};
use std::ops::Range;
use std::path::Path;

pub const RATE: u32 = 48_000;
/// Joins are crossfaded over 5 ms, which is enough to stop a click.
const JOIN: usize = RATE as usize / 200;

pub type Frame = [f32; 2];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clip {
    pub frames: Vec<Frame>,
}

fn db(v: f32) -> f32 {
    10f32.powf(v / 20.0)
}

fn mix(a: Frame, b: Frame, t: f32) -> Frame {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// Put `b` after `a`, overlapping by the length of the join.
fn join(mut a: Vec<Frame>, b: &[Frame]) -> Vec<Frame> {
    let n = JOIN.min(a.len()).min(b.len());
    let at = a.len() - n;
    for i in 0..n {
        a[at + i] = mix(a[at + i], b[i], (i as f32 + 0.5) / n as f32);
    }
    a.extend_from_slice(&b[n..]);
    a
}

/// Old samplers wrote WAV files whose first part is four bytes longer than it should be, and the
/// reader refuses them. Those are read with the extra bytes left out; any other file is left alone.
fn plain_wav(file: &mut std::fs::File) -> Option<Vec<u8>> {
    use std::io::{Read, Seek};
    let mut head = [0u8; 22];
    let ok = file.read_exact(&mut head).is_ok();
    file.rewind().ok()?;
    if !ok || &head[..4] != b"RIFF" || head[8..] != *b"WAVEfmt \x14\0\0\0\x01\0" {
        return None;
    }
    let mut all = Vec::new();
    file.read_to_end(&mut all).ok()?;
    if all.len() < 48 {
        file.rewind().ok()?;
        return None;
    }
    all.drain(36..40);
    all[16] = 16;
    let size = (all.len() as u32 - 8).to_le_bytes();
    all[4..8].copy_from_slice(&size);
    Some(all)
}

/// What the desk reads itself: everything symphonia knows, and Opus.
fn codecs() -> &'static symphonia::core::codecs::CodecRegistry {
    static ALL: std::sync::OnceLock<symphonia::core::codecs::CodecRegistry> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut r = symphonia::core::codecs::CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut r);
        r.register_all::<symphonia_adapter_libopus::OpusDecoder>();
        r
    })
}

/// An MP4 keeps what the Opus reader has to know in its own way: the channels only in the head, and its
/// numbers the other way round. Version 0 there is version 1 elsewhere.
fn known(p: &symphonia::core::codecs::CodecParameters) -> symphonia::core::codecs::CodecParameters {
    use symphonia::core::{audio::Channels, codecs::CODEC_TYPE_OPUS};
    let mut p = p.clone();
    if p.codec == CODEC_TYPE_OPUS
        && let Some(h) = p.extra_data.as_mut().filter(|h| h.len() > 11 && h[8] == 0)
    {
        h[8] = 1;
        h.swap(10, 11);
        p.channels = match h[9] {
            1 => Some(Channels::FRONT_LEFT),
            2 => Some(Channels::FRONT_LEFT | Channels::FRONT_RIGHT),
            _ => None,
        };
        p.sample_rate = Some(48_000);
    }
    p
}

/// For the rare kinds only. It uses one processor, and only what the other programs leave it.
pub fn ffmpeg() -> std::process::Command {
    let mut c = std::process::Command::new("nice");
    c.args(["-n", "15", "ffmpeg", "-nostdin", "-v", "error", "-threads", "1", "-filter_threads", "1"]);
    c
}

impl Clip {
    pub fn seconds(&self) -> f32 {
        self.frames.len() as f32 / RATE as f32
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    pub fn load(path: &Path) -> Result<Clip, Fault> {
        Clip::read(path, None)
    }

    /// Only this stretch of a file, in seconds. Of a long song that is a hundred times quicker.
    pub fn part(path: &Path, from: f32, to: f32) -> Result<Clip, Fault> {
        Clip::read(path, Some((from.max(0.0), to)))
    }

    /// What the desk can't read itself, such as Opus in an M4A, or the sound of a video, ffmpeg reads for it.
    fn read(path: &Path, only: Option<(f32, f32)>) -> Result<Clip, Fault> {
        match Clip::read_here(path, only) {
            Err(why) if path.is_file() => Clip::read_there(path, only).map_err(|also| Fault::deck(format!("{why}. {also}"))),
            r => r,
        }
    }

    fn read_there(path: &Path, only: Option<(f32, f32)>) -> Result<Clip, Fault> {
        let mut c = ffmpeg();
        if let Some((from, to)) = only {
            c.args(["-ss", &from.to_string(), "-t", &(to - from).max(0.0).to_string()]);
        }
        // "file:" so that a name with a colon in it isn't taken for an address
        let mut name = std::ffi::OsString::from("file:");
        name.push(path);
        c.arg("-i").arg(name).args(["-map", "0:a:0", "-ac", "2", "-ar", &RATE.to_string(), "-f", "f32le", "-"]);
        let out = c.output().map_err(|e| Fault::deck(format!("For this kind of file the desk needs ffmpeg: {e}")))?;
        let frames: Vec<[f32; 2]> = out
            .stdout
            .chunks_exact(8)
            .map(|b| [f32::from_le_bytes([b[0], b[1], b[2], b[3]]), f32::from_le_bytes([b[4], b[5], b[6], b[7]])])
            .collect();
        if frames.is_empty() {
            let said = String::from_utf8_lossy(&out.stderr);
            return Err(Fault::deck(format!("ffmpeg found no sound in it either: {}", said.trim().lines().last().unwrap_or("it is empty"))));
        }
        Ok(Clip { frames })
    }

    fn read_here(path: &Path, only: Option<(f32, f32)>) -> Result<Clip, Fault> {
        use symphonia::core::{
            audio::SampleBuffer,
            errors::Error,
            formats::{SeekMode, SeekTo},
            io::MediaSourceStream,
            probe::Hint,
        };
        let name = path.display();
        let mut file = std::fs::File::open(path).map_err(|e| Fault::deck(format!("Can't open {name}: {e}")))?;
        let mut hint = Hint::new();
        if let Some(e) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(e);
        }
        let unknown = |e: Error| Fault::deck(format!("{name} isn't audio this deck can read: {e}"));
        let stream = match plain_wav(&mut file) {
            Some(bytes) => MediaSourceStream::new(Box::new(std::io::Cursor::new(bytes)), Default::default()),
            None => MediaSourceStream::new(Box::new(file), Default::default()),
        };
        let probed = symphonia::default::get_probe().format(&hint, stream, &Default::default(), &Default::default()).map_err(unknown)?;
        let mut format = probed.format;
        let track = format.default_track().ok_or_else(|| Fault::deck(format!("{name} has no sound in it")))?;
        let id = track.id;
        let mut decoder = codecs().make(&known(&track.codec_params), &Default::default()).map_err(unknown)?;
        let (mut frames, mut rate) = (Vec::new(), RATE);
        // Where the first frame that is read really is, in frames of the file.
        let mut first = 0u64;
        if let Some((from, _)) = only {
            // A little early, so nothing is missing at the edge. Where that can't be done it is read from the start.
            let to = SeekTo::Time { time: f64::from((from - 0.1).max(0.0)).into(), track_id: Some(id) };
            first = format.seek(SeekMode::Accurate, to).map_or(0, |s| s.actual_ts);
            decoder.reset();
        }
        loop {
            if only.is_some_and(|(_, to)| (first as f32 + frames.len() as f32) / rate as f32 > to + 0.1) {
                break;
            }
            let packet = match format.next_packet() {
                Ok(p) => p,
                Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
                Err(e) => return Err(unknown(e)),
            };
            if packet.track_id() != id {
                continue;
            }
            match decoder.decode(&packet) {
                Ok(buf) => {
                    let spec = *buf.spec();
                    rate = spec.rate;
                    let ch = spec.channels.count().max(1);
                    let mut s = SampleBuffer::<f32>::new(buf.capacity() as u64, spec);
                    s.copy_interleaved_ref(buf);
                    frames.extend(s.samples().chunks_exact(ch).map(|c| [c[0], c[usize::from(ch > 1)]]));
                }
                Err(Error::DecodeError(_)) => {}
                Err(e) => return Err(unknown(e)),
            }
        }
        if frames.is_empty() {
            return Err(Fault::deck(format!("{name} has no sound in it")));
        }
        let mut frames = resample(&frames, f64::from(rate) / f64::from(RATE));
        if let Some((from, to)) = only {
            let at = |t: f32| ((f64::from(t) - first as f64 / f64::from(rate)) * f64::from(RATE)).round().max(0.0) as usize;
            frames.truncate(at(to));
            frames.drain(..at(from).min(frames.len()));
        }
        Ok(Clip { frames })
    }

    /// Whom a file says it is by.
    pub fn artist(path: &Path) -> Option<String> {
        use symphonia::core::{io::MediaSourceStream, meta::StandardTagKey, probe::Hint};
        let mut hint = Hint::new();
        if let Some(e) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(e);
        }
        let stream = MediaSourceStream::new(Box::new(std::fs::File::open(path).ok()?), Default::default());
        let mut p = symphonia::default::get_probe().format(&hint, stream, &Default::default(), &Default::default()).ok()?;
        let find = |tags: &[symphonia::core::meta::Tag]| {
            tags.iter().find(|t| t.std_key == Some(StandardTagKey::Artist)).map(|t| t.value.to_string().trim().to_string())
        };
        let inside = p.format.metadata().current().and_then(|r| find(r.tags()));
        let before = p.metadata.get().and_then(|m| m.current().and_then(|r| find(r.tags())));
        inside.or(before).filter(|a| !a.is_empty())
    }

    /// 24-bit WAV.
    pub fn wav(&self) -> Result<Vec<u8>, Fault> {
        let spec = hound::WavSpec { channels: 2, sample_rate: RATE, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
        let mut out = std::io::Cursor::new(Vec::with_capacity(self.frames.len() * 6 + 64));
        let mut w = hound::WavWriter::new(&mut out, spec).map_err(Fault::deck)?;
        for s in self.frames.iter().flatten() {
            w.write_sample((s.clamp(-1.0, 1.0) * 8_388_607.0) as i32).map_err(Fault::deck)?;
        }
        w.finalize().map_err(Fault::deck)?;
        Ok(out.into_inner())
    }

    /// 24-bit FLAC: the same sound in about half the room.
    pub fn flac(&self) -> Result<Vec<u8>, Fault> {
        use flacenc::{component::BitRepr, error::Verify};
        let told = |e: String| Fault::deck(format!("It can't be saved as FLAC: {e}"));
        let set = flacenc::config::Encoder::default().into_verified().map_err(|e| told(format!("{e:?}")))?;
        let all: Vec<i32> = self.frames.iter().flatten().map(|s| (s.clamp(-1.0, 1.0) * 8_388_607.0) as i32).collect();
        let from = flacenc::source::MemSource::from_samples(&all, 2, 24, RATE as usize);
        let made = flacenc::encode_with_fixed_block_size(&set, from, set.block_size).map_err(|e| told(format!("{e:?}")))?;
        let mut out = flacenc::bitsink::ByteSink::new();
        made.write(&mut out).map_err(|e| told(format!("{e:?}")))?;
        let mut out = out.into_inner();
        // All blocks are equally long but the last, which the format says doesn't count. flacenc counts it, and then
        // strict readers, ours too, look for another kind of file and find the end of it.
        if out.len() > 12 {
            out.copy_within(10..12, 8);
        }
        Ok(out)
    }

    /// WAV, or FLAC when the name ends in that.
    pub fn save(&self, path: &Path) -> Result<(), Fault> {
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("flac")) {
            return crate::write_file(path, &self.flac()?, false).map_err(|e| Fault::deck(format!("Can't save {}: {e}", path.display())));
        }
        crate::write_file(path, &self.wav()?, false).map_err(|e| Fault::deck(format!("Can't save {}: {e}", path.display())))
    }

    pub fn slice(&self, r: Range<usize>) -> Clip {
        Clip { frames: self.frames[r].to_vec() }
    }

    pub fn cut(&mut self, r: Range<usize>) {
        let tail = self.frames.split_off(r.end);
        self.frames.truncate(r.start);
        self.frames = join(std::mem::take(&mut self.frames), &tail);
    }

    pub fn splice(&mut self, at: usize, other: &Clip) {
        let tail = self.frames.split_off(at.min(self.frames.len()));
        let head = join(std::mem::take(&mut self.frames), &other.frames);
        self.frames = join(head, &tail);
    }

    /// Put another sound over this one from `at`, both playing together. It grows if need be.
    pub fn lay(&mut self, at: usize, other: &Clip) {
        let end = at + other.frames.len();
        if self.frames.len() < end {
            self.frames.resize(end, [0.0; 2]);
        }
        // Two loud sounds can add up to more than full. The top is rounded off, not chopped.
        let round = |v: f32| if v.abs() < 0.8 { v } else { v.signum() * (0.8 + 0.2 * ((v.abs() - 0.8) / 0.2).tanh()) };
        for (a, b) in self.frames[at..end].iter_mut().zip(&other.frames) {
            *a = [round(a[0] + b[0]), round(a[1] + b[1])];
        }
    }

    pub fn fade(&mut self, r: Range<usize>, out: bool) {
        let n = r.len().max(1) as f32;
        for (i, f) in self.frames[r].iter_mut().enumerate() {
            let t = (i as f32 + 0.5) / n;
            let g = if out { (t * PI / 2.0).cos() } else { (t * PI / 2.0).sin() };
            *f = [f[0] * g, f[1] * g];
        }
    }

    /// Bring the loudest point to -1 dB.
    pub fn normalise(&mut self, r: Range<usize>) {
        let top = self.frames[r.clone()].iter().flatten().fold(0f32, |m, s| m.max(s.abs()));
        if top > 1e-5 {
            let g = db(-1.0) / top;
            self.frames[r].iter_mut().for_each(|f| *f = [f[0] * g, f[1] * g]);
        }
    }

    pub fn reverse(&mut self, r: Range<usize>) {
        self.frames[r].reverse();
    }

    /// The same sound at the same pitch, exactly this many frames long.
    pub fn stretch_to(&self, frames: usize) -> Clip {
        let n = self.frames.len();
        // Less than a hundredth of a second apart is only cut or filled up.
        let mut out =
            if n == 0 || n.abs_diff(frames) < RATE as usize / 100 { self.frames.clone() } else { stretch(&self.frames, frames as f64 / n as f64) };
        out.resize(frames, [0.0; 2]);
        Clip { frames: out }
    }

    /// How loud it is to an ear, in LUFS, by the broadcasters' rule (BS.1770): bass counts less, and
    /// quiet stretches don't count.
    pub fn loudness(&self) -> Option<f32> {
        let mut heard = self.frames.clone();
        let mut ear = [Biquad::new([1.535_124_9, -2.691_696_2, 1.198_392_8], [1.0, -1.690_659_3, 0.732_480_8]), Biquad::high_pass(38.0)];
        heard.iter_mut().for_each(|f| ear.iter_mut().for_each(|b| b.run(f)));
        let tenth = RATE as usize / 10;
        let power: Vec<f64> = heard.chunks(tenth).map(|c| c.iter().flatten().map(|x| f64::from(x * x)).sum::<f64>() / tenth as f64).collect();
        let blocks: Vec<f64> = power.windows(4).map(|w| w.iter().sum::<f64>() / 4.0).collect();
        let mean = |over: f64| {
            let b: Vec<f64> = blocks.iter().copied().filter(|p| *p > over).collect();
            (!b.is_empty()).then(|| b.iter().sum::<f64>() / b.len() as f64)
        };
        let rough = mean(10f64.powf(-6.930_9))?;
        Some((-0.691 + 10.0 * mean((rough * 0.1).max(10f64.powf(-6.930_9)))?.log10()) as f32)
    }

    /// Louder or softer, with the peaks turned down for a moment instead of cut off.
    pub fn louder(&mut self, by: f32) {
        const TOP: f32 = 0.84;
        let ahead = RATE as usize / 250;
        let g = db(by);
        let need: Vec<f32> = self.frames.iter().map(|f| (TOP / (f[0].abs().max(f[1].abs()) * g).max(1e-9)).min(1.0)).collect();
        // The least there is room for, just before and just after each moment.
        let mut low: std::collections::VecDeque<usize> = Default::default();
        let (mut now, mut sum) = (1f32, 0f64);
        let mut held = std::collections::VecDeque::from(vec![1f32; ahead]);
        sum += ahead as f64;
        let back = 1.0 - (-1.0 / (0.12 * RATE as f32)).exp();
        for i in 0..self.frames.len() + ahead {
            if let Some(n) = need.get(i) {
                while low.back().is_some_and(|b| need[*b] >= *n) {
                    low.pop_back();
                }
                low.push_back(i);
            }
            while low.front().is_some_and(|f| f + ahead < i) {
                low.pop_front();
            }
            let least = low.front().map_or(1.0, |f| need[*f]);
            now = if least < now { least } else { now + (least - now) * back };
            // Averaged over the same stretch, so it is all the way down when the peak comes.
            sum += f64::from(now) - f64::from(held.pop_front().unwrap_or(1.0));
            held.push_back(now);
            if let Some(f) = i.checked_sub(ahead).and_then(|j| self.frames.get_mut(j)) {
                let g = g * (sum / ahead as f64) as f32;
                *f = f.map(|x| (x * g).clamp(-TOP, TOP));
            }
        }
    }

    /// Faster or slower: 2 takes half the time. The pitch stays, or goes with it as on a tape.
    pub fn at_speed(&self, speed: f32, tape: bool) -> Clip {
        if tape {
            return Clip { frames: resample(&self.frames, f64::from(speed)) };
        }
        self.stretch_to((self.frames.len() as f64 / f64::from(speed)).round() as usize)
    }

    /// The highest point in each of `n` equal parts, for drawing.
    pub fn peaks(&self, n: usize) -> Vec<f32> {
        let len = self.frames.len();
        (0..n)
            .map(|i| {
                let (a, b) = (i * len / n, ((i + 1) * len / n).min(len));
                self.frames[a..b].iter().flatten().fold(0f32, |m, s| m.max(s.abs()))
            })
            .collect()
    }

    /// Run the voice rack over part of the clip. The length never changes.
    pub fn voice(&mut self, r: Range<usize>, v: &Voice) {
        let mut part = self.frames[r.clone()].to_vec();
        if v.pitch.abs() > 0.01 {
            part = shift_pitch(&part, v.pitch);
        }
        v.run(&mut part);
        self.frames[r].copy_from_slice(&part);
    }
}

/// Windowed-sinc resampling. `step` is how far to move in the source per frame out.
pub fn resample(src: &[Frame], step: f64) -> Vec<Frame> {
    if (step - 1.0).abs() < 1e-9 || src.is_empty() {
        return src.to_vec();
    }
    const HALF: isize = 16;
    let cutoff = (1.0 / step).min(1.0) as f32;
    let len = (src.len() as f64 / step).round() as usize;
    let weight = |x: f32| {
        let sinc = if x.abs() < 1e-6 { cutoff } else { (PI * x * cutoff).sin() / (PI * x) };
        sinc * (0.5 + 0.5 * (PI * x / HALF as f32).cos())
    };
    // From one usual rate to another the same few hundred places between two samples come round
    // again and again: 160 of them from 44100. Worked out once, a whole song takes no time.
    if let Some(turn) = (1..=640usize).find(|n| ((step * *n as f64).round() - step * *n as f64).abs() < 1e-7) {
        let all: Vec<(usize, [f32; HALF as usize * 2])> = (0..turn)
            .map(|i| {
                let pos = i as f64 * step;
                let mid = pos.floor();
                let mut w: [f32; HALF as usize * 2] = std::array::from_fn(|k| weight((pos - mid - (k as isize - HALF + 1) as f64) as f32));
                let sum: f32 = w.iter().sum();
                w.iter_mut().for_each(|w| *w /= sum);
                (mid as usize, w)
            })
            .collect();
        let round = (step * turn as f64).round() as usize;
        return (0..len)
            .map(|i| {
                let (mid, w) = &all[i % turn];
                let from = (i / turn * round + mid) as isize - HALF + 1;
                let mut out = [0f32; 2];
                for (k, w) in w.iter().enumerate() {
                    let s = src[(from + k as isize).clamp(0, src.len() as isize - 1) as usize];
                    out = [out[0] + s[0] * w, out[1] + s[1] * w];
                }
                out
            })
            .collect();
    }
    // Any other step falls anywhere between two samples. The weights are worked out for so many places
    // there, and what lies between two of those is so nearly straight that nobody can hear it.
    const PLACES: usize = 1024;
    let all: Vec<[f32; HALF as usize * 2]> = (0..=PLACES)
        .map(|p| {
            let part = p as f32 / PLACES as f32;
            let mut w: [f32; HALF as usize * 2] = std::array::from_fn(|k| weight(part - (k as isize - HALF + 1) as f32));
            let sum: f32 = w.iter().sum();
            w.iter_mut().for_each(|w| *w /= sum);
            w
        })
        .collect();
    let last = src.len() as isize - 1;
    (0..len)
        .map(|i| {
            let pos = i as f64 * step;
            let mid = pos.floor();
            let place = (pos - mid) * PLACES as f64;
            let (p, part) = (place as usize, place.fract() as f32);
            let (a, b) = (&all[p], &all[p + 1]);
            let from = mid as isize - HALF + 1;
            let mut out = [0f32; 2];
            for k in 0..a.len() {
                let s = src[(from + k as isize).clamp(0, last) as usize];
                let w = a[k] + (b[k] - a[k]) * part;
                out = [out[0] + s[0] * w, out[1] + s[1] * w];
            }
            out
        })
        .collect()
}

/// Change pitch and keep the length: stretch, then resample back.
fn shift_pitch(src: &[Frame], semitones: f32) -> Vec<Frame> {
    let ratio = 2f64.powf(f64::from(semitones) / 12.0);
    let mut back = resample(&stretch(src, ratio), ratio);
    back.resize(src.len(), [0.0; 2]);
    back
}

/// Change the length and keep the pitch, by overlapping slices that match.
fn stretch(src: &[Frame], ratio: f64) -> Vec<Frame> {
    const WIN: usize = 2048;
    const HOP: usize = WIN / 2;
    const SEEK: isize = 480;
    if src.len() < WIN * 2 {
        return src.to_vec();
    }
    let mono: Vec<f32> = src.iter().map(|f| f[0] + f[1]).collect();
    let want = (src.len() as f64 * ratio) as usize;
    let mut out = vec![[0f32; 2]; want + WIN];
    let (mut at, mut last) = (0usize, None::<usize>);
    while at < want {
        // The middle of a slice is what is heard of it, so that has to be in its place.
        let ideal = ((at + HOP) as f64 / ratio) as isize - HOP as isize;
        let top = (src.len() - WIN) as isize;
        let start = match last {
            None => 0,
            // Find the slice nearest the ideal place that carries on from the last one.
            Some(prev) => {
                let follow = (prev + HOP).min(src.len() - WIN);
                let like = (0..HOP).step_by(4).map(|i| mono[follow + i] * mono[follow + i]).sum::<f32>().sqrt() + 1e-4;
                let score = |c: isize| -> f32 {
                    // As near as it can be: in silence every place is as good as the other.
                    let far = (c - ideal) as f32 / SEEK as f32;
                    let c = c as usize;
                    let (mut dot, mut power) = (0f32, 1e-6f32);
                    for i in (0..HOP).step_by(4) {
                        dot += mono[c + i] * mono[follow + i];
                        power += mono[c + i] * mono[c + i];
                    }
                    dot / power.sqrt() / like - 0.2 * far * far
                };
                let (lo, hi) = ((ideal - SEEK).clamp(0, top), (ideal + SEEK).clamp(0, top));
                let best = |r: Vec<isize>| r.into_iter().map(|c| (score(c), c)).max_by(|a, b| a.0.total_cmp(&b.0)).map_or(lo, |b| b.1);
                let rough = best((lo..=hi).step_by(8).collect());
                best(((rough - 7).max(lo)..=(rough + 7).min(hi)).collect()) as usize
            }
        };
        for i in 0..WIN {
            let w = 0.5 - 0.5 * (TAU * i as f32 / WIN as f32).cos();
            let w = if last.is_none() && i < HOP { 1.0 } else { w };
            let s = src[start + i];
            let o = &mut out[at + i];
            *o = [o[0] + s[0] * w, o[1] + s[1] * w];
        }
        last = Some(start);
        at += HOP;
    }
    out.truncate(want);
    out
}

/// The voice rack. Everything at rest leaves the sound alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Voice {
    /// Hz; 0 is off.
    pub low_cut: f32,
    /// How hard quiet gaps are closed, 0 to 1.
    pub gate: f32,
    /// dB at 220 Hz.
    pub warmth: f32,
    /// dB at 3.5 kHz.
    pub presence: f32,
    /// 0 to 1.
    pub squeeze: f32,
    /// Semitones.
    pub pitch: f32,
    /// dB.
    pub gain: f32,
}

pub(crate) struct Biquad {
    c: [f32; 5],
    z: [[f32; 2]; 2],
}

impl Biquad {
    fn new(b: [f32; 3], a: [f32; 3]) -> Self {
        Biquad { c: [b[0] / a[0], b[1] / a[0], b[2] / a[0], a[1] / a[0], a[2] / a[0]], z: [[0.0; 2]; 2] }
    }
    fn high_pass(hz: f32) -> Self {
        let w = TAU * hz / RATE as f32;
        let (s, c) = w.sin_cos();
        let q = s / (2.0 * std::f32::consts::FRAC_1_SQRT_2);
        Self::new([(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0], [1.0 + q, -2.0 * c, 1.0 - q])
    }
    pub(crate) fn bell(hz: f32, gain: f32, width: f32) -> Self {
        let w = TAU * hz / RATE as f32;
        let (s, c) = w.sin_cos();
        let (a, q) = (10f32.powf(gain / 40.0), s / (2.0 * width));
        Self::new([1.0 + q * a, -2.0 * c, 1.0 - q * a], [1.0 + q / a, -2.0 * c, 1.0 - q / a])
    }
    pub(crate) fn run(&mut self, f: &mut Frame) {
        let c = self.c;
        for (x, z) in f.iter_mut().zip(&mut self.z) {
            let y = c[0] * *x + z[0];
            // In silence what is left gets so small that a processor takes a hundred times as long over it.
            let still = |v: f32| if v.abs() < 1e-15 { 0.0 } else { v };
            z[0] = still(c[1] * *x - c[3] * y + z[1]);
            z[1] = still(c[2] * *x - c[4] * y);
            *x = y;
        }
    }
}

impl Voice {
    fn run(&self, frames: &mut [Frame]) {
        let mut eq = Vec::new();
        if self.low_cut >= 20.0 {
            eq.push(Biquad::high_pass(self.low_cut));
        }
        if self.warmth.abs() > 0.05 {
            eq.push(Biquad::bell(220.0, self.warmth, 0.7));
        }
        if self.presence.abs() > 0.05 {
            eq.push(Biquad::bell(3500.0, self.presence, 0.8));
        }
        let gate_at = db(-60.0 + 30.0 * self.gate);
        let (threshold, power) = (db(-24.0 * self.squeeze), 0.75 * self.squeeze);
        let makeup = db(12.0 * self.squeeze * self.squeeze);
        let gain = db(self.gain);
        let (rise, fall) = (0.005, 0.0002);
        let (mut heard, mut open, mut level) = (0f32, 1f32, 0f32);
        for f in frames {
            let peak = f[0].abs().max(f[1].abs());
            heard = peak.max(heard * 0.9997);
            let mut g = gain;
            if self.gate > 0.01 {
                let target = if heard > gate_at { 1.0 } else { 1.0 - self.gate };
                open += (target - open) * if target > open { 0.02 } else { 0.001 };
                g *= open;
            }
            eq.iter_mut().for_each(|b| b.run(f));
            if self.squeeze > 0.01 {
                let peak = f[0].abs().max(f[1].abs());
                level += (peak - level) * if peak > level { rise } else { fall };
                if level > threshold {
                    g *= (threshold / level).powf(power);
                }
                g *= makeup;
            }
            // Round off anything over the top instead of clipping it.
            *f = f.map(|s| {
                let s = s * g;
                if s.abs() > 0.9 { s.signum() * (0.9 + 0.1 * ((s.abs() - 0.9) / 0.1).tanh()) } else { s }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flac_comes_back_as_it_was() {
        let was = Clip { frames: (0..50_000).map(|i| [(i as f32 * 0.03).sin() * 0.7, (i as f32 * 0.011).sin() * 0.4]).collect() };
        let p = std::env::temp_dir().join(format!("sue-no-decks-{}.flac", std::process::id()));
        was.save(&p).unwrap();
        // By the desk itself: ffmpeg would read nearly anything, and isn't on every computer.
        let is = Clip::read_here(&p, None).unwrap();
        for n in [1, 100, 4096, 8192, 9000] {
            was.slice(0..n).save(&p).unwrap();
            assert_eq!(Clip::read_here(&p, None).unwrap().frames.len(), n);
        }
        std::fs::remove_file(&p).unwrap();
        assert_eq!(was.frames.len(), is.frames.len());
        assert!(was.frames.iter().zip(&is.frames).all(|(a, b)| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6));
    }

    /// Needs ffmpeg, which also makes the files: one of each kind the desk can't read itself.
    #[test]
    fn what_the_desk_cannot_read_itself_it_opens_all_the_same() {
        if std::process::Command::new("ffmpeg").arg("-version").output().is_err() {
            return;
        }
        let d = std::env::temp_dir().join(format!("sue-no-decks-kinds-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for (name, how) in [
            ("opus: in.m4a", &["-ac", "2", "-c:a", "libopus", "-f", "mp4"][..]),
            ("a.opus", &["-ac", "2", "-c:a", "libopus"]),
            ("a.wma", &["-c:a", "wmav2"]),
            ("a.ac3", &["-c:a", "ac3"]),
            ("film.mkv", &["-f", "lavfi", "-i", "color=s=32x32:d=2", "-c:a", "aac"]),
        ] {
            let p = d.join(name);
            let ok = std::process::Command::new("ffmpeg")
                .args(["-nostdin", "-v", "error", "-f", "lavfi", "-i", "sine=440:r=48000:d=2"])
                .args(how)
                .arg(format!("file:{}", p.display()))
                .status()
                .unwrap();
            assert!(ok.success(), "{name}");
            let c = Clip::load(&p).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!((c.seconds() - 2.0).abs() < 0.15, "{name}: {} s", c.seconds());
            assert!(c.frames.iter().any(|f| f[0].abs() > 0.05), "{name} is silent");
            let part = Clip::part(&p, 0.5, 1.0).unwrap();
            assert!((part.seconds() - 0.5).abs() < 0.06, "{name}: a part of {} s", part.seconds());
        }
        // Opus in an M4A is so common that the desk reads it without help.
        for name in ["opus: in.m4a", "a.opus"] {
            let (own, other) = (Clip::read_here(&d.join(name), None).unwrap(), Clip::read_there(&d.join(name), None).unwrap());
            assert!(own.frames.len().abs_diff(other.frames.len()) < 1000, "{name}: {} and {}", own.frames.len(), other.frames.len());
            // and in the same place
            let off: f32 = own.frames.iter().zip(&other.frames).skip(20_000).take(20_000).map(|(a, b)| (a[0] - b[0]).abs()).fold(0.0, f32::max);
            assert!(off < 0.01, "{name} is out by {off}");
        }
        let p = d.join("no.m4a");
        std::fs::write(&p, "these are words").unwrap();
        assert!(Clip::load(&p).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }

    fn tone(hz: f32, seconds: f32) -> Clip {
        let n = (seconds * RATE as f32) as usize;
        Clip { frames: (0..n).map(|i| [(TAU * hz * i as f32 / RATE as f32).sin() * 0.5; 2]).collect() }
    }

    fn pitch(c: &[Frame]) -> f32 {
        let ups = c.windows(2).filter(|w| w[0][0] < 0.0 && w[1][0] >= 0.0).count();
        ups as f32 * RATE as f32 / c.len() as f32
    }

    #[test]
    fn laying_one_sound_over_another() {
        let mut a = Clip { frames: vec![[0.3; 2]; 10] };
        a.lay(6, &Clip { frames: vec![[0.2; 2]; 8] });
        assert_eq!(a.frames.len(), 14);
        assert_eq!((a.frames[5][0], a.frames[12][0]), (0.3, 0.2));
        assert!((a.frames[7][0] - 0.5).abs() < 1e-6);
        a.lay(0, &Clip { frames: vec![[0.95; 2]; 14] });
        assert!(a.frames.iter().all(|f| f[0] < 1.0), "never past full");
    }

    #[test]
    fn a_saved_clip_loads_back() {
        let path = std::env::temp_dir().join(format!("clip-{}.wav", std::process::id()));
        let c = tone(440.0, 0.5);
        c.save(&path).unwrap();
        let back = Clip::load(&path).unwrap();
        assert_eq!(back.frames.len(), c.frames.len());
        assert!(back.frames.iter().zip(&c.frames).all(|(a, b)| (a[0] - b[0]).abs() < 1e-5));
        std::fs::write(&path, b"not a sound").unwrap();
        assert_eq!(Clip::load(&path).unwrap_err().origin, crate::Origin::Deck);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn cutting_and_splicing_do_not_click() {
        let mut c = tone(100.0, 1.0);
        let step = |c: &Clip| c.frames.windows(2).fold(0f32, |m, w| m.max((w[1][0] - w[0][0]).abs()));
        let before = step(&c);
        c.cut(10_000..20_123);
        assert_eq!(c.frames.len(), 48_000 - 10_123 - JOIN);
        c.splice(5_000, &tone(100.0, 0.2));
        assert_eq!(c.frames.len(), 48_000 - 10_123 - JOIN + 9_600 - 2 * JOIN);
        assert!(step(&c) < before + 1.1 / JOIN as f32, "{} {}", step(&c), before);
        let mut e = Clip::default();
        e.splice(0, &tone(100.0, 0.1));
        e.cut(0..e.frames.len());
        assert!(e.is_empty());
    }

    #[test]
    fn resampling_keeps_the_note() {
        let r = resample(&tone(440.0, 1.0).frames, 44_100.0 / 48_000.0);
        assert!((pitch(&r) - 440.0 * 44_100.0 / 48_000.0).abs() < 2.0);
        // By half notes: as clean as the tone itself would be, up to its edges.
        for by in [-7i32, 1, 5] {
            let step = 2f64.powf(f64::from(by) / 12.0);
            let r = resample(&tone(440.0, 0.5).frames, step);
            let own = tone(440.0, 1.0).frames;
            let k = own[100][0] / (100.0 * 440.0 * TAU / RATE as f32).sin();
            let miss =
                (200..r.len() - 200).map(|i| (r[i][0] - k * (i as f64 * step * 440.0 * std::f64::consts::TAU / f64::from(RATE)).sin() as f32).abs());
            assert!(miss.fold(0f32, f32::max) < 0.002, "{by}");
        }
    }

    #[test]
    fn as_loud_as_wanted_without_going_over() {
        let tone = |a: f32| Clip { frames: (0..RATE as usize * 4).map(|i| [(i as f32 * 997.0 * TAU / RATE as f32).sin() * a; 2]).collect() };
        // The rule's own test: this tone at -23 dB on both sides is -23 LUFS.
        let mut c = tone(db(-23.0));
        assert!((c.loudness().unwrap() + 23.0).abs() < 0.2, "{:?}", c.loudness());
        c.louder(9.0);
        assert!((c.loudness().unwrap() + 14.0).abs() < 0.2, "{:?}", c.loudness());
        for f in &mut c.frames[RATE as usize..RATE as usize + 50] {
            *f = [0.99; 2];
        }
        c.louder(3.0);
        assert!(c.peaks(1)[0] <= 0.841);
        let calm = c.slice(RATE as usize * 3..RATE as usize * 4).peaks(1)[0];
        assert!((calm / (db(-14.0) * db(3.0)) - 1.0).abs() < 0.03, "only the peak was turned down: {calm}");
        assert!(Clip::default().loudness().is_none());
    }

    #[test]
    fn silence_takes_no_longer_than_sound() {
        let mut b = Biquad::bell(320.0, -6.0, 0.9);
        b.run(&mut [1.0; 2]);
        for _ in 0..RATE {
            b.run(&mut [0.0; 2]);
        }
        assert_eq!(b.z, [[0.0; 2]; 2]);
    }

    #[test]
    fn speed_keeps_the_pitch_unless_it_is_a_tape() {
        let c = Clip { frames: (0..RATE as usize).map(|i| [(i as f32 * 440.0 * TAU / RATE as f32).sin() * 0.5; 2]).collect() };
        for (speed, tape, hz) in [(0.5, false, 440.0), (2.0, false, 440.0), (0.5, true, 220.0), (2.0, true, 880.0)] {
            let s = c.at_speed(speed, tape);
            assert!((s.seconds() - 1.0 / speed).abs() < 0.01, "{speed}: {}", s.seconds());
            assert!((pitch(&s.frames) / hz - 1.0).abs() < 0.02, "{speed} {tape}: {}", pitch(&s.frames));
        }
    }

    #[test]
    fn pitch_moves_and_length_does_not() {
        for semis in [-12.0, -5.0, 4.0, 12.0] {
            let mut c = tone(220.0, 1.0);
            c.voice(0..48_000, &Voice { pitch: semis, ..Default::default() });
            let want = 220.0 * 2f32.powf(semis / 12.0);
            let got = pitch(&c.frames[4_000..40_000]);
            assert_eq!(c.frames.len(), 48_000);
            assert!((got / want - 1.0).abs() < 0.03, "{semis}: {got} not {want}");
        }
    }

    #[test]
    fn a_rack_at_rest_changes_nothing() {
        let mut c = tone(220.0, 0.2);
        c.voice(0..9_600, &Voice::default());
        assert_eq!(c, tone(220.0, 0.2));
        let mut low = tone(40.0, 0.5);
        low.voice(0..24_000, &Voice { low_cut: 200.0, ..Default::default() });
        assert!(low.frames[12_000..].iter().all(|f| f[0].abs() < 0.05));
    }

    #[test]
    fn a_wav_from_an_old_sampler_is_read() {
        let sound: Vec<u8> = (0..4800i16).flat_map(|i| (i * 5).to_le_bytes()).collect();
        let mut b = b"RIFF\0\0\0\0WAVEfmt \x14\0\0\0\x01\0\x01\0".to_vec();
        b.extend(48_000u32.to_le_bytes());
        b.extend(96_000u32.to_le_bytes());
        b.extend([2, 0, 16, 0, 0, 0, 0, 0]);
        b.extend(b"data");
        b.extend((sound.len() as u32).to_le_bytes());
        b.extend(sound);
        let size = (b.len() as u32 - 8).to_le_bytes();
        b[4..8].copy_from_slice(&size);
        let f = std::env::temp_dir().join(format!("deck-old-{}.wav", std::process::id()));
        std::fs::write(&f, &b).unwrap();
        let read = Clip::load(&f);
        std::fs::remove_file(&f).unwrap();
        assert_eq!(read.unwrap().frames.len(), 4800);
    }

    #[test]
    fn a_part_of_a_file_is_that_part_of_the_whole() {
        let f = std::env::temp_dir().join(format!("decks-part-{}.wav", std::process::id()));
        // As the splitter writes them: at 44100, and no two places alike.
        let spec = hound::WavSpec { channels: 2, sample_rate: 44_100, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&f, spec).unwrap();
        for i in 0..44_100 * 6 {
            let t = i as f32 / 44_100.0;
            let x = (TAU * (200.0 + 40.0 * t) * t).sin() * 0.5;
            w.write_sample((x * 8e6) as i32).unwrap();
            w.write_sample((x * 4e6) as i32).unwrap();
        }
        w.finalize().unwrap();
        let all = Clip::load(&f).unwrap();
        for (from, to) in [(0.0, 1.0), (2.5, 3.75), (5.5, 9.0)] {
            let p = Clip::part(&f, from, to).unwrap();
            let want = all.slice((from * 48e3) as usize..((to * 48e3) as usize).min(all.frames.len()));
            assert!(p.frames.len().abs_diff(want.frames.len()) < 3, "{from}: {} {}", p.frames.len(), want.frames.len());
            let off = p.frames.iter().zip(&want.frames).skip(40).take(20_000).map(|(a, b)| (a[0] - b[0]).abs()).fold(0.0, f32::max);
            assert!(off < 0.03, "{from}: {off}");
        }
        std::fs::remove_file(f).unwrap();
    }
}
