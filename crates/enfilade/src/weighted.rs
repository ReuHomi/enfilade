//! Shortest paths where each edge has a length, or where each turn has a cost.

use crate::graph::Graph;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// A graph with one value for each directed edge, for example its length or its direction.
#[derive(Debug)]
pub struct EdgeData<'g, T> {
    pub graph: &'g Graph,
    /// In the order of [`Graph::edges_of`].
    pub values: Vec<T>,
}

impl<'g, T> EdgeData<'g, T> {
    /// `value(u, v)` for each directed edge from u to v; None if it gives None for one of them.
    pub fn new(graph: &'g Graph, mut value: impl FnMut(usize, usize) -> Option<T>) -> Option<EdgeData<'g, T>> {
        let mut values = Vec::with_capacity(graph.directed_edge_count());
        for u in 0..graph.vertex_count() {
            for &v in graph.neighbours(u) {
                values.push(value(u, v as usize)?);
            }
        }
        Some(EdgeData { graph, values })
    }
}

/// The length of the shortest path from `source` to each vertex (Dijkstra). None for a vertex that it
/// cannot reach. A length of `u64::MAX` means that long or longer. Panics if `source` is not a vertex.
pub fn shortest_lengths(edges: &EdgeData<u64>, source: usize) -> Vec<Option<u64>> {
    let mut best: Vec<Option<u64>> = vec![None; edges.graph.vertex_count()];
    best[source] = Some(0);
    let mut heap = BinaryHeap::from([Reverse((0u64, source))]);
    while let Some(Reverse((length, u))) = heap.pop() {
        if best[u] != Some(length) {
            continue;
        }
        for e in edges.graph.edges_of(u) {
            let v = edges.graph.target(e);
            let through = length.saturating_add(edges.values[e]);
            if best[v].is_none_or(|b| through < b) {
                best[v] = Some(through);
                heap.push(Reverse((through, v)));
            }
        }
    }
    best
}

/// How [`least_turns`] searches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnSearch {
    /// Over directed edges (where one stands and which way one faces): the least total turn.
    Exact,
    /// Each vertex keeps only its best arrival: much faster, never below the exact value.
    BestArrival,
}

/// The least total turn on a path from `source` to each vertex, where `turn(a, b)` is the cost to go on
/// along an edge with value b after one with value a: finite, and not negative. The first move is free
/// (Turner 2000, 5.2). None for a vertex that `source` cannot reach. Panics if `source` is not a vertex.
///
/// The values can be directions of any kind (angles in a plane, unit vectors in space).
pub fn least_turns<T>(edges: &EdgeData<T>, turn: impl Fn(&T, &T) -> f64, source: usize, search: TurnSearch) -> Vec<Option<f64>> {
    match search {
        TurnSearch::Exact => turns_over_edges(edges, turn, source),
        TurnSearch::BestArrival => turns_over_vertices(edges, turn, source),
    }
}

/// A heap entry: the least turn comes out first and, for equal turns, the greatest number. (The bits of
/// floats that are not negative sort as their values do.) The order of equal turns decides which arrival
/// `BestArrival` keeps, so a change of it changes results.
type Entry = (Reverse<u64>, usize);

fn entry(turn: f64, number: usize) -> Entry {
    debug_assert!(turn.is_finite() && turn.is_sign_positive());
    (Reverse(turn.to_bits()), number)
}

fn turns_over_edges<T>(edges: &EdgeData<T>, turn: impl Fn(&T, &T) -> f64, source: usize) -> Vec<Option<f64>> {
    let graph = edges.graph;
    let mut best = vec![None; graph.vertex_count()];
    best[source] = Some(0.0);
    // least[e]: the least turn to stand at the end of edge e, facing along it.
    let mut least = vec![f64::INFINITY; edges.values.len()];
    let mut heap = BinaryHeap::new();
    for e in graph.edges_of(source) {
        least[e] = 0.0;
        heap.push(entry(0.0, e));
    }
    while let Some((Reverse(bits), e)) = heap.pop() {
        let so_far = f64::from_bits(bits);
        if so_far > least[e] {
            continue;
        }
        let here = graph.target(e);
        if best[here].is_none_or(|b| so_far < b) {
            best[here] = Some(so_far);
        }
        for f in graph.edges_of(here) {
            let total = so_far + turn(&edges.values[e], &edges.values[f]);
            if total < least[f] {
                least[f] = total;
                heap.push(entry(total, f));
            }
        }
    }
    best
}

fn turns_over_vertices<T>(edges: &EdgeData<T>, turn: impl Fn(&T, &T) -> f64, source: usize) -> Vec<Option<f64>> {
    let graph = edges.graph;
    let n = graph.vertex_count();
    let mut best = vec![None; n];
    // The edge of the best arrival at each vertex.
    let mut arrival: Vec<Option<usize>> = vec![None; n];
    let mut done = vec![false; n];
    best[source] = Some(0.0);
    let mut heap = BinaryHeap::from([entry(0.0, source)]);
    while let Some((Reverse(bits), here)) = heap.pop() {
        if std::mem::replace(&mut done[here], true) {
            continue;
        }
        let so_far = f64::from_bits(bits);
        for f in graph.edges_of(here) {
            let cost = arrival[here].map_or(0.0, |e| turn(&edges.values[e], &edges.values[f]));
            let total = so_far + cost;
            let next = graph.target(f);
            if best[next].is_none_or(|b| total < b) {
                best[next] = Some(total);
                arrival[next] = Some(f);
                heap.push(entry(total, next));
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::tests::random_graph;

    #[test]
    fn with_unit_lengths_it_is_the_step_depth() {
        let graph = random_graph(100, 3, 8);
        let edges = EdgeData::new(&graph, |_, _| Some(1)).unwrap();
        for v in 0..100 {
            let steps: Vec<Option<u64>> = graph.depths_from(&[v]).unwrap().into_iter().map(|d| d.map(u64::from)).collect();
            assert_eq!(shortest_lengths(&edges, v), steps);
        }
    }

    #[test]
    fn a_long_edge_loses_to_two_short_ones() {
        let graph = Graph::from_edges(4, &[0, 1, 1, 2, 0, 2]).unwrap();
        let edges = EdgeData::new(&graph, |u, v| Some(if u + v == 2 { 10 } else { 3 })).unwrap();
        assert_eq!(shortest_lengths(&edges, 0), [Some(0), Some(3), Some(6), None]);
    }

    /// Headings in quarter turns: from the source go east, then north, then east again.
    #[test]
    fn each_corner_costs_its_turn() {
        let graph = Graph::from_edges(5, &[0, 1, 1, 2, 2, 3]).unwrap();
        let heading = |u: usize, v: usize| Some(if u.min(v) == 1 { 1.0 } else { 0.0 } + if u > v { 2.0 } else { 0.0 });
        let edges = EdgeData::new(&graph, heading).unwrap();
        let turn = |a: &f64, b: &f64| (a - b).abs().min(4.0 - (a - b).abs());
        for search in [TurnSearch::Exact, TurnSearch::BestArrival] {
            assert_eq!(least_turns(&edges, turn, 0, search), [Some(0.0), Some(0.0), Some(1.0), Some(2.0), None]);
        }
    }

    #[test]
    fn best_arrival_is_never_below_exact() {
        let graph = random_graph(60, 8, 3);
        let edges = EdgeData::new(&graph, |u, v| Some(((v * 37) % 41) as f64 - ((u * 37) % 41) as f64)).unwrap();
        let turn = |a: &f64, b: &f64| (a - b).abs();
        for v in 0..60 {
            let exact = least_turns(&edges, turn, v, TurnSearch::Exact);
            let fast = least_turns(&edges, turn, v, TurnSearch::BestArrival);
            assert!(exact.iter().zip(&fast).all(|(e, f)| e.is_some() == f.is_some() && e <= f));
        }
    }
}
