//! Metric analysis (Turner 2004, pp. 10-14 and 18): lengths in nano-units, as exact integers.

use crate::geometry::{Point, length_of, squared_length};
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
/// for each vertex. None if a path is 2^64 − 1 nano-units long or longer.
pub fn metric_measures(movement: &Graph, sight: &Graph, points: &[Point]) -> Option<Vec<MetricMeasures>> {
    assert_eq!(movement.vertex_count(), points.len());
    metric_measures_with(movement, sight, |u, v| squared_length(points[u], points[v]))
}

/// The same for any kind of point: `squared(u, v)` is the squared distance of two vertices, in nano-units squared.
/// Panics if the graphs do not have the same number of vertices.
pub fn metric_measures_with(movement: &Graph, sight: &Graph, squared: impl Fn(usize, usize) -> u128 + Sync) -> Option<Vec<MetricMeasures>> {
    let n = movement.vertex_count();
    assert_eq!(sight.vertex_count(), n);
    let length = |u, v| length_of(squared(u, v));
    let edges = EdgeData::new(movement, |u, v| Some(length(u, v))).expect("each length is given");
    let rows = parallel_map(
        n,
        || (),
        |_, v| {
            let paths = shortest_lengths(&edges, v);
            if paths.contains(&Some(u64::MAX)) {
                return None;
            }
            let reached = || paths.iter().enumerate().filter_map(|(u, path)| path.map(|path| (path, u)));
            let visible = || sight.neighbours(v).iter().map(|&w| w as usize);
            Some(MetricMeasures {
                node_count: reached().count() as u64,
                total_shortest_path: reached().map(|(path, _)| path as u128).sum(),
                total_straight_line: reached().map(|(_, u)| length(v, u) as u128).sum(),
                first_moment: visible().map(|u| length(v, u) as u128).sum(),
                second_moment: visible().map(|u| squared(v, u)).fold(0, u128::saturating_add),
            })
        },
    );
    rows.into_iter().collect()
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
        let rows = metric_measures(&graph, &graph, &[p(0, 0), p(30, 0), p(30, 40), p(0, 90)]).unwrap();
        assert_eq!((rows[0].node_count, rows[0].total_shortest_path, rows[0].total_straight_line), (3, 100, 80));
        assert_eq!((rows[1].first_moment, rows[1].second_moment, rows[1].mean_shortest_path()), (70, 2500, Some(35)));
        assert_eq!((rows[3].node_count, rows[3].mean_shortest_path()), (1, None));

        let far = (1 << 62) - 1;
        let zigzag = [p(-far, 0), p(far, 0), p(-far, 1), p(far, 1)];
        assert_eq!(metric_measures(&graph, &graph, &zigzag).unwrap()[0].total_shortest_path, 6 * far as u128);
        let longer = Graph::from_edges(4, &[0, 1, 1, 2, 2, 3]).unwrap();
        assert_eq!(metric_measures(&longer, &longer, &zigzag), None);
    }
}
