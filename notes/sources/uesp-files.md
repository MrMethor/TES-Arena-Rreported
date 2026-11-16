# uesp-files

<!-- What this source says, in the agent's own words, a heading a subject and a line a fact, with where in the source; read 2026-11-16. rrc searches these lines (D185). -->

https://en.uesp.net/wiki/Arena:Files (read in the built-in browser) is a downloads page: the game, patches, translations,
save editors, saves, utilities and mods; not file formats. The formats and the program's tables are on
https://en.uesp.net/wiki/Arena_Mod:Technical_Reference, read with it and kept here.

## Saved games
Ten slots; every file of slot n ends in .0n (.00 to .09) (Saved Games, Exporting Arena Save-Games (DOS)).
NAMES.DAT holds the slots' names, 48 bytes each padded with zeros, with no link to the files but the slot's number (Exporting Arena Save-Games (DOS)).
SAVEENGN.0n has encrypted parts, each byte by its own key, nibble by nibble; the player's level at +06, stored as level less one, 87h for level 1 (Technical Reference, SAVEENGN.0x, Encryption, Level).
LOG.0n is the logbook: entries start with & and end with a space and *, the date first as the entry's title ended by 0D 0A; 0A breaks lines, the logbook doesn't wrap (Technical Reference, LOG.0x).
Before 1.07 LOG.0n is kept under 2000 bytes by dropping the oldest entry; 1.07 keeps them all (Technical Reference, LOG.0x).

## The program's tables (A.EXE 1.06 offsets; 1.07's differ)
Stats are bytes over 0..255 shown as 0..100: divide by 2.56 (some hand-made tables used 2.55) (Technical Reference, 2.56 Divisor).
Tables run in fixed orders: classes Mage to Knight (18), races Breton to Argonian (8), male then female, stats STR INT WIL AGI SPD END PER LUC, monsters Rat to Lich (23) (Sort Order).
Listed tables: base player stats, monster stats, loot chances, class hit die, monsters without corpses, monster levels, hit point ranges (words), experience (dwords), damage ranges, wilderness block lists A to F, the drink list (21, 15 used) (Game Code).
Starting health: a health die plus the endurance bonus below 1 gives 1 + 25; an endurance bonus of -1 with the same die leaves 24, a rare exception (Notes). Candidate quirk.
Ria's visions stop when the player holds eight staff pieces (the limiter byte 8; 1.07 at 0x22BEC) (Notes).
The blurred automap after a load: the game unpacks the saved map in another order than it packed it; 1.07's fix moves a shift (C0 C4 02) before the 14 bytes at 0x281E9 (Notes). Candidate quirk with its fix (see uesp-bugs, Blurry Maps).

## Tools, mods and translations named
Tools: ArenaToolBox (BSATool and TemplateEditor), ArenaSuite (BSA unpack and repack, image conversion, INF decryption, a font editor), WinArena (with source), ArenaFile, bsa_f-ex, project4 (IMG to BMP); see arena-tools (Misc Utilities).
Bug-fix mods tell of the original's own faults: Sound Patch removes clicks from the audio files; OpeningFix fixes the slides between the title and the main menu; IntroFix fixes the new game's slides (Uriel Septim IV to VII, punctuation) (Mods). The port draws these as the original's files have them.
Patches 1.04 to 1.06 and the manual are there too (Official Patches and Utilities); see uesp-patch.
