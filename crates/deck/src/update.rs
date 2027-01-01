//! Notices that the program on the disk isn't the one that runs any more, and says so once. It never
//! restarts anything: somebody may be in the middle of a song.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::SystemTime;

type Stamp = (SystemTime, u64);

#[derive(Default)]
pub struct Update {
    /// Where it was started from. Asked at the start: once it is replaced, Linux gives another name.
    file: Option<PathBuf>,
    was: Option<Stamp>,
    /// The one that was last told about.
    told: Option<Stamp>,
    /// What to tell, until it is dismissed.
    pub ready: Option<String>,
}

fn stamp(p: &Path) -> Option<Stamp> {
    let m = std::fs::metadata(p).ok()?;
    Some((m.modified().ok()?, m.len()))
}

impl Update {
    pub fn new() -> Update {
        Self::of(std::env::current_exe().ok())
    }

    fn of(file: Option<PathBuf>) -> Update {
        let was = file.as_deref().and_then(stamp);
        Update { file, was, told: was, ready: None }
    }

    /// Another program is in its place, and nobody was told about that one yet.
    pub fn look(&mut self) -> Option<PathBuf> {
        let file = self.file.clone()?;
        // While it is being replaced there may be nothing.
        let now = stamp(&file)?;
        if self.was.is_none() || Some(now) == self.told {
            return None;
        }
        self.told = Some(now);
        self.ready = None;
        (Some(now) != self.was).then_some(file)
    }
}

/// What the new one says it is, or nothing if it has the same number or doesn't say.
pub fn number(file: &Path) -> String {
    let out = Command::new(file).arg("--version").stdin(Stdio::null()).stderr(Stdio::null()).output();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let n = text.rsplit(' ').next().unwrap_or("");
    let good = !n.is_empty() && n.len() < 16 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    if good && n != env!("CARGO_PKG_VERSION") { n.into() } else { String::new() }
}

#[test]
fn a_new_program_is_told_about_once() {
    let dir = std::env::temp_dir().join(format!("decks-update-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("program");
    std::fs::write(&file, "one").unwrap();
    let mut u = Update::of(Some(file.clone()));
    assert_eq!(u.look(), None);
    std::fs::remove_file(&file).unwrap();
    assert_eq!(u.look(), None, "in the middle of being replaced");
    std::fs::write(&file, "another").unwrap();
    assert_eq!(u.look(), Some(file.clone()));
    assert_eq!(u.look(), None, "once is enough");
    std::fs::write(&file, "and yet another").unwrap();
    assert_eq!(u.look(), Some(file));
    std::fs::remove_dir_all(dir).unwrap();
}
