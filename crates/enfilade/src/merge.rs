//! Merge links (Turner 2004, p. 31): linked vertices "are considered one point", and "it takes zero
//! visual steps to go between them".

use crate::graph::{Graph, GraphError};
use crate::measures::VertexMeasures;

/// A graph with one vertex for each group of linked vertices.
#[derive(Debug)]
pub struct Merged {
    pub graph: Graph,
    /// The vertex of `graph` that holds each vertex of the original.
    pub group_of: Vec<usize>,
}

/// Merges linked vertices. Groups follow chains of links, and are numbered in the order of their
/// least vertex.
pub fn merge(graph: &Graph, merge_links: &[(usize, usize)]) -> Result<Merged, GraphError> {
    let n = graph.vertex_count();
    // least[v] leads to the least vertex of the group of v.
    let mut least: Vec<usize> = (0..n).collect();
    for &(a, b) in merge_links {
        if a >= n || b >= n {
            return Err(GraphError::NotAVertex);
        }
        let (a, b) = (root(&mut least, a), root(&mut least, b));
        least[a.max(b)] = a.min(b);
    }
    let mut group_of: Vec<usize> = Vec::with_capacity(n);
    let mut groups = 0;
    for v in 0..n {
        let r = root(&mut least, v);
        if r == v {
            group_of.push(groups);
            groups += 1;
        } else {
            group_of.push(group_of[r]);
        }
    }
    let mut edges = Vec::new();
    for u in 0..n {
        for &v in graph.neighbours(u) {
            if u < v as usize {
                edges.extend([group_of[u] as u32, group_of[v as usize] as u32]);
            }
        }
    }
    Ok(Merged { graph: Graph::from_edges(groups, &edges)?, group_of })
}

impl Merged {
    /// The measures of each vertex of the original graph: the depth measures from the merged graph, the
    /// local ones from the original (Turner 2004, p. 31).
    pub fn analyse(&self, original: &Graph, radii: &[u32]) -> Vec<VertexMeasures> {
        let groups = self.graph.analyse(radii);
        let mut rows = original.analyse(&[]);
        for (row, &group) in rows.iter_mut().zip(&self.group_of) {
            row.global = groups[group].global;
            row.within.clone_from(&groups[group].within);
        }
        rows
    }

    /// The step depth of each vertex of the original graph from the nearest of `sources`, through the links.
    pub fn depths_from(&self, sources: &[usize]) -> Result<Vec<Option<u32>>, GraphError> {
        let groups: Option<Vec<usize>> = sources.iter().map(|&s| self.group_of.get(s).copied()).collect();
        let depth = self.graph.depths_from(&groups.ok_or(GraphError::NotAVertex)?)?;
        Ok(self.group_of.iter().map(|&g| depth[g]).collect())
    }
}

fn root(least: &mut [usize], mut v: usize) -> usize {
    while least[v] != v {
        least[v] = least[least[v]];
        v = least[v];
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chains_of_links_make_one_group() {
        let line = Graph::from_edges(6, &[0, 1, 1, 2, 2, 3, 3, 4, 4, 5]).unwrap();
        let merged = merge(&line, &[(5, 3), (3, 0)]).unwrap();
        assert_eq!(merged.group_of, [0, 1, 2, 0, 3, 0]);
        // 0 - 1 - 2 - 0 is a ring, and 4 hangs on the group.
        assert_eq!(merged.graph.depths_from(&[3]).unwrap(), [Some(1), Some(2), Some(2), Some(0)]);
        assert_eq!(merged.depths_from(&[4]).unwrap(), [1, 2, 2, 1, 0, 1].map(Some));
        let rows = merged.analyse(&line, &[]);
        assert_eq!((rows[5].global.node_count, rows[5].global.total_depth, rows[5].local.connectivity), (4, 3, 1));
        assert_eq!(merge(&line, &[(0, 6)]).err(), Some(GraphError::NotAVertex));
    }
}
