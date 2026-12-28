//! How much of the hands in a song is left when others play it: `cargo run --release -p decks-core --example hands -- FOLDER [FROM TO]`.
//! 1 is every note as hard and as bright as it was, next to the others; 0 is chance.
use decks_core::audio::{Clip, RATE};
use decks_core::{mine, pressure, replay, shelf, touch::Way};

fn rank(v: &[f32]) -> Vec<f32> {
    let mut by: Vec<usize> = (0..v.len()).collect();
    by.sort_by(|a, b| v[*a].total_cmp(&v[*b]));
    let mut out = vec![0.0; v.len()];
    by.iter().enumerate().for_each(|(r, i)| out[*i] = r as f32);
    out
}

fn agree(a: &[f32], b: &[f32]) -> f32 {
    let (a, b, n) = (rank(a), rank(b), a.len() as f32);
    let m = (n - 1.0) / 2.0;
    a.iter().zip(&b).map(|(x, y)| (x - m) * (y - m)).sum::<f32>() / a.iter().map(|x| (x - m).powi(2)).sum::<f32>()
}

fn main() {
    let arg = |i: usize| std::env::args().nth(i);
    let raw = mine::source(arg(1).expect("the folder of a song that was taken apart").as_ref()).expect("a song");
    let (from, to) = (arg(2).map_or(60.0, |v| v.parse().unwrap()), arg(3).map_or(100.0, |v| v.parse().unwrap()));
    for (i, p) in raw.song.parts.iter().enumerate().filter(|p| !matches!(p.1.kind, decks_score::Kind::Voice | decks_score::Kind::Drums)) {
        let kind = p.name.to_lowercase();
        let mut notes: Vec<_> = p.notes.iter().filter(|n| n.start >= from && n.start < to).copied().collect();
        let song = Clip::load(&raw.tracks[&p.name]).unwrap();
        let part = song.frames[(from * RATE as f32) as usize..((to * RATE as f32) as usize).min(song.frames.len())].to_vec();
        notes.iter_mut().for_each(|n| (n.start, n.end) = (n.start - from, n.end - from));
        let Some(was) = pressure::read(&part, &notes, &kind, false) else { continue };
        for effects in [""] {
            for press in ["NONE, A MACHINE", "", "TWICE AS MUCH"] {
                let way = Way { effects, press, ..Way::default() };
                let Ok((c, _, _)) = replay::chair(&raw.song, &raw.tracks, &[i], &shelf::folder(), "METAL", way, 0, Some((from, to))) else {
                    continue;
                };
                let now = pressure::read(&c.frames, &notes, &kind, false).unwrap();
                let of = |f: fn(&pressure::Felt) -> f32| {
                    let get = |l: &[pressure::Felt]| l.iter().map(f).collect::<Vec<_>>();
                    agree(&get(&was), &get(&now))
                };
                println!(
                    "{:8} {:4} strokes, effects {:4}, pressure {:16} level {:+.2}  brightness {:+.2}  snap {:+.2}  dies {:+.2}",
                    p.name,
                    was.len(),
                    if effects.is_empty() { "ON" } else { effects },
                    if press.is_empty() { "AS IN THE SONG" } else { press },
                    of(|f| f.level),
                    of(|f| f.tone.unwrap_or(0.0)),
                    of(|f| f.snap),
                    of(|f| f.dies)
                );
            }
        }
    }
}
