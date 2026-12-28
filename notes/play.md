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
- The keys of the world are the game's actions (`core/src/actions.rs`, Rrecreate D162), the lines of the settings' KEYBINDS page
  (D312, D314): two keys each, the presets Classic and Modern (`app/src/keys.rs`, with the six that begin with no key), kept in `arena.toml` under `[keys]`; `arena play
  --actions` lists them, `arena play --start DIR --settings FILE` plays with such a file. Each still reaches the port as the keys the
  original reads, so play under any controls is the comparisons' program. They hold in the world's pass only (`Live::commands`: the
  sync point `play`): on a screen, over a message and where text is written a key is its own (a list's arrows, Enter, Esc).
- `live.rs` is the original's input handling as `rrc_platform::Live`: the BIOS timer at 18.2 Hz and `world_loop`'s
  wait (past `clock.pass_start`), `keyboard_interrupt` (+0718A: key states, the character queue with its F0h and
  overflow quirks, `key_f0_prefix` and `key_overflow_marks_last`), and the mouse as the driver reports it. Its test
  `played_live_from_power_on_a_new_game_reaches_the_dungeon` plays a new game with keys and clicks.
- A message box, a question or a film inside a pass is waited live by the code that is compared (Rrecreate D273): where the
  pass's reads run out, the platform shows what it drew, keeps it and runs it again from its start once the devices are
  polled. The older substitute (`Arena::message_waits`, the sync point `message`, `Arena::message_answered`: the pass gone on
  and the rest drawn after a key) is left for a run without that; none of the 433 sessions played alone comes to it
  (2026-12-26).
- Played live, a screen's tick is one poll (Rrecreate D143); the retraces a pass waited (`Arena::retraces`, +06BDE:
  the attributes' arrows 20, the lists' rounds 2) hold the next tick back as long, and a held button keeps polling,
  so a click on the arrows is a point and holding repeats as in the original; the host's cursor is kept on the
  driver's pointer and no click between frames is lost (D145).
- A held key repeats in the port's window as a PC's keyboard has it (Rrecreate D297): after 500 ms, 10.9 times a second.
  The original's handler (`+071BC`) queues each of those presses (session `heldkey`: a letter and Backspace held in a
  note on the automap, M and Enter). The arrows, Shift, Ctrl and Alt queue no character (0 in the key table, +46344), so
  a walk never fills the key ring. Clockwork's window sends a key once.
- What the code and older notes call "the joystick" is a **Spaceball**, SpaceWare's six-axis controller, and nothing else: at
  start-up `+2F26E` looks through the interrupt vectors for a driver that has `SpaceWare (R)` (DS:0170) three bytes past its
  entry (`+11968`, `+11991`, `+119A7`), and DS:8BEC is 1 only then. The program reads no joystick: it has no access to port
  201h and no INT 15h/84h. The driver's calls are `+11B29` (function 3, the buttons) and `+11A82` (0Bh, the six axes), scaled
  by the tables from DS:8C0C on (walk, strafe, turn, pointer, lists, map). Not ported (`unported`), as no play without that
  driver comes there.

## Play-testing (Rrecreate D124)

The person plays the original and rrc compares the port with the play as it goes:

```bash
../Rrecreate/target/release/rrc.exe play first --from cell --tick 650
```

`play-test.cmd` does it under a name from the time (the desktop's "Arena play-test" shortcut runs it). Each minute
of play becomes a part (`sessions/NAME/1`, ...), recorded and compared in lockstep; the play's census is
`.rrc/play/NAME/census.json`. Recording runs at about the speed of play. Commit the play (`sessions/NAME.session`,
`NAME.toml`, `NAME/`): it is a session to compare against from then on.

## The agent's own play

The agent plays the original itself, as a person would, in a `clockwork serve` it steps a few seconds at a time
(`tools/agentplay/play.py`: look, act, run on; snapshots to try a move again). The input lines that worked are logged
with their times from power-on, so a stretch of the play is a session: from power-on (`kaelcreate`), or cut from a
session's last tick with the lines after it (`kaelkey`, `kaelgate`, `kaeltemple`). The first play (2026-12-23, a
Redguard Battlemage from power-on through the start dungeon to a temple in Thorstad Place) found a difference of
the port's in its first minutes (a caster's first spells missing from the record's copy) and one in the automap
opened by its button (the bar's pointer drawn again after it). Its four sessions are proved the play's own run:
`play.py prove kaeltemple` found the trace's last cycle and state hash the live machine's. On a new VM the play is
taken up by `play.py resume kaeltemple` (power-on on the root's recorded folder, the chain's 1318 lines, run to the
session's end: 3 min 50 s), and `prove` then finds it the session's run (2026-12-25). What it took:

- Read the state, not the pictures: the position and angle, the health (`player_record` + 59h), the creatures
  (`actors`: state C5 with frame 2 held is a corpse; a rat close in front is hidden under the fists), the map
  (`levelmap.py`: a cell blocks as `collision.rs`'s `cell_shape` says, so `9xxx` without 100h is a hedge and `8xxx`
  a flat by its record; the floor at `floor_limit` or more is water), the doors by `special_walls` ([0] stores,
  [1] taverns, [2] the guild, [3] temples, [11] the palace). A route is a breadth-first search over those cells.
- Turning: a key turns 17 or 18 a pass; an exact angle takes the left button 6 game pixels into a side zone (1 a
  pass, 10 pixels 2), released there and moved to the middle a pass later: a release in the middle zone is a click
  in the view (a citizen was talked to so).
- Walking along an axis at an exact angle, forward held down (`{keydown up}`) and ended in short taps: at full speed
  a walk stops about 45 past where the key is let go, and a gap one cell wide (a hedge's, an open gate) needs the
  cell's middle: 29 off it, the corner of the next wall stops the walk at the gap's edge.
- Water: over a water cell the player falls in once `fall_held` runs out; out of it only facing within 16 of an axis
  toward the dry cell, forward held unbroken (a let go drops back in) until the height is 60 and on into the dry cell.
- Doors: a service's door is clicked, faced square from its cell's middle, the cursor resting there first (walking
  into it opens nothing).
- Boxes: `message_wait` empties the key queue as it starts, so an answer comes 2 s after the box shows; a citizen's
  rumor goes back to the menu (Exit). The input a step gives is sent apart from its run, at least 1 ms ahead: a line
  at the machine's time is refused, and a refused line must not leave the run going on without it.

## Sound

- The digitized sounds are the port's (`core/src/sound.rs`, Rrecreate D121): `play_sound` (+23BCA) by the level's INF
  `@SOUND` list (a sound's number to its VOC) or, for 20h, the creatures' list (DS:43D7) at `ambient_sound`; dropped
  while the driver still plays one, which a comparison gives through the hook `sample_status` (ACD.EXE+23C2C) and a
  live platform from its mixer.
- Played by: the walk's steps (+0FCF6, from the view's position), a door clicked open (+28CCF, `door_sounds`), the
  view's door steps (+0CDD7, `door_moving_sounds`; +0CE0F, `door_shut_sounds`), a cell's sound (+0D3DE), the swing
  (+03D02), the attack's hit and miss (+2AA52, +2AADB), a bite's hit (+2AB07), a monster's fall (+021C7), the ambient
  roll (+02846).
- The presentation makes the `pcm` device (`SOUND_DEVICES`). The music is the OPL3 writes of Miles' XMIDI driver
  (SBP2FM.ADV, its instruments from SAMPLE.OPL, run from the timer interrupt), ported from its released source
  (Rrecreate D174 to D179). The music's code (`+22E35`, in the command keys) clears `creature_near` each pass in a
  dungeon and draws a track on a new level.
