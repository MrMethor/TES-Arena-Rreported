//! The player's death (`+26B14`): by a creature's blow (`+2AB71`), a spell (`+2A64A`'s harm), a status effect
//! (`+2F0C9`) or a zero attribute (`+268AF`). It marks the record dead and leaves the world loop at its pass's end;
//! the loop over places (`+00CAD`) then shows its cinematic and the game's main (`+0102E`) its main menu again.

use crate::missiles::Missiles;

/// `+26B14`: the player's record's flags | 100h (dead), `world_flags` | 80h (the world loop left at the pass's end),
/// the status records on the player let go (`+2EC54` with DS:01A4: each `status_free`, `interface_state` | 80h, then
/// the record's flags' low byte cleared, `+2EC7D`: poisoned, diseased...), and `+2A9DF` (`missiles_none`).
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
    *record_flags &= 0xFF00;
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

    /// `+29024`, the fatigue below 0: it is 0; with enemies active (`active_enemies`, DS:0FFB) "You drop from
    /// exhaustion and quickly fall prey to monsters...." (DS:7B6A) in a message box in 60h, DS:1036's tiles and DS:102C's
    /// font, and the death; else the view's rectangle cleared (`+04EFD`), then in water (`world_flags2` 10h without
    /// 4000h) "Fatigue overcomes you and sends you to a watery grave...." (DS:7B2F, the same look) and the death; else
    /// "You are so fatigued that you simply drop where you stand. One hour later...." (DS:7AE0 in 60h, the tiles and the
    /// font current: the world's, DS:1036's and DS:102C's), `rest_room` (DS:13C8) 1, an hour's recovery (`+2917C`) and 60
    /// minutes (`+0142D`).
    pub(crate) fn collapse(&mut self, tick: &rrc_runtime::Tick) {
        self.player.record.stamina = 0;
        let look = (crate::sheet_page::FONT, crate::interface::MARBLE, 0x60);
        let text = |at: u32| crate::choice::text(0x3BA00 + at);
        if self.counts.enemies != 0 {
            self.boxed_message_over_view(tick, text(0x7B6A), look);
            self.player_dies();
            return;
        }
        self.view_cleared();
        if self.flags.world2 & 0x10 != 0 && self.flags.world2 & 0x4000 == 0 {
            self.boxed_message_over_view(tick, text(0x7B2F), look);
            self.player_dies();
            return;
        }
        self.boxed_message_over_view(tick, text(0x7AE0), look);
        self.resting.room = 1;
        self.recover(1);
        // The minute's level check ran before its fatigue (no enemy, so it ran) and took the kill's flag: no new
        // level's screen in the hour.
        if self.advance_minutes(tick, 60) {
            crate::unported("a new level's screen in a collapse's hour (ACD.EXE+29087)");
        }
    }

    /// `+26864`, the minute's event's first: a zero attribute among the player's (`+26896`) is the player's death;
    /// then the first `enemies_in_use` creature records not dead (100h), but only with the player dead (`+2686B`'s JE:
    /// quirk `zero_attribute_creatures_when_dead`; fixed, with the player alive): one with a zero attribute its health
    /// 0 and harmed (`+268B8`: `+2B0B0`, `record_harmed`, on the first actor from DS:0C57 whose record it is, which
    /// only a kill of flags 1000h's looks for, `+2B252`). The harm leaves DS the data segment but on a capture, and the
    /// loop goes on in it (quirk `zero_attribute_loop_in_data_segment`; fixed, in the creatures' segment as before).
    pub(crate) fn zero_attributes(&mut self) {
        if self.player.record.attributes.contains(&0) {
            self.player_dies();
        }
        let dead = self.player.record.flags & 0x100 != 0;
        if dead != rrc_runtime::keeps("zero_attribute_creatures_when_dead") {
            return;
        }
        let n = usize::from(self.counts.enemies_in_use);
        for at in 0..n {
            let Some(c) = self.creatures.as_deref_mut().and_then(|c| c.get_mut(at)) else {
                break;
            };
            if c.flags & 0x100 != 0 || !c.attributes.contains(&0) {
                continue;
            }
            c.hp = 0;
            let person = c.flags & 0x1000 == 0;
            let record = (at * 1054) as u16;
            let actor = self.actors.iter().skip(15).position(|a| a.data == record).map(|i| 15 + i);
            if actor.is_none() && !person {
                crate::unported("a creature's kill with no actor: the original looks on past them (ACD.EXE+2B257)");
                return;
            }
            let harmed = self.record_harmed(Some(at), actor.unwrap_or(15));
            if harmed != crate::spell_effects::Harmed::Captured
                && at + 1 < n
                && rrc_runtime::keeps("zero_attribute_loop_in_data_segment")
            {
                // The rest of the loop with DS the data segment: record 1 there the player's items and the status
                // records, the later ones more of these and the actors.
                if n > 2 || at > 0 || self.data_segment_record_harmed() {
                    crate::unported(
                        "a zero attribute's loop harming the data segment as records (ACD.EXE+2688E, DS 3BA0h)",
                    );
                }
                return;
            }
        }
    }

    /// Whether `+26896` harms the data segment's bytes at 41Eh as a creature's record: not dead (`+40Dh`'s 100h,
    /// DS:082B: `status_records`' 459th byte on) and a zero among its attributes (`+29h`, DS:0447: the player's item
    /// 29 from its flags on and item 30's first three bytes).
    fn data_segment_record_harmed(&self) -> bool {
        let dead = self.spells.status.get(460).is_some_and(|b| b & 1 != 0);
        let item = |i: usize| self.player.record.items.get(i).map_or([0; 19], |item| item.to_record());
        let zero = item(29)[14..].contains(&0) || item(30)[..3].contains(&0);
        !dead && zero
    }

    /// `+00CE1`, the loop over places with the player dead: the clip the screen's (`clip_rect` 0, 0, 13Fh, C7h);
    /// unless the main quest has its nine pieces (DS:0F77 9), `+1ED99`'s cinematic: without a piece `vision.flc`
    /// (DS:8085) with template 57Ah, DS:9288 2Fh, with one `jagar.flc` (DS:8090) with 57Bh, F5h, each with
    /// `vision.xmi` (DS:809A, DS:80A5), `cinematic_song_kept` 0 and DS:A902 | 200h & FEFFh (it goes round). Then
    /// the main menu again (`game_over`).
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
        self.game_over(tick);
    }

    /// The loop over places' return (`+00D43`), the player dead or the game ended by the game menu's NEW GAME. A game
    /// begun new comes back to the game's main (`+010AE`: `main_menu_again`); one loaded from the main menu runs within
    /// it and comes back to `+011A7`, no carry: the menu's round again from `+010E2`, no intro, no song, `player_flags`
    /// left as they are.
    pub(crate) fn game_over(&mut self, tick: &rrc_runtime::Tick) {
        if self.menu_return != crate::FROM_MENU || !rrc_runtime::keeps("menu_load_game_end_skipped") {
            return self.main_menu_again(tick);
        }
        if !crate::story::recorded(tick) && tick.sync == "play" {
            self.drawn.push(crate::drawn::Drawn::Stops);
        }
        self.main_menu_round(tick);
    }

    /// The game's main as `start_game` returns with the player dead (`+010A3`): `player_flags` & 7FFFh (`+010B0`),
    /// DS:CB8A DS:9030's (the page frame, not kept), and `+010C9`: the clip the screen's (`+09A98`), the buffer
    /// cleared (`+0942A`, the presentation's), the intro again (`+01246`: the music let go, its song, its show), then
    /// the main menu's screen of buttons.
    pub(crate) fn main_menu_again(&mut self, tick: &rrc_runtime::Tick) {
        self.player.flags &= 0x7FFF;
        self.menu_return = crate::FROM_MENU;
        self.clip = crate::interface::SCREEN_CLIP.to_vec();
        self.music_driver.stop_song(tick);
        self.music_driver.start_song(&crate::music::name_at(crate::INTRO_SONG), self.settings.music_volume);
        if !crate::story::recorded(tick) {
            self.live_story = Some(crate::story::Live::new(crate::story::Show::Intro));
            // The place was left, its screen faded to black: a world pass's view isn't copied over it at its end.
            if tick.sync == "play" {
                self.drawn.push(crate::drawn::Drawn::Stops);
            }
            return;
        }
        let shown = self.show(crate::story::Show::Intro, tick);
        self.story = Some(shown);
        self.main_menu_first(tick);
    }
}
