# jwlar-retrospective

<!-- What this source says, in the agent's own words, a heading a subject and a line a fact, with where in the source; read 2026-11-26. rrc searches these lines (D185). -->

"TES I: Arena - A Complete Retrospective" by Jwlar, a video essay (https://www.youtube.com/watch?v=Ese1L24QlDk); read
from its script, which the person gave on 2026-11-26 (a text of about 2300 lines, not kept in the repository). Its
sections: The Making of Arena, The Gameplay of Arena, The World of Arena, The Story (and Lore), The Age of Arena. It
cites the manual, the Codex Scientia (the official guide), UESP, magazines of 1993-95 and the developers' interviews.
A player's account: its rules and numbers are as players saw them or as the manual and the guide print them, and the
manual is wrong in places (it says so itself). Each is confirmed or overruled by the original's code and a run; a
bug it names is a candidate quirk, met where its subsystem is worked on (the first rule). The port's game is the CD's
1.07 (Steam).

## Versions, patches and copy protection
Floppy releases circulated from late January 1994: three cracked A.EXE of different sizes and checksums (31 Jan, 15 Feb, 24 Feb), a store copy of 2 March already at 1.03 (A Missed Release Date).
Patches ARUPD1.ZIP (26 Feb 1994) to ARUPD4.ZIP (11 Mar 1994) and more after, every other week for months; the CD's Deluxe Edition fixed most bugs (A Missed Release Date; Bethesda never changes).
The CD (Deluxe Edition) added CGI video, voiced cutscenes, a slightly altered ending (General Warhaft left out of the final cutscene) and removed the copy protection (Bethesda never changes; Ending).
The floppy's copy protection: leaving the start dungeon asks the price of a spell or potion from the manual; wrong twice, the game quits. Not in the CD (Bethesda never changes).
The CD's README has a troubleshooting section the manual lacks: stuck in a wall (reload), and an artefact quest whose artefact can't be found (Bethesda never changes).
Bugs still in the CD: a memory leak (also under DOSBox), hand-to-hand crashes, getting stuck in the ceiling with levitation, the sun drawn as broken pixels (Bethesda never changes). Candidate quirks where they change what the game does.
Before 1.07 the logbook held about four quests: past a size it wrote over itself, the print button the way round; fixed in 1.07 (Sides Quests Overview).

## The program and its leftovers
Its engine grew from the raycaster LeFay wrote for Terminator 2029; Terminator Rampage shares it. The essay says modders found it mostly in assembly (The Making of Arena). Claim only: the analysis says what the image is.
The EXE has strings of a cut party: "Team Leader", "Team Member 2" (A Team-based RPG).
The game files keep the gladiator version's city intros (Dune, Blacklight) and a Beholder in the INF files (The Original Idea; Cancelled Features).
Unused graphics: a spellcasting hand, shields in combat, a picture with underwear painted over; the CD has an unused automap, perhaps for debugging (Cancelled Features).
The title screen hides the 1993 copyright text under the pasted 1994 one (Sex Sells).
The world map's travel screen once had a fourth button; Daggerfall city moved west to make room for it (Cancelled Features).

## Pace, frames and sound
The game draws about 20 frames a second while its simulation runs fast: citizens and monsters move and attack fast even at the right CPU speed (Dungeon Crawling; Difficulty & Combat).
Game time runs about 12 minutes to a real minute; the essay found it tied to the system clock, not the CPU speed (The Types of Quests).
DOSBox at 20000 cycles is the essay's most authentic speed; above 40000 too fast (Mods).
Only one sound effect plays at a time: a monster's sound silences the player's, and a hit taken may give no sound; ambient effects stop the dungeon music (Difficulty & Combat; Ambience).
Sound effects click before or after (Graphics and Sound). Animations play every frame count at one rate, so few-frame ones (the barkeep, beggars) look too fast (The Towns & Buildings).
F3 makes the hit's screen shake stronger or a red flash; F4 turns off the pixelation (dissolve) between screens (Difficulty & Combat; Dungeon Crawling).
The world map opens by a right click on the map icon, the only icon with a second function (Dungeon Crawling).
Jump is J, a forward jump Shift+J; mouse movement by the screen's edges; attacks by mouse swings (Dungeon Crawling).

## Character creation and levels
Sex changes attributes by 10 in one (Character Creation). Attributes are rolled from 40 to 100 with bonus points to place (Character Creation).
Racial abilities as the essay gives them: Dark Elves +1 damage every 4 levels; High Elves immune to paralysis; Bretons take half damage from spells and resist on a save; Redguards +1 hit and damage with daggers and bows every 3 levels (the manual says otherwise; UESP: +3); Wood Elves +1 with all melee every 3 levels; Nords resist cold; Argonians swim fast; Khajiit climb fast (Character Creation).
Class abilities: Knights repair equipment, Barbarians immune to poison, Acrobats harder to hit; the Sorcerer regains no spell points and has the most, 300 (Character Creation; Magic System).
Each class has an experience band (A fastest, E slowest: mages); past level 10 each level needs 1.5 times the last (Character Creation).
A level-up gives a random 3 to 5 or so points to place; Endurance adds hit points at each level, not back-dated; Knights start with an 18-sided hit die (Character Creation).
Ten save slots (Character Creation). Saving is refused in taverns, shops and temples, not the mages' guild (Thievery).

## Combat and rolls
The saving throw: a roll of 1 to 100 above the class's threshold halves the damage (Difficulty & Combat).
A second roll picks where a hit lands, against that part's armour (Difficulty & Combat).
The player's chance to hit has 12 factors (level, agility, willpower, luck, the enemy's armour and shield...); monsters hit at a flat 20% (Difficulty & Combat).
A critical hit's chance by class and level (an Assassin's 3 × the level) does the weapon's most damage (Difficulty & Combat).
Armour class is THAC0-like, lower better; amulets, belts, bracelets and torcs add to every part by their material (Dungeon Crawling).
Loot is drawn when the pile is clicked, so reloading before a click draws again (Difficulty & Combat).
Human enemies scale with the player's level, other monsters don't (Difficulty & Combat).
Towns at night spawn enemies; the wilderness less (Difficulty & Combat; The Wilderness).
Diseases from rats and corpses; the portrait's colour shows a disease, a poison or a curse (Difficulty & Combat).

## Monsters
23 monsters in five kinds: humanoids, beasts, undead, elementals, demons (Bestiary).
Spiders paralyse at most 15% of the time; High Elves are immune (Bestiary).
Trolls and vampires regenerate unless killed by magic: other damage knocks them out (Bestiary).
Ghosts drain spell points through shields and reflection; ghosts, wraiths and vampires vanish when killed (no loot) unless paralysed first (Bestiary).
Vampires need dwarven weapons or better, 500 hit points; liches mithril or better, 750, shock spells; fire daemons mithril, 350, immune to fire (Bestiary).
Ice and iron golems have damage auras; iron golems take half from fire and frost and are healed by shock; stone golems throw boulders, double damage from shock (Bestiary). See quirk `aura_own_coordinates`.
Medusas resist paralysis and magic (Bestiary). Silver weapons do double damage to undead; silver armour stops diseases (Bestiary).

## Magic and the spellmaker
Spells can make and remove walls and floors (Passwall, Wall of...), and can be cast while paralysed (Magic System).
Shalidor's Mirror: 40% plus 2% a level to reflect (Magic System).
The spellmaker's cost overflows past 65535 and wraps to near zero, the gold price too; the spellmaker crashes easily (Magic System). Candidate quirk.
A spell costing more than the most spell points can't be cast; costs fall with the level (Magic System).

## Thievery
Stealing's chance by class, level, agility and intelligence, luck a little (Thievery).
Lockpicking: 25% for every class plus a share of the level; a lock too strong never opens whatever the tries; bashing damages the contents and the weapon (Thievery).
A failed steal: the target vanishes and a guard appears to kill; a new place (a gate, a building) forgets the crime (Thievery).
Stores and the mages' guild are robbed from their menus (Thievery).

## Services
Equipment stores' smith is the same picture everywhere; a sale's listed price is never reached, at most 99% even with 100 personality (The Towns & Buildings).
Haggling: the keeper answers with a middle price (The Towns & Buildings).
Holidays halve prices or make services free (The Towns & Buildings). Stores' stock is the same in every copy (The Towns & Buildings).
Repair takes days and restores an item's charges (The Towns & Buildings).
The temple's blessing: a hidden stat raised by every 5 gold given, lasting about a month, lost by saving and loading, and also given to the enemies' hit chance (The Towns & Buildings). Candidate quirks; see quirk `temple_blessing_same_day_lost`.
Taverns: rooms for up to 99 days, the size changes nothing; jobs; drinks (The Towns & Buildings).
Drunkenness in stages of an hour each: Strength, Endurance and Luck up, Intelligence, Agility, Speed and Personality down, by the drink's price; Endurance sets the tolerance; an attribute at 0 kills (The Towns & Buildings).
A Breton at 100 Endurance: the tolerance too high makes a drink do nothing, the opposite, or kill at once (The Towns & Buildings). Candidate quirk.
The mages' guild sells potions (weightless), magic items, spells, the spellmaker and identification; identification's price tells an item's worth (The Towns & Buildings).
A palace's ruler offers work only to stronger characters (The Towns & Buildings).
Right-clicking a service's door on the town map marks it (The Towns & Buildings).

## The world
The wilderness: 66 hand-made blocks stitched by a seed of the town's name's first four letters, so towns with alike names share it (Rockgrove, Rockpark), at most 64 × 64 blocks, looping back to the same town; never to another town (The Wilderness).
Its dungeons: crypts of one level, castles and towers of 3 or 4, caves as large as the quest dungeons, revisitable for new monsters and loot (The Wilderness).
Towns, dungeons and shop names were drawn at Bethesda once and are the same in every copy (The Towns & Buildings).
Three sizes of settlement; one mages' guild and one palace a town (The Towns & Buildings).
Citizens of a province's race; the name generator draws on other fantasy and history (NPCs).

## Side quests
Tavern jobs: delivery, retrieval, escort, two days, 50 XP a level, under 100 gold (Sides Quests Overview; The Types of Quests).
Palace jobs: their chance 5% a level from 0 at level 1; reputation needed; up to 10000 gold and 500 XP a level; capture a criminal, rescue an heir (a one-level dungeon with a random boss in the room), hunts, deliveries to another town with a tight time (The Types of Quests).
A delivery's faction (Thieves Guild, Dark Brotherhood...) may attack on arrival or at an inn's rest (The Types of Quests).
A palace job's monster is drawn whatever the player's level (The Types of Quests).
Early reviews: a job's time limit shorter than the journey made some impossible (Bethesda never changes).

## Artefacts
Each artefact belongs to some provinces; rumours there lead to a tavern, a dungeon with a map, then the artefact's dungeon; the Imperial City's rumours cover all (Artefacts).
A refused artefact quest can be taken later; one artefact at a time; it can't be sold or dropped; classes barred from it never hear of it (Artefacts).
An artefact breaks after its uses and goes elsewhere; a smith's repair restores it; one at the smith lets another be sought (an exploit) (Artefacts).
The Oghma Infinium: 50 attribute points, then gone; King Orgnum's Coffer: 1 to 100 gold a day, gone after 10000; the Ebony Blade has steel's damage with ebony's reach (Artefacts).

## The main quest
Ria's first vision comes after level 2 (the record's level 1) and names Fang Lair (Assembling the staff). See quirk `first_vision_part_level_one`.
Each piece: a ruler or a guild points to a dungeon with a map or an item, then the piece's dungeon; each dungeon has riddles, a wrong answer brings monsters and another try (Assembling the staff).
After each piece Tharn's vision and one of his minions attacks (Assembling the staff).
The quest's items are kept in a sequence: going back to Stonekeep after its parchment gives the next item (the first piece), and again, to the Jewel of Fire, whose touch ends the game: the speedrun (Assembling the staff). Candidate quirk: the step's item given by the step, not by the dungeon.
No way out of a quest dungeon but walking back (Assembling the staff).
Tharn shields and teleports away before 0 hit points, leaving the Mithril Key; the Jewel ends him (Facing Tharn).

## Mods and other projects
Nexus mods: TES Arena Remapped (WASD, jump on Space), Clean UI, Divine Intervention (a save editor that moves the player), Eye of Nocturnal (draw distance), Skyrim sounds, Better Lighting (Mods).
WinArena: a viewer of Arena's assets and animations; OpenTESArena: the open source engine, then without gameplay (Dungeon Crawling; The Age of Arena).
