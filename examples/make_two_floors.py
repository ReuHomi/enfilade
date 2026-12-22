#!/usr/bin/env python3
"""Make examples/two_floors.json: a hall with a ramp up to a gallery, as points and links in 3D.

This is also a pattern for an exporter from a game engine. Only two functions know the level: `sees` and `walks`. In an engine, `sees` is a ray
cast between two eyes, and `walks` a test that a straight walk from one point to the other stays on the walkable ground.
"""
import json
import os

EYE = 1.6
STEP = 0.05


def floors(x, y):
    """The heights at which one can stand above (x, y)."""
    if not (0 <= x <= 12 and 0 <= y <= 8):
        return []
    if 8 <= x <= 9 and 4 <= y <= 6:  # a pillar
        return []
    if x <= 4:
        return [0.0, 3.0]  # the gallery is above the hall
    if x <= 9 and y <= 2:
        return [3.0 * (9 - x) / 5]  # the ramp, solid below
    return [0.0]


def solid(x, y, z):
    if not (0 <= x <= 12 and 0 <= y <= 8) or (8 <= x <= 9 and 4 <= y <= 6):
        return True
    if x <= 4:
        return 2.8 <= z <= 3.0  # the floor of the gallery; one sees over its edge
    return x <= 9 and y <= 2 and z <= 3.0 * (9 - x) / 5


def between(p, q):
    """Places on the way from p to q, at most STEP apart."""
    count = max(1, int(max(abs(a - b) for a, b in zip(p, q)) / STEP))
    for k in range(count + 1):
        yield tuple(a + (b - a) * k / count for a, b in zip(p, q))


def sees(p, q):
    return not any(solid(x, y, z + EYE) for x, y, z in between(p, q))


def walks(p, q):
    height = p[2]
    for x, y, _ in between((*p[:2], 0), (*q[:2], 0)):
        near = [h for h in floors(x, y) if abs(h - height) <= 2 * STEP]
        if not near:
            return False
        height = near[0]
    return abs(height - q[2]) <= 2 * STEP


def main():
    centres = [(i + 0.5, j + 0.5) for i in range(12) for j in range(8)]
    points = sorted((round(z, 3), x, y) for x, y in centres for z in floors(x, y))
    points = [(x, y, z) for z, x, y in points]
    pairs = [(a, b) for a in range(len(points)) for b in range(a + 1, len(points))]
    links = {name: [pair for pair in pairs if test(points[pair[0]], points[pair[1]])] for name, test in (("sight", sees), ("movement", walks))}
    target = os.path.join(os.path.dirname(os.path.abspath(__file__)), "two_floors.json")
    with open(target, "w") as file:
        file.write('{"format":"enfilade-links","version":1,\n')
        file.write(",\n".join('"%s":%s' % (key, json.dumps(value, separators=(",", ":"))) for key, value in (("points", points), *links.items())))
        file.write("}\n")
    print(len(points), "points,", ", ".join("%d %s links" % (len(v), k) for k, v in links.items()))


if __name__ == "__main__":
    main()
