//! The walls of a plan as corners and the pieces of wall between them.

use crate::exact::{Fraction, Vector};
use crate::geometry::{Bounds, Point, Segment, orient};
use crate::line_test::SegmentTree;

/// Corners, and pieces of wall between corners, with the pieces at each corner in counter-clockwise
/// order. Each wall is split at each corner inside it and where another wall crosses it, overlapping
/// pieces are kept once, and loose ends are taken away.
///
/// In all methods, None means that a number is out of range.
#[derive(Debug)]
pub struct Arrangement {
    corners: Vec<Point>,
    /// The two corners of each piece.
    pieces: Vec<(usize, usize)>,
    tree: SegmentTree,
    /// The directions of the pieces at each corner, away from it: `headings[offsets[v] .. offsets[v + 1]]`.
    offsets: Vec<usize>,
    headings: Vec<Vector>,
    drawn: Vec<Segment>,
    /// For each corner that is a crossing of walls rounded to a nano-unit, the walls (of `drawn`) that
    /// cross there; nothing for a corner that is exact.
    rounded: Vec<Vec<usize>>,
    /// The number of pieces that were taken away because they had a loose end.
    pub loose_piece_count: usize,
}

/// Where a direction at a corner goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toward {
    /// Along a wall.
    Wall,
    /// Into the wedge with this number at the corner: the open angle from one wall, which has the same
    /// number, to the next counter-clockwise.
    Wedge(usize),
}

/// Where a line stops: at a corner, or where it crosses the inside of a piece of wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Corner(usize),
    Crossing(usize),
}

/// A crossing of two walls of the drawing.
struct Crossing {
    walls: [usize; 2],
    point: Point,
    exact: bool,
}

/// A piece of a wall, while the arrangement is made.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Piece {
    /// Its corners, the lower number first.
    corners: (usize, usize),
    wall: usize,
}

impl Arrangement {
    /// From the walls of a drawing.
    pub fn new(walls: &[Segment]) -> Option<Arrangement> {
        let drawn: Vec<Segment> = walls.iter().copied().filter(|w| w.a != w.b).collect();
        let crossings = find_crossings(&drawn)?;
        let mut corners: Vec<Point> = drawn.iter().flat_map(|w| [w.a, w.b]).chain(crossings.iter().map(|c| c.point)).collect();
        corners.sort_unstable();
        corners.dedup();
        let corner_at = |p: Point| corners.binary_search(&p).expect("each end and crossing is a corner");

        let mut rounded = vec![Vec::new(); corners.len()];
        let mut crossed = vec![Vec::new(); drawn.len()];
        for crossing in &crossings {
            let k = corner_at(crossing.point);
            for wall in crossing.walls {
                crossed[wall].push(k);
                if !crossing.exact {
                    rounded[k].push(wall);
                }
            }
        }
        let mut split = Vec::new();
        for (wall, &segment) in drawn.iter().enumerate() {
            let stops = stops_along(segment, &corners, corner_at(segment.a), corner_at(segment.b), &crossed[wall])?;
            split.extend(stops.windows(2).map(|s| Piece { corners: (s[0].min(s[1]), s[0].max(s[1])), wall }));
        }
        split.sort_unstable();
        split.dedup_by_key(|piece| piece.corners);
        let whole = split.len();
        let kept = without_loose_ends(split, corners.len());

        let mut around: Vec<Vec<Vector>> = vec![Vec::new(); corners.len()];
        for &Piece { corners: (a, b), wall } in &kept {
            let mut heading = Vector::between(corners[a], corners[b]);
            if !rounded[a].is_empty() || !rounded[b].is_empty() {
                // The direction of the wall as drawn, not that of the piece between rounded ends.
                let along = Vector::between(drawn[wall].a, drawn[wall].b);
                match heading.dot(along)?.signum() {
                    1 => heading = along,
                    -1 => heading = along.reversed(),
                    _ => {}
                }
            }
            around[a].push(heading);
            around[b].push(heading.reversed());
        }
        let mut offsets = vec![0];
        let mut headings = Vec::new();
        for list in &mut around {
            sort_by_angle(list)?;
            headings.append(list);
            offsets.push(headings.len());
        }
        let segments: Vec<Segment> = kept.iter().map(|p| Segment { a: corners[p.corners.0], b: corners[p.corners.1] }).collect();
        Some(Arrangement {
            tree: SegmentTree::new(&segments),
            pieces: kept.iter().map(|p| p.corners).collect(),
            loose_piece_count: whole - kept.len(),
            corners,
            offsets,
            headings,
            drawn,
            rounded,
        })
    }

    pub fn corner_count(&self) -> usize {
        self.corners.len()
    }

    pub fn corner(&self, v: usize) -> Point {
        self.corners[v]
    }

    /// The number of wedges at all corners.
    pub fn wedge_count(&self) -> usize {
        self.headings.len()
    }

    /// The numbers of the wedges at corner v among all wedges. There are as many as there are walls.
    pub fn wedges(&self, v: usize) -> std::ops::Range<usize> {
        self.offsets[v]..self.offsets[v + 1]
    }

    fn headings(&self, v: usize) -> &[Vector] {
        &self.headings[self.wedges(v)]
    }

    /// The two walls of wedge i at corner v.
    fn sides(&self, v: usize, i: usize) -> (Vector, Vector) {
        let around = self.headings(v);
        (around[i], around[(i + 1) % around.len()])
    }

    /// Where direction d at corner v goes. There must be a wall at v.
    pub fn toward(&self, v: usize, d: Vector) -> Option<Toward> {
        let around = self.headings(v);
        for heading in around {
            if heading.same_direction(d)? {
                return Some(Toward::Wall);
            }
        }
        if around.len() == 1 {
            return Some(Toward::Wedge(0));
        }
        for i in 0..around.len() {
            let (a, b) = self.sides(v, i);
            if a.turn_holds(b, d)? {
                return Some(Toward::Wedge(i));
            }
        }
        None
    }

    /// Is wedge i at corner v less than 180° (a convex corner of the open space)?
    pub fn is_convex(&self, v: usize, i: usize) -> Option<bool> {
        let (a, b) = self.sides(v, i);
        Some(self.wedges(v).len() >= 2 && a.cross(b)? > 0)
    }

    /// Are all the walls at corner v on one side of the line through v in direction d?
    fn passes_beside(&self, v: usize, d: Vector) -> Option<bool> {
        let ahead = self.toward(v, d)?;
        Some(ahead != Toward::Wall && ahead == self.toward(v, d.reversed())?)
    }

    /// Do two corners lie along one wall of the drawing, or along two walls on one line, where at least
    /// one of them is a rounded crossing? The line between them is then along the wall, but the
    /// rounding can put it just beside the wall. (For exact corners, `toward` finds this itself.)
    pub fn along_wall(&self, p: usize, q: usize) -> bool {
        let (crossing, other) = if self.rounded[p].is_empty() { (q, p) } else { (p, q) };
        self.rounded[crossing].iter().any(|&i| {
            let Segment { a, b } = self.drawn[i];
            let on_line = |c: Point| orient(a, b, c) == 0;
            on_line(self.corner(other)) || self.rounded[other].iter().any(|&j| i == j || (on_line(self.drawn[j].a) && on_line(self.drawn[j].b)))
        })
    }

    /// Is the open segment pq in open space? A wall that crosses it, or runs along it, blocks it;
    /// a corner on it does not, if all the walls at that corner are on one side.
    pub fn is_clear(&self, p: Point, q: Point) -> Option<bool> {
        let mut in_range = true;
        let blocked = self.tree.any(p, q, |k| {
            self.piece_blocks(k, p, q).unwrap_or_else(|| {
                in_range = false;
                true
            })
        });
        in_range.then_some(!blocked)
    }

    fn piece_blocks(&self, k: usize, p: Point, q: Point) -> Option<bool> {
        let (ia, ib) = self.pieces[k];
        let (a, b) = (self.corner(ia), self.corner(ib));
        if !Bounds::of(p, q).overlaps(Bounds::of(a, b)) {
            return Some(false);
        }
        let (a_side, b_side) = (orient(p, q, a), orient(p, q, b));
        if a_side == 0 && b_side == 0 {
            // On one line: do they share more than a point?
            let d = Vector::between(p, q);
            let (ta, tb) = (d.dot(Vector::between(p, a))?, d.dot(Vector::between(p, b))?);
            return Some(ta.min(tb).max(0) < ta.max(tb).min(d.dot(d)?));
        }
        if a_side == b_side {
            return Some(false);
        }
        let (p_side, q_side) = (orient(a, b, p), orient(a, b, q));
        if p_side == q_side && p_side != 0 {
            return Some(false);
        }
        if a_side * b_side * p_side * q_side != 0 {
            return Some(true);
        }
        // They can touch: a corner of the wall on the open segment, or p or q on the inside of the wall.
        for (corner, side) in [(ia, a_side), (ib, b_side)] {
            if side == 0 && strictly_between(self.corner(corner), p, q)? && !self.passes_beside(corner, Vector::between(p, q))? {
                return Some(true);
            }
        }
        Some((p_side == 0 && strictly_between(p, a, b)?) || (q_side == 0 && strictly_between(q, a, b)?))
    }

    /// From corner `start`, go in direction c through open space until a wall stops the line: where
    /// it crosses the inside of a wall, or at a corner with walls on both sides of it.
    /// The inner None means that nothing stops it: the plan is open there.
    pub fn extend(&self, start: usize, c: Vector) -> Option<Option<End>> {
        let mut v = start;
        loop {
            let Some(end) = self.first_hit(v, c)? else {
                return Some(None);
            };
            match end {
                End::Corner(r) if self.passes_beside(r, c)? => v = r,
                _ => return Some(Some(end)),
            }
        }
    }

    /// The first piece or corner that the ray from corner v in direction c meets.
    fn first_hit(&self, v: usize, c: Vector) -> Option<Option<End>> {
        let p = self.corner(v);
        let mut best: Option<(Fraction, End)> = None;
        for (k, &(ia, ib)) in self.pieces.iter().enumerate() {
            if ia == v || ib == v {
                continue;
            }
            let Some((t, end)) = self.hit(k, p, c)? else { continue };
            // A crossing goes before a corner at the same place.
            let nearer = |(held_t, held): (Fraction, End)| t < held_t || (t == held_t && matches!((end, held), (End::Crossing(_), End::Corner(_))));
            if best.is_none_or(nearer) {
                best = Some((t, end));
            }
        }
        Some(best.map(|(_, end)| end))
    }

    /// Where the ray from p in direction c meets piece k, as a multiple of c.
    fn hit(&self, k: usize, p: Point, c: Vector) -> Option<Option<(Fraction, End)>> {
        let (ia, ib) = self.pieces[k];
        let (a, b) = (self.corner(ia), self.corner(ib));
        let (piece, to_a) = (Vector::between(a, b), Vector::between(p, a));
        let across = c.cross(piece)?;
        let found = if across == 0 {
            if c.cross(to_a)? != 0 {
                return Some(None);
            }
            // Along the line: the nearer corner.
            let square = c.dot(c)?;
            let (ta, tb) = (Fraction::new(c.dot(to_a)?, square)?, Fraction::new(c.dot(Vector::between(p, b))?, square)?);
            if ta < tb { (ta, End::Corner(ia)) } else { (tb, End::Corner(ib)) }
        } else {
            let t = Fraction::new(to_a.cross(piece)?, across)?;
            // The place on the piece, from 0 at a to 1 at b.
            let s = Fraction::new(to_a.cross(c)?, across)?;
            if s.sign() < 0 || s > Fraction::ONE {
                return Some(None);
            }
            let end = if s.sign() == 0 {
                End::Corner(ia)
            } else if s == Fraction::ONE {
                End::Corner(ib)
            } else {
                End::Crossing(k)
            };
            (t, end)
        };
        Some((found.0.sign() > 0).then_some(found))
    }

    /// The position of an end on the line through `base` in direction c, as a multiple of c.
    pub fn position(&self, end: End, base: Point, c: Vector) -> Option<Fraction> {
        match end {
            End::Corner(r) => Fraction::new(c.dot(Vector::between(base, self.corner(r)))?, c.dot(c)?),
            End::Crossing(k) => {
                let (ia, ib) = self.pieces[k];
                let a = self.corner(ia);
                let piece = Vector::between(a, self.corner(ib));
                Fraction::new(Vector::between(base, a).cross(piece)?, c.cross(piece)?)
            }
        }
    }
}

/// r is on the line of p and q; is it between them, and not one of them?
fn strictly_between(r: Point, p: Point, q: Point) -> Option<bool> {
    let d = Vector::between(p, q);
    let t = d.dot(Vector::between(p, r))?;
    Some(0 < t && t < d.dot(d)?)
}

/// Each place where the insides of two walls cross.
fn find_crossings(walls: &[Segment]) -> Option<Vec<Crossing>> {
    let tree = SegmentTree::new(walls);
    let mut found = Vec::new();
    for (i, w) in walls.iter().enumerate() {
        let mut others = Vec::new();
        tree.any(w.a, w.b, |j| {
            if j > i {
                others.push(j);
            }
            false
        });
        for j in others {
            if let Some((point, exact)) = crossing(*w, walls[j])? {
                found.push(Crossing { walls: [i, j], point, exact });
            }
        }
    }
    Some(found)
}

/// The point where the insides of two walls cross, rounded to the nearest nano-unit, and whether it is
/// exact. The inner None means that they do not cross.
fn crossing(w: Segment, x: Segment) -> Option<Option<(Point, bool)>> {
    let sides = [orient(w.a, w.b, x.a) * orient(w.a, w.b, x.b), orient(x.a, x.b, w.a) * orient(x.a, x.b, w.b)];
    if sides != [-1, -1] {
        return Some(None);
    }
    let (c, e) = (Vector::between(w.a, w.b), Vector::between(x.a, x.b));
    let t = Fraction::new(Vector::between(w.a, x.a).cross(e)?, c.cross(e)?)?;
    let point = t.along(w.a, c)?;
    Some(Some((point, orient(w.a, w.b, point) == 0 && orient(x.a, x.b, point) == 0)))
}

/// The corners on a wall in order, from its end a to its end b. `crossed` holds the corners where other
/// walls cross it.
fn stops_along(wall: Segment, corners: &[Point], a: usize, b: usize, crossed: &[usize]) -> Option<Vec<usize>> {
    let along = Vector::between(wall.a, wall.b);
    let position = |k: usize| along.dot(Vector::between(wall.a, corners[k]));
    let bounds = Bounds::of(wall.a, wall.b);
    // The corners are in the order of x.
    let first = corners.partition_point(|c| c.x() < bounds.low.x());
    let last = corners.partition_point(|c| c.x() <= bounds.high.x());
    let mut inside: Vec<(i128, usize)> = Vec::new();
    for (k, &corner) in corners.iter().enumerate().take(last).skip(first) {
        if k != a && k != b && bounds.holds(corner) && orient(wall.a, wall.b, corner) == 0 {
            inside.push((position(k)?, k));
        }
    }
    // A rounded crossing can be just beside the wall. One that is rounded to an end of the wall is that end.
    for &k in crossed {
        if k != a && k != b {
            inside.push((position(k)?, k));
        }
    }
    inside.sort_unstable();
    inside.dedup();
    Some(std::iter::once(a).chain(inside.into_iter().map(|(_, k)| k)).chain([b]).collect())
}

/// Takes away the pieces with a corner that no other piece touches, until none is left.
fn without_loose_ends(mut pieces: Vec<Piece>, corner_count: usize) -> Vec<Piece> {
    loop {
        let mut degree = vec![0usize; corner_count];
        for piece in &pieces {
            degree[piece.corners.0] += 1;
            degree[piece.corners.1] += 1;
        }
        let before = pieces.len();
        pieces.retain(|piece| degree[piece.corners.0] > 1 && degree[piece.corners.1] > 1);
        if pieces.len() == before {
            return pieces;
        }
    }
}

/// Sorts directions counter-clockwise. (An insertion sort: a corner has few walls, and a comparison can fail.)
fn sort_by_angle(list: &mut [Vector]) -> Option<()> {
    for i in 1..list.len() {
        let mut j = i;
        while j > 0 && list[j].compare_angles(list[j - 1])?.is_lt() {
            list.swap(j - 1, j);
            j -= 1;
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::tests::{at, outline};

    fn square() -> Vec<Segment> {
        outline(&[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)])
    }

    #[test]
    fn walls_that_cross_make_a_corner() {
        let cross = [Segment { a: at(-1.0, 2.0), b: at(5.0, 2.0) }, Segment { a: at(2.0, 0.0), b: at(2.0, 4.0) }];
        let plan = Arrangement::new(&[square(), cross.to_vec()].concat()).unwrap();
        // Four corners of the square, four on its sides, one in the middle, and the two loose ends.
        assert_eq!((plan.corner_count(), plan.pieces.len(), plan.loose_piece_count), (11, 12, 2));
        let middle = plan.corners.binary_search(&at(2.0, 2.0)).unwrap();
        assert_eq!(plan.wedges(middle).len(), 4);
        assert_eq!(plan.toward(middle, Vector { x: 1, y: 0 }), Some(Toward::Wall));
        assert_eq!(plan.toward(middle, Vector { x: -1, y: 1 }), Some(Toward::Wedge(1)));
    }

    #[test]
    fn a_ray_passes_a_corner_and_stops_at_a_wall() {
        // The corner of a pillar at (2, 2) is on the diagonal, with both of its walls on one side.
        let pillar = outline(&[(2.0, 2.0), (3.0, 1.0), (3.0, 2.0)]);
        let plan = Arrangement::new(&[square(), pillar].concat()).unwrap();
        let start = plan.corners.binary_search(&at(0.0, 0.0)).unwrap();
        let far = plan.corners.binary_search(&at(4.0, 4.0)).unwrap();
        assert_eq!(plan.extend(start, Vector { x: 1, y: 1 }), Some(Some(End::Corner(far))));
        assert_eq!(plan.is_clear(at(0.0, 0.0), at(4.0, 4.0)), Some(true));
        assert_eq!(plan.is_clear(at(1.0, 1.0), at(2.0, 1.5)), Some(true));
        assert_eq!(plan.is_clear(at(1.0, 1.5), at(3.5, 1.5)), Some(false));
        assert!(matches!(plan.extend(start, Vector { x: 1, y: 2 }), Some(Some(End::Crossing(_)))));
        assert_eq!(plan.extend(far, Vector { x: 1, y: 0 }), Some(None));
    }
}
