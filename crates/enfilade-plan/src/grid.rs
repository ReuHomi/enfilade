//! The grid of points, and the flood fill, of Turner (2004, pp. 9-10).

use crate::geometry::{Bounds, LIMIT, Point, Segment, squared_length};
use crate::line_test::LineTest;

/// A square grid of cells. The centre of cell (i, j) is origin + (i·spacing, j·spacing). For a plan the origin is
/// (0, 0), as in depthmapX.
/// Cells are numbered row by row from (i0, j0).
#[derive(Clone, Debug)]
pub struct Grid {
    origin: Point,
    spacing: i64,
    i0: i64,
    j0: i64,
    width: usize,
    height: usize,
}

/// The most cells on a side.
const MAX_SIDE: i64 = 65536;

const NEIGHBOURS: [(i64, i64); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

impl Grid {
    /// A grid with one free cell or more around the walls on each side. None if there is no wall, if the
    /// spacing is not positive, or if the grid would have more than 65536 cells on a side.
    pub fn around(walls: &[Segment], spacing: i64) -> Option<Grid> {
        Grid::around_from(Point::ORIGIN, walls, spacing)
    }

    /// As `around`, with a cell centre at `origin`.
    pub fn around_from(origin: Point, walls: &[Segment], spacing: i64) -> Option<Grid> {
        if spacing <= 0 {
            return None;
        }
        let bounds = walls.iter().map(|w| Bounds::of(w.a, w.b)).reduce(Bounds::join)?;
        // The first cell and the number of cells for one axis.
        let axis = |origin: i64, low: i64, high: i64| {
            let first = (low - origin).div_euclid(spacing) - 1;
            let count = (high - origin).div_euclid(spacing) + 2 - first + 1;
            (count <= MAX_SIDE && first > -LIMIT).then_some((first, count as usize))
        };
        let (i0, width) = axis(origin.x(), bounds.low.x(), bounds.high.x())?;
        let (j0, height) = axis(origin.y(), bounds.low.y(), bounds.high.y())?;
        // Only a 32-bit platform can fail here.
        width.checked_mul(height)?;
        Some(Grid { origin, spacing, i0, j0, width, height })
    }

    pub fn spacing(&self) -> i64 {
        self.spacing
    }

    pub fn cell_count(&self) -> usize {
        self.width * self.height
    }

    /// The centre of cell k, or None if k is not a cell or the centre is out of range.
    pub fn centre(&self, k: usize) -> Option<Point> {
        if k >= self.cell_count() {
            return None;
        }
        let i = self.i0 + (k % self.width) as i64;
        let j = self.j0 + (k / self.width) as i64;
        Point::new(i.checked_mul(self.spacing)?.checked_add(self.origin.x())?, j.checked_mul(self.spacing)?.checked_add(self.origin.y())?)
    }

    /// The cell whose centre is nearest to p (ties go up), or None if it is outside the grid.
    pub fn cell_at(&self, p: Point) -> Option<usize> {
        let nearest = |c: i64| Some(c.checked_add(self.spacing / 2)?.div_euclid(self.spacing));
        self.cell(nearest(p.x() - self.origin.x())? - self.i0, nearest(p.y() - self.origin.y())? - self.j0)
    }

    /// The cell in this column and row, or None if it is outside the grid.
    fn cell(&self, column: i64, row: i64) -> Option<usize> {
        let inside = (0..self.width as i64).contains(&column) && (0..self.height as i64).contains(&row);
        inside.then(|| row as usize * self.width + column as usize)
    }

    /// The cells that touch cell k, at a side or at a corner.
    fn cells_beside(&self, k: usize) -> impl Iterator<Item = usize> {
        let (column, row) = ((k % self.width) as i64, (k / self.width) as i64);
        NEIGHBOURS.iter().filter_map(move |(di, dj)| self.cell(column + di, row + dj))
    }

    /// Is cell k on the outer edge of the grid? The grid has a free cell around the walls on each side, so
    /// a fill that reaches such a cell has left the plan.
    pub fn is_on_edge(&self, k: usize) -> bool {
        let (i, j) = (k % self.width, k / self.width);
        i == 0 || j == 0 || i == self.width - 1 || j == self.height - 1
    }

    /// The cell where the fill starts: the one whose centre is nearest to the seed, if the seed sees that
    /// centre; if a wall is between them, the nearest centre that the seed sees among the cells around it
    /// (of two that are equally near, the one with the lower number). None if the seed is outside the grid
    /// or sees none of them.
    pub(crate) fn start_cell(&self, line_test: &LineTest, seed: Point) -> Option<usize> {
        let nearest = self.cell_at(seed)?;
        if line_test.sees(seed, self.centre(nearest)?) {
            return Some(nearest);
        }
        let visible = |k: usize| {
            let centre = self.centre(k)?;
            line_test.sees(seed, centre).then(|| (squared_length(seed, centre), k))
        };
        self.cells_beside(nearest).filter_map(visible).min().map(|(_, k)| k)
    }

    /// The flood fill of Turner (2004, p. 9): from the seed's cell, one cell at a time, horizontally,
    /// vertically or diagonally, to each cell whose centre the current centre can see. It never starts
    /// behind a wall. Returns the filled cells in increasing order, or None if there is no cell to start
    /// from.
    pub fn flood_fill(&self, line_test: &LineTest, seed: Point) -> Option<Vec<usize>> {
        let mut filled = vec![false; self.cell_count()];
        self.fill_from(line_test, self.start_cell(line_test, seed)?, &mut filled);
        Some((0..filled.len()).filter(|&k| filled[k]).collect())
    }

    /// Fills on from the centre of cell `start`. Returns the cells that were not filled before.
    pub(crate) fn fill_from(&self, line_test: &LineTest, start: usize, filled: &mut [bool]) -> Vec<usize> {
        if std::mem::replace(&mut filled[start], true) {
            return Vec::new();
        }
        let mut added = vec![start];
        let mut done = 0;
        while let Some(&k) = added.get(done) {
            done += 1;
            for next in self.cells_beside(k) {
                if !filled[next] && self.centre(k).zip(self.centre(next)).is_some_and(|(p, q)| line_test.sees(p, q)) {
                    filled[next] = true;
                    added.push(next);
                }
            }
        }
        added
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::tests::{at, outline};

    #[test]
    fn a_fill_stays_on_the_side_of_the_seed() {
        let mut walls = outline(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]);
        walls.push(Segment { a: at(5.2, 0.0), b: at(5.2, 10.0) });
        let grid = Grid::around(&walls, 500_000_000).unwrap();
        let line_test = LineTest::new(&walls);
        for (x, wanted) in [(5.1, true), (5.24, false)] {
            let cells = grid.flood_fill(&line_test, at(x, 5.0)).unwrap();
            assert!(cells.iter().all(|&k| (grid.centre(k).unwrap().x() < at(5.2, 0.0).x()) == wanted && !grid.is_on_edge(k)));
        }
        assert_eq!(grid.flood_fill(&line_test, at(5.2, 5.0)), None);
        assert_eq!(grid.flood_fill(&line_test, at(50.0, 5.0)), None);
    }

    #[test]
    fn cells_and_centres_agree() {
        let walls = outline(&[(-3.0, -2.0), (4.0, -2.0), (4.0, 5.0)]);
        let grid = Grid::around(&walls, 700_000_000).unwrap();
        let moved = Grid::around_from(at(0.35, -70.1), &walls, 700_000_000).unwrap();
        for grid in [grid, moved] {
            for k in 0..grid.cell_count() {
                assert_eq!(grid.cell_at(grid.centre(k).unwrap()), Some(k));
            }
        }
        assert!(Grid::around(&walls, 0).is_none() && Grid::around(&walls, 1).is_none() && Grid::around(&[], 1).is_none());
    }
}
