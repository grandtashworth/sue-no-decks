//! Suno's official MCP server, over streamable HTTP. A fault made here is `suno` when the
//! server answered and `line` when it didn't; nothing in this crate blames the wrong side.

mod oauth;

pub use oauth::{Credentials, random, sign_in};

use decks_core::{Fault, patch::Tool};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::time::Duration;

pub const SERVER: &str = "https://api.suno.com/mcp";
const PROTOCOL: &str = "2025-06-18";

pub(crate) fn agent(seconds: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(Duration::from_secs(seconds)))
        .user_agent(concat!("sue-no-decks/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// What a call came back with.
#[derive(Clone, Debug)]
pub struct Answer {
    pub value: Value,
    pub text: String,
}

impl Answer {
    /// The answer as data. Suno sends it as JSON inside a piece of text.
    pub fn data(&self) -> Value {
        match &self.value["structuredContent"] {
            Value::Null => serde_json::from_str(&self.text).unwrap_or_default(),
            v => v.clone(),
        }
    }
}

pub struct Suno {
    url: String,
    agent: ureq::Agent,
    file: PathBuf,
    who: Credentials,
    session: Option<String>,
    next: u64,
}

enum Reply {
    Json(Value),
    Expired,
    NoSession,
}

impl Suno {
    /// `Ok(None)` when nobody has signed in yet.
    pub fn open(file: PathBuf) -> Result<Option<Suno>, Fault> {
        Ok(Credentials::load(&file)?.map(|who| Suno::with(SERVER, file, who)))
    }

    fn with(url: &str, file: PathBuf, who: Credentials) -> Suno {
        Suno { url: url.into(), agent: agent(300), file, who, session: None, next: 0 }
    }

    /// Shake hands and fetch the list of everything this account can do.
    pub fn connect(&mut self) -> Result<Vec<Tool>, Fault> {
        self.hello()?;
        let (mut tools, mut cursor) = (Vec::new(), Value::Null);
        for _ in 0..50 {
            let params = if cursor.is_null() { json!({}) } else { json!({ "cursor": cursor }) };
            let page = self.ask("tools/list", params)?;
            tools.extend(page["tools"].as_array().into_iter().flatten().filter_map(Tool::from_mcp));
            cursor = page["nextCursor"].clone();
            if cursor.is_null() {
                break;
            }
        }
        Ok(tools)
    }

    pub fn call(&mut self, tool: &str, args: &Value) -> Result<Answer, Fault> {
        let value = self.ask("tools/call", json!({ "name": tool, "arguments": args }))?;
        let text = value["content"].as_array().into_iter().flatten().filter_map(|c| c["text"].as_str().or(c["uri"].as_str()));
        let mut text = text.collect::<Vec<_>>().join("\n");
        if text.is_empty() && !value["structuredContent"].is_null() {
            text = value["structuredContent"].to_string();
        }
        if value["isError"].as_bool() == Some(true) {
            return Err(Fault::suno(if text.is_empty() { "refused, without saying why".into() } else { text }));
        }
        Ok(Answer { value, text })
    }

    fn hello(&mut self) -> Result<(), Fault> {
        self.session = None;
        let about = json!({ "protocolVersion": PROTOCOL, "capabilities": {},
            "clientInfo": { "name": "sue-no-decks", "version": env!("CARGO_PKG_VERSION") } });
        self.ask("initialize", about)?;
        self.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }), None).map(|_| ())
    }

    fn ask(&mut self, method: &str, params: Value) -> Result<Value, Fault> {
        let (mut renewed, mut greeted) = (false, false);
        loop {
            self.next += 1;
            let id = self.next;
            let body = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
            // Only ever sent again when the server turned it away at the door. If the line drops
            // after that, the call may have been paid for, so it is reported and not repeated.
            match self.send(&body, Some(id))? {
                Reply::Json(v) => {
                    return match v.get("error") {
                        Some(e) => Err(Fault::suno(format!("{} ({})", e["message"].as_str().unwrap_or("error"), e["code"]))),
                        None => Ok(v["result"].clone()),
                    };
                }
                Reply::Expired if !renewed => {
                    renewed = true;
                    self.who.refresh(&self.file)?;
                }
                Reply::NoSession if !greeted && method != "initialize" => {
                    greeted = true;
                    self.hello()?;
                }
                Reply::Expired => return Err(Fault::suno("sign-in was not accepted. Press SIGN IN again")),
                Reply::NoSession => return Err(Fault::suno("the session was closed")),
            }
        }
    }

    fn send(&mut self, body: &Value, id: Option<u64>) -> Result<Reply, Fault> {
        let mut req = self
            .agent
            .post(&self.url)
            .header("content-type", "application/json")
            .header("accept", "application/json, text/event-stream")
            .header("mcp-protocol-version", PROTOCOL)
            .header("authorization", format!("Bearer {}", self.who.access_token));
        if let Some(s) = &self.session {
            req = req.header("mcp-session-id", s);
        }
        let res = req.send(body.to_string()).map_err(|e| Fault::line(format!("Suno didn't answer: {e}")))?;
        let status = res.status().as_u16();
        let header = |n: &str| res.headers().get(n).and_then(|v| v.to_str().ok()).map(String::from);
        if let Some(s) = header("mcp-session-id") {
            self.session = Some(s);
        }
        let stream = header("content-type").is_some_and(|t| t.starts_with("text/event-stream"));
        let wait = header("retry-after");
        match status {
            401 => return Ok(Reply::Expired),
            404 if self.session.is_some() => return Ok(Reply::NoSession),
            200..=299 if id.is_none() => return Ok(Reply::Json(Value::Null)),
            200..=299 => {}
            _ => {
                let text = res.into_body().read_to_string().unwrap_or_default();
                let v: Value = serde_json::from_str(&text).unwrap_or_default();
                let says = ["error_description", "message", "detail", "error"].iter().find_map(|k| v[*k].as_str());
                let says = says.or(v["error"]["message"].as_str()).map_or_else(|| text.chars().take(300).collect(), String::from);
                let wait = wait.map(|w| format!(". Try again in {w} s")).unwrap_or_default();
                return Err(Fault::suno(format!("HTTP {status}: {says}{wait}")));
            }
        }
        let reader = res.into_body().into_with_config().limit(64 << 20).reader();
        if stream { read_stream(reader, id) } else { read_json(reader) }.map(Reply::Json)
    }
}

fn read_json(mut r: impl Read) -> Result<Value, Fault> {
    let mut text = String::new();
    r.read_to_string(&mut text).map_err(|e| Fault::line(format!("the answer was cut off: {e}")))?;
    serde_json::from_str(&text).map_err(|e| Fault::suno(format!("sent something that isn't JSON: {e}")))
}

/// Server-sent events: skip progress and notices until the answer to `id`.
fn read_stream(r: impl Read, id: Option<u64>) -> Result<Value, Fault> {
    let mut data = String::new();
    for line in BufReader::new(r).lines() {
        let line = line.map_err(|e| Fault::line(format!("the answer was cut off: {e}")))?;
        if let Some(d) = line.strip_prefix("data:") {
            data.push_str(d.trim_start());
            data.push('\n');
        } else if line.is_empty() && !data.is_empty() {
            if let Ok(v) = serde_json::from_str::<Value>(&data)
                && v["id"].as_u64() == id
                && v.get("method").is_none()
            {
                return Ok(v);
            }
            data.clear();
        }
    }
    Err(Fault::line("Suno hung up before answering"))
}

/// Send a file to the one-time address Suno gave for it.
pub fn put(url: &str, bytes: &[u8]) -> Result<(), Fault> {
    if !url.starts_with("https://") {
        return Err(Fault::deck("files are only sent over https"));
    }
    let res = agent(300).put(url).send(bytes).map_err(|e| Fault::line(format!("the upload didn't arrive: {e}")))?;
    let status = res.status();
    if status.is_success() { Ok(()) } else { Err(Fault::suno(format!("HTTP {} for the upload", status.as_u16()))) }
}

/// Fetch a finished song from a link Suno gave.
pub fn fetch(url: &str) -> Result<Vec<u8>, Fault> {
    if !url.starts_with("https://") {
        return Err(Fault::deck("only https links are fetched"));
    }
    let res = agent(180).get(url).call().map_err(|e| Fault::line(format!("the song didn't arrive: {e}")))?;
    if !res.status().is_success() {
        return Err(Fault::suno(format!("HTTP {} for the song file", res.status().as_u16())));
    }
    let mut out = Vec::new();
    let mut body = res.into_body().into_with_config().limit(300 << 20).reader();
    body.read_to_end(&mut out).map_err(|e| Fault::line(format!("the song was cut off: {e}")))?;
    Ok(out)
}

/// Ask a music player at home for something, or tell it to do something.
pub fn player(url: &str, body: Option<&str>) -> Result<Vec<u8>, Fault> {
    let lost = |e: ureq::Error| Fault::line(format!("the Brennan doesn't answer: {e}"));
    let res = match body {
        Some(b) => agent(12).post(url).header("Content-Type", "application/json").send(b),
        None => agent(6).get(url).call(),
    };
    let res = res.map_err(lost)?;
    if !res.status().is_success() {
        return Err(Fault::line(format!("the Brennan said HTTP {}", res.status().as_u16())));
    }
    res.into_body().with_config().limit(8 << 20).read_to_vec().map_err(lost)
}

/// The index of a music player, or one of its files.
pub fn index(url: &str) -> Result<Vec<u8>, Fault> {
    let res = agent(120).get(url).call().map_err(|e| Fault::line(format!("the music player doesn't answer: {e}")))?;
    if !res.status().is_success() {
        return Err(Fault::line(format!("the music player said HTTP {}", res.status().as_u16())));
    }
    let mut out = Vec::new();
    let mut body = res.into_body().into_with_config().limit(300 << 20).reader();
    body.read_to_end(&mut out).map_err(|e| Fault::line(format!("the music index was cut off: {e}")))?;
    Ok(out)
}

/// Fetch a large file, and only keep it if it is exactly the one expected. `go` hears how far
/// it is, and says whether to carry on.
pub fn download(url: &str, file: &std::path::Path, sha256: &str, go: impl Fn(f32) -> bool) -> Result<(), Fault> {
    use sha2::{Digest, Sha256};
    use std::io::Write;
    let lost = |e: &dyn std::fmt::Display| Fault::line(format!("the download stopped: {e}"));
    let disk = |e: std::io::Error| Fault::deck(format!("Can't save {}: {e}", file.display()));
    let res = agent(1800).get(url).call().map_err(|e| lost(&e))?;
    if !res.status().is_success() {
        return Err(Fault::line(format!("the download was refused: HTTP {}", res.status().as_u16())));
    }
    let all = res.body().content_length().unwrap_or(0).max(1);
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d).map_err(disk)?;
    }
    let part = file.with_extension("part");
    let mut out = std::fs::File::create(&part).map_err(disk)?;
    let mut body = res.into_body().into_with_config().limit(2 << 30).reader();
    let (mut sum, mut got, mut buf) = (Sha256::new(), 0u64, vec![0; 1 << 18]);
    let kept = loop {
        let n = match body.read(&mut buf) {
            Ok(0) => break Ok(()),
            Ok(n) => n,
            Err(e) => break Err(lost(&e)),
        };
        sum.update(&buf[..n]);
        got += n as u64;
        if let Err(e) = out.write_all(&buf[..n]) {
            break Err(disk(e));
        }
        if !go(got as f32 / all as f32) {
            break Err(Fault::deck("The download was stopped"));
        }
    };
    let found: String = sum.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let kept = kept.and_then(|()| {
        if found != sha256 {
            return Err(Fault::line("the download isn't the file that was expected, so it was thrown away"));
        }
        out.sync_all().and_then(|()| std::fs::rename(&part, file)).map_err(disk)
    });
    if kept.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use decks_core::Origin;
    use std::io::Write;
    use std::net::TcpListener;

    /// A pretend server that gives these answers in order, and returns what it was asked.
    fn server(answers: Vec<(u16, &'static str, &'static str)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/mcp", l.local_addr().unwrap());
        let t = std::thread::spawn(move || {
            let mut asked = Vec::new();
            for (status, kind, body) in answers {
                let (mut s, _) = l.accept().unwrap();
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut len = 0;
                loop {
                    let mut line = String::new();
                    r.read_line(&mut line).unwrap();
                    if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                        len = n.trim().parse().unwrap();
                    }
                    if line.trim().is_empty() {
                        break;
                    }
                }
                let mut b = vec![0; len];
                r.read_exact(&mut b).unwrap();
                asked.push(String::from_utf8(b).unwrap());
                write!(
                    s,
                    "HTTP/1.1 {status} X\r\ncontent-type: {kind}\r\nmcp-session-id: s1\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
            asked
        });
        (url, t)
    }

    fn suno(url: &str) -> Suno {
        Suno::with(url, PathBuf::from("/nonexistent"), Credentials::default())
    }

    const J: &str = "application/json";

    #[test]
    fn connects_and_reads_every_page_of_tools() {
        let (url, t) = server(vec![
            (200, J, r#"{"jsonrpc":"2.0","id":1,"result":{}}"#),
            (202, J, ""),
            (
                200,
                "text/event-stream",
                "event: message\ndata: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\"}\n\ndata: {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"tools\":[{\"name\":\"a\"}],\"nextCursor\":\"x\"}}\n\n",
            ),
            (200, J, r#"{"jsonrpc":"2.0","id":3,"result":{"tools":[{"name":"b","annotations":{"readOnlyHint":true}}]}}"#),
        ]);
        let tools = suno(&url).connect().unwrap();
        assert_eq!(tools.iter().map(|t| (t.name.as_str(), t.read_only)).collect::<Vec<_>>(), [("a", false), ("b", true)]);
        assert!(t.join().unwrap()[3].contains("\"cursor\":\"x\""));
    }

    #[test]
    fn a_refusal_is_in_sunos_words_and_a_dead_line_is_not_blamed_on_suno() {
        let (url, t) = server(vec![
            (200, J, r#"{"id":1,"result":{"isError":true,"content":[{"type":"text","text":"Copyrighted material detected"}]}}"#),
            (429, J, r#"{"error":"daily limit reached"}"#),
        ]);
        let mut s = suno(&url);
        assert_eq!(s.call("x", &json!({})).unwrap_err(), Fault::suno("Copyrighted material detected"));
        assert_eq!(s.call("x", &json!({})).unwrap_err(), Fault::suno("HTTP 429: daily limit reached"));
        t.join().unwrap();
        assert_eq!(s.call("x", &json!({})).unwrap_err().origin, Origin::Line);
    }

    #[test]
    fn a_call_that_was_cut_off_is_never_sent_twice() {
        let (url, t) = server(vec![(200, "text/event-stream", "data: {\"method\":\"notifications/progress\"}\n\n")]);
        assert_eq!(suno(&url).call("make", &json!({})).unwrap_err().origin, Origin::Line);
        assert_eq!(t.join().unwrap().len(), 1);
    }

    #[test]
    fn a_download_is_kept_only_if_it_is_the_right_one() {
        let file = std::env::temp_dir().join(format!("decks-dl-{}", std::process::id()));
        let good = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        let (url, t) = server(vec![(200, J, "hello"), (200, J, "hellO"), (200, J, "hello")]);
        download(&url, &file, good, |_| true).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"hello");
        std::fs::remove_file(&file).unwrap();
        assert!(download(&url, &file, good, |_| true).is_err());
        assert_eq!(download(&url, &file, good, |_| false).unwrap_err().origin, Origin::Deck);
        assert!(!file.exists() && !file.with_extension("part").exists());
        t.join().unwrap();
    }
}
