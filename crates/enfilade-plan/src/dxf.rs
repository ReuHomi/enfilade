//! The walls of an ASCII DXF drawing.

use crate::geometry::{Point, Segment};
use crate::number::parse_nano;
use std::fmt;

/// The walls of a drawing, and what was not read as it is drawn.
#[derive(Debug, Default)]
pub struct Drawing {
    pub walls: Vec<Segment>,
    /// The entities that are not lines or polylines in the plane of the plan.
    pub other_entity_count: usize,
    /// The lines and polylines on a layout sheet (paper space), which are not part of the plan.
    pub sheet_entity_count: usize,
    /// The arcs in polylines (bulges), each read as the straight line between its ends.
    pub arc_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DxfError {
    /// The ENTITIES section has no end: the file is cut off.
    CutOff,
    /// A coordinate is missing, is not a number, or is out of range.
    BadCoordinate,
}

impl fmt::Display for DxfError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            DxfError::CutOff => "the ENTITIES section has no end",
            DxfError::BadCoordinate => "a coordinate is missing, or is not a number in range",
        })
    }
}

impl std::error::Error for DxfError {}

/// A group: a code and its value, on two lines of the file.
type Group<'a> = (&'a [u8], &'a [u8]);

/// Reads LINE, LWPOLYLINE, and POLYLINE with its VERTEX entities, in the ENTITIES section. Other
/// entities are counted, not read (see [`Drawing`]).
pub fn read_dxf(text: &[u8]) -> Result<Drawing, DxfError> {
    let text = text.strip_suffix(b"\n").unwrap_or(text);
    let lines: Vec<&[u8]> = text.split(|&b| b == b'\n').map(trim).collect();
    let groups: Vec<Group> = lines.as_chunks::<2>().0.iter().map(|&[code, value]| (code, value)).collect();

    let mut reader = Reader::default();
    let mut in_entities = false;
    let mut rest = &groups[..];
    while let [(code, value), after @ ..] = rest {
        rest = after;
        match (*code, *value, after) {
            (b"0", b"SECTION", [(b"2", name), after @ ..]) => {
                in_entities = *name == b"ENTITIES";
                rest = after;
            }
            (b"0", b"ENDSEC", _) => {
                reader.end_polyline();
                in_entities = false;
            }
            (b"0", kind, _) if in_entities => {
                // The groups of an entity run to the next group with code 0.
                let end = after.iter().position(|(code, _)| *code == b"0").unwrap_or(after.len());
                let (body, after) = after.split_at(end);
                reader.entity(kind, Entity(body)).ok_or(DxfError::BadCoordinate)?;
                rest = after;
            }
            _ => {}
        }
    }
    if in_entities { Err(DxfError::CutOff) } else { Ok(reader.drawing) }
}

fn trim(line: &[u8]) -> &[u8] {
    let blank = |b: &u8| matches!(b, b' ' | b'\t' | b'\r');
    let start = line.iter().position(|b| !blank(b)).unwrap_or(line.len());
    let end = line.iter().rposition(|b| !blank(b)).map_or(start, |k| k + 1);
    &line[start..end]
}

#[derive(Default)]
struct Reader {
    drawing: Drawing,
    /// The POLYLINE whose VERTEX entities are being read.
    polyline: Option<Path>,
    /// The VERTEX entities belong to a polyline that is counted and not read.
    skip_vertices: bool,
}

struct Path {
    points: Vec<Point>,
    closed: bool,
    facing: Facing,
}

impl Reader {
    /// None if a coordinate cannot be read.
    fn entity(&mut self, kind: &[u8], entity: Entity) -> Option<()> {
        if kind != b"VERTEX" {
            // A polyline ends at its SEQEND, or at the next entity if it has none.
            self.end_polyline();
        }
        match kind {
            b"VERTEX" if self.skip_vertices => {}
            b"SEQEND" => self.skip_vertices = false,
            b"LINE" | b"LWPOLYLINE" | b"POLYLINE" if entity.is_on_sheet() => {
                self.drawing.sheet_entity_count += 1;
                self.skip_vertices = kind == b"POLYLINE";
            }
            b"LINE" => self.drawing.walls.push(Segment { a: entity.point(b"10", b"20")?, b: entity.point(b"11", b"21")? }),
            b"LWPOLYLINE" => match entity.facing()? {
                Facing::Tilted => self.drawing.other_entity_count += 1,
                facing => {
                    let path = self.light_polyline(entity, facing)?;
                    self.add_walls(path);
                }
            },
            b"POLYLINE" => {
                let facing = entity.facing()?;
                // Bits 16 and 64: a mesh, whose vertices are not the points of a path.
                self.skip_vertices = facing == Facing::Tilted || entity.has_flag(16) || entity.has_flag(64);
                if self.skip_vertices {
                    self.drawing.other_entity_count += 1;
                } else {
                    self.polyline = Some(Path { points: Vec::new(), closed: entity.has_flag(1), facing });
                }
            }
            b"VERTEX" if self.polyline.is_some() => self.vertex(entity)?,
            _ => self.drawing.other_entity_count += 1,
        }
        Some(())
    }

    fn light_polyline(&mut self, entity: Entity, facing: Facing) -> Option<Path> {
        let mut points = Vec::new();
        let mut x = None;
        for &(code, value) in entity.0 {
            match code {
                b"10" => x = Some(parse_nano(value)?),
                b"20" => points.push(facing.place(Point::new(x.take()?, parse_nano(value)?)?)?),
                b"42" if is_arc(value) => self.drawing.arc_count += 1,
                _ => {}
            }
        }
        Some(Path { points, closed: entity.has_flag(1), facing })
    }

    fn vertex(&mut self, entity: Entity) -> Option<()> {
        // Bit 16: a control point of a spline, which the path does not go through.
        if entity.has_flag(16) {
            return Some(());
        }
        let path = self.polyline.as_mut()?;
        path.points.push(path.facing.place(entity.point(b"10", b"20")?)?);
        if entity.get(b"42").is_some_and(is_arc) {
            self.drawing.arc_count += 1;
        }
        Some(())
    }

    fn end_polyline(&mut self) {
        if let Some(path) = self.polyline.take() {
            self.add_walls(path);
        }
    }

    /// Walls between the points that follow each other, and from the last to the first of a closed path.
    fn add_walls(&mut self, path: Path) {
        let points = &path.points;
        self.drawing.walls.extend(points.windows(2).map(|pair| Segment { a: pair[0], b: pair[1] }));
        if path.closed && points.len() > 2 {
            self.drawing.walls.push(Segment { a: points[points.len() - 1], b: points[0] });
        }
    }
}

#[derive(Clone, Copy)]
struct Entity<'a>(&'a [Group<'a>]);

impl<'a> Entity<'a> {
    /// The value of the first group with this code.
    fn get(self, code: &[u8]) -> Option<&'a [u8]> {
        self.0.iter().find(|group| group.0 == code).map(|group| group.1)
    }

    fn point(self, x: &[u8], y: &[u8]) -> Option<Point> {
        Point::new(parse_nano(self.get(x)?)?, parse_nano(self.get(y)?)?)
    }

    /// Is this bit (1, 2, 4, ...) set in the flags (group 70)?
    fn has_flag(self, bit: i64) -> bool {
        let flags = self.get(b"70").and_then(parse_nano).map_or(0, |flags| flags / 1_000_000_000);
        flags >= 0 && flags & bit != 0
    }

    /// Is it on a layout sheet (group 67 is 1), not in the drawing itself?
    fn is_on_sheet(self) -> bool {
        self.get(b"67").and_then(parse_nano).is_some_and(|space| space != 0)
    }

    /// From the extrusion direction (groups 210, 220 and 230; the DXF default is 0, 0, 1).
    fn facing(self) -> Option<Facing> {
        let part = |code: &[u8], default: i64| self.get(code).map_or(Some(default), parse_nano);
        let (x, y, z) = (part(b"210", 0)?, part(b"220", 0)?, part(b"230", 1)?);
        Some(match (x, y, z) {
            (0, 0, 1..) => Facing::Up,
            (0, 0, ..=-1) => Facing::Down,
            _ => Facing::Tilted,
        })
    }
}

/// How a polyline lies in the plan.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Facing {
    Up,
    /// By the arbitrary axis algorithm of the DXF reference, the x of the entity runs against the x of
    /// the drawing, and the y of both is the same.
    Down,
    /// It is not in the plane of the plan.
    Tilted,
}

impl Facing {
    /// A point of the polyline in the coordinates of the drawing.
    fn place(self, p: Point) -> Option<Point> {
        if self == Facing::Down { Point::new(-p.x(), p.y()) } else { Some(p) }
    }
}

fn is_arc(bulge: &[u8]) -> bool {
    parse_nano(bulge).is_some_and(|b| b != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(entities: &str) -> Result<Drawing, DxfError> {
        read_dxf(format!("0 SECTION 2 ENTITIES {entities}").split_whitespace().collect::<Vec<_>>().join("\r\n").as_bytes())
    }

    #[test]
    fn a_closed_polyline_has_a_wall_back() {
        let drawing = read("0 LWPOLYLINE 70 1 10 0 20 0 10 4 20 0 42 0.5 10 4 20 3 0 CIRCLE 10 1 0 ENDSEC 0 EOF").unwrap();
        assert_eq!((drawing.walls.len(), drawing.arc_count, drawing.other_entity_count), (3, 1, 1));
        assert_eq!(drawing.walls[2].b, drawing.walls[0].a);
    }

    #[test]
    fn vertices_of_a_skipped_polyline_are_skipped() {
        let drawing = read("0 POLYLINE 67 1 0 VERTEX 10 0 20 0 0 VERTEX 10 1 20 0 0 SEQEND 0 LINE 10 0 20 0 11 1 21 1 0 ENDSEC").unwrap();
        assert_eq!((drawing.walls.len(), drawing.sheet_entity_count, drawing.other_entity_count), (1, 1, 0));
    }

    #[test]
    fn faults_are_told_apart() {
        assert_eq!(read("0 LINE 10 0 20 0 11 1 21 1").err(), Some(DxfError::CutOff));
        assert_eq!(read("0 LINE 10 0 20 0 11 1 0 ENDSEC").err(), Some(DxfError::BadCoordinate));
        assert_eq!(read_dxf(b"").unwrap().walls, []);
    }
}
