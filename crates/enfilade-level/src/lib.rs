//! Game levels, from two JSON formats that belong to no game engine:
//!
//! - `enfilade-level` ([`Level`]): a level in 2D as tiles, lines, or both, where each kind of obstacle blocks sight,
//!   movement, or both (docs/SPEC.md, section 4.6). enfilade works out the graphs.
//! - `enfilade-links` ([`LinkedPoints`]): points in 2D or 3D, and which of them see each other and have a straight way
//!   to each other (section 4.7). The program that knows the level works out the graphs.

mod json;
mod links;
mod tiles;

pub use json::LevelError;
pub use links::LinkedPoints;

use enfilade_plan::{Barrier, Blocks, Grid, Point};
use tiles::Tiles;

/// A file in one of the two formats.
pub enum LevelFile {
    Level(Level),
    Links(LinkedPoints),
}

impl LevelFile {
    /// Reads a file; its `format` tells which one it is.
    pub fn from_json(text: &[u8]) -> Result<LevelFile, LevelError> {
        #[derive(serde::Deserialize)]
        struct Head {
            format: String,
        }
        match serde_json::from_slice::<Head>(text) {
            Ok(head) if head.format == "enfilade-links" => LinkedPoints::from_json(text).map(LevelFile::Links),
            // Any other fault is one that this reader reports.
            _ => Level::from_json(text).map(LevelFile::Level),
        }
    }
}

impl LinkedPoints {
    /// Reads points and links. Everything that the format does not know is an error.
    pub fn from_json(text: &[u8]) -> Result<LinkedPoints, LevelError> {
        links::read(text)
    }
}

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
