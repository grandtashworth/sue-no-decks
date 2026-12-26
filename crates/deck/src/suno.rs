//! The thread that talks to Suno, so the desk never waits for the network.

use crate::app::{Event, Post};
use decks_core::{Fault, ledger::find_credits, patch::Tool};
use decks_suno::{Answer, Suno};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

pub enum Job {
    Connect,
    Fire { tool: Tool, args: Value },
    Balance,
    Fetch(String, PathBuf),
}

pub enum News {
    Tools(Vec<Tool>),
    /// Not signed in, or the sign-in no longer works.
    Out(Option<Fault>),
    Credits(Result<i64, Fault>),
    Fired {
        tool: Box<Tool>,
        before: Option<i64>,
        after: Option<i64>,
        result: Result<Answer, Fault>,
    },
    Fetched(Result<PathBuf, Fault>),
}

pub fn start(credentials: PathBuf, post: Post) -> Sender<Job> {
    let (tx, rx) = channel();
    std::thread::spawn(move || run(&credentials, &rx, &post));
    tx
}

/// Runs apart from the other jobs, so an abandoned browser tab never blocks the desk.
pub fn sign_in(credentials: PathBuf, jobs: Sender<Job>, post: Post) {
    std::thread::spawn(move || {
        let browse = |url: &str| {
            let mut c = std::process::Command::new("xdg-open");
            c.arg(url).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
            let mut child = c.spawn()?;
            std::thread::spawn(move || child.wait());
            Ok(())
        };
        match decks_suno::sign_in(&credentials, browse) {
            Ok(()) => drop(jobs.send(Job::Connect)),
            Err(f) => post(Event::Suno(News::Out(Some(f)))),
        }
    });
}

fn balance(suno: &mut Suno, teller: Option<&Tool>) -> Result<i64, Fault> {
    let teller = teller.ok_or_else(|| Fault::deck("Suno's tool list has nothing that tells the balance"))?;
    let a = suno.call(&teller.name, &json!({}))?;
    find_credits(&a.value).ok_or_else(|| Fault::deck(format!("No balance found in Suno's answer: {}", a.text.chars().take(200).collect::<String>())))
}

fn run(credentials: &Path, jobs: &Receiver<Job>, post: &Post) {
    let mut suno: Option<Suno> = None;
    let mut teller: Option<Tool> = None;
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
                    Ok(tools) => {
                        let named = |t: &&Tool| t.name.to_lowercase().contains("credit");
                        teller = tools.iter().filter(|t| t.tells_credits()).find(named).or_else(|| tools.iter().find(|t| t.tells_credits())).cloned();
                        say(News::Tools(tools));
                        say(News::Credits(balance(s, teller.as_ref())));
                    }
                    Err(f) => {
                        suno = None;
                        say(News::Out(Some(f)));
                    }
                }
            }
            (Job::Fetch(url, path), _) => {
                let got = decks_suno::fetch(&url).and_then(|b| decks_core::write_file(&path, &b, false).map_err(Fault::deck));
                say(News::Fetched(got.map(|()| path)));
            }
            (Job::Fire { tool, args }, Some(s)) => {
                let before = if tool.read_only { None } else { balance(s, teller.as_ref()).ok() };
                let result = s.call(&tool.name, &args);
                let after = if tool.read_only { None } else { balance(s, teller.as_ref()).ok() };
                say(News::Fired { tool: tool.into(), before, after, result });
            }
            (Job::Fire { tool, .. }, None) => {
                say(News::Fired { tool: tool.into(), before: None, after: None, result: Err(Fault::deck("Not signed in to Suno")) });
            }
            (Job::Balance, Some(s)) => say(News::Credits(balance(s, teller.as_ref()))),
            (Job::Balance, None) => say(News::Out(None)),
        }
    }
}
