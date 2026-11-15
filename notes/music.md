# The music (under way since 2026-11-15)

## What it is

Arena's music is Miles' AIL 2 XMIDI driver, `SBP2FM.ADV` (the Sound Blaster Pro 2's: the OPL3, `YMF262`), which
the game loads at start-up (+2FBAF) at 6464:0000 (`ACD.EXE+65E00` on). It is byte-identical to AIL V2.14's release,
whose source John Miles released on 2000-05-26 as "usable by anyone for any purpose, commercial or otherwise,
without restriction" (outside source `AIL2`; cloned in Rrecreate's `reference/AIL2`, git-ignored): `XMIDI.ASM`
(the sequencer, assembled with `/dSBPRO2`) and `YAMAHA.INC` (the OPL3 synthesis: 18 voices, 6 of them 4-operator,
20 virtual slots, a timbre cache of 3584 bytes). `SBPDIG.ADV` (the digitized sound) is byte-identical too.

- **Timing.** AIL's timer runs off the RTC's periodic interrupt (IRQ 8, INT 70h, 256 Hz: 3906 us each; AIL's ISR at
  +1055C, its timers' table in its segment from +0FFD0). Only timer 0 runs: the driver's service (`serve_driver`,
  `ACD.EXE+6682C` = 6464:336C), every 8333 us (120 Hz) by its accumulator (+10060). Nothing in memory counts the
  services, so the hook `music_service` keeps each run from the interrupt (Rrecreate D174).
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

- 2026-11-15: the driver's start-up (`init_driver`: `reset_synth`, `init_synth`, the channels' defaults) is
  ported (`src/music/`): cell's first 489 OPL writes match from power-on. The first difference is write 490, the
  intro's first note setting up its voice (`note_on`, `update_voice`: not ported). The presentation declares only
  `pcm` until the music matches more widely; a trial build with `"opl"` in `SOUND_DEVICES` and
  `rrc compare cell --to 3` shows how far the OPL matches.
- Next: the start-up's set-up after init (+2FCD2: the state table size, the timbre cache: 96h, 99h, 9Ah), the
  intro's song (+2FA0F: register, timbres from SAMPLE.OPL, controllers, start), then the service and notes.
