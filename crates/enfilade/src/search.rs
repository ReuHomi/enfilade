//! Breadth-first search. It gives the number of vertices at each depth, from which all depth measures
//! follow. There are two methods with the same result:
//!
//! - a queue over the neighbour lists: time in proportion to the edges, best for sparse graphs;
//! - rows of bits: one step takes in 64 vertices, best for dense graphs (a visibility graph often is).

use crate::graph::{Graph, GraphError};

/// The most memory that the bit rows may use, in bytes.
const MOST_BIT_MEMORY: u64 = 1 << 30;

/// A graph that is ready for many searches; threads can share it.
pub(crate) struct Searcher<'g> {
    graph: &'g Graph,
    bits: Option<BitRows>,
}

/// The memory of one search, to be used again by the next.
pub(crate) enum Scratch {
    Lists { depth: Vec<u32>, queue: Vec<u32>, mark: Vec<bool> },
    Bits { seen: Vec<u64>, frontier: Vec<u64>, next: Vec<u64> },
}

/// Row v holds one bit for each vertex: is it a neighbour of v?
struct BitRows {
    width: usize,
    words: Vec<u64>,
}

const UNREACHED: u32 = u32::MAX;

impl<'g> Searcher<'g> {
    pub fn new(graph: &'g Graph) -> Searcher<'g> {
        let n = graph.vertex_count() as u64;
        let words = n * n.div_ceil(64);
        // A search reads each directed edge once, or each word of the rows once.
        let dense = graph.directed_edge_count() as u64 >= words && words * 8 <= MOST_BIT_MEMORY;
        Searcher::with_method(graph, dense)
    }

    fn with_method(graph: &'g Graph, dense: bool) -> Searcher<'g> {
        Searcher { graph, bits: dense.then(|| BitRows::new(graph)) }
    }

    pub fn scratch(&self) -> Scratch {
        let n = self.graph.vertex_count();
        match &self.bits {
            None => Scratch::Lists { depth: vec![UNREACHED; n], queue: Vec::with_capacity(n), mark: vec![false; n] },
            Some(rows) => Scratch::Bits { seen: vec![0; rows.width], frontier: vec![0; rows.width], next: vec![0; rows.width] },
        }
    }

    /// The number of vertices at depth 0, 1, 2, ... from v.
    pub fn level_counts(&self, v: usize, scratch: &mut Scratch) -> Vec<u64> {
        match (scratch, &self.bits) {
            (Scratch::Bits { seen, frontier, next }, Some(rows)) => rows.level_counts(v, self.graph.vertex_count() as u64, seen, frontier, next),
            (Scratch::Lists { depth, queue, .. }, _) => {
                breadth_first(self.graph, &[v], depth, queue);
                let mut counts = Vec::new();
                for &w in queue.iter() {
                    let d = depth[w as usize] as usize;
                    if d == counts.len() {
                        counts.push(0);
                    }
                    counts[d] += 1;
                    depth[w as usize] = UNREACHED;
                }
                counts
            }
            (Scratch::Bits { .. }, None) => unreachable!("the scratch comes from this searcher"),
        }
    }

    /// The number of ordered pairs (j, k) of neighbours of v with an edge from j to k: the dividend of the
    /// clustering coefficient of Turner et al. (2001), p. 110.
    pub fn links_among_neighbours(&self, v: usize, scratch: &mut Scratch) -> u64 {
        let around = self.graph.neighbours(v);
        match (scratch, &self.bits) {
            (Scratch::Lists { mark, .. }, _) => {
                around.iter().for_each(|&w| mark[w as usize] = true);
                let links = around.iter().flat_map(|&j| self.graph.neighbours(j as usize)).filter(|&&k| mark[k as usize]).count();
                around.iter().for_each(|&w| mark[w as usize] = false);
                links as u64
            }
            (_, Some(rows)) => {
                let own = rows.row(v);
                around.iter().map(|&j| own.iter().zip(rows.row(j as usize)).map(|(a, b)| (a & b).count_ones() as u64).sum::<u64>()).sum()
            }
            (Scratch::Bits { .. }, None) => unreachable!("the scratch comes from this searcher"),
        }
    }
}

impl BitRows {
    fn new(graph: &Graph) -> BitRows {
        let n = graph.vertex_count();
        let width = n.div_ceil(64);
        let mut words = vec![0u64; n * width];
        for v in 0..n {
            for &w in graph.neighbours(v) {
                words[v * width + w as usize / 64] |= 1 << (w % 64);
            }
        }
        BitRows { width, words }
    }

    fn row(&self, v: usize) -> &[u64] {
        &self.words[v * self.width..(v + 1) * self.width]
    }

    fn level_counts(&self, v: usize, n: u64, seen: &mut [u64], frontier: &mut Vec<u64>, next: &mut Vec<u64>) -> Vec<u64> {
        seen.fill(0);
        frontier.fill(0);
        seen[v / 64] = 1 << (v % 64);
        frontier[v / 64] = 1 << (v % 64);
        let mut counts = vec![1];
        let mut reached = 1;
        while reached < n {
            next.fill(0);
            for (i, &word) in frontier.iter().enumerate() {
                let mut left = word;
                while left != 0 {
                    let u = i * 64 + left.trailing_zeros() as usize;
                    left &= left - 1;
                    next.iter_mut().zip(self.row(u)).for_each(|(a, b)| *a |= b);
                }
            }
            let mut found = 0;
            for (new, old) in next.iter_mut().zip(seen.iter_mut()) {
                *new &= !*old;
                *old |= *new;
                found += new.count_ones() as u64;
            }
            if found == 0 {
                break;
            }
            counts.push(found);
            reached += found;
            std::mem::swap(frontier, next);
        }
        counts
    }
}

/// The depths from a set of sources. On entry each depth is UNREACHED; on return `queue` holds the
/// vertices that were reached, in the order of their depth.
fn breadth_first(graph: &Graph, sources: &[usize], depth: &mut [u32], queue: &mut Vec<u32>) {
    queue.clear();
    for &s in sources {
        if depth[s] == UNREACHED {
            depth[s] = 0;
            queue.push(s as u32);
        }
    }
    let mut head = 0;
    while head < queue.len() {
        let u = queue[head] as usize;
        head += 1;
        for &w in graph.neighbours(u) {
            if depth[w as usize] == UNREACHED {
                depth[w as usize] = depth[u] + 1;
                queue.push(w);
            }
        }
    }
}

impl Graph {
    /// The step depth of each vertex from the nearest of `sources` (Turner 2004, "step depth"): the
    /// number of edges on a shortest path. None for a vertex that no source can reach.
    pub fn depths_from(&self, sources: &[usize]) -> Result<Vec<Option<u32>>, GraphError> {
        if sources.iter().any(|&s| s >= self.vertex_count()) {
            return Err(GraphError::NotAVertex);
        }
        let mut depth = vec![UNREACHED; self.vertex_count()];
        breadth_first(self, sources, &mut depth, &mut Vec::new());
        Ok(depth.into_iter().map(|d| (d != UNREACHED).then_some(d)).collect())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A graph from a small linear congruential generator, so that the tests are the same each time.
    pub fn random_graph(n: usize, percent: u64, seed: u64) -> Graph {
        let mut x = seed;
        let mut edges = Vec::new();
        for a in 0..n as u32 {
            for b in a + 1..n as u32 {
                x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                if (x >> 33) % 100 < percent {
                    edges.extend([a, b]);
                }
            }
        }
        Graph::from_edges(n, &edges).unwrap()
    }

    #[test]
    fn both_methods_agree_with_the_depths() {
        for (n, percent) in [(1, 0), (2, 100), (63, 3), (64, 4), (65, 50), (130, 2), (200, 1)] {
            let graph = random_graph(n, percent, n as u64);
            let lists = Searcher::with_method(&graph, false);
            let bits = Searcher::with_method(&graph, true);
            let (mut s1, mut s2) = (lists.scratch(), bits.scratch());
            for v in 0..n {
                let counts = lists.level_counts(v, &mut s1);
                assert_eq!(counts, bits.level_counts(v, &mut s2));
                let depths = graph.depths_from(&[v]).unwrap();
                for (d, &count) in counts.iter().enumerate() {
                    assert_eq!(depths.iter().filter(|&&x| x == Some(d as u32)).count() as u64, count);
                }
                assert_eq!(depths.iter().flatten().count() as u64, counts.iter().sum::<u64>());
                let brute =
                    graph.neighbours(v).iter().flat_map(|&j| graph.neighbours(j as usize)).filter(|k| graph.neighbours(v).contains(k)).count() as u64;
                assert_eq!(lists.links_among_neighbours(v, &mut s1), brute);
                assert_eq!(bits.links_among_neighbours(v, &mut s2), brute);
            }
        }
    }

    /// The contract of the Rattle original (`IsMultiBfsLabel`), which makes the depths the distances.
    #[test]
    fn depths_are_a_breadth_first_labelling() {
        let graph = random_graph(150, 2, 9);
        let sources = [3, 70, 3];
        let depth = graph.depths_from(&sources).unwrap();
        for v in 0..150 {
            assert_eq!(depth[v] == Some(0), sources.contains(&v));
            if let Some(d) = depth[v] {
                assert!(graph.neighbours(v).iter().all(|&w| depth[w as usize].is_some_and(|e| e <= d + 1)));
                assert!(d == 0 || graph.neighbours(v).iter().any(|&w| depth[w as usize] == Some(d - 1)));
            }
        }
        assert_eq!(graph.depths_from(&[150]), Err(GraphError::NotAVertex));
        assert_eq!(graph.depths_from(&[]).unwrap(), vec![None; 150]);
    }
}
