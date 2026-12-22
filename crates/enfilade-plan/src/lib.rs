//! Space syntax of a plan: from walls to a graph, whose measures the crate `enfilade` gives.
//!
//! - [`read_dxf`] reads the walls of a DXF drawing;
//! - [`VisibilityMap`] is a grid of points that see each other (visibility graph analysis), with
//!   [`metric`] and [`angular`] analysis. A [`Barrier`] can block sight, movement, or both;
//! - [`AxialMap`] is a set of axial lines and the graph of those that meet; [`AllLines`] makes it from a plan.
//!
//! Coordinates are integers in nano-units (10^-9 of a drawing unit), so every geometric test is exact.
//!
//! To add a file format, make [`Segment`]s or [`Barrier`]s from it. To add a kind of map, make a `enfilade::Graph`
//! (see `Graph::from_links`).

pub mod angular;
mod axial;
mod barrier;
mod dxf;
mod exact;
mod geometry;
mod grid;
mod line_test;
pub mod metric;
mod number;
mod visibility;

pub use axial::{AllLines, AxialError, AxialMap};
pub use barrier::{Barrier, Blocks};
pub use dxf::{Drawing, DxfError, read_dxf};
pub use geometry::{LIMIT, Point, Point3, Segment, length, meets, orient, squared_length};
pub use grid::Grid;
pub use line_test::LineTest;
pub use number::{format_nano, format_scaled, parse_nano};
pub use visibility::{VisibilityError, VisibilityMap};
