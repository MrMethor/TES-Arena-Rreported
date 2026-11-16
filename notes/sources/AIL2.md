# AIL2

<!-- What this source says, in the agent's own words, a heading a subject and a line a fact, with where in the source; read 2026-11-16. rrc searches these lines (D185). -->

https://github.com/Tronix286/AIL2, cloned in Rrecreate's reference/AIL2 (git-ignored): Miles Design's Audio Interface
Library V2.14, its source released by John Miles on 2000-05-26 for anyone to use for any purpose (READ.ME, README.md).
What the port took from it is in notes/music.md.

## Which files
XMIDI.ASM: the XMIDI sequencer every music driver is assembled from, the card chosen by a define (SBPRO2 for Arena's SBP2FM.ADV) (XMIDI.ASM; notes/music.md).
YAMAHA.INC: the OPL synthesis: 18 voices on the OPL3, 6 of them 4-operator, 20 virtual slots, a timbre cache of 3584 bytes (YAMAHA.INC; notes/music.md).
Drivers built: ADLIB, ADLIBG, ALGDIG, CMS, MT32MPU, PASDIG, PASFM, PASOPL, PCSPKR, SBDIG, SBFM, SBP1FM, SBP2FM, SBPDIG, TANDY (.ADV).
Arena's SBP2FM.ADV (music) and SBPDIG.ADV (digitized sound) are byte-identical to this release's (notes/music.md).
AIL.H, AIL.INC, AIL.MAC: the API the game calls; AIL.ASM the API's own code; DMASOUND.ASM the DMA digitized sound.
Examples with source: XPLAY (XMIDI player), VOCPLAY, DIGIPLAY, STPLAY, MIXDEMO, MIDIFORM (MIDI to XMIDI), MLIST, MIDIREC, MIDILOG.
Timbre banks GM1.BNK and GM2.BNK; the MDI folder.

## Timing
The sequencer's service rate comes from the timer it is given; Arena drives it off the RTC's periodic interrupt at 256 Hz (notes/music.md, Timing).
