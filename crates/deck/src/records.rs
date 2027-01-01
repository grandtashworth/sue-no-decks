//! MY RECORDS: the person's whole collection, and the Brennan it lives on. Find a record, hear it here or let
//! the Brennan play it, and have the desk learn how a band sounds from all it has of them.

use crate::app::{Act, App, Event};
use crate::pages::Page;
use decks_core::audio::Clip;
use decks_core::music::Track;
use decks_core::{Fault, Level, Origin, data_dir, files};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

/// Records to learn a band from.
const ENOUGH: usize = 12;
/// Where the Brennan keeps its music, unless it says otherwise.
const ROOT: &str = "/media/hdd1/music";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Re {
    Artist(usize),
    Song(usize),
    /// Into the player of the desk.
    Here,
    /// The Brennan plays it, and what comes after it in the list.
    There,
    Learn,
    Prev,
    Pause,
    Next,
    Loud(bool),
    /// Get the list again.
    Fresh,
}

/// What the Brennan does now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub plays: bool,
    pub volume: i64,
    root: String,
    output: String,
}

pub enum RecordNews {
    Now(Arc<AtomicBool>, Result<Now, Fault>),
    Did(Result<(), Fault>),
    Here(Result<(PathBuf, String, Clip), Fault>),
    /// So many of so many records are here.
    Step(usize, usize),
    Got(Result<PathBuf, Fault>),
    Fresh(Result<Vec<Track>, Fault>),
}

#[derive(Default)]
pub struct Records {
    /// Everybody in the collection, and how many songs there are of each.
    pub artists: Vec<(String, usize)>,
    counted: usize,
    pub who: Option<String>,
    pub songs: Vec<Track>,
    pub song: usize,
    pub down: usize,
    pub left: usize,
    /// None: not asked yet. An error: it doesn't answer.
    pub now: Option<Result<Now, ()>>,
    watch: Option<Arc<AtomicBool>>,
    pub fetching: bool,
    pub got: Option<(usize, usize)>,
    pub renewing: bool,
}

impl Drop for Records {
    fn drop(&mut self) {
        if let Some(w) = &self.watch {
            w.store(true, Relaxed);
        }
    }
}

impl Records {
    pub fn demo(&mut self) {
        let track = |n: usize, title: &str| Track {
            artist: "The Loud Ones".into(),
            album: "Down by the Slipway".into(),
            year: "1971".into(),
            title: title.into(),
            genre: "Rock".into(),
            long: 200.0 + n as f32 * 17.0,
            file: format!("Rock/The Loud Ones/1971 Down by the Slipway/{n:03} - {title}.flac"),
        };
        self.artists = ["The Dockers", "The Loud Ones", "The Slow Ones"].into_iter().zip([31, 104, 12]).map(|(a, n)| (a.into(), n)).collect();
        self.counted = usize::MAX;
        self.who = Some("The Loud Ones".into());
        self.songs =
            ["Rust and Rope", "Harbour Lights", "Nobody Maintains the Lights", "Low Tide"].iter().enumerate().map(|(i, t)| track(i + 1, t)).collect();
        self.now = Some(Ok(Now {
            title: "Low Tide".into(),
            artist: "The Slow Ones".into(),
            album: "Winter".into(),
            plays: true,
            volume: 60,
            ..Now::default()
        }));
    }

    /// The artists the search leaves over.
    pub fn found(&self, search: &str) -> Vec<&(String, usize)> {
        let words: Vec<String> = search.to_lowercase().split_whitespace().map(String::from).collect();
        self.artists.iter().filter(|a| words.iter().all(|w| a.0.to_lowercase().contains(w))).collect()
    }

    fn count(&mut self, all: &[Track]) {
        if self.counted == all.len() || self.counted == usize::MAX {
            return;
        }
        let mut n = std::collections::BTreeMap::<String, (String, usize)>::new();
        for t in all {
            n.entry(short(&t.artist)).or_insert_with(|| (t.artist.clone(), 0)).1 += 1;
        }
        self.artists = n.into_values().filter(|a| !a.0.trim().is_empty()).collect();
        self.counted = all.len();
    }
}

/// The same band with and without a THE, however it is written.
fn short(artist: &str) -> String {
    let key = artist.trim().to_lowercase();
    key.strip_prefix("the ").unwrap_or(&key).to_string()
}

fn now(b: &[u8]) -> Result<Now, Fault> {
    let v: Value = serde_json::from_slice(b).map_err(|_| Fault::line("the Brennan said something this desk doesn't understand"))?;
    let c = &v["current"];
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    // The folder all music is in is what comes before the kind of music and the artist.
    let path = text(&c["path"]);
    let root = path.find("/music/").map_or(String::new(), |i| path[..i + 6].to_string());
    Ok(Now {
        title: text(&c["title"]),
        artist: text(&c["artist"]),
        album: text(&c["album"]),
        plays: v["state"] == "playing",
        volume: v["volume"].as_i64().unwrap_or(0),
        root,
        output: text(&v["output"]),
    })
}

/// For an address: everything but plain letters, digits and what a path has.
fn plain(path: &str) -> String {
    path.bytes().map(|b| if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Where the songs of a band are learned from: long enough, and not from a concert, if there are others.
fn pick(songs: &[Track]) -> Vec<Track> {
    let live = |t: &Track| ["live", "concert", "interview", "demo"].iter().any(|w| format!("{} {}", t.album, t.title).to_lowercase().contains(w));
    let whole: Vec<&Track> = songs.iter().filter(|t| t.long == 0.0 || (100.0..900.0).contains(&t.long)).collect();
    let studio: Vec<&Track> = whole.iter().filter(|t| !live(t)).copied().collect();
    let from = if studio.len() >= 4 { studio } else { whole };
    let n = from.len().min(ENOUGH);
    (0..n).map(|i| from[i * from.len() / n].clone()).collect()
}

/// The file itself, if the collection is on this computer as well, or else a copy from the Brennan.
fn bring(t: &Track, host: &str, root: &str, folder: &Path, into: &Path) -> Result<PathBuf, Fault> {
    let own = folder.join(&t.file);
    if !folder.as_os_str().is_empty() && own.is_file() {
        return Ok(own);
    }
    let end = Path::new(&t.file).extension().map_or("mp3".into(), |e| e.to_string_lossy().into_owned());
    let name = files::safe_name(&format!("{} - {} - {}", t.artist, t.album, t.title));
    let to = into.join(format!("{name}.{end}"));
    if !to.is_file() {
        std::fs::create_dir_all(into).map_err(|e| Fault::deck(format!("{}: {e}", into.display())))?;
        let b = decks_suno::index(&format!("{host}{}", plain(&format!("{root}/{}", t.file))))?;
        decks_core::write_file(&to, &b, false).map_err(Fault::deck)?;
    }
    Ok(to)
}

fn keeps() -> PathBuf {
    data_dir().join("records")
}

impl App {
    fn brennan(&self) -> Option<String> {
        let index = &self.config.music.as_ref()?.index;
        let host = index.find("//").map(|i| i + 2)?;
        let end = index[host..].find('/').map_or(index.len(), |i| host + i);
        Some(index[..end].to_string())
    }

    fn root(&self) -> String {
        match &self.records.now {
            Some(Ok(n)) if !n.root.is_empty() => n.root.clone(),
            _ => ROOT.into(),
        }
    }

    pub fn records_turned(&mut self, page: Page) {
        if let Some(w) = self.records.watch.take() {
            w.store(true, Relaxed);
        }
        if page != Page::Records {
            return;
        }
        self.open_shelves();
        self.count_records();
        let Some(host) = self.brennan().filter(|_| !cfg!(test)) else { return };
        let (stop, post) = (Arc::new(AtomicBool::new(false)), self.post.clone());
        self.records.watch = Some(stop.clone());
        std::thread::spawn(move || {
            while !stop.load(Relaxed) {
                let r = decks_suno::player(&format!("{host}/local-player.bin?action=status"), None).and_then(|b| now(&b));
                let wait = if r.is_ok() { 15 } else { 60 };
                post(Event::Record(RecordNews::Now(stop.clone(), r)));
                for _ in 0..wait {
                    std::thread::sleep(Duration::from_millis(100));
                    if stop.load(Relaxed) {
                        return;
                    }
                }
            }
        });
    }

    pub fn count_records(&mut self) {
        let all = self.apart.all.clone();
        self.records.count(&all);
    }

    /// What is in the list on the right: somebody's songs, or what was searched for.
    pub fn record_list(&self) -> &[Track] {
        if self.records.who.is_some() { &self.records.songs } else { &self.apart.found }
    }

    pub fn record(&self) -> Option<&Track> {
        self.record_list().get(self.records.song)
    }

    /// Something else is searched for.
    pub fn records_sought(&mut self) {
        let r = &mut self.records;
        (r.who, r.song, r.down, r.left) = (None, 0, 0, 0);
    }

    pub fn records_act(&mut self, a: Re) {
        let host = self.brennan();
        match a {
            Re::Artist(i) => {
                let found = self.records.found(&self.apart.search.text);
                let Some((name, _)) = found.get(self.records.left + i).copied().cloned() else { return };
                let same = |t: &&Track| short(&t.artist) == short(&name);
                if self.records.counted != usize::MAX {
                    self.records.songs = self.apart.all.iter().filter(same).cloned().collect();
                    self.records.songs.sort_by(|a, b| (&a.year, &a.file).cmp(&(&b.year, &b.file)));
                }
                (self.records.who, self.records.song, self.records.down) = (Some(name), 0, 0);
            }
            Re::Song(i) => self.records.song = self.records.down + i,
            Re::Here => {
                let (Some(t), false) = (self.record().cloned(), self.records.fetching) else { return };
                let (host, root, folder, post) = (host.unwrap_or_default(), self.root(), self.collection(), self.post.clone());
                self.records.fetching = true;
                std::thread::spawn(move || {
                    let r = bring(&t, &host, &root, &folder, &keeps())
                        .and_then(|p| Ok((p.clone(), format!("{}, {}", t.title, t.artist), Clip::load(&p)?)));
                    post(Event::Record(RecordNews::Here(r)));
                });
            }
            Re::There => {
                let root = self.root();
                let list: Vec<String> = self.record_list().iter().skip(self.records.song).take(60).map(|t| format!("{root}/{}", t.file)).collect();
                if list.is_empty() {
                    return;
                }
                let output = match &self.records.now {
                    Some(Ok(n)) if !n.output.is_empty() => n.output.clone(),
                    _ => "alsa".into(),
                };
                self.ask_brennan("play", Some(json!({ "queue": list, "index": 0, "output": output }).to_string()));
            }
            Re::Learn => {
                let Some(name) = self.records.who.clone().or_else(|| self.record().map(|t| t.artist.clone())) else { return };
                if self.records.got.is_some() {
                    return self.deck_says("It is still fetching records of another band");
                }
                let songs: Vec<Track> = match self.records.who {
                    Some(_) => self.records.songs.clone(),
                    None => self.apart.all.iter().filter(|t| t.artist == name).cloned().collect(),
                };
                let songs = pick(&songs);
                if songs.is_empty() {
                    return self.fault(Fault::deck(format!("There are no whole songs by {name}")));
                }
                let (host, root, folder, post) = (host.unwrap_or_default(), self.root(), self.collection(), self.post.clone());
                self.records.got = Some((0, songs.len()));
                std::thread::spawn(move || {
                    let into = keeps().join("learn").join(files::safe_name(&name));
                    let _ = std::fs::remove_dir_all(&into);
                    let mut why = None;
                    for (i, t) in songs.iter().enumerate() {
                        match bring(t, &host, &root, &folder, &into) {
                            // The one that listens wants them all in one folder.
                            Ok(p) if !p.starts_with(&into) => {
                                let to = into.join(format!("{i:02}.{}", p.extension().unwrap_or_default().to_string_lossy()));
                                let _ = std::fs::create_dir_all(&into);
                                let _ = std::fs::copy(&p, &to);
                            }
                            Ok(_) => {}
                            Err(f) => why = Some(f),
                        }
                        post(Event::Record(RecordNews::Step(i + 1, songs.len())));
                    }
                    // One that is missing doesn't matter, as long as there are some.
                    let some = std::fs::read_dir(&into).is_ok_and(|d| d.count() > 0);
                    post(Event::Record(RecordNews::Got(match why {
                        Some(f) if !some => Err(f),
                        _ => Ok(into),
                    })));
                });
            }
            Re::Prev => self.ask_brennan("prev", None),
            Re::Next => self.ask_brennan("next", None),
            Re::Pause => {
                let plays = matches!(&self.records.now, Some(Ok(n)) if n.plays);
                self.ask_brennan(if plays { "pause" } else { "resume" }, None);
            }
            Re::Loud(up) => {
                let Some(Ok(n)) = &mut self.records.now else { return };
                n.volume = (n.volume + if up { 5 } else { -5 }).clamp(0, 100);
                let to = format!("vol&level={}", n.volume);
                self.ask_brennan(&to, None);
            }
            Re::Fresh => {
                let Some(index) = self.config.music.as_ref().map(|m| m.index.clone()).filter(|i| !i.is_empty()) else { return };
                if std::mem::replace(&mut self.records.renewing, true) {
                    return;
                }
                let post = self.post.clone();
                std::thread::spawn(move || {
                    let r = decks_suno::index(&index)
                        .and_then(|b| decks_core::music::read(&b))
                        .and_then(|all| decks_core::music::keep(&all).map(|()| all));
                    post(Event::Record(RecordNews::Fresh(r)));
                });
            }
        }
    }

    fn collection(&self) -> PathBuf {
        self.config.music.as_ref().map(|m| m.folder.clone()).unwrap_or_default()
    }

    fn ask_brennan(&mut self, what: &str, body: Option<String>) {
        let Some(host) = self.brennan() else { return };
        let (url, post) = (format!("{host}/local-player.bin?action={what}"), self.post.clone());
        std::thread::spawn(move || {
            let r = decks_suno::player(&url, body.as_deref()).and_then(|b| {
                let v: Value = serde_json::from_slice(&b).unwrap_or_default();
                match v["error"].as_str() {
                    Some(e) => Err(Fault::line(format!("the Brennan says: {e}"))),
                    None => Ok(()),
                }
            });
            post(Event::Record(RecordNews::Did(r)));
        });
    }

    pub fn record_news(&mut self, n: RecordNews) {
        let r = &mut self.records;
        match n {
            RecordNews::Now(which, now) => {
                if r.watch.as_ref().is_some_and(|w| Arc::ptr_eq(w, &which)) {
                    r.now = Some(now.map_err(|_| ()));
                }
            }
            RecordNews::Did(Ok(())) => {}
            RecordNews::Did(Err(f)) => self.fault(f),
            RecordNews::Here(got) => {
                r.fetching = false;
                match got {
                    Err(f) => self.fault(f),
                    Ok((path, title, clip)) => {
                        let here = self.page == Page::Records;
                        if here && self.recorder.is_none() {
                            self.player = None;
                        }
                        self.made(&path, title, clip);
                        if here && self.recorder.is_none() {
                            self.play_song();
                        }
                    }
                }
            }
            RecordNews::Step(n, of) => r.got = Some((n, of)),
            RecordNews::Got(got) => {
                r.got = None;
                match got {
                    Err(f) => self.fault(f),
                    Ok(folder) => {
                        self.say(Origin::Deck, Level::Good, "The records are here. Now the desk listens to every player on them, about two minutes");
                        if self.page == Page::Records {
                            self.act(Act::Page(Page::Like));
                        }
                        self.learn_band(folder);
                    }
                }
            }
            RecordNews::Fresh(all) => {
                r.renewing = false;
                match all {
                    Err(f) => self.fault(f),
                    Ok(all) => {
                        self.deck_says(format!("{} songs are in the list now", all.len()));
                        self.apart.all = all.into();
                        self.look_up();
                        self.count_records();
                    }
                }
            }
        }
        self.touch();
    }

    pub fn records_next(&self) -> (usize, String) {
        let r = &self.records;
        if self.config.music.is_none() && r.artists.is_empty() {
            return (
                1,
                "This page is for a Brennan music player. Its address goes in the settings of the desk; Claude can put it there for you.".into(),
            );
        }
        if let Some((n, of)) = r.got {
            return (2, format!("Fetching {n} of {of} records to learn from. You can do something else meanwhile."));
        }
        if r.fetching {
            return (2, "It is on its way to your player..".into());
        }
        match (&r.who, self.record()) {
            (Some(w), _) => (2, format!("Pick a song of {w} and hear it. LEARN THEIR SOUND makes your own songs sound like them.")),
            (None, Some(_)) => (2, "Pick a song and hear it here, or on the Brennan.".into()),
            _ => (1, "Type a name or a song, or press an artist.".into()),
        }
    }
}

/// Copies that were only for learning a band go away when it has listened to them.
pub fn heard(folder: &Path) {
    if folder.starts_with(keeps().join("learn")) {
        let _ = std::fs::remove_dir_all(folder);
    }
}

pub fn about(app: &App, a: Re) -> String {
    let there = "It asks the Brennan at home, not the internet.";
    match a {
        Re::Artist(_) => "All songs you have of them.".into(),
        Re::Song(i) => app.record_list().get(app.records.down + i).map_or(String::new(), |t| format!("{}, from {} {}. Press it, then say where to hear it.", t.title, t.album, t.year)),
        Re::Here => "Gets the song and plays it on this computer. Then TAKE APART, BAND SOUND and all the others can use it. Other people's records are for you to listen to and learn from, not to publish.".into(),
        Re::There => format!("The Brennan plays it, and goes on with the songs below it. {there}"),
        Re::Learn => "The desk fetches a dozen songs of this band, listens to every player on them, and makes a band sound of it. Only numbers are kept. It takes a few minutes, and the band is on BAND SOUND after that.".into(),
        Re::Prev => format!("The song before, on the Brennan. {there}"),
        Re::Pause => format!("Stops the Brennan for a while, or lets it go on. {there}"),
        Re::Next => format!("The next song, on the Brennan. {there}"),
        Re::Loud(up) => format!("Turns the Brennan {}. {there}", if up { "up" } else { "down" }),
        Re::Fresh => "Gets the list of songs from the Brennan again, after you put new records on it.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_brennan_is_understood_and_its_paths_are_safe() {
        let said = br#"{"state":"paused","volume":80,"output":"toslink","current":{"path":"/media/hdd1/music/Rock/A/1.flac","title":"One","artist":"A","album":"B"}}"#;
        let n = now(said).unwrap();
        assert_eq!((n.title.as_str(), n.plays, n.root.as_str(), n.output.as_str()), ("One", false, "/media/hdd1/music", "toslink"));
        assert!(!now(br#"{"state":"stopped","current":null}"#).unwrap().plays);
        assert!(now(b"<html>").is_err());
        assert_eq!(plain("/m/Caf\u{e9} #1?.mp3"), "/m/Caf%C3%A9%20%231%3F.mp3");
    }

    #[test]
    fn a_band_is_learned_from_whole_songs_of_all_its_records() {
        let song = |i: usize, album: &str, long: f32| Track {
            artist: "A".into(),
            album: album.into(),
            year: format!("{}", 1970 + i),
            title: format!("{i}"),
            genre: String::new(),
            long,
            file: format!("{i}.mp3"),
        };
        let mut all: Vec<Track> = (0..40).map(|i| song(i, "Studio", 200.0)).collect();
        all.push(song(50, "Live at the docks", 200.0));
        all.push(song(51, "Studio", 20.0));
        let p = pick(&all);
        assert_eq!(p.len(), ENOUGH);
        assert!(p.iter().all(|t| t.album == "Studio" && t.long > 100.0) && p[ENOUGH - 1].title == "36", "from the first to the last record");
        assert_eq!(pick(&all[40..]).len(), 1, "a concert is better than nothing");
        assert!(pick(&[]).is_empty());
    }

    #[test]
    fn everybody_is_in_the_list_once_and_a_press_shows_their_songs() {
        let mut a = App::new("/nonexistent".into(), Arc::new(|_| {}));
        let t = |artist: &str, title: &str| Track {
            artist: artist.into(),
            title: title.into(),
            album: "X".into(),
            year: "1".into(),
            genre: String::new(),
            long: 1.0,
            file: title.into(),
        };
        a.apart.all = vec![t("The Who Else", "b"), t("Abbot", "a"), t("the who else", "c")].into();
        a.count_records();
        assert_eq!(a.records.artists.iter().map(|x| (x.0.as_str(), x.1)).collect::<Vec<_>>(), [("Abbot", 1), ("The Who Else", 2)]);
        a.records_act(Re::Artist(1));
        assert_eq!(a.record_list().len(), 2);
        a.records_act(Re::Song(1));
        assert_eq!(a.record().map(|t| t.title.as_str()), Some("c"));
        a.records_sought();
        assert!(a.record().is_none());
    }
}
