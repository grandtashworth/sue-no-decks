//! The patch bay: a Suno tool's own parameters as `name = value` lines, with the deck's
//! material plugged in by name (`lyrics = @script`). Built from the schema Suno sends.

use crate::Fault;
use serde_json::{Map, Value};

/// A tool as Suno describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub name: String,
    pub title: String,
    pub about: String,
    pub schema: Value,
    /// Only true when Suno itself says the tool changes nothing.
    pub read_only: bool,
}

impl Tool {
    pub fn from_mcp(v: &Value) -> Option<Tool> {
        let name = v["name"].as_str()?.to_string();
        let title = v["title"].as_str().or(v["annotations"]["title"].as_str()).map_or_else(|| name.replace(['_', '-'], " "), Into::into);
        Some(Tool {
            title,
            about: v["description"].as_str().unwrap_or("").to_string(),
            schema: v["inputSchema"].clone(),
            read_only: v["annotations"]["readOnlyHint"].as_bool().unwrap_or(false),
            name,
        })
    }

    pub fn required(&self) -> Vec<&str> {
        self.schema["required"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default()
    }

    /// Might tell the balance: free, asks for nothing, talks about credits. Several do, so the
    /// deck asks each one and keeps the first that answers with a number.
    pub fn may_tell_credits(&self) -> bool {
        self.read_only && self.required().is_empty() && (self.name.to_lowercase().contains("credit") || self.about.to_lowercase().contains("credit"))
    }
}

/// What the deck can plug in.
#[derive(Clone, Debug, Default)]
pub struct Material {
    pub title: String,
    pub script: String,
    pub style: String,
    /// The id of the song picked in the library.
    pub song: String,
    /// Suno makes and charges for one thing per key, however often it is sent.
    pub key: String,
    /// WAV bytes and saved path for decks A and B, when they hold something.
    pub audio: [Option<(Vec<u8>, String)>; 2],
}

fn plug(tool: &str, name: &str, spec: &Value) -> Option<&'static str> {
    let n = name.to_lowercase();
    let kind = spec["type"].as_str().unwrap_or("string");
    if kind != "string" || spec.get("enum").is_some() || n.contains("negative") || n.contains("exclude") {
        return None;
    }
    match n.as_str() {
        _ if n.contains("lyric") => Some("@script"),
        "id" if tool.starts_with("audio-") && !tool.contains("upload") && tool != "audio-listen-wait" => Some("@song"),
        "song_id" => Some("@song"),
        "idempotency_key" => Some("@new-key"),
        "style" | "styles" | "tags" | "style_prompt" | "style_of_music" => Some("@style"),
        "title" | "song_title" => Some("@title"),
        _ if n.contains("base64") || n == "audio_data" => Some("@deck-a"),
        "file_path" | "audio_path" => Some("@file-a"),
        _ => None,
    }
}

/// The lines to start from. Optional parameters nobody has filled are there, switched off with `#`.
pub fn lines(tool: &Tool) -> String {
    let required = tool.required();
    let mut out = String::new();
    let Some(props) = tool.schema["properties"].as_object() else { return out };
    let mut names: Vec<&String> = props.keys().collect();
    names.sort_by_key(|n| (!required.contains(&n.as_str()), plug(&tool.name, n, &props[*n]).is_none()));
    for name in names {
        let spec = &props[name];
        let must = required.contains(&name.as_str());
        if let Some(p) = plug(&tool.name, name, spec) {
            out += &format!("{name} = {p}\n");
        } else if must {
            let start = spec.get("default").map(show).unwrap_or_default();
            if let Some(e) = spec["enum"].as_array() {
                out += &format!("# {name} is one of: {}\n", e.iter().map(show).collect::<Vec<_>>().join(" | "));
            }
            out += &format!("{name} = {start}\n");
        } else {
            let hint = match (spec["enum"].as_array(), spec["type"].as_str()) {
                (Some(e), _) => e.iter().map(show).collect::<Vec<_>>().join(" | "),
                (None, Some(t)) => t.to_string(),
                _ => String::new(),
            };
            out += &format!("# {name} = {hint}\n");
        }
    }
    out
}

fn show(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), Into::into)
}

/// The labels that stand for what is on the desk.
const LABELS: [&str; 9] = ["@song", "@new-key", "@script", "@style", "@title", "@deck-a", "@deck-b", "@file-a", "@file-b"];

/// Turn arguments, for example from Claude, into lines.
pub fn from_args(args: &Map<String, Value>) -> String {
    args.iter()
        .map(|(k, v)| match v {
            // One line per parameter, so a value with line breaks is kept as quoted JSON.
            // A label stays bare: in quotes it would be a word like any other.
            Value::String(s) if !LABELS.contains(&s.as_str()) && (s.contains('\n') || s.starts_with(['"', '@'])) => format!("{k} = {v}\n"),
            _ => format!("{k} = {}\n", show(v)),
        })
        .collect()
}

pub fn resolve(tool: &Tool, text: &str, m: &Material) -> Result<Value, Fault> {
    let props = tool.schema["properties"].as_object().cloned().unwrap_or_default();
    let mut args = Map::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (name, value) = line.split_once('=').ok_or_else(|| Fault::deck(format!("Patch line has no \"=\": {line}")))?;
        let (name, value) = (name.trim(), value.trim());
        let Some(spec) = props.get(name) else {
            return Err(Fault::deck(format!("{} has no parameter called {name}", tool.name)));
        };
        if value.is_empty() {
            continue;
        }
        let value = read(name, value, spec, m)?;
        if let Some(l) = stray_label(&value) {
            return Err(Fault::deck(format!("{name} would send the label {l} itself, not what it stands for. Nothing was sent")));
        }
        args.insert(name.into(), value);
    }
    let missing: Vec<_> = tool.required().into_iter().filter(|r| !args.contains_key(*r)).collect();
    if missing.is_empty() { Ok(Value::Object(args)) } else { Err(Fault::deck(format!("Still needed: {}", missing.join(", ")))) }
}

/// A label still standing after everything is filled in. It must never be paid for.
fn stray_label(v: &Value) -> Option<&str> {
    match v {
        Value::String(s) => LABELS.contains(&s.trim()).then_some(s.trim()),
        Value::Array(a) => a.iter().find_map(stray_label),
        Value::Object(o) => o.values().find_map(stray_label),
        _ => None,
    }
}

/// What will really be sent, short enough to read: the first line and the length of long text.
pub fn preview(args: &Value) -> Value {
    let short = |v: &Value| match v {
        Value::String(s) if s.contains('\n') || s.chars().count() > 80 => {
            let first: String = s.lines().find(|l| !l.trim().is_empty()).unwrap_or("").chars().take(80).collect();
            Value::from(format!("{first} ... ({} characters)", s.chars().count()))
        }
        v => v.clone(),
    };
    args.as_object().into_iter().flatten().map(|(k, v)| (k.clone(), short(v))).collect::<Map<_, _>>().into()
}

fn read(name: &str, value: &str, spec: &Value, m: &Material) -> Result<Value, Fault> {
    let filled = |s: &str, what: &str| {
        if s.trim().is_empty() { Err(Fault::deck(format!("{name} is plugged into {what}, which is empty"))) } else { Ok(Value::from(s)) }
    };
    let audio = |i: usize| m.audio[i].as_ref().ok_or_else(|| Fault::deck(format!("{name}: deck {} is empty", ["A", "B"][i])));
    match value {
        "@script" => return filled(&m.script, "the script"),
        "@style" => return filled(&m.style, "the style board"),
        "@title" => return filled(&m.title, "the title"),
        "@song" => return filled(&m.song, "the song picked in the library, and none is"),
        "@new-key" => return filled(&m.key, "a new key"),
        "@deck-a" | "@deck-b" => {
            use base64::Engine;
            let wav = &audio(usize::from(value == "@deck-b"))?.0;
            return Ok(base64::engine::general_purpose::STANDARD.encode(wav).into());
        }
        "@file-a" | "@file-b" => return Ok(audio(usize::from(value == "@file-b"))?.1.clone().into()),
        _ => {}
    }
    let bad = |kind: &str| Fault::deck(format!("{name} should be {kind}, not \"{value}\""));
    let kinds: Vec<&str> = match &spec["type"] {
        Value::String(s) => vec![s],
        Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
        _ => spec["anyOf"].as_array().map(|a| a.iter().filter_map(|s| s["type"].as_str()).collect()).unwrap_or_default(),
    };
    if kinds.is_empty() || kinds.contains(&"string") {
        let text = if value.starts_with('"') { serde_json::from_str(value).unwrap_or_else(|_| value.to_string()) } else { value.to_string() };
        return Ok(text.into());
    }
    let parsed: Value = serde_json::from_str(value).map_err(|_| bad(&kinds.join(" or ")))?;
    let fits = kinds.iter().any(|k| match *k {
        "integer" => parsed.is_i64() || parsed.is_u64(),
        "number" => parsed.is_number(),
        "boolean" => parsed.is_boolean(),
        "array" => parsed.is_array(),
        "object" => parsed.is_object(),
        "null" => parsed.is_null(),
        _ => true,
    });
    if fits { Ok(parsed) } else { Err(bad(&kinds.join(" or "))) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tool() -> Tool {
        Tool::from_mcp(&json!({"name": "make_song", "description": "Uses credits.", "inputSchema": {
            "required": ["lyrics", "count"],
            "properties": {"model": {"enum": ["a", "b"]}, "count": {"type": "integer"}, "lyrics": {"type": "string"},
                           "instrumental": {"type": "boolean"}, "style": {"type": "string"}}}}))
        .unwrap()
    }

    #[test]
    fn the_deck_plugs_itself_in() {
        let l = lines(&tool());
        assert!(l.contains("lyrics = @script\n") && l.contains("style = @style\n"));
        assert!(l.contains("count = \n") && l.contains("# model = a | b\n") && l.contains("# instrumental = boolean\n"), "{l}");
        assert!(!tool().read_only, "a tool that doesn't say it is free is treated as if it costs");
        assert!(!tool().may_tell_credits());
    }

    #[test]
    fn values_take_the_type_suno_asked_for() {
        let m = Material { script: "[Verse]\nhello".into(), ..Default::default() };
        let v = resolve(&tool(), "lyrics = @script\ncount = 2\ninstrumental = true", &m).unwrap();
        assert_eq!(v, json!({"lyrics": "[Verse]\nhello", "count": 2, "instrumental": true}));
        for (text, says) in [
            ("lyrics = hi", "Still needed: count"),
            ("lyrics = hi\ncount = two", "should be integer"),
            ("lyrics = hi\ncount = 1\nstyle = @style", "which is empty"),
            ("nope = 1", "no parameter called nope"),
        ] {
            let e = resolve(&tool(), text, &m).unwrap_err();
            assert!(e.text.contains(says), "{e}");
            assert_eq!(e.origin, crate::Origin::Deck);
        }
    }

    #[test]
    fn claude_can_send_several_lines_in_one_value() {
        let args = json!({"lyrics": "a\nb", "count": 1});
        let text = from_args(args.as_object().unwrap());
        assert_eq!(resolve(&tool(), &text, &Material::default()).unwrap(), args);
    }

    #[test]
    fn labels_from_claude_become_the_words_on_the_desk() {
        let args = json!({"lyrics": "@script", "style": "@style", "count": 1});
        let m = Material { script: "real words".into(), style: "dark".into(), ..Default::default() };
        let sent = resolve(&tool(), &from_args(args.as_object().unwrap()), &m).unwrap();
        assert_eq!(sent, json!({"lyrics": "real words", "style": "dark", "count": 1}));
    }

    #[test]
    fn a_label_is_never_sent_as_a_word() {
        let m = Material { script: "real words".into(), ..Default::default() };
        for text in ["lyrics = \"@script\"\ncount = 1", "lyrics = hi\ncount = 1\nextra = {\"a\": [\"@deck-a\"]}"] {
            let mut t = tool();
            t.schema["properties"]["extra"] = json!({"type": "object"});
            let e = resolve(&t, text, &m).unwrap_err();
            assert!(e.text.contains("label"), "{e}");
        }
        let ok = resolve(&tool(), "lyrics = \"@someone sings\"\ncount = 1", &m).unwrap();
        assert_eq!(ok["lyrics"], "@someone sings", "other words may start with @");
    }

    #[test]
    fn the_picked_song_and_a_fresh_key_plug_themselves_in() {
        let t = Tool::from_mcp(&json!({"name": "audio-covers-create", "inputSchema": {"required": ["id", "idempotency_key"],
            "properties": {"id": {"type": "string"}, "idempotency_key": {"type": "string"}}}}))
        .unwrap();
        let m = Material { song: "s1".into(), key: "k1".into(), ..Default::default() };
        assert_eq!(resolve(&t, &lines(&t), &m).unwrap(), json!({"id": "s1", "idempotency_key": "k1"}));
        assert!(resolve(&t, &lines(&t), &Material::default()).is_err(), "no song picked");
    }
}
