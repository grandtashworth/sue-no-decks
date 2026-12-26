//! The thread that talks to Suno, so the desk never waits for the network.

use crate::app::{Event, Post};
use decks_core::{Fault, Origin, ledger::find_credits, library::Song, patch::Tool};
use decks_suno::{Answer, Suno};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

pub enum Job {
    Connect,
    Fire {
        tool: Tool,
        args: Value,
    },
    Balance,
    /// Read the account's song list. Stops at songs already known, unless `all`.
    Library {
        known: HashSet<String>,
        unlocked: HashSet<String>,
        all: bool,
    },
    /// Fetch a song's sound. Only `confirm` can use up a download.
    Song {
        id: String,
        file: PathBuf,
        confirm: bool,
        to: To,
    },
    /// See whether new songs are finished.
    Check(Vec<String>),
    Upload {
        title: String,
        wav: Vec<u8>,
    },
}

/// What a song was fetched for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum To {
    Play,
    Keep,
    Deck(usize),
    /// Chopped, onto the pads.
    Pads,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Money {
    pub credits: i64,
    pub downloads: Option<i64>,
}

pub enum News {
    Tools(Vec<Tool>),
    /// Not signed in, or the sign-in no longer works.
    Out(Option<Fault>),
    Credits(Result<Money, Fault>),
    Costs(Value),
    Fired {
        tool: Box<Tool>,
        before: Option<Money>,
        after: Option<Money>,
        result: Result<Answer, Fault>,
    },
    Songs(Vec<Song>),
    /// The list is up to date. Holds every id when all of it was read.
    Synced(Result<Option<HashSet<String>>, Fault>),
    /// Hearing this one would use a download.
    Locked(String),
    Got(String, To, Result<(), Fault>),
    Uploaded(Result<String, Fault>),
}

pub fn start(credentials: PathBuf, post: Post) -> Sender<Job> {
    let (tx, rx) = channel();
    std::thread::spawn(move || run(&credentials, &rx, &post));
    tx
}

/// Runs apart from the other jobs, so an abandoned browser tab never blocks the desk.
pub fn sign_in(credentials: PathBuf, jobs: Sender<Job>, post: Post) {
    std::thread::spawn(move || match decks_suno::sign_in(&credentials, browse) {
        Ok(()) => drop(jobs.send(Job::Connect)),
        Err(f) => post(Event::Suno(News::Out(Some(f)))),
    });
}

/// Open a page in the person's own browser.
pub fn browse(url: &str) -> std::io::Result<()> {
    use std::process::{Command, Stdio};
    let mut child = Command::new("xdg-open").arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Read the balance. The first time, ask every tool that might tell it, the likeliest first,
/// and remember the one that answered with a number.
fn balance(tools: &[Tool], teller: &mut Option<String>, mut ask: impl FnMut(&str) -> Result<Answer, Fault>) -> Result<Money, Fault> {
    let names: Vec<&str> = match teller {
        Some(t) => vec![t],
        None => {
            let mut maybe: Vec<&str> = tools.iter().filter(|t| t.may_tell_credits()).map(|t| t.name.as_str()).collect();
            maybe.sort_by_key(|n| !["usage", "balance", "credit"].iter().any(|w| n.to_lowercase().contains(w)));
            maybe
        }
    };
    let mut why = Fault::deck("Nothing in Suno's tool list tells the balance");
    for name in names {
        match ask(name) {
            Ok(a) => match find_credits(&a.value) {
                Some(n) => {
                    *teller = Some(name.to_string());
                    return Ok(Money { credits: n, downloads: a.data()["suno_account"]["download_credits_remaining"].as_i64() });
                }
                None => why = Fault::deck(format!("No balance in what Suno's {name} answered")),
            },
            // No line: the others would fail the same way.
            Err(f) if f.origin == Origin::Line => return Err(f),
            Err(f) => why = f,
        }
    }
    Err(why)
}

/// One call to a Suno tool. The tests put a pretend Suno here.
trait Ask: FnMut(&str, &Value) -> Result<Answer, Fault> {}
impl<F: FnMut(&str, &Value) -> Result<Answer, Fault>> Ask for F {}

/// Go through a list page by page, passing songs on as they come. Returns every id seen,
/// or `None` if it stopped early because `enough` said the rest is known.
fn pages(
    mut suno: impl Ask,
    only_unlocked: bool,
    enough: impl Fn(&[Song]) -> bool,
    mut found: impl FnMut(Vec<Song>),
) -> Result<Option<HashSet<String>>, Fault> {
    let (mut all, mut cursor) = (HashSet::new(), Value::Null);
    for _ in 0..400 {
        let mut args = json!({ "limit": 50 });
        if only_unlocked {
            args["downloaded"] = true.into();
        }
        if !cursor.is_null() {
            args["cursor"] = cursor;
        }
        let page = suno("library-list", &args)?.data();
        let mut songs: Vec<Song> = page["items"].as_array().into_iter().flatten().filter_map(Song::from_suno).collect();
        songs.iter_mut().for_each(|s| s.unlocked = only_unlocked);
        all.extend(songs.iter().map(|s| s.id.clone()));
        let stop = enough(&songs);
        found(songs);
        cursor = page["next_cursor"].clone();
        if cursor.is_null() {
            return Ok(Some(all));
        }
        if stop {
            return Ok(None);
        }
    }
    Ok(None)
}

/// `Ok(false)` when it would use up a download and nobody has agreed to that.
fn song(mut suno: impl Ask, id: &str, file: &Path, confirm: bool) -> Result<bool, Fault> {
    let mut args = json!({ "id": id });
    if confirm {
        args["confirm"] = true.into();
    }
    for _ in 0..4 {
        let a = suno("audio-download", &args)?;
        let d = a.data();
        match d["status"].as_str() {
            Some("requires_credit") => return Ok(false),
            Some("processing") => std::thread::sleep(std::time::Duration::from_secs(1)),
            _ => {
                let url = d["url"].as_str().ok_or_else(|| Fault::suno(format!("gave no link: {}", a.text.chars().take(200).collect::<String>())))?;
                decks_core::write_file(file, &decks_suno::fetch(url)?, false).map_err(|e| Fault::deck(format!("Can't save the song: {e}")))?;
                return Ok(true);
            }
        }
    }
    Err(Fault::suno("is still preparing the file. Try again in a minute"))
}

fn upload(mut suno: impl Ask, put: impl FnOnce(&str, &[u8]) -> Result<(), Fault>, title: &str, wav: &[u8]) -> Result<String, Fault> {
    let start = suno("audio-upload-create", &json!({ "title": title }))?.data();
    let (Some(id), Some(url)) = (start["id"].as_str(), start["upload_url"].as_str()) else {
        return Err(Fault::suno("didn't say where to send the file"));
    };
    put(url, wav)?;
    suno("audio-upload-complete", &json!({ "id": id }))?;
    Ok(id.to_string())
}

fn run(credentials: &Path, jobs: &Receiver<Job>, post: &Post) {
    let mut suno: Option<Suno> = None;
    let (mut tools, mut teller) = (Vec::new(), None);
    let say = |n| post(Event::Suno(n));
    for job in jobs {
        match (job, &mut suno) {
            (Job::Connect, _) => {
                suno = match Suno::open(credentials.to_path_buf()) {
                    Ok(Some(s)) => Some(s),
                    Ok(None) => {
                        say(News::Out(None));
                        continue;
                    }
                    Err(f) => {
                        say(News::Out(Some(f)));
                        continue;
                    }
                };
                let Some(s) = &mut suno else { continue };
                match s.connect() {
                    Ok(list) => {
                        (tools, teller) = (list.clone(), None);
                        let prices = list.iter().any(|t| t.name == "audio-costs" && t.read_only);
                        say(News::Tools(list));
                        if prices && let Ok(a) = s.call("audio-costs", &json!({})) {
                            say(News::Costs(a.data()));
                        }
                        say(News::Credits(balance(&tools, &mut teller, |t| s.call(t, &json!({})))));
                    }
                    Err(f) => {
                        suno = None;
                        say(News::Out(Some(f)));
                    }
                }
            }
            (Job::Fire { tool, args }, Some(s)) => {
                let before = if tool.read_only { None } else { balance(&tools, &mut teller, |t| s.call(t, &json!({}))).ok() };
                let result = s.call(&tool.name, &args);
                let after = if tool.read_only { None } else { balance(&tools, &mut teller, |t| s.call(t, &json!({}))).ok() };
                say(News::Fired { tool: tool.into(), before, after, result });
            }
            (Job::Fire { tool, .. }, None) => {
                say(News::Fired { tool: tool.into(), before: None, after: None, result: Err(Fault::deck("Not signed in to Suno")) });
            }
            (Job::Library { known, unlocked, all }, Some(s)) => {
                let is = |set: &HashSet<String>, songs: &[Song]| !all && songs.iter().all(|s| set.contains(&s.id));
                let ids = pages(|t: &str, a: &Value| s.call(t, a), false, |p| is(&known, p), |p| say(News::Songs(p)));
                let done =
                    ids.and_then(|ids| pages(|t: &str, a: &Value| s.call(t, a), true, |p| is(&unlocked, p), |p| say(News::Songs(p))).map(|_| ids));
                say(News::Synced(done));
            }
            (Job::Song { id, file, confirm, to }, Some(s)) => {
                match song(|t: &str, a: &Value| s.call(t, a), &id, &file, confirm) {
                    Ok(true) => say(News::Got(id, to, Ok(()))),
                    Ok(false) => say(News::Locked(id)),
                    Err(f) => say(News::Got(id, to, Err(f))),
                }
                if confirm {
                    say(News::Credits(balance(&tools, &mut teller, |t| s.call(t, &json!({})))));
                }
            }
            (Job::Check(ids), Some(s)) => {
                for id in ids {
                    if let Ok(a) = s.call("audio-retrieve", &json!({ "id": id })) {
                        let d = a.data();
                        match (d["status"].as_str(), Song::from_suno(&d)) {
                            (Some("complete"), Some(song)) => say(News::Songs(vec![song])),
                            (Some("error"), _) => say(News::Got(id, To::Keep, Err(Fault::suno(format!("the song failed: {}", d["error"]))))),
                            _ => {}
                        }
                    }
                }
            }
            (Job::Upload { title, wav }, Some(s)) => say(News::Uploaded(upload(|t: &str, a: &Value| s.call(t, a), decks_suno::put, &title, &wav))),
            (Job::Library { .. } | Job::Song { .. } | Job::Check(_) | Job::Upload { .. }, None) => say(News::Out(None)),
            (Job::Balance, Some(s)) => say(News::Credits(balance(&tools, &mut teller, |t| s.call(t, &json!({}))))),
            (Job::Balance, None) => say(News::Out(None)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_balance_comes_from_the_tool_that_knows_it() {
        let tool =
            |n: &str| Tool::from_mcp(&json!({ "name": n, "description": "About your credits", "annotations": { "readOnlyHint": true } })).unwrap();
        let say = |v: Value| Ok(Answer { text: v.to_string(), value: v });
        let mut asked = Vec::new();
        let mut suno = |n: &str| {
            asked.push(n.to_string());
            match n {
                "account-usage" => {
                    say(json!({ "structuredContent": { "suno_account": { "credits_remaining": 1234, "download_credits_remaining": 12 } } }))
                }
                _ => say(json!({ "content": [{ "text": "https://suno.example/upgrade" }] })),
            }
        };
        let tools = [tool("account-upgrade"), tool("account-usage")];
        let mut teller = None;
        assert_eq!(balance(&tools, &mut teller, &mut suno).unwrap(), Money { credits: 1234, downloads: Some(12) });
        // Under a name nobody expects, it is still found by asking, and then remembered.
        let odd = [tool("account-upgrade"), tool("wallet")];
        let mut found = None;
        let mut other = |n: &str| if n == "wallet" { say(json!({ "credits_left": 5 })) } else { Err(Fault::suno("no")) };
        assert_eq!(balance(&odd, &mut found, &mut other).unwrap().credits, 5);
        assert_eq!(found.as_deref(), Some("wallet"));
        assert_eq!(asked, ["account-usage"]);
        assert!(balance(&odd[..1], &mut None, &mut other).is_err());
    }

    fn say(v: Value) -> Result<Answer, Fault> {
        let text = v.to_string();
        Ok(Answer { value: json!({ "content": [{ "type": "text", "text": text }] }), text })
    }

    #[test]
    fn a_download_is_never_used_without_a_yes() {
        let file = std::env::temp_dir().join("sue-no-decks-never-written.mp3");
        let mut asked = Vec::new();
        let mut locked = |_: &str, a: &Value| {
            asked.push(a.clone());
            say(json!({ "status": "requires_credit", "credits_remaining": 12 }))
        };
        assert_eq!(song(&mut locked, "s", &file, false), Ok(false));
        assert_eq!(asked, [json!({ "id": "s" })], "it must ask once, and not agree to anything");
        assert!(!file.exists());
    }

    #[test]
    fn the_list_is_read_to_the_end_or_to_what_is_known() {
        let page = |_: &str, a: &Value| match a["cursor"].as_str() {
            None => say(json!({ "items": [{ "id": "c" }, { "id": "b" }], "next_cursor": "2" })),
            _ => say(json!({ "items": [{ "id": "a" }], "next_cursor": null })),
        };
        let mut got = 0;
        let all = pages(page, false, |_| false, |p| got += p.len()).unwrap().unwrap();
        assert_eq!((all.len(), got), (3, 3));
        // Stopping early must not look like the whole list, or songs would be forgotten.
        assert_eq!(pages(page, false, |_| true, |_| {}).unwrap(), None);
    }

    #[test]
    fn an_upload_goes_where_suno_says() {
        let sent = std::cell::RefCell::new(None);
        let mut asked = Vec::new();
        let id = upload(
            |t: &str, a: &Value| {
                asked.push((t.to_string(), a.clone()));
                say(json!({ "id": "u1", "upload_url": "https://bucket.example/put" }))
            },
            |url, wav| {
                *sent.borrow_mut() = Some((url.to_string(), wav.to_vec()));
                Ok(())
            },
            "Hum",
            b"RIFFsound",
        );
        assert_eq!(id.unwrap(), "u1");
        assert_eq!(sent.take().unwrap(), ("https://bucket.example/put".into(), b"RIFFsound".to_vec()));
        assert_eq!(decks_suno::put("http://bucket.example/put", b"x").unwrap_err().origin, decks_core::Origin::Deck, "never in the clear");
        assert_eq!(asked, [("audio-upload-create".into(), json!({ "title": "Hum" })), ("audio-upload-complete".into(), json!({ "id": "u1" }))]);
    }
}
