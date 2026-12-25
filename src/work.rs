//! What a pass's view was made of (Rrecreate D275): the cells it walked, the walls' columns and pixels, the sprites' and so
//! on, counted as they are drawn. The original's passes take as long as what they draw does (`pace.toml`'s `[pass.drawn]`),
//! and a played port's take as long by these.

use std::cell::Cell;

/// What is counted.
#[derive(Debug, Clone, Copy)]
pub enum Kind {
    /// A cell of the view's walk in the map.
    Cell,
    /// A cell's side placed in the view, drawn or not.
    Side,
    /// A wall's column, and its pixels.
    Column,
    WallPixel,
    /// A pixel of the floor's or the ceiling's rows, lit, and as it is.
    FloorPixel,
    PlainPixel,
    /// A sprite, and its pixels.
    Sprite,
    SpritePixel,
    /// A cap's pixel (a polygon's).
    CapPixel,
    /// A block of the fog's layer.
    FogBlock,
    /// A record of the renderer's lists.
    Listed,
    /// A light added up at a point of the floor's or the ceiling's rows, and at a wall's or a sprite's.
    FloorLight,
    WallLight,
    /// A byte of a sprite's picture unpacked.
    Unpacked,
}

const NAMES: [&str; 14] = [
    "cell",
    "side",
    "column",
    "wall_pixel",
    "floor_pixel",
    "plain_pixel",
    "sprite",
    "sprite_pixel",
    "cap_pixel",
    "fog_block",
    "listed",
    "floor_light",
    "wall_light",
    "unpacked",
];

thread_local! {
    static COUNTS: Cell<[u64; NAMES.len()]> = const { Cell::new([0; NAMES.len()]) };
}

pub fn count(kind: Kind, n: usize) {
    COUNTS.with(|c| {
        let mut counts = c.get();
        counts[kind as usize] += n as u64;
        c.set(counts);
    });
}

/// The counts since they were last taken, by what they are of.
pub fn taken() -> Vec<(&'static str, u64)> {
    let counts = COUNTS.with(|c| c.replace([0; NAMES.len()]));
    NAMES.into_iter().zip(counts).collect()
}
