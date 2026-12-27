# Sounds

Every pack of sounds the desk plays, sorted. The sounds stay on this computer: git only keeps this page.

```
sounds/
  inbox/                 drop new packs here: a folder, .zip, .rar or .7z
  free/<pack>/           the licence is known, and is written in the pack
  private/<pack>/        nobody knows whose it is: don't publish songs made with it
    PACK.json            name, licence, who made it, where it came from, when it was added
    LICENCE/             the licence itself
    kick/ snare/ clap/ hat/ open-hat/ crash/ ride/ tom/ percussion/ hits/
    loops/ chords/ bass/ pads/ synth/ strings/ wind/ voices/ effects/
    instruments/         .sf2 files: whole sets of recorded instruments
    midi/                tunes as notes
    other/               it couldn't tell. Move them where they belong, then run catalogue
  CATALOGUE.md           what there is, by pack and by kind
  logs/                  what was copied from where, each time
  CATALOGUE.csv          every single file: length, speed, licence
```

## Add a pack

```sh
tools/sounds.py inbox                # says what it would do
tools/sounds.py inbox --execute      # does it
tools/sounds.py add ~/Downloads/kit.zip --licence CC0 --credit "Who made it" --from "https://…" --execute
```

Originals are copied, never changed. A sound that is here already isn't copied twice. Without a licence a pack goes in `private`.

## Let the desk use them

The desk reads `~/.local/share/sue-no-decks/sounds`. Point that at this folder:

```sh
ln -s "$PWD/sounds" ~/.local/share/sue-no-decks/sounds
```

## Free packs to start with

On Debian: `sudo apt install hydrogen-drumkits hydrogen-drumkits-effects fluid-soundfont-gm`. Each says its licence in `/usr/share/doc/<package>/copyright`. The kits are in `/usr/share/hydrogen/data/drumkits`, the instruments in `/usr/share/sounds/sf2`.
