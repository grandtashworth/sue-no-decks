//! One socket per project folder. One JSON line in, one JSON line back.

// The list of tools is one long piece of JSON.
#![recursion_limit = "256"]

pub mod claude;

use decks_core::Fault;
use serde_json::Value;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Set for a Claude that was started inside a desk: the project of that desk.
pub const DESK: &str = "SUE_NO_DECKS_DESK";

pub fn socket(project: &Path) -> PathBuf {
    let mut h = DefaultHasher::new();
    project.canonicalize().unwrap_or_else(|_| project.into()).hash(&mut h);
    // The runtime folder is already closed to everyone else.
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(decks_core::state_dir, PathBuf::from);
    dir.join(format!("sue-no-decks-{:016x}.sock", h.finish()))
}

/// Answer requests until the program ends, each on its own thread: firing at Suno can take
/// minutes, and Claude should still be able to look at the deck.
pub fn listen(project: &Path, answer: impl Fn(Value) -> Value + Send + Sync + 'static) -> Result<PathBuf, Fault> {
    let path = socket(project);
    if UnixStream::connect(&path).is_ok() {
        return Err(Fault::deck("This project is already open in another deck. Claude will talk to that one"));
    }
    let _ = std::fs::remove_file(&path);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(Fault::deck)?;
    }
    let door = UnixListener::bind(&path).map_err(|e| Fault::deck(format!("Claude can't reach this deck: {e}")))?;
    std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o600)).map_err(Fault::deck)?;
    let answer = std::sync::Arc::new(answer);
    std::thread::spawn(move || {
        for mut s in door.incoming().flatten() {
            let answer = answer.clone();
            std::thread::spawn(move || {
                let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
                let mut line = String::new();
                if BufReader::new((&s).take(8 << 20)).read_line(&mut line).is_ok()
                    && let Ok(v) = serde_json::from_str(&line)
                {
                    let _ = writeln!(s, "{}", answer(v));
                }
            });
        }
    });
    Ok(path)
}

pub fn send(project: &Path, request: &Value) -> Result<Value, Fault> {
    let mut s = UnixStream::connect(socket(project)).map_err(|_| Fault::deck("No deck is open for this project. Use deck_open"))?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(330)));
    writeln!(s, "{request}").map_err(Fault::deck)?;
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).map_err(|e| Fault::deck(format!("The deck stopped answering: {e}")))?;
    serde_json::from_str(&line).map_err(|_| Fault::deck("The deck closed before answering"))
}

#[test]
fn a_question_gets_its_answer() {
    let dir = std::env::temp_dir().join(format!("link-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert!(send(&dir, &Value::from(1)).is_err());
    let sock = listen(&dir, |v| serde_json::json!({ "heard": v })).unwrap();
    assert_eq!(send(&dir, &"hi".into()).unwrap()["heard"], "hi");
    assert!(listen(&dir, |v| v).is_err(), "one deck per project");
    std::fs::remove_file(sock).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
