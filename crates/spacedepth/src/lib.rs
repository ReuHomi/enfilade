//! Space syntax measures of a graph (docs/SPEC.md, section 4).
//!
//! This crate knows nothing about geometry or files. A vertex can be a grid cell, an axial line, a
//! room or a point in 3D: make a [`Graph`] from edges, or from a test that says which vertices are
//! linked ([`Graph::from_links`]), and every analysis here applies to it. The kinds of analysis:
//!
//! - [`Graph::analyse`] gives the depth measures (global, and within any radii) and the local measures;
//! - [`Graph::depths_from`] gives step depth from a set of vertices;
//! - [`choice`] gives betweenness;
//! - [`EdgeData`], [`shortest_lengths`] and [`least_turns`] give shortest paths where each edge has a length,
//!   or where each change of direction has a cost;
//! - [`merge`] joins vertices that count as one place.
//!
//! All results are the same for any number of threads.
//!
//! # A new kind of space
//!
//! Only the test for "u sees v" depends on the space. Here the vertices are points in 3D, and a slab at
//! height 1 with a hole in it is between two floors:
//!
//! ```
//! use spacedepth::Graph;
//!
//! let points = [[0.0, 0.0, 0.0], [5.0, 0.0, 0.0], [0.0, 0.0, 2.0], [5.0, 0.0, 2.0]];
//! let sees = |_: &mut (), u: usize, v: usize| {
//!     let (p, q): ([f64; 3], [f64; 3]) = (points[u], points[v]);
//!     let same_floor = p[2] == q[2];
//!     let middle = (p[0] + q[0]) / 2.0;
//!     same_floor || middle < 1.0 // the hole goes from x = 0 to x = 1
//! };
//! let graph = Graph::from_links(points.len(), || (), sees)?;
//! assert_eq!(graph.depths_from(&[1])?, [Some(1), Some(0), Some(2), Some(3)]);
//! assert_eq!(graph.analyse(&[])[0].global.mean_depth, Some(4.0 / 3.0));
//! # Ok::<(), spacedepth::GraphError>(())
//! ```

mod choice;
mod graph;
mod links;
mod measures;
mod parallel;
mod search;
mod weighted;

pub use choice::{choice, normalised_choice};
pub use graph::{Graph, GraphError};
pub use links::{Merged, merge};
pub use measures::{DepthMeasures, LocalMeasures, VertexMeasures};
pub use parallel::parallel_map;
pub use weighted::{EdgeData, TurnSearch, least_turns, shortest_lengths};
