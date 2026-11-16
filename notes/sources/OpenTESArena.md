# OpenTESArena

<!-- What this source says, in the agent's own words, a heading a subject and a line a fact, with where in the source; read 2026-11-16. rrc searches these lines (D185). -->

https://github.com/afritz1/OpenTESArena (read through gh api, 2026-11-16; active that day): a C++ reimplementation. Its own
reading of the files and the look; not the original's code paths, rolls or bugs. Cited as prior-art:OpenTESArena.

## The program's data: data/exe/acdExeStrings.txt
Key-value offsets into ACD.EXE for its constant data, by section: Calendar, Camping, CharacterClasses, CharacterCreation, CityGeneration, Dialogue, Entities, Equipment, Items, Light, Locations, Logbook, Math, Meta, Quests, Races, RaisedPlatforms, Services, Status, Thieving, Travel, UI, Weather, Wilderness (data/exe/acdExeStrings.txt).
Its offsets are the port's image offsets: WeaponNames=0x3DC04 holds Staff, Dagger, Shortsword at ACD.EXE+3DC04, and MonthNames=0x3EB98 Morning Star at ACD.EXE+3EB98 (checked with rrc peek mainload --tick 1, 2026-11-16). Each is still taken from a tool (rule 9).
Weapons: WeaponNames 0x3DC04, WeaponWeights 0x3DCB0, WeaponBasePrices 0x3DCD4, WeaponQualities 0x3DCE6, AllowedWeapons 0x36385 (acdExeStrings.txt, [Equipment]).
Animations: CreatureAnimationFilenames 0x3E7FF, citizens' 0x41C0A and 0x41C31, CFA humans with weapons 0x423DD, CFA weapon animations 0x42411, EffectAnimations 0x3F508 (acdExeStrings.txt).
aExeStrings.txt has the same for the floppy A.EXE.

## Creatures and entities (src/Assets/ExeData.h, ExeDataEntities)
Per creature (1-based races, rat 1): names (23), levels, hit point min/max, base experience (experience = base + max HP times a multiplier), sounds, damage min/max, magic effects, scales in 1/256ths (0 is 100%), blood effect, disease chances (negative values special), 8 attributes (255 is 100), loot chances.
Creature animations' .CFA names, '@' replaced by 1 to 6 for the angle; an extra entry for the final boss.
Guards: chances, least levels by city type, equipment; random citizens' .CFA names by climate (winter, desert, temperate).

## Flats and their animations (src/Entities/ArenaAnimUtils.h)
A .CFA entity faces 8 directions; animation IDs from 6 are mirrored and map to a non-mirrored one (Directions, FirstMirroredAnimID).
Static .DFA flats animate at 1/12 s a frame, looping, idle and activated alike (StaticIdleSecondsPerFrame). Its own timing: the original's is by ticks; check against a run.
Creatures: idle 1/12 s, look 1/8 s, walk 1/12 s, attack 1/14 s, death 1/12 s; look frames 6,0,7,0; walk 0 to 5; attack 8 to 11, the hit at frame 10.
Citizens idle at 1/3 s on frames 6,7,8 and walk 0 to 5; a dead human is DEADBODY.IMG; a dropped item's pile EQUIPMEN.IMG.
*ITEM 32 to 54 are creatures, 55 to 72 human enemies, the final boss a special case at the end of the humans; streetlights are flat 29, hardcoded, given a light and switched on and off.
A sprite's displayed size comes from its texture's size and a scale value, with .INF modifiers (the scaling functions).

## Where else (src folders)
Assets: the file readers: ArenaLevelLibrary, CFAFile, CIFFile, COLFile, DFAFile, FLCFile, IMGFile, INFFile, LGTFile, MIFFile, RCIFile, RMDFile, SETFile, CityDataFile, ExeUnpacker, Compression, ArenaSave (src/Assets).
Voxels: doors (VoxelDoorAnimationInstance, VoxelDoorDefinition), chasms (ArenaChasmUtils) (src/Voxels).
Player: ArenaWeaponUtils, WeaponAnimation, CharacterCreationState, CharacterLevelUpState (src/Player).
Interface: AutomapUiState, CharacterSheetUiMVC, CinematicUiState, LogbookUiState, WorldMapUiState, ProvinceMapUiState (src/Interface).
World: ArenaCityUtils, ArenaInteriorUtils, ArenaWildUtils, MapGeneration, LockDefinition (src/World); also Combat, Spells, Time, Weather, Sky folders.
Already used by the port: ArenaTypes.h (saves, SpellData's 85-byte records), AutomapUiMVC, LogbookUiState, WorldMapUiState (notes/saves.md, notes/systems.md).
