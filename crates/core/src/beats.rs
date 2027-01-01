//! Finished beats to rap over, a few of every kind of a family. They are made only of sounds that nobody
//! has to be named for, so they may be in anything.

use crate::band::Band;
use crate::recipe::{self, Recipe};
use crate::shelf::{From, Shelf, folder};
use crate::{Fault, real, rolo};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The files that ask for nothing: not even a name.
fn free(root: &Path) -> HashSet<String> {
    let text = std::fs::read_to_string(root.join("CATALOGUE.csv")).unwrap_or_default();
    let mut lines = text.lines().map(crate::replay::fields);
    let head = lines.next().unwrap_or_default();
    let at = |k: &str| head.iter().position(|h| h == k).unwrap_or(usize::MAX);
    let (path, licence) = (at("path"), at("licence"));
    lines
        .filter(|f| f.get(licence).is_some_and(|l| l.starts_with("CC0") || l == "Public domain" || l == "MIT" || l == "Free for anything"))
        .filter_map(|f| f.get(path).map(|p| p.to_lowercase()))
        .collect()
}

/// Its own for each, or every kind would be played on the same drums.
fn seed(name: &str, n: usize) -> u32 {
    name.bytes().fold(2_166_136_261u32, |h, b| (h ^ u32::from(b)).wrapping_mul(16_777_619)).wrapping_add(n as u32 * 7_368_787)
}

fn title(name: &str) -> String {
    // UK DRILL and G-FUNK keep their capitals.
    let word = |w: &str| if w.len() < 3 || w.contains('-') { w.into() } else { w[..1].to_string() + &w[1..].to_lowercase() };
    name.split(' ').map(word).collect::<Vec<_>>().join(" ")
}

/// Write `many` beats of every kind in the family below `out`. Says what each is made of.
pub fn write(family: &str, many: usize, out: &Path, say: impl Fn(String) + Sync) -> Result<usize, Fault> {
    let root = folder();
    let mut shelf = Shelf::read(&root, From::Free);
    let ok = free(&root);
    shelf.0.retain(|s| ok.contains(&s.tags));
    if shelf.0.is_empty() {
        return Err(Fault::deck("There are no free sounds to make beats of"));
    }
    let font = real::font(false);
    let dir: PathBuf = out.join(recipe::family(family));
    std::fs::create_dir_all(&dir).map_err(Fault::deck)?;
    let jobs: Vec<(&Recipe, usize)> = recipe::sorts(family).into_iter().flat_map(|r| (0..many).map(move |n| (r, n))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = || -> Result<(), Fault> {
        while let Some((r, n)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            // Slow, usual and fast, from one to the next.
            let (low, mid, high) = (r.bpm.0, r.bpm.1, r.bpm.2);
            let bpm = [mid, (low + mid) / 2, (mid + high) / 2, low, high][n % 5];
            let mut band = Band::new(r, 0, None, seed(r.name, *n), &shelf, || font.clone(), "");
            let name = format!("{} {}, {bpm} BPM", title(r.name), n + 1);
            for (part, c) in rolo::PARTS.iter().zip(band.beat(f32::from(bpm))) {
                let file = if *part == rolo::PARTS[0] { format!("{name}.wav") } else { format!("{name} - {part}.wav") };
                c.save(&dir.join(file))?;
            }
            say(format!("{name}: {:?} {:?}", band.used, band.credits));
        }
        Ok(())
    };
    std::thread::scope(|s| {
        let hands: Vec<_> = (0..4).map(|_| s.spawn(work)).collect();
        hands.into_iter().try_for_each(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
    })?;
    Ok(jobs.len())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_kind_is_written_as_people_write_it() {
        assert_eq!(["UK DRILL", "G-FUNK", "CHOPPED AND SCREWED"].map(super::title), ["UK Drill", "G-FUNK", "Chopped And Screwed"]);
    }
}
