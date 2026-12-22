# Architecture

This document uses ASD-STE100 Simplified Technical English where possible.

## Parts

```
enfilade-cli                 arguments, files, tables (CSV, GeoJSON), messages
   |            \
   |         enfilade-level  from a level file to barriers, or to graphs
   |            /
enfilade-plan                from walls or barriers to a graph: 2D, exact integers
   |
enfilade                     graphs and their measures: no geometry, no files
```

A part uses only the parts below it. **No part depends on a game engine.** The border is the two JSON formats of `enfilade-level`: an exporter for an engine is a program
of its own, outside this workspace, and must not need a change here.

| Crate | Module | Contents |
|---|---|---|
| `enfilade` | `graph` | `Graph` (CSR arrays, checked once), from edges or from a test "is u linked to v" |
| | `search` | breadth-first search: a queue for sparse graphs, rows of bits for dense ones |
| | `measures`, `choice` | the measures of `docs/SPEC.md` |
| | `weighted` | shortest paths with edge lengths, and with costs for turns |
| | `merge` | merge links |
| | `parallel` | one result for each number, on several threads, in order |
| `enfilade-plan` | `geometry`, `exact`, `number` | points, exact tests, fractions, decimal numbers |
| | `dxf` | walls from a DXF drawing |
| | `line_test` | is a straight line free of walls, with a tree of boxes over the walls |
| | `barrier` | what an obstacle blocks: sight, movement, or both |
| | `grid`, `visibility` | grid, flood fill, visibility graph and permeability graph |
| | `metric`, `angular` | the costs in the plane for the searches of `weighted` |
| | `axial` | corners and pieces of wall, the all-line map, the fewest-line map, drawn maps |
| `enfilade-level` | `json` | the level format: each fault is an error with its place |
| | `tiles` | barriers from the sides of tiles |
| | `links` | points and links that another program worked out, in 2D or 3D |
| `enfilade-cli` | `args`, `message`, `table` | the command line, the form of the messages, the output files |

## Where to extend

| To add | Do this |
|---|---|
| a game engine | write the format `enfilade-links` (SPEC, section 4.7) or `enfilade-level` (4.6) from it; no change here |
| another file format | make `Segment`s from it, as `dxf` does, or a `Level`, as `json` does |
| another kind of space (3D, a hexagonal grid, rooms and doors) | write the test "does u see v" and call `Graph::from_links`, or list the edges for `Graph::from_edges`. The crate documentation of `enfilade` has a 3D example, which is also a test |
| another cost of movement | `EdgeData` with a value for each directed edge; then `shortest_lengths` or `least_turns` |
| another measure from the depths | `DepthMeasures::from_level_counts`, and a column in `add_measures` of the CLI |
| another front end | use `VisibilityMap`, `AllLines` and `AxialMap`; the CLI has no analysis code |

## Names

One word has one meaning in the code, the documents and the messages:

| Word | Meaning |
|---|---|
| vertex, edge | the parts of a `Graph` |
| point, link | a place in a space, and "one sees, or can walk to, the other" for two of them; they become vertices and edges |
| merge link | two points that count as one place. Never "link" alone |
| cell | a square of the grid; a point is its centre |
| tile | a square of a level file |
| wall, barrier | a segment that blocks; a barrier also tells what it blocks: sight, movement, or both |
| seed | where the fill starts |
| source | where step depth starts |
| spacing | the distance between points that are side by side |

- A function that makes a value from something is `from_...`. A test is `is_...`, `has_...`, or a verb (`sees`, `leaves_plan`).
- The name of a number of things ends with `_count`. `MAX_...` is the greatest value that is allowed; `..._LIMIT` is the least that is not.
- An error type has the name of what could not be made: `GraphError`, `VisibilityError`, `AxialError`, `DxfError`, `LevelError`.
- British spelling: `neighbour`, `centre`, `analyse`.
- The names of the columns in the CSV files are those of the original and do not follow these rules (`node_count`, `ra`, `choice_norm`).

## Messages

All messages go through `message.rs` of the CLI and have one form:

```
enfilade: error: PLACE: PROBLEM
enfilade: help: WHAT TO DO
```

1. `error` stops the program and leaves the output files as they were. `note` does not stop it: the result is right, but the user must know something.
2. PLACE is a file, an option or a word of the usage, and then the place in it: `level.json: rows[1], tile 0`. Merge links are counted from 1.
3. PROBLEM is one short clause with no capital letter at the start and no full stop: `must be ...` for a wrong value, `is missing`, `is not ...`. One message is for one cause where the program can tell.
4. A count comes last (`entities not read, ...: 3`), so the words are right for any number.
5. `help` is there only if the program knows what would be right. The libraries put it in `LevelError::help`; they do not print.

## Rules that keep the output the same

1. **Order of additions.** Floats are added in the order of the vertices, whatever thread computed them.
2. **Order of lines.** The numbers of the axial lines come from a depth-first order over the corners (`axial/all_lines.rs`).
3. **Equal turns.** The fast angular method takes the greatest vertex number first among equal turns (`weighted.rs`).
4. **`atan2` and `log2`** come from `core-math`, not from the platform library.
5. `.cargo/config.toml` sets the processor for the C code of `core-math`, or the program could fail on an older processor.
   A project that uses these crates needs the same setting (`TARGET_CPU`) if it gives its programs to others.

After each change, run `cargo test --release` and `python3 tests/run.py`.

## Not done

- Links in one direction only, exporters for engines, levels from Tiled and LDtk, and layers of a DXF plan that block only one of the two: see [design/LEVELS.md](design/LEVELS.md).
- An axial map takes a look at each piece of wall for each line that it extends, and compares each pair of lines.
- `--metric` and `--angular` do not work with `--merge`, as in the original.
- Arcs are read as straight lines, as in the original.
