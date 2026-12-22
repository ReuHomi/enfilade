//! Space syntax measures from a list of edges, a floor plan or an axial map. `args::USAGE` and the README
//! give the commands; docs/SPEC.md defines the measures.
//!
//! Exit status: 0 for success, 2 for bad input, 1 for other errors.
//! A failed run writes no output file and leaves an old one as it was: the output
//! goes to a temporary file first, which is renamed only when it is complete.

mod args;
mod message;
mod table;

use args::{AxialArgs, Command, LevelArgs, MapArgs, PlanArgs};
use enfilade::{Graph, VertexMeasures, choice, merge, normalised_choice};
use enfilade_level::{Level, LevelFile, LinkedPoints};
use enfilade_plan::{
    AllLines, AxialMap, Drawing, Grid, Point, VisibilityError, VisibilityMap, angular, format_nano, format_scaled, metric, parse_nano, read_dxf,
    squared_length,
};
use message::{Failure, Message};
use std::fs;
use std::process::ExitCode;
use table::{Shape, Table, cell};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            failure.print();
            ExitCode::from(failure.status)
        }
    }
}

fn run() -> Result<(), Failure> {
    match args::parse(std::env::args().skip(1))? {
        Command::Edges { input, output, sources } => run_edges(&input, &output, sources),
        Command::Plan(plan) => run_plan(&plan),
        Command::Level(level) => run_level(&level),
        Command::Axial(axial) => run_axial(axial),
    }
}

/// The measures of a graph that is given as text: the vertex count n, then a pair a, b of vertices below n
/// for each undirected edge.
fn run_edges(input: &str, output: &str, sources: Option<Vec<usize>>) -> Result<(), Failure> {
    let wrong = |problem: &str| Message::new(problem).at(input);
    let numbers = args::whole_numbers(&read(input)?).ok_or_else(|| wrong("must hold only whole numbers below 4294967295"))?;
    let (n, edges) = match numbers.split_first() {
        Some((&n, edges)) if edges.len() % 2 == 0 => (n as usize, edges),
        _ => return Err(wrong("must hold the number of vertices, then two numbers for each edge").into()),
    };
    if n == 0 {
        return Err(wrong("must have 1 vertex or more").into());
    }
    if edges.iter().any(|&v| v as usize >= n) {
        return Err(wrong(&format!("must hold vertex numbers from 0 to {}", n - 1)).into());
    }
    let graph = Graph::from_edges(n, edges).map_err(|error| Message::new(error).at(input))?;
    let depths = sources.map(|s| graph.depths_from(&s)).transpose().map_err(|_| bad_source(n))?;
    let mut table = Table::new(n);
    table.add(["index"], |v| [v.to_string()]);
    add_measures(&mut table, "", &graph.analyse(&[]));
    add_step_depth(&mut table, "", depths);
    write(output, &table.csv())
}

fn bad_source(vertex_count: usize) -> Message {
    Message::new(format!("must be numbers from 0 to {}", vertex_count - 1)).at("--sources")
}

/// Tells the user before the long work starts. The time and the memory go up with the square of the number of cells.
fn warn_if_large(grid: Option<Grid>) {
    const MANY_CELLS: usize = 50_000;
    if let Some(cells) = grid.map(|grid| grid.cell_count()).filter(|&cells| cells > MANY_CELLS) {
        Message::new(format!("{cells} cells can take much time and memory"))
            .at("grid")
            .help("a larger distance between the points is faster")
            .print_note();
    }
}

/// Visibility graph analysis of a plan.
fn run_plan(args: &PlanArgs) -> Result<(), Failure> {
    let drawing = read_drawing(&args.input)?;
    let merge_links = read_merge_links(&args.map.merge_files)?;
    warn_if_large(Grid::around(&drawing.walls, args.spacing));
    let map = VisibilityMap::from_walls(&drawing.walls, args.spacing, args.seed, &merge_links).map_err(|error| {
        let message = Message::new(error);
        if error == VisibilityError::NoWalls { message.at(&args.input) } else { message }
    })?;
    measure_map(&map, &args.map, false)
}

/// Visibility and permeability graph analysis of a game level.
fn run_level(args: &LevelArgs) -> Result<(), Failure> {
    match LevelFile::from_json(&read(&args.input)?).map_err(|error| Message::from(error).at(&args.input))? {
        LevelFile::Level(level) => run_tiles_and_lines(&level, args),
        LevelFile::Links(level) => run_linked_points(&level, args),
    }
}

/// A level whose graphs were worked out elsewhere.
fn run_linked_points(level: &LinkedPoints, args: &LevelArgs) -> Result<(), Failure> {
    let what_is_given = [(args.seed.is_some(), "--seed"), (!args.map.merge_files.is_empty(), "--merge")];
    if let Some((_, option)) = what_is_given.iter().find(|(given, _)| *given) {
        return Err(Message::new("is not for a file of points and links, which has all of them").at(option).into());
    }
    if level.has_height && args.map.angular.is_some() {
        return Err(Message::new("is not for points in 3D: the sources do not define a turn there").at("--angular").into());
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
        merge_links: &[],
        ground: &ground,
        paths: &level.movement,
        squared_length: &|u, v| points[u].squared_length(points[v]),
        shape: &|v| Shape::Place { point: points[v], has_height: level.has_height },
    };
    measure(&space, &args.map, table)
}

/// A level in 2D, whose graphs are worked out here.
fn run_tiles_and_lines(level: &Level, args: &LevelArgs) -> Result<(), Failure> {
    if args.seed.or(level.seed).is_none() {
        return Err(Message::new("is missing").at("seed").at(&args.input).help("add it to the file, or give --seed SEED_X SEED_Y").into());
    }
    let merge_links = read_merge_links(&args.map.merge_files)?;
    warn_if_large(level.grid());
    let map = level.map(args.seed, &merge_links).map_err(Message::from)?;
    measure_map(&map, &args.map, true)
}

/// Writes the measures of a map. With `both`, there are columns for the movement graph too.
fn measure_map(map: &VisibilityMap, args: &MapArgs, both: bool) -> Result<(), Failure> {
    if map.leaves_plan() {
        Message::new("the filled space goes out of the plan").help("look for a gap in the walls, or a seed outside them").print_note();
    }
    note_count("--merge", "points that only merge links reach", map.merge_reached_count);
    let mut table = Table::new(map.points.len());
    table.add(["x", "y", "index"], |v| [format_nano(map.points[v].x()), format_nano(map.points[v].y()), v.to_string()]);
    let space = Space {
        sight: map.sight(),
        movement: both.then_some(map.movement()),
        merge_links: &map.merge_links,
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
    merge_links: &'a [(usize, usize)],
    /// The vertices on the plane, for the turns.
    ground: &'a [Point],
    squared_length: &'a (dyn Fn(usize, usize) -> u128 + Sync),
    shape: &'a dyn Fn(usize) -> Shape,
}

/// Adds the measures to a table that holds the vertices, and writes it.
fn measure(space: &Space, args: &MapArgs, mut table: Table) -> Result<(), Failure> {
    let merge_links = space.merge_links;
    if (args.metric || args.angular.is_some()) && !merge_links.is_empty() {
        return Err(Message::new("does not work with --metric or --angular").at("--merge").into());
    }
    let graphs = [Some(("", space.sight)), space.movement.map(|graph| ("move_", graph))];
    for (prefix, graph) in graphs.into_iter().flatten() {
        let merged = (!merge_links.is_empty()).then(|| merge(graph, merge_links)).transpose().map_err(Message::new)?;
        let depths = args.sources.as_ref().map(|sources| match &merged {
            Some(merged) => merged.depths_from(sources),
            None => graph.depths_from(sources),
        });
        let depths = depths.transpose().map_err(|_| bad_source(graph.vertex_count()))?;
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
        if rows.is_none() {
            Message::new("the columns are empty, because two linked points are 9007199 units or more apart").at("--angular").print_note();
        }
        table.add(["angular_node_count", "angular_total_depth", "angular_mean_depth"], |v| {
            let row = rows.as_ref().map(|rows| rows[v]);
            // The depth of a point that reaches no other one is not defined.
            let mean = row.and_then(|r| r.mean_depth());
            [cell(row.map(|r| r.node_count)), cell(mean.and(row).map(|r| r.total_depth)), cell(mean)]
        });
    }
    if args.metric {
        let rows = metric::metric_measures_with(space.paths, space.sight, space.squared_length)
            .ok_or_else(|| Message::new("a path is too long: 18446744073 units or more").at("--metric"))?;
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
        None => AxialMap::from_drawn(drawing.walls).map_err(|error| Message::new(error).at(&args.input))?,
        Some(seed) => axial_map_of_plan(&args.input, &drawing, seed, args.fewest)?,
    };
    let n = map.lines.len();
    let choices = choice(&map.graph)
        .ok_or_else(|| Failure::too_large(Message::new("the numbers of shortest paths are too large for choice").at(&args.input)))?;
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

fn axial_map_of_plan(path: &str, drawing: &Drawing, seed: Point, fewest: bool) -> Result<AxialMap, Failure> {
    let all = AllLines::new(&drawing.walls, seed).map_err(|error| Message::new(error).at(path))?;
    if all.line_count() == 0 {
        return Err(Message::new("the all-line map has no line")
            .at(path)
            .help("the seed must be inside the plan, in a space with 2 corners or more")
            .into());
    }
    note_count(path, "pieces of wall with a loose end, taken away", all.loose_piece_count());
    (if fewest { all.fewest() } else { all.all() }).map_err(|error| Failure::too_large(Message::new(error).at(path)))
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
    let drawing = read_dxf(&read(path)?)
        .map_err(|error| Message::new(error).at(path).help("the file must be a whole DXF file in text form, with LINE, LWPOLYLINE or POLYLINE"))?;
    note_count(path, "entities not read, because they are not lines or polylines", drawing.other_entity_count);
    note_count(path, "lines and polylines not read, because they are on a layout sheet (paper space)", drawing.sheet_entity_count);
    note_count(path, "arcs in polylines, read as straight lines", drawing.arc_count);
    Ok(drawing)
}

/// A note with a count, if there is something to count. The count comes last, so the words are right for any number.
fn note_count(place: &str, what: &str, count: usize) {
    if count > 0 {
        Message::new(format!("{what}: {count}")).at(place).print_note();
    }
}

/// Reads files of merge links: x1 y1 x2 y2 on each line, after an optional heading, as depthmapX writes them.
fn read_merge_links(paths: &[String]) -> Result<Vec<(Point, Point)>, Failure> {
    let mut found = Vec::new();
    for path in paths {
        let wrong = || Message::new("must hold four numbers in range for each merge link: x1 y1 x2 y2").at(path);
        let bytes = read(path)?;
        let mut values = Vec::new();
        for word in bytes.split(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b',')).filter(|word| !word.is_empty()) {
            match parse_nano(word) {
                Some(value) => values.push(value),
                None if values.is_empty() => {}
                None => return Err(wrong().into()),
            }
        }
        let (links, rest) = values.as_chunks::<4>();
        if !rest.is_empty() {
            return Err(wrong().into());
        }
        for &[x1, y1, x2, y2] in links {
            found.push(Point::new(x1, y1).zip(Point::new(x2, y2)).ok_or_else(wrong)?);
        }
    }
    Ok(found)
}

fn read(path: &str) -> Result<Vec<u8>, Failure> {
    fs::read(path).map_err(|error| Failure::of_file(path, "cannot be read", &error))
}

/// Writes through a temporary file, so that a failed write leaves an old file as it was.
fn write(path: &str, text: &str) -> Result<(), Failure> {
    let temporary = format!("{path}.tmp");
    fs::write(&temporary, text).and_then(|()| fs::rename(&temporary, path)).map_err(|error| {
        // The temporary file may not be there; there is nothing more to do about it.
        let _ = fs::remove_file(&temporary);
        Failure::of_file(path, "cannot be written", &error)
    })
}
