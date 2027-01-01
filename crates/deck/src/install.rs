//! Getting into the applications menu, the icon, and pictures of the desk for checking.

use crate::app::App;
use crate::paint::{Fonts, Painter, Rect, ink};
use crate::{View, app};
use decks_core::audio::{Clip, RATE};
use decks_core::limits::{Gauge, Limits};
use decks_core::project::{Prefs, Project};
use decks_core::{Fault, Level, Origin, write_file};
use std::path::PathBuf;
use std::sync::Arc;
use tiny_skia::Pixmap;

pub fn icon(size: u32) -> Option<Pixmap> {
    let fonts = Fonts::new();
    let mut p = Painter::new(Pixmap::new(size, size)?, &fonts, size as f32 / 64.0, (0.0, 0.0));
    p.fill(Rect::new(1.0, 1.0, 62.0, 62.0), 11.0, ink::VOID, 1.0);
    p.shade(Rect::new(2.0, 2.0, 60.0, 60.0), 10.0, (96, 100, 88), ink::STEEL_DARK);
    p.fill(Rect::new(8.0, 9.0, 48.0, 33.0), 4.0, ink::VOID, 1.0);
    for (i, h) in [6.0, 14.0, 22.0, 12.0, 27.0, 18.0, 8.0, 15.0, 5.0].into_iter().enumerate() {
        p.fill(Rect::new(11.5 + i as f32 * 4.7, 25.5 - h / 2.0, 3.0, h), 1.0, if i == 4 { ink::AMBER } else { ink::PHOSPHOR }, 1.0);
    }
    for i in 0..5 {
        p.fill(Rect::new(9.0 + i as f32 * 9.6, 48.0, 7.4, 7.0), 1.5, if i == 0 { ink::BRIGHT } else { ink::BRASS }, 1.0);
    }
    Some(p.pix)
}

/// Copies the program and adds a menu entry, all inside the person's own folders.
pub fn install() -> Result<(), Fault> {
    let home = std::env::var_os("HOME").map(PathBuf::from).ok_or_else(|| Fault::deck("HOME is not set"))?;
    let bin = home.join(".local/bin/sue-no-decks");
    let me = std::env::current_exe().map_err(Fault::deck)?;
    if bin.canonicalize().ok().as_ref() != Some(&me) {
        let bytes = std::fs::read(&me).map_err(Fault::deck)?;
        write_file(&bin, &bytes, false).map_err(Fault::deck)?;
        std::fs::set_permissions(&bin, std::os::unix::fs::PermissionsExt::from_mode(0o755)).map_err(Fault::deck)?;
    }
    // The listener and the program that runs plugins live beside it.
    let there = bin.canonicalize().ok().as_ref() == Some(&me);
    for (name, without) in [("sue-no-decks-ear", "songs can't be split or written down"), ("sue-no-decks-plug", "plugins can't be used")] {
        let from = me.with_file_name(name);
        if !from.is_file() {
            println!("{name} is not beside this program, so {without}. Build it with: cargo build --release");
        } else if !there {
            let to = bin.with_file_name(name);
            write_file(&to, &std::fs::read(&from).map_err(Fault::deck)?, false).map_err(Fault::deck)?;
            std::fs::set_permissions(&to, std::os::unix::fs::PermissionsExt::from_mode(0o755)).map_err(Fault::deck)?;
        }
    }
    let share = home.join(".local/share");
    let png = icon(256).ok_or_else(|| Fault::deck("no icon"))?.encode_png().map_err(Fault::deck)?;
    write_file(&share.join("icons/hicolor/256x256/apps/sue-no-decks.png"), &png, false).map_err(Fault::deck)?;
    let entry = include_str!("../../../packaging/sue-no-decks.desktop").replace("Exec=sue-no-decks", &format!("Exec=\"{}\"", bin.display()));
    write_file(&share.join("applications/sue-no-decks.desktop"), entry.as_bytes(), false).map_err(Fault::deck)?;
    let _ = std::process::Command::new("update-desktop-database").arg(share.join("applications")).status();
    println!("Installed {}. Sue-No-Decks is in your applications menu.", bin.display());
    Ok(())
}

pub fn snapshot(file: &str, w: u32, h: u32, demo: bool, page: usize, step: usize) -> Result<(), Fault> {
    let mut app = App::new(std::env::current_dir().map_err(Fault::deck)?, Arc::new(|_| {}));
    app.config = Default::default();
    if demo {
        fill(&mut app, true);
    }
    // On TAKE APART: one loop large instead of everybody.
    app.apart.one = step > 0;
    app.guide(crate::guide::Guide::Step(step));
    if let Some(p) = crate::pages::PAGES.get(page) {
        app.turn(p.0);
        if demo {
            app.casting.demo();
            app.like.demo();
            app.levels.demo();
            app.records.demo();
            app.talk_demo();
        }
    }
    // A song of the songbook to look at, on its page.
    if let Some(f) = std::env::var_os("SONG") {
        app.charts.show(std::path::Path::new(&f));
    }
    let fonts = Fonts::new();
    let start = std::time::Instant::now();
    let mut view = View::new(&app, &fonts, w, h, None).ok_or_else(|| Fault::deck("that size can't be drawn"))?;
    let chrome = start.elapsed();
    view.update(&app, &fonts, None);
    let all = start.elapsed();
    if demo {
        app.act(app::Act::Tag(0, 4));
        let t = std::time::Instant::now();
        let n = view.update(&app, &fonts, None).map_or(0, |c| c.len());
        app.bench.at += 1.0;
        view.update(&app, &fonts, None);
        app.bench.at += 0.2;
        let m = std::time::Instant::now();
        view.update(&app, &fonts, None);
        println!("the line moved: {:.2?}", m.elapsed());
        println!("one key pressed: {n} parts redrawn in {:.2?}", t.elapsed());
    }
    let png = view.frame.encode_png().map_err(Fault::deck)?;
    if demo {
        // Letters are known by now, as they are to anybody who has been here for a minute.
        let t = std::time::Instant::now();
        View::new(&app, &fonts, w, h, Some(view)).map(|mut v| v.update(&app, &fonts, None));
        println!("the page turned: {:.1?}", t.elapsed());
    }
    println!("housing {chrome:.1?}, everything {all:.1?}");
    write_file(file.as_ref(), &png, false).map_err(Fault::deck)
}

/// Something to look at. It says nothing about any real account.
/// With `sounds` the built song is really played, which takes a while.
pub fn fill(app: &mut App, sounds: bool) {
    app.project = Some(Project { root: "/music/cold-harbour".into(), prefs: Prefs::default() });
    app.plugs.heat = 1.0;
    app.title.set("Cold Harbour");
    app.script.set("[Intro]\n\n[Verse]\nThe cranes stopped turning years ago\nbut something down there hums\nA light on in the pilot house\nfor ships that never come\n\n[Chorus]\nCold harbour, hold your breath\nCold harbour, hold the line\n\n[Outro]\n");
    app.style.set("tape hiss, distant foghorn");
    app.wish.set("Slower, with a cello, and let a woman sing it.");
    app.sing = crate::pages::Sing::Mine;
    app.tags = ["industrial", "darkwave", "analog synth", "drum machine", "mournful cello", "deep voice", "dark", "slow"].map(String::from).into();
    app.voice.low_cut = 90.0;
    app.voice.warmth = 3.0;
    app.voice.squeeze = 0.4;
    app.voice.pitch = -2.0;
    let wave = |seconds: usize, a: f32| Clip {
        frames: (0..seconds * RATE as usize)
            .map(|i| {
                let t = i as f32 / RATE as f32;
                let beat = (-(t * 2.0 % 1.0) * 3.0).exp() * 0.7 + 0.25 * (t * 0.7 + a).sin().abs();
                [(t * 220.0).sin() * beat * (0.55 + 0.4 * (t * a).sin()); 2]
            })
            .collect(),
    };
    for (d, (name, s, a)) in [("foghorn-loop.wav", 24, 0.31), ("MIC", 11, 1.3)].into_iter().enumerate() {
        app.decks[d].clip = Arc::new(wave(s, a));
        app.decks[d].name = name.into();
        app.decks[d].version = 1;
    }
    app.decks[0].mark = (6 * RATE as usize, 11 * RATE as usize);
    app.decks[0].at = 9 * RATE as usize;
    app.apart.demo();
    app.tracks.demo();
    app.stomps.demo();
    app.plugs.demo();
    app.charts.demo();
    app.booth.demo();
    app.notepad.demo();
    app.rolo.demo();
    app.band.demo(&[3]);
    let rigs = [
        (0, "THE LONG HUG 4 6 > HOT PLATE 3 3"),
        (1, "THE LONG HUG 7 4 > (GREEN WITH ENVY 3 3) > BOTTOM FEEDER 5 6 5 5 > THE FRIDGE 7 5"),
        (2, "GOOD VIBES ONLY 3 6 > CATHEDRAL OF DOUBT 4 6"),
        (3, "GREEN WITH ENVY 6 5 > MARTIAL LAW 8 4 7 5 > FOUR TWELVES AND A FUNERAL 5 5 > SPACE ECCCHO 4 4 3"),
    ];
    for (i, b) in rigs {
        app.bench.song.set_rig(i, decks_core::pedals::Rig { board: b.into(), ..Default::default() });
    }
    let own = [("0:16 Cold Harbour", 8), ("0:48 Cold Harbour", 8), ("1:20 Cold Harbour", 8), ("foghorn", 4)];
    for (i, (name, beats)) in own.into_iter().enumerate() {
        app.bench.song.pads.push(decks_core::song::Pad { slot: 8 + i, name: name.into(), file: "none.wav".into(), beats, fits: true });
    }
    // The kit's own song, with one of the pieces over it.
    let pads = std::mem::take(&mut app.bench.song.pads);
    app.bench.song.music = "DARKWAVE".into();
    app.bench.song.surprise(4);
    app.bench.song.pads = pads;
    if sounds {
        let (sounds, _) = app.bench.song.sounds(std::path::Path::new("/nonexistent"), None);
        let song = app.bench.song.clone();
        app.tuned(song, sounds, vec![]);
    }
    (app.bench.held, app.bench.picked, app.bench.at) = (Some(4), Some(2), 34.0);
    app.limits = Limits { five_hour: Some(Gauge { used: 41.0, resets_at: 0 }), week: Some(Gauge { used: 78.0, resets_at: 0 }) };
    app.ledger = Default::default();
    app.wire = app::Wire::On;
    app.costs = serde_json::json!({ "sound": { "default_cost": 1 }, "midi_transcription": { "default_cost": 10 },
        "two_stem_split": { "default_cost": 10 }, "twelve_stem_split": { "default_cost": 50 } });
    app.tools = decks_core::board::TOOLS
        .iter()
        .map(|(n, _)| decks_core::patch::Tool {
            name: n.to_string(),
            title: n.to_string(),
            about: "What Suno says about this tool. ".into(),
            schema: serde_json::json!({ "required": ["id", "idempotency_key"], "properties": { "id": { "type": "string" }, "lyrics": { "type": "string" },
                "style": { "type": "string" }, "title": { "type": "string" }, "idempotency_key": { "type": "string" } } }),
            read_only: ["list", "retrieve", "wait", "library", "search", "liked", "clips", "get", "show", "me", "usage", "costs", "analysis", "models", "alignment", "start"]
                .iter()
                .any(|e| n.ends_with(e))
                || matches!(*n, "visuals-download" | "account-upgrade"),
        })
        .collect();
    (app.credits, app.downloads) = (Some(2310), Some(18));
    app.library = Default::default();
    let song = |i: usize, title: &str, len: f64, model: &str, unlocked| decks_core::library::Song {
        id: format!("demo-{i}"),
        title: title.into(),
        duration: len,
        model: model.into(),
        created_at: format!("2026-12-{:02}", 26 - i),
        unlocked,
        ..Default::default()
    };
    app.library.merge(vec![
        song(0, "Cold Harbour", 203.0, "v6", false),
        song(1, "Cold Harbour (first take)", 198.0, "v6", true),
        song(2, "Pilot House", 176.0, "v6-wild", false),
        song(3, "Nobody Maintains the Lights", 241.0, "v6", true),
        song(4, "Slipway", 155.0, "v6-mini", false),
        song(5, "Harbour Bell, a very long title that goes on past the edge of its row and then some more", 164.0, "v6", false),
        song(6, "Rust Choir", 222.0, "v6", false),
        song(7, "Low Water", 187.0, "v6", false),
    ]);
    app.library.arrived("demo-1");
    app.act(app::Act::Song(1));
    app.track =
        Some(app::Track { id: "demo-1".into(), title: "Cold Harbour (first take)".into(), clip: Arc::new(wave(20, 0.4)), at: 7 * RATE as usize });
    app.act(app::Act::Tool(1));
    app.console.clear();
    app.files.dir = "/music/cold-harbour/parts/Cold Harbour".into();
    app.files.all = [
        ("bass.wav", 34),
        ("drums.wav", 34),
        ("guitar.wav", 34),
        ("other.wav", 34),
        ("piano.wav", 34),
        ("song.wav", 34),
        ("vocals.wav", 34),
        ("Cold Harbour.gp5", 0),
        ("Cold Harbour.mid", 0),
        ("Cold Harbour.musicxml", 1),
    ]
    .into_iter()
    .map(|(name, mb)| {
        let path = app.files.dir.join(name);
        decks_core::files::Entry {
            name: name.into(),
            kind: decks_core::files::kind(&path).unwrap_or(decks_core::files::Kind::Sound),
            path,
            bytes: (mb << 20) + 41_000,
        }
    })
    .collect();
    app.files.picked = Some(7);
    app.hover = Some(app::Act::Tool(1));
    app.say(Origin::Deck, Level::Info, "Project cold-harbour is on the desk");
    app.say(Origin::Deck, Level::Good, "Deck A: 24.0 s loaded");
    app.say(Origin::Claude, Level::Info, "write");
    app.say(Origin::Line, Level::Fault, "Suno didn't answer: no connection. This is what a broken line looks like");
    app.say(Origin::Suno, Level::Fault, "This is where Suno's own refusals appear, in Suno's own words");
}
