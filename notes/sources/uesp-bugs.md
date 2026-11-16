# uesp-bugs

<!-- What this source says, in the agent's own words, a heading a subject and a line a fact, with where in the source; read 2026-11-16. rrc searches these lines (D185). -->

Read in the built-in browser (UESP refuses automated fetches): https://en.uesp.net/wiki/Arena:Bugs. Five parts: General,
Positive (the exploits: see uesp-glitches), Problematic, Inconsistencies, Miscellaneous. Each entry is a candidate quirk
to read in the code: one that changes the game's state is registered with a switch (D160, D163).

## Automap and saves
Saving scrambles a dungeon's automap: reloaded, visited cells look faded, as if only seen; saving twice in a row puts it right again (General Bugs, Blurry Maps). The cause and a fix are in uesp-files (Technical Reference). Candidate quirk.
Maps are also saved when a level is left, and come back blurred the same way (Blurry Maps).
Opening the load menu and leaving it can blank the logbook; versions up to 1.04 at least (Journal-Related Errors, Clearing the Journal).
The logbook's text can gain or lose characters (Hearthfire as Heatfire), and can show another save's entries (Syntax Errors; Getting Other Savegames' Journal Entries).
Opening LOAD GAME removes the hours left on a rented inn room (Problematic, Rented Room Reset). Candidate quirk.
An item left for repair can vanish: the file of visited places holds 131136 bytes, about 8 to 16 places, the oldest dropped (Item Left for Repair Disappears).

## Rest and disease
Resting until healed on a raised floor with a health-draining disease can go on forever, the disease taking back what rest gives; a right click or Esc stops it (General, Near-Infinite Resting). Candidate quirk.
Curing a disease doesn't give back an attribute it lowered while equipment raises that attribute: rest restores it to the base without the item (Problematic, Disease cured but attribute not restored). Candidate quirk.
Dying of a disease, then a new game saved at once, keeps the disease's effects without the game counting it as one: incurable (Incurable Diseases).

## Combat and health
Bashing a locked door costs health but can't kill: health can go below zero, and the next harm kills (General, Negative Health). Candidate quirk.
Fists in melee, or bashing doors with them, nearly always crash the game; less on 1.07 (Problematic, Unarmed Melee Combat). The port's fists are ported: check what the original does there.
Fatigue can read 199/199 with strength and endurance at 100, and going back to 200 takes a point off the most health (Losing Fatigue and Health Points). Candidate quirk.
Short bows, tantos and daggers weigh 0.5 kg each and add nothing to the load (General, Missing Mass Calculation). Candidate quirk.
Giving an equipped weapon or armour to be repaired leaves the game in a broken state: the character sheet locked, names blank, invisible deadly enemies (Selling and Repairing Currently Equipped Armor or Weapon).

## Movement and collision
Slanted dungeon walls and trees stop the player where nothing is: trees drawn away from their collision box (Invisible Barriers; Incorrect Collision Boxes and Sprite Orientations).
Stepping down off a raised surface can leave the player stuck, looking around but unable to move; a standing jump (Shift+J) frees them (Stuck on an Elevated Surface).
Monsters can appear inside walls, doors, over canals or lava, or right against the player (Enemy Spawn Bug).
Passwall into a dungeon door from behind enters a broken part of the next floor (Using Passwall to Enter a Dungeon Door Backwards).

## Talking, quests and the world
Facing a door while talking to an NPC makes the NPC vanish and the door's message show, or the door open (General, Speaking to NPCs Near Doors). Candidate quirk.
With two or more quest items or escorts at one place, all but one quest message is skipped; the rewards are still given (Random Quest Text Skip).
A new game started from the game's menu begins on 1st of Morning Star instead of 1st of Hearthfire, since 1.05; also after only viewing the load menu (NEW GAME-Related Bugs). Candidate quirk: the start date.
On 1.07, asking "Who are you?" can freeze or crash: two dialogue options list equipment stores (NPC Dialogue Fatal Error).
A palace marked on the map just east of its door is off the map when the palace is on the east wall (Palace's Location Not Marked on Map).
East and west are reversed on purpose (Inconsistencies, East and West Reversed).
Snowy weather was meant to clear scantily clad NPCs from the streets, and doesn't (Miscellaneous Bugs).
