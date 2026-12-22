//! Is the straight line between two points free of walls? The walls can be those that block sight, or those that
//! block movement.

use crate::geometry::{Bounds, Point, Segment, meets, orient};

/// A tree of boxes over segments. It finds the segments near a line of sight without a look at each one.
#[derive(Debug)]
pub(crate) struct SegmentTree {
    nodes: Vec<Node>,
    /// The numbers of the segments; each leaf has a part of it.
    order: Vec<usize>,
}

#[derive(Debug)]
struct Node {
    bounds: Bounds,
    content: Content,
}

#[derive(Debug)]
enum Content {
    /// A part of `order`.
    Leaf(std::ops::Range<usize>),
    /// The first child is the next node; this is the second.
    Branch(usize),
}

const LEAF_SIZE: usize = 4;

impl SegmentTree {
    pub fn new(segments: &[Segment]) -> SegmentTree {
        let mut tree = SegmentTree { nodes: Vec::new(), order: (0..segments.len()).collect() };
        if !segments.is_empty() {
            tree.build(segments, 0..segments.len());
        }
        tree
    }

    fn build(&mut self, segments: &[Segment], part: std::ops::Range<usize>) {
        let bounds_of = |&k: &usize| Bounds::of(segments[k].a, segments[k].b);
        let bounds = self.order[part.clone()].iter().map(bounds_of).reduce(Bounds::join).expect("a part is not empty");
        let number = self.nodes.len();
        self.nodes.push(Node { bounds, content: Content::Leaf(part.clone()) });
        if part.len() <= LEAF_SIZE {
            return;
        }
        // Split at the middle of the longer side.
        let wide = bounds.high.x() - bounds.low.x() >= bounds.high.y() - bounds.low.y();
        let half = part.len() / 2;
        self.order[part.clone()].select_nth_unstable_by_key(half, |k| {
            let b = bounds_of(k);
            if wide { b.low.x() as i128 + b.high.x() as i128 } else { b.low.y() as i128 + b.high.y() as i128 }
        });
        self.build(segments, part.start..part.start + half);
        self.nodes[number].content = Content::Branch(self.nodes.len());
        self.build(segments, part.start + half..part.end);
    }

    /// Is `test` true for a segment that can touch pq? It is asked for each segment that does touch
    /// pq, and for some that do not, until it says yes.
    pub fn any(&self, p: Point, q: Point, mut test: impl FnMut(usize) -> bool) -> bool {
        let pq = Bounds::of(p, q);
        let near = |bounds: Bounds| {
            if !bounds.overlaps(pq) {
                return false;
            }
            // Is the whole box on one side of the line?
            let sides = bounds.corners().map(|c| orient(p, q, c));
            !(sides == [1; 4] || sides == [-1; 4])
        };
        let mut todo = Vec::new();
        let mut next = if self.nodes.is_empty() { None } else { Some(0) };
        while let Some(k) = next {
            let node = &self.nodes[k];
            next = if near(node.bounds) {
                match &node.content {
                    Content::Leaf(part) => {
                        if self.order[part.clone()].iter().any(|&s| test(s)) {
                            return true;
                        }
                        todo.pop()
                    }
                    Content::Branch(second) => {
                        todo.push(*second);
                        Some(k + 1)
                    }
                }
            } else {
                todo.pop()
            };
        }
        false
    }
}

/// Walls that block lines of sight. A line is blocked if it meets a wall at any point, the ends of both
/// included.
#[derive(Debug)]
pub struct LineTest<'w> {
    walls: &'w [Segment],
    tree: SegmentTree,
}

impl<'w> LineTest<'w> {
    pub fn new(walls: &'w [Segment]) -> LineTest<'w> {
        LineTest { walls, tree: SegmentTree::new(walls) }
    }

    /// Can p see q?
    pub fn sees(&self, p: Point, q: Point) -> bool {
        self.sees_with(p, q, &mut None)
    }

    /// As `sees`. `blocker` keeps the wall that blocked last, which is tested first: nearby lines are
    /// often blocked by the same wall. It does not change the answer.
    pub fn sees_with(&self, p: Point, q: Point, blocker: &mut Option<usize>) -> bool {
        let blocks = |k: usize| meets(p, q, self.walls[k].a, self.walls[k].b);
        if blocker.is_some_and(blocks) {
            return false;
        }
        !self.tree.any(p, q, |k| {
            let blocked = blocks(k);
            if blocked {
                *blocker = Some(k);
            }
            blocked
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tree_gives_the_same_answers_as_each_wall_in_turn() {
        let mut x: u64 = 1;
        let mut coordinate = |size: u64| {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((x >> 33) % size) as i64
        };
        let mut point = |size| Point::new(coordinate(size), coordinate(size)).unwrap();
        for (count, size) in [(0, 10), (1, 10), (30, 12), (300, 1000)] {
            let walls: Vec<Segment> = (0..count)
                .map(|_| {
                    let a = point(size);
                    let b = point(10);
                    Segment { a, b: Point::new(a.x() + b.x(), a.y() + b.y()).unwrap() }
                })
                .collect();
            let line_test = LineTest::new(&walls);
            let mut blocker = None;
            let mut seen = 0;
            for _ in 0..3000 {
                let (p, q) = (point(size), point(size));
                let expected = !walls.iter().any(|w| meets(p, q, w.a, w.b));
                assert_eq!(line_test.sees(p, q), expected);
                assert_eq!(line_test.sees_with(p, q, &mut blocker), expected);
                seen += expected as usize;
            }
            assert!(seen > 0);
        }
    }
}
