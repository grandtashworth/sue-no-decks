# Changelog

All notable changes, newest first. The format is [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.31.0] - 2027-01-01

### Added

- **VOICE, on MAKE A SONG: who sings, and where they come from.** Eight accents of Britain and Ireland, eight more of English, and 35 languages, each in its group, and a man, a woman or both. Claude writes the words in that language. It is a wish and no promise: the singer comes close to some and not to others, and British ones can still sound American.
- **LEVELS, a key beside the song on every page.** How loud the left and the right side are, and how loud each player is: drums, bass, guitar, keys, voice and the rest, while the song plays. TAKE IT APART gives the players their faders, once for each song, on this computer. With every fader in the middle it is exactly the song, and SAVE IT AS A NEW SONG keeps what you set.
- **Both speakers play.** A file with sound on one side only is heard on both. MAKE IT STEREO, on MY SONGS, gives a mono song two sides and saves it as a new file: the low end stays in the middle, and on one speaker it is exactly what it was. When the computer itself has one speaker turned down, or is turned up past full, FIX SPEAKERS appears beside the player, and says what is wrong.
- **What you open, or ask Claude to load, is always at the bottom.** On a page where no deck is in sight it goes in the player too, so PLAY plays it. Nobody has to know which deck it is on, or where that is.
- **Any file with sound in it opens,** also Opus in an M4A, WMA, and the sound of a film. The desk reads Opus and saves FLAC itself now. For the rest it has ffmpeg, which is a part of what gets installed, and which uses one processor and only what other programs leave.
- **A RECORDING, on MAKE A SONG.** This computer makes a whole song as a recording, with everybody in one room and a voice if there are words, and needs no internet for it. It takes about twice as long as the song lasts on a laptop with its own graphics. LENGTH goes from 45 seconds to four minutes, SOUND gives it a band's sound straight away, and STOP stops it. AT ONCE is the desk's own band, as before. FINE plays the song in many small steps, which takes several times as long and is clearer, most of all with loud guitars. The desk picks the best models that fit in the free memory. It needs the studio, which is two programs and their models in the data folder; without them the page is as it was.
- **MY RECORDS, a new page for a Brennan music player.** Everything on it, by artist or by any word. A song is heard here or on the Brennan, with its keys and its loudness on the page. LEARN THEIR SOUND fetches a dozen songs of a band and makes a band sound of them; the copies are gone when it has listened.
- **BAND SOUND, a new page.** Any song can have the sound of a band you love: how their drums hit, how rough their guitars are, how deep the bass goes, the room, and how loud each player is beside the others. It goes on the song in the player, on THE BAND, or on all tracks, one player at a time and then on the whole. AS IT WAS and THEIR SOUND change over while it plays, equally loud, and a line says how much of it you want. LEARN A BAND FROM ITS RECORDS measures a folder of your own records, here and without the internet. Only numbers are kept, no sound. The page says how far each player was from the band's own, and is now. No amplifier, compressor or tape may make a player flatter than on the records, and strokes that came squashed are opened up again. The guitars get what comes after the amplifier too: a second guitar on the other side and an echo, as the band had it. A bass that only hums gets its growl back, the low end stands in the middle, and the hiss above what a guitar speaker can play is taken away.
- **MAKE A SONG without the internet.** Pick who makes it: THIS COMPUTER, CLAUDE or SUNO. This computer writes a whole song from the words you pressed, or from nothing at all, and it plays about a second later. A line goes from CALMER, chords and shapes that most songs have, to WILDER, which nobody expects. Music for people is played by the band on recorded instruments, and techno, house, hip hop and the like are made of loops, as on BUILD A SONG. KEEP IT, THE ONE BEFORE, CHANGE WHO PLAYS and TO ALL TRACKS do what they say. STEP BY STEP ends in the same place.
- **Claude composes.** It writes the chords, the melodies and the parts, and the desk's band plays them. It takes half a minute to a minute of your Claude plan. Claude can touch nothing on the computer while it does.
- **An idea stack, and CLAUDE WRITES THEM for the words,** whoever makes the music. Type ideas one at a time, or put a note from the NOTEPAD on the stack, and Claude writes the words from all of them. You can change every line, and CTRL+Z brings back what was there.
- **A written song goes from quiet to loud.** Its verses are turned down and its choruses come up, as a producer does it.
- **THE BAND, a new page.** For when you feel something and want to hear it. Pick any of more than a hundred instruments, as many as you like and also the same one several times, press PLAY, and they play together a moment later. Everybody has a recorded instrument and plays what a person played: six guitarists over thirty tunes, and drummers from the Groove MIDI Dataset. SOMETHING NEW gives the same band another piece. People can join, leave, be silent, be louder or do something else while the music goes on. Twelve bands are ready, from BLUES BAND to ORCHESTRA and INNER PEACE. KEEP IT puts a piece in your player, TO ALL TRACKS puts everybody on a track of their own. F6 goes there from any page, and back.
- **PLAY plays the page you are on.** On every page that makes music, the player at the bottom plays what is there, and its name is beside it: the song you are building, your tracks, your rap, the band. THIS PAGE and MY SONGS, to the left of it, change between that and your own songs. The space bar is always the same as PLAY.
- **KEEP IT** on BUILD A SONG and ALL TRACKS: the song goes in your player and is saved in the project, without a question about names and folders.
- **As many instruments as you want.** In STEP BY STEP every word you press is one more, and pressing it again takes it out. Before, a second instrument took the place of the first, and ten layers were the end. There are 96 instruments to press now, on four pages, and your own can be typed several at a time. Only the 1000 letters Suno takes are a limit.
- **LIST, in the player on every page.** All your songs: one press plays one, and LIST again takes you back to where you were. So does F5.
- **Only real sounds, unless you say otherwise.** REAL ONLY on SOUNDS is lit from the start: synths, drum machines and what the desk makes by sums are put away, there and in every song you build. Press it and they are back. Nothing was deleted.
- **The sounds of the world.** Ten more drawers on SOUNDS: people, animals, weather and water, street and travel, machines, house and things, bangs, places, music bites, and what the desk makes itself. `tools/world.py` sorts large open collections into them, leaves out what was designed on a computer, gives every sound a name a person would use, and keeps who recorded it and what may be done with it.
- **More instruments, recorded note by note:** sitar, oud, qanun, ney, kora, guzheng, gayageum, baglama, bansuri, daegeum, beixiao, pan pipes, khim, taisho koto, jaw harp, handpan, a Javanese gamelan, musical glasses, harmonium, banjo, mandolin, cor anglais, contrabassoon, bass clarinet, four blues harps, a slide guitar, an electric steel guitar and more. Each is checked against the pitch it says it has. Every number of General MIDI has a recording now, also the sea, the telephone and the applause.
- **The blues, the whole family.** BLUES on BUILD A SONG has 38 kinds under WHICH ONE, from Delta, Piedmont and hill country to Chicago, Texas, swamp, jump, boogie-woogie, slow, minor, rock and desert blues. They go round in twelve bars, or in eight, sixteen or one chord where that is how it goes, and SURPRISE ME builds whole rounds. New for them: boogies, chops, picking with a steady thumb, riffs, walking and boogie-woogie basses, rhumbas, and tunes that call, call again and answer.
- **Real instruments for the SONGBOOK.** Every number a guitar tab gives an instrument has a recorded one now, from grand piano to bagpipes, where before the desk took whatever was nearest: every key was a piano and every rock guitar was distorted. One drummer plays one drum kit. `tools/real.py` sorts the recordings of many instruments at all their strengths, so soft is played soft and isn't only quieter. Nobody gives away recordings of a Hammond, so its place is taken by pipes and a harmonium.
- **Hands.** The desk plays what guitarists wrote into their tabs: bends, hammer-ons, slides, vibrato, palm mutes, strings that ring on, grace notes, trills, harmonics, strums up and down, how loud each note is, and a part that takes another instrument in the middle of a song. It read past all of that before. Players keep time like people, together but not like a clock.
- **SONGBOOK by artist.** The list has everyone who has songs, with how many, once and however their name is written. Press one for their songs, a letter to go there, or type to search both. No file was moved or deleted.
- **SOUNDS: the whole sound library as a box of cards.** Next to NOTEPAD at the top, or F4 from any page. Every sound is in a drawer, from A to Z: kicks, snares, basses, guitars, people, weather and so on. Press a letter to turn to it, press a sound to hear it at once, and go through them with the arrow keys. The star keeps a favourite, in every project. From there a sound goes on a pad, into the mixer or behind a rap, and every card says whether it may be in something you publish.
- **Hip hop, the whole family.** KIND OF MUSIC on BUILD A SONG has HIP HOP, and WHICH ONE below it has 25 of them: old school, boom bap, dark street rap, gangsta rap, G-funk, hyphy, chopped and screwed, Memphis, phonk, crunk, bounce, trap, Detroit, drill from Chicago, London and New York, grime, cloud rap, rage, Jersey club, plugg, jerk, Afro trap, trip hop and lo-fi. Each has its own drums, speed, chords and players. New for them: a deep tuned drum as a bass that slides from note to note, hats that run and climb or fall while they do, a kick that the bass and the chords step aside for, claps, a whining synth and a cowbell that plays the tune.
- **BEATS, the first drawer of SOUNDS:** finished beats of every kind of hip hop, eight bars that go round, with their speed in the name. ANOTHER TAKE goes through the drums, the bass and the tune alone. They are made only of sounds that ask for nothing, so they may be in any song or video. `tools/beats.py` fills the drawer.
- **20 STREET sounds**, made by the desk like all its noises, so they may be in any video: lowrider hydraulics, tyres, a car that pulls up, bass from a passing car, a gun that is cocked, a drive-by, police radio, handcuffs, a cell door, a lighter, a bottle, dice, a money counter, a spray can, a phone that buzzes, a basketball court, an air horn, record stabs, a crowd that shouts hey, and a tape that stops.
- **LYRICS in the RAP BOOTH: your words, large, with a ball that bounces from one to the next on the beat.** They come from any tab of the NOTEPAD or from the song, and open by themselves when you record. Say which bar they begin in, how many beats a line lasts, and how they lie on it: on the four, all through, triplets, sixteenths or laid back. Or press TAP IT and tap your own flow with SPACE, word by word.
- **SHOW ME: the desk explains itself.** The key beside NEXT, or F1, goes through every page and points at one control after the other, on a desk of its own, so nothing of yours is touched. Space waits, the arrows go back and on, Page Down skips a page, Esc stops.
- **NOTEPAD, a new page with tabs.** F3 goes there from any page, and back, and you can type at once. Name a tab or let it take its first line. It is saved while you type, and is the same in every project. Closed tabs are kept and come back. One key adds a note to the words of the song, others write [Verse], [Hook] and so on.
- **MIXER, a new page.** The tracks of ALL TRACKS, put together. The desk finds the tempo of every clip by itself and shows its beats on its own timeline: green where the song has one too, red where it hasn't. PUT IT ON THE BEAT makes it as fast as the song, at the same pitch, and follows a band that speeds up or slows down. ALL OF THEM does that for every clip. A clip can come again every 1, 2, 4, 8 or 16 bars. Every track, and all of it together, has ways to come in, to sound and to leave, 37 in all, over as many bars as you like. Faders, sides and meters for each, waves coloured by how high the sound is, and one timeline for all of it. KEEP IT makes a song of it and puts it in the player.
- **RAP BOOTH, a new page.** Pick a beat and press RECORD: four clicks, then you. The desk finds the tempo and the key by itself. Every take is on disk before anything is done to it. Then 12 sounds for the voice in front, and 56 others made from it: doubles, a crew at the ends of the lines, harmonies in the key, choirs, whispers, giants, robots, demons. A timeline for each, coloured by how high the sound is, with a fader, and one for all of it. Change anything while it plays. KEEP IT makes a song of it, ALL TRACKS moves every part to a track of its own.
- **Say what you are thinking, and hear it behind your voice.** "Rain on a tin roof, sirens far away, a huge crowd going mad." 83 kinds of sound, all made by sums and none recorded, so they belong to you. Words like far, huge, slow or rising change them, and a word nobody knows gets a sound of its own. All the way through, as an intro, an outro, or leading into every eighth bar.
- **`sue-no-decks rap VOICE.wav OUT.wav`** does the same without the window.
- **LOOP CLIP, NO SEAM** on ALL TRACKS. The desk looks for the two places in a sound that are most alike, and fades the end into what came before the first. It goes round to the end of the piece, and lines show where. Every clip keeps its own time, so several together hardly ever meet the same way twice. Your file stays as it is.
- **PLUGINS, a new page.** Effects made for other music programs work here: halls, echoes, compressors. Pick one, turn its dials while it plays, compare it with how it was, and KEEP IT makes a new file and puts it in the player. IT IS A LOOP carries what still rings at the end round to the beginning. It takes CLAP plugins that change a sound. Each runs in a program of its own, `sue-no-decks-plug`, so one that crashes takes nothing with it.
- **Old Windows plugins on the same page**, without Windows and without Wine. The desk has a loader of its own for VST 2 plugins of 32 bits, packed into the program. Put their .dll files in `~/.local/share/sue-no-decks/plugins` or `~/.vst`; they are marked WINDOWS in the list. Once open, a plugin can only calculate: no files, no network, no window. Tried with 18 plugins made with SynthMaker; others may ask for a part of Windows that isn't there yet, and then the desk says which.
- **The player is on every page**, always at the bottom left: PREV, PLAY, STOP, NEXT, a bar to jump in, and how loud everything is. It also shows, stops and moves through whatever else is heard: a deck, the band, a plugin.
- **SONGBOOK, a new page.** The desk reads chord charts of Band-in-a-Box (.SG1, .MG1, .MGU ..) and guitar tabs of Guitar Pro 1 to 4 (.GTP, .GP3, .GP4), from your project's folder and from `~/.local/share/sue-no-decks/songbook`. Search by title and artist, see a song bar by bar, put it in any key, and have the desk's own band play it: a chart as SWING, BOSSA, BALLAD, STRAIGHT or CALM, a tab with every part it has. MUTE IT leaves out your own part, ONLY IT is for learning one. It is heard within a moment, and the band learns the rest while you listen; press any bar to begin there. A line goes through the bar with the music, the numbers of the frets light up while they sound, and every player has a light. What you change is heard from where you are. KEEP IT puts it in the player, NOTES TO PLUGINS writes MIDI. The readers and the accompaniment are our own. In the terminal: `sue-no-decks chart SONG [OUT.wav]`.
- **`sue-no-decks songbook FOLDER.. TO`** sorts thousands of such files by artist, without exact copies, and makes the list the page reads.
- **INSTRUMENTS on the PLUGINS page.** They play the MIDI files in your project, track by track, with notes, bends and controllers, or a short tune of the desk's own. `<` and `>` pick the notes. PLAY tries half a minute from the first note on, KEEP IT plays all of it into a new file. CLAP and old Windows ones, and from the command line with `sue-no-decks-plug play`. Samplers stay under OTHER: they need recordings of their own, which can't be loaded here yet.
- **The desk finds what is beside it.** Sounds, models and plugins in `../share/sue-no-decks` and `../lib/sue-no-decks` next to the program's own folder are used too, so the whole thing can stand anywhere. `tools/package.py` lays it out like that, and keeps what may be passed on apart from what may not.
- **The valves at the top warm up** one after the other while the plugins load, which now begins when the desk opens. Point at them to read how many are done.
- **A notice when a new version is installed** while the desk is open. It never restarts by itself: DISMISS puts the notice away, and the new one is there the next time you open it.
- **What plays next.** Everything Claude makes is put in the player and on top of the list in MY SONGS, marked UP NEXT. It never interrupts what you are listening to: it comes after it, and then the next one down. OFF THE LIST takes one away and leaves its file alone. None of it is ever sent to Suno.
- **A whole piece can be a loop.** What still sounds at the end, echo and all, is heard at the beginning. It goes round when you press PLAY, from wherever the line is.
- **What plays when.** A track can show every sample inside it: when it begins, how long it lasts, and how high it is.
- Claude can show a piece of music on ALL TRACKS, play it and loop its clips (`deck_tracks`). What was on the page is kept.

### Changed

- **Fewer keys.** BUILD A SONG and ALL TRACKS begin with what everybody needs: PLAY, SURPRISE ME, KEEP IT, copy, remove, undo. MORE KEYS shows all the others, and it stays that way. SURPRISE ME takes any kind of music with real instruments when you haven't picked one. STOP THE SOUND is gone from the top, because STOP is at the bottom of every page.
- The player is as you left it when you open the desk again: the same song at the same place, and PREV still knows what you heard. It opened empty before.
- PREV plays what you heard before, wherever it is in the list, and NEXT goes back the way you came. Both always play. PREV used to go one up in the list, where something new may be by then.
- A note on a guitar or a bass is held until the next one, or fades away. It used to stop at once, which left holes nobody plays.
- ROUND + ROUND begins at the line when that is inside the stretch, and then goes back to its beginning.
- MY VOICE is in stage 3 now, beside RAP BOOTH. The stage is called PLAYERS + VOICE.

### Fixed

- Two parts of a tab with the same name were both played by the instrument of the first. Each has its own now.
- Guitars with an amplifier took longer to make than they last. The speaker is worked out as waves now, a note at another pitch from a table, and an amplifier comes to rest in silence: the same sound, many times sooner. Everything the desk's band plays is there sooner.
- What is made slower or faster keeps its beats in their places. They were up to 20 thousandths of a second early.
- On computers with PulseAudio, what was sung over a song was put 17 thousandths of a second too late. It is right with PipeWire and PulseAudio now.

### Known problems

- **A RECORDING works a graphics chip very hard, and the desk doesn't watch how hot it gets.** One card reached 89 degrees after three songs in a row, and a laptop crashed once while a song was being made; whether that was the cause isn't known. Save your work first, make one song at a time and let the card cool between them. AT ONCE doesn't use it.

## [0.30.0] - 2026-12-29

### Added

- **Every part of a song has its own time, speed, loudness and touch.** A row of keys on BUILD A SONG changes the part the line is in, also while it plays:
  - TIME: ten time signatures, from 4/4 and 3/4 to 6/8, 5/4 and 7/8. Drums, bass and chords are played again in it, the part keeps its number of bars, and all after it moves along.
  - SPEED HERE, and BY ITS END for a part that gets faster or slower on the way.
  - LOUDNESS from WHISPER to VERY LOUD, and BY ITS END for getting louder or softer. The players do it with their hands: soft is darker, loud is brighter.
  - TOUCH: STACCATO, LEGATO or ACCENTED.
  - NEW PART and JOIN PART put a border at the line or take it away.
- **COUNT IN**: a bar of clicks in the time and at the speed of the part that follows. On BUILD A SONG when you want it, and on ALL TRACKS before you record, unless you switch it off. The clicks aren't in the song or the take.
- STRUCK WITH: the strings with fingers, a pick, a slapping thumb or a muting hand, played by a bass that was recorded that way.
- Claude can set all of it (`parts`, `struck_with` and `count_in` in `deck_build`).

### Changed

- SURPRISE ME builds a song with a shape: a soft beginning, a build that grows, a loud last chorus and an end that slows down.
- Blocks land on bars of the time signature, and the lines on BUILD A SONG and ALL TRACKS are its bars.
- What rings at the end of a block rings out instead of being cut or starting over.
- A song begins after a second or two. What comes later in it is made while it plays.

## [0.29.0] - 2026-12-29

### Added

- **Sing over it.** RECORD OVER IT on ALL TRACKS plays the song from the line and records your microphone or line in with it. Every time is a new TAKE on a track of its own, placed where you sang it: the delay of the sound card is measured and taken off. Mark a stretch and the recording stops at its end by itself. INPUT, CHANNEL and the level are on the page.
- **From the pads to the tracks.** TO ALL TRACKS in BUILD A SONG opens the song with every player on their own track, for levels, MUTE, SOLO, and singing over it. Change the song on the pads and press it again: your takes, levels and cuts stay.
- **SAVE EACH TRACK** writes every track to a WAV of its own, all equally long and as loud as you hear them, for Ardour, Reaper or anything else. Reaper opens the project file beside them.
- Fills in BUILD A SONG are made of rudiments, in music that is played with sticks: paradiddles over the toms, and a five, seven or nine that leads on. The FILL pad of songs from before can sound different.
- The input you chose last is the one a new project begins with.

### Changed

- NEXT and PREV go on to the next song that can be heard while you listen, instead of stopping at one that isn't here.
- A song can't be saved while others are still learning a part of it. It would have been half theirs and half the old one.

### Fixed

- The poster on the first page lay under a card.

## [0.28.0] - 2026-12-28

### Added

- **Rudiments.** On TAKE APART a click in a drum pattern can put down a whole set piece: flams, drags, open and closed fives, sevens, nines, long rolls, paradiddles, ratamacues, 22 of them. Every stroke has its own hand, moment and pressure, and the grid shows them. The weights come from 1,150 performances by real drummers. Changed patterns keep them as a line of text.
- **Struck with.** Basses and guitars can be played with FINGERS, a PICK, SLAP or PALM MUTED, on TAKE APART, on ALL TRACKS and with `--hand`. Each is another set of recordings. In a slapped line a finger pulls the octaves; in the others, notes that were hardly touched in the song become ghost notes, where somebody recorded those.
- **The other hand.** A string that is held loosely dies early. The desk reads that from the song, note by note, and plays it.
- A slap bass, by bmccosar on ccMixter (CC-BY 3.0). `tools/fetch.py get` and `tools/mix.py` fetch and tune it.
- Equal quick strokes on one drum go hand to hand and grow a little towards the last.

## [0.27.0] - 2026-12-28

### Added

- **Pressure.** Every note is now played as hard as it was in the song. The desk reads the hand from the song's own track: how loud a note is against its neighbours, how bright, how it snaps at the start, and whether a hand lay on the strings. The other instruments then play it that way: a string that is dug into is brighter and a little sharp at first, a soft one is round, a kick that is hit hard has more of the beater in it, and a cymbal can be tapped.
- PRESSURE on TAKE APART and ALL TRACKS: AS IN THE SONG, TWICE AS MUCH, HALF AS MUCH, or NONE, A MACHINE, to hear what it does. `--pressure` does the same for `pattern` and `remix`.
- How much brighter an instrument gets when it is played harder is measured, on up to 40 recorded instruments of each kind that somebody played at several strengths.
- Where no song says how, a phrase leans towards its longest note and lets go before the next breath.

### Fixed

- The loudness of a note that was written down from a song only said how sure the desk was of it. It had nothing to do with how hard it was played, so instruments were given a random touch, and scores random dynamics. New scores and patterns have the real one. For songs that were taken apart before, take them apart again to have it in the patterns; swapped instruments have it at once.
- Drums that were hit softly were only quieter, never duller.
- Recordings were made equally high instead of equally strong, so a hard stroke came out quieter than a soft one. An amplifier or a squeeze after that evened out the rest: now every note is held against the song once more at the very end.
- On a busy computer the song's own instrument could come back for a moment while others were still learning it.

## [0.26.0] - 2026-12-28

### Added

- **Everybody at once.** On TAKE APART, panel 3 shows every instrument of the song with the notes and loops it plays just now, eight bars at a time, and turns over by itself as the song goes on. Double-click a loop to see it large and change it.
- **Click an instrument and swap it.** Each one has a SWAP key, and the settings below are for the one that is picked. Others play the stretch where the song is within a few seconds, and learn the rest while you listen. Before, a guitar took up to half a minute to come in. The same goes for ALL TRACKS and SWAP ALL.

### Changed

- The list of patterns says how many there are and that the wheel shows more, and NOW stands beside those that are heard.

### Fixed

- The page keys became narrower and jumped as soon as something played.
- The panels of TAKE APART end at the same height, and long labels have room.

## [0.25.0] - 2026-12-28

### Added

- **ALL TRACKS**, a page with the whole song on a time line: every instrument of the song on a track of its own, and below them as many clips of yours as you like. Pick forty sounds and add them in one go, each on its own track or one after another. Drag them, make them longer so they go round, cut them, copy them, fit them to the beat of the song, and drop files from anywhere. MUTE, SOLO and a level for every track. It is kept with the song, and SAVE SONG AS makes a file of what you hear.
- **What you try is heard in the song while it plays.** On TAKE APART, PLAY THE SONG and then change a note, pick other instruments or another way of playing: within a moment it is in the song, at every place where that pattern is. AS IN THE SONG compares, KEEP IT IN THE SONG leaves it there.
- Five seconds back and on, and ROUND + ROUND for the place you are working on.
- SWAP ALL, LIVE gives every instrument to others one after another, while the song goes on.
- STOP THE SOUND is on every page while something is heard. ESC does the same.

### Changed

- Labels that said something else than the key does: START AGAIN is CLEAR THE SONG or EMPTY THE MIX, LEVEL is MAKE IT LOUD, KEEP PITCH is lit when the pitch is kept, CUT IN and CUT OUT are CUT STARTS and CUT ENDS everywhere, TO DECK A says where it goes, and many explanations now say what happens when nothing is marked or what is replaced.
- A finished remix no longer pulls you to another page. It says where it is.
- Settings that can't do anything with the PLAIN sounds of BUILD A SONG are dark until a kind of music is picked. A change to them no longer silences a song that plays.
- A feeling picked for Suno leaves a song you laid out alone.
- An empty pad asks for a sound. CHOP A SONG is its own key.

### Fixed

- START BLANK could bring an old song back over a new one.
- STOP on PEDALS could start something else while the band played on. TO DECK B with everybody playing gives the whole song, not one pad.
- PAUSE on MY SONGS could open the browser or start another song.
- APPLY on the voice rack adds up no more: it always starts from the sound as it was before.
- Picking another pattern threw away changes to the one before. They are saved beside it now, and UNDO also brings the song's own sound back.
- After the mix had played to its end, the next piece went in front of it.
- GET THE NOTES could write down the deck that isn't on that page, and keys for the decks worked on pages without one.
- An edit on one deck stopped the other.
- A dark key could still do something. Now it only says why it is dark.

## [0.24.0] - 2026-12-28

### Added

- **Claude Code runs inside the desk.** The new key CLAUDE opens a page with your own Claude Code on it: start a new talk, go on with the last one, or pick an older one. It keeps working while you are on another page, and F2 goes there and back.
- Claude can work in another folder than the deck's. Its tools still reach the desk it sits in.
- Marking text with the mouse, CTRL+C, CTRL+V, the wheel, dropped files, and SHIFT+ENTER for a new line all work there. A press that costs credits is still only yours to unlock.

### Fixed

- Moving the window along the edge of the screen, where the desktop snaps it to half the screen and back, could leave a scrambled picture or end the program.

## [0.23.0] - 2026-12-28

### Added

- Sue. She hangs on the wall of START, and she is the face on the icon.

### Changed

- The program is called Sue-No-Decks, everywhere: the command, its folders, the plugin and this project.

## [0.22.0] - 2026-12-28

### Changed

- The whole desk has a new look: walnut, brass, enamel, bakelite, turned metal and coloured glass, all lit by one lamp and worked out on the processor for every pixel. Every stage of the work has a colour of its own. Claude's limits are meters with a needle.
- Letters are no longer all equally wide. Only what you type, the log and lists of figures keep the old kind.
- The licence is now the AGPL, version 3, instead of the GPL. New: a commercial licence for those who want to keep their version closed (`LICENSING.md`), and an agreement for contributors (`CLA.md`). Earlier versions stay under the GPL.

### Fixed

- Sentences break where the line is full, not long before it.

## [0.21.0] - 2026-12-28

The work in the order it is done, and players you approve one at a time.

### Added

- PLAYERS: one instrument at a time, each version beside a real one, playing the same tune and going on at the same place when you switch. Say what is wrong with it (or type it) and press NOT YET, or press APPROVED: then nobody changes that player any more, unless you open it again. New versions show up by themselves.
- `sue-no-decks player NAME FOLDER --what TEXT` hands in a version. Claude reads what was said in `deck_status` (`approvals`).

### Changed

- The pages follow the work: 1 GET A SONG, 2 GET ITS NOTES, 3 THE PLAYERS, 4 FINISH IT. Each stage remembers the page you used last, and a key on the right goes on to the next. START shows the same four columns.

### Fixed

- Synthesizers no longer stand in for real instruments in REMIX, TAKE APART and replays. If no kind of music was picked, that counted as "machines may play". Now a real instrument is played by a recording of one, or by nobody, and the list says so.

## [0.20.0] - 2026-12-28

Pedals that sound like the real thing, and a page that shows who has what.

### Added

- PEDALS shows who goes through what: a card for every player of your song and for every other sound, with the boxes on their board in their own colours, crossed out where one is off, and a lamp for whoever is heard.
- EVERYBODY plays the whole song with everybody's pedals, and goes on while you walk from player to player. ONLY BASS (or whoever is picked) is that one alone.
- 18 boxes, 47 in all: SEESAW, THE BOUNCERS, SLOW RISER, UNPLUGGED BY ACCIDENT, BLUE MONDAY, RANGER DANGER, HIGHER POWER, DIVIDE AND RULE, BOTTOM FEEDER, GOOD VIBES ONLY, SEASICK, MORSE CODE, MERRY-GO-ROUND, TWO FLOORS UP, AFTER YOU, HOT PLATE, CHOIR PRACTICE and TIN MAN. Four boards to begin with that use them.
- A distortion or an amplifier brings a loudspeaker along when the board has none.

### Changed

- The amplifiers and distortions were measured against real ones and rebuilt. TWIN DISAPPOINTMENT really stays clean now, MARTIAL LAW and TEA AND VOLTS lost their boxy middle, and GREEN WITH ENVY its fizz.
- The loudspeakers are measured ones, with all their narrow peaks and holes, instead of a few filters.
- Boards and songs you saved with pedals sound different from before, because the pedals do.

## [0.19.1] - 2026-12-28

Keys that answer.

### Fixed

- SAMPLES, PARTS and TAKES looked dead in a project that has none yet: the only answer was a line in the log. Now the key lights, the list goes there and says why it is empty, and what the desk has to say about any press stands in large letters where NEXT is, for seven seconds.
- Turning the page took nearly half a second in a large window. It is about three times as fast.

### Changed

- A key goes down the moment it is pressed, before the desk does what it says.

## [0.19.0] - 2026-12-28

Step on a pedal while it plays.

### Added

- Pedals are live. Step on one, press its switch, turn a dial, move a box or walk the player back, and you hear it in what is playing, about a fifth of a second later. Echoes ring on and nothing clicks.
- On PEDALS you can send through: deck A or B, the song that plays in MY SONGS, a whole song from TAKE APART, a pattern, or one player of BUILD A SONG while the rest of the song plays on. Whatever plays when you open the page goes on and is chosen.
- WITHOUT switches between the bare sound and the pedals in the middle of a note.
- `tests/live.sh` steps on a pedal in the real window and listens at the other end.

### Changed

- Nothing has to be made ready after a change on PEDALS any more, and a deck plays to its end there instead of 12 seconds.
- Pedals are only heard on PEDALS. On every other page a deck or a song plays as it is in its file. TO DECK B keeps the sound with the pedals.
- A sound that goes to a deck or a pad with pedals on it is never louder than full.

## [0.18.1] - 2026-12-27

### Changed

- The guide to scripts says that `--mend` can also make a bass worse.
- The pedals of a guitar are found from up to 24 strokes instead of 8, with a share for every loud part of the song, and two different amplifiers are held against the song note by note at the end. A few notes more or less can still give another board, but no longer one that sounds clearly worse.

### Fixed

- A board of pedals written in a song sheet, or put on a guitar pattern, had the desk's own amplifier running as well. Now it has only its own, and `who plays what.txt` names the board.
- MATCH THE SONG looked for pedals for a guitar that already had an amplifier.

## [0.18.0] - 2026-12-27

The whole song as a script you can read, change and have played again.

### Added

- Every song that is taken apart gets a script: each note of each player as text, with note values, dots, triplets, ties, rests, loudness from ppp to fff, accents, short and held notes and slurs. The same notes are beside it as sheet music and MIDI. A person or an AI can change it. `docs/song-script.md` says how to read it.
- OPEN THE SCRIPT and REGENERATE on TAKE APART: change the text, save it, and hear the song that way. Notes you didn't touch are played as they were.
- TIME puts the script in 6/8, 12/8, 3/4, 5/4 or 7/8. In 6/8 and 12/8 the song's own voice stays.
- A test for scores: can it be played, is it in the key, do players clash, does a bar that comes back say the same, and does the recording really have this note. The last one matters most: wrong notes can be tidy music.
- `sue-no-decks script`, `check` and `regenerate` do the same from the command line. `--mend` reads the bass again from its own track, and puts right what the song itself contradicts.

### Changed

- Whoever plays with breath or a bow swells, brightens and dies down with the notes of the song, instead of holding every note level like a keyboard.
- A line called trumpet, trombone, horn, sax or flute goes to such an instrument, not to strings.
- A sheet can ask for marching cymbals: a pair clashed by hand. `with` takes any drum for a drummer.

### Fixed

- Trumpets and horns no longer slide over more than four semitones in a written part.

## [0.17.0] - 2026-12-27

Instruments that suit each other, not only what was asked for.

### Added

- SWAP EVERY INSTRUMENT lets six judges choose. Each hears one thing, measured on the notes that will really be played: CASTING (is it what was asked for), TUNER (is it in tune), TIMING (is it quick enough, does it last), SPACE (do two cover each other), HARMONY (do their overtones grind) and FRONT (does the lead stand out). They complain, propose somebody else and vote; one strong objection stops a change, unless a second change settles it.
- `who plays what.txt` says who was swapped, why, and who was against. What they couldn't settle is listed for your ears.
- `argue` in a song sheet does the same for a song played from its score.

### Changed

- A bass guitar is no longer swapped for a synthesizer, except in music made by machines.

## [0.16.0] - 2026-12-27

Pedals to stack, a stage to stand on, and a desk that looks like a machine.

### Added

- PEDALS, a page of its own: 30 pedals, amplifiers, loudspeakers, echoes and rooms, each doing one thing, to stack in any order, as often as you like. Real dials, a switch on each, and you hear every turn while it plays. Their names are jokes about gear that everybody knows.
- MATCH THE SONG: measures how a note unfolds in the song a pattern came from, then stacks pedals and turns their dials until a note of yours does nearly the same. A song played again from its score does this for each guitar and bass.
- NEAR OR FAR: a stage on which you drag each player forward, back and to the side. Whoever is far away has less treble, the walls close behind them, and more of the room than of themselves. DRUMS, BASS, CHORDS, LEAD and your own pads each keep their pedals and their place in the song.
- Ten boards to start from, and SAVE THIS BOARD for your own.
- A whole board can be given to `--effects` for `pattern`, and to an instrument in a song sheet, which also takes `depth` and `side`. Claude sets `players` when it builds a song.

### Changed

- The whole desk looks different: painted metal that has been knocked about, bakelite keys that light up, engraved names, rust.
- The amplifier in EFFECTS is made of the new pedals.
- In a song played again, whoever plays softer in a part also stands a little further back there.

### Fixed

- In a song played again, long chords and bass notes went silent too early: one dip in the track ended them. Now they ring for as long as they do in the song, and muted strings are struck each time.
- The first page: long titles were cut off, and text ran into the prices.


## [0.15.0] - 2026-12-27

PLAY on TAKE APART took up to 20 seconds, played two bars and stopped. Now it starts at once and you can see where you are.

### Added

- THE WHOLE SONG, on TAKE APART: a picture of the song with marks where the picked pattern is played. PLAY THE SONG plays it, a click in the picture goes there, and the patterns that are heard light up in the list.
- SPACE plays and stops on TAKE APART.

### Changed

- A pattern goes round until you press STOP.
- The top line says when a sound is being fetched, and what is playing.

### Fixed

- PLAY converted the whole track to play two bars of it. Now only that place is read: a sixth of a second instead of 12 or more.
- Any sound at 44100 Hz loads about seven times as fast.
- A song picked with MY OWN FILE goes on the shelf for other people's songs when the file itself says it is by somebody else.

## [0.14.0] - 2026-12-27

The right instruments still sounded like a demo keyboard. Now they go through what instruments go through, and held notes are held.

### Added

- Effects: SQUEEZE, WAH, DIRT, AMP, PHASER, FLANGER, CHORUS, TREMOLO, CRUSH, TAPE, RADIO, WIDE, ECHO, ROOM and HALL. Echo keeps time with the song. All made here, with nothing to install.
- EFFECTS, on BUILD A SONG and TAKE APART. AS THE MUSIC gives each instrument what it usually has in that kind of music; there are ten sets, from DRY to BROKEN. `--effects` for `pattern` and `remix`, `effects` in a song sheet and for Claude, all of which also take a list such as "ECHO 3, HALL 2".
- A song played again from its score is held against the song's own tracks: how evenly loud, how much room, how bright, how wide, and how far each player is in front in each part. `who plays what.txt` says what was done.

### Changed

- In such a song, the desk hears for itself which notes are struck and which are held, and where a hand lets go. A chord that was written down as ten short notes is one long chord again.
- Power chords are played whole when only their lowest note was written down.
- An amplifier gets the whole chord, played on clean strings, instead of a pile of recordings that were each distorted already.

### Fixed

- In METAL and other muted styles, open chords and the bass of a real performance were muted like the rest. Only the players who are said to mute their strings do so now.
- A glockenspiel sounded an octave too high, because its recordings are named so. `tools/mix.py` knows now. A music box is played on one.

## [0.13.0] - 2026-12-27

The notes say what is played. How they are glued together is what makes it music.

### Added

- A player between the notes and the sounds. Notes grow out of each other: a horn or a bow goes on without a new start, a guitar is hammered and slid, a bass slides, a synth glides. Both tones bend together through the joint and their waves are lined up, so there is no hole and no click. Chords are spread as a hand spreads them, a pedal holds until the harmony changes, long notes shake, soft notes are duller.
- PLAYED LIKE, on BUILD A SONG and TAKE APART: 24 ways to play the same notes. One for each kind of music, and CLASSICAL, ROMANTIC, GOSPEL, BOSSA NOVA, LULLABY, DRUNK and STRAIGHT, which is how a machine does it and how the desk did it until now. `--style NAME` for `pattern` and `remix`, `--style ALL` for a pattern in all of them, `style` in a song sheet and for Claude.
- Short notes use the short recordings where there are any: bouncing bows, tongued brass, muted strings.
- Held notes last as long as they are written. A recording that is too short goes round in its steady part.
- The song sheet guide says how a note's number becomes its loudness.

### Changed

- A song played again from a score keeps its own timing and loudness. Only what happens between the notes is new.

### Fixed

- "A piano" is no longer an electric one, and "a string section" no longer a synth or a harp, unless the words say so.

## [0.12.0] - 2026-12-27

A song is a set of patterns. Take them out, change them, use them.

### Added

- TAKE APART, a new page. It splits a song into its instruments and finds the beats, fills, riffs and tunes in it, with where each one is played. A pattern shows as a grid to click in, and can be heard as in the song or on instruments from your library, moved up or down, made faster or slower, opened as tab, sheet music or MIDI, and put on a pad for a new song. Changed ones are saved beside the first.
- SWAP EVERY INSTRUMENT, on the same page: the whole song again with other instruments, chosen for a kind of music if you like. The voice stays.
- MY SAMPLES: single drums and notes out of your own songs go on a shelf of their own, and BUILD A SONG can play new music on them. Songs by others go on another shelf that never gets into a new song by itself.
- Your own music collection, searched by artist, title, album, year or kind, from an index named under `[music]` in the settings.
- SPEED on both decks and on patterns, as a dial and as a slider with a number, from 25 to 400 %. The pitch stays, or goes along as on a tape. What you cut, keep or save has the speed you hear. For Claude: `speed` in `deck_audio`.
- On the command line: `music`, `patterns`, `pattern` and `remix`. A pattern is a text file that can be changed in any editor.
- `tools/fetch.py check` holds the recordings in every pack from GitHub against the repository's own checksums, and with `--execute` fetches wrong ones one by one. `get` does it by itself.

### Changed

- A song played again is as loud as the song itself, with a limiter for the peaks, and each new track gets closer to the tone of the old one.
- Notes that are struck or picked begin on the beat, not with the hand on the string before it.

### Fixed

- A stretch that is kept was missing from the version without the voice.
- The guitars of Black And Green Guitars were white noise: GitHub's archive of that pack is damaged. If you have it, run `tools/fetch.py check "Black And Green Guitars" --execute`, move `sounds/free/Black And Green Guitars` away, then run `tools/mix.py "Black And Green Guitars" --execute` and `tools/sounds.py catalogue`.
- A line of the score that belongs to one instrument keeps the octave it was written in.
- Guitars played through the desk's own amplifier were dull. Its loudspeaker now has the bite around 3 kHz of a real one.
- A rough electric guitar is no longer played by an acoustic one or a banjo.
- A stretch of a track that is kept no longer counts for the loudness of the new instruments on that track.
- `tools/sheet.py` accepts the names of the score's lines in `tracks`.

## [0.11.0] - 2026-12-27

The right instrument plays the right notes.

### Added

- Song sheets can say which tracks an instrument is on (`tracks`), and keep a stretch of any track as it was (`keep`).

### Changed

- `sue-no-decks replay` listens to what an instrument is called: a trumpet is played by a trumpet and not by a synth brass, and an orchestra's bass drum isn't swapped for a rock kick.
- Claps, ticks and cymbals get the notes the score wrote down as a snare or a hi-hat, in the parts where they play.
- `sue-no-decks-ear` takes the wobble of a deep drum for a new hit less often. On a loud metal song it writes 366 kicks instead of 564, and finds nearly as many of the real ones.
- Fast guitar and bass notes end where the sound fades, and guitar strokes no longer get a fifth that may not be there.

### Fixed

- `sue-no-decks-ear` could stop with an error when a note fell just before the last bar line.

## [0.10.0] - 2026-12-27

Play a whole song again, with an orchestra on call.

### Added

- `sue-no-decks replay SHEET.json FOLDER` plays a whole song again on recorded instruments. A song sheet says what plays, a MIDI file which notes, and the song's separate tracks how loud. It writes a track for each instrument, a mix with the voice and one without, and who plays what, with credits. Without a folder it only says which sounds it would use.
- A recorded orchestra: trumpet, horn, trombone, tuba, violins, cellos, flute, oboe, clarinet, bassoon, saxophone, harp, church organ, harmonica, harpsichord, vibraphone, marimba and orchestra drums, from two CC0 libraries. The desk plays them where a mood or a kind of music asks for one.

### Changed

- `sue-no-decks-ear` finds the fast strokes of picked guitars and basses it used to miss. On a loud metal song with known notes it now finds 82% of the bass strokes instead of 32%, and 58% of the guitar's instead of 21%. Clean instruments are heard as before.
- `sue-no-decks-ear` also writes `song.mid`, a MIDI file with a line for each instrument.
- `tools/mix.py` can tell the octave of high instruments too.

### Fixed

- Messages in the terminal said `[DECK]` twice.

## [0.9.0] - 2026-12-27

Pick a mood, and real instruments play it.

### Added

- Real bass guitars, double basses and synth basses play the bass, each where it suits the music. They come from the packs in `sounds/free`.
- Recorded guitars, pianos, electric pianos, pads and synths play the chords and the lead where there is a pack for them. FluidR3 plays the rest.
- `docs/song-sheet.md`: a description of a song and its instruments that the desk can be given, and `tools/sheet.py`, which checks one and finds the nearest free sounds.
- MOOD on BUILD A SONG: hopeful, melancholic, dark, aggressive, hypnotic, cinematic, lo-fi or distorted. Each has its own drums, bass, instruments, speed and key. A FEELING picked in STEP BY STEP sets it too. With only a mood picked, SURPRISE ME finds a kind of music that has it.
- `tools/sounds.py` measures how bright and rough every sound is and how long it rings, and lists the ones that suit each mood.
- FREE SOUNDS on BUILD A SONG. It starts lit, and plays only packs whose licence is known. Press it to add the private ones.
- SAVE SONG AS.. also writes a small text file with the names of everybody whose sounds are in the song.
- `tools/fetch.py` downloads free packs from GitHub and archive.org. It asks the site for the licence, refuses those that forbid selling or changing, keeps the original and writes `sounds/CREDITS.md`. `sounds/sources.json` lists the packs.
- `tools/mix.py` makes sounds the desk can play out of the originals: it puts the microphones of a drum kit together, picks the best of each drum, and measures what note a bass really plays.

### Changed

- Every kind of music asks for drum kits that suit it.
- Only one song on a computer is split into parts at a time. A second one waits for the first.
- Splitting a song needs 2 GB of memory instead of 5.5, and sounds the same.

### Fixed

- HOW WEIRD and KIND OF MUSIC didn't make new sounds if the speed stayed the same.

## [0.8.0] - 2026-12-27

### Added

- Recorded instruments play the bass, the chords and the lead of every kind of music: guitars, pianos, organs, strings, brass, sax and more, with a cast that suits the music. They come from the free FluidR3 set (`fluid-soundfont-gm`), or from a `.sf2` file of your own in `~/.local/share/sue-no-decks/sounds`. Without either, the desk makes the sounds itself as before.
- `sounds/`: one sorted folder for every pack, with an inbox, a half for packs whose licence is known and a half for the rest. `tools/sounds.py` copies a folder or an archive in, sorts it by what each sound is, skips what is there already, notes the licence and writes a catalogue. The sounds themselves stay out of git.
- `tools/metrics.py`: what the project can say about itself, from GitHub's own counts. The desk reports nothing about anybody.

### Changed

- The desk takes the sorted folders' word for what a sound is, keeps the drums of one kit together in them, and reads flat chords (`Bflat major`).

## [0.7.0] - 2026-12-27

SURPRISE ME knows its music.

### Added

- KIND OF MUSIC on BUILD A SONG: rock, pop, metal, punk, funk, reggae, blues, country, folk, jazz, darkwave and industrial play the way those songs do. Speeds, beats, bass and turns of chords come from averages over more than 2,000 songs written out as tab. No song itself is in there. House, techno, hip hop, synthwave and drum and bass are made by the book.
- HOW WEIRD, from how people play it to odd beats, wrong instruments and things that fall over.
- Your own drums: put packs of drum sounds in `~/.local/share/sue-no-decks/sounds`, or links to where they are. They are sorted by name, and each kind of music takes a kit that suits it. Recorded guitar chords are used for strumming. The files are never changed.
- `music` and `weird` for `deck_build`.

### Fixed

- WAV files from some old samplers were refused, because their first part is four bytes too long.
- SAVE SONG AS and TO CUT + REMIX said there was no song while its sounds were still being made. Now they wait for them.

## [0.6.0] - 2026-12-27

An easy way in: one question at a time.

### Added

- STEP BY STEP, a page for making a song by answering one question at a time. Press a word, then the word that goes in front of it ("mournful cello"), and + for one more. Each word says how it sounds. PICK ONE FOR ME leaves it to luck, any word of your own works too, and you can stop after the first question.
- The layers, and the two boxes Suno gets, stand beside the questions and fill up as you answer. They are the same boxes as on the other pages, so what you do in one place shows in the other.
- Directions for each part of a song: how it is sung, what the band does, and sounds that happen in it. In the words, parts (`[Verse 1]`) are green and directions (`[Crowd cheering]`, or the `whispered` in `[Intro: whispered]`) are blue.
- Six ready shapes for a song. Words you wrote already are kept.
- TRICKY WORDS finds words with two sounds (read, live, lead), numbers and initials, and sends Suno a spelling that sings right. Your own words don't change.
- Language and accent, and things to leave out.
- HEAR ONE OF YOURS plays a song from your own library with the picked word in its style. It never uses a download.
- GET CLAUDE TO HELP copies a request for Claude to write the words.
- `deck_write` takes words with an adjective, `leave_out` and `sung_as`.

### Changed

- When Suno writes the words, it is now told the shape and directions of the song too.
- What goes to Suno starts with the kind of music, then feeling, instruments and voice.
- I WRITE THEM asks for words when there are only section marks.

## [0.5.0] - 2026-12-26

Somewhere to put a song together, and to play.

### Added

- BUILD A SONG: 24 pads you play with the mouse or the keyboard, and a song below them made of coloured blocks. Drag a pad down to put it in, drag blocks to move them, drag their edge to make them longer. Everything lands on the beat.
- SURPRISE ME lays out a whole song from your pads, with its parts named, and plays it. Every press gives another.
- CHOP A SONG finds the beat of a song and puts up to 8 pieces of it on pads. Also from MY SONGS, and a marked cut goes on a pad with CUT TO A PAD.
- Eight sounds to begin with: drums, bass, chords and a lead, made by the desk itself at the speed of your song.
- Change the song while it plays and hear it at once. Pads play over it, light up when they sound, and every line has a meter and can be switched off.
- `deck_build`, so Claude can lay out a song on the same page.

### Changed

- The start page has eight jobs, with the whole desk as one of them.

### Fixed

- PLAY starts at once. On many computers the rest of the song was converted to another rate first, which took seconds with a long one.
- Playing and recording use a fraction of the processor they did: the window was drawn far more often than anyone can see.
- If the sound system stops by itself, the desk goes on from the same place.

## [0.4.1] - 2026-12-26

### Changed

- SAVE AS, and Ctrl+S, open a save window where you give the file a name and a place. End the name in `.wav`, `.mp3` or `.flac`. Before, it went into `takes` under the date without asking.

## [0.4.0] - 2026-12-26

The desk now starts from what you want to do, not from a wall of tools.

### Added

- A first page that asks what you want to do, and a page for each job: MAKE A SONG, MY SONGS, CHANGE A SONG, CUT + REMIX, GET THE NOTES, MY VOICE. Each shows only what that job needs, larger, numbered in order.
- A NEXT line that always says what to do now, and a mark on the step it means.
- MAKE A SONG: SUNO WRITES THEM, I WRITE THEM or NO SINGING. With the first, one sentence is enough.
- CHANGE A SONG: say what should be different in your own words, make it longer, join the parts, or mix two songs. The right Suno tool is picked and filled in for you.
- What will be sent, in plain words with its price, beside the keys that send it.

### Changed

- Everything at once is still there, as WHOLE DESK.
- What Claude patches in is shown on the whole desk, so nothing can be armed unseen.

### Added

- `deck_status` tells Claude which folder the file list shows and what is picked in it.
- Badges, a map of the code, and notes for contributors.

### Changed

- `unsafe` code is forbidden in every crate.
- The window test waits for each step to show its result, so a slow machine can't fail it. It also gave up on a kept sample that arrived a moment late, which is what stopped 0.3.0 from being published. On GitHub, lint, tests and window run side by side.

## [0.3.1] - 2026-12-26

The first package with everything in 0.3.0, which was tagged but never published.

### Changed

- The decks come first. The script and style moved below them, in Suno's colour and under a heading of their own, because they are words for a new Suno song and change nothing on the decks. The box for your own style words now comes before the keys, which are only shortcuts.

### Fixed

- The window test marked a cut without waiting for the song to load.

## [0.3.0] - 2026-12-26

### Added

- The decks work like tape. The whole sound is drawn as a graph: click anywhere to move there and play, pause, and mark CUT IN and CUT OUT as it runs. KEEP CUT copies the marked piece into the project's `samples` folder and leaves the sound whole.
- OVERLAY puts one deck's cut over the other, both playing, beside INSERT, which joins it in. Together with samples, that is a mixing desk.
- FILES: browse any folder on the desk, with keys for the project, its samples, parts and takes. Double-click a sound to load it, or a score to open it in its own program.
- SPLIT + SCORE: splits a song into voice, guitar, bass, piano, drums and the rest, and writes down the notes of each, on your own computer and for nothing. Out come WAV files, a Guitar Pro 5 file with strings and frets for TuxGuitar, MusicXML for notation programs, and MIDI that keeps time with the WAV files for mixing programs. It is a draft by ear, and wants checking.
- SCORE ONLY for one instrument, which takes seconds.
- The same for Claude: `keep`, `lay`, `split_and_score` and `score` in `deck_audio`.
- Keys: I and O mark a cut, P plays it, K keeps it, left and right move along.

### Changed

- The desk is laid out on a finer grid, with wider graphs. No text is smaller for it.
- PLAY goes on from the line, and pauses where it is, instead of always starting at the selection.
- Two quick clicks in different places are no longer taken for a double-click.
- Building needs Rust 1.92, and the package needs Debian 13, Ubuntu 24.04 or newer: the splitter's library does not link with older ones.

## [0.2.1] - 2026-12-26

### Fixed

- After being minimised or covered, the window came back see-through, with only the parts that changed drawn. All of it is drawn now.

## [0.2.0] - 2026-12-26

### Added

- Your songs: the account's whole library, listed on the desk and kept on this computer. New songs are found when the deck opens. Search, pick, play, pause, step and seek. Songs you have downloaded before play here for nothing; the others open on Suno's page, or use a download if you press twice.
- A price on every key that spends, before anything is pressed, taken from Suno's own price list or measured. SEND shows it again.
- A strip under the header that says what the control under the mouse does, whether it works here or at Suno, and what it costs.
- TO SUNO on each deck uploads it to your library. Tried against a pretend server only so far.
- New songs appear by themselves once Suno has made them.
- If a call's answer is lost, sending the same thing again reuses its key, so Suno doesn't charge twice.
- `deck_library` for Claude, and the labels `@song` and `@new-key`.

### Changed

- The desk is two marked halves: green for this computer, amber for Suno. The console sits outside both.
- The Suno board has short names in a fixed order, large enough to read, coloured by what they do: green looks, blue changes your account, amber spends.
- REC is now REC MIC, and an empty deck says which input it will record.
- FIRE is now SEND.

### Fixed

- After an update, Claude couldn't open the deck from a session that was already running.

## [0.1.1] - 2026-12-26

### Fixed

- Labels such as `@script` in a patch from Claude were sent to Suno as those very words, and paid for. They are filled in now, and a label that is still standing is refused before anything is sent.
- The credit balance was asked of the wrong Suno tool, so credits left and measured costs stayed empty. The deck now asks each tool that might know and keeps the one that answers. Download credits are never mistaken for song credits.

### Added

- `deck_patch` answers with `will_send`: what Suno will really get.

## [0.1.0] - 2026-12-26

### Added

- The desk: script, two audio decks, voice rack, style board, Suno board, patch bay and console in one window that scales as a piece, drawn without a graphics card.
- Local audio: load, record, trim, cut, splice, fade, level, reverse, undo, save, and a voice rack with pitch.
- Suno through its official MCP server, with sign-in in your own browser. The board is built from the tool list Suno sends.
- ARM and FIRE: nothing that may cost credits is sent by accident, or by Claude alone. Costs are measured and kept in a ledger.
- Every message says whether it came from the deck, Suno, the connection or Claude.
- Projects: a dotfile per folder, and a question when there isn't one. Window size remembered per screen.
- A Claude Code plugin that works the open desk, and a status line that shows Claude's 5-hour and weekly use.

[Unreleased]: https://github.com/grandtashworth/sue-no-decks/compare/v0.5.0...HEAD
[0.5.0]: https://github.com/grandtashworth/sue-no-decks/compare/v0.4.1...v0.5.0
[0.4.1]: https://github.com/grandtashworth/sue-no-decks/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/grandtashworth/sue-no-decks/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/grandtashworth/sue-no-decks/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/grandtashworth/sue-no-decks/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/grandtashworth/sue-no-decks/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/grandtashworth/sue-no-decks/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/grandtashworth/sue-no-decks/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/grandtashworth/sue-no-decks/releases/tag/v0.1.0
