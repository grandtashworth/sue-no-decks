//! The thread that talks to Suno, so the desk never waits for the network.

use crate::app::{Event, Post};
use decks_core::{Fault, Origin, ledger::find_credits, patch::Tool};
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

/// Read the balance. The first time, ask every tool that might tell it, the likeliest first,
/// and remember the one that answered with a number.
fn balance(tools: &[Tool], teller: &mut Option<String>, mut ask: impl FnMut(&str) -> Result<Answer, Fault>) -> Result<i64, Fault> {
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
                    return Ok(n);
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
                        say(News::Tools(list));
                        say(News::Credits(balance(&tools, &mut teller, |t| s.call(t, &json!({})))));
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
                let before = if tool.read_only { None } else { balance(&tools, &mut teller, |t| s.call(t, &json!({}))).ok() };
                let result = s.call(&tool.name, &args);
                let after = if tool.read_only { None } else { balance(&tools, &mut teller, |t| s.call(t, &json!({}))).ok() };
                say(News::Fired { tool: tool.into(), before, after, result });
            }
            (Job::Fire { tool, .. }, None) => {
                say(News::Fired { tool: tool.into(), before: None, after: None, result: Err(Fault::deck("Not signed in to Suno")) });
            }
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
        assert_eq!(balance(&tools, &mut teller, &mut suno).unwrap(), 1234);
        // Under a name nobody expects, it is still found by asking, and then remembered.
        let odd = [tool("account-upgrade"), tool("wallet")];
        let mut found = None;
        let mut other = |n: &str| if n == "wallet" { say(json!({ "credits_left": 5 })) } else { Err(Fault::suno("no")) };
        assert_eq!(balance(&odd, &mut found, &mut other).unwrap(), 5);
        assert_eq!(found.as_deref(), Some("wallet"));
        assert_eq!(asked, ["account-usage"]);
        assert!(balance(&odd[..1], &mut None, &mut other).is_err());
    }
}
