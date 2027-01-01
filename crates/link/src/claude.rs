//! The deck as an MCP server, for Claude Code. It can do everything on the deck except
//! spend: a tool that may cost credits fires only while a person holds the deck armed.

use decks_core::{Fault, project::Project};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::PathBuf;

fn tools() -> Value {
    let none = json!({ "type": "object", "properties": {} });
    let deck = json!({ "type": "string", "enum": ["a", "b"] });
    json!([
        { "name": "deck_open", "description": "Open the Sue-No-Decks window for a project folder. If the folder has no .sue-no-decks.toml the window asks the person whether it is the right one.",
          "inputSchema": { "type": "object", "properties": { "folder": { "type": "string", "description": "Absolute path. Defaults to the current project." } } } },
        { "name": "deck_status", "description": "Everything on the deck now: title, script, style, both audio decks, the patch, whether it is armed, Suno credits left and spent today, and how much of Claude's own 5-hour and weekly allowance is used.",
          "inputSchema": none, "annotations": { "readOnlyHint": true } },
        { "name": "deck_write", "description": "Change the title, script or style on the deck. Free. Only what you send is changed. `tags` replaces the picked style buttons and use words from deck_status `board`, each with an adjective in front if you like (\"mournful cello\"); anything else goes in `style`. In the script, [Verse 1: whispered] is a part with directions, and a line like [Crowd cheering] is a direction. `sung_as` gives Suno another spelling for words it says wrong (\"read\": \"red\") and leaves the script as it is. `leave_out` lists what the song should do without.",
          "inputSchema": { "type": "object", "properties": { "title": { "type": "string" }, "script": { "type": "string", "description": "Lyrics, with [Verse] style section marks." }, "style": { "type": "string" }, "tags": { "type": "array", "items": { "type": "string" } }, "leave_out": { "type": "array", "items": { "type": "string" } }, "sung_as": { "type": "object", "additionalProperties": { "type": "string" } } } } },
        { "name": "deck_audio", "description": "Work on audio locally. Free. Times are in seconds; leave them out for the whole clip. `splice` puts the other deck's selection in at `from`, and `lay` puts it over what is there, both playing. `keep` copies `from`-`to` into the project's samples folder and leaves the deck as it is. `split_and_score` splits the whole song into voice, guitar, bass, piano, drums and the rest as WAV files, and writes the notes as Guitar Pro 5 (TuxGuitar), MIDI and MusicXML in the project's parts folder; it can take four times as long as the music lasts. `score` only writes the notes, for a recording of one instrument. Both are drafts by ear: say so. `next` puts a finished sound from `path` in the person's player and on top of the list of what plays next, without starting it or interrupting what plays: do that with everything you make. It needs no deck to be free, so give either. `voice` runs the voice rack with the settings given in `voice`.",
          "inputSchema": { "type": "object", "required": ["deck", "action"], "properties": { "deck": deck,
            "action": { "type": "string", "enum": ["load", "save", "keep", "trim", "cut", "splice", "lay", "fade_in", "fade_out", "normalise", "reverse", "voice", "speed", "undo", "play", "stop", "split_and_score", "score", "next", "stereo"] },
            "path": { "type": "string", "description": "For load and next. `stereo` needs none: it makes a wide version of the song in the player, as a new file." }, "title": { "type": "string", "description": "For next: what the person sees." }, "from": { "type": "number" }, "to": { "type": "number" },
            "speed": { "type": "number", "description": "For speed: percent, 25-400. 100 is as it was. Cuts and saves are at the speed the deck has." }, "tape": { "type": "boolean", "description": "For speed: the pitch goes along, as on a tape. Otherwise it stays." },
            "voice": { "type": "object", "description": "low_cut Hz 0-400, gate 0-1, warmth dB -12-12, presence dB -12-12, squeeze 0-1, pitch semitones -12-12, gain dB -24-24" } } } },
        { "name": "deck_build", "description": "Build a song from pads on the BUILD A SONG page. Free and local. The answer lists the pads (0-7 are the desk's own drums, bass, chords and lead in A minor or major; 8-23 are the person's), the blocks and the speed; call it with nothing to read them. `music` picks what kind of music pads 0-7 play (one of `kinds_of_music`), and `weird` (0-3) how odd. `mood` (one of `moods`, empty for none) picks sounds, key, speed and players that suit a feeling. `style` (one of `styles`, empty for as in the music) says how the notes are played: how they join, swing, slide and ring. `effects` says what they go through: one of `effect_sets`, or a list such as \"ECHO 3, HALL 2\" (0-5; SQUEEZE, WAH, DIRT, AMP, PHASER, FLANGER, CHORUS, TREMOLO, CRUSH, TAPE, RADIO, WIDE, ECHO, ROOM, HALL), empty for as in the music. `players` gives each of DRUMS, BASS, CHORDS, LEAD and MY PADS their own `pedals`, a board written in the order the sound goes through it, such as \"GREEN WITH ENVY 3 6 > WRECK-TIFIER 8 7 4 6 > FOUR TWELVES AND A FUNERAL 7 5\" (dials 0-10, in the order the answer lists under `pedals`; empty for none), and their place: `back` 0 (right in front) to 10 (against the back wall), null for as in the music, and `side` -5 (left) to 5. Bringing one player forward and others back often helps more than changing how loud they are. `private_sounds` also plays packs of unknown origin: only if the person asks, and never for a song they want to publish. `surprise` lays out a whole song and plays it. `chop` finds the beat of the song at `path` and puts pieces of two bars on pads; `add_sound` puts a file on one pad. `parts` replaces the parts of the song: each has the count `at` which it begins, a `name`, a `time` signature (one of `times`), a `speed` against the rest of the song (1 is the same) and `speed_to`, which it gets to by its end, `loud` and `loud_to` (from `loudness`) in the same way, and a `touch` (one of `touches`). Send `parts` together with `blocks`, because counts are eighths in 6/8 and quarters in 4/4. `struck_with` is FINGERS, PICK, SLAP or PALM MUTED for the bass, empty for what suits. `blocks` replaces the whole arrangement. The person can `undo` everything.",
          "inputSchema": { "type": "object", "properties": { "action": { "type": "string", "enum": ["surprise", "play", "stop", "undo", "chop", "add_sound"] },
            "music": { "type": "string" }, "weird": { "type": "integer", "minimum": 0, "maximum": 3 }, "private_sounds": { "type": "boolean" }, "own_samples": { "type": "boolean", "description": "Drums and notes out of the person's own songs first (TAKE APART fills that shelf)." }, "mood": { "type": "string" }, "style": { "type": "string" }, "effects": { "type": "string" },
            "players": { "type": "object", "additionalProperties": { "type": "object", "properties": { "pedals": { "type": "string" }, "back": { "type": ["number", "null"] }, "side": { "type": "number" } } } },
            "struck_with": { "type": "string" }, "count_in": { "type": "boolean", "description": "A bar of clicks before it plays." },
            "parts": { "type": "array", "items": { "type": "object", "required": ["at"], "properties": { "at": { "type": "integer" }, "name": { "type": "string" }, "time": { "type": "string" }, "speed": { "type": "number" }, "speed_to": { "type": "number" }, "loud": { "type": "string" }, "loud_to": { "type": "string" }, "touch": { "type": "string" } } } },
            "path": { "type": "string" }, "bpm": { "type": "number", "description": "56-200" },
            "blocks": { "type": "array", "items": { "type": "object", "required": ["pad", "at"], "properties": { "pad": { "type": "integer" }, "at": { "type": "integer", "description": "In counts from the start. A bar has as many as its time signature says: 4 in 4/4, 6 in 6/8, 7 in 7/8." }, "beats": { "type": "integer", "description": "Longer than the pad's sound repeats it." }, "lane": { "type": "string", "enum": ["DRUMS", "BASS", "CHORDS", "LEAD", "SONG", "EXTRA"], "description": "Leave it out for the pad's own. Blocks on one lane never overlap: the later one wins." } } } } } } },
        { "name": "deck_tracks", "description": "The page ALL TRACKS, which shows a piece of music on a timeline inside the desk: use it to show the person something with tracks, instead of sending them to a file or a browser. Free and local. Call it with nothing to read the tracks and clips. `show` turns to the page; with `file` (a table in the project's tracks folder: title, tracks with a name, level and `marks` {at, long, note, name} for each sample inside, pieces with track, name, file, at and long in seconds, beats, bars, and `wrap`, the length of the whole when it is a loop) it puts that there; what was there is kept in a file beside it, and undo brings it back. `loop_clip` finds the best place for a clip to go round and fades it over so there is no seam; again takes that back. Clips that go round in different times make music that hardly ever repeats. `round` plays from `from` to `to` over and over, and without them no more.",
          "inputSchema": { "type": "object", "properties": { "action": { "type": "string", "enum": ["show", "play", "stop", "round", "loop_clip", "undo"] }, "file": { "type": "string", "description": "For show: from the project folder, or absolute." }, "from": { "type": "number" }, "to": { "type": "number" }, "clip": { "type": "integer" } } } },
        { "name": "deck_tools", "description": "Suno's own tools for this account, exactly as Suno lists them, with parameters, whether each needs arming, and its price.",
          "inputSchema": { "type": "object", "properties": { "name": { "type": "string", "description": "One tool, with its full schema." } } }, "annotations": { "readOnlyHint": true } },
        { "name": "deck_library", "description": "The person's own Suno songs, catalogued on this computer, newest first. Free. `search` looks in title, style and model. `pick` puts a song in the player and behind the \"@song\" label. `action` plays it or puts it on a deck. `hear` says HERE (on this computer), FREE (downloaded before) or 1 DL (playing it here would use a download, which only the person can agree to; its url plays free in a browser).",
          "inputSchema": { "type": "object", "properties": { "search": { "type": "string" }, "limit": { "type": "integer" }, "pick": { "type": "string", "description": "A song id." }, "action": { "type": "string", "enum": ["play", "stop", "deck_a", "deck_b"] } } } },
        { "name": "deck_patch", "description": "Put a Suno tool on the patch bay with its arguments, ready to fire. Free. Use \"@script\", \"@style\", \"@title\", \"@song\" (the picked song's id), \"@new-key\" (for idempotency_key), \"@deck-a\" (base64 WAV) or \"@file-a\" (saved path) to plug in what is on the deck. The answer's `will_send` is what Suno will really get: check it before asking for ARM.",
          "inputSchema": { "type": "object", "required": ["tool"], "properties": { "tool": { "type": "string" }, "arguments": { "type": "object" } } } },
        { "name": "deck_fire", "description": "Send the patch to Suno and wait for the answer. A tool that may cost credits is refused unless the person has pressed ARM on the deck: say what it will do and its price, then ask them to arm it. Never try to get round this.",
          "inputSchema": none, "annotations": { "destructiveHint": true } },
        { "name": "deck_console", "description": "The last messages on the deck's console, each marked DECK, SUNO, LINE (the connection) or CLAUDE.",
          "inputSchema": { "type": "object", "properties": { "lines": { "type": "integer" } } }, "annotations": { "readOnlyHint": true } }
    ])
}

fn here() -> PathBuf {
    // A Claude that sits inside a desk works that one, whatever folder it is in itself.
    if let Some(desk) = std::env::var_os(crate::DESK) {
        return desk.into();
    }
    let from = std::env::var_os("CLAUDE_PROJECT_DIR").map(PathBuf::from).or_else(|| std::env::current_dir().ok()).unwrap_or_default();
    Project::find(&from).unwrap_or(from)
}

/// This program's file. After an update the running copy's own file is gone, and Linux says so
/// at the end of its name; the new one is in its place.
fn program() -> PathBuf {
    let me = std::env::current_exe().unwrap_or_default();
    if me.is_file() {
        return me;
    }
    let name = me.to_string_lossy();
    let new = PathBuf::from(name.strip_suffix(" (deleted)").unwrap_or(&name));
    if new.is_file() { new } else { "sue-no-decks".into() }
}

fn open(folder: Option<&str>) -> Result<Value, Fault> {
    use std::process::{Command, Stdio};
    let folder = folder.map_or_else(here, PathBuf::from);
    if !folder.is_dir() {
        return Err(Fault::deck(format!("{} is not a folder", folder.display())));
    }
    if crate::send(&folder, &json!({ "do": "raise" })).is_ok() {
        return Ok("The deck is already open, so it was brought to the front.".into());
    }
    let me = program();
    let mut deck = Command::new(me);
    deck.arg("--project").arg(&folder).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    std::os::unix::process::CommandExt::process_group(&mut deck, 0);
    let mut child = deck.spawn().map_err(|e| Fault::deck(format!("Can't open the deck: {e}")))?;
    std::thread::spawn(move || child.wait());
    Ok(match Project::open(&folder)? {
        Some(_) => format!("Opening the deck for {}.", folder.display()),
        None => format!("{} has no deck yet. The window is asking the person whether it is the right folder.", folder.display()),
    }
    .into())
}

fn call(project: &mut PathBuf, name: &str, args: &Value) -> Result<Value, Fault> {
    if name == "deck_open" {
        let folder = args["folder"].as_str();
        let said = open(folder)?;
        *project = folder.map_or_else(here, PathBuf::from);
        return Ok(said);
    }
    let verb = name.strip_prefix("deck_").ok_or_else(|| Fault::deck(format!("There is no tool called {name}")))?;
    let mut ask = json!({ "do": verb });
    for (k, v) in args.as_object().into_iter().flatten() {
        if k != "do" {
            ask[k] = v.clone();
        }
    }
    crate::send(project, &ask)
}

/// Serve MCP on stdin and stdout until Claude hangs up.
pub fn serve(version: &str) {
    let mut project = here();
    let mut out = std::io::stdout();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(ask) = serde_json::from_str::<Value>(&line) else { continue };
        if let Some(answer) = respond(&ask, &mut project, version)
            && writeln!(out, "{answer}").and_then(|()| out.flush()).is_err()
        {
            return;
        }
    }
}

fn respond(ask: &Value, project: &mut PathBuf, version: &str) -> Option<Value> {
    let id = ask.get("id")?.clone();
    let params = &ask["params"];
    let result = match ask["method"].as_str()? {
        "initialize" => json!({
            "protocolVersion": params["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "sue-no-decks", "version": version },
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let r = call(project, params["name"].as_str().unwrap_or(""), &params["arguments"]);
            let (text, bad) = match r {
                Ok(v) => match v["fault"].as_str() {
                    Some(f) => (f.to_string(), true),
                    None => (v.as_str().map_or_else(|| serde_json::to_string_pretty(&v).unwrap_or_default(), Into::into), false),
                },
                Err(f) => (f.to_string(), true),
            };
            json!({ "content": [{ "type": "text", "text": text }], "isError": bad })
        }
        m => return Some(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("No method {m}") } })),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

#[test]
fn claude_is_told_whose_fault_it_was() {
    let mut p = PathBuf::from("/nonexistent");
    let mut ask = |v: Value| respond(&v, &mut p, "0");
    assert!(ask(json!({ "method": "notifications/initialized" })).is_none());
    assert_eq!(ask(json!({ "id": 1, "method": "tools/list" })).unwrap()["result"]["tools"].as_array().unwrap().len(), 11);
    let r = ask(json!({ "id": 2, "method": "tools/call", "params": { "name": "deck_status" } })).unwrap();
    assert_eq!(r["result"]["isError"], true);
    assert!(r["result"]["content"][0]["text"].as_str().unwrap().starts_with("[DECK]"));
}
