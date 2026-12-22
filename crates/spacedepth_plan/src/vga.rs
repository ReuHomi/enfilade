//! Visibility graph analysis (Turner et al. 2001): a point for each filled cell of a grid, and an
//! edge between each two points that see each other.

use crate::geometry::{Point, Segment};
use crate::grid::Grid;
use crate::sight::Sight;
use spacedepth::Graph;
use std::fmt;

pub struct VisibilityMap {
    pub grid: Grid,
    /// The filled cells of the grid, in increasing order. Vertex v of the graph is `cells[v]`.
    pub cells: Vec<usize>,
    /// The centre of each cell in `cells`.
    pub points: Vec<Point>,
    pub graph: Graph,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VgaError {
    /// `Grid::around` gave no grid.
    BadGrid,
    /// The flood fill had no cell to start from.
    BadSeed,
    TooLarge,
}

impl fmt::Display for VgaError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            VgaError::BadGrid => "the grid spacing must be positive, the plan must have walls, and the grid may have at most 65536 × 65536 cells",
            VgaError::BadSeed => "the seed point is outside the grid, or it sees no cell centre because it is on a wall or the grid is too coarse",
            VgaError::TooLarge => "the visibility graph is too large",
        })
    }
}

impl std::error::Error for VgaError {}

impl VisibilityMap {
    /// The space around `seed`, on a grid with this spacing in nano-units.
    pub fn new(walls: &[Segment], spacing: i64, seed: Point) -> Result<VisibilityMap, VgaError> {
        let grid = Grid::around(walls, spacing).ok_or(VgaError::BadGrid)?;
        let sight = Sight::new(walls);
        let cells = grid.flood_fill(&sight, seed).ok_or(VgaError::BadSeed)?;
        let points: Vec<Point> = cells.iter().map(|&k| grid.centre(k).expect("the fill saw this centre")).collect();
        let graph = Graph::from_links(points.len(), || None, |blocker, u, v| sight.sees_with(points[u], points[v], blocker))
            .map_err(|_| VgaError::TooLarge)?;
        Ok(VisibilityMap { grid, cells, points, graph })
    }

    /// Did the fill go out of the plan, through a gap or from a seed outside?
    pub fn leaves_plan(&self) -> bool {
        self.cells.iter().any(|&k| self.grid.is_on_edge(k))
    }

    /// The vertex whose cell holds p. None if p is not in a filled cell.
    pub fn vertex_at(&self, p: Point) -> Option<usize> {
        self.cells.binary_search(&self.grid.cell_at(p)?).ok()
    }
}
