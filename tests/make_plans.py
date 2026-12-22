"""Writes the test plans in tests/plans. Original work; same licence as spacedepth.
Each plan is a small case with a known answer. Run it only to change the plans: the files are committed."""
import math
import os

HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "plans")


def write(name, entities, tail=("0", "ENDSEC", "0", "EOF")):
    lines = ["0", "SECTION", "2", "ENTITIES"]
    for e in entities:
        lines += [str(x) for x in e]
    with open(os.path.join(HERE, name + ".dxf"), "w", newline="\n") as f:
        f.write("\n".join(lines + list(tail)) + "\n")


def line(a, b, c, d, extra=()):
    return ["0", "LINE", "8", "0", *extra, "10", a, "20", b, "11", c, "21", d]


def path(points, closed=1, bulges=None, extra=()):
    out = ["0", "LWPOLYLINE", "8", "0", "90", len(points), "70", closed, *extra]
    for i, (x, y) in enumerate(points):
        out += ["10", x, "20", y]
        if bulges and i in bulges:
            out += ["42", bulges[i]]
    return out


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def turned(points, angle=0.3):
    c, s = math.cos(angle), math.sin(angle)
    return [(round(x * c - y * s, 9), round(x * s + y * c, 9)) for x, y in points]


BOX = rect(0, 0, 10, 10)
PLUS = [(3, 4), (4, 4), (4, 3), (6, 3), (6, 4), (7, 4), (7, 6), (6, 6), (6, 7), (4, 7), (4, 6), (3, 6)]
HASH = [((-1, 0), (11, 0)), ((-1, 10), (11, 10)), ((0, -1), (0, 11)), ((10, -1), (10, 11))]

write("box", [path(BOX)])
# The same space drawn in two ways: a plus-shaped block as one outline, and as two rectangles that overlap.
write("plus_outline", [path(BOX), path(PLUS)])
write("plus_overlap", [path(BOX), path(rect(3, 4, 7, 6)), path(rect(4, 3, 6, 7))])
write("plus_outline_turned", [path(turned(BOX)), path(turned(PLUS))])
write("plus_overlap_turned", [path(turned(BOX)), path(turned(rect(3, 4, 7, 6))), path(turned(rect(4, 3, 6, 7)))])
# The box, drawn with four walls that go past its corners.
write("overshoot", [line(*a, *b) for a, b in HASH])
write("overshoot_turned", [line(*p, *q) for p, q in (turned(w) for w in HASH)])
# Two rooms with a wall at x = 5.05, near a line of cell centres.
write("two_rooms", [path(BOX), line(5.05, 0, 5.05, 10)])
write("open", [line(0, 0, 10, 0), line(10, 0, 10, 10), line(10, 10, 0, 10), line(0, 10, 0, 6), line(0, 4, 0, 0)])
# DXF details.
write("arc", [path(BOX, bulges={1: 1.0})])
write("mirrored", [path(rect(0, 0, 10, 5), extra=("210", "0", "220", "0", "230", "-1"))])
write("sheet", [path(BOX), line(5, -1, 5, 11, ("67", "1"))])
write("no_seqend", [path(BOX), ["0", "POLYLINE", "70", "0"], ["0", "VERTEX", "10", "5", "20", "0"],
                    ["0", "VERTEX", "10", "5", "20", "10"]])
write("cut_off", [path(BOX)], tail=())
# A hand-drawn axial map.
write("drawn", [line(0, 0, 10, 0), line(5, -1, 5, 5), line(4, 4, 9, 4), line(8, 3, 8, 9), line(20, 0, 21, 0)])
