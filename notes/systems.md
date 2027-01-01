# The menus and systems: what was found (2026-11-04)

Everything learned while porting the game menu, saving, loading and the character sheet that the code's
comments, the knowledge's names and `saves.md` don't already hold: addresses, tables, variables, routines read
but not ported yet, and the tools' traps. IDs are `ACD.EXE+...`; `DS:XXXX` is `ACD.EXE+3BA00+XXXX`.

## Addresses and pointers

- **Far pointers to code in tables** (a button's handler, `[CD42]`): the segment as it is in memory is relocated
  by 118h: ID = (segment − 118h) × 16 + offset. `3271:0006` is +31596, `12AC:0D67` is +126A7.
- **Segments of data** loaded into a register (`mov ax,3276h`): ID = segment × 16 + offset, no relocation:
  3276:52B0 is +37A10. DS (3BA0h) is the same: DS:7A46 is +43446.
- **Ghidra's segments** for code are 1000h higher than the image's: the game menu's handlers "in segment 3542h"
  are at +25420 + offset (SAVE GAME 3542:0617 is +25A37).
- `rrc peek SESSION --tick N ID --len N` reads memory as the original ran; read tables there when unsure of an
  address (a wrong address gives plausible-looking garbage).

## The interface's tables

- **The bar's buttons** (DS:5BD2, 9 of 5 words: x0, y0, x1, y1, handler in segment 3542h):
  0 (91,153)-(114,170) +258A6 the crossed swords (ready); 1 (120,153)-(143,170) +257A0 the map (`world_map_key`
  with a button released, else `automap_key`); 2 (148,153)-(172,170) +25699 (`key_p`); 3 (178,153)-(202,170)
  +2579C (S, the status: `key_s_action`); 4 (91,177)-(114,195) +2568D (C, `cast_spell`); 5 (120,177)-(143,195) +256C3 (L, the
  logbook); 6 (148,177)-(172,195) +2576D (U, use); 7 (178,177)-(202,195) +25606 (R, rest); 8 (15,166)-(53,194)
  +254DE (`character_sheet`, the portrait). The bar's clicks run inside `input_frame` (move_player), before
  `command_keys`: the port's `click_bar` (movement.rs) acts for the swords, and for the others leaves their hotkey,
  whose screen the world's pass opens as `input_frame` returns (`Arena::hotkey_screen`, 2026-12-10), with
  `moved_position` the copy move_player works on; the rest of move_player and the command keys go on as it closes
  (`Rest::after_exit`, as after the world map a way out opened). One clicked as `input_frame` goes on after such a
  screen is still opened at the command keys (noted). The zones drew their pointer at the mouse before `click_bar`
  (+286AF, the zones' last act, +286C1), so nothing draws it again in the pass (`Rest::from_bar`, 2026-12-23);
  after a way out's world map `input_frame` goes on to its zones, which do.
- **A release across a screen** (quirk `screen_release_clicks`, `mouse_buttons` +28FE5): the release is the buttons
  against `buttons_before`, the last world pass's, which no screen refreshes, though their loops read the buttons
  into `move_buttons`. A button held as a screen opened (walking by the mouse, F1 pressed) and let go in it is a
  click at the next pass, where the mouse is: `sheetdrop`'s Done (0-31 x 170-187) is over the portrait, and the
  sheet opens again. Fixed, the buttons as the screen closes are the last pass's.
- **The hotkeys** (`hotkeys` +25520, scan codes): Esc 01h `game_menu`; A 1Eh (or the Spaceball's first button, `play.md`)
  ready; C 2Eh `cast_spell` unless `player_flags` & 8 (Shift C repeats the last spell, DS:5CAE); P 19h `key_p` (steal);
  S 1Fh +2579C (the status); U 16h `key_u`; M 32h `automap_key`, Shift M `world_map_key`; F1 3Bh `character_sheet`; F8 42h
  `player_state` ^= 2000h (the compass); L 26h `logbook_key`; R 13h `rest_key`. F2 and F3 are read after them
  (`function_keys`). `key_pressed` (+259D8) is true once per press: key_down down and `keys_seen` clear.
- **The command keys' others** (2026-12-13, ranked item 18): F3 (`+0499B`) steps `options` bits 1 and 2 (the hit's
  shake: 0, 1, 2, then 0) and names the new mode from DS:8816 ("Normal roll.", "Severe roll.", "Cross hatch.") in the
  status line for 10 passes (session `rollmode`). A bite's shake (`+04BD6`, after the game minute): in the third mode
  it ends at its first step (`+04BF7`) and the hit's cross hatch is drawn into the buffer (`+04C03`: colour 8Ah on every
  other column of the first 146 rows, the odd columns where the count down from 146 is odd), before the effect's
  text (`+05011`); session `bittenhatch` (2026-12-22) matches whole, the hatch on its frame. Held keys, read from `key_down` each pass (a press within one pass
  is missed): N (`+04A28`) toggles DS:8725, which only `+04A34` reads, to call `+15390`, an empty `ret far`: it
  changes nothing the game does, and the port keeps no byte for it. Alt F5 (`+04B3A`, `+1EC67`): DS:0AB2 FFh, the
  artifact's errand's 19 bytes from DS:0FDD cleared, DS:0FE4 FFh, and "Artifact Quest now possible." (DS:88F4) for
  10 passes. B, Q and X (`+04B6A`) toggle DS:8812 (`map_overlay`, the port's, unmapped) each pass all three are down;
  while it is set, each pass (`+04B5F`, before the toggle) `+04F72` draws the level's map into the buffer, row r from
  offset 80h + r x 140h right to left (a word 0 left, negative 68h, else 64h), `moved_position`'s cell 0Dh and each
  actor in use (`+0Fh` & 4000h clear) 61h, x from 4000h less its x (session `cheatkeys`, matching whole with the map
  drawn from tick 38).
- **The game menu's buttons** (DS:5C2C, `game_menu` +2542A): the port has them (`menus.rs`): the volumes (+25BA5,
  +25BBC, +25BE6, +25BFE), the detail (+25A73), LOAD +25A3E, SAVE +25A37, NEW GAME +25A47 and DROP TO DOS +259FB. A
  handler answers in its carry whether the menu closes. `wait_for_click`'s poll (+16F91) is the sync point `click`: it
  takes Esc only with `player_state` & 2 (+16FB4), which the list of saved games alone sets (+2677B), so Esc doesn't
  close this menu (quirk `game_menu_ignores_escape`).

## Fonts, tiles and pictures the start-up loads (+21F51 on)

- Fonts: DS:1028 `font_b.dat`, DS:102C `arenafnt.dat` (the menus', the messages', the sheet's), DS:102E
  `teenyfnt.dat`. `+09AE6` makes one current (DS:B034/B036: its far pointer).
- Box tiles (`+0756C`, the file read whole, AX × BX each): DS:1034 `brass.cif` 8 × 8, DS:103E `brass2.cif`
  8 × 8, DS:1036 `marble.cif` 3 × 3 (the message boxes'), DS:103A `marble2.cif` 3 × 3 (the sheet's).
  `+09AF8` makes one current (DS:B038: width, height, segment).
- `+0742C` reads a file (the game's folder, else GLOBAL.BSA) to ES:DI (DI FFFFh: allocated). `+26814` builds a
  file's path from DS:1AB9.

## Saving and loading: variables

- DS:127A, DS:127C: the slot's row on the slot list (x 5, y 4 + 14 × slot).
- DS:1A6C `save_slot`, DS:1A80 `game_number` (40h: the running game's `*.64`; +15391 picks it at start-up),
  DS:191D `loaded_flag_80`, DS:9686 `save_names` (a buffer the world reuses), DS:1044 the edited name (and a
  file name buffer after), DS:C995 1 on the load screen (the SAVEGAME reader skips the screen's 64,000 bytes).
- Strings: DS:5E7B `loadsave.img`, 5E88 `names.dat`, 5E92 `savegame.00`, 5E9E `saveengn.00`, 5EAA `*.00`,
  5EBA/5EC6 `wild001.rmd`/`wild001.00`, 5ED1 the tavern's refusal, 5F01 `re*.00`, 5F08 `in*.00`, 5F26 Kindly
  waiteth, 5F0F No game saved here, 5CBD `in*.64`, 5CAF `log.64`, 5CB6 `re*.64`, 7D06 `states.00`; their digits
  are written over (DS:5E9B, 5EA7, 5ECE...).
- The save's order: `+25FD2` release; the refusal (location_kind 4, DS:0D48 4-6, a message box that waits);
  `+29C0E` STATES (only with DS:0A47 3 and DS:0A4C & 1Fh below 2: the main quest's dungeons); the slot list;
  the editor; Esc starts it all again; Kindly waiteth; input_flags 80h from DS:191D; `re*`/`in*` deleted;
  `+24055` the automap into AUTOMAP; `running_files_copy`; NAMES.DAT; SAVEGAME (`savegame_write`); SAVEENGN
  (the player's block encrypted, written, decrypted; the creatures; EMS page 6's 15E0h bytes; DS:1020's 120h);
  the four WILD files; save_slot back; a town's +03503; `+242AE` checks CITYDATA's names (a message if bad).
- The load's order (`load_screen`): `in*.64`, `log.64`, `re*.64` deleted; DS:061E and walk_accel 0; the heap
  checked (+23B32, an `int3` on a bad heap); the release (+2623B, sync `load_release`); the slot list; no
  SAVEGAME, the message and the release again; the music let go (+2FE28), the automap written (+2404C: +24088
  and DS:6636 0), +234CA (`Arena::fog_cleared`: the fog
  of the place left, NORMAL.LGT; the port had left it out until 2027-01-01, no session having loaded a game in the
  fog: `loadfog`, `loadfogback`, `loadfogdeath`, `loadfoggrove`, `loadfogtown`), Kindly waiteth, `*.64` deleted (+261FA), `slot_files_copy`, +242AE;
  `savegame_read`, `saveengn_read`, player_flags | 4000h, `[CD42]` (`level_entered`); the pass goes on.
  `saveengn_read` also runs +2F11C (DS:0660's 16 records of 3Ch), the spells (+2A381), the city data (+14754),
  +0E5C9 (outdoors), +0AAA2, the wilderness's files (world_flags2 & 200h), STATES (+29C5C), +00B4F/+00B15 (task
  lists by location), +264EF (a building's song), +03503: all in `Arena::read_slot`.
- `world_setup` (+22946) sets world_loop's task lists (DS:C3A4.., DS:CD1A.., DS:CD42.., far pointers): the
  port's passes run their tasks in its own order; a location other than a dungeon sets them otherwise.
- The interface's layout DS:883E: the view rectangle (0, 0, 13Fh, 92h) and the mouse's height 3Dh after a load.

## The screens of buttons

- `button_screen` (+17634) tables: the sheet's first page 3276:52B0 (+37A10): Next Page N (106,178,52,15)
  +126A7, Done Esc (0,170,31,17) +31596 (sets DS:B7C4 & 1). The equipment's page 3276:57D8 (+37F38): the list
  (14,50,142,77) +13406, up (12,128,8,8) key + +1338A, down (149,128,8,8) key − +133D4, Drop D (124,188,48,12)
  +13118, Exit Esc (0,188,47,12) +31596, Spellbook S (47,188,77,12) +13CA5. 3276:5312 (+37A72, 11 buttons: Esc,
  the eight attributes by their letters S I W A D E P L at x 7, y 52-108, +12E05; +12CCE; the name +12E68) is
  `+12B6F`'s, called from +143A9: probably the level-up screen that spends points.
- The equipment list: DS:1296 selected, 1297 the first shown, 129A the list (1 the items), 129D the items
  present (+18DB2), 126C entries after the items (+1BB46, +24B6D), 1270 an entry selected, 1272 the staff pieces'
  entry selected, 1299; rows from y 61, 11 apart, at most 7.
- The entries after the items (2026-12-10, `Sheet::list_entries`; sessions `sheetquest`, `sheetcapture`,
  `sheetescort`, `sheetdeliver`): `+13048` sets DS:126C 0 and `+1BB46` (the taverns' jobs) and `+24B6D` (the
  palaces') count into it and write their texts one after another at DS:1044. A taken job (state 1) of the taverns'
  four (DS:0DCA): kind 3 its person (`+1BC4F`: the `%ne` name of its race +25h >> 5, gender +28h, the seed +1Eh plus
  +8 with +6 and +26h on the low word, " the " and its relation, 3276:4931's +27h-th); kind 0, or another with 20h,
  its item (3276:4A58's (kind of +1B4A6 × 10 + its +6)-th, first letter less 20h, `+1BC97`). The palaces' four
  (DS:0E6E): kind 6 none; 3, or 5 with 20h, its person; 4 with 20h a name of its race by `%nc`'s seed (+1Eh plus +8
  plus +6; the low byte plus +2Fh) with its last letter lost (a Nord's `+12147` leaves DI past the NUL, so keeps it),
  " the " and its class (DS:2A62's (+2Fh − 18h)-th); 0, or another with 20h, its item (3276:4A3B's +6-th). Then the
  main quest's item when DS:0F7F isn't 0 (DS:4C12's DS:0F77-th: Parchment, Tablet piece...) and the staff pieces
  ("Staff Pieces (%u) ", DS:4C92) when DS:0F77 isn't 0. Next Page sets 126C to their count. Fewer than 7 items shown,
  `+137F1` draws them in A0h from the next row (y one below the row's), the selected one outlined. A row selected
  past the items present sets DS:1270; the last of them, with staff pieces, DS:1272 (+13896: the entries and the
  items present added in a byte, the high byte of 126C kept, against the selected + 1). Right-clicked: "This item is
  needed to\rcomplete your quest...\rSee your logbook...\r" (3276:5AF3), or with DS:1272 "You currently
  have\r%d piece(s) of the\rStaff of Chaos.\r" (5B36) of DS:0F77, in `+13B7A`'s lines as an item's description;
  clicked again `+13520`'s "This item can't be equipped."; Drop "This item can't be dropped.". A Nord's person entry
  joins " the " only where the byte after its name in DS:1044 isn't 0 (a drawing slip if not: the list's text alone).
- The arrows (2026-12-10, `Sheet::list_scrolled`, session `sheetscroll`): the left (+1338A, key +) shows the list
  one further while the rows (present and after them) are 7 or more and the first shown isn't the last 7's; the
  right (+133D4, key −) one back to 0. Each waits 10 retraces, then the list's region is put back and drawn again.
  In the other list the rows are its spells (DS:050A).
- The list's drawing (+13708) first sets DS:1270 and DS:1272 to 0; only a row's click (+1359E) marks them again after
  it (+135FF: the selected row past the items present, whichever list is shown; +13896 the staff pieces'). So an
  entry selected, then an arrow, Spellbook, an item worn or dropped, leaves the entry taken for an item: Drop asks for
  the record at that index past the items and its yes drops it, a pile made of an empty record (quirk
  `list_drawing_forgets_entry`, shown by `sheetspellbook`: from `dungeon`'s tick 180 with nine items and a staff piece,
  the tenth record dropped). The fix marks them by the row selected wherever the list is drawn. The pile being built
  (DS:4BF6) is made right where it is (+24588's +245AD: no gold, nothing at +7, no price: its gold 0Fh), not on a copy.
- Spellbook (+13CA5, S; 2026-12-10, `Sheet::spellbook_clicked`, sessions `sheetspellbook`, `sheetspells`): a class
  that casts (the class byte's 20h) switches the list (DS:129A ^ 1), the first row selected and shown, and the page
  drawn again (+13CF1, which with DS:129A 0 puts spellbook.img and equip_b.img over it, +13B31); another "You are not
  a spellcaster!" (3276:5AD7) in a message box (+1730C) in the font (DS:102C's) and the colour (DS:9288) the page left
  and marble2's tiles (DS:103A, the sheet's from +12669). The other list (+1369C): the player's spells (DS:050B on,
  DS:050A of them), from the first shown, 7 at most (with the first shown from 9Fh, A0h less it), 0Bh apart from 32h
  at x 0Eh, each spell's name (`spell_name`) in 53h, the selected one's outline first in A0h. Its arrows and rows as
  the items' by DS:050A; a right click describes nothing.
- A spell's page from the list (2026-12-10, `Sheet::spell_page_opened`, sessions `sheetspellpage`, `sheetspelldelete`):
  the selected spell clicked again, either button (+1347C, the list's mode tested before the right button), opens it
  (+16B11): DS:12BC 0, the palette kept at DS:929E (+06E38, never read back), the screen written to SPELBOOK.$$$
  (+16AF8); then +16B26 for the spell at an index: DS:1296 and DS:13C8 the index, DS:1280 the far pointer to its record
  (3276:number × 55h), DS:1001 FFh while `spell_page` (+181E3) draws it as the guild's page but in `charspel.img`
  (DS:5792) with the name a row down (y 30h); its block's segment (DOS's, hook `spell_page_block` at +18200: 6E5Fh in
  these sessions) kept in DS:12BC as a word, freed before the next page and as the page is left, but left there. Its
  loop (+16B74, sync point `sheet_spell_wait`, the guild page's polls) waits for no release, so a held button goes on:
  the name (45h to 83h, 30h to 39h) its editor, Next Spell (to 3Ch), Previous Spell (62h to A5h),
  Delete Spell (CEh to 103h), Exit (118h on), at y B8h on but not x 5. Exit (+16CF5): the palette black, SPELBOOK.$$$
  back, `equip.img` with its palette and `charbk00.img`'s palette (80h), copied; then +13489: the first spell shown
  and selected, the list drawn again (+13B02, +13708), the buttons let go, marble2 current.
- The name (+17F39, the Spellmaker's +17F3D; session `sheetspellname`): the text editor on the page's copy of the
  name (DS:581A, as +181E3 copied it), the cursor by the click; ended, the copy into the record DS:1280 points at (+34h
  on, to its NUL: a general spell's too), the general records written to SPELLSG (+2A3E5) and the own ones to SPELLS
  (`spells_written`); the page isn't drawn again. `sheetspellname` edits Fire Dart's into "Fizap Dart".
- Delete Spell (+16C1B): "Delete spell\r%s\rfrom your spellbook?" (DS:4BAA, the name of the record DS:1280 points at),
  in FEh, `spparts.rci`'s tiles and DS:102C's font, in a choice box (+16229). Its yes (+16C77): DS:1296 one down but 0
  where the byte is then negative, DS:050A one down, the spells after it a place down (to 5ABh); a made spell's (bit 7)
  record name cleared, the record DS:1280 points at; then Next's code (+16CB6). Two bugs: deleting the first spell
  sets the selection to 0 before Next adds one, so the page shows the one two after it (quirk
  `spell_delete_first_skips`, shown); deleting the last leaves the selection at the new last, where Next draws
  nothing: the deleted spell's page stays, and another Delete asks to delete it by name and deletes the one selected
  (quirk `spell_delete_last_page_kept`, shown). `sheetspelldelete` (four spells) shows both: after the first deleted
  the selection is 1, and the last two deletes under the kept page remove 0 then 3Eh.
- The block's segment left in DS:12BC is read by a door's key message (+24E09: boxed while DS:12BC isn't 0, which only
  a loot's key sets for its own box), as are a found key's number and a tavern room's flag (quirk
  `key_message_boxed_by_leftover`: `cell`'s gate at tick 440, its message boxed with the ruby key's number left there;
  fixed, on the status line).
- The sheet's opening (+1264A): without `input_flags` & 200h (a game loaded from the main menu) `+12ECF` writes the
  figure and the face away (CHARSHET.$$$, SAVEFACE.$$$) and sets it.
- The presentation's current text colour (DS:9288) is the last text's: every text routine draws in it and its caller
  sets it, so a message box in the current colour after the sheet's texts takes theirs.
- Drop (+13118, D; 2026-12-10, `Sheet::drop_clicked`, session `sheetdrop`): with `input_flags` & 20h "There is no
  room to drop this here." (3276:5A4F) by `+13B7A` (font DS:102C, each line centred at x 55h from y A0h, 0Bh
  apart, in `text_colour`; the region (0,8Fh) ABh x 2Ch, which the list's drawing (+13078) kept, put back after the
  wait +16E76); then the buttons let go. The other list: nothing. An entry after the items (DS:1270): "This item
  can't be dropped." (5AAE). `sheet_backdrop`'s DS:12D0 set (outdoors, in water, a floor's word C00h or more past
  the page frame): "This item will be lost here.\rDrop anyway?" (5A24) as the question (not yet by a session). No
  item present: nothing; none selected: "Drop what?" (below). Else "Do you wish to drop\rthe
  %s?" (3C08) in DS:1026's font (102C past 37h characters), in `+16229`'s choice box on marble2.cif's tiles (DS:103A,
  not MARBLE's); Y (+13236): DS:13C8 the selected index, the item copied to DS:13DA, `item_remove`,
  `weapon_type_set`, nothing selected; the buttons let go, and the screen closes with DS:1299 or the figure drawn
  again (+13CF1); the first shown kept within the rows; the screen copied (+09466); the copy's worn flag cleared and
  `+24D11` makes its pile (`Arena::pile_dropped`: the player's cell from `moved_position`, the level, placed as the
  sheet closes by +24D69).
- "Drop what?" (+1320A; 2026-12-10, `Sheet::drop_what`, session `sheetdropwhat`): with none selected, and after the
  lost-here question's yes with none selected (+1323E), "Drop what?" (5ACB) by `+13B7A` in FEh, whose routine (DI
  2325h, +13C65) sets DS:1299 and runs the equipment page's first five buttons (3276:57D8) as a screen of its own: the
  list's click lets the buttons go and closes it (+1340D), the arrows scroll, Drop asks again ("Drop what?" within
  "Drop what?"), Exit closes it. Then (+13C86) none selected; unless Exit ended it (DS:B7C6 4), the row under the
  mouse (+1359E); DS:1299 0; the message's region put back; one selected, Drop again (+13118), its question. The
  page's & 4 stays, so the rounds after it don't wait for the release: Exit's click, not let go, is the equipment
  page's Exit too and closes it (quirk `drop_what_exit_closes_page`, shown by `sheetdropwhat` at tick 30), where the
  list's click waits for the release first. A click below the rows (+1350D: none selected, the buttons not let go)
  needs fewer than seven rows: not ported, no session reaches it.
- An item clicked again (+13406, 2026-12-10, session `sheetequip`): one the class may not use (`+190B2`) or an entry
  after the items gives `+13520`'s message: an entry, one of category 2 or 3, or one worn out "This item can't be
  equipped." (3276:5A90), else "%ss cannot equip this item." (3BEB) with the class's name (a thief's DS:3E82
  "Thieve"); one that doesn't fit (`+19144`) "You can only equip one %s." (5A74) with its kind's name, DS:1DD1's
  (Mark, Crystal, Bracers, Ring) for hand 0, else DS:2028's (Bracelet, Belt, Torc, Amulet). Each by `+13B7A` in A0h
  (`Sheet::sheet_text`), the message held while its key is read in the pass (`Drawn::Held`, a picture between
  ticks). `item_fits`' magic item (+1915E): of category 2, magic, not worn, below kind 80h, it is tested against
  each worn one of its kind's class and category 2 among the items present: one of its own hand, or both hands not
  0, decides (+191AD: hand 0 never fits; of a hand, kind 3 only beside a worn 8Ah or 8Bh); one where either hand is
  0 doesn't. So two Rings (hand 0) can't both be worn.
- What a worn item takes off (+18F84, 2026-12-10, session `twohanded`): a weapon the first worn weapon (+18E67), and
  one whose hands byte (+3) isn't 1 then the first worn shield or two-handed weapon (+18FDF's +18E88: worn, its class
  not negative, a shield of category 0 by +18E42's classes 7 to 0Ah, or of category 1 with DS:229E's byte by its class
  2); a shield that same one; other armour the first worn of its class and category (+18D9A). Each by +16A5A and the
  worn bit.
- A magic item's effect on (+169B4, 2026-12-10, session `magicworn`): one of a kind from 80h writes its whole kind to
  DS:1AA4 (`artifact_kind`, which item_breaks sets to a broken one's kind & 7Fh and `%arc` names). Else one magic with
  an enchantment (+0Fh not FFh): of no attribute (+12h FFh) and the amount C1h (+11h), `player_flags` |= 1000h; of an
  attribute, as 0-100 (+17447) it takes DS:4AFE's amount by its kind for category 2 of hand 1 (10, 15, 20, 25), else
  10; reaching 100, the attribute FFh and +11h what reached it; else +11h the amount and the attribute as 0-255
  (+17474). Off (+16A5A): a worn one's amount taken off the attribute as 0-100 by SUB AL (+16A7E: below it, the byte
  wraps and the attribute is left FFh: quirk `item_off_attribute_wraps`, shown by `magicworn`'s strength drained to
  10), FFh at most; then +2F1E7 with the amount as 0-255: with the player's flag 10h, each status record of kind 4
  with a step on that attribute has what it kept lowered, to the player's base at least, whosever it is (quirk
  `item_off_status_any_record`); an amount C1h takes 1000h off `player_flags`, the item magic or not. Then
  `record_derive`.
- A row right-clicked (+1359E's +132C8, 2026-12-10, session `sheetdesc`): after the row is selected and the list
  drawn again, the buttons let go; the item's description (`+195FA`, `description` in sheet.rs) in `+13B7A`'s lines
  (DS:12B0: 3, 4 with a weapon's or armour's effect) centred on 55h from y 95h (90h for 4), 0Bh apart, the first in
  55h unless DS:12B2 isn't 0, the rest in FEh; then `move_buttons` 2, so the click wears nothing, and DS:B7C4's close
  bit off. The name and a CR, then by the category: a magic item's (`+19721`, by its hand: 0 "%d charge(s) left" of
  +3 below kind 80h, 2 "-%d to AR   Weight: n/a" of +4 / 5, else its effect, `+1986E`, whose line isn't counted); a
  potion's (`+19638`: flags 2, not identified, `+1963E`: DS:1044 cleared, the name gone; the game's seed kept and the
  item's word at +4 put in it, sign-extended, so a potion's look is its own; template 597h + kind, `+1BCAC` with AX 2
  and DS:137E 21h, its line feeds CRs and a CR after; 4 lines, none in 55h: session `sheetpotion`; else "1 use left
  Weight: n/a\rCondition: Fragile"); a weapon's "Damage: %d - %d  Weight: " (+4, +5) or armour's "-%d to AR   Weight: " (+4
  / 5), then `+197EF`: the weight (the word at +1 from 100h byte-swapped, "%d kgs"; below, DS:2413's text, the
  format's byte patched to `s`) and "Condition: %s" (`+19527`: the percent of the most, its low byte, against DS:5DEA's
  7 steps, DS:5DF1's texts), then the effect (`+1986E`: magic, not broken unless of category 2, +0Fh not FFh: "+%d to
  %s" of 10, or five times the kind and 10 for category 2, with DS:2B00's attribute +12h; without one, below kind 80h,
  "%d use(s) left..." of the condition / 15). DS:12B2 is also the count of the words `+196B9` and `+197EF` push for
  their sprintf, so a weapon's and armour's name is never in 55h (a drawing slip, if one, that changes nothing the game
  does). An artifact's (kind from 80h, `+19784`, session `sheetartifact`): the description so far copied into a
  block of 7530h bytes (freed after it), template 1F9h + the artifact (its kind's place among DS:78C3's) after it, in
  lines of 60, in a message box (`+1730C`) in DS:102E's font (the rows', made current by `+132C8`), DS:103A's tiles
  and FEh, `move_buttons` 2; an entry's after the items is above. A click below the rows (`+1350D`, `sheetbelow`):
  none selected (DS:1296 FFh from `+1359E`), the old row's outline left drawn (a drawing slip: Drop then asks "Drop
  what?"), the buttons not let go. Drop's "There is no room to drop this here." where `+17853` set input_flags 20h
  (a doorway: `sheetnoroom`) and "This item will be lost here. Drop anyway?" outdoors (`sheetlost`). A potion of category 3 without flags 2 is listed as "%s (%d)" (+13870, 3276:5B6D)
  with its count.
- Item flags: 40h present, 80h worn, bits 2-3 the category (0 armour or shield, 1 weapon, 2 other, 3 none to
  wear), bits 4-5 the hand, 1 magic. Item classes for kinds from 80h: DS:36DD. Class tables in segment 3276:
  3C25 the weapons each class may use, 3C71 the shields, 3CA4 the armour's most, 6150 the class's magic.
  `+16A5A`/`+169B4` add and remove a magic item's effect on an attribute (record +1CD on, the item's +0Fh, +11h,
  +12h; `+17447`/`+17474` scale by 100/256), `+2F1E7` after: not ported.

## The sheet's drawing (not ported)

- `character_sheet`: the screen black (+09A98), `sheet_backdrop`, the level away (+0A611: TEMPSAVE.$$$ the map
  and floor, SCREENSV.$$2 the screen and palette), `sheet_pages`, the level back (+0A6B5), +24D69.
- Without input_flags & 200h, `+12ECF` composes the figure (+12F5A, +146A0) and writes CHARSHET.$$$ (64,000) and
  SAVEFACE.$$$, then sets 200h (character creation does it once).
- The first page (+126CE): `+12F87` CHARSHET.$$$ drawn (+05B04); `+12FEA`: `+13662` (the clothes' file letters
  by sex and race), `+13D25` (pants unless armour worn, the shirt, each worn item from `<race>equip.cif`
  +138CD); CHARSTAT.IMG (+17619: `+056CC` with flags 14h); the stats (+12721: the gold DS:05C2 at (2Dh,90h), the
  name +9 at (0Bh,7), the race's name DS:2B94 at (0Bh,10h), the class's (+26EA5) at (0Bh,19h), the attributes
  at x 1Ah from y 34h, 8 apart (scaled by +17447 unless player_state & 10h), health +5Bh/+59h at (2Dh,7Fh),
  fatigue at (2Dh,87h), spell points +68h/+66h at (56h,3Ch), the level +6 at (2Dh,0A7h), experience +409h at
  (2Dh,9Eh), and +12848's derived values from +39h on); PAGE2.IMG; the screen copied; the palette (+12FD5:
  CHARSHT.COL, 8 bytes then 768 of 8-bit RGB, set by +09B4E).
  Drawn since 2026-11-13 (`Sheet::first_page`). The derived values are the record's own (+3Bh twice the strength,
  +43h, +4Fh, +55h: `+14F61`'s), now mapped: a transplant gives them; +12848 makes four of them percentages in place
  and puts them back.
- The equipment's page (+13020): EQUIP.IMG, the list (+13078, writes BACKMSG.$$$), the figure (+13CF1). Drawn since
  2026-11-13 (`Sheet::equipment_page`, `figure_page`): the figure, EQUIP.IMG, the name, race, class and level at
  (80h,17h); the list (+13708: rows 0Bh apart from 32h at x 0Eh in DS:102E's font, A0h, 58h usable, 55h worn, 68h/65h
  magic identified; the selected row's outline +13BEF, four lines each from where the last ended); the armour's
  ratings (+18FF4: 10 less a fifth of the place's armour and the record's +4Bh as a percentage, at DS:5D8D's places,
  a woman's DS:5DA9, in 8Ah and a column left in C3h); the weapons worn (the n-th IMG of `<gender>equip.cif`, n
  the kind, on the first page too). A click that wears an item draws +13CF1 again. The pieces worn (+13D25,
  2026-12-10, session `twohanded`): the face left out under a helm (a worn item of class 5, category 0: +18D9A);
  the pants, then the greaves (class 2, +13AC7's +138CD), then the shirt; then each worn piece in order (+138CD) but
  greaves of kind 2 (+13D91 tests the kind, so greaves of a kind from 80h are drawn again over the shirt: a drawing
  slip, nothing reads it). +138CD's picture of `<gender>equip.cif`: a weapon's its kind (from 80h its class); armour's
  its class + 12h, 0Bh more for chain (hand 1), 7 more again for plate (+13AE8); category 2 none. The same pieces
  after the figure in the level-up's and the attributes' pages (+12707's +12FEA). A magic piece (flags & 1, its
  material +10h not FFh; FFh draws it plain; 2026-12-10, `sheetmagic`, `interface::piece`): +1393B copies the
  picture's IMG whole to DS:929E (over collision_grid and save_names, both written anew before they are read) and its
  header's x, y, w, h to DS:12A8 (w on `encounter_taunted`, h on DS:12AE); +139FF maps EMS context 4 into DS:9030's
  frame (the liquid's frames 0 and 1, read again as the sheet closes: liquid_file FFFFh), clears 50000 bytes,
  unpacks the picture there and puts it through a table at DS:929E, every colour its own but 13 from EEh made
  DS:3EA0[material] (EE E0 D1 40 50 30 20 80, signed) + 0 to 12, plate's (2) 7 and 5 from 80h, then `+05B04` puts
  it at (x, y), colour 0 left out. After a plain helm (+13960, `sheethelmrace`, `sheethelmquit`): races 1, 3 and 4
  put the face's square through a table (30 colours of 3276:5750 made the race's 30, 3276:576E's word; `+09D84`: a
  man's at (F4h, 13h) 13h by 17h, a woman's at (ECh, 12h) 0Fh by 0Fh); an Argonian's `mliz<hand>.img` (DS:3E78) by
  +17619 with BX still the race, 7: flag 1 allocates a block of the picture's size for the screen under it
  (DS:A83E), never freed (quirk `argonian_helm_block_leaks`, 24 paragraphs for mliz0.img), flag 2 reads the file
  over DS:0000 (the run-time's name and start-up data, 143 bytes, which nothing reads again: changes nothing; the
  program's exit code the same). Not yet: a shield's or a magic item's armour (+18E1A, +19498), the other list
  (+1369C).
- The sheet opens with the screen and palette kept (+0A611) and closes with them back (+0A6B5: black, the screen
  back and copied, faded to the palette kept, the planes' tables built).
- `+056CC` draws an IMG file by flags in BX: 1 keeps what's under it, 2 to a given place, 4 read into EMS
  (DS:9030's segment).

## The automap (ported and drawn: `core/src/automap.rs`; sessions `automap`, `wildmap`, `mapnote` match in every field, frame, sound and file)

`automap_key` (+2587A, M) takes the pointer off (+0541E), calls `automap` (+02CFE) and then clears `pointer_drawn` bit 0
(the map's button clicked: no pointer on the bar until the zones' next pass; session `kaelkey`). `automap`: DS:A866/A865 from `exit_walls`, DS:A888 & FDh, the level
noted (`automap_level` DS:A889), the screen saved (+0A69E), the view (`automap_view` DS:126C/126E: x and y as
moved_position's; also the save code's scratch for two file handles, +2653F, so it isn't mapped), then
`automap_clamp` (+03796), +0377D, its pictures read, +02F10 draws; then its loop (`automap_wait`, +02DB5): the
screen copied, update_mouse, the special device (+2F6A5, DS:8BEC), the joystick's button 10h, the pointer
(+036B6), Esc (`key_down[1]`, read at +02E20), then with `move_buttons` & 3: the exit (x F0h-120h, y A4h-BBh),
the five buttons (`automap_buttons` DS:66CA in order, the first hit: up, down, right, left, centre; handlers
`automap_handlers` DS:66F2: `automap_up` DS:126E - 80h, `_down` + 80h, `_right` DS:126C - 80h, `_left` + 80h,
`_centre` back to moved_position; each `automap_clamp`), held they scroll every poll (no release wait: the
session's held click scrolled five times in one tick); elsewhere, not in location_kind 4 nor the wilderness,
`automap_note` (+031FE: a player's note, below), then +02F10 draws it all again. Closing (+02EAA):
memory freed, the screen and palette back (+0A7A0), DS:8F96/8F98 0, the level number back. `automap_clamp`
works only in levels at least 60 by 42 (the header's +21/+23). Prior art: OpenTESArena `AutomapUiMVC.h`
(the compass regions, the drawing area 25,40,179,125, the colours).

**The cells seen** (`automap_seen`, `EMS#1+110000`: EMS handle 1's page 44h, which the game's context 11h maps
at E000:0000; Rrecreate D172): a byte a cell of the 128 x 128 grid at y * 128 + x, 0 never seen, else 7, 0Eh or
15h. `mark_seen` (+03491) runs every world pass after the view's pick (+049D6), not at a location of kind 4 nor
in the wilderness: the 9 x 9 cells around moved_position's cell raised to the table at DS:6674 (21 in the middle
3 x 3, 14, then 7; its row 7 isn't its row 1's mirror). The offsets are 16-bit from the row's start plus the column
less 204h, so a cell past a row's end is the next row's (found: the start cell's marks reach row 21's column 127).
Found with `rrc watch cell MEM+E0000 --len 16384 --program` (Rrecreate D171): the page frame's host copies are
counted, not kept.

**The AUTOMAP file** (`AUTOMAP.<save slot>`, DS:663B; 20040h bytes): 16 entries of 2004h, each a level's key
(+0386F: the location's type (3 for kind 3 indoors), province and level in the top byte, its id below; C0000000h
with `options` bit 0) then 1000h of notes (64 of a place and 60 characters) and 1000h of the cells packed four a
byte (+2425E: 0, 7, 0Eh, else as 0 to 3, the first cell in the top bits). `+03503` (a level entered, every load
at +264CC, a town's save at +261D7): the name's digits from `save_slot`, the record cleared (+034F1), then by
+24059's kind: 0 (kind 4, the wilderness) all 15h; else the level's entry (+03546: the file made from the map
segment if missing or not 20040h long, found by key, or else the next entry (`automap_next_entry`, round) made
with zeros), and a town's all 15h. `+24088` (the automap opening, a save, a load) writes the packed cells to the
entry at +1004h. The unpacking (+2428A) takes a byte's low bits first: the quirk `automap_cells_reversed`. A new
file (`+0356C`) is `level_map_segment`'s 64 KB from 0 written twice (FFFFh bytes each) and its first 42h; at a new
game's first level (cell's tick 95) the segment is still 0, so the file is the machine's first 64 KB: the interrupt
table, the BIOS's and DOS's data, the PSP, then the program's loaded code from MEM+01180 (quirk
`automap_new_file_low_memory`). The port takes those bytes from hook `automap_low_memory` (+03570, `ds:0:FFFF`,
Rrecreate D235); on its own it writes its map and zeros.

**Drawn** (+02F10): `automap.img`, the location's name (DS:0A22) in `font_a.dat` centred on x 7Bh at y 19h in
74h then 79h, 17h in 18h (not at location kind 3); the 60 x 42 cells at (25, 40), 3 x 3 each, the columns from
the window's last (+0377D: the view over 80h less 1Eh, 15h) to its first, coloured by +0303C from the map and
floor words, the seen value's darkness, `floor_limit`, the exits' and special walls; a second pass (but in the
wilderness) edges each cell with its neighbours' pixels where they are alike (+241E1, +240F1: its signed compares
kept). In the wilderness (`+02F9E`: `world` & 4 and `world2` & 200h; session `wildmap`) the colours are `+03161`'s
in one pass, every cell of the window, seen or not: a wall (a word above 0) of special walls 1, 5, 8 or 9 (DS:C918,
C91C, C91F, C920) 94h, another 30h; a flat (8xxxh) of `keeper_flat` 94h; else by the floor, whose words are its
textures' segments in the page frame (E000h on, 100h a texture): the second texture's (DS:9030's frame and 100h)
30h, from `floor_limit` (ECxxh) B4h, else nothing (the picture's parchment); the player's cell (DS:CCA4, the view's camera) its arrow (+24129) by the angle's
eighth. Each poll copies the buffer, then draws `pointer.img` at the mouse, its bottom row there (+036B6), what it
covers kept and put back next poll (+03698; DS:A888 & 2 says one is kept).

**Notes** (session `mapnote`). A level's 64 notes are its AUTOMAP entry's first 1000h after the key, each its key's
two words and 3Ch bytes of text: x the cell's (it grows to the left on the screen) or, in the margin right of the map,
8000h with the x on the screen; y the cell's or the screen's. `automap_draw_notes` (+032FE, at the end of every
+02F10 but at kind 4 and in the wilderness) draws each in 18h in `font_s.dat` (DS:6652, the font +02FFD leaves set)
through +09E0A: one whose x word is 0 is free and left out, a margin one at its x and y, a map one only in the window
(signed, A880..+3Ch, A882..+2Ah) at `automap_cell_place` (+03763: CDh less 3 a column, 28h and 3 a row). A click
(`automap_note`, +031FE) acts only in x 19h-117h, y 23h-B7h (+0346B): the pointer's place put back (+03698), then
`automap_find_note` (+033BF) takes the click's cell (`automap_cell_at`, +03745, into DS:A884/A886) and tests every
note (+0343C, signed: x & 7FFFh from the click's column to it plus the text's width in pixels over 3, y from the
click's row less 2 to it); found, its file place goes to DS:A892/A894. A new note: DS:1044 cleared (50h bytes), its
key the click's cell, or past x CDh 8000h | x and y, the editor at the click with its cursor 0. A found one: its
text copied to DS:929E (to its zero), DS:A888 | 1, the map drawn again without it (the note at DS:A892's place
skipped, DS:A888 | 4), which leaves the level's last note in DS:1044, then the text copied back over that; the editor
at its place, the cursor by the click's offset from it (+0A1B9). The editor (+09EE9): colour 6, the box 140h less
the click's x wide and 6 high, the text at most a quarter of that (3Bh at most). Ended: a found note written back
in its place (its x word 0 if emptied: freed), the key's 4 bytes and DS:1044's 3Ch; a new one by
`automap_write_note` (+23FB3, which the town's doors use too for the directions): unless `automap_note_noted`
(+23F1E) finds the same key and text (case aside) in a note not free, into the first free note. The bugs, each a
quirk: a click above the map's first row puts its note 5553h rows away, the division unsigned
(`automap_note_above_map`); a margin note is tested against the click's column and never found, so it can't be
edited and a click on it makes another (`automap_margin_note_never_found`); x 0 is both free and the first column
(`automap_note_column_zero`, a test shows it: no session reaches the column); a click past the level's first column gives a negative one, whose bit 15 is
the margin's (`automap_note_before_first_column`, session `mapnoteleft`: drawn at x 7FF6h or so, which wraps elsewhere); an empty new note is written
(`automap_note_empty_kept`). The bytes after a note's zero are written as DS:1044 holds them, which the files'
comparison checks.

## The world map's key (`core/src/travel.rs`; session `travel`)

`world_map_key` (+257DF, Shift M; the bar's map button with a button released): `travel_allowed` (+257AF)
refuses unless world_flags & 4 or DS:1A81 (a program constant, 0): "You cannot travel from here." (DS:5D0D);
then a boat (world_flags2 & 10h and 4000h, DS:5D56) and enemies near (`active_enemies`, DS:5D2A) refuse. Each
refusal is `message_box` (+17308) waiting for a click (`message_wait` +16E76, no sync point: the pass waits;
the port's `clicks::message_box`). Past them: +0A611, +0A602, `world_map` (+26F70; carry: a journey: DS:0FCE 0,
DS:C994 1, +25866, world_flags | 80h). No session reaches the world map: the start dungeon refuses. It needs a
session in a town or the wilderness first (a save loaded there, which the port doesn't follow yet).
Prior art: OpenTESArena `WorldMapUiState`, `ProvinceMapUiState`.

## The logbook (`core/src/logbook.rs`; sessions `logbook`, `logpages`)

`logbook_key` (+256C3, L; the bar's button 5): the screen kept, `logbook.img`, update_mouse and +077EC, then
`logbook_show` (+27EB8): EMS context DS:1030 (1Fh) mapped, `LOG.<save_slot>` (`logbook_file_name` +28013: two
decimal digits) read in the running game's folder into DS:9030's frame (E000h), cleared first (FA00h bytes) unless the
file is missing; missing or empty, "Your logbook is empty." (DS:78EF) at A0h,64h. Its loop (`logbook_poll` +2802C,
sync point `logbook_wait` at +28032): the joystick's mouse, update_mouse with the buttons it had ORed in (a click
stays down: quirk logbook_click_stays), the pointer, the screen, round again while no button; it closes (carry) on
the joystick's button 20h, Esc (+2805D) or the buttons down on the bar's right (exit: x 107h-127h, y B4h-C3h); the
bar's left (25h-4Ch) is Print (+280A2): with a text in the frame (its first byte not a NUL), DS:0FF5's lines to DOS's
handle 4, PRN (`print_line` +16AC7: each to its NUL and CR LF; the lines counted run over the NULs the line feeds
became, so what is printed isn't the log's lines: changes nothing, nothing reads it back), a form feed, and carry:
it closes. Clockwork's PRN is its NUL device, so no write fails and "Error while printing...." (DS:7908, +280DB:
the page read back, the text at (A0h,50h) in 10h) isn't reached. A missing log leaves the frame as the screens that
share context 1Fh left it, so Print prints what is there and closes if its first byte isn't a NUL (quirk
`logbook_print_reads_stale_frame`, shown by `lognone`: the hook `logbook_frame` gives a comparison that byte; the port
doesn't keep the memory, so played on its own it takes Print to find some, as that run did, and closes; the start dungeon's
log is an empty file, not a missing one). Closing: the palette black, the screen back,
DS:0D39 | 80h (`interface_state`), so `command_keys` +04C83 runs `interface_redraw` in the same pass: the
mouse to the view's middle (159, 61), world_flags | 2000h (the port's `interface_redraw`, which the load's
`level_entered` uses too).

A log with entries (+27F15; session `logpages`, from questebongive's end with a log of about 2180 bytes): each
entry is `&`, the date and CR, a line feed, the text (its own line feeds), ` *` (+27E3A). `log_marks_to_lines`
(+27F77) ends the text at the bytes read (DS:7906) and makes each `*` a CR with a line feed in the byte before it;
`split_lines` (+16794) makes each line feed a NUL: lines = feeds + 1 (the last a lone CR), pages = 1 + feeds / 13
(DS:137E 0Dh). `logbook_pages` (+2810A): each page writes the buffer to `log.$$$` (+28206), lets the buttons go
(+1775D), then draws up to 13 lines (DS:A87E) in DS:102E's font (teeny) at x 1Eh from y 1Eh, each copied into DS:1044
(+09CA0): `&` at its byte 0, 1 or 2 (past a short line's NUL the bytes before stay: only a line after a date
shorter than 2 bytes reads them, which the game's texts never make) is a date, drawn from after the `&` in 10h,
8 lower (DX pushed and popped around it), and the next line 16 below; the others in 49h, 8 apart; the CRs draw
nothing. A full page with more than one line left (a last lone CR line isn't counted for a page) shows "More..."
(DS:78DF) at (10Eh, AAh) in 0Fh and waits in `logbook_poll`: no carry (any click but Print and exit) turns the page
(pointer_drawn & FFFEh, the pointer off, `log.$$$` read back, +28230); carry leaves the pages only (+281D9 to
+281FB: the buttons let go) and logbook_show's own poll follows over the page, so exit needs a second click and
Print prints twice (quirk `logbook_exit_ends_paging_only`, shown by `logpages`; Esc is still down and closes in the
same pass). The pages' count and the lines left come out the same, so the loop's other ends (More... on the last
page, a page turned onto nothing) aren't reached. `log.$$$` is the presentation's (mapping's `[[file]]`).
Prior art: OpenTESArena `LogbookUiState` (only the empty text and a back button).

## Rest (`core/src/rest.rs`; sessions `rest`, `healed`)

- `rest_key` (+25606, R; the bar's button 7) calls `rest_allowed` (+25625): refused, a message box (DS:5CD2 with
  `active_enemies`; DS:5CF8 on a boat, world_flags2 & 10h, or in a town, world_flags & 4, outside the wilderness);
  in location_kind 4 the places 0Bh and 8 allow it, 4 (a tavern) has its own check (+1D324), the rest only after a
  load (`loaded_flag_80`). At the cell session's end a rat is active: rest is refused there. The sessions start
  from cell's tick 431 (no keys held, no enemies, fatigue short of its most).
- The refusals' boxes and the rest's own (`+15C2A`'s look: the caller's font, DS:1036's tiles, colour 60h) are drawn
  by the port (2026-12-23, kaeltemple's tick 3: "You can't camp here." in a town's street; the port had waited in
  the box undrawn, and the two dissolves' seed steps it lacked showed only at tick 818's next dissolve). The R key's
  box comes after the weapon's picture (`+0493A`, before the hotkeys `+25520`) and before the compass: the port
  marks the hotkeys' place (`Drawn::Hotkeys`) when one showed a box, and the box is drawn over the weapon.
- The box tiles current (DS:B038, 2026-12-24): the segment of the set `+09AF8` last made current, which every text
  box (`text_box`, `+0965A`) is drawn in. The tavern's refusal ("You must first rent a room.", `+1D333`: DS:1026's
  font, 60h) is drawn in them (`CURRENT_TILES`; `kaeltavern`'s tick 672, marble's, now matches whole); so is the
  store's "Your inventory is full." (`+21299`), whose font is the current one too, which the presentation doesn't
  keep: still said by `unported`, no session reaches it. B038 is written only by `+09AFC` (`mov [B038],ax`), reached
  from 57 far calls of `+09AF8`, 18 near calls of `+15C2E` (DS:1036's) and command_keys' arrival (`+04AF2`, DS:1036's);
  a scan of the image's call encodings (2026-12-23), complete where the analysis's callers miss code outside Ghidra's
  functions (`+15C2E`). The sets: DS:1034 `brass.cif` 8 by 8 (10 calls), 1036 marble (33), 1038 `parch.cif` (3, and 2
  after loading it), 103A marble2 (6, and 1 after loading it), 1284 and A89C `sppart.cif` (`+16C52`, `+179E9`). The
  presentation keeps it (`box_tiles`, mapped from `box_tiles` and the sets' words, `tile_sets`, `tile_set_spells`,
  `tile_set_spellmaker`): each box drawn makes its tiles current, and where the original sets them with no box after
  in the port a `Drawn::Tiles` says so: the start-up's marble2 (`+21FBE`), the sheet's (`+12669`, `+134A9`), the
  creation's parchment and marble2 (`+13E6E`, `+13EA5`), a lock's chance's brass (`+16D44`, each `skill_chance`), the
  Spellmaker's sppart (`+179E9`), the haggle's brass (`+1996B`), the guild's set-up's (`+1C7DC`), the room's days asked
  (`+1D6E0`), the template text's marble (`+1BDD9`, `+1BDEB`, after its variant's pick), a pile's item taken
  (`+24C39`), the status's (`+25922`), the level check's (`+26B7D`, `+26B8C` at the screen's end), the world map's
  (`+26FD1`), the logbook's (`+27EDB`). The presentation follows every record of a pass in order for it (not only
  those a world's pass draws). Checked against `rrc watch SESSION box_tiles` on 16 sessions, one or more for each of
  those sites: the port's tiles after each tick are the original's (the template's and the pile's were found so).
- Drawn, the rest's boxes met two orders the census of 0bedc6d showed in 13 sessions' pictures: a room's rest's
  third pass draws its hours (`+15E6F`) and copies the buffer to the screen (`+09466`) before its box, so the box
  dissolves over the pass's view and text, not over the last pass's screen (`Drawn::RestShown`, the box's own
  record); and after a vision the sky's colours (`+15F50`'s `+22C81`) are set before the box, which dissolves in
  them (the vision's records drawn before the box take the pass's `SkyColours` in order).
- `rest` (+15B8E): `rest_fatigue_most` (DS:1014) = (attributes 0 and 5) << 6, `rest_hours` 0, then CAMP OPTIONS
  (+15C57) in the choice box: C (camping a while) puts the actors away (+15BF9: enemies' counts 0, every actor
  gone, the enemies first through +0269E), `rest_mode` 1, and asks the hours (+15FFF, +16140: the text editor at
  (FCh, 44h), 20 x 12, 3 characters, Esc empties it; DS:4980 its buffer; +1619C digits only, else asked again;
  +052B6's number; empty or 0 ends the rest); then `rest_hours`, an hour's recovery at once and `peaceful` 1. U
  (until healed): `rest_hours` 1, `rest_mode` 0, +15C85 ("You don't need to rest.", DS:4A05, unless fatigue + 60 is
  below its most, health below its most, or a caster's spell points below theirs), the actors away, `peaceful`,
  and a first pass (+15D70).
- Each pass (`+15F75`, from command_keys after `+03F7E`): an active enemy ends it with "There are enemies
  nearby..." (DS:49E9, a message box), a mouse button down ends it; else +15EAF (a while) or +15D70 (healed):
  `rest_passes` + 1, 20 game minutes (+0142D: each minute's events, the hour's with `peaceful` rolling an
  encounter), each third pass an hour's recovery (`+2917C`), `rest_hours` - 1 (a while; at 0: +06BDE's wait, the
  vision if due, "You wake up..." DS:49C3) or + 1 (healed, until nothing needs rest: the end, the vision if due,
  "You are healed..." DS:49B1). The end (+15C41): DS:0D39 | 80h (the interface drawn again), `peaceful`,
  `rest_hours`, `rest_passes` 0.
- `+2917C` (an hour's recovery): `+2927E` (attributes under their base gain endurance / 10, then `record_derive`),
  health (its most x hours: 16-bit) x (health bonus +53h x 5 + 60, + 20 for class 24h) / 1000, with DS:21FD's room
  bonus by `rest_room` (DS:13C8; class 0Fh adds the health bonus) x hours, at least 1: a rest in a dungeon or a street sets it to
  0 first (+15DF2, +15F16, +16062), one in a tavern's room doesn't (quirk `room_rest_bonus_last_list`); fatigue (most x hours / 1000) x
  (bonus x 5 + 70); a caster's spell points their most x hours / 8. DS:A886, A888 and 12D0 hold its numbers: words
  other code uses too (`scratch_*`, ignored).
- After the vision (+1ECEF, due once at level 1 or more with fewer than 8 staff pieces: +1EC80 sets DS:0F76) at a
  camp's or a healed rest's end (+15F50, +15E4B; not a room's, +160F5): the sky's step DS:3C8B FFFFh and +22C81, so
  the palette's colours 1 to 8 are the sky's again over the place's palette the vision's end loaded (+25866); indoors
  too, a drawing slip the game goes on the same through (`questvision4`'s tick 41).
- A tavern's room (sessions `roomrest`, `roomrestask`, `roomrestno`, `roomrestclock`, `roomjob`): C asks the hours,
  `+1D7C4` (`rest_mode` 1: DS:12C4 the asked, `+1DAE8`): the minutes left to the room's end (DS:12CA) rounded up to
  hours; none (left below an hour) ends the room (DS:12BC and 12BE 0, the time-up box DS:747A, DS:1019 0; unreachable
  in practice, the room's file read already zeroing its hours then); asked at most that and at most the room's hours
  rests them; asked past the room's hours, or past the time, a Yes or No box ("You only have %d remaining hours. Rest
  this long?" DS:7444, letters DS:72EA, options DS:72ED, `+1DB23`) with the smaller of the time's hours and the room's,
  Y resting that many, N ending (`+04EFD`: the view cleared). The asked hours' rest (`+16097`) sets `peaceful` 1 first
  (`+160A0`), so the day's check sees a rest; each hour the enemies' check (`+1612B`): one active ends it, `peaceful`
  0, the room's file written, the view cleared. Until healed (`+15CBF`, U) its check (`+15D64`) returns without the
  file's write (quirk `room_rest_woken_unsaved`, unshown: no session has an enemy then). `rest` keeps `clip_rect`'s
  bottom and sets it 92h while it runs (`+15B8E`, put back at `+15BB4` and `+15BF0`): a message box in a room's rest,
  which runs within it, centres on it; a camp's passes, after it, don't. An hour's encounter in a game loaded
  (`roomrestwoken`, `loaded_flag_80` by an edit) makes creatures placed near the player (`+1A314`, `+25D0A`, whose
  end takes the house's keeper and people out of the map, `+050B9`: `wake::place`), none active, so the rest goes on:
  an enemy ending a room's rest is still shown by no session.
- Not ported: a room's rest's mode after a vision played live (+16118).
- The choice box (+11B4E, +324BA; its poll the sync point `choice_wait`, +32658): the mouse read once before the
  poll's loop (+3264E); each poll: the left button picks (the row whose box top the mouse is at or below, once
  the buttons are let go, the mouse's place kept over that wait), the right button or Esc cancels (-1, flags
  4000h), a letter (DS:4945 "CU", uppercased) picks; else update_mouse and round. Its layout: title and options
  measured (+09A0C: padding 5, DS:1026's font, DS:3A7C), their heights centred on row 100, boxes in marble tiles
  centred across `clip_rect` (bottom 92h in rest). `+053AA` keeps the mouse to the options' boxes: the driver's
  ranges (INT 33h 7, 8) and, with the game's mouse outside, its position at their middle (INT 33h 4), the program's
  own changes to the driver (`Mouse::set_bounds`, through the runtime's `mouse::MouseRanges`, Rrecreate D133).

## Random encounters (`core/src/encounters.rs`)

- `+1A1BA` runs from the minute's event (location kind 0, or with world_flags & 4 clear in a town or while not
  `peaceful`) and from the hour's (in the wilderness or while `peaceful`): none with NPCs or enemies active,
  `player_flags` & 200h, or the player's cell a raised platform (+1A849). `+1A21A`: the chance (DS:6810 by location
  kind, +5 at night or while resting in a dungeon) and the kind (dungeons 7; the wilderness DS:0A50, at night + 7;
  a town's places their own); `+1A2A0`: at night, days F3h and 11Bh of the year give 25. A roll (`+16EB2`) below it
  makes kind's creatures (`+1A314`'s encounter path, `wake.rs`): the record from segment 3276's table (+40B8, 55h
  a kind) by a level rolled about the player's (`+1A387`, `+161BE`), 3 bytes from +455E (how many, the creature, a
  person's class); a quest after that creature stops it (`+1BADC`, `+1BB11`); made (`+1A4CD`, `+1A52F`: as many
  as free enemy actors) and placed on free cells near the view (`+25D0A`, `+01B19`).
- In the start dungeon by day the chance is 0; resting, the first hour's roll made two rats in both rest sessions.
- `+1A032` (each minute): a quest's monster, only while the first quest under way (DS:0E6E, bits 6-7 of +4 1)
  isn't of kind 6 (`+1B8CA`); not ported past that.
- Not ported: an encounter's record when its level has one match and the roll is odd (DS:A838's left-over word),
  the staff's vision before one (`player_state` & 8000h, +1F25C), people (+1A553).

## U, P, C and the status line

- U (`key_u` +2576D): the usable items (`+193CA`: category 3; kinds from 80h worn or from 8Dh, not 88h; else worn
  and magic, category 2 in hand 0 or an effect on no attribute) listed into DS:9686 (their count DS:127C); none,
  nothing. The list (+25B18, +31C30) and using one (+19427: 8Fh +23991, 8Dh +2393A, else +2A4B3) aren't ported.
- P (`key_p` +25699): "Select target for pilfering..." (DS:5B5C) until cleared and `player_flags` | 1: the next
  pick steals (+1F4AC's +200B7 on a creature; a locked door's lockpicking, +28D4E); `+256AF` (from +1F4AC, the bar's
  right click +28542, +28D0B) clears it and the text. Stealing from a creature (+200B7) isn't ported; a lock's
  picking is ("Theft and the crime", pilfering).
- C (+2568D): `cast_spell` (+2598A) unless `player_flags` & 8, which the sessions' player has: no session casts.
- The status line: `status_text` (DS:061A, near; its segment DS:061C always the data segment) and `status_timer`
  (DS:061E): `+00511` in command_keys (after the cell's message) draws it centred at (A0h, 14h) in 70h and 9Fh and
  counts it down; FFFEh (input_frame's, with `view_click_modes`' third word: DS:7F35) and FFFDh (P's) last until
  cleared. Writers: the speed keys and F4 (10 passes), +1F4AC and +24DD1 (DS:7979, formatted), +2998C
  (DS:7C4B, DS:7CD3: 15 passes), the load (0).
- DS:7979 (`status_formatted`, mapped as `formatted`, 48 bytes before `bar_pointer_shown` at DS:79A9, a zero at DS:79AA and the
  program's texts from DS:79AB, "Locked."): the texts formatted for the status line or a message. A text and its NUL
  go over its start, the rest as the texts before left it (the start dungeon's "You open door with a Ruby key." is
  in most sessions' tails). Its writers (the program's `7979h` references, 2026-12-08): F2's "Your position is %d,
  %d." (+04964, 0Fh passes; ported), "You see a %s..." (+1F4FD), the coffer (+2396F), a key's message (+24DD1:
  "You have found %s key." with AH 1, "You open door with %s key." with AH 0, the key's name DS:342B's by (key − 1)
  % 12; a message box with DS:12BC nonzero, else the status line for 1Eh passes; DS:12BC (`loot_kind`, mapped) is kept
  whole, its writers below, and session `keystatus` sets it 0 for the gate in `cell`), a broken item (+2AC76) and the
  right button's naming (+28E75). An automap note copies its 60 bytes from it (`+23FB3`), so its tail is saved.
- The right button released on a faced cell (+28355, `+28E75`; sessions `namedstore`, `namedtavern`,
  `namedtemple`, `namedguild`, `wildinn`, `wildtemple`): in the wilderness, a wall of one texture (its word positive,
  its bytes alike) that is special wall 3 (an inn: "%nt") or 4 (a temple: "%tem"), by DS:67FE's kinds (FF FF 02 04
  05, FF past), named on the place's seed (the wilderness window's chunk, one more past 2000h: `+2E3A1`, `+2E7D6`;
  the draws 17h and 17h, or 3 and 5, undone with the text's). In a town, the door looked up among the first count
  of the taverns', the temples' and the stores' lists (`+28F72`, quirk `faced_door_past_its_list_count`; from CX 0
  its `loop` would go through the segment, noted), named as `+1FE79`, `+1FEFE`, `+1FF66` (a store's: DS:8A52/8A54
  its cell, its codes filled with DS:CB5E FFFFh) or "Mages Guild" for the guild's texture; 14h passes; then noted on
  the automap (`+23FB3`: the 60 bytes into the level's entry's first half, in the first note whose x word is 0,
  unless a note of the cell has the name, compared case aside, `+23F1E`). The naming runs in the port after the
  walk (`Arena::faced_named`); both buttons released in one pass is noted.

## The command keys' smaller steps

- `+048BE` clears `player_flags` 4000h every pass (a loaded SAVEENGN can bring it): the port's `slow_down`.
- `+048CF`: `world_flags2` bit 0 the record's +1050 (flags2) & 80h; `light_radius` 140h, or with flags2 & 100h
  (a light spell) DS:1020's record's +22h x 256 + 200h. `+0492C` (+295DA): `player_flags` | 8 for a class without
  20h (no spells: C does nothing). `+04B84` (+00390): indoors `light_levels` 14, 13, 14; outdoors by
  `time_of_day` (100h to 300h, its tables DS:3D46, DS:3D66; not ported).
- world_loop's `+0A3F9` (+0A5D1): the clip the view's rectangle (DS:C39C) again, DS:C3D6 its middle column (plus
  DS:CB86) and `bob_height` its middle row, to which the walk's steps add.

## A new game and a level's load (`core/src/new_game.rs`, `core/src/inf.rs`; session `cell` from power-on)

- The main menu's New game, after the creation (+0113E): the cinematic +1ED99 (template 578h), +2204C once (DS:3B07
  bit 0): the creatures' records (8 of 20F0h bytes all, DS:1042), DS:1B94's 101 words (i x 28F5Ch's high words),
  the clock (+013FC: 548D0h minutes, the date's words B7h, 8, 0, 0Ch, 0, the week 16h, +016F7), +03C4C, `weather`
  (+148F3, DS:0A5A: 36 places, each by its climate DS:3532 and the month's season DS:3526 one of five, DS:3556),
  the spells' files +2A381, `player_state` | 2000h, the start-up's flats +22014 (DS:3B08's names: `flat_base`
  their count, 28); then +261E9, `player_flags` & 7FFFh, +0102E, +00C66 (start.mif, "Imperial Dungeons").
- +00997 (a level's defaults: NORMAL.LGT, `dark_colours` 70h, `music_level` FFh, DS:CB84 0, `player_state` |
  800h, the flags' bits cleared), +00AA9 (the buttons' release, `level_text_count` 0, +22B9B: `world_setup`,
  `held_items` and DS:0F88 FFh; +01776: the actors' flags 4000h, C000h from 15; +03503 the automap's files), then
  world_loop, whose entry (+0A26F) loads the level (+0A4ED: `load_level` from DS:C37F unless DS:CD5E, a loader of
  its own, or `#`); world_setup set DS:CD2A (+04632), DS:CD2E (+04531) and DS:CD42 (`level_entered`).
- `load_level` (+0E880): the MIF's MHDR (61 bytes, `level_header`: +2 and +10 the starts' x and y, +18 the level
  index, +21 the width, +23 the depth), DS:BB0B the next level (FFh none), past `level_number` LEVLs (+0EB88), the
  level's chunks (`read_level_chunks` +0E930, to a LEVL or the end): LOCK (DS:C624, 3 bytes each), TRIG (DS:C766, 4
  each), TARG (DS:C6E5, 2 each), TEXT (EMS at `texts_offset`), LITE (DS:BC90, 6 each), FLOR and MAP1 (+0EAE4:
  a u16 size, LZHUF, the header's width x depth words into 128-word rows, FLOR's plus the page frame's segment
  E000h; +0F321 fills the rest with E000h, MAP1's too), MAP2 (`world_flags` | 4), NAME (DS:C294), INFO (the INF's
  name into DS:E2BE, DS:CB84 then it). The view at the first start unless `world_flags2` & 200h.
- The INF (+0EC03): DS:C2B5 its name; `box_heights` from DS:CC04 (x C0h/256 outdoors); +0F366 marks the textures
  and flats the map uses (DS:A29E..: with `world_flags2` & 400h only those are read again); `flat_records` (DS:CD9E,
  790 bytes) 0; DS:8FAA's page entries 0; `exit_walls` FFh; DS:C934..C994 FFh (the `*ITEM` kinds); DS:C867 (the
  sounds by number) and `special_walls` FFh; the light tables in each texture page (+0B174). Then its text
  (+0742C into DS:BA54): `+0F1DE` past blanks and `#` comments; a section by its 4th letter (A flats, U sounds, X
  texts; O floors and L walls set DS:C8EF's bit 7: how +0F15C turns a texture, +07706 or +0B15B); a `*` keyword
  (DS:E35B: CEILING +0EF7A, DRYCHASM, WETCHASM, LAVACHASM `chasm_walls`, LEVELUP, LEVELDOWN `exit_walls`, MENU n
  `special_walls`, BOXSIDE n `box_sides` DS:CB49, BOXCAP n `box_caps` DS:CB39, TOP n DS:CD06): each the next
  texture's number (DS:A86A, from 1), others (DOOR, TRANS...) skipped; a texture's file (+0F0BC: as many as its
  4 KB reads, or with `world_flags2` & 400h an IMG's 1 and a SET's `#n` unless marked). `@FLATS` (+0ED0D): a flat
  line (+0F22D) its record at `flat_base` + DS:A86C (Y +0, H +1, N +2, F +3, any other letter +4), `*ITEM n` DS:C934 +
  n the next flat's number; then the flats' pictures (+0BED8: DS:CA97 + n their frame counts, `flat_pictures`'
  +894 the next free flat). `@SOUND` (+0EDAD): each line a VOC's name and its number, DS:C867[n] (`inf_sound_numbers`, FFh first) the line's
  place among them (a line without a number 0's; the port's `level.sound_numbers`; the ambient sound sets its own
  20h to 20h as it plays, +02846), the hook DS:CD4A. `@TEXT` (+0EE13): the
  texts into EMS, `*TEXT n` DS:C8A7[n]. At the end DS:CD2E's tasks, DS:CB84 0.

## Loading from the main menu (`main_menu.rs`, `Arena::load_closed`; session `mainload`)

`+0117E`: the music let go, `first_game`, the screen black, `pal.col`, `player_state` | 4, `load_screen`. With that
bit `load_screen` doesn't go through `+262FF`: `+262D9` sets `player_flags` | 4000h, DS:C38C 0, DS:BA76 the far
pointer of `world_setup`, and calls `+0A232`, which is the way into world_loop for a load: wall height, the view's
height, `+0A49C` (`floor_limit`, the rain, the moving lights 8000h, the view's tables; no `load_level`), `savegame_read`
(the game block, DS:BA72 hook, moved_position, the map and floor, then DS:BA76's `world_setup`, which with bit 4 runs
`saveengn_read`, clears the bit and does the light's time; liquid FFh; `read_inf`; `+0DA8E`; `+0E5C9`), `[CD42]`
(`level_entered`), `+0A606`, and world_loop's top. It never returns to the menu while the game runs.
`level_entered` returns early with `player_flags` & 4000h, as both a new game and a load have: **the rest of what it
does in a dungeon (+29C5C, +0081A, +237D0, +1B8EC, +24330, +23ADC, +047D7) runs only for a level walked into**, and
walking between levels isn't ported (`wall_hit` +0F76F, the exit walls). **No session can reach it yet:** the start
dungeon has one level, its exit leaving for the city; slot 0's dungeon has two, but the level it's saved in (0) has
only the wall up, at cell (39, 1) (value 13h, no 12h in its map), and up from level 0 leaves the dungeon too (DS:CD4E).
Both need outdoors first, or a save on a level with a wall down.

**Cancelled** (session `loadcancel`): Esc at the slot list (`+267D1`) returns the load screen's carry, and `+011A7`
goes to the menu's round at `+010E2`: no intro, no music (`+0117E` let it go), `player_state` keeping the 4 until the
next choice. **Drop to Dos** (`+011B1`): the music let go, then `+220CD` as the game menu's DROP TO DOS (its files
deleted, the program's end). **The game menu's NEW GAME** (`+25A47`, session `newgame`): `town_back`'s x 0,
`world_flags` | 80h, `player_flags` | 8000h, the running game's log and towns' files deleted, the menu closed; the
next pass's top leaves the place (`+0A453`), the loop over places returns at the flag (`+00CDF`), start_game too, and
the game's main clears it (`+010B0`) and runs the main menu with its intro, as after a death.

**How a loaded place ends** (2026-12-26, `core/src/places.rs` `Caller`, `LOADED_FRAMES`; mapped as `place_frames`, the return
addresses at SS:0BFA, and `menu_return`, 1094h under the main menu's load and 10AEh in a game begun new). What runs as a place
is left is what called the pass: the loop over places (`+00CAD`), which goes on at `+00ED5` by DS:4BD0 (`town.entered`), or
`start_game` for a new game's start dungeon (`+00C98`), which has no `+00ED5`. A load by the game menu leaves those calls as they
were, so the first place left ends as the one the game was loaded in (quirk `load_place_end_by_caller`; `wildstartinn`, the
start dungeon's load of a save in the wilderness, an inn entered and left into a town). A load from the main menu gives the loop's
calls (`+26509`), past the end of `enter_level`, whose rest isn't run once (quirk `menu_load_place_end_skipped`; `menuloadleave`),
and stays inside the menu, so its game's end goes back to the menu's round (quirk `menu_load_game_end_skipped`;
`menuloaddeath`, `menuloaddeathexit`, and `menuloadnew` for NEW GAME).

**What a new game leaves of the last** (`menuloadnew`, `wildstart`, `newgamesecond`): `+13DD8` clears 41Eh bytes of the record,
the known spells in them, and not the location (DS:0A22), so the home made after the race (`+1421B`, `+15428`) is a dungeon's where
the last game was in one, or the Imperial City's (quirk `new_game_home_from_last_game`): `+1544C` makes it of the world map's
destination, none after a journey (`destination_name`, `destination_place`), and the province shown last (`province_shown`). The main
menu's screen of buttons begins its first round by waiting for the button to be let go (`round_begun`).

**Save files' floor:** the file holds the floor's cells without the page frame (`+0A665` writes with `-[9030h]` added,
`+0A72E` adds it back). The port had this wrong both ways until 2026-11-08 and only agreed with itself.

## The player's death and a game loaded after it (2026-12-10; `core/src/death.rs`, `core/src/new_game.rs`, `core/src/saving.rs`; session `death`)

- The death by a blow (`+26B14` from `bite`): the record's flags | 100h, `world_flags` | 80h (the loop left at the
  pass's end), the status records on the player let go and the flags' low byte cleared (`+2EC54`, its `+2EC7D`
  unconditional, whatever was let go), the missiles none (`+2A9DF`). The loop over places
  (`+00CAD`) then plays the death's cinematic (`+00CE1`: vision.flc with none of the main quest's pieces, jagar.flc
  with some, none at nine) with the song's name offset FFFFh at `+00CD3`: `+2FA0F` starts nothing for it (`+2FA20`).
  `+23040` (every cinematic) empties the key queue first (`+0710E`): a key left from the world would end it at once
  (`+065CD`), as the port's did before (one narration chunk of three).
- `pointer_drawn` 400h: set by `+23086` as each cinematic plays (and by `+223E5`, the class's questions, with 40h: their CELs' palettes not set),
  cleared by `+1EE24` just before, and at the quest's end by `+1F2D2` (before walk.flc and aflc2.flc, over a cleared
  buffer) and by `+1F429`, its last instruction, after the key; staff.flc and king.flc play with it as the first
  cinematic left it (the census of afe99d4 found the port clearing it before them, by `questfiregem`'s tick 18). With it, `+0618F` (AX 2) draws
  an FLC's frames over the buffer within the clip, colour 0 left out (`+05A6A`); without it the buffer is cleared
  first (`+0942A`, `+059D8`). So the intro after a death draws SCROLL.FLC over the quote (QUOTE.IMG) its story
  showed, where from power-on it clears it: the quote's letters stay under the scroll, green in its palette (the person saw
  it: quirk `scroll_film_over_last_picture`, begun fixed). Mapped as `flc_over` (`pointer_drawn`, mask 400h).
- The game's main (`+010A3`): `player_flags` & 7FFFh, the clip the screen's, the intro (`+01246`: its song and
  show), the main menu (`+010C9`). The main menu's first pass ends at its wait before the pointer is drawn
  (`Drawn::MainMenu`).
- DS:3B07 bit 0 (`first_game_done`): `first_game` (`+2204C`) runs once, setting it; after a death the menu's Load or
  Start keeps the clock, the weather and the records the game had. DS:C3B0 (`level_task`, the far pointer's offset
  4632h, `dungeon_loaded`) is set by world_setup at `+22A63` and never cleared, so the load from the menu after a
  death runs `dungeon_loaded` in `+0A49C` (`+0A4D8`), which from power-on is none; DS:CD2A's task is cleared by
  enter_level (`+00AE1`) as the world loop ends, none either way. world_setup with `player_state` & 4 takes the light
  from the clock (`+016F7`). `+0A261`: the kept clip back after `level_entered`.
- `saveengn_read` (`+2631B`) begins with the missiles none (`+2A9DF`), the renderer's lists emptied (`+0C015`:
  clear_pass_tables) and every hit effect gone (`+027AE`: the 23 records' flags | 4000h), before the files are read.
- Session `death` (from `dungeon`'s tick 440 by a scenario: the player's health 1, the rat bites; the intro's story
  skipped by keys, the main menu's Load game, slot 0) matches whole: 45 ticks, every field, frame, picture between
  ticks, sound and saved file.
- The collapse from fatigue (`+29024`, `death.rs`): the minute's fatigue (`+29012`) below 0 makes it 0 first. With
  enemies active (`active_enemies`, DS:0FFB) "You drop from exhaustion and quickly fall prey to monsters...."
  (DS:7B6A), then the death (`+26B14`). Else the view's rectangle cleared (`+04EFD`, `view_cleared`); in water
  (`world_flags2` 10h without 4000h) "Fatigue overcomes you and sends you to a watery grave...." (DS:7B2F) and the
  death; else "You are so fatigued that you simply drop where you stand. One hour later...." (DS:7AE0), `rest_room`
  (DS:13C8) 1, an hour's recovery (`+2917C`) and 60 minutes (`+0142D`). Each box in 60h, DS:102C's font and DS:1036's
  tiles (set by the two deaths' paths, the world's current ones on the third). The minute runs it after the level's
  check: `player_state` & 20h skips the fatigue; in water 30 more fatigues a minute (12 for race 7), each a collapse
  below 0, until the player is dead. The minute comes after the compass in the pass, so the view the pass drew is
  under the clear, and the box is drawn over the cleared view, which the pass's copy shows (`Drawn::Clear` before the
  box). Sessions `collapse` (from `dungeon`'s tick 180, no enemies active, the fatigue 5: the hour, 165 ticks) and
  `collapsemonsters` (from its tick 440, enemies active: the box, the death's cinematic begun) match whole; the files
  of the latter compare after its last tick's pass, where its death writes the automap (Rrecreate D263).
- The death by a creature's spell (`spell_effects.rs`): its harm comes in the pass before `input_frame`, which draws
  the gauges with the health below 0, empty, on the screen and in the buffer (`+290B8`); the pass runs on to its end
  and the loop's next top (`+0A453`, `world_flags` 80h) plays the death's cinematic, with no sync point between. The
  port draws the pass's gauges before the cinematic only where its pass ran `input_frame` (`gauges_drawn`). Session
  `deathspell` (from `questgrovepiece`'s tick 23, one cell from the third piece, a caster near, the piece not
  clicked; to the main menu) matches whole, from its tick 1 too since 2026-12-22: its one pixel (312, 61) was a
  blended creature's pixel of value 14, which reads the light tables' block's 15th table (+E00h) at what is under
  it; a blended creature's placing fills that table (`+25DCE`) and `+0AAA2` makes it again (16 zeros, the dark
  colour) at a level's load, the fog's change and a game's read. A transplant now gives it (`light_block_blend`), and
  `Drawn::DarkTable` (each `+0AAA2`) makes it again in the port too. `questgrovepiece` from its tick 22 differed in
  the whole floor and ceiling: its eye jumps at that tick without the planes' tables built again, so the next frame
  casts them from the tables built at the old angle (128 for 256), until a build (a turn); a drawing slip of the
  original that changes nothing the game does (the planes' pixels alone), reproduced. A transplant gives the tables'
  memory, and what it was built at is now found from its first rows (`planes::Planes::held_build`).
- The death by a status effect (`+2F0C9`): the status step in the minute, after `input_frame`, takes the health to 0;
  `+26B14` then marks the interface stale and `command_keys`' `interface_redraw` draws the gauges again, empty. The
  next pass leaves the loop at its top (`+0A453`) and draws no gauges. Session `deathpoison` (from `dungeon`'s tick
  180 by edits: a poison's record on the player, kind 1, health -5 a step, and the health 3; to the main menu)
  matches whole.
- The death by a zero attribute (`+268AF`, the minute's check `+26864`: an attribute of the player's 0 is its death,
  `+26B14`), and, the player dead (quirk `zero_attribute_creatures_when_dead`), each creature in use not dead with a
  zero attribute: its health 0 and `+2B0B0` on its record (`death::zero_attributes`, `Arena::record_harmed`), its
  actor the first from 15 whose +12h is the record. `+2B0B0` leaves DS the data segment after a kill or none, so the
  loop goes on through the data segment's bytes as records (quirk `zero_attribute_loop_in_data_segment`, noted as not
  ported where a record follows; fixed, the creatures' segment kept). Session `zerokill` (from `dungeon`'s tick 440 by
  edits: the player's personality 0 and the last rat's) matches whole and shows the first quirk.
- Not ported: the collapse in water (no session reaches water), a new level's screen in a collapse's hour (`+29087`).

## Spells (`spells.rs`, `missiles.rs`; sessions `cast`, `heal`, `dart`)

Records: 85 bytes (prior art: OpenTESArena `ArenaTypes::SpellData`): params 6 x 3 words at +0, target +24h, element
+26h, flags +27h, effects +29h, sub-effects +2Ch, attributes +2Fh, cost +32h, name +34h. `+2A381` reads SPELLSG to
3276:0 (128) and SPELLS to 3276:2A80 (32); a number's bit 7 picks the player's own.
- `cast_spell` (+2598A): the list `spell_choose` (+2A2FB) sorted by name (+00B9C; **one spell isn't sorted and DS:1044
  stays as it was, whatever it holds picks the spell**: quirk single_spell_stale_row, its kept path not ported yet), in `panel_list` (+25B18, spec
  DS:5AF4, the panel's own rows at +37h and thumb at +4Dh, which is why the port swaps `list` and `panel_list`).
- `cast` (+2A40F): DS:05BE & 200h "Silence..."; **the cost is record +32h / (level + 1)**; "Not enough spell
  points..."; `spell_begin` (+29DEA): a record of `active_spells` (DS:7F86, 8 of 16h). No target (+24h 0 or less, flags
  without 80h): `spell_on_caster` at once. Else `spell_target` (+29EC9): status text (DS:7F35 to touch, 7F4A aimed,
  7F62 a place), `weapon_blocked` the record, `spell_aim`, `input_flags` & FFEFh, `weapon_type` none.
- The click: `+28BE2`: flags & 80h or target 2, 3, 4: `spell_thrown` (+29CF0); target 2 and 4 `missile_launch`; target 3
  all around the moved position (`spell_at_place`, `+2D6A9` in the 21 cells of DS:8451; the caster not); flags & 80h on the
  caster (Wanderlight, +29F60: a missile with its own light). Target 1 (touch) goes on as any click: the view picks what's
  under it, and `creature_picked` (+1F4C6) throws it at an enemy within a cell (`+20042`), with blood 19h; else "You see a
  %s..." (status text 7979h, formatted, the port's `status_own`).
- `spell_effects` (+2CDDC): for the three effects, handlers at DS:83E2 (base +2CDD0 + the word), sub-effect tables at
  e.g. DS:8442. Ported: 0Ch sub 1 (`+2D318`, heal), 13h (`+2D563`, Open: `view_click_modes`). Numbers: first pair `range(w0, w6+1)`; second `range(wC, w12+1)` x (level + 1 over w18). The caster's own
  (target 0 or less) skips `spell_resisted` (+2D808).
- Missiles (`missiles` DS:7DBC, 12 of 1Ch; `missile_count`): launched from the player's place, z = -(height) / 2, the
  angle from the mouse off the view's middle; a hand picture by element (DS:7D49: `fire.cfa`...), whose frames are the
  missile's delay and `spell_shown`'s length; `moving_lights` (DS:BB0C) carry their light. `missiles_step` (+2A131)
  after `update_actors`, each listed for the view (`+0FDEA`, its frame +0Dh and last frame +0Eh); `+0E106` copies the lights
  to the view's. The hands: `interface::spell_hand` (+2A718), at the picture's place and mirrored at x 9Fh.
  What a burst or a hit does: `missile_struck` (+2A6A8): target 3 and 4 all around, else the actor in its cell.
- Element 5, none (2026-12-12; sessions `spellnoelement`, `spellnoelementnear`): the Spellmaker gives it to a spell
  none of whose effects DS:5458 marks (0, 1, 4, 6, 7, 9, 0Dh, 0Eh, 15h are marked), so an aimed Heal is thrown as one.
  `missile_picture` (+2A5D3) gives state 5 (the missile's 11h, fire's) with no hand's picture, no roll and
  `spell_shown` as it was, and leaves DX alone: `missile_launch` holds it DX less one passes (+2A01D), DX the pointer's
  height the mouse zones left (+28667, kept at DS:7A4E: 12 in the view, read with a hook of DX at +29FD2), quirk
  `missile_no_element_held_by_pointer` (shown: the fix flies at once). The view's mover throws a waiting spell in the
  click's pass before the command keys pick an enemy within a cell, so `creature_picked` meets a spell other than a
  touch's only when a click mode took the click (not ported, noted). Target 3's place at what is kept (+29D18, the
  active record's +14h at or over 0) is never taken: +14h's writers are `spell_begin`'s FFFFh (+29E07) and a creature's
  cast's FFFEh (+29E67) alone.
- Sessions, each with one spell from `dungeon`'s tick 440 (a rat ahead; edits: a class 35 caster, `known_spells`, the
  no-spells flag): `strike`, `hit-N` (the far spells at the session's level), `h-N` (at level 30), `t-N` (touch: the click
  at the rat, x 181, y 111), `a-N` (area), `w-3` (Wanderlight), `pass`, `pit`, `lock` (below). The list is sorted by name.

## The creatures' spells (2026-11-22; `core/src/creatures.rs`, `core/src/missiles.rs`, `core/src/wake.rs`; session
`questgrovepiece`)

- A creature made (`+1A62E`) has its spells' count (+366h) and its first spell (+367h, the type's `spell_list`): the
  race's own (5: 0Ch, 0Bh: 10h, 0Ch: 3Fh) or from DS:2DC4's table from race 0Fh on; casters' further spells
  (`+1A7E9`) not ported.
- update_actor, a creature wandering or not near (`+01ED7`): unless silenced (+41Ah bit 9), an NPC of a casting
  class (+5 & 20h, `+01EFD`, not ported) or a monster with spells (`+01F43`): its sight (`+0234B`: the cells on the
  line from the player's cell to its own, `+02373`'s steps, each letting it through by `+02443`) sets its actor's
  flags 800h; seen (and not race 15h while the player's record's flags have 40h), flags | 1, and one pass in 22 a
  spell of its list drawn and cast (`+29E35`).
- `+29E35`: a free active spell with the caster's level + 1, its record in the creature data, the spell; one with a
  target (+24h above 0) +0Ah | 20h, +14h FFFEh, thrown at the player from the creature turned at the view's place
  (`missile_launch` with its actor: flags 800h, a state by the element and a roll, one frame, half its height up);
  one without, on the player at once (not ported).
- A creature's missile (flags 800h) tests no actor's cell (`+2A279`): the place not free stops it, else
  `missile_hit` becomes the player (1A4h) and the player's cell stops it; `missile_struck` puts the spell on the player
  for 1A4h. Stopped at a wall it keeps `missile_hit` as the last writer left it: quirk `creature_missile_wall_strikes_player`. Its writers are every call of `+28CE7` (an actor in the cell: its index, else FFFFh): the missile's own steps (`+2A293`), but also each creature's step (`+020DC`'s `+02128`, past its checks of the level, the player's cell and the water), a citizen's walk (`+026D1`), a free cell's search (`+01B5D`) and the pit's click (`+28AD4`), which run before the missiles in a pass: `questdagothdown`'s fire daemon's missile stopped at a door after the creatures moved strikes nobody (`missiles::actor_in_cell`).
- The renderer writes the records it draws: a missile listed as it is thrown and again as it flies steps its frame
  twice in that pass (each listing now sees the one before's writes, `view::Listed::same_as`).

## Spell effects (`spell_effects.rs`, `status_effects.rs`; session `spellbook`)

`spellbook` casts each of the 35 general spells with no target in turn (a scenario: spell points, hurt, `known_spells`;
an edit sets `last_spell`, Shift C casts it again). Ported on the caster: 02h shield and wall, 03h cures, 05h Sanctuary,
0Ah resistances, 0Bh attributes, 0Ch stamina and health, 0Fh Invisibility, 10h Levitate, 11h Light, 12h Wizard Lock,
13h Open, 14h Troll's Blood, 16h, 17h Mirror, 18h Spell Shield.
- `spell_timers` (DS:1020's far pointer, +3AAC0): the player's 40h bytes, then each enemy's: 4 bytes a bit of the record's
  `flags2` (which is DS:05BE for the player, +41Ah): a word of how long, a word of how much. `spell_durations` (+2D769)
  counts them each game minute. A save holds the first 120h (`saved.below`).
- `status_records` (DS:0660, 16 of 3Ch, in the save's block; `status_effects.rs` has the layout): attributes raised, health
  over time, poisons and diseases. `status_add` +2ECD2, stepped each game minute (+2EE38, inside the minute's event
  `+01644` after the spells' durations and before the level check: `Arena::advance_minutes`). Their +2EDD2 message (DS:1405)
  isn't drawn; +2F0F6 frees one.
- **Quirk spell_chance_no_text:** a cure's status text tests DX for the player's record after the roll's division has left a remainder in it,
  so no cure ever shows one.
- `+2826D`: while `view_click_modes`' third (Open's chance) is set, "Pick spell target." stays up (`status_timer` FFFEh).
- On enemies too now: 00h (disease, poison, paralysis, curse), 01h (burns), 04h, 09h (Volendrung), 0Dh (Leech, Lifesteal,
  Spell Drain), 15h (Silence). Status records hold the record they're on by a far pointer: `creature_segment`.
- **Quirks kept** (spell_chance_no_text, status_second_from_dx, poison_period_element, burn_numbers_left_over,
  leech_toward_base, enemy_timers_one_low): `+2D947`'s text tests DX where a record's offset belongs: none ever shows. `+2D9BE`'s second period is
  the multiplication's high word. Poison's and burns' record period is the element (BX popped), burns' length FFFFh (CX left
  by `+2A93F`). Attribute leeches (`+2D49C`) move toward the *base* attribute: nothing moves from it. `+2D769` moves DI only
  when flags2 isn't 0: with the player's 0, enemies' timers are read one record lower than `+2D7B0` set them, so a creature's
  Silence ends at the next minute. `+2F259`: a status record is freed if its record's +38h has none of bits CCh, after an
  `int3`. A status kill writes BP through the FS `+02858` left: `floor[5139]`.
- **A creature's elements come from picture data** (quirk `creature_levels_from_memory`). `+26C29` (level and class to +60h..+64h)
  reads its tables at 47D2h, 47EAh and 4802h in DS as it finds it: with a creature's record, what follows the creatures'
  records: the draw buffer, seen changing within a pass. It runs when a creature's made, and on every status step on one. The
  port is given it at each run (hook `creature_levels_read`: 72 bytes, with the record in SI); playing on its own (none
  given), the tables the code means (3276:47D2). It isn't modelled: the logic doesn't have the pixels.
- **The player's come from other variables** (quirk `player_levels_from_variables`). For the player DS is the data segment, where
  47D2h on is no table either: 0 at rows 0 to 10, at 11 to 14 the place on the world's map a climate was last found for
  (DS:47DD, `climate_place`: `+156D1`), at 15 the province shown (DS:47E1). So from some levels on, the chances against
  fire, cold and shock follow where the player last was.
- A disease (`disease_on`, +2F143): 3 (DS:8BE8) last 3 to 17 x 5A0h minutes, the rest go on (mode FFFBh); the record's kind is
  its number; its steps at the places of 3276:78B0's list. From a spell on the player: below 14, of a table of 13 (the 14th
  the byte after it, 4Fh: quirk disease_table_overrun). From a bite (`+2AE0C`): the race's list (DS:82BB, DS:82BF); `+18D89`'s category 4 never
  matches, so armour never protects (quirk `armour_never_stops_disease`, shown by `bittenrace`: `bitten`'s rats edited
  to race 0Dh, in DS:8298's seven, and the player's resistance to 100, a disease at tick 153 that the fix's armour stops).
- A kill clears the level-up's flag at the next minute (`level_check`, +26B38: `+26B93` by the class's number, 3276:47AE);
  a new level (+26B50, its screen +12974) isn't ported.
- The camera under the floor (`Walk::floor`, `walls`): the floor's walk at half the distance with the walls (world_flags
  20h, set only for it), then at twice the distance without: the pits' sides and doors.
- Spell Shield, 400h and Mirror (`spell_resisted`'s flags2, `+2D916`), against a spell at a place or a burst that reaches the
  player: no session has them yet. They use DS:1292 (`spell_level`), the *last* spell's level. A cure (`status_cure`, +2EBD4)
  frees the status records of the flag's kind (kind 0: also all from 0Ah on), session `cure`. Sanctuary ends as a creature is
  harmed unless its second word is set (`sanctuary_end`, +2D11A).
- A blow on the player wears armour (`armour_worn`, +2AE7E: the worn shield if its table at DS:5DC5 covers the blow's place,
  else the worn armour of the place's class; `item_worn`, +2AB8C): session `bitten`. A rat's the first record's race decides
  (+2ACA8, +2ACEB): **the first record's, not the attacker's**.
- A status effect's health step on a shielded record (`+2EFC5`): a harm (below 0) with the shield (+41Ch) set goes
  through `+2A93F` first, as a spell's harm does (`spell_effects::shielded`): the shield takes what it can, the rest is
  the step's. Session `statusshield` (from `dungeon`'s tick 180 by edits: a poison's record, -5 a minute, on the
  player with health 30 and shield 3) matches whole: 3 taken by the shield, then 5 a minute. (The player's death by a
  blow and Volendrung's blow: their own notes, 2026-12-10.)
- **2026-12-12, the rest of DS:83E2's table** (roadmap 11; sessions `spellcause4`, `spelldisintegrate`,
  `spelldisintegrate0`, `spellnothing`, `spellwall`, `spellfill`, each an own spell edited into the caster's record
  from `dungeon`'s tick 440, two known entries of it, as one alone takes its row from DS:1044's stale byte, quirk
  `single_spell_stale_row`). 00h's fifth kind (`+2CEFF`): the chance, then `status_add` with 100h, which is the flag
  alone (`+2ECF8`: no record, no count, no message; DS:0D39's 80h), so the numbers the chance leaves in BX, CX, DX
  and BP reach nothing. 06h's third, 08h and 0Eh are a `ret`. 07h, Disintegrate (`+2D191`): its chance against a
  percent roll taken the other way (quirk `disintegrate_chance_inverted`, shown by `spelldisintegrate`: the roll
  under 50 fails); at or over it the target's health FFFFh (`fs:[edx+59h]`: EDX's high word was 0 in the runs looked
  at), its end (`+2B0B0`) and the worked text, but on a creature `+2D1A9` made DS the creatures' segment and pushed
  it, and `+2D1B4` takes it back after the kill: the text is written at DS:061A there and the effects' loop and
  `spell_apply` go on with DS the creatures' segment, which sends the original astray (quirk
  `disintegrate_creature_segment_kept`, noted; `spelldisintegrate0`, chance 0, has no tick after the cast). On the
  player (an own spell of target 0) `+2B0B0` is a creature's end on its record (quirk
  `disintegrate_player_as_creature`; fixed, the player's death): its statuses let go, its flags' low byte cleared,
  its 40 items marked unworn (+0Fh & 7Fh | 2), a slay job's check, dead (flags | 100h), and its experience doubled;
  `player_harmed_as_creature`. The world goes on with the health FFFFh, world_flags 80h unset, until the places' loop's death
  cinematic (the session's recording ends in it). Session `disintegrateself` (`spelldisintegrate0`'s edits, the spell's target the caster) matches whole
  and shows it. 02h's third (`+2CFC1`): pits to fill, as the second's walls, on `click_modes`' second.

## The place spells' clicks (`clicks.rs` `click_modes`; sessions `pass`, `pit`, `lock`, `spellwall`, `spellfill`)

`view_click_modes`' first: Passwall (negative: the faced wall, unless an exit or special wall: `+0D456` puts the cell in
`moving_walls`, DS:C2C2, 32 cells then 32 words of mode and progress, the cell's bits 4040h on; +1 a cell; positive, Create's
walls: below). Its second: Pitfalls (negative, z over 0; positive, pits filled: below: `+28DB2`, `+0DB43`, the floor's cell under the pointer: empty, no actor,
under `floor_limit`: it's made a pit by `liquid_seen`). Third and fourth: Open (a lock, `+28DF7`: 7D0h and lock at most 19h
sure; else (level - lock) x 5 + the chance, by a roll). Fifth: Wizard Lock (a new lock of the number). Only the view's *middle*
zone gets these: a click at the sides of the view is a turn. A click with no reason to stop goes on as any click, so a locked
door's text follows Wizard Lock (`door_shut`, +23775, by `+16D39`'s chance: 3276:5074's 13 or 3276:528B: not the data
segment, `status_own`; the status line's segment word 3276h as it runs, 338Eh, which a save holds).
- Positive modes (Create, effect 02h's second and third, 2026-12-12): a wall (`+28A3B`) at the clicked cell, empty
  and with no actor in it (`+28CE7`), its texture the floor's (the floor's word less the page frame's segment, DS:9030,
  over 100h) and 1 in both bytes, rising (`moving_wall` 0D01h: mode 1 from 0Dh), session `spellwall`; a pit filled
  (`+28ACA`) at the clicked cell with no actor, its floor at `floor_limit` or over, the floor's word the page frame's
  segment (the first texture), session `spellfill` (Pitfalls' pit filled). A failure is `+29706`'s text and the click
  goes on.
- `+0D476` each pass: at progress 0Dh the wall's gone (cell 0), mode 1 at 0 back whole. `+0D3F9` as the view draws a side
  with bits C0h: if it's among the first 16, its light is `given_light`, and the cell's first such side steps it (DS:D73C,
  cleared per cell, so several cells step in one pass).

## The floor (`floor.rs`, `collision.rs`)

`floor_step` (+0F9C4, in `move_player` after `input_frame`): the height the place wants (`floor_target`: a wall's top, the
ground 3Ch, a dry chasm -80, water -25 and the like), a fall (`fall_speed` doubling every other pass, `world_flags` 800h,
which makes `input_frame` just keep walking, +28436) or arrival; in water `world_flags2` 10h and the view's bob. Below the
ground the collision grid is built from the floor layer, with every neighbour that isn't water or a chasm a wall (+0FB88),
and `test_position` a blocked move may climb out (+0F649, +0F955: facing along it and clear at the ground: 6 up, 24 for
`world_flags` & 1; at the ground `fall_held` 6). `fall_held` (DS:E39F) keeps the player from falling. Raised blocks
(+0FBB3) stamp unless they're over the player or a low enough step (DS:E8C0, 30h). Levitate: `world_flags2` & 1 bobs the
height in `input_frame` (DS:7A6E). Jumping: `input_frame` past its movers (+283C2) reads the joystick (`+2F710`, DS:8BEC), then J (key 24h, +283C9) or both buttons with the weapon away; with the mouse on the bar below the view (`+28542`'s carry) none of this is read. `+2843B` starts one: none while jumping or held up (`fall_held`), from a boat the boat left (`boat_leave`, `+284A4`: `world_flags2` 4000h and `player_flags` 10h off, the flat after
`water_flat` put at `player_cell`) and the jump begun (`jump_state` 0Ah) with no other check, none below the ground (a height under 3Ch, +28451) or with an empty map cell over water or lava; else `jump_state` 0Ah, and with a Shift held a walk slower than 1Eh made 1Eh at acceleration C0h (+28478): the Up key's walk leaves the speed 0 when the mouse is in no mover's zone (+283BC), so Shift is how a jump goes forward. Each pass (`+284DD`, the carry set, input_frame's movers skipped) `world_flags2` | 8000h, the height raised by the jump table (DS:7A58 from its last: 10, 8, 6, 4, 2 up, 2, 4, 6, 8, 10 down) up to the walls' height (DS:D80C), DS:127C 0 and the planes' tables built at once (+0DA8A), a walk at the speed's low byte (under 40 always) times the strength over 128, the player's way, and `world_flags` | 100h; the pass counted unless the player is an acrobat (class C9h, the creation's table DS:2AEE) or has `player_flags` 1000h and `world_frame_count` is odd: theirs take each entry twice, 60 up. Session `questdagothdown`: an acrobat's jump onto Dagoth-Ur's pyramid (raised blocks: a step up is 48 at most, `cell_shape`).

## U (`using.rs`; session `use`)

`key_u`: `+25A9E`'s usable items by `+193CA` (`items::usable`), in `panel_list`; `+19427` the item of that row; kinds
8Fh, 8Dh (+23991, +2393A) not ported; else `item_magic` (+2A4B3) by category: 3, a potion (+2A559: FFh 25 spell points, else
its spell at level 10h; then `item_remove` +191CD, one fewer by its count at +1, and `items_sort` +19251, which puts all the
items in order); 2 with hand 0, its charges (+3) pay and the level is DS:7F81's by kind (a table of 4, so kinds above 3 read
on: 0 past it, the spell cast at the record's level FFh, quirk `item_level_table_overrun`, shown by `usekind`, slot 0's
Bracers of Open made of kind 5, named DS:1DD1's sixth text, "of Shocking"; with hand not 0 a level of 0 divides by
zero); else its condition (+6) pays cost / 15 (a kind from 80h: half the cost at level 20, cast even as it breaks).
`item_breaks` (+2AC2B): "Your %s is broken." (an artifact's +1BCAC isn't ported). Sessions `pot-a`, `pot-b`, `pot-c`, `brk`.
**Slot 0's** usable items: item 10 (Resist Shock, effect 0Ah: `+2D217`, not ported), item 13 (Open). `view_click_modes`
(DS:0DC0 to 0DC8) are the spells' next-click numbers: Open's third is its chance and fourth its level; cast and
`item_magic` clear all but the fourth first. A click with one set takes a cell (above).
The list's names: `using::item_name` (+18CC8; magic items' +27CEC, by hand DS:786A's handlers at CS +27CE0, `+27DDB`, `+27E0A`).

## What the person's 16-million play found (2026-11-19, live-20261119-0200)

- The view's distance is the detail, each pass (`+04CC0`): a game loaded with another detail has it at once.
- Animated flats (`+0D1E1`, `+0C2CE`): DS:CA97 by the flat's number holds a DFA's first byte (a CFA's +0Bh | 80h,
  `+0BED8`); the frame is `world_frame_count`'s low byte modulo it, decoded by `+05656` (the first frame's counted
  runs, then the k-th delta block's pieces over it). DS:D7DE's +0Eh keeps the last animated flat's count, which a still
  flat picked copies to `picked` (`view_flat_look`). The floor's walk draws the flats whose record's first byte is
  positive, the walls' walk the others (`+0CFBF`).
- A swing that reaches no actor (`+03D43`): at the cell ahead (`player_cell` + DS:E38C by the view's eighth of a
  turn), a flat of `level_flat_kinds`' eighth (resists 50) or a door in `level_locks` (its lock x 5); sound 1Bh, the
  damage with `player_flags` 20h (the fists lose a health point at a percentage of 20 or more, `+2AF13`); 6 or more,
  the crime check (`+03EBE`: a town or kind 4 with no enemy about, `Arena::crime` after the weapon's code), then a
  percentage at most strength x 100 / 256 less the resistance breaks it (the flat the kinds' ninth, sound 15h; the
  lock FFFFh, the door 200h and its sound).
- A wall bashed outside (2026-12-22, `+03D5E`; sessions `bashhouse`, `bashhouseopen`, `bashfar`, from `exit`'s end):
  the cell ahead's word positive, its bytes alike and among the 16 special walls (the whole byte, where `+043B1` takes
  its low 6 bits): sound 1Bh; the building's kind by its place there (DS:67EE in a town, DS:67FE in the wilderness:
  houses 2, a noble's 3, stores 6, guilds 7, temples 5, taverns 4, the rest FFh). A house, a noble's, or one closed by
  its hours (`+050A9`, `+168F8`, which writes DS:137F) is bashed, the others not: `view_faced` its cell; seen
  (`+03F50`, the chance as a spell's) the crime (`+03EBE`); else a percent at most the strength (DS:01CD) / 8:
  `player_flags` | 800h and `+043B1` acts on the faced wall, as a click (its lock opened by the 800h, the building
  entered: `+04118`'s fade comes in the pass, after the weapon's picture, and the interior the next pass's). `+043B1`
  and `+04118` read `moved_position`, after move_player the view's place (15 behind the player's): `town_back` is it,
  and `+043B1` refuses a wall cell whose corner is over 220 from it, 800h then kept until a building is entered: the
  next lock tried opens at once (quirk `bash_open_flag_kept`, shown by `bashfar`: the wall clicked after opens the
  house). The rolls set by a scenario's edit of `random_seed` (`bashhouseopen`, `bashfar`): the generator isn't drawn
  in the passes before the swing there. Each session matches whole, its fade's pictures included.
- A creature's carried item (`+25164`): armour by `+201C9` or a weapon by `+201F2` (the port had them the other way
  round). `+202C6` rolls the armour's material and drops the roll (quirk `carried_armour_plate`, shown by `capturelast` and `questmadgoddown`: a creature's carried armour).
- The right click (`+28542`): gives up what waits for a click; the spell points back from `spell_cost_paid`
  (DS:0F84, the last cast's: quirk `right_click_refunds_last_cast`, UESP's glitch); then `+256AF` (quirk
  `pilfer_cancel_tests_other_flags`).
- DROP TO DOS (`+259FB`): a yes and no choice box (`+1621F`, title DS:4B50, colour C0h); yes, `+220CD` at once, with no
  fade of the screen or the song as at the main menu's Exit (quirk `pause_exit_cut`, begun fixed): the memory
  and drivers given back, the screen's mode, then `in*.64`, `re*.64`, `eq*.??`, `gl*.??` and `*.$*` (DS:3B02)
  deleted from the drive's root, DS:3A67 printed and the program left (`mov sp,[1040h]`, `ret far`), so the menu's
  own deletions after the call (`+25A1E`: `in*.64`, `log.64`, `re*.64`) never run and `LOG.64` stays: changes nothing,
  a new game (`+261FA`, `*.64`) and a load (`+26212`) delete it before anything reads it (`Arena::dropped_files`;
  `sheethelmquit` matches whole, its files too).

## The screen's transitions (`transitions.rs`; Rrecreate D205)

- A fade (`+05E50`, by `+05E3E`): from the DAC's palette to a target in N steps, each colour's step its distance x
  100h over N (IDIV, towards 0), added N - 1 times (a sum under 0 is 0, the high byte to the DAC), then the target.
  N is 8 for `+16EF6` (the palette to black, then the buffer and the screen cleared; `+16EF2` calls it), 12 for a
  picture with 20h (`+056CC`) and the automap's, the logbook's and the sheet's fades, 6 for `region_screen`'s (`+31A24`,
  skipped while DS:B7E4: the race's map sets it, so not ported). A black at once is `+09B56` with zeros (the logbook's
  and `+0A6B5`'s closing).
- `+09B56` writes the DAC a third at a time, each after a retrace began; a third outlasts the retrace's two lines at
  8 million instructions a second, so a write is whole from the third refresh: a step is 3 refreshes, its partial
  pictures among the original's refreshes, passed over by the comparison.
- The dissolve (`+16937`, always the whole screen): 64000 places, each DS:4B8E x 5E5h + 29h mod 64000 (`+169A5`), the
  buffer's pixel copied to the screen; a retrace waited where the count left is a multiple of 400h (62 waits: 513
  pixels, then 1024 a refresh). It misses some places; every caller copies the buffer after it (`+09466`). F4's
  pixelation (`player_flags` & 2) skips it. Its callers: `+01393` (the shows' run of pictures), `+11B4E` (a choice
  box's end), `+1730C` (a message box, in and out), `+17574` (the creation's editor box, in and out). DS:4B8E is the
  presentation's (`dissolve_seed`, a `[[present]]` item).
- A pass's drawing is in the original's order: what it drew before a show or a cinematic (`Drawn::Show`, where the
  simulation starts one) comes before the show's pictures, the rest after; the screen is where the show left it.
- Comparing the pictures found what the tick's screens hid: the race's box (`+1431E`) takes the template's text as
  `+1BCB4` with AX 2 gives it (`+1BF83`'s filter, DS:137E 28h: `cinematic::template_text`), not the file's lines.
- A woken creature's free cell (`+01B19`) can wrap past the level's 128 rows; `+026DC` then reads past the map and
  the floor (quirk `free_cell_past_the_map`; the port, which doesn't hold that memory, takes no such cell).

## The tools' traps

- Bash heredocs with quotes or backslashes break in this shell: write a script with the Write tool and run it
  (`cat FILE | python -`).
- The Store Python can't read `%LOCALAPPDATA%`: copy traces from `rrc trace SESSION --path` to `.rrc/tmp` first.
- A Python script that rewrites a source file writes CRLF on Windows: open it with `newline=""`.
- A new `[[map]]` entry makes every session's trace lack it: `rrc record` each again before comparing.
- `cargo test -p rrc` uses the debug `clockwork.exe`: `cargo build -p clockwork` first after a Clockwork change.
- Adding a field to a port struct breaks the struct literals in tests (`attack.rs`): `..Default::default()`.
- A new sync point renumbers every session that passes it: `rrc record` the base, then the sessions on it
  (D128 finds their start by cycle and says the new tick).
- A Clockwork change invalidates every snapshot (the source hash): the first `rrc record` of each session runs
  it again (minutes; cell about 6).
- `rrc check` reports `gone_state overlaps level_flat_kinds`: an old, known overlap.
- `rrc compare --lockstep` lists every field's differences past the screen's; `--transplant` stops at the first
  difference, a screen's included.
- A sync point added to `ticks.toml` that the base session passes renumbers it: `choice_wait` added 14 ticks to
  cell's character creation (its world from tick 85, 740 ticks); until `rrc record cell` the comparisons run the
  original from power-on against the old trace and compare the wrong ticks.
- The program's own mouse driver calls (INT 33h ranges and positions; reads of the motion and the counts, which
  clear them) aren't late reads: the port makes them with `rrc_runtime::mouse` (Rrecreate D133).
- A word the code uses as its own scratch (DS:A886, A888, 12D0) shows in lockstep as a difference in a few passes:
  name it as scratch and `[[ignore]]` it.

## The game's loop over places (2026-11-20; roadmap phases 1 and 2)

- `+00CAD` (from `start_game` +00C66) is the game's loop over places, by `location_kind`: 0 a town (`+15428` the location's
  record, `+00F05` the weather and the sky by the place's climate, `+11BD2` the town made, `+00A83` world_flags | 4 and
  `enter_level`, then `+00ED5` the world loop by DS:4BD0), 1 the wilderness (`+217B4` its chunks, world_flags2 | 200h,
  `+21C8C`), 3 a dungeon of the main quest's (`+23814`, `+028BC`, `+009FA`), 2 a dungeon (`+00993`); the world loop
  leaves with world_flags & 80h and the loop goes on to the next place. It ends with player_flags & 8000h or DS:05B1 & 100h.
- `wall_hit` (+0F76F): exit_walls[0] (LEVELUP) on level 0, or exit_walls[1] (LEVELDOWN) past the last level, runs the
  task at DS:CD4E (the start dungeon's: +044BD, set by +00B4F); another level: the task at DS:CD6E (`world_setup`'s), then
  `+0EBB5` (the level's chunks read again), angle + 180, `+0DA8E`, the INF again if DS:CB84, the buttons' release, DS:C3B8's task.
  It runs inside input_frame's movement (`collide`'s `test_position`), so input_frame's end comes after it: the
  tables built again (`+283EA`, DS:127C still set) with the new INF's walls' height, then `move_player`'s floor step
  (`+0F5A4`). The port does the exit's work first in `after_input_frame` (since 2026-11-26: it came last, so a
  level's first frame after stairs was cast for the walls of the level left: questgrovepiece's tick 16).
- A special wall walked into (`wall_hit`'s `+0F8BD`: its place in `special_walls` plus 1, where an exit wall and a plain
  one return 0): `test_position` skips `+0F649` (climbing stays), and with the player's angle within 10h of a quarter
  (`+0F913`) keeps the place in DS:CB6A (`special_wall_faced`, `movement.special_wall`), which `collide`'s start
  clears. `move_player` after the floor's step (`+0F5A7`): `+0A606`, the hook at DS:C3AC with it and the level's number
  pushed, `view_clip` (the horizon its middle row again), DS:CB6A cleared, and a level changed by the hook taken as by
  stairs (`+0F5CF`). The hook's one writer is `world_setup` (`+22A7B`): `+04470`, a far return, in every world, so a
  special wall walked into does nothing more (wildcrypt from tick 21, the player facing the crypt's door). Ported
  2026-12-08; an exit wall now clears climbing as `+0F649` does (the port had left it).
- `+11BD2` makes a town: a grid of blocks (DS:486B, DS:0A43 a side; 20 x 20 cells each, `+0x28` a block and `+0x1400` a row
  in the map), the seed DS:0A48 into DS:91F6, six placed blocks (`+11EE9`), the rest drawn by weight (DS:3731, 3 bytes an
  entry), each block's map copied in (`+11CE2`). Prior art: OpenTESArena ArenaCityUtils.
- `+11EE9` (after the town's MIF, before the blocks): the raised walls of kind 9 (34h, 35h) turned by the map's edges,
  and in the snow the flats (kind 8) of the INF's kinds 17 to 20 and 29 (`town_flat_kinds`, DS:C944: kinds 16 to 31,
  read_inf's `+0ED2A`) cleared. But the loop sets DS to the map's segment (+11EEA) and tests `[0BB09h]` and
  `[0C945h]`..`[0C951h]` without an override (the width it reads through ES): those are read past the map's 8000h,
  in the floor's block, which `+0A72E` and load_level allocate right after the map (the floor's segment the map's +
  801h in every town session: 6D5Eh and 755Fh, 73DFh and 7BE0h). questback's snowy town (tick 47, weather 82h) reads
  E2h there (written by `+0EAE4`'s floor), so no flat is cleared: quirk `snow_flats_read_past_the_map` (registered;
  the fix reads the weather and `town_flat_kinds`). Found by `rrc watch questback @6D5E:BB09 --reads --tick 47`.
  Not shown yet: questback with the fix matches too, its town's MIF (before the blocks) having no flat of those
  kinds (1, 2, 3, 4 and 0Eh there); the Imperial City's map, loaded whole, would show it.
- The start dungeon's exit is the LEVELUP wall (texture 0Fh) at cell (46, 48), from (46, 47) facing south (angle 0):
  session `exit` (from `dungeon`'s end, the player set there by a scenario's edit). Ported (`places.rs`,
  `location.rs`, `outdoors.rs`, citizens in `creatures.rs`): `exit` matches in every mapped field from tick 12 to its
  end (31), the village entered at tick 14, in the same pass the exit wall was walked into.
- The leaving runs in one pass: wall_hit's task sets world_flags | 80h, the rest of input_frame and floor_step go
  on, world_loop's loop ends after move_player; enter_level's end (+2404C the automap, interface_state | 80h, the
  fade), `+00997`'s end (DS:CD32, CD52, CD4E none, player_state & F7FFh), `+00C98` (options & 1: the place a town),
  then `+00CAD`'s round: `+15428` (the record whole: CITYDATA.<save_slot>'s province record, 4CCh bytes, a location
  25 bytes; TERRAIN.IMG's byte under it for the climate, quirk `terrain_header_read`), `+00F05` (the weather by
  DS:0A5A[record +2Fh]: BB09, the fog DS:0F81/82, a second draw for 81h's thunder), `+11BD2`, `+00A83` (the INF by
  DS:3C98 + 8 × (weather + DS:0DA8), the map `#` so level_load loads nothing), enter_level, and the town's first pass.
- A town's entry, in order: world_setup (water_flags 0), level_load: DS:C3B0's task (+04632: outdoors the horizon,
  +231F9, its own seed given back), DS:CD2A's (+045B2: by day 15 citizens of speed 10, +01793/+02054, three draws a
  try), +0E5C9 (pictures); read_inf (the town's INF; DS:CB84 cleared at its end); level_entered: interface_redraw
  (interface_state & 7Fh), light_by_hour (by day player_state | 200h, the windows 801Dh unlit as 801Eh, without fog
  world_flags | 8000h), +157FF and +1AC98 (the town's buildings and the day's jobs: unmapped, their seeds given back),
  +22E00 (the town's song, DS:430F). The first pass: citizens walk (+026F5: they stop within 200 while the player
  stands), the view's floor half outdoors runs DS:CD1A's task (+2339D: with fog world_flags & 7FFFh, world_flags2 |
  20h, the camera's light 280h, the fog | 80h), command_keys' music outdoors waits for the town's song (AEh status),
  then plays the weather's (DS:4226 + by BB09).
- `+11CE2` names a block by a draw below its kind's count, 0 as 1 (quirk `town_block_numbers`, shown on exit tick 14):
  each kind's last block (EQBD13, TVBD15, BSBD20...) is never built.
- Not yet: the view's second layer (MAP2's walls, +0CA7B, +0CC76), the wilderness (+217B4), the shops' and
  temples' screens, the night's citizens (none by night: +045B2 tests the hour), the jobs (+1AC98).
- A town's buildings are entered by a click on their door, within 220 (`+043B1`, the view's faced cell): the special
  walls' handlers by the place (DS:898B a town's, DS:894B the wilderness's, DS:89CB indoors), by the wall's place in
  `special_walls`: 0 equipment (+04322, kind 6), 1 a tavern (+042D2, 4), 2 a mages' guild (+04341, 7), 3 a temple
  (+04303, 5), 4 to 6 houses (+042B4, 2), 7 and 8 the gates (+043A0: the wilderness), 9 a noble's (+042C3, 3), 11 to
  13 the palace (+04192, 1). After any handler `active_npcs` is 0 (+0445E), so command_keys (+04A7A) makes the
  citizens again (quirk `door_click_replaces_citizens`). `+04054` names the MIF (`%s%d.mif`, DS:876E's kinds, the
  door's hash + 1, at DS:1351); houses and nobles' are locked unless the lock's mode (`view_click_modes`' third) opens
  them, a random "locked" text (`+0402F`'s roll with the cell as the seed, `+23775`) instead; the others by their
  hours (`+168F8`: by day, closed on their holidays, `+2EB3C`, DS:33AD) are entered: location_kind 4, DS:0FCE/0FD0
  the player's place, world_flags | 80h, DS:0D58 the MIF; the loop over places enters it (`+00936`, a dungeon's
  defaults and `+00B15`'s leaving +04537). Inside, command_keys' greeting (DS:191F: the template DS:137A through
  `+1BCB4`, its letter by the hour and the weather, `+1C02A`) waits in a message box. Sessions: `door` (a house,
  locked: matches to its end), `shop` (equip4.mif, its greeting answered: not ported yet).
- The village of `exit` (Neugrad Watch, location 55h of province 2, village1.mif, 87 × 87): the player enters at
  cell (6, 2) facing south below the gate (6, 0)/(7, 0) (textures 2Eh, 2Dh); a door (texture 29h) is two cells south
  at (6, 4).

## The wilderness (2026-11-20; roadmap phase 7, session `gate`)

- A town's gate (special walls 7 and 8, +043A0): world_flags | 80h, location_kind 1, `+21A2A`: the town's map outside
  its MIF's size cleared, then its four 64 x 64 quarters (DS:3963's offsets) written as WILD001..004.RMD (DS:3889,
  digits DS:388D..F): each cell's MAP1 a wall of the town's walls and gates only (raised 0Ah with 33h..35h: 3030h and
  MAP2 B0B0h; 2Fh, 2Dh, 2Eh: 3030h, 2F2Fh, 2E2Eh with MAP2 3030h | the MAP2's 8080h bits; else 0), FLOR its word less
  the page frame & 0FFFh; the 6000h bytes (FLOR, MAP1 at +2000h, MAP2 at +4000h) packed by `+23643` (a word count,
  then runs: n > 0, n words; n < 0, a word -n times; its run splitting, and the word read past its input's end the
  output's first, the port's to copy) and saved (+09DD2).
- `+00CAD`'s kind 1: `+15428` (the record again), `+00F05`, world_flags2 | 200h, `+21834`: the generator's seed the
  record's name's first dword (or with world_flags2 & 2000h, back from a dungeon: DS:0616 and the INF 3895h), DS:0616
  it; DS:0604 FFFFh; the grid of 64 x 64 chunk numbers at EMS page 11h's F000h, each `+21CB6` (a word against
  DS:3900's thresholds, then a draw modulo the list's count: its number), `+21CDC` (by the record's MIF's first
  letter, c/t/v, and a "w" at +4 or +7: a coastal town's water chunks, DS:3882's masks, 38h in four 32 x 32
  squares), the centre four 1, 2, 3, 4 (the town's own, F7DFh, F7E0h, F81Fh, F820h); DS:0608/060A 31, 31 with the view
  moved into 1000h..3000h (30 or 32 by its side); `+21D3F` the view 300 out of the gate the player clicked (DS:0FD2
  against `player_cell`); the seed given back; `+00F05` again. Then `+0090A`: walk_accel 0, player_state & F9FFh,
  world_flags2 | 200h, world_flags | 4, `+00896` (the wild's INF: DS:3CF8 + 8 × (climate_row / 4 × 3 + weather)),
  enter_level with WILD.MIF (DS:1319), whose base map load_level reads (the view kept: world_flags2 & 200h).
- Chunks: DS:CD2A's task (+045B2) outdoors in the wild calls `+21934` (+21A15): unless DS:ACC2, `+21BE4` (the view
  past a quarter's edge, x or y >> 12 0 or 3: the window moved 2000h, DS:0608/060A by one, every actor moved with it),
  then `+21B70` (the 2 x 2 chunk numbers at the grid's (DS:0608, DS:060A), DS:0604..0607; any changed, or
  player_state & 40h: each loaded into its quarter of the map, `+21939`, player_flags | 4, water_flags 0,
  player_state & F9FFh); and `+21808` (the quarter the view is in: its chunk in DS:392E's list, the citizens').
  The same check runs at input_frame's end (`+2840D`: +21A15, outdoors in the wild), and a citizen out of range is
  put back only where the view's chunk has people (`+01936`). A game loaded in the wild (`+2641C`): kind 1, the grid
  again (`+217B4`: the name's seed, nothing else), the slot's `WILD00n.0N` copied to the running `WILD00n.RMD`.
- A crypt in the wilderness (special wall 1, +04360: building kind 8, DS:191F 0, the song DS:8805, through `+04054`)
  is entered by a click on it; walked into, `wall_hit` only returns its index (`+0F8BD`), and nothing comes of it here.
  Inside, `+05160` (`crypt_flats_placed`) places its creatures: with the level's AUTOMAP key for the seed (`+0386F`,
  the game's given back after), a draw below 1Eh picks one of DS:8732's 30 pairs, a count and a creature's number
  among the level's creature flats (DS:C954, from 1); then that many targets (DS:C6E5, drawn below `target_count`
  on the game's seed, again while FFFFh) get that flat in the map (82h its high byte; the x doubled in a byte,
  `+051A8`). Session `wildcrypt` (from `wild`'s end, by edits at (10, 108) facing +y: a step into the crypt's wall at
  (10, 110), then a click on it; entered at tick 35) matches whole, lockstep too.


## Made dungeons (2026-11-20; roadmap phase 9)

- `+00CAD`'s kind 3 (`+00DE6`): the seed `location_global`'s second dword; a wilderness dungeon's (its special walls
  8 and 9, `+008EC`: the window kept, `player_state` | 80h, kind 3) plus DS:060A << 6 + DS:0608, and `player_state` |
  4000h. `+23814`: 1 or 2 levels (`+06EEE` 1..3), 4 at DS:0FE2..0FE5's two places (the main quest's). `+028BC`: two
  blocks by two (the wilderness's) or two by one, `world_flags2` | 800h, DS:05FC the seed, the header's +19 the
  levels, DS:05E8 the stairs (`+02939`: a block by two draws, the way down never the way up's); blank.mif loaded with
  the header's size kept. `+009FA`: the tasks (`+00B15`, or `+00B4F` with 80h: DS:CD32 `+02957`), rd1.inf, enter_level
  with `#`.
- A level (`+02957`: `+0299F`): the map 0101h, the seed DS:05FC + the level, a group (draw & 3 times 8), per block
  random1.mif's LEVL (draw & 7 + group) read at the block (`+02A73`: LOCK and TRIG as they are, quirk
  made_blocks_locks_and_texts_unplaced; TARG moved; LITE from the first each block; FLOR + E000h, MAP1); the way up
  1D1Dh, the way down 1C1Ch but on the last; the edge 7800h (`+02CC6`); lights from the map (`+0081A`). Entered
  (`+02974`), the view half a cell east and a cell and a half south of level 0's way up.
- The stairs (wall_hit +0F76F): DS:CD6E's task (`+051B8`: the fog cleared, the texts kept), the level less or more one
  (down past the last, or up past the first: DS:CD4E's task, the leaving), `+0EBB5` (a made one's `+02957`, a MIF's
  LEVL and `+00B0B`), `level_changed`, the view turned round. Left (`+00E35`): back to the wilderness with 80h
  (`world_flags2` | 2000h, DS:0FCE 0), else the place's kind. All of it runs inside the step's walk (`key_movement`
  or a mover, `walk` → `test_position` → `wall_hit`), so `input_frame` goes on after it: `+00B0B` and `+044DC` set
  `walk_accel` 0 and the buttons are let go, so its mouse movers that come after (`+28389`) leave `walk_speed` 0
  even with the mouse in a mover's zone (`questdagothout` tick 18, the Up key with the mouse in the forward zone).
  The port stops `input_frame` there (`Paused`, as for the world map a dungeon's way out opens), changes the level
  and runs the rest.

## Services (2026-11-20; roadmap phase 5, survey)

- A click on a flat or an NPC (`+1F531`, in `+1F4AC`): in a building of a kind DS:869B lists (4 tavern, 5 temple,
  7 mages' guild, 6 equipment), its handler from DS:869F's far table: `tavern_menu` +1D27C, `temple_menu` +1DB98,
  `guild_menu` +1C07E, `equipment_menu` +20DCE. In the wilderness the flat `keeper_flat` (DS:C943, the first of the
  INF's `*ITEM 15`: in MWR.INF `ndent1.img`, a den with a skull over its door; the haystack after it isn't) is a
  dungeon too (`+1F74C`: the view cleared, `+04EFD`, then `+008EC`, as special walls 8 and 9), and the water flats
  `+23710`. Ported 2026-12-22, session `wildtent` (a scenario: a den put a cell before the player in the map, 8025h,
  and clicked; matching whole into its dungeon). A special wall straight ahead takes any click in the view first
  (`+28C16`, inside the view's click), so a den before the crypt's door is never clicked. The view's clear comes in
  the command keys after the compass; the pass's copy shows it.
- DS:137F (`town.service`, mapped 2026-11-26): set to the building's kind at its door by `+168F8` (the hours'
  check: FFh on the kind's holiday, or for kinds but 1, 5, 6 and 7; a guild's or a store's entered by night keeps
  its kind, closed), again by each service's menu (`tavern_menu` 4 before its enemies' check, `temple_menu` 5,
  `equipment_menu` 6, `guild_menu` 7 after it), FFh as each closes. So it is 7 inside a guild entered by day before
  its keeper is clicked: the minute's level check (`+0165D`) doesn't run inside while it isn't FFh, and `+1BCB4`'s
  boxes take DS:102C's font.
- `equipment_menu`: DS:137F 6; the store's stock (`+21343`: its file DS:8B09, `EQ...` in the running files' folder,
  read back when made less than a day (5A0h minutes) before, else drawn (`+20166`) with DS:12E0 as the seed, and its
  greeting `+1A85E`); `choice_box` MENU OPTIONS (DS:8A74: Buy, Sell, Repair, sTeal, Exit) to Exit, each by DS:8ACD:
  `store_buy` +210E1 (the weapons' or the armour's list, the price `+157F1`/`+1214B`, the haggle `+19960`, gold at
  DS:05C2, the item given `+212E2`/`+21312` and sorted), `store_sell` +20F1B, `store_repair` +1DFEC, `store_steal`
  +21606; leaving it (`+20E66`) writes the stock back (the minute, the two lists' counts DS:12CF/12C6 and 13-byte
  items).

### The services' screens (2026-11-22; Stage 6, sessions `offer`, `guild`, `heal2` match whole)

- Each menu (`tavern_menu`, `temple_menu`, `guild_menu`, `equipment_menu`) keeps the screen first (`+16DD6`: the
  buffer to a file, DS:BA3D, as the automap and the logbook do) and puts it back when it closes (`+16DF3`: read
  back, copied, the interface drawn again). The set-up draws `menuscrn.img` (DS:12EB, `+164A0`: at its place, no
  palette) and the service's name on a banner (`+1653F`: font_c.dat, past 118h wide DS:102C's font; `menu_ctr.img`
  tiles, `menu_lft.img`, `menu_rt.img`; the name centred on A0h in 70h; DS:9288 left 70h). The names: `%nt ` (the
  tavern, `+2E36F`: the door's entry in the town's taverns' list), `%en ` (the store), `%tem` (the temple), DS:6F11
  (the guild).
- Before each menu box (and each time back to it) the mouse is updated, the pointer drawn into the buffer, the
  buffer copied and the pointer taken off (`+08FC4`, `+077EC`, `+09466`, `+0541E`): the box itself reaches the
  screen only at `choice_wait`'s first poll. A frame that differs only by the pointer at the mouse is this.
- The bar (`+178CC` keeps (0Bh, 91h), 12Ah by 1Fh; `+17900` takes the pointer off, puts it back, copies, lets the
  buttons go): "Gold left : N" (`+16D9C`: DS:4B0E, DS:1026's font, centred at (A0h, 9Ch) in 41h); a message
  (`+16671`: DS:102E's font at (23h, 91h) in C0h, polled to a click); a question (`+164CE` draws the row's picture
  at (59h, 7Fh): DS:132F `yesno.img`, DS:1339 `accprejt.img`, DS:1346 `newold.img`; `+16794` splits the text at 0Ah;
  `+167C8` writes up to three lines at (20h, 91h + 9 a line) in C0h, more in pages with DS:4B1B "...More" at (11Dh,
  A9h) in 4Bh, then by DS:13D3: 0 a click, 1 the row (`+17941`), 2 the editor at (22h, 93h + 8 a line)).
- A Yes or No box from a template (`+1BCB4` with AX 1) sets DS:9288 60h first (`+1BE40`).
- `+09E0A` skips a byte below a space and from A0h (`sub al,20h`, `jl`): the codes `\t`, `\xfc`, `\r` in a text draw
  nothing.
- The town's door lists (taverns 64 entries at the block's start, temples 32 at +100h, stores at +180h: `+31EE:016C`
  sets DS:1AB5, DS:1004, DS:1008) are carried at a transplant (`mapping.toml`): inside a building the port can't make
  them again from the map.
- Not ported yet: the store's lists (`+17074` kind 1, 2: `popup3.img`/`popup4.img`, rows `+20A82` formatted by
  DS:86BD "\t031%s\n\t201%u\n\t228%s\n\t235%lu gp"; a row's `\t` and three digits set its x, 0Ah ends a part,
  `+32072`), the rooms' list, the blessing's editor in the bar.
- A text of more than three lines in the bar (2026-12-12; `store.rs` `bar_lines`, `bar_page_poll`; session `buymore`,
  the store's margins edited for mood 4, EQUIP.DAT's long first offer): `+16794` counts a page each DS:137E line
  feeds, 3 as the haggle (`+19A3A`, `+19EDE`, `+19F45`, `+19F76`) and the services set it before their texts, so
  pages of three lines. Past a page's third (`+16818`): "...More" at (11Dh, A9h) in 4Bh, the copy, then the sync point
  `page_wait` (`+16837`: update_mouse, the pointer, the copy, until a button), the bar back (`+17900`) and the next
  page in a bar kept anew; after the last, DS:13D3's end. The port keeps the pages left (`bar_pages`) and the store's,
  guild's, tavern's and temple's screens wait at `page_wait` while there are any; the row (`row_opened`) follows the
  last. A click's end (DS:13D3 0) or the editor's (2) after pages is noted, not ported (no session reaches them).
- Selling a worn item (2026-12-12, `+20FFC`; sessions `sellworn`, `sellwornno`): an item not a potion with flags 80h
  asks "Your %s is equipped. Do you still want to sell it?" (DS:8B46 with `item_name`, DS:8B7D "YN", DS:8B80's
  options) in a choice box in DS:102C's font, DS:9288 41h as the gold's line left it; Y sells as any item (`+20F60`),
  N or Esc back to MENU OPTIONS. The store's haggle reads its margins at `+21239` from `haggle_margins` (DS:13CA,
  mapped), so a scenario can edit them.
- %en (a store's name, `+2DFFC`) in an equipment store loads DS from `store_list` (DS:1008: @6B25h:0180, set at
  the start-up) and writes the door's entry's cell as words to [8A52h], [8A54h] in that segment, not the data
  segment (quirk `store_name_cell_written_far`, shown by `sellworn`): 6B25h:8A52 is the level map's words 13153 and
  13154 when the map is at 6D5Eh (after the character sheet read it back), and the block before the map at 73DFh (the
  village's store first entered, nothing reads it there: noted).

## Treasure (2026-11-20; roadmap phases 6 and 9, `core/src/making.rs`)

- A level's treasure (`+24330`, from `level_entered`'s dungeon path with DS:4C91 FFh): the piles (DS:0FF2 of them,
  `pile_table` at EMS context 6's 9030:A000, 200 of 1Ch bytes; the one being made at DS:4BF6, kept between tries) get,
  for up to half the level's TARG cells' tries, each kind of treasure by its chance (DS:4D5A by the place's kind
  `+24531`: 0 a house, 1 a palace, 2 a noble's, 3 outdoors or a dungeon, 4 a crypt or a tower, 5 the wilderness):
  gold (DS:4D22's handlers), a magic item or a potion (`+2469C`: the seed's low bit), a worn weapon or armour
  (`+2474C`, level 16, its condition a share by DS:4D6E/4D73), a magic weapon or armour (`+247F8`), each a pile at a
  TARG cell not taken (`+24628`, never the last), and the pile's flat (`+244F8`: the INF's `*ITEM 3` for a magic
  weapon alone, else 4 to 6). Quirks: treasure_cap_from_page_frame (the tries' cap read from E000:4D76, a pixel of
  the liquid's animation there: waterani.cif's 48h, lavaani.cif's F7h, recoloured by the light's step, `liquid_byte`; the
  input `treasure_cap` was it, read no more since a live play gives none: `+24431` counts the level's piles one by one and reads it at each, none read with no pile; the
  pass's loading changes it, so the port asks per pile), treasure_magic_kind_leaked (the level
  handler's BX as the magic arms' kind), village_house_gold_odd_dropped (`+24688` returns the carry its handler left
  and the loop, `+243DA`, makes no pile on one: a village house's gold, `+2485A`, is halved by `shr`, so an odd roll
  makes none; the other handlers' `add` and `mul` leave it clear). The wilderness's handler is `+24705`, a roll of 1
  to 5. The wilderness (kind 5) never gets treasure: its levels have no TARG cell (`target_count` 0 in sessions
  `wild`, `wildedge`, `journey2`, `savewild`, `wildmap`), its flats can't be clicked (`world_flags` & 4), and every
  level and building entered clears `world_flags2` & 200h (`+00997`, `+00936`, `+009FA`). So kind 5's level
  handler, DS:4D2C's sixth word (7525h, text: a call into `+2B855`, a texture loop's middle), and a pile taken with
  the flag set (`+24C2E`: DS:13DA's item) are never in play: an error that changes nothing the game does, so no quirk. A house gets treasure when entered with DS:191D, as a lock opened does (session `pilferopen`).
- The item makers: plain armour `+201C9` and weapons `+201F2` (`wake.rs`), magic ones `+20262`/`+2028E` (`+20542`,
  `+2062D` with DS:13F0 1: a kind, then by a roll of 10 a material `+206FC`, an enchantment `+2075D`, or both
  `+20803`; built by `+20971`/`+20822`), a potion `+1D13A`, a magic item `+1D188` (three kinds by a draw: `+1CEA6`,
  `+1CF57` level 7 on, `+1CFF0`; built by `+1CD76`). The stores' stock (`+20166`) uses the same with DS:13F0 0 (the
  store's own lists, `class_may_use`, the duplicates' list DS:1044): not ported.
- The rest of a dungeon's entry: `+237D0` (the staff's piece, not ported), `+1B8EC` (input_flags and player_flags &
  FBFFh; a job's item, not ported), `+23ADC` (a quest place's flat), `+047D7` (the floor's creature flats cleared).
- `store_buy` (+210E1, session `buy`): the inventory's room (+177F5), BUY OPTIONS (DS:8AD5, Weapon or Armor, +214C9) when
  the stock has both, the list (+20A82 or +20B44's lines, +17074: `list_wait`, Enter held picks), the record and its
  price (holiday: +163AB), then the haggle (+19960, DS:65A1 1 buying): the offer from the price and the margins
  (DS:13CA, DS:13CB, the player's personality DS:01D3 through +17447), the keeper's text (+19D3D: a variant drawn
  with random_word, from equip.dat; `%n` its name, `%mm` the price, which writes DS:65B8) and the buttons (+19ECC:
  +167C8 with DS:13D3 1, the row YES/NO/CANCEL at x 59h-E1h, y 7Fh-8Bh: `row_wait` +17951); YES takes the offer,
  then +19F1E's deal (the text again, YES); NO a counter-offer typed (DS:13D3 2, the editor, `+052F2`), weighed
  against the offer with draws (+16EE7); then gold (DS:05C2) less the price, the item given (+212E2, +21312) and
  sorted. In `buy` the dagger (1 gp) is bought: gold 152 to 151.
- The weight (`+166D9`; `+166D5` from a body's or a pile's taking, a pile's potions not weighed): the item's +1 word
  (a bought one's from its tables, `+212A1`: weapons DS:22B0, armour DS:252B, 2515, 24FF by material; 80h or 40h
  weigh nothing), its bytes swapped, added to what is carried (`+1675B`: the items to the first not present, but
  categories 2 and 3, each its +1 word swapped, none with +2 zero) against the strength (DS:01CD, 0-100 by `+17447`):
  within one and a half times it, `encumbrance` (DS:05BD) 0; up to half of it more, (the part past it × 256) / (the
  limit / 2), × 256 / 100 (`+17474`), its low byte (quirk `encumbrance_byte_wraps`: the share reaches about 170, so
  past 99 the value wraps and a heavier load walks as if lighter); past that the message DS:4B33 (DS:1026's font,
  DS:1036's tiles, colour 60h) and the item not taken. The dagger weighs nothing (its word 80h). Sessions on `buy`'s
  inputs: `heavy` (strength 15, the shortsword made 10: encumbrance A4h), `heavier` (made 11: 48h, the wrap; the fix
  FFh) and `tooheavy` (strength 3: refused, gold kept).
- `store_sell` (+20F1B, session `sell`, ported): the inventory's list (+2174E: the items present up to the first that
  isn't, in `+17074` kind 0Bh, DS:5006's list; none, DS:19C5 in the bar, +16671), an item of 80h on or of condition 0
  refused (DS:1A0D), a worn one asked first (+20FFC, not ported), its value (category 3: 100 if priced; 2: the price /
  4, DS:8A70; else the price times its condition over its most, both the item's +0Ah and +8, now in `types.toml`),
  at least 1 (DS:1391), the haggle the keeper buying (+1233C: +19960 with DH 4, the same draw of 3 and rows), gold
  more by the price the text showed (DS:65B8), a magic one into the stock (+21542: the kind's price from DS:22D4 or
  DS:24F4 by the material's factor, plus the enchantment's from DS:23F7 or DS:2623; +20D66's record; +2102C appended
  and sorted), the item removed (`item_remove`). In `sell` the shortsword (300 of 300, price 3) goes for 3: gold 152
  to 155.
- `store_repair` (+1DFEC) and `store_steal` (+21606): ported, their own sections below ("Repair", "Theft and the
  crime").
- `tavern_menu` (+1D27C): DS:137F 4; MENU OPTIONS (DS:723C, letters BGSRE): Buy Drinks (+1D4C3), Get a Room
  (+1D5CB), Sneak into a Room (+1D5D9), Rumors (+1D68C), Exit; with a room had (DS:12BE or DS:12BC) only BRE (DS:72B8).
  DS:12BC (`loot_kind`, ACD.EXE+3CCBC) is one byte several routines share, kept whole as `Arena::loot_kind`: the
  room's file read (+1D98C: 1 when the file holds a room, 0 when not; +1DB58 at the room's time up 0), the loot's list's
  kind (+24658: a body's race for a monster, else its class; a pile's kind; a key's number at +24DD1 and at the give),
  a service's banner (+1653F: its name's width in font_c.dat, a word, DS:12BD its high byte, which the room's days
  are set over before any read: not kept),
  a guild's spells sorted with two or more (+1C355: 0) and its magic items with two or more (+1D1DA: 0); read by the
  tavern's menu (a room had), the rest's room hours and the key's message (boxed when not 0).
  Its close +1D3D1.

## The level-up (2026-11-20; roadmap phase 6, session `levelup`)

- The game's minute's `level_check` (+26B38): `level_by_experience` (+26B93) above the record's level sets it and
  gives the levels gained; each the health's most (+5Bh) more by a draw below the class's die (DS:2BD5) + 1 + the
  health bonus (+4Fh), and `+26C29` (the record's level tables); then `+12974` with the levels: the record's +5Dh and
  +66h kept; DS:12AE 1 with DS:0FDD 8Eh, else a message box (+17773, a click: the session's 640 s); `+12B06` saying
  so, the health its most and back; else the attributes' screen (as the creation's, DS:12BA 1, player_state | 10h)
  with 3 + a draw below 4 bonus points a level (DS:129C, DS:9686), its buttons' wait `button_wait` (the session's
  tick 2), the attributes made (+12947 and back), `record_derive`.
- Ported (`core/src/levelup.rs`): the minute splits at the level check (`minute_event` None, the rest `minute_rest`), the
  pass resumed after the screen (`Rest.after_level_up`). +17773 starts `fanfare1.voc` (DS:4F18, +23CCB) and boxes
  DS:4F25 in DS:102C's font, DS:1036's tiles, colour 60h. The screen keeps the palette and the screen (+0A611) and
  lets the map go (the scene draws the view from the kept one), takes off the worn magic items that change an
  attribute (+19913: flags C1h, +12h not FFh, among as many first places as items are present; +1994E puts them on
  again), clears and darkens; each round (+12B8A) lets the buttons go, `button_flags` | 4, and draws the page only
  with DS:1299 0 (`creating.page_there`). That byte is two screens' own: the creation's first roll and each
  level-up round make it 1; the equipment's page makes it 0 as it opens (`+1302F`), and "Drop what?" runs with it 1
  (`+13C6A`). It is also the high byte of the word at DS:1298, which other code scratches in, with values below 100h:
  a blow dealt or taken (`+2AA10`, `+2AAE8`: the side check's 0 or 1), the guards made (`+14D2B`), a dungeon named or
  marked (`+27B7E`), a question's page (`+22547`). So a level gained by a blow's kill has its page; only one gained with
  none of these since a character was made, or since the last level-up (a spell's kill), leaves the page undrawn and the
  screen black, its buttons working (quirk `levelup_page_undrawn`). The port kept the byte as two of its own until
  2026-12-25, unmapped and never cleared, so each level-up after a new game was black: the person's report, the port's
  fault. `rrc show DS:1299` hadn't named the word's writers, nor `+1302F`, which is in no function Ghidra knows: a scan
  of the whole program's code for the address did.
  Closed: & FBh, the buttons let go; points left, the box DS:3E17 and the round again. The end puts the screen back
  (+0A6B5: black, the screen, copied, the palette faded back).
- A screen of buttons' poll draws the pointer into the buffer (`+077EC`, what is under it kept: `Drawn::PointerKept`),
  so a message box's copies show it until `+0541E` takes it off. A choice box's, a list's and a screen of regions'
  poll draws it (`+05454`), copies and takes it off (`+0541E`); `+05458` draws nothing while one is drawn, so their
  first poll shows the kept one and takes it off (`Drawn::PointerPoll`).
- The session spends the points (the strength's second arrow click isn't taken by the original either), presses
  Done with one left (the box), spends it and ends: every field, sound and the screen's frames match; the world's
  frames after it differ by the town's view (the floor half and the second layer's walls, `world_flags` & 4, not
  ported: roadmap phase 11).
- Its frames match since 2026-11-25 (every picture between ticks too): the minute's check comes after the compass in
  the command keys (`+04BB9` after `+04957`), so the box is dissolved over the pass's view with the compass; it is
  centred on `clip_rect`, still the view's rectangle there (0, 0, 319, 146); the scene's MAP2 is the one the screen
  keeps while the level is written away (`level_up.map2`, as its map and floor: a town's upper walls); the points-left
  box (`+12A7A`) is centred on the screen, in DS:1036's tiles (marble, not marble2).

## Loot (2026-11-20; roadmap phase 6, `core/src/loot.rs`)

- A body clicked within reach (`+29B6A`, from the enemy's pick: no flag 4000h, its state C5h or the gone flat's):
  a creature holding its cell's item (`held_items`, DS:0622) lets it go: item 7Bh its text on the player's cell,
  else the text none and the key given (`+19456` AH 3, `+248C5`). Else `+19456` (`+248B3`) with AH 0 (a monster: AL
  its +4) or 1 (a person: its +5): `+24658` keeps DS:12BC..12C2 and clears DS:4BF6; `+24A78`: the body's gold (+407h,
  now the creature type's `gold`) to the player's and "You have found %u gold pieces!!" (DS:4CFA); DS:4BF4 1 then 0
  at once (+24AC1, +24AC7), so with no items "The %s has nothing usable." (DS:4C70) follows the gold too (changes
  nothing the game does). `+24E2F`: its items present (40 from +6Eh, up to the first not present) in `+17070`'s list
  (kind 0Bh, DS:5006's spec, `list_wait`), each taken (`+24CB1`: the first free place, the weight `+166D5` not
  ported, the copy, `items_sort`, then `item_remove` on the body's record: a potion one fewer and kept while its count
  isn't below 0, the player having had the whole stack: quirk `loot_potion_stack_kept`, shown by `lootpotion`), until
  none is left listed. `+24CB1` weighs the item's +1 word, a potion's count less one (`+166D5`, byte-swapped: 40h and
  80h as nothing), so a stack of two weighs 100h and a caster of t-8's strength can't take it: `lootpotion` gives the
  rat (t-8's scenario, record 2) a stack of 65 (40h), taken with the pointer on its row and Enter (Enter off the
  list's rows closes it).
- A pile's flat (`flat_kinds` other than 1, 11, 12; the ninth, 8, after `+23873` (+299BF): the artifact's errand's
  chest at DS:0FEE's cell is opened as a chest of kind 7 is, else the pick goes on at +29AAB; sessions `ninthchest`
  and `ninthflat`, a scenario's: no recorded level has a flat of the ninth kind) clicked: `+29B1C`, `+19456` AH 0Fh
  with its cell; the staff's piece (kind 13, `+248E6`); `+24B1A` finds the level's records at the cell (none:
  `+24330` with DS:4C91 0 makes them there, `ninthflat`: one try, no cap, each pile at the clicked cell DS:12C0 once
  made, no flat put);
  `+24967` lists those of the place's treasure kind (`+24531`), each first made right (`+245AD`: no gold and no
  price, gold 0Fh) and named (`+24482`); none, "There is nothing usable left here." (DS:4CD7). A row taken
  (`+24BB3`: the row-th record at the cell of the level among DS:0FF2, `+24C12`): its gold to the player's, else its
  item (a potion with one of its class not flagged 2 carried one more of that, `+18EF4`), the cell's flat gone with
  its last row (`+24AE9`), the record out of the table (`+1780D`) and DS:0FF2 one less; then listed again.
- A chest of no errand's (the INF's `*ITEM 7`, `chestc.img`; DS:C93B) clicked (2026-12-23, `+299E6`, `clicks::Lock::chest`):
  `+23873` first finds it not the artifact errand's (DS:0FEE another cell, or not that errand's dungeon). Its lock's
  level (DS:13CC) is 1 to 14, rolled with the chest's cell as the generator's seed (its high word 0; a building's lock
  takes the cell twice, `+0402F`), the old seed given back. The lock's mode (`+0414E`, DS:0DC4, Open's: none shut,
  7D0h sure, else the player's level less the lock's, times 5, and the mode against a percent roll; cleared) opens it.
  Shut, the player's chance is rolled and its result dropped (quirk `chest_lock_roll_dropped`, shown); not pilfering,
  the lock's text (`+23775`); pilfering, ended (`+256AF`) and the cell looked up among those pilfered from the
  player's record, not the chest's (quirk `chest_pilfered_check_player_record`, shown: the second try is made, the cell
  put in twice), else the chance rolled: opened, or the chest's cell among those pilfered (`+28D9E` through
  `view_faced`, left 0) and the click's failure. Opened (`+29A67`): "The chest opens..." (DS:7C4B) for 0Fh passes, the
  chest's map byte the INF's ninth kind (`*ITEM 8`, `chesto.img`), sound 15h; clicked again, it is a pile (`+299BF`,
  on at `+29AAB`), its treasure made at the click. Sessions `chestpick` (both tries failed: the player's level byte is
  0) and `chestopen` (DS:0DC4 by edits: 1, shut; 7D0h, opened; its pile listed), scenarios from `artifactmapdown`'s
  end with DS:0FEE made 0, matching whole. The Crystal Tower's third level (`crystal3.inf`) names both chests.
- A key's flat (`flat_kinds[1]`) clicked on a cell with no text (`+29AD0`, `+29BF2` none): "You see a worthless
  key..." (DS:7CD3) for 0Fh passes, the key left (`+29BDC`). Session `worthlesskey` (from `artifactmapdown`'s end: the
  chest's cell emptied, the key put at (47, 15), the player 200 south of it), matching whole. A flat is picked within
  230 of `moved_position` (`+2998C`), and a click acts only in the view's middle zone (`move_zones`' fifth: x 57h to
  EAh, y 29h to 73h; below it the zones move the player): a key on the floor straight ahead is clickable from about
  180 to 230 away, drawn there behind the weapon's hand (the pick is the view's, drawn before the hands).
- `+24967`'s listing copies each of the 200 records to DS:4BF6 in turn (the 200th stays there), and `+245AD` makes
  the copy right, never the table; `+24BB3` copies the record taken there, made right again.
- Shown: the body's path by `t-8` and `t-53` (the rat's body clicked: "The Rat has nothing usable."), every field,
  frame and sound; the pile's by `pile` (from crypt's end, the player at (38, 24) facing +y, angle 0: 512 is a turn;
  the pile's 37 gold and its weapon taken, gold 152 to 189, DS:0FF2 25 to 23): every field but the crypt's
  `view.flat_look` and `picked.frame` that follows it.
- The lists' rows (2026-11-26): a pile's are its records' names (`+24482`: its gold, unless FFFFh, as "%u gold piece"
  for 1, else "Bag of %u gold pieces" (DS:4D36, DS:4D44); else with +7 not FFh DS:2052's; else its item's,
  `+18CC4`), a body's its items' (`+24E5E`), one after another, in DS:102E's font; `+17074` keeps the buffer and draws
  kind 0Bh's `newpop.img` over it, and puts the buffer back as it returns (`+172E0`). `pile` matches in every frame.

## The town's lists and the day's jobs (2026-11-20; roadmap phases 2 and 10)

- `+157FF` (`places.rs`' `town_lists`), as a town is entered (`level_entered`'s +046C1): the game's random state
  kept; the town's seed (its record's +26h << 16 | +28h, DS:8B98); the grid made again as `make_town` makes it
  (`+15B5C`); each block named as `read_block` names it (`+15AC9`: the same two draws and quirk
  `town_block_numbers`), its MIF's header (6 on, 3Dh bytes) adding +1Bh, +1Dh, +1Fh to the taverns', stores' and
  temples' counts (DS:1387, DS:138B, DS:1389); then `+15A0F` for each: the map's words that are its texture twice,
  each a cell (y << 8 | x) and two draws (taverns below 17h and 17h, from the seed the grid left; stores below 14h and
  0Ah and temples below 3 and 5, 9 or 0Ah by the first, each from the town's seed), drawn again while the pair is an
  earlier door's, the scan's draws undone after it; each count at most the doors found; the guild's door (DS:138D)
  and the palace's (DS:138F), the first in the map; the temples' first entry 0701h or 0802h in the places 2 and E0h.
  In the village: 9 taverns, 9 stores, 2 temples, the guild at (13, 51), no palace (7F7Fh).
- `+1AC98` (`jobs.rs`), next, on a new day (`day_cycle` not DS:0FC8): the jobs not taken cleared (`+1AD5F`), a seed
  of the BIOS's clock (`bios_clock` at +09D6A, +09D6D), the game's random state kept; a draw below 20 under the
  player's level makes a palace's (not ported); else up to 4 taverns' (`+1B6A4`: offered at a tavern of the list
  drawn, no two at one; a kind below 4 but 2; +1B7A1's seed << 2 with a bit; the destination `+1B728`: a tavern, a
  store, a temple or the guild by a draw below 4, its entry drawn again while it is the offering tavern; +1B7BF's
  draw below 10, or the third kind's +1B81D; its time the day's noon and a day more; the reward 15 to 20 times the
  level + 1). `exit` makes the village's four and they match in every byte, as through `tavern`.
- The offer (`+1A85E`: `+1A890` for a tavern, `+1A8D9`, `+1A9F9`: `+1B680`'s text by DS:0AB0, `+1B691`, the template
  `+1BCB4` and its codes `+2DA2A`, a Yes/No) is next; then the tavern's menu.

## The tavern (2026-11-21; roadmap phase 5, `core/src/tavern.rs`)

- `tavern_menu` (+1D27C): DS:137F 4; the room's state cleared (+1DA55); the jobs offered at this door (+1A890:
  state 2, +10h the door) offered by `+1A9F9`, which runs twice (`+1A85E`'s, `+1D952`'s): the keeper's word
  (template 56h, `+1B5D6`: a variant drawn, a message box), the offer (57h + its kind, `+1BCB4` with AX 1: a Yes or
  No choice box titled by the text, DS:6E8F "YN"), DS:137A each template's key, `moved_position` the place's (its
  record's +26h, +28h << 7) while the offer waits (`+1B691`); refused (`+1AC63`), state 0 and 5Bh's word; taken,
  56Fh's word, the logbook's entry (27h + kind + 4D6h, `+27E3A` not ported) and state 1. Then the keeper's level and
  margins (`+163E7`, `+16438`: the global random state), the room's file (`+1D98C`), MENU OPTIONS (DS:723C, "BGSRE";
  with a room "BRE").
- Get a room (+1D5CB, +1D691): the rooms' list (`+17074` kind 0Ah, DS:505B's spec, DS:2892's five names), the days in
  the text editor (`+167C8` with DS:13D3 2: `text_editor` at 22h, two characters), all digits or asked again, 0 the
  menu; the price the room's word's low byte (DS:28C3) times the days (an 8-bit `mul`), the haggle with DH 3 (the
  offer and the deal, a draw of 3 each); paid, DS:1019 (mapped `room_hours`) 24 a day, DS:12CA the end (the days
  times 1440 from now), the room's file (`+1D3D1`: `in` and the door's place in decimal past its first two figures
  and the game's extension: its hours and end) written twice. Session `room` (the job refused, G, the first room, 1
  day, YES, YES: 10 gold) matches in every field (since 2026-11-22: the job's Yes or No box's text is filled by the
  codes engine, "The text engine's codes", and drawn in DS:102C's font, arenafnt.dat, which `+1BCB4` makes current
  and `choice_box` keeps: the box's size sets the mouse's bounds). Every frame matches since 2026-11-26: the bar's
  editor (`+1689A`, as the guild's count and the temple's blessing) is drawn in the bar lines' font and colour
  (DS:102E's, C0h: `Arena::bar_editor`); the haggle (`+1DA8E`) names the room (DS:2892's) and a keeper made by
  `+1214B` a second time with AH cleared and AL and EBX as the first call left them: province 0 (the file's close
  left AL 0) on the first seed's high word over namechnk.dat's DOS handle (2), so the haggle's keeper isn't the
  tavern's (DS:7311's, the first call's). An error that changes nothing the game does, only that name in the texts.
- On the taverns' holiday (DS:13C9 1: holidays 0, 2 and 9 of DS:3353's entries, byte 0 4), a room chosen
  (`+1D6BE`): 100 at the holiday's room factor (`+163AB` with 3, the entry's +3: the price times it / 4, at least 1
  where it isn't 0); nothing (the second holiday, day 45, factor 0), a day of 24 hours for nothing (`+1D756`: "Today
  you can have the room of your choice free of charge for the next 24 hours.", DS:74FB, in +15C2E's look; DS:12BE 1,
  the end a day from now, the file written twice). Else the days as on any day, their price at the factor (`+1D744`:
  4, unchanged; nothing would take the free day too). Session `roomholiday` (the clock the next year's day 45 by an
  edit, the job refused, G, the first room) matches whole.
- The room's file's name (`+1D384`, 2026-12-22): with `player_state` & 4000h (inside a building of the wilderness:
  `+00DCE` sets it as the wilderness's loop ends with `location_kind` 4, `+00E91` clears it as the building is left)
  `+2E34B`, the chunk the view was in as the wilderness was left (the window plus one where DS:0610, 0612 are past
  2000h, y in the high word); else `+214E2`: the door's entry in the taverns' list among its count (`+157F1`), the
  list's first when it isn't there (quirk `door_past_its_list_count`). A wilderness inn's door (special wall 3,
  `+042D2` as a town's) reads the file (`+1D988`) before 4000h is set, so under the last town's first tavern's name
  (the wilderness keeps the town's lists, `+157FF` not run there), while inside it is written under the chunk's:
  quirk `wild_inn_room_file_town_name`, a room rented at a wilderness inn not found at the next visit (fixed, read
  under the chunk's name the view is in). Session `wildinnroom` (a scenario: wildinn's inn wall clicked, a room
  rented, IN31646.64 written; out by the door, the wall made the inn's again after the wilderness was made again,
  entered: `loot_kind` 0) matches whole, and shows the switch (`loot_kind` 1 at tick 207).
- The rest there (`rest.rs`): `+1D324` reads the room's file (none, or past its end or within an hour of it: no
  hours); until healed (`+15CBF`) all the hours left, for hours (`+16097`) the asked ones within the room's time
  (`+1DAE8`; more, its question, "Rest"); each 60 minutes (`+0142D`), an hour's recovery, the room's hour less and
  the hours passed more (DS:1016), an enemy ending it; until healed, healed ends it and the file is written. Then
  the vision if due, else the fade and the buffer cleared, the player put on a bed (`+23A2C`: a TARG cell drawn,
  the global random state), the place's palette; `peaceful` 1; three passes (`+15D7E`, `+15EBD`), then the hours
  passed in the status line (`+15E6F`) and its message. Session `roomrest` (2 hours) matches in every field, frame
  and sound.
- Buy drinks (+1D4C3, 2026-11-27): the bar and the gold, the tavern's ten drinks (`+1D82D`: `random_seed` the place on
  the door's entry in the taverns' list, put back after; each drawn below 16, again while `+1D93F` finds it among
  DS:9302's ten, scanned to the first zero, so Beer, drink 0, never: quirk `drinks_beer_listed_again`) as rows
  "\t200%u gp\n%s" (DS:7411; DS:21E8's prices 1 to 3, the holiday's factor +2; DS:2112's 16 names) in `+17074`'s kind
  0Bh; the drink paid (or DS:198C), "You finish the %s..." (DS:74AF) in a message box, `minute_timers` 3Ch and the
  drinks counted (its +1, which counts down each minute too); past the tolerance (the endurance / 12 for race 0,
  else / 25) drunk (`+1D8F1`: flag 20h for 60 minutes, 120 for race 0; its two parts the eight attributes by DS:7349's
  +5 and -5 times a price, then negated) and `record_derive`. The price is the drink's at the tolerance's place in
  the list, not the one bought (quirk `drink_effect_by_tolerance`, shown). Session `drink` (three drinks, the
  endurance 50 by an edit) matches in every field, frame and sound; its "You are Drunk." is drawn by the world's pass
  the menu closed into (`+05011` after the command keys).
- Rumors (+1D68C: `+1FD37`, 2026-11-27): the seed the timer's count (not put back), Rumor Type as a citizen's; Work the
  first palace job offered (C5h + its kind) or C4h; General by `game_minutes` with `moved_position`'s x added to its
  low word, over 8, the low byte's parity: odd 9Fh, even DS:0F3E's job (another town's done: none in the port, B9h);
  each told by `+1FE23` (DS:137A the key, the template, a message box in 60h: the C0h set before 9Fh is set over).
  Session `tavernrumor` matches.
- Not ported yet: sneaking into a room (+1D5D9: `+16D39`'s check, then the guards' `+03F6E`), the rooms' files'
  clean-up (+1D9F1), the jobs taken checked as a tavern is visited (+1A8D9), the escort's person (+15169).

## The temple (2026-11-21; roadmap phase 5, `core/src/temple.rs`)

- `temple_menu` (+1DB98): DS:137F 5; `+1DF9F`: the keeper's picture and `%tem` (the presentation's), the main quest's
  piece (`+1F2A1`, not ported), the jobs (`+1A85E`: none offered at a temple; the taken ones done here, `+1A8D9`, not
  ported), DS:13C9 by the holiday; MENU OPTIONS (DS:7554, "BCHE"), its handlers DS:759D.
- Heal (`+1DC07`): at the health's most, DS:75D3 in the bar (`+16671`: its click); else 15 times the level + 1 (the
  holiday's factor, the entry's +2), nothing healing at once, else DS:76A7 asked in the bar with its row (`+167C8`
  with DS:13D3 1, `row_wait`), then `+17900` (the buttons let go); YES, paid (`+1DEB2`: too little, DS:198C) and
  DS:75BC, the health its most. Session `heal2` (from `temple`'s end, the keeper at (11, 8), the health 20 by an
  edit: H, YES: 15 gold) matches in every field.
- The blessing (`+1DECB`): the least donation 5 times the level + 1 (a byte; the entry's +5), typed in the bar's
  editor (4 characters), paid, and on the day's first (DS:13CD) or a day past it, `week_bonus` more by the donation
  over the least made 0-255 (`+1746C`); within a day the donation is kept (DS:13D1) before it is compared with the
  day's earlier, so none blesses (quirk `temple_blessing_same_day_lost`). No session reaches it yet.
- Cure (`+1DCAE`, 2026-11-27): the record's flags 1 Diseased, 2 Poisoned, 4 Cursed (`+1DE8D`; none, DS:766C with the
  name in the bar); a row each "\t190%u gp\n%s" (DS:7633), its price DS:76A3's 25, 50 or 75 times the level + 1 (at
  most 20) plus the most health (the record's +5Bh), the holiday's factor +3; two or more, a row to cure all
  (DS:7640, the total before the factor); `+17074` kind 0Ah, the title "Curing %s..." in DS:102C's font (the tavern's
  in DS:1026's). One chosen: paid (`+1DEB2`) and cured (its handler's flag, `+2EBD4`). All chosen: paid the EAX the
  list left, its low word the row (quirk `cure_all_priced_by_row`: in `cureall` its high word makes it more than the
  152 gold, refused); paid, its handlers counted in AX, which the first sets to 1 and `+2EBD4` to the record's offset
  or segment (quirk `cure_all_counter_clobbered`: the next call through a word past DS:7620's three). Session
  `cureall` (diseased and poisoned by an edit, the row to cure all) needs EAX from a hook (`cure_all_price`).
  `cureallpaid` (`cureall` with the gold FFFFFFFFh by an edit, the price past 4e9 refused at
  4e9): paid, the first handler cures, the next call goes into the middle of `items_sort` (+19260), whose byte swaps
  (+193B8) run over memory (the gold zeroed among it), and the original reaches no sync point after tick 41: the game
  stops in the pass that pays, so no comparison can show the switch; the port notes the path (`unported`).
- Not ported: the temple's screens' drawing.

## The world map and the journey (2026-11-21; roadmap phase 8, `core/src/worldmap.rs`, `core/src/journey.rs`)

- `world_map_key` (+257DF, Shift M) refuses as before (`travel.rs`), else lets the view's memory go (`+0A611`: the
  level's map and floor null while the map shows, as mapped) and runs `world_map` (+26F70): a screen of regions
  (tamriel.mnu, DS:6C56; `regions.rs` now calls a region's handler by its address, +5Eh). A province's region runs
  `+270E6`: its record read, `+3241A` (the flags kept), and a screen of regions of its own (mapbtns.mnu, DS:6C7C)
  inside the handler, the world map's round stopped there (`Round::Nested`) and ended after it closes; its round's
  call (`+27595`, spec +1Ah) takes the place nearest the mouse (`+27AEA`: the larger difference and a quarter of the
  smaller, the 32 cities to villages always, the 16 dungeons when found, the later of equal ones; none in the
  Imperial Province) and, a button down, picks it (`+27334`: the town the player is in refused but from outside it,
  `world_flags2` & 200h; the destination at DS:1929) and says its days in a message box (`+273F3`).
- The days (`+147A9`, `journey.rs`): the places on the world's map (`+14AC3`), a line between them from the higher
  one (`+14B0A`, the last pixel left out), each pixel's terrain read from TERRAIN.IMG loaded whole by `+0742C`, so
  12 pixels before (quirk `journey_terrain_header_read`), its weather's place by the province rectangle holding it
  (the record read last tried first: the provinces overlap), then the speeds by terrain and month (DS:349A) changed
  by the weather (DS:34EE); 2000 / speed a pixel, the days the sum / 100.
- Travel (`+2773D`): over 20 days a draw of five either way that only a ranger keeps (`+27CC0`; quirk
  `journey_days_variation_lost`), each day 1440 minutes, then 1 to 23 hours, the place set (`+15428`), the arrival's
  template key in DS:137A (`+27867`: a city's 258h + province × 8 + place, a town's 58Eh, a village's 58Fh) and a
  variant drawn; `jobs_day` FFFFh, DS:12A2 1, both screens closed; `world_map`'s end sets `location_kind` by the
  place and `world_map_key` ends the world loop (`world_flags` | 80h).
- The days' events (`days.rs`): the day's (+01607: the taverns' jobs past their time ended, `+1B338`; `input_flags`
  & FEFFh; `roll_weather` +148F3; a knight's things mended, `+0172E`) and the hour's (`+1B228`, the palaces' jobs).
  `+1B338` (DS:8A56 kept and 0 while it runs): each of the taverns' four records (DS:0DCA, 29h each) past its last
  minute (+0Ch): taken (state 1), its message (`+1B5D6`): 595h when resting (`peaceful`) and not of kind 2, else
  DS:6DAC[kind] + 4FAh, in a box over the view (parchment and EEh on a journey, marble and 60h else); an escort's
  (kind 3) companion leaves (`+1B5B4`); its flags 0, as any other state's. The message's codes take DS:0F72's record,
  which `+1B5D6` doesn't set (quirk `day_job_message_last_record`, shown by `jobexpired`). Sessions `roomjob` (told
  resting), `jobexpired` (awake, DS:0F72 another record by an edit), `jobexpiredmenu` (as the tavern's menu closes:
  the box centred on the screen's clip the menu's screen left, below "The drawing clip").
- The screens of regions' set-up (`+31A24`): while DS:B7E4 is 0 (the world map's, `+26FFC`) the palette faded to
  black in 6 steps before the picture and to the MNU's own (read after its picture, its header's flags 100h) in 6
  after the buffer's copy; the world map's call (`+270AE`) draws outprov.cif's IMG of the player's province
  (`+17608`) at its place. `world_map` and a province's handler (`+27102`) first fade to black and clear
  (`+16EF2`); a province's screen (DS:B7E4 1) fades nothing.
- A province's map: its picture (palette, then drawn), its places (`+271D8`: each group's raw picture read whole,
  `+27295`, centred on each place, colour 0 left out: the cities (city.img 16 by 11; the Imperial Province's one), the
  dungeons found but the first (dungeon.img 14 by 8), the staff's dungeon found (stafdung.cif's IMG of the province at
  its place), the towns (town.img 9 by 10) and villages (village.img 8 by 8) but in the Imperial Province); the
  buffer kept in page 4 (`+2713D`); then its screen's set-up draws mapbtns.mnu (DS:6C29) at its place and copies.
  Each round (`+27595`) puts the kept map back, marks the player's place where this is the player's province
  (`+2768F`: mapout.cif's IMG by the location's type, centred; the staff's dungeon instead its rectangle remapped,
  DCh to C2h here or DFh, `+09D84`), writes the nearest's name (its record's, in DS:102C's font at its y less 14
  or 12 by type, x less half its width kept on screen, in CEh a column right then DFh), and after a pick, three
  rounds in four, marks the destination (mapblink.cif's); the poll copies. `questback` and `questheartgive` match
  their province maps' screens; the port keeps only the last of the rounds that drew nothing else.
- The arrival's text (`+27867`): "You have arrived in " and "The %s of %s\rin %s Province.\r" (the place's kind,
  name and province; in the Imperial Province DS:6C42's text), "The date is\r" and the date, " It took %d days to
  reach your goal. ", then the template's variant (`+1BCAC`, width 50); its line feeds and carriage returns made
  spaces, broken at 50, the breaks carriage returns, one more at its end. `+04ACD` shows it (`+0965E` with flags 7,
  padding 5, in the view's clip) and waits for a key or a button; nothing takes it off, so the tick's screen has it.
- The staff dungeon's screen (`+29612`, with the location's province): the palette black, its picture (DS:7C74's,
  the one DS:7C6C has for the province), dungeon.txt's part after as many `#` as the picture's number, its lines
  centred on x A0h from y 85h, 9 apart, in the teeny font in FFh; the buffer copied and the picture's palette faded
  in over 12 steps; each poll of its wait draws the pointer kept in the buffer (`+077EC`).
- Elden Grove (location 20h of Valenwood, (77, 100) on its map): session `questgrove` (from `questheartgive`'s end,
  by edits at the palace's door out; Shift M, Valenwood, Elden Grove, Travel, the screen's button, in) matches in
  every field to its end (67 ticks), its screens to the dungeon's first pass (the fog's light). Its way down is
  elden1.inf's `*LEVELDOWN` (texture 0Bh) at (9, 87); the third piece (`*ITEM 13` of elden2.inf, flat 2Dh) is on
  the second level at (80, 19), a caster near it. Session `questgrovepiece` (from `questgrove`'s end: by edits before
  the way down, Up held; by edits one cell from the piece, clicked at once: a creature's spell killed the player
  within seconds when the click came later) matches in every field to its end (45 ticks): the piece taken, three.
- The tick of a journey's Travel ends in the new place's first pass: the presentation draws it as a level entered
  (the pass's records, then the view from the level's start).
- After Travel the province's map closes and `+32446` puts back the world map's button state but not its table of
  regions (DS:B7D4, set only by `+31A24`): the rest of the world map's round has the province map's regions (quirk
  `world_round_province_regions`; `button_index` 1, Travel's, at the round's end).
- The same pass goes on in the place left: the holiday told (command_keys `+049D9`: past the level's third pass,
  on a holiday, `+2EB3C`, not told today, `input_flags` & 100h, which the day's event clears; its template 2Fh +
  its place in a message box) and the arrival's text (`+04AD5`: `player_state` & 100h past the third pass; the
  text, kept in a file by `+27867`, in a box `message_wait` answers), then the world loop ends and the town is made.
- Sessions `journey` (Neugrad Watch to Falcrenth, a day and 17 hours; then the holiday's box, the arrival's, and the
  town's first passes, 21 ticks) and `journey2` (to Archon in Black Marsh, 44 days through three provinces; the seed
  edited before Travel so the draw is 9) match in every field to tick 16 and to their end;
  `journey_terrain_header_read` and `journey_days_variation_lost` shown. `journey` differs at tick 17, the new
  town's first pass: `actors[0].frame` (original 5, kept from the village; the port 0: something in the town's
  making or first pass sets it, not found yet). Not ported then: a journey to a dungeon (`+1544C`) and dungeons'
  texts (`+29612`), since ported (below, "The journey to a dungeon"), the Search (`+27314`, since ported, next), the
  maps' drawing past their pictures, the template codes in the holiday's and arrival's texts (`+2DA2A`) and the
  arrival text's first lines.
- The province map's Search (region 3, `+27314`, 2026-12-22): `+27A2C` clears DS:9C62's 500 bytes (`+077C8`) and
  asks a name into them (`+17570`, `+17574`: the key queue emptied, "Enter the name of the city or press Enter key for
  a list." (DS:6AD1) in `%s\r` (DS:4FBC) in a text box, flags 7 and padding 0Ah, in the font, tiles and colour current
  (DS:102C's, parch.cif, EEh), the dissolve, and the editor at (55h, 100), 20 characters, 305 by 12, Esc emptying the
  text). A name begun by a letter is compared with the province's 32 cities', towns' and villages' names (DS:1445,
  19h apart: `+27A9E`, `+09C2C`, letters' case aside, to the name's zero): the first the same is DS:A8AE. Else (none,
  or not found) the 32 names are copied one after another over DS:9C62 (`+27A8B`, `+09CA0`) and listed (`+17070`
  kind 8: DS:5006's spec, which cancels by Esc or the right button once both are let go, `+31F05`'s wait on
  update_mouse, popup8.img (DS:4F9A), the rows in DS:102C's font and EEh, past them
  F0h); a row chosen is DS:A8AE, none (FFFFh, `+172C9` making its low byte 1Fh: still negative) and the Search ends
  there. A place found is picked as a click picks it (`+27334`: the town the player is in refused by "You are
  already in %s." (3276:500C, DS:0A22) in a message box, and DS:6C28 0), and picked, DS:6C28 1 and its message
  (`+273F3`); then the buttons let go (`+1775D`) and the key queue emptied. The dungeons can't be searched (32
  places only). Travel with nothing picked lets the buttons go and says "You can not travel until you have chosen a
  destination city, town, or village." (3276:5024) in a message box. Both boxes are drawn as the destination's
  message (their dissolves carry the dissolve's own state on, the presentation's). Session `mapsearch` (journey's start: Search four
  times, "falcrenth" found, "xyz" not found and the list's third row, the list let go by Esc, "neugrad watch" the
  village the player is in; then the list's second row, Dawnstar, and the journey there) matches whole.
  Two slips that change nothing the game does: the editor's box, 305 wide at x 55h, reaches past the screen's right
  edge (to 390), its rows running on into the next (the frames show it the same); and the names' copy isn't bounded
  by the 500 bytes cleared, but the provinces' 32 names take 386 bytes at most (High Rock's), so nothing past them is
  written.
- Travel with the record's flags & 7 (DS:05B1: poisoned, diseased or worse) asks first (`+1621B`, `+16229`:
  `choice_box` with DS:6B1D, "Considering your condition, you may not survive this journey. Do you wish to attempt
  the journey?", letters DS:4B60 and Yes, No from DS:4B63, in DS:102C's font, the parchment and colour EEh): any
  answer but Yes returns from Travel at `+27866` (no `+27842`: the map stays open and its round goes on). The
  question is a screen of its own in the province map's round (`WorldMap::question`, `choice_wait`). Sessions
  `journeysick` (Yes, the journey made) and `journeysickno` (No), scenarios of `journey` with the player poisoned by
  an edit, match whole. (The question was named the main quest's before it was read: it is the condition's.)
- To check: `world_map`'s end sets `location_kind` 0 for any place but a dungeon, also when the map is closed
  without a journey (from the wilderness, kind 1, that would make it a town's); no session has done it yet.

## Repair (2026-11-27; roadmap phase 5, `core/src/repair.rs`; sessions `repair`, `repairwait`, `repairback`, `repairlong`, `repairgold`, `repairfull`, `repairdear` match whole)

- The jobs are DS:76E3's five entries of 18h bytes: +0 in use, +1 the minute the job is ready (a dword against
  `game_minutes`), +5 the item's 19 bytes as it was (worn flag and all). The store's set-up reads its `re` file into
  them if it is there (+1E200; nothing else clears them, but the close, +1E1E0, writes them back and clears them, so a
  store without a file finds them empty); the close deletes the file when no entry is in use (+20F0F). The jobs are
  kept in order: one taken back moves the later ones up (+1E30C).
- With a job, "Which job do you wish to inspect?" (DS:780A) over `newold.img`'s row: NEW, OLD (the jobs' names in a
  kind 0Bh list, +1E342, in the bar's font), CANCEL. A job not ready says how long (+1E23B: a day or more in days,
  58Ch; more than six hours in hours, 58Dh; else 58Bh "any minute"), and a click (+167C8 with DS:13D3 0: the buttons
  let go, polls with the pointer left in the buffer, the bar back). A ready one: mended in its entry (condition to its
  most; category 2 in hand 0, its charges +3 from the condition's low byte), "Your %s is ready.", weighed (+166D9: too
  heavy, its message and the job kept), a free slot (none, DS:19DE and the job kept, the weight counted all the same:
  quirk `repair_pickup_weighed_when_full`), the item into it not worn, the job out, sorted, `yesno.img` drawn.
- A new job: no free entry, "Sorry, I already have my hands full..." (DS:77D2); the inventory's list as selling's
  (+2174E); an item whose condition is its most (category 2 in hand 0: its charges +3 against the most's low byte) is
  refused (DS:77AD). The terms (+1E3F8): a price from 10, a tenth of it in gold and 10 days; below, 1 gold and the
  price in days (quirk `repair_terms_low_words` for the quotients kept in words). The template 590h (+1E63D turns `%a`,
  `%t`, `%i` into `+08D14`'s `%u`, `%u`, `%s`; the templates come from `+1BCB4` with DS:101C FFh: codes not filled,
  filtered, squeezed, lines of 60), `yesno.img`'s row: YES the deal; NO three questions (DS:7761, kind 0Bh, DS:102C's
  font): the gold typed (58Ah, then the days the price over it, 592h), the days typed (589h, the gold the price over
  them, 591h), or not interested (594h, a click, no job); each typed text not all digits asks again with the editor
  keeping it (quirk `repair_typed_kept_on_asking`); CANCEL none. The deal (+1E436): 593h in the bar first, then the
  gold checked (DS:198C) and taken, the ready minute the days × 1440 in a word past now (quirk
  `repair_ready_minutes_wrap`: from 46 days early, 8192 at once; the uesp's "cheap repairing"), the job stored and the
  item removed (`item_remove`, a worn one's weapon type again).
- The bar's editor sits on the line after the question (+168A9: DS:A872, the question's lines, × 8 + 93h): the
  repair's questions have two lines, the other services' one.
- Not ported: a job's item of a kind from 80h (+26F41, +26F59: its record made at DS:13DA; an artifact at the smith).
  An equipped item given to repair: the job keeps the worn flag, `item_remove` and `weapon_type_set` run as the code
  says; no session gives a worn one yet, so the uesp's report of a game left in a broken state that way (its digest
  in `notes/sources/`) is neither confirmed nor registered.
- The store's buying checked the weight before the gold in the port; the original checks the gold first (+21251,
  DS:198C in the bar, +16671), then the weight (+212A1, +166D9): fixed with the repair (no session reaches either).


## The haggle (2026-11-28; roadmap phase 5, `core/src/haggle.rs`; sessions `haggle`, `haggle2`, `haggle3`, `haggle4`, `potionhaggle`, `roomhaggle`, `sellhaggle` match whole)

- `+19960` (DH the kind: 1 the store buying, 2 the guild, 3 the tavern's room, 4 the store selling; 5 and 6 others,
  not ported) sets its terms as it begins: the price (past 65000 halved, `+1998E`, DS:65A5 1: see below), the margins (BX and CL, kept in
  DS:13CA and DS:13CB at `+19999`: the caller's, which read them there as the service's set-up drew them, `+16438`;
  the guild's potions 44h each, quirk `guild_potion_margins_fixed`, so a magic item haggled after them in the same
  visit, `+1CCCA`, takes 44h too; the artifact's contact 1Eh and 28h; mapped as `haggle_margins` since 2026-12-08),
  the player's mood (DS:65AA: the
  personality's percent, `+17447` of DS:01D3, at every caller), the patience (DS:65B1: 8 less the margin over 52), the
  least the keeper takes (DS:65AD: the price less a 256th of it times ((100h less the margin) / 2 + 19h + the mood / 2)
  / 2, a word; selling, or a share past 7FFFh, the price more by it: the most he gives), how he meets an offer (DS:65B2:
  (the second margin less 80h) / 2, signed).
- NO to an offer (at a price not 1) asks the player's (+19A29: DS:65A2 the round, one more; "Enter counter offer :"
  in the bar, DS:65CA; the editor, 6 characters at DS:6599, on the line after it). Nothing typed leaves; a text not
  all digits asks again (DS:6599 emptied again, the round kept); the number (`+052F2`, a dword) is kept as its low
  word (DS:65AF; quirk `haggle_offer_low_word`), the first round's in DS:65B4 and DS:65B6 too.
- Buying (+19AED): an offer at or past his price is taken at it; below his least an insult; else (the offer less the
  least) × 256 over (the price less the least), less the margin's lead over 80h, more the mood's: none or less, his
  counter; from 100h taken; else a roll of 256 (`+16EE7`) at most it takes it. Selling (+19A95): an ask at or below
  his price is taken; past the first ask or his most an insult; else his counter (the chance it weighs is never above
  0: `and ax,ax; jae` jumps over it anyway, which changes nothing).
- His counter (+19B6F): the mean of his price and the offer (17 bits), and half of it times his way over 128. Buying:
  the mean past his least, else the mean and that product, at or below the offer, takes the mean; else his price the
  mean, at least the first offer. Selling: the mean (the mean less one when that is the ask), at most the first ask.
  Each counter costs a patience; gone, he gives up. Then DS:0FE6 | 1 (the player's block) and his text (situation 4)
  over his row: YES takes his price, NO asks again (another round), CANCEL leaves; at a price of 1 the row is
  `yesno.img` and NO leaves.
- An insult (+19BEC): a patience less; gone, he gives up (situation 3); else situation 2; each a click (`+167C8` with
  DS:13D3 0), `negotbut.img` again. The texts: the kind's file, situation × 15 + 3 × the margin's band + a draw of 3
  (`store::offer_text`), `%mm` his price now (DS:65A3, kept in DS:65B8).
- A price taken opens the deal (+19F1E: the bar back, `yesno.img`, situation 1) at it; the caller's deal pays it.
- A price past 65000 (FDE8h, `+1998E`; 2026-12-23, sessions `sellhalved`, `sellwrapped`): the haggle runs at its half
  (`shr eax,1`), DS:65A5 1; the keeper's offer and `%mm` shown doubled (`+19A75`, `+19E8F`: DS:65B8 the shown value), a
  counter offer typed halved before its low word is kept. The half past FFFFh is kept as its low word (quirk
  `haggle_price_past_word`: 200001's half 100000 is 86A0h, shown 68928; fixed, held at FFFFh, shown 131070). A price
  taken returns in EAX to the caller, which pays or takes it: at `+19D11` (the first YES, an offer at or past his
  price, YES to his counter) DS:65B8, the shown value; at `+19C22` (an ask at or below his price, his counter taken at
  once, the chance) the halved one, so the deal shows the price and the store, the guild or the tavern takes or pays
  half (quirk `haggle_halved_price_paid_half`; fixed, doubled as shown). The odd unit the half loses is the design's
  rounding. The artifact's contact's price (30 × the artifact + 500) never reaches it.

## Theft and the crime (2026-11-27; roadmap phase 5, `core/src/theft.rs`, `core/src/tavern.rs`; sessions `steal`, `stealok`, `stealaway`, `sneak`, `sneakin` match whole)

- The mages' guild's Steal (+1C56A, 2026-11-28; sessions `guildsteal`, `guildstealm` match whole, `guildcaught` to
  the guild's people woken): with magic items PICK ITEM ("PM", as a warrior's buy), else the potions; the same roll
  against the guild's level; a potion (one of a draw of 15, `+1CA98` with DS:7109 1: the kind's price, DS:2A20, three
  quarters of it its value) or a magic item (a draw among the stock's records, built and named before the room's
  test, the record taken from the stock); failed, the store's failure and crime, the guild closed. Caught, the
  guild's people wake as enemies (`+1A553`, "People").
- The store's sTeal (+21606) and the tavern's Sneak into a Room (+1D5D9, after its question, DS:7379, and
  `yesno.img`'s row) roll `+16D39` against the place's level (DS:13CC, `stock_level`'s): the second and fourth
  attributes' percent over the class's number (DS:2A3E), times the player's level and one, over the level (each × 100);
  a roll of 100 (`+16E97`) at most that succeeds. The village's store (level 4) gives a level-0 class-9 character 5,
  its tavern (level 12) 1; the sessions set the seed to choose the roll (`stealok`, `stealaway`, `sneakin`).
- Stolen (+2164C): a draw of 2 (1 the weapons), a draw among the list's records, the item made at its record's price
  (3/4 of it) named in "You successfully stole a %s." (DS:8B29, a message box in DS:102C's font) and put in the first
  free slot, sorted. The record stays in the stock, a magic one too (quirk `steal_magic_stays_in_stock`: buying takes
  a magic record out; shown by `stealmagic`, a magic shortsword made by an edit, sold into the stock and stolen
  back, the stock's file written as the store closes). No free slot: "Your inventory is full." (DS:19DE), no roll.
- Got in (+1D62A): a draw of the five rooms (DS:13C8), rented for a day (DS:12BE 1, DS:12BD 1, DS:12CA the end), its
  hours (DS:1019) the end's low word (quirk `sneak_room_hours_from_end`), its file written, "You successfully got into
  a room...\rThe %s is yours for the next 24 hours." (DS:73C6).
- Missed (+21617, +1D601): "You are unsuccessful..." (DS:20FA and DS:7361, DS:1026's font), then the roll to get away
  (+03F6E): caught when a roll of 100 is below 100 less BX, which is the message box's 11h in a town's building rather
  than the chance (quirk `theft_escape_by_box_register`: caught 83 times in 100). Caught: `+03EBE` (with no enemy
  active, in a town or a town's building but its places 8 and 0Bh: `+15BF9`, DS:0FF9 and `active_enemies` 0, the 23
  actors gone, the 8 enemies' records let go first; `crime_timer` 0Fh, `crime_call` `+03F0C`), `loaded_flag_80` 1, the
  house's people taken out (`+050B9`); the service closes (the carry).
- `+03EFA` in the command keys (+0494E, before the hotkeys) counts `crime_timer` down and at 0 calls `crime_call`:
  `+03F0C` plays "stpthief.voc" (DS:1A97, `+23CCB`), empties the people again and makes the guards (`+14D00`,
  "People" below; session `stealcall`). `+03F21` sets the other call (`+03F3B`, DS:1A8E's voice "halt.voc", then the
  same: sessions `spelltown`, `spelltownlevel`) when no enemy is in use (DS:0FF9 0). The
  services don't open while `crime_timer` runs (+20DDF, +1C08C, +1D28F); `world_setup` clears it (+22946). A blow at a
  door or a flat (`combat.rs`, `crime_check`) runs the same `+03EBE`, still noted there.
- Pilfering a lock (2026-12-09; P, then a click on a locked door or a closed building; `clicks::Lock::pilfer`,
  `Walker::unlock`): `+256AF` ends pilfering first (quirk `pilfer_cancel_tests_other_flags`). `pilfered_cells` (DS:0F88, 32 words, FFFFh none,
  made none as a level is entered, `+22B9B`) holds the cells a pick failed at: `+28D90` searches it for the faced cell
  (DS:CB92), `+28D9E` puts DS:CB92 into its first free word (none free, nothing). A building (`+040A2`, after
  `+0402F`'s level into DS:13CC): a cell there gets away by 50; else `+16D39` (`skill_chance` against the level, a
  percent roll at most it) opens it (`+040FD`, as Open's), or the cell is put there and the chance is what gets away
  by; then `+03F6E` (caught when a percent roll is below 100 less it): caught, the crime (`+03EBE`), else the click's
  failure (`+29706`: DS:7BFA for 0Fh passes) and no lock's text. A door with a lock and no key (`+28D4E`, the key's
  number into DS:13CC): a cell there, the failure; else `+16D39` against the key: opened, `+29719`'s text (DS:7C05)
  and the lock's cell made FFFFh (no key's message); not, the failure and the cell put there. No escape roll, no
  crime. Sessions (from `exit`'s end, the village house `door` enters): `pilfer` (the pick failed, got away),
  `pilferopen` (the seed set: opened, the house entered with its treasure), `pilfercaught` (the seed set: caught, the
  crime; its run ends in an FLC's frame wait, `+0660A`, which its recording says), `pilferflags` (a caster with no
  other flag, so `+256AF` leaves pilfering on: `pilfer_cancel_tests_other_flags` shown) match whole. The lock's
  opening sound (`+040FD`, 15h) is played before the house's level is entered in the same tick: the port keeps a
  tick's sounds across a level's first pass (`sounds_pass_from`), which starts the "a sound started in the pass" test
  afresh.
- A citizen robbed (2026-12-12; P, then a click on a citizen or a town's flat of items 16 to 31; `theft::citizen_robbed`,
  `+200B7`): `skill_chance` against 4 less `location_kind`; a percent roll at most it succeeds: a word of 4E20h or
  more steals nothing (text 568h), else `range(0, 4)` plus one pieces of gold (text 563h plus the draw; the draw is of
  4, so five pieces, 567h's, never: quirk `citizen_theft_five_gold_never`, shown by `pilfergold`), in a message box over the
  view. Failed, a percent roll under 100 less the chance is the crime (`+03EBE`), else "Not successful" (DS:8480) for
  0Fh passes. Then `+256AF` ends pilfering; a flat's click puts the talk's seed back. Sessions (from `exit`'s end)
  `pilfercitizen` (caught), `pilferflat` (a fire-eater, caught), `pilfernothing` (a player of level 20: nothing),
  `pilfergold` (the seed set: three pieces) match whole.
- A spell cast at a target in a town is seen (`+2A47D`: `location_kind` 0 and the spell's target byte +24h above 0;
  `+03F50`): the chance 100 less ten times the level as a word, raised to 50 at least, the spell seen under it; past
  level 10 the word wraps above 100 and the spell is always seen (quirk `spell_seen_chance_wraps`, shown by
  `spelltownlevel`). Seen, `+03F21` sets the crime's second call (above). Sessions `spelltown`, `spelltownlevel` match
  whole: the guards' call in the command keys reads their pictures over the citizens' men's (page 34h, `+01AF9`)
  after the view drew a citizen with the citizens' (the scene keeps the names the view had: `shown_people`).
- A townsperson hit (2026-12-22; session `hitcitizen`, a scenario from `exit`'s end: a citizen put 48 units ahead,
  a swing): the swing's fourth frame (`+039D8`) takes each of the 23 actors in use, not dead (C5h) nor gone, within
  190 of the view's place and 30h of its heading, in their order: an enemy (from record 15) is attacked (`+03B6D`), a
  citizen hit (`+03AED` with AX 0): its state the level's gone state's flat, its flags' 20h off, its +0Dh FFh, a
  hit's blood (18h); 1 to 4 gold (`+06EEA` below 4, plus 1), "On this body you find %d gold pieces." (DS:6728)
  formatted at DS:6702; seen (`+03F50`, the chance as a spell's, quirk `spell_seen_chance_wraps`) the crime's second
  call (`+03F21`: "Halt!" and the guards 15 passes on); sound 9 at its cell; the text in the status line for 1Eh
  passes. One blow, whatever the weapon. Matching whole, the guards' arrival included.

## People (2026-11-28; `core/src/people.rs`, `core/src/creatures.rs`; sessions `stealcall`, `stealseen` match whole)

- A person's record (`+14F05`): a 16-byte seed in a buffer of its own (`+151F9`, on the game's generator): the level
  (given, else a roll of 100 against DS:419A's three shares, and then the class drawn too, the class given or not:
  quirk `person_level_zero_class_rolled`), the class (given, else against 3276:6157's 18, DS:2A50's class), the seed
  (the generator's), the gender (a roll of 100 below 25), the race (a draw of 8), +8 a second attribute's roll (dice
  of 20 made 0-255 and the race's base), +0Bh a word's low byte not FFh. Then `+14E5D` on the seed's own generator
  (the game's put back after): the record zeroed, the seed's 8 bytes; the portrait's draws (`+14F3F`, a draw of 20h:
  with DS the creatures' segment, so it reads and writes the level's map, quirk `person_portrait_roll_in_map`;
  `+15169`, a draw of 10 not among the party's portraits); the name (`+1214B`, the seed again: its first bytes are
  the record's +9 and +0Ah, which the mapping calls `damage_low` and `damage_high`); the attributes (`+1504C`: dice of
  20 and 1 made 0-255 and the race's bases; the base attributes a copy), the second the seed's +8; `+150DF` (the
  creature levels, the spell points, `record_derive`, a health die, the stamina); the hit points a die for each level
  and one, and 25; the experience the level squared times DS:419D's factor by the class's band, a word.
  The draw's pool branch (DS:91F0 of the creatures' segment, the map's word, not 0) reads a word through the map's
  far pointer (`+06EB6`): 0101:0101 in a dungeon (DOS's memory at 1111h), E000:E000 in a town (EMS's page frame), so
  hook `pool_word` gives the word the original's run read; without it (a port on its own) +8 is left 0, noted.
  `record_derive` writes, besides what the sheet shows, +3Dh (the most spell points again), +3Fh (the intelligence
  less 80h), +45h (the willpower less 80h shifted right as a word), +4Dh ((10Ch less the speed) / 19h), +51h (twice
  the endurance), +64h (+43h's low byte), and +5Fh and +6Ah (two attributes added in a byte, over 200h and 400h: 0
  always); a monster's too (`+150DF` from `+1A62E`). A save holds them: the creature type has them since 2026-12-11
  (`derive_rest`). +64h is element 4's chance (`element_chance`, Volendrung's paralysis), which `+26C29` sets after
  `record_derive` from its third table (`player_levels`, `creature_levels_after`); the attributes' screen
  (`+12D48`) sets it after `record_derive` to the percent of +43h (`+17447`), and +5Fh and +6Ah to the two
  attributes added in a byte over C8h and 190h (0 always). The census of 2026-12-11 found these three writers when
  the field was mapped: 34 sessions differed at +64h and +5Fh until each writer set the field.
- The portrait's byte (+8, race × 20h and the draw): DS:91EE in the creatures' segment is the level's map, and in a
  town or a building the map's words there are its fill outside the level, the page frame's segment (E000h), so
  `random_word` takes the pool: the word at E000:E000 (2 more at each draw), the EMS context mapped then. At the
  guards' making that is the weapon's (DS:C8F4, which `weapon_draw` maps each pass), whose page there held zeros in
  every run looked at (saveguards, stealseen, stealcall, pilfercaught), but the contexts are filled by size (`+07428`)
  and the port has no EMS memory there: noted ("a person's portrait ... from a pool through the map"), and the port
  leaves the byte 0. Nothing reads a person's +8 in play (`rrc watch saveguards ACD.EXE+6A368 --reads`): a save of
  such a person differs in that byte alone (saveguards: SAVEENGN at 3671, A0h in the original).
- The creatures' segment is 6B4Eh in every run, and the level's map is 73DFh (a building, a dungeon, the wilderness)
  or 6D5Eh (a town's streets): DS:91EE in the creatures' segment is map[1135] in a building.
- The guards (`+14D00`): `player_state` & EFFFh, the citizens gone (`+23B7A`), no blend, scale or height (DS:0F74,
  0DBE, 0FF3: `kind_colours` and `kind_scale`, which a save holds, as `+1A553` for the people a flat makes and
  `+1A62E` for monsters set them), the ambient sound none; the kind (a roll of 100 against DS:41AD's shares), the level (DS:41AA by the location's type and the kind,
  and a draw of 3), one to three (a draw of 3 and 1); each from the first record: a person of class 10h, its race the
  province, its attributes 3276:3AE3's by the type and the kind, flags C00h, its arms worn (`+14E0D`: four pieces of
  3276:6169's at the kind's material, each `+201C9` drawing its roll of 3 anyway; a weapon of kind 5; 3276:616D's
  piece by the kind of the first material). Then `+26C83` on the first record: its texts (the presentation's), the
  shield flag (`+26D73` through a SI `+18DE4` left on the shield: written into the next record, quirk
  `people_shield_flag_past_record`), flags 400h by its weapon type (`+26DA1`); `+25CA0` with AL 1 (the enemies'
  actors not monsters'); `+25D0A` places them (and `+050B9` empties the house again).
- A person's animation (`+022A6`): dead, gone; not attacking, a frame on while it walks and sees the player, else 0;
  attacking, to frame 9, then its blow and frame 8. Its blow (`+2AB39`): the multiplier (`+2B262`, as the player's,
  with DS the creatures' segment: no message), its worn weapon's range, with a weapon its race's bonus (`+1532D`, whose
  flag lands in record 4's 25th item's price: quirk `person_race_flag_in_record`), its damage bonus, times the
  multiplier; its weapon worn by the blow (`+2AB8C` on its own item, no breaking). A person of class 0Eh's more
  (`+2AF35`) reads DS:1402, the word it points at + 40Dh and DS:8298 in the creatures' segment: not ported. Its
  critical (`+2B276`) is the player's (`multiplier_of`). Without a weapon worn (`+18E50`: none), `+2AF66` with DS the
  creatures' segment looks for worn gauntlets as for the player: `+18D89` counts the items present from record 0's
  byte 0Dh (13h apart, 40h), and the search reads from DS:212h, record 0's 22nd item's +2 on (a kind byte that is an
  item's count's high byte, the flags its +10h): the guards' own gauntlets (item 1) are never found, and the blow
  takes DS:8272's fists, pair 1 (quirk `person_gauntlets_misread`; fixed, the person's own worn gauntlets' pair; session
  `personfists`: the guard's weapon taken off by an edit). `+2AF13` without a weapon takes a player's hit point on a
  percent of 20 and up only with `player_flags` 20h, which the player's own bash alone sets and clears: never for a
  person (changes nothing). A class of 3276:3CA4's 3 wearing no armour (`+19097`) is the loot's (`+25164`: a person's
  armour toss goes to the next try, none after the 20th; written, `wake::magic_item`), which only monsters reach
  (`+24FA6` from `+1A52F`): no session can show it. Plate's material 3 (`+26F12`) no person made reaches.
- A saved game loaded with people in the records (`+19FBE` from saveengn_read, then `+1A452`): with
  `enemies_in_use` 0, `+25E10` takes the first enemy actor not gone's record (none: record 0); a record without flags
  1000h is described (`+26C83` with DS the creatures' segment: names, flags) and its flags & C00h put on all eight
  (`+1A4AF`); then `+25CA0` with AL 1 (`Arena::creature_class`, session `saveguards`: a save in the street with a guard
  called, loaded). `status_text_segment` (DS:061C) is the data segment as it runs (3CB8h), which every status text's
  writer puts there and a save holds (`status.segment`).
- The people's pictures (`+26C83`'s names in DS:1044, read by `+01AF9` into the pages from 34h with DS:0FFF 8000h:
  each side's files in a half page of their own, at DS:6270's offsets, the walk first): the armour's class
  (`+26D19`: `+26ED6` counts the items present of category 0 by material, all but the shields, and the cuirasses, each
  a word; the first material with three pieces and a cuirass, else 3; 4 for a class with 20h, 5 for 4Ch, 6 for 0Fh
  always; the cuirasses' test reads a word at DS:12AB + the material, the next material's count its high byte and
  leather's DS:12AD, 12AE, which `+26ED6` never clears: quirk `person_cuirass_word_overlaps`; DS:12AC's word is
  `encounter_taunted` too, which `+1A314` clears at each encounter's start, so leather's count holds those since); the walk `0@XXXwlk.cfa` (DS:699A's
  letters by the class: plt chn ltr una mag mnk bar), the attack (`+26DFD`: a monk's kick, a mage's sword or staff by
  the weapon type 1 or 0, else `att`, `bow` for the type 6), the weapon (DS:6A11's by `+26DA1`'s index: DS:6997's three
  types, 3 more for plate, 6 for a barbarian; the type itself, ≥ 7 without one) and the shield (DS:6A7A's: plate's
  `pshld`, else `shield`, only with the class below 4); the first `0` made `1` for a woman of a class but plate's. The
  guards (four pieces of their material, its cuirass among them) are plt, chn or ltr. The port keeps the names in the
  level (`people_pictures`, the presentation's, unmapped: cleared where the citizens' or a monster's pictures are read).
- A game loaded in a town or the peopled wilderness by day with an enemy awake (quirk `load_citizens_over_guards`,
  2026-12-26): `enemies_in_use` is 0 until the next pass counts, so `+04A7A` makes the citizens again and `+017F9` reads
  their files (page 34h, 39h) over the enemies'. The port's `citizens_over` says so to the view. A guard walks as a
  citizen, a monster by the men's sides 1, 3, 5 and the women's 2, 4; the attack to come sends the original astray (a
  picture's head read from what is left behind the citizen's file; a frame past its six).
- In the renderer's lists (`+01B7F`): a person below frame 6 as any actor (its picture 34h + side: the walk); from 6
  (its attack) copies instead in DS:627C's list (`+01CB0`), listed after all the actors unless peaceful: the attack's
  picture (the next file in the side's half page), then with flags 400h the weapon's (the one after), each with its
  state a flat's number past the level's (DS:651C from DS:D432, `flat_base` and the INF's flats), its look FFh, flags
  | 4 (no frame step), its frame less 6; the weapon's z the two files' +8 and +2 apart plus 0Eh, its +14h their +6
  apart plus 4 (negated mirrored). The shield layer's test (flags 800h, +01C38) is let go (`jmp` to the end).
- The people a level's flats or an encounter make (`+1A553`, 2026-11-28; session `guildcaught`: the guild's people
  woken by a theft caught): the first in a free record, a person of DS:2A50's class by the kind at the record's level
  (the player's for a flat), its attributes raised by scale_up(level + 11) to 255 at most (`+1A5E5`) and derived, a
  man with `player_flags` 40h, a class 23h's spell points half their most (`+1A61F`); its gold (`+24FED`: a roll of 1
  to 100 against DS:4F0D's share by the class's 80h, neither, 20h; 1 to 50) and arms worn (`+252B3`: but for a class
  of 3276:3CA4's 3, armour of a material, `+1955D`, DS:4F10's four pieces and DS:4F14's by the level from 5, 10, 15;
  a weapon from the class's list, 3276:3C25, magic on a roll of 100 to 2, a kind 0 drawn again; a piece of the class's
  list, 3276:3C71, unless the weapon takes both hands); the others copies, each its own gold. Then named and its
  pictures (`+26C83`), the first's 400h and 800h on all eight (`+1A4AF`). `+1955D` reads a level through SI left on
  DS:5D78's list for its four classes (quirk `person_material_level_from_list`): the creatures' segment's byte at
  5D7Eh + the class's place, which in a town or a made dungeon is the level's map's (the map at 6D5Eh: its byte
  3C7Eh on, the cells (63, 60) and (64, 60)), as `person_portrait_roll_in_map`'s DS:91EE; below a MIF level's map
  (73DFh) other memory (noted). `artifactlabdown` (tick 46) reads the map's 01h there.
- A person of a casting class (+5 & 20h, `+01EFD`) seen from the player's cell casts from afar: a spell of DS:6259's
  sixteen it can pay for (`+01FA2`: spell points at least 200 over the level and one; the cost over that), one pass in
  22.
- Not ported: a cuirasses' test that depends on DS:12AD's count from before (the port doesn't keep it). The crime's
  second call (`+03F3B`, "Halt!") is ported since (the spells' sessions, `hitcitizen`).

## The mages' guild (2026-11-21; roadmap phase 5, `core/src/guild.rs`)

- A guild's keeper (the INF's keeper flat) clicked runs `guild_menu` (+1C07E, through DS:869F's table, kind 7). Its
  set-up (`+1C679`): the holiday (DS:13C9), the main quest's piece and the jobs as at a temple, the stock: its file
  (`+1C779`: named by `moved_position`'s x plus its z, quirk `guild_stock_file_x_plus_z`; "gl" for its first two
  digits, ".NN" the game's) read back if made less than a day before (the minute, the count, 11-byte records),
  else drawn from the seed DS:0A4C's dword + 1000 (the game's seed kept): the level (`+163E7`), the margins
  (`+16438`), DS:13C8 FFh, and from level 3 up to the level magic items (`+1C7FC`: a kind of three, the treasure's
  makers `making::magic_record`, refused by a key that sums their codes, quirk `guild_stock_keys_summed`, at most
  200 refusals; then sorted by price, `+1D1D3`). Written back as it closes (`+1C16D`).
- MENU OPTIONS (DS:6EAE) by the class's 20h: a caster's "BDSLE" (DS:713B: Buy +1C3CC, Detect Magic +1C479,
  Spellmaker +1C14D, Steal +1C56A), the others' "BDSE" (DS:7143).
- Buy: PICK ITEM (DS:6FCD) by the stock and the class ("PMS", "PM", "PS"; none for a warrior where there are no
  magic items: the potions at once); its index runs DS:7149's handlers, so a caster's Spells in "PS" runs the magic
  items' (quirk `guild_spells_open_magic_items`). Their empty list's draw (`+31FE8`: its rows' count 0 runs the loop
  at `+3206A` 65536 times, the texts on through memory, quirk `list_rows_none`) sent the original astray in
  `guildsoldout` (the village guild's five bought out by a mage with 60000 gold, then B, S): it executed the spells'
  table at `+33787`, and no tick follows the S's, so the first switch is shown by the port's test, the second not;
  the second's kept path is noted not ported. The potions (`+1C939`: 15 by DS:2A20's prices, the list kind 0Bh),
  how many (`+1CA38`: two digits), the haggle (`+1CE5A`: the holiday's factor again into EAX, which `+1CE9E` loads
  over from DS:1391, an error that changes nothing: `potionday`, day 242, shows "a mere 12", halved once; margins
  44h, quirk `guild_potion_margins_fixed`), the potions given (`+1CA98`:
  added to a carried stack, else a slot, priced 0). A magic item (`+1CC67`: the list kind 7, the haggle by the
  guild's margins, `+1CD76` builds it, the record leaves the stock). Its list (`+1C894`) is in DS:102C's font (made
  current at `+1CC7A`) over `popup7.img`, each row DS:705C's ("\t031%s\n\t235%lu gp") from the record's name and its
  price (+5, on the holiday its factor): the name by hand by the record's first byte (DS:7056's handlers, then
  `item_name_magic` with DL 2, DS:786A's): 0 Mark, Crystal, Bracers or Ring (DS:1DD1, its second byte) of a spell
  from the list its third byte picks (DS:1E03, DS:1F0A, DS:1F9F; its fourth, none with FFh); 1 Bracelet, Belt, Torc
  or Amulet (DS:2028) of an attribute (DS:2052, its fourth); 2 a material (DS:263F's, its fifth + 3) and one of
  DS:2028's (from 4 on, `+1D129` runs an `int3` and takes 3, in the copy only: a guard, not a bug; no session reaches it). The haggle's keeper
  is the potions' (`+1214B` on DS:0A56's seed + 0Ch), the item that name (`using::magic_item_name`).
- Detect Magic (`+1C479`): the inventory's list; an item with flags 2 for a tenth of its value (1 at most 10) asked
  in the bar's row, identified, a potion merged into an identified stack (quirk `guild_identify_potion_adds_one`).
- Sessions (from `exit`'s village, Neugrad Watch: its guild's door (13, 51), its keeper (11, 11)): `guildin`,
  `guild`, `potion`, `magic` (5000 gold by an edit), `identify` (the item made unknown by an edit) match.
- The spells (`guild_spells` +1CB2A, 2026-11-28; sessions `guildspell`, `guildspellhol`, `guildspellfull` match
  whole, the quirks `guild_spell_holiday_price_base`, `guild_spell_bought_again` and `guild_spells_past_book` each
  shown): the bar back, then (from +1CB2D, where Choose Another comes back)
  the bar kept with the gold, the list (`guild_spell_list` +1C1BE): of the general spells 0 to 2Eh (the number's low
  byte compared), those with a name whose cost doubled is at most the level (DS:13CC, `scratch_level`: 21 places write
  it, the services' set-ups, the item makers, loot, locks, a key, a citizen robbed; a stock read back within a day
  leaves it and the margins as their last writers left them, quirk `guild_stock_terms_left`, shown by `guildagain`) x 250, the player's own too (quirk `guild_spell_bought_again`); ordered by that price (`guild_spell_sort`
  +1C347, an exchange sort, not stable); each row DS:706E's with the price (on the holiday `+163AB` with 2) and the
  name, in `+17074`'s kind 0Bh as the potions'. None: no list and the menu. A row: the bar back, DS:7108 the spell;
  on the holiday its record's cost made the holiday's while the page shows (DS:717D the own, put back as it closes);
  the screen written to MENU.$$$ (`+177A3`, the running files' folder; mapped as the presentation's), the page
  (`spell_page` +181E3: the record copied to DS:57E6, a block of 528h bytes at DS:A890 that the guild never frees,
  quirk `guild_spell_page_leaks`, shown by a port test: the heap is set up once at the start, +0004F, and had 1992h
  paragraphs free at the village's guild; the Spellmaker frees its own, +17A31, and the automap allocates DS:A890 as
  its own, +02D93, frees it at its end). Its drawing (`spell_page_draw` +18217): `buyspell.img` (DS:101D FFh while
  it draws; `spellmkr.img` the Spellmaker's, `charspel.img` with DS:1001 FFh the sheet's spellbook's), the element
  made 5 or 4 by the effects (`+184DD`, in the copy only), each effect at x 12h from y 52h: its name (`+1865F`:
  DS:52C1's, its kind's from DS:5426's list, an attribute's for two of them) and its text (`spell_effect_text`
  +186C7: the n-th of `spellmkr.txt`, its `%` codes the record's words, DS:5873's 5, names by the flags, `%%`
  a per cent, which the port's sprintf now writes as one), then the name, the element, the gold, the player's name,
  the level and 1, the price, the cost over the level and 1, the target. Its loop (+1CB9F, sync point
  `spell_page_wait`): a button down at y B8h on, x 5 to 69h the list again, 78h to BEh Buy, 11Dh to 136h Exit, the
  screen read back from MENU.$$$ first (with PAL.COL's palette). Buy (`guild_spell_buy` +1C224): the price the
  copy's cost doubled, but on the holiday the own cost (quirk `guild_spell_holiday_price_base`: `guildspellhol`, day
  242, the spells' factor 4, takes 50 for Levitate's 100), the potions' haggle (`+1CE5A`, the margins 44h), the
  gold taken and the spell put at the book's end without a bound (quirk `guild_spells_past_book`: from the 161st on
  the record's +407h, a body's gold, which `guildspellfull` shows; past +409h noted as not ported).
- The Spellmaker (`guild_spellmaker` +1C14D, 2026-11-28; sessions `spellmaker`, `spellmkname` match whole): the
  level written away (`+0A611`: its screen file is the one the service's `+16DD6` wrote, so the guild's close reads
  back the Spellmaker's; the palette into DS:A39E, the service's DS:9A6E), `pointer_drawn` & FFFEh, the screen
  (`spellmaker` +179A4): the spell cleared (`+183BA`: its effects FFh, the effects offered DS:528F all but 7, 8 and
  14), a page block (DS:A890, freed at the exit), `spparts.rci`, the page with `spellmkr.img` and its cost
  (`spellmaker_cost` +183E9: the effects' costs, by the class's table for 24h, E5h and 22h, else summed, times the
  target's steps past each effect's least and 2, halved in a word: quirk `spellmaker_cost_word`, jwlar's overflow;
  the price the cost doubled, a word too); DS:5711's seven buttons by `wait_for_click` (sync point `click`): the name
  (`spellmaker_name` +17F3D: the text editor on the record's name, its cursor by the click's place, `+0A1B9`, which
  measures in the first character's width each time and past the text: quirk `editor_cursor_first_width`, shown by a
  port test, since an insert then moves 64 KB less the difference back over the data segment, noted as not ported),
  the effects (`spellmaker_effects` +17F7D: with none, the category at once, `+17E9E`; else Edit Effects, "AMD"),
  the target (+1835C), the element (+18385), New (+183AC), Buy (+18517), Exit (FFFFh: the block freed, `+16EF6`,
  then `+0A6B5`). The guild's closing pass draws no compass: the guild ran from the view's pick, past +04957 (the
  presentation drew one after any screen closed, which `guildspell` hid by the screen kept with the compass on it).
- The Spellmaker's effects (2026-11-28; sessions `spellmkdmg`, `spellmkbuy`, `spellmkedit` match whole): with none,
  the effect's list at once (`effect_chosen` +17E9E: the effects offered, `+18B39`: DS:528F less each effect's row
  of 3276:6430, by name in `+17074`'s kind 3, `popup.img` over DS:5006's list, D5h; a held key moves it every poll,
  so sessions click rows: twice ends it); then its kinds (DS:5426's, DS:56F5 of them) and for Heal's third and
  Transfer the attributes (DS:55CD's 8 or DS:5561's 3; a cancel there is unchecked: `+17074`'s end makes FFFFh the
  last row, its low byte only (+172C9), so the last attribute is taken, Luck, and its panel opens: quirk
  `spellmaker_attribute_cancel`, shown by `spellmkcancel`; one click on a row chooses it). With effects, Edit Effects (DS:59A1, "AMD", in
  `spparts.rci`'s tiles and the colour the Spellmaker last set: Add's colour codes 0 when full, so the text is drawn
  in colour 0 and measured to the first code's 0, as none (`+066F6` stops at a 0), from its box's middle; Modify and Delete
  by their list or the only one; Delete sets the target back only with one effect: quirk
  `spellmaker_delete_keeps_target`, shown by `spellmkedit`). The panel's set-up (+180DE): the factors (DS:58AF from
  DS:58B7 and DS:54D5's), the least target (DS:54A3's; Destroy's by a table at an index read from the effects' first
  figures: quirk `spellmaker_least_target_index`, shown by `spellmkleast`), the title, `form%d.img` (or `form%da.img`) and the cost's kind
  (DS:57C4's 17 functions, DS:57A2's descriptors in segment 3276: 12h bytes a figure). The panel (`effect_panel`
  +17A45): centred, the buffer kept whole, its figures kept in range, each number right-aligned (`+09370`) over its
  place put back from the panel kept (`+17E53`), the cost doubled (by the class's table); `wait_for_click` with 8
  retraces a round, so a held button steps on each round; the arrows' upper 6 rows up, the rest down, within the
  range, a linked figure kept at or past (or at or before) it. Switches (a negative least: Light's bit 80h,
  Designate as Non-Target's 100h; `spellmklight`, its list scrolled by its bar, a place-made top that holding
  doesn't move): a pair, the one with a negative link setting the bit and the other clearing it, the one shown by
  the bit drawn over both places put back, a 3 by 3 mark (DS:585D) or its rectangle's FFh made D5h. The costs (words
  throughout; the sixth figure over 5 by `DIV CL` leaves the remainder in AH, which changes nothing: the panels that
  reach it step that figure by 5 from a multiple of 5) read the flags at the slot's offset and the switches write
  them there (quirk `spellmaker_flags_by_slot`: for Light in a later slot, an effect's byte; shown by `spellmkdesig`:
  Designate as Non-Target after Cure reads its bit 100h as its own number's low bit, set, and its clear switch makes
  the second effect Damage Health). The target (`+1835C`: from
  the least, none where the last effect has no least: `+18454` counts an earlier effect's none, FFFFh, in the most,
  so Cure before Transfer raises the target to FFh, quirk `spellmaker_least_target_none`), the element (`+18385`: where an effect is marked, DS:566F's
  five), New (`+183AC`: "Are you sure ?"). Buy (`spellmaker_buy` +18517): the name, an effect and the gold checked in
  message boxes (`spparts.rci`'s tiles, D6h, centred on the screen: the guild's `+16DD6` set the clip), the record
  into the first own record without a name, its number with 80h into the book (quirk `spellmaker_spells_past_book`),
  the gold less the price, SPELLS.<slot> written (`spells_written` +2A3BB), the spell cleared.

## The main quest (2026-11-21; roadmap phase 10, `core/src/quest.rs`, `core/src/rest.rs`, `core/src/talk.rs`)

- Its state is DS:0F76 to 0F7F (`main_quest`, mapped): 0F76 the vision due, 0F77 the staff's pieces found, 0F78 the
  piece's place no longer asked for, 0F79 the favour taken, 0F7A the vision shown, 0F7B the favour asked, 0F7C the
  favour failed, 0F7D its item brought, 0F7F cleared as it is. Per piece (DS:0F77): a province (DS:80EC), a city
  (DS:80F4: Rihad, Winterhold, Eldenroot, Corinth, Lillandril, Camlorn, Stormhold, Ebonheart), the building of its
  step there (DS:8223: 0 the palace, 7 the mages' guild, 5 a temple named by DS:822B), its dungeon (DS:1C7E: Fang
  Lair, Labyrinthian...). Each province's record has the piece's dungeon first among its dungeons (location 32)
  and the favour's second (33); `+27B7A` with 2 or 3 sets one's flags 2 (shown on the map) in the saved game's
  CITYDATA.
- The vision (`rest.rs`): at a rest's end from level 1, CHAOSVSN.FLC then VISION.FLC (session `vision`). Its first
  part only at level byte 1 (`+1ED0A`), quirk `first_vision_part_level_one` (uesp-bugs: First Part Second Vision
  Omitted; fixed: at the first vision, no pieces found). The screen after it: `+0A6B5` reads back the screen the
  last cinematic's `+1ED9D` kept as it began (`+0A69E`) and copies it whole: black after the first part (its end's
  `+16EF2` cleared the buffer), else the pass's view with the rest's text; then the interface drawn again, the
  compass and the weapon. The port draws a world pass's cinematic records after its view (`shown_in_pass`).
- The place asked (`+1EED3`): from a citizen's Where is... (its tenth row while the vision is seen and the place
  not known, session `questwhere`), or a building's keeper clicked (`+1F692`: a guild's or a temple's when the
  step is there) and again by that guild's or temple's set-up (`+1F2A1`), quirk `quest_step_run_twice_at_keeper`.
  Another province: 519h (nothing inside); its province, another city: a draw on the level (`+1F1F7`) 519h or 51Ah;
  its city outdoors the same with 51Bh + the pieces; in the step's building, the step (`+1EFBF`).
- The step: first, the favour asked (523h + 6 × the pieces, `+1BCB4` with AX 2: lines of 60, `%pcn` the name),
  its pages of ten lines (`+1F21E`) in message boxes, the last the title of a Y or N box (DS:102E's font,
  `teenyfnt.dat`); Y: the logbook's entry (217h + the pieces, `+27E3A`: `&`, the date, a line feed, the text, ` *`
  appended to LOG.NN), 0F79 and 0F78 1, +1 told, the favour's dungeon marked; N: +2 told, asked again later with +3.
  Taken and not failed, nothing (a keeper) or "I have nothing further..." (DS:80C9); failed, +5; the item brought,
  the piece's dungeon marked, +4 told, the logbook's 20Dh + the pieces.
- The fourth piece's step (2026-12-03): Corinth's mages' guild (DS:80F4's fourth, DS:8223's 7). Session
  `questcorinth` (from `questvision4`'s end: the way out of Elden Grove, Elsweyr's region (165, 135) and Corinth
  (144, 113) on the maps, Travel; by edits under the guild's sign (73, 34) facing its door (73, 33), a click; by edits
  two cells from its keeper (11, 11), a click: the favour asked (535h), Y) matches whole. Corinth's INF (tcs.inf) has
  no `*CEILING`, so the noon light stays Elden Grove's (quirk `noon_light_kept_past_its_level`, shown by it).
  Session `questagamanus` (from `questcorinth`'s tick 91: by edits inside the guild's door facing it, a click out;
  Shift M after the level's load (the exit's pass lasts about 6 s), Elsweyr's region, the Temple of Agamanus
  (143, 123), its days' box, Travel, the dungeon's screen clicked) matches whole, lockstep too: the temple's first
  level, two of its people in view.
- The fifth piece's step (2026-12-04): Lillandril's mages' guild (DS:80F4's fifth, DS:8223's 7; Summerset Isle, the
  world map's region 4, Lillandril at (62, 54) on its map). The guild's door (32, 68) is wall 1111h with its sign
  (A252h) on the street side at (32, 67) (`guild_door` 4420h); inside, Winterhold's layout, the keeper (flat 802Ch) at
  (12, 8). Session `questlillandril` (from `questvision5`'s end: Up into the way out, Summerset Isle, Lillandril,
  Travel, the arrival's box; by edits under the sign facing the door, a click; by edits at (12, 9) facing the keeper,
  a click: the favour asked, Y, E) matches whole, lockstep too.
- The fifth favour's dungeon, the Temple of the Mad God (2026-12-04; Summerset Isle's (80, 82) on its map): its first
  level 41229981.mif (mgtempl1.inf), its way down (texture 12h) at (42, 74); the second level mgtempl2.inf: from
  (20, 7) a door (20, 6), the riddle's cell (20, 5; TRIG text 9, `^255 0`, answered "torch"), the room's door (20, 4,
  lock 255) and the diamond's room past it, the diamond near (16, 3). Sessions `questmadgod` (from
  `questlillandril`'s end: out of the guild, the world map, the temple, Travel, its screen clicked), `questmadgoddown`
  (by edits before the way down, Up held 2.5 s) and `questmadgodriddle` (by edits at (20, 7): the door, the riddle
  answered, the room's door opened, into the room) match whole, lockstep too. On the way: a door opening is drawn
  with its texture slid by the door's kind (`+0BAF3`, `view::opened_texture`); after a transplant a riddle
  parsed in another level makes no zeros in this level's texts (`texts::level_zeros`: the texts are read again at
  each level's load); and a creature's missile flies on through the player standing in an open door's cell (quirk
  `creature_missile_cell_lost`: `+0F4EB` pops AX and BX swapped there, and `missile_blocked` compares BX with
  `player_cell`), as the original's two missiles do behind the player in `questmadgodriddle`. The diamond
  (`*ITEM 13` DIAMOND.IMG, flat 109 = 6Dh) at (16, 3) is drawn under the hand from (17, 3) (149..169 x 109..122) and
  picked there (`questmadgoddiamond`: the favour's item found, its box). Back: the second level's way up (42, 74)
  (`questmadgodup`; the new level's minute gives a level, `questmadgodlevel` spends its 6 points), the first level's
  way out (6, 20) from (6, 21), the world map to Lillandril (`questmadgodout`), and the diamond given to Corim at its
  guild (`questdiamondgive`: the Crystal Tower, the fifth piece's dungeon, marked on Summerset Isle's map). On the
  way: the mouse zones on the bar put the driver's position at the mouse (`+286AF`'s `+077F0`, INT 33h 04h), which
  matters where `key_movement` put back a mouse the journey moved (its pop after `move_forward`); the zones' pointer
  then drawn on the blank screen the arrival fades (`Drawn::BarPointer`); the liquid's pages given at a transplant
  are let go when the pass's own pages differ, a screen having let them go (`liquid_file` FFFFh) and the next view
  read the same file again. The arrival at Lillandril faces its gate: the box answered by a click, the press walks
  the player on through it into the wilderness, so `questdiamondgive` answers it by Space.
- The fifth piece's dungeon, the Crystal Tower (2026-12-04; Summerset Isle's location 32, (139, 22) on its map):
  42488253.mif, four levels of 50 × 50 whose MHDR's starting level (+18) is 3, the bottom: LEVL 3 crystal1.inf (the
  start (45, 46) facing the way out, a LEVELDOWN past the last level, at (45, 47); its way up, texture 0Eh, at (37, 7)),
  LEVL 2 crystal2.inf (way up 0Eh at (6, 2)), LEVL 1 crystal3.inf (way up 1Ch at (5, 48)), LEVL 0 crystal4.inf, the
  top, with the piece (`*ITEM 13` chaos2.dfa, flat 43h, `Y:-60`) at (36, 37) in a hall of pillars. Sessions
  `questcrystal` (from `questdiamondgive`'s end: out of the guild, the world map, the tower, Travel, its screen
  clicked), `questcrystalup` (by edits before each way up: (37, 6) facing +y, at tick 20 (5, 2) facing +x, at tick
  40 (5, 47) facing +y; Up held each time) and `questcrystalpiece` (by edits at (36, 38) facing -y, the piece
  clicked where it is drawn, (158, 52), its box answered by Space in the same pass) match whole, lockstep too. On the
  way: the INF is the INFO of the level `read_level_chunks` read (DS:E2BE), not the MIF's first level's
  (`texts::info_name` takes the level); the tower's entry writes the automap's entry again (`+047BC`: a main quest
  place of id 0 in province 4, `+0368E`), since `enter_level`'s `+03503` keyed it at level 0 before `load_level`
  took the starting level; and an enemy let go (`+0269E`, at a level's change, a rest, a theft's people gone, out of
  range) frees the status records on it (`status_release`, a creature's spell on itself), the interface then drawn
  again (`status_free`'s `interface_state` 80h at +2F115): the tower's first level had such a creature.
  `questcrystalout` (from `questcrystalpiece`'s end: by edits before each way down, facing it, Up held: LEVL 0's
  (0Dh) at (5, 48) from (5, 47); at tick 20 LEVL 1's (1Bh) at (6, 2) from (5, 2) facing +x; at tick 38 LEVL 2's
  (0Dh) at (37, 7) from (37, 6); at tick 58 the way out (45, 47) from (45, 46): the world map) and `questvision6`
  (from its tick 60: Up, the world map; one Esc closes it, back on the first level, where a second Esc opens the
  game's menu; R, C, 1 Enter: the vision after the fifth piece, "three pieces left", its screens let go, its box
  answered) match whole, lockstep too. DS:0F77 counts the pieces held: 5 after the tower (DS:80EC's fifth province
  is 4); the sixth step's city is DS:80F4's sixth, Camlorn (High Rock, province 0, (43, 103) on its map).
- The sixth piece's step, at Camlorn (High Rock, province 0, (43, 103)): DS:8223's sixth is 5, a temple, the one
  DS:822B names, the Brotherhood of Seth (the town's first temple: order 1 of SEG+3E81's, name 7; its sign (97, 52),
  its door (97, 53)), not a mages' guild. By night its door is locked, as a guild's: `questcamlorn` sets 08:00 by
  edits (`game_minutes` the day's × 1440 + 480, `time_of_day` 341, `day_cycle` the day & 1Fh). At the arrival, by
  night with a piece held, an encounter's Jagar Tharn's taunt plays (`Arena::taunt`): the command keys' pass draws
  the zones' pointer on the bar on the screen alone (`+077F0`), and the taunt's end reads the kept buffer back and
  copies it to the screen (`+0A7A0`, `+0946A`), so the pointer is gone until the next pass draws it; the port's pass
  copies its buffer after the compass when its records hold the taunt's `ScreenBack` and `Copied`. The keeper
  (11, 3), clicked, gives the step: the Mines of Khuras (High Rock's location 33, (71, 132)), asked and taken (Y).
  `questcamlorn` (from `questvision6`'s end: up and out by the world map to Camlorn, the taunt, the temple, the
  step) matches whole, lockstep too.
- The sixth step's dungeon, the Mines of Khuras (High Rock's location 33, (71, 132); 40181409.mif, two levels of
  100 × 100): the first level khu1.inf, its start (49, 3), its way out (0Fh) at (49, 2), its way down (0Eh) at
  (51, 58), reached from (52, 58); the second khu2.inf, its way up (0Ch) at (51, 58). On the second, in a room behind
  the doors (22, 81) and (22, 88), Brother Barnabus's body (flat 26h at (22, 85); TRIG text 3 at (22, 84)) and his
  map (`*ITEM 13`, map.img, flat 25h at (21, 86)): taken, "the Map fragment", for the Brotherhood of Seth; a
  journal (books1.img, flat 27h) at (16, 42) by a lock-10 door (16, 40), TRIG text 4. A cell's text is the camera's
  cell's (DS:CCA4, from `moved_position`), which a walk can leave a cell behind the player's. A click in the view's
  lower zones (y over 115, `move_zones`) moves rather than picks, and a shown text takes the first click: the map
  is clicked from (21, 87)'s far corner, drawn above them. `questkhuras` (from `questcamlorn`'s end: out of the
  temple, the world map, the mines, Travel, its screen clicked), `questkhurasdown` and `questkhurasmap` match whole,
  lockstep too; `questkhurasout` (the way up from (52, 58), the way out from (49, 3), the world map to Camlorn, an
  arrival at 06:12, no taunt by day) and `questmapgive` (the temple by day, the keeper given the map, Brother Haffas:
  the Crypt of Hearts, High Rock's location 32, (198, 62); one page, then the temple's menu) too.
- The sixth piece's dungeon, the Crypt of Hearts (High Rock's location 32, (198, 62); 41649375.mif, four levels):
  crypt1.inf, its start (2, 5), its way out (0Fh) at (2, 6), down (0Eh) at (53, 4); crypt2.inf, up at (53, 4), down
  at (56, 54); crypt3.inf, up at (56, 54), down at (56, 58), a once-text (TRIG text 0, `~`, sound 18) at (56, 53);
  crypt4.inf, up (0Fh) at (56, 58), the riddle (TRIG text 0 at (34, 32), the answer "shadow") before the door
  (33, 32, lock 255) that opens by itself on the right answer, the piece (`*ITEM 13`, chaos2.dfa, flat 46h, `Y:-50`)
  at (30, 32), two fire daemons at (32, 30) and (32, 34). A camera cell's text plays its sound at the entry's cell
  read back after its task, which a once-text marked taken (FFFFh): its sound at cell FFFEh, the farthest volume
  (quirk `cell_sound_at_taken_key`). The light tables' block's 14th table (DS:CCC2's D00h) is made by `+0AAA2` with
  16 zeros first, and filled whole with the dark colour by the fog cleared or put on (`+2350B`, `+235DD`): after a
  level change by stairs (`+051B8`'s `+234CA`) a far flat's pixels of value 1 to 15 are the dark colour, not black
  (`Drawn::DarkTable`, given at a transplant as `light_block_dark`). `questhearts` (from `questmapgive`'s end: the
  world map to the crypt), `questheartsdown` (by edits before each way down), `questheartsriddle` (the riddle
  answered, the room entered) and `questheartspiece` (the piece clicked, its box: six pieces) match whole, lockstep
  too; `questheartsout` (by edits before each way up, out at (2, 6)) and `questvision7` (the world map closed, a
  rest's hour: the seventh vision, `vision.flc` alone) too.
- The seventh step (Stormhold, Black Marsh; the Conclave of Baal, DS:8223's 5 and DS:822B's name; the first of the
  town's temples, at (67, 36), by day: by night its door is locked): its keeper asks the favour, the Vaults of Gemin
  (Black Marsh's location, (116, 36) on the province's map) and the stone tablet for Idolan Lancaster; the piece's
  dungeon after it is Murkwood. `queststormhold` (from `questvision7`'s end: the world map to Stormhold, edits under
  the temple's sign and before its keeper) matches whole, lockstep too.
- The seventh favour's dungeon, the Vaults of Gemin: gemin1.inf, entered at (46, 3), its way down (0Eh) at (42, 60);
  gemin2.inf, the riddle (TRIG text 3 at (48, 91), `^255 0`, the answer "onion") before the door (49, 91, lock 255)
  of the vault (50..52, 89..93) with the tablet (`*ITEM 13`, TABLET.IMG, flat 1Dh at (52, 90)) and a wraith.
  `questgemin` (the world map to the vaults, Travel, the screen), `questgemindown` (the way down, the riddle answered)
  and `questgeminitem` (the tablet clicked: "You have found the Tablet Idolan Lancaster sent you to recover...")
  match whole, lockstep too; `questgeminout` (up and out at (46, 2), a level gained and its 4 bonus points, the world
  map to Stormhold) and `queststormholdgive` (the temple by day, the tablet given: Murkwood marked) too.
- The seventh piece's dungeon, Murkwood (Black Marsh, (164, 116) on the province's map; two levels): murk1.inf, its
  start (54, 8), its way out (0Ch) at (54, 7), the riddle (TRIG text 0 at (61, 71), `^255 0`, the answer "love")
  before the portal (61, 70, lock 255), the way down (0Bh) at (61, 66); murk2.inf, the way up (0Ch) at (61, 66), a
  once-text (TRIG text 1, `~`) at (61, 69), a chasm (floor EC00h) at (60..62, 74..75), the riddle (TRIG text 0 at
  (61, 77), `^255 20`, "water" or "the water"; a wrong answer opens the doors of lock 20 about the ring, its
  creatures) before the door (61, 78, lock 255) of the ring (7019h's raised walls) around the piece (`*ITEM 13`,
  chaos2.dfa, flat 2Dh at (61, 80), `Y:-50`). `questmurkwood` (the world map to Murkwood), `questmurkwooddown`
  (the first riddle, the way down), `questmurkwoodpit` (the hall walked, its once-text, a fall into the chasm),
  `questmurkwoodriddle` (the second riddle, the ring entered), `questmurkwoodpiece` (the piece clicked: seven pieces),
  `questmurkwoodout` (up and out to the world map) and `questvision8` (a rest's hour: the vision of the fire
  mountain, Dagoth-Ur) match whole, lockstep too.
- A creature walking into a shut door's stamp, `world_flags2` 2 (`+0F6E0`): it opens the door at DS:E8C2
  (`collision_door`, `level.door_met`, mapped), the last door cell any collision grid met (`+0FC48`, every door, open
  or shut, the player's grids too) unless the level has a lock on it (`+28D0B`: a creature never opens a locked door),
  with the door's sound at its cell, and goes on. With two doors about, the other opens and the creature goes through
  the shut one (quirk `creature_opens_last_door`; the fix opens the door whose stamp is in the sub-cell).
- The eighth step, Ebonheart (Morrowind, (149, 111) on the world map; DS:80F4's 7, its building DS:8223's 0, the
  palace). `questebonheart` (from `questvision8`: out of Murkwood by the world map to Ebonheart): the town's weather
  (`+00F05`) reads fog.lgt into the light tables' buffer (`+0101A`, `Drawn::LightTables`) when the place has fog,
  after the loop over places read normal.lgt (`+00D44`); Murkwood's noon light 81h is kept into the town (quirk
  `noon_light_kept_past_its_level`), so Ebonheart is fogged at noon's light whatever the hour.
- Morrowind's volcano (`+2954A` at each horizon's making, `+231F9`, before the terrain's pictures; drawn by `+294B1`
  in the sky's task before the clouds and the terrain): in the third province outdoors, by the place's distance from
  (132, 52) on the world map (the shorter leg's quarter and the longer), volcano2.dfa within 150, else volcano3.img
  (`horizon_volcano` 2 or 3, DS:7BD2); within 80 the code meant volcano1.dfa, but CX is 1 before the test (quirk
  `volcano_near_never`; Ebonheart, at 63, shows the second). Its file takes its bytes from the horizon's EMS room
  first (DS:7BCE its place, ignored). Its place (`horizon_volcano_x`, `_z`) is the angle from (132, the place's y) to
  (the place's x, 52): the world map's axes as the view's (x growing west, y south), not a slip. A DFA's frame is
  `world_frame_count` modulo its frames, drawn in the view's clip but not from the clip's right on nor ending at its
  left; the IMG two rows lower. Neither is recoloured at a light step (`+0027A` recolours the terrain and the clouds).
  `questebonvolcano` (by edits the noon light and the fog away, the player in the street at (23, 42) facing 232)
  shows it and `volcano_near_never`'s switch; by night its pass also showed that command_keys' light by the hour (`+22BCC`'s
  `+234CA`: the dark colours 70h; `+0027A`: the horizon made again at the light step) comes after the view, so the
  presentation keeps the dark colours and the horizon as the view drew them (`view_dark`, `view_horizon`).
- Ebonheart's palace (building 0): its door is on the town's south wall at (8, 127) and (9, 127), words A535h and
  A534h (the palace's textures 35h and 34h with bit 7); King Casik's flat at (23, 20) inside. Clicked, he gives the
  eighth favour: Black Gate (Morrowind's location 33, (196, 143) on the province's map) and its hammer; the piece's
  dungeon after it is Dagoth-Ur (location 32, (133, 44)). The quest's bytes after it: 01 07 01 01 01 01 00 00 00 00.
  `questebonpalace` (by edits before the door and before the king, his pages answered) matches whole, lockstep too.
  The fog by night (`+00FF4`) also writes DS:837A FFFFh (`fog_texture`): FOG.TXT to be read again by the fog layer
  (`notes/view.md`, `+05104`), which reads it (an earlier note had it read by nothing, as no session had drawn the
  layer); mapped, with the layer's drift.
- The automap's seen record (`+03546`'s marks, EMS page 44h at E000:0000) is marked a cell at a time from
  `mark_seen`'s place; at the level's south edge an offset past 4000h lands in page 45h (E000:4000), which is
  `+24088`'s packing scratch (`+2425E` packs 1000h bytes there before AUTOMAP is written) and, in a town with the fog
  layer, FOG.TXT's first bytes (`+2CB48` reads the file there): those the fog draws by until the file is read again
  (`notes/view.md`, the fog layer; `town.fog_head`); else written over before anything reads it, and skipped.
- The eighth favour's dungeon, Black Gate (39950681.mif, two levels of 120 × 120): bgate1.inf, its start (12, 3),
  its way out (texture 1Ch) at (12, 2), its way down (1Bh) at (84, 60); bgate2.inf, its ways up (18h) at (84, 60)
  and (91, 117), the riddle (TRIG text 0 at (84, 62), `^255 0`, the answer "rain" or "the rain") before the door
  (84, 63, lock 255), and the hammer (`*ITEM 13`, HAMMER.IMG, flat 1Eh in the floor's low byte at (91, 117), the
  cell of the second way up). A key held about a second walks only a few units from standing (6, then 10 a pass):
  a walk by Up is held 3 s or more. `questblackgate` (out of the palace, the world map to Black Gate, Travel, its
  screen) and `questblackgatedown` (the way down, the riddle answered: "The door is now unlocked.") match whole,
  lockstep too.
- The hammer is drawn on top of its cell's raised way-up block: from (93, 117), 200 before it facing -x and 44
  aside, a small dark sprite at the screen's (175..184, 84..92), the block's front below it. A click at (179, 88)
  picks it (the view keeps the click 4 to the right and down, (183, 92)); the first click on the view clears the
  riddle's text, the next picks. Taken by the pile's path (`+19456` with AH 0Fh, as the Vaults of Gemin's tablet):
  the flat goes from the floor's low byte, its box names the entrance to Dagoth-Ur, and the quest's bytes DS:0F76..
  0F7F go from 01 07 01 01 01 01 00 00 00 00 to 01 07 01 01 01 00 01 01 01 01 (0F7B cleared, 0F7C to 0F7F set).
  `questblackgateitem` (from `questblackgatedown`'s end by edits) matches whole, lockstep too.
- Out of Black Gate (`questblackgateout`, from `questblackgateitem`'s end by edits): the second level's way up at
  (84, 60) from (84, 61) facing -y, Up held 3.5 s (1 s walked 21 units): the first level at its tick 10, at (84, 61)
  facing +y; by edits at (12, 3) facing -y, Up held: the way out, the world map from a quest dungeon (tick 32);
  Morrowind's region, Ebonheart, its days' box, Travel, the arrival's box by Space. Ebonheart at 16:30 of the 4th of
  the 10th month has fog with its second flag (`day_cycle` 24 & 8): the fog layer (`+05104`, `notes/view.md`) over
  each pass's view. Matches whole, lockstep too.
- The hammer given (`questebongive`, from `questblackgateout`'s end by edits, as `questebonpalace`): before the
  palace's door (8, 127) at (8, 126) facing +y at tick 2, a click enters it (the audience chamber's box answered by the
  next click, tick 22 inside), then by edits at tick 23 two cells from the king's flat (23, 20) facing -y, a click: the
  item brought (`+1EFF9`): Dagoth-Ur marked on Morrowind's map (CITYDATA, `+27B7A` with 2), the quest's bytes 01 07 01
  01 01 01 01 01 01 00, the piece's text and the logbook's entry. The log was 2035 bytes: at 2000 or more `+27F99`
  is to drop its first entry, but the name of the file it writes back is built twice (`C:\C:\LOG.64`), the create
  fails and the entry is appended to the whole log (quirk `logbook_first_entry_never_dropped`, shown by this session).
  Matches whole, lockstep too.
- Dagoth-Ur (42026882.MIF, three levels of 100 × 100: dagoth1.inf, dagoth2.inf, dagoth3.inf). Its ways down (texture
  1Bh) are at (92, 50) on the first and (92, 12) on the second. The third is a lake of fire (`*CEILING 225`) with a
  pyramid of rings of raised blocks in its middle (2001h, 0B01h, 4001h). Its room is a dry chasm (floor EC00h, the
  `floor_limit`) around a cell (50, 50) whose MAP1 word is the piece's flat (802Dh: flat 45, `*ITEM 13`,
  chaos3.dfa, Y:-50). Doors of lock 254 are at (48, 50), (52, 50), (50, 48), (50, 52). The cell's text 0 is the riddle
  (`^254 0`, its answers "e", "letter e", "the letter e", "an e"): answered, the four doors open.
  `questdagothdown` jumps into the chasm. `questdagothpiece` climbs out onto the piece's cell from (49, 50). The climb
  (`+0F955`) raises the player 6 a pass and the walk goes on, so a click in the view isn't read until it ends (x
  6412, the cell's edge). The pick (`+2998C`) needs the weapon away: with it ready, a left click in the view strikes.
  The piece is `flat_kinds[13]` (`+248E6`, `+24F24`: the quest's bytes 00 08 00 00 00 00 00 00 00 00), its flat taken
  from the map and its text in a box a click closes. A cell's text is found from the view's place, 14 behind the
  player, so the riddle comes only once that is in the cell. The Up key's walk is 0 with the mouse in the middle
  zone (`zones()[4]`, x 87..234 by y 41..115), so the step to it is taken with the mouse in the forward zone.
  Quirk `flat_cell_keeps_floor_target`: on a MAP1 flat's cell at the ground's height or above, `floor_step` asks
  `+0F73B`, which returns at once for a negative word, so `floor_target` stays what the last pass set. Climbed from
  the chasm that is -80: once `fall_held` (6 passes from the climb) runs out, each pass starts a fall, the player is
  put at the cell's middle (`+0FB21`) and climbs back. The player can't walk off the cell, and stands on the piece
  itself, which the view (14 behind) doesn't draw. Taking the piece first (its word 0) ends it.
  Matches whole, lockstep too. The view's walks keep one `view_flat_look` (DS:D7EC): under the floor, the floor's
  walk draws the walls and the flats (`Walk::floor`), and the walls' walk goes on from the last animated flat it drew.
  `questdagothout` (from `questdagothpiece` tick 52, edits putting the player before each way up) goes up both
  stairs with the Up key, the mouse in the forward zone (320, 20), and out by the first level's way out (2, 4) to the
  world map (tick 63). Matches whole, lockstep too.
- The Imperial palace's door with the eight pieces (`+0419B`, `quest.rs`: `imperial_palace_door`): a palace's door
  (wall 11 to 13) in province 8. With the pieces 8 (DS:0F77): the keys carried all C5h; the screen and the palette
  kept, the music let go, the palette faded to black, `evlintro.xmi` started, the level written away; `morph.flc`
  played once with no callback (`+231D5`, DS:A902 & FCFFh): a key or a button ends it before a frame's show, the frame
  already decoded and copied into the buffer (`Step::Decoded`), each frame copied over the buffer, colour 0 left
  out, in the clip (`+05A6A`, `pointer_drawn` keeping 400h). Then `jagar.flc` with template 5A7h (`+1ED99`) and its
  narration, `cinematic_song_kept` (DS:803C, mapped as `music.cinematic_kept`) 1 so the evil song plays on; the
  cinematic is shown in its pass's order (`Cinematic::in_order`): the pass's drawing before it, its canvas starting
  black (`+1ED9D` keeps the screen as it begins), and the rest over its last frame. After it (`+041E4`,
  `imperial_palace_entered`): the palette black, the music let go, the level back (`+0A6B5`), the clip the
  screen's, the player's state & FF7Fh, `world_flags` | 80h, `world_flags2` & FDFFh, the location kind 2 and
  `imppal.mif` the location's file, `town.back` the view's place: the places' loop enters it as a dungeon. With the
  pieces 9, template 5DDh's text (`+0424F`: `+1BCAC` with AX 0, DS:101C and 137E 0) in a message box; with fewer,
  "The Emperor has no time. You are turned away at the gate..." (DS:8888, `+04267`) by `message_box`, in the font
  and the colour (DS:9288, 9Fh there) the pass left: `CURRENT_COLOUR`. Both are drawn, waited for and answered in
  the pass. Sessions `questgates` (the pieces 7) and `questwhole` (9), from `questdagothout` tick 62 as
  `questimperial` with the pieces edited, match whole, lockstep too. A chunkless FLC
  frame (the round's restart) is neither decoded nor copied (`+061E9`). After the FLC's loop, `+2F89E` asks the
  narration's sample once more (`+23BAC`), not a frame's. `+06697` (an FLC ended by a key or a button) waits for the
  keys with `repne scasd`, which goes on at once unless a key is down in each group of four (quirk
  `flc_key_wait_any_key_up`; its fix waits for every key let go, not ported). Session `questimperial` (from
  `questdagothout` tick 62: the world map to the Imperial City, by edits before the palace's door, a click on it, its
  button ending the morph, the cinematic to its end) matches whole, lockstep too. Its narration's chunks are split by
  the driver at the 64 KB page (the sample's buffer at 4C690h): Clockwork logs a block that goes on with the bytes
  after the last as the same sound (Rrecreate D254); before it, two of the six were counted twice.
- The main quest's ending (`+1F2C6`, `quest.rs`: `quest_ending`), at the eighth piece taken in the Imperial palace
  (`quest_item_picked`: the pieces 9, `world_flags` | 80h, the location kind 0): the screen kept, `evlintro.xmi`,
  the level written away (`+0A611`: the palette it comes back to, DS:A39E, the black after the fade:
  `Drawn::LevelKept`), `walk.flc` and `aflc2.flc` once over a cleared buffer, then three narrated cinematics
  (`ending_cinematic`), each after `+1ED9D`'s keep (`+06E38`, `+0A69E` writing the draw buffer to a file) and fade
  (`+16EF2`, the buffer cleared): `nujagdth.flc` (57Ch, colour 64h, once through: `Cinematic::loops` false, its
  callback's end draws the text instead of ending it, a button ends it), `staff.flc` and `king.flc`, `nuking.flc`
  with 57Dh and 57Fh (99h, going round). Their song `wingame.xmi` is never heard (quirk `ending_win_song_kept_out`).
  The narration plays from the draw buffer's own memory: `+2F75A` frees the buffer's blocks and allocates 0FFDCh
  bytes there (the game's heap, `+051E2`: the free block's header copied past the block's end, its FFE0h, row 142's
  columns 48 to 63 of the view: hook `narration_block_end`), and `+2F82C` copies each chunk's EMS page over it, the
  view's buffer at its 4E30h: the chunk's file, past its end what the page held, a longer chunk read there before or
  the level's texture page (pages 0 to 3 are the textures' first four, `textures::pages`: their light tables at
  F000h, then the dark colour). A page past the level's textures holds what an earlier level's load or narration left
  (questfiregem: imppal4.inf's 3 pages, context 3 an earlier palace level's page 3), and a narration played as a
  level is entered comes before its view is drawn (questimperial: imppal1.inf's), so the presentation keeps the four
  contexts' part from 4E30h (`Screen::ems_windows`): each level's texture pages written as it builds them, after the
  narrations read in the level before; given at a transplant (`narration_window_0` to 3, EMS#1+04E30 and every
  10000h). The third cinematic's `+0A69E` writes that buffer away, and `+0A6B5` at the end reads
  it back: the screen after the ending is the second narration's chunk, the light tables and the heap's header,
  not the level (a drawing slip that changes nothing the game does: the next pass draws the view). The
  ending's last screen: `house.img` and 579h's text, a key or a click waited for; then the level's palette faded back
  (`Drawn::LevelPaletteBack`). Played live (a port on its own), each cinematic ends in `cinematic_tick`, which goes
  on from it (`ending_from`, the stage in `After::Ending`), and the last wait is the presentation's, as a message
  box's (`Drawn::Wait` to a `message` tick, which takes the click's button as let go where `+16E76` leaves it down);
  `quest_item_picked`'s state after the ending (the location kind 0) is set before its rest then, which reads the
  kind only for a town's song (4). The sounds the pass started before the ending (the piece's fanfare) come before the
  narration's chunks. Session `questfiregem` (from `questpalacedown` tick 100: the fire gem picked in the palace, the
  ending to its last screen and the level back) matches whole, fields, frames, pictures between ticks, sound and files.
- Jagar Tharn (imppal4.inf's `*ITEM 73`, `JTHARN`, flat 30h at (23, 28), with a trigger there): his flat wakes as
  the view draws it like any creature's, `+1A62E` rolling race 2Ah into the first free record: `+1A814` (the final
  boss: his effects' timers, quirk `boss_effects_first_enemy`; his six spells, DS:2DCD), then race 18h's tables
  (500 health). His death is a creature's (`attack.rs`: `kill`), nothing of the quest's: the fire gem is picked after
  it (`questfiregem`). Session `questtharn` (from `questpalacedown` tick 100, by edits at (23, 26) facing him, the
  player's health 2000; his health 10 at tick 4: twelve swings took 27 of 500) matches whole, lockstep too: A, a
  step, swings, his death, and the level his experience gives, whose screen waits at its end. It showed the status
  effects' step (`+2EE38`) in the minute's event before the level check: the port had run it after the pass's
  minute, and not at all when a level's screen came first. Session `questtharnsecond` (the same start and edits, the
  first enemy actor's 100h set at tick 2: `+25E2F` passes it, so the roll goes to record 1, while `+25E62` places
  the freed actor 0 with record 0's stale data) shows `boss_effects_first_enemy`'s switch at tick 3 (spells.timers).
  Its frames differ from tick 4 (2026-12-10): the edit leaves actor 0 in use, so at the wake `enemies_in_use` is 1
  and `+1A452` (the name, by the record SI `+1A4CD` left) and `+25CA0` (its pictures into the pages from 34h, `+01A5C`)
  don't run; the boss is drawn (`+0C1A2`: page (+11h >> 1) + side) from what the pages held before the session, a
  red-haired figure. Nothing in the original's memory at the transplant names it (DS:1044 holds the player's name;
  `+01A5C` keeps only the name's `@` place, DS:A836, and the sides' fill offsets, DS:6270), so the port, with no
  monster in use to take the kind from (`monster_kind`), draws by the record's race. From power-on the port keeps the
  kind itself (`Level::creature_kind`). Ways left: a carried datum of the pages' head in EMS (context 1Ah, handle 1's
  pages 68h on: `EMS#1+1A0000`, `78 00 78 00 78 00` there at tick 1) matched against the creatures' files, or the
  session started from the port's own state at `questpalacedown`'s tick 100.
- A pick's reach (`+2998C`, 230) and a body's touch (`+20042`, a cell) are measured from `moved_position` (DS:C3D0,
  C3D4), the view's place 14 units behind the player, not the player's position: a flat 225 ahead is out of reach.
- The Temple of Agamanus (40370128.mif, three levels of 50 × 50, agtempl.inf; its `*CEILING 130 333`): the ways down
  (texture 12h) at (47, 47) on the first and (24, 2) on the second, the ways up (13h) at (23, 1), (47, 47), (24, 2).
  The favour's item, `*ITEM 13` TABLET.IMG (flat 6Dh), is at (46, 38) on the third, in a vault (44..48, 36..41)
  behind a door at (47, 40) of lock 255 (LOCK), a riddle's text (TRIG text 8, `^255 0`, answers "sun" and "the sun")
  at (47, 41) before it. Session `questagamdown` (from `questagamanus`'s end: by edits before each way down, Up
  held) matches whole, lockstep too. A level changed clears `message_timer` (`+051B8`'s last step). After a
  transplant the people's pictures' names are DS:1044's as it was (`[[carry]]` `level.people_carried`,
  `Arena::people_carried`): the transplant at the temple's people had drawn them as citizens.
- A riddle (`riddle.rs`, `texts::riddle_parsed`): a text found that starts with `^` is parsed by `+0073A` into
  DS:7C5E..7C6A (`level.riddle`, mapped): its two numbers (the right answer's lock key, the wrong one's), the
  question from its second line (also `level_text_place`), the answers from the first `:` after it, and each line
  after a `` ` `` (`` `C `` the right reply, another the wrong): the byte before each `` ` `` becomes 0 in the
  texts' page (`level.text_zeros`: the port's texts are the INF's, so the zeros are kept apart and laid on them,
  `texts::level_memory`). It shows as a message (kind 4, `+00628`), and while the message showing is the riddle's
  question the command keys' message step (`+00550`) asks its answer (`+29852`): the text editor 10 rows below the
  question's last line (`text_row`, DS:ADB8, which the port works out: `texts::message_last_row`), at x 32h, 1Ah
  characters; the pass stops in its waits (`Modal::Riddle`, the sync `key` hit only when an input changed, so a
  tick is many polls: `riddle_poll` as the tavern's) and goes on after it (`Rest::after_message`). Each `:` line is
  compared with the text, case aside (`+09C2C`); right: the message the right reply, the locks of its key opened
  (the map word | 200h, the door's sound, the lock FFFFh) and the text's entry taken; wrong: the wrong reply and
  its key's locks. A level without locks takes no right answer's text (quirk `riddle_right_untaken_without_locks`),
  and the door's sound plays at the locks' loop counter for a cell (quirk `riddle_door_sound_cell_counter`): its
  switch changes only the sound's volume, which the driver sets in the SB Pro mixer (ports 224h/225h, `+625E0`):
  compared as the mixer's writes since Rrecreate D250, `questriddle` shows it (tick 23). Session
  `questriddle` (from `questagamdown`'s tick 47: by an edit before the riddle's cell, Up held into it, "sun" typed,
  the vault's door opened) matches whole, lockstep too; `riddlenolocks`, as it with `level_lock_count` 0 by an edit,
  shows `riddle_right_untaken_without_locks` (tick 23: the level's texts). Its last pass ends in a message box (`message_wait`, no
  sync point): the game's minute found a new level. Session `questtablet` (from its end: the box clicked away, the
  attributes' 14 points on the strength, the first arrow's click taking none, Done with a point left and its box,
  the last point, Done; by edits at (46, 39) near its far side, y 5110, facing -y, the tablet clicked where it is
  drawn, (160, 112): nearer, it is drawn below y 115, in the move zones' bottom row, where a click walks back; the
  weapon drawn over it doesn't matter, the view finds the click) matches whole, lockstep too: the tablet taken,
  `main_quest` on, the box naming the Halls of Colossus.
- Corinth with the tablet (2026-12-03). The arrival's text is a file: `+27867` writes DS:130C's name,
  `entercty.$$$`, in the saves' folder (the text, CR and 0; `+26814`, deleted first by `+09DC2`, written by
  `+09DD2`), and the command keys read it back for the box (`+04B05`, `+07428`): the port writes and reads it there
  too (`places::ARRIVAL_FILE`, `rrc_runtime::original::save`), and a comparison's saves folder holds the original's
  at the transplant. A service closed by its hours (`+168F8`: kinds 1, 5, 6, 7 open while `time_of_day` is 100h to
  2FFh) goes to `+0406B`: a palace's box (`+040DA`: "The palace is closed for the night.", DS:88D0, in DS:102C's
  font and colour 60h), else the lock a house has (800h's flag, the click's mode 7D0h opens it, `+040FD`; another
  mode, Open's, by `+04166`'s chance: the player's level less the building's kind, which `+050A9` and `+168F8` leave
  in AL where the lock's level was meant (quirk `building_open_by_kind`), times 5 as bytes, and the mode, against a
  percent roll; else `+0402F`'s roll by the cell and the locked
  text, `clicks::Lock`). Opened, `+29719` puts the status line's "spell worked" text (DS:7C05) for 0Fh passes. The
  door's handler runs inside the view's click (`+28C16`), before `+28CAC` writes `view_click` from the mouse, so a
  box's polling moves it; the port takes a special wall after the walk and writes `view.click` again after it
  (`places::exit_wall`). Session `palacenight` (as `questpalace` without its clock's edits: Eldenroot's palace
  door clicked by night, the box answered by a click) matches whole, lockstep too. The building's lock picked
  (`+040A2`, pilfering): "Theft and the crime".
  A journey from a dungeon's way out sets `world_flags` 80h (`+0459D`), on which `collide` stops testing the step's
  other candidates (`+0F4A4`, `+0F4B6`, `+0F4C8`): after it no further walk into the way out.
- Jagar Tharn's taunt (`rest::taunt`): an encounter's creatures (`+1A314`) while `player_state` & 8000h (a piece
  found since) and pieces found: `+1F25C` plays `jagar.flc` (template 570h + the pieces − 1, `vision.xmi`, its text
  in F5h: `Cinematic::colour`), then `encounter_taunted` (DS:12AC, mapped) 1, 8000h cleared and the creatures'
  level the pieces more (8 bits). `+1A314` makes DS:12AC 0 first, from every caller; the people's armour's count
  (`+26ED6`) writes its bytes after (chain's cuirasses, leather's added: capture tick 4). `+1A387` reads it: set, a
  level drawn below the player's (DS:01AA) is the player's less a roll below 3 (`+1A3D7`); its test for a level 0
  is the player's level byte (`+1A3C5`), not the raised one. Played live, the pass's rest after the taunt is not
  ported. Session `questcorinthnight` (from `questagamout`'s end at 18:29: the arrival's box, by edits under the
  guild's sign, the door clicked: shut by night; a night encounter, the taunt first, a key ends it).
  `questtabletgive` (the same, by edits the next morning at 08:00, `game_minutes`, `time_of_day`, `day_cycle`;
  the guild entered, its greeting, by edits two cells from the keeper, a click: 539h, the Halls of Colossus
  marked; E leaves the guild's menu, so it ends in play). Session `questcolossus` (from its end: by edits inside
  the guild's door facing it, a click out, Shift M, Elsweyr's region, the Halls of Colossus at (154, 174): CITYDATA's
  Elsweyr location 32, its days' box, Travel, the dungeon's screen clicked) matches whole, lockstep too: Elsweyr's
  location 32, kind 2, its first level.
- The Halls of Colossus (39300577.mif, three levels of 100 × 100, halls1.inf to halls3.inf; the start (2, 48) beside
  the way out (1, 48)): the ways down (texture 1Bh, `*LEVELDOWN`) at (32, 52) and six more on the first, (97, 52) on
  the second; the ways up (1Ch) at the same cells below. The fourth piece (`*ITEM 13` of halls3.inf: chaos2.dfa, flat
  2Ah, `Y:-50`) is at (70, 51) on the third, in an open hall. Session `questcolossusdown` (from `questcolossus`'s end:
  by edits from (33, 52) facing -x, Up; at tick 12 from (96, 52) facing +x, Up) and `questcolossuspiece` (from its
  end: by edits at (70, 52) on its far side facing -y, the piece clicked where it is drawn, (157, 66), its box
  answered) match whole, lockstep too. `questcolossusout` (from its end: by edits from (96, 52) facing +x on the third level, Up: the
  pass finds a new level, its box clicked away, the attributes' screen's 4 bonus points on the strength, Done; on the
  second, at tick 23 from (75, 37) facing -y, Up; on the first, at tick 46 from (2, 48) facing -x, Up: out to the
  world map, `region_wait`) matches whole, lockstep too. `questvision5` (from its tick 50: the world map closed by Esc
  without a journey, the level read back; R C 1 Enter, the vision at the rest's end) matches whole, lockstep too.
- Session `queststep` (from `guildin`'s end: the quest open by edits, one piece found, the village named
  Winterhold, the keeper clicked, Y) matches; `questno` (N, asked again by the set-up) shows `quest_step_run_twice_at_keeper`.
- A message box answered by a click (`+1730C`) is taken off on the press; the pass then waits at `+1738A` until the button is up, before
  the compass and the pointer: the view stands without them for the click (quirk `message_off_bare`, begun fixed). The choice boxes wait
  for the button before they are taken off.
- Its boxes (2026-11-26; `questno` matches whole in every frame and picture): `+1730C` centres a box in the clip,
  which at a keeper clicked in the world's pass (`+1F692`, after the compass) is the view's (top row 22, not the
  screen's 49); its choice (Y or N) stops the pass before the interface, the pointer and the view's copy, so the
  screen at the wait's first tick is the last box's copy, no pointer. A told text (`+1BCB4` with AX 0) takes
  DS:1036's tiles and, while DS:137F isn't FFh, DS:102C's font (`+1BDCF`: the menu's font, as the item's box);
  else the current one (the pages' teeny font).
- A building left (`+044BD`'s `+1EE9F`): while the vision is due DS:0F7E 1, and with the favour taken DS:0F7C 1 (set
  out). The journey to a dungeon (`+2773D` with the destination's type 3): its location by `+1544C` (its file name
  the 8 first digits of `global`'s second dword, the place's x and y with the province added, rotated left 5 and
  inverted, and ".mif": the Fortress of Ice's `42110737.mif`); closing the map, `location_kind` 2 for the main
  quest's two (ids 20h, 21h: the piece's text, `+29612`, not ported), and the loop over places enters it as any
  other kind (`+00EA9`: `+00993` with the file name). The region loop's poll (`+315C9`) ends the loop when
  `button_flags` & 1, its hit a tick only where Clockwork's gate counted it (a journey's click), else gone round.
  Session `questtravel` (from `queststep`'s end: the guild's door clicked from inside, the world map, the Fortress
  of Ice at (230, 40) on Skyrim's map, Travel, and into it) matches to its end (145 ticks).
- The item and the piece (`+248E6`, a flat of `flat_kinds[13]` picked: the INF's `*ITEM 13`, the Fortress of
  Ice's TABLET.IMG on its second level at (43, 3)): the keys none, fanfare2.voc, then `+24F24`: the favour's item
  (DS:0F7D clear): DS:0F7B 0, 0F7D and 0F7F 1, 553h + the pieces told; the piece (DS:0F7D set): DS:0F7E 1 and with
  0F7C `+1ECA3` (the quest's bytes cleared, the pieces + 1, `player_state` | 8000h, the experience 1000 × (level
  + 1), `player_flags` | 100h), 55Bh + the pieces told; then the flat off the level (the floor's low byte, else
  the map's word). The eighth piece, the quest's end (`+24927`, `+1F2C6`), not ported.
- A quest dungeon's levels (location type 3, id & 1Fh below 2) keep their texts and locks in STATES.NN (1C2h bytes
  a level, by (province × 2 + id) × 4 + the level): read as a level is entered (`+29C5C`, with none written),
  written as it is changed or left and as a game is saved (`+29C0E`).
- A level changed by the stairs (`wall_hit`): the level's INFO names its INF where DS:CB84 named none (`+0EA7B`),
  read then; then world_setup's DS:C3B8 task (`+044D7`): the missiles none, the enemies let go, the states, the
  level's treasure and the quest's flat as a level entered, the automap's entry switched (`+0368E`), the player out
  of a door (`+02631`). `collide` clears `level_changed` first, for the player's steps and the creatures'.
- Session `questitem` (from `questtravel`'s end: the way down at (7, 24) walked into, then the player put beside
  the tablet by edits and it clicked) matches in fields, frames and sound to its end (42 ticks).
- A quest dungeon left by its way out (`+04537`'s `+04563`): the world map opens inside `wall_hit`, so
  `input_frame` stops at the step (`movement::Paused`: after the key's step, a strafe, or its end) and goes on as the
  map closes; `level_number` is one less meanwhile (FFh), `moved_position` the step's tested place; the map's own
  start waits for the buttons' release (`+08FC4`), which reads the mouse again. With a journey the level is left.
  Closed without one, the pass goes on after the read back (`+0A6B5`, the buffer copied to the screen): the rest of
  `input_frame` (its mouse zones, `+28542`, put the pointer on the screen where the mouse is on the bar), then the
  command keys draw the weapon (`+03B8E`) and the compass into the buffer (`questvision5`'s tick 13).
  Session `questback` (from `questitem`'s end: up both levels, out, Winterhold on Skyrim's map, its arrival's box,
  then the box's click let go on the gate in view: out into the wilderness by the city) matches to its end (96 ticks).
- Session `questgive` (from `questback`'s end: the gate clicked from outside, into Winterhold; by edits before its
  guild's door (53, 11) at 8:00 (by night the guild is closed); its greeting answered; by edits before its keeper,
  at (12, 8) in this guild, clicked: the step with the item brought, `+1EFF9`) matches to its end (79 ticks).
- The staff's dungeon reached by the world map (location 20h): `world_map`'s end shows its screen (`+29612`: the
  palette black, by the province DS:7C6C's picture of DS:7C74's, dungeon.txt's text) and waits in
  `wait_for_click` (`click` ticks) for a click in its button (x 110h to 13Ah, y B7h to C3h), the level's maps still
  let go (they come back in `world_map`'s caller). Session `questlab` (from `questgive`'s end: out of the guild,
  DS:0F7C set out; the world map, Labyrinthian (147, 73) on Skyrim's; the screen's button; into 41418704.mif)
  matches to its end (48 ticks).
- Labyrinthian's piece: `*ITEM 13` of labrnth1.inf, chaos2.dfa (flat 2Fh) at (50, 9) on its first level, in a
  room of its own. Session `questpiece` (by edits in the room facing it; the click high in the view, the piece
  floats) matches in fields, frames and sound: the quest's bytes cleared, two pieces, `player_state` | 8000h,
  `player_flags` | 100h, the experience 1000 × (level + 1) more, 55Ch told.
- The snow (`core/src/snow.rs`, DS:BB09 82h; DS:E05E mapped as `drops`): its 100 flakes set as a level loads and as the
  interface is drawn (`+0E322`, three words each, in the whole screen's clip), and each pass outdoors (world_loop's
  `+0A3A2`) their fall (`+0E26B`: a word each, and one more for each set again at the top; quirk
  `snow_respawn_falls_fastest`). Their drawing is the presentation's.
- The rain (DS:BB09 81h, `+0E1A2` from `+0A8FB`, 2026-12-11): 60 drops in the same table, two words each; one out
  of the clip (`clip_rect`: its column at or left of its left + 8, its row at or below its bottom less 8, unsigned)
  set again by a word (without its 40h a column in the clip at the top row, else the right column at a row under
  the height less 20), drawn as an 8-pixel streak in 67h down to the left, then moved down by its speed (DS:E056 to
  E05A: 10h, 14h, 18h by the drops left) and left by half. A drop moved past the left edge wraps to a column of
  FFF0h or above and isn't set again: it falls on, drawn where its 16-bit offset wraps, at the right end of the row
  above (quirk `rain_drop_past_left_kept`, shown by `rain`). Session `rain` (exit's end, the experience none and the
  weather edited to 81h) matches whole; an edit of the weather leaves the INF as the place loaded it (`+00896`).
- A coastal place's wilderness (`+21CDC`): its water quarters are written below the grid (quirk
  `wild_coast_written_below_grid`), so the grid keeps its drawn chunks.
- Not ported: the artifacts' rumors (`+1FDE3`: `+1E6DA`, DS:0FE6), the staff's dungeons (`+23851`).

## The text engine's codes (2026-11-22; roadmap phase 10, `core/src/codes.rs`, `core/src/template.rs`)

- `+1BCB4` makes a template's text: the key's entry (DS:137A), a variant (`+1BF3E`), filtered (`+1BF83`: carriage
  returns dropped, a line feed a space, a space before another dropped, letters, digits, `%` and `!.?',_-:` kept),
  its codes filled by `+2DA2A` unless DS:101C is FFh, spaces squeezed (`+1BE99`) and broken into lines of DS:137E
  (0 made 3Ch, `+1633F`); AX 0 shows it in a message box, AX 1 is a Yes or No box's title (DS:6E8F "YN"), AX 2
  copies it to the caller's buffer. `+1BE99` leaves AX 0, so the lines are always broken.
- `+2DA2E` (the engine, its depth 3276:7307 at most 1, the game's seed kept and put back): each `%` and its code
  (the trie at 3276:7686, `+2DB0C`) is replaced by its handler's text, and the text is looked at again from where
  the code was. A handler's text that has codes of its own has them filled by the same run: a nested template
  (`+2EA61` and `%oth` set DS:101C FFh, so their own `+1BCB4` leaves the codes) and a list's texts (`of %cn2`).
  The codes the trie doesn't know (`+2EA5C`) are taken out; `%non` blanks a part this way.
- The handlers read a job's record through `+2EAA3` (DS:0F3E's while its state and DS:8A56 say so, else DS:0F72's,
  the job offered: `+1A9F9` sets DS:8A56 0). In the tavern's offers: `%a` the reward (+18h), `%da` the day it is
  due (+0Ch, `+01508` to before " in the year"), `%omq` the item (3276:4A58: ten a destination's kind, +6 among
  them), `%tl` where it goes (by the flags >> 12: a tavern's colour and noun, on the water by DS:47E2; a store's
  two parts; the mages' guild; a temple's order and name; DS:8A52 and 8A54 +14h and +15h), `%ds` who speaks
  ("%adv %adj %des called %pre %fq %suf", parts blanked by draws on the job's seed +1Eh), `%ne` the escorted
  person's name and `%r` their relation (+25h, +27h, +28h), `%g`, `%g2`, `%g3` he, him, his by the gender the last
  handler set (3276:7387), `%o` the faction (+22h), `%ra` the player's race, `%pcn` and `%pcf` the name, `%cn` the
  place's name (in a town or inside) or its province's people, `%ct` the place's kind, `%oth` the province's
  nested template (DS:8A60). `+2EAC5`'s lists (`%adv` ...) have a count for both genders and one for each: a draw
  below their sum on the job's seed, the gender its low bit, a woman's the second gender's.
- `+1214B` makes a name from NAMECHNK.DAT (58 lists, each its size, a count and its chunks) on a seed of its own:
  a race below 8 its first name's lists by gender, a space, its last name's (a Nord's with "sen", a Redguard's one
  word); 8 and on, monsters' and lords' lists. `%fq` cuts a name at its space, and one without a space loses its
  last letter (changes nothing: only the text drawn).
- The place's: `%t` the ruler's title (by the place's seed DS:0A52, the record's +30h: a woman's when its low two bits
  are 0; the Emperor in the Imperial province, a city-state's King, a village's Lord, a town's drawn), `%rf` the
  ruler's first name (the Emperor's DS:8A0E, or a name of the province's on the same seed), `%st` war or peace (a
  draw on DS:0A56 with the place's weather), `%lp`, `%en` (a store's name by its door's entry in the town's list),
  `%tem` (a temple's by its door's entry, or one drawn on the citizen's seed, the minutes >> 4, or what `%ds` left
  in DS:8A57). The greetings and holidays' texts go through the engine; the main quest's temple step compares
  `%tem`'s text with DS:822B's (`+1EF5C`).
- Not ported yet: a citizen's `%n`, `%nt` (a tavern's name), `%di`, `%tem` in the wilderness or inside with
  `player_state` & 4000h, a palace's and a dungeon's `%tl`.

## Jobs done (2026-11-22; roadmap phase 10, `core/src/jobs.rs`, `core/src/tavern.rs`)

- `+1A85E` (a tavern's, a temple's, a mages' guild's set-up; a palace's ruler clicked): DS:0AB0 0; unless
  `player_state` & 4000h, the jobs offered at this door queued (a tavern's `+1A890`, a palace's `+1A8BB`), then the
  jobs done here (`+1A8D9`), then `+1A9F9` (a tavern's set-up runs it once more). DS:6CA2 is the queue (`+1B66C`: a
  template's key byte and the record, 4 bytes each); `+1A9F9` takes its last (DS:0AB0 one less): an offer's key
  (57h + kind, a palace's 5 + kind) runs the offer, a negated key is a job done's text (`+1B5D6`, a message box).
  So of two jobs done at one place only the last's text shows (changes nothing: a text).
- `+1A8D9`: the jobs taken (state 1), the taverns' four then the palaces', whose +24h is the location's id and
  whose door is this one (DS:0FD2, its low byte halved; a palace's AAAAh; the record's +10h with its flags & 20h,
  else +14h). A kind 1 (an item fetched) the first time: flags | 20h, +24h the next place (+25h), 2Eh told (5Dh in
  the town: flags & 100h); a kind 0 or 3, or any visited before: done (`+1A981`): flags | 20h, the reward (+18h) to
  the gold, another town's record kept as DS:0F3E with DS:8A56 1 (not ported), its text by its kind (DS:6D99, the
  town's seven after another town's), a kind 3 to 5's logbook entry out (`+1B5B4`, not ported), its state 0, the
  experience (the level + 1) × 500 (the town's × 50; a 16-bit product, 200 at least) more, `player_flags` | 100h.
- An escort's job taken (`+1AB9E`, `+15169`): the escorted's portrait, the province × 10 plus a draw below 10
  (again while one of the nine slots at DS:0FD4 has it), | 80h for a woman, into the first free slot and the
  record's +1Ch, DS:0D39 | 80h; done, `+1B5B4` takes it out of its slot. The faces are shown at the view's
  corners: `interface_redraw` clears `player_flags`' 2000h and loads them (`+2973F`: for each of the eight slots from
  DS:0FD5 not FFh, `faces0N.cif`, or `facesf0N.cif` with 80h, N the value / 10, its picture the value mod 10,
  decompressed into the page frame's context 19h one after another, 2000h set again); the command keys draw them
  every pass right after their `interface_redraw` (`+297E0` at `+04C86`), each at DS:7BAA's next place ((5, 5),
  (118h, 5), (5, 6Eh), (118h, 6Eh), (2Dh, 5), ...) with `+05B08` (colour 0 left out). The port draws them from the
  slots as they are (`interface::party_faces`, at the pass's end before the pointer).
- The minute's level check (`+0165D`) runs inside a building only while no service's screen runs (DS:137F FFh).
- Session `jobdone` (from `tavern`'s end, as `offer` but Y: the escort Torben Ulreldsen to the Brotherhood of the
  One; by edits out of the tavern's door, before the temple's (38, 46), inside before its keeper; the keeper
  clicked: template 61h, 19 gold) matches in every field to its end (55 ticks).

## A palace's job made (2026-11-29; roadmap phase 10, `core/src/jobs.rs`)

- The day's jobs (`+1AC98`): a draw below 20 under the player's level (DS:01AA) and a free palace record (DS:0E6E, 4
  of 34h, `+1B4BC`): DS:0F72 it, its time (`+1B4CF`: the day's noon), the seed, `+1ADA2`; then no taverns' jobs that
  day (`+1AD03` returns). `+1ADA2`: DS:6CC2 the stack; +4 80h (offered), +1Ch FFh, +25h the location's id, +24h the
  next id's low 5 bits with the province above, +1Eh DS:0A52's dword, +10h AAAAAAAAh; a draw below 7 not 2, its handler
  (DS:6CC4: 0 +1ADF7, 1 +1B20D, 3 +1B03E, 4 +1B131, 5 +1B0C6, 6 +1B189); DS:1404 0Ah (the quests' encounters' countdown, `+1A083`). The kinds'
  offers are templates 5 + the kind: 0 an item delivered to another town, 1 one fetched, 3 an escort, 4 someone
  captured, 5 someone rescued from a crypt, 6 a monster slain in its lair (2, the militia's, is never drawn).
- Kind 6 (`+1B189`, ported): its kind (`+1B4B0`), +30h the monster (`+1B1A7`: DS:6D0B's pairs of a level and a
  monster, the first whose level is at least the player's + 1, at most 19, signed; on an equal level the next pair's
  when the random seed's low byte has an odd count of bits), where it goes 7 (a dungeon) and +32h 2 (`+1B1D5`: its
  name "%mn's Lair"), its last minute (`+1B570`: the journey's days to the place +24h names, `+1B534`, the level and
  1 more, × 1440, after its time), its reward (`+1B1E9`: (the place's kind by +25h, `+1B516`, × 25 + 50) × (the
  level + 1) × 2), then +24h the location's id. `+1B534` takes the place with `and al,0Fh` (a village's for the city
  or town 16 before it: quirk `job_journey_place_low_bits`), writes the destination's fields (DS:193D the location's
  province, DS:193E, 1940, 1944) and `+147A9` its days (DS:1927), minutes and distance; `+1B516` counts place 8 a
  city's and 16 a town's (`jbe`: quirk `job_place_kind_off_by_one`). The other kinds are noted not ported.
- DS:193D is written by `+1B55F` (the job's journey), `+27342` (a place picked on the world map) and `+27726` (the
  selection cleared, `+27719`, as the world map opens and after a journey), and read by `+147A9` (the journey's
  destination's province), `+273DE` and `+27672`: the port keeps it (`destination_province`, mapped) beside the world
  map's destination, so a job's offer measures its journey from the province the last journey left there.
- Session `palacejob` (as `exit`, from `dungeon`'s tick 774, the player at level 20 by an edit) makes a kind 6 job
  in the village it enters (its seed 82CE2h; place 21's next, 22 & 0Fh = 6, a city) and matches whole; its switch
  `job_journey_place_low_bits` shown by it (the last minute 28 days after its time, 8 of them the journey's).

## The palace's ruler's jobs (2026-11-29; roadmap phase 10, `core/src/ruler.rs`)

- The ruler's flat clicked (`+1F5D8`) without the main quest's step runs `+1A85E`: DS:0AB0 0; unless `player_state` &
  4000h, `+1A8BB` queues the first palace's job offered (state 2: any of the four, wherever it was made) with its key
  5 + its kind, `+1A8D9` the jobs done here, then `+1A9F9` once. At a palace (DS:0D48 1) `+1A9F9` first looks for a
  palace's job of this place ended (`+1B466`: its +25h the location's id, its state 3; its text 10h + the kind with
  the job's seed: not ported); none queued, "no work" (0Dh); a job done's text; else (`+1AA8D`) the question
  (`+1B618`: 0Eh, its letter by the season and the weather as a greeting's, the title of a Y or N box of DS:6D6E's
  letters, DS:102C's font, colour 60h). No (`+1AC7D`): 0Fh, the job still offered. Yes: `+1AAA2` (without the flags'
  100h) DS:8A52, 8A54 the place +24h names (its province's record, the place & 1Fh here); where it goes (`+1B4A6`,
  DS:1254) 7, a dungeon (`+1AAEC`): its name DS:6D27's by +32h ("%at of %dnl", "%dnl's %at", "%mn's Lair") into
  DS:6D49, its codes filled; `+27B7A` with 1: among the province's fourteen dungeons (places 34 to 47) one not on
  the map (flags & 2) drawn below 14 until one is (all on it: the first drawn), with no name it takes ours (19
  letters at most), else ours becomes its; its record written back into the saved CITYDATA; DS:8A52, 8A54 and
  DS:193E, 1940 its place, DS:126C its number (place - 32); `+147A9` the journey there (DS:193D as it was), doubled
  unless the kind is 6, but the kind is read at SI, which `+27B7A` leaves on the name (quirk
  `job_offer_days_kind_from_name`: "Balthelor's Lair"'s "he" is 2, doubled); the level and 1 more; its last minute
  again (+0Ch). Then the offer: DS:137A the key, `moved_position` the place's << 7 while its text is made (`+1B691`),
  `+1BCB4` with AX 1 (a Y or N of DS:6E8F). Refused (`+1AC63`): its state 0, 0Fh. Taken (`+1AB8D`): a kind 3's escort
  (not ported for a palace); for a dungeon `+27B7A` with 4 and its number (flags | 2, written back), DS:8A52, 8A54
  its place, +14h its number, 56Ch (else 56Dh; with 100h 56Fh) by `+1BCAC`; the logbook's entry 27h + the kind
  (`moved_position` the place's again); its state 1. A tavern's offer runs the same code after the keeper's word
  (56h): `jobs.rs`'s `job_offer_set_up` and `job_offer_taken` serve both. A tavern's job is made with the flags' 100h
  and going to a tavern, a store, a temple or the guild (`+1B6A4`, `+1B728`), so its other paths take a record a save
  left otherwise; its +32h is the next record's +9h, and DS:6D27's first two names read +31h, the next record's +8h,
  as an artifact's index: with `tavernjobdungeon`'s record (a time's D0h) the original runs into text and faults, an
  error of a state the game never makes, which changes nothing it does. Session `tavernjobdungeon` (the escort's job
  edited to go to a dungeon, its +32h 2, "%mn's Lair") matches whole: its last minute by the journey there, the
  dungeon marked, +14h its number. Codes ported for it: `%mn` (the monster's name, `+12147`: the
  job's seed, a race of 9 + +30h, the pronouns' gender 2), `%mt` (3276:465D's +30h-th: Rat ... Lich), `%tq` (the
  ruler's title by +1Eh's seed, left as the random seed, and +25h's kind of place), `%qc` (+25h's place's name).
- The question's box is drawn as a citizen's talk's: into the buffer, the pass stopping before the view's copy.
- Session `palaceoffer` (as `questpalace`, without the quest's edit, the player at level 20 by an edit, Travel 7.55 s
  later for the BIOS clock's seed 83E89h, a kind 6 job: a Lich, Balthelor, in "Balthelor's Lair" at (158, 102) of
  Valenwood; the question Y, the offer Y, its answer) matches whole (74 ticks), CITYDATA's name and mark included;
  it shows `job_offer_days_kind_from_name` (28 days, fixed 24). With the first timing (seed 83DFFh) the kind drawn
  was 4.

- Session `palacelair` (from `palaceoffer`'s end; by edits inside the palace's entrance (23, 39) facing +y, a
  click there goes out (the city ready 9.5 s later, at 914 s); Shift M, Valenwood, the lair (158, 102), Travel, the
  arrival's box) enters the lair's first level and matches whole (110 ticks). The hour's check of a palace's job
  taken (`+1B228`) runs on the journey: by its kind, a 3 from a day before its last minute (its warning 19h, once,
  flags | 1; past it 1Ah), a 4 from a day after (done: 1Bh), a 5 and a 1 from it (done: 1Dh, 1Eh), a 6 not slain
  (flags & 20h) and the rest from it, then `+1B3A5`; the port does nothing before those (what follows is noted not
  ported). The job's monster is put on the dungeon's last level (`+1B8EC` from `level_entered` and `+044D7`:
  `location_type` 3, DS:BB0A + 1 the levels' count; a slay or capture job taken, not done, its +25h's province the
  location's and its +14h the location's id & 1Fh: a target cell (DS:C6E5) drawn on the job's seed below their count
  (`+1BA3C`: set, not taken, inside the level, its map cell empty; the game's seed kept), taken (FFFFh), DS:6DF2,
  6DF3 its place, and the monster's flat (DS:C953's by +30h: the INF's flat kind 31 + it, as 82xxh) put in that
  cell, `player_flags` | 400h (`+1BAA0`); a capture's (kind 4) its second too (+2Fh, on the seed turned left 4); a
  rescue's (5) not ported. Then the 3D view's hook (`+25F32`) sets `player_flags` | 200h for each creature's flat it
  draws while 400h is set; `command_keys` (`+04B87`) then, once (`input_flags` | 400h) unless the first job taken is
  a capture's and the flat drawn last (DS:5E38) one of the first 23 creatures' (`+04D00`), tells "You sense the %qmn
  is nearby." (5A6h, `+1BCAC`; `%qmn` the creature of DS:5E38's flat); `+04CE1` clears 200h every pass. `+04BAF` sets
  DS:7387 2 in the data segment, where the codes' gender is 3276:7387's: nothing reads it there (changes nothing).
- The level's map's segment is DOS's block (`load_level`'s `+0E8A1`, `+0A734` as `+0A72E` reads it back): 6D5Eh in a
  town and a made dungeon, 73DFh in a MIF's dungeon, a building and the wilderness, and 6D5Eh after a read back
  (`+0A72E` allocates the map first: questagamout's temple after the level-up screen); `+0A611` (the level written
  away) and world_loop's end let it go through `+0C8FE`, which sets `level_map_segment` 0. The portrait's draw in the
  creatures' segment (quirk `person_portrait_roll_in_map`) writes the map at DS:91EE's place there (word 1135 at
  73DFh, 14455 at 6D5Eh). The port takes the segment from hooks `map_allocated` (`+0E8A1`) and `map_read_back`
  (`+0A734`), DX at each (`Arena::map_block`; DOS's heap isn't modelled), and maps it (`level.map_segment`); played
  on its own, the values the sessions show.
- Session `palacelast` (from `palacelair`'s end; by edits a cell south of level 0's way down (42, 10), facing it:
  held up 5 s, then a click on the message box) goes down to the lair's last level (1): the Lich put on a target
  cell, "You sense the Lich is nearby." told; it matches whole (65 ticks).

## The slay job's monster slain (2026-11-29; roadmap phase 10)

- A creature killed (`+2B0B0`: `+2B106`, `+2B130`) with `player_flags` & 40h (a creature's flat drawn near, set by
  the view's hook): `+2B13F` asks `+1BADC` for the first palace's job taken of kind 6 whose monster (+30h) is the
  creature's race (+4); it is slain (its flags | 20h), and `player_flags` & FFBFh. Before a kill, and on a blow that
  doesn't kill, `+2B1B4` (which the port had noted as a soul gem) is the capture job's: a person (not a monster)
  below half its most health whose class & 1Fh + 18h the first capture job taken wants (`+1BB11`: kind 4, its +2Fh)
  is taken into the party (not ported) instead.
- A Lich (race 17h), as races 16h and 0Eh, casts its own spell as it is made (`+1A745`, `+1A7E9`): `status_add`
  (flag 80h, BX 1, CX 1, 2 or 3 by race, DX 1, BP FFFBh: "Lich is Regenerating"; `+2ED57` sets `interface_state`
  80h, so the interface is drawn again), the new status record's +0Eh 1 (2 for 17h). Its step (`+2F01B`, a creature's
  record with flags 80h): a harm lowers its most too; the health moved, kept at its most (signed) when raised, not
  counted by `+2F07B`; then `+2F0E8` (`+2B0B0`), whose death ends the step.
- A creature's loot (`+2509F`): the gold, a weapon or armour (from level 4), a magic item (`+25164`: 20 tries) and,
  from level 8, `+250F0`: up to 20 tries of a magic weapon (`+20262`) or armour (`+2028E`) of level 16 (the
  creature's level + 1 worked out and 16 put over it), its flags | 2, until one the class can use; `class_may_use`
  (`+190B2`) has tables of the 18 player classes in segment 3276h (3C25h, 3C71h, 3CA4h): a monster's class reads past
  them, a Lich's 13h the word 01FFh, a "list" in the general spells' records as the run holds them (quirk
  `carried_item_class_past_table`; the port reads segment 3276h through its own records).
- The player's blow (`+2AA10`): the immunities on record 0 (`+2ACA8` races 11h to 13h: the weapon's flags bit 0 and
  a material at least the race less 0Eh; `+2ACEB` from 14h: the bit and a material at least DS:829F's by the race
  less 14h, 5 4 4 5, race 16h a material 2 too), else a miss's sound; with no weapon in hand SI is FFFFh and they
  read DS:000D and DS:000F, the run-time library's banner, 'o' and 'k' (quirk `fists_hit_immune`: bare hands strike
  them all). A critical blow's multiplier (`+2B262`) says "Critical strike..." (`+2972C`: DS:7C10, 15 passes). The
  blow wears the defender's armour at the place (`+2AE7E`, `+2AB8C`; a creature's item doesn't break).
- The player's damage (`+2AEB5`, 2026-12-10): the worn weapon's range (+4, +5) or the fists' (DS:8270's second pair;
  gauntlets, an equipped item of category 1 and class 0 by `+18D89`, the pair by their hand), the roll; with a weapon
  the race's bonus (`+1532D`); the damage bonus; times the multiplier (`+2B262`: a class with 40h, 1 to 3 by the
  class, a weapon of 3276:6CC0's three kinds left at 1 but for class 4Dh; three times at a percentage below the class's
  times the level, with the message); unless bashing, class 0Eh's more (`+2AF35`); with a weapon its wear (`+2AB8C`,
  by `creatures::item_wear`; at 0, or past C350h, broken: `+2AC2B`, `Arena::item_breaks` after the swing), without
  one the fists hurt when bashing. Class 0Eh's blow adds the level + 1 to the damage's low byte (quirk
  `class_blow_byte_add`) against a person or a monster not of DS:8298's seven races, tested against the damage's low
  byte (quirk `class_blow_race_from_damage`); whether the defender is a monster it reads at its record's offset in the
  creatures' segment + 40Dh through DS, the data segment (quirk `class_blow_flags_misread`: record 2's place is
  actors[14]'s look and flags; records 3 to 5's, DS:1067, 1485 and 18A3, the port keeps none of: unported). Sessions
  from `dungeon`'s tick 441, by edits (the shortsword the player carries worn, the rat's health 40 or 3000): `weapon`
  (four blows, the sword 300 to 297), `weaponcritical` (the level 40: "Critical strike..." at tick 21), `weaponclass`
  (class 0Eh at level 250: the switches of `class_blow_byte_add` at tick 27 and `class_blow_flags_misread` at 39),
  `weaponclassraces` (the unused actors[14]'s flags 4010h, so the rat is a monster to the blow: the switch of
  `class_blow_race_from_damage` at tick 39); each matches whole.
- The artifacts' blow (`+2B2EC`, 2026-12-10; `attack.rs` `artifact_blow`), after the defender's armour wore: Auriel's
  Bow (85h) worn triples the damage; else Volendrung (88h) worn triples it too and, unless the defender is a person of
  class 11h (its +5, flags without 1000h), rolls a percentage (`+16EAE`) against DS:0208, the player's own record's
  +64h (element 4's chance), read through the data segment after the defender's class and flags were read through the
  creatures' segment (quirk `volendrung_chance_from_player`: the defender's chance never taken); below it, the
  defender paralyzed (`status_add` 40h, 10 minutes) and Volendrung's condition less 800, broken at none or less
  (`+2AC2B`). Sessions `volendrung` (the rat's own +64h 0 by an edit, so the switch shows at tick 21) and
  `volendrungbreak` (its condition 800: the first paralysis breaks it) match whole.
- An artifact broken by a blow (`+2AC30`): 1F8h's text ("There is a sudden, blinding flash and your Volendrung
  vanishes from your sight.") in a message box (`+1BCAC` with AX 0) in the font current, which `+2AC30` doesn't set:
  in the world DS:102C's (DS:B036, made current by `+09AE6`: interface_redraw leaves it at `+04E72`, the cell's
  message at `+00550`); from the U list DS:102E's. The box goes over the view as the pass drew it, the weapon's
  picture included (`Drawn::Weapon` before it), dissolved in and out. A plain weapon broken (`weaponbreak`: the
  shortsword at condition 1): "Your Shortsword is broken." in the status line, the fists after (weapon_type 9).
- An arrow's blow (`+2A258`: `+03B6D`, the swing's) wears and breaks the bow (`+2AC2B`) and captures a job's person
  (`+2B1ED`) within the missiles' step, before the pass draws its view: a box it shows (a capture's words, an artifact
  bow's flash) goes over the buffer and the screen as the last pass left them, the view, weapon and compass of that
  pass (`Drawn::ViewNext` marks a pass whose actors' or missiles' step showed one; an artifact a creature's blow breaks,
  `broken_item`, is the same). The blow's sounds so far come before the box. Sessions from `dungeon`'s tick 441,
  `bowbreak` (the shortsword a long bow at condition 1: "Your Long Bow is broken.", weapon_type 9 after), and from
  `capturelast`'s tick 13, `arrowcapture` (capture's scenario, the player's one item a long bow: the sensed one's box
  answered by a click, as the space comes before it opens; the first arrow that strikes captures, the job's flags 60h
  at tick 18); each matches whole.
- Gauntlets (`gauntlets`): without a weapon, the first worn item of kind 1 and category 0 (`+18D89`) picks DS:8270's
  pair by its hand (hand 0: 3 to 4; the fists' 2 to 3). Class CBh's blow (`weaponclasscb`, level 40): 3 times the
  level's chance, every blow critical. Class 4Dh (`weaponclass4d`, a dagger, level 40): its chance multiplies CX after
  `+1921E`, which doesn't keep it there (`+2B28F`; `+2B2A5`'s path pushes it): the loop's count left, 3 less the
  kind's place in 3276:6CC0 (01h, 10h, 11h), so 9%, 6% or 3% whatever the level (quirk `class_4d_chance_from_loop`,
  shown at tick 6). Each session matches whole.
- Session `palaceslay` (from `palacelast`'s end; by edits two cells north of the Lich at (38, 26) facing it, the
  player's health 500, the woken Lich's health 1 at tick 5 (its record 0's +59h, as the image's address
  ACD.EXE+6A3B9 the mapping knows); a step and eight swings) matches whole (129 ticks): the Lich slain by bare
  hands (its regeneration had it at 8), the job's flags 7C60h. At tick 55 the Lich throws its spell: the missile is
  listed as it is thrown (`+0FDEA` from `+0A93E`, `+0BFC0`: its column's list at the Lich's cell, row 1Ch), then
  the Lich (`+0FE58`), then the missile again as it flies (row 1Bh); a node keeps the cell it was listed at and the
  renderer reads the record as it is when it draws (`+0C0CE`, `+0C0F1`), so the Lich covers the first drawing. The
  port had made the first listing's cell the missile's own after its flight (the same as the second); a listing now
  keeps its cell. (The sprites' rows are made at DS:929E, the same bytes as `collision_grid`, by `+07A2B` for each
  picture: `rrc show ... --asm --session S --tick N` reads them from the run, Rrecreate D239.)

## A palace's job done (2026-11-29; roadmap phase 10)

- The ruler clicked again with the slay job taken and slain (flags 7C60h): `+1A8D9` finds it (state 1, +24h the
  location's id, the palace's door AAAAh against +10h, its flags & 20h) and `+1A981` does it: flags | 20h, the reward
  (+18h, 4000) to the gold; a job without the flags' 100h (another town's: a palace's) copied, 34h bytes from its
  record (a tavern's runs on into the next and into the palaces'), to DS:0F3E (`job_done_record`) and DS:8A56
  (`job_done_kept`) 1, both mapped; its text by its kind (DS:6D99); its state 0; the experience (the level + 1) ×
  500. `+1A9F9` shows the text (`+1B5D6`, a message box) centred on the view's clip in a palace (the port's
  `job_message_in`). From then on `+2EAA3` gives the codes DS:0F3E's record while DS:8A56 is 1 and its state has bit 0
  (the copy keeps 1), but within `+1A9F9`, `+1B228` and `+1B339`, which zero DS:8A56 while they run; `%en` and `%nt`
  outside their buildings draw one of the town's with DS:8A56 1 (noted not ported).
- Session `palacedone` (from `palaceoffer`'s end, before the ruler; the job's flags by an edit those `palaceslay`
  left, 7C60h; the ruler clicked, held 300 ms: a click shorter than a poll's span is missed by both, its release never
  counted; the box answered) matches whole (21 ticks): "Even before you arrived, I heard from the peasants outside
  the city-state that Balthelor the great Lich was dead...", 4000 gold.

## A palace's job of kind 0: delivered to another town (2026-11-29; `core/src/jobs.rs`, `core/src/codes.rs`)

- `+1ADF7`: its kind (`+1B4B0`); +2Eh the faction it goes to (`+1AE19`: DS:6CE8's thresholds 1 2 6 8 10 12 15 20, a
  draw below the last, `+1B597`); `+1AE51`; +6 what is delivered (`+1AFC3`: DS:6CE2's 5 9 12 18 20); its last minute
  (`+1B570`, not doubled); +22h the faction against it (`+1AFD2`: DS:6DB0's three bytes of +2Eh, the one a draw below
  20 picks against DS:6DA4's 12 17 20, DS:6DA7's 6 12 16 18 20 for 7, `+1AE28`); the reward (`+1AFF2`: a draw from
  (+6 + 1) × 100 to that and (+6 + 2) × 25, × (the level + 1), × 140h in a city, E6h in a town, C0h in a village,
  / 256, 16 bits each).
- `+1AE51`: +24h another place of the province (`+123FF`: a draw below 32 with the province above, again while it is
  the location's id); `+15803` with it, which for another place than the location's makes its record (`+154C4`,
  clearing the town's grid for that place's reserved cells) and its lists in buffers `+1AE51` allocated (280h bytes:
  taverns at DS:1AB5, count DS:1387; stores DS:1008, DS:138B; temples DS:1004, DS:1389), its grid made in the town's
  (DS:486B) and the doors scanned in the map in memory (the level's); all but the grid put back (quirk
  `job_other_town_grid_left`: the current town's next lists, `+157FF` without `+154C4`, keep its reserved cells).
  Then +29h 1 when a percent draw is at most (the level + 1) × 5; where it goes by a draw below 25 against DS:6CF1's
  pairs (5: the guild, 10: a temple, 16: a store, 23: a tavern, 25: 6); the guild and 6, +14h the seed's high word
  and 1; else an entry of the other place's list drawn (a store not of DS:6D67's kinds 0 1 2 8 15 18 19 unless all
  are), +14h the entry with its index in the low word.
- The codes of its offer and its log: `%mi` (+6th of 3276:4A3B), `%tg` (+2Eh's faction, `+2EBB3`: 3276:7615's, 7
  3276:72FB's "%qf"), `%tc` (+24h's name, `+12130`, as `%qc` +25h's), `%du` and `%ti` (one handler, `+2DFAA`: the
  last minute less the time, over 1440). `%o` and `%tg` then write a dword at [1248h] with DS and SI as `+2EBB3`
  left them (quirk `faction_codes_write_segment_3276`: 3276:1248, general spell 55's record, and `%o`'s sum read from
  the faction's name), where `%qf` (`+2E5CF`, not ported) reads DS:1248, which nothing else writes.
- Session `palacedeliver` (`palaceoffer` with its Travel 165 ms, 3 BIOS counts, earlier: the seed 83E86h, a kind 0
  job: Ulandra's writ to The Mages Guild of Southpoint) matches whole and shows both switches.
- Kind 3 (`+1B03E`, an escort to another town): its kind; `+1B059`: +28h 1 when a percent draw is 30 or more, the
  level's row of DS:6CFB (15 9 4 0: the first it is at least) and a draw below 3 in it, +26h DS:6CFF's value there
  (10 9 8, 8 7 6, 6 5 4, 3 2 1), +6 (a word) and +27h the place twice and +28h; its faction, place and building as
  kind 0's (`+1AE12`); its last minute (`+1B570`); +22h (`+1AFD2`); its reward (`+1B0A0`: the days, the last
  minute less the time over 1440 (`+1B504`), × +26h × (the level + 1)). Southpoint's day's jobs make one in
  `palacegoes`; its offer and the escort itself are not ported.
- Session `palaceescort` (`palaceoffer` with its Travel 110 ms, 2 BIOS counts, earlier: a kind 3 job at Eldenroot,
  offered by the queen and taken: `+1AB9E`, the escorted's portrait into the party as a tavern's escort, `+15169`,
  DS:0F72's record either list's) matches whole.
- Kinds 1, 4 and 5 (2, 6 and 1 BIOS counts after `palaceoffer`'s Travel): 1 (`+1B20D`, an item fetched) is kind 0's
  steps with its journey's days doubled; 4 (`+1B131`, someone captured): +2Fh a draw below 18 and 18h (a class),
  `+1B100` (where it goes 7; +31h a draw below 8; +32h 1 when bit 1 of the seed after it is clear), its last minute
  doubled to the place +24h names then (the next), its faction, its reward ((the place's kind + 3) × 10 × (the level
  + 1), `+1B165`), +30h DS:6D0C's by a draw below 14 (`+1B0ED`), +24h the location's id; 5 (`+1B0C6`, someone rescued):
  `+1B059`'s values as an escort's, `+1B100`, its faction, its last minute doubled, +22h, +30h, the reward as an
  escort's, +24h the location's id. Their offers' codes: `%at` (3276:730F's text by (where it goes − 7) × 2 + +31h),
  `%ta` and `%tan` (DS:6D49, the dungeon's name the offer made, cut at 19 letters: `+27BFF` puts the NUL in the
  buffer itself), `%tt` (DS:2A62's class by +2Fh − 18h), `%tl` of a palace (`+2E9EE`: "the Palace" or 3276:730F's
  sixth by a kind misread from DS:0F76, quirk `job_place_palace_kind_misread`) and of a dungeon (`+2EA11`: "%dnl ").
  Sessions `palacerescue`, `palacefetch` (which shows the quirk) and `palacecapture` match whole.
- A town entered (`+046D8`, after the day's jobs and the song, whatever `player_flags`): each palace's job taken
  whose +24h is the location's id, by where it goes: a tavern, a temple or a store found in the town's list by its
  pair (+16h against an entry's +2), +14h's word its cell; with none found +14h the list's first entry whole (the
  last `ebx` the loop loaded before it); the guild, +14h's word the guild's door (DS:138D); 6, AAAAh.
- Sessions `palacegoes` (from `palacedeliver`'s end: out of the palace by its door, the world map to Southpoint at
  (432, 171), Travel, the arrival's box answered and the city entered by night; Shift M waits for the city to load)
  and `palaceguild` (the next day's 10:00 by an edit, a cell west of the guild's door (73, 54) facing it, the door
  held 300 ms, the entry's box answered) match whole.
- Session `palacedelivered` (from `palaceguild`'s end: two cells from the guild's keeper, 802Ch at (11, 11), his
  click held 300 ms: the guild's set-up runs the jobs done here, `+1A8D9` against the door entered, DS:0FD2 its low
  byte halved, 3649h, and `+1A981` does the kind 0 job: its reward and its text in a box, dissolved in and out;
  the menu then left with E) matches whole. The box's first dissolve step was caught by no refresh of the
  original's (its retrace wait, `+06BDE`, began inside a retrace): Rrecreate D240 finds such a picture between two.

## A palace's job ended (2026-11-29; roadmap phase 10, `core/src/days.rs`, `core/src/jobs.rs`)

- Each hour (`+01622`), `+1B228` (DS:8A56 0 while it runs) takes the palaces' jobs taken (state 1) by their kind
  (DS:1244): a 3 (an escort) within the day before its last minute (+0Ch) gets 1Ah and is ended, and past it 19h,
  once (flags | 1), and is kept: the wrong way round, 19h being TEMPLATE's #0025 ("I am supposed to be in %tc with
  %tg tomorrow...") and 1Ah #0026 (the companion leaves you; quirk `palace_escort_warning_inverted`, `+1B26E`'s
  `jae`; the template keys are decimal); a 4 from a day after it, a 5 and a 1 from it: done (flags & 20h) 1Bh, 1Dh, 1Eh, and ended
  either way; a 6 slain is kept, unslain from its minute ended without a message, as are the rest (0, 2, 7). The
  messages (`+1B5DB`: DS:137A the key, DS:137E 32h, `+1BCB4` with AX 2, a message box in DS:102C's font; with
  `player_state` & 20h DS:1038's tiles and colour EEh) are noted not ported. 1B2D7h to 1B2E1h is code nothing
  reaches.
- `+1B3A5` ends one: kinds 3 to 5 their companion out of the party (`+1B5B4`); the state 3; an ending in DS:0A7E
  (`palace_job_endings`, now mapped and saved: SAVEENGN's 08DAh), the first entry whose kind byte is FFh: the kind,
  the place's id (+25h), the minute 100 days on (+23280h). With none free the last seven are moved down and the new
  one written 6 bytes below where the move ended, over the seventh (quirk `job_endings_full_seventh`). Nothing frees
  an entry: the program has no other reference to DS:0A7E or 0A84h; `+1B42E` (the day's, from `+1AD5F`'s clearing)
  clears the job of each entry whose minute has come (`+1B466`: its place, state 3, its kind; FFFFh any) and leaves
  the entry (quirk `job_endings_never_freed`). Then DS:1244 the place's province (+25h >> 5), its record read
  (`+14758`), the place's (& 1Fh) +18h one less (the byte `+154C4` takes as the location's visibility), and the
  record written back (`+27C61`) into CITYDATA.<save_slot>. The record is left read (quirk
  `job_ended_province_record_left`, below).
- The hour's messages (`+1B5DB`, DS:137E 32h): DS:137A the key, its template's text (`+1BCB4` with AX 2, lines of
  50) in a message box in DS:102C's font, colour 60h; with `player_state` & 20h (a journey) DS:1038's tiles and
  colour EEh. Its codes read DS:0F72's record, the job dealt with last; the port gives them the job the check is at.
  Session `escortleaves` (from `palaceescort`'s end, the clock by an edit a minute before an hour within the
  escort's last day: 1Ah, "...leaves you, heading...", and the job ended, its portrait out of the party) matches
  whole and shows `palace_escort_warning_inverted`.
- The ruler then (`+1A9F9`, before the queue): a job of the place ended (`+1B466` with FFFFh, DS:0A4C) gets its text,
  10h + its kind (`+1B5D6`), DS:0F72 it and `random_seed` its +1Eh while it is drawn, put back after; nothing more.
- Session `palaceend` (from `palaceoffer`'s end, the clock by an edit a minute before the slay job's last minute,
  484559: the hour ends it, flags 7CC0h, an ending at DS:0A7E, Eldenroot's +18h one less in CITYDATA.64; the ruler
  clicked at 920 s, its text 16h, TEMPLATE's #0022, in a box between ticks 54 and 55, answered) matches whole: fields,
  frames, 124 pictures between ticks, sound and the files written. `palacefull`, the same with the eight endings used
  by an edit, matches whole too and shows `job_endings_full_seventh` (tick 8: the eighth entry kept, the new one at the
  seventh). `job_endings_never_freed` and `job_ended_province_record_left` wait for a session: a town entered on a
  new day past an ending's minute, and a job ended while the player is in another province.

## The province's record read last (DS:191E; 2026-11-29)

- `+14758` (and its far entry `+14754`) reads CITYDATA.<save_slot>'s record of a province (4CCh bytes) into DS:1429
  and keeps the province in DS:191E (`province_loaded`, mapped). The program calls it 21 times (near calls 12136h,
  12424h, 124B3h, 149F9h, 14AC8h, 1554Dh, 1582Fh, 1AABBh, 1AADDh, 1B40Eh, 1B539h; far 242B5h, 242C7h, 263DDh,
  270FDh, 2754Bh, 2781Bh, 27B92h, 27C4Ch, 2DD6Bh): the location's province mostly, but `%qc` (`+12130`) the job's
  place's, a journey (`+147A9`: the destination's, the location's, then `+14970` each pixel's: the record read last
  looked at first, else the nine in turn), the world map the province shown (DS:47E1: `+270E6` as it opens, after
  the destination's message at 27546h), and a palace's job ended its town's; `+1AAAD` (the ruler's offer) and
  `+27B7A` (a dungeon named or marked) read the location's back, `+242AE` (after a save) and `+263DD` (a load) read
  it last.
- Read without being read first: `%rcn`'s city (`+2E6E7`: a word & 7, its name) and `%cn2`'s nearest place
  (`+12388`: the location's x and y against DS:1429's places of its kind), and the world map's rounds of a province
  (DS:1429 as `+270E6` left it). The port reads `province_loaded`'s record there, and sets it where the original reads one.
- `%cn2` (`+2DD43`): `+12388` returns the location's province × 32 + the nearest's place, and `+2DD64` clears its
  high byte before dividing by 32: in the Imperial Province (8) the name and place (DS:8A52, 8A54) are province 0's
  (quirk `nearest_place_imperial_as_province_0`).

## The codes' job (DS:0F72; 2026-11-30, `core/src/jobs.rs`)

- `+2EAA3` gives a text's codes their job's record: DS:0F3E's (the kept one) while DS:8A56 is 1 and its state has
  bit 0, else DS:0F72's, a word holding a data segment offset (`jobs.record`, mapped; saved in SAVEENGN at 0DCEh;
  0DCAh, the first tavern's record, in the image). The program writes it at eight places only (searched for 0F72h):
  a job made (`+1ACF2` a palace's, `+1AD41` each tavern's), a tavern's offer queued (`+1A8A8`), the queue's next
  taken (`+1AA66`), a palace's job ended (`+1AA18`), a quest's encounter tried (`+1A08B`), each palace job looked at
  as a dungeon's last level is entered (`+1B91F`: the fourth's, 0F0Ah, when none is its), and a rumor's job
  (`+200B2`). Reading it: `+2EAA3`, `+1FC7C` (a rumor's gender), `+2E053` and `+2E434` (taverns' names), and
  `+2E9F0` (DS:0F72's address, the kind misread from DS:0F76).
- An hour's message of a job (`+1B5DB`, DS:8A56 0 within `+1B228`) takes DS:0F72's record, the job dealt with last,
  not the one whose hour it is (quirk `hour_job_message_last_record`): with two jobs taken, or after a quest
  dungeon's last level, it names another job's places and days.

- A citizen's Rumor Type answered (`+1FBD7`): while the job done elsewhere kept at DS:0F3E has a state, its rumor
  by its kind (0 A8h, 1 A2h, else A1h + it), whatever was chosen; each talk text (`+1FCBD`: the greeting's, where
  is's, the rumors') then clears DS:0F3E (`+1FCEB`, 34h bytes), told or not. The port had read the kept job's flags
  from the carried engine bytes, which the modeled `jobs.done` leaves as they were: `rumorkept` (as `rumors`, the
  slay job kept by an edit) matches whole.
- A tavern's Rumors (`+1FD37`), General by the parity: even, the kept job's rumor A1h + its kind (whatever its kind:
  no A8h or A2h as a citizen's), then DS:0F3E cleared (`+1FDA3`); none kept, B9h. And `+1A9F9` keeps DS:8A56 and
  makes it 0 while it runs (an offer's box waits with it 0), putting it back at its end (`+1AC95`): the tavern's runs
  and the ruler's keep it (`Tavern::kept_done`, `Ruler::kept_done`). `tavernkept` (as `tavernrumor`, the slay job kept
  by an edit) matches whole.

- A dungeon's way out walked into (`wall_hit`'s `+04563`, the world map): `collide` (+0F478) stops testing its
  three candidates on `world_flags` & 80h alone, so after the map closes without a journey the step's next candidate
  is tested, and one into the way out again opens the map again (`questvision4`'s tick 7: the first Esc closes it,
  the map is there again; the second closes it for good). The port counts the candidates that walked into it
  (`Collider::leaves`), keeps the player where it was until the last map has closed (`Rest::leaves`), and reopens
  the map for each. Closed without a journey, `+045A9` reads the level back (`+0A6B5`); with one, `+04586` too, the
  screen cleared after it (its pictures left out by the port).

## The artifacts (2026-11-30; roadmap phase 10, `core/src/artifacts.rs`)

- A citizen's General rumor whose percent draw is at most twice the level and one (20 at most) goes to `+1FDE3`: an
  artifact set up (`+1E6DA`), else 9Fh. `+1E6DA`: none while an item of a kind from 80h is held (`+1E72A`) or with
  DS:0FE6 & 4; DS:0FE6 0; an artifact drawn (`+1E7BF`: draws below 16 against DS:0FE7's found bits, 50 at most,
  after 50 found ones the bits cleared and one more; one of a kind from 89h, or whose item the class can use,
  `+195C3`; DS:0FDD it, its bit set); none where its province (DS:7883) is the location's (`+1E741`, after DS:0FDD
  and its bit are set); its contact a tavern of the town's (DS:0FDE, the taverns' entry, `+1E7A1`); DS:0FE3 its
  province, DS:0FE5 another drawn below 8, DS:0FE4 FFh (`+1E75B`); DS:0FE6 | 2, DS:0FEE 30 × the artifact + 500
  (`+1E780`); DS:0FE9 the minute, DS:0FED a draw of 2 to 7 (`+1E881`). Then CCh + the artifact's text with DS:0AB2
  0 (`%nt` the contact's tavern, DS:0FE0's), DS:8A52 and 8A54 its cell; then FFh. ASK ABOUT again, the kept job
  not cleared (`+1FCF8`).
- The state is the player's block's DS:0FDD to 0FEF, carried bytes (DS:0FE2 to 0FE5 `made.quest_places`, mapped).
- `artifactrumor` (as `rumors` with R a timer count earlier: the draw 2 for a level 0's 2) matches whole: Phynaster's
  ring, its contact in the Unfortunate Pit.
- The contact (`+1E817`, at the tavern's keeper's set-up, `+1D958`): unless `player_state` & 4000h, DS:0FE6 & 4, or
  not & 2, or the door (DS:0FD2, its low byte halved) not the contact's tavern's (DS:0FDE): DS:0AB2 FFh, nothing.
  Else DS:0AB2 0; the days left (`+1E937`: DS:0FED less the days since DS:0FE9) none or fewer: DS:0FE6 & F1h (the
  errand over), DS:0AB2 FFh. Else (`+1E898`) with DS:0FE6 & 1 (the haggle's bit: a keeper countered) `+1E959` (the
  days left in DS:7880, a picture, the text in the bar and an editor: a riddle?), else the haggle (`+19960` with DH 5,
  6 with DS:0FE6 & 8: the price DS:0FEE, BX 1Eh, CX 28h, SI the mood); a deal: DS:0FE6 | 8 | 4 and `+1E8EF` (1F6h's
  text, "%amn" filled, the dungeon named and marked in DS:0FE3's province, `+26F7:0C0A` with 1 then 4: DS:0FE2 its
  number); none: DS:0FE6 | 8.
- The contact's haggle (kinds 5 and 6, `artfact1.dat` and `artfact2.dat`): its texts (`+19D3D`) the artifact × 15 + 3
  × the situation + a draw below 3 but for situation 1, filled by the template codes (`%an` the contact's name,
  `+12147` on DS:0FDE's dword turned left 3, a man of the province's race; `%oap` and `%nap` DS:0FEE; `%dit` the days
  left, unsigned), broken into lines of 60; the bar's pages (`+16794`, `+167C8`: 3 lines a page, "...More" and a
  click between, `page_wait`; the last page's row with DS:13D3 1, a click with 0, which no sync point marks).
  REJECT (`+19BFB`): with counters made DS:0FE6 | 1 and his price kept (`+19D24`), else & FEh; his farewell
  (situation 3), `negotbut.img` again, then `+1E875` and the tavern's jobs. `artifacttavern` (the tavern entered)
  and `artifactcontact` (the keeper clicked: the offer's three pages, REJECT, the farewell, then the job offered there)
  match whole. ACCEPT (`+19C97`): with less gold than the price, DS:198C in the bar, a counter counted (DS:65A2 1) and
  kept (`+19D24`), then `+1E875`; else the price paid, the deal (situation 1, its first text) in pages, the last a
  click, `negotbut.img` again, then `+1E8EF`: 1F6h's text into the logbook (lines of 60: `%art` DS:1CE4's DS:0FDD-th,
  `%amn` the dungeon's name, `%mpr` DS:2F06's DS:0FE3-th), `%amn` (`+2DC19`: on DS:0FDE's dword plus the minutes a
  word & 7, 3276:730F's that many-th, " of " and a name of race 9 on the same seed) named as a dungeon of DS:0FE3's
  province (DS:0FE2 its number) and marked on its map; then `+1E875` and the tavern's jobs. `artifactaccept` (as
  `artifactcontact` with 2000 gold: ACCEPT, the deal's six pages, the Mines of Griprock in Summurset Isle, then the
  job offered there refused and the next offered) matches whole, the logbook too; `artifactpoor` (152 gold to 860:
  "You don't have enough money." in the bar till a click, then the tavern's job's teller, its offer refused, the next)
  too, leaving DS:0FE6's bit 0 set.
- COUNTER for kinds 5 and 6 (`+19A29`, as a store's: the editor, the offer weighed by the haggle's terms) differs
  where the texts are the contact's (`+19D3D` from his file, in the bar's pages): insulted (`+19F0F`, situation 2,
  its last page a click, `negotbut.img`) and asked again; his counter (`+19BDA`: DS:0FEE his price; `+19EB5`:
  DS:0FE6 | 1, situation 4 in pages, the row; YES as ACCEPT, NO asked again, CANCEL as REJECT); an offer taken
  (`+19C22`: DS:0FEE it, then as ACCEPT, the gold, the deal); none typed `+19D02` (nothing kept), then `+1E875`. His
  patience gone (`+19BF8`): his farewell (`+19F16`), then `+19BFB`, which for kinds 5 and 6 keeps his counter
  (`+19D24`) and runs the farewell again: a second text drawn and a second click (quirk `contact_gives_up_twice`).
  `artifactcounter` (100 insulted, 700 countered at 780, ACCEPT, the deal) and `artifactgiveup` (1 eight times: seven
  insults, then the farewell twice) match whole; with the quirk fixed `artifactgiveup` differs at tick 65 in the
  seed.
- The contact met again with DS:0FE6 & 1 (`+1E959`, no haggle): the days left into DS:7880 (nothing reads it: the
  one instruction that names it is this write), the EMS page DS:1032 mapped (`+05C86`) and `artfact2.dat` (DS:7873)
  read whole into the EMS frame (DS:9030, E000h, at 0); `yesno.img`; `+1EA45` situation 0 (as `+19D3D`'s text, from
  that file) in the bar's pages, the last the row YES NO CANCEL. YES: with the price (DS:0FEE) paid, situation 1 in
  pages, its last a click, then (back in `+1E817`) DS:0FE6 | 8 | 4 and `+1E8EF`'s dungeon; too little, DS:198C in the
  bar till a click. NO: `+1EA1D`, situation 3 in pages, its last a click. CANCEL: nothing. Then `+1E875` and the
  tavern's jobs. The draw in `+1EA45` runs with DS the file's segment (quirk `contact_again_draw_astray`):
  random_word reads the pool's fields from the file's bytes at 91EEh ("e.\nHe "), so it takes the word at 480A:2E65
  (DS:E385 with the program at 1118h as in Clockwork's runs: a table's 0201h, 0 below 3; the next draw the word after,
  0000h), adds 2 to the file's 91EEh and takes 1 from its 91F2h (text 228, artifact 15's deal, shows "g." and "Hd");
  the game's seed and pool untouched. Its path for no days left (`+1EA0B`) would pop `+1E898`'s return address and
  map that as an EMS page, but `+1E817` asks the same days first, so it never runs: it changes nothing the game does.
  `artifactagain` (from `artifactpoor`'s end: the keeper clicked again, NO, the farewell, the tavern's menu) and
  `artifactagainpaid` (2000 gold by an edit: YES, the deal's five pages, the Hole of Skouhath marked) match whole;
  with the quirk fixed `artifactagain` differs at tick 14 in the seed.
- Every keeper's counter (`+19EB5`) sets DS:0FE6's bit 0, the contact's (quirk `store_counter_marks_contact`).
- The map's dungeon (DS:0FE2, DS:0FE3): reached by the world map as a lair is (`artifactmap`: from the contact's
  tavern by edits before its door, out, Shift M, Summurset Isle's region, the Hole of Skouhoth at (176, 128),
  Travel), its 4 levels made (`+23814`), each level's way down 1C1Ch (`artifactmapdown`: by edits a cell south of
  each, Up held). On the last level `+237D0` (in `location_type` 3, the level the header's +19 less one, the
  location the map's or the artifact's) runs `+23851`: the targets' last taken (DS:C765 less one, DS:C6E5's word),
  the INF's eighth flat kind (DS:C93B, a chest's) put on its cell as 80xxh, and DS:0FEE (the price before) the cell's
  byte place (y × 256 + x × 2). A chest clicked (`+299D5`) asks `+23873` first: in `location_type` 3 with its place
  DS:0FEE's, DS:102C's font made current; in the map's dungeon the chest's word 0 (`+239E5`), `+1EA80` (1F4h's text
  in a message box: "You have found the map that leads to %art, somewhere in the province of %apr..."; "%adn" (on
  DS:0FDE turned left 4 a word & 7 of 3276:730F's, " of ", a race 9 name on it turned right 4) named in DS:0FE5's
  province, DS:0FE4 its number, marked; 1F7h's entry in the logbook), DS:0FE3 FFh; in the artifact's dungeon
  (`+238CB`) the artifact: the one whose kind is 8Eh (the Oghma Infinium, artifact 1) is read: the chest's word 0,
  1FAh's text in a box, DS:0FDD 8Eh and `+12974` (the level's screen, 50 points to spend: DS:12AE 1, no fanfare), then
  DS:0FE5 FFh, DS:0FE6 & FBh, DS:0FDD 0. `+12974`'s bonus loop draws CX times, and `+238F4` doesn't set CX: it is
  what the box's last `update_mouse` left, the driver's handler's halved x (`+09012`, before the bounds), so the
  generator is drawn as many times as the pointer's x as the box was answered, 65536 at x 0 (quirk
  `artifact_level_draws_by_pointer`; the port keeps the handler's CX, `Mouse::driver_cx`). The pass stops for the
  screen (`Modal::LevelUp`, the rest after the pick); the view it drew had the chest, so the scene's changed cells
  are kept at the stop as at the pass's end. Else with
  no free slot of the first 40 (+0Eh & 40h) "Your inventory is full." (DS:19DE) in DS:1026's font and the chest stays;
  else the chest's word 0 (`+239E5`), `+1EAD8` (1F5h's text in a box; the artifact's item made by `+1EB31` from
  DS:78C3's kind & 7Fh: to 83h a plain piece of armour of DS:36DD's type (`+201C9` with the piece asked: `+202C6`
  draws a material of 3 and drops it for DS:101E's, 0 from the start-up on, so plate, quirk `carried_armour_plate`;
  the piece at level 20, which every type reaches) and to 88h a weapon of its type (`+201F2` at level 20; one whose
  level is above 20 would loop for ever, none is), each with DS:36ED's material at +10h; to 8Ch a ring or other magic
  item by `+1D188`'s maker with DS:36DD's type, flags & CFh, +10h FFh, a ring's +4 DS:7870's; else a plain one (flags
  | 48h); then flags | 1,
  +12h FFh, +11h DS:78B3's, the kind, the price 100000 (the coffer's 25000); DS:13C8 left the index; put in the free
  slot and sorted; DS:0FDD to 0FEF cleared but DS:0FE7's word, which gets the artifact's bit) and DS:0FE5 FFh.
  `artifactmapchest` (by edits a cell south of the chest at (47, 16)) matches whole, the logbook and CITYDATA too.
- The errand's end, as sessions (each by edits before a way up or down, facing it): `artifactout` (up the Hole of
  Skouhoth's levels by the ways down `artifactmapdown` took, out of level 0 at (10, 10): a quest dungeon left opens
  the world map, `+04563`), `artifactjourney` (from its tick 24: out, Morrowind's region (480, 60), the Labyrinth of
  Skous at (148, 74) on its map, Travel, the arrival into its level 0), `artifactlabdown` (its ways down: (42, 10),
  (10, 10), (42, 10), as the Hole's; the chest at (48, 12), DS:0FEE 0C60h) and `artifactfound` (the chest clicked:
  the Ring of Phynaster, artifact 12, made, the errand cleared, bit 12 found) match whole; so do `artifactarmour`,
  `artifactshield` and `artifactweapon` (artifacts 0, 5 and 8 by an edit of DS:0FDD: a cuirass, a shield, a weapon),
  and `artifactlevel` (artifact 1: the Oghma Infinium read, its screen's 50 points spent, Done).
- An artifact used (U, `+2576D`; its list's names at most 13h characters each, `+25ACD`): kind 8Dh, King Orgnum's
  Coffer (`+2393A`), and 8Fh (`+23991`) once a day, their +1 word the day of the year last used (`+239C5`; used
  again, "You have already used that today..." DS:41E8 in a box, DS:102C's font in D4h, `+239A7`). The coffer draws
  10 to 100 gold from its condition (below 0, it breaks: `+2AC2B`, not ported for an artifact), the gold carried, and
  "The magic coffer yields %d gold." in the status line for 15; 8Fh makes the next lock's opening sure
  (`view_click_modes`' third 7D0h). `+1EB31` leaves 8Fh's +1 40h (weighing nothing), so on day 64 a new one is
  refused (quirk `key_artifact_used_on_day_64`). Artifacts of kinds from 8Dh aren't weighed (categories 2 and up),
  so +1 is the day only. `artifactcoffer` and `artifactkey` (artifacts 13 and 11 by an edit) match whole.
- A worn artifact used (`item_magic` +2A4B3, kinds from 80h): its condition less half the spell's cost, `spell_cost_paid`
  8000h, cast at level 20. Every item's cast (`+2A5AE`, the potion's `+2A574`) makes the record's level byte (DS:01AA)
  CL less one (the potion's 0Fh) for the time of `spell_begin`, so the effects on the caster that read it (a
  resistance's time, `+2D217`) have it. `artifactring` (from `artifactfound`'s end: the sheet's equipment page, the
  ring's row clicked twice, worn; U, the ring's spell) matches whole. On the way: a row of the equipment list newly
  selected puts its region back (kept as the page opened, after `equip.img`: (0Ch, 2Fh), 92h by 58h) and draws the
  rows again (`+135E1`); the sheet makes the clip the screen's as it opens (`+25500`) and leaves it so; `+0541E`
  puts what was under the pointer back into the buffer ([A900h]), wherever it was drawn, only the bar's own
  (`+285E9`, `+286AF`) working on the screen, so a list opened with the pointer on the bar leaves it shown; the
  sheet's backdrop tests the actors' cells (`+1787C`: `input_flags` | 20h on one), DS:12D0 besides changing
  nothing.
- An artifact that breaks (`+2AC30`): DS:1AA4 its kind & 7Fh, 1F8h's text (`%arc`, `+2DC97`: DS:35F0's names by kind
  & 7Fh) in a message box by `+1BCAC` (60h, and the font current: `+2AC30` sets none, so used from the U list it is
  DS:102E's, the list's), the item taken out (`+191C9`), the weapon's type again (`+18C56`). `artifactbreak` (the
  coffer's condition made 5 by an edit, used: its draw takes it below 0) matches whole. An artifact broken by a blow
  would take the font current in the actors' pass: noted, not reached. `artifactlabdown` passes
  a person's armour made with `person_material_level_from_list` kept (the level a byte of the level's map: below).
- `+2EB3C` (is today a holiday; else the next one's index and day) past day 158h, when no holiday is left in the
  year, jumps to its end before SI is set: CX 0 and DX the word at the caller's DS:SI. Only `%nhd` (`+2E30E`, the
  next holiday's date from tomorrow) reads DX there: the trie leaves SI at the code's end in the text, which
  `+1BCB4` keeps at [9030h]:1770h, so from day 344 on the date is the word of the data segment at DS:1770 plus that
  place: the province's record read last (DS:1429) from 347h on, a location's name or place (quirk
  `holiday_date_read_astray`; the fix the first holiday of the next year). `rumorholiday` (rumors on day 350, the R
  at the timer's count 306: the General rumor's variant 27, whose `%nhd` reads 8900h there; variants 24 to 26 and 28
  read 0, the first holiday's day too) shows it at tick 52. The per-pass caller (`+049D9`, the
  holiday told) reads only the carry.
- The liquid's pages at a transplant: `+0DEA8` copies the floor's background from the liquid's frames in EMS (contexts
  `liquid_context` (4) to its + 2: a frame at (k / 2) × 10000h + (k & 1) × 7D00h), as `+0DFDB` read them (DS:CD00
  `liquid_file` names the file they hold: +0DFDB reads only another) and `+002F2` recoloured the water at a light step
  outdoors, which nothing keeps. In a dungeon entered from a town they still hold the town's recoloured water, so a
  transplant gives the port the pages as they are (`[[present]] liquid_pages`, `liquid_pages_memory` EMS#1+40000) and
  carries the file (`liquid_pages.read`); the port draws from them until its own pages change (a read or a
  recolouring). `artifactmapdown`'s tick 3 had shown it: 5 pixels of the background at x 319.

## A rescue (a palace's job of kind 5; 2026-11-30, `core/src/jobs.rs`, `core/src/store.rs`)

- On its dungeon's last level (`+1B9C1`): a target drawn on the job's seed and taken (`+1BA3C`); beside it
  (`+1BAC0`: DS:6DF4's eight offsets in turn, the first map word 0; with none it would read on past the
  table, but every target of a job's dungeon has one: `made.rs`'s test over all the pairs of blocks) the one to rescue, the INF's flat kind 11 (12 a woman's) as 80xxh; the job's monster on
  the target (`+1BAA0`). A name made into DS:6DD4 after (`+12147`) changes nothing: nothing reads it.
- A flat clicked outside a town (`+1F569`): of the INF's kind 11 or 12, `+1B844`: the first palace's job of kind 5
  taken whose +14h is the dungeon's number (`+1B89C`, whatever its province: quirk `rescue_found_by_number`), its
  flags | 20h, a portrait for the rescued (`+15169`, as an escort's), DS:6E0A's words ("%oth, a rescuer from %tq
  %fq! Hurry, I must be home in %qc by %da!") filled from DS:0F72's record in a message box; the flat's map word
  0. Else, unless the player's flags2 & 80h, a flat of the INF's kind 14 (DS:C942, `water_flat`) or the next runs
  `+23710`, the boat taken as in the wilderness (`boat_enter`). Elden Grove's second level (ELDEN2.INF: `*ITEM 14`
  `boatqurt.img`, `water_flat` 2Bh) has five boats in its water; session `groveboat` (from `questgrovepiece`'s tick
  20 by edits: the player a cell south of the boat at (57, 61), facing it; the boat clicked) matches whole. (The port
  had looked the kind up in `level_flat_kinds`, which holds the first 14: never a boat.)
- Sessions `rescuelair` (to the crypt: the same place as `palacelair`'s lair, so the same levels), `rescuelast` (its
  last level) and `rescued` (the one to rescue clicked; the player's health 500 by an edit: the job's Vampire kills a
  29, and the death's cinematic follows) match whole.
- A woken creature's loot (`+2509F`), its second roll (`+2522F`, the level + 1 above 3): a coin's toss, a magic item
  (`+1D188` with BL FFh: DS:13C8 FFh) or a potion (`+1D13A`), put in its first free slot (`+25264`). Its `or word
  [17E7h], 2` misses the item's flags (DS:13E8, where `+250F0` and a treasure set bit 1, not identified) by 400h:
  the item comes identified (quirk `loot_item_mark_astray`, shown by `questblackgateitem`; DS:17E7 nothing reads). Where `+1D188` makes none (a
  crystal under level 7: its kind 1's handler `+1CF57` returns CF), `+25264` copies 19 bytes from SI as `+1D188` left
  it, DS:7033: the magic record `+1C86C` cleared (11 bytes, its +5 dword cleared again) and DS:703E's 8, which no code
  names and nothing writes (zeros from the program's load: `rrc watch` over `cell`'s 750 ticks and `guild`). So 19
  zeros go into the first free slot, a new creature's slot 0, already zero: a bug that changes nothing, not
  registered (it was, 2026-11-30, as `loot_item_stale`, read as DS:13DA's item; taken out 2026-12-09). Session
  `lootstale` (from `questblackgateitem`: the flat woken at tick 3 made race 6's, level 4, by `level_creature_flats[5]`,
  and the seed set so that its loot is the second kind's crystal under level 7) reaches it: the original's slot stays
  zero and the port puts none. Its tick 11 (the orc slain, a level gained) starts the fanfare while the orc's sound
  (tick 7's ambient, 2.46 s) plays: `+23CCB` stops that sample (`+10D2E`, the status 2) and starts the fanfare's, both
  at 8000 Hz; Clockwork's log had gone on with the orc's, until Rrecreate D261 made a sample cut off and another
  started two sounds.
- DS:13DA is the record the item makers build in (2026-12-09, `rrc watch` of it over 21 sessions): `+20971` (a weapon)
  and `+20822` (armour, through `+202BB`) clear it and build at SI, DS:13DA but where a purchase builds in its slot
  (`+20CAC`, `+20C9A`: DS:13DA left cleared); `+1CD76` (a magic item) the same (the guild's purchase, `+1CD67`);
  `+1D13A` (a potion). It holds a store's stock's last item tried (`+20C27`, its price DS:1391's 3/4 as that was), a
  creature's loot item and arms, a person's or a guard's last piece worn (`+25418`, `+15312`), a treasure's last item,
  a body's last item named (`+24E4A`), a repair's job named (`+1E2B1`), the class's weapon at the creation (`+1401C`),
  a theft's item, an artifact's (`+1EB31`, `+195C3`). Nothing the port has reads it after its maker; the port keeps
  none of it.

## A capture (a palace's job of kind 4; 2026-11-30, `core/src/attack.rs`, `core/src/jobs.rs`)

- Its last level (`+1B919`) puts the job's monster (+30h) on a target drawn on the job's seed and the one to capture
  (+2Fh, a class: 18h and more) on one drawn on the seed turned left 4.
- Each blow on a creature (`+2B0B0`, alive or not) asks `+2B1B4`: with `player_flags` & 40h, a person (record flags
  without 1000h) below half its most health whose class (& 1Fh, + 18h) is the first capture job taken's +2Fh
  (`+1BB11`) is captured, not killed (`+2B1ED`): a portrait for it (`+15169` with the location's province; never a
  woman's: no +28h is read), that job's +1Ch and flags | 20h, DS:0D39 | 80h; what refers to its record lets go
  (`+2EC54`); its actor (`+2B252`, the first from DS:0C57 whose +12h is its record, with no bound) out of use (flags |
  4000h); DS:82E6's words ("%nc gives up his fight, figuring that perhaps %tq %fq will be more merciful than you.") in
  DS:102C's font, filled from DS:0F72's record, in a message box over the weapon's picture (the blow is in the
  weapon's code, `+038CE`, after `+03B8E` drew it: `Drawn::Weapon` marks it). The port does it after the pass's weapon
  (`Arena::person_captured`); by an arrow, within the missiles' step (`arrowcapture`, above); by a spell's harm
  (`+2B0B0`'s `+2B1B4`, `Arena::record_harmed`), its words after the sounds the harm's step played before it
  (`Arena::step_sounds`), session `spellcapture` (capture's scenario, the player a caster of Wizard's Fire: the fire
  strikes the person at health 1) matching whole. Its text takes DS:9288's colour as it is (the
  presentation's `text_colour`, given at a transplant): world_loop sets 70h (`+0DF13`) and each gauge drawn with a
  most its own (`+29116`: 1Ah, 9Fh, 3Eh), so 9Fh in a pass without spell points.
- A creature's spell that reaches nothing (target 0 or below, `+29E93`) goes on its caster at once (DS:0D5A 1, DS:0D5C
  its record): `spell_apply` (+2A631) compares each target with the slot's caster (+4, far), so a creature's area
  spell no longer passes over the player; then blood 19h on it (`+027E5`). The port applies it after the creatures'
  turns (`Arena::self_casts_applied`).
- Sessions `capturelair`, `capturelast` and `capture` (from `capturelast`'s tick 13, the arrival: its creature woken
  there kills a 29; the Nightblade's health 1 by an edit) match whole.
- Brought back to the palace (`rescuedone`, `capturedone`: from the offers' ends, by edits the job's flags with 20h,
  its +1Ch and the party's second face, and `interface_state` 80h so the face is loaded and drawn, as a joining
  asks; Rrecreate D241 gives the port the face's carried byte): the jobs done here (`+1A8D9`), the reward and the
  ruler's words, the face out of the party (`+1B5B4`). Both match whole.
- A fetch's first visit and its end (`fetchvisit`) and an escort's end (`escortdone`), each at Eldenroot's palace by
  edits its place (+24h A0h) and building (+14h AAAAh, as a town's arrival sets it): the first visit's flags | 20h,
  its place the next (+25h) and 2Eh's words ("Here's the banner..."); the end's reward, words, and the escorted out
  of the party. Both match whole: every palace job's kind is made, offered and ended.
- A place's armour (`+1945C`, the hit's defender): the first armour worn of the place's class; the first shield worn
  (`+18DE4`: of the first as many slots as items are present, classes 7 to 10 in turn) where its class's table
  (DS:5DC5's pointers: 7 bytes apart, a byte a place, negative where it covers; the places drawn go to 6) says so
  (`+18E1A`); the magic (`+19498`): for classes 0 to 3 the first worn of category 2 with bits 4 and 5 of +0Eh 2, of a
  kind below 80h; 15 for a ring 85h worn, and the +4 of 8Ah, 8Bh, 8Ch worn. Each its +4.

## The palace (2026-11-22; roadmap phases 3 and 10, `core/src/places.rs`, `core/src/store.rs`)

- A palace's door (special walls 11 to 13, `+04192`): in the Imperial province the staff's end (not ported);
  else as a service's (`+04270`): DS:191F 1 (its greeting due), DS:137A 0 (the greeting's template 0, its letter
  by day by the season and weather), DS:0FF0 DS:87B3's song, DS:0D48 1, `+04054` with DL the place's word at its
  record's +31h (DS:0A53) modulo 3.
- Inside, a click on a flat (`+1F5D8`): the ruler's (its kind less `flat_base` at most 1) runs the main quest's
  step while the vision is due, the step is a palace's (DS:8223 0) and this is the piece's province and city
  (`+1EED3`); else the palace's jobs (`+1A85E`, not ported).
- Entering a palace (`+0476F`'s `+0513A`): with the place's seed's low two bits 0 (DS:0A52, a woman ruler, as `%t`
  says) every map flat of index 0 (the king, words 8000h) made index 1 (the queen).
- A city-state's palace door may be on its wall: Eldenroot's at (18, 0) and (19, 0), words A5B4h and A5B5h (the
  palace's textures 34h and 35h with bit 7), which `+157FF`'s search for a door's word misses (DS:138F 7F7Fh).
- Session `questpalace` (from `questgive`'s end, the quest set at its third step by an edit: Shift M, Valenwood's
  region (130, 145), Eldenroot (196, 98), Travel; by night, so by edits the same day's 10:00 before the palace's
  door; inside, by edits two cells before the ruler's flat (23, 20), clicked; the pages answered by Space, Y)
  matches in every field to its end (60 ticks): Queen Ulandra's step, Selene's Web.
- Selene's Web (location 33 of Valenwood, (206, 110) on its map; 40642738.mif, two levels): session `questweb` (from
  `questpalace`'s end, by edits at the palace's door out (23, 40), out; Shift M, Valenwood, Selene's Web, Travel, its
  screen's button) and `questheart` (by edits before its way down, texture 1Bh at (51, 35) from (51, 34); down to its
  second level; then on the heart's island, the heart taken) match in every field to their ends. The heart (flat
  51h, `flat_kinds[13]`) is at (29, 40) on an island of floor below EC00h inside a ring of lava (28..31, 37..43):
  from (30, 39) facing it diagonally (angle 448) a click at y 112 takes it; from two cells the click's pick (DS:CB5E,
  `+0C4BB`, only while a click is under way) finds it but it isn't taken.
- Session `questheartgive` (from `questheart`'s end: by edits before the second level's way up (51, 35) and the
  first level's way out (12, 3), Up held; Valenwood's map, Eldenroot, Travel; by edits by day before the palace's
  door, the arrival's box answered by a click that lets go on the door; the palace's box answered; by edits two cells
  from the queen, she clicked, the button held: the palace's passes, about 270 ms, outlast a 250 ms click; her page
  answered by Space) matches in every field to its end (90 ticks): the item brought, DS:0F7B 1 and 0F7F 0. Its
  screens differ from its first province map on (`+271D8`, "The world map and the journey").

## A citizen's talk's lists and boxes (2026-11-26; `core/src/talk.rs`, sessions `questwhere`, `whereis` match whole)

- After its ASK box the talk makes DS:102C's font current (`+1F7EE`, `+1F814`): its lists and every box after are in
  the menu font (rows 9 high, DS:B7F4), and `+1BCB4`'s boxes keep it even with DS:137F FFh.
- Where is...'s list is `+17074` kind 9: the buffer kept whole (`+170A2`), `popup11.img` (DS:4FA5) drawn at its
  place (`+05828`), the rows' colour 65h (the 65h pushed at `+171CC` lands in the spec's +28h and +2Bh), the buffer
  put back at its end (`+172E0`). Its rows: DS:85D3's nine names (outdoors DS:8635's), with the quest's row the
  dungeon's name after them (DS:1C7E's by the pieces), copied to DS:1044.
- The talk is in the world's pass, so its message boxes (`+1730C`) are centred in the view's clip, the directions'
  and the quest's told texts alike.
- The directions (`+1FFC0`): their callers leave the place's cell in DS:8A52, 8A54, which `%di` measures from (the
  port's `codes_kept.seeds`, not mapped: DS:8A52/8A54 and 3276:7387 are written by many texts' codes and paths).
- Where is... a store (2026-12-12, `+1FA3D`; session `whereisstore`): the names buffer DS:A23E as Inn's (`+1FE4D`)
  and Temple's (`+1FED4`) are, each name and a NUL, the unnamed skipped, a NUL more at the end; the stores' (`+1FF3E`,
  `+1FF66`) written raw ("part1 part2") and their codes filled in place (the record FFFFh, the seeds the store's cell),
  the next name after the filled one's NUL. The list sorted (`+00B9C`) into its own buffer and shown as kind 9.
- The directions told (`+1FFC0`; `location_kind` 4: DS:85A9's box, "I'm not sure. Try asking someone outside.", then
  ASK ABOUT again: session `talkinsideask`, 2026-12-22, a scenario, the tavern's map cell of a patron made a town's
  person's, `shady1.dfa`, kind 43): `+1FE23` says 104h at 16 cells or more, else 105h,
  and unlike the quest's told text (`+1FCBD`) leaves `jobs.done` as it was. Near, the place is noted on the automap
  (`+23FB3` at DS:8A52, 8A54): 3Ch bytes of the cx-th string of the list DS:9A9E points at (its 384h bytes kept at
  DS:BA54 and put back), cx the row for the inn, temple and store rows of the places list (3 to 5), else the
  entry's index among the names written (session `whereisnear`: Nearest Store, AUTOMAP.64 the original's).
- The nearest inn, temple or store (rows 6 to 8, 2026-12-12): the names written as above (the inns; the temples' too
  from row 7; the stores' for row 8), the last of equal distances taken. In the wilderness (`world2` & 200h) they
  call `+21E32` (2026-12-22; session `wildwhere`, a scenario: the player put in a peopled chunk, a citizen walking
  to him clicked, Nearest Inn): row 6 an inn, 7 a temple, 8 the den (`keeper_flat`). `+21D72` looks through the
  grid's 64 by 64 chunks for one of the kind's list (DS:396B's pointers: the dens' 12 chunks at DS:393A, the inns'
  10 at 3947, the temples' 11 at 3952), the nearest to the player's chunk (`moved_position` >> 13 plus the window's
  place) by the smaller distance / 4 plus the larger, the first of the nearest in the grid's order (strictly
  less). Found, `moved_position` is made the player's chunk << 7 while 104h's text is told (`%di` from the chunk,
  DS:8A52 and 8A54 its grid x and y), then put back; the text through `+1BCB4` with ax 0, its own box (`+1BE51`:
  DS:9A9E, colour 60h, `+1730C`). With no chunk of the kind's in the grid, the map's 4000h words are looked through
  for a tavern's special wall (`special_walls[3]`, both bytes), a temple's (`[4]`) or 8000h | the den's flat: the
  first's x and y in DS:8A52 and 8A54's low bytes, their high bytes as they were, told from there; with none,
  DS:3870's box ("I have no clue..."). No note is written and `jobs.done` is kept. Those two paths need a grid
  without any chunk of a kind's and no session reaches them. The talk's three boxes of a program's text (DS:84B0,
  DS:85A9, DS:3870) are `message_box` (`+1730C`) in the look the talk left: DS:102C's font, the marble (DS:1036) and
  `text_colour` 60h (`+1F531` sets the colour, ASK ABOUT's box or `+1F798` the font). An inn of a town asked in the
  wilderness (row 0 to 2 there, `+2012E`): DS:84B0's box, "I have no idea. Try asking in town." (session
  `wildwhereinn`, 2026-12-22, matching whole). DS:A838 to A841, the search's words, are a scratch
  area many functions write before they read (the text editor's, the sound's, the items'), kept by none.
- A town's flat of items 16 to 31 clicked (`+1F790`, 2026-12-12; session `talkflat`): with `player_state` & 4000h
  DS:84B0's box (`+1F798`, DS:102C's font made current; no session reaches it: a person of the town's kinds in a
  wilderness building); pilfering, robbed as a citizen; else the pointer off (`+0541E`) and the
  talk's ASK. Every answer but Exit sets the pronouns' gender (3276:7387) from the record's flags & 1000h. Its Who are
  you? (`+1F860`): DS:84E4's [kind, gender] by the flat's place among the INF's people (beggar, fire-eater, ...);
  a woman's sets the picked record's 1000h; the flat's map cell's 100h set gives 75h, else it is set and 66h is
  given, less one for kind 0 when the player's DS:01AB isn't 0, plus the kind. `%n` on the picked flat reads its
  record (`+2E211`).
- A building's flat that isn't its keeper's clicked (`+1F627`, 2026-12-22): its kind (the flat's number less
  `flat_base`, the map cell's low byte) among DS:C987's 8 (`level_creature_flats` from 51: the INF's `*ITEM` 83 to 90,
  a tavern's patrons `man01.dfa` to `woman04.dfa`), its remark (`+1F641`): DS:102C's font, the marble and
  `text_colour` D4h made current, DS:137A 596h, DS:101C 1, DS:137E 0, `+1BCAC` with AX 0 (a variant of 596h's,
  "Leave me alone." and 30 more, its codes filled, lines of 60), `+1BE62` putting `text_colour` back to 60h before
  the box, so the D4h is read by nothing (session `talkinside`, a scenario: the player put before a patron). Else
  `+1FD15`, its kind among `town_flat_kinds`: a town's person's talk as outdoors (`+1F677`, `+1F790`; session
  `talkinsideask`). Else nothing. A tavern's INF lists people of the town's kinds (`prest1.dfa`, `shady1.dfa`, the
  musicians) that no tavern's map places. Its flats with a leading `-` (the creatures', `-jster1.dfa`, `-wizz1.dfa`)
  aren't read when no map cell names them: EMS keeps the picture it held there before (a tree of the town, on a
  first scenario that made a cell `-jster1.dfa`'s); a map never gains one in a game, so the port reads each anew.

## The drawing clip (2026-11-26; `clip`, `clip_kept`; sessions `savetown`, `savewild` match whole)

- `clip_rect` (DS:A914, x0 y0 x1 y1) is where `+1730C`'s and `+17308`'s boxes are centred. world_loop's view_clip
  (`+0A5D1`, at the pass's top `+0A2CE`) keeps it in DS:BA58 (`clip_kept`, mapped) and makes the view's
  rectangle the clip for the view and move_player; `+0A606` (`+0A3D7`, after move_player) puts the kept one back for
  the command keys; at the pass's end world_loop calls view_clip again (`+0A3F9`) and restores (`+0A420`), so DS:BA58
  takes the clip the command keys left. So a box in the command keys is centred in DS:BA58's clip, which is state:
  - the screen's (y1 199) from a new game or a load from the main menu, and after a pass whose command keys redrew
    the interface (`interface_redraw`'s `+04E1D` leaves the screen's clip), ended a vision (`+1ED7C`) or ran the
    level-up's screen (`+129F5`);
  - the view's (y1 146) after the loop ended inside move_player (`+0A3C5`: an exit's place change, before the
    restore), until something leaves the screen's again: so a town entered from the start dungeon (`exit`) has its
    boxes centred in the view, a dungeon begun from the main menu (`cell`, `saveload`) on the screen.
- world_loop's entry keeps it around the level's tasks (`+0A28D`, `+0A2A0`); a game loaded in the game calls
  view_clip itself (`savegame_read`'s `+0AA4B`), its level's interface leaves the screen's clip, and world_loop is
  entered again in the same tick, keeping that.
- The port's boxes from the world's pass (`boxed_message_over_view`: a keeper's, a ruler's, a talk's, a pile's and a
  body's, the main quest's item found) are centred in `clip` as the command keys have it (`clip_now`); a service's
  set-up's and the screens' (`boxed_message`) on the screen's; the world map's (`world_map_box`) on the screen's in
  DS:102C's font, `parch.cif`'s tiles and colour EEh. The save's and the load's "Kindly waiteth" (`Drawn::Message`)
  is centred in `clip`. `clip_rect` itself is carried at a transplant, not compared: the services' and screens' own
  clips aren't modelled, but for a service's screen kept and put back (`+16DD6`, `+16DF3`: `screen_kept`,
  `screen_back`), which leave the screen's clip: a job's end found at the day's turn as a tavern's menu closes is
  centred on the screen (`jobexpiredmenu`), not the view (2026-12-19).
- interface_redraw also leaves DS:102C's font current (`+04E72`).
- The view's clip left kept after an exit changes nothing the game does: the clip's other readers are drawing (the
  pointer taken off below it, `+2F338`) or run under the view's clip (move_player's zones `+285DC`, a place spell's
  floor pick `+28DC5`). Only where a box is centred differs: a drawing slip, not registered (the first rule).

## The pictures between ticks (2026-11-26; Rrecreate D229: the census counts them)

What made the port's pictures between ticks differ from the original's, and what each now does:

- A wilderness's town gate (`+0429B`, walls 6 and 7) clears the view's rectangle in the buffer (`+04EFD`) and
  copies the buffer (`+0946A`) before the town is made: `Drawn::Clear` and `Copied`.
- The world map closed by a journey from a dungeon clears the buffer and copies it before the palette (`Cleared`,
  `Copied`, then `Palette`).
- A place left (`level_left`) fades out first, then clears the view and copies: the reverse order broke `exit`,
  `shopout` and `questpalace`.
- The destination's message on the province map (`+273F3` for a town the player is outside of) is the whole text:
  its kind, name and province (3276:4F4D, 4F61 or 4F74 by the place), the date, the days by the weather, the
  distance and the arrival's date (3276:4F1A to 4FF6), in DS:102C's font on the screen (`journey`).
- When the world's pass goes on after the poll, its compass (`+04957`) is drawn into the buffer where its record
  comes among the pass's, not before them.
- A template run by a code's handler (`+2EA61`, `%oth`) is filtered and squeezed, not broken into lines: `+1BCB4`
  breaks only at its first depth (`+1BE0B`), so the outer text breaks the whole (a job's text in a rumor).
- A rumor of work (`+20069`) leaves the nearest job offered's cell in DS:8A52 and 8A54 (`%di`) and its record in
  DS:0F72 (`+200B2`), which `%ds` reads through `+2EAA3` (`rumors`).
- A picture the original held a while that neither tick's screen shows (Rrecreate D269, 2026-12-24): the services'
  bar's click waits (`+16691`, the store's and temple's messages; `+1687F`, a text's last page, the contact's
  answers) give the screen as their first poll drew it while waited on (`Drawn::Held`), once the wait goes past that
  poll (`kaeltemple`'s "...thou art healed" at tick 1456, `artifactgiveup`'s answer at 30, the pointer where it was
  before it moved); 19 sessions reached match whole. A message box answered in its pass without its dissolve (F4,
  `player_flags` & 2) gives the box as copied, once a poll of its waits didn't end the one it was in (`cast`'s
  "Not enough spell points..." at tick 10, 266 refreshes); the load's "Kindly waiteth" (`+2625D`) gives itself while
  the game is read (`death`'s tick 14, `mainload`, `nodigital`; the 8 sessions reaching it match). A journey's
  arrival box (`+04ACD`) gives itself as copied over the black view, once a poll of its wait (`+16E76`) didn't answer
  it (`mapsearch`'s tick 104, 275 refreshes; of the 34 sessions reaching it, 32 match whole and `questagamout`,
  `questheartgive` stopped at their province map's held pointer, now given: below). A screen of buttons' release wait after a button's hit
  (`+17761`), and the equipment page's at its close (`+13016`), give the screen as last copied, the pointer on the
  button, once it went through two refreshes' reads (`HELD_READS`, 1700: `sheetartifact`'s Next Page released at
  the 51276th read, 61 refreshes; `sheetquest`; `sheetdropwhat`'s tick 31, 75). The status box (S, `+258D1`)
  gives itself as copied once a poll of its waits didn't end the one it was in (`status`'s tick 7, 221 refreshes).
- A wait's rounds held while the pointer stayed put (2026-12-24): a list (`list_poll`) or a screen of regions
  (`regions_round_in`) just opened is ticked at its first poll, before its first round draws the pointer, so its rounds
  then draw a picture neither tick's screen shows, held until the mouse moves (`repairdear`'s counter list at tick 11,
  149 refreshes with the pointer on NO; `questagamout`'s province map at 34, 131). `round_pointer` counts a pass's
  rounds with the pointer at one place and, the mouse moved after enough of them to hold 35 refreshes (a list's 17,
  two retraces each; the regions' 24, the province map's rounds about 1.5 refreshes: 87 polls in 131), draws the
  pointer there again and gives the screen (`Drawn::Held`). A list's row clicked gives the screen its release wait
  holds (`+31FDB`) once that went through two refreshes' reads, as a button's. Holding a round's screen at every move
  was tried before and taken out: the port's pointer at a pass's first rounds can be a place the original never
  drew (its reads of the mouse in a round are fewer: `haggle`'s tick 9, the original's 48653 in round 1), and 14
  sessions showed a picture the original hadn't (`haggle*`, `spellmk*`, `ninthflat`); with the rounds counted, the
  27 sessions compared match whole: the 23 of the lists (the six held pictures', `haggle*`, `spellmk*`, `ninthflat`,
  `repair*`) with a first form that gave the list's picture without drawing the pointer again (the same picture), and
  `repairdear`, `spellmkfx`, `haggle`, `questagamout`, `questheartgive`, `mapsearch`, `journey` with this one.
- **What a closed list leaves in DS:13C8** (2026-12-26): `+17074` ends with `cmp cl,al` on the row's low byte (`+172C9`), so none
  (FFFFh) comes back as FFh over the list's last row; the six lists that store AL before testing AX (the guild's spells
  +1C33C, potions +1C9AE and magic items +1CC94, the drinks +1D4E1, the rooms +1D6A9, the cures +1DE39) leave the last row
  there, not FFh (`listbox::row_low`). The lists of `+2174E` (identify, the store's sell) don't write it when left. Sessions
  `guildspellleave`, `potionleave`, `magicleave`, `roomleave`, `cureleave`; `roomrestlist` rests on it.
- **Found by the paths no session had run** (2026-12-26, the port's own faults, mended): the empty slot's "No game saved here...."
  is white, as the slots' names (`+2675B`; `loadempty`, `menuloadempty`, `savecancel`); the world map keeps the screen as it
  opens and, closed with no journey, gives it back at once (`+25820`, `+2585B`; `worldmapback`); a full inventory's box in the store
  (`storefull`); a level's `*ITEM` flats are loaded with their pictures' counts though no cell has one (`+0ED35`, and with 14 the
  next, `+0ED3E`), or a person put in later stands still (`paralysed`).
