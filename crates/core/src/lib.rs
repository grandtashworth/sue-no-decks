//! Everything the deck knows that needs neither a window nor a network.

pub mod audio;
pub mod band;
pub mod beat;
pub mod beats;
pub mod board;
pub mod cast;
pub mod console;
pub mod files;
pub mod fx;
mod gear;
pub mod gm;
pub mod hear;
pub mod jam;
pub mod jury;
pub mod kit;
pub mod ledger;
pub mod library;
pub mod likeness;
pub mod limits;
pub mod listen;
pub mod live;
pub mod meter;
pub mod mine;
pub mod mood;
pub mod moves;
pub mod music;
pub mod noise;
pub mod patch;
pub mod pattern;
pub mod pedals;
pub mod pressure;
pub mod price;
pub mod project;
pub mod real;
pub mod recipe;
pub mod replay;
pub mod rewrite;
pub mod ring;
pub mod rolo;
pub mod rudiments;
pub mod shelf;
pub mod song;
pub mod stereo;
pub mod stretches;
pub mod touch;
pub mod tracks;
pub mod voices;
pub mod vox;
pub mod words;
pub mod write;

pub use console::{Entry, Fault, Level, Origin};

use std::path::{Path, PathBuf};

fn base(var: &str, fallback: &str) -> PathBuf {
    match std::env::var_os(var).map(PathBuf::from) {
        Some(p) if p.is_absolute() => p,
        _ => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(fallback),
    }
    .join("sue-no-decks")
}

/// Settings that belong to the person, not to a project.
pub fn config_dir() -> PathBuf {
    base("XDG_CONFIG_HOME", ".config")
}

/// What the deck has seen: the ledger and Claude's last known limits.
pub fn state_dir() -> PathBuf {
    base("XDG_STATE_HOME", ".local/state")
}

/// The song library: the catalogue, and the sound of downloaded songs.
pub fn data_dir() -> PathBuf {
    base("XDG_DATA_HOME", ".local/share")
}

/// What came with the program: `share` or `lib` beside the `bin` it is in. So the whole tree can stand
/// anywhere, in /usr as well as on a stick.
pub fn came_with(kind: &str, name: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let there = exe.parent()?.parent()?.join(kind).join("sue-no-decks").join(name);
    there.exists().then_some(there)
}

/// The person's own, or else what came with the program.
pub fn shared(name: &str) -> PathBuf {
    let own = data_dir().join(name);
    if own.exists() { own } else { came_with("share", name).unwrap_or(own) }
}

/// Write beside the file and swap it in, so a crash never leaves half a file.
/// `private` makes it readable by the owner only, from the first byte.
pub fn write_file(path: &Path, bytes: &[u8], private: bool) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.part", std::process::id()));
    let part = path.with_file_name(name);
    let mut open = std::fs::OpenOptions::new();
    open.write(true).create(true).truncate(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt;
        open.mode(0o600);
    }
    let mut file = open.open(&part)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    std::fs::rename(&part, path)
}
