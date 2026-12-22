//! The all-line map, as Turner, Penn and Hillier (2005, section 2.2) state the rule of Penn et al.
//! (1997): an axial line joins two intervisible corners of the plan when "(a) both intervisible vertices
//! are convex; or (b) one is convex and one is reflex, and the line joining the vertices can be and is
//! extended through open space past the reflex vertex; or (c) both are reflex, and the line joining the
//! vertices can be and is extended through open space past both vertices". The handbook (Turner 2004,
//! p. 23) adds that the corners are those reached from a point in the open space, and that a
//! preprocessing stage "tidies up any loose ends of lines".

use super::arrangement::{Arrangement, End, Toward};
use super::{AxialError, AxialMap};
use crate::exact::{Fraction, Vector};
use crate::geometry::{Point, Segment};
use enfilade::{Graph, parallel_map};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

/// The all-line map of the open space around a seed.
#[derive(Debug)]
pub struct AllLines {
    pub(super) plan: Arrangement,
    pub(super) lines: Vec<Line>,
    /// Vertex v is `lines[v]`, and an edge joins two lines that meet.
    pub(super) graph: Graph,
    /// The corners of the open space around the seed.
    pub(super) reached: Vec<usize>,
}

/// An axial line: all the points base + t · c with low ≤ t ≤ high, where the line comes from two corners,
/// at t = 0 and t = 1. Each number is exact.
#[derive(Clone, Copy, Debug)]
pub(super) struct Line {
    pub base: Point,
    pub c: Vector,
    pub low: Fraction,
    pub high: Fraction,
    /// The things that stop the line at `low` and at `high`.
    ends: [End; 2],
}

/// Two corners that see each other, each with the wedge that the line leaves it by.
#[derive(Clone, Copy)]
struct Pair {
    p: usize,
    p_wedge: usize,
    q: usize,
    q_wedge: usize,
}

/// A corner and one of its wedges.
type Place = (usize, usize);

impl AllLines {
    /// The map can have no line, if no two corners of the space give one.
    pub fn new(walls: &[Segment], seed: Point) -> Result<AllLines, AxialError> {
        if walls.iter().all(|w| w.a == w.b) {
            return Err(AxialError::NoWalls);
        }
        let plan = Arrangement::new(walls).ok_or(AxialError::OutOfRange)?;
        let (pairs, reached) = intervisible_pairs(&plan, seed)?;
        let candidates = parallel_map(pairs.len(), || (), |_, k| axial_line(&plan, pairs[k]));
        let lines = distinct_lines(&plan, candidates)?;
        if lines.len() as u64 >= u32::MAX as u64 {
            return Err(AxialError::TooManyLines);
        }
        let failed = AtomicBool::new(false);
        let meet = |_: &mut (), i: usize, j: usize| {
            lines[i].meets(&lines[j], &plan).unwrap_or_else(|| {
                failed.store(true, Ordering::Relaxed);
                false
            })
        };
        let graph = Graph::from_links(lines.len(), || (), meet).map_err(|_| AxialError::TooManyLines)?;
        if failed.into_inner() {
            return Err(AxialError::OutOfRange);
        }
        Ok(AllLines { plan, lines, graph, reached })
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// The number of pieces of wall that were taken away because they had a loose end.
    pub fn loose_piece_count(&self) -> usize {
        self.plan.loose_piece_count
    }

    /// The map of all lines.
    pub fn all(&self) -> Result<AxialMap, AxialError> {
        self.only(&(0..self.lines.len()).collect::<Vec<_>>())
    }

    /// The map of these lines, in this order.
    pub(super) fn only(&self, kept: &[usize]) -> Result<AxialMap, AxialError> {
        let lines: Option<Vec<Segment>> = kept.iter().map(|&k| self.lines[k].segment()).collect();
        let graph = self.graph.induced(kept).expect("the kept lines are lines of the map");
        Ok(AxialMap { lines: lines.ok_or(AxialError::OutOfRange)?, graph })
    }
}

/// The pairs of corners that see each other, found from corner to corner from those that the seed sees,
/// and the corners that were reached.
fn intervisible_pairs(plan: &Arrangement, seed: Point) -> Result<(Vec<Pair>, Vec<usize>), AxialError> {
    let n = plan.corner_count();
    // Corners where all walls were taken away do not count.
    let corners: Vec<usize> = (0..n).filter(|&v| !plan.wedges(v).is_empty()).collect();
    let number = |(v, wedge): Place| plan.wedges(v).start + wedge;

    let mut start: Vec<Place> = Vec::new();
    for &q in &corners {
        let corner = plan.corner(q);
        if corner != seed
            && plan.is_clear(seed, corner).ok_or(AxialError::OutOfRange)?
            && let Toward::Wedge(wedge) = plan.toward(q, Vector::between(corner, seed)).ok_or(AxialError::OutOfRange)?
        {
            start.push((q, wedge));
        }
    }
    if start.is_empty() {
        return Err(AxialError::BadSeed);
    }

    // First find what each place that can be reached sees, a wave of places at a time.
    let mut views: Vec<Option<Vec<Place>>> = vec![None; plan.wedge_count()];
    let mut wave = start.clone();
    while !wave.is_empty() {
        wave.sort_unstable();
        wave.dedup();
        let found = parallel_map(wave.len(), || (), |_, k| view_from(plan, &corners, wave[k]));
        let mut next = Vec::new();
        for (&place, view) in wave.iter().zip(found) {
            let view = view.ok_or(AxialError::OutOfRange)?;
            next.extend_from_slice(&view);
            views[number(place)] = Some(view);
        }
        next.retain(|&place| views[number(place)].is_none());
        wave = next;
    }

    // Then take the places depth first. This order gives the lines their numbers.
    let mut seen = vec![false; plan.wedge_count()];
    let mut todo = Vec::new();
    let mut visit = |place: Place, todo: &mut Vec<Place>| {
        if !std::mem::replace(&mut seen[number(place)], true) {
            todo.push(place);
        }
    };
    start.into_iter().for_each(|place| visit(place, &mut todo));
    let mut pairs = Vec::new();
    while let Some((p, p_wedge)) = todo.pop() {
        for &(q, q_wedge) in views[number((p, p_wedge))].as_deref().expect("each reached place has a view") {
            if p < q {
                pairs.push(Pair { p, p_wedge, q, q_wedge });
            }
            visit((q, q_wedge), &mut todo);
        }
    }
    let reached = corners.into_iter().filter(|&v| plan.wedges(v).any(|k| seen[k])).collect();
    Ok((pairs, reached))
}

/// The corners that corner p sees through one of its wedges, each with the wedge it is seen through.
fn view_from(plan: &Arrangement, corners: &[usize], (p, wedge): Place) -> Option<Vec<Place>> {
    let from = plan.corner(p);
    let mut view = Vec::new();
    for &q in corners {
        if q == p || plan.along_wall(p, q) {
            continue;
        }
        let to = plan.corner(q);
        let d = Vector::between(from, to);
        if plan.toward(p, d)? != Toward::Wedge(wedge) {
            continue;
        }
        if let Toward::Wedge(q_wedge) = plan.toward(q, d.reversed())?
            && plan.is_clear(from, to)?
        {
            view.push((q, q_wedge));
        }
    }
    Some(view)
}

/// The axial line through two corners, or None if they give none. Past a corner where the line can go
/// on, it is extended; it stops at a convex corner; a reflex corner that the line cannot pass gives no line.
fn axial_line(plan: &Arrangement, pair: Pair) -> Result<Option<Line>, AxialError> {
    let base = plan.corner(pair.p);
    let c = Vector::between(base, plan.corner(pair.q));
    let out = AxialError::OutOfRange;
    let end = |v: usize, wedge: usize, onward: Vector| {
        if plan.toward(v, onward).ok_or(out)? == Toward::Wedge(wedge) {
            plan.extend(v, onward).ok_or(out)?.ok_or(AxialError::NotClosed).map(Some)
        } else {
            Ok(plan.is_convex(v, wedge).ok_or(out)?.then_some(End::Corner(v)))
        }
    };
    let (low, high) = (end(pair.p, pair.p_wedge, c.reversed())?, end(pair.q, pair.q_wedge, c)?);
    let (Some(low), Some(high)) = (low, high) else {
        return Ok(None);
    };
    let place = |end: End| plan.position(end, base, c).ok_or(out);
    Ok(Some(Line { base, c, low: place(low)?, high: place(high)?, ends: [low, high] }))
}

/// Keeps the first of the lines that are the same segment.
fn distinct_lines(plan: &Arrangement, candidates: Vec<Result<Option<Line>, AxialError>>) -> Result<Vec<Line>, AxialError> {
    let mut lines: Vec<Line> = Vec::new();
    // The lines that were kept, by the infinite line that they are on.
    let mut on_line: HashMap<(Vector, i128), Vec<usize>> = HashMap::new();
    for candidate in candidates {
        let Some(line) = candidate? else { continue };
        let held = on_line.entry(line.infinite_line().ok_or(AxialError::OutOfRange)?).or_default();
        let mut known = false;
        for &k in held.iter() {
            known |= lines[k].span_of(&line, plan).ok_or(AxialError::OutOfRange)? == (lines[k].low, lines[k].high);
        }
        if !known {
            held.push(lines.len());
            lines.push(line);
        }
    }
    Ok(lines)
}

impl Line {
    /// A key that two lines share if they are parts of one infinite line: its direction in lowest terms,
    /// and its moment about the origin.
    fn infinite_line(&self) -> Option<(Vector, i128)> {
        let divisor = gcd(self.c.x.unsigned_abs(), self.c.y.unsigned_abs()) as i128;
        let way = if (self.c.x, self.c.y) < (0, 0) { -divisor } else { divisor };
        let direction = Vector { x: self.c.x / way, y: self.c.y / way };
        let from_origin = Vector { x: self.base.x() as i128, y: self.base.y() as i128 };
        Some((direction, from_origin.cross(direction)?))
    }

    /// Where the ends of another line on the same infinite line are on this one, the lower first.
    fn span_of(&self, other: &Line, plan: &Arrangement) -> Option<(Fraction, Fraction)> {
        let [x, y] = other.ends.map(|end| plan.position(end, self.base, self.c));
        let (x, y) = (x?, y?);
        Some(if x <= y { (x, y) } else { (y, x) })
    }

    /// Do two lines meet (closed segments: touching counts)?
    fn meets(&self, other: &Line, plan: &Arrangement) -> Option<bool> {
        let across = self.c.cross(other.c)?;
        let w = Vector::between(self.base, other.base);
        if across == 0 {
            if w.cross(self.c)? != 0 {
                return Some(false);
            }
            let (low, high) = self.span_of(other, plan)?;
            return Some(low <= self.high && self.low <= high);
        }
        let on = |line: &Line, t: Fraction| line.low <= t && t <= line.high;
        Some(on(self, Fraction::new(w.cross(other.c)?, across)?) && on(other, Fraction::new(w.cross(self.c)?, across)?))
    }

    /// Is this point on the line?
    pub fn holds(&self, p: Point) -> Option<bool> {
        let w = Vector::between(self.base, p);
        if self.c.cross(w)? != 0 {
            return Some(false);
        }
        let t = Fraction::new(self.c.dot(w)?, self.c.dot(self.c)?)?;
        Some(self.low <= t && t <= self.high)
    }

    /// The line with its ends rounded to the nearest nano-unit.
    pub fn segment(&self) -> Option<Segment> {
        Some(Segment { a: self.low.along(self.base, self.c)?, b: self.high.along(self.base, self.c)? })
    }
}

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::tests::{at, outline};

    #[test]
    fn a_box_has_its_two_diagonals() {
        let walls = outline(&[(0.0, 0.0), (4.0, 0.0), (4.0, 3.0), (0.0, 3.0)]);
        let map = AllLines::new(&walls, at(1.0, 1.3)).unwrap().all().unwrap();
        assert_eq!((map.lines.len(), map.graph.neighbours(0)), (2, &[1][..]));
    }

    #[test]
    fn faults_are_told_apart() {
        let walls = outline(&[(0.0, 0.0), (4.0, 0.0), (4.0, 3.0), (0.0, 3.0)]);
        let error = |walls: &[Segment], seed| AllLines::new(walls, seed).err();
        assert_eq!(error(&[], at(1.0, 1.0)), Some(AxialError::NoWalls));
        assert_eq!(error(&walls[1..], at(1.0, 1.0)), Some(AxialError::BadSeed));
    }

    #[test]
    fn the_key_of_a_line_does_not_depend_on_its_corners() {
        let line = |a: (f64, f64), b: (f64, f64)| {
            let base = at(a.0, a.1);
            let c = Vector::between(base, at(b.0, b.1));
            Line { base, c, low: Fraction::ONE, high: Fraction::ONE, ends: [End::Corner(0); 2] }.infinite_line()
        };
        assert_eq!(line((0.0, 1.0), (3.0, 7.0)), line((2.0, 5.0), (1.0, 3.0)));
        assert_ne!(line((0.0, 1.0), (3.0, 7.0)), line((0.0, 2.0), (3.0, 8.0)));
    }
}
