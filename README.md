# Sue-No-Decks

A one-window audio desk for [Suno](https://suno.com), in the style of a studio nobody has maintained for a while. Slice, splice, record and shape sound on your own machine for nothing, then send Suno exactly what you mean to, and see what it cost.

![The desk](docs/desk.png)

Unofficial. Not made by, or connected with, Suno. It talks to Suno only through [Suno's own MCP server](https://help.suno.com/en/articles/14551361), signed in as you.

## What is on the desk

Green is your own sound, on this computer: free, and nothing leaves it. Amber is Suno: at the bottom left the words for a new song, and on the right Suno itself, with the price on every key that has one. Point at any control and the strip along the top says what it does, where, and what it costs.

- **Script**: title, words, and keys for section marks.
- **Decks A and B**: load WAV, MP3, FLAC, OGG, M4A or AIFF, or record from any input and channel. The whole sound is a graph: click to move there and play, mark a cut as it runs, and keep it as a sample. Insert or overlay one deck on the other, trim, erase, fade, level, reverse, undo. Joins are crossfaded so they don't click. Your original files are never changed, and recordings are saved the moment you stop.
- **Files**: your folders, samples, parts and takes, one double-click from a deck.
- **Split + score**: see [below](#splitting-and-scores).
- **Voice rack**: low cut, gate, warmth, presence, squeeze, pitch and gain, for getting your own voice right before you spend anything on it.
- **Style**: say what a new song should sound like, in any words you like. The keys for genres, instruments, voices and moods are only shortcuts that write common words: Suno has no fixed list of these. None of it changes the sound on your decks.
- **Your songs**: your whole Suno library, listed here and kept for when you are offline. `HERE` is on this computer, `FREE` was downloaded before and plays for nothing, `1 DL` would use one of your plan's downloads. Suno gives other programs no sound for a song until it is downloaded, so for those OPEN ON SUNO plays them in your browser.
- **Suno board**: every tool Suno gives your account, read at sign-in. Green ones only look, blue ones change something in your account, amber ones spend.
- **Patch bay**: the picked tool's own settings, already filled from the desk.
- **Console**: every message, marked with who is speaking.

| Mark | Meaning |
|---|---|
| `DECK` | this program |
| `SUNO` | Suno's server, in its own words, copyright refusals included |
| `LINE` | the connection: Suno never answered |
| `CLAUDE` | Claude, working the desk |

Nothing is folded away. Make the window bigger or smaller and everything scales with it.

## Splitting and scores

SPLIT + SCORE takes the song on a deck, or just the marked cut, and leaves this in the project's `parts` folder:

| File | For |
|---|---|
| `vocals`, `guitar`, `bass`, `piano`, `drums`, `other` `.wav` | any mixing program, or back on a deck |
| `.gp5` | TuxGuitar, Guitar Pro: every part with strings, frets and notation |
| `.musicxml` | MuseScore, Finale, Sibelius, Dorico |
| `.mid` | Ardour, LMMS, Rosegarden, Reaper. Its tempo follows the song, so it lines up with the WAV files |

It runs on your processor, at low priority, and takes a while: on a busy four-core machine, about four times as long as the music lasts. You can carry on working meanwhile, and marking a cut first makes it shorter. The first time, it fetches a 136 MB model. After that it needs no network, and nothing you made is ever sent anywhere.

**It is a draft.** On a test song with known notes, about eight in ten notes were found and as many of those written were right; tempo, bar lines and drums do better, piano worse. It hears kick, snare and hi-hat, but not toms, and takes everything as four beats to the bar. A clean recording of one instrument does best: use SCORE ONLY for that.

## Credits

Nothing that may cost credits is sent until you press **ARM**, then **SEND**. One shot per arming, and any change disarms it. Prices come from Suno's own list where it gives one. For the rest the desk reads your balance before and after, and keeps what it measured for next time in `~/.local/state/sue-no-decks/ledger.jsonl`. A call that is cut off is never sent again by itself, because it may have been paid for. If you send the same thing again, it carries the same key, and Suno charges once per key.

## Install

Linux, x86-64, from Debian 13 or Ubuntu 24.04 on. Take the `.deb` from [Releases](https://github.com/grandtashworth/sue-no-decks/releases), or build it with Rust 1.92 or newer and `libasound2-dev`:

```sh
cargo build --release
target/release/sue-no-decks install     # adds it to your applications menu
```

After that it opens like any other program. Recording uses `parec` (`pulseaudio-utils`) and the file window uses `zenity` or `kdialog`.

Suno's MCP server is in beta and may ask you to [request access](https://suno.com/mcp).

### Projects

A folder is a project when it has a `.sue-no-decks.toml`. Open the desk anywhere else and it asks whether you meant that folder. The words, style, rack, window size and what was on each deck are kept in that file; recordings go in `takes/`, kept cuts in `samples/`, and split songs in `parts/`. Songs from your library are kept once for all projects, in `~/.local/share/sue-no-decks`.

The window opens at three quarters of your screen. Resize it and that size is remembered for that screen.

### With Claude Code

```sh
claude plugin marketplace add grandtashworth/sue-no-decks
claude plugin install sue-no-decks@sue-no-decks
```

Then `/sue-no-decks:deck`, or just ask. Claude can do everything on the desk except arm it.

To see how much of Claude's allowance is left, on the desk and under your prompt, add this to `~/.claude/settings.json`:

```json
{ "statusLine": { "type": "command", "command": "sue-no-decks statusline" } }
```

Claude Code only reports these figures to its status line, and only on subscription plans after the first reply of a session, so the gauges show the last session's reading.

## Light on purpose

Rust, no browser inside, and no graphics card: every pixel is made on the processor, and only what changed is drawn again. At rest it does nothing at all.

## Licence

GPL-3.0-only. Notes are heard by [Basic Pitch](https://github.com/spotify/basic-pitch) (Spotify, Apache-2.0, included) and songs are split by [HTDemucs](https://github.com/facebookresearch/demucs) (Meta, MIT, fetched on first use), both run by [ONNX Runtime](https://onnxruntime.ai) (MIT). IBM Plex Mono and VT323 are under the SIL Open Font License, in `assets/fonts`.
