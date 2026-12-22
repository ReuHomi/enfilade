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
    /// The two vertices of each merge link.
    pub merged: Vec<(usize, usize)>,
    /// How many of the points are in spaces that only merge links join to the space of the seed.
    pub points_through_links: usize,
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
    /// An end of a merge link is not on the grid.
    LinkOutsideGrid,
    /// Neither end of a merge link can be reached, or an end is on a wall.
    LinkNotReached,
    /// The space at the end of a merge link is not closed: it goes out of the plan.
    LinkLeavesPlan,
    TooLarge,
}

impl fmt::Display for VgaError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            VgaError::BadGrid => "the grid spacing must be positive, the plan must have walls, and the grid may have at most 65536 × 65536 cells",
            VgaError::BadSeed => "the seed point is outside the grid, or it sees no cell centre because it is on a wall or the grid is too coarse",
            VgaError::LinkOutsideGrid => "a merge point is outside the grid",
            VgaError::LinkNotReached => "a merge point is on a wall, or a merge link has no end in a filled cell",
            VgaError::LinkLeavesPlan => "a merge point is outside the plan, or in a space with a gap in its walls",
            VgaError::TooLarge => "the visibility graph is too large",
        })
    }
}

impl std::error::Error for VgaError {}

impl VisibilityMap {
    /// The space around `seed`. The barriers that block movement bound it, so each point can be reached
    /// (Turner 2004, "Making the visibility graph", prepares the points of an eye-level analysis so).
    ///
    /// `links` are merge links (Turner 2004, p. 31), for example stairs between floors that are drawn side by side.
    /// Each end stands for the cell whose centre is nearest. If only one end is in the space so far, the fill goes on from the
    /// other end.
    pub fn new(barriers: &[Barrier], grid: Grid, seed: Point, links: &[(Point, Point)]) -> Result<VisibilityMap, VgaError> {
        let that_block = |what: fn(Blocks) -> bool| -> Vec<Segment> { barriers.iter().filter(|b| what(b.blocks)).map(|b| b.segment).collect() };
        let movement_walls = that_block(|blocks| blocks.movement);
        let way = Sight::new(&movement_walls);
        let mut filled = vec![false; grid.cell_count()];
        let first_space = grid.fill_from(&way, grid.start_cell(&way, seed).ok_or(VgaError::BadSeed)?, &mut filled);
        let links =
            links.iter().map(|&(p, q)| grid.cell_at(p).zip(grid.cell_at(q)).ok_or(VgaError::LinkOutsideGrid)).collect::<Result<Vec<_>, _>>()?;
        let points_through_links = fill_through(&grid, &way, &links, &first_space, &mut filled)?;
        let cells: Vec<usize> = (0..filled.len()).filter(|&k| filled[k]).collect();
        let vertex = |cell: usize| cells.binary_search(&cell).expect("both ends of each link are filled");
        let merged = links.iter().map(|&(a, b)| (vertex(a), vertex(b))).collect();
        let points: Vec<Point> = cells.iter().map(|&k| grid.centre(k).expect("the fill saw this centre")).collect();
        let first = graph_of(&points, &way)?;
        let (sight, own_movement) = if barriers.iter().all(|b| b.blocks.sight == b.blocks.movement) {
            (first, None)
        } else {
            (graph_of(&points, &Sight::new(&that_block(|blocks| blocks.sight)))?, Some(first))
        };
        Ok(VisibilityMap { grid, cells, points, merged, points_through_links, sight, own_movement })
    }

    /// The same for walls, which block both, on a grid with this spacing in nano-units.
    pub fn of_walls(walls: &[Segment], spacing: i64, seed: Point, links: &[(Point, Point)]) -> Result<VisibilityMap, VgaError> {
        let grid = Grid::around(walls, spacing).ok_or(VgaError::BadGrid)?;
        let barriers: Vec<Barrier> = walls.iter().map(|&segment| Barrier { segment, blocks: Blocks::BOTH }).collect();
        VisibilityMap::new(&barriers, grid, seed, links)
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

/// Fills the spaces that links join to the first one, whatever the order of the links. Returns the number of new cells.
fn fill_through(grid: &Grid, way: &Sight, links: &[(usize, usize)], first_space: &[usize], filled: &mut [bool]) -> Result<usize, VgaError> {
    let leaves_plan = |cells: &[usize]| cells.iter().any(|&k| grid.is_on_edge(k));
    let already_open = leaves_plan(first_space);
    let mut count = 0;
    while let Some(start) = links.iter().find_map(|&(a, b)| (filled[a] != filled[b]).then_some(if filled[a] { b } else { a })) {
        // A centre on a wall does not even see itself.
        if !grid.centre(start).is_some_and(|centre| way.sees(centre, centre)) {
            return Err(VgaError::LinkNotReached);
        }
        let added = grid.fill_from(way, start, filled);
        if leaves_plan(&added) && !already_open {
            return Err(VgaError::LinkLeavesPlan);
        }
        count += added.len();
    }
    if links.iter().all(|&(a, _)| filled[a]) { Ok(count) } else { Err(VgaError::LinkNotReached) }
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
        VisibilityMap::new(&barriers, Grid::around(&walls, 1_000_000_000).unwrap(), at(1.0, 1.0), &[]).unwrap()
    }

    #[test]
    fn a_link_goes_on_to_another_space() {
        // Three rooms of 2 × 2 points side by side. The links go from the third room to the second, then to the first.
        let mut walls = outline(&[(0.5, 0.5), (6.5, 0.5), (6.5, 2.5), (0.5, 2.5)]);
        walls.extend([2.5, 4.5].map(|x| Segment { a: at(x, 0.5), b: at(x, 2.5) }));
        let rooms = |links: &[[f64; 4]]| {
            let links: Vec<_> = links.iter().map(|&[x1, y1, x2, y2]| (at(x1, y1), at(x2, y2))).collect();
            VisibilityMap::of_walls(&walls, 1_000_000_000, at(1.0, 1.0), &links).map(|map| (map.points.len(), map.points_through_links, map.merged))
        };
        assert_eq!(rooms(&[]), Ok((4, 0, vec![])));
        assert_eq!(rooms(&[[1.0, 1.0, 2.0, 2.0]]), Ok((4, 0, vec![(0, 3)])));
        assert_eq!(rooms(&[[5.0, 1.0, 4.0, 1.0], [2.0, 1.0, 3.0, 1.0]]), Ok((12, 8, vec![(4, 3), (1, 2)])));
        assert_eq!(rooms(&[[5.0, 1.0, 4.0, 1.0]]), Err(VgaError::LinkNotReached));
        assert_eq!(rooms(&[[1.0, 1.0, 7.0, 1.0]]), Err(VgaError::LinkLeavesPlan));
        assert_eq!(rooms(&[[1.0, 1.0, 70.0, 1.0]]), Err(VgaError::LinkOutsideGrid));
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
