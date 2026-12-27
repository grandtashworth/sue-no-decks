# The script of a song

A song script is every note of every player as text. The desk writes one for each song it takes
apart (TAKE APART, OPEN THE SCRIPT). A person or an AI can read it, change it, and have the song
played again from it.

```sh
sue-no-decks script SONG [NEW.txt]            # write it. SONG is a song sheet, a split folder, or a script
sue-no-decks script SONG NEW.txt --mend       # and put right what the ear surely got wrong
sue-no-decks script SCRIPT.txt NEW.txt --time 6/8
sue-no-decks check SCRIPT.txt                 # hold it against the rules of music, and against the recording
sue-no-decks regenerate SCRIPT.txt FOLDER     # play the song as the script has it now
```

Beside each script are the same notes as sheet music (`.musicxml`, for MuseScore) and as MIDI.

## What it looks like

```
# sue-no-decks song script 1
title: Cold Harbour
time: 4/4
key: D minor
tempo: 105.4
form: INTRO 1-8, VERSE 1 9-16

== bass
kind: bass
bass, loud: 4
bass, with: free/Sneakybass/bass/finger
  1 | mf D2/8 D2/8^ F2/4 r/8 A2/8~ A2/4
  2 | p < D2/8t E2/8t F2/8t G2/4_ f A2/2)
3-4 | = 1-2
```

At the top: `title`, `artist`, `time`, `key`, `tempo`, `form`, `music`, `style`, `effects`, `source`
(the song it came from) and `bars begin at` (when each bar begins in the recording; leave it alone).
A player's lines are `NAME, WHAT: VALUE`, where WHAT is `describe`, `with`, `loud`, `bright`, `rings`,
`rough`, `depth`, `side` or `effects`, as in [a song sheet](song-sheet.md).

| Sign | Means |
|---|---|
| `D4/4` | the D above middle C, a quarter. C4 is middle C. `#` and `b` go after the letter |
| `/1 /2 /4 /8 /16 /32` | whole, half, quarter, eighth, 16th, 32nd |
| `/4.` `/8t` | dotted, and one of a triplet |
| `[D3 A3]/2` | struck together |
| `r/4` | a rest |
| `D4/4~` | tied: goes on in the next note. `[D3~ A3]/4`: only the D does |
| `D4/8'` `D4/8^` `D4/8_` `D4/8)` | short, accent, held, slurred into the next |
| `ppp pp p mp mf f ff fff` | how loud from there on. `<` or `>` before it grows or fades to it |
| `= 5` `= 5-8` | the same as bar 5, or bars 5 to 8. Change bar 5 and these change along |

Drums are `kick snare stick clap hat pedal-hat open-hat crash ride low-tom tom high-tom shaker`.
A bar has to add up. If it doesn't, the desk says which line it is and by how much.

## What regenerating does

Notes you didn't touch are played at the moment and as loud as they were. What you changed is
played as it is written. A new `tempo` takes the song's own tracks along, so the voice stays. The
voice is the song's own, so changing its notes changes nothing you can hear.

A new time keeps every note and moves it: a beat goes to a beat. From 4/4 to 6/8 or 12/8 the bars take as long as
they did, and the voice stays. In 3/4, 5/4 or 7/8 the bars have another length, and the voice can't.

## What the test knows

`check` gives a mark for whether each note can be reached and played, is in the key, clashes,
jumps, is broken into bits, and whether bars that come back say the same. **That is about the
writing.** On a song whose true notes are known, the true score and one with a fifth of its bass
notes wrong both got 97: wrong notes can be tidy music. So there is one more, SOUND, which holds a line
against its own track in the recording. It only works where a player has a track to themselves.
None of it says whether a song is good.

`--mend` reads the bass again from its track. In the same test wrong notes went from 20% to 16% of
the time, and notes that were right in key, start and place from 32% to 44%. On another song it made
the replayed bass worse: more notes than were played, and more gaps. So listen to both. It is for notes a program heard: on a score that was
right it does harm, so it never happens by itself. Lines that share a track are only mended where the song contradicts itself.
