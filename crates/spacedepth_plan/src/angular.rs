//! Angular analysis (Turner 2000, CASA Working Paper 23, sections 5.1-5.4).

use crate::geometry::Point;
use spacedepth::{EdgeData, Graph, TurnSearch, least_turns, parallel_map};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AngularMeasures {
    /// The number of points that the point can reach, itself included.
    pub node_count: u64,
    /// The total angular separation T_i = Σ_j A(p_ij) (Turner 2000, 5.4), where a turn of 90° is 1.
    pub total_depth: f64,
}

impl AngularMeasures {
    /// The mean over the other reached points. None if there is none.
    pub fn mean_depth(&self) -> Option<f64> {
        (self.node_count >= 2).then(|| self.total_depth / (self.node_count - 1) as f64)
    }
}

/// The measures of each vertex of a graph whose vertices are at `points`: the depth of a vertex is the
/// least total turn on a path to it ("the least change in absolute angle"). None if the ends of an
/// edge are 2^53 nano-units or more apart on an axis, which a float cannot hold exactly. Panics if there
/// is not a point for each vertex.
pub fn angular_measures(graph: &Graph, points: &[Point], search: TurnSearch) -> Option<Vec<AngularMeasures>> {
    assert_eq!(graph.vertex_count(), points.len());
    let edges = EdgeData::new(graph, |u, v| direction(points[u], points[v]))?;
    Some(parallel_map(
        points.len(),
        || (),
        |_, v| {
            let depths = least_turns(&edges, turn_cost, v, search);
            AngularMeasures { node_count: depths.iter().flatten().count() as u64, total_depth: depths.iter().flatten().fold(0.0, |sum, d| sum + d) }
        },
    ))
}

/// The direction from p to q in radians, −π to π.
fn direction(p: Point, q: Point) -> Option<f64> {
    let exact = |d: i64| (d.unsigned_abs() < 1 << 53).then_some(d as f64);
    // Correctly rounded, so that each platform gives the same bytes.
    Some(core_math::atan2(exact(q.y() - p.y())?, exact(q.x() - p.x())?))
}

/// The turn from direction a to direction b, from 0 (straight on) to 2 (turning back). A turn of 90°
/// costs 1 (Turner 2004, p. 26; Hillier and Iida 2004).
fn turn_cost(a: &f64, b: &f64) -> f64 {
    let turn = (b - a).abs();
    (if turn > PI { TAU - turn } else { turn }) / FRAC_PI_2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_right_angle_costs_1() {
        let p = |x, y| Point::new(x, y).unwrap();
        let graph = Graph::from_edges(4, &[0, 1, 1, 2, 2, 3]).unwrap();
        for search in [TurnSearch::Exact, TurnSearch::BestArrival] {
            let rows = angular_measures(&graph, &[p(0, 0), p(-5, 0), p(-5, -5), p(-9, -5)], search).unwrap();
            // 0 for the first two, then a turn of 90°, then another one.
            assert_eq!((rows[0].node_count, rows[0].total_depth, rows[0].mean_depth()), (4, 3.0, Some(1.0)));
        }
        assert_eq!(angular_measures(&graph, &[p(0, 0), p(1 << 53, 0), p(0, 0), p(0, 0)], TurnSearch::Exact), None);
    }

    #[test]
    fn a_turn_goes_the_short_way() {
        assert!((turn_cost(&(0.9 * PI), &(-0.9 * PI)) - 0.4).abs() < 1e-12);
        assert_eq!(turn_cost(&0.0, &PI), 2.0);
    }
}
