//! The dotfile that makes a folder a deck project, and the person's own settings.

use crate::{Fault, audio::Voice, write_file};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const DOTFILE: &str = ".sue-no-decks.toml";

/// A window size, and the screen it was worked out for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Window {
    pub width: u32,
    pub height: u32,
    pub screen_width: u32,
    pub screen_height: u32,
}

impl Window {
    /// Three quarters of the screen each way.
    pub fn for_screen(w: u32, h: u32) -> Self {
        Window { width: w * 3 / 4, height: h * 3 / 4, screen_width: w, screen_height: h }
    }

    /// The saved size if it was made on this screen, otherwise a fresh one.
    pub fn choose(saved: Option<Window>, w: u32, h: u32) -> Self {
        match saved {
            Some(s) if (s.screen_width, s.screen_height) == (w, h) && s.width >= 480 && s.height >= 270 => {
                Window { width: s.width.min(w), height: s.height.min(h), ..s }
            }
            _ => Window::for_screen(w, h),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub title: String,
    pub script: String,
    /// Style words typed by hand, after the ones picked on the board.
    pub style: String,
    /// What should be different about a song.
    pub wish: String,
    /// The layers of the sound: a word each, with another in front of it or not.
    pub tags: Vec<String>,
    /// What Claude writes the words from.
    pub ideas: Vec<String>,
    /// What the song should do without.
    pub avoid: Vec<String>,
    /// Words Suno gets in another spelling: the real one, then Suno's.
    pub respell: Vec<(String, String)>,
    pub mic: String,
    /// 0 is channels 1 and 2 in stereo; anything else is that one channel.
    pub mic_channel: usize,
    /// Where Claude works, when that isn't this folder.
    pub claude: Option<PathBuf>,
    pub deck_a: Option<PathBuf>,
    pub deck_b: Option<PathBuf>,
    pub window: Option<Window>,
    pub voice: Voice,
    /// The song being built.
    pub song: crate::song::Song,
}

#[derive(Clone, Debug)]
pub struct Project {
    pub root: PathBuf,
    pub prefs: Prefs,
}

impl Project {
    /// `None` when the folder has no dotfile: ask before making one.
    pub fn open(root: &Path) -> Result<Option<Project>, Fault> {
        let file = root.join(DOTFILE);
        let text = match std::fs::read_to_string(&file) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(Fault::deck(format!("Can't read {}: {e}", file.display()))),
        };
        let prefs = toml::from_str(&text).map_err(|e| Fault::deck(format!("{} is damaged, so it was left alone: {e}", file.display())))?;
        Ok(Some(Project { root: root.to_path_buf(), prefs }))
    }

    pub fn create(root: &Path) -> Result<Project, Fault> {
        if let Some(p) = Project::open(root)? {
            return Ok(p);
        }
        let p = Project { root: root.to_path_buf(), prefs: Prefs::default() };
        p.save()?;
        Ok(p)
    }

    pub fn save(&self) -> Result<(), Fault> {
        let text = toml::to_string_pretty(&self.prefs).map_err(Fault::deck)?;
        let text = format!("# Sue-No-Decks: this folder is a deck project. The deck rewrites this file.\n\n{text}");
        let file = self.root.join(DOTFILE);
        write_file(&file, text.as_bytes(), false).map_err(|e| Fault::deck(format!("Can't save {}: {e}", file.display())))
    }

    /// The nearest folder at or above `from` with a dotfile.
    pub fn find(from: &Path) -> Option<PathBuf> {
        from.ancestors().find(|d| d.join(DOTFILE).is_file()).map(Path::to_path_buf)
    }

    pub fn name(&self) -> String {
        self.root.file_name().map_or_else(|| "/".into(), |n| n.to_string_lossy().into_owned())
    }

    /// Where recordings and saved edits go.
    pub fn take(&self, kind: &str) -> PathBuf {
        let stamp = chrono::Local::now().format("%Y-%m-%d_%H%M%S%.3f");
        self.root.join("takes").join(format!("{stamp}_{kind}.wav"))
    }
}

/// `~/.config/sue-no-decks/config.toml`
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Keep the Suno sign-in somewhere other than beside this file.
    pub credentials: Option<PathBuf>,
    /// How many of ten steps the desk was turned down.
    pub quieter: u8,
    /// BUILD A SONG with all its keys and dials.
    pub more: bool,
    /// Who makes a new song: this computer, Claude or Suno. And from 0 to 10 how wild it is.
    pub maker: u8,
    pub wild: Option<u8>,
    /// THIS COMPUTER: the band at once, and not a whole recording that takes minutes.
    pub at_once: bool,
    /// How many seconds a recording lasts, whose sound it gets, and how many seconds of work a second of it takes.
    pub song_long: Option<u16>,
    pub song_like: Option<String>,
    pub pace: Option<f32>,
    /// Where the singer comes from, by the name in `voices`, and who sings.
    pub song_voice: Option<String>,
    pub singer: u8,
    /// The slower player with the clearer sound, and its own pace.
    pub fine: bool,
    pub pace_fine: Option<f32>,
    pub window: Option<Window>,
    pub recent: Vec<PathBuf>,
    /// The person's own collection of music.
    pub music: Option<crate::music::Place>,
}

impl Config {
    pub fn path() -> PathBuf {
        crate::config_dir().join("config.toml")
    }

    pub fn load() -> Result<Config, Fault> {
        match std::fs::read_to_string(Self::path()) {
            Ok(t) => toml::from_str(&t).map_err(|e| Fault::deck(format!("{}: {e}", Self::path().display()))),
            Err(_) => Ok(Config::default()),
        }
    }

    pub fn save(&self) -> Result<(), Fault> {
        let text = toml::to_string_pretty(self).map_err(Fault::deck)?;
        write_file(&Self::path(), text.as_bytes(), false).map_err(Fault::deck)
    }

    pub fn remember(&mut self, root: &Path) {
        self.recent.retain(|r| r != root);
        self.recent.insert(0, root.to_path_buf());
        self.recent.truncate(8);
    }

    pub fn credentials(&self) -> PathBuf {
        self.credentials.clone().unwrap_or_else(|| crate::config_dir().join("credentials.json"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_quarters_until_the_person_changes_it() {
        assert_eq!(Window::choose(None, 3840, 2160), Window::for_screen(3840, 2160));
        let mine = Window { width: 1000, height: 700, screen_width: 3840, screen_height: 2160 };
        assert_eq!(Window::choose(Some(mine), 3840, 2160), mine);
        assert_eq!(Window::choose(Some(mine), 1920, 1080).width, 1440, "another screen starts again");
    }

    #[test]
    fn a_folder_without_a_dotfile_is_not_a_project() {
        let dir = std::env::temp_dir().join(format!("decks-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("inner")).unwrap();
        assert!(Project::open(&dir).unwrap().is_none());
        let mut p = Project::create(&dir).unwrap();
        p.prefs.script = "[Verse]\nRust \"and\" rain".into();
        p.save().unwrap();
        assert_eq!(Project::open(&dir).unwrap().unwrap().prefs, p.prefs);
        assert_eq!(Project::find(&dir.join("inner")), Some(dir.clone()));
        std::fs::write(dir.join(DOTFILE), "title = [").unwrap();
        assert!(Project::create(&dir).is_err(), "a damaged file is never overwritten");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
