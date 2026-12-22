//! Space syntax measures from a list of edges, a floor plan or an axial map. `args::USAGE` and the README
//! give the commands; docs/SPEC.md defines the measures.
//!
//! Exit status (requirement N5): 0 for success, 2 for bad input, 1 for other errors.
//! A failed run writes no output file and leaves an old one as it was (requirement N4): the output
//! goes to a temporary file first, which is renamed only when it is complete.

mod args;
mod table;

use args::{AxialArgs, Command, LevelArgs, MapArgs, PlanArgs};
use enfilade::{Graph, VertexMeasures, choice, merge, normalised_choice};
use enfilade_level::{Level, LevelFile, LinkedPoints};
use enfilade_plan::{
    AllLines, AxialMap, Drawing, Point, VgaError, VisibilityMap, angular, format_nano, format_scaled, metric, parse_nano, read_dxf, squared_length,
};
use std::fs;
use std::process::ExitCode;
use table::{Shape, Table, cell};

/// Why the program stops, with a message for the user.
enum Failure {
    /// Exit status 2.
    BadInput(String),
    /// Exit status 1.
    Other(String),
}

fn bad_input(message: impl ToString) -> Failure {
    Failure::BadInput(message.to_string())
}

fn main() -> ExitCode {
    let (message, status) = match run() {
        Ok(()) => return ExitCode::SUCCESS,
        Err(Failure::BadInput(message)) => (message, 2),
        Err(Failure::Other(message)) => (message, 1),
    };
    eprintln!("enfilade: {message}");
    ExitCode::from(status)
}

fn run() -> Result<(), Failure> {
    match args::parse(std::env::args().skip(1)).map_err(Failure::BadInput)? {
        Command::Edges { input, output, sources } => run_edges(&input, &output, sources),
        Command::Plan(plan) => run_plan(&plan),
        Command::Level(level) => run_level(&level),
        Command::Axial(axial) => run_axial(axial),
    }
}

fn note(message: &str) {
    eprintln!("enfilade: note: {message}");
}

/// The measures of a graph that is given as text: the vertex count n, then a pair a, b of vertices below n
/// for each undirected edge.
fn run_edges(input: &str, output: &str, sources: Option<Vec<usize>>) -> Result<(), Failure> {
    let bytes = read(input, "cannot read the edge file")?;
    let numbers = args::whole_numbers(&bytes).ok_or_else(|| bad_input("the edge file may hold only decimal numbers below 4294967295 and spaces"))?;
    let (n, edges) = match numbers.split_first() {
        Some((&n, edges)) if edges.len() % 2 == 0 => (n as usize, edges),
        _ => return Err(bad_input("the edge file must hold n, then two numbers for each edge")),
    };
    if n == 0 {
        return Err(bad_input("the graph has no vertex"));
    }
    let graph = Graph::from_edges(n, edges).map_err(|_| bad_input("an edge names a vertex that is not below n, or the graph is too large"))?;
    let depths = sources.map(|s| graph.depths_from(&s)).transpose().map_err(|_| bad_input("a source is not a vertex"))?;
    let mut table = Table::new(n);
    table.add(["index"], |v| [v.to_string()]);
    add_measures(&mut table, "", &graph.analyse(&[]));
    add_step_depth(&mut table, "", depths);
    write(output, &table.csv())
}

/// Visibility graph analysis of a plan.
fn run_plan(args: &PlanArgs) -> Result<(), Failure> {
    let drawing = read_drawing(&args.input)?;
    let map = VisibilityMap::of_walls(&drawing.walls, args.spacing, args.seed).map_err(bad_input)?;
    measure_map(&map, &args.map, false)
}

/// Visibility and permeability graph analysis of a game level.
fn run_level(args: &LevelArgs) -> Result<(), Failure> {
    match LevelFile::from_json(&read(&args.input, "cannot read the level file")?).map_err(bad_input)? {
        LevelFile::Level(level) => run_tiles_and_lines(&level, args),
        LevelFile::Links(links) => run_links(&links, args),
    }
}

/// A level whose graphs were worked out elsewhere.
fn run_links(level: &LinkedPoints, args: &LevelArgs) -> Result<(), Failure> {
    if args.seed.is_some() || !args.map.merge.is_empty() {
        return Err(bad_input("--seed and --merge are not for a file of points and links: it holds the points and all their links"));
    }
    if level.has_height && args.map.angular.is_some() {
        return Err(bad_input("--angular is for points in 2D only: the sources do not define a turn in 3D"));
    }
    let points = &level.points;
    let mut table = Table::new(points.len());
    table.add(["x", "y"], |v| [format_nano(points[v].ground().x()), format_nano(points[v].ground().y())]);
    if level.has_height {
        table.add(["z"], |v| [format_nano(points[v].height())]);
    }
    table.add(["index"], |v| [v.to_string()]);
    let ground: Vec<Point> = points.iter().map(|p| p.ground()).collect();
    let space = Space {
        sight: &level.sight,
        movement: Some(&level.movement),
        merged: Vec::new(),
        ground: &ground,
        paths: &level.movement,
        squared_length: &|u, v| points[u].squared_length(points[v]),
        shape: &|v| Shape::Place { point: points[v], has_height: level.has_height },
    };
    measure(&space, &args.map, table)
}

/// A level in 2D, whose graphs are worked out here.
fn run_tiles_and_lines(level: &Level, args: &LevelArgs) -> Result<(), Failure> {
    let seed = args.seed.or(level.seed).ok_or_else(|| bad_input("the level file has no seed: give one with --seed X Y"))?;
    if level.tile_at(seed).movement {
        return Err(bad_input("the seed is in a tile that blocks movement, or outside the tiles"));
    }
    let grid = level.grid().ok_or_else(|| bad_input("the level may have at most 65536 × 65536 points"))?;
    let map = VisibilityMap::new(&level.barriers, grid, seed).map_err(|error| {
        bad_input(if error == VgaError::BadSeed {
            "the seed is outside the level, or it is on a barrier or has no point near it".to_string()
        } else {
            error.to_string()
        })
    })?;
    measure_map(&map, &args.map, true)
}

/// Writes the measures of a map. With `both`, there are columns for the movement graph too.
fn measure_map(map: &VisibilityMap, args: &MapArgs, both: bool) -> Result<(), Failure> {
    if map.leaves_plan() {
        note("the filled space goes out of the plan, through a gap in the walls or from a seed point outside them");
    }
    let mut links = Vec::new();
    for file in &args.merge {
        links.extend(read_links(file, map)?);
    }
    let mut table = Table::new(map.points.len());
    table.add(["x", "y", "index"], |v| [format_nano(map.points[v].x()), format_nano(map.points[v].y()), v.to_string()]);
    let space = Space {
        sight: &map.sight,
        movement: both.then_some(map.movement()),
        merged: links,
        ground: &map.points,
        paths: map.movement(),
        squared_length: &|u, v| squared_length(map.points[u], map.points[v]),
        shape: &|v| Shape::Square { centre: map.points[v], half: map.grid.spacing() / 2 },
    };
    measure(&space, args, table)
}

/// Graphs with what the measures need to know of their vertices.
struct Space<'a> {
    sight: &'a Graph,
    /// The movement graph, if it has columns of its own.
    movement: Option<&'a Graph>,
    /// The graph that the metric and angular paths go along.
    paths: &'a Graph,
    /// Pairs of vertices that count as one place.
    merged: Vec<(usize, usize)>,
    /// The vertices on the plane, for the turns.
    ground: &'a [Point],
    squared_length: &'a (dyn Fn(usize, usize) -> u128 + Sync),
    shape: &'a dyn Fn(usize) -> Shape,
}

/// Adds the measures to a table that holds the vertices, and writes it.
fn measure(space: &Space, args: &MapArgs, mut table: Table) -> Result<(), Failure> {
    let links = &space.merged;
    if (args.metric || args.angular.is_some()) && !links.is_empty() {
        return Err(bad_input("--metric and --angular with --merge are not supported yet"));
    }
    let graphs = [Some(("", space.sight)), space.movement.map(|graph| ("move_", graph))];
    for (prefix, graph) in graphs.into_iter().flatten() {
        let merged = (!links.is_empty()).then(|| merge(graph, links)).transpose().map_err(bad_input)?;
        let depths = args.sources.as_ref().map(|sources| match &merged {
            Some(merged) => merged.depths_from(sources),
            None => graph.depths_from(sources),
        });
        let depths = depths.transpose().map_err(|_| bad_input("a source is not a vertex"))?;
        let rows = match &merged {
            Some(merged) => merged.analyse(graph, &[]),
            None => graph.analyse(&[]),
        };
        add_measures(&mut table, prefix, &rows);
        add_step_depth(&mut table, prefix, depths);
    }
    if let Some(movement) = space.movement {
        let sight = space.sight;
        table.add(["seen_not_walked", "walked_not_seen"], |v| {
            [sight.neighbours_not_in(movement, v).to_string(), movement.neighbours_not_in(sight, v).to_string()]
        });
    }
    if let Some(search) = args.angular {
        let rows = angular::angular_measures(space.paths, space.ground, search);
        table.add(["angular_node_count", "angular_total_depth", "angular_mean_depth"], |v| {
            let row = rows.as_ref().map(|rows| rows[v]);
            // The depth of a point that reaches no other one is not defined.
            let mean = row.and_then(|r| r.mean_depth());
            [cell(row.map(|r| r.node_count)), cell(mean.and(row).map(|r| r.total_depth)), cell(mean)]
        });
    }
    if args.metric {
        let rows = metric::metric_measures_with(space.paths, space.sight, space.squared_length);
        let columns = [
            "metric_node_count",
            "metric_mean_shortest_path_distance",
            "metric_mean_straight_line_distance",
            "point_first_moment",
            "point_second_moment",
        ];
        table.add(columns, |v| {
            let row = rows[v];
            let mean = |value: Option<u128>| cell(value.map(|x| format_scaled(x, 9)));
            [
                row.node_count.to_string(),
                mean(row.mean_shortest_path()),
                mean(row.mean_straight_line()),
                format_scaled(row.first_moment, 9),
                format_scaled(row.second_moment, 18),
            ]
        });
    }
    if let Some(file) = &args.geojson {
        write(file, &table.geojson(space.shape))?;
    }
    write(&args.output, &table.csv())
}

/// Axial analysis, of a plan or of a hand-drawn map.
fn run_axial(args: AxialArgs) -> Result<(), Failure> {
    let drawing = read_drawing(&args.input)?;
    let map = match args.seed {
        None => AxialMap::from_drawn(drawing.walls).map_err(bad_input)?,
        Some(seed) => axial_map_of_plan(&drawing, seed, args.fewest)?,
    };
    let n = map.lines.len();
    let choices = choice(&map.graph).ok_or_else(|| Failure::Other("the numbers of shortest paths are too large for choice".to_string()))?;
    let rows = map.graph.analyse(&[args.radius]);

    let mut table = Table::new(n);
    table.add(["index", "x1", "y1", "x2", "y2", "line_length"], |v| {
        let line = map.lines[v];
        let [x1, y1, x2, y2] = [line.a.x(), line.a.y(), line.b.x(), line.b.y()].map(format_nano);
        [v.to_string(), x1, y1, x2, y2, format_scaled(enfilade_plan::length(line.a, line.b) as u128, 9)]
    });
    add_measures(&mut table, "", &rows);
    table.add(["choice", "choice_norm"], |v| [choices[v].to_string(), cell(normalised_choice(choices[v], n))]);
    let local = ["node_count", "total_depth", "mean_depth", "ra", "rra", "integration_hh"].map(|name| format!("{name}_r{}", args.radius));
    table.add(local.each_ref().map(String::as_str), |v| {
        let m = rows[v].within[0];
        [
            m.node_count.to_string(),
            m.total_depth.to_string(),
            cell(m.mean_depth),
            cell(m.relative_asymmetry),
            cell(m.real_relative_asymmetry),
            cell(m.integration_hh),
        ]
    });
    if let Some(file) = &args.geojson {
        write(file, &table.geojson(|v| Shape::Line(map.lines[v])))?;
    }
    write(&args.output, &table.csv())
}

fn axial_map_of_plan(drawing: &Drawing, seed: Point, fewest: bool) -> Result<AxialMap, Failure> {
    let all = AllLines::new(&drawing.walls, seed)
        .map_err(|_| bad_input("no all-line map: the seed must be in open space that a closed boundary encloses, with a corner in sight"))?;
    if all.line_count() == 0 {
        return Err(bad_input("the all-line map has no line: the seed is outside the plan, or no two corners of its space give a line"));
    }
    if all.loose_pieces() > 0 {
        note(&format!("{} pieces of wall with a loose end were taken away (docs/SPEC.md, 4.5)", all.loose_pieces()));
    }
    (if fewest { all.fewest() } else { all.all() }).map_err(|error| Failure::Other(error.to_string()))
}

/// `prefix` goes before the name of each column.
fn add_measures(table: &mut Table, prefix: &str, rows: &[VertexMeasures]) {
    let global = ["node_count", "total_depth", "mean_depth", "mean_shortest_path", "ra", "rra", "integration_hh"];
    let global = global.map(|name| format!("{prefix}{name}"));
    table.add(global.each_ref().map(String::as_str), |v| {
        let m = rows[v].global;
        [
            m.node_count.to_string(),
            m.total_depth.to_string(),
            cell(m.mean_depth),
            cell(m.mean_shortest_path),
            cell(m.relative_asymmetry),
            cell(m.real_relative_asymmetry),
            cell(m.integration_hh),
        ]
    });
    let local = ["connectivity", "clustering_coefficient", "control", "controllability"].map(|name| format!("{prefix}{name}"));
    table.add(local.each_ref().map(String::as_str), |v| {
        let m = rows[v].local;
        [m.connectivity.to_string(), cell(m.clustering_coefficient), cell(m.control), cell(m.controllability)]
    });
}

fn add_step_depth(table: &mut Table, prefix: &str, depths: Option<Vec<Option<u32>>>) {
    if let Some(depths) = depths {
        table.add([format!("{prefix}step_depth").as_str()], |v| [cell(depths[v])]);
    }
}

/// Reads the walls of a DXF file, and tells the user what it did not read as it is drawn.
fn read_drawing(path: &str) -> Result<Drawing, Failure> {
    let bytes = read(path, "cannot read the plan file")?;
    let drawing = read_dxf(&bytes).map_err(|_| bad_input("the plan is not a whole DXF file that enfilade can read (LINE, LWPOLYLINE, POLYLINE)"))?;
    for (count, what) in [
        (drawing.other_entities, "entities that are not lines or polylines were not read"),
        (drawing.sheet_entities, "lines or polylines on a layout sheet (paper space) were not read"),
        (drawing.arcs, "arcs in polylines were read as straight lines between their ends"),
    ] {
        if count > 0 {
            note(&format!("{count} {what}"));
        }
    }
    Ok(drawing)
}

/// Reads merge links: x1 y1 x2 y2 on each line, after an optional heading, as depthmapX writes them.
fn read_links(path: &str, map: &VisibilityMap) -> Result<Vec<(usize, usize)>, Failure> {
    let bytes = read(path, "cannot read the merge file")?;
    let mut values = Vec::new();
    for word in bytes.split(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b',')).filter(|word| !word.is_empty()) {
        match parse_nano(word) {
            Some(value) => values.push(value),
            None if values.is_empty() => {}
            None => return Err(bad_input("the merge file must hold numbers: x1 y1 x2 y2 on each line")),
        }
    }
    let (links, rest) = values.as_chunks::<4>();
    if !rest.is_empty() {
        return Err(bad_input("the merge file must hold four numbers for each link"));
    }
    let mut found = Vec::new();
    for &[x1, y1, x2, y2] in links {
        // Each check takes both points before the next check.
        let points = Point::new(x1, y1).zip(Point::new(x2, y2)).ok_or_else(|| bad_input("a merge point is out of range"))?;
        if map.grid.cell_at(points.0).is_none() || map.grid.cell_at(points.1).is_none() {
            return Err(bad_input("a merge point is outside the grid"));
        }
        let vertices = map.vertex_at(points.0).zip(map.vertex_at(points.1));
        found.push(vertices.ok_or_else(|| bad_input("a merge point is not in a filled cell"))?);
    }
    Ok(found)
}

fn read(path: &str, message: &str) -> Result<Vec<u8>, Failure> {
    fs::read(path).map_err(|_| Failure::Other(message.to_string()))
}

/// Writes through a temporary file, so that a failed write leaves an old file as it was.
fn write(path: &str, text: &str) -> Result<(), Failure> {
    let temporary = format!("{path}.tmp");
    let failed = |message: &str| {
        // The temporary file may not be there; there is nothing more to do about it.
        let _ = fs::remove_file(&temporary);
        Failure::Other(message.to_string())
    };
    fs::write(&temporary, text).map_err(|_| failed("cannot write an output file"))?;
    fs::rename(&temporary, path).map_err(|_| failed("cannot rename an output file into place"))
}
