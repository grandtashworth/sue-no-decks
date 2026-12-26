//! Where the bars begin, once the notes are known. The beats themselves are found in `decks_core::beat`.

pub use decks_core::beat::{RATE, beats, jumps};
use decks_score::{Kind, Part};

/// Make the first beat the first of a bar. Bass lines and chords change there far more often
/// than anywhere else, and a kick falls there more often than not.
pub fn first_of_bar(beats: &mut Vec<f32>, parts: &[Part]) {
    if beats.len() < 9 {
        return;
    }
    let mut for_it = [0f32; 4];
    for p in parts {
        let mut near = vec![Vec::new(); beats.len()];
        for n in &p.notes {
            let i = beats.partition_point(|b| *b <= n.start);
            let i = if i == 0 || (i < beats.len() && beats[i] - n.start < n.start - beats[i - 1]) { i } else { i - 1 };
            let gap = beats[1] - beats[0];
            if i < beats.len() && (beats[i] - n.start).abs() < gap * 0.2 {
                near[i].push(n.pitch % 12);
            }
        }
        let mut last: Vec<u8> = Vec::new();
        for (i, now) in near.iter_mut().enumerate().filter(|(_, n)| !n.is_empty()) {
            now.sort_unstable();
            now.dedup();
            for_it[i % 4] += match p.kind {
                Kind::Drums => 0.3 * f32::from(u8::from(now.contains(&0)) - u8::from(now.contains(&0) && now.contains(&2))),
                Kind::Voice => 0.0,
                // How much of what sounds now is new.
                k => (if k == Kind::Bass { 2.0 } else { 1.0 }) * now.iter().filter(|n| !last.contains(n)).count() as f32 / now.len() as f32,
            };
            last = now.clone();
        }
    }
    let first = (0..4).max_by(|a, b| for_it[*a].total_cmp(&for_it[*b])).unwrap_or(0);
    // Keep the bars the beat tracker heard unless the notes clearly disagree.
    if for_it[first] > for_it[0] * 1.15 {
        let gap = beats[1] - beats[0];
        beats.drain(..first);
        while beats[0] > gap * 4.0 {
            let f = beats[0];
            (1..=4).for_each(|i| beats.insert(0, f - i as f32 * gap));
        }
    }
}
