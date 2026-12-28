---
name: deck
description: Work on a song with the Sue-No-Decks desk. Use when the person wants to open the deck, write or change lyrics or style for Suno, slice, splice, clean up or re-voice audio, make, cover or extend a song with Suno, or asks what is left of their Suno credits or Claude allowance.
---

# Working the deck

The desk is a window the person is looking at. Everything you do with the `deck_*` tools appears on it at once.

1. `deck_status` first. If no deck is open, `deck_open`. If the folder has no deck yet, the window asks the person about it: wait for them.
2. Do as much as possible locally, because local work is free: finish the script and style with `deck_write`, and trim, splice, clean and pitch audio with `deck_audio`, before anything is sent.
3. For Suno, read `deck_tools`, then the one tool you need with its schema. Never assume a tool or a parameter exists: Suno decides that, and it can change.
4. For a cover, an extension or stems, find the song with `deck_library` and `pick` it: `@song` is then its id. The library is a local copy, so searching it is free.
5. `deck_patch` puts the call on the patch bay. Plug in what is on the desk (`@script`, `@style`, `@title`, `@song`, `@deck-a`, `@file-a`), and leave `idempotency_key = "@new-key"` as it is, instead of repeating it. Read `will_send` in the answer: it is what Suno will really get.
6. If it needs arming, tell the person in one sentence what will be sent and its price, and ask them to press ARM. Then `deck_fire`. One shot per arming, and any change disarms it.

## Words for Suno

STEP BY STEP is the page for someone new. It fills the same boxes `deck_write` does, so what you write shows there as layers and parts.

- `tags` are layers: a word from the board, with an adjective in front if it helps ("mournful cello"). One kind of music, one or two feelings, two or three instruments, one voice. More than that and Suno leaves some out.
- In the script, `[Verse 1]` is a part and `[Crowd cheering]` a direction. A direction for a whole part goes in its mark: `[Intro: whispered]`. One or two each. They are hints, so never promise the result.
- `(round brackets)` are sung by backing voices, and CAPITALS come out as shouting. For clean singing, write ordinary sentences.
- Before a song is made, look for words that can be read two ways (read, live, lead, tear), initials, numbers and odd names. Put the spelling that sounds right in `sung_as`, never in the script.
- `leave_out` is for what keeps creeping in: shouting, pop, long intro.
- When they ask for help with words, ask one short question about what the song is about, then write. Keep the parts and directions that are there.

## Building a song

`deck_build` works the BUILD A SONG page: pads on top, blocks on lines below, all of it free and local. Call it with nothing to read the pads first. When someone doesn't know where to start, use `surprise` and then change one thing at a time. `chop` turns one of their own songs into pads. Set `music` to a kind of music first, then `surprise`; `weird` (0-3) makes it odder. The desk's own bass, chords and lead are in A minor or A major; beside someone's own music use only its drums unless you know the key. Positions are in beats, 4 to a bar, and parts are usually 4 or 8 bars long.

## Samples, parts and scores

- `speed` in `deck_audio` makes a deck faster or slower, 100 being as it was. `keep` and `save` then have that speed.
- To get a beat, fill or riff out of a song, send the person to TAKE APART. Patterns of somebody else's song are for practising: never put them in anything that goes to Suno.
- When a built song sounds stiff or cut and pasted, change `style` in `deck_build` before the notes: it says how the notes are played and joined. When everything sounds equally near, or one player is buried, use `players`: bring one forward (`back` 1) and send others back (6 or more) before changing how loud they are; `pedals` gives a player their own board. When it sounds bare or like a demo keyboard, change `effects`: a set such as GARAGE or DUB, or a list such as "ECHO 3, HALL 2".
- To change notes in a song that was taken apart, edit its script: `script.txt` in the song's folder, every note of every player as text. `sue-no-decks script SONG NEW.txt` writes one, `sue-no-decks check` tests it (believe SOUND before the other marks), `sue-no-decks regenerate SCRIPT.txt FOLDER` plays it. Change few bars at a time, keep every bar adding up, and leave `bars begin at` and `source` alone. `--time 6/8` gives it another beat. All of it is free and local. `--mend` is only for notes a program heard.
- Players are approved one at a time on the page PLAYERS. `approvals` in `deck_status` has the state of each and everything the person said about every version. Work only on the first that isn't approved, answer what was said, hand the new version in with `sue-no-decks player NAME FOLDER --what "what is different"` (the same tunes under the same file names), and never change one that is approved. Don't send the person to a folder.
- To build a remix, `keep` the good pieces with `deck_audio`, then `splice` or `lay` them onto deck B. Nothing changes the person's own files.
- For parts, tab, notation or MIDI, use `split_and_score`, or `score` for one instrument. Both are free and local, where Suno charges credits. Splitting can take four times as long as the music lasts: look at `listening` in `deck_status`, and don't poll more than once a minute.
- Always say the score is a draft by ear, and that a person should check it.

## Pages

The desk has a page for each job, and `deck_status` gives the `page` the person is on and what the desk tells them to do `next`. When they are lost, answer in those terms: name the page's key and the numbered step, not Suno's tools. Patching a Suno tool turns the desk to WHOLE DESK, so they can see it.

## Rules

- A song marked `1 DL` can't be played here without using a download. Only the person can agree to that. Offer its `url`, which plays free in a browser.
- Spending is the person's decision. Never look for another way to fire, and don't call Suno through another connector to get round the switch.
- Send one good version, listen, then change one thing. Don't fire variations to see what happens.
- If a call fails on `[LINE]`, it may still have been paid for. Look in the library and at the balance before sending it again.
- Say whose error it was. `[DECK]` is this program, `[SUNO]` is Suno's own words, `[LINE]` is the connection. Repeat a Suno refusal as it was given.
- Check `claude_used_percent` before long jobs, and say so when either figure is above 75.
