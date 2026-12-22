//! Points and segments with exact tests.

use std::cmp::Ordering;

/// Coordinates are below this in magnitude: 2^62 nano-units, about 4.6 × 10^9 drawing units.
/// It keeps every product in `orient` inside an i128.
pub const LIMIT: i64 = 1 << 62;

/// A point, in nano-units. `Point::new` checks that its coordinates are below LIMIT in magnitude.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Point {
    x: i64,
    y: i64,
}

impl Point {
    pub const ORIGIN: Point = Point { x: 0, y: 0 };

    /// None if a coordinate is LIMIT or more in magnitude.
    pub fn new(x: i64, y: i64) -> Option<Point> {
        let fits = |c: i64| -LIMIT < c && c < LIMIT;
        (fits(x) && fits(y)).then_some(Point { x, y })
    }

    pub fn x(&self) -> i64 {
        self.x
    }

    pub fn y(&self) -> i64 {
        self.y
    }
}

/// A point with a height, in nano-units: a place in 3D.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Point3 {
    ground: Point,
    height: i64,
}

impl Point3 {
    /// None if the height is LIMIT or more in magnitude.
    pub fn new(ground: Point, height: i64) -> Option<Point3> {
        (-LIMIT < height && height < LIMIT).then_some(Point3 { ground, height })
    }

    pub fn ground(&self) -> Point {
        self.ground
    }

    pub fn height(&self) -> i64 {
        self.height
    }

    /// The squared distance to another point, exactly. Each of the three squares is below 2^126.
    pub fn squared_length(&self, other: Point3) -> u128 {
        let up = (self.height as i128 - other.height as i128).unsigned_abs();
        squared_length(self.ground, other.ground) + up * up
    }
}

/// A wall, or an axial line. Its ends belong to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    pub a: Point,
    pub b: Point,
}

/// A rectangle along the axes that holds its edges.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bounds {
    pub low: Point,
    pub high: Point,
}

impl Bounds {
    pub fn of(p: Point, q: Point) -> Bounds {
        Bounds { low: Point { x: p.x.min(q.x), y: p.y.min(q.y) }, high: Point { x: p.x.max(q.x), y: p.y.max(q.y) } }
    }

    pub fn join(self, other: Bounds) -> Bounds {
        Bounds {
            low: Point { x: self.low.x.min(other.low.x), y: self.low.y.min(other.low.y) },
            high: Point { x: self.high.x.max(other.high.x), y: self.high.y.max(other.high.y) },
        }
    }

    pub fn overlaps(self, other: Bounds) -> bool {
        self.low.x <= other.high.x && other.low.x <= self.high.x && self.low.y <= other.high.y && other.low.y <= self.high.y
    }

    pub fn holds(self, p: Point) -> bool {
        self.overlaps(Bounds { low: p, high: p })
    }

    pub fn corners(self) -> [Point; 4] {
        let Bounds { low, high } = self;
        [low, Point { x: high.x, y: low.y }, high, Point { x: low.x, y: high.y }]
    }
}

/// The sign of the turn a → b → c: 1 to the left, -1 to the right, 0 on one line.
pub fn orient(a: Point, b: Point, c: Point) -> i32 {
    let (bx, by) = (b.x as i128 - a.x as i128, b.y as i128 - a.y as i128);
    let (cx, cy) = (c.x as i128 - a.x as i128, c.y as i128 - a.y as i128);
    // The two products are compared, not subtracted: the difference could overflow.
    match (bx * cy).cmp(&(by * cx)) {
        Ordering::Greater => 1,
        Ordering::Less => -1,
        Ordering::Equal => 0,
    }
}

/// Do the closed segments pq and ab meet?
pub fn meets(p: Point, q: Point, a: Point, b: Point) -> bool {
    // Segments whose bounding boxes are apart cannot meet: a cheap test first.
    let (pq, ab) = (Bounds::of(p, q), Bounds::of(a, b));
    if !pq.overlaps(ab) {
        return false;
    }
    let (p_side, q_side) = (orient(a, b, p), orient(a, b, q));
    let (a_side, b_side) = (orient(p, q, a), orient(p, q, b));
    if p_side * q_side < 0 && a_side * b_side < 0 {
        return true;
    }
    // Otherwise they can only touch: an end of one is on the other.
    (p_side == 0 && ab.holds(p)) || (q_side == 0 && ab.holds(q)) || (a_side == 0 && pq.holds(a)) || (b_side == 0 && pq.holds(b))
}

/// The squared distance between two points, exactly.
pub fn squared_length(p: Point, q: Point) -> u128 {
    let dx = (p.x as i128 - q.x as i128).unsigned_abs();
    let dy = (p.y as i128 - q.y as i128).unsigned_abs();
    // Each difference is below 2^63, so the sum is below 2^127.
    dx * dx + dy * dy
}

/// The distance between two points, rounded to the nearest nano-unit.
pub fn length(p: Point, q: Point) -> u64 {
    length_of(squared_length(p, q))
}

/// The distance whose square is `squared`, rounded to the nearest nano-unit. For a square of two or three
/// differences of coordinates it is below 2^64.
pub fn length_of(squared: u128) -> u64 {
    rounded_sqrt(squared) as u64
}

/// The square root of n, rounded to the nearest integer. (An integer has no root that ends in ½.)
fn rounded_sqrt(n: u128) -> u128 {
    let s = n.isqrt();
    // (s + ½)² = s² + s + ¼: round up when n − s² > s.
    if n - s * s > s { s + 1 } else { s }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A point in drawing units.
    pub fn at(x: f64, y: f64) -> Point {
        Point::new((x * 1e9).round() as i64, (y * 1e9).round() as i64).unwrap()
    }

    /// The walls of a closed outline.
    pub fn outline(corners: &[(f64, f64)]) -> Vec<Segment> {
        (0..corners.len())
            .map(|k| {
                let (a, b) = (corners[k], corners[(k + 1) % corners.len()]);
                Segment { a: at(a.0, a.1), b: at(b.0, b.1) }
            })
            .collect()
    }

    #[test]
    fn segments_that_touch_meet() {
        let p = |x, y| Point::new(x, y).unwrap();
        assert!(meets(p(0, 0), p(4, 0), p(2, 0), p(2, 5)));
        assert!(meets(p(0, 0), p(4, 0), p(4, 0), p(9, 9)));
        assert!(meets(p(0, 0), p(4, 0), p(3, 0), p(9, 0)));
        assert!(!meets(p(0, 0), p(4, 0), p(5, 0), p(9, 0)));
        assert!(!meets(p(0, 0), p(4, 0), p(2, 1), p(2, 5)));
    }

    #[test]
    fn tests_are_exact_at_the_limit() {
        let m = LIMIT - 1;
        let p = |x, y| Point::new(x, y).unwrap();
        assert_eq!(orient(p(-m, -m), p(m, m), p(m - 1, m)), 1);
        assert_eq!(orient(p(-m, -m), p(m, m), p(0, 0)), 0);
        assert_eq!(Point::new(LIMIT, 0), None);
        assert_eq!(length(p(-m, 0), p(m, 0)), 2 * m as u64);
    }

    #[test]
    fn roots_are_rounded_to_nearest() {
        assert_eq!([0, 1, 2, 3, 6, 7, 12, 13].map(rounded_sqrt), [0, 1, 1, 2, 2, 3, 3, 4]);
    }
}
