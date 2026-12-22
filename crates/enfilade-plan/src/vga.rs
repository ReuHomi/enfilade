//! Visibility graph analysis (Turner et al. 2001): a point for each filled cell of a grid, and an
//! edge between each two points with nothing between them.
//!
//! There are two graphs on the same points: "visibility (what you can see) and permeability (where you can
//! go)" (Turner et al. 2001, p. 108, from Hanson 1999). They differ if a barrier blocks only one of the two.

use crate::barrier::{Barrier, Blocks};
use crate::geometry::{Point, Segment};
use crate::grid::Grid;
use crate::sight::Sight;
use enfilade::Graph;
use std::fmt;

pub struct VisibilityMap {
    pub grid: Grid,
    /// The filled cells of the grid, in increasing order. Vertex v of the graphs is `cells[v]`.
    pub cells: Vec<usize>,
    /// The centre of each cell in `cells`.
    pub points: Vec<Point>,
    /// The visibility graph: an edge between two points that see each other.
    pub sight: Graph,
    /// The permeability graph, if it is not the same as `sight`.
    own_movement: Option<Graph>,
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
    /// The space around `seed`. The barriers that block movement bound it, so each point can be reached
    /// (Turner 2004, "Making the visibility graph", prepares the points of an eye-level analysis so).
    pub fn new(barriers: &[Barrier], grid: Grid, seed: Point) -> Result<VisibilityMap, VgaError> {
        let that_block = |what: fn(Blocks) -> bool| -> Vec<Segment> { barriers.iter().filter(|b| what(b.blocks)).map(|b| b.segment).collect() };
        let movement_walls = that_block(|blocks| blocks.movement);
        let way = Sight::new(&movement_walls);
        let cells = grid.flood_fill(&way, seed).ok_or(VgaError::BadSeed)?;
        let points: Vec<Point> = cells.iter().map(|&k| grid.centre(k).expect("the fill saw this centre")).collect();
        let first = graph_of(&points, &way)?;
        let (sight, own_movement) = if barriers.iter().all(|b| b.blocks.sight == b.blocks.movement) {
            (first, None)
        } else {
            (graph_of(&points, &Sight::new(&that_block(|blocks| blocks.sight)))?, Some(first))
        };
        Ok(VisibilityMap { grid, cells, points, sight, own_movement })
    }

    /// The same for walls, which block both, on a grid with this spacing in nano-units.
    pub fn of_walls(walls: &[Segment], spacing: i64, seed: Point) -> Result<VisibilityMap, VgaError> {
        let grid = Grid::around(walls, spacing).ok_or(VgaError::BadGrid)?;
        let barriers: Vec<Barrier> = walls.iter().map(|&segment| Barrier { segment, blocks: Blocks::BOTH }).collect();
        VisibilityMap::new(&barriers, grid, seed)
    }

    /// The permeability graph: an edge between two points with a straight way from one to the other.
    pub fn movement(&self) -> &Graph {
        self.own_movement.as_ref().unwrap_or(&self.sight)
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

fn graph_of(points: &[Point], open: &Sight) -> Result<Graph, VgaError> {
    let linked = |blocker: &mut Option<usize>, u: usize, v: usize| open.sees_with(points[u], points[v], blocker);
    Graph::from_links(points.len(), || None, linked).map_err(|_| VgaError::TooLarge)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::tests::{at, outline};

    /// A room of 5 × 3 points with a line across it, between the second and the third column, from the
    /// bottom to 2.5: only the top row goes past it.
    fn room(across: Blocks) -> VisibilityMap {
        let walls = outline(&[(0.5, 0.5), (5.5, 0.5), (5.5, 3.5), (0.5, 3.5)]);
        let mut barriers: Vec<Barrier> = walls.iter().map(|&segment| Barrier { segment, blocks: Blocks::BOTH }).collect();
        barriers.push(Barrier { segment: Segment { a: at(2.5, 0.5), b: at(2.5, 2.5) }, blocks: across });
        VisibilityMap::new(&barriers, Grid::around(&walls, 1_000_000_000).unwrap(), at(1.0, 1.0)).unwrap()
    }

    #[test]
    fn a_barrier_acts_only_on_what_it_blocks() {
        let wall = room(Blocks::BOTH);
        assert_eq!((wall.points.len(), &wall.sight == wall.movement()), (15, true));
        let complete = 15 * 14;
        assert!(wall.sight.directed_edge_count() < complete);

        let window = room(Blocks { sight: false, movement: true });
        assert_eq!((window.sight.directed_edge_count(), window.movement()), (complete, &wall.sight));

        let curtain = room(Blocks { sight: true, movement: false });
        assert_eq!((&curtain.sight, curtain.movement().directed_edge_count()), (&wall.sight, complete));

        assert_eq!(room(Blocks::NOTHING).sight.directed_edge_count(), complete);
    }
}
