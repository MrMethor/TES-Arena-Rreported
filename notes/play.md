# Live play and sound

How the port plays in a window and makes its sound, as built (`live.rs`, `sound.rs`); moved here from the handoff on
2026-11-12. The commands are the playbook's (stage 7); this says what is Arena's.

## Playing

```bash
cargo build --release
../Rrecreate/target/release/rrc.exe start cell --tick 0      # once: .rrc/start/cell-0 (the initial data, the command line)
target/release/arena.exe play --start .rrc/start/cell-0
```

- From a dungeon snapshot instead: `rrc start cell --tick N` with N at or after the world's first tick.
- The keys of the world are the game's actions (`src/actions.rs`, Rrecreate D162): `arena play --actions` lists them
  with the host's keys that do them, and `arena play --controls FILE` binds them to others (`forward = W, Up`); each
  still reaches the port as the key the original reads, so play under any controls is the comparisons' program. The
  screens' keys (a list's arrows, Enter, Esc to leave a screen) and the Shift of Shift M are read as keys.
- `live.rs` is the original's input handling as `rrc_platform::Live`: the BIOS timer at 18.2 Hz and `world_loop`'s
  wait (past `clock.pass_start`), `keyboard_interrupt` (+0718A: key states, the character queue with its F0h and
  overflow quirks, `key_f0_prefix` and `key_overflow_marks_last`), and the mouse as the driver reports it. Its test
  `played_live_from_power_on_a_new_game_reaches_the_dungeon` plays a new game with keys and clicks.
- A message box drawn (`Arena::boxed_message`: the creation's, the province's question, the story's four, the first
  roll's, points left, the face's) whose wait isn't answered in the pass (live: no later reads) marks it
  (`Drawn::Wait`, `message_waits`): the pass goes on, the presentation draws its records to the mark and keeps the
  rest, and the live platform gives a `message` tick only for a key or a press (`Arena::message_answered`: the click
  taken as let go, the key queue emptied), which draws the rest; the logic after a box runs before its answer. In a
  comparison the original's reads answer each box in the pass: no mark.
- Played live, a screen's tick is one poll (Rrecreate D143); the retraces a pass waited (`Arena::retraces`, +06BDE:
  the attributes' arrows 20, the lists' rounds 2) hold the next tick back as long, and a held button keeps polling,
  so a click on the arrows is a point and holding repeats as in the original; the host's cursor is kept on the
  driver's pointer and no click between frames is lost (D145).
- A wait in a pass for the buttons' release (no sync point) that reads out, as it does live with the host's button
  still down, takes them as let go and hides them from the program until they are (`Mouse::let_go`): clicking Start
  New Game opens the class's box though the intro that let the button go isn't ported.
- What live play lacks (each an `unported` note in the code): the new game's intro and the cinematic before the
  dungeon (+1ED99); the world's message boxes don't wait (a key found, a lock, the rest's end, the travel refusals);
  Esc as the face's Done is still down as the dungeon's first pass looks (no cinematic between): the game menu opens.

## Play-testing (Rrecreate D124)

The person plays the original and rrc compares the port with the play as it goes:

```bash
../Rrecreate/target/release/rrc.exe play first --from cell --tick 650
```

`play-test.cmd` does it under a name from the time (the desktop's "Arena play-test" shortcut runs it). Each minute
of play becomes a part (`sessions/NAME/1`, ...), recorded and compared in lockstep; the play's census is
`.rrc/play/NAME/census.json`. Recording runs at about the speed of play. Commit the play (`sessions/NAME.session`,
`NAME.toml`, `NAME/`): it is a session to compare against from then on.

## Sound

- The digitized sounds are the port's (`src/sound.rs`, Rrecreate D121): `play_sound` (+23BCA) by the level's INF
  `@SOUND` list (a sound's number to its VOC) or, for 20h, the creatures' list (DS:43D7) at `ambient_sound`; dropped
  while the driver still plays one, which a comparison gives through the hook `sample_status` (ACD.EXE+23C2C) and a
  live platform from its mixer.
- Played by: the walk's steps (+0FCF6, from the view's position), a door clicked open (+28CCF, `door_sounds`), the
  view's door steps (+0CDD7, `door_moving_sounds`; +0CE0F, `door_shut_sounds`), a cell's sound (+0D3DE), the swing
  (+03D02), the attack's hit and miss (+2AA52, +2AADB), a bite's hit (+2AB07), a monster's fall (+021C7), the ambient
  roll (+02846).
- The presentation makes the `pcm` device (`SOUND_DEVICES`). The music is the OPL3 writes of Miles' XMIDI driver
  (SBP2FM.ADV, its instruments from SAMPLE.OPL, run from the timer interrupt), at about half the cell session's
  ticks; it isn't made. The music's code (`+22E35`, in the command keys) clears `creature_near` each pass in a
  dungeon and draws a track on a new level.
