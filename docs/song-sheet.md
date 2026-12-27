# A song sheet

One JSON file for each song, so the desk can play it again with its own instruments. It says what is heard, not what to buy: the desk looks for the nearest of its own sounds by `kind`, `sound` and `mood`. The desk only reads what is given here. It never changes it.

```json
{
  "sheet": 1,
  "title": "Hold the Line",
  "artist": "The Example",
  "audio": "/full/path/hold-the-line.flac",
  "stems": { "drums": "/full/path/drums.wav" },
  "score": "/full/path/hold-the-line.mid",
  "origin": "Words and tune by the artist, first recording made with Suno in 2026",
  "bpm": 104,
  "key": "A minor",
  "time": "4/4",
  "music": "DARKWAVE",
  "mood": "DARK",
  "parts": [
    { "name": "INTRO", "from": 0.0, "to": 18.4 },
    { "name": "VERSE 1", "from": 18.4, "to": 46.1 }
  ],
  "instruments": [
    {
      "name": "bass guitar",
      "kind": "bass",
      "role": "bass",
      "sound": { "bright": 4, "rings": 2, "rough": 3 },
      "describe": "Picked near the bridge, a little dirt, mutes between the notes. Follows the kick in the verses, runs up to the root in the chorus",
      "parts": ["VERSE 1"],
      "loud": 4,
      "sure": 4
    }
  ],
  "voice": "Low, close to the microphone, half spoken in the verses, doubled in the chorus",
  "artist_words": "What the artist sounds like, in words a listener would use"
}
```

| Field | What |
|---|---|
| `audio` | the best copy there is: WAV or FLAC before MP3 |
| `stems`, `score` | only if there are any. Leave them out otherwise |
| `origin` | how this recording came about, plainly and truthfully. It stays on this computer |
| `style` | only to have it played otherwise than its `music` usually is: any of those kinds, or CLASSICAL, ROMANTIC, GOSPEL, BOSSA NOVA, LULLABY, DRUNK or STRAIGHT (every note by itself) |
| `effects` | only to choose what everybody goes through: DRY, SMALL ROOM, BIG HALL, GARAGE, DUB, DREAM, SPACE, OLD TAPE, RADIO, BROKEN, or a list such as `"ECHO 3, HALL 2"`. Without it, each instrument has what is usual in its kind of music, and with a score the sound is fitted to the song's own tracks. A single instrument can have its own `effects` too |
| `music` | the nearest of the desk's kinds: ROCK, POP, METAL, PUNK, FUNK, REGGAE, BLUES, COUNTRY, FOLK, JAZZ, DARKWAVE, INDUSTRIAL, HOUSE, TECHNO, HIP HOP, SYNTHWAVE, DRUM AND BASS |
| `mood` | HOPEFUL, MELANCHOLIC, DARK, AGGRESSIVE, HYPNOTIC, CINEMATIC, LO-FI or DISTORTED |
| `parts` | in seconds. A part at another speed than the song has a `bpm` of its own |
| `kind` | kick, snare, clap, hat, open-hat, crash, ride, tom, percussion, hits, loops, guitar, bass, keys, organ, pads, synth, strings, wind, voices, effects. One entry for each drum. An instrument with two clearly different sounds, such as muted chugs in the verse and ringing chords in the chorus, gets two entries, never an average |
| `role` | drums, bass, chords, lead, texture or voice |
| `sound` | each from 1 (least) to 5 (most), decimals allowed: how bright, how long it rings, how rough |
| `describe` | what it is, how it is played, what it does in the song, what comes before it in the chain: amplifier, echo, room |
| `parts` | where it plays. Leave it out if it plays all the way |
| `tracks` | the stems it is on, such as `["guitar", "other"]`, or a line of its own in the score and then the stems: `["organ", "other"]`. It then gets notes only from those lines of the score, and only in its own `parts`. The first stem among them sets its loudness. Where two play at once, the first in the list of instruments gets the note |
| `loud` | 1 (barely there) to 5 (in front) |
| `depth` | only to choose how far back it stands: 0 right in front, 10 against the back wall. Without it, by what it does: a lead in front, pads far back |
| `side` | from -5, all the way to the left, to 5. Leave it out for the middle |
| `effects` | only to choose what this one goes through: a list as above, or a board of pedals in order, `"GREEN WITH ENVY 3 6 > WRECK-TIFIER 8 7 4 6 > FOUR TWELVES AND A FUNERAL 7 5"`. Without it, and with a score, the desk looks for the pedals that make its notes unfold as in the song. `sue-no-decks replay` says which it found |
| `sure` | 1 (a guess) to 5 (certain). Honest guesses are useful, false certainty isn't |

A stretch of a stem that must stay as it is, such as humming that ended up on the guitar track, goes beside `instruments`: `"keep": [{ "track": "guitar", "from": 94, "to": 102 }]`. It is laid over the new tracks unchanged.

Check them: `tools/sheet.py /path/to/sheets/*.json`

## Playing it again

`sue-no-decks replay SHEET.json` says which sounds the desk would use, and `sue-no-decks replay SHEET.json FOLDER` plays the song with them.

- `score` is a MIDI file with a line for each instrument, or the one that `sue-no-decks-ear SONG FOLDER --model FILE` writes. Its lines are given to the instruments by name (Drums, Bass, Guitar, Piano, Synth, Other..) and, where several share one, by the `parts` they play in. A lead takes the high notes.
- With `"argue": true` at the top level, six judges choose among the nearest sounds by how the players go together. Without it everybody gets the nearest. A sound named in `with` always stays.
- With `stems` the new tracks get the loudness of the old ones and come closer to their tone, and the voice is laid over them unchanged. The whole is as loud as `audio`.
- A note as loud as `v` in the score (0 to 1, so the MIDI number / 127) is played at 0.25 + 0.75 v² of full strength. To get a real loudness out, work backwards from that.
- Single notes that follow each other closely are joined the way that instrument does it. When each note starts and how loud it is stays as in the score. A note that is clearly louder than the one before starts anew.
- A guitar that is rough and was recorded without an amplifier gets one. Guitars that play chords are played twice, left and right.
- What an instrument is called counts for more than how it is described. "Trumpet" gets a trumpet, "orchestra bass drum" one from an orchestra.
- The score tells only a few drums apart. If the one it names isn't playing in that part, the nearest one that is gets the note: a crash for a hat, a clap for a snare.
- `music` counts for the drums: real kits for METAL, machines for TECHNO.
- A line written an octave from where it sounds is moved, if there is a stem to compare it with. A line that an instrument names in `tracks` is left as it is.
- `sue-no-decks-ear SONG FOLDER --model FILE --again` writes the notes of a song that is already split once more, without the slow half.
- Only sounds whose licence is known are used, and nothing of the song is changed.
- Playing it again changes the sound, not who wrote it. Keep `origin` true.

## What the desk hears for itself

With a `score`, the desk listens to the song's own tracks (`stems`) before it plays:

- **Held or struck.** Listening programs often break one long note into many. Where the track shows no new stroke, the pieces are joined and the note is held, and it ends where it ends in the song. You don't have to mend that yourself.
- **Whole power chords.** If only the lowest note of a distorted guitar is in the score and the fifth sounds on the track, the fifth and the octave are played as well.
- **Muted strings.** Only an instrument whose name or description says muted, palm, choked or chug is muted. All others ring.
- **The sound.** How evenly loud, how much room, how bright, how wide and how loud in each part of the song: fitted per track, in small steps. `who plays what.txt` says what was done under WHAT IT GOES THROUGH.

`time` sets the length of the echoes, so give the real one.
