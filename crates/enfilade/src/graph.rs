//! The graph type.

use crate::parallel::parallel_map;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

/// Why a graph cannot be made or searched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphError {
    /// An edge or a source names a vertex that the graph does not have.
    NotAVertex,
    /// The list of edges has an odd length, or the arrays are not in CSR form.
    BadShape,
    /// An edge is there twice, or joins a vertex to itself (only `from_csr` refuses this).
    NotSimple,
    /// 2^32 − 1 or more vertices, or 2^32 or more directed edges.
    TooLarge,
}

impl fmt::Display for GraphError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            GraphError::NotAVertex => "there is no vertex with this number",
            GraphError::BadShape => "the arrays do not describe a graph",
            GraphError::NotSimple => "an edge is repeated or joins a vertex to itself",
            GraphError::TooLarge => "the graph is too large: it must have fewer than 4294967295 vertices and 4294967296 directed edges",
        })
    }
}

impl std::error::Error for GraphError {}

/// A graph in compressed sparse row (CSR) form: the neighbours of u are
/// `targets[offsets[u] .. offsets[u + 1]]`. It has no repeated edge and no edge from a vertex to itself.
/// These facts are checked once, when the graph is made, and every method relies on them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Graph {
    offsets: Vec<usize>,
    targets: Vec<u32>,
}

impl Graph {
    /// From CSR arrays.
    pub fn from_csr(offsets: Vec<usize>, targets: Vec<u32>) -> Result<Graph, GraphError> {
        let Some((&last, starts)) = offsets.split_last() else {
            return Err(GraphError::BadShape);
        };
        check_size(starts.len(), targets.len())?;
        if offsets[0] != 0 || last != targets.len() || !offsets.is_sorted() {
            return Err(GraphError::BadShape);
        }
        if targets.iter().any(|&t| t as usize >= starts.len()) {
            return Err(GraphError::NotAVertex);
        }
        let graph = Graph { offsets, targets };
        if !graph.is_simple() {
            return Err(GraphError::NotSimple);
        }
        Ok(graph)
    }

    /// A graph with n vertices from undirected edges: `edges` holds a, b for each edge. The edges are a
    /// set, as in Turner et al. (2001): an edge that is given again, or that joins a vertex to itself,
    /// adds nothing. Neighbours are in the order of the edges.
    pub fn from_edges(n: usize, edges: &[u32]) -> Result<Graph, GraphError> {
        let (pairs, rest) = edges.as_chunks::<2>();
        if !rest.is_empty() {
            return Err(GraphError::BadShape);
        }
        check_size(n, edges.len())?;
        if edges.iter().any(|&v| v as usize >= n) {
            return Err(GraphError::NotAVertex);
        }
        // Count the neighbours of u at offsets[u + 1], then add them up.
        let mut offsets = vec![0usize; n + 1];
        for &v in edges {
            offsets[v as usize + 1] += 1;
        }
        for u in 0..n {
            offsets[u + 1] += offsets[u];
        }
        let mut free = offsets.clone();
        let mut targets = vec![0u32; edges.len()];
        for &[a, b] in pairs {
            for (from, to) in [(a, b), (b, a)] {
                targets[free[from as usize]] = to;
                free[from as usize] += 1;
            }
        }
        let graph = Graph { offsets, targets };
        Ok(if graph.is_simple() { graph } else { graph.simplified() })
    }

    /// The graph of n vertices where u and v are linked if `linked(state, u, v)` says so; it is asked
    /// once for each pair u < v. `linked` runs on several threads, each with its own state from `state`
    /// (for example a cache); the state must not change the answers.
    ///
    /// This is the way in for a new kind of space: only the test for "u sees v" depends on it.
    ///
    /// It stops soon after the graph has become too large, and does not ask for the pairs that are left.
    pub fn from_links<S>(n: usize, state: impl Fn() -> S + Sync, linked: impl Fn(&mut S, usize, usize) -> bool + Sync) -> Result<Graph, GraphError> {
        Graph::from_links_below(DIRECTED_EDGE_LIMIT, n, state, linked)
    }

    /// `limit` is a number of directed edges that is already too large.
    fn from_links_below<S>(
        limit: u64,
        n: usize,
        state: impl Fn() -> S + Sync,
        linked: impl Fn(&mut S, usize, usize) -> bool + Sync,
    ) -> Result<Graph, GraphError> {
        check_size(n, 0)?;
        let found = AtomicU64::new(0);
        let is_too_large = || 2 * found.load(Ordering::Relaxed) >= limit;
        let rows = parallel_map(n, state, |state, u| -> Vec<u32> {
            if is_too_large() {
                return Vec::new();
            }
            let mut row: Vec<u32> = (u + 1..n).filter(|&v| linked(state, u, v)).map(|v| v as u32).collect();
            // The rows are most of the memory, and one can have room for twice what it holds.
            row.shrink_to_fit();
            found.fetch_add(row.len() as u64, Ordering::Relaxed);
            row
        });
        if is_too_large() {
            return Err(GraphError::TooLarge);
        }
        // The neighbours of v below v come first, then those above it: the same order as from_edges
        // gives for the pairs in order.
        let mut offsets = vec![0usize; n + 1];
        for (u, row) in rows.iter().enumerate() {
            offsets[u + 1] += row.len();
            for &v in row {
                offsets[v as usize + 1] += 1;
            }
        }
        for u in 0..n {
            offsets[u + 1] += offsets[u];
        }
        let mut free = offsets.clone();
        let mut targets = vec![0u32; offsets[n]];
        for (u, row) in rows.iter().enumerate() {
            targets[free[u]..free[u] + row.len()].copy_from_slice(row);
            for &v in row {
                targets[free[v as usize]] = u as u32;
                free[v as usize] += 1;
            }
        }
        Ok(Graph { offsets, targets })
    }

    pub fn vertex_count(&self) -> usize {
        self.offsets.len() - 1
    }

    /// The number of directed edges: twice the number of undirected ones.
    pub fn directed_edge_count(&self) -> usize {
        self.targets.len()
    }

    /// The neighbours of v. Panics if v is not a vertex.
    pub fn neighbours(&self, v: usize) -> &[u32] {
        &self.targets[self.edges_of(v)]
    }

    /// The numbers of the directed edges that leave v, for [`crate::EdgeData`]. Panics if v is not a vertex.
    pub fn edges_of(&self, v: usize) -> std::ops::Range<usize> {
        self.offsets[v]..self.offsets[v + 1]
    }

    /// The vertex that directed edge e goes to.
    pub fn target(&self, e: usize) -> usize {
        self.targets[e] as usize
    }

    /// The number of neighbours of v that are not its neighbours in `other`, a graph on the same vertices.
    pub fn neighbours_not_in(&self, other: &Graph, v: usize) -> usize {
        let mut there = other.neighbours(v).to_vec();
        there.sort_unstable();
        self.neighbours(v).iter().filter(|w| there.binary_search(w).is_err()).count()
    }

    /// The part of the graph that holds the vertices in `kept`, numbered in the order of `kept`.
    pub fn induced(&self, kept: &[usize]) -> Result<Graph, GraphError> {
        let mut number = vec![u32::MAX; self.vertex_count()];
        for (k, &v) in kept.iter().enumerate() {
            *number.get_mut(v).ok_or(GraphError::NotAVertex)? = k as u32;
        }
        let mut offsets = vec![0];
        let mut targets = Vec::new();
        for &v in kept {
            targets.extend(self.neighbours(v).iter().map(|&w| number[w as usize]).filter(|&w| w != u32::MAX));
            offsets.push(targets.len());
        }
        Graph::from_csr(offsets, targets)
    }

    fn is_simple(&self) -> bool {
        // seen[w] is u + 1 for the last vertex u that has w as a neighbour.
        let mut seen = vec![0usize; self.vertex_count()];
        (0..self.vertex_count())
            .all(|u| self.neighbours(u).iter().all(|&w| w as usize != u && std::mem::replace(&mut seen[w as usize], u + 1) != u + 1))
    }

    /// Without repeated edges and loops; the neighbours that are left keep their order.
    fn simplified(&self) -> Graph {
        let mut seen = vec![0usize; self.vertex_count()];
        let mut offsets = vec![0];
        let mut targets = Vec::new();
        for u in 0..self.vertex_count() {
            for &w in self.neighbours(u) {
                if w as usize != u && std::mem::replace(&mut seen[w as usize], u + 1) != u + 1 {
                    targets.push(w);
                }
            }
            offsets.push(targets.len());
        }
        Graph { offsets, targets }
    }
}

/// A graph must have fewer directed edges than this.
const DIRECTED_EDGE_LIMIT: u64 = 1 << 32;

fn check_size(vertices: usize, directed_edges: usize) -> Result<(), GraphError> {
    if vertices as u64 >= u32::MAX as u64 || directed_edges as u64 >= DIRECTED_EDGE_LIMIT {
        return Err(GraphError::TooLarge);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_are_a_set() {
        let graph = Graph::from_edges(3, &[0, 1, 1, 0, 1, 1, 1, 2]).unwrap();
        assert_eq!(graph, Graph::from_edges(3, &[0, 1, 1, 2]).unwrap());
        assert_eq!(graph.neighbours(1), [0, 2]);
    }

    #[test]
    fn bad_input_is_refused() {
        assert_eq!(Graph::from_edges(2, &[0, 2]), Err(GraphError::NotAVertex));
        assert_eq!(Graph::from_edges(2, &[0]), Err(GraphError::BadShape));
        assert_eq!(Graph::from_csr(vec![], vec![]), Err(GraphError::BadShape));
        assert_eq!(Graph::from_csr(vec![0, 2, 1], vec![1]), Err(GraphError::BadShape));
        assert_eq!(Graph::from_csr(vec![0, 1], vec![1]), Err(GraphError::NotAVertex));
        assert_eq!(Graph::from_csr(vec![0, 1], vec![0]), Err(GraphError::NotSimple));
    }

    #[test]
    fn a_graph_that_is_too_large_stops_early() {
        let asked = AtomicU64::new(0);
        let make = |limit| Graph::from_links_below(limit, 2000, || (), |_, _, _| asked.fetch_add(1, Ordering::Relaxed) < u64::MAX);
        // All pairs are linked: 2000 · 1999 directed edges.
        assert!(make(2000 * 1999 + 1).is_ok());
        assert_eq!(make(2000 * 1999), Err(GraphError::TooLarge));
        asked.store(0, Ordering::Relaxed);
        assert_eq!(make(10), Err(GraphError::TooLarge));
        // Each thread ends the row that it is at.
        let threads = std::thread::available_parallelism().map_or(1, |t| t.get()) as u64;
        assert!(asked.load(Ordering::Relaxed) <= threads * 1999);
    }

    #[test]
    fn links_give_the_same_graph_as_edges() {
        let linked = |a: usize, b: usize| (a * 7 + b * 13) % 5 < 2;
        let n = 60;
        let mut edges = Vec::new();
        for a in 0..n {
            for b in a + 1..n {
                if linked(a, b) {
                    edges.extend([a as u32, b as u32]);
                }
            }
        }
        assert_eq!(Graph::from_links(n, || (), |_, a, b| linked(a, b)), Graph::from_edges(n, &edges));
    }
}
