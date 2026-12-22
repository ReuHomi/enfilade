//! Game levels in the neutral format of enfilade (docs/SPEC.md, section 4.6): a JSON file with tiles, lines, or
//! both, where each kind of obstacle blocks sight, movement, or both.

mod json;
mod tiles;

pub use json::LevelError;

use enfilade_plan::{Barrier, Blocks, Grid, Point};
use tiles::Tiles;

pub struct Level {
    pub barriers: Vec<Barrier>,
    /// The distance between points that are side by side, in nano-units.
    pub spacing: i64,
    /// A point of the grid. The others are whole multiples of `spacing` from it on both axes.
    pub grid_origin: Point,
    /// Where the analysis starts, if the file tells.
    pub seed: Option<Point>,
    tiles: Option<Tiles>,
}

impl Level {
    /// Reads a level. Everything that the format does not know is an error.
    pub fn from_json(text: &[u8]) -> Result<Level, LevelError> {
        json::read(text)
    }

    /// What the tile that holds p blocks. The outside of the tiles blocks both; a level without tiles is open.
    /// The barriers do not tell this: they are only the sides of an area.
    pub fn tile_at(&self, p: Point) -> Blocks {
        self.tiles.as_ref().map_or(Blocks::NOTHING, |tiles| tiles.at(p))
    }

    /// The grid of points. None if there is no barrier, or if the grid would be too large.
    pub fn grid(&self) -> Option<Grid> {
        let segments: Vec<_> = self.barriers.iter().map(|b| b.segment).collect();
        Grid::around_from(self.grid_origin, &segments, self.spacing)
    }
}
