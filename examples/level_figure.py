#!/usr/bin/env python3
"""Draw a level and the output of `enfilade level` as an SVG figure.

Usage: level_figure.py CELLS_CSV LEVEL_JSON MEASURE[,MEASURE...] OUT_SVG

MEASURE is a column, such as move_integration_hh: dark places have a large value. The measure `links` needs a CSV made with
`--sources P` for one vertex P: it shows what one can see from P, and where one can go in a straight line. Only the tiles of the level are drawn,
not its `barriers`. No package beyond the Python standard library.
"""
import csv
import json
import sys

INK, SOFT, WALL, REST = "#191919", "#666666", "#33363d", "#efefef"
RAMP = ["#e8f2fe", "#cce3fd", "#9dc8f7", "#6aabf1", "#338ced", "#2370cd", "#1757ac", "#0e3d7e"]
BOTH, SIGHT, MOVEMENT = "#257de0", "#f47230", "#00b894"
TITLES = {
    "links": "From one point",
    "integration_hh": "Easy to see from everywhere",
    "move_integration_hh": "Easy to get to from everywhere",
    "seen_not_walked": "Sees much that has no straight way to it",
    "walked_not_seen": "Is near much that it does not see",
}
WIDTH = 760  # of one map


def mix(t):
    k = min(int(t * (len(RAMP) - 1)), len(RAMP) - 2)
    a, b = ([int(c[i:i + 2], 16) for i in (1, 3, 5)] for c in RAMP[k:k + 2])
    return "#%02x%02x%02x" % tuple(round(p + (q - p) * (t * (len(RAMP) - 1) - k)) for p, q in zip(a, b))


def extent(values):
    """The least and the greatest value, or None, None if a measure is not defined at any point."""
    known = [v for v in values if v is not None]
    return (min(known), max(known)) if known else (None, None)


def text(x, y, words, size=15, fill=SOFT, more=""):
    return f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" fill="{fill}" {more}>{words}</text>'


def panel(rows, level, measure, left):
    """One map with its title and legend, `left` from the side; returns (SVG lines, height)."""
    size, (ox, oy), tiles = level["cell_size"], level.get("origin", (0, 0)), level["rows"]
    unit = WIDTH / len(tiles[0])
    top, bottom = 44, 44 + unit * len(tiles)
    X, Y = (lambda x: left + (x - ox) / size * unit), (lambda y: top + (y - oy) / size * unit)
    side = unit / level.get("subdivide", 1)
    out = [text(left, 27, TITLES.get(measure, measure), 20, INK, 'font-weight="600"')]
    if measure != "links":
        out.append(text(left + WIDTH, 27, measure, 14, SOFT, 'text-anchor="end" font-family="monospace"'))
        values = [float(r[measure]) if r[measure] else None for r in rows]
        low, high = extent(values)
        fills = [REST if v is None else mix((v - low) / (high - low or 1)) for v in values]
    else:
        near = [(r["step_depth"] == "1", r["move_step_depth"] == "1") for r in rows]
        fills = [{(True, True): BOTH, (True, False): SIGHT, (False, True): MOVEMENT}.get(n, REST) for n in near]
    for r, fill in zip(rows, fills):
        x, y = X(float(r["x"])) - side / 2, Y(float(r["y"])) - side / 2
        out.append(f'<rect x="{x:.1f}" y="{y:.1f}" width="{side + 0.6:.1f}" height="{side + 0.6:.1f}" fill="{fill}"/>')
    out = [out[0]] + ['<g shape-rendering="crispEdges">'] + out[1:] + ["</g>"]
    kinds = {name: (k["sight"] == "block", k["movement"] == "block") for name, k in level.get("kinds", {}).items()}
    style = {(True, True): f'fill="{WALL}" stroke="{WALL}"', (False, True): 'fill="url(#water)"',
             (True, False): f'fill="url(#cloth)" stroke="{INK}" stroke-width="2"'}
    for r, row in enumerate(tiles):
        c = 0
        while c < len(row):  # equal tiles side by side are one shape
            end = c
            while end < len(row) and row[end] == row[c]:
                end += 1
            if kinds.get(row[c]) in style:
                out.append(f'<rect x="{left + c * unit:.1f}" y="{top + r * unit:.1f}" width="{(end - c) * unit:.1f}" height="{unit:.1f}" {style[kinds[row[c]]]}/>')
            c = end
    y = bottom + 30
    if measure == "links":
        here = next(r for r in rows if r["step_depth"] == "0")
        out.append(f'<circle cx="{X(float(here["x"])):.1f}" cy="{Y(float(here["y"])):.1f}" r="9" fill="{INK}" stroke="white" stroke-width="3"/>')
        x = left
        for fill, words, wide in ((BOTH, "sees it and can walk straight to it", 285), (SIGHT, "only sees it", 128), (MOVEMENT, "only walks to it", 154), (REST, "neither", 0)):
            out += [f'<rect x="{x}" y="{y - 13}" width="16" height="16" rx="3" fill="{fill}"/>', text(x + 23, y, words)]
            x += wide
    else:
        if low is None:
            return out + [text(left, y, "not defined at any point")], bottom + 48
        out.append(text(left, y, f"{low:.4g}"))
        out.append(f'<rect x="{left + 45}" y="{y - 12}" width="220" height="13" rx="3" fill="url(#ramp)"/>')
        out.append(text(left + 273, y, f"{high:.4g}"))
    return out, bottom + 48


def main(cells, path, measures, target):
    rows, level = list(csv.DictReader(open(cells))), json.load(open(path))
    margin, body, height = 24, [], 0
    names = measures.split(",")
    for k, measure in enumerate(names):
        lines, height = panel(rows, level, measure, margin + k * (WIDTH + 36))
        body += lines
    width = 2 * margin + len(names) * WIDTH + (len(names) - 1) * 36
    stops = "".join(f'<stop offset="{i / (len(RAMP) - 1):.3f}" stop-color="{c}"/>' for i, c in enumerate(RAMP))
    head = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height:.0f}" width="{width}" height="{height:.0f}" font-family="system-ui, sans-serif">',
            f'<defs><linearGradient id="ramp">{stops}</linearGradient>',
            '<pattern id="water" width="24" height="12" patternUnits="userSpaceOnUse"><rect width="24" height="12" fill="#f7f7f5"/>'
            '<path d="M0 6 q6 -5 12 0 t12 0" fill="none" stroke="#a5a9ae" stroke-width="1.4"/></pattern>',
            '<pattern id="cloth" width="6" height="6" patternUnits="userSpaceOnUse"><rect x="0" width="2" height="6" fill="#191919"/></pattern></defs>',
            f'<rect width="{width}" height="{height:.0f}" rx="10" fill="white"/>']
    open(target, "w").write("\n".join(head + body + ["</svg>"]) + "\n")


if __name__ == "__main__":
    if len(sys.argv) != 5:
        sys.exit(__doc__)
    main(*sys.argv[1:])
