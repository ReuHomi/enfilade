//! The table of results, as CSV and as GeoJSON.

use enfilade_plan::{Point, Point3, Segment, format_nano};
use std::fmt::Write;

/// Rows of cells. An empty cell means that the measure is not defined (docs/SPEC.md).
pub struct Table {
    columns: Vec<String>,
    rows: Vec<Vec<String>>,
}

/// The shape of a row on the plan.
pub enum Shape {
    /// The square around a centre, from half a side less to half a side more. None if a corner of it is
    /// not in range; the row is then not in the GeoJSON file.
    Square {
        centre: Point,
        half: i64,
    },
    Line(Segment),
    /// A point; the height is written in 3D only.
    Place {
        point: Point3,
        has_height: bool,
    },
}

/// Makes the cell of a value, or an empty one.
pub fn cell<T: ToString>(value: Option<T>) -> String {
    value.map_or_else(String::new, |v| v.to_string())
}

impl Table {
    pub fn new(row_count: usize) -> Table {
        Table { columns: Vec::new(), rows: vec![Vec::new(); row_count] }
    }

    /// Adds columns on the right; `cells(k)` gives their cells in row k.
    pub fn add<const N: usize>(&mut self, columns: [&str; N], mut cells: impl FnMut(usize) -> [String; N]) {
        self.columns.extend(columns.map(String::from));
        for (k, row) in self.rows.iter_mut().enumerate() {
            row.extend(cells(k));
        }
    }

    pub fn csv(&self) -> String {
        let mut out = self.columns.join(",") + "\n";
        for row in &self.rows {
            out += &row.join(",");
            out.push('\n');
        }
        out
    }

    /// One feature for each row: its shape, with the columns as properties (an empty cell is null).
    pub fn geojson(&self, shape: impl Fn(usize) -> Shape) -> String {
        let mut features = Vec::new();
        for (k, row) in self.rows.iter().enumerate() {
            let Some(geometry) = shape(k).geometry() else { continue };
            let mut properties = String::new();
            for (column, value) in self.columns.iter().zip(row) {
                let comma = if properties.is_empty() { "" } else { "," };
                let value = if value.is_empty() { "null" } else { value };
                write!(properties, "{comma}\"{column}\":{value}").expect("a String takes all text");
            }
            features.push(format!("{{\"type\":\"Feature\",\"geometry\":{geometry},\"properties\":{{{properties}}}}}"));
        }
        format!("{{\"type\":\"FeatureCollection\",\"features\":[\n{}\n]}}\n", features.join(",\n"))
    }
}

impl Shape {
    fn geometry(&self) -> Option<String> {
        let pair = |x: i64, y: i64| format!("[{},{}]", format_nano(x), format_nano(y));
        Some(match *self {
            Shape::Square { centre, half } => {
                let (x0, x1) = (centre.x().checked_sub(half)?, centre.x().checked_add(half)?);
                let (y0, y1) = (centre.y().checked_sub(half)?, centre.y().checked_add(half)?);
                let ring = [(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)].map(|(x, y)| pair(x, y)).join(",");
                format!("{{\"type\":\"Polygon\",\"coordinates\":[[{ring}]]}}")
            }
            Shape::Place { point, has_height } => {
                let height = if has_height { format!(",{}", format_nano(point.height())) } else { String::new() };
                format!("{{\"type\":\"Point\",\"coordinates\":[{},{}{height}]}}", format_nano(point.ground().x()), format_nano(point.ground().y()))
            }
            Shape::Line(Segment { a, b }) => {
                format!("{{\"type\":\"LineString\",\"coordinates\":[{},{}]}}", pair(a.x(), a.y()), pair(b.x(), b.y()))
            }
        })
    }
}
