//! What is in a folder, for the file list on the desk.

use crate::Fault;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Folder,
    /// Something a deck can load.
    Sound,
    /// Tab, notation or MIDI: another program opens it.
    Score,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub kind: Kind,
    pub bytes: u64,
}

/// Every file the desk can take the sound of. The second row is read by ffmpeg, and so is Opus in any of them.
pub const SOUNDS: [&str; 37] = [
    "wav", "mp3", "flac", "ogg", "m4a", "aac", "aif", "aiff", //
    "opus", "oga", "wma", "webm", "mka", "m4b", "caf", "au", "snd", "ape", "wv", "mpc", "tta", "ac3", "eac3", "dts", "amr", "mp2", "w64", "mp4",
    "m4v", "mov", "mkv", "avi", "mpg", "mpeg", "wmv", "flv", "3gp",
];

pub fn kind(path: &Path) -> Option<Kind> {
    let e = path.extension()?.to_str()?.to_lowercase();
    match e.as_str() {
        e if SOUNDS.contains(&e) => Some(Kind::Sound),
        "gp" | "gp3" | "gp4" | "gp5" | "gpx" | "tg" | "ptb" | "mid" | "midi" | "musicxml" | "mxl" | "mscz" | "mscx" | "pdf" => Some(Kind::Score),
        _ => None,
    }
}

impl Entry {
    /// The word shown beside it.
    pub fn label(&self) -> &'static str {
        let e = self.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        match (self.kind, e.as_str()) {
            (Kind::Folder, _) => "DIR",
            (_, "wav") => "WAV",
            (_, "mp3") => "MP3",
            (_, "flac") => "FLAC",
            (_, "ogg") => "OGG",
            (_, "m4a" | "aac") => "M4A",
            (_, "aif" | "aiff") => "AIFF",
            (_, "opus") => "OPUS",
            (_, "wma") => "WMA",
            (_, "mp4" | "m4v" | "mov" | "mkv" | "avi" | "mpg" | "mpeg" | "wmv" | "flv" | "3gp" | "webm") => "FILM",
            (Kind::Sound, _) => "SND",
            (_, "mid" | "midi") => "MIDI",
            (_, "musicxml" | "mxl" | "mscz" | "mscx" | "pdf") => "NOTE",
            _ => "TAB",
        }
    }

    pub fn size(&self) -> String {
        match self.bytes {
            _ if self.kind == Kind::Folder => String::new(),
            b if b >= 10 << 20 => format!("{} MB", b >> 20),
            b if b >= 1 << 20 => format!("{:.1} MB", b as f64 / f64::from(1 << 20)),
            b => format!("{} KB", b.div_ceil(1024)),
        }
    }
}

/// Folders first, then everything the desk or a music program can open. Hidden files stay hidden.
pub fn list(dir: &Path) -> Result<Vec<Entry>, Fault> {
    let all = std::fs::read_dir(dir).map_err(|e| Fault::deck(format!("Can't open {}: {e}", dir.display())))?;
    let mut out: Vec<Entry> = all
        .flatten()
        .filter_map(|f| {
            let (name, path) = (f.file_name().to_string_lossy().into_owned(), f.path());
            // Follows links, so a linked folder is a folder.
            let about = std::fs::metadata(&path).ok()?;
            let kind = if about.is_dir() { Kind::Folder } else { kind(&path)? };
            (!name.starts_with('.')).then_some(Entry { name, path, kind, bytes: about.len() })
        })
        .collect();
    out.sort_by_cached_key(|e| (e.kind != Kind::Folder, natural(&e.name)));
    Ok(out)
}

/// So that "2" comes before "10".
fn natural(name: &str) -> Vec<(u64, String)> {
    let mut out = vec![(0u64, String::new())];
    let mut digits = false;
    for c in name.to_lowercase().chars() {
        let d = c.is_ascii_digit();
        if d && !digits {
            out.push((0, String::new()));
        }
        digits = d;
        let last = out.last_mut().expect("never empty");
        match c.to_digit(10) {
            Some(n) => last.0 = last.0.saturating_mul(10).saturating_add(n.into()),
            None => last.1.push(c),
        }
    }
    out
}

/// A name a file can have on any system.
pub fn safe_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { '_' } else { c }).take(80).collect();
    let s = s.trim().trim_start_matches('.').trim_end_matches('.').to_string();
    if s.is_empty() { "untitled".into() } else { s }
}

/// This path, or the next free one: nothing is ever written over.
pub fn free(dir: &Path, stem: &str, end: &str) -> PathBuf {
    let first = dir.join(format!("{stem}{end}"));
    std::iter::once(first).chain((2..).map(|i| dir.join(format!("{stem} {i}{end}")))).find(|p| !p.exists()).expect("numbers don't run out")
}

#[test]
fn folders_come_first_and_nothing_is_written_over() {
    let dir = std::env::temp_dir().join(format!("decks-files-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("Zed")).unwrap();
    for f in ["10 Ten.flac", "2 Two.MP3", "notes.txt", ".hidden.wav", "song.gp5"] {
        std::fs::write(dir.join(f), b"x").unwrap();
    }
    let got = list(&dir).unwrap();
    assert_eq!(
        got.iter().map(|e| (e.name.as_str(), e.label())).collect::<Vec<_>>(),
        [("Zed", "DIR"), ("2 Two.MP3", "MP3"), ("10 Ten.flac", "FLAC"), ("song.gp5", "TAB")]
    );
    assert_eq!(free(&dir, "2 Two", ".MP3"), dir.join("2 Two 2.MP3"));
    assert_eq!(safe_name("../a/b: \"c\"?"), "_a_b_ _c__");
    std::fs::remove_dir_all(dir).unwrap();
}
