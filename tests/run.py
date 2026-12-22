#!/usr/bin/env python3
"""Regression tests of the command-line tool, from its input files to its output files.

    python3 tests/run.py [PROGRAM]        the default is target/release/enfilade
    python3 tests/run.py PROGRAM --write  writes the expected files again: only for a change on purpose

GOLDEN: the output must be the same, byte for byte, as the file in tests/expected. The Rattle program
spacedepth v0.5.1 made these files, built with atan2_nearest and log2_nearest (docs/PORT.md);
enfilade made level.csv and two_floors.*.
The other tests check facts that must be true of the output."""
import csv
import json
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
FLOOR = os.path.join(ROOT, "examples", "floor.dxf")


def plan(name):
    return os.path.join(HERE, "plans", name + ".dxf")


def level(name):
    return os.path.join(HERE, "levels", name + ".json")


GOLDEN = {
    "edges": [os.path.join(HERE, "edges.txt"), "OUT", "--sources", "0,4"],
    "vga": ["plan", FLOOR, "0.5", "10", "6", "OUT", "--sources", "0", "--metric", "--angular", "--geojson", "GEO"],
    "vga_exact": ["plan", FLOOR, "1", "10", "6", "OUT", "--angular-exact"],
    "merge": ["plan", FLOOR, "0.5", "10", "6", "OUT", "--merge", os.path.join(HERE, "links.txt"), "--sources", "0"],
    "axial": ["axial", FLOOR, "10", "6", "OUT", "--geojson", "GEO"],
    "axial_fewest": ["axial", FLOOR, "10", "6", "OUT", "--fewest", "--radius", "2"],
    "axial_plus": ["axial", plan("plus_outline"), "2", "2.1", "OUT"],
    "axial_drawn": ["axial-drawn", plan("drawn"), "OUT"],
    "two_floors": ["level", os.path.join(ROOT, "examples", "two_floors.json"), "OUT", "--sources", "0", "--metric", "--geojson", "GEO"],
    "level": ["level", os.path.join(ROOT, "examples", "level.json"), "OUT", "--sources", "0", "--metric", "--angular"],
}

failures = []


def check(name, ok, detail=""):
    print("%-4s %s%s" % ("ok" if ok else "FAIL", name, "" if ok else "  " + str(detail)))
    if not ok:
        failures.append(name)


def run(program, args, folder):
    """Returns (exit status, stderr, CSV bytes or None, GeoJSON bytes or None)."""
    out, geo = os.path.join(folder, "out.csv"), os.path.join(folder, "out.geojson")
    for f in (out, geo):
        if os.path.exists(f):
            os.remove(f)
    names = {"OUT": out, "GEO": geo}
    done = subprocess.run([program] + [names.get(a, a) for a in args], capture_output=True, text=True, timeout=300)
    files = [open(f, "rb").read() if os.path.exists(f) else None for f in (out, geo)]
    return done.returncode, done.stderr, files[0], files[1]


def rows(data):
    return list(csv.DictReader((data or b"").decode().splitlines()))


def main():
    names = [a for a in sys.argv[1:] if not a.startswith("--")]
    program = os.path.abspath(names[0]) if names else os.path.join(ROOT, "target", "release", "enfilade")
    with tempfile.TemporaryDirectory() as folder:
        def go(*args):
            return run(program, list(args), folder)

        for name, args in GOLDEN.items():
            status, err, table, geo = go(*args)
            for data, ending in ((table, ".csv"), (geo, ".geojson")):
                if ending == ".geojson" and "GEO" not in args:
                    continue
                expected = os.path.join(HERE, "expected", name + ending)
                if "--write" in sys.argv:
                    open(expected, "wb").write(data)
                check("golden " + name + ending, status == 0 and data == open(expected, "rb").read(), (status, err))

        # One space gives one axial map, however it is drawn.
        def axial(name, x="2", y="2.1"):
            status, err, table, _ = go("axial", plan(name), x, y, "OUT")
            measures = sorted(tuple(v for k, v in r.items() if k not in ("index", "x1", "y1", "x2", "y2", "line_length", "choice", "choice_norm"))
                              for r in rows(table))
            return status, len(measures), measures

        check("walls that cross make corners", axial("plus_overlap") == axial("plus_outline") and axial("plus_overlap")[1] == 16)
        seed = ("1.290081", "2.597247")
        check("the same, turned (rounded crossings)", axial("plus_overlap_turned", *seed) == axial("plus_outline_turned", *seed)
              and axial("plus_overlap_turned", *seed)[1] == 16)
        check("walls that go past a corner", axial("overshoot") == axial("box") and axial("box")[1] == 2)
        check("the same, turned", axial("overshoot_turned", *seed) == axial("box"))
        check("axial: seed outside the plan", go("axial", plan("box"), "-3", "-4", "OUT")[::2] == (2, None))
        check("axial: open plan", go("axial", plan("open"), "2", "2.1", "OUT")[::2] == (2, None))

        # The fill starts on the side of the wall where the seed is.
        def fill(name, x, y):
            status, err, table, _ = go("plan", plan(name), "0.5", x, y, "OUT")
            xs = [float(r["x"]) for r in rows(table)]
            return status, (min(xs), max(xs), len(xs)) if xs else None, err

        check("seed to the right of a wall", fill("two_rooms", "5.1", "5")[:2] == (0, (5.5, 9.5, 171)))
        check("seed to the left of a wall", fill("two_rooms", "4.9", "5")[:2] == (0, (0.5, 5.0, 190)))
        check("a fill that leaves the plan gives a note", "out of the plan" in fill("open", "5", "5")[2])
        check("a closed plan gives no note", fill("box", "5", "5") == (0, (0.5, 9.5, 361), ""))

        # DXF files.
        status, extent, err = fill("arc", "5", "5")
        check("an arc is read as a straight line, with a note", (status, extent[2]) == (0, 361) and "read as straight lines: 1\n" in err)
        check("a mirrored polyline", fill("mirrored", "-5", "2")[:2] == (0, (-9.5, -0.5, 171)))
        status, extent, err = fill("sheet", "2", "5")
        check("a line on a layout sheet is not a wall", (status, extent[2]) == (0, 361) and "layout sheet" in err)
        check("a polyline with no SEQEND", fill("no_seqend", "2", "5")[1] == (0.5, 4.5, 171))
        check("a DXF file that is cut off", go("plan", plan("cut_off"), "0.5", "5", "5", "OUT")[::2] == (2, None))

        # Levels of 3 × 3 tiles where only the middle one is not open, worked out by hand. A line that touches the
        # middle tile is blocked: past a pillar, a corner sees the 4 points on its two sides, and the middle of a side sees 2.
        def links(name):
            """{(x, y): (sees, goes to, sees only, goes to only)}"""
            columns = ("connectivity", "move_connectivity", "seen_not_walked", "walked_not_seen")
            return {(r["x"], r["y"]): tuple(int(r[c]) for c in columns) for r in rows(go("level", level(name), "OUT")[2])}

        def around(corner, side):
            return {(x, y): side if "1.5" in (x, y) else corner for x in ("0.5", "1.5", "2.5") for y in ("0.5", "1.5", "2.5") if (x, y) != ("1.5", "1.5")}

        check("level: a pillar blocks sight and movement", links("pillar") == around((4, 4, 0, 0), (2, 2, 0, 0)))
        check("level: a pool blocks only movement", links("pool") == around((7, 4, 3, 0), (7, 2, 5, 0)))
        check("level: a curtain blocks only sight", links("curtain") == {**around((4, 8, 0, 4), (2, 8, 0, 6)), ("1.5", "1.5"): (0, 8, 0, 8)})
        check("level: lines with a seed outside the pool", {p: v for p, v in links("lines").items()} == links("pool"))
        check("level: a seed in a wall", go("level", level("in_wall"), "OUT")[::2] == (2, None))
        check("level: another seed", go("level", level("in_wall"), "OUT", "--seed", "0.5", "0.5")[0] == 0)
        status, err, table, _ = go("level", level("unknown_kind"), "OUT")
        check("level: an unknown kind", (status, table) == (2, None) and 'rows[1], tile 0: the kind "?" is not in kinds' in err)

        # Merge links to spaces that the seed does not reach: the fill goes on from their other end.
        def linking(*lines):
            path = os.path.join(folder, "merge.txt")
            with open(path, "w") as file:
                file.write("\n".join(lines))
            return path

        status, err, table, _ = go("plan", plan("two_rooms"), "0.5", "4.9", "5", "OUT", "--merge", linking("1 1 9 9"))
        joined = rows(table)
        check("a merge link to another room", status == 0 and len(joined) == 190 + 171 and len({r["node_count"] for r in joined}) == 1 and "reach: 171\n" in err)
        check("a merge link to the outside", go("plan", plan("box"), "0.5", "5", "5", "OUT", "--merge", linking("1 1 10.5 5"))[::2] == (2, None))
        check("a merge link that nothing reaches", go("plan", plan("two_rooms"), "0.5", "4.9", "5", "OUT", "--merge", linking("9 1 9 9"))[::2] == (2, None))
        check("level: a merge link into a wall", go("level", level("in_wall"), "OUT", "--seed", "0.5", "0.5", "--merge", linking("0.5 0.5 1.5 1.5"))[::2] == (2, None))

        # The form of the messages: docs/ARCHITECTURE.md, "Messages".
        for args, status, wanted in (
            (("plan",), 2, "error: an argument is missing\nenfilade: help: usage: "),
            (("plan", "none.dxf", "1", "0", "0", "OUT"), 1, "error: none.dxf: cannot be read: "),
            (("plan", "none.dxf", "a", "0", "0", "OUT"), 2, "error: SPACING: must be a decimal number in range\n"),
            (("plan", "none.dxf", "1", "0", "0", "OUT", "--all"), 2, "error: --all: is not an argument here\nenfilade: help: usage: "),
            (("plan", plan("box"), "0", "5", "5", "OUT"), 2, "error: spacing: must be above 0\n"),
            (("plan", plan("box"), "0.0001", "5", "5", "OUT"), 2, "error: grid: must not have more than 65536 cells on a side\n"),
            (("plan", plan("box"), "0.5", "99", "5", "OUT"), 2, "error: seed: is outside the grid, or on a wall, or no cell centre near it is in sight\n"),
            (("plan", plan("arc"), "0.5", "5", "5", "OUT"), 0, "note: %s: arcs in polylines, read as straight lines: 1\n" % plan("arc")),
            (("level", level("unknown_kind"), "OUT"), 2, "error: %s: rows[1], tile 0: the kind " % level("unknown_kind")),
            (("level", level("open"), "OUT", "--seed", "9", "9"), 2, "error: seed: is in a tile that blocks movement, or outside the tiles\n"),
            (("level", level("open"), "OUT", "--sources", "6"), 2, "error: --sources: must be numbers from 0 to 5\n"),
            (("level", level("open_links"), "OUT", "--angular"), 2, "error: --angular: is not for points in 3D"),
        ):
            found, err, *files = go(*args)
            right = found == status and err.startswith("enfilade: " + wanted) and (files[0] is not None) == (status == 0)
            check("message " + wanted.split("\n")[0][-60:], right, (found, err))

        # Figures. All points of an open level see each other, so integration is not defined at any of them.
        for script, name, arguments in (("level_figure.py", "open", (level("open"),)), ("links_figure.py", "open_links", ("1",))):
            out, picture = os.path.join(folder, "out.csv"), os.path.join(folder, "figure.svg")
            made = go("level", level(name), "OUT", "--sources", "0")[0]
            done = subprocess.run([sys.executable, os.path.join(ROOT, "examples", script), out, *arguments, "integration_hh,mean_depth", picture], capture_output=True)
            check(script + " with a measure that is not defined", (made, done.returncode) == (0, 0), done.stderr)

        # Points and links. The pool again: all points see each other, and one walks along the sides only.
        def linked(points, sight, movement, *options):
            path = os.path.join(folder, "links.json")
            with open(path, "w") as file:
                json.dump({"format": "enfilade-links", "version": 1, "points": points, "sight": sight, "movement": movement}, file)
            return go("level", path, "OUT", *options)

        options = ("--sources", "0", "--metric", "--angular")
        ring = [(x, y) for y in (0.5, 1.5, 2.5) for x in (0.5, 1.5, 2.5) if (x, y) != (1.5, 1.5)]
        pairs = [(a, b) for a in range(8) for b in range(8) if a != b]
        along = [(a, b) for a, b in pairs if any(ring[a][k] == ring[b][k] != 1.5 for k in (0, 1))]
        tiles = go("level", level("pool"), "OUT", *options)
        check("links: the same output as from tiles", tiles[0] == 0 and linked(ring, pairs, along, *options) == tiles)
        first = rows(linked([(0, 0, 0), (3, 4, 12), (3, 4, 0)], [(0, 1)], [(0, 2), (2, 1)], "--metric")[2])[0]
        check("links: distances in 3D", [float(first[c]) for c in ("point_first_moment", "point_second_moment", "metric_mean_shortest_path_distance",
              "metric_mean_straight_line_distance")] == [13, 169, 11, 9])
        check("links: a turn in 3D is not defined", linked([(0, 0, 0)], [], [], "--angular")[::2] == (2, None))
        check("links: a point that is not there", linked([(0, 0)], [(0, 1)], [])[::2] == (2, None))

        # Edge lists.
        check("repeated edges and loops add nothing", go(os.path.join(HERE, "edges_repeated.txt"), "OUT", "--sources", "0,4")[2]
              == open(os.path.join(HERE, "expected", "edges.csv"), "rb").read())
        check("an unknown option", go(os.path.join(HERE, "edges.txt"), "OUT", "--sources", "0", "--nothing")[::2] == (2, None))

        # Facts of the definitions, on the example plan.
        table = rows(go("axial", FLOOR, "10", "6", "OUT", "--radius", "100")[2])
        n = len(table)
        journeys = sum(int(r["total_depth"]) - (int(r["node_count"]) - 1) for r in table)
        check("the sum of choice is the sum of d - 1", abs(sum(float(r["choice"]) for r in table) - journeys) < 1e-6 * journeys)
        check("radius n is the global measure", n > 0 and all(r["total_depth_r100"] == r["total_depth"] and r["integration_hh_r100"] == r["integration_hh"] for r in table))
    print("%d failed" % len(failures) if failures else "all passed")
    return 1 if failures else 0


sys.exit(main())
