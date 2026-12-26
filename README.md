# Sue-No-Decks

A one-window audio desk for [Suno](https://suno.com), in the style of a studio nobody has maintained for a while. Slice, splice, record and shape sound on your own machine for nothing, then send Suno exactly what you mean to, and see what it cost.

![The desk](docs/desk.png)

Unofficial. Not made by, or connected with, Suno. It talks to Suno only through [Suno's own MCP server](https://help.suno.com/en/articles/14551361), signed in as you.

## What is on the desk

The left half, in green, is this computer: free, and nothing leaves it. The right half, in amber, is Suno, with the price on every key that has one. Point at any control and the strip along the top says what it does, where, and what it costs.

- **Script**: title, words, and keys for section marks.
- **Decks A and B**: load WAV, MP3, FLAC, OGG, M4A or AIFF, or record from any input and channel. Trim, cut, splice one deck into the other, fade, level, reverse, undo. Joins are crossfaded so they don't click. Recordings are saved the moment you stop.
- **Voice rack**: low cut, gate, warmth, presence, squeeze, pitch and gain, for getting your own voice right before you spend anything on it.
- **Style board**: genres, instruments, voices and moods as keys. Suno has no fixed list of these: its style box takes plain words, so the keys write words, and you can type others.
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

## Credits

Nothing that may cost credits is sent until you press **ARM**, then **SEND**. One shot per arming, and any change disarms it. Prices come from Suno's own list where it gives one. For the rest the desk reads your balance before and after, and keeps what it measured for next time in `~/.local/state/sue-no-decks/ledger.jsonl`. A call that is cut off is never sent again by itself, because it may have been paid for. If you send the same thing again, it carries the same key, and Suno charges once per key.

## Install

Linux, x86-64. Take the `.deb` from [Releases](https://github.com/grandtashworth/sue-no-decks/releases), or build it with Rust 1.88 or newer and `libasound2-dev`:

```sh
cargo build --release
target/release/sue-no-decks install     # adds it to your applications menu
```

After that it opens like any other program. Recording uses `parec` (`pulseaudio-utils`) and the file window uses `zenity` or `kdialog`.

Suno's MCP server is in beta and may ask you to [request access](https://suno.com/mcp).

### Projects

A folder is a project when it has a `.sue-no-decks.toml`. Open the desk anywhere else and it asks whether you meant that folder. The words, style, rack, window size and what was on each deck are kept in that file; recordings go in `takes/`. Songs from your library are kept once for all projects, in `~/.local/share/sue-no-decks`.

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

Rust, one program, no browser inside, and no graphics card: every pixel is made on the processor, and only what changed is drawn again. At rest it does nothing at all.

## Licence

GPL-3.0-only. IBM Plex Mono and VT323 are under the SIL Open Font License, in `assets/fonts`.
