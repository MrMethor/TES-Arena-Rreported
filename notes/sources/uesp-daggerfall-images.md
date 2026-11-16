# uesp-daggerfall-images

<!-- What this source says, in the agent's own words, a heading a subject and a line a fact, with where in the source; read 2026-11-16. rrc searches these lines (D185). -->

https://en.uesp.net/wiki/Daggerfall_Mod:Image_formats (read in the built-in browser): Daggerfall's picture formats, whose
IMG, CIF and CFA come from Arena's with differences; each field is checked against Arena's own reader (notes/files.md).

## Palettes
Pictures are palette indices; a PAL file is 768 bytes (256 colours of 3 bytes), a COL file 776 (an 8-byte header and the 768): the kind is known by the length (Palette file format, Reading Palette Files).
The first colour is taken as the transparent one (Reading Palette Files). Arena's CHARSHT.COL has the same 8 bytes then 768 (notes/files.md).
Colour translation tables map one index to another for fog, light and underwater, instead of more palettes (Colour Translation file format).

## IMG, CIF, CFA
An IMG holds one picture: a 12-byte header, then the header's pixel data length of bytes, compressed as its compression field says (IMG file format, Reading IMG Files). Arena's header flags differ: bit 2 LZSS, bit 3 LZHUF (notes/files.md).
A CIF holds several pictures, each an animation of one or more frames; FACES.CIF is really an RCI and WEAPON09.CIF has no root wielded picture (CIF file format, Reading CIF Files).
CFA came from Arena; Daggerfall's is a cut-down version that doesn't read Arena's, and CIF likely grew from it (CFA file format).
An RCI is uncompressed frames of one size one after another, the file a multiple of width times height (RCI file format).
Textures: TEXTURE.000 to .511 (472 files), several pictures each, four ways of decoding them (Texture file format).
