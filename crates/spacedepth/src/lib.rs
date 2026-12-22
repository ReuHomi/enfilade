//! The core of spacedepth: step depths and the measures that come from them (docs/SPEC.md).
//!
//! This is a port of the Rattle crate `spacedepth`, whose contracts the Rattle compiler proved. The
//! proofs do not cover this code. The comments "Requires" and "Ensures" keep the contracts; the
//! conditions that are cheap to check are `debug_assert!`s, and the functions that have conditions
//! are private. Other code uses `Graph`, which checks its arrays once.

/// The depth of a vertex that the source cannot reach.
pub const UNREACHED: u32 = u32::MAX;

/// Returns the total depth and the node count of one row of depths.
///
/// The total depth is the sum of the reached depths. The node count is the number of reached vertices,
/// and it includes the source, whose depth is 0.
/// Requires: fewer than 2^32 depths.
fn totals(depth: &[u32]) -> (u64, u64) {
    debug_assert!((depth.len() as u64) < 1 << 32);
    let mut td: u64 = 0;
    let mut k: u64 = 0;
    for &d in depth {
        if d != UNREACHED {
            td += d as u64;
            k += 1;
        }
    }
    (td, k)
}

/// The mean depth TD / (k − 1), as the fraction (numerator, denominator). It exists only if k ≥ 2.
fn mean_depth(td: u64, k: u64) -> Option<(u64, u64)> {
    if k < 2 { None } else { Some((td, k - 1)) }
}

/// The mean shortest path length TD / k of Turner et al. (2001), as a fraction. It exists only if k ≥ 1.
fn mean_shortest_path(td: u64, k: u64) -> Option<(u64, u64)> {
    if k < 1 { None } else { Some((td, k)) }
}

/// The relative asymmetry 2 (TD − (k − 1)) / ((k − 1)(k − 2)), as a fraction.
///
/// It exists only if k ≥ 3 and TD ≥ k − 1. The second condition is always true for the depths of a graph,
/// since each reached vertex other than the source has a depth of at least 1.
///
/// Requires: TD < 2^63 and k ≤ 2^32.
fn relative_asymmetry(td: u64, k: u64) -> Option<(u64, u64)> {
    debug_assert!(k <= 1 << 32 && td < 1 << 63);
    if k < 3 || td + 1 < k {
        None
    } else {
        Some((2 * (td + 1 - k), (k - 1) * (k - 2)))
    }
}

/// Returns true if each target is less than `n`.
fn targets_below(targets: &[u32], n: usize) -> bool {
    for &t in targets {
        if t as usize >= n {
            return false;
        }
    }
    true
}

/// Returns true if each index is less than `n`.
fn indices_below(indices: &[usize], n: usize) -> bool {
    for &x in indices {
        if x >= n {
            return false;
        }
    }
    true
}

/// Returns true if the offsets go up from 0, never down, and the last one is `end`.
fn offsets_chain(offsets: &[usize], end: usize) -> bool {
    let mut low: usize = 0;
    for &x in offsets {
        if x < low {
            return false;
        }
        low = x;
    }
    low == end
}

/// Returns true if `offsets` and `targets` make a graph in CSR form (docs/SPEC.md C5).
fn is_csr(offsets: &[usize], targets: &[u32]) -> bool {
    if offsets.len() == 0 {
        return false;
    }
    offsets_chain(offsets, targets.len()) && targets_below(targets, offsets.len() - 1)
}

/// Returns the step depth of each vertex from `source`, by breadth-first search, level by level.
/// A vertex that `source` cannot reach gets UNREACHED.
///
/// `offsets` and `targets` are a graph in CSR form: the neighbours of u are targets[offsets[u] .. offsets[u + 1]].
///
/// Requires: the arrays are in CSR form (`is_csr`), there are fewer than 2^32 offsets, and the source is a vertex.
///
/// Ensures: one depth for each vertex; the source, and no other vertex, has depth 0; an edge from a
/// vertex at depth a goes to a vertex at depth a + 1 or less; each vertex at depth a + 1 has a neighbour
/// at depth a. So the depths are the shortest-path distances.
fn depths(offsets: &[usize], targets: &[u32], source: usize) -> Vec<u32> {
    debug_assert!(source + 1 < offsets.len());
    let n = offsets.len() - 1;
    let mut depth: Vec<u32> = Vec::new();
    while depth.len() < n {
        depth.push(UNREACHED);
    }
    depth[source] = 0;
    // `frontier` counts the vertices at `level`.
    let mut level: u32 = 0;
    let mut frontier: usize = 1;
    while frontier > 0 {
        let mut next: usize = 0;
        let mut u: usize = 0;
        while u < n {
            if depth[u] == level {
                let mut e = offsets[u];
                let end = offsets[u + 1];
                while e < end {
                    let w = targets[e] as usize;
                    if depth[w] == UNREACHED {
                        depth[w] = level + 1;
                        next += 1;
                    }
                    e += 1;
                }
            }
            u += 1;
        }
        frontier = next;
        level += 1;
    }
    depth
}

/// The step depth of each vertex from the nearest of a set of sources (multi-source breadth-first
/// search; Turner 2004, "step depth" from a selection of locations). Each source gets 0; a vertex
/// that no source can reach gets UNREACHED. With no source, every vertex is UNREACHED.
///
/// Requires: as for `depths`, and each source is a vertex. Ensures: as for `depths`, with the set in
/// place of the source.
fn depths_from(offsets: &[usize], targets: &[u32], sources: &[usize]) -> Vec<u32> {
    debug_assert!(sources.iter().all(|&s| s + 1 < offsets.len()));
    let n = offsets.len() - 1;
    let mut depth: Vec<u32> = Vec::new();
    while depth.len() < n {
        depth.push(UNREACHED);
    }
    // `frontier` counts the vertices at `level`.
    let mut frontier: usize = 0;
    let mut i = 0;
    while i < sources.len() {
        let s = sources[i];
        if depth[s] == UNREACHED {
            depth[s] = 0;
            frontier += 1;
        }
        i += 1;
    }
    let mut level: u32 = 0;
    while frontier > 0 {
        let mut next: usize = 0;
        let mut u: usize = 0;
        while u < n {
            if depth[u] == level {
                let mut e = offsets[u];
                let end = offsets[u + 1];
                while e < end {
                    let w = targets[e] as usize;
                    if depth[w] == UNREACHED {
                        depth[w] = level + 1;
                        next += 1;
                    }
                    e += 1;
                }
            }
            u += 1;
        }
        frontier = next;
        level += 1;
    }
    depth
}

/// D_k, the relative asymmetry of the root of a diamond-shaped graph with k nodes
/// (Krüger 1989, as given by Teklenburg et al. 1993, eq. 6):
/// D_k = 2 (k (log2((k + 2) / 3) − 1) + 1) / ((k − 1)(k − 2)).
///
/// It never gives a NaN. Each step checks that its value is finite, and returns None if not;
/// for 3 ≤ k ≤ 2^32 every value is finite, so None does not happen in practice.
///
/// Requires: 3 ≤ k ≤ 2^32.
fn diamond(k: u64) -> Option<f64> {
    debug_assert!((3..=1 << 32).contains(&k));
    let kf = k as f64;
    let l = core_math::log2((kf + 2.0) / 3.0);
    if !l.is_finite() {
        return None;
    }
    let a = l - 1.0;
    if !a.is_finite() {
        return None;
    }
    let b = kf * a;
    if !b.is_finite() {
        return None;
    }
    let c = b + 1.0;
    if !c.is_finite() {
        return None;
    }
    let num = 2.0 * c;
    let p = (k - 1) as f64;
    let q = (k - 2) as f64;
    if !p.is_finite() || !q.is_finite() {
        return None;
    }
    let den = p * q;
    if !den.is_finite() || den == 0.0 {
        return None;
    }
    Some(num / den)
}

/// num / den as a float. None if den is 0, or if num or den is above 2^53, where a float
/// can't hold every integer exactly.
fn ratio(num: u64, den: u64) -> Option<f64> {
    if den == 0 || num > 9007199254740992 || den > 9007199254740992 {
        return None;
    }
    let x = num as f64;
    let y = den as f64;
    if !x.is_finite() || !y.is_finite() || y == 0.0 {
        return None;
    }
    Some(x / y)
}

/// RRA = RA / D_k (Teklenburg et al. 1993, eq. 7). None where RA is not defined (k < 3).
///
/// Requires: as for `relative_asymmetry`.
fn real_relative_asymmetry(td: u64, k: u64) -> Option<f64> {
    let (num, den) = relative_asymmetry(td, k)?;
    let ra = ratio(num, den)?;
    let dk = diamond(k)?;
    if !ra.is_finite() || !dk.is_finite() || dk == 0.0 {
        return None;
    }
    Some(ra / dk)
}

/// Integration [HH] = 1 / RRA = D_k / RA, the convention of depthmapX (docs/SPEC.md, note 2).
/// None where RA is not defined or is 0.
///
/// Requires: as for `relative_asymmetry`.
fn integration_hh(td: u64, k: u64) -> Option<f64> {
    let (num, den) = relative_asymmetry(td, k)?;
    if num == 0 {
        return None;
    }
    let ra = ratio(num, den)?;
    let dk = diamond(k)?;
    if !ra.is_finite() || !dk.is_finite() || ra == 0.0 {
        return None;
    }
    Some(dk / ra)
}

/// Is each edge kept once at each end, with no edge from a vertex to itself? None if the arrays are
/// not in CSR form.
fn is_simple(offsets: &[usize], targets: &[u32]) -> Option<bool> {
    let n = offsets.len().checked_sub(1)?;
    // seen[w] is u + 1 for the last vertex u that has w as a neighbour, and 0 before the first.
    let mut seen: Vec<usize> = Vec::new();
    while seen.len() < n {
        seen.push(0);
    }
    let mut u = 0;
    while u < n {
        let lo = *offsets.get(u)?;
        let hi = *offsets.get(u + 1)?;
        for &w in targets.get(lo..hi)? {
            let last = seen.get_mut(w as usize)?;
            if w as usize == u || *last == u + 1 {
                return Some(false);
            }
            *last = u + 1;
        }
        u += 1;
    }
    Some(true)
}

/// The graph without repeated edges and without edges from a vertex to itself. The neighbours that
/// are left keep their order. None if the arrays are not in CSR form.
fn simplified(offsets: &[usize], targets: &[u32]) -> Option<(Vec<usize>, Vec<u32>)> {
    let n = offsets.len().checked_sub(1)?;
    let mut seen: Vec<usize> = Vec::new();
    while seen.len() < n {
        seen.push(0);
    }
    let mut new_offsets: Vec<usize> = Vec::new();
    let mut new_targets: Vec<u32> = Vec::new();
    new_offsets.push(0);
    let mut u = 0;
    while u < n {
        let lo = *offsets.get(u)?;
        let hi = *offsets.get(u + 1)?;
        for &w in targets.get(lo..hi)? {
            let last = seen.get_mut(w as usize)?;
            if w as usize != u && *last != u + 1 {
                *last = u + 1;
                new_targets.push(w);
            }
        }
        new_offsets.push(new_targets.len());
        u += 1;
    }
    Some((new_offsets, new_targets))
}

/// The number of lines of sight among the neighbours of v, counted as ordered pairs (j, k):
/// the dividend of the clustering coefficient of Turner et al. (2001), p. 110.
/// `mark` must hold n values that are all false; it is all false again on return.
///
/// Requires: the arrays are in CSR form with fewer than 2^32 targets, and v is a vertex.
fn cluster_links(offsets: &[usize], targets: &[u32], v: usize, mark: &mut Vec<bool>) -> u64 {
    debug_assert!(v + 1 < offsets.len() && mark.len() + 1 == offsets.len());
    let lo = offsets[v];
    let hi = offsets[v + 1];
    let mut e = lo;
    while e < hi {
        mark[targets[e] as usize] = true;
        e += 1;
    }
    let mut links: u64 = 0;
    let mut f = lo;
    while f < hi {
        let j = targets[f] as usize;
        let mut g = offsets[j];
        let end = offsets[j + 1];
        while g < end {
            if mark[targets[g] as usize] {
                links += 1;
            }
            g += 1;
        }
        f += 1;
    }
    let mut h = lo;
    while h < hi {
        mark[targets[h] as usize] = false;
        h += 1;
    }
    links
}

/// Returns the total depth and the node count of one row of depths, counting only the vertices
/// at depth r or less (radius-limited measures; Turner 2004, "radius"). With r = UNREACHED − 1
/// it is `totals`.
///
/// Requires: fewer than 2^32 depths.
fn totals_within(depth: &[u32], r: u32) -> (u64, u64) {
    debug_assert!((depth.len() as u64) < 1 << 32);
    let mut td: u64 = 0;
    let mut k: u64 = 0;
    for &d in depth {
        if d != UNREACHED && d <= r {
            td += d as u64;
            k += 1;
        }
    }
    (td, k)
}

/// Control (Hillier and Hanson 1984, as Turner 2004 describes it): the sum of 1 / k_u over the
/// neighbours u of v, where k_u is the neighbourhood size of u. It never gives a NaN.
///
/// Requires: the arrays are in CSR form, and v is a vertex.
fn control(offsets: &[usize], targets: &[u32], v: usize) -> Option<f64> {
    debug_assert!(v + 1 < offsets.len());
    let lo = offsets[v];
    let hi = offsets[v + 1];
    let mut sum: f64 = 0.0;
    let mut e = lo;
    while e < hi {
        let u = targets[e] as usize;
        let a = offsets[u];
        let b = offsets[u + 1];
        if b <= a {
            return None;
        }
        let term = ratio(1, (b - a) as u64)?;
        if !term.is_finite() || !sum.is_finite() {
            return None;
        }
        sum += term;
        e += 1;
    }
    if !sum.is_finite() {
        return None;
    }
    Some(sum)
}

/// A graph in compressed sparse row (CSR) form. The neighbours of u are targets[offsets[u] .. offsets[u + 1]].
/// Its shape is checked once, when it is made (contract C5): every method can rely on it.
pub struct Graph {
    offsets: Vec<usize>,
    targets: Vec<u32>,
}

impl Graph {
    /// Makes a graph from CSR arrays. None if they are not in CSR form, or if there are 2^32 or more
    /// offsets or targets. The arrays must not repeat an edge or join a vertex to itself: this is not
    /// checked, and it changes the local measures (`from_edges` takes such edges out).
    pub fn from_csr(offsets: Vec<usize>, targets: Vec<u32>) -> Option<Graph> {
        if offsets.len() as u64 >= 1 << 32 || targets.len() as u64 >= 1 << 32 {
            return None;
        }
        if !is_csr(&offsets, &targets) {
            return None;
        }
        Some(Graph { offsets, targets })
    }

    /// The number of vertices.
    pub fn vertex_count(&self) -> usize {
        self.offsets.len() - 1
    }

    /// The step depth of each vertex from `source` (contract C2). None if `source` is not a vertex.
    pub fn depths(&self, source: usize) -> Option<Vec<u32>> {
        if self.offsets.len() == 0 || source >= self.offsets.len() - 1 {
            return None;
        }
        Some(depths(&self.offsets, &self.targets, source))
    }
}

impl Graph {
    /// Makes a graph with n vertices from undirected edges: `edges` holds a b for each edge.
    /// Each undirected edge gives two directed edges, (a, b) and (b, a). The edges are a set, as in
    /// Turner et al. (2001): an edge that is given again, or that joins a vertex to itself, adds nothing.
    /// None if `edges` has an odd length, if an index is not below n, or if the graph is too large.
    pub fn from_edges(n: usize, edges: &[u32]) -> Option<Graph> {
        if n as u64 >= u32::MAX as u64 || edges.len() % 2 != 0 {
            return None;
        }
        let pairs = edges.len() / 2;
        // Count the neighbours of each vertex, at offsets[u + 1].
        let mut offsets: Vec<usize> = Vec::new();
        while offsets.len() < n + 1 {
            offsets.push(0);
        }
        let mut i = 0;
        while i < pairs {
            let a = edges[2 * i] as usize;
            let b = edges[2 * i + 1] as usize;
            if a >= n || b >= n {
                return None;
            }
            offsets[a + 1] = offsets[a + 1].checked_add(1)?;
            offsets[b + 1] = offsets[b + 1].checked_add(1)?;
            i += 1;
        }
        // Make the counts into offsets.
        let mut u = 1;
        while u < n + 1 {
            offsets[u] = offsets[u].checked_add(offsets[u - 1])?;
            u += 1;
        }
        // Put each neighbour at the next free slot of its vertex.
        let m = offsets[n];
        let mut targets: Vec<u32> = Vec::new();
        while targets.len() < m {
            targets.push(0);
        }
        let mut next: Vec<usize> = Vec::new();
        while next.len() < n {
            next.push(offsets[next.len()]);
        }
        let mut j = 0;
        while j < pairs {
            let a = edges[2 * j] as usize;
            let b = edges[2 * j + 1] as usize;
            if a >= n || b >= n {
                return None;
            }
            let p = next[a];
            if p >= targets.len() {
                return None;
            }
            targets[p] = b as u32;
            next[a] = p + 1;
            let q = next[b];
            if q >= targets.len() {
                return None;
            }
            targets[q] = a as u32;
            next[b] = q + 1;
            j += 1;
        }
        if is_simple(&offsets, &targets)? {
            Graph::from_csr(offsets, targets)
        } else {
            let (new_offsets, new_targets) = simplified(&offsets, &targets)?;
            Graph::from_csr(new_offsets, new_targets)
        }
    }
}

/// The measures of one vertex. A measure that is not defined is None (docs/SPEC.md, section 4).
#[derive(Clone, Copy)]
pub struct Measures {
    pub node_count: u64,
    pub total_depth: u64,
    pub mean_depth: Option<f64>,
    pub mean_shortest_path: Option<f64>,
    pub relative_asymmetry: Option<f64>,
    pub real_relative_asymmetry: Option<f64>,
    pub integration_hh: Option<f64>,
    pub connectivity: u64,
    pub clustering_coefficient: Option<f64>,
    pub control: Option<f64>,
    pub controllability: Option<f64>,
}

/// The radius-limited measures of one vertex (Turner 2004, p. 15): node count, total depth, mean depth,
/// RA, RRA and Integration [HH] over the vertices at depth r or less. A measure that is not defined is None.
#[derive(Clone, Copy)]
pub struct Within {
    pub node_count: u64,
    pub total_depth: u64,
    pub mean_depth: Option<f64>,
    pub relative_asymmetry: Option<f64>,
    pub real_relative_asymmetry: Option<f64>,
    pub integration_hh: Option<f64>,
}

impl Graph {
    /// The step depth of each vertex from the nearest of `sources` (F4). None if a source is not a vertex.
    pub fn depths_from(&self, sources: &[usize]) -> Option<Vec<u32>> {
        if self.offsets.len() == 0 {
            return None;
        }
        if !indices_below(sources, self.offsets.len() - 1) {
            return None;
        }
        Some(depths_from(&self.offsets, &self.targets, sources))
    }

    /// The neighbours of v, or None if v is not a vertex.
    pub fn neighbours(&self, v: usize) -> Option<&[u32]> {
        if self.offsets.len() == 0 || v >= self.offsets.len() - 1 {
            return None;
        }
        let lo = self.offsets[v];
        let hi = self.offsets[v + 1];
        if lo > hi || hi > self.targets.len() {
            return None;
        }
        Some(&self.targets[lo..hi])
    }

    /// The number of neighbours of v (Turner et al. 2001, p. 109). None if v is not a vertex.
    pub fn neighbourhood_size(&self, v: usize) -> Option<usize> {
        if self.offsets.len() == 0 || v >= self.offsets.len() - 1 {
            return None;
        }
        self.offsets[v + 1].checked_sub(self.offsets[v])
    }

    /// All the measures of vertex v. `mark` must hold one false value for each vertex; it is all
    /// false again on return. None if v is not a vertex or `mark` has the wrong length.
    pub fn measures(&self, v: usize, mark: &mut Vec<bool>) -> Option<Measures> {
        if self.offsets.len() == 0
            || v >= self.offsets.len() - 1
            || mark.len() + 1 != self.offsets.len()
        {
            return None;
        }
        let depth = depths(&self.offsets, &self.targets, v);
        let (td, k) = totals(&depth);
        let size = self.neighbourhood_size(v)? as u64;
        let links = cluster_links(&self.offsets, &self.targets, v, mark);
        let (_, within2) = totals_within(&depth, 2);
        let exact = td < 9223372036854775808 && k <= 4294967296;
        Some(Measures {
            node_count: k,
            total_depth: td,
            mean_depth: match mean_depth(td, k) {
                Some((a, b)) => ratio(a, b),
                None => None,
            },
            mean_shortest_path: match mean_shortest_path(td, k) {
                Some((a, b)) => ratio(a, b),
                None => None,
            },
            relative_asymmetry: if exact {
                match relative_asymmetry(td, k) {
                    Some((a, b)) => ratio(a, b),
                    None => None,
                }
            } else {
                None
            },
            real_relative_asymmetry: if exact {
                real_relative_asymmetry(td, k)
            } else {
                None
            },
            integration_hh: if exact { integration_hh(td, k) } else { None },
            connectivity: size,
            clustering_coefficient: if size >= 2 && size < 4294967296 {
                ratio(links, size * (size - 1))
            } else {
                None
            },
            control: control(&self.offsets, &self.targets, v),
            // Turner (2004), p. 16: the nodes up to radius 2, without v itself, over the connectivity.
            controllability: if size >= 1 && within2 >= 1 {
                ratio(within2 - 1, size)
            } else {
                None
            },
        })
    }

    /// The measures of vertex v within radius r (local integration, for example, is radius 3).
    /// None if v is not a vertex.
    pub fn measures_within(&self, v: usize, r: u32) -> Option<Within> {
        let depth = self.depths(v)?;
        if depth.len() as u64 >= 1 << 32 {
            return None;
        }
        let (td, k) = totals_within(&depth, r);
        let exact = td < 9223372036854775808 && k <= 4294967296;
        Some(Within {
            node_count: k,
            total_depth: td,
            mean_depth: match mean_depth(td, k) {
                Some((a, b)) => ratio(a, b),
                None => None,
            },
            relative_asymmetry: if exact {
                match relative_asymmetry(td, k) {
                    Some((a, b)) => ratio(a, b),
                    None => None,
                }
            } else {
                None
            },
            real_relative_asymmetry: if exact {
                real_relative_asymmetry(td, k)
            } else {
                None
            },
            integration_hh: if exact { integration_hh(td, k) } else { None },
        })
    }

    /// The measures of every vertex, in order.
    pub fn analyse(&self) -> Vec<Measures> {
        let n = self.vertex_count();
        let mut mark: Vec<bool> = Vec::new();
        while mark.len() < n {
            mark.push(false);
        }
        let mut rows: Vec<Measures> = Vec::new();
        let mut v = 0;
        while v < n {
            if let Some(row) = self.measures(v, &mut mark) {
                rows.push(row);
            }
            v += 1;
        }
        rows
    }
}
