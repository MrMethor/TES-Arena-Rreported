# uesp-glitches

<!-- What this source says, in the agent's own words, a heading a subject and a line a fact, with where in the source; read 2026-11-16. rrc searches these lines (D185). -->

https://en.uesp.net/wiki/Arena:Glitches redirects to Arena:Bugs (read in the built-in browser); its glitches are that
page's Positive Bugs section, the exploits. Each is a candidate quirk to read in the code and, if it changes the
game's state, to register with a switch (D160, D163).

## Spells and spell points
Cancelling an offensive item's spell with a right click at the target choice adds spell points, as many as the last cast spell cost; past the maximum too; about 80 in a row crash (Positive Bugs, Increase Spell Points). Candidate quirk, near the port's right click work item.
A custom spell draining Speed by more than 2 fills the target's spell points; by 1 it does nothing, by 2 it crashes; with other effects its cost is absurd; said fixed in 1.07 (Drain Speed/Restore Spell Points).
A spell chosen at a new game's start and neither cast nor cancelled carries over into another new game (Starting a New Game with a Free Spell).

## Repair, inns and money
Offering 1 gold, 13 gold, or saying 8192 days at a blacksmith's repair makes the repair cheap or immediate; on 1.03 a repair goes ahead without the gold (Cheap Repairing). Candidate quirk: the repair's arithmetic.
After buying a room and reloading a save from before it, the camp button still sleeps in the inn: the occupied rooms aren't cleared on a load (Free Rooms at Inns). Candidate quirk.
At most 256 loot piles are kept; past that the oldest stop working, and come back filled from the current area's table (Easy Gold, Loot Pile Limit). Candidate quirk: the list's wrap.
Going down a dungeon's stairs and back up adds items to its treasure piles each time (Increased Treasure Piles). Candidate quirk.
Village palaces' torture chambers hold a body that is a loot pile with about 10000 gold (Village Palaces).

## Items and quests
Putting a used artifact in for repair lets another artifact quest be given (Multiple Artifact Quests).
The Necromancer's Amulet and Warlock's Ring can be worn beside another amulet or ring if equipped last (Artifact Stacking).
On 1.07 quest items aren't removed from dungeons: looting Stonekeep's parchment seventeen times ends the main quest (Main Quest Shortcut).
A wall made over water opens on a random tower (Create Tower Spell).
A dungeon's automap is sometimes revealed whole (Dungeon Map Completely Revealed).
