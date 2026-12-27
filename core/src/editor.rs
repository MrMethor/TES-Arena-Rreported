//! The text editor (ACD.EXE+09EE9): a line of text edited in place in its buffer, a key at a time from its key
//! wait (`+0A172`, the sync point `key`). The save screen edits a slot's name with it, and the character's
//! creation the character's name (`+17574`).
//!
//! Each round it draws the text over its box's background (`+0A0AE`), copies the screen (`+0946A`) and waits
//! for a key: Enter, or the right button (`+0A17E`'s wait for its release, `key_release`), ends it; Esc ends it
//! too where its caller lets it (`pointer_drawn` & 1000h, which it clears), else empties the text; backspace,
//! delete, Home and End edit; the arrows move the cursor, 5 retraces apart (`+06BE2`); a character from 20h is
//! put in at the cursor, the text at most `max` long. Ended, it waits for Enter to be let go (`+0A096`), and
//! empties the key queue (`+07112`).

use rrc_runtime::Tick;
use serde::{Deserialize, Serialize};

use crate::drawn::Drawn;

/// What a key did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Edited {
    /// Still editing.
    Editing,
    /// Enter or the right button: the text as it is.
    Done,
    /// Esc, where the caller lets it end the editing (it then clears its `pointer_drawn` bit 1000h).
    Cancelled,
}

/// The editor's own state (DS:A836 on): its buffer, as the program's memory holds it (a zero after the text),
/// the cursor (A83E), the text's length (A840), its most (A842), and its box (x, y at A836, A838; the size at
/// A844, A846). The cursor's blink count (A84C, `text_blink`) is the presentation's: only the cursor's drawing
/// reads it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Editor {
    pub buffer: Vec<u8>,
    pub cursor: u16,
    pub length: u16,
    pub most: u16,
    pub at: (u16, u16),
    pub size: (u16, u16),
    /// Whether Esc ends it (`pointer_drawn` & 1000h when it began).
    pub cancellable: bool,
    /// The buffer's bytes after its text are what it held before, which the port doesn't keep (a riddle's answer,
    /// DS:1044): an insert within the text, which ends it at the byte after its zero (quirk
    /// `editor_insert_keeps_zero`), isn't ported there.
    #[serde(default)]
    pub unknown_after: bool,
    /// Its buffer is the one the game's texts share, DS:1044 (`Arena::texts_first`).
    #[serde(default)]
    pub in_texts: bool,
}

impl Editor {
    /// `+09EE9` from its start: the buffer's text (to its zero), the cursor where `+0A1B9` puts it for a pixel
    /// offset of 0 (its start), the key queue emptied (`+07112`).
    pub fn new(
        buffer: Vec<u8>,
        at: (u16, u16),
        size: (u16, u16),
        most: u16,
        cancellable: bool,
    ) -> Editor {
        let length = buffer.iter().position(|&b| b == 0).unwrap_or(buffer.len()) as u16;
        Editor {
            buffer,
            cursor: 0,
            length,
            most,
            at,
            size,
            cancellable,
            unknown_after: false,
            in_texts: false,
        }
    }

    /// The text, to its zero.
    pub fn text(&self) -> &[u8] {
        let end = self
            .buffer
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(self.buffer.len());
        &self.buffer[..end]
    }

    /// A key from the key wait (`+09F56` on).
    pub fn key(&mut self, key: u8) -> Edited {
        if self.cursor > self.length && matches!(key, 0x08 | 0x7F) | (key >= 0x20 && key != 0xFF) {
            crate::unported(
                "the text editor with its cursor past the text (quirk editor_cursor_first_width): an insert's rep movsb \
                 moves the length less the cursor, a word, bytes back over the data segment",
            );
        }
        match key {
            0x0D => return Edited::Done,
            0x1B if self.cancellable => return Edited::Cancelled,
            0x1B => {
                (self.length, self.cursor) = (0, 0);
                self.set(0, 0);
            }
            // Backspace: the text from the cursor moved a place back (`+0A16B`, to its zero).
            0x08 if self.cursor != 0 => {
                self.length -= 1;
                self.copy_down(self.cursor, self.cursor - 1);
                self.cursor -= 1;
            }
            // Delete: from the one after the cursor.
            0x7F if self.cursor != self.length => {
                self.length -= 1;
                self.copy_down(self.cursor + 1, self.cursor);
            }
            0x0E => self.cursor = 0,
            0x0F => self.cursor = self.length,
            // The arrows; moving, they set the blink count 0 too (the presentation's).
            0x01 if self.cursor != self.length => self.cursor += 1,
            0xFF if self.cursor != 0 => self.cursor -= 1,
            0x08 | 0x7F | 0x01 | 0xFF => {}
            k if k < 0x20 || self.most == self.length || self.cursor == self.most => {}
            k => {
                if self.cursor == self.length {
                    // At the end: the character, then a zero after it.
                    self.put(k);
                    self.set(self.cursor, 0);
                } else {
                    // Within: the text from the cursor moved a place on, back to front (`rep movsb` with the
                    // direction flag set), which moves the zero after the text no further (quirk
                    // `editor_insert_keeps_zero`), the byte
                    // after it in the buffer ends the text then.
                    if self.unknown_after && rrc_runtime::keeps("editor_insert_keeps_zero") {
                        crate::unported(
                            "an insert within a text whose buffer's bytes after it the port doesn't keep (quirk \
                             editor_insert_keeps_zero)",
                        );
                    }
                    let moved = if rrc_runtime::keeps("editor_insert_keeps_zero") {
                        self.length
                    } else {
                        self.length + 1
                    };
                    for i in (self.cursor..moved).rev() {
                        let byte = self.get(i);
                        self.set(i + 1, byte);
                    }
                    self.put(k);
                }
            }
        }
        Edited::Editing
    }

    /// `+0A155`: the character at the cursor, the cursor and the length a place on.
    fn put(&mut self, k: u8) {
        self.set(self.cursor, k);
        self.cursor += 1;
        self.length += 1;
    }

    /// `+0A16B`: bytes copied from `from` to `to`, to the zero (copied too).
    fn copy_down(&mut self, from: u16, to: u16) {
        let (mut from, mut to) = (from, to);
        loop {
            let byte = self.get(from);
            self.set(to, byte);
            if byte == 0 {
                break;
            }
            (from, to) = (from + 1, to + 1);
        }
    }

    fn get(&self, at: u16) -> u8 {
        self.buffer.get(usize::from(at)).copied().unwrap_or(0)
    }

    fn set(&mut self, at: u16, byte: u8) {
        if let Some(b) = self.buffer.get_mut(usize::from(at)) {
            *b = byte;
        }
    }
}

/// `key_queue` (ACD.EXE+46646, DS:AC46): its read pointer (+4), its ring (DS:AC4C to DS:ACAF, +6), its count
/// (+6Ah), and the overflow flag (+0).
const READ: usize = 0x04;
const COUNT: usize = 0x6A;
const RING: u16 = 0xAC4C;
const RING_END: u16 = 0xACB0;
const QUEUE: u16 = 0xAC46;

/// `+0713C`, from the key wait: a key from the key queue if one waits (`+07306`: the program's own writes to the
/// queue, which later reads see: Rrecreate D97), else none.
pub fn take_key(tick: &Tick) -> Option<u8> {
    // Each read where its instruction makes it (a late read has the bytes that instruction read): +07143 tests
    // the count; +07306 tests it again (+0730B), reads the read pointer (+07314) and the key (+07318), and
    // lowers the count (+07328).
    let inputs = &tick.inputs;
    if inputs
        .at_site("ACD.EXE+07143")
        .u16_at("key_queue", COUNT / 2)
        == 0
    {
        return None;
    }
    inputs.at_site("ACD.EXE+0730B");
    let read = inputs
        .at_site("ACD.EXE+07314")
        .u16_at("key_queue", READ / 2);
    let key = inputs
        .at_site("ACD.EXE+07318")
        .u8_at("key_queue", usize::from(read.wrapping_sub(QUEUE)));
    let next = if read.wrapping_add(1) == RING_END {
        RING
    } else {
        read.wrapping_add(1)
    };
    let count = inputs
        .at_site("ACD.EXE+07328")
        .u16_at("key_queue", COUNT / 2)
        .wrapping_sub(1);
    inputs.write("key_queue", READ, &next.to_le_bytes());
    inputs.write("key_queue", COUNT, &count.to_le_bytes());
    inputs.write("key_queue", 0, &[0, 0]);
    Some(key)
}

/// The editor's waits as its caller runs them: the key's (`+0A172`, `key`), the right button's release
/// (`+0A17E`, `key_release`), Enter's (`+0A096`, `enter_release`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wait {
    #[default]
    Key,
    KeyRelease,
    EnterRelease,
}

impl Wait {
    pub fn sync(self) -> &'static str {
        match self {
            Wait::Key => "key",
            Wait::KeyRelease => "key_release",
            Wait::EnterRelease => "enter_release",
        }
    }
}

/// An editor running: its state, its wait, and how it ended while Enter is let go.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Running {
    pub editor: Editor,
    pub wait: Wait,
    pub ended: Option<Edited>,
}

/// What a poll of a running editor did: one more round of its wait, or it ended (how).
pub enum Polled {
    Again,
    Ended(Edited),
}

/// The keys the key wait makes nothing (83h to 8Eh), and the scan codes it reads.
const NO_KEYS: std::ops::RangeInclusive<u8> = 0x83..=0x8E;
const KEY_RIGHT: usize = 0x4D;
const KEY_LEFT: usize = 0x4B;
const KEY_ENTER: usize = 0x1C;

impl crate::Arena {
    /// One poll of a running editor's wait: the key's (update_mouse; the right button down, its release's wait; a
    /// key from the queue, or the arrows held, edits; Enter or Esc end it), the right button's release (ended as
    /// Enter), Enter's release (then the key queue emptied, `+07112`: its end).
    pub(crate) fn edit_poll(&mut self, tick: &Tick, running: &mut Running) -> Polled {
        match running.wait {
            Wait::Key => {
                self.mouse.update(&mut self.movement.buttons, tick);
                if self.movement.buttons & 2 != 0 {
                    running.wait = Wait::KeyRelease;
                    return Polled::Again;
                }
                // +0A0D9, +0A18F: the cursor's blink and the buffer copied, one poll more.
                match self.drawn.last_mut() {
                    Some(Drawn::Polls(n)) => *n += 1,
                    _ => self.drawn.push(Drawn::Polls(1)),
                }
                let key = match take_key(tick) {
                    Some(0) | None => {
                        let down = |site: &str, key: usize| {
                            tick.inputs.at_site(site).u8_at("key_down", key) != 0
                        };
                        if down("ACD.EXE+0A199", KEY_RIGHT) {
                            1
                        } else if down("ACD.EXE+0A1A0", KEY_LEFT) {
                            0xFF
                        } else {
                            return Polled::Again;
                        }
                    }
                    Some(k) if NO_KEYS.contains(&k) => 0,
                    Some(k) => k,
                };
                // +06BE2: the arrows held, 5 retraces apart.
                if matches!(key, 0x01 | 0xFF) {
                    self.retraces(5);
                }
                let cursor = running.editor.cursor;
                let edited = running.editor.key(key);
                if running.editor.in_texts {
                    self.texts_made(&running.editor.buffer);
                }
                if matches!(key, 0x01 | 0xFF) && running.editor.cursor != cursor {
                    self.drawn.push(Drawn::Arrow);
                }
                match edited {
                    // +0A0AE, +0946A: the text drawn again over its box, the buffer copied.
                    Edited::Editing => self.drawn.push(Drawn::Text {
                        text: running.editor.text().to_vec(),
                        cursor: running.editor.cursor,
                        copied: true,
                    }),
                    ended => {
                        running.ended = Some(ended);
                        running.wait = Wait::EnterRelease;
                    }
                }
                Polled::Again
            }
            Wait::KeyRelease => {
                self.mouse.update(&mut self.movement.buttons, tick);
                if self.movement.buttons & 2 == 0 {
                    running.ended = Some(Edited::Done);
                    running.wait = Wait::EnterRelease;
                }
                Polled::Again
            }
            Wait::EnterRelease => {
                if tick
                    .inputs
                    .at_site("ACD.EXE+0A096")
                    .u8_at("key_down", KEY_ENTER)
                    != 0
                {
                    return Polled::Again;
                }
                empty_key_queue(tick);
                // The text drawn over its box once more (`+0A0AE`), not copied.
                self.drawn.push(Drawn::Text {
                    text: running.editor.text().to_vec(),
                    cursor: running.editor.cursor,
                    copied: false,
                });
                Polled::Ended(running.ended.unwrap_or(Edited::Done))
            }
        }
    }
}

/// `+07112`: the key queue emptied (nothing waiting, its pointers at its start).
pub fn empty_key_queue(tick: &Tick) {
    tick.inputs.write("key_queue", 0, &[0, 0]);
    tick.inputs.write("key_queue", COUNT, &[0, 0]);
    tick.inputs.write("key_queue", 2, &RING.to_le_bytes());
    tick.inputs.write("key_queue", READ, &RING.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor(text: &str) -> Editor {
        let mut buffer = text.as_bytes().to_vec();
        buffer.resize(48, 0);
        Editor::new(buffer, (15, 32), (309, 9), 47, true)
    }

    fn typed(e: &mut Editor, keys: &[u8]) -> Edited {
        let mut last = Edited::Editing;
        for &k in keys {
            last = e.key(k);
        }
        last
    }

    #[test]
    fn keys_edit_the_text_as_the_original_does() {
        // The save screen's: typing at the start puts the name before EMPTY (the session saveload's "testEMPTY").
        let mut e = editor("EMPTY");
        assert_eq!(typed(&mut e, b"test\r"), Edited::Done);
        assert_eq!(e.text(), b"testEMPTY");
        // End, backspace, Home, delete, the arrows.
        let mut e = editor("abc");
        typed(&mut e, &[0x0F, 0x08, 0x0E, 0x7F, 0x01, b'X']);
        assert_eq!((e.text(), e.cursor), (&b"bX"[..], 2));
        // At its most, nothing more goes in; Esc empties it where it can't end it.
        let mut e = editor("abc");
        e.most = 3;
        typed(&mut e, b"zz");
        assert_eq!(e.text(), b"abc");
        e.cancellable = false;
        typed(&mut e, &[0x1B]);
        assert_eq!((e.text(), e.length, e.cursor), (&b""[..], 0, 0));
        assert_eq!(editor("abc").key(0x1B), Edited::Cancelled);
    }

    #[test]
    fn a_character_put_in_moves_the_text_but_not_its_zero() {
        // "ab" then garbage after its zero: putting X before b leaves the garbage after "aXb".
        let mut e = editor("ab");
        e.buffer[3] = b'?';
        e.key(0x01);
        e.key(b'X');
        assert_eq!(e.text(), b"aXb?");
    }
}
