//! The player's death (`+26B14`): by a creature's blow (`+2AB71`), a spell (`+2A64A`'s harm), a status effect
//! (`+2F0C9`) or a zero attribute (`+268AF`). It marks the record dead and leaves the world loop at its pass's end;
//! the loop over places (`+00CAD`) then shows its cinematic and the game's main (`+0102E`) its main menu again.

use crate::missiles::Missiles;

/// `+26B14`: the player's record's flags | 100h (dead), `world_flags` | 80h (the world loop left at the pass's end),
/// the status records on the player let go (`+2EC54` with DS:01A4: each `status_free`, `interface_state` | 80h), and
/// `+2A9DF` (`missiles_none`).
pub(crate) fn player_dies(
    record_flags: &mut u16,
    world: &mut u16,
    status: &mut [u8],
    missiles: &mut Missiles,
    active: &mut [u8],
    interface_stale: &mut bool,
) {
    *record_flags |= 0x100;
    *world |= 0x80;
    if crate::status_effects::status_release_player(status) {
        *interface_stale = true;
    }
    missiles_none(missiles, active);
}

/// `+2A9DF`: the missiles none (each of the 12 records' +11h, its passes, 0; `missile_count` 0; DS:0D5A 0, which
/// the port keeps none of: the spells write it before they read it) and each of the 8 active spells' +0Ah bit 0
/// cleared.
pub(crate) fn missiles_none(missiles: &mut Missiles, active: &mut [u8]) {
    for m in &mut missiles.records {
        m.life = 0;
    }
    missiles.count = 0;
    for i in 0..8 {
        if let Some(flags) = active.get_mut(i * 0x16 + 0x0A) {
            *flags &= 0xFE;
        }
    }
}

impl crate::Arena {
    /// `+26B14` on the game's state.
    pub(crate) fn player_dies(&mut self) {
        player_dies(
            &mut self.player.record.flags,
            &mut self.flags.world,
            &mut self.spells.status,
            &mut self.missiles,
            &mut self.spells.active,
            &mut self.interface.stale,
        );
    }

    /// `+26864`, the minute's event's first: a zero attribute among the player's (`+26896`) is the player's death;
    /// then the first `enemies_in_use` creature records not dead (100h), but only with the player dead (`+2686B`'s JE:
    /// quirk `zero_attribute_creatures_when_dead`; fixed, with the player alive): one with a zero attribute its health
    /// 0 and killed (`+268B8`, `+2B0B0`: not ported).
    pub(crate) fn zero_attributes(&mut self) {
        if self.player.record.attributes.contains(&0) {
            self.player_dies();
        }
        let dead = self.player.record.flags & 0x100 != 0;
        if dead != rrc_runtime::keeps("zero_attribute_creatures_when_dead") {
            return;
        }
        let n = usize::from(self.counts.enemies_in_use);
        let creatures = self.creatures.as_deref_mut().unwrap_or(&mut []);
        for c in creatures.iter_mut().take(n) {
            if c.flags & 0x100 == 0 && c.attributes.contains(&0) {
                c.hp = 0;
                crate::unported("a creature's death by a zero attribute (ACD.EXE+268B8)");
            }
        }
    }

    /// `+00CE1`, the loop over places with the player dead: the clip the screen's (`clip_rect` 0, 0, 13Fh, C7h);
    /// unless the main quest has its nine pieces (DS:0F77 9), `+1ED99`'s cinematic: without a piece `vision.flc`
    /// (DS:8085) with template 57Ah, DS:9288 2Fh, with one `jagar.flc` (DS:8090) with 57Bh, F5h, each with
    /// `vision.xmi` (DS:809A, DS:80A5), `cinematic_song_kept` 0 and DS:A902 | 200h & FEFFh (it goes round). Then
    /// back in the game's main, its main menu again (`main_menu_again`).
    pub(crate) fn death_cinematic(&mut self, tick: &rrc_runtime::Tick) {
        self.clip = crate::interface::SCREEN_CLIP.to_vec();
        let pieces = self.quest_byte(0x0F77);
        if pieces != 9 {
            let (flc, key, song, colour) = if pieces != 0 {
                ("jagar.flc", 0x57B, 0x80A5, 0xF5)
            } else {
                ("vision.flc", 0x57A, 0x809A, 0x2F)
            };
            self.music.cinematic_kept = 0;
            let after = crate::cinematic::After::Death { colour };
            if !self.cinematic_of(flc, key, song, tick, after) {
                return;
            }
        }
        self.main_menu_again(tick);
    }

    /// The game's main as `start_game` returns with the player dead (`+010A3`): `player_flags` & 7FFFh (`+010B0`),
    /// DS:CB8A DS:9030's (the page frame, not kept), and `+010C9`: the clip the screen's (`+09A98`), the buffer
    /// cleared (`+0942A`, the presentation's), the intro again (`+01246`: the music let go, its song, its show), then
    /// the main menu's screen of buttons.
    pub(crate) fn main_menu_again(&mut self, tick: &rrc_runtime::Tick) {
        self.player.flags &= 0x7FFF;
        self.clip = crate::interface::SCREEN_CLIP.to_vec();
        self.music_driver.stop_song();
        self.music_driver.start_song(&crate::music::name_at(crate::INTRO_SONG), self.settings.music_volume);
        if !crate::story::recorded(tick) {
            self.live_story = Some(crate::story::Live::new(crate::story::Show::Intro));
            return;
        }
        let shown = self.show(crate::story::Show::Intro, tick);
        self.story = Some(shown);
        self.main_menu_first();
    }
}
