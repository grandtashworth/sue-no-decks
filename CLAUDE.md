# CLAUDE.md

Sue-No-Decks is a one-window audio desk for Suno, in Rust, with a Claude Code plugin. `README.md` says what it does for a user. The `CLAUDE.md` in the folder above, if there is one, is about another project.

## Commands

```sh
cargo build                                   # use this day to day; --release takes minutes
cargo test --workspace
cargo test -p sue-no-decks -- --ignored         # recording and playback, through a made-up input
cargo clippy --all-targets -- -D warnings     # CI fails on any warning
cargo fmt
target/debug/sue-no-decks --snapshot /tmp/a.png --size 2880x1620 --demo   # look at the desk without a window
tests/window.sh target/debug/sue-no-decks [shots/]    # real mouse and keyboard, on Xvfb :97
tests/live.sh target/debug/sue-no-decks               # a pedal stepped on while a sound plays, recorded from a made-up sound card
tests/tracks.sh target/debug/sue-no-decks             # MUTE, SOLO and forty clips put with a song while it plays
tests/rap.sh target/debug/sue-no-decks                # raps over a beat the same way, on the page RAP BOOTH
tests/sounds.sh target/debug/sue-no-decks             # finds, hears and stars a sound the same way, on the page SOUNDS
tests/player.sh target/debug/sue-no-decks             # PREV goes back to what was heard, NEXT on again
tests/book.sh target/debug/sue-no-decks SONG          # how soon a song of the songbook is heard, and whether it ever stops
tests/tour.sh target/debug/sue-no-decks               # goes through SHOW ME
tests/mix.sh target/debug/sue-no-decks                # three beats of different tempos on the page MIXER: every hit has to be on one beat
tests/notes.sh target/debug/sue-no-decks              # types in the notepad, kills the desk, and everything is still there
tests/sing.sh target/debug/sue-no-decks               # sings over a song through a made-up microphone: the take has to be where it was sung
tests/parts.sh target/debug/sue-no-decks              # a count-in, and another time signature, speed and loudness while the song plays
tests/band.sh target/debug/sue-no-decks               # everybody plays on while pedals go on one player after another
tests/ear.sh target/release/sue-no-decks-ear ~/.local/share/sue-no-decks/models/htdemucs-6s.onnx [folder/]    # how well it hears. AGAIN=1 with the same folder skips the slow half
claude plugin validate plugin
```

Clippy with `CARGO_TARGET_DIR=target/clippy` can run at the same time as the tests.

## Layout

```
crates/core   moves.rs (how a track comes in, sounds and leaves), beat.rs (finds the tempo), vox.rs (one voice made into many), noise.rs (typed words made into sound), cast.rs (the players: versions, and what the person said about each), recipe.rs (what each kind of music does, measured), mood.rs (what a feeling does to it), band.rs (plays it), real.rs (on recorded instruments, from a SoundFont), touch.rs (how notes are glued together, by instrument and by style), fx.rs (effects, the stage that puts a player near or far, and measuring a sound to match it), pedals.rs (boxes to stack, and finding the stack that sounds like a song), gear.rs (the insides of boxes that turn, split, bend and shine), live.rs (a board that can be changed while a sound goes through it), hear.rs (hears in a song's own track which notes are struck and how long they are held), replay.rs (plays a whole song again from a song sheet), gm.rs (which recorded instrument plays each number of General MIDI), rewrite.rs (a song as a script, and a changed script as a song), ring.rs (finds where a sound can go round without a seam, and fades it over), listen.rs (reads a line out of its track, and how sure a note is), rudiments.rs (set pieces of drummers, every stroke with its hand and its force), pressure.rs (how hard each note was played, read from the song, and what that does to a sound), meter.rs (time signatures, loudness, touch, and the clock of a song whose speed changes), pattern.rs (beats, fills and riffs: found, written as text, played), jury.rs (which instruments go together: judges that measure, complain and vote), mine.rs (the shelves of songs taken apart), music.rs (the person's own collection), tracks.rs (a table of tracks and clips, added up as it is heard), shelf.rs (the person's drum packs), words.rs (what Suno is told: words, parts, directions, respelling), projects, audio, patch bay, ledger, prices, song library, limits. No window, no network
crates/suno   MCP client for https://api.suno.com/mcp, and OAuth sign-in
crates/score  notes to bars, tab, Guitar Pro 5, MIDI and MusicXML; script.rs (every note as text), proof.rs (the rules of music), chart.rs (reads Band-in-a-Box), gp.rs (reads Guitar Pro 1 to 4), hands.rs (how people play what is written there: bends, slides, strums, timing). No audio, no window
crates/ear    a program of its own, sue-no-decks-ear: splits a song and writes down its notes
crates/plug   a program of its own, sue-no-decks-plug: lists the CLAP plugins of the computer, and sends a sound through one. The only crate where `unsafe` is allowed, in one function. windows.rs asks old Windows plugins (VST 2, 32 bit) through crates/plug32, a 32-bit program that build.rs packs in (`rustup target add i686-unknown-linux-musl`; PLUG32=need makes a missing one an error)
- `crates/plug32`: a workspace of its own, `unsafe` throughout. pe.rs puts a DLL in memory, win.rs has the functions of Windows that plugins really use, vst.rs talks to the plugin. A missing function says its name when it is called: add it to `find`. `TRACE=1` prints every call. Keep `shut_in` before any code of the plugin runs
crates/link   Claude's way in: a socket per project, and the stdio MCP server
crates/deck   the program: app.rs (state, what controls do), pages.rs (the jobs, and what to do next), desk.rs (layout, drawing),
              guide.rs (STEP BY STEP), guide_desk.rs (what that looks like),
              apart.rs (taking a song apart), apart_desk.rs (what that looks like), loops_desk.rs (every instrument at once, as the song goes on), pace.rs (the speed of decks and patterns),
              tracks.rs (the song on tracks, and what plays it), tracks_desk.rs (what that looks like),
              mixer.rs (the same tracks, put on one beat, and what is done to each), mixer_desk.rs (what that looks like),
              notepad.rs (tabs for ideas, one file for all projects; never lose a word of it),
              (core/beats.rs and tools/beats.py: finished beats, only of CC0, public domain and MIT sounds; keep it so)
              studio.rs (A RECORDING on MAKE A SONG: runs ace-lm and ace-synth of acestep.cpp, MIT, from data_dir/studio/{bin,models}; they are
              programs of their own and not in the repo; tests/studio.sh),
              records.rs, records_desk.rs (MY RECORDS: the Brennan's list, its keys, and records to learn from; tests/records.sh),
              like.rs, like_desk.rs (BAND SOUND: core/likeness.rs measures records and puts their sound on each player; presets are the
              person's own, in data_dir/band-sounds, and never go in the repo),
              jam.rs, jam_desk.rs (THE BAND: core/jam.rs gives everybody what a person played, from sounds/band/players.json),
              maker.rs (who makes a song: this computer, Claude or Suno, and the ideas Claude writes words from; core/write.rs
              writes the songs and reads Claude's; tests/make.sh runs it all with the network cut off),
              strip.rs (what PLAY at the bottom plays on each page),
              rolo.rs (SOUNDS: the library as cards; core/rolo.rs sorts them and keeps the favourites),
              flow.rs (the ball over the lyrics), tour.rs (SHOW ME: every page needs its steps),
              bench.rs (building a song from pads), bench_desk.rs (what that looks like),
              booth.rs (rapping, the voices made of it, and what is behind), booth_desk.rs (what that looks like),
              charts.rs (chord charts and tabs), charts_desk.rs (what that looks like), songbook.rs (sorts thousands of them),
              casting.rs (the page where players are approved), casting_desk.rs (what that looks like),
              talk.rs (Claude Code running inside the desk), talk_desk.rs (what that looks like),
              stomp.rs (the page for pedals), stomp_desk.rs (what that looks like),
              paint.rs (drawing), material.rs (what things are made of, and the light on them), editor.rs, sound.rs, suno.rs (network thread), main.rs (window)
sounds/       the packs, sorted. Only its README, sources and credits are in git (tools/sounds.py fills it)
tools/        sounds.py (sort packs, write the catalogue), fetch.py (download free packs), real.py (many instruments at all their strengths, for gm.rs), world.py (whole sounds and rare instruments from open collections, into sounds/world and sounds/free), mix.py (raw recordings to playable sounds), sue.py (draws Sue, the poster and the icon), package.py (lay everything out as an installed system, in a public and a private tree), sheet.py (check song sheets, find the nearest sounds), metrics.py (numbers about the project)
plugin/       the Claude Code plugin. It only starts `sue-no-decks mcp`
```

Keep the crates apart: `core` must stay usable by something with no window.

A frame: `Desk::widgets` lists every control as plain data, `View::update` draws only those whose `Look` changed. Anything a control shows has to be in its `Look`, or it won't be redrawn. A redraw the deck didn't ask for (`Shell::asked`) means the screen lost the picture, so all of it is drawn. Sizes are desk units (1600 x 900 at least on a page, 2320 x 1305 on the whole desk), never pixels.

## Rules

- **Every message says whose it is.** Build a `Fault` where it happens: `deck` for us, `suno` when the server answered, `line` when it didn't. Pass Suno's words on unchanged.
- **Nothing that may cost credits is sent unless a person armed it.** Only `readOnlyHint: true` from Suno counts as free. There must never be a way for Claude to arm, and any change to what would be sent disarms.
- **A call that was cut off is never sent again by itself.** It may have been paid for.
- **Say the price before the press.** Every key that reaches Suno shows its price, and every control has a sentence in `explain.rs`. A test fails if one is missing, or if a key is too small to read.
- **Claude in the desk is a guest.** Its page is a terminal and nothing more: what it writes never presses a key of the desk. Tests use a stand-in, never the person's allowance. Never start the real one with a throwaway `XDG_DATA_HOME`: it moves the person's own `claude` command there.
- **The surface has its own size.** Never paint before `Shell::surfaced` is the size of the window.
- **A download is spent only by a person's second press.** `Job::Song` sends `confirm` nowhere else.
- **Look at the board with all the real tools on it** (`--snapshot --demo` has them), never with a few placeholders.
- **Never invent Suno's abilities.** Tools and parameters come from `tools/list` at sign-in. Before that the board shows what Suno's help page lists, unlit.
- **Start from the job, not the tool.** `pages.rs` has a page per job; a page shows only what the job needs, numbered in order, in words someone new to Suno understands. `App::next` must always say what to do now.
- **One song, many pages.** STEP BY STEP keeps nothing of its own: it reads and writes the same words, layers and script as the rest. Parts are green and directions blue wherever the script shows.
- **Say whose tip it is**: Suno's, ours, or other people's. Brackets and style words are hints to Suno, never promises.
- **The style changes, the notes don't.** `touch::plan` decides how each note is played, `touch::play` joins the recordings. Notes from a real performance keep their time and loudness. After a change make the same pattern in all styles (`pattern FILE.txt --style ALL`) and listen.
- **The hand comes from the song.** How hard a note is played is read from the track (`pressure::read`), never from how sure the ear was of it. What harder does to an instrument (`pressure::brighter`) is measured on recordings at several strengths, and what the recording has already isn't done twice.
- **A way of playing is a recording, not an effect.** Fingers, pick, slap, pop, ghost and mute are chosen in `replay::Sampler` from folders somebody recorded (`touch::Take`, `touch::HANDS`). Without a recording the nearest plays, and nothing pretends. What a drummer's stroke weighs in `rudiments.rs` comes from measured performances.
- **A pedal does one thing.** Every dial goes from 0 to 10, a board can be written down and read again, and names are jokes, never a trademark. `pedals::fit` measures (`print`), it never guesses.
- **A drive, an amplifier or a loudspeaker is set beside a real one**, never by taste: the numbers in `pedals.rs` come from the same guitar through both. `cargo run --release -p decks-core --example board -- LIST` sends files through a board, to compare again after a change. Say which ones have no real one beside them.
- **Every box is one machine for both.** `pedals::unit` and `fx::unit` keep their own memory, so a whole file and a sound that is playing go through the same code. Never work something out from the whole sound inside one.
- **What a person steps on is heard at once.** `sound::pump` works a little ahead of the sound card, whose own thread never waits. After a change there run `tests/live.sh`, also with every processor busy.
- **A loop has no seam.** `ring::Ring` fades the end of a stretch into what came before its beginning, by how alike the two are. A whole table with `wrap` carries everything that still sounds at its end round to the start, not only the last bar.
- **What is tried is heard in the song.** A change on TAKE APART or ALL TRACKS goes into what is playing (`heard_table`), never only into a readout. What has to be played first is made on a thread while the old sound goes on, and says so.
- **A key does what it says, to what is on show.** No key acts on a deck that isn't on the page, turns the page without saying so, or shows a state when a press does the opposite.
- **One player at a time.** Work on an instrument goes to the page PLAYERS as a new version, never to a folder the person has to look for. An approved one isn't changed. Notes are judged apart from playing: test tunes are ones everybody knows.
- **No machine stands in for a person.** `replay::machines` says when a synthesizer may play. Otherwise a missing instrument stays silent and is named.
- **A judge measures one thing and says why.** Before believing a judge in `jury.rs`, check it another way on real recordings: TUNER once called every real string sharp.
- **A replay is held against the song's own tracks**, never against taste: `replay.rs` fits squeeze, room, tone, width and level to them. A sheet that names its own `effects` is left alone.
- **The rules of music don't know if a score is right.** A true score and a wrong one get the same mark. Only `rewrite::check` with the recording tells them apart, and `mend` harms notes that were right, so it never runs by itself.
- **Only who is said to mute the strings mutes them** in a song with a score.
- **Recipes hold averages, never a song.** A turn of chords goes in only if at least three songs share it. Listen after a change: `LISTEN=/some/folder cargo test -p decks-core -- --ignored listen --nocapture` makes a song of every kind and prints how loud each part is.
- **Only sounds with a known licence play unless a person says otherwise** (`Song::mine`), and Claude doesn't turn that on by itself.
- **Real sounds first.** `shelf::real_only` is on unless the person pressed REAL ONLY off. A new pack that came out of a machine goes into the list in `replay::electronic`. Nothing in `sounds/world` is ever a drum or an instrument.
- **Songs by others stay apart** (`sounds/others`): never in a new song by themselves, and every use says whose they are.
- **Nobody's sound packs go in this repository**, and nothing offers to share them.
- **Nothing lost.** Every page is two keys away (its stage, then the page) and every control is on the whole desk, except the pads and blocks of BUILD A SONG. No menus, no folding.
- A page's call to Suno is built by `App::recipe` and shown by `App::told`. Arming always takes the page's own recipe, and turning the page disarms.
- **Places in a song are counts, never seconds**: quarters in 4/4, eighths in 6/8. Only `Song::clock` says when a count is heard. A pad sounds different in every part, so a sound is asked for by its `Turn`, never by its pad alone.
- **Building a song never waits.** The pads' sounds are made on a thread, and an edit while it plays goes on from the same place. Sounds have their own colours, never red, amber or the desk's green.
- **A person's files are never changed.** Edits, samples and parts are new files; `files::free` finds a name.
- **Scores are drafts, and say so.** After a change to the listening, run `tests/ear.sh`: it fails if it gets worse.
- Guitar Pro 5 has no public description. After a change to `gp5.rs`, read a file back with `tests/ReadTab.java`, which uses TuxGuitar's own reader.
- **No graphics card.** `tests/window.sh` fails if a GL or Vulkan library is loaded.
- **Still means still.** At rest the program uses no processor time.
- Nothing a person made may be lost: recordings are saved on stop, unsaved edits on closing.
- **The desk is an instrument that outlived its makers**: walnut, brass, enamel, bakelite, turned metal and glass with a lamp behind it, all from `material.rs`. Every surface is a `Solid` lit by the same lamp, never a flat box with a border. No typewriter letters except where a person writes, no little squares for wear, no hazard tape.
- **Sue is our own drawing** (`tools/sue.py`): a wartime poster, never a copy of a known one or of a known cartoon. She is confident and at work, nothing else. What she says is true.
- **Turning a page is instant.** After a change to the drawing run the test `turning_a_page` (it prints times). Draw only what will be seen: `frame` for what gets covered, no `seed` for what is the same everywhere.
- **All code belongs to one owner**, or the commercial licence in `LICENSING.md` is worth nothing. No code under the GPL, LGPL or AGPL from others goes in, and no contribution without `CLA.md`.
- Red means stop or fault. Green is the deck, amber is Suno and money.
- Tokens stay in the credentials file (mode 600). Never print or log them, and never put them in a project folder.

## Working here

Little analysis up front: build, test, look at it, move on.

Every change is committed before it is pushed, with a line under `Unreleased` in `CHANGELOG.md`. Versions are semantic. To release: move those lines under a new version, set it in `Cargo.toml` and `plugin/.claude-plugin/plugin.json`, build so `Cargo.lock` follows, commit, push, then push a tag `vX.Y.Z`. CI tests it and publishes the `.deb`.
