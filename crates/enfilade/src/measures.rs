//! The measures of a vertex (docs/SPEC.md, section 4). A measure that is not defined is None.

use crate::graph::Graph;
use crate::parallel::parallel_map;
use crate::search::{Scratch, Searcher};

/// The measures that come from the depths: of all the vertices that v can reach, or of those within a radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DepthMeasures {
    /// k: the number of vertices, v included.
    pub node_count: u64,
    /// TD: the sum of the depths.
    pub total_depth: u64,
    /// MD = TD / (k − 1), if k ≥ 2 (Teklenburg et al. 1993, eq. 1).
    pub mean_depth: Option<f64>,
    /// L = TD / k (Turner et al. 2001, p. 114).
    pub mean_shortest_path: Option<f64>,
    /// RA = 2 (MD − 1) / (k − 2), if k ≥ 3 (Teklenburg et al. 1993, eq. 5).
    pub relative_asymmetry: Option<f64>,
    /// RRA = RA / D_k (Teklenburg et al. 1993, eq. 7).
    pub real_relative_asymmetry: Option<f64>,
    /// 1 / RRA, if RA > 0 (docs/SPEC.md, note 2).
    pub integration_hh: Option<f64>,
}

/// The measures of v and the vertices around it, on the graph itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalMeasures {
    /// The number of neighbours (Turner et al. 2001, p. 109).
    pub connectivity: u64,
    /// Turner et al. (2001), p. 110, if there are 2 neighbours or more.
    pub clustering_coefficient: Option<f64>,
    /// The sum of 1 / connectivity over the neighbours (Turner 2004, p. 16).
    pub control: Option<f64>,
    /// The vertices up to radius 2, without v itself, over the connectivity (Turner 2004, p. 16).
    pub controllability: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VertexMeasures {
    pub global: DepthMeasures,
    pub local: LocalMeasures,
    /// One entry for each radius that was asked for, in that order (Turner 2004, p. 15).
    pub within: Vec<DepthMeasures>,
}

impl Graph {
    /// The measures of every vertex, in order, and the depth measures within each of `radii`.
    pub fn analyse(&self, radii: &[u32]) -> Vec<VertexMeasures> {
        let searcher = Searcher::new(self);
        parallel_map(self.vertex_count(), || searcher.scratch(), |scratch, v| self.measures(&searcher, scratch, v, radii))
    }

    fn measures(&self, searcher: &Searcher, scratch: &mut Scratch, v: usize, radii: &[u32]) -> VertexMeasures {
        let counts = searcher.level_counts(v, scratch);
        let up_to = |r: u32| DepthMeasures::from_level_counts(&counts[..counts.len().min((r as usize).saturating_add(1))]);
        let size = self.neighbours(v).len() as u64;
        let local = LocalMeasures {
            connectivity: size,
            clustering_coefficient: if size >= 2 { ratio(searcher.links_among_neighbours(v, scratch), size * (size - 1)) } else { None },
            control: self.control(v),
            controllability: ratio(up_to(2).node_count - 1, size),
        };
        VertexMeasures { global: DepthMeasures::from_level_counts(&counts), local, within: radii.iter().map(|&r| up_to(r)).collect() }
    }

    /// None only if a neighbour has no neighbours itself, which needs a directed graph.
    fn control(&self, v: usize) -> Option<f64> {
        self.neighbours(v).iter().try_fold(0.0, |sum, &u| Some(sum + ratio(1, self.neighbours(u as usize).len() as u64)?))
    }
}

impl DepthMeasures {
    /// From the number of vertices at depth 0, 1, 2, ...
    pub fn from_level_counts(counts: &[u64]) -> DepthMeasures {
        let node_count = counts.iter().sum();
        let total_depth = counts.iter().zip(0u64..).map(|(count, depth)| count * depth).sum();
        let ra = relative_asymmetry(total_depth, node_count).and_then(|(num, den)| ratio(num, den));
        let diamond = if node_count >= 3 { Some(diamond(node_count)) } else { None };
        DepthMeasures {
            node_count,
            total_depth,
            mean_depth: if node_count >= 2 { ratio(total_depth, node_count - 1) } else { None },
            mean_shortest_path: ratio(total_depth, node_count),
            relative_asymmetry: ra,
            real_relative_asymmetry: ra.zip(diamond).map(|(ra, d)| ra / d),
            integration_hh: ra.zip(diamond).filter(|&(ra, _)| ra > 0.0).map(|(ra, d)| d / ra),
        }
    }
}

/// RA = 2 (TD − (k − 1)) / ((k − 1)(k − 2)) as an exact fraction. None if k < 3. For the depths of a
/// graph, TD ≥ k − 1, since each vertex other than the source has a depth of 1 or more.
fn relative_asymmetry(td: u64, k: u64) -> Option<(u64, u64)> {
    if k < 3 {
        return None;
    }
    Some((2 * td.checked_sub(k - 1)?, (k - 1) * (k - 2)))
}

/// D_k, the relative asymmetry of the root of a diamond-shaped graph with k ≥ 3 nodes (Krüger 1989, as
/// Teklenburg et al. 1993 give it, eq. 6): 2 (k (log2((k + 2) / 3) − 1) + 1) / ((k − 1)(k − 2)).
fn diamond(k: u64) -> f64 {
    let kf = k as f64;
    // Correctly rounded, so that each platform gives the same bytes.
    let log = core_math::log2((kf + 2.0) / 3.0);
    2.0 * (kf * (log - 1.0) + 1.0) / ((k - 1) as f64 * (k - 2) as f64)
}

/// num / den. None if den is 0, or if one of them is above 2^53, where a float cannot hold every integer.
pub(crate) fn ratio(num: u64, den: u64) -> Option<f64> {
    const EXACT: u64 = 1 << 53;
    if den == 0 || num > EXACT || den > EXACT {
        return None;
    }
    Some(num as f64 / den as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::tests::random_graph;

    fn close(x: Option<f64>, y: f64) -> bool {
        x.is_some_and(|x| (x - y).abs() < 1e-12)
    }

    /// The worked examples in the README of the original.
    #[test]
    fn a_line_of_four_and_a_star_of_five() {
        let line = Graph::from_edges(4, &[0, 1, 1, 2, 2, 3]).unwrap().analyse(&[]);
        let end = line[0].global;
        assert_eq!((end.node_count, end.total_depth), (4, 6));
        assert!(close(end.mean_depth, 2.0) && close(end.mean_shortest_path, 1.5) && close(end.relative_asymmetry, 1.0));
        assert!(close(end.real_relative_asymmetry, 3.0) && close(end.integration_hh, 1.0 / 3.0));
        assert!(close(line[1].global.integration_hh, 1.0));
        let star = Graph::from_edges(5, &[0, 1, 0, 2, 0, 3, 0, 4]).unwrap().analyse(&[]);
        assert!(close(star[0].global.relative_asymmetry, 0.0) && star[0].global.integration_hh.is_none());
        assert!(close(star[1].global.relative_asymmetry, 0.5) && close(star[0].local.control, 4.0));
        assert!(close(star[1].local.controllability, 4.0));
    }

    #[test]
    fn a_vertex_alone_has_few_measures() {
        let row = &Graph::from_edges(1, &[]).unwrap().analyse(&[0])[0];
        assert_eq!((row.global.node_count, row.global.mean_depth, row.global.relative_asymmetry), (1, None, None));
        assert_eq!((row.local.clustering_coefficient, row.local.control, row.local.controllability), (None, Some(0.0), None));
        assert_eq!(row.within[0], row.global);
    }

    #[test]
    fn radius_n_is_global_and_radius_1_is_the_neighbourhood() {
        for row in random_graph(120, 3, 5).analyse(&[u32::MAX, 1]) {
            assert_eq!(row.within[0], row.global);
            assert_eq!(row.within[1].node_count, row.local.connectivity + 1);
            assert_eq!(row.within[1].total_depth, row.local.connectivity);
        }
    }

    #[test]
    fn a_complete_graph_is_one_cluster() {
        for row in random_graph(20, 100, 1).analyse(&[]) {
            assert_eq!(row.local.clustering_coefficient, Some(1.0));
        }
    }
}
