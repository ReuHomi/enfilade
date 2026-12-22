//! Obstacles that block sight, movement, or both.

use crate::geometry::Segment;

/// What an obstacle blocks. A wall blocks both; a window or a pit blocks only movement; smoke or a curtain
/// blocks only sight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Blocks {
    pub sight: bool,
    pub movement: bool,
}

impl Blocks {
    pub const NOTHING: Blocks = Blocks { sight: false, movement: false };
    pub const BOTH: Blocks = Blocks { sight: true, movement: true };

    /// What two obstacles at the same place block.
    pub fn or(self, other: Blocks) -> Blocks {
        Blocks { sight: self.sight || other.sight, movement: self.movement || other.movement }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Barrier {
    pub segment: Segment,
    pub blocks: Blocks,
}
