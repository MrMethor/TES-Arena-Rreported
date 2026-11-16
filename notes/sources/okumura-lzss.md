# okumura-lzss

<!-- What this source says, in the agent's own words, a heading a subject and a line a fact, with where in the source; read 2026-11-16. rrc searches these lines (D185). -->

https://okumuralab.org/~okumura/compression/ (its index page is mostly garbled Japanese) and its history page,
https://okumuralab.org/~okumura/compression/history.html (read with WebFetch, 2026-11-16). The codecs themselves are in
Rrecreate's runtime (runtime/src/codecs.rs), checked against what Arena loaded.

## LZSS
Haruhiko Okumura's LZSS: written for a magazine in 1987, uploaded to the PC-VAN BBS on 1988-05-01; a window of the last 4096 characters, matches as a position and a length (history page).
Hobbyists' improvements of it led to Kazuhiko Miki's LArc archiver (history page).
The page names no licence (history page). Arena's IMG files with flag bit 2 use lzss.c's LZSS (notes/files.md); the runtime's lzss: a ring of 4096 bytes filled with spaces (codecs.rs).

## LZHUF
Haruyasu Yoshizaki ("Yoshi") replaced LZARI's arithmetic coding (Okumura's LZSS with adaptive arithmetic coding) by dynamic Huffman coding: LZHUF; he later sped up the dictionary search with a PATRICIA tree (history page).
LZHUF rewritten in assembler became LHarc, then LHA (history page).
Arena's MIF chunks MAP1 and FLOR, and IMG with flag bit 3, use LZHUF after a u16 size (notes/files.md); the runtime's lzhuf follows lzhuf.c, input past its end read as zeros (codecs.rs).
