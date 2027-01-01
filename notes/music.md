# The music (under way since 2026-11-15)

## Two versions of each song

`GLOBAL.BSA` has each of the 33 songs twice, `.XMI` and `.XFM`. The program's names are all `.xmi`; its opener (`+011DA`) takes the `.xfm` instead
while DS:1010 isn't 0, which only the music driver's start sets (`+2FD4B`), for a driver whose timbre file is `SAMPLE.AD`: the plain AdLib's, of
nine voices. With `SBP2FM.ADV` (`SAMPLE.OPL`), as in the sessions and the port, it is the `.XMI`, the fuller one: 24130 notes against 20946 in
all, `OVERSNOW` 254 s against 81, `DUNGEON1` and `DUNGEON4` twice as long. Their instruments are General MIDI's numbers (47 timpani, 48 strings, 60
horn). Read from the bytes on 2026-12-31, not run.

## Played by its notes, with recorded instruments (2027-01-01)

The mod `mods/src/music.rs` (Rrecreate D321), on to begin with: the notes the port's driver makes the OPL's writes of (`Synth::notes`,
`core/src/music/yamaha.rs`) are played by the platform with a sound font, `mods/sound/GeneralUser-GS-Arena.sf2`. Tempo, loops, fades and volume are the game's.

- **The font** is GeneralUser GS 2.0.3, the person's choice of seven, cut down to the songs' instruments (32 MB to 12), its licence beside it. Made with
  Rrecreate's `platform/tools/trim-font.py GeneralUser-GS.sf2 OUT --programs 9,11,14,40,41,44,45,46,47,48,49,50,52,56,57,58,60,61,68,70,71,72,73,74,76,89,92,93,116
  --kit 0:KEYS --kit 48:KEYS`, KEYS `35,36,37,38,52,54,58,59,60,62,63,64,65,66,67,68,75,76,80,81,83,84`. All 33 songs are the same bit for bit with it and
  with the whole font. Two drum kits, as the songs choose theirs by a program on channel 10: 0, or 48 (the orchestra's).
- **What the original sends to a General MIDI card** was held against it: ACD.EXE run in Clockwork with `-Mgenmidi.adv -IOM330 -IRQM2 -DMAM1`
  and `--midi FILE`. PERCNTRO's 238 messages from its first note and EVLINTRO's 707 are the port's, in their order and within 0.6 of a service (8.3 ms), up
  to where the play faded them; so are those before the first note.
- **The Sound Blaster plays less than the songs have.** Its driver's synthesizer takes channels 2 to 10 alone (`MIN_TRUE_CHAN` to `MAX_REC_CHAN`, AIL's
  `YAMAHA.INC`), and 30 of the 33 songs have notes on channel 1, for the larger cards: 2352 notes of 24130, and three songs 680 more on
  channel 11. `TOWN` is on channel 1 whole (18 notes), so a Sound Blaster is silent there; `NIGHT` for its first 26 s.
  It is how the songs were written for two kinds of card, not a bug, and the port's chip plays what the original's did. With the instruments these parts
  are heard.
- **How loud:** at the synthesizer's gain of 0.225 the middle song is 1.7 dB louder than by the chip over its first 22 s (EVLINTRO 6 dB quieter, OVERSNOW, which begins
  almost silent there, 24 louder), and the loudest peak is 0.65 of the output (PALACE), which leaves room for a voice.

## What it is

Arena's music is Miles' AIL 2 XMIDI driver, `SBP2FM.ADV` (the Sound Blaster Pro 2's: the OPL3, `YMF262`), which
the game loads at start-up (+2FBAF) at 6464:0000 (`ACD.EXE+65E00` on) after the digital driver (632D:0000), or at
632D:0000 without one (session `nodigital`: no `-S`). The mapping finds its variables through the game's pointer to it
(`music_driver_memory`, DS:8F5E) and the game's state table through `song_state` (Rrecreate D236); the names in
`knowledge/data.tsv` are their places with the digital driver loaded. It is byte-identical to AIL V2.14's release,
whose source John Miles released on 2000-05-26 as "usable by anyone for any purpose, commercial or otherwise,
without restriction" (outside source `AIL2`; cloned in Rrecreate's `reference/AIL2`, git-ignored): `XMIDI.ASM`
(the sequencer, assembled with `/dSBPRO2`) and `YAMAHA.INC` (the OPL3 synthesis: 18 voices, 6 of them 4-operator,
20 virtual slots, a timbre cache of 3584 bytes). `SBPDIG.ADV` (the digitized sound) is byte-identical too.

- **Timing.** AIL's timer runs off the RTC's periodic interrupt (IRQ 8, INT 70h, 256 Hz: 3906 us each; AIL's ISR at
  +1055C, its timers' table in its segment from +0FFD0). Only timer 0 runs: the driver's service (`serve_driver`,
  `ACD.EXE+6682C` = 6464:336C), every 8333 us (120 Hz) by its accumulator (+10060). Nothing in memory counts the
  services, so the hook `music_service` keeps each run from the interrupt (Rrecreate D174): at AIL's call of a due
  timer (+105E6), the same wherever the driver loaded.
- **The game's calls.** Through AIL's API stubs (+10C13 on: AX the function number, AIL.INC's) into the dispatcher
  +10544 (hook `music_call`, AX): 65h detect, 96h state table size, 99h/9Ah the timbre cache, 97h register a
  sequence, 9Bh/9Ch request and install timbres (from `SAMPLE.OPL`), B7h set a controller, AAh start, AEh status,
  ABh stop, 98h release, B1h relative volume; 7Bh-86h the digitized sound's. `tick.inputs.runs()` gives the
  services and the calls of a pass in the order they came.
- **The game's side.** +2FA0F starts a song (an XMI from GLOBAL.BSA, its timbres from the open SAMPLE.OPL, then
  the controllers and start), +2FE28 lets it go, +2FA05 asks its status, +22E35 chooses the track each pass in a
  dungeon (`Music`), +25BDD/+25C1F set the volume (the game menu).
- **cell:** 49568 services and 770 calls; 69923 OPL writes over 433 of its 750 ticks; tick 1's 3764 are the
  driver's start-up (`105h`=1, every register of both banks reset: `reset_synth`) and the intro's song.

## How the port makes it

The driver is a device the simulation talks to: the game's logic uses its answers (how many timbres a song needs,
whether a song still plays). The port's `music` module is the driver: `xmidi` (the sequencer: sequences, the
service, events, note queue, branches and loops, tempo and volume) and `yamaha` (the timbre cache, voices, priority,
the OPL3's registers), each a port of its source checked against the run. It runs in the simulation, each call where
the game makes it and each service where the hooks put it; what it writes to the OPL (register, value) is the
scene's, which the presentation gives the comparison (`opl`) or the platform's OPL3. A modern mode can put another
synthesizer behind `xmidi`'s MIDI messages.

## Order of work

1. The driver's start-up (tick 1's reset), compared from power-on in cell.
2. A song: register, timbres, controllers, start; the service's events, notes and voices.
3. Every song and call in the sessions; then from transplants (the driver's state mapped from its memory).
4. Play: the service at 120 Hz by the platform's clock.

## Where it stands

- 2026-11-15: the driver is ported whole for SBP2FM (`core/src/music/`: `xmidi.rs` the sequencer, `yamaha.rs` the
  synthesizer: cache, slots, voices, priority, registers), and the game's side: the set-up after init (96h, 99h,
  9Ah: the cache of 3584), `Driver::start_song` (+2FA0F: the XMI from the folder or GLOBAL.BSA, sequence 0, its
  timbres from SAMPLE.OPL by +16283's search, part volume 127 on channels 1-16, start, the menu's volume),
  `Driver::stop_song` (+2FE28: fade to 0 over 800 ms, stop, release), `Arena::play_song` (+239F6: by the name's
  offset, `song_playing`, `song_hold`), the intro's (`percntro.xmi`, DS:4D7A), the new game's (DS:4D87), the
  creation's (`sheet.xmi`, DS:3ECF), the cinematic's (DS:809A, +1ED9D: the song before it again after), the
  dungeon's (DS:427E with its track's digit). The services run where the hooks' runs put them among the game's
  calls (`Driver::begin`, `call`, `finish`: each call takes the services before the run's next call of its AX).
- **cell from power-on: every OPL write matches at all 750 ticks** (a trial build with only `"opl"` in
  `SOUND_DEVICES`; with `"pcm"` too the comparison stops first at the cinematic's digitized sound, tick 95, as
  before). The sound-only slips of the source are reproduced and say `changes nothing` (`ALL_NOTES_OFF` and
  `release_sustain` turning notes off by `S_note`; `update_priority`'s `alt_voice[si]`).
- 2026-11-16: **the driver's state mapped** (331 fields with the rest of the port's): YAMAHA.INC's and XMIDI.ASM's
  variables at their places in SBP2FM.ADV, loaded at 6464:0000 (MEM+64640 on: `knowledge/data.tsv` names them by
  the source's names, the offsets worked out from its declarations and checked against memory); the game's state
  table at 6945:0000 (`seq_*`); the timbre cache through `timbre_cache`; the song's file carried through `song_file`
  (Rrecreate D177, 24576 bytes: the largest XMI is SHEET.XMI's 24196); the driver's pointers into it (TIMB, RBRN,
  EVNT, EVNT_ptr) read as how far into the file they point, the handles' as set or not (D178); the FOR loops' only
  given at a transplant, not compared (D179: the ones left from the last song point into its freed file). Both
  allocated at start-up, so the same in every session. The port's driver state mirrors the source's arrays;
  `register_seq` writes only what the source does; the service walks the handles from -4; the slots' voices start
  at the file's zeros. `"opl"` is in `SOUND_DEVICES`: every session compares the music.
- A load (+2625D) lets the song go and +263AC sets `song_playing` FFFFh, so the world's next pass starts the level's
  song again; the load rebuilds the port's state through serde, and the driver's runs left in the pass are kept
  over it (they aren't state).
- Not yet: the other callers of +2FE28 and +2FA0F (+00CAD, +220CD, +2FE90); the music in live play is served by the
  host's clock in the waits (D176) and timed by the sound output's buffer. (The towns' and the outdoors' songs,
  +22E3D and +22EB0, were ported with the towns; a building's song after a cinematic, +264EF, on 2026-12-22.)
- 2026-12-28: `+2FE28` (`stop_song`) brings the song's volume to 0 over 800 ms and waits 70 refreshes, whether the song still plays or
  has ended, so what calls it stands for a second. Fixed by `song_change_holds_world`, `fade_to` keeps the next name and the
  step gives it to `song_begins` once `faded`.
- 2026-12-22: the game menu's music volume (`musicvolume`). Its buttons (+25BBC, +25BFE) step `music_volume` and
  tell the driver (+25BDD, +25C1F: `+10DB8`, B1h, the volume at once for DS:EB00's song, `Driver::volume_set`). The
  menu goes back to `wait_for_click` after a button that leaves it (+254C3), and the poll returns while the mouse
  button is held: a held button steps once each round, with no tick between (`click` ticks only on a change), 74
  steps in a click of the session's (100 to 26). The port goes round as the original did (`arrives`). Each poll
  copies the buffer before that round's step is drawn, so the screen shows the value one step behind; the port
  keeps the settings as the last poll showed them (`menu_settings`); not a bug: the next poll shows the last step.
- 2026-11-16: the cinematic's narration (`core/src/narration.rs`: +2F75A, +2F82C, +2F98F and the FLC callback's speech,
  +23159 on): `SPEECH\KKKK_PPx.VOC`, a pair of chunks to each page of three lines, four EMS pages in turn; the port
  starts a chunk where the run's dispatcher calls (`music_call`) show the original started one (7Bh: the driver's
  "still playing" answer is the sound card's timing). **cell matches from power-on to its end in every field, frame,
  digitized sound and OPL write: all 58 sessions match.** The FLC's pictures and the text over them are still not
  drawn (frames inside a pass aren't compared, and the live platform can't show them).
- 2026-11-16: the cinematic's pictures (`core/src/cinematic.rs`, `core/src/flc_player.rs`): +23040's FLC loop and its
  callback as a state, one frame at a time; the text through the game's text engine (one paragraph, `%pcf`, broken
  at 60); VISION.FLC as Arena's own player decodes it, its slips kept. In a comparison the pass plays it whole as the
  run went (each frame a 7Ch poll, a 7Bh after it where the chunk had ended) and the presentation gives its pictures
  between ticks (Rrecreate D180): **cell's 298 are among the original's 914, in order**. Played live, it is a wait
  of its own (`cinematic`), a frame each 3 of the timer's ticks (its speed, 171 ms, over 55), the narration's chunk
  "still playing" the platform's digitized sound; a key or a button down ends it, as in the original.
- 2026-12-08: a cinematic's frames in a comparison follow the driver's own answers: the callback's status of the
  chunk (`+230D1`, compared with 2 at `+230D9`: hook `narration_status`), one a frame with the digital driver and no
  button down. Before, a frame's end was guessed from the dispatcher's calls (a 7Bh after its 7Ch): a frame whose
  chunk ended and started none (the callback's end, an even count's page left under three lines) left no 7Bh, and the
  guesses for it went one frame early or late (vision2's and the quest's visions' last chunk, the ending's).
- 2026-11-16: the new game's story (`core/src/story.rs`, +01323): `scroll.flc` once, then `intro01.img` to `intro09.img`
  held 350 retraces each, cut short by a button or a key, Esc ending it; in a comparison it follows the original's
  reads one by one (the person's Esc in cell at the 561st poll of the key queue, `intro02.img`'s wait). Its 52
  pictures are among the original's, the FLC's last frame shown for less than a refresh (Rrecreate D181). Played
  live, a wait of its own (`story`): the button let go, the FLC's frames, each picture about 5 s.
- 2026-11-16: the start-up's intro (`core/src/story.rs`, +01246) as a show of the same acts as the story: `intro.flc`,
  the palette black, `title.img` held 280 retraces, black, `quote.img` 420, Esc, `scroll.flc`, Esc, `scroll01.img`
  to `scroll03.img`; then the main menu. What a show's steps showed, as the original: the black (+16EF6) fades
  over the screen and then copies the cleared buffer; an FLC decodes into the buffer, its first frame not waited
  for (the timer's count set to 0 at its open runs through the decoding of it and the next: with a delay of one
  tick, less than a refresh); a picture is held the retraces its wait ran, as the run went (in cell keys were
  queued, so each page's dissolve began as the one before ended). From power-on its pictures fall in the start-up's
  pass (Rrecreate D182): **cell's and mainload's 137 are among the original's 456, in order** (5 shown for less than
  a refresh). Played live, the show is a wait of its own (`show`) until the main menu.
- 2026-12-03: the digitized sound's mixer (Rrecreate D250, D251). `play_sound` gives the driver a volume
  (`+23C88`: 7Fh at the player's cell, else 7Fh less 8 times the cells' distance, from DS:126E to `player_cell`; times
  the menu's `sound_volume` / 100), which it sets in the SB Pro mixer (`+625B0`: register 04h from a pan's table and
  the volume, both nibbles alike for a centred sound); each DMA block it starts sets the output (0Eh 0, `+62946`). The
  driver splits a sample at each 64 KB page of physical memory (`+628D0`: the block to the page's end, `+623C9`, or
  to the sample's): the creatures' sounds at 8000 Hz and the narration's VOCs are two blocks from the buffer
  (DS:EB89), the second's 0Eh at the card's interrupt, a write of what the register holds, which the comparison leaves
  out (D251) and the port doesn't make. The ambient sound (20h, `+0284E`) plays at the last active enemy's cell
  (DS:6206, `+018C2`), not the player's: its volume falls with the distance. The start-up: the digital driver's
  detection and set-up each probe the mixer (0Ah 0, 6 read back, 0: `+62EE1` on) and set 0Eh for their check, its
  set-up's volume 04h DDh (`+625B0`), then the music driver's probe (`+64910`); without the digital driver, that
  probe alone (`nodigital`).
- 2026-12-27: a voice cut off (Rrecreate D307). `+23BAC` asks the digital driver for its sample (`+23BB8`: hook
  `voice_status`) and stops it if it still plays (status 2). A cinematic's end calls it (vision's tick 22: skipped by Esc,
  the voice cut), and a load of a saved game. The port does it in `sound::voice_stopped`; live, its platform falls silent
  there.
