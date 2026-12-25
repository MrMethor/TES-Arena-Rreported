# Power-on: the start-up, the main menu and the character's creation

What the stretch from power-on to the start dungeon's first pass does, as read and as ported (`startup.rs`,
`main_menu.rs`, `creation.rs`, `regions.rs`, `attributes.rs`, `template.rs`, `new_game.rs`, `inf.rs`; session `cell`
from power-on, and `mainload`). Found 2026-11-05 to 2026-11-08; moved here from the handoff on 2026-11-12.

## The cell session's ticks before the world

1 the main menu; 2-3 how the class is chosen; 4-9 the classes' list; 10-22 the name's keys, 23-24 Enter's release;
25-27 the gender; 28-31 the provinces' map (`region_wait`); 32-34 the race's confirmation; 35-37 the attributes'
screen (`button_wait`); 38-40 kept? (Yes, with points left); 41-88 the screen again (the arrows); 89-91 kept?; 92-94
the face (`button_wait`); 95 on, the world (`play`). A sync point added to a loop renumbers these: `rrc session` and
`knowledge/ticks.toml` are the truth.

## The start-up

- `start` is the base of every transplant's unmapped fields (the runtime overlays the mapped ones on it): keep it the
  game's default; what is power-on's alone goes in `power_on` (putting `Stage::MainMenu` in `start` made every
  transplanted session run as the main menu).
- The initial data is the image's (`INITIAL_DATA`, Rrecreate D135); `power_on` (D134) does the start-up's code: the
  seed from `bios_clock`; the command line (`command_line`, DOS's command tail at MEM+01100, read at +00126: the C
  start-up's split, +15391's `STA=` search over the PSP's 64K for the game's number, +11FAA's sound options); the
  game's files (+261FA, +261E9); the location 23h's map name (`location.rs`, `cityw3.mif`; the rest of the record
  isn't ported); the main menu's screen of buttons entered. The carried memory from power-on is the image's (D137).
- The main menu's picture is `menu.img`, LZHUF-packed, with its palette (`interface::img_pixels` decodes stored, LZSS
  and LZHUF IMGs); no pointer at the first poll's top (the sync point is before the poll draws it).
- The start-up's sound is the digital driver's two checks: SBPDIG.ADV detects and sets up the card each by playing 4
  bytes at 11111 Hz (`sound::driver_check`); their bytes are the interrupt table's first entry, which the port plays
  as silence.
- Not ported: the intro (+01246) past its mouse read, the new game's intro (+01323: its music, scroll.flc, the story's
  scrolls), the drivers' loading, the free-disk check (+16E14), the creation's music. The code's `unported` notes
  are the list.

## The pieces made general

- `buttons.rs`: screens of buttons (`button_flags` DS:B7C4, `button_index` DS:B7C6).
- `choice.rs`: choice boxes, every box as wide as the widest text, flags & 8, made of the current tile set's tiles
  (parch.cif's 20 x 20 in the creation, marble's 3 x 3 in the rest).
- `listbox.rs`: +17074's list boxes, their loop +31C30: arrows, the bar's thumb, the list, the keys
  (`class_list_rows`, `class_list_thumb`).
- `editor::Running`/`edit_poll`: the text editor's three waits, for any caller (rest.rs and saving.rs still have
  their own copies).
- The pass records what the original's code drew, in order (`drawn.rs`: pictures by `+056CC`'s flags, choice and
  text boxes kept and taken off, list boxes, the editor, the sheet's page and figure, the interface's redraw), and
  the presentation draws them (`Screen::drawn`). The sheet's page (`sheet_page.rs`) is the in-game sheet's too.

## The creation (`creation.rs`)

- +13DD8's start: the record and blocks cleared, keys C5h; its fourth clear goes on from DI, not the SI it sets.
- How the class is chosen (+13EF9), the classes' list (+13FB8: the class DS:2AEE's of the row), the class's first
  weapon (+1401C: `+201F2`/`+20971`, the weapons' tables by the class's group; Ghidra calls it +101F2, wrongly), the
  name (+14051: the editor on the record from +9, whose first two bytes are the type's `damage_low`,
  `damage_high`), the gender (+140D1: the record's +7, carried).
- The class from the ten questions (Generate, +13F4A; session `questions`, 2026-12-11): `boxed_message` 3276:3547,
  then `ask_questions` (+222C0): DS:12A8 the random seed; `questions_open` (+22445: font DS:102E, burst5.voc
  loaded, DS:40C7 and the counts DS:40C8 to 40CA 0, question.txt in context 4, scroll01/02.dfa); ten
  `ask_question` (+223AA): `pick_question` (`random_word` % 40 + 1, again while among DS:40CB's asked),
  `find_question` (the line starting with its number, `atoi` +052BA), `question_screen` (+224CA: `region_screen`
  DS:4172 with B7E4 1, so no fades; startgam.mnu, five regions: the scroll's two (+228D1, +22900: `question_scrolls`,
  session `questionscroll`; 38 of the 40 questions have more than the 8 lines shown), and A, B, C: `question_answered`
  +2292F, DS:129E the region less 2). Its set-up `question_setup` (+2251A):
  the page (context 3) cleared; `question_kinds` (+22889: three '(' marks, the kind by the second character after
  each: 'v' the warrior's, 'l' the mage's, else the rogue's, the marks blanked, the text ended at the third's +5 by
  a NUL put back after, DS:40C3); the text copied between line feeds and split (DS:1294 the lines), at most 8 drawn
  (`question_text`, DS:102E's font in EEh at x 14h, 8 apart); `question_scroll` (+22671: scroll01.dfa's frame 0
  at its header's place, the page's 3C00h bytes into the buffer at row 88h, 0 left out); a dissolve of the
  rectangle (0, 77h, 320, 50h) by `+16937` (its pixel `seed % (w*h)`, row and column of it, FA00h of them). The
  answer: its kind counted, burst5.voc played, `pointer_drawn` | 440h, the kind's CEL (warrior.cel, rogue.cel,
  mage.cel: `flc_open` places it by its prefix chunk's centre, less half its size) played once over the buffer
  without its palette, its last frame not waited for (+06678), then `answer_colour` (+22409: the kind's colour
  DS:40E4 (C0h, A0h, 80h) set to blue DS:40DA[count - 1]) before the next refresh, and 20 retraces. Then
  `class_of_answers` (+2231B: the counts' triple among classes.dat's 30h from offset 12h, the class its index / 4;
  else among the next 12h, index / 3 + 0Ch; every triple summing to 10 is there), `questions_close` (+2242E: font
  DS:102C, the sample stopped), and the yes/no box of 3276:3651 with the class's name: Yes takes it (+13F9B, as the
  list's does), No the classes' list. The variables (DS:1294 to 129E, DS:40C3 to 40D4) aren't mapped: the port's
  own (`creation::Asking`), and the attributes' screen sets what it reads of DS:1294 to 129E.
- The name edited again on the attributes' screen (its button 10, +12E68; session `rename`, 2026-12-11): the
  pointer off, (0Bh, 7) 96h by 9 filled in FBh (DS:9288 put back), the text editor (+09EE5) on the record's name
  (DS:01AD) at (0Bh, 7), A0h by 0Ch, from its start (CX 0), in the page's font and colour (DS:102C's, FEh); 14h
  characters at most where the creation's editor takes 12h (the original's two limits, the record's name having
  room for 20h: a longer name changes nothing seen to go wrong, so no bug registered). Ended: the pointer off, the
  page put back (+12DDD), its texts (+12721), the bonus points (+12C26), the arrows (+12C94), the buffer copied;
  then the screen's next round.
- The provinces' map scrolled in (+14102, +17498; 2026-11-28): DS:902E's page (the map's EMS page DS:1030) cleared,
  `tamriel.mnu` and `noexit.img` drawn into it, the palette set (+056C8 with 84h); then 214 steps from y -15 with no
  wait: `top.dfa`'s frame (the step & 15) drawn at y into the buffer, the page's next row under it from y 1, the
  buffer's rows from y - 1 copied to the screen through the rows' table (DS:A6A0; above the screen its words before:
  zeros, at y 0 the page frame's E000h), as many rows as the scroll shows above the screen, DS:1030's 1Fh (11h meant:
  rows the buffer and the screen hold alike) down to B7h, and past it a count past the screen; then the page whole
  into the buffer and copied (`creation::map_scrolled`). Each step a picture for less than a refresh: cell's from
  power-on, 78 of the 214 are among the original's (the display showed those), 136 weren't shown.
- The race (`regions.rs`: `region_screen` +3159C, regions of any shape, each a mask from the screen's file after its
  picture; the provinces' handler +14236 sets the race), the home's roll (+14F3F: the record's +8, race x 32 and a
  roll below 32), the yes/no box until Yes, then +15428 with the home (the current location's province, kind and id,
  kept by `set_location`).
- The story (`attributes.rs`: +14242's message boxes, +1431E: `minute_timers`' word the race's template, 581h and the
  race; `template.rs` reads TEMPLATE.DAT, whose keys are decimal, and `+1BF3E` rolls `range(0, the &s)` once; the code
  engine +2DA2A keeps the seed and puts it back).
- The attributes (+143A9, +14407): the gold, four dice of 0-5 and 1 an attribute (`+161D2`, `+161ED`), made 0-255 and
  the race's base added (3276:3A63), shown 0-100, the record's numbers (+12D48, `record_derive`), the health (the
  class's die and `health_bonus`, 25 more), the bonus points; their screen of buttons (the arrows' button moves:
  `+12E05` writes its y into the table, so `buttons.rs` takes it from the state; DS:1296 is both the attribute picked
  and `+12D48`'s spell points' switch), kept? (+14610), +14668's end.
- The face (+14505: a message box, a screen of two buttons, the portrait for the next of ten, Done +14600; the
  record's +6Bh and DS:0FD4, carried), the caster's spells (+144EE), +13DD8's end (`player_state` & ~10h, the flags
  | 4000h, experience 700, `input_flags` | 200h).
- A wait's arrival (`Arena::arrives`, all six loops, Rrecreate D139's `Gates::arrives`): the runtime gives each tick
  the next tick's sync point (`Tick::next`); a wait that isn't it is not the tick (the original's gate passed over the
  hit); at it, the gate or the original having gone round no more (`Tick::spun`): a button let go after the pass's
  last read counts in Clockwork's gate only. Only the wait's own sources' later rounds keep it going round
  (`more_rounds_of`: the cinematic's clock, read in later rounds, kept the keep box going round for ever). The
  creation's loop has a bound (`STEP_ROUNDS`): waits left as soon as entered consume no input, and a port that no
  longer follows the original went round them for ever.

## The new game's start (`new_game.rs`, the pass from tick 94 to 95)

- The cinematic's state (+1ED99: `minute_timers`' word 578h, template #1400's roll; its FLC is the presentation's, its
  waits have no sync point). Its sound isn't made: a comparison from power-on stops there.
- The first game (+2204C: the creatures' 8 records of 40 items, the clock +013FC, `weapon_kind_follow`, the 36 places'
  `weather` +148F3; `flat_base` the start-up's flats' count, +22014), +261E9, then the game (+00C66: `level_file_name`
  start.mif, `location_kind` 2, `level_number` 0; +00997's defaults; +00AA9: the release, `world_setup`, the held
  items, the actors' flags +01776; world_loop's entry +0A26F: `timer_count` 0 written, `wall_height` 100, the view's
  height 60; +0A4ED: `floor_limit`, `liquid_seen`, `load_level` +0E880 reading the MIF's MHDR and its LEVL's chunks
  (LOCK, TRIG, MAP1, FLOR: LZHUF rows of the header's width, FLOR's words the page frame's offsets E000h on, the rest
  of the 128 x 128 E000h), DS:CD2A's task +04632 (`world_flags` 1, the minute's start); the INF; `level_entered`
  (DS:CD42's); the first pass from the loop's top (`from_top`: the frame is counted at the sync point, +0A446, so a
  level's first pass doesn't).
- The INF (`inf.rs`, +0EC03, for the logic): the platforms' heights (DS:CC04's), the flats' records (`@FLATS`'
  options), `*ITEM n` the next flat's kind (`level_flat_kinds`, `gone_state` its third, `level_creature_flats` from
  32), the walls' keywords (the next texture's number, numbered through `@FLOORS` and `@WALLS`), `*CEILING` (the
  walls' height, the heights' scale, `noon_light`: +016F7's noon); its end's task (+04531, +25EA0): the creatures'
  flats marked in the map (bit 9).
- In every pass, which transplanted sessions had from the original and power-on had to port: command_keys' camera
  light (+048FB: 320) and `world_flags2` bit 0, the light levels indoors (+00390: 14, 13, 14), the no-spells flag
  (+295DA: `player_flags` 8 for a class without 20h, in `interface_redraw` and each pass), the horizon (`bob_height`,
  +0A3F9: the view's middle row again). `level_entered` does the start-up's flats' records (+3 | 4) and, in a
  dungeon, `walk_accel` 0 and +25EA0 again.
