#!/usr/bin/env python3
"""Draw one measure of a spacedepth GeoJSON as an SVG map, with the walls of the DXF plan.

Usage: svg_map.py CELLS_GEOJSON PLAN_DXF MEASURE OUT_SVG [TITLE]

CELLS_GEOJSON comes from `spacedepth_cli plan ... --geojson` (cells) or `spacedepth_cli axial ... --geojson` (lines). MEASURE is a property name, such as
integration_hh. Only LINE and LWPOLYLINE walls are drawn. No package beyond the Python standard library.
"""
import json
import sys

STOPS = [(0.0, (68, 1, 84)), (0.25, (59, 82, 139)), (0.5, (33, 145, 140)), (0.75, (94, 201, 98)), (1.0, (253, 231, 37))]


def colour(t):
    for (a, ca), (b, cb) in zip(STOPS, STOPS[1:]):
        if t <= b:
            u = (t - a) / (b - a)
            return "#%02x%02x%02x" % tuple(round(ca[i] + (cb[i] - ca[i]) * u) for i in range(3))
    return "#%02x%02x%02x" % STOPS[-1][1]


def walls(path):
    lines = open(path, encoding="latin-1").read().replace("\r", "").split("\n")
    pairs = [(lines[i].strip(), lines[i + 1].strip()) for i in range(0, len(lines) - 1, 2)]
    out, inside, i = [], False, 0
    while i < len(pairs):
        c, v = pairs[i]
        if c == "2" and v == "ENTITIES":
            inside = True
        elif c == "0" and v == "ENDSEC":
            inside = False
        elif inside and c == "0" and v in ("LINE", "LWPOLYLINE"):
            j, body = i + 1, []
            while j < len(pairs) and pairs[j][0] != "0":
                body.append(pairs[j])
                j += 1
            if v == "LINE":
                d = dict(body)
                out.append(((float(d["10"]), float(d["20"])), (float(d["11"]), float(d["21"]))))
            else:
                pts, x, closed = [], 0.0, any(c == "70" and int(v2) & 1 for c, v2 in body)
                for c2, v2 in body:
                    if c2 == "10":
                        x = float(v2)
                    elif c2 == "20":
                        pts.append((x, float(v2)))
                out += list(zip(pts, pts[1:] + (pts[:1] if closed else [])))
            i = j
            continue
        i += 1
    return out


def main(cells, plan, measure, out_svg, title=""):
    features = json.load(open(cells))["features"]
    vals = [f["properties"][measure] for f in features]
    known = [v for v in vals if v is not None]
    lo, hi = min(known), max(known)
    segs = walls(plan)
    def coords(f):
        g = f["geometry"]
        return g["coordinates"] if g["type"] == "LineString" else g["coordinates"][0]
    ring = [c for f in features for c in coords(f)]
    xs = [p[0] for s in segs for p in s] + [c[0] for c in ring]
    ys = [p[1] for s in segs for p in s] + [c[1] for c in ring]
    x0, x1, y0, y1 = min(xs) - 0.1, max(xs) + 0.1, min(ys) - 0.1, max(ys) + 0.1
    width = 900
    sc = width / (x1 - x0)
    height = round((y1 - y0) * sc)
    X = lambda x: (x - x0) * sc
    Y = lambda y: (y1 - y) * sc
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height + 60}" width="{width}" height="{height + 60}" font-family="sans-serif">',
           f'<rect width="{width}" height="{height + 60}" fill="white"/>']
    lines = []
    for f, v in zip(features, vals):
        fill = "#dddddd" if v is None else colour((v - lo) / (hi - lo) if hi > lo else 0.5)
        if f["geometry"]["type"] == "LineString":
            lines.append((v if v is not None else lo, fill, f["geometry"]["coordinates"]))
            continue
        r = f["geometry"]["coordinates"][0]
        pts = " ".join(f"{X(a):.2f},{Y(b):.2f}" for a, b in r)
        out.append(f'<polygon points="{pts}" fill="{fill}" stroke="{fill}" stroke-width="0.3"/>')
    for a, b in segs:
        out.append(f'<line x1="{X(a[0]):.2f}" y1="{Y(a[1]):.2f}" x2="{X(b[0]):.2f}" y2="{Y(b[1]):.2f}" stroke="#999" stroke-width="1"/>') if lines else None
    # Axial lines: the most integrated on top.
    for v, fill, ((a, b), (c, d)) in sorted(lines, key=lambda t: t[0]):
        out.append(f'<line x1="{X(a):.2f}" y1="{Y(b):.2f}" x2="{X(c):.2f}" y2="{Y(d):.2f}" stroke="{fill}" stroke-width="3" stroke-linecap="round"/>')
    for a, b in ([] if lines else segs):
        out.append(f'<line x1="{X(a[0]):.2f}" y1="{Y(a[1]):.2f}" x2="{X(b[0]):.2f}" y2="{Y(b[1]):.2f}" stroke="black" stroke-width="1.2"/>')
    for i in range(200):
        out.append(f'<rect x="{350 + i}" y="{height + 18}" width="1.2" height="14" fill="{colour(i / 199)}"/>')
    out.append(f'<text x="340" y="{height + 30}" font-size="13" text-anchor="end">{measure} {lo:.2f}</text>')
    out.append(f'<text x="560" y="{height + 30}" font-size="13">{hi:.2f}</text>')
    if title:
        out.append(f'<text x="10" y="{height + 52}" font-size="11" fill="#555">{title}</text>')
    out.append("</svg>")
    open(out_svg, "w").write("\n".join(out))


if __name__ == "__main__":
    if len(sys.argv) not in (5, 6):
        sys.exit(__doc__)
    main(*sys.argv[1:])
