//! The fewest-line map by subset elimination with the surveillance condition (Turner, Penn and
//! Hillier 2005, sections 3.1 and 3.2.1). The connection set of a line is the line and the lines that
//! meet it; a line whose set is a subset of, or equal to, the set of another line that is left is
//! taken away, until none is. A corner p is surveilled by each line that meets a line through p (its
//! generation set G(p)); a line is not taken away if a corner would then have no such line. Lines are
//! taken in order of length, the shortest first, so that of two lines with the same set the shorter
//! goes. The topological-ring condition (section 3.2.2) is not applied (docs/SPEC.md, note 14).

use super::all_lines::AllLines;
use super::{AxialError, AxialMap};
use crate::geometry::squared_length;
use spacedepth::{Graph, parallel_map};

impl AllLines {
    /// The fewest-line map.
    pub fn fewest(&self) -> Result<AxialMap, AxialError> {
        let mut order = Vec::with_capacity(self.lines.len());
        for (k, line) in self.lines.iter().enumerate() {
            let segment = line.segment().ok_or(AxialError::OutOfRange)?;
            order.push((squared_length(segment.a, segment.b), k));
        }
        order.sort_unstable();
        let mut watch = Watch::new(self).ok_or(AxialError::OutOfRange)?;
        let near = &SortedNeighbours::new(&self.graph);
        let mut alive = vec![true; self.lines.len()];
        loop {
            let mut changed = false;
            for &(_, x) in &order {
                let redundant = |&y: &u32| alive[y as usize] && is_subset(near, &alive, x, y as usize);
                if alive[x] && !watch.needs(x) && near.of(x).iter().any(redundant) {
                    alive[x] = false;
                    watch.take_away(x);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        self.only(&(0..alive.len()).filter(|&k| alive[k]).collect::<Vec<_>>())
    }
}

struct SortedNeighbours(Vec<Vec<u32>>);

impl SortedNeighbours {
    fn new(graph: &Graph) -> SortedNeighbours {
        let sorted = |v: usize| {
            let mut list = graph.neighbours(v).to_vec();
            list.sort_unstable();
            list
        };
        SortedNeighbours((0..graph.vertex_count()).map(sorted).collect())
    }

    fn of(&self, v: usize) -> &[u32] {
        &self.0[v]
    }
}

/// Is every line that is left and meets x also y, or a line that meets y? (y meets x.)
fn is_subset(near: &SortedNeighbours, alive: &[bool], x: usize, y: usize) -> bool {
    near.of(x).iter().all(|&z| z as usize == y || !alive[z as usize] || near.of(y).binary_search(&z).is_ok())
}

/// Which lines surveil which corners.
struct Watch {
    /// For each corner, the number of lines that surveil it and are left.
    watchers: Vec<usize>,
    /// For each line, the corners that it surveils.
    corners_of: Vec<Vec<usize>>,
}

impl Watch {
    /// None if a number is out of range.
    fn new(map: &AllLines) -> Option<Watch> {
        let n = map.lines.len();
        let surveilled_by = |mark: &mut Vec<bool>, k: usize| -> Option<Vec<usize>> {
            let corner = map.plan.corner(map.reached[k]);
            let mut found = Vec::new();
            for (g, line) in map.lines.iter().enumerate() {
                if line.holds(corner)? {
                    let met = map.graph.neighbours(g).iter().map(|&z| z as usize);
                    found.extend(met.chain([g]).filter(|&z| !std::mem::replace(&mut mark[z], true)));
                }
            }
            found.iter().for_each(|&z| mark[z] = false);
            Some(found)
        };
        let mut watch = Watch { watchers: Vec::new(), corners_of: vec![Vec::new(); n] };
        for (k, lines) in parallel_map(map.reached.len(), || vec![false; n], surveilled_by).into_iter().enumerate() {
            let lines = lines?;
            watch.watchers.push(lines.len());
            lines.iter().for_each(|&z| watch.corners_of[z].push(k));
        }
        Some(watch)
    }

    /// Would a corner have no line without x?
    fn needs(&self, x: usize) -> bool {
        self.corners_of[x].iter().any(|&k| self.watchers[k] <= 1)
    }

    fn take_away(&mut self, x: usize) {
        self.corners_of[x].iter().for_each(|&k| self.watchers[k] -= 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::tests::{at, outline};

    #[test]
    fn an_l_needs_few_lines_and_keeps_one_piece() {
        let walls = outline(&[(0.0, 0.0), (9.0, 0.0), (9.0, 2.0), (2.0, 2.0), (2.0, 9.0), (0.0, 9.0)]);
        let all = AllLines::new(&walls, at(1.0, 1.0)).unwrap();
        let fewest = all.fewest().unwrap();
        assert!(fewest.lines.len() < all.line_count());
        let reached = fewest.graph.depths_from(&[0]).unwrap();
        assert!(reached.iter().all(|d| d.is_some()));
    }
}
