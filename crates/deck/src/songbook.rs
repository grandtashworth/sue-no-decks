//! The songbook's files: chord charts and guitar tabs, sorted by who they are by, with one list of all
//! of them so that the page needn't read twenty thousand files. Whatever is sorted is copied: the
//! person's own files stay where they are.

use decks_core::{Fault, files};
use decks_score::{chart, gp};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

pub const LIST: &str = "SONGS.tsv";

/// A song in the list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub title: String,
    pub artist: String,
    pub file: PathBuf,
    /// A chart has a key. A tab says how many parts it has.
    pub facts: String,
    pub tab: bool,
}

impl Entry {
    /// What is searched, in small letters.
    pub fn words(&self) -> String {
        format!("{} {}", self.title, self.artist).to_lowercase()
    }
}

/// Files that can be songs, below these folders.
fn all(roots: &[PathBuf], most: usize) -> Vec<PathBuf> {
    let mut dirs: Vec<(PathBuf, usize)> = roots.iter().map(|r| (r.clone(), 0)).collect();
    let (mut out, mut seen) = (vec![], 0);
    while let Some((dir, deep)) = dirs.pop() {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            seen += 1;
            if seen > most {
                return out;
            }
            let p = e.path();
            if p.is_dir() {
                if deep < 6 && !e.file_name().to_string_lossy().starts_with('.') {
                    dirs.push((p, deep + 1));
                }
            } else if tab(&p).is_some() {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

/// Whether it is a tab, or a chart, or neither, by its name.
pub fn tab(p: &Path) -> Option<bool> {
    let end = p.extension()?.to_string_lossy().to_lowercase();
    match end.as_str() {
        "gtp" | "gp3" | "gp4" => Some(true),
        _ if end.len() == 3 && (end.starts_with("sg") || end.starts_with("mg")) => Some(false),
        _ => None,
    }
}

fn bytes(p: &Path) -> Option<Vec<u8>> {
    std::fs::metadata(p).is_ok_and(|m| m.len() < 8_000_000).then(|| std::fs::read(p).ok()).flatten()
}

/// "Haydn, Joseph" and "Beatles (The)" as they are said.
fn said(name: &str) -> String {
    let n = name.trim().trim_matches(['-', '_']).replace('_', " ");
    let n = n.strip_suffix("(The)").map_or(n.clone(), |n| format!("The {}", n.trim()));
    match n.split_once(", ") {
        Some((a, b)) if !a.contains(' ') && !b.contains(',') && b.split(' ').count() < 4 => format!("{b} {a}"),
        _ => n,
    }
}

/// The same for "Goldman Jean-Jacques" and "Jean-Jacques Goldman".
fn same(artist: &str) -> String {
    let small = artist.to_lowercase();
    let mut w: Vec<&str> = small.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && *w != "the" && *w != "and").collect();
    w.sort_unstable();
    w.join(" ")
}

/// One letter more, less or different.
fn slip(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let from = a.iter().zip(&b).take_while(|c| c.0 == c.1).count();
    let to = a.iter().rev().zip(b.iter().rev()).take_while(|c| c.0 == c.1).count();
    a.len().abs_diff(b.len()) < 2 && from + to + 1 >= a.len().max(b.len())
}

/// Who every song is by, the same for every way to write the name. Somebody with a long name and few songs
/// whose name is one letter away from somebody with many is a slip of the pen.
pub fn whose(all: &[Entry]) -> Vec<String> {
    let mut keys: Vec<String> = all.iter().map(|e| same(&e.artist)).collect();
    let mut many: HashMap<String, usize> = HashMap::new();
    keys.iter().for_each(|k| *many.entry(k.clone()).or_default() += 1);
    let mut near: HashMap<char, Vec<(&String, usize)>> = HashMap::new();
    many.iter().filter(|k| k.0.len() > 8).for_each(|(k, n)| near.entry(k.chars().next().unwrap_or(' ')).or_default().push((k, *n)));
    let mut meant: HashMap<String, String> = HashMap::new();
    for l in near.values() {
        for (k, n) in l {
            // A number is another band, not a slip.
            let own = |x: &str| x.chars().filter(char::is_ascii_digit).collect::<String>();
            let best = l.iter().filter(|o| o.1 >= n * 3 && own(o.0) == own(k) && slip(k, o.0)).max_by_key(|o| (o.1, o.0));
            if let Some(o) = best {
                meant.insert((*k).clone(), o.0.clone());
            }
        }
    }
    keys.iter_mut().for_each(|k| {
        while let Some(m) = meant.get(k) {
            k.clone_from(m);
        }
    });
    keys
}

/// Names that say nothing.
fn nobody(a: &str) -> bool {
    let a = a.trim().to_lowercase();
    a.len() < 2
        || a.starts_with("http")
        || a.contains("www.")
        || a.contains('@')
        || ["unknown", "various", "traditional", "anonymous", "tabs", "music"].contains(&a.as_str())
        || a.chars().filter(|c| c.is_alphabetic()).count() < 2
}

/// Who a tab is by and what it is called: its file name says it best, then the file, then its folder.
fn named(p: &Path, inside: (&str, &str)) -> (String, String) {
    let stem = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    // The same song a second time is "Name (2)".
    let bare = match stem.rsplit_once(" (") {
        Some((a, n)) if n.strip_suffix(')').is_some_and(|n| n.parse::<u8>().is_ok()) => a.to_string(),
        _ => stem,
    };
    if let Some((a, t)) = bare.split_once(" - ").filter(|x| !nobody(x.0) && !x.1.trim().is_empty()) {
        return (said(a), t.trim().into());
    }
    let folder = p.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy().into_owned();
    let artist = if !nobody(inside.1) {
        said(inside.1.split(" - ").next().unwrap_or_default())
    } else if nobody(&folder) {
        String::new()
    } else {
        said(&folder)
    };
    (artist, if inside.0.trim().is_empty() { bare.replace('_', " ") } else { inside.0.trim().into() })
}

/// A file, and what `one` found in it.
type Read = (PathBuf, Option<(Entry, usize, u64)>);

/// Reads one file. The number says how full it is: of two with one name the fuller is first.
fn one(p: &Path) -> Option<(Entry, usize, u64)> {
    let b = bytes(p)?;
    let mut h = DefaultHasher::new();
    b.hash(&mut h);
    let stem = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    if tab(p)? {
        let t = gp::read(&b)?;
        let (artist, title) = named(p, (&t.title, &t.artist));
        let (n, notes) = t.full();
        (notes > 0).then(|| {
            (Entry { title, artist, file: p.into(), facts: format!("{n} PART{}", if n == 1 { "" } else { "S" }), tab: true }, notes, h.finish())
        })
    } else {
        let c = chart::read(&b)?;
        let title = if c.title.is_empty() { stem } else { c.title.clone() };
        let facts = format!("{}{}", c.key_name(), if c.tune.is_empty() { "" } else { ", TUNE" });
        Some((Entry { title, artist: String::new(), file: p.into(), facts, tab: false }, c.tune.len(), h.finish()))
    }
}

/// Reads them all, on half of the processor, without exact copies. Also those that can't be read.
fn read(files: &[PathBuf]) -> (Vec<(Entry, usize)>, Vec<PathBuf>) {
    let many = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).max(1);
    let parts: Vec<Vec<Read>> = std::thread::scope(|s| {
        let all: Vec<_> =
            files.chunks(files.len().div_ceil(many).max(1)).map(|c| s.spawn(move || c.iter().map(|p| (p.clone(), one(p))).collect())).collect();
        all.into_iter().filter_map(|t| t.join().ok()).collect()
    });
    let (mut out, mut bad, mut had) = (vec![], vec![], HashSet::new());
    for (p, r) in parts.into_iter().flatten() {
        match r {
            None => bad.push(p),
            Some((e, n, h)) if had.insert(h) => out.push((e, n)),
            Some(_) => {}
        }
    }
    (out, bad)
}

fn order(all: &mut [(Entry, usize)]) {
    all.sort_by_cached_key(|(e, n)| (e.title.to_lowercase(), e.artist.to_lowercase(), e.tab, std::cmp::Reverse(*n)));
}

/// What the page shows: the sorted songbook, and whatever is in the project.
pub fn look(book: &Path, project: Option<&Path>) -> Vec<Entry> {
    let mut all_of = list(book);
    if all_of.is_empty() {
        all_of = read(&all(&[book.into()], 60_000)).0.into_iter().map(|e| e.0).collect();
    }
    let mine = project.map(|p| read(&all(&[p.into()], 40_000)).0).unwrap_or_default();
    let mut out: Vec<(Entry, usize)> = all_of.into_iter().map(|e| (e, 0)).chain(mine).collect();
    order(&mut out);
    out.into_iter().map(|e| e.0).collect()
}

fn list(book: &Path) -> Vec<Entry> {
    let text = std::fs::read_to_string(book.join(LIST)).unwrap_or_default();
    let entry = |l: &str| {
        let mut w = l.split('\t');
        let (file, title, artist, facts) = (w.next()?, w.next()?, w.next()?, w.next()?);
        let file = book.join(file);
        Some(Entry { title: title.into(), artist: artist.into(), facts: facts.into(), tab: tab(&file)?, file })
    };
    text.lines().filter_map(entry).collect()
}

fn letter(name: &str) -> String {
    let n = name.strip_prefix("The ").unwrap_or(name);
    let c = n.chars().find(|c| c.is_alphanumeric()).unwrap_or('0');
    let c = match c.to_lowercase().next().unwrap_or(c) {
        'à' | 'á' | 'â' | 'ä' | 'å' => 'a',
        'ç' => 'c',
        'è'..='ë' => 'e',
        'ì'..='ï' => 'i',
        'ñ' => 'n',
        'ò'..='ö' | 'ø' => 'o',
        'ù'..='ü' => 'u',
        c => c,
    };
    if c.is_ascii_alphabetic() { c.to_ascii_uppercase().to_string() } else { "0-9".into() }
}

/// `sue-no-decks songbook FROM.. TO [--execute]`
pub fn command(args: &[String]) -> Result<(), Fault> {
    let how = "sue-no-decks songbook FOLDER.. TO [--execute]\nSorts chord charts (Band-in-a-Box) and tabs (Guitar Pro 1 to 4) into the folder TO. Without --execute it only says what it would do.";
    let go = args.iter().any(|a| a == "--execute");
    let mut from: Vec<PathBuf> = args.iter().filter(|a| *a != "--execute").map(PathBuf::from).collect();
    let to = from.pop().filter(|_| !from.is_empty()).ok_or_else(|| Fault::deck(how))?;
    if let Some(f) = from.iter().find(|f| !f.is_dir()) {
        return Err(Fault::deck(format!("There is no folder {}", f.display())));
    }
    if to.exists() && std::fs::read_dir(&to).map_err(Fault::deck)?.next().is_some() {
        return Err(Fault::deck(format!("{} has something in it already. Pick a new folder", to.display())));
    }
    let files = all(&from, usize::MAX);
    let (mut songs, bad) = read(&files);
    // One spelling for everyone: the one that is used most.
    let mut spelt: HashMap<String, BTreeMap<String, usize>> = HashMap::new();
    for (e, _) in songs.iter().filter(|e| e.0.tab) {
        *spelt.entry(same(&e.artist)).or_default().entry(e.artist.clone()).or_default() += 1;
    }
    let shouts = |s: &str| s.len() > 4 && !s.chars().any(char::is_lowercase);
    for (e, _) in songs.iter_mut().filter(|e| e.0.tab && !e.0.artist.is_empty()) {
        if let Some(best) = spelt.get(&same(&e.artist)).and_then(|s| s.iter().max_by_key(|(n, k)| (!shouts(n), **k))) {
            e.artist.clone_from(best.0);
        }
    }
    order(&mut songs);
    let clean = |t: &str, else_: &str| {
        let t: String = files::safe_name(t).chars().take(80).collect();
        let t = t.trim().trim_matches('.').trim().to_string();
        if t.is_empty() { else_.to_string() } else { t }
    };
    let flat = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    let (mut had, mut lines, mut plan) = (HashSet::new(), String::new(), vec![]);
    for (e, _) in &songs {
        let dir = if e.tab {
            let who = clean(&e.artist, "Nobody Named");
            PathBuf::from("tabs").join(if e.artist.is_empty() { "0-9".into() } else { letter(&who) }).join(who)
        } else {
            PathBuf::from("charts").join(letter(&e.title))
        };
        let (name, end) = (clean(&e.title, "Untitled"), e.file.extension().unwrap_or_default().to_string_lossy().to_lowercase());
        let place = (1..)
            .map(|n| dir.join(if n == 1 { format!("{name}.{end}") } else { format!("{name} ({n}).{end}") }))
            .find(|p| had.insert(p.to_string_lossy().to_lowercase()))
            .unwrap_or_default();
        lines += &format!("{}\t{}\t{}\t{}\n", place.display(), flat(&e.title), flat(&e.artist), e.facts);
        plan.push((e.file.clone(), to.join(place)));
    }
    let tabs = songs.iter().filter(|e| e.0.tab).count();
    let who = songs.iter().filter(|e| e.0.tab).map(|e| &e.0.artist).collect::<HashSet<_>>().len();
    println!(
        "{} files: {tabs} tabs by {who} artists and {} charts, {} exact copies left out, {} that can't be read",
        files.len(),
        songs.len() - tabs,
        files.len() - songs.len() - bad.len(),
        bad.len()
    );
    bad.iter().for_each(|b| println!("NOT READ {}", b.display()));
    if !go {
        plan.iter().step_by((plan.len() / 40).max(1)).for_each(|(a, b)| println!("{} -> {}", a.display(), b.display()));
        println!("Nothing was changed. Do it with --execute");
        return Ok(());
    }
    for (a, b) in &plan {
        std::fs::create_dir_all(b.parent().unwrap_or(&to)).map_err(Fault::deck)?;
        // The same file under another name costs no room. On another disk it has to be a copy.
        std::fs::hard_link(a, b).or_else(|_| std::fs::copy(a, b).map(|_| ())).map_err(|e| Fault::deck(format!("{}: {e}", b.display())))?;
    }
    decks_core::write_file(&to.join(LIST), lines.as_bytes(), false).map_err(Fault::deck)?;
    println!("Sorted into {}", to.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slip_of_the_pen_is_the_same_artist() {
        let by = |a: &str, n| vec![Entry { artist: a.into(), ..Entry::default() }; n];
        let all = [by("Stevie Ray Vaughan", 6), by("Stevi Ray Vaughan", 1), by("Vaughan, Stevie Ray", 1), by("Black Flag", 4), by("Black Flat", 3)]
            .concat();
        let w = whose(&all);
        assert!(w[..8].iter().all(|x| *x == w[0]), "{w:?}");
        assert_ne!(w[8], w[14], "both have several songs, so both are somebody");
        assert!(slip("abcd", "abd") && slip("abcd", "abxd") && slip("aab", "ab") && !slip("abcd", "abdc") && !slip("abcd", "ab"));
        let two = whose(&[by("Alternative Competition 3", 9), by("Alternative Competition 4", 1)].concat());
        assert_ne!(two[0], two[9]);
    }

    #[test]
    fn names_are_understood() {
        assert_eq!(said("Haydn, Joseph"), "Joseph Haydn");
        assert_eq!(said("Beatles (The)"), "The Beatles");
        assert_eq!(said("Crosby, Stills, Nash & Young"), "Crosby, Stills, Nash & Young");
        assert_eq!(same("Goldman Jean-Jacques"), same("Jean-Jacques GOLDMAN"));
        let n = |p: &str, t, a| named(Path::new(p), (t, a));
        assert_eq!(n("x/Haydn, Joseph - Romanze (2).gp4", "?", "me"), ("Joseph Haydn".into(), "Romanze".into()));
        assert_eq!(n("Bon Jovi/Always.gtp", "", ""), ("Bon Jovi".into(), "Always".into()));
        assert_eq!(n("x/always_ver2.gtp", "Always", "Bon Jovi"), ("Bon Jovi".into(), "Always".into()));
        assert_eq!((letter("The Beatles"), letter("Étienne"), letter("50 Cent")), ("B".into(), "E".into(), "0-9".into()));
    }

    #[test]
    fn songs_are_sorted_into_a_new_folder_only() {
        let root = std::env::temp_dir().join(format!("decks-book-{}", std::process::id()));
        let from = root.join("from");
        std::fs::create_dir_all(&from).unwrap();
        for n in ["A - Same.gp3", "B - Broken.gp4", "note.txt"] {
            std::fs::write(from.join(n), b"nothing").unwrap();
        }
        let to = root.join("to");
        let args = |x: &str| {
            [from.display().to_string(), to.display().to_string(), x.to_string()].map(|s| s).into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>()
        };
        command(&args("")).unwrap();
        assert!(!to.exists(), "a dry run writes nothing");
        command(&args("--execute")).unwrap();
        assert_eq!(std::fs::read_to_string(to.join(LIST)).unwrap(), "");
        assert_eq!(std::fs::read_dir(&from).unwrap().count(), 3);
        assert!(command(&args("--execute")).is_err(), "it isn't empty now");
        std::fs::write(to.join(LIST), "tabs/B/x/y.gp3\tY\tX\t2 PARTS\ncharts/A/b.mg1\tB\t\tC MAJOR\n").unwrap();
        let all = look(&to, None);
        assert_eq!((all.len(), all[0].title.as_str(), all[1].tab), (2, "B", true));
        std::fs::remove_dir_all(root).unwrap();
    }
}
