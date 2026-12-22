"""Writes floor.dxf, the example plan of spacedepth: a 20 m x 12 m floor with a corridor, four rooms above it,
a hall and an open room with a central block below. Walls are 0.2 m thick closed rectangles, so that every
corner is joined (axial analysis needs this). Original work; same licence as spacedepth."""
T = 0.2
rects = []
def box(x0, y0, x1, y1):
    rects.append((x0, y0, x1, y1))
def wall_x(y, x0, x1, gaps=()):          # a horizontal wall centred on y, with door gaps
    cuts = [x0] + [v for g in gaps for v in g] + [x1]
    for a, b in zip(cuts[0::2], cuts[1::2]):
        box(a, y - T / 2, b, y + T / 2)
def wall_y(x, y0, y1, gaps=()):          # a vertical wall centred on x
    cuts = [y0] + [v for g in gaps for v in g] + [y1]
    for a, b in zip(cuts[0::2], cuts[1::2]):
        box(x - T / 2, a, x + T / 2, b)
W, H = 20.0, 12.0
box(0, 0, W, T); box(0, H - T, W, H); box(0, T, T, H - T); box(W - T, T, W, H - T)   # outer walls
wall_x(7, T, W - T, gaps=[(2, 3), (7, 8), (12, 13), (17, 18)])                        # corridor, north side
for x in (5, 10, 15):
    wall_y(x, 7 + T / 2, H - T)                                                       # rooms
wall_x(5, T, W - T, gaps=[(3, 4.5), (12, 14)])                                       # corridor, south side
wall_y(8, T, 5 - T / 2, gaps=[(1, 2.2)])                                              # hall | open room
box(11, 1.5, 15, 3.5)                                                                 # central block
lines = ["0", "SECTION", "2", "ENTITIES"]
for x0, y0, x1, y1 in rects:
    lines += ["0", "LWPOLYLINE", "8", "walls", "90", "4", "70", "1"]
    for x, y in ((x0, y0), (x1, y0), (x1, y1), (x0, y1)):
        lines += ["10", "%.3f" % x, "20", "%.3f" % y]
lines += ["0", "ENDSEC", "0", "EOF"]
open("floor.dxf", "w").write("\n".join(lines) + "\n")
print(len(rects), "wall rectangles")
