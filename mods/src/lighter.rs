//! A lighter picture, for dark dungeons on a bright screen: the dark colours are lifted most, black and white stay.

use arena_core::{Arena, Screen};
use rrc_platform::mods::{About, Mod, Now, Options};
use rrc_runtime::present::Frame;

/// The most a VGA colour's part is.
const FULL: f32 = 63.0;

#[derive(Default)]
pub struct Lighter {
    /// What each value of a colour's part is shown as.
    shown: Vec<u8>,
}

impl Lighter {
    /// Lifted by `tenths`: the curve's exponent is 1 / (1 + tenths / 10).
    fn by(tenths: i64) -> Lighter {
        let lift = 1.0 / (1.0 + tenths as f32 / 10.0);
        Lighter { shown: (0..=FULL as u8).map(|c| ((f32::from(c) / FULL).powf(lift) * FULL).round() as u8).collect() }
    }
}

impl Mod<Arena, Screen> for Lighter {
    fn about(&self) -> About {
        About::new("lighter", "A lighter picture").number("by", "How much lighter", 1..=10, 3)
    }

    fn set(&mut self, options: &Options) {
        *self = Lighter::by(options.number("by"));
    }

    fn picture(&mut self, _: &Now<Arena, Screen>, frame: &mut Frame) {
        for c in &mut frame.palette {
            *c = self.shown.get(usize::from(*c)).copied().unwrap_or(*c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_colours_are_lifted_and_none_goes_past_white() {
        for tenths in 1..=10 {
            let shown = Lighter::by(tenths).shown;
            assert_eq!((shown.len(), shown[0], shown[63]), (64, 0, 63));
            assert!((1..63).all(|c| shown[c] >= c as u8 && shown[c] >= shown[c - 1]), "{tenths}: {shown:?}");
        }
        assert!(Lighter::by(10).shown[16] > Lighter::by(3).shown[16] && Lighter::by(3).shown[16] > 16);
    }
}
