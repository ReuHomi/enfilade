//! Axial maps: straight lines through the open space, and the graph of the lines that meet.

mod all_lines;
mod arrangement;
mod fewest;

pub use all_lines::AllLines;

use crate::geometry::{Segment, meets};
use enfilade::Graph;
use std::fmt;

/// Axial lines and their graph: vertex v is line v, and an edge joins two lines that meet (touching counts).
#[derive(Debug)]
pub struct AxialMap {
    /// Each line, with its ends rounded to the nearest nano-unit. (The graph comes from the exact ends.)
    pub lines: Vec<Segment>,
    pub graph: Graph,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AxialError {
    NoWalls,
    /// The seed is not in open space with a corner in sight.
    BadSeed,
    /// A line of sight runs out of the plan: the walls around the seed have a gap.
    NotClosed,
    TooManyLines,
    /// A number does not fit in 128 bits: the drawing is too large.
    OutOfRange,
}

impl fmt::Display for AxialError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            AxialError::NoWalls => "there is no wall",
            AxialError::BadSeed => "seed: is not in open space with a corner in sight",
            AxialError::NotClosed => "seed: the walls around it have a gap",
            AxialError::TooManyLines => "the axial map has too many lines",
            AxialError::OutOfRange => "the coordinates are too large",
        })
    }
}

impl std::error::Error for AxialError {}

impl AxialMap {
    /// A hand-drawn axial map (Turner 2004, p. 21): each segment of the drawing is an axial line.
    pub fn from_drawn(lines: Vec<Segment>) -> Result<AxialMap, AxialError> {
        let meet = |_: &mut (), i: usize, j: usize| meets(lines[i].a, lines[i].b, lines[j].a, lines[j].b);
        let graph = Graph::from_links(lines.len(), || (), meet).map_err(|_| AxialError::TooManyLines)?;
        Ok(AxialMap { lines, graph })
    }
}
