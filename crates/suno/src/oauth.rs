//! Signing in: OAuth with PKCE in the person's own browser. The deck never sees a password.

use crate::{SERVER, agent};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use decks_core::Fault;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Credentials {
    pub access_token: String,
    pub refresh_token: Option<String>,
    client_id: String,
    token_endpoint: String,
}

/// Tokens stay out of logs even by accident.
impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Credentials(hidden)")
    }
}

impl Credentials {
    pub fn load(file: &Path) -> Result<Option<Credentials>, Fault> {
        match std::fs::read(file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(Fault::deck(format!("Can't read the saved sign-in: {e}"))),
            Ok(b) => serde_json::from_slice(&b).map(Some).map_err(|_| Fault::deck("The saved sign-in is damaged. Press SIGN IN again")),
        }
    }

    fn save(&self, file: &Path) -> Result<(), Fault> {
        let bytes = serde_json::to_vec_pretty(self).map_err(Fault::deck)?;
        decks_core::write_file(file, &bytes, true).map_err(|e| Fault::deck(format!("Can't save the sign-in: {e}")))
    }

    pub fn refresh(&mut self, file: &Path) -> Result<(), Fault> {
        // Another deck may have renewed it already, and a refresh token often works only once.
        if let Ok(Some(saved)) = Credentials::load(file)
            && saved.access_token != self.access_token
        {
            *self = saved;
            return Ok(());
        }
        let Some(refresh) = self.refresh_token.clone() else {
            return Err(Fault::suno("the sign-in has run out. Press SIGN IN again"));
        };
        let form = [("grant_type", "refresh_token"), ("refresh_token", &refresh), ("client_id", &self.client_id), ("resource", SERVER)];
        let v = post_form(&self.token_endpoint, &form)?;
        self.take(&v)?;
        self.save(file)
    }

    fn take(&mut self, v: &Value) -> Result<(), Fault> {
        self.access_token = v["access_token"].as_str().ok_or_else(|| Fault::suno("gave no access token"))?.into();
        if let Some(r) = v["refresh_token"].as_str() {
            self.refresh_token = Some(r.into());
        }
        Ok(())
    }
}

fn answer(res: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, Fault> {
    let res = res.map_err(|e| Fault::line(format!("Suno's sign-in didn't answer: {e}")))?;
    let status = res.status();
    let text = res.into_body().read_to_string().map_err(Fault::line)?;
    let v: Value = serde_json::from_str(&text).unwrap_or_default();
    if status.is_success() {
        return Ok(v);
    }
    let why = v["error_description"].as_str().or(v["error"].as_str()).unwrap_or("no reason given");
    Err(Fault::suno(format!("sign-in: HTTP {}: {why}", status.as_u16())))
}

fn post_form(url: &str, form: &[(&str, &str)]) -> Result<Value, Fault> {
    answer(agent(30).post(url).send_form(form.iter().copied()))
}

/// 256 random bits, as text.
pub fn random() -> Result<String, Fault> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(Fault::deck)?;
    Ok(URL_SAFE_NO_PAD.encode(b))
}

fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn decode(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok());
        match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(v) => {
                out.push(v);
                i += 3;
            }
            None => {
                out.push(if b[i] == b'+' { b' ' } else { b[i] });
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Opens Suno's own sign-in page through `browse`, waits up to five minutes, saves the result.
pub fn sign_in(file: &Path, browse: impl Fn(&str) -> std::io::Result<()>) -> Result<(), Fault> {
    let origin = SERVER.trim_end_matches("/mcp");
    let about = answer(agent(30).get(format!("{origin}/.well-known/oauth-protected-resource/mcp")).call())?;
    let issuer = about["authorization_servers"][0].as_str().ok_or_else(|| Fault::suno("didn't say where to sign in"))?;
    let slash = issuer.strip_prefix("https://").and_then(|r| r.find('/')).map_or(issuer.len(), |i| i + 8);
    let (host, path) = issuer.split_at(slash);
    let meta = answer(agent(30).get(format!("{host}/.well-known/oauth-authorization-server{path}")).call())?;
    let end = |k: &str| match meta[k].as_str() {
        Some(u) if u.starts_with("https://") => Ok(u.to_string()),
        _ => Err(Fault::suno(format!("has no safe {k}"))),
    };
    let (authorize, token, register) = (end("authorization_endpoint")?, end("token_endpoint")?, end("registration_endpoint")?);
    let scope = about["scopes_supported"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" ")).unwrap_or_default();

    let door = TcpListener::bind("127.0.0.1:0").map_err(|e| Fault::deck(format!("Can't wait for the browser: {e}")))?;
    let back = format!("http://127.0.0.1:{}/callback", door.local_addr().map_err(Fault::deck)?.port());
    let client = json!({ "client_name": "Sue-No-Decks", "redirect_uris": [back], "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"], "token_endpoint_auth_method": "none", "scope": scope });
    let client = answer(agent(30).post(&register).header("content-type", "application/json").send(client.to_string()))?;
    let id = client["client_id"].as_str().ok_or_else(|| Fault::suno("didn't register the deck"))?;

    let (verifier, state) = (random()?, random()?);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(&verifier));
    let query = [
        ("response_type", "code"),
        ("client_id", id),
        ("redirect_uri", &back),
        ("scope", &scope),
        ("state", &state),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("resource", SERVER),
    ];
    let query = query.map(|(k, v)| format!("{k}={}", encode(v))).join("&");
    browse(&format!("{authorize}?{query}")).map_err(|e| Fault::deck(format!("Can't open your browser: {e}")))?;

    let code = wait(&door, &state, Duration::from_secs(300))?;
    let form = [
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("redirect_uri", &back),
        ("client_id", id),
        ("code_verifier", &verifier),
        ("resource", SERVER),
    ];
    let mut who = Credentials { client_id: id.into(), token_endpoint: token.clone(), ..Default::default() };
    who.take(&post_form(&token, &form)?)?;
    who.save(file)
}

fn wait(door: &TcpListener, state: &str, limit: Duration) -> Result<String, Fault> {
    door.set_nonblocking(true).map_err(Fault::deck)?;
    let start = Instant::now();
    while start.elapsed() < limit {
        let Ok((mut s, _)) = door.accept() else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        let _ = s.set_nonblocking(false);
        let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
        let mut line = String::new();
        let _ = BufReader::new(&s).read_line(&mut line);
        let query = line.split_whitespace().nth(1).and_then(|p| p.strip_prefix("/callback?")).unwrap_or("");
        let get = |k: &str| query.split('&').filter_map(|p| p.split_once('=')).find(|(n, _)| *n == k).map(|(_, v)| decode(v));
        // Anything without our own state didn't come from this sign-in, so it is ignored.
        let ours = get("state").as_deref() == Some(state);
        let text = if ours { "Sue-No-Decks has the line. You can close this tab." } else { "Not for this deck." };
        let _ = write!(s, "HTTP/1.1 200 OK\r\ncontent-type: text/plain\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{text}", text.len());
        if ours {
            return get("code").ok_or_else(|| Fault::suno(format!("sign-in: {}", get("error_description").or(get("error")).unwrap_or_default())));
        }
    }
    Err(Fault::deck("Nobody finished signing in within five minutes"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_own_sign_in_is_accepted() {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = door.local_addr().unwrap();
        let t = std::thread::spawn(move || {
            for q in ["code=bad&state=other", "code=a%2Fb&state=mine"] {
                let mut s = std::net::TcpStream::connect(at).unwrap();
                write!(s, "GET /callback?{q} HTTP/1.1\r\n\r\n").unwrap();
                let mut line = String::new();
                BufReader::new(s).read_line(&mut line).unwrap();
            }
        });
        assert_eq!(wait(&door, "mine", Duration::from_secs(5)).unwrap(), "a/b");
        t.join().unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn the_sign_in_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let f = std::env::temp_dir().join(format!("cred-{}", std::process::id()));
        let c = Credentials { access_token: "secret".into(), ..Default::default() };
        c.save(&f).unwrap();
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(!format!("{c:?}").contains("secret"));
        std::fs::remove_file(f).unwrap();
    }
}
