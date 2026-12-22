//! The all-line axial map (milestone M5), as Turner, Penn and Hillier (2005, section 2.2) state the
//! rule of Penn et al. (1997): an axial line joins two intervisible corners of the plan when
//! "(a) both intervisible vertices are convex; or (b) one is convex and one is reflex, and the line
//! joining the vertices can be and is extended through open space past the reflex vertex; or (c) both
//! are reflex, and the line joining the vertices can be and is extended through open space past both
//! vertices". The handbook (Turner 2004, p. 23) adds that the corners are those reached from a point in
//! the open space, and that a preprocessing stage "tidies up any loose ends of lines".
//!
//! Every test is exact. A line is kept as two corners and the two places where it stops (a corner or a
//! crossing with a wall), and positions along it are fractions of 128-bit integers, compared with
//! 256-bit products.

use super::{Point, Wall, orient};

/// The direction from b to a. Each coordinate is below 2^62 in magnitude, so each part is below 2^63.
fn diff(a: Point, b: Point) -> (i128, i128) {
    (a.x as i128 - b.x as i128, a.y as i128 - b.y as i128)
}

fn cross(u: (i128, i128), v: (i128, i128)) -> Option<i128> {
    u.0.checked_mul(v.1)?.checked_sub(u.1.checked_mul(v.0)?)
}

fn dot(u: (i128, i128), v: (i128, i128)) -> Option<i128> {
    u.0.checked_mul(v.0)?.checked_add(u.1.checked_mul(v.1)?)
}

fn negate(u: (i128, i128)) -> Option<(i128, i128)> {
    Some((u.0.checked_neg()?, u.1.checked_neg()?))
}

fn same_point(a: Point, b: Point) -> bool {
    a.x == b.x && a.y == b.y
}

/// A fraction n / d with d > 0.
#[derive(Clone, Copy)]
pub struct Ratio {
    n: i128,
    d: i128,
}

fn ratio(n: i128, d: i128) -> Option<Ratio> {
    if d > 0 {
        Some(Ratio { n, d })
    } else if d < 0 {
        Some(Ratio {
            n: n.checked_neg()?,
            d: d.checked_neg()?,
        })
    } else {
        None
    }
}

/// a·b as (low, high) halves of 128 bits. (`u128::carrying_mul` is not stable in Rust yet.)
fn wide_product(a: u128, b: u128) -> (u128, u128) {
    const HALF: u128 = u64::MAX as u128;
    let (a1, a0) = (a >> 64, a & HALF);
    let (b1, b0) = (b >> 64, b & HALF);
    let (p00, p01, p10, p11) = (a0 * b0, a0 * b1, a1 * b0, a1 * b1);
    let middle = (p00 >> 64) + (p01 & HALF) + (p10 & HALF);
    let low = (p00 & HALF) | (middle << 64);
    let high = p11 + (p01 >> 64) + (p10 >> 64) + (middle >> 64);
    (low, high)
}

/// The sign of a·b − c·d, by exact 256-bit products.
fn compare_products(a: u128, b: u128, c: u128, d: u128) -> i32 {
    let (low1, high1) = wide_product(a, b);
    let (low2, high2) = wide_product(c, d);
    if high1 < high2 {
        -1
    } else if high1 > high2 {
        1
    } else if low1 < low2 {
        -1
    } else if low1 > low2 {
        1
    } else {
        0
    }
}

fn sign(x: i128) -> i32 {
    if x > 0 {
        1
    } else if x < 0 {
        -1
    } else {
        0
    }
}

/// The sign of x − y. Exact.
fn compare(x: Ratio, y: Ratio) -> i32 {
    let sx = sign(x.n);
    let sy = sign(y.n);
    if sx != sy {
        return if sx < sy { -1 } else { 1 };
    }
    if sx == 0 {
        return 0;
    }
    let c = compare_products(
        x.n.unsigned_abs(),
        y.d.unsigned_abs(),
        y.n.unsigned_abs(),
        x.d.unsigned_abs(),
    );
    if sx > 0 {
        c
    } else if c > 0 {
        -1
    } else if c < 0 {
        1
    } else {
        0
    }
}

/// round(t · c), half away from zero, exactly: the whole part of t times c, and the rest by long
/// division over the bits of c, so that no product needs more than 128 bits.
fn scaled(t: Ratio, c: i128) -> Option<i128> {
    let negative = (t.n < 0) != (c < 0);
    let n = t.n.unsigned_abs();
    let m = c.unsigned_abs();
    let d = t.d.unsigned_abs();
    if d == 0 {
        return None;
    }
    let whole = (n / d).checked_mul(m)?;
    let rest = n % d;
    let mut q: u128 = 0;
    let mut r: u128 = 0;
    let mut bit: u32 = 128;
    while bit > 0 {
        bit -= 1;
        q = q.checked_mul(2)?;
        r = r.checked_mul(2)?;
        if r >= d {
            r -= d;
            q = q.checked_add(1)?;
        }
        if m.checked_shr(bit)? & 1 == 1 {
            r = r.checked_add(rest)?;
            if r >= d {
                r -= d;
                q = q.checked_add(1)?;
            }
        }
    }
    if r.checked_mul(2)? >= d {
        q = q.checked_add(1)?;
    }
    let total = whole.checked_add(q)?;
    if total > 170141183460469231731687303715884105727 {
        return None;
    }
    let value = total as i128;
    Some(if negative { -value } else { value })
}

/// Which side a direction points to: 0 for angles in [0°, 180°), 1 for [180°, 360°).
fn half(d: (i128, i128)) -> u32 {
    if d.1 > 0 || (d.1 == 0 && d.0 > 0) {
        0
    } else {
        1
    }
}

/// Does direction a come strictly before b, counter-clockwise from the positive x axis?
fn before(a: (i128, i128), b: (i128, i128)) -> Option<bool> {
    let (ha, hb) = (half(a), half(b));
    if ha != hb {
        return Some(ha < hb);
    }
    Some(cross(a, b)? > 0)
}

fn same_direction(a: (i128, i128), b: (i128, i128)) -> Option<bool> {
    Some(cross(a, b)? == 0 && dot(a, b)? > 0)
}

/// Is d strictly inside the counter-clockwise turn from a to b?
fn inside(a: (i128, i128), b: (i128, i128), d: (i128, i128)) -> Option<bool> {
    let c = cross(a, b)?;
    if c > 0 {
        Some(cross(a, d)? > 0 && cross(d, b)? > 0)
    } else if c < 0 {
        Some(!(cross(b, d)? >= 0 && cross(d, a)? >= 0))
    } else {
        Some(cross(a, d)? > 0)
    }
}

/// `wedge` gives this for a direction along a wall.
pub const ALONG: usize = usize::MAX;

/// The point base + t · c, rounded to the nearest nano-unit.
fn at(base: Point, c: (i128, i128), t: Ratio) -> Option<(i64, i64)> {
    let x = (base.x as i128).checked_add(scaled(t, c.0)?)?;
    let y = (base.y as i128).checked_add(scaled(t, c.1)?)?;
    if x <= -4611686018427387904
        || x >= 4611686018427387904
        || y <= -4611686018427387904
        || y >= 4611686018427387904
    {
        return None;
    }
    Some((x as i64, y as i64))
}

/// Where an axial line stops: at a corner, or where it crosses the inside of a wall.
#[derive(Clone, Copy)]
pub enum End {
    Corner(usize),
    Crossing(usize),
}

/// The walls as a planar arrangement: corners, and walls between corners, with the walls at each
/// corner in counter-clockwise order. Each wall is split at each corner inside it and where another wall
/// crosses it, overlapping pieces are kept once, and loose ends are taken away.
pub struct Plan {
    corners: Vec<Point>,
    walls: Vec<(usize, usize)>,
    offsets: Vec<usize>,
    /// The direction of the wall in each slot, away from its corner. The slots of corner v are
    /// offsets[v] .. offsets[v + 1].
    headings: Vec<(i128, i128)>,
    /// The walls of the drawing (their two ends).
    drawn: Vec<(Point, Point)>,
    /// For each corner that is a crossing of walls rounded to a nano-unit, the walls that cross there;
    /// nothing for a corner that is exact.
    rounded: Vec<Vec<usize>>,
    /// The number of wall pieces with a loose end that were taken away.
    pub loose: usize,
}

/// An axial line: the line through two corners, from where it stops past the first to where it
/// stops past the second.
#[derive(Clone, Copy)]
pub struct Line {
    pub first: usize,
    pub second: usize,
    pub low: End,
    pub high: End,
}

/// The all-line map: the plan, its axial lines, and the edges of the axial graph (two lines that meet).
pub struct AllLines {
    pub plan: Plan,
    pub lines: Vec<Line>,
    pub edges: Vec<u32>,
    /// The corners of the open space around the seed (those that the search reached).
    pub reached: Vec<usize>,
}

/// The position of a corner in a sorted list of (x, y), or None.
fn find(keys: &[(i64, i64)], p: Point) -> Option<usize> {
    keys.binary_search(&(p.x, p.y)).ok()
}

/// The point where the insides of two walls cross, rounded to the nearest nano-unit, and whether it is
/// exact. The inner None means that they do not cross; the outer None, that a number is out of range.
fn crossing(p: Point, q: Point, a: Point, b: Point) -> Option<Option<(Point, bool)>> {
    let (plx, phx) = if p.x <= q.x { (p.x, q.x) } else { (q.x, p.x) };
    let (ply, phy) = if p.y <= q.y { (p.y, q.y) } else { (q.y, p.y) };
    let (alx, ahx) = if a.x <= b.x { (a.x, b.x) } else { (b.x, a.x) };
    let (aly, ahy) = if a.y <= b.y { (a.y, b.y) } else { (b.y, a.y) };
    if phx < alx || ahx < plx || phy < aly || ahy < ply {
        return Some(None);
    }
    let (o1, o2) = (orient(p, q, a), orient(p, q, b));
    let (o3, o4) = (orient(a, b, p), orient(a, b, q));
    if o1 == 0 || o2 == 0 || o3 == 0 || o4 == 0 || o1 == o2 || o3 == o4 {
        return Some(None);
    }
    let c = diff(q, p);
    let e = diff(b, a);
    let t = ratio(cross(diff(a, p), e)?, cross(c, e)?)?;
    let (x, y) = at(p, c, t)?;
    let r = Point::new(x, y)?;
    Some(Some((r, orient(p, q, r) == 0 && orient(a, b, r) == 0)))
}

impl Plan {
    pub fn corner(&self, k: usize) -> Option<Point> {
        self.corners.get(k).copied()
    }

    fn direction(&self, v: usize, slot: usize) -> Option<(i128, i128)> {
        if slot < *self.offsets.get(v)? {
            return None;
        }
        self.headings.get(slot).copied()
    }

    /// Do two corners lie along one wall of the drawing, or along two walls on one line, where at least
    /// one of them is a rounded crossing? The line between them is then along the wall, but the
    /// rounding can put it just beside the wall. (For exact corners, `wedge` finds this itself.)
    fn along_wall(&self, p: usize, q: usize) -> Option<bool> {
        let (rp, rq) = (self.rounded.get(p)?, self.rounded.get(q)?);
        if rp.is_empty() && rq.is_empty() {
            return Some(false);
        }
        let (walls, other) = if rp.is_empty() { (rq, p) } else { (rp, q) };
        let point = self.corner(other)?;
        for &i in walls {
            let (a, b) = *self.drawn.get(i)?;
            if orient(a, b, point) == 0 {
                return Some(true);
            }
            for &j in self.rounded.get(other)? {
                let (c, d) = *self.drawn.get(j)?;
                if i == j || (orient(a, b, c) == 0 && orient(a, b, d) == 0) {
                    return Some(true);
                }
            }
        }
        Some(false)
    }

    fn slots(&self, v: usize) -> Option<(usize, usize)> {
        let s = *self.offsets.get(v)?;
        let e = *self.offsets.get(v.checked_add(1)?)?;
        if e < s {
            return None;
        }
        Some((s, e - s))
    }

    /// From the walls of a drawing. None if there is no wall or a number is out of range.
    pub fn new(drawn: &[Wall]) -> Option<Plan> {
        let mut keys: Vec<(i64, i64)> = Vec::new();
        let mut points: Vec<Point> = Vec::new();
        let mut segments: Vec<(Point, Point)> = Vec::new();
        for w in drawn {
            if !same_point(w.a, w.b) {
                keys.push((w.a.x, w.a.y));
                keys.push((w.b.x, w.b.y));
                points.push(w.a);
                points.push(w.b);
                segments.push((w.a, w.b));
            }
        }
        // Two walls that cross make a corner where they cross: (first wall, second wall, point, exact).
        let mut crossings: Vec<(usize, usize, Point, bool)> = Vec::new();
        let mut i = 0;
        while i < segments.len() {
            let (p, q) = segments[i];
            let mut j = i + 1;
            while j < segments.len() {
                let (a, b) = segments[j];
                if let Some((r, exact)) = crossing(p, q, a, b)? {
                    keys.push((r.x, r.y));
                    points.push(r);
                    crossings.push((i, j, r, exact));
                }
                j += 1;
            }
            i += 1;
        }
        keys.sort_unstable();
        keys.dedup();
        // The corner for each key, in the order of the keys.
        let mut corners: Vec<Point> = Vec::new();
        for &(x, y) in &keys {
            for &p in &points {
                if p.x == x && p.y == y {
                    corners.push(p);
                    break;
                }
            }
        }
        if corners.len() != keys.len() || corners.is_empty() {
            return None;
        }
        let mut rounded: Vec<Vec<usize>> = Vec::new();
        while rounded.len() < corners.len() {
            rounded.push(Vec::new());
        }
        // The corners where each wall crosses others.
        let mut crossed: Vec<Vec<usize>> = Vec::new();
        while crossed.len() < segments.len() {
            crossed.push(Vec::new());
        }
        for &(i, j, r, exact) in &crossings {
            let k = find(&keys, r)?;
            crossed.get_mut(i)?.push(k);
            crossed.get_mut(j)?.push(k);
            if !exact {
                let walls_here = rounded.get_mut(k)?;
                walls_here.push(i);
                walls_here.push(j);
            }
        }
        // Split each wall at the corners inside it. A piece is (corner, corner, wall of the drawing).
        let mut split: Vec<(usize, usize, usize)> = Vec::new();
        let mut number = 0;
        while number < segments.len() {
            let (wa, wb) = segments[number];
            let a = find(&keys, wa)?;
            let b = find(&keys, wb)?;
            let along = diff(wb, wa);
            let length = dot(along, along)?;
            let mut inside_wall: Vec<(i128, usize)> = Vec::new();
            let mut k = 0;
            while k < corners.len() {
                let r = corners[k];
                if k != a && k != b && orient(wa, wb, r) == 0 {
                    let t = dot(diff(r, wa), along)?;
                    if t > 0 && t < length {
                        inside_wall.push((t, k));
                    }
                }
                k += 1;
            }
            for &k in crossed.get(number)? {
                // A crossing within the rounding of an end of the wall is that end.
                if k != a && k != b {
                    inside_wall.push((dot(diff(*corners.get(k)?, wa), along)?, k));
                }
            }
            inside_wall.sort_unstable();
            inside_wall.dedup();
            let mut previous = a;
            for &(_, k) in &inside_wall {
                split.push(if previous < k {
                    (previous, k, number)
                } else {
                    (k, previous, number)
                });
                previous = k;
            }
            split.push(if previous < b {
                (previous, b, number)
            } else {
                (b, previous, number)
            });
            number += 1;
        }
        split.sort_unstable();
        let mut pieces: Vec<(usize, usize, usize)> = Vec::new();
        for &(a, b, wall) in &split {
            let known = match pieces.last() {
                Some(&(c, d, _)) => a == c && b == d,
                None => false,
            };
            if !known {
                pieces.push((a, b, wall));
            }
        }
        let whole = pieces.len();
        // Take away loose ends: a piece with a corner that no other piece touches, until none is left.
        loop {
            let mut degree: Vec<usize> = Vec::new();
            while degree.len() < corners.len() {
                degree.push(0);
            }
            for &(a, b, _) in &pieces {
                if a < degree.len() && b < degree.len() {
                    degree[a] = degree[a].saturating_add(1);
                    degree[b] = degree[b].saturating_add(1);
                }
            }
            let mut kept: Vec<(usize, usize, usize)> = Vec::new();
            for &(a, b, wall) in &pieces {
                if a < degree.len() && b < degree.len() && degree[a] > 1 && degree[b] > 1 {
                    kept.push((a, b, wall));
                }
            }
            if kept.len() == pieces.len() {
                break;
            }
            pieces = kept;
        }
        // The walls at each corner, counter-clockwise, each with its direction.
        let mut walls: Vec<(usize, usize)> = Vec::new();
        let mut lists: Vec<Vec<(i128, i128)>> = Vec::new();
        while lists.len() < corners.len() {
            lists.push(Vec::new());
        }
        for &(a, b, wall) in &pieces {
            walls.push((a, b));
            if a < lists.len() && b < lists.len() {
                let mut heading = diff(*corners.get(b)?, *corners.get(a)?);
                if !rounded.get(a)?.is_empty() || !rounded.get(b)?.is_empty() {
                    // The direction of the wall as drawn, not that of the piece between rounded ends.
                    let (wa, wb) = *segments.get(wall)?;
                    let along = diff(wb, wa);
                    let same_way = dot(heading, along)?;
                    if same_way > 0 {
                        heading = along;
                    } else if same_way < 0 {
                        heading = negate(along)?;
                    }
                }
                lists[a].push(heading);
                lists[b].push(negate(heading)?);
            }
        }
        let mut offsets: Vec<usize> = Vec::new();
        let mut headings: Vec<(i128, i128)> = Vec::new();
        let mut v = 0;
        while v < lists.len() {
            offsets.push(headings.len());
            let list = &mut lists[v];
            // Insertion sort by angle; a corner has few walls.
            let mut i = 1;
            while i < list.len() {
                let mut j = i;
                while j > 0 && j < list.len() {
                    if before(list[j], list[j - 1])? {
                        let t = list[j - 1];
                        list[j - 1] = list[j];
                        list[j] = t;
                        j -= 1;
                    } else {
                        break;
                    }
                }
                i += 1;
            }
            for &heading in list.iter() {
                headings.push(heading);
            }
            v += 1;
        }
        offsets.push(headings.len());
        let loose = whole.saturating_sub(walls.len());
        Some(Plan {
            corners,
            walls,
            offsets,
            headings,
            drawn: segments,
            rounded,
            loose,
        })
    }

    /// The number of walls at corner v.
    fn degree(&self, v: usize) -> Option<usize> {
        Some(self.slots(v)?.1)
    }

    /// The wedge at corner v (the open angle between two walls that follow each other
    /// counter-clockwise) that holds direction d strictly; ALONG if d points along a wall.
    /// The wedge from the wall in slot i to the next has number i.
    fn wedge(&self, v: usize, d: (i128, i128)) -> Option<usize> {
        let (s, n) = self.slots(v)?;
        if n == 0 {
            return None;
        }
        let mut i = 0;
        while i < n {
            if same_direction(self.direction(v, s.checked_add(i)?)?, d)? {
                return Some(ALONG);
            }
            i += 1;
        }
        if n == 1 {
            return Some(0);
        }
        let mut i = 0;
        while i < n {
            let a = self.direction(v, s.checked_add(i)?)?;
            let b = self.direction(v, s.checked_add((i + 1) % n)?)?;
            if inside(a, b, d)? {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    /// Is wedge i at corner v less than 180° (a convex corner of the open space)?
    fn convex(&self, v: usize, i: usize) -> Option<bool> {
        let (s, n) = self.slots(v)?;
        if n < 2 || i >= n {
            return Some(false);
        }
        let a = self.direction(v, s.checked_add(i)?)?;
        let b = self.direction(v, s.checked_add((i + 1) % n)?)?;
        Some(cross(a, b)? > 0)
    }

    /// Are all the walls at corner v on one side of the line through v in direction f?
    fn one_side(&self, v: usize, f: (i128, i128)) -> Option<bool> {
        let w1 = self.wedge(v, f)?;
        let w2 = self.wedge(v, negate(f)?)?;
        Some(w1 != ALONG && w1 == w2)
    }

    /// Is the open segment pq in open space? A wall that crosses it, or runs along it, blocks it;
    /// a corner on it does not, if all the walls at that corner are on one side.
    fn clear(&self, p: Point, q: Point) -> Option<bool> {
        let d = diff(q, p);
        let length = dot(d, d)?;
        let (plx, phx) = if p.x <= q.x { (p.x, q.x) } else { (q.x, p.x) };
        let (ply, phy) = if p.y <= q.y { (p.y, q.y) } else { (q.y, p.y) };
        for &(ia, ib) in &self.walls {
            let a = self.corner(ia)?;
            let b = self.corner(ib)?;
            let (alx, ahx) = if a.x <= b.x { (a.x, b.x) } else { (b.x, a.x) };
            let (aly, ahy) = if a.y <= b.y { (a.y, b.y) } else { (b.y, a.y) };
            if phx < alx || ahx < plx || phy < aly || ahy < ply {
                continue;
            }
            let o1 = orient(p, q, a);
            let o2 = orient(p, q, b);
            if o1 == 0 && o2 == 0 {
                let ta = dot(d, diff(a, p))?;
                let tb = dot(d, diff(b, p))?;
                let low = if ta < tb { ta } else { tb };
                let high = if ta < tb { tb } else { ta };
                let from = if low > 0 { low } else { 0 };
                let to = if high < length { high } else { length };
                if from < to {
                    return Some(false);
                }
                continue;
            }
            if o1 == o2 {
                continue;
            }
            let o3 = orient(a, b, p);
            let o4 = orient(a, b, q);
            if o3 == o4 && o3 != 0 {
                continue;
            }
            if o1 != 0 && o2 != 0 && o3 != 0 && o4 != 0 {
                return Some(false);
            }
            // They touch: at a corner of the wall on the open segment, or at p or q.
            if o1 == 0 && !same_point(a, p) && !same_point(a, q) {
                let t = dot(d, diff(a, p))?;
                if t > 0 && t < length && !self.one_side(ia, d)? {
                    return Some(false);
                }
            }
            if o2 == 0 && !same_point(b, p) && !same_point(b, q) {
                let t = dot(d, diff(b, p))?;
                if t > 0 && t < length && !self.one_side(ib, d)? {
                    return Some(false);
                }
            }
            let e = diff(b, a);
            let span = dot(e, e)?;
            if o3 == 0 && !same_point(p, a) && !same_point(p, b) {
                let t = dot(e, diff(p, a))?;
                if t > 0 && t < span {
                    return Some(false);
                }
            }
            if o4 == 0 && !same_point(q, a) && !same_point(q, b) {
                let t = dot(e, diff(q, a))?;
                if t > 0 && t < span {
                    return Some(false);
                }
            }
        }
        Some(true)
    }

    /// From corner `start`, go in direction c through open space until a wall stops the line: where
    /// it crosses the inside of a wall, or at a corner with walls on both sides of it.
    /// None if nothing stops it (the plan is open there) or a number is out of range.
    fn extend(&self, start: usize, c: (i128, i128)) -> Option<End> {
        let cc = dot(c, c)?;
        let one = Ratio { n: 1, d: 1 };
        let mut v = start;
        let mut steps = 0;
        while steps <= self.corners.len() {
            let p = self.corner(v)?;
            let mut best: Option<(Ratio, End)> = None;
            let mut k = 0;
            while k < self.walls.len() {
                let (ia, ib) = self.walls[k];
                k += 1;
                if ia == v || ib == v {
                    continue;
                }
                let a = self.corner(ia)?;
                let b = self.corner(ib)?;
                let e = diff(b, a);
                let ap = diff(a, p);
                let den = cross(c, e)?;
                let mut event: Option<(Ratio, End)> = None;
                if den == 0 {
                    if cross(c, ap)? == 0 {
                        // Along the line: the nearer corner ahead.
                        let ta = ratio(dot(c, ap)?, cc)?;
                        let tb = ratio(dot(c, diff(b, p))?, cc)?;
                        let (t, r) = if compare(ta, tb) < 0 {
                            (ta, ia)
                        } else {
                            (tb, ib)
                        };
                        if t.n > 0 {
                            event = Some((t, End::Corner(r)));
                        }
                    }
                } else {
                    let t = ratio(cross(ap, e)?, den)?;
                    let s = ratio(cross(ap, c)?, den)?;
                    if t.n > 0 && s.n >= 0 && compare(s, one) <= 0 {
                        if s.n == 0 {
                            event = Some((t, End::Corner(ia)));
                        } else if compare(s, one) == 0 {
                            event = Some((t, End::Corner(ib)));
                        } else {
                            event = Some((t, End::Crossing(k - 1)));
                        }
                    }
                }
                if let Some((t, end)) = event {
                    let better = match best {
                        None => true,
                        Some((b, held)) => {
                            let order = compare(t, b);
                            order < 0
                                || (order == 0
                                    && match (end, held) {
                                        (End::Crossing(_), End::Corner(_)) => true,
                                        _ => false,
                                    })
                        }
                    };
                    if better {
                        best = Some((t, end));
                    }
                }
            }
            let (_, end) = best?;
            match end {
                End::Crossing(_) => return Some(end),
                End::Corner(r) => {
                    if self.one_side(r, c)? {
                        v = r;
                    } else {
                        return Some(end);
                    }
                }
            }
            steps += 1;
        }
        None
    }

    /// The position of an end on the line through corner `base` in direction c, as a multiple of c.
    fn position(&self, end: End, base: Point, c: (i128, i128)) -> Option<Ratio> {
        match end {
            End::Corner(r) => ratio(dot(c, diff(self.corner(r)?, base))?, dot(c, c)?),
            End::Crossing(k) => {
                let (ia, ib) = *self.walls.get(k)?;
                let a = self.corner(ia)?;
                let e = diff(self.corner(ib)?, a);
                ratio(cross(diff(a, base), e)?, cross(c, e)?)
            }
        }
    }

    /// The two ends of a line as positions along it from its first corner, the lower first.
    fn span(&self, line: Line) -> Option<(Point, (i128, i128), Ratio, Ratio)> {
        let base = self.corner(line.first)?;
        let c = diff(self.corner(line.second)?, base);
        let a = self.position(line.low, base, c)?;
        let b = self.position(line.high, base, c)?;
        Some(if compare(a, b) <= 0 {
            (base, c, a, b)
        } else {
            (base, c, b, a)
        })
    }

    /// The two ends of a line, rounded to the nearest nano-unit.
    pub fn ends(&self, line: Line) -> Option<((i64, i64), (i64, i64))> {
        let (base, c, a, b) = self.span(line)?;
        Some((at(base, c, a)?, at(base, c, b)?))
    }

    /// Do two lines meet (closed segments: touching counts)?
    fn meet(&self, l1: Line, l2: Line) -> Option<bool> {
        let (p1, c1, a1, b1) = self.span(l1)?;
        let (p2, c2, a2, b2) = self.span(l2)?;
        let den = cross(c1, c2)?;
        let w = diff(p2, p1);
        if den == 0 {
            if cross(w, c1)? != 0 {
                return Some(false);
            }
            // On one line: compare the ends of the second line along the first.
            let x = self.position(l2.low, p1, c1)?;
            let y = self.position(l2.high, p1, c1)?;
            let (lo, hi) = if compare(x, y) <= 0 { (x, y) } else { (y, x) };
            return Some(compare(lo, b1) <= 0 && compare(a1, hi) <= 0);
        }
        let s1 = ratio(cross(w, c2)?, den)?;
        let s2 = ratio(cross(w, c1)?, den)?;
        Some(
            compare(a1, s1) <= 0
                && compare(s1, b1) <= 0
                && compare(a2, s2) <= 0
                && compare(s2, b2) <= 0,
        )
    }

    /// Are two lines the same segment?
    fn same_line(&self, l1: Line, l2: Line) -> Option<bool> {
        let p = self.corner(l1.first)?;
        let q = self.corner(l1.second)?;
        if orient(p, q, self.corner(l2.first)?) != 0 || orient(p, q, self.corner(l2.second)?) != 0 {
            return Some(false);
        }
        let (_, c, a, b) = self.span(l1)?;
        let x = self.position(l2.low, p, c)?;
        let y = self.position(l2.high, p, c)?;
        let (lo, hi) = if compare(x, y) <= 0 { (x, y) } else { (y, x) };
        Some(compare(lo, a) == 0 && compare(hi, b) == 0)
    }
}

/// The all-line map of the open space that holds `seed`. None if the seed is not in open space with
/// a corner in sight, if a line runs out of the plan (the plan must be closed), or a number is out of
/// range.
pub fn all_lines(drawn: &[Wall], seed: Point) -> Option<AllLines> {
    let plan = Plan::new(drawn)?;
    let n = plan.corners.len();
    // States: a corner and one of its wedges, numbered by the wall slots.
    let total = *plan.offsets.get(n)?;
    let mut seen: Vec<bool> = Vec::new();
    while seen.len() < total {
        seen.push(false);
    }
    let mut todo: Vec<(usize, usize)> = Vec::new();
    let mut q = 0;
    while q < n {
        if plan.degree(q)? > 0 {
            let corner = plan.corner(q)?;
            if !same_point(corner, seed) && plan.clear(seed, corner)? {
                let w = plan.wedge(q, diff(seed, corner))?;
                if w != ALONG {
                    let state = plan.slots(q)?.0.checked_add(w)?;
                    if state < seen.len() && !seen[state] {
                        seen[state] = true;
                        todo.push((q, w));
                    }
                }
            }
        }
        q += 1;
    }
    if todo.is_empty() {
        return None;
    }
    // Pairs of intervisible corners, each with the wedge that the line leaves it by.
    let mut pairs: Vec<(usize, usize, usize, usize)> = Vec::new();
    while let Some((p, w)) = todo.pop() {
        let pp = plan.corner(p)?;
        let mut q = 0;
        while q < n {
            if q != p && plan.degree(q)? > 0 && !plan.along_wall(p, q)? {
                let qq = plan.corner(q)?;
                let d = diff(qq, pp);
                if plan.wedge(p, d)? == w {
                    let w2 = plan.wedge(q, negate(d)?)?;
                    if w2 != ALONG && plan.clear(pp, qq)? {
                        if p < q {
                            pairs.push((p, w, q, w2));
                        }
                        let state = plan.slots(q)?.0.checked_add(w2)?;
                        if state < seen.len() && !seen[state] {
                            seen[state] = true;
                            todo.push((q, w2));
                        }
                    }
                }
            }
            q += 1;
        }
    }
    let mut reached: Vec<usize> = Vec::new();
    let mut v = 0;
    while v < n {
        let (s, count) = plan.slots(v)?;
        let mut k = 0;
        while k < count {
            let state = s.checked_add(k)?;
            if state < seen.len() && seen[state] {
                reached.push(v);
                break;
            }
            k += 1;
        }
        v += 1;
    }
    // The lines: past a corner where the line can go on, extend it; stop at a convex corner;
    // drop the pair at a reflex corner that the line cannot pass.
    let mut lines: Vec<Line> = Vec::new();
    for &(p, w, q, w2) in &pairs {
        let pp = plan.corner(p)?;
        let qq = plan.corner(q)?;
        let back = diff(pp, qq);
        let low = if plan.wedge(p, back)? == w {
            Some(plan.extend(p, back)?)
        } else if plan.convex(p, w)? {
            Some(End::Corner(p))
        } else {
            None
        };
        let ahead = diff(qq, pp);
        let high = if plan.wedge(q, ahead)? == w2 {
            Some(plan.extend(q, ahead)?)
        } else if plan.convex(q, w2)? {
            Some(End::Corner(q))
        } else {
            None
        };
        if let (Some(low), Some(high)) = (low, high) {
            let line = Line {
                first: p,
                second: q,
                low,
                high,
            };
            let mut known = false;
            for &other in &lines {
                if plan.same_line(other, line)? {
                    known = true;
                    break;
                }
            }
            if !known {
                lines.push(line);
            }
        }
    }
    if lines.len() as u64 >= u32::MAX as u64 {
        return None;
    }
    let mut edges: Vec<u32> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let mut j = i + 1;
        while j < lines.len() {
            if plan.meet(lines[i], lines[j])? {
                edges.push(i as u32);
                edges.push(j as u32);
            }
            j += 1;
        }
        i += 1;
    }
    Some(AllLines {
        plan,
        lines,
        edges,
        reached,
    })
}

/// A hand-drawn axial map (Turner 2004, p. 21): each line of the drawing is an axial line, and two
/// lines that meet (touching counts) are joined. Returns the edges of the axial graph, or None if
/// there are too many lines.
pub fn drawn_lines(drawn: &[Wall]) -> Option<Vec<u32>> {
    if drawn.len() as u64 >= u32::MAX as u64 {
        return None;
    }
    let mut edges: Vec<u32> = Vec::new();
    let mut i = 0;
    while i < drawn.len() {
        let mut j = i + 1;
        while j < drawn.len() {
            if super::meets(drawn[i].a, drawn[i].b, drawn[j].a, drawn[j].b) {
                edges.push(i as u32);
                edges.push(j as u32);
            }
            j += 1;
        }
        i += 1;
    }
    Some(edges)
}

/// Is corner r on the line (its closed segment)?
fn passes(plan: &Plan, line: Line, r: usize) -> Option<bool> {
    let p = plan.corner(line.first)?;
    let q = plan.corner(line.second)?;
    let point = plan.corner(r)?;
    if orient(p, q, point) != 0 {
        return Some(false);
    }
    let (base, c, a, b) = plan.span(line)?;
    let t = plan.position(End::Corner(r), base, c)?;
    Some(compare(a, t) <= 0 && compare(t, b) <= 0)
}

/// Is every line that meets x (and x itself) still in the map, either y or a line that meets y?
/// `near` holds the sorted neighbours of each line in the all-line map.
fn subset(near: &[Vec<usize>], alive: &[bool], x: usize, y: usize) -> Option<bool> {
    let ny = near.get(y)?;
    if ny.binary_search(&x).is_err() {
        return Some(false);
    }
    for &z in near.get(x)? {
        if z != y && *alive.get(z)? && ny.binary_search(&z).is_err() {
            return Some(false);
        }
    }
    Some(true)
}

/// The fewest-line map by subset elimination with the surveillance condition (Turner, Penn and
/// Hillier 2005, sections 3.1 and 3.2.1). The connection set of a line is the line and the lines that
/// meet it; a line whose set is a subset of, or equal to, the set of another line that is left is
/// taken away, until none is. A corner p is surveilled by each line that meets a line through p (its
/// generation set G(p)); a line is not taken away if a corner would then have no such line. Lines are
/// taken in order of length, the shortest first, so that of two lines with the same set the shorter
/// goes. The topological-ring condition (section 3.2.2) is not applied (docs/SPEC.md, note 14).
/// Returns the numbers of the lines that are kept, in increasing order.
pub fn fewest_lines(map: &AllLines) -> Option<Vec<usize>> {
    let n = map.lines.len();
    let mut near: Vec<Vec<usize>> = Vec::new();
    while near.len() < n {
        near.push(Vec::new());
    }
    let mut e = 0;
    while e < map.edges.len() {
        let a = map.edges[e] as usize;
        let Some(&second) = map.edges.get(e.checked_add(1)?) else {
            break;
        };
        let b = second as usize;
        if a < near.len() && b < near.len() {
            near[a].push(b);
            near[b].push(a);
        }
        e = e.saturating_add(2);
    }
    let mut k = 0;
    while k < near.len() {
        near[k].sort_unstable();
        k += 1;
    }
    // For each corner, the lines that surveil it; for each line, the corners that it surveils.
    let mut cover: Vec<usize> = Vec::new();
    let mut watches: Vec<Vec<usize>> = Vec::new();
    while watches.len() < n {
        watches.push(Vec::new());
    }
    let mut mark: Vec<bool> = Vec::new();
    while mark.len() < n {
        mark.push(false);
    }
    for &r in &map.reached {
        let mut through: Vec<usize> = Vec::new();
        let mut i = 0;
        while i < n {
            if passes(&map.plan, map.lines[i], r)? {
                through.push(i);
            }
            i += 1;
        }
        if through.is_empty() {
            continue;
        }
        let number = cover.len();
        let mut count: usize = 0;
        let mut marked: Vec<usize> = Vec::new();
        for &g in &through {
            let mut list: Vec<usize> = Vec::new();
            list.push(g);
            for &z in near.get(g)? {
                list.push(z);
            }
            for &z in &list {
                if z < mark.len() && !mark[z] {
                    mark[z] = true;
                    marked.push(z);
                    count = count.saturating_add(1);
                    if z < watches.len() {
                        watches[z].push(number);
                    }
                }
            }
        }
        for &z in &marked {
            if z < mark.len() {
                mark[z] = false;
            }
        }
        cover.push(count);
    }
    // Shortest first.
    let mut order: Vec<(u128, usize)> = Vec::new();
    let mut i = 0;
    while i < n {
        let ((x1, y1), (x2, y2)) = map.plan.ends(map.lines[i])?;
        let a = Point::new(x1, y1)?;
        let b = Point::new(x2, y2)?;
        order.push((super::squared_length(a, b), i));
        i += 1;
    }
    order.sort_unstable();
    let mut alive: Vec<bool> = Vec::new();
    while alive.len() < n {
        alive.push(true);
    }
    let mut changed = true;
    let mut rounds: usize = 0;
    while changed && rounds <= n {
        changed = false;
        rounds += 1;
        for &(_, x) in &order {
            if x >= alive.len() || !alive[x] {
                continue;
            }
            let mut needed = false;
            for &c in watches.get(x)? {
                if *cover.get(c)? <= 1 {
                    needed = true;
                    break;
                }
            }
            if needed {
                continue;
            }
            let mut gone = false;
            for &y in near.get(x)? {
                if y < alive.len() && alive[y] && subset(&near, &alive, x, y)? {
                    gone = true;
                    break;
                }
            }
            if gone {
                alive[x] = false;
                for &c in watches.get(x)? {
                    if c < cover.len() {
                        cover[c] = cover[c].saturating_sub(1);
                    }
                }
                changed = true;
            }
        }
    }
    let mut kept: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < alive.len() {
        if alive[i] {
            kept.push(i);
        }
        i += 1;
    }
    Some(kept)
}

/// Choice, or betweenness (Freeman 1977, as Turner 2007, section 3.3, states it): for each line x,
/// the number of shortest journeys between two other lines that pass through x, over all ordered
/// pairs (origin, destination) of lines that reach each other: Turner's double sum
/// Σ_i Σ_j σ(i, x, j), i ≠ x ≠ j. Where a pair has several shortest paths, each path takes an
/// equal share of the journey: this is Freeman's split, and the expected value of Turner's rule
/// "choose one or other of the paths at random". Returns the choice of each vertex, or None if a
/// number of paths is too large to hold.
pub fn choice(graph: &spacedepth::Graph) -> Option<Vec<f64>> {
    let n = graph.vertex_count();
    let mut total: Vec<f64> = vec![0.0; n];
    let mut source = 0;
    while source < n {
        // Breadth-first search from the source, counting shortest paths.
        let mut depth: Vec<u32> = vec![u32::MAX; n];
        let mut paths: Vec<f64> = vec![0.0; n];
        let mut share: Vec<f64> = vec![0.0; n];
        *depth.get_mut(source)? = 0;
        *paths.get_mut(source)? = 1.0;
        let mut order: Vec<usize> = Vec::new();
        order.push(source);
        let mut head = 0;
        while head < order.len() {
            let v = order[head];
            head += 1;
            let dv = *depth.get(v)?;
            if dv >= u32::MAX - 1 {
                return None;
            }
            let next = dv + 1;
            let pv = *paths.get(v)?;
            if !pv.is_finite() {
                return None;
            }
            for &w in graph.neighbours(v)? {
                let w = w as usize;
                let dw = depth.get_mut(w)?;
                if *dw == u32::MAX {
                    *dw = next;
                    order.push(w);
                }
                if *dw == next {
                    let pw = paths.get_mut(w)?;
                    if !pw.is_finite() {
                        return None;
                    }
                    *pw = *pw + pv;
                }
            }
        }
        // Back from the farthest: the share of the journeys from the source that pass through v.
        let mut k = order.len();
        while k > 0 {
            k -= 1;
            let v = *order.get(k)?;
            let dv = *depth.get(v)?;
            let pv = *paths.get(v)?;
            if !pv.is_finite() || dv >= u32::MAX - 1 {
                return None;
            }
            let mut sum: f64 = 0.0;
            for &w in graph.neighbours(v)? {
                let w = w as usize;
                if *depth.get(w)? == dv + 1 {
                    let pw = *paths.get(w)?;
                    let sw = *share.get(w)?;
                    if !(pw >= 1.0) || !pw.is_finite() || !sw.is_finite() {
                        return None;
                    }
                    let ratio = pv / pw;
                    let more = 1.0 + sw;
                    if !ratio.is_finite() || !more.is_finite() {
                        return None;
                    }
                    let part = ratio * more;
                    if !part.is_finite() || !sum.is_finite() {
                        return None;
                    }
                    sum = sum + part;
                }
            }
            *share.get_mut(v)? = sum;
            if v != source {
                let t = total.get_mut(v)?;
                if !t.is_finite() || !sum.is_finite() {
                    return None;
                }
                *t = *t + sum;
            }
        }
        source += 1;
    }
    Some(total)
}
