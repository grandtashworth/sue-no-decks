<img src="assets/sue/sue.png" align="right" width="230" alt="Sue: a woman with headphones and goggles holds up a jack plug, in the style of a wartime poster. Sue says no to silence!">

# Sue-No-Decks

[![build](https://github.com/grandtashworth/sue-no-decks/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/grandtashworth/sue-no-decks/actions/workflows/build.yml)
[![release](https://img.shields.io/github/v/release/grandtashworth/sue-no-decks?color=35c46a)](https://github.com/grandtashworth/sue-no-decks/releases/latest)
[![downloads](https://img.shields.io/github/downloads/grandtashworth/sue-no-decks/total?color=35c46a)](https://github.com/grandtashworth/sue-no-decks/releases)
[![licence](https://img.shields.io/badge/licence-AGPL--3.0--only-blue)](LICENSE)
[![last commit](https://img.shields.io/github/last-commit/grandtashworth/sue-no-decks)](https://github.com/grandtashworth/sue-no-decks/commits/main)

[![Rust](https://img.shields.io/badge/Rust-1.92%2B%20%C2%B7%202024-b7410e?logo=rust)](Cargo.toml)
![top language](https://img.shields.io/github/languages/top/grandtashworth/sue-no-decks?color=b7410e)
![unsafe](https://img.shields.io/badge/unsafe-forbidden-35c46a)
![Linux](https://img.shields.io/badge/Linux-x86--64-fcc624?logo=linux&logoColor=black)
![GPU](https://img.shields.io/badge/GPU-not%20needed-35c46a)
[![MCP](https://img.shields.io/badge/MCP-client%20%2B%20server-6e56cf)](https://modelcontextprotocol.io)
[![Claude Code](https://img.shields.io/badge/Claude%20Code-plugin-d97757?logo=claude&logoColor=white)](#with-claude-code)
[![ONNX Runtime](https://img.shields.io/badge/ONNX%20Runtime-local-005ced?logo=onnx)](#splitting-and-scores)
[![Keep a Changelog](https://img.shields.io/badge/changelog-Keep%20a%20Changelog-e05735)](CHANGELOG.md)
[![SemVer](https://img.shields.io/badge/SemVer-2.0.0-3f4551?logo=semver)](https://semver.org)

A one-window audio desk for [Suno](https://suno.com), in the style of a studio nobody has maintained for a while. Slice, splice, record and shape sound on your own machine for nothing, then send Suno exactly what you mean to, and see what it cost.

The face on the wall is **Sue**. She kept the studio running when everybody else had left, and she says no to silence.

![The first page asks what you want to do](docs/start.jpg)

Unofficial. Not made by, or connected with, Suno. It talks to Suno only through [Suno's own MCP server](https://help.suno.com/en/articles/14551361), signed in as you.

## Start with what you want to do

Suno has dozens of tools, and knowing which one you need is the hard part. So the desk doesn't open on tools. It asks what you came to do:

| Stage | Page | What you do there | Cost |
|---|---|---|---|
| 1 GET A SONG | **MY SONGS** | look through and play your whole Suno library, and take a song to another page | free |
|  | **STEP BY STEP** | new here? One easy question at a time, and at the end you have a song | free until you make it |
|  | **MAKE A SONG** | say what it should sound like, let Suno write the words or write your own, make it, listen | about 10 credits |
|  | **BUILD A SONG** | play sounds on pads, chop up your own songs, and put the pieces together on the beat | free |
| 2 GET ITS NOTES | **TAKE APART** | get the beats, fills and riffs out of a song, change them, use them in a new one, swap every instrument, or change the whole song note by note | free |
| | **ALL TRACKS** | the whole song on a time line, each instrument on its own track: sing over it, set the levels, add as many clips of yours as you like | free |
|  | **GET THE NOTES** | guitar tab, sheet music and MIDI, every instrument on its own | free |
|  | **SONGBOOK** | chord charts (Band-in-a-Box) and guitar tabs (Guitar Pro 1 to 4), searched by artist and title, in any key, played by the desk's own band, with or without your part | free |
| 3 PLAYERS + VOICE | **RAP BOOTH** | rap over a beat, and your voice becomes a crew, a choir or a demon, with whatever you type behind it | free |
|  | **MY VOICE** | record, clean it up, make a Suno voice | free to record |
|  | **PLAYERS** | one instrument at a time: hear each version beside a real one, say what is wrong, and approve it when it is right | free |
|  | **PEDALS** | see who goes through what, step on pedals and amplifiers while a sound plays, match them to the sound of a song, and place each player near or far | free |
| 4 FINISH IT | **MIXER** | beats, loops and voices of any tempo on one beat, clips that come back every few bars, and for each track its own way to come in, to sound and to leave | free |
|  | **CUT + REMIX** | open a recording, cut out what you like, build a mix | free |
|  | **PLUGINS** | send a sound through the halls, echoes and other effects that are installed on this computer (CLAP plugins, and old 32-bit Windows ones, without Wine), or have an instrument play your MIDI files, and turn the dials while it plays | free |
|  | **CHANGE A SONG** | pick one and say in plain words what should be different, make it longer, or mix two | about 10 credits |

**SHOW ME**, beside NEXT, or F1, goes through every page and says what each control is for, on a desk of its own.

**A RECORDING** on MAKE A SONG makes a whole song on this computer, without the internet. It uses [acestep.cpp](https://github.com/ServeurpersoCom/acestep.cpp) and the ACE-Step 1.5 models, both MIT, which don't come with the desk. Put `ace-lm`, `ace-synth` and their libraries in `~/.local/share/sue-no-decks/studio/bin`, built with Vulkan or CUDA if you have a graphics chip, and in `studio/models` the VAE, the Qwen3 embedding, one `acestep-5Hz-lm` and one `acestep-v15-turbo` or `acestep-v15-xl-turbo`. For FINE, one with `-sft` in its name as well. With several of a kind there, the desk takes the largest that fits in the free memory. It works a graphics chip very hard and the desk doesn't watch its heat, so make one song at a time and let it cool.

**MY RECORDS** is for a Brennan music player with the open software: under `[music]` in `config.toml`, `index` is the address of its list. The page plays your records here or there, and LEARN THEIR SOUND makes a band sound of any artist on it.

**BAND SOUND** is under 4 FINISH IT, and on the first page: pick a band, and your song gets the sound of its records, player by player. Teach it any band with LEARN A BAND FROM ITS RECORDS and a folder of your own records. Only numbers are kept, on your computer.

**THE BAND** is next to START at the top, or press F6 on any page: pick any instruments, as many as you like, press PLAY, and they play together. SOMETHING NEW gives them another piece. Every instrument was recorded, and what they play was played by people ([GuitarSet](https://zenodo.org/records/3371780) by Xi, Bittner, Pauwels, Ye and Bello, and the Groove MIDI Dataset by Google LLC, both CC BY 4.0). `tools/performances.py` prepares that once.

**Without the internet**, MAKE A SONG still makes songs: pick THIS COMPUTER, press some words or none, set the line from CALMER to WILDER, and press MAKE THE SONG. CLAUDE composes one instead, or writes the words from a stack of your ideas, and SUNO sings one. Those two need a connection.

**PLAY**, in the player at the bottom, plays what the page you are on is making, and says what that is. MY SONGS, beside it, is for your own songs.

**LIST**, in the player at the bottom of every page (or F5), shows all your songs: press one and it plays, press LIST again and you are back where you were.

**SOUNDS** is next to NOTEPAD at the top, or press F4 on any page: every sound you have as cards in drawers, from A to Z. While REAL ONLY is lit you only get what somebody recorded, there and in the songs you build. Press one to hear it, press the star to keep it, and put it on a pad, in the mixer or behind your rap.

**NOTEPAD** is next to CLAUDE at the top, or press F3 on any page: tabs for ideas and lines, saved while you type, and the same in every project.

The four stages are along the top, in the order of the work. A key on the right goes on to the next one.

Each page is numbered in the order you work. The **NEXT** line along the top always says what to do now, and the step it means is marked. Before anything is sent, the page lists in plain words what Suno will be told and what it costs.

![Making a song](docs/make.jpg)

## One question at a time

![Answering one question at a time](docs/guide.jpg)

STEP BY STEP asks what kind of music, how it should feel, what plays and who sings. Every answer is a word and, if you like, another in front of it: **mournful** + **cello**. Press as many as you like: three instruments or twenty-seven. Each becomes a coloured layer. Beside them you see the two boxes Suno really gets, filling up as you go. They are the same boxes the other pages use, so this is also how to learn what those do.

| In the words | What it is | How it looks |
|---|---|---|
| `[Verse 1]` | a **part** of the song | green |
| `[Crowd cheering]`, or the end of `[Intro: whispered]` | a **direction**: how it should sound | blue |
| `(oh yes)` | sung by the backing voices | plain |
| `read` sent as `red` | a **tricky word**, spelled for Suno the way it sounds. Your own words stay as they are | under TRICKY WORDS |

Suno has no fixed list of words or directions, and treats them as hints. The tips on the page say where they come from: Suno's [glossary](https://help.suno.com/en/articles/9010177), our own songs, or what other people found out and wrote down, mostly in the [Suno field guide](https://github.com/mttkllr/suno-field-guide), [niller2005's guide](https://niller2005.github.io/suno/guide/meta-tags.html) and [Jack Righteous on pronunciation](https://jackrighteous.com/blogs/guides-using-suno-ai-music-creation/suno-v5-multilingual-english-pronunciation-guide).

## Building a song

![Building a song from pads](docs/build.jpg)

1. **Play the pads**, with the mouse or the keys `1`-`8`, `Q`-`I` and `A`-`K`. Eight sounds are there from the start. CHOP A SONG finds the beat of one of your own and cuts it into more.
2. **Drag the ones you like down** onto the lines. Blocks land on the beat, move when you drag them, and repeat when you pull their right edge.
3. Not sure how a song goes? **SURPRISE ME** lays out a whole one from your pads, from INTRO to END. Change that instead of starting from nothing.

**Parts.** The names above the lines are the parts of the song: click on one, or play up to it, and the row of keys above changes that part. TIME is its time signature: ten of them, from 4/4 and 3/4 to 6/8, 5/4 and 7/8, and the band plays it again in that time. SPEED HERE and LOUDNESS (from WHISPER to VERY LOUD) each have a BY ITS END, for a part that gets faster, slower, louder or softer on the way. TOUCH makes the notes short (STACCATO), held (LEGATO) or hit hard (ACCENTED). NEW PART puts a border at the line. All of it can be changed while the song plays; you hear it a moment later.

**COUNT IN** gives a bar of clicks before the song, in its own time and at its own speed.

**Kinds of music.** Pick one of 17 above the pads, and for the blues and hip hop which of dozens it should be, and the eight sounds play it. For twelve of them the speeds, the beats, the bass and the chords were measured: averages over more than 2,000 songs written out as tab, so a snare lands where punk puts it and a hi-hat swings where jazz does. The rest are by the book. HOW WEIRD goes from how people play it to things falling over.

**Moods.** Pick one and the drums, bass, instruments, speed and key follow. Which sounds are dark or hopeful isn't guesswork: every sound is measured for how bright and rough it is and how long it rings. A FEELING picked in STEP BY STEP is the mood here too.

**Free sounds, with thanks.** The desk starts with packs whose licence is known, and saving a song writes down whose they are. `tools/fetch.py get --execute` downloads [the list](sounds/CREDITS.md) from the people who made them: real drum kits, bass guitars and drum machines.

**Recorded instruments.** Bass, chords and lead are played on real recordings from [FluidR3](https://packages.debian.org/stable/fluid-soundfont-gm), a free set under the MIT licence: `sudo apt install fluid-soundfont-gm`. A `.sf2` file of your own in the folder below is used instead. With neither, the desk makes the sounds itself.

**A library of sounds.** [`sounds/`](sounds/README.md) keeps every pack sorted by what it is and whose it is: drop a pack in the inbox and run `tools/sounds.py inbox --execute`.

**Your own drums.** Put packs of drum sounds in `~/.local/share/sue-no-decks/sounds`, or links to them (WAV, FLAC, AIFF). They are sorted by their names, and every kind of music picks a kit that suits it. Check what a pack's licence allows before you publish a song with it.

You can change all of it while it plays. The space bar plays and pauses, `Ctrl+Z` takes back, KEEP IT puts it in your player, and MORE KEYS has the rest, such as SAVE SONG AS for a WAV, MP3 or FLAC. The sounds the desk makes itself are in A minor or A major, so SURPRISE ME puts only its drums under your own pieces.

**WHOLE DESK** is the decks and Suno at once, with every tool Suno gives your account:

![The whole desk](docs/desk.jpg)

## What is on the whole desk

Green is your own sound, on this computer: free, and nothing leaves it. Amber is Suno: at the bottom left the words for a new song, and on the right Suno itself, with the price on every key that has one. Point at any control and the strip along the top says what it does, where, and what it costs.

- **Script**: title, words, and keys for section marks.
- **Decks A and B**: load any file with sound in it, also a film (WAV, MP3, FLAC, OGG, Opus, AAC and AIFF it reads itself, the rest goes through ffmpeg), or record from any input and channel. The whole sound is a graph: click to move there and play, mark a cut as it runs, and keep it as a sample. Insert or overlay one deck on the other, trim, erase, fade, level, reverse, undo. A dial and a slider make it faster or slower, with or without the pitch, and what you cut then has that speed. Joins are crossfaded so they don't click. Your original files are never changed, and recordings are saved the moment you stop.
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

No page hides anything for good: all the pages are always one key away, and the whole desk has every control except the pads. Make the window bigger or smaller and everything scales with it.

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

## Taking a song apart

![Taking a song apart](docs/apart.jpg)

A recording is a set of patterns, each with its place in time. TAKE APART splits a song, writes down what is played, and looks for what comes back: beats, riffs, tunes, and the fills in between. Each one has its own sound out of the song, its notes, and the places where it is played.

### What is heard at once, and what takes a moment

![The whole song on tracks](docs/tracks.jpg)

**Sing over it.** RECORD OVER IT plays the song from the line and records you with it. Every time is a new TAKE on a track of its own, where you sang it. Mark a stretch in the times above and it stops there by itself. A bar of clicks counts you in, in the time of the song; COUNT IN switches it off. Wear headphones, or the song is recorded too. How late a sound is on its way out and back in is taken off; if your sound card adds more, SHIFT and drag moves a take exactly.

**From the pads.** TO ALL TRACKS in BUILD A SONG puts every player of your own song on a track here. Go back, change the song, press it again: what you sang and set here stays.

**To another program.** SAVE EACH TRACK writes every track you hear to a WAV, all from the start and equally long, in the folder `for other programs` of your project. Import them in Ardour or any other program, or open the `.rpp` file in Reaper.

The song's tracks are added up while they play, so most of what you change is in the next tenth of a second: MUTE, SOLO, levels, and clips you add, drag or cut. Notes that nobody has played yet have to be played first: a changed pattern takes about a second, another instrument comes in after about five, where the song is just then, and learns the rest of it while you listen. None of it uses Suno or costs anything.

The whole song is there as a script too: every note of every player as text, which you or an AI can change. OPEN THE SCRIPT, save it, press REGENERATE, and it is played that way. TIME puts it in 6/8 or another beat. How to read it: [docs/song-script.md](docs/song-script.md).

Click in the grid to change a pattern. Hear it as in the song, or on instruments from your library. Then put it on a pad and build something new with it. SWAP EVERY INSTRUMENT does that to the whole song and leaves the voice.

PLAYED LIKE changes how the notes are played and leaves the notes alone: how they flow into each other, swing, slide, shake and ring. A piano that plays FOLK holds its pedal, one that plays FUNK doesn't. There are 24 ways, and STRAIGHT is a machine.

SWAP EVERY INSTRUMENT doesn't only look for the nearest sound. Six judges measure whether the players suit each other: in tune, quick enough, out of each other's way, overtones that agree, a lead that stands out, and still what was asked for. They argue and vote, and `who plays what.txt` has every word of it, with what they left for your ears. They measure; they have no taste.

PRESSURE is how hard every note is played. AS IN THE SONG follows the hands in the recording: which strings were dug into, which cymbal was only tapped, where a hand lay on the strings. TWICE AS MUCH overdoes it, and NONE plays every note alike, so you hear what the difference is.

EFFECTS is what the sounds go through: pedals, amplifier, echo, room. Left at AS THE MUSIC, every instrument gets what it usually has in that kind of music. DRY is the bare recording, and there are sets such as GARAGE, DUB, BIG HALL and OLD TAPE. In a command or a song sheet you can also write your own, each from 0 to 5: `"WAH 3, AMP 4, ECHO 2"`. There are SQUEEZE, WAH, DIRT, AMP, PHASER, FLANGER, CHORUS, TREMOLO, CRUSH, TAPE, RADIO, WIDE, ECHO, ROOM and HALL.

### Approving the players

![The players, one at a time](docs/players.jpg)

An instrument is only convincing if somebody seems to play it. That can't be measured, so you decide. PLAYERS takes one instrument at a time. Every version plays the same tunes, and pressing another while it plays goes on at the same place, also from and to a real one. Press what is wrong or type it, then NOT YET: the next version appears here. APPROVED means it stays: nobody changes that player after that, unless you open it again. Everything you said is kept in `~/.local/share/sue-no-decks/players`.

### Pedals, and where everybody stands

![Pedals on a board](docs/pedals.jpg)

On PEDALS each box does one thing and the sound goes through them from left to right. Step on one while something plays and you hear it at once, in the middle of a note. The same goes for its switch, its dials, the order of the boxes and where the player stands. If something plays when you open the page, it goes on and the pedals are for that: deck A or B, a song in MY SONGS, a whole song in TAKE APART, a pattern, or one player of BUILD A SONG while all the others play on.

The top of the page shows who goes through what: a card for every player with the boxes on their board, in their own colours, crossed out where one is switched off, and a lamp for whoever is heard now. EVERYBODY plays the whole song with everybody's pedals on, and you can go from player to player while it runs. ONLY BASS is the bass by itself. WITHOUT and AS RECORDED are for comparing.

There are 47 boxes: squeezers and filters, nine kinds of distortion, five amplifiers, three loudspeakers, things that swirl, turn, chop or climb, echoes and rooms, and a few that are broken on purpose. A distortion or an amplifier brings a loudspeaker along if there is none, because without one it fizzes.

**Do they sound real?** Four of the distortions, four amplifiers and the loudspeakers were measured against real ones: the same guitar went through both, and the dials inside were set until they were alike. On playing that was not used for the setting, the tone is now 1.3 dB off on average (it was 4.2) and the way it moves 1.7 dB (it was 2.7). What was not measured was made by the book.

Pedals are only heard on this page. Nothing is changed in a file until you press TO DECK B or PUT IT ON A PAD. The players of BUILD A SONG keep theirs in the song.

MATCH THE SONG finds pedals for a pattern by itself. It measures how a note unfolds in the song, from the bite of the pick to the tone that stays, and looks for boxes and dials that do the same. It says how far off it still is, in dB. That is a start, not a copy: the rest is for your ears.

On the stage you drag a player nearer or further away. Your own boards are kept in `~/.config/sue-no-decks/boards.txt`, one on a line, and can be written by hand: `VERMIN 7 4 > MARTIAL LAW 8 5 6 6 > FOUR TWELVES AND A FUNERAL 6 5`.

A song played again from its score is held against the song itself: which notes are struck and which are held, how loud each part is, how wide, how bright and in what sort of room.

![A flam and a stroke of five in a drum fill](docs/rudiments.jpg)

**Rudiments.** On drums, A CLICK PUTS DOWN one stroke or a set piece: a flam, a drag, open and closed fives, sevens and nines, long rolls, paradiddles, a ratamacue, 22 in all. Each stroke in it has its own hand, its own moment and its own pressure: a five creeps up on its accent, and the light notes of a flam are barely there. The grid draws every stroke as high as it is hard, with its hand beside it. How hard they fall was measured on 1,150 performances by real drummers ([Groove MIDI Dataset](https://magenta.tensorflow.org/datasets/groove) by Google LLC, CC BY 4.0). In a text file it is a line like `figure: OPEN FIVE on snare at step 13`.

**Struck with.** A bass sounds different under two fingers, a pick, or a thumb that slaps while a finger pulls the octave. STRUCK WITH, on TAKE APART and ALL TRACKS, chooses fingers, a pick, slap or a palm on the strings, for basses and guitars. These are separate recordings, not an effect; where nobody recorded a guitar that way, the nearest is played. With WHAT SUITS, single notes that were only touched or pulled in the song still use those recordings if there are any. How well the other hand held a string is read from how early each note dies.

A pattern is also a small text file, so you can change it in any editor:

```
name: DRUMS FILL 1
kind: drums
bpm: 98
snare    |....X.xx........|
high-tom |........X.x.....|
low-tom  |.............xXX|
kick     |X.....X...X.....|
```

`X` is loud, `x` normal, `o` soft, `-` rings on and `.` is nothing.

| On the command line | |
|---|---|
| `sue-no-decks patterns SONG [--mine]` | take a song apart. `--mine` says it is your own |
| `sue-no-decks pattern FILE.txt [--move N] [--music KIND] [--style NAME] [--effects NAME] [--pressure N] [--hand NAME] [--turn N]` | sound, tab, sheet music and MIDI of a pattern you changed. `--style ALL` plays it in every style |
| `sue-no-decks remix SONG FOLDER [--music KIND] [--style NAME] [--effects NAME] [--pressure N] [--hand NAME] [--turn N]` | swap the instruments |
| `sue-no-decks music update`, `sue-no-decks music WORDS` | read the index of your collection, and search it |

**Whose is it?** What comes out of your own songs goes on the shelf MY SAMPLES, and is yours to use. What comes out of anybody else's is marked with their name. Practise with it, but don't publish it or send it to Suno: a riff on other instruments is still their riff. The notes are a draft by ear, as above.

## Credits

Nothing that may cost credits is sent until you press **ARM**, then **SEND** (**UNLOCK**, then **MAKE**, on the pages). One shot per arming, and any change disarms it. Prices come from Suno's own list where it gives one. For the rest the desk reads your balance before and after, and keeps what it measured for next time in `~/.local/state/sue-no-decks/ledger.jsonl`. A call that is cut off is never sent again by itself, because it may have been paid for. If you send the same thing again, it carries the same key, and Suno charges once per key.

## Under the hood

Rust from the window to the Guitar Pro writer, with Bash and Python for the tests. No browser engine, no Electron, no graphics card.

```mermaid
flowchart LR
  you([you]) --> deck
  claude([Claude Code]) -- stdio MCP --> link
  link -- Unix socket --> deck[deck<br/>window, drawing, sound]
  deck --> core[core<br/>audio, projects, ledger]
  deck --> suno[suno<br/>MCP client, OAuth]
  deck -- its own process --> ear[ear<br/>splits and listens]
  ear --> score[score<br/>gp5, MIDI, MusicXML]
  suno -- HTTPS --> api[(api.suno.com)]
```

| Crate | Job | Built on |
|---|---|---|
| `deck` | the window, every pixel drawn on the processor | winit, softbuffer, tiny-skia, fontdue, cpal |
| `core` | audio, projects, prices, ledger. No window, no network | symphonia, hound, rustysynth, serde |
| `suno` | Suno's MCP server, OAuth sign-in with PKCE | ureq |
| `link` | the MCP server Claude Code talks to | serde_json |
| `ear` | HTDemucs and Basic Pitch, in a process of its own | ONNX Runtime |
| `score` | bars, tab and three file formats, written from scratch | serde |

- **Still means still.** Only what changed is redrawn, about 2 ms for a key press. At rest it uses no processor time and about 55 MB of memory.
- **Tested through the real window.** On every push a robot mouse and keyboard work the desk on a virtual screen: load, cut, keep, overlay, minimise, resize, close. It fails if a graphics library is loaded, or if the desk is busy while nothing happens.
- **Checked by ear, too.** `tests/ear.sh` has it listen to a song whose every note is known, and fails if it hears worse than before.

## Install

Linux, x86-64, from Debian 13 or Ubuntu 24.04 on. Take the `.deb` from [Releases](https://github.com/grandtashworth/sue-no-decks/releases), or build it with Rust 1.92 or newer, `cmake` and `libasound2-dev`:

```sh
cargo build --release
target/release/sue-no-decks install     # adds it to your applications menu
```

After that it opens like any other program. Recording uses `parec` (`pulseaudio-utils`) and the file window uses `zenity` or `kdialog`. Saving as MP3 uses `ffmpeg`, and so does opening films and the rarer kinds of sound.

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

Or stay in the desk: press CLAUDE and your own Claude Code runs there, on a page of its own. F2 goes to your music and back.

![Claude Code inside the desk](docs/claude.jpg)

To see how much of Claude's allowance is left, on the desk and under your prompt, add this to `~/.claude/settings.json`:

```json
{ "statusLine": { "type": "command", "command": "sue-no-decks statusline" } }
```

Claude Code only reports these figures to its status line, and only on subscription plans after the first reply of a session, so the gauges show the last session's reading.

## Light on purpose

Rust, no browser inside, and no graphics card: every pixel is made on the processor, and only what changed is drawn again. At rest it does nothing at all.

## Licence

**Free and open source, under the [AGPL, version 3](LICENSE).** Use it, change it, share it, sell what you make with it. If you pass on a changed version, or let people use one over a network, they get its source too. A company that wants to keep its version closed can buy a [commercial licence](LICENSING.md).

Sue-No-Decks is an independent project. It isn't made, approved or supported by Suno, Inc., whose trademark "Suno" is, nor by Anthropic. The names only say what it works with.

### Made with the work of others

The loudspeakers on PEDALS are worked out from the recordings of [Guitar-TECHS](https://zenodo.org/records/14963133) (CC BY 4.0: real amplifiers, played and recorded by its authors; changed here into what a loudspeaker does by itself). The distortions, the amplifiers and the two ends of the large loudspeaker were measured against [EGFxSet](https://zenodo.org/records/7044411) (CC BY 4.0) and captures of real amplifiers from [NAM_models](https://github.com/pelennor2170/NAM_models) (GPL-3.0), of which nothing is included. The trumpet on PLAYERS is played on recordings by the [University of Iowa Electronic Music Studios](https://theremin.music.uiowa.edu/MIS.html) (free for any use), with small movements learned from the solos in [Medley-solos-DB](https://zenodo.org/records/3464194) (CC BY 4.0), in the Brahmssaal as measured by [Detmold University of Music](https://zenodo.org/records/4007388) (CC BY 4.0). Its earlier versions learned their tone from [TinySOL](https://zenodo.org/records/3685367) (CC BY 4.0). Some kinds of boxes were suggested by what [Guitarix](https://guitarix.org) offers; none of its code is here. Notes are heard by [Basic Pitch](https://github.com/spotify/basic-pitch) (Spotify, Apache-2.0, included) and songs are split by [HTDemucs](https://github.com/facebookresearch/demucs) (Meta, MIT, fetched on first use), both run by [ONNX Runtime](https://onnxruntime.ai) (MIT). IBM Plex Mono, Barlow and Limelight are under the SIL Open Font License, in `assets/fonts`. Signs those don't have come from [DejaVu Sans Mono](https://dejavu-fonts.github.io) (its own free licence, there too). The terminal behind the page CLAUDE is [alacritty_terminal](https://github.com/alacritty/alacritty) (Apache-2.0).
