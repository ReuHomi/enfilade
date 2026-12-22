//! Choice, or betweenness.

use crate::graph::Graph;
use crate::measures::ratio;
use crate::parallel::parallel_map;

/// Choice (Freeman 1977, as Turner 2007, section 3.3, states it): for each vertex x, the number of
/// shortest journeys between two other vertices that pass through x, over all ordered pairs (origin,
/// destination) that reach each other: Σ_i Σ_j σ(i, x, j), i ≠ x ≠ j. Where a pair has several shortest
/// paths, each takes an equal share of the journey (docs/SPEC.md, note 15).
///
/// None if a number of paths is too large for a float. The graph must be undirected.
pub fn choice(graph: &Graph) -> Option<Vec<f64>> {
    let n = graph.vertex_count();
    let mut total = vec![0.0; n];
    // The sums of one block of sources at a time are in memory. They are added in the order of the
    // sources, since the order of additions can change the last bit.
    const BLOCK: usize = 256;
    let mut first = 0;
    while first < n {
        let sources = BLOCK.min(n - first);
        for sums in parallel_map(sources, || Scratch::new(n), |scratch, k| scratch.journeys_from(graph, first + k)) {
            total.iter_mut().zip(sums?).for_each(|(t, s)| *t += s);
        }
        first += sources;
    }
    Some(total)
}

/// Choice over (n − 1)(n − 2), the number of ordered pairs of other vertices (Turner 2007: "divide
/// through by the total number of possible journeys"). None if there is no such pair.
pub fn normalised_choice(choice: f64, vertex_count: usize) -> Option<f64> {
    let n = vertex_count as u64;
    if n < 3 {
        return None;
    }
    // Below 2^26 vertices the product is an exact float.
    let pairs = ratio((n - 1).checked_mul(n - 2)?, 1)?;
    Some(choice / pairs)
}

struct Scratch {
    depth: Vec<u32>,
    paths: Vec<f64>,
    order: Vec<u32>,
}

impl Scratch {
    fn new(n: usize) -> Scratch {
        Scratch { depth: vec![u32::MAX; n], paths: vec![0.0; n], order: Vec::with_capacity(n) }
    }

    /// For each vertex, the journeys from `source` that pass through it.
    fn journeys_from(&mut self, graph: &Graph, source: usize) -> Option<Vec<f64>> {
        let Scratch { depth, paths, order } = self;
        depth.fill(u32::MAX);
        paths.fill(0.0);
        order.clear();
        // Breadth-first search from the source, counting the shortest paths.
        depth[source] = 0;
        paths[source] = 1.0;
        order.push(source as u32);
        let mut head = 0;
        while head < order.len() {
            let v = order[head] as usize;
            head += 1;
            let (next, through) = (depth[v] + 1, paths[v]);
            if !through.is_finite() {
                return None;
            }
            for &w in graph.neighbours(v) {
                let w = w as usize;
                if depth[w] == u32::MAX {
                    depth[w] = next;
                    order.push(w as u32);
                }
                if depth[w] == next {
                    paths[w] += through;
                }
            }
        }
        // Back from the farthest: what goes on from v is shared by the vertices one step deeper.
        let mut share = vec![0.0; graph.vertex_count()];
        for &v in order.iter().rev() {
            let v = v as usize;
            let mut sum = 0.0;
            for &w in graph.neighbours(v) {
                let w = w as usize;
                if depth[w] == depth[v] + 1 {
                    sum += paths[v] / paths[w] * (1.0 + share[w]);
                }
            }
            share[v] = sum;
        }
        // A journey does not pass through its own origin.
        share[source] = 0.0;
        Some(share)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::tests::random_graph;

    #[test]
    fn known_graphs() {
        // The middle of a path of 3 is on the journeys 0 → 2 and 2 → 0.
        assert_eq!(choice(&Graph::from_edges(3, &[0, 1, 1, 2]).unwrap()).unwrap(), [0.0, 2.0, 0.0]);
        // In a ring of 4, two shortest paths share each journey across.
        assert_eq!(choice(&Graph::from_edges(4, &[0, 1, 1, 2, 2, 3, 3, 0]).unwrap()).unwrap(), [1.0; 4]);
        assert_eq!(normalised_choice(2.0, 3), Some(1.0));
        assert_eq!(normalised_choice(0.0, 2), None);
    }

    /// A journey of d steps passes through d − 1 vertices.
    #[test]
    fn the_sum_is_the_sum_of_d_minus_1() {
        let graph = random_graph(300, 2, 4);
        let journeys: u64 = graph.analyse(&[]).iter().map(|m| m.global.total_depth - (m.global.node_count - 1)).sum();
        let sum: f64 = choice(&graph).unwrap().iter().sum();
        assert!((sum - journeys as f64).abs() < 1e-9 * journeys as f64);
    }
}
