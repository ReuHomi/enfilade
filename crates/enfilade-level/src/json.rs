//! The neutral format: from JSON to a level.

use crate::Level;
use crate::tiles::{Tiles, outlines};
use enfilade_plan::{Barrier, Blocks, Point, Segment, format_nano, parse_nano};
use serde::de::{Deserialize, DeserializeOwned, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::fmt;

/// What is wrong with a level file, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelError {
    /// For example `barriers[2].points[0]`; empty for the file as a whole.
    pub place: String,
    pub problem: String,
    /// What would be right, if the program can tell.
    pub help: Option<String>,
}

impl fmt::Display for LevelError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.place.is_empty() { f.write_str(&self.problem) } else { write!(f, "{}: {}", self.place, self.problem) }
    }
}

impl std::error::Error for LevelError {}

pub type Result<T> = std::result::Result<T, LevelError>;

pub fn error<T>(place: impl Into<String>, problem: impl Into<String>) -> Result<T> {
    Err(LevelError { place: place.into(), problem: problem.into(), help: None })
}

pub fn from_json<T: DeserializeOwned>(text: &[u8]) -> Result<T> {
    serde_json::from_slice(text)
        .or_else(|fault| error("", if fault.is_data() { fault.to_string() } else { format!("the file is not JSON: {fault}") }))
}

/// Checks that no key is there twice, then the format and the version, before anything that depends on them.
/// Returns the format.
pub fn check_head(text: &[u8], formats: &[&str]) -> Result<String> {
    #[derive(serde::Deserialize)]
    struct Head {
        format: Option<Value>,
        version: Option<Value>,
    }
    from_json::<NoKeyTwice>(text)?;
    let head: Head = from_json(text)?;
    let Some(format) = head.format.as_ref().and_then(Value::as_str).filter(|format| formats.contains(format)) else {
        return error("format", format!("must be {}", formats.iter().map(|format| format!("\"{format}\"")).collect::<Vec<_>>().join(" or ")));
    };
    match head.version.map(|version| version.as_u64()) {
        Some(Some(1)) => Ok(format.to_string()),
        Some(_) => error("version", "must be 1"),
        None => error("version", "is missing"),
    }
}

/// Reads any JSON value and keeps nothing: it fails if an object has a key twice. `Value` would keep the last one.
struct NoKeyTwice;

impl<'de> Deserialize<'de> for NoKeyTwice {
    fn deserialize<D: Deserializer<'de>>(from: D) -> std::result::Result<NoKeyTwice, D::Error> {
        from.deserialize_any(NoKeyTwice)
    }
}

impl<'de> Visitor<'de> for NoKeyTwice {
    type Value = NoKeyTwice;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> std::result::Result<NoKeyTwice, A::Error> {
        let mut keys = HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if keys.contains(&key) {
                return Err(A::Error::custom(format!("the key \"{key}\" is there twice")));
            }
            keys.insert(key);
            map.next_value::<NoKeyTwice>()?;
        }
        Ok(NoKeyTwice)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> std::result::Result<NoKeyTwice, A::Error> {
        while list.next_element::<NoKeyTwice>()?.is_some() {}
        Ok(NoKeyTwice)
    }

    fn visit_unit<E>(self) -> std::result::Result<NoKeyTwice, E> {
        Ok(NoKeyTwice)
    }

    fn visit_bool<E>(self, _: bool) -> std::result::Result<NoKeyTwice, E> {
        Ok(NoKeyTwice)
    }

    fn visit_i64<E>(self, _: i64) -> std::result::Result<NoKeyTwice, E> {
        Ok(NoKeyTwice)
    }

    fn visit_u64<E>(self, _: u64) -> std::result::Result<NoKeyTwice, E> {
        Ok(NoKeyTwice)
    }

    fn visit_f64<E>(self, _: f64) -> std::result::Result<NoKeyTwice, E> {
        Ok(NoKeyTwice)
    }

    fn visit_str<E>(self, _: &str) -> std::result::Result<NoKeyTwice, E> {
        Ok(NoKeyTwice)
    }
}

/// The kind that every level has: it blocks nothing.
const OPEN: &str = ".";

pub fn read(text: &[u8]) -> Result<Level> {
    check_head(text, &["enfilade-level"])?;
    let value: Value = from_json(text)?;
    let known = ["format", "version", "cell_size", "subdivide", "origin", "kinds", "rows", "barriers", "seed"];
    let file = object(&value, "", &known)?;

    let cell_size = number(required(file, "", "cell_size")?, "cell_size")?;
    let subdivide = match file.get("subdivide") {
        None => 1,
        Some(n) => n.as_i64().filter(|n| (1..=1000).contains(n)).map_or_else(|| error("subdivide", "must be a whole number from 1 to 1000"), Ok)?,
    };
    if cell_size <= 0 {
        return error("cell_size", "must be above 0");
    }
    // The points are half a spacing from the sides of a tile, and that must be a whole number.
    let step = 2 * subdivide;
    if cell_size % step != 0 {
        let nearest = ((cell_size + (step - 1) / 2) / step * step).max(step);
        let points = if subdivide == 1 { String::new() } else { format!(" with subdivide {subdivide}") };
        let mut fault = LevelError {
            place: "cell_size".to_string(),
            problem: "half the distance of two points must have at most 9 decimal places".to_string(),
            help: Some(format!("{} can be used{points}", format_nano(nearest))),
        };
        if subdivide != 1 {
            fault.place += " / subdivide";
        }
        return Err(fault);
    }
    let spacing = cell_size / subdivide;
    let origin = file.get("origin").map_or(Ok(Point::ORIGIN), |v| point(v, "origin"))?;
    let kinds = file.get("kinds").map_or(Ok(HashMap::new()), read_kinds)?;

    let (tiles, mut barriers) = match file.get("rows") {
        None => (None, Vec::new()),
        Some(rows) => {
            let (tiles, barriers) = read_rows(rows, &kinds, origin, cell_size)?;
            (Some(tiles), barriers)
        }
    };
    if let Some(lines) = file.get("barriers") {
        for (k, line) in array(lines, "barriers")?.iter().enumerate() {
            read_barrier(line, &format!("barriers[{k}]"), &kinds, &mut barriers)?;
        }
    }
    if barriers.is_empty() {
        return error("", "there is no barrier, and no tile that differs from the outside");
    }
    Ok(Level {
        barriers,
        spacing,
        grid_origin: moved(origin, spacing / 2, spacing / 2, "origin")?,
        seed: file.get("seed").map(|v| point(v, "seed")).transpose()?,
        tiles,
    })
}

fn read_kinds(value: &Value) -> Result<HashMap<String, Blocks>> {
    let Value::Object(entries) = value else {
        return error("kinds", "must be an object");
    };
    let mut kinds = HashMap::new();
    for (name, entry) in entries {
        let place = format!("kinds.{name}");
        let entry = object(entry, &place, &["sight", "movement"])?;
        let blocks = |what: &str| match required(entry, &place, what)?.as_str() {
            Some("block") => Ok(true),
            Some("open") => Ok(false),
            _ => error(format!("{place}.{what}"), "must be \"block\" or \"open\""),
        };
        let blocks = Blocks { sight: blocks("sight")?, movement: blocks("movement")? };
        if name == OPEN && blocks != Blocks::NOTHING {
            return error(place, "must be open for sight and movement");
        }
        kinds.insert(name.clone(), blocks);
    }
    Ok(kinds)
}

fn kind(kinds: &HashMap<String, Blocks>, name: &str, place: &str) -> Result<Blocks> {
    match kinds.get(name) {
        Some(&blocks) => Ok(blocks),
        None if name == OPEN => Ok(Blocks::NOTHING),
        None => error(place, format!("the kind \"{name}\" is not in kinds")),
    }
}

fn read_rows(value: &Value, kinds: &HashMap<String, Blocks>, origin: Point, cell_size: i64) -> Result<(Tiles, Vec<Barrier>)> {
    let mut rows: Vec<Vec<Blocks>> = Vec::new();
    for (r, row) in array(value, "rows")?.iter().enumerate() {
        let place = format!("rows[{r}]");
        let Some(text) = row.as_str() else {
            return error(place, "must be a string");
        };
        let tiles: Result<Vec<Blocks>> =
            text.chars().enumerate().map(|(c, name)| kind(kinds, name.encode_utf8(&mut [0; 4]), &format!("{place}, tile {c}"))).collect();
        let tiles = tiles?;
        let width = rows.first().map_or(tiles.len(), Vec::len);
        if tiles.is_empty() || tiles.len() != width {
            return error(place, format!("must have {} tiles, as the first row, but has {}", width.max(1), tiles.len()));
        }
        rows.push(tiles);
    }
    let Some(width) = rows.first().map(Vec::len) else {
        return error("rows", "must have 1 row or more");
    };
    let corner = |c: usize, r: usize| {
        let along = |count: usize| i64::try_from(count).ok()?.checked_mul(cell_size);
        Point::new(origin.x().checked_add(along(c)?)?, origin.y().checked_add(along(r)?)?)
    };
    // The coordinates go up with c and r, so the last corner tells for all.
    if corner(width, rows.len()).is_none() {
        return error("rows", "is out of range");
    }
    let barriers = outlines(&rows, |c, r| corner(c, r).expect("it is between the origin and the last corner"));
    Ok((Tiles { origin, size: cell_size, rows }, barriers))
}

fn read_barrier(value: &Value, place: &str, kinds: &HashMap<String, Blocks>, barriers: &mut Vec<Barrier>) -> Result<()> {
    let line = object(value, place, &["kind", "points", "closed"])?;
    let kind_place = format!("{place}.kind");
    let Some(name) = required(line, place, "kind")?.as_str() else {
        return error(kind_place, "must be a string");
    };
    let blocks = kind(kinds, name, &kind_place)?;
    let points_place = format!("{place}.points");
    let list = array(required(line, place, "points")?, &points_place)?;
    let mut points: Vec<Point> = list.iter().enumerate().map(|(k, p)| point(p, &format!("{points_place}[{k}]"))).collect::<Result<_>>()?;
    if points.len() < 2 {
        return error(points_place, "must have 2 points or more");
    }
    let closed = match line.get("closed") {
        None => false,
        Some(Value::Bool(closed)) => *closed,
        Some(_) => return error(format!("{place}.closed"), "must be true or false"),
    };
    if closed {
        points.push(points[0]);
    }
    barriers.extend(points.windows(2).map(|ends| Barrier { segment: Segment { a: ends[0], b: ends[1] }, blocks }));
    Ok(())
}

fn object<'a>(value: &'a Value, place: &str, known: &[&str]) -> Result<&'a Map<String, Value>> {
    let Value::Object(entries) = value else {
        return error(place, "must be an object");
    };
    match entries.keys().find(|key| !known.contains(&key.as_str())) {
        Some(key) => error(joined(place, key), "is not in the format"),
        None => Ok(entries),
    }
}

/// The place of a key in the object at `place`.
fn joined(place: &str, key: &str) -> String {
    if place.is_empty() { key.to_string() } else { format!("{place}.{key}") }
}

fn required<'a>(entries: &'a Map<String, Value>, place: &str, key: &str) -> Result<&'a Value> {
    entries.get(key).map_or_else(|| error(joined(place, key), "is missing"), Ok)
}

fn array<'a>(value: &'a Value, place: &str) -> Result<&'a Vec<Value>> {
    value.as_array().map_or_else(|| error(place, "must be a list"), Ok)
}

/// A number in nano-units, from its decimal text: no float is between.
fn number(value: &Value, place: &str) -> Result<i64> {
    let text = match value {
        Value::Number(number) => number.to_string(),
        _ => return error(place, "must be a number"),
    };
    in_range(parse_nano(text.as_bytes()), place)
}

pub fn in_range<T>(value: Option<T>, place: &str) -> Result<T> {
    value.map_or_else(|| error(place, "is out of range"), Ok)
}

fn point(value: &Value, place: &str) -> Result<Point> {
    match value.as_array().map(Vec::as_slice) {
        Some([x, y]) => in_range(Point::new(number(x, place)?, number(y, place)?), place),
        _ => error(place, "must be [x, y]"),
    }
}

fn moved(p: Point, dx: i64, dy: i64, place: &str) -> Result<Point> {
    in_range(Point::new(p.x() + dx, p.y() + dy), place)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(rest: &str) -> Result<Level> {
        read(format!("{{\"format\":\"enfilade-level\",\"version\":1,\"cell_size\":1,\"kinds\":{{\"#\":{{\"sight\":\"block\",\"movement\":\"block\"}}}},{rest}}}").as_bytes())
    }

    fn fault(rest: &str) -> String {
        level(rest).err().map_or("no error".to_string(), |e| e.to_string())
    }

    #[test]
    fn numbers_are_exact() {
        let found = level(r##""origin":[0.1,-0.3],"subdivide":4,"seed":[1e-9,12345678.123456789],"barriers":[{"kind":"#","points":[[0,0],[1,0],[1,1]],"closed":true}]"##).unwrap();
        assert_eq!((found.spacing, found.grid_origin), (250_000_000, Point::new(225_000_000, -175_000_000).unwrap()));
        assert_eq!((found.seed, found.barriers.len()), (Point::new(1, 12_345_678_123_456_789), 3));
    }

    #[test]
    fn faults_have_a_place() {
        assert_eq!(fault(r##""rows":["#.","#x"]"##), "rows[1], tile 1: the kind \"x\" is not in kinds");
        assert_eq!(fault(r##""rows":["#.","#"]"##), "rows[1]: must have 2 tiles, as the first row, but has 1");
        assert_eq!(fault(r##""barriers":[{"kind":"#","points":[[0,0],[1]]}]"##), "barriers[0].points[1]: must be [x, y]");
        assert_eq!(
            fault(r##""rows":["."],"subdivide":3"##),
            "cell_size / subdivide: half the distance of two points must have at most 9 decimal places"
        );
        assert_eq!(fault(r##""row":["."]"##), "row: is not in the format");
        assert_eq!(fault(r##""rows":[]"##), "rows: must have 1 row or more");
        assert_eq!(fault(r##""seed":[0,0]"##), "there is no barrier, and no tile that differs from the outside");
        assert!(read(b"{").err().unwrap().to_string().starts_with("the file is not JSON"));
        assert_eq!(read(b"{\"format\":\"enfilade-level\",\"version\":2,\"layers\":[]}").err().unwrap().place, "version");
        assert_eq!(read(b"{\"format\":\"enfilade-links\",\"version\":1}").err().unwrap().place, "format");
        assert!(read(b"[]").is_err());
    }

    #[test]
    fn no_key_is_there_twice() {
        for (rest, key) in [
            (r##""rows":[".."],"rows":["."]"##, "rows"),
            (r##""rows":[".."],"cell_size":2"##, "cell_size"),
            (r##""barriers":[{"kind":"#","kind":"#","points":[[0,0],[1,0]]}]"##, "kind"),
        ] {
            assert!(fault(rest).starts_with(&format!("the key \"{key}\" is there twice at line 1")), "{}", fault(rest));
        }
    }

    #[test]
    fn a_size_that_cannot_be_used_comes_with_one_that_can() {
        let size = |size: &str| {
            read(format!("{{\"format\":\"enfilade-level\",\"version\":1,\"cell_size\":{size},\"rows\":[\".\"]}}").as_bytes())
                .err()
                .map(|e| e.help.unwrap())
        };
        assert_eq!(size("0.10000000149011612").unwrap(), "0.1 can be used");
        assert_eq!(size("0.000000001").unwrap(), "0.000000002 can be used");
        assert_eq!([size("0.1"), size("0.30000001192092896")], [None, None]);
    }
}
