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

use enfilade_plan::{Barrier, Blocks, Grid, Point, VgaError, VisibilityMap};
use tiles::Tiles;

/// A file in one of the two formats.
pub enum LevelFile {
    Level(Level),
    Links(LinkedPoints),
}

impl LevelFile {
    /// Reads a file; its `format` tells which one it is.
    pub fn from_json(text: &[u8]) -> Result<LevelFile, LevelError> {
        if json::check_head(text, &["enfilade-level", "enfilade-links"])? == "enfilade-links" {
            LinkedPoints::from_json(text).map(LevelFile::Links)
        } else {
            Level::from_json(text).map(LevelFile::Level)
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

    /// The points that can be reached, with their two graphs. `seed` takes the place of the seed in the file; for `links` see
    /// [`VisibilityMap::new`]. Use this and not `VisibilityMap::new` with the barriers alone, which do not tell that the
    /// inside of a wall of tiles is not a place to stand.
    pub fn map(&self, seed: Option<Point>, links: &[(Point, Point)]) -> Result<VisibilityMap, LevelError> {
        let Some(seed) = seed.or(self.seed) else {
            return json::error("seed", "is missing: the level file has none, and no other was given");
        };
        if self.tile_at(seed).movement {
            return json::error("seed", "is in a tile that blocks movement, or outside the tiles");
        }
        let Some(grid) = self.grid() else {
            return json::error("", "the level may have at most 65536 × 65536 points");
        };
        // An end of a link stands for the nearest centre. An end outside the grid is a fault that the map reports.
        let blocked = |&p: &Point| grid.cell_at(p).and_then(|cell| grid.centre(cell)).is_some_and(|centre| self.tile_at(centre).movement);
        if links.iter().any(|(p, q)| blocked(p) || blocked(q)) {
            return json::error("", "a merge point is in a tile that blocks movement, or outside the tiles");
        }
        VisibilityMap::new(&self.barriers, grid, seed, links).or_else(|fault| match fault {
            VgaError::BadSeed => json::error("seed", "is outside the level, or it is on a barrier or has no point near it"),
            _ => json::error("", fault.to_string()),
        })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_stands_in_a_wall() {
        let file = r##"{"format":"enfilade-level","version":1,"cell_size":1,"kinds":{"#":{"sight":"block","movement":"block"}},
            "rows":["..##..","..##.."],"seed":[2.5,0.5]}"##;
        let level = Level::from_json(file.as_bytes()).unwrap();
        let at = |x: i64| Point::new(x * 500_000_000, 500_000_000).unwrap();
        let count = |seed, links: &[_]| level.map(seed, links).map(|map| map.points.len()).map_err(|e| e.place);
        assert_eq!(count(None, &[]), Err("seed".to_string()));
        assert_eq!(count(Some(at(1)), &[]), Ok(4));
        assert_eq!(count(Some(at(1)), &[(at(1), at(9))]), Ok(8));
        assert_eq!(count(Some(at(1)), &[(at(1), at(5))]), Err(String::new()));
    }
}
