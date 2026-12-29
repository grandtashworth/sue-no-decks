//! How long a song from the pads takes to get ready, and how it sounds in another time signature.
//! `cargo run --release -p decks-core --example built -- OUT.wav MUSIC [METER]`
use decks_core::{meter::Meter, song::Song};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut s = Song { music: a[1].clone(), ..Song::default() };
    let m = a.get(2).and_then(|m| Meter::named(m)).unwrap_or_default();
    s.set_meter(0, m);
    s.surprise(77);
    let t = std::time::Instant::now();
    let n = decks_core::shelf::Shelf::read(&decks_core::shelf::folder(), decks_core::shelf::From::Free).0.len();
    println!("{n} sounds on the shelf, read in {:.1?}", t.elapsed());
    let t = std::time::Instant::now();
    decks_core::real::font(false);
    println!("SoundFont in {:.1?}", t.elapsed());
    let t = std::time::Instant::now();
    let n = s.first(std::path::Path::new("."), None, 0.0, 15.0).map_or(0, |s| s.len());
    println!("the first 15 s: {n} sounds in {:.1?}", t.elapsed());
    let t = std::time::Instant::now();
    let (sounds, faults) = s.sounds(std::path::Path::new("/"), None);
    println!("{} {} at {}: {} sounds in {:.1?} {faults:?}", s.music, m.name(), s.bpm, sounds.len(), t.elapsed());
    let mut next = s.clone();
    next.set_part(2, |p| p.loud = 4);
    let t = std::time::Instant::now();
    let (again, _) = next.sounds(std::path::Path::new("/"), Some((&s, &sounds)));
    println!("one part louder: {} sounds in {:.1?}", again.len(), t.elapsed());
    let t = std::time::Instant::now();
    let c = s.render(&sounds);
    println!("put together in {:.1?}, {:.1} s, song ends at {:.1}", t.elapsed(), c.seconds(), s.clock().at(s.end() as f32));
    for x in s.spans() {
        let f = &c.frames[s.clock().frame(x.from as f32)..s.clock().frame(x.to as f32)];
        println!("  {:11} {:.1} dB", x.part.name, 10.0 * (f.iter().map(|f| f[0] * f[0]).sum::<f32>() / f.len() as f32).log10());
    }
    c.save(std::path::Path::new(&a[0])).unwrap();
}
