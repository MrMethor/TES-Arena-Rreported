//! A riddle's answer (ACD.EXE+29852), asked by the command keys' message step (`+00550`) while the message
//! showing is the riddle's question (`riddle_text`, which `+0073A` parsed from a `^` text: `texts::riddle_parsed`).
//!
//! The answer's buffer (DS:1044) is emptied and the text editor runs in it (`+09EE5`): at x 32h, 10 rows below the
//! question's last line (`text_row`, DS:ADB8), 78h by 0Ah, 1Ah characters at most, in the message's font and
//! colour. Ended, each answer line (a `:` line from `riddle_answers`, copied to DS:1064 to its CR) is compared
//! with the text, letters' case aside (`+09C2C`); the scan stops at a `` ` `` or the texts' 0.
//!
//! - Right: the message becomes the right reply (`riddle_right`); unless the level has no locks (quirk
//!   `riddle_right_untaken_without_locks`), each lock whose key is `riddle_right_lock` opens, and the text's entry
//!   (`cell_text_entry`) is taken (its cell FFFFh).
//! - Wrong: the message becomes the wrong reply (`riddle_wrong`), and each lock whose key is `riddle_wrong_lock`
//!   opens.
//!
//! A lock opened: its door's map word | 200h, the door's sound by its kind (the word's low byte >> 6,
//! `door_sounds`) played at the loop's counter for a cell (quirk `riddle_door_sound_cell_counter`), and the lock
//! FFFFh. Back in `+00550`: a reply of 0 ends the message (its timer 0), and `riddle_text` is 0.

use rrc_runtime::Tick;

use crate::drawn::Drawn;
use crate::editor::{self, Editor, Polled, Running};
use crate::{Arena, texts, unported};

/// The editor's box (`+29859`..`+29873`): its x, its size, the characters at most.
const AT_X: u16 = 0x32;
const SIZE: (u16, u16) = (0x78, 0x0A);
const MOST: u16 = 0x1A;
/// The answer's buffer's length (DS:1044 to DS:1063, where the answers' copy begins).
const BUFFER: usize = 0x20;
/// The message's colour (`+00570`), which the editor draws in.
const COLOUR: u8 = 0xF0;

impl Arena {
    /// `+00594`, `+29852`: the question drawn, the answer's buffer emptied, the editor begun (its box kept, its
    /// text drawn, the buffer copied; the key queue emptied).
    pub(crate) fn riddle_asked(&mut self, tick: &Tick) {
        let top = self.level.view_rect.get(3).copied().unwrap_or(0).wrapping_sub(self.message.height);
        let at = self.message.text.wrapping_sub(self.level.texts_offset);
        let Some(row) = texts::message_last_row(&self.level, at, top) else {
            unported("a riddle's question of no line: its editor below the text drawn before it (ACD.EXE+29859)");
            return;
        };
        // DS:1044's first byte 0; the bytes after it are what the buffer held before, which an insert within the
        // text reads (`Editor::unknown_after`).
        editor::empty_key_queue(tick);
        let mut editor = Editor::new(vec![0u8; BUFFER], (AT_X, row.wrapping_add(10)), SIZE, MOST, false);
        editor.unknown_after = true;
        editor.in_texts = true;
        self.texts_made(b"");
        self.drawn.extend([
            Drawn::EditorBox { at: editor.at, size: SIZE, font: crate::interface::MENU_FONT, colour: COLOUR },
            Drawn::Text { text: editor.text().to_vec(), cursor: editor.cursor, copied: true },
        ]);
        editor::empty_key_queue(tick);
        self.riddle_editor = Some(Running { editor, ..Running::default() });
    }

    /// A tick at the riddle's editor's wait. True when it ended.
    pub(crate) fn riddle_tick(&mut self, tick: &Tick) -> bool {
        self.riddle_poll(tick, false)
    }

    /// The editor's waits from their wait on: reached in the pass (`arrived`), a wait is the next tick if the hit
    /// counts; else polled, and on. Ended, the answer taken (`riddle_answered`) and the message step's end; true.
    pub(crate) fn riddle_poll(&mut self, tick: &Tick, mut arrived: bool) -> bool {
        let (mut polled, mut passed) = (0u64, 0u64);
        let mut sync = self.riddle_editor.as_ref().map_or("key", |r| r.wait.sync());
        loop {
            if arrived {
                if self.arrives(sync, tick, polled, passed) {
                    return false;
                }
                passed += 1;
            }
            polled += 1;
            arrived = true;
            let Some(mut running) = self.riddle_editor.take() else {
                unported("a riddle's editor the port didn't begin (a transplant in its wait)");
                return true;
            };
            match self.edit_poll(tick, &mut running) {
                Polled::Again => {
                    let now = running.wait.sync();
                    self.riddle_editor = Some(running);
                    if now != sync {
                        (sync, polled, passed) = (now, 0, 0);
                    }
                }
                Polled::Ended(_) => {
                    let typed = running.editor.text().to_vec();
                    self.riddle_answered(tick, &typed);
                    // +0059C: a reply of 0 ends the message; +005A9: the riddle's question forgotten.
                    if self.message.text == 0 {
                        self.message.timer = 0;
                    }
                    self.level.riddle.text = 0;
                    return true;
                }
            }
        }
    }

    /// `+29885`: the typed text against each answer line, then the reply and the locks.
    fn riddle_answered(&mut self, tick: &Tick, typed: &[u8]) {
        let memory = texts::level_memory(&self.level);
        let byte = |at: usize| memory.get(at).copied().unwrap_or(0);
        let mut at = usize::from(self.level.riddle.answers.wrapping_sub(self.level.texts_offset));
        let right = loop {
            // +2988D: the line after the `:`, to its CR or the 0.
            at += 1;
            let start = at;
            let mut answer = Vec::new();
            loop {
                match byte(at) {
                    0x0D | 0 => break,
                    b => answer.push(b),
                }
                at += 1;
            }
            if same(typed, &answer) {
                break true;
            }
            // +298BD: on from the line's start to the next `:`, or a `` ` `` or the 0 (wrong).
            at = start;
            loop {
                match byte(at) {
                    b'`' | 0 => break,
                    b':' => break,
                    _ => at += 1,
                }
            }
            if byte(at) != b':' {
                break false;
            }
        };
        let riddle = self.level.riddle;
        let key = if right {
            self.message.text = riddle.right;
            riddle.right_lock as u8
        } else {
            self.message.text = riddle.wrong;
            riddle.wrong_lock as u8
        };
        let count = self.level.lock_count;
        if count == 0 {
            // +298E1, +29932: no locks, nothing more; a right answer's text not taken (quirk
            // `riddle_right_untaken_without_locks`).
            if right && !rrc_runtime::keeps("riddle_right_untaken_without_locks") {
                self.riddle_text_taken();
            }
            return;
        }
        for i in 0..usize::from(count) {
            let lock = i * 3;
            if self.level.locks.get(lock + 2).copied() != Some(key) {
                continue;
            }
            // +298F7: the lock's x and y as a word, its x doubled in its byte (`add bl,bl`, its carry lost).
            let (x, y) = (self.level.locks[lock], self.level.locks[lock + 1]);
            let at = usize::from(u16::from_le_bytes([x.wrapping_add(x), y]) >> 1);
            let Some(word) = self.map.as_deref_mut().and_then(|map| map.get_mut(at)) else {
                unported("a riddle's lock past the level's map, one opened before (ACD.EXE+298FB)");
                continue;
            };
            *word |= 0x200;
            let kind = usize::from((*word as u8) >> 6);
            // +2990A: the door's sound, at CX: the loop's counter (quirk `riddle_door_sound_cell_counter`).
            let cell = if rrc_runtime::keeps("riddle_door_sound_cell_counter") {
                u16::from(count) - i as u16
            } else {
                self.player.cell
            };
            if let Some(&sound) = self.level.door_sounds.get(kind) {
                self.play_sound(sound, cell, tick);
            }
            self.level.locks[lock] = 0xFF;
            self.level.locks[lock + 1] = 0xFF;
        }
        if right {
            self.riddle_text_taken();
        }
    }

    /// `+2996E`: the text's entry (`cell_text_entry`) taken: its cell FFFFh.
    fn riddle_text_taken(&mut self) {
        let entry = self.level.text_entry.wrapping_sub(crate::clicks::LEVEL_TEXTS);
        match self.level.texts.get_mut(usize::from(entry / 2)) {
            Some(word) if entry % 4 == 0 => *word = 0xFFFF,
            _ => unported("a riddle's text entry outside level_texts (ACD.EXE+29972)"),
        }
    }
}

/// `+09C30`: two texts the same to their zeros, a-z taken as A-Z.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_ascii_uppercase() == y.to_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::same;

    #[test]
    fn answers_compare_without_letters_case() {
        assert!(same(b"Sun", b"sun"));
        assert!(same(b"THE SUN", b"the sun"));
        assert!(!same(b"sun", b"sunk"));
        assert!(!same(b"", b"sun"));
        // Only a-z are folded: `{` (7Bh) is not `[` (5Bh).
        assert!(!same(b"{", b"["));
    }
}
