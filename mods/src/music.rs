//! The music by General MIDI: the songs' notes played with recorded instruments in place of the Sound Blaster's made ones
//! (Rrecreate D321). The songs were written for both, and the original plays them on a General MIDI card when it is started for
//! one (`notes/music.md`). The game's own music driver still says every note, when it comes and how loud: what changes is what it
//! sounds like.
//!
//! The instruments are GeneralUser GS's, by S. Christian Collins, cut down to those the songs use (`sound/`, its licence beside
//! it); on until the player chooses the Sound Blaster, at the person's word (2027-01-01).

use arena_core::{Arena, Screen};
use rrc_platform::mods::{About, Mod};

/// Made by Rrecreate's `platform/tools/trim-font.py` (`notes/music.md` has the command).
static FONT: &[u8] = include_bytes!("../sound/GeneralUser-GS-Arena.sf2");

pub struct Music;

impl Mod<Arena, Screen> for Music {
    fn about(&self) -> About {
        About::new("music", "Music").either("Sound Blaster", "General MIDI").on().explains(
            "General MIDI: recorded instruments, from the sound font GeneralUser GS. Sound Blaster: the card's synthesizer chip.",
        )
    }

    fn instruments(&self) -> Option<&'static [u8]> {
        Some(FONT)
    }
}
