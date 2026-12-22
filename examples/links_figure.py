#!/usr/bin/env python3
"""Draw the output of `enfilade level` for points in 3D, seen from above at an angle, as an SVG figure.

Usage: links_figure.py CELLS_CSV SPACING MEASURE[,MEASURE...] OUT_SVG

Each point is a square with the side SPACING. No package beyond the Python standard library.
"""
import csv
import sys

from level_figure import INK, RAMP, REST, SOFT, TITLES, extent, mix, text

UNIT, LIFT = 34, 58  # pixels for one unit along the ground, and up


def main(cells, spacing, measures, target):
    rows, side = list(csv.DictReader(open(cells))), float(spacing) / 2
    at = lambda x, y, z: ((x - y) * UNIT * 0.87, (x + y) * UNIT * 0.5 - z * LIFT)
    places = [tuple(float(r[c]) for c in "xyz") for r in rows]
    corners = [at(x + a, y + b, z) for x, y, z in places for a in (-side, side) for b in (-side, side)]
    x0, y0 = min(c[0] for c in corners), min(c[1] for c in corners)
    wide, high = max(c[0] for c in corners) - x0, max(c[1] for c in corners) - y0
    names, body = measures.split(","), []
    for k, name in enumerate(names):
        left, top = 24 + k * (wide + 40), 56
        values = [float(r[name]) if r[name] else None for r in rows]
        least, most = extent(values)
        body.append(text(left, 30, TITLES.get(name, name), 20, INK, 'font-weight="600"'))
        # From the back to the front, and what is higher on top of what is below it.
        for (x, y, z), value in sorted(zip(places, values), key=lambda p: (p[0][2], p[0][0] + p[0][1])):
            ring = [at(x - side, y - side, z), at(x + side, y - side, z), at(x + side, y + side, z), at(x - side, y + side, z)]
            shape = " ".join(f"{left + a - x0:.1f},{top + b - y0:.1f}" for a, b in ring)
            fill = REST if value is None else mix((value - least) / (most - least or 1))
            body.append(f'<polygon points="{shape}" fill="{fill}" stroke="white" stroke-width="1"/>')
        y = top + high + 34
        if least is None:
            body.append(text(left, y, "not defined at any point"))
            continue
        body += [text(left, y, f"{least:.4g}"), f'<rect x="{left + 45}" y="{y - 12:.1f}" width="180" height="13" rx="3" fill="url(#ramp)"/>',
                 text(left + 233, y, f"{most:.4g}"), text(left + wide, y, name, 14, SOFT, 'text-anchor="end" font-family="monospace"')]
    width, height = 48 + len(names) * wide + (len(names) - 1) * 40, high + 110
    stops = "".join(f'<stop offset="{i / (len(RAMP) - 1):.3f}" stop-color="{c}"/>' for i, c in enumerate(RAMP))
    head = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width:.0f} {height:.0f}" width="{width:.0f}" height="{height:.0f}" font-family="system-ui, sans-serif">',
            f'<defs><linearGradient id="ramp">{stops}</linearGradient></defs><rect width="{width:.0f}" height="{height:.0f}" rx="10" fill="white"/>']
    open(target, "w").write("\n".join(head + body + ["</svg>"]) + "\n")


if __name__ == "__main__":
    if len(sys.argv) != 5:
        sys.exit(__doc__)
    main(*sys.argv[1:])
