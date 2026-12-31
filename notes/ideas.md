# Ideas: what the port could have beside the original's game

A list to choose from, written 2026-12-31 with the person. Nothing here is decided or begun, unless it says so. What is chosen goes into the plan
(Rrecreate's `docs/plans/modern-mode.md`) and out of here. Sizes are rough: small, medium, large.

## In the plan already

- **Smooth movement of the rest** (begun): creatures, townspeople, missiles, spells and doors, as the player's own movement is.
- **A new renderer** (large): any resolution, widescreen, a wider field of view. Waits for the person's word.
- **Mouse look** (medium). Waits for the person's word.

## Music

What there is (2026-12-31, from the game's files and its code; `notes/music.md`): the songs are notes, 33 of them, written with General MIDI's
instruments. The port plays them on the Sound Blaster Pro 2's chip (OPL3), the full version. The game itself came with drivers for General MIDI, the
Roland MT-32, the AWE32, the Gravis Ultrasound and others, and the `ARENA.BAT` in the copy at hand starts it with General MIDI.

- **A sound font** (medium; the one to begin with): a synthesizer in the program plays the notes with recorded instruments, from an `.sf2` file the
  player picks. The same on Windows, Linux and a phone. The notes go on coming from the game's own sequencer, so the tempo, the loops, the
  fades and the volume stay as they are; only what sounds them changes. A mod, off to begin with, the OPL3 a switch away. `rustysynth` (MIT) is a
  synthesizer to build on.   - **Fonts that may come with the port** (looked for on 2026-12-31, each one's licence read; the size is what the songs' 30 instruments and 22 drums take,
    16-bit): GeneralUser GS 2.0.3 (its own licence: "feel free to use it in your software projects, and to modify"; its author can't
    vouch for each sample's origin; 14 MB); FluidR3 GM (MIT, 49 MB); MuseScore General Lite (MIT, parts CC0 or public domain, made from FluidR3; 23 MB
    compressed, SF3); TimGM6mb (GPL 2, so a file of its own beside the program with its licence; 3 MB); St. GIGA's FM set (CC BY, 6 MB); 3HS88PWN4 (MIT in the
    file, WTFPL on its page; 5 MB, 17 of the 22 drums missing); PocketSongsGM (CC0, 0.2 MB, 9 drums missing).
  - **Left out:** the SC-55, MT-32, Windows, phone and game sets (copied from the devices, whatever the page says), Arachno (personal use),
    Musyng Kite (not commercial), SGM (samples in doubt), Neo Orchestra (sampled from plugins), OPL-3 FM (CC BY-SA, the sound there is already);
    not whole yet: FreePats (GPL 3, 45 instruments), New Starlight Dream Lite (CC0, 43).
  - **An orchestra made for Arena** (medium): VSCO 2 Community Edition (CC0) has recorded strings, brass, woodwinds, harp and timpani, what the songs mostly
    ask for; the rest from the fonts above. Not looked into beyond its licence.
- **The system's MIDI device** (small after the first): for someone with a real synthesizer or a program that plays as one. `midir` (MIT).
  PC only. The volume and the timing are then the device's.
- **The Roland MT-32** (large): an emulator of it (Munt) and the player's own copy of its ROMs. To find out: what the game sends it, its driver
  and its two banks (`MT1.BNK`, `MT2.BNK`) not looked at yet.
- **Recorded songs** (medium): a file for a song (`SUNNYDAY.OGG`) played in its place, for remakes. Goes with the file mods below. To solve: where a song
  goes round.

## Where it runs

- **A Linux package** (small): the port runs there already; it is only packaged for Windows and Android. With a gamepad, the Steam Deck.
- **macOS** (medium): never tried, and there is no Mac to try it on.
- **A web browser** (large): the sound, the saved games and the player's own game files each need another way there.

## Controls

- **A gamepad** (medium): PC, Steam Deck and phones at once.
- **Touch** (medium): a second finger as the right button, which swings the weapon (small, by itself); buttons on the screen for what is done often.

## Comfort

- **Quick save, quick load, autosave** (small to medium).
- **More saved games, with a picture and a date** (medium): the original has ten, with a name.
- **A key for a screenshot** (small).

## Looks

- **Brightness** and **a CRT filter** (small).
- **The seams between a wall's storeys closed** (small): in towns the original leaves a line of sky between them in some views. It changes nothing the
  game does.

## Content

- **File mods** (medium): a `mods` folder, a folder in it to each mod with its own pictures, sounds, songs, texts or maps in the game's formats,
  switched in the settings, the game's folder left as it is. The port looks in the game's folder before `GLOBAL.BSA`, as the original does,
  so a file put there should be taken already (not tried).
- **Code mods by others** (large, and later): built from source, they need the toolkit's shared crates public; loaded by the program, they need a
  scripting or sandboxed module system and an interface that holds still. Best after the port's own mods have shown what a mod needs.
- **Translations** (large): the texts are in many files and in the program, and the fonts lack letters.

## Recorded play

- **A playthrough as a small file** (medium): the port goes the same way each time from the same input, so a play can be kept and played back:
  for speedruns, and to send what went wrong with the moment it did.

## The order proposed

1. The smooth movement finished.
2. Quick save and autosave; the sound font.
3. The gamepad, then the Linux package.
4. The new renderer.
