//! Arena's random generator: `random_seed`, a 32-bit multiplier generator, and its pool (Rrecreate's
//! notes/state.md: the code, OpenTESArena's ArenaRandom and a run agree).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Random {
    pub seed: u32,
    /// The pool's words left, and how many a refill gives. The pool itself (on the heap) isn't ported:
    /// in the dungeon it's empty and `word` advances the seed.
    pub pool_left: u16,
    pub pool_size: u16,
}

impl Random {
    /// random_advance (ACD.EXE+06E10): the seed times 0x6D002D (7143469), the new high word.
    pub fn advance(&mut self) -> u16 {
        self.seed = self.seed.wrapping_mul(0x006D_002D);
        (self.seed >> 16) as u16
    }

    /// random_word (ACD.EXE+06EA8): the pool's next word while it has one, else `advance`.
    pub fn word(&mut self) -> u16 {
        self.advance()
    }

    /// ACD.EXE+06EEE: `low` + a word % (`high` - `low`). (The original divides by zero, and stops,
    /// when they are equal; no caller ported here does that.)
    pub fn range(&mut self, low: u16, high: u16) -> u16 {
        let word = self.word();
        if high == low {
            crate::unported(
                "a roll of no range: the original divides by zero and stops (ACD.EXE+06EEE)",
            );
        }
        low.wrapping_add(word % high.wrapping_sub(low).max(1))
    }

    /// ACD.EXE+16EE7: a word % `n`.
    pub fn below(&mut self, n: u16) -> u16 {
        self.range(0, n)
    }

    /// ACD.EXE+16EB2: a word % 100.
    pub fn percent(&mut self) -> u16 {
        self.word() % 100
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seed_advances_as_the_original_s() {
        // rrc watch cell random_seed --tick 401: 11E6902Dh, then 88B057E9h, 753473F5h, F9896211h.
        let mut random = Random {
            seed: 0x11E6_902D,
            ..Random::default()
        };
        assert_eq!(random.word(), 0x88B0);
        assert_eq!((random.word(), random.word()), (0x7534, 0xF989));
        assert_eq!(random.seed, 0xF989_6211);
    }
}
