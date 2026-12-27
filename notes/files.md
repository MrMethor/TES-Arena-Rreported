# The game's files

What the files are and how the port reads them (Rrecreate M5, D101-D106); the formats themselves are in
`knowledge/formats.toml`. Moved here from the handoff on 2026-11-12.

- `GLOBAL.BSA`: a u16 count, the members one after another, the directory of 18-byte entries at its end (`+06A52`).
- `*.MIF`: chunks; `LEVL`'s chunks; `MAP1` and `FLOR` a u16 size and LZHUF (`+0EAE4`, `+3137D`).
- `*.IMG` (`img_header`): by the flags, bit 2 lzss.c's LZSS (`+07608`), bit 3 LZHUF after a u16 size, none stored; a
  palette after when bit 8 is set; bits 0 and 1 no IMG of the archive has. Some `.IMG` members are headerless 64 x 64
  textures (the walls'): the picture format doesn't fit them.
- VOC sounds; XMIDI music.
- Checked against the cell session's memory (`rrc asset X --session cell`): `START.MIF/LEVL/MAP1` (50 rows of 100
  bytes, 256 apart, in the level grid `ACD.EXE+72C70`), `TITLE.IMG`, `GLOBAL.BSA/QUOTE.IMG`, `BASH.VOC`,
  `GLOBAL.BSA/ARROWFR.VOC` and `GLOBAL.BSA/DUNGEON2.XMI` equal what the original loaded.
- The level's texts (`core/src/texts.rs`): the MIF's `INFO` names the INF, a member of GLOBAL.BSA encrypted for `.INF` and
  `.TXT` (each byte XORed with its position plus the key's byte, DS:91A4, `+0683A`; the extensions at DS:9188,
  `+069F1`), its `@TEXT` section's texts in order; `+006BE`'s lookup.
- The sheet's palette CHARSHT.COL: 8 bytes, then 768 of 8-bit RGB.
- Static tables come from the original program through `rrc_runtime::original::program()` (D82), at their image
  offsets (the sine table at +46A3C, the movement zones, collision shapes, combat tables): never committed.
