//! Splitting a song into drums, bass, voice, guitar, piano and the rest, with HTDemucs.

use crate::{Any, PARTS};
use decks_core::audio::{Clip, RATE, resample};
use ort::{environment::Environment, session::Session, value::TensorRef};
use std::path::Path;

const HZ: u32 = 44_100;
/// The model hears 7.8 seconds at a time.
const WINDOW: usize = 343_980;
const OVERLAP: usize = WINDOW / 4;

pub fn split(env: &Environment, model: &Path, clip: &Clip, folder: &Path, mut done: impl FnMut(f32)) -> Any<()> {
    done(0.0);
    let song = resample(&clip.frames, f64::from(RATE) / f64::from(HZ));
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(1).max(1));
    // The runtime likes to work out everything in the model that never changes beforehand. For this
    // one that fills 5.5 GB instead of 2, and makes it no faster.
    let mut session = Session::builder(env)?.with_intra_threads(threads)?.with_disabled_optimizers("ConstantFolding")?.commit_from_file(model)?;
    // The model was taught on songs brought to the same level.
    let mid = |f: &[f32; 2]| (f[0] + f[1]) * 0.5;
    let mean = song.iter().map(mid).sum::<f32>() / song.len().max(1) as f32;
    let dev = (song.iter().map(|f| (mid(f) - mean).powi(2)).sum::<f32>() / song.len().max(1) as f32).sqrt().max(1e-5);

    let spec = hound::WavSpec { channels: 2, sample_rate: HZ, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
    let mut files = PARTS.iter().map(|p| hound::WavWriter::create(folder.join(format!("{}.wav", p.0)), spec)).collect::<Result<Vec<_>, _>>()?;
    let step = WINDOW - OVERLAP;
    let mut tail = vec![0f32; PARTS.len() * 2 * OVERLAP];
    let mut input = vec![0f32; 2 * WINDOW];
    let count = song.len().saturating_sub(OVERLAP).div_ceil(step).max(1);
    for w in 0..count {
        let from = w * step;
        for i in 0..WINDOW {
            let f = song.get(from + i).copied().unwrap_or([mean; 2]);
            input[i] = (f[0] - mean) / dev;
            input[WINDOW + i] = (f[1] - mean) / dev;
        }
        let out = session.run(ort::inputs![TensorRef::from_array_view(([1usize, 2, WINDOW], input.as_slice()))?])?;
        let (_, y) = out[0].try_extract_tensor::<f32>()?;
        let last = w + 1 == count;
        let keep = if last { (song.len() - from).min(WINDOW) } else { step };
        for (p, file) in files.iter_mut().enumerate() {
            let at = |ch: usize, i: usize| y[(p * 2 + ch) * WINDOW + i];
            for i in 0..keep {
                for ch in 0..2 {
                    let mut v = at(ch, i);
                    // Each window fades into the next, so there is no seam.
                    if w > 0 && i < OVERLAP {
                        let t = i as f32 / OVERLAP as f32;
                        v = v * t + tail[(p * 2 + ch) * OVERLAP + i] * (1.0 - t);
                    }
                    file.write_sample(((v * dev).clamp(-1.0, 1.0) * 8_388_607.0) as i32)?;
                }
            }
            for ch in 0..2 {
                for i in 0..OVERLAP {
                    tail[(p * 2 + ch) * OVERLAP + i] = at(ch, step + i);
                }
            }
        }
        done((w + 1) as f32 / count as f32);
    }
    for f in files {
        f.finalize()?;
    }
    Ok(())
}
