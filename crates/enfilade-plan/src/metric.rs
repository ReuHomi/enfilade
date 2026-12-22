//! Metric analysis (Turner 2004, pp. 10-14 and 18): lengths in nano-units, as exact integers.

use crate::geometry::{Point, length, squared_length};
use enfilade::{EdgeData, Graph, parallel_map, shortest_lengths};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MetricMeasures {
    /// The number of points that the point can reach, itself included.
    pub node_count: u64,
    /// The sum of the shortest path lengths to the reached points.
    pub total_shortest_path: u128,
    /// The sum of the straight-line distances to the reached points.
    pub total_straight_line: u128,
    /// The sum of the distances to the visible points (the neighbours).
    pub first_moment: u128,
    /// The sum of the squared distances to the visible points, in nano-units squared.
    pub second_moment: u128,
}

/// The measures of each vertex of two graphs whose vertices are at `points`. The paths go along the edges of
/// `movement`, which cost the distance between their two points, rounded to one nano-unit; the visible points
/// are the neighbours in `sight`. (For a plan of walls the two are the same graph.) Panics if there is not a point
/// for each vertex.
pub fn metric_measures(movement: &Graph, sight: &Graph, points: &[Point]) -> Vec<MetricMeasures> {
    assert_eq!((movement.vertex_count(), sight.vertex_count()), (points.len(), points.len()));
    let edges = EdgeData::new(movement, |u, v| Some(length(points[u], points[v]))).expect("each length is given");
    parallel_map(
        points.len(),
        || (),
        |_, v| {
            let paths = shortest_lengths(&edges, v);
            let reached = || paths.iter().zip(points).filter_map(|(path, p)| path.map(|path| (path, p)));
            let visible = || sight.neighbours(v).iter().map(|&w| points[w as usize]);
            MetricMeasures {
                node_count: reached().count() as u64,
                total_shortest_path: reached().map(|(path, _)| path as u128).sum(),
                total_straight_line: reached().map(|(_, &p)| length(points[v], p) as u128).sum(),
                first_moment: visible().map(|p| length(points[v], p) as u128).sum(),
                second_moment: visible().map(|p| squared_length(points[v], p)).fold(0, u128::saturating_add),
            }
        },
    )
}

impl MetricMeasures {
    /// The mean over the other reached points, rounded to one nano-unit. None if there is none.
    pub fn mean_shortest_path(&self) -> Option<u128> {
        self.mean(self.total_shortest_path)
    }

    /// As `mean_shortest_path`, of the straight-line distances.
    pub fn mean_straight_line(&self) -> Option<u128> {
        self.mean(self.total_straight_line)
    }

    fn mean(&self, total: u128) -> Option<u128> {
        let others = self.node_count as u128 - 1;
        (others > 0).then(|| (total + others / 2) / others)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_round_a_corner() {
        let p = |x, y| Point::new(x, y).unwrap();
        let graph = Graph::from_edges(4, &[0, 1, 1, 2]).unwrap();
        let rows = metric_measures(&graph, &graph, &[p(0, 0), p(30, 0), p(30, 40), p(0, 90)]);
        assert_eq!((rows[0].node_count, rows[0].total_shortest_path, rows[0].total_straight_line), (3, 100, 80));
        assert_eq!((rows[1].first_moment, rows[1].second_moment, rows[1].mean_shortest_path()), (70, 2500, Some(35)));
        assert_eq!((rows[3].node_count, rows[3].mean_shortest_path()), (1, None));
    }
}
