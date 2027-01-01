//! `likeness learn NAME OUT.json FOLDER..` measures a band in the parts of its records that the splitter made.
//! `likeness play BAND.json FOLDER OUT.wav [MUCH] [flat]` makes the parts of a song sound like it.
//! `likeness far BAND.json FOLDER..` says how unlike the band the parts in each folder are.
use decks_core::audio::Clip;
use decks_core::likeness::{ALL, Likeness, PARTS, measure, unlike};
use std::path::{Path, PathBuf};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let part = |f: &str, p: &str| Clip::load(&Path::new(f).join(format!("{p}.wav"))).expect("a part").frames;
    match a[0].as_str() {
        "learn" => {
            let folders: Vec<PathBuf> = a[3..].iter().map(PathBuf::from).collect();
            let mut l = Likeness::learn(&a[1], &folders).expect("a band");
            // What was set by hand stays.
            if let Ok(old) = Likeness::load(Path::new(&a[2])) {
                (l.gear, l.about) = (old.gear, old.about);
            }
            for (p, t) in &l.parts {
                println!("{p:7} level {:6.1} punch {:5.1} spread {:5.1} grit {:5.1} width {:6.1}", t.level, t.punch, t.spread, t.grit, t.width);
            }
            l.save(Path::new(&a[2])).expect("saved");
        }
        "play" => {
            let l = Likeness::load(Path::new(&a[1])).expect("a band");
            let much = a.get(4).map_or(1.0, |m| m.parse().expect("how much"));
            let parts = PARTS.iter().map(|p| (p.to_string(), part(&a[2], p))).collect();
            let (c, done) = l.band(parts, much, !a.iter().any(|x| x == "flat"));
            for d in done {
                println!("{:7} {:5.1} -> {:5.1}  amp {:?}  squeeze {:.1}  growl {:.1}", d.part, d.before, d.after, d.gain, d.squeeze, d.growl);
            }
            c.save(Path::new(&a[3])).expect("saved");
        }
        _ => {
            let l = Likeness::load(Path::new(&a[1])).expect("a band");
            for f in &a[2..] {
                let mut all: Vec<[f32; 2]> = vec![];
                print!("{f}:");
                for p in PARTS {
                    let x = part(f, p);
                    all.resize(x.len(), [0.0; 2]);
                    all.iter_mut().zip(&x).for_each(|(a, b)| *a = [a[0] + b[0], a[1] + b[1]]);
                    if let (Some(t), Some(w)) = (measure(&x), l.parts.get(p)) {
                        print!("  {p} {:.1}", unlike(&t, w));
                    }
                }
                println!("  all {:.1}", unlike(&measure(&all).expect("sound"), &l.parts[ALL]));
            }
        }
    }
}
