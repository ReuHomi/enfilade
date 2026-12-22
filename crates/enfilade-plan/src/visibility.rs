//! Visibility graph analysis (Turner et al. 2001): a point for each filled cell of a grid, and an
//! edge between each two points with nothing between them.
//!
//! There are two graphs on the same points: "visibility (what you can see) and permeability (where you can
//! go)" (Turner et al. 2001, p. 108, from Hanson 1999). They differ if a barrier blocks only one of the two.

use crate::barrier::{Barrier, Blocks};
use crate::geometry::{Point, Segment};
use crate::grid::Grid;
use crate::line_test::LineTest;
use enfilade::{Graph, GraphError};
use std::fmt;

#[derive(Debug)]
pub struct VisibilityMap {
    pub grid: Grid,
    /// The filled cells of the grid, in increasing order. Vertex v of the graphs is `cells[v]`.
    pub cells: Vec<usize>,
    /// The centre of each cell in `cells`.
    pub points: Vec<Point>,
    /// The two vertices of each merge link.
    pub merge_links: Vec<(usize, usize)>,
    /// How many of the points are in spaces that only merge links join to the space of the seed.
    pub merge_reached_count: usize,
    sight: Graph,
    /// None if it is the same as `sight`.
    movement: Option<Graph>,
}

/// Merge links are numbered from 1, in the order given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisibilityError {
    NoWalls,
    BadSpacing,
    GridTooLarge,
    /// The flood fill has no cell to start from.
    BadSeed,
    /// An end of this merge link is not on the grid.
    MergeOutsideGrid(usize),
    /// No end of this merge link can be reached, or an end is on a wall.
    MergeNotReached(usize),
    /// The space at the end of this merge link is not closed: it goes out of the plan.
    MergeLeavesPlan(usize),
    GraphTooLarge,
}

impl fmt::Display for VisibilityError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            VisibilityError::NoWalls => write!(f, "there is no wall"),
            VisibilityError::BadSpacing => write!(f, "spacing: must be above 0"),
            VisibilityError::GridTooLarge => write!(f, "grid: must not have more than 65536 cells on a side"),
            VisibilityError::BadSeed => write!(f, "seed: is outside the grid, or on a wall, or no cell centre near it is in sight"),
            VisibilityError::MergeOutsideGrid(k) => write!(f, "merge link {k}: an end is outside the grid"),
            VisibilityError::MergeNotReached(k) => write!(f, "merge link {k}: an end is on a wall, or no end is in the space of the seed"),
            VisibilityError::MergeLeavesPlan(k) => write!(f, "merge link {k}: an end is outside the plan, or in a space with a gap in its walls"),
            VisibilityError::GraphTooLarge => write!(f, "{}", GraphError::TooLarge),
        }
    }
}

impl std::error::Error for VisibilityError {}

impl VisibilityMap {
    /// The space around `seed`. The barriers that block movement bound it, so each point can be reached
    /// (Turner 2004, "Making the visibility graph", prepares the points of an eye-level analysis so).
    ///
    /// `merge_links` are the merge links (Turner 2004, p. 31), for example stairs between floors that are drawn side by side.
    /// Each end stands for the cell whose centre is nearest. If only one end is in the space so far, the fill goes on from the
    /// other end.
    pub fn new(barriers: &[Barrier], grid: Grid, seed: Point, merge_links: &[(Point, Point)]) -> Result<VisibilityMap, VisibilityError> {
        let that_block = |what: fn(Blocks) -> bool| -> Vec<Segment> { barriers.iter().filter(|b| what(b.blocks)).map(|b| b.segment).collect() };
        let movement_walls = that_block(|blocks| blocks.movement);
        let movement_test = LineTest::new(&movement_walls);
        let mut filled = vec![false; grid.cell_count()];
        let first_space = grid.fill_from(&movement_test, grid.start_cell(&movement_test, seed).ok_or(VisibilityError::BadSeed)?, &mut filled);
        let merge_cells = merge_links
            .iter()
            .zip(1..)
            .map(|(&(p, q), k)| grid.cell_at(p).zip(grid.cell_at(q)).ok_or(VisibilityError::MergeOutsideGrid(k)))
            .collect::<Result<Vec<_>, _>>()?;
        let merge_reached_count = fill_through_merges(&grid, &movement_test, &merge_cells, &first_space, &mut filled)?;
        let cells: Vec<usize> = (0..filled.len()).filter(|&k| filled[k]).collect();
        let vertex = |cell: usize| cells.binary_search(&cell).expect("both ends of each link are filled");
        let merge_links = merge_cells.iter().map(|&(a, b)| (vertex(a), vertex(b))).collect();
        let points: Vec<Point> = cells.iter().map(|&k| grid.centre(k).expect("the fill saw this centre")).collect();
        let first = graph_of(&points, &movement_test)?;
        let (sight, movement) = if barriers.iter().all(|b| b.blocks.sight == b.blocks.movement) {
            (first, None)
        } else {
            (graph_of(&points, &LineTest::new(&that_block(|blocks| blocks.sight)))?, Some(first))
        };
        Ok(VisibilityMap { grid, cells, points, merge_links, merge_reached_count, sight, movement })
    }

    /// The same for walls, which block both, on a grid with this spacing in nano-units.
    pub fn from_walls(walls: &[Segment], spacing: i64, seed: Point, merge_links: &[(Point, Point)]) -> Result<VisibilityMap, VisibilityError> {
        if walls.is_empty() {
            return Err(VisibilityError::NoWalls);
        }
        if spacing <= 0 {
            return Err(VisibilityError::BadSpacing);
        }
        let grid = Grid::around(walls, spacing).ok_or(VisibilityError::GridTooLarge)?;
        let barriers: Vec<Barrier> = walls.iter().map(|&segment| Barrier { segment, blocks: Blocks::BOTH }).collect();
        VisibilityMap::new(&barriers, grid, seed, merge_links)
    }

    /// The visibility graph: an edge between two points that see each other.
    pub fn sight(&self) -> &Graph {
        &self.sight
    }

    /// The permeability graph: an edge between two points with a straight way from one to the other.
    pub fn movement(&self) -> &Graph {
        self.movement.as_ref().unwrap_or(&self.sight)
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
fn fill_through_merges(
    grid: &Grid,
    line_test: &LineTest,
    merge_cells: &[(usize, usize)],
    first_space: &[usize],
    filled: &mut [bool],
) -> Result<usize, VisibilityError> {
    let leaves_plan = |cells: &[usize]| cells.iter().any(|&k| grid.is_on_edge(k));
    let already_open = leaves_plan(first_space);
    let mut count = 0;
    while let Some((start, k)) =
        merge_cells.iter().zip(1..).find_map(|(&(a, b), k)| (filled[a] != filled[b]).then_some((if filled[a] { b } else { a }, k)))
    {
        // A centre on a wall does not even see itself.
        if !grid.centre(start).is_some_and(|centre| line_test.sees(centre, centre)) {
            return Err(VisibilityError::MergeNotReached(k));
        }
        let added = grid.fill_from(line_test, start, filled);
        if leaves_plan(&added) && !already_open {
            return Err(VisibilityError::MergeLeavesPlan(k));
        }
        count += added.len();
    }
    merge_cells.iter().position(|&(a, _)| !filled[a]).map_or(Ok(count), |k| Err(VisibilityError::MergeNotReached(k + 1)))
}

fn graph_of(points: &[Point], line_test: &LineTest) -> Result<Graph, VisibilityError> {
    let linked = |blocker: &mut Option<usize>, u: usize, v: usize| line_test.sees_with(points[u], points[v], blocker);
    Graph::from_links(points.len(), || None, linked).map_err(|_| VisibilityError::GraphTooLarge)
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
            VisibilityMap::from_walls(&walls, 1_000_000_000, at(1.0, 1.0), &links)
                .map(|map| (map.points.len(), map.merge_reached_count, map.merge_links))
        };
        assert_eq!(rooms(&[]), Ok((4, 0, vec![])));
        assert_eq!(rooms(&[[1.0, 1.0, 2.0, 2.0]]), Ok((4, 0, vec![(0, 3)])));
        assert_eq!(rooms(&[[5.0, 1.0, 4.0, 1.0], [2.0, 1.0, 3.0, 1.0]]), Ok((12, 8, vec![(4, 3), (1, 2)])));
        assert_eq!(rooms(&[[5.0, 1.0, 4.0, 1.0]]), Err(VisibilityError::MergeNotReached(1)));
        assert_eq!(rooms(&[[1.0, 1.0, 7.0, 1.0]]), Err(VisibilityError::MergeLeavesPlan(1)));
        assert_eq!(rooms(&[[1.0, 1.0, 70.0, 1.0]]), Err(VisibilityError::MergeOutsideGrid(1)));
    }

    #[test]
    fn a_barrier_acts_only_on_what_it_blocks() {
        let wall = room(Blocks::BOTH);
        assert_eq!((wall.points.len(), wall.sight() == wall.movement()), (15, true));
        let complete = 15 * 14;
        assert!(wall.sight().directed_edge_count() < complete);

        let window = room(Blocks { sight: false, movement: true });
        assert_eq!((window.sight().directed_edge_count(), window.movement()), (complete, wall.sight()));

        let curtain = room(Blocks { sight: true, movement: false });
        assert_eq!((curtain.sight(), curtain.movement().directed_edge_count()), (wall.sight(), complete));

        assert_eq!(room(Blocks::NOTHING).sight().directed_edge_count(), complete);
    }
}
