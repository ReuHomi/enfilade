# Specification

This is the specification of the Rattle project spacedepth v0.5.1, whose program this one ports. The measures are the same.
"depthmapX agrees" in the notes means the comparisons made there; [PORT.md](PORT.md) says how this port is checked.

This document uses ASD-STE100 Simplified Technical English where possible.

## 1. Purpose

enfilade calculates the measures of space syntax on a visibility graph and on an axial map.
The measures come from published space syntax papers (section 6).
The original is written in Rattle, which proves the contracts of its core (section 5). The proofs do not cover this port.

enfilade is a clean-room implementation:

- Do not read the source code of depthmapX or other space syntax software.
- Use only the papers in section 6 to define the measures.
- Use depthmapX only as a black box. Compare its output files with the output of enfilade.

## 2. Scope

Included:

1. A visibility graph from a list of edges (section 3), from a DXF plan (section 4.2), or from a game level (sections 4.6 and 4.7).
2. The global, local and radius-limited measures of each vertex, and step depth from a set of vertices (section 4).
3. Merge links (section 4.2), metric analysis (section 4.3) and angular analysis (section 4.4).
4. Axial analysis: the all-line map, the fewest-line map, hand-drawn axial maps, and choice (section 4.5).
5. CSV and GeoJSON output.

Not included: `.graph` files of depthmapX, isovist polygons, segment maps, agents, scripts and a GUI.

## 3. Input

The input is a text file:

- Line 1: the vertex count `n`.
- Each subsequent line: two vertex indices `a b`, with `0 ≤ a, b < n`. The line is one undirected edge.

Rules:

- If an index is out of range, the program stops with an error message and exit code 2. The program does not write an output file.
- If a line has a syntax error, the program stops with an error message and exit code 2.
- Self-loops (`a = b`) and duplicate edges are permitted, and add nothing. The edges are a set, and `N_i` does not hold `v_i`
  (Turner et al. 2001, p. 109). Before v0.5.1 they changed the local measures (note 16).

A converter script (`tools/` in the original repository) changes the depthmapX connection export into this format.

## 4. Measures

For a vertex `v`:

- `R(v)` is the set of vertices that `v` can reach, including `v`.
- `k(v) = |R(v)|` is the node count of the component of `v`.
- `d(v, u)` is the smallest number of edges on a path from `v` to `u`.

| Name | Definition | Condition | Source |
|---|---|---|---|
| Node count `k` | `|R(v)|` | always | — |
| Total depth `TD` | `Σ_{u ∈ R(v)} d(v, u)` | always | Teklenburg et al. (1993), section 2.1 |
| Mean depth `MD` | `TD / (k − 1)` | `k ≥ 2` | Teklenburg et al. (1993), equation (1) |
| Mean shortest path length `L` | `TD / k` | `k ≥ 1` | Turner et al. (2001), page 114 (see note 1) |
| Relative asymmetry `RA` | `2 (MD − 1) / (k − 2)` | `k ≥ 3` | Teklenburg et al. (1993), equation (5) |
| Diamond value `D_k` | `2 [k (log2((k + 2) / 3) − 1) + 1] / ((k − 1)(k − 2))` | `k ≥ 3` | Teklenburg et al. (1993), equation (6), from Krüger (1989) |
| Real relative asymmetry `RRA` | `RA / D_k` | `k ≥ 3` | Teklenburg et al. (1993), equation (7) |
| Integration `[HH]` | `1 / RRA` | `k ≥ 3` and `RA > 0` | see note 2 |
| Neighbourhood size `k_i` (connectivity) | `|N_i|`, `N_i = {v_j : e_ij ∈ E}` (not `v_i` itself) | always | Turner et al. (2001), page 109 |
| Control `ctrl_i` | `Σ_{v_j ∈ N_i} 1 / k_j` (0 for no neighbour: the empty sum) | always | Hillier and Hanson (1984), as Turner (2004), p. 16, describes it (see note 4) |
| Step depth from a set `S` | `d(S, u) = min_{s ∈ S} d(s, u)`; unreached if no source reaches `u` | always | Turner (2004), section 3, p. 12 (see note 6) |
| Radius-limited `TD_r`, `k_r` | `TD` and `k` over the reached vertices with `d(v, u) ≤ r` | always | Turner (2004), p. 15 |
| Controllability `ctrlb_i` | `|{u : 1 ≤ d(v_i, u) ≤ 2}| / k_i` | `k_i ≥ 1` | Turner (2004), p. 16 (see note 5) |
| Clustering coefficient `C_i` | `|{e_jk : v_j, v_k ∈ N_i ∧ e_jk ∈ E}| / (k_i (k_i − 1))` | `k_i ≥ 2` | Turner et al. (2001), page 110 (see note 3) |

Note 1. Turner et al. (2001) write `L_i = (1/|V|) Σ_{v_j ∈ V} d_ij`. The sum includes `d_ii = 0`, and the divisor is `|V|`, not `|V| − 1`.
The paper does not tell what to do when the graph is not connected. enfilade uses the component of `v`: `|V|` becomes `k`.
Thus `L` and `MD` are different: `L = MD (k − 1) / k`. depthmapX shows `MD` as "Visual Mean Depth". It does not show `L`.

Note 2. Teklenburg et al. (1993) say: "low numbers [of RA and RRA] indicate high integration". The use of `1 / RRA` as the
integration value is the convention of depthmapX ("Visual Integration [HH]"). The two papers in section 6 do not state it.

Note 3. In the clustering coefficient, `e_jk` is an ordered pair: each line of sight between two neighbours counts
twice, once as `(j, k)` and once as `(k, j)`. The paper says that `C_i` "will tend to one" for a convex isovist, which is
true only with this count, since the divisor `k_i (k_i − 1)` counts ordered pairs. depthmapX ("Visual Clustering
Coefficient") agrees with this reading on every cell of the gallery plan, at grids 0.04 and 0.03.

Note 4. Hillier and Hanson (1984) was not read. Turner (2004) describes control in words: "each location is first
assigned an index of how much it can see, the reciprocal of its connectivity. Then, for each point, these indices are
summed for all the locations it can see." enfilade sums in double precision. depthmapX sums in single precision:
a single-precision sum reproduces its values within 5e-8, and the double sum differs from them by at most 1.2e-6
(gallery, grid 0.04) and 1.5e-6 (gallery, grid 0.03, 7643 cells).

Note 5. Controllability follows Turner (2004), p. 16: "the ratio of the total number of nodes up to radius 2 to the
connectivity (i.e., the total number of nodes at radius 1)". As in the connectivity, the node itself is not counted:
`ctrlb_i = |{u : 1 ≤ d(v_i, u) ≤ 2}| / k_i`. This is the owner's decision (2026-12-20). depthmapX ("Visual
Controllability") gives a different value: the reciprocal, connectivity divided by the number of nodes within radius 2
counting the node itself, and on 30 of the 4332 cells of the gallery plan one node fewer in that count. So enfilade
does not agree with depthmapX on this measure, on purpose. The primary source, Turner (2001b), was not read.

Note 6. Turner (2004) lets the user select "a point (or range of points)" and gives each location its number of visual
steps from the selection. The handbook does not write a formula; enfilade reads it as the distance to the nearest
selected point. depthmapX ("Visual Step Depth", mode STEPDEPTH) agrees with this reading on every cell of the gallery
plan, from three points.

Note 16. Version 0.5.1 corrects these faults of v0.5. For all other input the output is the same, byte for byte (`tests/`):
repeated edges and self-loops in an edge list; a seed point near a wall, which could start the fill on the other side
(section 4.2, rule 3); walls that cross away from their ends (section 4.5, rule 1); mirrored polylines, layout sheets,
polylines with no SEQEND and cut-off files (section 4.2, rule 1); and an axial seed outside the plan, which gave an empty table.

If a condition is not true, the output cell is empty. The program must not divide by zero.

### 4.1 Exact part and float part

`TD`, `k`, `MD`, `L` and `RA` are rational numbers. enfilade calculates them exactly:

- `MD = TD / (k − 1)`
- `L = TD / k`
- `RA = 2 (TD − (k − 1)) / ((k − 1)(k − 2))`

The proofs of the original apply to these exact values.

`D_k` contains a logarithm. Rattle cannot prove facts about the value of a logarithm.
Thus `D_k`, `RRA` and `Integration [HH]` are in a separate float layer.
For the float layer, Rattle proves only that no value is NaN.

## 4.2 From a plan to a graph (M3)

The crate `enfilade-plan` makes the visibility graph from a DXF plan, as Turner (2004, pp. 9–10) describes it:

1. **Walls.** The LINE, LWPOLYLINE and POLYLINE (with VERTEX) entities of the ENTITIES section are the walls. Other
   entities are counted and reported, not read. These rules apply to the DXF details:
   - A line or polyline on a layout sheet (paper space, group 67) is not a wall. It is reported.
   - A polyline with the extrusion direction (0, 0, −1) is mirrored: its x changes sign (the arbitrary axis algorithm of the
     DXF reference). A polyline with another direction than (0, 0, ±1), or a mesh, is reported and not read.
   - An arc in a polyline (a bulge, group 42) is read as the straight line between its ends, and reported. The handbook says
     that curves "are only approximated within Depthmap" (Turner 2004); depthmapX 0.10.0 reads a bulge in the same way.
   - A polyline with no SEQEND ends at the next entity. If the ENTITIES section has no ENDSEC, the file is cut off: this is an error.

   Coordinates are read exactly as integers in nano-units (10⁻⁹ of a
   drawing unit); a decimal with more than 9 places is rounded half away from zero. The magnitude of a coordinate must
   be below 2⁶² nano-units.
2. **Grid.** The centre of cell (i, j) is (i·g, j·g) for the grid spacing g. "Visibility is always assessed from the very
   centre of the grid square" (Turner 2004, p. 9). That the centres are at whole multiples of g is read from depthmapX's
   output (see note 7).
3. **Fill.** From the cell nearest to the seed point, "one grid square at a time, vertically, horizontally or
   diagonally", to each cell whose centre the current centre can see (Turner 2004, p. 9). If a wall is between the seed and
   the centre of that cell, the fill starts at the nearest centre that the seed sees among the 8 cells around it; if there is
   none, this is an error. (depthmapX starts at the nearest cell, also behind a wall.) If the fill goes to the edge of the
   grid, outside the plan, enfilade reports it.
4. **Graph.** An edge between each two filled cells whose centres see each other: the graph "connect[s] each point
   location to every other point location that it can currently see" (Turner 2004, p. 10).
5. **Sight.** p sees q if no wall meets the closed segment pq. A wall that only touches the segment, at an end or along
   it, blocks the sight (see note 7). The test uses exact integer orientation tests (i128).

6. **Merge links.** Each two linked cells "are considered one point. It takes zero visual (or, indeed, metric) steps to
   go between them. The merge is also purely for global analysis of the graph (including calculating step depths)" and
   "local measures ignore the VGA merge" (Turner 2004, p. 31). enfilade merges each group of linked cells into one vertex
   for the global measures and step depth, and uses the graph without merges for connectivity, clustering coefficient,
   control and controllability. A merged group counts once in the node count. The links come as a file of `x1 y1 x2 y2`
   lines, as depthmapX writes them; each point names the cell whose centre is nearest.
   If only one end of a link is in the filled space, the fill goes on from the centre of the other end, and the number of these new points is
   reported. The original refuses such a link. The new space must be closed: a link to the outside of the plan is an error.

Note 7. The handbook does not say where the grid starts or what happens when a line of sight just touches a wall. The two
rules above are the ones that give depthmapX 0.10.0's cells and edges exactly on the three test plans (gallery at grids
0.04 and 0.03, rect1x1 at grid 0.02). With the other rule for touching (only a proper crossing blocks), the fill of
rect1x1 goes out through its walls. With merge links, the global measures equal depthmapX's on gallery with the two links
of `gallery_connected.graph`, and with those two plus the two of `gallery_connected_merge_links.txt` (depthmapX's own
regression case).

## 4.3 Metric analysis and point moments

With `--metric`, the plan mode adds these columns (Turner 2004, pp. 10–11, 13–14 and 18). All lengths are exact
integers in nano-units, printed as exact decimals; each edge length is rounded once to the nearest nano-unit.

| Column | Definition |
|---|---|
| `metric_node_count` | the vertices that the vertex can reach, itself included (`k`) |
| `metric_mean_shortest_path_distance` | the mean, over the other `k − 1` reached vertices, of the shortest path length through the visibility graph, where each edge costs the distance between its points (Dijkstra) |
| `metric_mean_straight_line_distance` | the mean, over the other `k − 1` reached vertices, of the straight-line distance |
| `point_first_moment` | the sum of the distances to the visible points |
| `point_second_moment` | the sum of the squared distances to the visible points (exact, no square root) |

Note 8. The handbook says "the mean" of the distances "to each other location"; enfilade divides by `k − 1`.
depthmapX divides the straight-line sum by `k`; with that change, enfilade agrees with it within 2.3 × 10⁻⁶ on gallery.
The handbook calls the moments "isovist moment of inertia ... calculated using the points" and gives the formulas in an
appendix that the draft does not have; the sums above agree with depthmapX's "Point First Moment" and "Point Second
Moment" within 10⁻⁷ on every cell of gallery.

Note 9. enfilade's shortest paths equal an independent Dijkstra in Python within 10⁻⁹. depthmapX's "Metric Mean
Shortest-Path Distance" is larger by up to 0.4 % on gallery: its paths are not always the shortest. enfilade follows the
definition ("the shortest metric path").

## 4.4 Angular analysis

Turner (2000, CASA Working Paper 23, section 5) defines the **angular separation** of two points as "the least change in
absolute angle required to traverse from A to B", and the **total angular separation** of a point as
`T_i = Σ_j A(p_ij)` over "all other points", of which it is "sensible to take the mean". On the visibility graph, a path
is a chain of lines of sight; a turn from direction a to direction b costs `|b − a|` folded into [0°, 180°], with
90° = 1 (Turner 2004, p. 26); the first line of sight is free. enfilade gives two methods:

| Option | Method | Cost | Result |
|---|---|---|---|
| `--angular-exact` | search over directed edges (where one stands, which way one faces) | about the number of cells × the sum of the squared connectivities: 1.4 × 10¹² steps on gallery | the least total turn, as defined |
| `--angular` | each cell keeps only its best arrival and the direction of that arrival | about the cost of the metric analysis | a real path's turn, so never below the exact value |

Columns: `angular_node_count` (k), `angular_total_depth` (T_i), `angular_mean_depth` (T_i / (k − 1)).

Note 10. Measured difference of `--angular` from `--angular-exact` in the mean: on turns (all 656 cells) +0.01 % to +2.98 %,
median +0.96 %, Spearman rank correlation 0.9999, the most integrated 10 % of the cells the same; on gallery (40 sampled
cells) +0.18 % to +1.75 %, median +0.47 %. Times: turns 0.8 s against 230 s; gallery 29.5 s for `--angular`, about 2 hours
estimated for `--angular-exact`. depthmapX's "Angular Mean Depth" divides by `k` and agrees with neither method on every
cell; its algorithm is not documented. Merge links with angular analysis are not supported yet.

Not yet: the mean shortest-path angle and depthmapX's "Penn distance" (the handbook gives no formula, and the angle
depends on which of several shortest paths is taken), and isovist polygon measures.

## 4.5 Axial analysis

`enfilade axial PLAN_DXF SEED_X SEED_Y OUT_CSV [--radius R] [--geojson OUT]` makes the **all-line map** of the
open space around the seed and analyses it. Turner, Penn and Hillier (2005, section 2.2) state the rule of Penn et al. (1997):
an axial line joins two intervisible corners "in one of the following ways: (a) both intervisible vertices are convex; or
(b) one is convex and one is reflex, and the line joining the vertices can be and is extended through open space past the
reflex vertex; or (c) both are reflex, and the line joining the vertices can be and is extended through open space past
both vertices". The handbook (Turner 2004, p. 23) adds that the user clicks "in open space", and that a preprocessing stage
"tidies up any loose ends of lines".

enfilade applies the rule with exact integer geometry:

1. **Walls.** Each wall is split at each wall end that lies inside it, and where another wall crosses it. Overlapping pieces
   are kept once. A piece with an end that no other piece touches (a loose end) is taken away, again and again until there is
   none; the number of these pieces is reported.
2. **Corners and wedges.** At each corner, the walls divide the plane into wedges. A wedge of less than 180° is a convex
   corner of the open space; a line can pass a corner only if all its walls are on one side of the line.
3. **Corners in the space.** From the seed, enfilade finds the corners that it sees, then the corners that they see,
   and so on. A line of sight goes through open space: no wall crosses it or runs along it, and a corner on it has all its
   walls on one side.
4. **Lines.** For each two intervisible corners: past a corner that the line can pass, the line goes on until a wall stops
   it (it crosses the inside of a wall, or meets a corner that it cannot pass); at a convex corner it stops; at a reflex
   corner that it cannot pass, the pair gives no line. A line that two pairs give is kept once.
5. **Axial graph.** One vertex for each line, and an edge between two lines that meet (touching counts).

The measures are those of section 4 on the axial graph, and the same measures within radius R (default 3): `node_count_rR`,
`total_depth_rR`, `mean_depth_rR`, `ra_rR`, `rra_rR`, `integration_hh_rR` over the lines at depth R or less.

Note 11. The papers do not say how to treat a corner in the middle of a straight wall, a wall that overlaps another, or
two lines that only touch. The rules above (a 180° wedge is not convex; loose ends go; touching lines meet) are the ones that
give depthmapX 0.10.0's all-line map exactly: on gallery (seed 3, 5) the same 1874 lines, on rooms (seed 7.5, 7.5) the
same 97, on turns (seed 0.4, 0.25) the same 9; each line's ends agree within 10⁻⁵ and its connectivity is equal. Node
count, total depth, mean depth, RA, RRA, Integration [HH] and control, global and at radius 3, agree within 10⁻⁷
(depthmapX writes 8 digits). With a 180° wedge taken as convex, gallery gives 31 more lines than depthmapX; without
the removal of loose ends, 6 more.

Note 17. A crossing of two walls is a corner of the space, so the map does not depend on how the plan is drawn: a plus-shaped
block gives the same 16 lines as one outline and as two rectangles that overlap, as in depthmapX (`tests/`). A crossing is
kept exactly if its coordinates are whole nano-units (always so for horizontal and vertical walls with such coordinates).
Otherwise it is rounded to the nearest nano-unit; the walls there keep their drawn directions, and a pair of corners along one
drawn wall gives no line. A line that goes exactly through a rounded corner on its way can still be treated as passing beside it.

Note 12. The handbook says that for an open plan "Depthmap puts a margin around the system — a horizontal margin of 25% of the
original width and vertical margin of 25% of the original height is added". On a small open test plan, depthmapX 0.10.0 made
lines that do not fit this rule. enfilade does not guess: a line that no wall stops is an error, so the plan must be closed.

Hand-drawn axial maps: `enfilade axial-drawn AXIAL_DXF OUT_CSV [--radius R] [--geojson OUT]` reads each line of the DXF
as an axial line ("All the lines from visible line layers will be included in the axial map", Turner 2004, p. 21) and
joins two lines that meet (closed segments, exact on the nano-unit coordinates).

Note 13. On depthmapX's hand-drawn Barnsbury map (`barnsbury_extended1.dxf`, 1100 lines), 2195 of the 2204 connections are
the same as depthmapX's. The other 9 (5 only in enfilade, 4 only in depthmapX) are junctions where a line end misses or
crosses another line by less than 10⁻⁹ units; the coordinates are near 5 × 10⁵, where a double has a precision of about
10⁻¹⁰. depthmapX uses no tolerance either: on test lines it joins two lines only if they meet in its floating-point
arithmetic. enfilade does not add a tolerance.

**Fewest-line map** (`--fewest`). Turner, Penn and Hillier (2005) reduce the all-line map by **subset elimination**
(section 3.1): "to each connection set, add the line itself ... Remove any lines whose connections form a subset of or equal
to the connections for this line, and repeat until no more lines can be removed"; of two lines with equal sets, "we choose to
remove the shorter line". Section 3.2 then forbids the removal of a line "if it is vital either to surveil the whole space or
to complete a topological ring". enfilade applies:

1. **Subset elimination.** The connection set C_x of line x is x and the lines that meet it. Line x goes if C_x ⊆ C_y for a
   line y that is left. The lines are taken in order of length (of their rounded ends), the shortest first, in rounds until a
   round takes none away.
2. **Surveillance** (section 3.2.1): "at least one of the lines in its generation set G(p) must be crossed". For each corner p
   of the open space, G(p) is the set of all-line map lines through p. A line surveils p if it meets a line of G(p) (touching
   counts, as for the axial graph; a line of G(p) itself counts). Line x does not go if a corner would then have no line
   that surveils it.

Note 14. This is a literal reading, and it has these limits:

- **No topological-ring condition.** Section 3.2.2 builds "triangular axial partitions" from each point "for each pair of
  lines (and also axial stubs formed without reflex extensions)", and the text does not define them fully. enfilade does
  not apply this condition. The paper reports that on Gassin and Barnsbury "the topological-rings condition makes no
  difference to the lines obtained by subset reduction".
- **Not equal to depthmapX.** On gallery, enfilade keeps 41 lines. depthmapX 0.10.0 keeps 46 lines in its "Fewest-Line
  Map (Subsets)", read from its output file, and two of them have connectivity 1; subset elimination alone always removes
  such a line, so depthmapX protects it with a condition that the paper does not state exactly. On turns both keep 2 lines.
- **Order.** Without conditions, the paper shows that the graph is unique. With the surveillance condition, the order of
  removal can change the result; enfilade fixes the order (shortest first).
- **Lines, not only the graph.** When two lines have the same set and the same length, which one is kept is arbitrary, as
  the paper says. enfilade keeps the one that comes later in its own order.

**Choice** (columns `choice`, `choice_norm`). Turner (2007, section 3.3): "Betweenness, or choice as it is called in the space
syntax community, is calculated by generating shortest paths between all segments within the system ... and divide through
by the total number of possible journeys (Freeman, 1977)", with `B(x) = Σ_i Σ_j σ(i, x, j) / ((n − 1)(n − 2))`, i ≠ x ≠ j,
"where σ(i, x, j) = 1 if the shortest path from i to j passes through x and 0 otherwise". On the axial graph a shortest path
is one with the fewest steps. enfilade gives `choice` = the double sum (ordered pairs of lines that reach each other) and
`choice_norm` = `choice / ((n − 1)(n − 2))`, with n the number of lines.

Note 15. The formula assumes one shortest path for each pair. For two or more, Turner (2007, footnote 4) suggests to "choose
one or other of the paths at random, rather than split the flow between them" as an approximation. enfilade splits the
flow: each of the m shortest paths of a pair adds 1/m to the lines on it. This is Freeman's rule, and the expected value of a
uniform random choice; it gives one answer for each graph. A test against exact fractions in Python (σ(i, x)·σ(x, j)/σ(i, j)
for each x on a shortest path) agrees within 10⁻¹⁵ on rooms (97 lines) and on the gallery fewest-line map (41 lines).
depthmapX's "Choice" takes one path for each pair (its values are whole numbers). The totals agree (on rooms 4732 for both,
which is the sum of d(i, j) − 1 over the pairs), but where a graph has many equal paths the values per line do not: the
median difference is 31 % on the gallery all-line map and 11 % on the hand-drawn Barnsbury map, with Spearman rank
correlations 0.96 and 0.99. Freeman (1977) was not read; it is cited through Turner (2007).

Not in enfilade: radius-limited choice (no source defines which pairs it counts), and the length-weighted choice of
Turner (2007), which is a measure of segment maps (M6).

## 4.6 Game levels, and sight apart from movement

`enfilade level LEVEL_JSON OUT_CSV` is an addition of enfilade; the original does not have it. The README shows the file format and the columns. The rules:

1. **Two graphs on the same points.** Turner et al. (2001, p. 108) extend the analysis to "both visibility and permeability graphs"; a permeability graph is "the special
   case of a visibility graph constructed at floor level". Each barrier blocks sight, movement, or both. The sight graph uses the barriers that block sight, the
   movement graph those that block movement. If each barrier blocks both, the two graphs are equal.
2. **Points.** The fill of section 4.2, rule 3, stops only at barriers that block movement. So the points are the places that can be reached from the seed. Turner (2004, "Making the
   visibility graph") prepares the points of an eye-level analysis in the same way: with the obstacles to movement in place.
3. **Contact.** Rule 5 of section 4.2 applies to both graphs: a barrier blocks a line that only touches it.
4. **Tiles.** Tile (c, r) goes from `origin + (c, r) · cell_size` to `origin + (c + 1, r + 1) · cell_size`. The outside of the tiles blocks both. A side between two tiles is a
   barrier unless the two block the same; it blocks what one of the two tiles blocks. So an area of equal tiles acts by its outline, and two points in one cloud of
   smoke see each other. But smoke and a wall side by side are two areas: else one could see from the smoke into the wall and through it.
5. **Grid.** With `subdivide` n, the spacing is `cell_size / n`, and each tile has n × n points, the first at `origin + (spacing / 2, spacing / 2)`.
   `cell_size / (2n)` must have at most 9 decimal places; the error message gives the nearest size that has. Without `rows` the grid is the same, from `origin`.
6. **Seed.** A seed or an end of a merge link in a tile that blocks movement, or outside the tiles, is an error. The inside of a closed line of `barriers` is not known to be blocked.
7. **Numbers** are read from their decimal text into nano-units, as in a DXF file, not through floats.
8. **Measures.** Section 4 applies to each graph; the columns of the movement graph start with `move_`. The paths of `--metric` and `--angular` go along the movement graph.
   The point moments are sums over the visible points, so they use the sight graph.
9. **Counts.** `seen_not_walked` is `|N_s \ N_m|` and `walked_not_seen` is `|N_m \ N_s|`, where `N_s` and `N_m` are the neighbours of the point in the two graphs.

Not from a source: barriers that block only sight (at floor level they would block the permeability graph too), and the two counts of rule 9.

The command was compared with an independent program that uses fractions and tests each side of each tile: 282 random levels, with the same points,
`node_count`, `total_depth`, `connectivity`, `clustering_coefficient`, `step_depth` and counts in both graphs. 70 of these, with walls only, were also drawn as DXF: all columns of
`plan` were the same, `--metric` and `--angular` included.

## 4.7 Points and links

A file with the format `enfilade-links` holds the points and the two graphs of section 4.6. Another program worked them out, in 2D or 3D. The command is `enfilade level`; the
`format` in the file tells which format it is. No part of this format belongs to one game engine.

Rules for the program that writes the file:

1. **Points** are places where one can stand, at equal distances, in the units of the level. z is the height. If the height is y in the engine, write `[x, z, y]`. The
   measures do not depend on the handedness of the axes.
2. **Sight.** `[p, q]` is a link if nothing blocks the line from the eyes at p to the eyes at q, with the same eye height at all points. Then sight goes both ways.
3. **Movement.** `[p, q]` is a link if a straight walk, seen from above, from p to q stays on walkable ground and arrives at q. Test all pairs. If only points side by side are linked, the depth
   counts cells and not turns, and the measures of the two graphs cannot be compared.
4. Both tests use the same points.

What enfilade does:

5. The order of the links, a link given twice or in both directions, and a link from a point to itself have no effect. The links are sorted first, because the order of the
   neighbours has an effect on the last bits of `control`.
6. All points of the file are in the output, in the same order. A point that others cannot reach has its own component (section 4).
7. An error with its place: a number of a point that is not there, two points at the same place, points in 2D and 3D in one file, an unknown name.
8. `--metric` uses the distance in 3D. `--angular` needs points in 2D: the sources define a turn on the plane. `--seed` and `--merge` are errors: the file has all links already.

Sources: Varoudis and Psarra (2014) apply visibility graphs to 3D, with directed edges to places that cannot be reached; this format has only the points that one can stand on and
links in both directions. That the measures of section 4 apply to such a graph follows from their definitions, which use the graph alone. For `--metric`, the use of the distance in 3D
is a choice of enfilade: the handbook has plans only.

Test: 364 random levels of section 4.6 were also given as points and links, with the links in random order and partly twice. The CSV files were the same, byte for byte, with
`--sources`, `--metric` and `--angular`. For 3D there is no other program to compare with; the distances were checked by hand (`tests/run.py`).

Size: 5000 points with 2.9 million links (a file of 33 MB) took 10 s with `--metric` on 4 processor cores.

## 5. Contracts to prove

| ID | Claim |
|---|---|
| C1 | The program does not panic and always stops (`#[total]` where possible). |
| C2 | The depth array is the breadth-first distance: `depth[u] = d(v, u)` for each reachable `u`, and "unreachable" for all other `u`. |
| C3 | `TD(v)` is the sum of the depths of the reachable vertices. `k(v)` is their count. |
| C4 | Each division has a non-zero divisor. Cells for which the condition in section 4 is false are empty. |
| C5 | An input with an out-of-range index or a syntax error gives an error. It does not give a partial output. |

The state of each claim in the original is in its [VERIFICATION.md](https://github.com/ReuHomi/spacedepth/blob/main/docs/VERIFICATION.md).
In this port the claims are tested, not proved.

## 6. Sources

Added for M2: Turner, A. (2004) *Depthmap 4 — A Researcher's Handbook*, Bartlett School of Graduate Studies, UCL (draft without appendices; UCL Discovery eprint 2651). Read.


Primary sources, read for this specification:

- Turner, A., Doxa, M., O'Sullivan, D. and Penn, A. (2001). From isovists to visibility graphs: a methodology for the analysis of architectural space. *Environment and Planning B: Planning and Design*, 28(1), 103–121. doi:10.1068/b2684. Open-access copy: UCL Discovery, eprint 160. (The visibility graph; neighbourhood size; clustering coefficient; mean shortest path length.)
- Teklenburg, J. A. F., Timmermans, H. J. P. and van Wagenberg, A. F. (1993). Space syntax: standardised integration measures and some simulations. *Environment and Planning B: Planning and Design*, 20(3), 347–357. doi:10.1068/b200347. Open-access copy: TU/e research portal. (Total depth, mean depth, RA, D_L, RRA.)

Sources that these papers cite, not read directly:

- Hillier, B. and Hanson, J. (1984). *The Social Logic of Space*. Cambridge University Press. (RA and RRA come from this book.)
- Krüger, M. J. T. (1989). On node and axial grid maps, distance measures and related topics. Paper for the European Conference on the Representation and Management of Urban Change, Cambridge. (The closed formula for D_L.)

Status of the formulas:

- All formulas in section 4 are checked against the two primary sources (2026-12-19).
- The TU/e copy of Teklenburg et al. (1993) does not contain pages 354–355. These pages define the integration score `I` (equation 14), which depthmapX shows as "Visual Integration [Tekl]". Thus `I` is not in enfilade.
- Test result (2026-12-19): the Python reference (`reference/spacedepth_ref.py` in the original repository) agrees with depthmapX 0.10.0 on `testdata/gallery.dxf` (grid 0.04, no links, 4332 vertices). Node count: equal. Mean depth and Integration [HH]: maximum relative error 7e-8. depthmapX stores these values as 32-bit floats.
