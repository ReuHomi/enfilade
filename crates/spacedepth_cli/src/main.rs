//! `spacedepth_cli EDGES OUT_CSV [--sources A,B,...]`: the space syntax measures of each vertex of a graph.
//! `spacedepth_cli plan PLAN_DXF GRID SEED_X SEED_Y OUT_CSV [--sources A,B,...]`: the same, from a plan
//! (milestone M3): a grid of the given spacing, a flood fill from the seed point, and the visibility
//! graph of the filled cells. The CSV then starts with the columns x and y of each cell centre.
//!
//! EDGES is text: the vertex count n, then one undirected edge `a b` per line, with 0 ≤ a, b < n.
//! OUT_CSV gets `index,node_count,total_depth,mean_depth,mean_shortest_path,ra,rra,integration_hh,
//! connectivity,clustering_coefficient,control,controllability`.
//! With `--sources`, a last column `step_depth` gives the step depth from the nearest of those
//! vertices (empty if none reaches it).
//! An empty cell means that the measure is not defined (docs/SPEC.md).
//!
//! Exit status (requirement N5): 0 for success, 2 for bad input, 1 for other errors.
//! A failed run writes no output file and leaves an old one as it was (requirement N4): the output
//! goes to OUT_CSV.tmp first, and is renamed only when it is complete.

use std::env;
use std::fs;

const DONE: u8 = 0;
const FAILED: u8 = 1;
const BAD_INPUT: u8 = 2;

/// The largest number that a vertex count or an index may have.
const LARGEST: u64 = 4294967294;

/// Reads whitespace-separated decimal numbers. None if a byte is not a digit or a space,
/// or if a number is above LARGEST.
fn numbers(bytes: &[u8]) -> Option<Vec<u32>> {
    let mut out: Vec<u32> = Vec::new();
    let mut value: u64 = 0;
    let mut inside = false;
    for &b in bytes {
        if b >= b'0' && b <= b'9' {
            if value > LARGEST {
                return None;
            }
            value = value * 10 + (b - b'0') as u64;
            inside = true;
        } else if b == b' ' || b == b'\n' || b == b'\r' || b == b'\t' {
            if inside {
                if value > LARGEST {
                    return None;
                }
                out.push(value as u32);
                value = 0;
                inside = false;
            }
        } else {
            return None;
        }
    }
    if inside {
        if value > LARGEST {
            return None;
        }
        out.push(value as u32);
    }
    Some(out)
}

/// A CSV cell: the number, or nothing.
fn cell(x: Option<f64>) -> String {
    match x {
        Some(value) => format!("{}", value),
        None => String::new(),
    }
}

fn complain(message: &str) {
    eprintln!("spacedepth: {}", message);
}

/// Nano-units as a decimal number of drawing units, with no trailing zeros.
fn decimal(v: i64) -> String {
    let negative = v < 0;
    let m = if negative {
        (v as i128).abs()
    } else {
        v as i128
    };
    let whole = m / 1000000000;
    let mut part = m % 1000000000;
    let mut digits = 9;
    while digits > 0 && part % 10 == 0 {
        part /= 10;
        digits -= 1;
    }
    let sign = if negative { "-" } else { "" };
    if digits == 0 {
        format!("{}{}", sign, whole)
    } else {
        format!("{}{}.{:0width$}", sign, whole, part, width = digits)
    }
}

/// v / 10^places as an exact decimal, with no trailing zeros.
fn scaled(v: u128, places: u32) -> String {
    let mut unit: u128 = 1;
    let mut k = 0;
    while k < places {
        unit = unit.saturating_mul(10);
        k += 1;
    }
    if unit == 0 {
        return String::new();
    }
    let whole = v / unit;
    let mut part = v % unit;
    let mut digits = places as usize;
    while digits > 0 && part % 10 == 0 {
        part /= 10;
        digits -= 1;
    }
    if digits == 0 {
        format!("{}", whole)
    } else {
        format!("{}.{:0width$}", whole, part, width = digits)
    }
}

/// total / count, rounded to the nearest integer, or None if count is 0.
fn mean(total: u128, count: u64) -> Option<u128> {
    if count == 0 {
        return None;
    }
    let c = count as u128;
    Some(total.saturating_add(c / 2) / c)
}

/// Reads `--sources A,B,...` from the arguments at `at` and `at + 1`, if they are there.
fn sources_argument(at: usize) -> Result<Option<Vec<usize>>, ()> {
    let Some(flag) = env::args().nth(at) else {
        return Ok(None);
    };
    let Some(list) = env::args().nth(at.saturating_add(1)) else {
        return Err(());
    };
    if flag != "--sources" {
        return Err(());
    }
    let spaced: Vec<u8> = list
        .bytes()
        .map(|b| if b == b',' { b' ' } else { b })
        .collect();
    let Some(found) = numbers(&spaced) else {
        return Err(());
    };
    Ok(Some(found.iter().map(|&x| x as usize).collect()))
}

/// Writes the table of measures to `output`, through a temporary file.
fn write_table(
    graph: &spacedepth::Graph,
    positions: Option<&[spacedepth_plan::Point]>,
    sources: Option<Vec<usize>>,
    merged: Option<&(spacedepth::Graph, Vec<usize>)>,
    output: &str,
    geojson: Option<&str>,
    half: i64,
    metric: bool,
    angular: u8,
) -> u8 {
    // With merge links, global measures and step depth come from the merged graph, local ones from
    // the graph itself (Turner 2004, p. 31).
    let step = match &sources {
        None => None,
        Some(list) => {
            let found = match merged {
                None => graph.depths_from(list),
                Some((m, group)) => {
                    let mut mapped: Vec<usize> = Vec::new();
                    let mut ok = true;
                    for &s in list {
                        match group.get(s) {
                            Some(&g) => mapped.push(g),
                            None => ok = false,
                        }
                    }
                    let in_merged = if ok { m.depths_from(&mapped) } else { None };
                    match in_merged {
                        Some(d) => {
                            let mut back: Vec<u32> = Vec::new();
                            for &g in group {
                                back.push(match d.get(g) {
                                    Some(&x) => x,
                                    None => spacedepth::UNREACHED,
                                });
                            }
                            Some(back)
                        }
                        None => None,
                    }
                }
            };
            match found {
                Some(depth) => Some(depth),
                None => {
                    complain("a source is not a vertex");
                    return BAD_INPUT;
                }
            }
        }
    };
    let mut text = String::new();
    if positions.is_some() {
        text.push_str("x,y,");
    }
    text.push_str("index,node_count,total_depth,mean_depth,mean_shortest_path,ra,rra,integration_hh,connectivity,clustering_coefficient,control,controllability");
    if step.is_some() {
        text.push_str(",step_depth");
    }
    if angular > 0 {
        text.push_str(",angular_node_count,angular_total_depth,angular_mean_depth");
    }
    if metric {
        text.push_str(",metric_node_count,metric_mean_shortest_path_distance,metric_mean_straight_line_distance,point_first_moment,point_second_moment");
    }
    text.push_str("\n");
    let rows = graph.analyse();
    let directed = match (angular > 0, positions) {
        (true, Some(points)) => spacedepth_plan::Directed::new(graph, points),
        _ => None,
    };
    let weighted = match (metric, positions) {
        (true, Some(points)) => spacedepth_plan::Weighted::new(graph, points),
        _ => None,
    };
    let global_rows = match merged {
        Some((m, _)) => Some(m.analyse()),
        None => None,
    };
    for (v, local) in rows.iter().enumerate() {
        let m = match (merged, &global_rows) {
            (Some((_, group)), Some(g)) => match group.get(v).and_then(|&k| g.get(k)) {
                Some(row) => row,
                None => local,
            },
            _ => local,
        };
        if let Some(points) = positions {
            match points.get(v) {
                Some(p) => text.push_str(&format!("{},{},", decimal(p.x()), decimal(p.y()))),
                None => text.push_str(",,"),
            }
        }
        text.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{},{}",
            v,
            m.node_count,
            m.total_depth,
            cell(m.mean_depth),
            cell(m.mean_shortest_path),
            cell(m.relative_asymmetry),
            cell(m.real_relative_asymmetry),
            cell(m.integration_hh),
            local.connectivity,
            cell(local.clustering_coefficient),
            cell(local.control),
            cell(local.controllability)
        ));
        if let Some(depth) = &step {
            match depth.get(v) {
                Some(&d) if d != spacedepth::UNREACHED => text.push_str(&format!(",{}", d)),
                _ => text.push_str(","),
            }
        }
        if angular > 0 {
            // Turner (2000), 5.4: the total angular separation; its mean over the other k − 1 points.
            let found = match &directed {
                Some(dg) => spacedepth_plan::angular_totals(dg, v, angular == 2),
                None => None,
            };
            match found {
                Some((k, total)) if k >= 2 && k < 4294967296 && total.is_finite() => {
                    let others = (k - 1) as f64;
                    if !others.is_finite() || others == 0.0 {
                        text.push_str(&format!(",{},{},", k, total));
                    } else {
                        let mean = total / others;
                        if mean.is_finite() {
                            text.push_str(&format!(",{},{},{}", k, total, mean));
                        } else {
                            text.push_str(&format!(",{},{},", k, total));
                        }
                    }
                }
                Some((k, _)) => text.push_str(&format!(",{},,", k)),
                None => text.push_str(",,,"),
            }
        }
        if metric {
            // Turner (2004), pp. 10-11 and 18: means over the other reached points (k − 1).
            let found = match (positions, &weighted) {
                (Some(points), Some(wg)) => spacedepth_plan::metric_measures(graph, wg, points, v),
                _ => None,
            };
            match found {
                Some(mm) => {
                    let others = mm.node_count.saturating_sub(1);
                    let sp = match mean(mm.total_shortest_path, others) {
                        Some(x) => scaled(x, 9),
                        None => String::new(),
                    };
                    let sl = match mean(mm.total_straight_line, others) {
                        Some(x) => scaled(x, 9),
                        None => String::new(),
                    };
                    text.push_str(&format!(
                        ",{},{},{},{},{}",
                        mm.node_count,
                        sp,
                        sl,
                        scaled(mm.first_moment, 9),
                        scaled(mm.second_moment, 18)
                    ));
                }
                None => text.push_str(",,,,,"),
            }
        }
        text.push_str("\n");
    }
    if let (Some(points), Some(path)) = (positions, geojson) {
        let shape = geojson_text(&text, points, half);
        if write_atomically(path, &shape) != DONE {
            return FAILED;
        }
    }
    write_atomically(output, &text)
}

/// Writes `text` to `path` through a temporary file, so that a failed write leaves an old file as it was.
fn write_atomically(path: &str, text: &str) -> u8 {
    let temporary = format!("{}.tmp", path);
    if fs::write(&temporary, text.as_bytes()).is_err() {
        let _ = fs::remove_file(&temporary);
        complain("cannot write an output file");
        return FAILED;
    }
    if fs::rename(&temporary, path).is_err() {
        let _ = fs::remove_file(&temporary);
        complain("cannot rename an output file into place");
        return FAILED;
    }
    DONE
}

/// The table as GeoJSON: one square polygon for each cell, of side 2 × `half` around its centre,
/// with the columns of the table as properties (an empty cell is null).
fn geojson_text(table: &str, points: &[spacedepth_plan::Point], half: i64) -> String {
    let mut lines = table.lines();
    let header: Vec<&str> = match lines.next() {
        Some(h) => h.split(',').collect(),
        None => Vec::new(),
    };
    let mut out = String::from("{\"type\":\"FeatureCollection\",\"features\":[\n");
    let mut first = true;
    for (row, p) in lines.zip(points.iter()) {
        let (Some(x0), Some(x1), Some(y0), Some(y1)) = (
            p.x().checked_sub(half),
            p.x().checked_add(half),
            p.y().checked_sub(half),
            p.y().checked_add(half),
        ) else {
            continue;
        };
        if !first {
            out.push_str(",\n");
        }
        first = false;
        let (a, b, c, d) = (decimal(x0), decimal(x1), decimal(y0), decimal(y1));
        out.push_str(&format!(
            "{{\"type\":\"Feature\",\"geometry\":{{\"type\":\"Polygon\",\"coordinates\":[[[{},{}],[{},{}],[{},{}],[{},{}],[{},{}]]]}},\"properties\":{{",
            a, c, b, c, b, d, a, d, a, c
        ));
        for (k, (name, value)) in header.iter().zip(row.split(',')).enumerate() {
            if k > 0 {
                out.push_str(",");
            }
            if value.len() == 0 {
                out.push_str(&format!("\"{}\":null", name));
            } else {
                out.push_str(&format!("\"{}\":{}", name, value));
            }
        }
        out.push_str("}}");
    }
    out.push_str("\n]}\n");
    out
}

/// Reads the walls of a DXF file, and tells the user what it did not read as it is drawn.
fn read_drawing(path: &str) -> Result<spacedepth_plan::Drawing, u8> {
    let Ok(bytes) = fs::read(path) else {
        complain("cannot read the plan file");
        return Err(FAILED);
    };
    let Some(drawing) = spacedepth_plan::read_dxf(&bytes) else {
        complain(
            "the plan is not a whole DXF file that spacedepth can read (LINE, LWPOLYLINE, POLYLINE)",
        );
        return Err(BAD_INPUT);
    };
    if drawing.other_entities > 0 {
        complain(&format!(
            "note: {} entities that are not lines or polylines were not read",
            drawing.other_entities
        ));
    }
    if drawing.sheet_entities > 0 {
        complain(&format!(
            "note: {} lines or polylines on a layout sheet (paper space) were not read",
            drawing.sheet_entities
        ));
    }
    if drawing.arcs > 0 {
        complain(&format!(
            "note: {} arcs in polylines were read as straight lines between their ends",
            drawing.arcs
        ));
    }
    Ok(drawing)
}

const USAGE: &str = "usage: spacedepth_cli EDGES OUT_CSV [--sources A,B,...]\n       spacedepth_cli plan PLAN_DXF GRID SEED_X SEED_Y OUT_CSV [--sources A,B,...] [--merge LINKS] [--geojson OUT_GEOJSON] [--metric] [--angular | --angular-exact]\n       spacedepth_cli axial PLAN_DXF SEED_X SEED_Y OUT_CSV [--fewest] [--radius R] [--geojson OUT_GEOJSON]\n       spacedepth_cli axial-drawn AXIAL_DXF OUT_CSV [--radius R] [--geojson OUT_GEOJSON]";

/// The edge-list mode.
fn run_edges(input: &str, output: &str) -> u8 {
    let Ok(bytes) = fs::read(input) else {
        complain("cannot read the edge file");
        return FAILED;
    };
    let Some(all) = numbers(&bytes) else {
        complain("the edge file may hold only decimal numbers below 4294967295 and spaces");
        return BAD_INPUT;
    };
    if all.len() == 0 || all.len() % 2 != 1 {
        complain("the edge file must hold n, then two numbers for each edge");
        return BAD_INPUT;
    }
    let n = all[0] as usize;
    if n == 0 {
        complain("the graph has no vertex");
        return BAD_INPUT;
    }
    let Some(graph) = spacedepth::Graph::from_edges(n, &all[1..]) else {
        complain("an edge names a vertex that is not below n, or the graph is too large");
        return BAD_INPUT;
    };
    let Ok(sources) = sources_argument(3) else {
        complain(USAGE);
        return BAD_INPUT;
    };
    if env::args().nth(5).is_some() {
        complain(USAGE);
        return BAD_INPUT;
    }
    write_table(&graph, None, sources, None, output, None, 0, false, 0)
}

/// The plan mode (M3).
fn run_plan() -> u8 {
    let (Some(path), Some(grid_text), Some(sx), Some(sy), Some(output)) = (
        env::args().nth(2),
        env::args().nth(3),
        env::args().nth(4),
        env::args().nth(5),
        env::args().nth(6),
    ) else {
        complain(USAGE);
        return BAD_INPUT;
    };
    let drawing = match read_drawing(&path) {
        Ok(d) => d,
        Err(status) => return status,
    };
    let (Some(spacing), Some(x), Some(y)) = (
        spacedepth_plan::nano(grid_text.as_bytes()),
        spacedepth_plan::nano(sx.as_bytes()),
        spacedepth_plan::nano(sy.as_bytes()),
    ) else {
        complain("GRID, SEED_X and SEED_Y must be decimal numbers");
        return BAD_INPUT;
    };
    let Some(seed) = spacedepth_plan::Point::new(x, y) else {
        complain("the seed point is out of range");
        return BAD_INPUT;
    };
    let Some(grid) = spacedepth_plan::Grid::around(&drawing.walls, spacing) else {
        complain(
            "the grid spacing must be positive, the plan must have walls, and the grid may have at most 65536 × 65536 cells",
        );
        return BAD_INPUT;
    };
    let Some(cells) = spacedepth_plan::fill(&drawing.walls, &grid, seed) else {
        complain(
            "the seed point is outside the grid, or it sees no cell centre because it is on a wall or the grid is too coarse",
        );
        return BAD_INPUT;
    };
    if cells.iter().any(|&k| grid.on_edge(k)) {
        complain(
            "note: the filled space goes out of the plan, through a gap in the walls or from a seed point outside them",
        );
    }
    let mut points: Vec<spacedepth_plan::Point> = Vec::new();
    for &k in &cells {
        let Some(p) = grid.centre(k) else {
            complain("internal error: a cell has no centre");
            return FAILED;
        };
        points.push(p);
    }
    let Some(graph) = spacedepth_plan::visibility_graph(&drawing.walls, &grid, &cells) else {
        complain("the visibility graph is too large");
        return BAD_INPUT;
    };
    // Options: --sources A,B,... and --merge FILE (lines of x1 y1 x2 y2, as depthmapX writes them).
    let mut sources: Option<Vec<usize>> = None;
    let mut links: Vec<(usize, usize)> = Vec::new();
    let mut geojson: Option<String> = None;
    let mut metric = false;
    let mut angular: u8 = 0;
    let mut at = 7;
    while let Some(flag) = env::args().nth(at) {
        if flag == "--sources" {
            let Ok(found) = sources_argument(at) else {
                complain(USAGE);
                return BAD_INPUT;
            };
            sources = found;
        } else if flag == "--angular" || flag == "--angular-exact" {
            angular = if flag == "--angular" { 1 } else { 2 };
            at = at.saturating_sub(1);
        } else if flag == "--metric" {
            metric = true;
            at = at.saturating_sub(1);
        } else if flag == "--geojson" {
            let Some(file) = env::args().nth(at.saturating_add(1)) else {
                complain(USAGE);
                return BAD_INPUT;
            };
            geojson = Some(file);
        } else if flag == "--merge" {
            let Some(file) = env::args().nth(at.saturating_add(1)) else {
                complain(USAGE);
                return BAD_INPUT;
            };
            let Ok(text) = fs::read(&file) else {
                complain("cannot read the merge file");
                return FAILED;
            };
            let mut values: Vec<i64> = Vec::new();
            for token in
                text.split(|&b| b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' || b == b',')
            {
                if token.len() == 0 {
                    continue;
                }
                match spacedepth_plan::nano(token) {
                    Some(v) => values.push(v),
                    None => {
                        if values.len() > 0 {
                            complain("the merge file must hold numbers: x1 y1 x2 y2 on each line");
                            return BAD_INPUT;
                        }
                    }
                }
            }
            if values.len() % 4 != 0 {
                complain("the merge file must hold four numbers for each link");
                return BAD_INPUT;
            }
            let mut q = 0;
            while q < values.len() {
                if q.saturating_add(3) >= values.len() {
                    break;
                }
                let (Some(p1), Some(p2)) = (
                    spacedepth_plan::Point::new(values[q], values[q + 1]),
                    spacedepth_plan::Point::new(values[q + 2], values[q + 3]),
                ) else {
                    complain("a merge point is out of range");
                    return BAD_INPUT;
                };
                let (Some(c1), Some(c2)) = (grid.cell_at(p1), grid.cell_at(p2)) else {
                    complain("a merge point is outside the grid");
                    return BAD_INPUT;
                };
                let (Ok(v1), Ok(v2)) = (cells.binary_search(&c1), cells.binary_search(&c2)) else {
                    complain("a merge point is not in a filled cell");
                    return BAD_INPUT;
                };
                links.push((v1, v2));
                q += 4;
            }
        } else {
            complain(USAGE);
            return BAD_INPUT;
        }
        at = at.saturating_add(2);
    }
    if (metric || angular > 0) && links.len() > 0 {
        complain("--metric and --angular with --merge are not supported yet");
        return BAD_INPUT;
    }
    let merged = if links.len() > 0 {
        match spacedepth_plan::merge(&graph, &links) {
            Some(m) => Some(m),
            None => {
                complain("internal error: the merge failed");
                return FAILED;
            }
        }
    } else {
        None
    };
    write_table(
        &graph,
        Some(&points),
        sources,
        merged.as_ref(),
        &output,
        geojson.as_deref(),
        spacing / 2,
        metric,
        angular,
    )
}

/// The axial mode (M5): the all-line map of the open space around the seed, and the measures of its lines.
fn run_axial(drawn: bool) -> u8 {
    let arguments = if drawn {
        (
            env::args().nth(2),
            Some(String::new()),
            Some(String::new()),
            env::args().nth(3),
        )
    } else {
        (
            env::args().nth(2),
            env::args().nth(3),
            env::args().nth(4),
            env::args().nth(5),
        )
    };
    let (Some(path), Some(sx), Some(sy), Some(output)) = arguments else {
        complain(USAGE);
        return BAD_INPUT;
    };
    let mut radius: u32 = 3;
    let mut geojson: Option<String> = None;
    let mut fewest = false;
    let mut at = if drawn { 4 } else { 6 };
    while let Some(flag) = env::args().nth(at) {
        if flag == "--fewest" && !drawn {
            fewest = true;
            at = at.saturating_add(1);
            continue;
        }
        let Some(value) = env::args().nth(at.saturating_add(1)) else {
            complain(USAGE);
            return BAD_INPUT;
        };
        if flag == "--radius" {
            let Some(found) = numbers(value.as_bytes()) else {
                complain("the radius must be a whole number");
                return BAD_INPUT;
            };
            if found.len() != 1 {
                complain("the radius must be a whole number");
                return BAD_INPUT;
            }
            radius = found[0];
        } else if flag == "--geojson" {
            geojson = Some(value);
        } else {
            complain(USAGE);
            return BAD_INPUT;
        }
        at = at.saturating_add(2);
    }
    let drawing = match read_drawing(&path) {
        Ok(d) => d,
        Err(status) => return status,
    };
    let mut ends: Vec<((i64, i64), (i64, i64))> = Vec::new();
    let edges = if drawn {
        for w in &drawing.walls {
            ends.push(((w.a.x(), w.a.y()), (w.b.x(), w.b.y())));
        }
        match spacedepth_plan::axial::drawn_lines(&drawing.walls) {
            Some(e) => e,
            None => {
                complain("the axial map has too many lines");
                return BAD_INPUT;
            }
        }
    } else {
        let (Some(x), Some(y)) = (
            spacedepth_plan::nano(sx.as_bytes()),
            spacedepth_plan::nano(sy.as_bytes()),
        ) else {
            complain("SEED_X and SEED_Y must be decimal numbers");
            return BAD_INPUT;
        };
        let Some(seed) = spacedepth_plan::Point::new(x, y) else {
            complain("the seed point is out of range");
            return BAD_INPUT;
        };
        let Some(map) = spacedepth_plan::axial::all_lines(&drawing.walls, seed) else {
            complain(
                "no all-line map: the seed must be in open space that a closed boundary encloses, with a corner in sight",
            );
            return BAD_INPUT;
        };
        if map.lines.is_empty() {
            complain(
                "the all-line map has no line: the seed is outside the plan, or no two corners of its space give a line",
            );
            return BAD_INPUT;
        }
        if map.plan.loose > 0 {
            complain(&format!(
                "note: {} pieces of wall with a loose end were taken away (docs/SPEC.md, 4.5)",
                map.plan.loose
            ));
        }
        // The lines that are kept, and the number of each in the output (or u32::MAX).
        let kept: Vec<usize> = if fewest {
            match spacedepth_plan::axial::fewest_lines(&map) {
                Some(k) => k,
                None => {
                    complain("internal error: the fewest-line reduction failed");
                    return FAILED;
                }
            }
        } else {
            (0..map.lines.len()).collect()
        };
        let mut number: Vec<u32> = vec![u32::MAX; map.lines.len()];
        for (k, &i) in kept.iter().enumerate() {
            let (Some(&line), Some(slot)) = (map.lines.get(i), number.get_mut(i)) else {
                complain("internal error: a kept line is not a line");
                return FAILED;
            };
            if k as u64 >= u32::MAX as u64 {
                complain("the axial map has too many lines");
                return BAD_INPUT;
            }
            *slot = k as u32;
            let Some(e) = map.plan.ends(line) else {
                complain("internal error: a line has no ends");
                return FAILED;
            };
            ends.push(e);
        }
        let mut edges: Vec<u32> = Vec::new();
        for pair in map.edges.chunks(2) {
            if let [a, b] = pair {
                if let (Some(&x), Some(&y)) = (number.get(*a as usize), number.get(*b as usize)) {
                    if x != u32::MAX && y != u32::MAX {
                        edges.push(x);
                        edges.push(y);
                    }
                }
            }
        }
        edges
    };
    let Some(graph) = spacedepth::Graph::from_edges(ends.len(), &edges) else {
        complain("the axial graph is too large");
        return BAD_INPUT;
    };
    let Some(choices) = spacedepth_plan::axial::choice(&graph) else {
        complain("the numbers of shortest paths are too large for choice");
        return FAILED;
    };
    let pairs = pair_count(ends.len());
    let mut text = String::from(
        "index,x1,y1,x2,y2,line_length,node_count,total_depth,mean_depth,mean_shortest_path,ra,rra,integration_hh,connectivity,clustering_coefficient,control,controllability,choice,choice_norm",
    );
    text.push_str(&format!(
        ",node_count_r{r},total_depth_r{r},mean_depth_r{r},ra_r{r},rra_r{r},integration_hh_r{r}\n",
        r = radius
    ));
    let rows = graph.analyse();
    for (v, m) in rows.iter().enumerate() {
        let Some(&((x1, y1), (x2, y2))) = ends.get(v) else {
            complain("internal error: a line has no ends");
            return FAILED;
        };
        let length = match (
            spacedepth_plan::Point::new(x1, y1),
            spacedepth_plan::Point::new(x2, y2),
        ) {
            (Some(a), Some(b)) => scaled(spacedepth_plan::length(a, b) as u128, 9),
            _ => String::new(),
        };
        let Some(w) = graph.measures_within(v, radius) else {
            complain("internal error: a line is not a vertex");
            return FAILED;
        };
        text.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
            v,
            decimal(x1),
            decimal(y1),
            decimal(x2),
            decimal(y2),
            length,
            m.node_count,
            m.total_depth,
            cell(m.mean_depth),
            cell(m.mean_shortest_path),
            cell(m.relative_asymmetry),
            cell(m.real_relative_asymmetry),
            cell(m.integration_hh),
            m.connectivity,
            cell(m.clustering_coefficient),
            cell(m.control),
            cell(m.controllability),
            cell(choices.get(v).copied()),
            cell(match choices.get(v) {
                Some(&c) => normalised(c, pairs),
                None => None,
            }),
            w.node_count,
            w.total_depth,
            cell(w.mean_depth),
            cell(w.relative_asymmetry),
            cell(w.real_relative_asymmetry),
            cell(w.integration_hh)
        ));
    }
    if let Some(file) = geojson {
        let status = write_atomically(&file, &lines_geojson(&text, &ends));
        if status != DONE {
            return status;
        }
    }
    write_atomically(&output, &text)
}

/// (n − 1)(n − 2), the number of ordered pairs of lines other than one line, as a float; None if
/// it is zero or too large to be exact.
fn pair_count(n: usize) -> Option<f64> {
    if n < 3 || n >= 67108864 {
        return None;
    }
    let p = (n - 1).checked_mul(n - 2)? as u64;
    if p >= 9007199254740992 {
        return None;
    }
    Some(p as f64)
}

/// Choice over the number of pairs (Turner 2007: "divide through by the total number of possible journeys").
fn normalised(c: f64, pairs: Option<f64>) -> Option<f64> {
    let p = pairs?;
    if !c.is_finite() || !p.is_finite() || !(p >= 1.0) {
        return None;
    }
    Some(c / p)
}

/// The axial lines as GeoJSON LineString features, with the columns of the table as properties.
fn lines_geojson(table: &str, ends: &[((i64, i64), (i64, i64))]) -> String {
    let mut lines = table.lines();
    let header: Vec<&str> = match lines.next() {
        Some(h) => h.split(',').collect(),
        None => Vec::new(),
    };
    let mut out = String::from("{\"type\":\"FeatureCollection\",\"features\":[\n");
    for (k, row) in lines.enumerate() {
        let Some(&((x1, y1), (x2, y2))) = ends.get(k) else {
            break;
        };
        if k > 0 {
            out.push_str(",\n");
        }
        out.push_str(&format!(
            "{{\"type\":\"Feature\",\"geometry\":{{\"type\":\"LineString\",\"coordinates\":[[{},{}],[{},{}]]}},\"properties\":{{",
            decimal(x1), decimal(y1), decimal(x2), decimal(y2)
        ));
        for (j, (name, value)) in header.iter().zip(row.split(',')).enumerate() {
            if j > 0 {
                out.push_str(",");
            }
            if value.len() == 0 {
                out.push_str(&format!("\"{}\":null", name));
            } else {
                out.push_str(&format!("\"{}\":{}", name, value));
            }
        }
        out.push_str("}}");
    }
    out.push_str("\n]}\n");
    out
}

fn main() -> std::process::ExitCode {
    std::process::ExitCode::from(run())
}

fn run() -> u8 {
    let Some(first) = env::args().nth(1) else {
        complain(USAGE);
        return BAD_INPUT;
    };
    if first == "plan" {
        return run_plan();
    }
    if first == "axial" || first == "axial-drawn" {
        return run_axial(first == "axial-drawn");
    }
    let Some(output) = env::args().nth(2) else {
        complain(USAGE);
        return BAD_INPUT;
    };
    run_edges(&first, &output)
}
