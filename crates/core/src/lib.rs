//! Everything the deck knows that needs neither a window nor a network.

pub mod audio;
pub mod band;
pub mod beat;
pub mod board;
pub mod cast;
pub mod console;
pub mod files;
pub mod fx;
mod gear;
pub mod hear;
pub mod jury;
pub mod kit;
pub mod ledger;
pub mod library;
pub mod limits;
pub mod listen;
pub mod live;
pub mod meter;
pub mod mine;
pub mod mood;
pub mod music;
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
pub mod rudiments;
pub mod shelf;
pub mod song;
pub mod touch;
pub mod tracks;
pub mod words;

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
