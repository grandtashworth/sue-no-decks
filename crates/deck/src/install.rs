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
    p.shade(Rect::new(2.0, 2.0, 60.0, 60.0), 10.0, (62, 68, 72), ink::STEEL_DARK);
    p.fill(Rect::new(8.0, 9.0, 48.0, 33.0), 4.0, ink::VOID, 1.0);
    for (i, h) in [6.0, 14.0, 22.0, 12.0, 27.0, 18.0, 8.0, 15.0, 5.0].into_iter().enumerate() {
        p.fill(Rect::new(11.5 + i as f32 * 4.7, 25.5 - h / 2.0, 3.0, h), 1.0, if i == 4 { ink::AMBER } else { ink::PHOSPHOR }, 1.0);
    }
    for i in 0..5 {
        p.fill(Rect::new(9.0 + i as f32 * 9.6, 48.0, 7.4, 7.0), 1.5, if i == 0 { ink::BRIGHT } else { ink::TAPE }, 1.0);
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
    let share = home.join(".local/share");
    let png = icon(256).ok_or_else(|| Fault::deck("no icon"))?.encode_png().map_err(Fault::deck)?;
    write_file(&share.join("icons/hicolor/256x256/apps/sue-no-decks.png"), &png, false).map_err(Fault::deck)?;
    let entry = include_str!("../../../packaging/sue-no-decks.desktop").replace("Exec=sue-no-decks", &format!("Exec=\"{}\"", bin.display()));
    write_file(&share.join("applications/sue-no-decks.desktop"), entry.as_bytes(), false).map_err(Fault::deck)?;
    let _ = std::process::Command::new("update-desktop-database").arg(share.join("applications")).status();
    println!("Installed {}. Sue-No-Decks is in your applications menu.", bin.display());
    Ok(())
}

pub fn snapshot(file: &str, w: u32, h: u32, demo: bool) -> Result<(), Fault> {
    let mut app = App::new(std::env::current_dir().map_err(Fault::deck)?, Arc::new(|_| {}));
    app.config = Default::default();
    if demo {
        fill(&mut app);
    }
    let fonts = Fonts::new();
    let start = std::time::Instant::now();
    let mut view = View::new(&app, &fonts, w, h).ok_or_else(|| Fault::deck("that size can't be drawn"))?;
    let chrome = start.elapsed();
    view.update(&app, &fonts);
    let all = start.elapsed();
    if demo {
        app.act(app::Act::Tag(0, 4));
        let t = std::time::Instant::now();
        let n = view.update(&app, &fonts).map_or(0, |c| c.len());
        println!("one key pressed: {n} parts redrawn in {:.2?}", t.elapsed());
    }
    println!("housing {chrome:.1?}, everything {all:.1?}");
    let png = view.frame.encode_png().map_err(Fault::deck)?;
    write_file(file.as_ref(), &png, false).map_err(Fault::deck)
}

/// Something to look at. It says nothing about any real account.
fn fill(app: &mut App) {
    app.project = Some(Project { root: "/music/cold-harbour".into(), prefs: Prefs::default() });
    app.title.set("Cold Harbour");
    app.script.set("[Intro]\n\n[Verse]\nThe cranes stopped turning years ago\nbut something down there hums\nA light on in the pilot house\nfor ships that never come\n\n[Chorus]\nCold harbour, hold your breath\nCold harbour, hold the line\n\n[Outro]\n");
    app.style.set("tape hiss, distant foghorn");
    app.tags = ["industrial", "darkwave", "analog synth", "drum machine", "cello", "deep voice", "dark", "slow"].map(String::from).into();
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
    app.limits = Limits { five_hour: Some(Gauge { used: 41.0, resets_at: 0 }), week: Some(Gauge { used: 78.0, resets_at: 0 }) };
    app.ledger = Default::default();
    app.say(Origin::Deck, Level::Info, "Project cold-harbour is on the desk");
    app.say(Origin::Deck, Level::Good, "Deck A: 24.0 s loaded");
    app.say(Origin::Claude, Level::Info, "write");
    app.say(Origin::Line, Level::Fault, "Suno didn't answer: no connection. This is what a broken line looks like");
    app.say(Origin::Suno, Level::Fault, "This is where Suno's own refusals appear, in Suno's own words");
}
