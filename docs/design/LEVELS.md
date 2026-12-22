# Design: game levels, and sight apart from movement

Status: **steps 1 to 3 of section 6 are done** (2026-12-22); [SPEC.md](../SPEC.md), sections 4.6 and 4.7, have the final rules. The other steps are proposals. This document uses ASD-STE100 Simplified Technical English where possible.

## 1. Aim

1. Read game levels, not only DXF plans.
2. Let each obstacle block sight, movement, or both.
3. Input that enfilade reads now gives the same output, byte for byte.

Not in the first two steps: 3D, plug-ins for engines, one-way links, the width of a character.

## 2. Sources

| Rule | Source |
|---|---|
| Two graphs on one set of points: a visibility graph at eye level and a **permeability graph**, "the special case of a visibility graph constructed at floor level". Visibility is "what you can see", permeability "where you can go" | Turner et al. (2001), p. 108 (with a quotation from Hanson 1999) |
| The points cover "all accessible areas". An edge across a pool is in the visibility graph and not in the permeability graph | Turner et al. (2001), pp. 115–116 (Barcelona Pavilion) |
| The points of the eye-level analysis are prepared as for the knee-level one: the obstacles to movement bound the fill, and are hidden before the eye-level graph is made | Turner (2004), section "Making the visibility graph" |
| All measures of `SPEC.md` apply to both graphs | Turner et al. (2001) show path length on both |

Two points go further than these sources. The program must say so in its documentation:

- **An obstacle that blocks only sight** (smoke, a curtain, tall grass). At floor level it would block the permeability graph too. Here it does not.
- **Counts that compare the two graphs** (section 5). They are plain counts, not measures from a paper.

## 3. Model

```
Blocks   { sight: bool, movement: bool }
Barrier  { segment, blocks }
Level    { barriers, grid, seed }
```

| Example | Sight | Movement |
|---|---|---|
| wall | blocks | blocks |
| window, water, pit, low cover | open | blocks |
| smoke, curtain, tall grass | blocks | open |

1. **Points.** The flood fill of `SPEC.md` 4.2 goes from the seed; only barriers that block movement stop it. So each point can be reached on foot.
2. **Sight graph.** An edge between two points if no barrier that blocks sight meets the line between them.
3. **Movement graph.** The same, with the barriers that block movement.
4. The present rule stays: a barrier blocks a line that only touches it. Thus a move between two tiles does not cut the corner of a blocked tile
   (checked with the present program on a plan with 3 × 3 tiles).

If all barriers block both, the two graphs are equal, and are the graph of today.

| Analysis | Graph |
|---|---|
| the present columns, step depth | sight |
| the same measures with the prefix `move_` | movement |
| `--metric`, `--angular` | movement: a path must be one that can be walked. (For a DXF plan the two graphs are equal, so nothing changes) |
| `axial` (not done) | `--by sight` (default) or `--by movement`. The sources that we have do not tell which barriers bound an axial line when the two differ |

**Limit.** A place that can be seen and never reached (an island in a lava pool) is not a point, so this stage does not find it. Varoudis and Psarra (2014)
give such places a vertex with directed edges. That needs a directed graph; it is a later stage.

## 4. Files

All formats become a `Level`. The reader is a new crate, `enfilade-level`, so that `enfilade-plan` keeps no dependency on JSON.

### 4.1 The neutral format

Engines and tools write this one. It has tiles, lines, or both.

```json
{
  "format": "enfilade-level",
  "version": 1,
  "cell_size": 1,
  "origin": [0, 0],
  "kinds": {
    "#": { "sight": "block", "movement": "block" },
    "~": { "sight": "open",  "movement": "block" },
    "%": { "sight": "block", "movement": "open" }
  },
  "rows": [
    "########",
    "#..~...#",
    "#..~.%.#",
    "#......#",
    "########"
  ],
  "barriers": [
    { "kind": "#", "points": [[2, 1], [2, 3]], "closed": false }
  ],
  "seed": [1.5, 1.5]
}
```

Rules:

1. `rows[r][c]` is the tile from `origin + (c, r) · cell_size` to `origin + (c + 1, r + 1) · cell_size`. So y goes down if the picture is read from the top,
   as in tile editors. The measures do not depend on this. `.` is open for both; it is the only kind that needs no entry.
2. The outside of the tiles blocks both.
3. A tile becomes barriers on its sides. A side between two tiles that block the same (sight and movement alike) is left out, so an area of equal tiles acts by its outline.
4. The points are at the centres of the tiles. `"subdivide": n` makes n × n points in each tile.
5. A character with no entry in `kinds`, rows of different length, or an unknown `version` is an error with its place. Nothing is guessed.
6. Numbers are read as decimal text into nano-units, as in DXF, not through floats.

### 4.2 Tile editors

| Format | Read | Kind of a tile |
|---|---|---|
| Tiled, JSON (`.tmj`, `.json`) | tile layers as arrays; polygons and rectangles of object layers. Not read at first, with an error that says which setting to change: compressed data, infinite, hexagonal and isometric maps | the boolean tile properties `blocks_sight` and `blocks_movement` |
| LDtk | one IntGrid layer (`intGridCsv`), one level at a time | a table `--kinds FILE` from IntGrid value to kind |
| DXF | as now | `--sight-only LAYER`, `--movement-only LAYER`. The handbook also separates the obstacles by layer |

A Tiled tile without the two properties is open. If no tile in the map has one of them, that is an error: the map was not prepared.

### 4.3 Unity and Unreal Engine

| | Unity | Unreal Engine |
|---|---|---|
| 2D tiles | `Tilemap.GetTilesBlock` gives the tiles of an area, `GetColliderType` the collider type of a tile | not studied |
| Where one can walk | `NavMesh.CalculateTriangulation` gives vertices, triangle indices and areas; it is in the runtime API (`UnityEngine.AI`) | `ARecastNavMesh` has `ProjectPoint`. The reference page for 5.9 lists **no** function that gives the polygons. Forum users name `GetDebugGeometry`; that is not confirmed |
| What blocks sight | `Physics.Raycast` with a `layerMask` | line traces; the engine has a channel for visibility |

Conclusions:

1. enfilade does not read scene files. Their colliders exist only in the engine. A small exporter in each engine writes the neutral format.
2. Both engines can be **sampled** in one way: for each cell, ask if one can stand there; for each two cells side by side, cast a ray at eye height and one at
   foot height. A ray that is blocked becomes a barrier on the side between the two cells. The walls are then on the lines of the grid: a finer grid is more exact.
3. A NavMesh is already smaller than the floor by the radius of the agent. If its outline is used for movement, the character width is included.
4. For 3D, the exporter tests all pairs of points itself and writes the format `enfilade-links` (step 3). The number of rays goes up with
   the square of the number of points (5000 points: 12.5 million rays).

The exporters are a later stage. Section 4.1 must be stable first. Before that stage, test in each engine: the direction of the axes, triggers, and the speed of the rays.

## 5. Output

`enfilade level LEVEL OUT_CSV [--seed X Y] [options of plan]`

- The columns of `plan`, on the sight graph.
- `move_node_count`, `move_total_depth`, ... `move_controllability`: the same measures on the movement graph.
- `seen_not_walked`: the number of points that the point sees and has no straight way to.
- `walked_not_seen`: the number of points that it has a straight way to and does not see.

The last two show where a level shows something before one can get there, and where one can come from cover. They are counts of edges in one graph and not in the other.
What they mean for players is not tested by any source here.

`plan` prints the new columns only if a layer option is given, so its output does not change.

## 6. Work, in order

| Step | Result | Test |
|---|---|---|
| 1 (done) | `Blocks`, `Barrier`, two graphs, `Grid` with an origin | all present tests; a barrier that blocks both gives equal graphs |
| 2 (done) | neutral format, `level` command | small levels with results worked out by hand: a pool (sight only), a curtain (movement only); tiles against the same plan in DXF |
| 3 (done) | the format `enfilade-links`: points and links in 2D and 3D, worked out by another program ([SPEC.md](../SPEC.md), section 4.7) | the same level as tiles and as links gives the same file |
| 4 | an exporter for Unity, outside this workspace | the owner runs it; a 2D level is also given as tiles |
| 5 | Tiled | a real level from the owner; the same level in the neutral format |
| 6 | an exporter for Unreal Engine, outside this workspace | the owner runs it |
| later | LDtk; layer options for DXF; links in one direction only | |

Decision of the owner (2026-12-22): 2D and 3D, for more than one engine, and the code base stays free of engines. So step 3 came first, and the exporters are separate programs.

## 7. Decisions for the owner

1. Which format do the real levels have? The reader for tile editors starts with that one. A sample file is necessary.
2. Are doors open or closed? Proposal: a door is a kind like any other, and the level file says what it blocks. To compare both, change one line in `kinds`.
3. Is low cover open for sight? Proposal: yes (a standing character). For a crouching character, change the kind.

## 8. Web sources (read 2026-12-22)

- Unity: [CalculateTriangulation](https://docs.unity3d.com/ScriptReference/AI.NavMesh.CalculateTriangulation.html), [Raycast](https://docs.unity3d.com/ScriptReference/Physics.Raycast.html),
  [GetTilesBlock](https://docs.unity3d.com/ScriptReference/Tilemaps.Tilemap.GetTilesBlock.html), [GetColliderType](https://docs.unity3d.com/ScriptReference/Tilemaps.Tilemap.GetColliderType.html)
- Unreal Engine: [ARecastNavMesh](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/NavigationSystem/ARecastNavMesh), [traces](https://dev.epicgames.com/documentation/unreal-engine/traces-in-unreal-engine---overview),
  [forum thread on NavMesh export](https://forums.unrealengine.com/t/how-can-i-export-navmesh-data/1846323)
- [Tiled JSON map format](https://doc.mapeditor.org/en/stable/reference/json-map-format/), [LDtk layer instances](https://ldtk.io/docs/game-dev/json-format/layer-instances/)
