# Handoff: picking up the Arena port

What another agent needs to pick this up that the toolkit doesn't say. **Where the work stands is not here:** `rrc
status` (and `--all`) says the stage and what its gate lacks, `rrc work` the ranked work list, `rrc quirk` the
register, `rrc journal` what the work was made of. Rrecreate's hub (`docs/README.md`, section 5) says where the
toolkit stands. What was learned about the game is in the other notes, one subject a file (`notes/README.md`).

## Start

0. The last session's summary for the person, with the roadmap's phases, the known differences and the next items:
   `notes/status-2026-11-21.md` (a snapshot; `rrc status` is the state now).
1. `rrc rules` (the session hook runs it), then `rrc status`. Work by the playbook (Rrecreate `docs/porting.md`): its
   rules first, then the stage `rrc status` names; stages 4 to 6 are its work loop (`rrc work take` to `rrc work
   done`).
2. The first rule (D160) is the register's (`rrc quirk`, `quirks.toml`): each error of the original goes in it as it
   is found, with its switch, and the port branches on it; `rrc check` and the commit hook refuse what doesn't.

## The latest session (2026-12-08, the cloud): read this first

- **2027-01-01, a game loaded in the fog kept it** (the person's report). The port's, not the original's: `load_screen` clears the fog of the place the player is in (`+234CA`)
  before it reads the game, and the port's `load_slot` named that step and didn't do it; the loaded place was lit by FOG.LGT. No session had loaded a game in the fog. Six do now:
  `loadfog` (Ebonheart by night to a dungeon), `loadfogback` (and back into the fog), `loadfogdeath` (after a death, from the main menu), `loadfoggrove` (Elden Grove, fogged by
  its INF), `loadfogtown` (to a clear village), `loadrain` (from the rain); each matches in every field, frame, picture between ticks, sound and file. So do loads from elsewhere,
  which left nothing behind: `loadfar` (a village's save in another province's town), `loadtavern`, `loadwild`, `loadsnow`. `loadfar`'s arrival in Archon by night showed one more of
  the port's: a puddle at the view's last row was mirrored a row too far (`+0D21B` lowers the clip for `+0E37F` too, `Walk::flat`).
- **2027-01-01, the person hears nothing in release f1bccae30** (Rrecreate D327; `notes/releases.md`, "The sound"). Not met here: that release sounds under Wine, over PipeWire
  and PulseAudio, and nothing of its sound had changed. What was found: an output lost during play, or not to be had as the program begins, left it silent until it was
  started again. The output is now kept, and goes by Windows' audio engine and Linux's sound server. Whether that was the person's cause is not known: `arena-stutter.txt`
  of a silent play says what its sound goes out by.
- **2027-01-01, a release for Linux** (the person's wish; Rrecreate D325; `notes/releases.md`, "The Linux program") and **Steam's icon** in all three (D326).
  Trying it, a note on the automap went elsewhere as Enter was pressed: the original's, now `automap_note_before_first_column` (session `mapnoteleft`), kept by default.
- **2027-01-01, the smooth movement of the others** (Rrecreate D324): creatures, people, missiles, spells and doors. `Arena::others_way` has where the
  pass before drew each (`shown`, matched by index, kind, picture and race; the wilderness's grid moves undone; further than 96 units is no way),
  `Scene.on_their_way` places the scene's lists on the way, in fractions (`Listed.within`), and `Walk.door_part` the doors: a swinging one's angle by `finer::ajar`, a
  sliding one by its texture's single texels (`Opened.texels`). Filmed: a man across the street (talk, tick 10) moved 15 to 20 pixels in every third picture of 60 a
  second, now 5 to 6 in each; the first dungeon's gate (cell, tick 438) and a Fire Dart (dart, tick 13) in every picture. A walk's pictures, an explosion's and water
  still step.
- **2027-01-01, the animations' speed, a mod** (the person's wish; Rrecreate D323; `notes/view.md`, "Animations"): "Animations: Even / Original" on the MODS
  page, even to begin with. The original goes on a picture a pass, 18 a second on a fast PC; the mod holds each longer. The core is as it was.
- **2027-01-01, the releases' name and icon** (the person's wish; `notes/releases.md`, Rrecreate D322).
- **2027-01-01, the music with recorded instruments** (the person's choice from `notes/ideas.md`; Rrecreate D321; `notes/music.md`): a mod, on to begin
  with, "Music: General MIDI / Sound Blaster" on the MODS page, switched as it plays. The sound font is in the program, 12 MB. The licences of
  a build are made by `tools/licences.sh` for both packages, the app's in its `assets/licences`.
  The first build given to the person lost notes where a saved game is loaded: the load reads the whole state anew in the middle of a pass, and the
  notes sent in it so far weren't carried over it (`music::Driver::take_runs`), so what followed was taken for heard already. The replay said so in 8 sessions
  ("a pass run again made other sound"); mended, with a test. The fault was the port's alone.
- **2026-12-31, the pointer goes with the smooth movement** (the person's wish; Rrecreate D320): `Screen::seen_from` is given the mouse, and draws
  the pass's screen with the pointer there, the zone's arrow over the view (`movement::zone_pointer`) or the sword on the bar. A pass whose
  zones didn't run (a jump, a fall) has none moved, as the original. What the game reads of the mouse is as it was. Filmed: it moved in every
  third picture of 60 a second by 11 to 16 pixels, now in each by 3 to 5.
- **2026-12-31, the smooth movement's small jumps** (Rrecreate D319), which the person saw while a direction was held: the original's whole units and
  512ths of a turn are too few for pictures so close together. A picture between two passes is seen from a place in fractions
  (`core/src/finer.rs`; `view::Eye::seen` keeps a corner to a sixteenth of a unit where it is near, `planes::Planes::finer_cast` casts the
  floor's rows from there, the sky, the compass and the fog go by it), at rest too. The pass's own picture is drawn as it was (`finer` is none).
  Measured on the pictures of a play at 60 a second, by how a wall's shift differs from one picture to the next: 1 to 3 pixels before, 0.1 to 0.9
  after, in the start dungeon and a town's street. On a phone the pictures come by its screen's refreshes.
- **2026-12-31, the port as an Android app** (the person's wish; Rrecreate D318; `notes/releases.md`, "The Android app"): `app/src/lib.rs` has the
  program (`play()`), `app/android/` makes it a library, `tools/package-android.sh` the app. A finger is the mouse with its left button, and
  nothing else: all of the game was reached so but the blows, which are the right button's (the controls' "Swap the two buttons" would
  make a finger that one; a second finger as the right button is offered to the person). The phone's keyboard comes up where the game
  waits for letters (`letters` in `core/src/live.rs`): the editor's waits, and the class's ten questions, whose answers are the keys A, B
  and C alone (DS:4172's regions 2 to 4 have no place). Found there, and true of the PC's too: with `list_arrows_run_while_held` fixed the
  questions' text rolled by one row of pixels a click; its two ends roll while held again, whatever the switch.
- **2026-12-31, smooth movement, a mod** (`mods/src/smooth.rs`; Rrecreate D317, its plan `docs/plans/modern-mode.md`, B): the player's own
  walking and turning so far. A pass draws its view from where the last one left the player and then moves them, so where the next view is
  from is known as the pass ends: `core/src/between.rs` says that way (`view_way`: none past a jump of over a cell, a level entered, a
  film or a screen) and draws the last pass's screen from any place on it (`seen_from`). The mod draws the pass again from its own place
  once a pass and shows nothing between unless that is its frame. Options: the FPS cap, and the turning, with the game or at once: then
  the view turns by what the next pass will make of the keys (`Arena::would_turn`, checked against 3681 passes of 103 sessions), and
  a key let go before a pass saw it is given to the game after that pass. Off until switched on, for the person to try. Next: the
  creatures, townspeople, arrows, spells and doors, which a pass moves before it draws and which would come a pass late.
- **2026-12-28, the world stood still for a second as its music changed** (quirk `song_change_holds_world`; Rrecreate D316), likely the
  person's stutter at random moments. `+2FE28` fades the song over 800 ms and waits 70 refreshes, and the world's pass calls it at a town's
  tune's end, at dusk and dawn and at a new level (`play_song`, `+239F6`). Fixed, the song fades as the game goes on and the next begins
  after it (`music::Driver::fade_to`, `faded`); where a building is entered or a film begins the picture darkens first
  (`song_and_picture_out`), so the second is the black's. The second before a vision's film stays: a pause before a scene. `rrc work
  --played` names what is left (`stands`).
- **2026-12-28, the person's nine points on the release 5468ab6b5** (Rrecreate D315). Tones held into the opening's film: a song stopped in
  a live pass that had waited lost its note-offs, as the services of the wait were served again after the stop (`music::Driver::begin`
  takes the pass's runs, `stop_song` brings the volume to 0 first when played live). The quote behind the scroll: quirk
  `scroll_film_over_last_picture`. A stutter as windows close, three causes: with the pixelation off, the dissolve's wait was still held
  (`transitions::pixelated` says it left out; the rest menu stood 0.6 s), a key held to walk was let go with the click, and a message's
  view stood without its compass and pointer while the button was down (quirk `message_off_bare`). DROP TO DOS fades to black (quirk
  `pause_exit_cut`). Classic has every original key, Modern leaves the six settings' out: who had chosen Modern sees "Custom" until
  they choose it again. To look for such holds: every window opened and closed from a start of `rrc start`, fades and pixelation off.
- **2026-12-28, what the original has on a key alone made settings** (the person's; Rrecreate D314): `Live::OPTIONS` in `core/src/live.rs`
  has the pixelation (F4), the hit's effect (F3), the compass (F8), the player's place (F2) and the game speed (`-`, `=`), rows of the
  DISPLAY page; their keys begin with none (`app/src/keys.rs`). In a window the state has them as the page says before the first
  pass and after each, a loaded game's own put back; in a comparison nothing is given. The place is F2's text said again after each
  pass of the world (`position_kept`), not over a message of the game's and not into DS:7979, whose rest an automap note copies. The speed's
  first step does nothing with `speed_wait_one_short` kept, which the page says. The presets are Classic and Modern, the keys on the
  page KEYBINDS, Esc's action not listed, Delete a key like the others, and F12 no longer opens the settings: the two gears do, always there.
- **2026-12-28, three things of the person's on the release e8911ef1f** (Rrecreate D313). F4's pixelation holds for the opening and a new
  game's story too: the original has it in the player's record alone (`player_flags` & 2, tested by `+16937`), so nothing before a
  game went by it. The program keeps it (`Live::OPTIONS` in `core/src/live.rs`, `[options]` in `arena.toml`, a row of the DISPLAY
  page) and gives it to the state between passes; `+16937`'s port and the shows of `story.rs` were as they are. Esc closes the pause
  screen: quirk `game_menu_ignores_escape`, fixed in the port on its own, shown by `savecancel`, whose second Esc the original
  ignores. The Esc that answered DROP TO DOS or left the list of saved games does nothing more until it is let go. The controls' page
  has the mouse's rows over the keys, the presets on the first line, and a right click clears a key's box. Tried by hand on Linux:
  the opening's pages, a new game's story and a message with the option on and off, a game saved with it off and loaded with it on.
- **2026-12-28, the keys' page** (the person's wish; Rrecreate D312): the settings' CONTROLS page, two keys an action, its actions in
  `core/src/actions.rs`, its keys and the W, A, S, D preset in `app/src/keys.rs` (`notes/play.md`). They hold while the game waits
  for the player in the world (`Live::commands`), so letters typed in a name or a note stay letters. Tried on Linux and under Wine,
  not on a Windows PC. The release e8911ef1f has it: all 509 sessions played by the port alone and counted came out as before.
- **2026-12-28, every session of the scope looked through** (`rrc suspects --unlooked` finds none left): one new place, `+07997` in
  `saveguards` and `saveguardsseen`, the pass after their last tick. The garbage picture of `load_citizens_over_guards` has a count of
  colours that runs over the whole segment, the row builder's own code at `+0798F` included, before the original goes astray.
- **2026-12-27, the stutter still there in the release 8f0d56b49, and the wheel** (Rrecreate D311). The game's thread waited for the
  display (GDI scaled each new picture on it) and now and then for the sound's buffer: the platform's, mended there (the graphics card
  on Windows, `card = false` in `arena.toml` for the processor). `arena-stutter.txt` beside the program is what the player sends if it
  still does. The core had no part: over all 509 sessions the passes come 54.9 ms apart, and the only long frames in the world are a
  level's load. The mouse's wheel is the lists' own arrows (`Live::wheel`: every list box, and the keypad's - and + on the
  equipment's list); tried in the class list, the store's and the sheet's, on Linux and under Wine.
- **2026-12-27, the settings in the game** (the person's wish; Rrecreate D309): the platform draws the page, `app/src/look.rs`
  gives it Arena's fonts (FONT_D, FONT_A), stone and gold (POPUP11.IMG, OP.IMG, ARENARW.IMG, all read from the player's copy), and
  the two gears: at 277,27 of the main menu, in its picture's ink, and at 297,13 of the pause screen, as its arrows for the sound and
  the music are (filled 158, 117, 12, lit from the top right, 215, 159, 7, its other edges 101, 77, 24). Each is given by the stage and
  the modal the game is at: found by the picture alone, the pause screen's came up in pieces over a dark corner of the world's view.
  The music goes on under the page (`Live::MUSIC_ALONE`, Rrecreate D310: Arena's `between` runs its driver and nothing else), and the
  port on its own begins on the whole display without a console (an `arena.toml` already there keeps what it says). The core has no
  part in the page. `arena-settings.exe` isn't
  in the package any more (the person's word). A switch's hover text is `explains` and
  `mended` in `quirks.toml`: what the code does wrong, with its numbers, in plain technical sentences (the person's word on the first
  draft: too vague and too alike); each was read against its `what` and `fix`. A test in `look.rs` holds every one to the page's
  room: `RRC_PROGRAM=.rrc/ghidra/ACD.EXE RRC_GAME=... cargo test --release -p arena-port`.
- **2026-12-27, what the person found in the release c7e649b4d**: scroll arrows that go on while held, and a press moved
  elsewhere and let go that opens a menu, mostly in play. Both are the original's (sessions `bardrag`, `viewdrag`,
  `sheetaway`, `mapaway`): registered as `list_arrows_run_while_held`, `click_counts_where_let_go`,
  `region_acts_where_let_go`, `press_acts_let_go_elsewhere`, and fixed in a port on its own, with `screen_release_clicks`.
  Left running while held: the Spellmaker's figures, the automap's compass and the game menu's volumes. The sessions found
  two faults of the port's too: the status from the bar drawn 26 pixels low and over the weapon (it is centred on the view
  and drawn before the weapon), and the automap's quill shown at a new place as the map closes.
- **2026-12-27, the lag now and then the person found in it** (Rrecreate D306): a level's load asked for about 250 files, up to three
  times, each through the whole folder and GLOBAL.BSA's 2,500 names (45 to 65 ms a frame here, 163 in the Windows build's first pass
  in a town). The game's files are now read into memory as play begins and the archive's members found by an index (`texts::archive`);
  and the world's pass is made as the timer interrupts (`Live::due`), not at the window's next frame: 54.9 ms apart, where it was 42
  or 57. A session played alone says its long frames (`.rrc/played-fast/SESSION/long.txt`), the release by `play --long FILE`.
- **2026-12-26, the carried memory compared** (Rrecreate D301): what `mapping.toml` only carries is now compared as a session ends.
  It showed the creatures' records' segment never set by the port's own start (`creatures_allocated`) and four things a game saved
  kept as they came: the walk's direction (DS:05DE), the level's name (DS:C294), its texts' numbers (DS:C8A7) and the view's
  middle (DS:C3D6). Nothing in the game reads the four (`notes/saves.md`), so no bug: the port's faults, mended.
  Then a creature made in a record another had: what the port only carries of it (its effects' counts too) wasn't cleared, nor
  its +8 written (`+1A65D`, `+1A77D`; `wake.rs`); the jobs' texts' count (DS:0AB0, `+1AA3A`); the clip while the world map is
  open (`+26F7A`, put back at `+2585B`; session `mapbackcamp`).
  All 499 sessions were compared so. The rest it showed: the clip after the logbook (`+256E8`, `+25762`), a captured man's
  gender in the record (`+1A586`), a flat with no file in the level's list (`knight`), and one that matters in play: the
  player's chances against fire, cold and shock, read from the data segment's variables at some levels (quirk
  `player_levels_from_variables`; the port had the program file's bytes there). The creatures' own are read from the draw
  buffer as each is made: the hook `creature_levels_read` gives them, in place of the tick's input.
- **2026-12-27, what the person found in the release 3428e56a6**, each checked on the original first by a short session. The
  original's own, now with switches and begun fixed: a drag let go over a list's row picks it (`classdrag`, quirk
  `list_drag_picks`), or slides from one button to another (`sheetdrag`, `held_button_slides`); a right click at an empty name asks for it
  again (`nameright`, `empty_name_asked_again`); a held arrow runs through the points, a wait at each (`pointshold`,
  `points_run_while_held`); a row is drawn pressed only once the button is let go (`list_click_drawn_late`, a test). The port's, mended:
  the main menu drawn with a pointer left from the list of saves (`loadcancel`, `loadmoved`); the class list slow under the mouse (its
  list polled every second refresh, a press answered a round later, and a frame of the platform's: Rrecreate D305; 8 to 21 ms
  from the mouse to the picture now, 24 to 54 before). **Not met again: a crash as a sword was put on.** Every item record of 172,164
  made was put on, and some 2,700 random plays and a new game by hand ran through. A crash now leaves `arena-crash/` beside the
  program (Rrecreate D304): ask for it, and `arena play --again DIR` here runs the pass that stopped. A spell numbered past
  the records, which `record()` had ended the port by, reads as an empty one.
- **2026-12-27, all 500 sessions played by the port alone at full speed**: as the original, three of them to the tick where a clock or
  a click takes them elsewhere (`kaelgate`, `kaeltemple`, `roomholiday`). One fault: Print with the log missing found nothing where the original finds the frame's leavings (`lognone`).
- **2026-12-26, the places no session had run** (`rrc unrun`: 60 before, 39 after, each of those judged one no play reaches or
  noted `unported`): 24 sessions, which found six faults of the port's and one bug of the original
  (`room_rest_bonus_last_list`); `notes/systems.md`'s last two entries. A fault in a carried item (`flat_frames`) is in no
  field's comparison: it showed only as a person who stood still.
- **2026-12-26, what no session reached near a load and a new game**: a game loaded from the main menu, from the start dungeon, and
  a new game begun after another (`notes/systems.md`, "How a loaded place ends"). Six bugs of the original found, each with its
  switch shown (`store_name_stack_kept`, `menu_load_place_end_skipped`, `menu_load_game_end_skipped`, `load_place_end_by_caller`,
  `ceiling_texture_kept_past_its_level`, `new_game_home_from_last_game`), and the port's own faults there mended: a new
  character's known spells, the button held as the main menu opens, the background held between two boxes of the creation. A
  key held in the window repeats as a PC's (Rrecreate D297; `heldkey`). `rrc suspects --stack` finds what leaves the stack
  uneven without a run (D298): run it again if the analysis changes.
- **2026-12-26, the switches no session had shown** (31 at the start, none left), by scenarios: a session like one there is, a
  few values edited, compared with the bug kept, then `--fix`. New in the register: `load_citizens_over_guards` (a save
  loaded by day with an enemy awake: the citizens' pictures read over its own; `notes/systems.md`). Out of it:
  `rescue_beside_past_table`, which no dungeon of the game reaches (a test in `made.rs` tries all 512). The three that send
  the original astray are shown by the port's note after their session's last tick (Rrecreate D296). The last, `single_spell_stale_row`,
  took DS:1044's first byte through all the program's texts (`texts_first`, `notes/quirks.md`); a new text made there needs its `texts_made`. `whereisone` also met a code read with no job given: it takes the last job looked at
  (`Jobs::current`), and `%nt` in a talk with DS:8A56 1 draws one of the town's taverns. Four kept paths were
  ported for them (the zero attribute's loop in the data segment, a citizen's release clearing another record's byte, a
  monster drawn as a citizen, Print on a missing log); faults of the port's found: a load cleared neither DS:12AC nor DS:1299 (+263C6 clears
  DS:1294 to 12BBh), the compass drawn before a closing screen's copy of the whole buffer.
- **2026-12-25, the port as it is played** (the person's: every session matched, and the port played wasn't the original:
  too fast, texts gone at once, the status screen shut). What a comparison proves is the logic fed the original's inputs;
  `rrc compare SESSION --played` plays a session by the port alone and says what a person would see otherwise (Rrecreate
  D273). A wait in a pass's middle waits in the code compared (`read_out`); a pass takes the time the original's took
  (`pace.toml`, `rrc pace --by location.kind,level.location_kind`; `Live::PACE`, D274), at 16 million instructions a second
  as `play-live.cmd` plays the original, `arena play --ips N` for another PC. Where the original worked or waited within a
  pass the port says it: `tick.inputs.worked()` past a load or a closed screen (`devices_again`, `level_entered`),
  `worked_for` a level's stairs and a cinematic's beginning and end, `waited_for(70)` a song faded out (`stop_song`).
- **2026-12-25, what the person found in the release 7e682827**, each measured in the program's window with its sound: the
  level-up's page black (the port's fault: DS:1299, `notes/systems.md`); the intro's song a beat late (the music foretold
  by a copy of the driver, `Live::ahead`; `SONG_LEADS`; the play begun once the sound output runs: Rrecreate D282); the
  clicks and gaps in a speech (its parts joined, quirk `speech_gaps`, fixed where the port plays on its own; a part had
  been lost where a pass followed in the same frame: D283); the character sheet slow to open (the black screens not held,
  D285; the fade that is left is the game's, and `arena-settings` can leave it out); the spellbook's list shutting as the
  button is let go (quirk `spellbook_flips_while_held`, fixed so too). Every cinematic now fades the screen it begins over
  (`+1EE20`), which a live play hadn't. `arena-settings.exe` (Rrecreate's `settings/`, D284) sets the display, the shape, the
  fades, the console and the bugs' switches.
- **2026-12-25, what the person found in the release played at full speed**: the world slow, the class list lagging, a
  question's scroll dead, the music stumbling at clicks. All four were real, with every session matching (the playbook's
  "Pitfalls of a port as it is played" has each and what catches it). The world's own limit is the timer's next count
  (+0A428: 18.2 passes a second, 54.9 ms), found by recording `cell` again at 64 million instructions a second:
  **`cellfast`, played `--fast`, is the check of full speed** (out of the scope: 2619 ticks). The question's scroll is ported
  (`question_scrolls`), the provinces' map, the scroll and the journey's horse are steps (`Shown::step`, Rrecreate D278),
  "Kindly waiteth" dissolves in. `fightfast` (out of the scope: the rat's pictures aren't loaded in it, so its screen
  differs) shows that the original's player dies as soon in a fight on a fast PC as the port's: `weaponclass` and
  `questitem`, played alone at full speed, end in that death; `kaelgate`'s walk ends elsewhere.
  Left: `cellfast` compared whole parts at tick 95 in the screen alone (the first cinematic's last picture: the port has its
  text still, the original none); its fields match to there.
- **2026-12-25, the same at full speed** (the person's second rule, Rrecreate D276): what the original only waited lasts as
  long on any PC, its passes in the world keep their rate (that of its own wait, not of the recording: above), what its PC was slow at
  takes no time (`arena play --loads` gives it back). `rrc compare SESSION --played --fast` judges it, and is the check for a change to anything a person sees or
  waits for. A pass takes as long as what it drew took (`core/src/work.rs`, `Presentation::work`, D275) and reads the devices at
  its end (D277). Of 19 sessions, one of each kind of screen, 17 play whole; `boat`'s open ground is 13% too long a pass
  (its floor counted dearer than it was), and `kaelgate` is ten minutes of walking, which the keys alone lead elsewhere.
  Found in the port by it: a fade (`transitions::fade`) begins with the screen as it was for three refreshes, as `+05E50`
  writes its first step after its wait; the cinematic of the Imperial palace, played live, ends its pass in the place's own
  leaving (`level_left`), its black screen kept as it begins (`live_in_order`). `After::Taunt` (a taunt's, `new_game.rs`)
  still has the pass's rest unported when played live.
  The census of `c9efe21`: 429 sessions, every field matching; pictures at `kaeltemple` (a message answered in less than a
  refresh was given one) and `questfiregem` (the game's last screen, the house and "You have proven yourself a worthy
  champion of the Empire...", never shown while read), both right since; and `questtharnsecond`'s known screen. GLOBAL.BSA and
  the music driver's file are read once: 538 readings of 16 MB and 5259 openings in `cell`, played.
- **2026-12-25** (a new cloud VM): the first census here left two sessions unrecorded ("partial-PID: Directory not
  empty"): its threads built the sessions' start folder at once under one name (Rrecreate D270, fixed). The census
  after it recorded every session differently from the committed traces and stopped the main quest at
  `questagamanus`'s tick 40 (the original exited with code 6 entering the Temple of Agamanus): the race had left the
  cache's folder without six files, the temple's level `40370128.MIF` among them, and a folder there was taken as
  built. Rrecreate D271 (`rrc pass NAME --tick LAST+1`: the pass to the run's end, which showed the level's read and
  a failed allocation before the exit) and D272 (a built folder used once whole, an incomplete one set aside and
  built again). The chain recorded again in a copy with a cache of its own gave every committed trace byte for
  byte; this VM's old cache is set aside (`~/.cache/rrecreate.incomplete-folder-2026-12-25`), the copy's cache in
  its place. `tools/agentplay/play.py resume SESSION` rebuilds the agent's play from a session cut from it (power-on,
  its chain's inputs, on the root's recorded folder), to go on playing on a new VM.
- **2026-12-24**: the box tiles current (DS:B038) kept by the presentation (`box_tiles`, mapped with the sets'
  words; `Drawn::Tiles` where the original sets them with no box after in the port), checked with `rrc watch
  SESSION box_tiles` on 16 sessions; the tavern's "You must first rent a room." drawn in them (`kaeltavern` whole).
  The store's "Your inventory is full." is left unported (its font is the current one too, not kept; no session
  reaches it). Then Rrecreate D269's held pictures: a button's release wait, the status box, a journey's arrival box,
  and a list's or a screen of regions' rounds held with the pointer put after the screen just opened
  (`round_pointer`: `repair*`, `spellmk*`, `questagamout`, `questheartgive`), each compared whole on its sessions
  (notes/systems.md, the last bullets of "The pictures between ticks"). The census of `3f3e369` (all 429 recorded again for the
  mapping): every field matching, the pictures differing at 8 ticks of 8 sessions, those now given; the census of
  `2f3be5f`: every field and every picture between ticks matching in all 429, the one item `questtharnsecond`'s
  known screen. Left: `questtharnsecond`'s known screen; the agent's free play (notes/play.md).
- **2026-12-23, later**: the agent's play cut into sessions (`kaelkey`, `kaelgate`, `kaeltemple`; notes/play.md),
  which showed the automap's button drawing the bar's pointer again (fixed) and the port waiting in message boxes it
  didn't draw: the rest's refusals and its own boxes, the world map key's refusals, a key found or used, now drawn
  (`Boxes`, `Drawn::Hotkeys` over the weapon, `Drawn::RestShown` for a room's rest's hours shown before its box, the
  sky's colours before a vision's box). Left undrawn, said by `unported`: the tavern's "You must first rent a room."
  and the store's "Your inventory is full.", in the tiles current then (DS:B038; notes/systems.md, Rest, says how it
  would be kept). Rrecreate D268: `rrc unrun --at ID` names the sessions whose runs executed a place, so a change is
  compared on those before its census. The census of `0738784`: 429 sessions, one item, `questtharnsecond`'s known
  screen. `rrc suspects --unlooked` then looked through the 393 sessions never looked through (about three hours),
  so later censuses spare what a change doesn't reach.
- **2026-12-23**: the remote's 16 commits of 12-22 taken in (fast-forward). The "few plays" group's first paths: a
  chest's lock (`+299E6`, `clicks::Lock::chest`, with `+0414E`'s mode shared with a building's as `opened_by_mode`),
  quirks `chest_lock_roll_dropped` and `chest_pilfered_check_player_record`, both shown by `chestpick`; a key with no
  text, "You see a worthless key..." (`+29BDC`); sessions `chestpick`, `chestopen`, `worthlesskey`, each matching
  whole (notes/systems.md, "Loot"). The census of `f5e8d3d` was stopped in its recording phase (one emulator at a
  time, hours for the 413 sessions the hook `pool_word` made stale; its 27 recordings stay in the cache): a census at
  the commit after it counts both. A key on the floor is clickable only 180 to 230 away (the reach, and the view's
  middle zone ending at y 115). Then the arrow's blow's paths (`+2A258`): the bow broken (`bowbreak`) and a job's person captured
  (`arrowcapture`), a box before the view drawn over the last pass's picture (`Drawn::ViewNext`). Rrecreate D265: a
  census records the stale sessions side by side, each after its base (the census of d940f97 was stopped for it).
  The census of `5c29e3a` (412 sessions recorded side by side in about 41 minutes, counted in 57): every field
  matching, frames differing in 24 sessions, 23 of them new: `e94fc4b` drew a darkening for any `Darkened` before
  the compass, so a pass opening a screen (the sheet, the logbook, a store, a vision) kept a black screen; the bash's
  darkening is now tied to `Drawn::Weapon` (pushed before `wall_bashed_open`), the 23 checked on six. The census
  named each new difference to 20 or 26 commits: those since this checkout's last census (the two between ran in
  another session's checkout; Rrecreate D266 commits the censuses with the work, in `work/compare/`). Then more of the few plays' paths, each matching whole: a job's person captured by a
  spell's harm (`spellcapture`, `record_harmed`, the captured's words after the minute's sounds), a status effect's
  harm through the shield (`statusshield`), a zero attribute's kill (`zerokill`; quirk
  `zero_attribute_loop_in_data_segment` registered), Disintegrate on the player (`disintegrateself`, quirk
  `disintegrate_player_as_creature` shown), a dungeon's boat (`groveboat`: the port had looked kind 14 up in the
  first 14 kinds; `water_flat` now). The `%` in a level's message changes nothing (no INF has one).
  The census of `e7b322a` (423 sessions): every field matching, frames only `questtharnsecond`'s known 61 ticks;
  Windows packages built at it and given. Then a price past 65000 haggled at its half (`+1998E`, DS:65A5; quirks
  `haggle_halved_price_paid_half`, `haggle_price_past_word`, both shown) and a list box cancelled (`+31F05`); sessions
  `sellhalved`, `sellwrapped` (scenarios: the shortsword's price 100001 and 200001). `rrc scope NAMES` sets the
  scope to those names alone: to add, edit `rrc.toml`'s list. The person's rule since: test every approach end to
  end on a small case before building on it (`RULES.md`). Testing the play by the agent (the original stepped
  through `clockwork serve` from power-on, its lines a session, a stretch cut from its tick 8 compared tick by tick
  with the whole) found a toolkit fault, Rrecreate D267: a cut now runs as its base did, its gates going on and a
  button held at its start let go when the base let go of it. All 440 sessions recorded again
  (`clockwork/tools/speed/rerecord.py --jobs 3`, 36 min: run it after any change to Clockwork's machine, since a
  census never records again for one): 33 cut while a button was held changed (`dungeon`'s ticks 180 and 441: a
  turn's left button and a swing's right one) and match whole; the person's 11 plays differ only by the records
  changed since 11-23 (two followed again with `--other-build`, proved by their hashes). Stage 3's last named data
  settled: five ignored, each with a `rrc watch` of `logpages`; `text_line_count` was the frame's 0FF5h (Print
  sets DS to `[9030h]` first), not the data segment's, and was taken out. The census of `5677520`: every field
  matching in all 425, frames only `questtharnsecond`'s 61 ticks; stage 4 now (`rrc status` says what its gate
  lacks). The play goes on from the name prompt (64 s).
- **2026-12-22**: the person's release (Windows packages at `bfed2c0`); then the renderer's still flat (`+0C26E`) and
  a building's song after a cinematic (`+264EF`); a room's rest with a vision (`roomvision`, `roomvisionheal`); the
  game menu's music volume told to the driver, a held button stepping each round (`musicvolume`); a person's
  portrait read through the pool by hook `pool_word` (`+06EB6`: the map's far pointer, in DOS's memory or EMS's page
  frame), which made every recording stale; a frame drawing people with the pictures the view had them by
  (`shown_people`: the crime's guards read theirs over the citizens' later in the pass; `spelltown`,
  `spelltownlevel` match whole). Presentation given at a transplant: the light block's 15th table
  (`light_block_blend`, a blended creature's pixels of value 14), made again at each `+0AAA2`; what the planes'
  tables were built at, found from their given rows (`held_build`). `deathspell` matches whole from its tick 1,
  `questgrovepiece` from every tick tried (21, 22, 23). The censuses of `f7e42d6` (397 sessions, every field
  matching) and of `9956c11` (all re-recorded for the hook).
- **2026-12-19**: a session started on a checkout of `d741ce5` (12-12) did item 14 again and found on pushing that
  the parallel session's items 14 to 18 were there; its commit is kept on that machine's local branch only, and
  three changes the line here lacked were carried over: a service's screen kept or put back (`+16DD6`, `+16DF3`)
  leaves the screen's clip (`jobexpiredmenu`: a job's end as the tavern's menu closes, its box centred on the
  screen); `+25D0A` ends with `+050B9`, the house emptied (in `wake::place`, theft's own call taken out;
  `roomrestwoken`: an hour's encounter in a room's rest, its creatures not active); the lists' segment written
  outside the map is no longer noted unported (the census of `d741ce5`, 382 sessions, noted it in 28 store sessions:
  nothing reads that memory). **Before work, `git fetch origin master` and compare: another session may have gone on.**
  To read a picture between ticks that differs: the original's are in the trace (`frames`, cache objects of deflated
  FRM1), the port's in `.rrc/compare/SESSION/frames/TICK-N.frm`.
- **2026-12-13, item 14's first part**: parallel sessions' 36 commits taken in (ranked items 1 to 13, the census of
  `c0ccfb1`), their journal lines merged by time (`bfed2c0`); Windows packages built at `bfed2c0`
  (`tools/package-windows.sh`). Item 14 (notes/systems.md, "Rest" and "The days' events"): a room's hours asked and the
  question past them (`+1DB23`), the enemy's checks in a room's rests (quirk `room_rest_woken_unsaved`, unshown), the
  day's check of the taverns' jobs (`+1B338`, quirk `day_job_message_last_record`, shown by `jobexpired`); `rest` sets
  `clip_rect`'s bottom 92h while it runs, which the expiry's box in a room's rest centred on. Five sessions added (`roomrestask`, `roomrestno`,
  `roomrestclock`, `roomjob`, `jobexpired`), each matching whole. Then item 14's rest: the offers' code shared by a
  tavern and a palace (`jobs.rs`, `job_offer_set_up`, `job_offer_taken`; `tavernjobdungeon`) and the taverns' holiday
  room (`roomholiday`, free for 24 hours); item 14 closed. Item 15 (notes/systems.md, "Treasure"): the wilderness's
  pile taken (`+24C2E`) and its level treasure (DS:4D2C's sixth word, a call into a texture loop) are never in play
  (no TARG cell there, its flats not clickable, the flag cleared at every level entered): an error that changes nothing the game does, so no quirk. The
  ninth INF kind of flat clicked (`+299BF`: `+23873` first) and a pile clicked with no treasure there made on the
  spot (`+24330` with DS:4C91 0): sessions `ninthchest` and `ninthflat`, scenarios editing the map's chest's cell
  (no recorded level has such a flat), matching whole. Item 15 closed. Item 16's question before a journey
  (`+1621B`) is the player's condition's, not the main quest's: ported, a screen of its own in the province map's
  round (`journeysick`, `journeysickno`, matching whole; `journeysick` at 676 s ended inside the pass that entered the
  town and its AUTOMAP.64 differed there, so it runs to 680 s). A level gained in a rest of several minutes: the
  check needs `peaceful` 0 and no `player_state` & 20h, so a camp's passes and journeys never show it; only a tavern
  room's rest until healed right after a kill can (noted in `advance_minutes`). Item 16 closed. Windows packages
  given at `bfed2c0` (its census was still counting, clean so far). Item 18 (notes/systems.md, "The command keys'
  others"): F3's roll modes (`rollmode`), Alt F5's errand cleared and B Q X's map over the view (`cheatkeys`), both
  matching whole; N held changes nothing. A held key's press shorter than a pass is missed: `cheatkeys` holds B Q X
  250 ms at 684 s, where its passes are short. Next: item 17, the renderer's other flats.
- **2026-12-12, item 13**: the census of `c0ccfb1` (379 sessions) kept the three known items. Item 13 closed
  (notes/systems.md, "The services' screens"): a worn item sold after its question (`+20FFC`), a bar text past three
  lines in pages with "...More", whose wait is the sync point `page_wait` (the port's `bar_pages`, waited at by the
  store, guild, tavern and temple), and %en's write of the store's cell into the lists' segment (quirk
  `store_name_cell_written_far`). The store's haggle now reads `haggle_margins` (mapped) rather than a copy of its
  own. A session's first key at the transplant's tick (658.0 s before tick 1 at 658.2 s) is taken in the pass before
  it: begin a session's inputs a second or more after its start.
- **2026-12-12, last**: the census of `65aedcd` (370 sessions) kept the three known items alone. Item 12 closed
  (notes/systems.md, "Theft and the crime" and "A citizen's talk's lists and boxes"): a citizen or a town's flat
  robbed (`+200B7`: quirk `citizen_theft_five_gold_never`), a flat talked to (`+1F790`, its Who are you? from
  DS:84E4), Where is... a store and the nearest places with their automap notes (the names buffer DS:A23E, the
  port's `where_names`, unmapped), a spell seen in a town (`+03F50`: quirk `spell_seen_chance_wraps`) and the
  crime's second call (`+03F3B`). A P tap between two sync points is missed: a session presses it with `{keydown p}`
  and `{keyup p}` 300 ms apart. The spells' sessions stop at tick 60 on the guard's portrait (item 10's note).
- **2026-12-12, later**: the census of `4dcfb22` (368 sessions) kept the three known items alone. Item 11 closed:
  an aimed spell of element 5 (the Spellmaker gives it to a spell whose effects DS:5458 doesn't mark: Heal at a
  target) flies after DX less one passes, DX the pointer's height the mouse zones left (+28667: 12 in the view),
  read with a hook of DX at missile_launch (taken out after) and `rrc trace --tick N --hook NAME` (D264): quirk
  `missile_no_element_held_by_pointer`, shown by `spellnoelement`. The click's view mover throws a waiting spell
  before the command keys pick an enemy (`spellnoelementnear`), so creature_picked sees a non-touch spell only
  under a click mode (unported note kept). The spell at what is kept (+29D18) is never taken: +14h's only writers
  are spell_begin's FFFFh and a creature's cast's FFFEh.
- **2026-12-12**: the census of `e43226c` (362 sessions) found 34 sessions differing at record +64h and +5Fh
  once item 10 mapped them: +64h is element 4's chance, which `+26C29` sets after `record_derive` from its third
  table and the attributes' screen (`+12D48`) to the percent of +43h, with +5Fh and +6Ah over C8h and 190h there;
  and a locked door's text keeps the status line's segment 3276h (338Eh as it runs). Each writer now sets the
  field; every listed session matches again. The portrait-pool note (13 sessions, a person made in a dungeon or a
  town) stays: the word read through the map's far pointer is memory the port doesn't hold. Then item 11: the rest
  of DS:83E2's table and Create's walls and filled pits by a click (notes/systems.md, "Spell effects" and "The place
  spells' clicks"); an own spell is cast with two known entries of it, since one alone takes DS:1044's stale byte
  for its row. Cause's fifth kind is a flag alone (status_add's 100h: no record), so the register-quirk first
  written for it was taken out as changing nothing. Disintegrate on a creature sends the original astray (DS left
  the creatures' segment: `disintegrate_creature_segment_kept`, noted, `spelldisintegrate0` ends at its cast).
- **2026-12-11**: item 10, human enemies' gear and blows. A person's blow without a weapon (+2AF66, DS the
  creatures' segment) looks for gauntlets at DS:212h, inside record 0, and takes the fists (quirk
  `person_gauntlets_misread`, shown by `personfists`: from `stealseen`'s end, the guard's weapon taken off and its
  to-hit raised by edits at tick 1, the player's health raised so the blows don't end the play). A save loaded with
  people in the records runs the load's people branch (`setup.rs` `creature_class`, +19FBE, +1A452, +26C83 on
  record 0): session `saveguards` (`exit` with pilfercaught's edits, the guard called, then SAVE GAME in the street
  into slot 3 as "guards" and that slot loaded). Its files showed three things a save holds that the port hadn't:
  `status_text_segment` (DS:061C, the data segment as it runs, 3CB8h: `Status::shown`), `kind_scale` and
  `kind_colours` (DS:0DBE, DS:0F74: the last made creatures' scale and blend, `Level`), and record_derive's other
  offsets (+3Dh, +3Fh, +45h, +4Dh, +51h, +5Fh, +64h, +6Ah: the creature type's new fields, `items::derive_rest`,
  monsters' too). The guard's portrait byte (+8), drawn through the pool at E000:E000 in EMS, is given by hook
  `pool_word` since 2026-12-22, and the save is the original's. Lessons: SAVE GAME is refused inside a store (+25FE5, building kinds 4 to 6), so the
  save is made in the street; pilfercaught's guard kills the player at tick 70; a menu's click lands only with the
  mouse moved there about 1 s and 0.4 s before and the button held 0.8 s (`wait_for_click` +16F91 polls once a pass,
  and the game's mouse position lags the driver's by a poll). The type and the mapping changed, so every session's
  trace is stale: the census on a copy records them again.

- **2026-12-11, before that**: items 5 to 7 of the roadmap's ranked list, and 8 and 9 written. Item 5: the class from the
  ten questions (+13F4A) and the name edited again on the attributes' screen (+12E68): sessions `questions`, `rename`.
  Item 6: the automap in the wilderness (+03161, `wildmap`) and its notes (`automap.rs` `begin_note`, `note_poll`,
  `automap_notes`, +031FE, +032FE, +23FB3; four quirks, `automap_note_*`, three shown by `mapnote`, one by a test).
  Item 7: a bow (`combat.rs` `bow`, `missiles.rs` `arrow_launch`, `arrow_hit`: +03906, +2A06F, +2A258; the
  missile type's +16h, `scale`, now mapped; quirk `arrow_start_ahead_lost`, shown): session `bow` matches whole.
  What the port had called a spell readied (`player_flags` 10h) is the boat (`boat_enter` +23710): roadmap item 7a,
  not ported, a wilderness session by water needed (`water_flat`, 2Eh there; the wild chunks are in GLOBAL.BSA).
  Item 8 (`menus.rs` NEW_GAME, `places.rs` the game ended at +00CDF, `main_menu.rs` `main_menu_round` and Drop to
  Dos): sessions `newgame` (dungeon's tick 441 to the main menu after the intro) and `loadcancel` (from power-on)
  match whole. Item 9, the rain (`snow.rs` `rain_fall`, +0E1A2, the drops drawn in 67h by 16-bit offsets): session
  `rain` (exit's end; it needs streets' edit of the experience to 0, or the level's screen waits for a click)
  matches whole; a drop past the left edge is kept and drawn at the row above's right end (quirk
  `rain_drop_past_left_kept`, shown). The census at 929ade2 counted all 356 sessions: every field matches, the
  frames but the two known (`deathspell`'s pixel, `questtharnsecond`'s transplant). 359 in scope, 160 quirks. Item
  7a, the boat: flat 2Eh (`water_flat`) is in wild chunks 30, 48 to 51, 54, 61 and 70 (GLOBAL.BSA: a u16 count, the
  files from offset 2, an index of 18 bytes each at the end, a 14-byte name and a u32 size; a chunk is three maps
  of 4096 words packed as `wild::rle_unpack` reads); J leaves the boat by +284A4, which puts flat `water_flat` + 1
  at the player's cell. Item 7a done: session `boat` (`gate`'s end, two edits: the boat clicked at (348,105), rowed
  east, left by J) matches whole. What it took: MAP2 kept as the pass's view walked it (`Seen::map2`, set when
  input_frame's wild chunks change it), the floor's walk run outdoors too (+0D531 skips it on `world_flags` 4000h
  only; its pits' sides set `face_steps`), the floor walk's picks taken first (the boat's flat is raised: record
  [20, 0, 0, 1, 0]), and +28415 writing `player.position` (`moved_position`). Next: the census of this batch on a
  copy (the floor walk outdoors reaches every town and wilderness session), then item 10.

- **2026-12-10, latest**: item 4, the logbook with entries (`logbook.rs` `page_drawn`, `pages_of`, `printed`:
  +27F15, `logbook_pages` +2810A, `split_lines` +16794): 13 lines a page, the dates in 10h, More..., a click turning
  the page (LOG.$$$ read back, `Drawn::LogKept`/`LogBack`, the mapping's `[[file]]`), Print (to PRN, Clockwork's NUL
  device: it closes). Exit on a page with More... ends only the pages (quirk `logbook_exit_ends_paging_only`, shown by
  `logpages`); Print with the log's file missing reads a frame the port doesn't keep (quirk
  `logbook_print_reads_stale_frame`, kept as not ported where met, unshown). Session `logpages` (from questebongive's
  end) matches whole, 351 in scope. Next: the roadmap's ranked item 5.
- **2026-12-10, before that, newest**: item 3 finished: a potion not identified told by its look (`sheet.rs` `potion_look`,
  +1963E: the item's own seed, template 597h + kind), an artifact's description in a message box (`artifact_described`,
  +19784: template 1F9h + the artifact, DS:102E's font), a click below the rows (+1350D: none selected), Drop's
  no-room (a doorway) and lost-here (outdoors) messages. Sessions `sheetpotion`, `sheetartifact`, `sheetbelow`,
  `sheetnoroom`, `sheetlost` match whole, 350 in scope. Next: the roadmap's ranked item 4.
- **2026-12-10, before that**: a magic piece in its material's colours on the sheet's figure (`interface::piece`,
  `piece_table`, `sheet.rs` `pieces_worn`, `piece_header`: +1393B, +139FF; `encounter_taunted` takes the picture's
  width) and a plain helm's race extras (`helm_extras`, +13960: races 1, 3, 4 the face's square through the race's
  colours, `Drawn::Through`; an Argonian's `mliz?.img` drawn with flags 7, its block never freed, quirk
  `argonian_helm_block_leaks`, shown by a test). DROP TO DOS deletes what `+220CD` deletes (`dropped_files`: `in*`,
  `re*`, `eq*`, `gl*`, `*.$*`) and leaves `LOG.64`, as the original's never-reached deletions leave it (changes
  nothing: a new game and a load delete it first). Sessions `sheetmagic`, `sheethelmrace` (a Dark Elf man, then a
  High Elf woman, by edits) and `sheethelmquit` (an Argonian, then DROP TO DOS) match whole, files included, 345 in
  scope. Next in item 3: an artifact's description (+19784), a potion's by the text engine (+1963E), Drop's
  no-room and lost-here messages, the click below the rows (+1350D).
- **2026-12-10, before that**: a spell's page from the sheet's spellbook (`sheet.rs` `spell_page_opened`,
  `spell_page_run`, `spell_deleted`, +1347C, +16B11): next, previous, exit and Delete Spell, in the guild's page
  drawing (`charspel.img`, the name a row down); its loop is sync point `sheet_spell_wait` (+16B74) and its block's
  segment, left in DS:12BC, comes from hook `spell_page_block` (+18200). Delete's two bugs registered and shown
  (`spell_delete_first_skips`, `spell_delete_last_page_kept`), and a door's key message boxed by whatever DS:12BC was
  left holding (`key_message_boxed_by_leftover`, its switch changing `cell` at tick 440). `sheetspells` retimed (its
  clicks had come before a main-menu load's sheet was ready, so it never showed the list); `sheetspellpage` and
  `sheetspelldelete` match whole. The census at 0ba9945 found only the known two items. Then the name edited on the
  page (+17F39: the editor on the page's copy, the record's name and the spells' files written): `sheetspellname`
  matches whole. Then "Drop what?" (+1320A, +13C65: the page's first five buttons as a screen of their own, a
  `Screen::DropWhat`), whose Exit, not let go, closes the equipment page too (quirk `drop_what_exit_closes_page`,
  shown): `sheetdropwhat` matches whole, 342 in scope. Next in item 3: an artifact's description (+19784), a
  potion's by the text engine (+1963E), the magic pieces' colours (+139FF), the helm's race extras (+13960). The new sync point and hook made every recording stale: the census at 50adbe0, on
  a copy, re-records all.
- **2026-12-10, last**: Spellbook on the equipment page (`sheet.rs` `spellbook_clicked`, `spell_list`, +13CA5,
  +1369C): the spells' list, its arrows and rows, the switch back; a class that can't cast gets "You are not a
  spellcaster!" in a message box. The list's drawing (+13708) clears DS:1270/1272, so an entry selected and then
  scrolled is taken for an item by Drop (quirk `list_drawing_forgets_entry`, shown by `sheetspellbook`). On the way: the
  pile being built made right in place (+24588), the sheet's opening setting `input_flags` 200h (+12ECF, a game
  loaded from the main menu), and the presentation's current text colour taken from every text drawn. Sessions
  `sheetspells` (from `mainload`'s end, nine spells edited in) and `sheetspellbook` (from `dungeon` 180) match whole,
  338 in scope. Next in item 3: a spell's page from the sheet (+1347C, +16B11), an artifact's description (+19784), a
  potion's by the text engine (+1963E), "Drop what?" (+13C65).
- **2026-12-10, newest before that**: the equipment list's entries after the items (`sheet.rs` `list_entries`, +1BB46,
  +24B6D, +137F1, +13896): a taken job's (a tavern's or a palace's person, a captured one's name and class, an item),
  the main quest's item and the staff pieces, drawn after the items, selected, right-clicked ("This item is needed
  to complete your quest...", "You currently have %d piece(s)..."). Sessions `sheetquest` (from `questtablet`'s tick
  69), `sheetcapture` (`capture` 32), `sheetescort` (`palaceescort` 74), `sheetdeliver` (`palacedeliver` 75) match
  whole, 336 in scope. Next in item 3: an artifact's description (+19784), a potion's by the text engine (+1963E),
  the spellbook button (+13CA5), the other list (+1369C), "Drop what?" (+13C65). The census at 0ba9945 (every
  session recorded again for `artifact_kind`) runs beside the work: its log in the scratchpad.
- **2026-12-10, newer**: a two-handed weapon taking off the shield and a shield the shield or the two-handed weapon
  (`items.rs` `shield_out_of_the_way`, +18FDF, +18E88), and the armour worn on the sheet's figure (`sheet.rs` `piece`,
  `figure_worn`: +13D25's helm without the face, the greaves under the shirt, +138CD's pieces by class and material;
  the level-up's and the attributes' pages draw the pieces too): session `twohanded` (from `dungeon`'s tick 180, the
  class edited to a Knight's and three items in), matching whole, 331 in scope. Left of the figure: a magic piece's
  colours (+139FF) and a plain helm's by the race (+13960), noted. Then a magic item's effect on and off (`items.rs`
  `magic_on`, `take_off_effects`, `status_effects.rs` `status_kept_lowered`: +169B4, +16A5A, +2F1E7), DS:1AA4 mapped
  (`artifact_kind`: a worn artifact's whole kind, so every session's recording is stale until the next census),
  session `magicworn`, 332 in scope; quirks `item_off_attribute_wraps` (shown) and `item_off_status_any_record`.
  Next in item 3: the entries after the items (+13896), an artifact's and a potion's description by the text engine.
  The census at 4b291b0 runs beside the work (task output in the scratchpad log); the next census, at this commit,
  records every session again.
- **2026-12-10, latest**: ranked item 3's arrows and Drop (`sheet.rs`; `notes/systems.md`, the screens of buttons):
  sessions `sheetscroll` (from `cell`'s tick 695) and `sheetdrop` (from `dungeon`'s tick 180), each with eight more
  items by an edit at tick 2, match whole, 328 in scope. Drop's question is `+16229`'s choice box on marble2.cif's
  tiles; its yes removes the item and makes its pile (`Arena::pile_dropped`, +24D11). `sheetdrop`'s walk had the
  left button held as F1 opened the sheet: the original takes its release in the sheet as a click after it, on the
  portrait under Done, and opens the sheet again (quirk `screen_release_clicks`, shown). For it the bar's buttons'
  screens now open as `input_frame` returns, before the rest of move_player and the command keys (`hotkey_screen`,
  `Rest::after_exit`), not at the command keys. Then the list's refusals: the class's ("%ss cannot equip this
  item.", "This item can't be equipped.") and the fit's ("You can only equip one Ring.", `item_fits`' +1915E), session
  `sheetequip` (from `dungeon`'s tick 180), 329 in scope; a message answered in its pass is a picture between ticks
  (`Drawn::Held`). Then the description on a right click (+132C8, +195FA) of a weapon, armour, a magic item and a potion,
  session `sheetdesc`, 330 in scope; a potion's row with its count (+13870). Next in item 3: an artifact's description
  (+19784, the text engine and a message box), a potion's by the text engine, the entries after the items (+13896). The census at 92dc524 was stopped at the background limit about
  halfway, clean but `deathspell`'s known pixel: run the next with the longest timeout. Next: that census, then
  ranked item 3's rest (the description on a right click, the class's messages, two-handed weapons, magic items).
- **2026-12-10, later still**: the census of afe99d4 (324 sessions, counts 3) found one field: `questfiregem`'s
  `flc_over` at tick 18, newly mapped since its last census. The ending clears `pointer_drawn`'s 400h at its last
  instruction (`+1F429`, after the key); the port had it before staff.flc and king.flc, which play with it set. The
  death by a creature's spell and by a status effect: sessions `deathspell` (from `questgrovepiece`'s tick 23) and
  `deathpoison` (from `dungeon`'s tick 180 by a poison's record edited on) match whole, 326 in scope. `+26B14`'s
  `status_release` clears the flags' low byte unconditionally (`+2EC7D`); a death's pass draws the gauges before the
  cinematic only where it ran `input_frame` (`gauges_drawn`). Open: `deathspell` from its tick 1 differs in one pixel
  at tick 2, view state a transplant at `questgrovepiece`'s tick 23 doesn't carry (`notes/systems.md`). Next: the
  census on a copy at the new HEAD, then ranked item 3 (the equipment list).
- **2026-12-10, earlier still**: the collapse from fatigue (`+29024`, `death.rs`; `notes/systems.md`, the player's death):
  sessions `collapse` (from `dungeon`'s tick 180, the fatigue 5: the box, the hour, 165 ticks) and
  `collapsemonsters` (from its tick 440, enemies active: the box, the death) match whole, 324 in scope. The pass draws
  the view's clear before a box after the compass (`Drawn::Clear`). Rrecreate D263: the original's files are read
  after the pass the last tick began (the next tick's sync point or the session's end), where the port's run ends;
  `collapsemonsters`'s death writes the automap in that pass. D263 makes every census count again (`counts` 3), so
  the next `rrc work --run` counts the whole scope. Next: the census on a copy, then `deathspell`, `deathpoison`
  (`+268AF`), then ranked item 3.
- **2026-12-10, later**: ranked item 2's first session, `death` (from `dungeon`'s tick 440 by a scenario: the
  player's health 1, the rat bites), recorded with keys that skip the intro's story (Enter three times, Esc on the
  scroll) and the main menu's Load game of slot 0, matches whole over 45 ticks: the death's cinematic, the intro and
  the main menu after it, the game loaded (`notes/systems.md`, the player's death). What it took: the song name
  FFFFh (`+2FA20`), the key queue emptied at each cinematic (`+0710E`), `pointer_drawn` 400h (`flc_over`: an FLC drawn
  over the buffer), DS:3B07 bit 0 (`first_game_done`), DS:C3B0 (`level_task`), the light at a menu's load, the kept
  clip after `level_entered`, `saveengn_read`'s start (missiles, the renderer's lists, the hit effects), a chunk
  shorter than the EMS window's start, and the presentation's `in_world` reset on the main menu. `mainload` still
  matches whole. `death` is in scope (316). Also written and building: `+2B2EC` (Auriel's Bow, Volendrung; quirk
  `volendrung_chance_from_player`). Then the rest of ranked item 1: sessions `volendrung` (the switch shown),
  `volendrungbreak` (an artifact broken by a blow: its box in DS:102C's font over the weapon's picture),
  `weaponbreak`, `gauntlets`, `weaponclass4d`, `weaponclasscb`, each matching whole, 322 in scope; one more bug
  registered and shown, `class_4d_chance_from_loop` (class 4Dh's chance from `+1921E`'s loop count, not the level).
  Next: ranked item 2's `deathspell`, `deathpoison`, `collapse`;
  Rrecreate: compare the original's files at the session's end when the port plays the trailing pass (an earlier
  recording of `death` had AUTOMAP.64 differ at byte 4612 for it; the one kept doesn't show it).
- **2026-12-10**: the census of `593dc0d` (311 sessions, every recording taken again for `pilfered_cells`): each
  clean in every mapped field. The plan the person asked for is written: `notes/status-2026-12-09.md` (a state per
  roadmap phase) and `notes/roadmap.md`, "The rest, ranked" (the 449 `unported` places by kind, the 208 game paths
  in 18 items, first fighting with a weapon, the player's death, the equipment list's buttons). `lootpotion`'s item
  was a stale mark: `+24E5E` names each item by `+18CC4` (`using::item_name`) into the list's rows (`+24F14`,
  DS:13ED's pointer), after copying it to DS:13DA, which the port keeps none of; the mark is gone and `lootpotion`
  matches whole. Five unshown switches the pilfering sessions' runs executed were tried (`pilfercaught`:
  `checks_read_record_0`, `citizen_release_clears_memory`, `collision_stale_registers`, `person_cuirass_word_overlaps`;
  `free_cell_past_the_map` on all four): none changes what they do. `questtharnsecond`'s frame from tick 4 is a
  transplant's (`notes/systems.md`, Jagar Tharn): left open. Next: the ranked items 1 to 3.
  Then ranked item 1, fighting with a weapon: the player's damage (`+2AEB5`: the weapon's range, the race's bonus, the
  multiplier and its critical blow, gauntlets), the weapon's wear and its breaking, class 0Eh's blow, and a person's
  multiplier (`notes/systems.md`, the player's damage). Three bugs of the original registered and each shown:
  `class_blow_byte_add`, `class_blow_race_from_damage`, `class_blow_flags_misread` (the monster flag read through
  the data segment). Four sessions from `dungeon`'s tick 441 (`weapon`, `weaponcritical`, `weaponclass`,
  `weaponclassraces`), 315 in scope, each matching whole; `questtharn`, `palaceslay` and `pilfercaught` still match.
  Left of item 1 (`notes/roadmap.md`): the rings, a weapon broken, gauntlets and classes 4Dh and CBh by a session, a
  person of class 0Eh's blow. Item 2, the player's death, is written and builds but no session has compared it yet:
  `+26B14` (`death.rs`, from the bite, a spell, a status effect and a zero attribute), the loop over places' cinematic
  (`+00CE1`), the main menu again with its intro (`+010A3`, `+010C9`); quirk `zero_attribute_creatures_when_dead`
  (`+26871`). Session `death` is defined (from `dungeon`'s tick 441, the player's health 1), not recorded nor in scope:
  next, record it, compare it, add the keys that end the cinematic and the intro.
- **2026-12-09, later** (each session compared whole, all matching): four switches shown, 307 sessions in scope, the
  register at 136. `auraharm` (from `questblackgateitem` by edits: a creature of an aura race beside the player)
  shows `aura_own_coordinates`; `riddlenolocks` (`questriddle` with `level_lock_count` 0) shows
  `riddle_right_untaken_without_locks`; `rumorholiday` (`rumors` on day 350, the R at the timer's count 306: the
  General rumor's variant 27, whose `%nhd` reads 8900h astray; the other `%nhd` variants read 0 there, the first
  holiday's day too) shows `holiday_date_read_astray`. `guildsoldout` (the village guild's five magic items bought
  out, then B, S): the S on "PS" runs the magic items' handler, whose empty list's draw runs its rows' loop 65536
  times (`list_rows_none`, registered, its kept path noted not ported) and sends the original astray (it executes
  the spells' table at `+33787`), so no tick follows; `guild_spells_open_magic_items` is shown by a port test.
  `spellmkcancel` (the Spellmaker's attributes' list cancelled) was set aside: Esc there chose row 0 in that run, and
  the kept path reads the panel far past its tables. Finding guildsoldout's crash took a call count by phase, a
  census of ports and a disassembly: Rrecreate D262 has `rrc record` say where a run was when it went on a second
  or more past the last time it reached a sync point (a tick, or a menu's poll its gate passed over): Clockwork keeps
  that time as a record (protocol revision 25). `guildsoldout` says it (in `read_inf`, 4.0 s); a session that ends
  at a menu doesn't.
- **2026-12-09, last**: the census of `c9466e1` (303 sessions): two items, both open: `lootpotion` tick 59 takes the
  body's items' names in its list (`+24E5E`: `+18CC4`, `+24F14`, the presentation's, not ported), and
  `questtharnsecond`'s frame differs at 61 ticks from tick 4 (1414 pixels in 126,53-193,112). Pilfering is ported
  (`notes/systems.md`, "Theft and the crime": DS:0F88 `pilfered_cells` mapped and saved, a building's lock `+040A2`
  and a door's `+28D4E`), its four sessions matching whole and in scope (311); `pilfer_cancel_tests_other_flags`
  shown by `pilferflags`. `pilferopen` found three things: a village house's odd gold roll makes no pile (quirk
  `village_house_gold_odd_dropped`, registered and shown: 137 in the register, 29 unshown), the treasure cap is read
  at each of the level's piles, and a tick's sounds outlast a level entered in it. The new mapped field makes every
  recording stale: the next census records all of them again. Next: those two items, then the plan the person
  approves (a state per roadmap phase, the unported places ranked by how likely play meets them).
- **2026-12-09** (each session compared whole, all matching): 303 sessions in scope; the register at 135, 34 of
  their switches not shown yet. DS:12BC (`loot_kind`) is kept whole and written by every writer the run reaches,
  the services' banner (`+1653F`, the name's width in font_c.dat) among them (`notes/systems.md`, "U, P, C and the
  status line"). Sessions `keystatus` (a key's message on the status line), `stealmagic` (a magic item stolen stays
  in the stock), `lootpotion` (a body's potion stack taken), `usekind` (an item's level read past DS:7F81's four);
  shown with them `steal_magic_stays_in_stock`, `loot_potion_stack_kept`, `item_level_table_overrun`,
  `loot_item_mark_astray`, `carried_armour_plate`. `cureallpaid` (in the scope since 2026-12-26): cure all paid by an edit's
  gold; the clobbered call (`cure_all_counter_clobbered`) lands in `items_sort` and the original stops, so no
  comparison can show that switch. Rrecreate D260: `rrc quirk --unshown` names the sessions whose kept runs executed
  each unshown quirk's place; only the runs `rrc suspects` keeps count, so run `rrc suspects --unlooked` (the
  scope's) after a census to make it whole. The fixes of the switches `questblackgateout` and `questdagothout` reach
  were tried: none changes those runs (`questdagoth` and `questblackgateitem` not yet tried). `loot_item_stale` is
  taken out (the register at 135): `+25264` copies from DS:7033, where `+1D188` left SI, 19 zeros into a free slot,
  which changes nothing (session `lootstale`, `notes/systems.md`); DS:13DA, the item makers' buffer, is read by
  nothing the port has. `lootstale` also found Rrecreate D261: a sample cut off and another started at once are two
  sounds (the level's fanfare while the orc's sound played), so Clockwork's source changed and every recording is
  stale.
- **Where it stands:** `master` pushed to origin (private). 294 sessions in scope. The census of 3883b8a found all
  280 then in scope matching whole; its one work item is a narration's EMS page past its chunks copied into the draw
  buffer (`+2F858`, cell tick 95, questimperial tick 73: frames match, the path is noted as not ported). The last
  commit maps a new field (`formatted`, DS:7979), so every session's recording is stale: the census of HEAD on a copy
  (`rrc work --run --at HEAD`) records and counts them all, and `rrc suspects --unlooked` then looks through the new
  runs. The register (`rrc quirk`) at 136, 44 of their switches not shown by a session yet. Stage 4 (Logic) of 0 to 7.
- **Then** (2026-12-08, later): the save writer wrote ten mapped fields as the transplant carried them (found by
  `hagglesave`: the store left after a counter, then a save); every mapped field in the saved blocks is now saved and
  read back, a test refusing one left out, and two places the save holds are modeled and mapped (`camera_light`,
  `inf_sound_numbers`; `notes/saves.md`). `status_formatted` is 48 bytes, not 49: its 49th is `bar_pointer_shown`
  (the census of 6c173a8 found 70 sessions differing in `formatted` from it). Shown: `store_counter_marks_contact`
  (`hagglesave`, the save's DS:0FE6), `hour_job_message_last_record` (`escortleavesother`, the codes' record by
  an edit), `job_endings_never_freed` (`palaceoldending`, an ending over 100 days old by an edit) and
  `rescue_found_by_number` (`rescuedelsewhere`, the job's palace in another province by an edit). The level's ambient
  sound writes its own number into `inf_sound_numbers` (+02846), now the port's too. Rrecreate D258: a comparison whose saved files differ is kept as not matching, and `--fix` shows a switch
  only against a comparison of the same code (a switch had been taken as shown by a save the changed port no longer
  wrote).
- **Since that census** (each session compared whole and in lockstep, all matching): the ending played live; a
  palace closed for the night (`+040DA`), a closed building's lock by Open's chance (`+04166`, quirk
  `building_open_by_kind`) and its text; the save screen's refusal in a service (`savestore`); a crypt's creatures'
  flats placed as it is entered (`+05160`, `wildcrypt`); and the right button's naming of a faced door (`+28E75`):
  in towns a tavern's, temple's or store's name by its list's entry (`+28F72`, quirk
  `faced_door_past_its_list_count`, shown by a test), the Mages Guild by texture, in the wilderness an inn's or a
  temple's name by the window's seed; each into the status line and an AUTOMAP note (`+23FB3`, skipped when a slot
  holds the same place and name). Sessions `namedstore`, `namedtavern`, `namedtemple`, `namedguild` (from their
  services' exits) and `wildinn`, `wildtemple` (from `wildcrypt` by an edit of the wilderness's cell, `MEM+76C84`).
  DS:7979 (`status_formatted`, 48 bytes) is mapped as `formatted`, written by every writer the port has (F2's
  position, "You see a %s...", the coffer, a key's messages, an item broken, the naming); F2 ported, F3 not. A key's
  message is boxed or put on the status line by DS:12BC (`loot_kind`, kept whole: session `keystatus` shows the
  status line; `notes/systems.md`, "U, P, C and the status line"). Rrecreate D257: a scenario's edit of an allocated segment by its linear address reaches the
  port's field there (the wilderness edit needed it).
- **The main quest:** pieces 1 to 8 taken, the Imperial palace entered with them (`questimperial`), and the quest's
  ending ported (`+24927`, `+1F2C6`; `notes/systems.md`, "The main quest's ending"): `questpalacedown` (from
  `questimperial` tick 97: down the palace's three ways down by edits, to its fourth level) and `questfiregem` (from
  `questpalacedown` tick 100: by edits in the fire gem's room, the gem picked: the ending's three narrated
  cinematics, its last screen, the level back) match whole. Jagar Tharn's fight was stepped over by those edits.
  Found on the way: quirk `ending_win_song_kept_out` (the victory song never heard); the narration's block is the
  draw buffer's memory, so the screen the ending gives back is the second chunk's page with the heap's header over
  row 142 (hook `narration_block_end`; a drawing slip that changes nothing); a cinematic's frames follow the
  driver's own answer to the callback's poll (hook `narration_status`, `+230D9`), no longer a guess from the
  dispatcher's calls, which had played one chunk too many or ended a frame early in the narrated sessions
  (`notes/music.md`, 2026-12-08). Rrecreate D255: `rrc watch` counted alike accesses together across others, which
  made a write look missing.
  Then Jagar Tharn's fight: `questtharn` (from `questpalacedown` tick 100, by edits two cells from his flat, his
  health 10 once woken) matches whole, lockstep too, to his death and the level it gives; it moved the status
  effects' step into the minute's event (`notes/systems.md`, Jagar Tharn), which the census of the next commit
  counts over every session it reaches (rests and journeys step it each minute now). The palace's door with the
  pieces 7 (`questgates`, the gates closed) and 9 (`questwhole`, template 5DDh) match whole. Rrecreate D256: a provenance
  names no model; the port's 348 were rewritten `agent`.
- **Next, in order**, each a session from the last one's end: compared whole (`--transplant 1`) and in lockstep,
  `rrc suspects`, notes, the session added to `rrc.toml`'s scope, a commit, and a census on a copy every few sessions.
  1. The census of HEAD (every recording stale for the new fields): its new differences, then
     `rrc suspects --unlooked`. Then its work items: a special wall walked into (`+0F8BD`, `+0F913`: `wildcrypt`
     tick 21), the narration's EMS page (`+2F858`).
  2. Done: `+1730C`'s boxes that leave the colour as the pass had it (`+24A68`, the loot's; `+23926`, the full
     inventory's) draw in `CURRENT_COLOUR`; `+16739` (too heavy) sets 60h itself. No session reaches the two yet.
  3. Live play (`cinematic_tick`): the ending's cinematics and its last wait now go on live (`ending_from`); the
     pass's rest after the palace's cinematic played live (`+041E4` on) is still noted as not ported (the pass's
     code after the door ran before the cinematic).
- **Toolkit gaps open** (Rrecreate, fixed only while no census on a copy runs: a copy builds against the live
  checkout):
  - a session whose original writes a file after its last tick (AUTOMAP.64 at `questebonpalace`'s first end) has
    its files compared at its last tick only; compare them at the session's end when the port plays the trailing
    pass (`compare.rs`, `changed_files_at(..., last)`). Worked around by a longer session.
  - Closed by D253: `rrc peek` prints a segment or a far pointer as the run's address, `--all` an array's every
    element, and `rrc session edit` keeps its edit when its output's pipe breaks.
- **Ways that worked:**
  - a level read from the game's files before its session: `python3 -I tools/mif.py GAME/NNNNNNNN.MIF [LEVEL]`
    (its levels' INFs, the ways up and down by texture, the flats, TRIG, LOCK) and `python3 -I tools/inf.py
    .rrc/ghidra/ACD.EXE GAME NAME.INF` (the INF decrypted: its textures in order, `*LEVELUP`, `*LEVELDOWN`, `*ITEM`,
    the riddles' texts and answers). GAME is the person's copy (`tools/cloud-setup.sh` prints it). The scripts
    read the person's files and print; what they print is never committed;
  - a walk by Up is held 3 s or more: held 1 s from standing it goes 16 units (6, then 10 a pass), not a cell;
  - the Up and Down keys walk at the speed the mouse's place in its zone gives: with the mouse in the middle zone
    (x 87..234 by y 41..115, the game's; a click's x is twice that) the speed is 0; `{mouse 320 20 0}` (the forward
    zone) before Up, `{mouse 320 140 0}` (the back zone) before Down;
  - a flat is picked up with the weapon away (A): with it ready a click in the view strikes; a click while climbing
    out of a chasm or falling isn't read;
  - a cell's text (a riddle) is found from the view's place, 14 behind the player.
  - a level's map in the run, a session's screen at a tick, moves by edits: the bullets of 2026-12-04 below.

## An earlier session (2026-11-30, the cloud)

- **The census is used differently now** (Rrecreate D242 to D247, the person's plan `docs/plans/census.md`, built in
  this session). An item closes by its own comparison (`rrc compare SESSION --transplant T`), `rrc work done` and a
  commit, with no census. The census runs per batch: when `rrc work done` or `rrc status` says `census    due` (5
  items closed since the last), at a roadmap phase's end and before a stage's gate, as `rrc work --run --at HEAD` in
  the background. It runs on a copy of the port at that commit (the cache's `copies/`), so the work goes on in the
  working copy meanwhile; commit before starting it, since it counts HEAD. It counts 3 sessions at once (`--jobs N`
  to change), keeps a clean census as the session's comparison (`kept`), names the commits that reached a session
  newly differing (`new`), and when it ends takes back its censuses and the session files it recorded (`taken`). The
  whole scope (196 sessions) takes about 22 minutes, plus the recording when the knowledge changed; `rrc work --run
  --all` (comparing too) at a day's end and before a gate. Never record by hand-written loops.
- **The last census** (2026-12-02, on a copy at e5673d7): 209 sessions counted; the work list held the armour
  material's note (the person's, below) and `questgroveout`'s frames in lockstep: `Arena::noon_before` was left out
  of the state's serialization, which lockstep's feed goes through (fixed: serialized; `questgroveout` and
  `questgrove` match in lockstep). The census at 35e4f0a stopped at `questback`: Rrecreate's runtime (a path
  dependency, D234) changed while it ran, and a copy (D247) builds against the live Rrecreate checkout, not a copy of
  it: don't change Rrecreate while a census on a copy runs (a gap of D247's, for the toolkit).
- **Done in this session**, every one matching in every field, frame, sound and saved file:
  - the artifact's contact: ACCEPT (`artifactaccept`), too little gold (`artifactpoor`), met again after a counter
    (`artifactagain`, `artifactagainpaid`: quirk `contact_again_draw_astray`), COUNTER at him (`artifactcounter`,
    `artifactgiveup`: quirk `contact_gives_up_twice`);
  - the map's dungeon: the journey by the world map (`artifactmap`), down its 4 levels (`artifactmapdown`), its chest
    opened (`artifactmapchest`): `+23851` puts the chest, `+23873` and `+1EA80` find the map and name and mark the
    artifact's dungeon (in Morrowind: DS:0FE4 its number, DS:0FE5 the province);
  - the liquid's pages given at a transplant (`[[present]] liquid_pages`, `[[carry]] liquid_pages.read`): the floor's
    background in a dungeon entered from a town (notes/systems.md, "The artifacts").
  - 196 sessions in scope; the register (`rrc quirk`) at 119, 45 of their switches not shown yet; `rrc check` clean.
- **Done since (2026-12-02):** the artifact's dungeon, the errand's end: `artifactout` (up and out of the Hole of
  Skouhoth: a quest dungeon left opens the world map), `artifactjourney` (Morrowind, the Labyrinth of Skous at (148,
  74), its level 0), `artifactlabdown` (its ways down (42, 10), (10, 10), (42, 10); the chest at (48, 12)) and
  `artifactfound` (`+238CB`, `+1EAD8`, `+1EB31`: the Ring of Phynaster made, the errand cleared): each matches whole
  (200 in scope). Quirk `holiday_date_read_astray` registered (120; `%nhd` past day 344, not shown yet). The
  artifacts of armour and weapons (`+201C9`, `+201F2` with the kind asked): `artifactarmour`, `artifactshield`,
  `artifactweapon`; the Oghma Infinium (`+238CB`'s 8Eh, `+12974` with 50 points), `artifactlevel`, quirk
  `artifact_level_draws_by_pointer` (121, shown) (204 in scope). The coffer and the 8Fh artifact used
  (`artifactcoffer`, `artifactkey`; quirk `key_artifact_used_on_day_64`, 122) (206 in scope). A worn artifact used
  (`artifactring`: the sheet's equipment page, the ring worn, U) (207 in scope). An artifact that breaks
  (`artifactbreak`, `%arc`) (208 in scope).
- **Done at the person's word (2026-12-02):** `person_material_level_from_list`'s kept branch is the original's: its
  "level" is the creatures' segment's byte at 5D7Eh + the class's place, which is the level's map in a town or a
  made dungeon (the cells (63, 60) and (64, 60), as `person_portrait_roll_in_map`'s DS:91EE), not the draw buffer
  as the register first said (`rrc watch artifactlabdown MEM+7125E --reads` showed `+1958D` reading the map's 01h
  that `+0299F` filled). Below a MIF level's map it is other memory: noted, not reached.
- **Next:** the roadmap's phase 10 rest (`notes/roadmap.md`): the main quest's fourth piece. `questgroveout` (from
  `questgrovepiece`'s end, the player's health 500 by an edit: the second level's creatures kill a 29 at once; the
  ways up (9, 87) on level 1, (97, 54) on level 0) leaves Elden Grove for the world map, matching whole.
  `questvision4` (from its tick 13: out, Esc twice, "You have gained a level of experience!", the level's screen,
  R C 1 Enter: the vision, DS:0F76 and 0F7A 1) is in scope and matches whole, lockstep too (the first Esc closes
  the map and the same step's next `collide` candidate walks into the way out again: `Rest::leaves`; the map closed
  without a journey reads the level back, `+0A6B5`, with the view's clip again, `+0457C`; the exit puts the kept clip
  back, `+04568`; a pass that stops before the command keys draws no weapon, and one that draws the compass after a
  screen draws the weapon before it; the bar's zones drawn where the mouse was at `mouse_zones`; after the vision the
  sky's step FFFFh and `+22C81`, its colours set again). `questcorinth` (to Corinth by the world map, its mages'
  guild, the favour asked and taken) matches whole: the light tables follow the buffer's file (`Drawn::LightTables`),
  and the noon light Corinth keeps from Elden Grove is quirk `noon_light_kept_past_its_level`. `questagamanus`
  (out of the guild, by the world map to the Temple of Agamanus, its first level) matches whole: a door's way out
  draws two views in its pass, so the water's animation goes on two frames (`ViewStart`'s `before`).
  `questagamdown` (down to the third level) matches whole, and `questriddle` (the riddle before the tablet's vault
  answered, its door opened: `riddle.rs`) too, and `questtablet` (a new level's points spent, the tablet taken), and
  `questagamout` (up the temple's levels and out, by the world map to Corinth): after the level-up screen the map is
  read back at 6D5Eh, not 73DFh, so the portrait's draw wrote another word; the map's segment is now taken from
  hooks (`map_allocated`, `map_read_back`) and mapped (notes/systems.md). `questcorinthnight` (Corinth by night:
  the arrival's text through its file `entercty.$$$`, the guild shut, Jagar Tharn's taunt before a night encounter,
  `encounter_taunted`) and `questtabletgive` (the next morning by edits: the tablet given, 539h, the guild's menu
  after it) match whole. Next: the piece's dungeon (the Halls of Colossus, Elsweyr's location 32). The SB Pro
  mixer's writes are sound events now (Rrecreate D250): the presentation makes the driver's (`sound::mixer_writes`:
  04h the volume `+23C88` gave, its high nibble twice, then 0Eh 0 at the start), and `questriddle --fix
  riddle_door_sound_cell_counter` shows that quirk (tick 23: 04=FF for the original's 22). The start-up's writes
  (the driver's detection and set-up) are the census's to say.
- **Done since (2026-12-03):** the census at 1081617 (218 sessions) said the mixer's writes differed in 37 sessions'
  sound and `encounter_taunted` in 2. Three causes: the ambient sound (+02837) plays at the last active enemy's cell
  (DS:6206, set at +018C2), not the player's (23 sessions' volume; `creatures.rs`); the driver sets the output (0Eh)
  again at each DMA block of a sample, a 64 KB page of physical memory each (14 sessions, 0Eh alone): Rrecreate D251
  leaves out of the comparison a mixer write that changes nothing, each side's mixer seeded with the original's at the
  port's start; the start-up's probes (0Ah 0, 6, 0 by the detection and by the music driver) and the driver's volume
  (04h DDh) are made from power-on (`sound::MIXER_PROBE`, `DRIVER_VOLUME`). DS:12A8..12AE is scratch shared by a
  person's armour count (+26ED6: pieces at 12A8+m, cuirasses as words at 12AB+m, so chain's word reaches 12AD, never
  cleared) and the encounter's taunt (+1A314 clears the word at 12AC): quirk `person_cuirass_word_overlaps` (125 in the
  register), its kept branch reading the taunt's byte (`people.rs`, `armour_class`). 214 sessions' runs no look had gone
  through (the census's recordings) needed `rrc suspects`: Rrecreate D252 looks through them side by side (`rrc suspects
  --unlooked`, 48 minutes, 3 at once); 7 new suspects judged (the PKLITE stub, a load's clear, the automap's far pointer
  at DS:A88E, the armour count's words: `person_cuirass_word_overlaps`).
- **Done since (2026-12-03):** the fourth piece's dungeon, the Halls of Colossus: `questcolossus` (by the world map from
  Corinth), `questcolossusdown`, `questcolossuspiece`, `questcolossusout` (a new level's points; out to the world
  map) and `questvision5` (the map closed by Esc, the fifth vision at a rest's end) match whole, lockstep too. The
  pass that goes on after the way out's map closed draws the weapon after the screen's read back and the zones'
  pointer `input_frame`'s rest put (`Arena::exit_closed`, `bar_pointer`). `questlillandril` (to Lillandril by the
  world map, its mages' guild, the fifth favour asked and taken) matches whole. Next: the fifth favour's dungeon
  (Summerset Isle's location 33), as `questagamanus` did for the fourth.
- **Done since (2026-12-04):** `questmadgod` (to the Temple of the Mad God), `questmadgoddown` (its second level) and
  `questmadgodriddle` (the riddle before the diamond's room, its door, into the room) match whole, lockstep too
  (`notes/systems.md`, the fifth favour's dungeon); then `questmadgoddiamond` (the diamond taken), `questmadgodup`,
  `questmadgodlevel` (a level's points), `questmadgodout` (out, the world map to Lillandril) and `questdiamondgive`
  (the diamond given, the Crystal Tower marked) match whole, lockstep too. Then `questcrystal` (by the world map to the
  Crystal Tower, entered at its MIF's starting level 3), `questcrystalup` (its three ways up to the top) and
  `questcrystalpiece` (the fifth piece taken) match whole, lockstep too (`notes/systems.md`, the fifth piece's
  dungeon); `questcrystalout` (down and out to the world map) and `questvision6` (the vision after the fifth piece)
  too; `questcamlorn` (by the world map to Camlorn, the sixth step at its temple, the Brotherhood of Seth, by day)
  too; `questkhuras`, `questkhurasdown` and `questkhurasmap` (the Mines of Khuras, its second level, Brother
  Barnabus's map taken), `questkhurasout` and `questmapgive` (the map given at Camlorn's temple) too; `questhearts`,
  `questheartsdown`, `questheartsriddle` and `questheartspiece` (the Crypt of Hearts, its riddle, the sixth piece
  taken) too (`notes/systems.md`, the sixth piece's dungeon); `questheartsout` and `questvision7` (out of the crypt,
  the seventh vision), `queststormhold` (the seventh favour asked at Stormhold's temple), `questgemin`,
  `questgemindown` and `questgeminitem` (the Vaults of Gemin, its riddle, the tablet taken) too, with a creature's
  door opening ported (quirk `creature_opens_last_door`) and a pick's reach measured from `moved_position`;
  `questgeminout` and `queststormholdgive` (the tablet given at Stormhold), the Murkwood sessions (its two riddles, a
  chasm, the seventh piece) and `questvision8` (the vision of Dagoth-Ur) too; `questebonheart` (the world map to
  Ebonheart, the eighth step's city) and `questebonvolcano` (Morrowind's volcano on the horizon, quirk
  `volcano_near_never`) too; `questebonpalace` (King Casik's favour), `questblackgate` and `questblackgatedown`
  (Black Gate, its riddle) too. Next: the hammer taken at (91, 117) on Black Gate's second level, out and given at
  Ebonheart's palace, then the eighth piece, Dagoth-Ur (Morrowind's fire mountain), and the quest's end the port
  doesn't have yet (`+24927`: `+1F2C6`). An
  inputs file's comment edited after `rrc suspects` makes its session unlooked again: write the comments first.
- **A level's map in a run** (2026-12-04): `level_map_segment` holds the run's segment (its bytes 5E 6D are 6D5Eh);
  read the map with `rrc peek S --tick N @6D5E:0000 --len 32768` (D220: `@` for the run's addresses; without it a
  segment is Ghidra's, which counts from 1000h while the run loads ACD.EXE at 118h), or from the trace's
  `*level_map_segment` item; 128 words a row, a cell's word at (y × 128 + x) × 2. The segment is each level's own
  (the Mad God's second level: DF73h); the trace's item follows it.
- **Ways that worked:** a session's moves made by edits (a cell before a door or a way down, facing it: angle 0 is
  +y, 256 is -y), clicks as `{mouse x y 0}` then `{click x y}` a second later (x doubled); what happens after the last
  tick is in the trace's end record (`frames`: decode the pictures to see a box waiting for a click); a census starts
  at tick 1, so a session must start in play (not inside a box or a screen).

## Where the work runs, and what the last session left (2026-11-25, the cloud)

- Since Rrecreate D221 (the person's call) the port's work runs in a Claude Code cloud session: `notes/cloud.md` (its
  setup, what it costs); the person's PC keeps their plays. No session talks to another: this file, `rrc status`, the
  card and the journal (`work/`, committed with the port since Rrecreate D222) are the handover. One writer at a
  time; pull before starting, push before stopping.
- The first cloud session (2026-11-24 and 25): `tools/cloud-setup.sh` (it stopped at unzip's warning on the archive's
  backslashes: fixed), `rrc analyze` (42 s), `rrc work --run` from an empty machine (the 107 recorded in 21 minutes,
  counted in 16: every mapped field of every session matches), `rrc progress` (38 minutes, all 107). Rrecreate's
  `d221-cloud` checked and put on its `main`; D222 (the card and the journal committed: the PC's open card had stayed
  in that machine's `.rrc/`) and D223 (a `[[present]]` item through a pointer). The PC's card (a weapon's picture)
  was taken again from this file and closed.
- Done in it, each with its census (every field of the 107 matching after each): the corpse in a door's cell
  (`+02858`), the sky's colours from DS:43C0's block (`sky_block`, the presentation's through `sky_colour_segment`),
  `+0E5C9` said to be the presentation's sky, a flat's reflection (`+0E37F`) and the flats' height as `text_blink`,
  the game speed's wait (quirk `speed_wait_one_short`, shown on keys), a house's people taken out (`+050B9`), a
  list's texts from the right (`+09370`); then the services' lists: `+32072`'s row codes (9 and three digits a
  column's x, 0Ah, 0Dh, 8; quirk `list_row_colour_stack`, shown by a test), the store's weapons', armour's and
  selling lists (`popup3`/`popup4`/`newpop.img`, their rows by DS:86BD and DS:86DD), the guild's potions and
  inventory lists, the tavern's rooms (its title), the gold shown in the bar at the guild's buy and a room's, the bar
  put back at `+17900` after each list, the days' and the potions' questions in the bar.
- Then the haggle's texts (`+19960`, `+19D3D`, `store::offer_text`): `negotbut.img` and, at a price of 1, `yesno.img`;
  the text of the kind's file (DH 1 `EQUIP.DAT`, 2 `MUGUILD.DAT`, 3 `TAVERN.DAT`, 4 `SELLING.DAT`, 5 and 6
  `ARTFACT1/2.DAT` through the text engine) at situation × 15 + 3 × (the margin over 20, rounded up, less 1) + a draw
  of 3, its `%n`, `%i`, `%mm` filled (`+19E31`), broken at 60; the deal's (situation 1, `+19F1E`); the bar put back at
  `+167C8`'s end. Done for the store's buying and selling (buy and sell match every frame to their ends) and the
  guild's potions; left: the guild's magic items (their names by hand through `+27D20`'s handlers, DS:7056) and the
  tavern's room (`+1DA8E` makes the keeper's name twice, the second with what the first left in AL and EBX: read a
  run before porting it).
- Then, by the work list (each counted over all 107, every field matching, frames differing in 34): the cap's
  texture past the level's (the page frame's EMS context kept, `view::Painter::mapped`; `notes/view.md`, "The page
  frame's context"); the creatures' DFAs no file has (their `flat_frames` byte read by nothing: changes nothing); a
  town's snow (`+11EE9` reads the weather and its flats' kinds past the map: quirk `snow_flats_read_past_the_map`,
  `town_flat_kinds` named and mapped); a level's setup marking the enemies as monsters' (`+1A452`, `+25CA0`); a
  tavern's visit clearing the rooms' files past their time (`+1D9F1`); a door's entry in the town's lists (the block's
  first when not found, not DS:0000; quirk `door_past_its_list_count`); the view cleared after a cinematic
  (`+04EFD`); the template codes `%di` (`+2DE8F`), `%nh` and `%nhd` (`+2E2F1`, `+2E30E`, with `+2EB3C` whole:
  `places::next_holiday`) and `%n` for a citizen (`+2E211`); the INF the wilderness was left with (`wild_inf`, DS:3895,
  named and mapped). Rrecreate D228 on the way: `rrc peek` and `watch` read a datum named `u32` without a size as 2
  bytes (`game_minutes` showed 490Ch for 5490Ch). 22 items left.
- Then by the frames: the citizens' colours (`view::citizen_light`: the hook world_setup puts at DS:CD5A, `+292D8`,
  `+29324`, `+29439`) and a talk's first tick keeping the screen (the pass stops after the compass): frames differ in
  30 sessions (34 before; door, streets, rumors and talk now match in every frame).
- Then a building's first frame (shop's, tavern's and temple's tick 11; `notes/view.md`, "A building's first
  frame"): the door's fade is `+16EF6` (buffer and screen cleared: `Drawn::Darkened`); the tables keep the walls'
  height of their build (a level's load builds them with 100, before the INF's 120); the first view takes its pass's
  near lights; the greeting's box is drawn after the view and before the weapon, centred on the view's clip, the
  compass's place marked among the records (`Drawn::Compass`). The three match in every field, frame, picture
  between ticks and sound to their ends. Then the room's file read at a town tavern's door (`+1D988`); a wilderness
  tavern's door names it from the town's list, which doesn't hold the door: left noted.
- Then by the frames (each with its census, every field of the 107 matching): exit's first town view fogged by its
  own sky task (the task's flags, `notes/view.md`); Detect Magic's price in the bar (`+1C4D4`) and its message boxes;
  the companions' faces each pass (`+297E0`, `interface::party_faces`); the level-up's (the compass before a screen
  opened after it, its box on the view's clip, MAP2 kept with the level written away); the guild's magic items (their
  names by hand, `using::magic_item_name`, list and haggle); the loot lists' rows and picture (a pile's names,
  `+24482`; a body's, `+24E5E`; `newpop.img`); the services' bar editors (`Arena::bar_editor`: the cursor and the
  digits); the tavern room's haggle (`+1DA8E` names its keeper with `+1214B`'s leftovers: an error that changes
  nothing the game does, reproduced); the liquid's animation as the EMS pages hold it (`LiquidPages`: recoloured
  at a light step, `+002F2`); the snow's flakes per pass; the horizon's terrain count mapped (DS:42B9) and its
  pictures made again after a transplant. Frames or sound differ in 13 sessions (30 before); `rrc status --all`
  lists them, `rrc work --lines 40` gives the first (`screen`). The census counts the frames: no `rrc progress` is
  needed for them.
- Then: the view lit by the flags and near lights it saw (`view_world`, `view_near_lights`), and an exit wall's
  work before input_frame's end (`after_input_frame`). Frames differ in 11 sessions.
- Open: the census's first frame item is questgrovepiece's tick 15 in lockstep (`rrc compare questgrovepiece
  --lockstep`): the port draws no view there (black), while run free (`--transplant 1`) it matches to tick 23. The
  lockstep gives the original's mapped state before each pass; at tick 15 (the stairs' pass) the scene's
  `view_camera` already has the place after the stairs. Read how the lockstep gives the state and what of the
  presentation's own it keeps (D124), before changing the port for it.
- Then (2026-11-26): the vision's screen after it (the screen its last cinematic kept, read back: `shown_in_pass`;
  quirk `first_vision_part_level_one`), the keeper's quest boxes over the view, and DS:137F mapped
  (`town.service`): `vision`, `questno`, `queststep` match whole; frames differ in 8 sessions (questgrovepiece,
  questwhere, store, questpalace, questweb, savetown, savewild, whereis).
- A new outside source (the person's, 2026-11-26): Jwlar's video essay "TES I: Arena - A Complete Retrospective"
  (`sources.toml` `jwlar-retrospective`, its digest `notes/sources/jwlar-retrospective.md`): versions and patches, the
  rolls, monsters, services (the blessing, drinks), the wilderness, jobs, artefacts and the main quest; the leads it
  gives for the code to confirm are marked in its digest (the spellmaker's cost, the blessing, drinks, the quest's
  items). `rrc` prints its lines where they match.
- Then (2026-11-26, later): Rrecreate D229, the census counts the pictures between ticks (`pictures` in `rrc work`);
  the drawing clip modelled (`clip`, `clip_kept`: `notes/systems.md`, "The drawing clip"; `savetown`, `savewild`,
  `questwhere`, `whereis` match whole); the pictures between ticks of 11 sessions made the original's (`notes/systems.md`,
  "The pictures between ticks": a gate's clear, the world map's end from a dungeon, the destination's message, the
  compass among the pass's records, nested templates unbroken, a work rumor's `%ds` and `%di`); the horizon's EMS
  room (`horizon_cloud_count` mapped: the clouds that don't fit are skipped) and the sky's dither the original holds
  (`sky_dither_file`, DS:3C89, mapped): `questweb` and `questpalace` match whole (`notes/view.md`).
- Then (2026-11-27): the horizon's own pictures kept over lockstep's per-pass transplants (a failed remake noted
  once); questgrovepiece's frames (the level drawn before the stairs serialized, so lockstep's feed keeps it:
  Rrecreate D230 has `rrc check` refuse fields left out of the serialization; a blended creature's light tables,
  `Drawn::BlendColours`, and the block's 16th table given); the store's row 0 (the planes' tables kept as their
  memory holds them, both blocks given at a transplant). Every mapped field, frame, picture between ticks and sound
  of the 107 sessions matches, in lockstep and run free.
- Then a load's rest (`+2631B`): the status records' segments (`+2F11C`), the location in a town (`+15428`), STATES
  (`+29C5C`), a building's song (`+264EF`); the rest said in `read_slot` to change nothing the port keeps.
- Then the weight against the strength's limit (`+166D9`, `+166D5`: buying, a body's and a pile's taking), its
  quirk `encumbrance_byte_wraps` registered and shown, and three scenario sessions on `buy`'s inputs (`heavy`,
  `heavier`, `tooheavy`, in the scope: 110 sessions, all matching whole).
- Then the files (Rrecreate D231 to D234): a comparison and a census compare the files the port saves with the
  original's; `mapping.toml`'s `[[file]]` leaves out, with why, what holds no state the port keeps (the screens and
  the level written away while a screen is over the view, the sheet's pictures, a save's parts never read back, the
  arrival's text, the vision's EMS); the job's logbook entry, the room's file (at the tavern's close and after a
  rest in the room) and the automap's entry as the game menu opens written as the original does; the runtime saves
  and deletes as DOS does (any case; a missing file's deletion fails); the runtime is part of the port's
  fingerprint. Every session's files are the original's but cell's AUTOMAP file (the new file's filler, `+0356C`).
- Then (2026-11-27, a second cloud session, `notes/cloud.md`'s setup fixed for a session branch without upstream; the
  person confirmed pushing to `master` and Rrecreate's `main` for every cloud session, `RULES.md`): the work list's
  items, each counted over all 110, every field still matching in lockstep and run free:
  - a new AUTOMAP file (`+0356C`) is the machine's first 64 KB (quirk `automap_new_file_low_memory`, shown on cell's
    files): hook `automap_low_memory` keeps it (Rrecreate D235, a hook keeps memory; and two toolkit fixes: a hook
    added makes recordings stale, a fix that changes only a file is shown by it). Every session's files now match.
  - the horizon's pictures at a transplant: given to the presentation (`[[present]]` over EMS context 0Eh and the
    records, `notes/view.md`).
  - a flat clicked (`+1F73C`): the keeper's, the water's and a town's item flats as the original takes them.
  - the piles let go (`+244C9`), from a journey's way out and from `+044BD`, which the port had left out silently.
  - a free cell past the map (`+026DC`): hooks `past_map_wall` and `past_map_floor` give the words the original read.
  - the piles marked 1 placed as the sheet closes (`+24D69`).
- Then (2026-11-27, the same cloud session, later): the sheet's entries after the items (none: no note; a taken job,
  the quest's item or a staff piece still noted) and its files (the mapping's `[[file]]` reasons, as at the creation);
  the tavern's drinks (`drink`) and rumors (`tavernrumor`), the temple's cure (`cureall`, hook `cure_all_price`); the
  effect's text on a pass a screen closes into; `bless2`. Bugs registered: `drink_effect_by_tolerance`,
  `drinks_beer_listed_again`, `cure_all_priced_by_row`, `cure_all_counter_clobbered` (72 in all). `rrc suspects` looked
  through every session (no new findings); `--fix` tried on the sessions that reach each unshown switch: ten shown, 32
  left (each wants its bug's condition: `drinks_beer_listed_again` a tavern whose seed draws Beer, in another town).
- Then (2026-11-27, a third cloud session): the store's Repair (`+1DFEC`, `core/src/repair.rs`, `notes/systems.md`
  "Repair"): new jobs, their terms and the three counter questions with the gold or the days typed, a job not ready,
  one taken back, the inventory full; seven sessions (`repair`, `repairwait`, `repairback`, `repairlong`,
  `repairgold`, `repairfull`, `repairdear`; 124 in the scope), all matching whole, files included. Four bugs
  registered and each shown by a session: `repair_ready_minutes_wrap` (the days' minutes in a word: the uesp's cheap
  repairing), `repair_terms_low_words`, `repair_typed_kept_on_asking`, `repair_pickup_weighed_when_full` (75 in
  all, 46 shown).
  On the way: the bar's editor sits on the line after its question (`bar_editor` takes the lines), and the store's
  buying checks the gold before the weight as the original does (+21251).
- Then theft (`core/src/theft.rs`, `notes/systems.md` "Theft and the crime"): the store's sTeal and the tavern's Sneak into
  a Room, their success, their failure and the crime begun (the people gone, the house emptied, `crime_timer` and
  `crime_call` mapped; the guards' call itself, `+03F0C` with `+14D00`'s human creatures, noted, as `steal` ends before
  it); five sessions (`steal`, `stealok`, `stealaway`, `sneak`, `sneakin`: 130 in the scope, all matching whole, the
  seeds set by scenario edits to choose the rolls); three bugs registered (`theft_escape_by_box_register`, shown by
  two; `steal_magic_stays_in_stock`, which wants a store of level 7 or more; `sneak_room_hours_from_end`, shown);
  `repairedit` shows `editor_insert_keeps_zero`. 78 registered, 49 shown.
- Then the haggle's counter offers (`core/src/haggle.rs`, `notes/systems.md` "The haggle"): the store's buying and
  selling, the guild's potions and magic items, the tavern's room; seven sessions (`haggle` to `haggle4`,
  `potionhaggle`, `roomhaggle`, `sellhaggle`; 137 in the scope), all matching whole; `haggle_offer_low_word`
  registered and shown (79 registered, 50 shown).
- Then people (`core/src/people.rs`, `notes/systems.md` "People"): a person's record (`+14F05`), the crime's guards
  (`+14D00`), a person's animation and blow; `stealcall` (138 in the scope) matches whole through the guards' first
  blow. Four bugs registered on the way, three shown: `person_portrait_roll_in_map` (a draw with DS on the creatures'
  segment reads and writes the level's map), `people_shield_flag_past_record`, `person_race_flag_in_record`,
  `person_level_zero_class_rolled` (83 in all, 53 shown).
- Then the people's pictures (`+26C83`'s names, `+01AF9`) and a person in the renderer's lists (`+01B93`: walking as
  any actor, attacking by layers in DS:627C's list); `stealseen` (139 in the scope) matches whole through the guards'
  walk and attack. `person_cuirass_word_overlaps` registered (84, 53 shown).
- Then the digital driver (`+2FD54`, the work list's first): a session from power-on without it (`nodigital`, its own
  `--args`: Rrecreate's `--clockwork` now keeps a quoted value whole) showed what depends on it: no sample plays (the
  presentation's sound now asks for a driver named), the music driver loads where it would have been (its variables
  now mapped through the game's pointer to it, `music_driver_memory`, and `song_state`: Rrecreate D236; the service's
  hook moved to AIL's call of its timers, +105E6), and the planes' tables' rows past a build (each build recorded
  with its rows' count and applied in order, the blocks' allocation among them through two hooks keeping the heap's
  memory; the main menu's load's own build, `+0A49C`, which overruns the floor's block into the ceiling's heap header:
  `notes/view.md`, "The planes' tables' memory").
- Then the provinces' map scrolled in (`+17498`, `notes/startup.md`): the work list is empty, cell matches whole with its
  steps among the pictures between ticks.
- Then the mages' guild's Steal (`+1C56A`) and the people a level's flats or an encounter make (`+1A553`, its gold and
  arms), the casters among them casting from afar (`+01EFD`): `guildsteal`, `guildstealm`, `guildcaught` (143 in the
  scope) match whole; `person_material_level_from_list` registered (85).
- Then the mages' guild's spells bought (`guild_spells` +1CB2A; notes/systems.md, "The mages' guild"): the list, a
  spell's page drawn from `spellmkr.txt` (sync point `spell_page_wait`, MENU.$$$ the presentation's), Buy through
  the potions' haggle: `guildspell`, `guildspellhol` (the holiday, a spell known), `guildspellfull` (a full book)
  match whole (146 in the scope); five quirks registered (90): `guild_spell_page_leaks` (shown by a port test: the
  port has no heap), `guild_spell_holiday_price_base`, `guild_spell_bought_again`, `guild_spells_past_book`, and
  `guild_stock_terms_left` (a stock read back within a day keeps the last writer's DS:13CC and margins; since
  2026-12-25 DS:13CC is the mapped `scratch_level`, each of its 21 writers ported, and `guildagain` shows the switch).
- Then the Spellmaker (`guild_spellmaker` +1C14D, `core/src/spellmaker.rs`; notes/systems.md, "The mages' guild"): its
  screen, the name, the effects (their lists, the panels with their figures, links and switches, the 17 cost kinds),
  Edit Effects, the target, the element, New and Buy (the own record, the book, SPELLS written): `spellmaker`,
  `spellmkname`, `spellmkdmg`, `spellmkbuy`, `spellmkedit`, `spellmklight` match whole (155 in the scope). The
  presentation draws no compass after a picked screen (a service) closes, and its PaletteBack keeps the screen kept.
  Lists move by held keys every poll: sessions click rows (twice), and scroll by the bar (a place, not a hold).
  `spellmkcost` shows `spellmaker_cost_word` (three effects, two at their most, the widest target), `spellmkfx`
  `spellmaker_least_target_none` (Cure, then Transfer: the target FFh), `spellmkfull`
  `spellmaker_spells_past_book` (a Buy into a full book). Lists' rows are 9 high (DS:102C's font): row n at y 33 +
  9n + 4. Quirks left to show:
  `spellmaker_least_target_index` (Destroy added into a freed second slot with the third's first figure 4 or more),
  `spellmaker_flags_by_slot` (Light's switch in a later slot writes an effect's byte: the page then shows a garbage
  effect), `spellmaker_attribute_cancel` (noted as not ported where kept).
- Then the palaces' jobs (`core/src/jobs.rs`; notes/systems.md, "A palace's job made"): the day's jobs make one by a
  draw under the level, its record (`+1ADA2`) and kind 6 (a monster slain in its lair: its monster, last minute and
  reward); the other kinds noted not ported. `palacejob` (a level 20 player into the village) matches whole (156 in
  the scope) and shows `job_journey_place_low_bits`; `job_place_kind_off_by_one` shown by a test (`jobs::tests`). The ruler's offer (`core/src/ruler.rs`:
  the question 0Eh, the offer, the lair named and its dungeon marked on the province's map, `+27B7A`; codes `%mn`,
  `%mt`, `%tq`, `%qc`; DS:193D kept as `destination_province`) matches in `palaceoffer`, which
  shows `job_offer_days_kind_from_name`; a job's kind is the BIOS clock's at the town's entry (one count another
  kind: `palaceoffer`'s Travel was moved 137 counts for a kind 6). `palacelair` (to the lair by the world map, its first level)
  and `palacelast` (its last level: the Lich put, "You sense...") match. `palaceslay` (the Lich slain
  by bare hands) matches whole (a missile's listing keeps the cell it was listed at). `palacedone` (the job done at
  the palace: its reward, its text, DS:0F3E and DS:8A56 kept, the copy loaded with a game) matches whole. A job
  ended past its time (notes/systems.md, "A palace's job ended": the hour's `+1B228`, `+1B3A5`, the day's `+1B42E`,
  the ruler's text `+1AA18`; DS:0A7E mapped and saved) matches whole in `palaceend` and `palacefull` (163 in the
  scope), which shows `job_endings_full_seventh`; DS:191E, the province whose record was read last, is mapped as
  `province_loaded` (notes/systems.md, "The province's record read last"), with the quirks
  `job_ended_province_record_left`, `nearest_place_imperial_as_province_0`, `job_endings_never_freed` and
  `palace_escort_warning_inverted` (no session yet). Kind 0 (delivered to another town, `+1ADF7`) is made and offered
  in `palacedeliver` (164 in the scope; quirks `job_other_town_grid_left`, `faction_codes_write_segment_3276`). Delivered at
  Southpoint's mages' guild in `palacegoes`, `palaceguild` and `palacedelivered` (167 in the scope; a town entered sets
  a taken job's building, `+046D8`); kind 3's making (`+1B03E`) is ported, and its offer and the escort's joining in `palaceescort` (168 in the
  scope); a quest's encounter (`+1A083`, DS:1404 kept as `quest_countdown`) is ported but no session reaches one.
  Kinds 1, 4 and 5 are made and offered (`palacefetch`, `palacecapture`, `palacerescue`: the jobs' seed is the BIOS
  count at the town's entry; a Travel a count, 55 ms, apart gives another kind). DS:0F72, the record the codes take a
  job's from, is kept (`jobs.record`, mapped and saved; notes/systems.md, "The codes' job"), with the hour's message's
  quirk `hour_job_message_last_record`. A rescue (kind 5): its crypt (`rescuelair`), its last level with the one to
  rescue beside the job's monster (`rescuelast`), and the one found by a click (`rescued`, the player's health 500:
  the Vampire kills a 29) match whole (quirk `rescue_found_by_number`; a woken
  creature's loot item `+2522F` with `loot_item_mark_astray`). A capture (kind 4): its fortress
  (`capturelair`), its last level (`capturelast`) and its person beaten into the party (`capture`, from
  `capturelast`'s tick 13: `+2B1ED`'s box over the weapon's picture in DS:9288's colour, the presentation's
  `text_colour`; a creature's spell on itself `+29E93`; a place's armour whole, `+1945C`) match whole. Both brought
  back and paid (`rescuedone`, `capturedone`, by edits from the offers' ends; Rrecreate D241) match whole; a fetch's
  first visit and end (`fetchvisit`) and an escort's end (`escortdone`) by edits at Eldenroot's palace too; a kept
  job's rumor (`rumorkept`: the talk had read DS:0F3E from the carried bytes) (183 in the scope). Every palace job's
  kind is made, offered and ended. Left of the jobs: the journeys to another town's building for a fetch or an escort
  (the same paths as `palacegoes` and `palaceguild`), the equipment list's job entries (`+1BB46`, sheet.rs), the
  palace's job rumor (`+1FD37`: C4h, C5h + its kind) and the main quest's rumor (`+1FDE3`).
- The artifacts (notes/systems.md, "The artifacts", `core/src/artifacts.rs`): the rumor sets one up and tells its contact
  (`artifactrumor`), the contact's tavern entered (`artifacttavern`), the contact met at the keeper, his offer in the
  bar's pages and REJECT (`artifactcontact`), and ACCEPT: the price paid, the deal's pages, the map's dungeon named,
  logged and marked (`artifactaccept`), too little gold for it (`artifactpoor`), the contact met again after that
  (`+1E959`: `artifactagain` NO, `artifactagainpaid` YES; its draw's quirk `contact_again_draw_astray`), all matching
  whole, the logbook too; COUNTER at the contact (`artifactcounter`, `artifactgiveup`: quirk
  `contact_gives_up_twice`); the map's dungeon reached, walked down and its chest opened (`artifactmap`,
  `artifactmapdown`, `artifactmapchest`: the artifact's dungeon named and marked in Morrowind) (196 in the scope).
  Next: the artifact's dungeon (DS:0FE5 and DS:0FE4: `+238CB`, the artifact given, `+1EC56` with 8Eh, 1FAh's text,
  `+12974`; else `+177F1` and `+1EAD8`: the artifact made, `+1EB31`, and given).
- Next: those sessions, Designate as Non-Target's `%b` without its bit (the original's sprintf takes "% c"), a job's
  artifact at the smith `+26F41`, the unshown switches, and the roadmap's phases left (`notes/roadmap.md`). Not looked at: `+1730C` in a building fills DS:902E's
  16 KB with 15h after the box (what reads it).
- `rrc peek` reads a plain SEG:OFF in the analysis's frame (the image at 1000h): a run's own segment address is
  `@SEG:OFF` (D220); the image itself sits at MEM+01180 in Clockwork's runs.
- The Windows packages: `notes/releases.md` says how both are made, checked and published. The port to play is
  `arena.exe` alone (Rrecreate D226, the person's): it finds the game, unpacks ACD.EXE itself and starts from
  power-on by `standalone.json`, which `rrc standalone` writes again whenever the mapping changes (`rrc check`
  refuses it behind). A GitHub release waits on a `windows-*` tag the person pushes.
- The recordings' `identity` lines differ from the PC's, the traces don't: Clockwork's source hash takes the
  compiler's version (the cloud's rustc 1.97.0), so on the PC the next `rrc record`, or a play from a session's tick,
  runs the sessions again.
- `rrc suspects` has looked through 8 sessions' runs on this machine: every `rrc work --run` counts all 107 (16
  minutes). `rrc suspects --unlooked` took about a minute a session here (buy 114 s), so it was stopped; run it when a
  stretch of small changes would use the time back.

## The person's direction

- The goal is the toolkit (Rrecreate D70). Since 2026-11-20 Arena is ported whole, before M7, as the test of the
  toolkit in full (Rrecreate D214, the person's): from power-on through the game the person plays, matched and
  playable. Each gap Arena shows is still fixed in the toolkit as a general feature (a decision, tests, docs), never
  as an Arena-only trick.
- The person's plays (`rrc play`, the playbook's "Playing alongside") find what no script reaches: read each play's
  census and `follow.log` (`.rrc/play/NAME/`), work its items from transplants with `--to` and from short sessions
  cut from its ticks, follow it again after the port changes (`--resume`; `--other-build` after Clockwork changes),
  and commit it (rules 15 to 17). The plays so far are `sessions/live-*` (2026-11-18 and 19; `live-20261119-1236`
  is the 15-minute one, from power-on past the first dungeon).
- The scope is the short sessions (`rrc scope`, 2026-11-20, rule 17), the 58 of the two dungeons and `exit`: `rrc
  work --run` counts each in lockstep (about half an hour for them all). The plays stay out until their census is the
  work list.
- What is checked after a change (Rrecreate D219, the person's, 2026-11-23): `rrc work --run` records what the
  knowledge left stale, then counts only the sessions the change reaches (by what their runs executed: keep `rrc
  suspects` current for each session) and the core ones (`rrc scope --core`: cell, mainload, streets, store, crypt,
  journey, saveload, hit-6); `rrc work --run --all` before a stage's gate is taken as held and at the end of a day's
  work. Never record by hand-written loops.
- How the census is used since 2026-11-30 (Rrecreate D242 to D247, the person's plan `docs/plans/census.md`): an item
  closes by its own comparison, `rrc work done` and a commit, with no census; the census runs per batch, when `rrc
  work done` or `rrc status` says `census    due` (5 items closed since the last), at a roadmap phase's end and before
  a gate, as `rrc work --run --at HEAD` in the background on a copy of the port at the last commit, while the next item
  goes on here; it counts 3 sessions at once, and a clean census stands for its comparison, so the whole scope is
  about 22 minutes (measured: 6.7 s a session counted, 7.7 s compared). A `new` line names the commits since a
  session's last census that reached a difference new to it: that item comes back first.
- The whole game is ported by `notes/roadmap.md`'s phases, broad first. Phases 1 to 3 began 2026-11-20: the start
  dungeon left, the village Neugrad Watch made and entered, its citizens and its light, a house locked, a store
  entered and left, the streets walked (`exit`, `door`, `shop`, `shopout`, `streets` match; `notes/systems.md`, "The
  game's loop over places"). Phase 7, the wilderness (`notes/systems.md`, "The wilderness"): `gate` (the village left
  by its gate), `wild` (walked) and `wildedge` (the window moved a chunk north by an edit) match in every field. Phase
  9, made dungeons (`core/src/made.rs`): `crypt` (a wilderness dungeon's door clicked) matches but `view.flat_look`;
  its treasure (`core/src/making.rs`: +24330, the item makers) matches. Phase 5 began (`core/src/store.rs`): `store` (the
  keeper clicked, MENU OPTIONS), `buy` (B, Weapon, the Dagger, YES, YES: 1 gp) and `sell` (the shortsword for 3)
  match; the stock is drawn and kept in its `eq` file. Phase 6: `levelup` (the first new level, its screen, points
  spent, Done) matches; loot (`core/src/loot.rs`): a body (`t-8`, `t-53`) and a pile (`pile`) match. Phase 3: `tavern`
  (a tavern entered) matches; inside, the keeper first offers a job (quests, phase 10).
- Done since (2026-11-21): the town's lists (`+157FF`), the day's jobs (`+1AC98`, saved and cleared as the original
  does), the tavern (`core/src/tavern.rs`: the keeper's job offered, refused or taken; MENU OPTIONS; a room rented,
  `room`; rested in, `roomrest`), the temple (`core/src/temple.rs`: `temple`, `heal2`; the blessing), loot (`pile`, the
  bodies). The job offer's Yes or No box's text is filled by the codes engine since 2026-11-22 (`core/src/codes.rs`):
  `offer` and `room` match in every field.
- Done too (2026-11-21): the world map and the journey (`core/src/worldmap.rs`, `core/src/journey.rs`: `journey` and
  `journey2` match to their end; `notes/systems.md`, "The world map and the journey"), and the days' events
  (`core/src/days.rs`), the holiday told and the arrival's text (`journey` extended into Falcrenth: it matches to tick
  16; at 17, the new town's first pass, `actors[0].frame` differs, the next item there).
- Done (2026-11-21, later): `map2` mapped (every scope session recorded again), the world loop left past its sync
  point (+0A453: `journey` matches to its end), the mages' guild (`core/src/guild.rs`; notes/systems.md, "The mages'
  guild": its menu, stock, potions, magic items, Detect Magic; sessions `guildin`, `guild`, `potion`, `magic`,
  `identify`).
- Done (2026-11-21, later still): the citizens' talk (`core/src/talk.rs`: `npc_click` +1F70E, ASK ABOUT's Who are you?,
  Where is... and Rumors; sessions `talk`, `whereis`, `rumors`), the people drawn and picked in the view (+0C1D0),
  the template codes' state effects (`template.rs`: the trie, the four nesting handlers), the town's lists made
  again after a transplant outdoors.
- Done (2026-11-21, last): saving and loading in a town and the wilderness (`savetown`, `savewild` match); the main
  quest's vision at a rest's end (`rest.rs` `vision`, the cinematic player given its FLC: `cinematic_of`; session
  `vision`, from `wild` at level 1 by an edit); the main quest's row in a citizen's Where is... (`talk.rs`
  `quest_place`, +1EED3; session `questwhere`, the vision marked seen by edits of DS:0F76 and 0F7A at tick 1: the
  player's block is carried, `saved.engine`, so an edit after the transplant's tick doesn't reach the port).
- Done (2026-11-21, after): the main quest's step at its guild (`core/src/quest.rs`; notes/systems.md, "The main
  quest": +1EED3 and +1EFBF, the favour's pages and Y or N, the logbook's entry +27E3A, the dungeon marked in
  CITYDATA +27B7A; sessions `queststep`, `questno`; quirk `quest_step_run_twice_at_keeper` shown); the quest's
  bytes mapped (`main_quest`, every scope session recorded again); a choice box's font its caller's; `%pcn`;
  a journey to a dungeon's location (+1544C) and a kind 2 place entered (+00EA9), not yet run by a session.
- Done (2026-11-21, later): the journey to the favour's dungeon (`questtravel`, from `queststep`'s end: it
  matches to its end inside the Fortress of Ice); DS:0F7C and 0F7E as a building is left; the region loop's close.
- Done (2026-11-21, later still): the favour's tablet taken in the Fortress of Ice (`questitem`: the stairs'
  level change now ported whole, +044D7; the quest dungeons' STATES.NN; the item, +248E6).
- Done (2026-11-22): out of the Fortress of Ice to Winterhold (`questback`: the world map from a quest dungeon's
  way out, input_frame paused and resumed around it; the snow's flakes and their draws; a coastal wilderness's
  water, quirk `wild_coast_written_below_grid`). The session ends in the wilderness outside Winterhold's gate.
- Done (2026-11-22): the tablet given at Winterhold's guild (`questgive`; the guild's door from the town lists'
  `guild_door`, (53, 11); the keeper at (12, 8); by day only).
- Done (2026-11-22): to Labyrinthian (`questlab`, its screen `+29612`) and its piece (`questpiece`): the main
  quest's second piece, its whole cycle from the vision to the piece now sessions that match.
- Done (2026-11-22): the text engine's codes (`core/src/codes.rs`; notes/systems.md, "The text engine's codes": the
  engine `+2DA2E`, the job offers' handlers, `%oth`, the name generator `+1214B` from NAMECHNK.DAT); the job offer's
  box in DS:102C's font (`offer`, `room` match in every field); talks' and the quest's texts filled the same way.
- Done (2026-11-22): the place's codes (`%t`, `%rf`, `%tem`, `%en` ...), greetings and holidays filled; a palace's
  door entered (`+04270`) and its ruler clicked (`+1F5D8`: the quest's step there); the jobs done (`+1A8D9`, the
  queue `+1A9F9` runs; `jobdone` matches: an escort taken and delivered at the village's temple); the level check
  inside a building while no service runs. `offer`, `room` and `jobdone` joined the scope.
- Done (2026-11-22): the third piece's palace step (`questpalace`: to Eldenroot by the world map, its palace door on
  the north wall, the queen, the step's pages and Y; notes/systems.md, "The palace").
- Done (2026-11-22, later): the towns' view outdoors (`notes/view.md`, "Outdoors": the ground, the sky's rows and
  colours, the fog's fill and colour, the second layer of walls); the equipment store's set-up runs the jobs done
  (`+1A85E`). The towns' frames still differ by the walls' light in fog (one level in the port; the original lights
  shop's faces at level 13 yet draws them textured: the stepper `+0AE59` and its tables to read) and the upper
  walls' texels.
- Done (2026-11-22, later still): the heart given at Eldenroot's palace (`questheartgive` matches in every field:
  the item brought); the world map's screen (its fades, the player's province marked; `questback` matches its
  screen to the first province map, tick 40).
- `view.flat_look` in crypt and pile differs in lockstep only (`rrc compare crypt --lockstep`: 13 passes from tick
  16, original 4, port 8); from a transplant crypt matches every field to its end. Some state the view's walk
  carries is not given by the lockstep (D808, the last side's diagonal, is unmapped; or the walk's flats after the
  level's change at tick 15): to look at with `rrc watch crypt view_flat_look --tick 16 --reads`.
- The palaces' jobs (read, not ported): `+1ACF2` makes one in the first free palace record by a draw below 20 under
  the player's level (DS:01AA), its kind drawn below 7 but 2, its handler DS:6CC4's (code segment 2194h, base
  11940h: kind 0 `+1ADF7`, 1 `+1B20D`, 3 `+1B03E`, 4 `+1B131`, 5 `+1B0C6`, 6 `+1B189`), each a few helpers
  (`+1AE51` picks a place in the province, `+123FB`, makes its town's lists, `+15803`, and a building there;
  `+1B570` its time by the path, `+1B534`). Porting needs `+15803` for any location of the province.
- Done (2026-11-22, last): a province's map drawn (`+271D8`, `+27595`), the journey's arrival pass drawn as a level
  entered, the outdoors' floor rows from the first, the fog's fill by the sky task's result, the snow's flakes:
  the windows' colour (71h), the arrival's text and box, the daytime floor unlit: `questback` matches its screens to
  tick 47 but 3 pixels, `questheartgive` to tick 63 but wall texels (notes/view.md, "Outdoors").
- Done (2026-11-22, latest): the horizon's pictures, the staff dungeon's screen drawn, a noon light's sky task
  indoors; to Elden Grove (`questgrove`, every field; its screens but the fog's light in the dungeon).
- Done (2026-11-22, last of the day): Elden Grove's third piece (`questgrovepiece`, every field), the creatures'
  spells thrown at the player (their sight, the cast, the missile's hit; quirk `creature_missile_wall_strikes_player`
  registered, its switch not shown yet).
- Done (2026-11-22, night): the fogged walls through fog.lgt's tables (the old "one level off": `journey`, `door`
  and Elden Grove's frames now match), the stairs' pass drawn on the old level, the blended creatures (`+0953E`):
  `questgrovepiece` matches in frames and sound from tick 25 to its end.
- Next (2026-11-22, later): the next vision and the fourth piece; `exit`'s first village frame (an upper wall the
  original doesn't draw), `journey`'s tick 16 (the world map key's fades); the sun, the moons and the stars (location 32 of Valenwood, (77, 100) on its map) and the third
  piece. Then: the palace's jobs (`+1A8BB`, `+1ADA2`); a kind 1 job (an item fetched: its first visit, then back);
  another town's job done (DS:0F3E, DS:8A56); the fogged walls' light (one level off) and the upper walls' texels;
  the sun, the moons and the horizon outdoors; the rain's fall (`+0E1A2`); a citizen's `%n`; the tavern's frames
  (its banner, its boxes); a store by name in Where is...; a caster's guild (spells `+1CB2A`, the Spellmaker
  `+1C14D`). Still in the services: the tavern's drinks (+1D4C3), rumors (+1D68C) and sneaking (+1D5D9), the
  temple's cure (+1DCAE), the store's Repair (+1DFEC), Steal (the store's +21606, the guild's +1C56A), a counter
  offer (+19A29), the weight's check (+166D9), a worn item sold (+20FFC).
- Scenario traps: a turn is 512 (angle 0 faces +y, 128 +x, 256 -y, 384 -x); a wall's click measures from the faced
  cell's corner (within 220: approach a door from -x or -y, as `shop` and `tavern` do); a click low in the view is
  the walk-back zone; PowerShell strips the quotes of a JSON argument to a native program (edit sessions from bash).
  A session that starts inside a screen can't be compared (the port can't open a screen from a transplant): start
  it before the screen opens.
- The wilderness's grid is in EMS (`wild_grid`, `EMS#1+11F000`): since Rrecreate D217 a recording that adds an item
  there runs the session (about 20 minutes for the scope); items in the data segment still record in seconds.
- A new mapped field (`mapping.toml`) needs every scope session recorded again: `rrc record NAME` without `--run`
  takes the run and memory kept and takes seconds for all of them; `--run` (as `rerecord.py` does) runs Clockwork
  again, about 45 minutes.
- The menus and systems: their logic first, their screens after; compare in batches (a census of the recorded
  sessions after each system), not by playing (2026-11-04).
- M6's open points (2026-11-12): the music and the actions seam stay M6's; the order is the frames past the first
  session, then the actions seam, then the music. Tell the person before starting the music.
- Saved games load both ways with the original (`notes/saves.md`).
- Each finished piece: commit here and push to `origin` (private, `RULES.md`); a toolkit change in Rrecreate: a
  decision, tests, clippy, then commit and push to `main`.

## Setup on this machine

- The game: `C:\Program Files (x86)\Steam\steamapps\common\The Elder Scrolls Arena\ARENA` (`rrc.local.toml`). Program
  `ACD.EXE` (PKLITE-packed; Clockwork unpacks it). Data segment DS = 3BA0h: name data by its DS offset, as the code
  has it (`rrc data DS:7A46 NAME`, `rrc show DS:7A46`, Rrecreate D90), never by a sum done by hand (DS:5F6A written
  as ACD.EXE+41F6A for +4196A fed the port wrong memory for weeks).
- Tools: Ghidra 12.1.4 and JDK 21 under `C:\Users\me\Tools` (in `rrc.local.toml`). Python for scripts:
  `C:\Users\me\AppData\Local\Python\pythoncore-3.14-64\python.exe`. Bash heredocs with Python sometimes fail on
  Windows: write the script with the editor, then run it.
- `rrc` and `clockwork` are Rrecreate's `target/release` (the main checkout, `../Rrecreate`), and so is the port's
  `rrc-runtime`: after pushing a runtime change, fast-forward that checkout or the port won't see it. Build there:
  `cargo build --release -p rrc -p clockwork` (a running `rrc record` or `clockwork serve` locks the exes).
- The port: `cargo build --release` here builds the program (`arena`); `rrc compare` runs the core alone (`arena-core`,
  `[port] command` in `rrc.toml`). `cargo test --release --workspace`: tests that read the program's tables find it themselves (Rrecreate D91).
- A census of the working copy (`rrc work --run` without `--at`) runs `cargo run` on the code as it is, and rrc
  refuses a run whose code changed under it (Rrecreate D167): nothing of `core/` changes while one runs. A census at a
  commit (`--at HEAD`, D247) runs on its own copy in the cache, so the work goes on beside it: no hand-made worktree
  any more.
- Its code was never run through rustfmt and has older clippy warnings: run rustfmt (`--config-path
  ../Rrecreate/rustfmt.toml`) only on lines you change.

## The port's shape

- Three crates (Rrecreate D303, its `docs/porting.md`, "A port's parts"): `core/`, the faithful port, which knows nothing of the
  mods; `mods/`, what the port has beside the original's game, a file to each; `app/`, the program with both. The state and the
  presentation, all their types and fields, are open to the mods (`pub`); a function of the core is opened when a mod needs it.
- `core/src/lib.rs`: the state (mapped by `mapping.toml`) and `step`, one pass in the original's order (`rrc pass
  SESSION --tick N` shows it). `Modal` says which screen a pass is in; `step` sends every non-play tick to `click()`,
  which dispatches by the modal. One module a subsystem (`notes/state.md`, `notes/systems.md`, `notes/view.md` say
  what each does).
- Each function names the original's ID in its doc comment (`/// walk (ACD.EXE+28F80)`): `rrc compare` uses it to
  point at the port's code for a divergence (D73).
- Paths not ported call `unported("...")` with the original's address (`rrc_runtime::note`, D115): those notes are
  the list of what is left out (`grep -n 'unported("' core/src/*.rs`; `rrc compare SESSION --notes`; `rrc work` counts the
  ones sessions take). Keep no other list.
- A screen's wait is a gated sync point (D48); the port asks `Gates::hit` whether a hit counts (D129), goes round as
  the original did (D130: `Inputs::more_rounds`, `Tick::spun`), and a gate compares what the pass last read (D132).
  The pattern to copy: `automap.rs`'s `run_automap` (arrive, count or go round, poll). Waits with no redraw (the
  message box, the status) need no sync point: the pass waits in them and the port reads on through the late reads
  until `read_out` (`clicks::message_box`, `status.rs`).

## Sessions

- `cell` runs from power-on (the creation, then the start dungeon); most others start from one of its ticks or from
  `mainload`'s end (`[from]` in each session's toml). `mainload` and the sessions from it need the game folder's own
  slot 0 (Custos, a level 4 caster with Fire Dart and Light Heal, in level 0 of a two-level dungeon, 39699021.mif).
- Held keys in an input script: `{keydown K}`/`{keyup K}` 300 ms apart, since `key_pressed` reads `key_down` as a pass
  runs; clicks give x twice the game's.
- Steering a walk: one stretch at a time, recorded and read back (`rrc peek SESSION --tick N player_position
  player_angle`). A key turns 17 or 18 a pass and walking speeds up 4 a pass, but how many passes a hold covers
  varies by one; runs are deterministic, so tune a hold until it gives the count. Exact turns: the left button held
  in a turning zone (x 0-86 or 235-319, y 41-115) turns by how far into it the mouse is (`turn_speed` 18: 1 a pass 6
  pixels in, 2 at 10, 17 at 82). A wall keeps the player 40 units off, its corner too.
- Walking between levels (`wall_hit` +0F76F, the exit walls) reaches the rest of `level_entered` (+29C5C, +0081A,
  +237D0, +1B8EC, +24330, +23ADC, +047D7). A new game and a load both set `player_flags` & 4000h and skip it; the
  start dungeon has one level, and slot 0's level has only the wall up, which leaves the dungeon: it needs
  outdoors first, or a save on a level with a wall down.
- A newly named data item, inputs, hooks or sync points need `rrc record` for every session that runs through them
  (cell first): name everything an item needs before such a batch (rule 10). A mapping or a type alone needs none
  (D111); data in the data segment records in seconds (D92). A run from scratch of all 58 is about 45 minutes, and
  `rrc suspects` on each as much again; recorded again with the same run, nothing more is needed.
- Each session keeps the game folder it was recorded on (`[folder]`, Rrecreate D170): the person playing the Steam
  copy (its `*.64` files) no longer changes a run. `rrc record ROOT --folder` takes the folder again; a session
  based on one whose run changed starts at the same tick number with `rrc record SESSION --rebase`.

## Traps met

- A change to Clockwork's machine (not its analysis tools, Rrecreate D173) changes its source hash and makes every
  session's recording stale: the next `rrc watch`, `pass` or `peek` starts from power-on (minutes), and every
  session needs `rrc record` again (about 45 minutes for the 58).
- The person's PC has 8 GB: a watch of a large range (the EMS page frame, 64 KB) took it down twice. Watch a few
  bytes over a few ticks; `rrc watch --program` (D171) leaves out the host's copies (DOS reads, EMS mapping).
- Memory in EMS is named by handle and offset (`EMS#1+110000`, D172): the automap's record; the page frame
  (`MEM+E0000`) shows only what the current context maps.
- Values at a sync point can differ from what code sees mid-pass (the drawing clip DS:A91A is 146 during
  `move_player`, 199 at the sync point): watch the read, not the sync value. Late input reads: each key or mouse read
  uses `tick.inputs.at_site("ACD.EXE+...")` at the instruction that reads it.
- Per-pass scene data (`menu_shown`, `message_shown`, `gauges`) must be serialized, unmapped, `#[serde(default)]`
  fields: feeds re-transplant the state from its serialization each tick and drop `#[serde(skip)]` ones.
- `rrc pass SESSION --tick N --in ID --functions` counts calls; a function entered by a jump (`+0CF96` falls into
  `+0CFBA`) isn't counted as called. `rrc watch` folds repeated writes ("(5 times)"); `--chain N` shows callers
  deeper than three.
- Peek with IDs (`ACD.EXE+...`, `MEM+...`), not Ghidra's segments (its 3BA0 is the image's 2BA0).
- The trace view shows big records as hex: a transplant's `.rrc/compare/SESSION/start.json` has them decoded.
- Ghidra lacks functions for most hotkey handlers: `rrc name` the entry and `rrc analyze` before `--c`.
- Outside sources: OpenTESArena's source (`gh api repos/afritz1/OpenTESArena/contents/OpenTESArena/src/...`; read
  it, ask the person before saving files) and UESP (`en.uesp.net/wiki/...` works; `content1.uesp.net` refuses), each
  recorded in the books (`rrc sources add`) and as `prior-art:<source>` evidence. Recreate and tesa-decomp stay out.
