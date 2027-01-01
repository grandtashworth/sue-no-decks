//! What boards of pedals do to a dry sound: `cargo run --release --example amp -- DRY.wav [OUT-FOLDER] < boards.txt`
//! One board on each line. Prints how much of the sound is in each octave, in dB.

use decks_core::{audio::Clip, pedals};

fn main() {
    let mut a = std::env::args().skip(1);
    let dry = Clip::load(a.next().expect("DRY.wav").as_ref()).unwrap();
    let to = a.next();
    for (i, l) in std::io::stdin().lines().map_while(Result::ok).filter(|l| !l.trim().is_empty()).enumerate() {
        let mut c = dry.clone();
        if let Some(b) = pedals::read(&l) {
            pedals::run(&mut c.frames, &b.unwrap(), 0.4);
        }
        let to = to.as_ref().map(|t| format!("{t}/{i}.wav"));
        if let Some(t) = to {
            let r = (c.frames.iter().map(|f| f[0] * f[0]).sum::<f32>() / c.frames.len() as f32).sqrt();
            c.frames.iter_mut().flatten().for_each(|x| *x *= 0.09 / r.max(1e-6));
            c.save(t.as_ref()).unwrap();
        }
        println!("{i} {l}");
    }
}
