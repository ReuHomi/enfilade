//! From tiles to barriers.

use enfilade_plan::{Barrier, Blocks, Point, Segment};

/// A rectangle of tiles: `rows[r][c]` goes from `origin` + (c, r) · `size` to `origin` + (c + 1, r + 1) · `size`.
#[derive(Debug)]
pub struct Tiles {
    pub origin: Point,
    pub size: i64,
    pub rows: Vec<Vec<Blocks>>,
}

impl Tiles {
    pub fn at(&self, p: Point) -> Blocks {
        let index = |from: i64, to: i64| usize::try_from((to - from).div_euclid(self.size)).ok();
        let tile = || self.rows.get(index(self.origin.y(), p.y())?)?.get(index(self.origin.x(), p.x())?).copied();
        tile().unwrap_or(Blocks::BOTH)
    }
}

/// The sides of tiles as barriers. `rows` is a rectangle of tiles, and `at(c, r)` the corner of tile (c, r) with
/// the lowest coordinates; it is asked for one column and one row more than there are.
///
/// A side between two tiles that block the same is left out: an area of such tiles acts by its outline. Any
/// other side blocks what one of its two tiles blocks. The outside blocks both. Sides that follow each other
/// on a line and block the same are one barrier.
pub fn outlines(rows: &[Vec<Blocks>], at: impl Fn(usize, usize) -> Point) -> Vec<Barrier> {
    let height = rows.len();
    let width = rows.first().map_or(0, Vec::len);
    // Tile (c, r), where column 0 and row 0 are outside.
    let tile = |c: usize, r: usize| {
        let inside = (1..=width).contains(&c) && (1..=height).contains(&r);
        if inside { rows[r - 1][c - 1] } else { Blocks::BOTH }
    };
    let mut barriers = Vec::new();
    for r in 0..=height {
        let sides = (0..width).map(|c| side(tile(c + 1, r), tile(c + 1, r + 1)));
        add_runs(&mut barriers, sides, |c| at(c, r));
    }
    for c in 0..=width {
        let sides = (0..height).map(|r| side(tile(c, r + 1), tile(c + 1, r + 1)));
        add_runs(&mut barriers, sides, |r| at(c, r));
    }
    barriers
}

fn side(a: Blocks, b: Blocks) -> Blocks {
    if a == b { Blocks::NOTHING } else { a.or(b) }
}

/// Adds a barrier for each run of equal sides on one line; side k goes from `at(k)` to `at(k + 1)`.
fn add_runs(barriers: &mut Vec<Barrier>, sides: impl Iterator<Item = Blocks>, at: impl Fn(usize) -> Point) {
    let mut start = 0;
    let mut held = Blocks::NOTHING;
    // One more at the end closes the last run.
    for (k, blocks) in sides.map(Some).chain([None]).enumerate() {
        if blocks != Some(held) {
            if held != Blocks::NOTHING {
                barriers.push(Barrier { segment: Segment { a: at(start), b: at(k) }, blocks: held });
            }
            start = k;
            held = blocks.unwrap_or(Blocks::NOTHING);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Blocks = Blocks { sight: false, movement: true };
    const SMOKE: Blocks = Blocks { sight: true, movement: false };

    fn barriers(rows: &[&[Blocks]]) -> Vec<(i64, i64, i64, i64, Blocks)> {
        let rows: Vec<Vec<Blocks>> = rows.iter().map(|row| row.to_vec()).collect();
        let found = outlines(&rows, |c, r| Point::new(c as i64, r as i64).unwrap());
        found.iter().map(|b| (b.segment.a.x(), b.segment.a.y(), b.segment.b.x(), b.segment.b.y(), b.blocks)).collect()
    }

    #[test]
    fn a_point_is_in_one_tile() {
        let p = |x, y| Point::new(x, y).unwrap();
        let tiles = Tiles { origin: p(-10, 5), size: 10, rows: vec![vec![SMOKE, WINDOW], vec![Blocks::NOTHING, Blocks::BOTH]] };
        assert_eq!([p(-10, 5), p(-1, 14), p(0, 14), p(-5, 15)].map(|p| tiles.at(p)), [SMOKE, SMOKE, WINDOW, Blocks::NOTHING]);
        assert_eq!([p(-11, 6), p(-5, 25), p(10, 6), p(-5, 4)].map(|p| tiles.at(p)), [Blocks::BOTH; 4]);
    }

    #[test]
    fn an_open_area_has_one_barrier_on_each_side() {
        let b = Blocks::BOTH;
        let open = [Blocks::NOTHING; 3];
        assert_eq!(barriers(&[&open, &open]), [(0, 0, 3, 0, b), (0, 2, 3, 2, b), (0, 0, 0, 2, b), (3, 0, 3, 2, b)]);
        assert_eq!(barriers(&[&[b, b], &[b, b]]), []);
    }

    #[test]
    fn tiles_that_block_the_same_make_one_area() {
        let across: Vec<_> = barriers(&[&[SMOKE, SMOKE, Blocks::BOTH, WINDOW, Blocks::NOTHING]]).into_iter().filter(|b| b.0 == b.2).collect();
        // Smoke next to a wall: the side blocks both, or one could see from the smoke through the wall.
        assert_eq!(
            across,
            [(0, 0, 0, 1, Blocks::BOTH), (2, 0, 2, 1, Blocks::BOTH), (3, 0, 3, 1, Blocks::BOTH), (4, 0, 4, 1, WINDOW), (5, 0, 5, 1, Blocks::BOTH)]
        );
    }
}
