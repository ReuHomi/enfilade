//! The links format: points and the links between them, worked out elsewhere (docs/SPEC.md, section 4.7).

use crate::json::{LevelError, Result, check_head, error, from_json};
use enfilade::Graph;
use enfilade_plan::{Point, Point3, parse_nano};
use serde::Deserialize;
use serde_json::Number;

/// Points in 2D or 3D with a visibility graph and a permeability graph. What made them (a game engine, a script) does
/// not matter here.
pub struct LinkedPoints {
    /// Vertex v of the graphs is `points[v]`. In 2D the height is 0.
    pub points: Vec<Point3>,
    pub has_height: bool,
    pub sight: Graph,
    pub movement: Graph,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(rename = "format")]
    _format: String,
    #[serde(rename = "version")]
    _version: u64,
    points: Vec<Vec<Number>>,
    sight: Vec<[u32; 2]>,
    movement: Vec<[u32; 2]>,
}

pub fn read(text: &[u8]) -> Result<LinkedPoints> {
    check_head(text, &["enfilade-links"])?;
    let file: File = from_json(text)?;
    let Some(dimensions) = file.points.first().map(Vec::len) else {
        return error("points", "must have a point");
    };
    let points = file.points.iter().enumerate().map(|(k, p)| point(p, dimensions, &format!("points[{k}]"))).collect::<Result<Vec<_>>>()?;
    let mut order: Vec<usize> = (0..points.len()).collect();
    order.sort_by_key(|&k| (points[k], k));
    if let Some(same) = order.windows(2).find(|pair| points[pair[0]] == points[pair[1]]) {
        return error(format!("points[{}]", same[1]), format!("is at the same place as points[{}]", same[0]));
    }
    let sight = graph(points.len(), file.sight, "sight")?;
    let movement = graph(points.len(), file.movement, "movement")?;
    Ok(LinkedPoints { points, has_height: dimensions == 3, sight, movement })
}

fn point(numbers: &[Number], dimensions: usize, place: &str) -> Result<Point3> {
    if !(2..=3).contains(&numbers.len()) || numbers.len() != dimensions {
        return error(place, "must be [x, y] or [x, y, z], and the same for all points");
    }
    let mut nano = [0; 3];
    for (to, number) in nano.iter_mut().zip(numbers) {
        *to = parse_nano(number.to_string().as_bytes()).map_or_else(|| error(place, "is out of range"), Ok)?;
    }
    let [x, y, z] = nano;
    Ok(Point3::new(Point::new(x, y).expect("each number is in range"), z).expect("each number is in range"))
}

fn graph(n: usize, mut links: Vec<[u32; 2]>, place: &str) -> Result<Graph> {
    if let Some(k) = links.iter().position(|link| link.iter().any(|&v| v as usize >= n)) {
        return error(format!("{place}[{k}]"), format!("names a point that is not there: the {n} points have the numbers from 0"));
    }
    // The order of the neighbours has an effect on the last bits of some sums, so the order in the file must have none.
    for link in &mut links {
        link.sort_unstable();
    }
    links.sort_unstable();
    Graph::from_edges(n, links.as_flattened()).map_err(|fault| LevelError { place: place.to_string(), problem: fault.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(rest: &str) -> Result<LinkedPoints> {
        read(format!("{{\"format\":\"enfilade-links\",\"version\":1,{rest}}}").as_bytes())
    }

    #[test]
    fn the_order_of_the_links_has_no_effect() {
        let a = file(r#""points":[[0,0,0.1],[1,0,0],[2,0,0]],"sight":[[0,1],[1,2]],"movement":[]"#).unwrap();
        let b = file(r#""points":[[0,0,0.1],[1,0,0],[2,0,0]],"sight":[[2,1],[1,0],[0,1],[1,1]],"movement":[]"#).unwrap();
        assert_eq!((&a.sight, a.has_height, a.points[0].height()), (&b.sight, true, 100_000_000));
        assert_eq!(a.movement.directed_edge_count(), 0);
    }

    #[test]
    fn faults_have_a_place() {
        let place = |rest: &str| file(rest).err().map(|e| e.place);
        assert_eq!(place(r#""points":[[0,0],[1,0]],"sight":[[0,1],[0,2]],"movement":[]"#), Some("sight[1]".to_string()));
        assert_eq!(place(r#""points":[[0,0],[1,0,0]],"sight":[],"movement":[]"#), Some("points[1]".to_string()));
        assert_eq!(place(r#""points":[[0,0],[1,0],[0.0,0]],"sight":[],"movement":[]"#), Some("points[2]".to_string()));
        assert_eq!(place(r#""points":[],"sight":[],"movement":[]"#), Some("points".to_string()));
        let missing = file(r#""points":[[0,0]],"sight":[]"#).err().unwrap().to_string();
        assert!(missing.contains("movement"), "{missing}");
        assert_eq!(read(b"{\"format\":\"enfilade-links\",\"version\":2,\"layers\":[]}").err().unwrap().place, "version");
        assert!(file(r#""points":[[0,0]],"sight":[],"sight":[],"movement":[]"#).err().unwrap().to_string().contains("duplicate field `sight`"));
    }
}
