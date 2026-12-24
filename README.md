# enfilade

*Space syntax for floor plans and game levels, in Rust.*

enfilade measures the space of a plan or a level: how deep or shallow each place is, seen from all the other places, how much each place sees, and how
far away the others are in steps, in metres and in turns. It does visibility graph analysis (VGA) and axial analysis, and writes CSV and GeoJSON.
In a game level, an obstacle can block sight, movement, or both, and enfilade measures **what you can see** apart from **where you can go**.

*Enfilade*: rooms with their doors in one line, so that one sees through all of them.

- **From the papers.** Each measure comes from a published paper that was read for this project; [docs/SPEC.md](docs/SPEC.md) gives its source. The few plain
  counts and rules that enfilade adds are [marked as such](#sight-and-movement).
- **No game engine inside.** Levels come in two plain JSON formats: [tiles and lines](#level-files) in 2D, or [points and links](#points-and-links-any-engine-2d-or-3d) in 2D and 3D,
  which any engine or script can write.
- **Exact geometry.** Coordinates are integers. No line of sight that enfilade works out depends on rounding.
- **The same output each time,** for any number of threads.

This is a port of [spacedepth](https://github.com/ReuHomi/spacedepth), which is written in Rattle with a proved core. For the same plan the output is the
same ([docs/PORT.md](docs/PORT.md)). **The proofs of the original do not cover this code;** it is checked by tests.

[Quick start](#quick-start) · [Commands](#commands) · [Level files](#level-files) · [Points and links](#points-and-links-any-engine-2d-or-3d) · [The measures](#the-measures) · [Sight and movement](#sight-and-movement) ·
[Data types](#data-types) · [Design](#design) · [Limits](#limits) · [한국어](#한국어) ([README.ko.md](README.ko.md))

![What one sees and where one can walk from one point of a level](docs/level_links.svg)

*[`examples/level.json`](examples/level.json), from the black dot. The waves are a pool: one sees across it, but does not walk across it. The stripes are a curtain:
one walks through it, but does not see through it. enfilade looks at each point of the level in this way, and measures both.*

![Integration of the visibility graph and of the permeability graph](docs/level_integration.svg)

*Integration of each point, dark = most integrated. The far side of the pool is one of the places that are easiest to see, and one of the harder ones to get to.
The curtain makes a short way between a room and the hall that is on the right map only.*

| Visibility graph analysis | Axial analysis |
|---|---|
| ![Integration of each cell of the example plan](docs/floor_vga.svg) | ![The fewest-line map of the example plan](docs/floor_axial.svg) |

*[`examples/floor.dxf`](examples/floor.dxf): Integration [HH] of each cell, and of the lines of the fewest-line map. Here bright = most integrated.*

## Quick start

```sh
cargo build --release        # needs Rust 1.88 and a C compiler (for core-math)

# A game level: level file, output
target/release/enfilade level examples/level.json level.csv --geojson level.geojson

# A plan: DXF file, grid spacing, a point in the open space, output
target/release/enfilade plan examples/floor.dxf 0.25 10 6 cells.csv --geojson cells.geojson

# Axial analysis: DXF file, a point in the open space, output
target/release/enfilade axial examples/floor.dxf 10 6 lines.csv --fewest --geojson lines.geojson

# Figures like the ones above
python3 examples/level_figure.py level.csv examples/level.json integration_hh,move_integration_hh level.svg
python3 examples/svg_map.py cells.geojson examples/floor.dxf integration_hh cells.svg
```

## Commands

| Command | Input | One output row for each |
|---|---|---|
| `enfilade level LEVEL.json OUT.csv` | a level: tiles and lines, or points and links | point that can be reached from the seed; or each point of the file |
| `enfilade plan PLAN.dxf SPACING X Y OUT.csv` | a plan, the spacing of the grid, a seed point | grid cell that the seed's space holds |
| `enfilade axial PLAN.dxf X Y OUT.csv` | a closed plan, a seed point | line of the all-line map |
| `enfilade axial-drawn MAP.dxf OUT.csv` | a hand-drawn axial map | line of the drawing |
| `enfilade EDGES.txt OUT.csv` | the vertex count, then one edge `a b` on each line | vertex |

| Option | Commands | Meaning |
|---|---|---|
| `--seed X Y` | `level` | start here, not at the seed in the file (not for points and links) |
| `--sources A,B,...` | `level`, `plan`, edges | add the step depth from the nearest of these vertices (numbers in the column `index`) |
| `--metric` | `level`, `plan` | add shortest metric paths, straight-line distances and point moments (not with `--merge`) |
| `--angular`, `--angular-exact` | `level`, `plan` | add the least total turn: a fast approximation, or exactly as defined (slow) (2D only, not with `--merge`) |
| `--merge LINKS.txt` | `level`, `plan` | merge pairs of cells, for example stairs between floors that are drawn side by side: lines of `x1 y1 x2 y2`. The space at the other end is analysed too |
| `--fewest` | `axial` | reduce the all-line map to the fewest-line map |
| `--radius R` | `axial`, `axial-drawn` | the radius of the local columns (default 3) |
| `--geojson OUT` | all but edges | also write the cells or lines with their measures |

A measure that is not defined for a vertex is an empty cell. The exit status is 0 for success, 2 for bad input and 1 for other errors.
Each message is on the standard error and has one form: `enfilade: error: PLACE: PROBLEM` or `enfilade: note: PLACE: PROBLEM`, and sometimes a line `enfilade: help: ...` after it.

## Level files

```json
{
  "format": "enfilade-level",
  "version": 1,
  "cell_size": 1,
  "kinds": {
    "#": { "sight": "block", "movement": "block" },
    "~": { "sight": "open",  "movement": "block" },
    "%": { "sight": "block", "movement": "open" }
  },
  "rows": [
    "..%..",
    ".~~~.",
    "....."
  ],
  "barriers": [
    { "kind": "#", "points": [[1, 2], [1, 3]] }
  ],
  "seed": [0.5, 0.5]
}
```

| Key | Meaning |
|---|---|
| `cell_size` | the side of a tile, in at most 9 decimal places. Write `0.1`, not the `0.10000000149` that a 32-bit float can become |
| `kinds` | what each kind of obstacle blocks. `.` is always open and needs no entry |
| `rows` | the tiles, one character each. Tile `c` of row `r` starts at `origin + (c, r) · cell_size`. Outside the tiles, everything is blocked |
| `barriers` | lines through `points`; `"closed": true` joins the last point to the first |
| `seed` | a point where one can stand. The analysis covers all that can be reached from it |
| `subdivide` | n × n points in each tile (default 1: one point, at the centre) |
| `origin` | the corner of the first tile (default `[0, 0]`) |

A level has `rows`, `barriers`, or both. A name that the format does not know, or a key that is there twice, is an error; nothing is guessed. Rules: [docs/SPEC.md, section 4.6](docs/SPEC.md).

## Points and links (any engine, 2D or 3D)

The other format gives the points and the links between them. The program that knows the level works them out: a game engine with its own ray casts and
walkable ground, or a script. enfilade then needs to know nothing of the engine, and stairs, slopes and floors above each other are no special case.

![Integration of a hall with a ramp up to a gallery](docs/two_floors.svg)

*[`examples/two_floors.json`](examples/two_floors.json): a hall, a ramp and a gallery above the hall, drawn apart. Dark = most integrated. The middle of the hall
and the ramp are the easiest places to see; the foot of the ramp is the easiest to get to; the gallery is far for walking.*

```json
{
  "format": "enfilade-links",
  "version": 1,
  "points": [[0, 0, 0], [4, 0, 0], [4, 0, 3]],
  "sight": [[0, 1], [0, 2]],
  "movement": [[0, 1]]
}
```

| Key | Meaning |
|---|---|
| `points` | `[x, y]` or `[x, y, z]`, the same for all; z is the height. The first point has the number 0 |
| `sight` | pairs of points that see each other |
| `movement` | pairs of points with a **straight way** between them: one can walk from one to the other without a turn |

An exporter needs only two tests, as in [`examples/make_two_floors.py`](examples/make_two_floors.py):

```
points = places on the walkable ground, at equal distances
for each pair p, q:
    if a ray from the eyes at p to the eyes at q hits nothing:  add [p, q] to sight
    if a straight walk from p to q stays on walkable ground:    add [p, q] to movement
```

Test **all** pairs, not only points side by side: a step of depth is one line of sight or one straight walk, not one cell. The number of pairs goes up with the square of the
number of points: 5000 points have 12.5 million pairs. Rules: [docs/SPEC.md, section 4.7](docs/SPEC.md).

## The measures

For a vertex $v$ (a cell, a point or an axial line), let $d(v, u)$ be the least number of edges on a path from $v$ to $u$, and $R(v)$ the set of vertices
that $v$ can reach, $v$ included.

**Depth**: Teklenburg et al. (1993), equations (1) to (7); Turner et al. (2001), p. 114 for $L$

$$k = |R(v)| \qquad TD = \sum_{u \in R(v)} d(v, u) \qquad MD = \frac{TD}{k - 1} \qquad L = \frac{TD}{k}$$

$$RA = \frac{2\,(MD - 1)}{k - 2} \qquad D_k = \frac{2\left\lbrace k\left[\log_2\left(\frac{k+2}{3}\right) - 1\right] + 1\right\rbrace}{(k-1)(k-2)} \qquad
RRA = \frac{RA}{D_k} \qquad \text{Integration [HH]} = \frac{1}{RRA}$$

$RA$ goes from 0 (the vertex sees all others) to 1 (the vertices form one line that starts at $v$). $D_k$ takes away most of the effect of the size $k$. A larger
integration means a place that is nearer to all others.

**Local measures**: Turner et al. (2001), pp. 109–110; Turner (2004), p. 16. $N_i$ is the set of neighbours of $v_i$, and $k_i = |N_i|$ the connectivity.

$$C_i = \frac{\lvert\lbrace (j, l) : v_j, v_l \in N_i,\ e_{jl} \in E \rbrace\rvert}{k_i (k_i - 1)} \qquad
\text{control}_i = \sum_{v_j \in N_i} \frac{1}{k_j} \qquad
\text{controllability}_i = \frac{\lvert\lbrace u : 1 \le d(v_i, u) \le 2 \rbrace\rvert}{k_i}$$

**Step depth** from a set $S$: Turner (2004), p. 12

$$d(S, u) = \min_{s \in S} d(s, u)$$

**Metric measures**: Turner (2004), pp. 13–14 and 18. $\delta(v, u)$ is the length of the shortest path along the edges.

$$\text{mean shortest path} = \frac{1}{k-1} \sum_{u \ne v} \delta(v, u) \qquad
\text{first moment} = \sum_{u \in N_v} \lVert p_v - p_u \rVert \qquad \text{second moment} = \sum_{u \in N_v} \lVert p_v - p_u \rVert^2$$

**Angular measures**: Turner (2000), section 5; Turner (2004), p. 26. A turn by the angle $\theta$ costs $\theta / 90^\circ$; $A(v, u)$ is the least total turn from $v$ to $u$.

$$T_v = \sum_{u \ne v} A(v, u) \qquad \text{angular mean depth} = \frac{T_v}{k - 1}$$

**Choice** of an axial line: Turner (2007). $\sigma(i, x, j)$ is the share of the shortest paths from $i$ to $j$ that go through $x$.

$$\text{choice}(x) = \sum_{i}\sum_{j} \sigma(i, x, j) \qquad \text{choice}_{norm}(x) = \frac{\text{choice}(x)}{(n-1)(n-2)} \qquad i \ne x \ne j$$

[docs/SPEC.md](docs/SPEC.md) gives the conditions of each measure, the rules of the axial map, and the known differences from depthmapX.

## Sight and movement

Turner et al. (2001, p. 108) make two graphs of one space: a *visibility graph* ("what you can see") and a *permeability graph* ("where you can go"). Let $V$ be
the points that can be reached from the seed, $B_s$ the barriers that block sight and $B_m$ those that block movement:

$$E_s = \lbrace \lbrace p, q \rbrace : \overline{pq} \cap b = \emptyset \ \text{ for all } b \in B_s \rbrace \qquad
E_m = \lbrace \lbrace p, q \rbrace : \overline{pq} \cap b = \emptyset \ \text{ for all } b \in B_m \rbrace$$

An edge of $E_m$ is a straight way with nothing in it. A line that only touches a barrier is blocked, so no way cuts the corner of a wall.

| Obstacle | Sight | Movement |
|---|---|---|
| wall | blocks | blocks |
| window, water, pit, low cover | open | blocks |
| smoke, curtain, tall grass | blocks | open |

| Columns of `level` | Graph |
|---|---|
| `connectivity`, `mean_depth`, `integration_hh`, … | sight, $(V, E_s)$ |
| `move_connectivity`, `move_mean_depth`, `move_integration_hh`, … | movement, $(V, E_m)$ |
| `metric_…`, `angular_…` | movement: a path must be one that can be walked |
| `point_first_moment`, `point_second_moment` | sight |

Two counts compare the graphs, with $N^s$ and $N^m$ the neighbours of a point in each:

$$\text{seen not walked}_i = |N^s_i \setminus N^m_i| \qquad \text{walked not seen}_i = |N^m_i \setminus N^s_i|$$

![The two counts on the example level](docs/level_counts.svg)

**Added by enfilade, not from a paper:** these two counts, and obstacles that block only sight. No source here tests what the counts mean for players.

By hand, for a level of 3 × 3 tiles where only the middle one is not open:

| Middle tile | Point | `connectivity` | `move_connectivity` | `seen_not_walked` | `walked_not_seen` |
|---|---|---|---|---|---|
| pillar `#` | corner | 4 | 4 | 0 | 0 |
| | middle of a side | 2 | 2 | 0 | 0 |
| pool `~` | corner | 7 | 4 | 3 | 0 |
| | middle of a side | 7 | 2 | 5 | 0 |
| curtain `%` | corner | 4 | 8 | 0 | 4 |
| | middle of a side | 2 | 8 | 0 | 6 |
| | inside the curtain | 0 | 8 | 0 | 8 |

## Data types

| Type | Crate | Contents | Always true |
|---|---|---|---|
| `Graph` | `enfilade` | neighbours in compressed sparse rows: `offsets: Vec<usize>`, `targets: Vec<u32>` | each target is a vertex; no edge is repeated or joins a vertex to itself |
| `VertexMeasures` | `enfilade` | `global` and `within` (`DepthMeasures`), `local` (`LocalMeasures`) | a measure that is not defined is `None`, never NaN |
| `Point`, `Point3`, `Segment` | `enfilade-plan` | coordinates as `i64` in nano-units ($10^{-9}$ of a unit) | below $2^{62}$, so each exact test fits in an `i128` |
| `Blocks`, `Barrier` | `enfilade-plan` | `{ sight: bool, movement: bool }`; a segment with its `Blocks` | |
| `Grid` | `enfilade-plan` | cell centres at `origin + (i, j) · spacing` | at most 65536 × 65536 cells |
| `VisibilityMap` | `enfilade-plan` | `points`, the graph `sight()`, and the graph `movement()` | vertex `v` of both graphs is `points[v]` |
| `AllLines`, `AxialMap` | `enfilade-plan` | the all-line map; lines and their graph | |
| `Level` | `enfilade-level` | tiles and lines: barriers, spacing, grid origin, seed | |
| `LinkedPoints` | `enfilade-level` | points and links: `points`, the graphs `sight` and `movement` | no two points are at the same place |
| `LevelFile` | `enfilade-level` | one of the two, as the file says | |

```rust
use enfilade::Graph;

let graph = Graph::from_edges(4, &[0, 1, 1, 2, 2, 3])?;   // a path of 4 vertices
let rows = graph.analyse(&[]);                            // one VertexMeasures for each vertex
assert_eq!(rows[0].global.total_depth, 6);                // 1 + 2 + 3
assert_eq!(rows[0].global.relative_asymmetry, Some(1.0)); // the end of a line: as deep as can be
```

```rust
use enfilade_level::Level;

let level = Level::from_json(&std::fs::read("examples/level.json")?)?;
let map = level.map(None, &[])?;                          // from the seed in the file, with no merge links
let (seen, reached) = (map.sight().analyse(&[]), map.movement().analyse(&[]));
```

## Design

```
enfilade-cli                 arguments, files, tables (CSV, GeoJSON), messages
   |            \
   |         enfilade-level  level files -> barriers, or -> graphs
   |            /
enfilade-plan                barriers or walls -> points and lines -> graphs (2D, exact integers)
   |
enfilade                     graphs -> measures (no geometry, no files)
```

1. **Engines stay outside.** No crate depends on a game engine, and none will. An exporter for an engine is a program of its own that writes one of the JSON
   formats; a new engine needs no change here.
2. **A space becomes a graph, and only then is it measured.** The crate `enfilade` knows nothing of plans. A new kind of space (3D, a hexagonal grid) needs only the
   test "does u see v" for `Graph::from_links`; the crate documentation has a 3D example.
3. **Exact where it decides, floats only at the end.** Whether a line is blocked is an integer test. Depths and counts are integers. Only the last division and the
   logarithm are floats.
4. **Checked once.** A `Graph` or a `Point` with bad contents cannot be made, so the code that uses it does not check again.
5. **The output does not depend on the machine's threads.** Floats are added in vertex order; `atan2` and `log2` are correctly rounded (`core-math`).

[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) lists the modules and says where to extend them.

```sh
cargo test --release --workspace   # the tests of the library
python3 tests/run.py               # the tests of the program, from input file to output file
```

## Limits

- **enfilade works out sight and movement in 2D only.** For 3D, the program that writes the points and links does, and the result is as good as its tests.
- **Each link goes both ways.** A drop that one cannot climb again is not possible yet.
- **A place that is seen but can never be reached** (an island in lava) is not a point of a level of tiles and lines, so no column counts it.
- **A character is a point** in a level of tiles and lines. It goes through each gap that a point goes through.
- **There is no exporter for an engine yet,** and Tiled and LDtk files are not read. The plan: [docs/design/LEVELS.md](docs/design/LEVELS.md).
- **Axial analysis** reads only DXF, and the plan must be closed. Arcs are read as straight lines.
- **It measures space, not people.** The papers report correlations with how people use buildings and streets, not with how players use levels.

## 한국어

전체 한국어 문서는 [README.ko.md](README.ko.md)에서 확인할 수 있습니다.

건물 평면(DXF)과 게임 레벨(JSON)을 읽어 공간 구조를 측정하는 공간구문론(space syntax) 분석 도구입니다. 앙필라드(enfilade)는 여러 방의 문을 일직선으로 배치해 한눈에 꿰뚫어 볼 수 있게 하는 건축 기법입니다. Rattle로 작성된 [spacedepth](https://github.com/ReuHomi/spacedepth)를 Rust로 이식하고 게임 레벨 분석 기능을 추가했습니다. 같은 평면에 대한 출력은 원본과 같습니다. 다만 원본의 증명은 이 코드에 적용되지 않으며, 동작은 테스트로 검증합니다.

**시선과 이동을 따로 측정합니다.** 장애물마다 시선을 막을지, 이동을 막을지 각각 지정할 수 있습니다. 연못은 건너편이 보이지만 걸어서 건널 수 없고, 커튼은 지나갈 수 있지만 너머가 보이지 않습니다. 같은 점들을 기준으로 '보이는 곳' 그래프와 '갈 수 있는 곳' 그래프를 각각 만들어 동일한 지표를 계산합니다.

| 열 | 뜻 |
|---|---|
| `integration_hh` | 통합도(시선): 클수록 어디서나 잘 보이는 곳 |
| `move_integration_hh` | 통합도(이동): 클수록 어디서나 가기 쉬운 곳 |
| `mean_depth`, `move_mean_depth` | 각각 다른 곳까지 평균 몇 번 꺾어야 보이는지(시선), 갈 수 있는지(이동) |
| `seen_not_walked` | 보이지만 곧장 걸어갈 수 없는 점의 수 |
| `walked_not_seen` | 곧장 걸어갈 수 있지만 보이지 않는 점의 수 |

마지막 두 열과 시선만 막는 장애물은 논문에 없는, enfilade에서 자체적으로 추가한 요소입니다. 나머지 수식의 출처는 [명세](docs/SPEC.md)에 있습니다.

**특정 게임 엔진에 종속되지 않습니다.** 3D 레벨은 엔진이나 스크립트가 '점과 연결' 형식의 파일로 넘겨주면 됩니다. 점마다 위치와 높이를 적고, 서로 보이는 쌍과 곧장 걸어갈 수 있는 쌍을 기록하면 됩니다. 여러 층이나 경사로도 별도의 예외 처리 없이 그대로 다룰 수 있습니다. 자세한 형식은 [Points and links](#points-and-links-any-engine-2d-or-3d)에 있습니다.

**사용법.** 실행 명령은 [Quick start](#quick-start)에서, 레벨 파일 작성법은 [Level files](#level-files)에서 확인할 수 있습니다. 문자 하나가 타일 하나에 대응하며, `kinds`에서 각 문자가 무엇을 막는지 지정합니다.

**알아둘 점**

- 타일과 선으로 구성된 레벨은 2D만 지원합니다. 용암 속 섬처럼 도달할 수 없는 곳은 계산에서 제외됩니다.
- 모든 연결은 양방향입니다. 뛰어내리기처럼 한쪽으로만 이동할 수 있는 길은 아직 지원하지 않습니다.
- 게임 엔진용 내보내기 도구는 아직 없으며, Tiled와 LDtk 파일도 지원하지 않습니다. 관련 계획은 [설계서](docs/design/LEVELS.md)에 있습니다.
- 플레이어의 행동을 예측하는 도구가 아니라 공간 구조를 측정하는 도구입니다.

## References

- Turner, A., Doxa, M., O'Sullivan, D. and Penn, A. (2001). From isovists to visibility graphs: a methodology for the analysis of architectural space.
  *Environment and Planning B*, 28(1), 103–121. [doi:10.1068/b2684](https://doi.org/10.1068/b2684)
- Teklenburg, J. A. F., Timmermans, H. J. P. and van Wagenberg, A. F. (1993). Space syntax: standardised integration measures and some simulations.
  *Environment and Planning B*, 20(3), 347–357. [doi:10.1068/b200347](https://doi.org/10.1068/b200347)
- Turner, A. (2004). *Depthmap 4 — A Researcher's Handbook*. UCL, London. [UCL Discovery](https://discovery.ucl.ac.uk/id/eprint/2651/)
- Turner, A. (2000). Angular analysis: a method for the quantification of space. CASA Working Paper 23, UCL, London.
- Turner, A., Penn, A. and Hillier, B. (2005). An algorithmic definition of the axial map. *Environment and Planning B*, 32(3), 425–444.
  [doi:10.1068/b31097](https://doi.org/10.1068/b31097)
- Turner, A. (2007). From axial to road-centre lines: a new representation for space syntax and a new model of route choice for transport network analysis.
  *Environment and Planning B*, 34(3), 539–555. [doi:10.1068/b32067](https://doi.org/10.1068/b32067)

$RA$, $RRA$ and $D_k$ come from Hillier and Hanson (1984) and Krüger (1989), cited here through Teklenburg et al.

## License

Copyright 2026 ReuHomi. Licensed under the [Apache License 2.0](LICENSE).
