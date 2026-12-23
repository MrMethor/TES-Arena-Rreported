# The roadmap: Arena whole (Rrecreate D214)

The plan for porting the whole game, made 2026-11-20 at the person's word: every system, in the order the game is
reached, broad first; small differences are left to the play-testing after. **A plan, not its state:** what holds is
`rrc status --all`, `rrc progress` and each phase's sessions matching (rule 13). Each phase starts with its survey
(the analysis, then the outside sources, then the game's files, then runs: the playbook's "How to work"), names what
it finds, ports it a subsystem at a time by the work loop, and is done when its sessions match in their fields; the
frames and the sound of each are phase 11's, after the logic.

What the port has (2026-11-20): from power-on the intro, the main menu, the character's creation and the start
cinematic; the start dungeon and slot 0's dungeon level: walking, collisions, the floor, doors and locks, creatures
and their combat, the random generator, the clock and the minute's and hour's events, spells, missiles and their
effects, status effects, rest, random encounters, the automap, the logbook (empty), U, P and C, the status line, the
character sheet's two pages, the game menu, saving and loading in a dungeon, the transitions, AIL's music driver;
drawn and sounded, and played in a window. 58 sessions, all in those two dungeons.

## The phases

| Phase | What | Entry points known | Sessions that show it |
|---|---|---|---|
| 0 Ground | The scope set to the short sessions (the long plays out until their census is the work list, rule 17); the plays recorded as the knowledge is now | | the 58, the plays |
| 1 Leaving a dungeon | A level's exit walls (LEVELUP, LEVELDOWN: `exit_walls`), `wall_hit` (+0F76F); `level_entered`'s whole path for a level walked into (+29C5C, +0081A, +237D0, +1B8EC, +24330, +23ADC, +047D7); the start dungeon's exit to the city (the vision before it); a dungeon's exit to the wilderness (DS:CD4E) | +0F76F, +22B9B, +00997, +00AA9, +0A26F, +0A4ED, `load_level` +0E880, `read_inf` +0EC03 | `exit` (cell's dungeon walked to its exit, a scenario edit of the place first), `up` (mainload's wall up at (39, 1)) |
| 2 Cities, towns, villages | Making the place (CITYDATA, the location's record +154C4, the blocks: `c`/`t`/`v` level files, +21CE2's masks; prior art ArenaCityUtils), loading it (its MIF, INF, `world_setup`'s town task lists), the gates, walking in it, the outdoor light by the time of day (+00390, DS:3D46, DS:3D66), the weather (+148F3 DS:0A5A), the town's automap | +154C4, +15645, +21CE2, +217B4, +21834, +00390 | `city` (from `exit`'s arrival, walking the streets), `town`, `village` |
| 3 Interiors | Doors into buildings (the door's kind by the block), the interiors made (ArenaInteriorUtils: taverns, stores, mages' guilds, temples, palaces, houses, the crypts), loading and leaving them | the door's handler from `wall_hit`/the click | `tavern`, `store`, `guild`, `temple`, `palace` (walked in from `city`) |
| 4 NPCs | Citizens made, walking and drawn (by climate), guards (their levels by city type), talking (the greeting, rumours, "where is", directions; the dialogue's screens), the crime: stealing (P, +200B7), lockpicking (+28D4E), attacking a citizen, the guards' answer | +1F4AC, +200B7, +1A553 (people), DS:5B5C | `talk` (a citizen asked each thing), `steal`, `guards` |
| 5 Services | The equipment store (buy, sell, repair, the haggle), the mages' guild (spells bought, the spellmaker, magic items, identify), the temple (heal, cure, blessings), the tavern (rooms: rest there, +15CBF, +16097; drinks; rumours; a job), the palace (an audience, a job) | +1D324 (the tavern's rest), +15CBF, +16097, +15EBD, +15D7E | one session a service, from its interior's session |
| 6 Items and the character | Loot: a body's or a pile's items (the loot window), picking up, gold; the equipment page whole (magic colours on the figure +139FF, a helm's by the race +13960, the other list +1369C); identify; the level-up (+26B50, its screen +12974, +12B6F's points); the player's death and what follows | +26B38, +26B50, +12974, +12B6F, +1BB46, +24B6D | `loot`, `levelup`, `death` |
| 7 The wilderness | Its chunks made (WILD*.RMD, ArenaWildUtils, `wild001`), loading as the player walks (`world_flags2` & 200h), a dungeon's or a town's entrance in it, its encounters (DS:0A50), the weather and the sky outdoors | +0E5C9, +0AAA2, `saveengn_read`'s wild files | `wild` (from `up`'s arrival), `wild-night` |
| 8 Travel | The world map and the provinces' maps (`world_map` +26F70, `travel_allowed` +257AF), the journey (days, the arrival, a city's or a dungeon's), the calendar on the way | +26F70, +257AF, +25866 | `travel` (a journey from `city` to another) |
| 9 Generated dungeons | Dungeons made by the seed (the main quest's and the random ones: MapGeneration), their levels, keys, creatures and treasure, their exits | | `crypt` (a random one), `quest-dungeon` |
| 10 Quests | The main quest (Ria Silmane's visions +1ECEF, +1EC80, the staff's pieces, the eight dungeons, the last), side jobs (palace, tavern: delivery, escort, a kill, the time given), the logbook's entries and pages (+27EB8, +280A2), quest items, rewards; holidays | +1ECEF, +1EC80, +1BADC, +1BB11, +1A032, +1B8CA | `job` (a tavern's job taken and done), `staff` (a piece found), `vision` |
| 11 Presentation | The frames and the sound of all of it: outdoors (the sky, the horizon, the sun and moons, the stars, the rain and snow), the city's and the wilderness's look, the citizens' and the interiors', the services' screens, the world map; the music by place, weather and time (the towns' and the outdoors' songs, the taverns', the dungeons' others), the weather's sounds | | every session above, from its start |
| 12 The rest of the program | The game menu's NEW GAME (+25A47) and DROP TO DOS (+259FB), saving and loading in every kind of place (the town's +03503, the wild files, CITYDATA's +242AE), the options, the ending | +25A47, +259FB, +242AE | `savetown`, `savewild` |

## Order and why

Phases 1 to 3 open the game: nothing past the first dungeon can be compared before a session reaches it, and every
later phase needs a city and its buildings. Phases 4 to 6 are what a player does in them, 7 and 8 what connects them,
9 and 10 the game's goal; 11 draws and sounds what 1 to 10 made match, as stage 6 does; 12 is what's left. Within a
phase the logic first (`rrc compare --fields`), then on.

## How the sessions are made

No session reaches past the first dungeon yet, and the person's saves hold one dungeon (slot 0). The sessions are
scripted from `cell` and `mainload` (rule 2): walking stretch by stretch (the handoff's "Steering a walk"), a
scenario's edit where the walk would be long (the place before an exit: playbook "A scenario by edits"), each the
base of the next phase's (`[from]`). The person's plays come where a script can't plan the stretch: asked for once a
phase's sessions run, followed alongside (the playbook's "Playing alongside"), their censuses the work list.

## What counts as done

A phase is done when its sessions match in their mapped fields from their start (phase 11: in frames and sound too),
its paths not ported are noted where they are (`unported`), and its bugs are registered with their switches (`rrc quirk`). The
whole is done at roughly 90 to 95 of what the game does, by the systems above: the rest is the play-testing's.

## The rest, ranked (2026-12-09)

Made at the person's word once the phases' sessions all matched: the 449 paths the port notes as not ported
(`unported`), sorted by how likely ordinary play reaches them, each item with the sessions to make for it. The state per
phase is `status-2026-12-09.md`'s. Of the 449, 208 are game paths no session took; the rest are where the original
itself goes astray (140), the game's files damaged (55), transplants into a screen (22), waits read live (16) and the
joystick (8), none of which a play from power-on meets in ordinary play. An item is taken by the work loop: the
analysis, a session scripted from one in scope (a scenario's edits where a walk would be long), ported, the census per
batch. Of the census's two open items, `lootpotion`'s list names were a stale mark (2026-12-10); `questtharnsecond`'s
frame from tick 4 is a transplant's, left with its ways (`notes/systems.md`, Jagar Tharn).

**Every play meets these** (a new character's first hour):

1. Fighting with a weapon (phase 6): its damage and wear (+2AECD, +2AB8C), its critical blow (+1921E), the rings
   (+2B2EC), gauntlets (+2AF7B), the blows of classes 0Eh, 4Dh and CBh (+2AF35). Sessions: `weapon` (one bought at
   `buy`'s store, worn, a creature hit with it until it wears), `weaponcrit`, `ring`. 2026-12-10: the damage, the
   wear, the critical blow, gauntlets and class 0Eh's blow ported, sessions `weapon`, `weaponcritical`, `weaponclass`
   and `weaponclassraces` (`notes/systems.md`, the player's damage); `+2B2EC` (Auriel's Bow, Volendrung), a weapon
   and an artifact broken, gauntlets and classes 4Dh and CBh: sessions `volendrung`, `volendrungbreak`, `weaponbreak`,
   `gauntlets`, `weaponclass4d`, `weaponclasscb`; left, Auriel's Bow by a session, a person of class 0Eh's blow.
2. The player's death and what follows (phase 6): by a blow (+26B14 from `bite`), a spell, a status effect, a zero
   attribute; a collapse from fatigue (+29024). Sessions: `death` (a creature left to kill the player), `deathspell`,
   `deathpoison`, `collapse`. 2026-12-10: the death by a blow, its cinematic, the intro and the main menu after it and
   a game loaded from there ported, session `death` matching whole (`notes/systems.md`, the player's death); the
   collapse from fatigue, sessions `collapse` and `collapsemonsters` matching whole; the death by a creature's spell
   and by a status effect, sessions `deathspell` and `deathpoison` matching whole; left, the death by a zero
   attribute, the collapse in water.
3. The equipment list's buttons and equipping (phase 6): the arrows (+1338A, +133D4), Drop (+13118), the spellbook
   (+13CA5), an item's description on a right click (+132C8), an item the class can't use or that doesn't fit
   (+13520, +134B8), the entries after the items (+1BB46, +24B6D), the other list (+1369C); a two-handed weapon taking
   off the shield, a shield for a shield (+18FDF, +18E88); a magic item's effect on and off (+169C3, +16A66) and its
   hand (+1915E). Sessions: `sheetscroll`, `sheetdrop`, `sheetdesc`, `twohanded`, `magicworn`, `sheetquest`,
   `sheetcapture`, `sheetescort`, `sheetdeliver`, `sheetspells`, `sheetspellbook`, `sheetspellpage`,
   `sheetspelldelete`, `sheetspellname`. 2026-12-10: the
   arrows and Drop ported (its question, the item's pile), sessions `sheetscroll` and `sheetdrop` matching whole; on
   the way the bar's buttons' screens opened where the original opens them (in move_player), and a button let go in
   a screen taken as a click after it (quirk `screen_release_clicks`). The class's and the fit's refusals and their
   messages (+13520, +134B8, +1915E): session `sheetequip`. The description on a right click (+132C8) of a weapon,
   armour, a magic item and a potion: session `sheetdesc`; an artifact's (+19784) and a potion's not identified (+1963E): sessions `sheetartifact` and `sheetpotion`. A
   two-handed weapon taking off the shield, a shield the shield or the two-handed weapon (+18FDF, +18E88), and the
   armour worn on the figure (+13D25: no face under a helm, the greaves under the shirt, +138CD's pieces by class and
   material): session `twohanded`. A magic item's effect on and off (+169B4, +16A5A, +2F1E7; DS:1AA4 mapped):
   session `magicworn`, quirks `item_off_attribute_wraps` (shown) and `item_off_status_any_record`. "Drop what?"
   (+1320A, +13C65: the page's buttons as a screen of their own; its Exit closes the page too, quirk
   `drop_what_exit_closes_page`, shown): session `sheetdropwhat`. A magic piece in its material's colours on the
   figure (+1393B, +139FF): session `sheetmagic`; a plain helm's race extras (+13960: races 1, 3, 4 the face's
   square through the race's colours, an Argonian's `mliz?.img` with flags 7, quirk `argonian_helm_block_leaks`,
   shown by a test): sessions `sheethelmrace` and `sheethelmquit`, the latter with DROP TO DOS's own files deleted
   (+220CD). Drop's messages: no room in a doorway (`sheetnoroom`), the item lost outdoors (`sheetlost`); a click
   below the rows (+1350D: none selected, `sheetbelow`). Item 3 is done: every path of it a session reaches. The entries after the
   items (+1BB46, +24B6D: a taken job's person, name and class or item, the main quest's item, the staff pieces; their
   rows, selection and description, +13896): sessions `sheetquest`, `sheetcapture`, `sheetescort`, `sheetdeliver`.
   Spellbook (+13CA5: the other list, the spells, +1369C, its arrows and rows; "You are not a spellcaster!") and the
   list's drawing forgetting an entry selected (quirk `list_drawing_forgets_entry`, shown): sessions `sheetspells`,
   `sheetspellbook`. A spell clicked again, its page from the sheet (+1347C, +16B11: next, previous, exit, and
   Delete, quirks `spell_delete_first_skips` and `spell_delete_last_page_kept`, both shown): sessions
   `sheetspellpage`, `sheetspelldelete`; on the way a door's key message boxed by what DS:12BC was left holding (quirk
   `key_message_boxed_by_leftover`); its name edited (+17F39): session `sheetspellname`.
4. The logbook with entries and its pages (phase 10, +27F15, +280BA): every quest writes one. Done: session
   `logpages` (from `questebongive`'s end: the pages turned, exit on a page with More..., Print, Esc).
5. The class from the ten questions (power-on, +13F4A), the name edited again (+12E68). Done: sessions `questions`
   (A, B, C answered, the class's box Yes; their scroll arrows not reached) and `rename` (Delete, an insert, End).
6. The automap in the wilderness (phase 7, +03161) and a note on it (+031FE, +032FE). Done: sessions `wildmap`,
   `mapnote` (notes made, one edited, a margin note clicked again, an empty one, one above the map).
7. A bow (phase 6): its arrows (+03906, +2A06F, +2A258), its picture (+03BA6) and put away (+04E07). Done: session
   `bow` (a long bow by edits, arrows at the rat, the logbook opened and closed). What was taken for a spell readied
   (`player_flags` 10h, +03966) is the boat: item 7a.
7a. The boat (phase 7): a wilderness click on water takes one (+23710: `boatprol.img` drawn as the weapon, +03966),
   J leaves it (+2849A), Levitate from one (+284AC). Done: session `boat` (from `gate`'s end, two edits putting the
   player on chunk 49's shore; the boat clicked, rowed east, left by J), matching whole. On the way: the view's floor
   walk runs outdoors too (its pits' sides and its picks: the boat is a raised flat), and MAP2 is kept as the view
   walked it when the window's chunks are read after it. Levitate from a boat is ported but no session reaches it.
8. The game menu's NEW GAME (+25A47), the load screen cancelled back to the main menu (+010E2), the main menu's Exit
   (+011B1) (phase 12). Done: sessions `newgame` (to the main menu after the intro), `loadcancel` (from power-on,
   the load screen cancelled, then Drop to Dos), both matching whole.
9. Rain (phase 11, +0E1A2). Done: session `rain` (a town's weather edited to rain), matching whole; a drop past the
   left edge kept, quirk `rain_drop_past_left_kept`.

**Many plays meet these** (by the player's choices):

10. Human enemies' gear and blows (phases 7, 9): their armour (+19097), plate's count (+26F12), a critical blow
    (+2B276), a blow without a weapon (+2AF66); a level of people (+26C83, +1A4AF, +25CBB). Done: sessions
    `personfists` (from `stealseen`'s end, the guard's weapon taken off by an edit: its fists, quirk
    `person_gauntlets_misread`, shown) and `saveguards` (a save in the street with a guard called, loaded: the load's
    people branch, `+19FBE`). The critical is the player's (already ported); +19097 only monsters' loot reaches and
    plate's material 3 no person made. A person's portrait byte read through the pool (the map's far pointer: in
    EMS's page frame, in DOS's memory) is given by hook `pool_word` (2026-12-22): saveguards' save is the original's.
11. The spell effects not ported (phase 6, DS:83E2's handlers): 00h's other kinds, 06h past 1, 07h, 08h, 0Eh; a thrown
    spell of element 5 (+2A5D3); a wall made and a pit filled by a click (+28A3B, +28ACA); a spell at what is kept
    (+29D18). A session each, cast from `cast`'s or the Spellmaker's. Done 2026-12-12: the table's every handler
    (00h's fifth a flag alone; 06h's third, 08h, 0Eh a `ret`; 07h Disintegrate with quirks
    `disintegrate_chance_inverted`, shown, and `disintegrate_creature_segment_kept`, the original astray, noted), 02h's
    third and the click's wall and filled pit: sessions `spellcause4`, `spelldisintegrate`, `spelldisintegrate0`,
    `spellnothing`, `spellwall`, `spellfill`. Then the thrown spell of element 5 (an aimed spell of effects DS:5458
    doesn't mark, as the Spellmaker makes one): no hand's picture, state 5, held the pointer's height less one passes
    (quirk `missile_no_element_held_by_pointer`, shown), sessions `spellnoelement`, `spellnoelementnear`; the spell at
    what is kept is never reached (+14h is FFFFh or FFFEh alone). Done.
12. Townspeople (phase 4): stealing from a citizen (+1F7CB: +200B7), a store asked for in Where is (+1FA3D), a place
    noted on the automap as its directions are told (+23FB3), a town's flat of items 16 to 31 clicked (+1F790), the
    crime's second call (+03F3B). Done 2026-12-12: a citizen robbed (`pilfercitizen` caught, `pilfernothing`,
    `pilfergold`: three pieces, the fifth never, quirk `citizen_theft_five_gold_never`, shown), a flat of items 16
    to 31 robbed (`pilferflat`) or talked to, its Who are you? by DS:84E4 (`talkflat`), Where is... a store and the
    nearest place, the place noted on the automap near (`whereisstore`, `whereisnear`), a spell cast at a target in
    a town seen and the crime's second call (`spelltown`, `spelltownlevel`: quirk `spell_seen_chance_wraps`, shown),
    each matching whole (the spells' sessions since 2026-12-22: the pool's word by a hook, and the frame drawn with
    the people's pictures as the view had them, the guards' call reading theirs later in the pass). The talk's three boxes of the program's texts, a building's patron's remark (`talkinside`), a
    town's person in a building asked Where is (`talkinsideask`) and an inn asked in the wilderness (`wildwhereinn`),
    2026-12-22, each matching whole; a townsperson hit by a swing (`+03AED`: its body, gold, seen; `hitcitizen`),
    matching whole; a building's wall bashed outside (`+03D5E`: seen, a crime; opened, entered; refused by `+043B1`,
    quirk `bash_open_flag_kept`; `bashhouse`, `bashhouseopen`, `bashfar`), matching whole. Left: DS:84B0's box under
    `player_state` & 4000h (`+1F798`) is ported, no session reaching it. The nearest place in the wilderness (+21E32) is item 20.
13. The services (phase 5): selling a worn item (+20FFC), a bar text of more than three lines (+16818), a message in
    the services' bar (+16671). Done 2026-12-12: the worn item's question (`sellworn` Y, `sellwornno` N), the bar's
    pages of three lines and their `page_wait` in the store, guild, tavern and temple (`buymore`: EQUIP.DAT's long
    first offer), each matching whole; on the way %en's write of the store's cell in the lists' segment (quirk
    `store_name_cell_written_far`, shown). The bar's message had every text already (its unported `None` taken
    out). Left, noted: pages before a click's end or the editor.
14. The tavern's room and jobs (phases 5, 10): a rest past the room's time (+1DB23), an enemy waking the player
    (+15D64, +1612B), a job going to a dungeon (+1AAEC), a job's expiry message (+1B362), a room on its holiday
    (+1D6BE). Done 2026-12-13: the room's hours asked (`+1D7C4`, `+1DAE8`) and the question past them (`+1DB23`:
    `roomrestask` Y, `roomrestno` N, `roomrestclock` past the time), the enemy's checks in a room's rests (`+1612B`,
    `+15D64`: quirk `room_rest_woken_unsaved`, unshown), the day's check of the taverns' jobs (`+1B338`: `roomjob`
    resting, `jobexpired` awake; quirk `day_job_message_last_record`, shown), each matching whole; on the way the
    clip's bottom while `rest` runs (`+15B8E`). Then a tavern's job going to a dungeon (`+1AAEC`: the palace's offer's
    code shared, `tavernjobdungeon`, a record only a save could make) and a room on the taverns' holiday (`+1D6BE`,
    `+1D756`: `roomholiday`, free for 24 hours), each matching whole. Item 14 closed. 2026-12-19, from a session
    that did item 14 again on an older checkout: a service's screen leaves the screen's clip (`jobexpiredmenu`), and
    `+25D0A` ends by emptying the house (`roomrestwoken`), each matching whole.
15. The wilderness's treasure (phase 7): a pile taken there (+24C2E), a wild dungeon's level treasure (DS:4D2C's sixth
    entry), a treasure in a quest's dungeon clicked (+23873). Done 2026-12-13: the first two are never in play (the
    wilderness has no TARG cell, its flats can't be clicked, and every level entered clears its flag; notes/systems.md
    "Treasure"); the ninth INF kind of flat clicked (+299BF: +23873 first, the errand's chest or a pile's) and a pile
    clicked with no treasure made there (+24330 with DS:4C91 0), sessions `ninthchest` and `ninthflat` (scenarios)
    matching whole. Item 15 closed.
16. A level gained during a rest of several minutes (phase 6, `advance_minutes`), the main quest's question before a
    journey (phase 8, +1621B). The question, read, is the player's condition's (poisoned, diseased...): ported
    2026-12-13, sessions `journeysick` and `journeysickno` matching whole. The level's screen among several minutes
    is checked only with `peaceful` 0, no enemy and not `player_state` & 20h: a camp's passes run with `peaceful` 1,
    a journey with the state's 20h, a collapse's hour after the minute's own check took the kill's flag; only a
    tavern's room rested in until healed (`+15CBF`, `peaceful` as it was) right after a kill's last enemy reaches it,
    noted, left to a play that meets it. Item 16 closed.
17. The renderer's other flats (phase 11): still (+0C26E), animated from a CFA (+0C539) or a DFA (+0C2CE), drawn by
    +09546's rows (+0C166), moved with their lights (+0C2AA, +0C2BF); a wall's top from above (+0CBEC); the floor half
    filled (+0D4BC); key 0's picture (+04D46); the music volume told to the driver (+10DB8); a town's song after a
    cinematic (+264EF). 2026-12-22: the still flat ported (session `personkilled`, a guard killed in the street: its
    corpse is the lists' still flat); the building's song after a cinematic ported (`roomvision`, `roomvisionheal`:
    the vision at a room's rest's end, which also showed the room's file and the view's clear after it at +16131 and
    +15D30); the CFA, flag 10h and listed-DFA paths found unreachable or near it (notes/view.md, "The renderer's
    lists' other flats"); +0C2BF and +0CBEC no run reaches, +0D4BC's flag no instruction sets; key 0 has no source
    (the INFs' `+N` items are 1 to 176, none 0 nor 256). The game menu's music volume told to the driver, a held
    button stepping each round (`musicvolume`, notes/music.md). Item 17 closed; three paths stay noted where the
    code would go, for a play that meets them: the listed DFA (a missile bursting in its throw's pass), a light
    moved with its record (+0C2BF), a wall's top from above (+0CBEC).
18. The command keys (phase 12): F3 (+0499B), N held (+04A2F), Alt F5 (+04B48), B, Q and X held (+04B7F). Done
    2026-12-13 (notes/systems.md, "The command keys' others"): sessions `rollmode` and `cheatkeys` matching whole; N
    held changes nothing the game does. Item 18 closed. The third mode's cross hatch over the view at a bite
    (`+04C03`) since, 2026-12-22, session `bittenhatch` matching whole.

19. The wilderness's den clicked (phase 7, +1F74C): the INF's first flat of item 15 (`ndent1.img`) entered as a
    dungeon, the view cleared first. Done 2026-12-22, session `wildtent` (a scenario: the den put in the map before
    the player), matching whole into the den's dungeon.
20. Where is... the nearest inn, temple or den in the wilderness (phase 7, +21E32): the nearest chunk of the kind's
    in the grid, its direction told. Done 2026-12-22, session `wildwhere` (a scenario: the player put in a peopled
    chunk, a citizen walking to him asked), matching whole; the map's search, for a grid without the kind's
    chunks, is ported and reached by no session.
21. A wilderness inn entered (phase 7, +042D2, +1D988): the room's file read at its door, a room rented inside.
    Done 2026-12-22, session `wildinnroom`, matching whole; quirk `wild_inn_room_file_town_name` (the room read
    under the last town's tavern's name, written under the chunk's), shown.
22. The province map's Search (phase 8, +27314): a name typed and found, else the province's places listed and one
    chosen; the "already in" and "no destination" boxes drawn. Done 2026-12-22, session `mapsearch`, matching whole
    (with a journey to the place chosen).

**Few plays meet the rest**: the other game paths (texts' codes in odd places, a chest's lock, the
command line's game number, a creature's body clicked, the guild closed with enemies about...), taken as a session or
a play reaches them. 2026-12-23: a chest's lock (`+299E6`: shut, picked, opened by Open's mode, its pile; quirks
`chest_lock_roll_dropped` and `chest_pilfered_check_player_record`, both shown) and a key with no text (`+29BDC`):
sessions `chestpick`, `chestopen`, `worthlesskey`, each matching whole; a creature's body clicked was ported already
(`+29B4D`, `Arena::creature_picked`: notes/systems.md, "Loot"), its note in the pick (`+29B3D`) only misplaced. The
bow broken by an arrow's blow and a job's person captured by one (`+2A258`: `+2AC2B`, `+2B1ED`; a box before the view
over the last pass's picture): sessions `bowbreak`, `arrowcapture`, each matching whole. Then a job's person captured
by a spell's harm (`spellcapture`), a status effect's harm through the shield (`statusshield`), the creatures' death
by a zero attribute (`zerokill`, quirk `zero_attribute_creatures_when_dead` shown; the loop's DS left the data
segment registered, `zero_attribute_loop_in_data_segment`), Disintegrate on the player (`disintegrateself`, quirk
`disintegrate_player_as_creature` shown), a dungeon's boat (`groveboat`, Elden Grove's second level), each matching
whole; a person's armour toss in the loot written (only monsters reach it). A price past 65000 haggled at its half (`+1998E`:
the store, the mages' guild, the tavern's room; quirks `haggle_halved_price_paid_half` and `haggle_price_past_word`,
shown by `sellhalved` and `sellwrapped`, each matching whole) and a list box cancelled (`+31F05`, `mapsearch` whole). After items 1 to 3, a play of the person's from power-on through a first hour, followed alongside,
finds what the scripts missed.
