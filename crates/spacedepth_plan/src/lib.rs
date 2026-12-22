//! From a plan to a visibility graph (milestone M3), as Turner (2004, pp. 9-10) describes it:
//! a grid of points at the centres of square cells; a flood fill from a seed point, one cell at a
//! time in eight directions, to each cell whose centre the current centre can see; then an edge
//! between each two filled points that see each other.
//!
//! Coordinates are integers in nano-units (10^-9 of a drawing unit), so every test is exact.
//! A line of sight is blocked if it meets a wall at any point, its ends included (a closed segment).
//! On the three test plans this rule gives the same cells and edges as depthmapX 0.10.0.

pub mod axial;

/// The largest magnitude of a coordinate, 2^62 nano-units (about 4.6 × 10^9 drawing units).
/// It keeps every product in `orient` inside an i128.
pub const LIMIT: i64 = 4611686018427387904;

/// A point. Its coordinates are below LIMIT in magnitude; `Point::new` checks it.
#[derive(Clone, Copy)]
pub struct Point {
    x: i64,
    y: i64,
}

impl Point {
    /// None if a coordinate is LIMIT or more in magnitude.
    pub fn new(x: i64, y: i64) -> Option<Point> {
        if x <= -LIMIT || x >= LIMIT || y <= -LIMIT || y >= LIMIT {
            return None;
        }
        Some(Point { x, y })
    }

    pub fn x(&self) -> i64 {
        self.x
    }

    pub fn y(&self) -> i64 {
        self.y
    }
}

#[derive(Clone, Copy)]
pub struct Wall {
    pub a: Point,
    pub b: Point,
}

/// The sign of the turn a → b → c: 1 to the left, -1 to the right, 0 on one line. Exact.
pub fn orient(a: Point, b: Point, c: Point) -> i32 {
    let bx = b.x as i128 - a.x as i128;
    let by = b.y as i128 - a.y as i128;
    let cx = c.x as i128 - a.x as i128;
    let cy = c.y as i128 - a.y as i128;
    // Compare the two products: no subtraction, so no overflow.
    let left = bx * cy;
    let right = by * cx;
    if left > right {
        1
    } else if left < right {
        -1
    } else {
        0
    }
}

/// c is on the line of a and b; is it also between them?
fn within(a: Point, b: Point, c: Point) -> bool {
    let (lx, hx) = if a.x <= b.x { (a.x, b.x) } else { (b.x, a.x) };
    let (ly, hy) = if a.y <= b.y { (a.y, b.y) } else { (b.y, a.y) };
    lx <= c.x && c.x <= hx && ly <= c.y && c.y <= hy
}

/// Do the closed segments pq and ab meet?
pub fn meets(p: Point, q: Point, a: Point, b: Point) -> bool {
    // Closed segments whose bounding boxes do not overlap cannot meet: a cheap exact test first.
    let (plx, phx) = if p.x <= q.x { (p.x, q.x) } else { (q.x, p.x) };
    let (ply, phy) = if p.y <= q.y { (p.y, q.y) } else { (q.y, p.y) };
    let (alx, ahx) = if a.x <= b.x { (a.x, b.x) } else { (b.x, a.x) };
    let (aly, ahy) = if a.y <= b.y { (a.y, b.y) } else { (b.y, a.y) };
    if phx < alx || ahx < plx || phy < aly || ahy < ply {
        return false;
    }
    let d1 = orient(a, b, p);
    let d2 = orient(a, b, q);
    let d3 = orient(p, q, a);
    let d4 = orient(p, q, b);
    if ((d1 > 0 && d2 < 0) || (d1 < 0 && d2 > 0)) && ((d3 > 0 && d4 < 0) || (d3 < 0 && d4 > 0)) {
        return true;
    }
    (d1 == 0 && within(a, b, p))
        || (d2 == 0 && within(a, b, q))
        || (d3 == 0 && within(p, q, a))
        || (d4 == 0 && within(p, q, b))
}

/// Can p see q? True if no wall meets the segment pq.
pub fn sees(walls: &[Wall], p: Point, q: Point) -> bool {
    for w in walls {
        if meets(p, q, w.a, w.b) {
            return false;
        }
    }
    true
}

/// A square grid of cells. The centre of cell (i, j) is (i·spacing, j·spacing), as in depthmapX.
/// Cells are numbered row by row from (i0, j0); there are width × height of them.
pub struct Grid {
    spacing: i64,
    i0: i64,
    j0: i64,
    width: usize,
    height: usize,
}

impl Grid {
    /// A grid with one free cell around the walls on each side. None if the spacing is not positive,
    /// or if the grid would have more than 65536 cells on a side.
    pub fn around(walls: &[Wall], spacing: i64) -> Option<Grid> {
        if spacing <= 0 || walls.len() == 0 {
            return None;
        }
        let mut lx = LIMIT;
        let mut ly = LIMIT;
        let mut hx = -LIMIT;
        let mut hy = -LIMIT;
        for w in walls {
            for p in [w.a, w.b] {
                if p.x < lx {
                    lx = p.x;
                }
                if p.y < ly {
                    ly = p.y;
                }
                if p.x > hx {
                    hx = p.x;
                }
                if p.y > hy {
                    hy = p.y;
                }
            }
        }
        let i0 = lx.div_euclid(spacing).checked_sub(1)?;
        let j0 = ly.div_euclid(spacing).checked_sub(1)?;
        let i1 = hx.div_euclid(spacing).checked_add(2)?;
        let j1 = hy.div_euclid(spacing).checked_add(2)?;
        let width = i1.checked_sub(i0)?.checked_add(1)?;
        let height = j1.checked_sub(j0)?.checked_add(1)?;
        if width <= 0 || height <= 0 || width > 65536 || height > 65536 {
            return None;
        }
        if i0 <= -LIMIT || i0 >= LIMIT || j0 <= -LIMIT || j0 >= LIMIT {
            return None;
        }
        // Only a 32-bit platform can fail here.
        (width as usize).checked_mul(height as usize)?;
        Some(Grid {
            spacing,
            i0,
            j0,
            width: width as usize,
            height: height as usize,
        })
    }

    pub fn cell_count(&self) -> usize {
        self.width * self.height
    }

    /// The centre of cell number k, or None if k is not a cell or the centre is out of range.
    pub fn centre(&self, k: usize) -> Option<Point> {
        if self.width == 0 || k >= self.width * self.height {
            return None;
        }
        let i = self.i0.checked_add((k % self.width) as i64)?;
        let j = self.j0.checked_add((k / self.width) as i64)?;
        Point::new(i.checked_mul(self.spacing)?, j.checked_mul(self.spacing)?)
    }

    /// The cell whose centre is nearest to p (ties go up), or None if it is outside the grid.
    pub fn cell_at(&self, p: Point) -> Option<usize> {
        if self.spacing <= 0 {
            return None;
        }
        let i = (p.x.checked_add(self.spacing / 2)?)
            .div_euclid(self.spacing)
            .checked_sub(self.i0)?;
        let j = (p.y.checked_add(self.spacing / 2)?)
            .div_euclid(self.spacing)
            .checked_sub(self.j0)?;
        if i < 0 || j < 0 || i >= self.width as i64 || j >= self.height as i64 {
            return None;
        }
        Some(j as usize * self.width + i as usize)
    }

    /// The cell where the fill starts: the one whose centre is nearest to the seed, if the seed sees that
    /// centre; if a wall is between them, the nearest centre that the seed sees among the cells around it.
    /// None if the seed is outside the grid or sees none of them.
    pub fn start_cell(&self, walls: &[Wall], seed: Point) -> Option<usize> {
        let nearest = self.cell_at(seed)?;
        if sees(walls, seed, self.centre(nearest)?) {
            return Some(nearest);
        }
        let mut best: Option<(u128, usize)> = None;
        for dj in [-1, 0, 1] {
            for di in [-1, 0, 1] {
                let Some(k) = self.beside(nearest, di, dj) else {
                    continue;
                };
                let Some(c) = self.centre(k) else { continue };
                let d = squared_length(seed, c);
                let nearer = match best {
                    Some((held, _)) => d < held,
                    None => true,
                };
                if nearer && sees(walls, seed, c) {
                    best = Some((d, k));
                }
            }
        }
        let (_, k) = best?;
        Some(k)
    }

    /// The cell that is di columns and dj rows from cell k, or None if it is outside the grid.
    fn beside(&self, k: usize, di: i64, dj: i64) -> Option<usize> {
        if self.width == 0 || k >= self.width * self.height {
            return None;
        }
        let i = ((k % self.width) as i64).checked_add(di)?;
        let j = ((k / self.width) as i64).checked_add(dj)?;
        if i < 0 || j < 0 || i >= self.width as i64 || j >= self.height as i64 {
            return None;
        }
        Some(j as usize * self.width + i as usize)
    }

    /// Is cell k on the outer edge of the grid? The grid has a free cell around the walls on each side, so
    /// a fill that reaches such a cell has left the plan.
    pub fn on_edge(&self, k: usize) -> bool {
        if self.width == 0 || k >= self.width * self.height {
            return false;
        }
        let i = k % self.width;
        let j = k / self.width;
        i == 0 || j == 0 || i == self.width - 1 || j == self.height - 1
    }

    /// The grid coordinates (i, j) of cell k.
    pub fn coordinates(&self, k: usize) -> Option<(i64, i64)> {
        if self.width == 0 || k >= self.width * self.height {
            return None;
        }
        Some((
            self.i0 + (k % self.width) as i64,
            self.j0 + (k / self.width) as i64,
        ))
    }
}

/// The flood fill of Turner (2004, p. 9): from the seed's cell, one cell at a time, horizontally,
/// vertically or diagonally, to each cell whose centre the current centre can see.
/// The fill starts at `Grid::start_cell`, so it never starts behind a wall.
/// Returns the filled cells in increasing order, or None if there is no cell to start from.
pub fn fill(walls: &[Wall], grid: &Grid, seed: Point) -> Option<Vec<usize>> {
    let total = grid.cell_count();
    let start = grid.start_cell(walls, seed)?;
    let mut filled: Vec<bool> = Vec::new();
    while filled.len() < total {
        filled.push(false);
    }
    if start >= filled.len() {
        return None;
    }
    filled[start] = true;
    let mut stack: Vec<usize> = Vec::new();
    stack.push(start);
    let w = grid.width as i64;
    let h = grid.height as i64;
    while let Some(k) = stack.pop() {
        if k >= total || total as u64 > 1 << 32 {
            return None;
        }
        let from = grid.centre(k)?;
        let ki = (k % grid.width) as i64;
        let kj = (k / grid.width) as i64;
        for (di, dj) in [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
        ] {
            let Some(ni) = ki.checked_add(di) else {
                continue;
            };
            let Some(nj) = kj.checked_add(dj) else {
                continue;
            };
            if ni < 0 || nj < 0 || ni >= w || nj >= h {
                continue;
            }
            let next = nj as usize * grid.width + ni as usize;
            if next >= filled.len() || filled[next] {
                continue;
            }
            let to = grid.centre(next)?;
            if sees(walls, from, to) {
                filled[next] = true;
                stack.push(next);
            }
        }
    }
    let mut cells: Vec<usize> = Vec::new();
    let mut c = 0;
    while c < filled.len() {
        if filled[c] {
            cells.push(c);
        }
        c += 1;
    }
    Some(cells)
}

/// Can p see q? Like `sees`, but it tests the wall at `hint` first, and on a block it sets `hint`
/// to the wall that blocked. Nearby lines of sight are often blocked by the same wall, so this saves
/// time; the answer is the same as that of `sees`.
pub fn sees_from(walls: &[Wall], p: Point, q: Point, hint: &mut usize) -> bool {
    if *hint < walls.len() && meets(p, q, walls[*hint].a, walls[*hint].b) {
        return false;
    }
    let mut k = 0;
    while k < walls.len() {
        if meets(p, q, walls[k].a, walls[k].b) {
            *hint = k;
            return false;
        }
        k += 1;
    }
    true
}

/// The visibility graph of Turner et al. (2001): one vertex for each filled cell, in the order of
/// `cells`, and an edge between two vertices whose centres see each other.
pub fn visibility_graph(walls: &[Wall], grid: &Grid, cells: &[usize]) -> Option<spacedepth::Graph> {
    if cells.len() as u64 >= u32::MAX as u64 {
        return None;
    }
    let mut centres: Vec<Point> = Vec::new();
    for &k in cells {
        centres.push(grid.centre(k)?);
    }
    let mut edges: Vec<u32> = Vec::new();
    let mut hint: usize = 0;
    let mut u = 0;
    while u < centres.len() {
        let mut v = u + 1;
        while v < centres.len() {
            if u as u64 >= u32::MAX as u64 || v as u64 >= u32::MAX as u64 {
                return None;
            }
            if sees_from(walls, centres[u], centres[v], &mut hint) {
                edges.push(u as u32);
                edges.push(v as u32);
            }
            v += 1;
        }
        u += 1;
    }
    spacedepth::Graph::from_edges(centres.len(), &edges)
}

/// A decimal number (as DXF writes it: sign, digits, point, digits, and an optional exponent) in
/// nano-units, rounded half away from zero past the 9th decimal place. None if it is not such a
/// number or is LIMIT or more in magnitude.
pub fn nano(text: &[u8]) -> Option<i64> {
    let mut k = 0;
    while k < text.len() && (text[k] == b' ' || text[k] == b'\t') {
        k += 1;
    }
    let mut negative = false;
    if k < text.len() && (text[k] == b'-' || text[k] == b'+') {
        negative = text[k] == b'-';
        k += 1;
    }
    let mut digits: i128 = 0;
    let mut count = 0;
    let mut fraction: i64 = 0;
    let mut point = false;
    while k < text.len() && ((text[k] >= b'0' && text[k] <= b'9') || (text[k] == b'.' && !point)) {
        if text[k] == b'.' {
            point = true;
        } else {
            if count >= 30 {
                return None;
            }
            digits = digits
                .checked_mul(10)?
                .checked_add((text[k] - b'0') as i128)?;
            count += 1;
            if point {
                fraction = fraction.checked_add(1)?;
            }
        }
        k += 1;
    }
    if count == 0 {
        return None;
    }
    let mut exponent: i64 = 0;
    if k < text.len() && (text[k] == b'e' || text[k] == b'E') {
        k += 1;
        let mut minus = false;
        if k < text.len() && (text[k] == b'-' || text[k] == b'+') {
            minus = text[k] == b'-';
            k += 1;
        }
        let mut seen = false;
        while k < text.len() && text[k] >= b'0' && text[k] <= b'9' {
            if exponent > 1000 {
                return None;
            }
            exponent = exponent
                .checked_mul(10)?
                .checked_add((text[k] - b'0') as i64)?;
            seen = true;
            k += 1;
        }
        if !seen {
            return None;
        }
        if minus {
            exponent = exponent.checked_neg()?;
        }
    }
    while k < text.len() && (text[k] == b' ' || text[k] == b'\t') {
        k += 1;
    }
    if k != text.len() {
        return None;
    }
    // value = digits · 10^(exponent − fraction); in nano-units, digits · 10^(9 + exponent − fraction).
    let shift = exponent.checked_add(9)?.checked_sub(fraction)?;
    let mut value = digits;
    if shift >= 0 {
        if shift > 40 {
            if digits == 0 {
                return Some(0);
            }
            return None;
        }
        let mut s = 0;
        while s < shift {
            value = value.checked_mul(10)?;
            s += 1;
        }
    } else {
        if shift < -40 {
            return Some(0);
        }
        let mut d: i128 = 1;
        let mut s = 0;
        while s < -shift {
            d = d.checked_mul(10)?;
            s += 1;
        }
        if d <= 0 {
            return None;
        }
        value = value.checked_add(d / 2)? / d;
    }
    if value < 0 || value >= LIMIT as i128 {
        return None;
    }
    let v = value as i64;
    Some(if negative { -v } else { v })
}

/// The walls of a DXF drawing, and what was not read as it is drawn.
pub struct Drawing {
    pub walls: Vec<Wall>,
    /// The entities in ENTITIES that are not lines or polylines in the plane of the plan.
    pub other_entities: usize,
    /// The lines and polylines on a layout sheet (paper space), which are not part of the plan.
    pub sheet_entities: usize,
    /// The arcs in polylines (bulges), each read as the straight line between its ends.
    pub arcs: usize,
}

/// The value of the first group with this code in a list of (code, value) groups.
fn group<'a>(groups: &[(&'a [u8], &'a [u8])], code: &[u8]) -> Option<&'a [u8]> {
    for g in groups {
        if g.0 == code {
            return Some(g.1);
        }
    }
    None
}

fn trim(line: &[u8]) -> &[u8] {
    let mut a = 0;
    let mut b = line.len();
    while a < b && (line[a] == b' ' || line[a] == b'\t' || line[a] == b'\r') {
        a += 1;
    }
    while b > a && (line[b - 1] == b' ' || line[b - 1] == b'\t' || line[b - 1] == b'\r') {
        b -= 1;
    }
    &line[a..b]
}

fn point_of(groups: &[(&[u8], &[u8])], xc: &[u8], yc: &[u8]) -> Option<Point> {
    Point::new(nano(group(groups, xc)?)?, nano(group(groups, yc)?)?)
}

/// Adds the walls between consecutive points, and from the last to the first if `closed`.
fn add_path(walls: &mut Vec<Wall>, points: &[Point], closed: bool) {
    let mut k = 0;
    while k < points.len() {
        if k + 1 < points.len() {
            walls.push(Wall {
                a: points[k],
                b: points[k + 1],
            });
        }
        k += 1;
    }
    if closed && points.len() > 2 {
        walls.push(Wall {
            a: points[points.len() - 1],
            b: points[0],
        });
    }
}

/// Is this bit (1, 2, 4, ...) set in the flags of an entity (group 70)?
fn flag(groups: &[(&[u8], &[u8])], bit: i64) -> bool {
    match group(groups, b"70") {
        Some(v) => match nano(v) {
            Some(flags) if flags >= 0 && bit > 0 => (flags / 1000000000 / bit) % 2 == 1,
            _ => false,
        },
        None => false,
    }
}

/// Is the entity on a layout sheet (group 67 is 1), not in the drawing itself?
fn on_sheet(groups: &[(&[u8], &[u8])]) -> bool {
    match group(groups, b"67") {
        Some(v) => match nano(v) {
            Some(space) => space != 0,
            None => false,
        },
        None => false,
    }
}

/// How a polyline lies in the plan, from its extrusion direction (groups 210, 220 and 230; the DXF
/// default is 0, 0, 1).
#[derive(Clone, Copy)]
enum Facing {
    Up,
    /// The direction is 0, 0, -1: by the arbitrary axis algorithm of the DXF reference, the x of the
    /// entity runs against the x of the drawing, and the y of both is the same.
    Down,
    /// The polyline is not in the plane of the plan.
    Tilted,
}

fn facing_of(groups: &[(&[u8], &[u8])]) -> Option<Facing> {
    let x = match group(groups, b"210") {
        Some(v) => nano(v)?,
        None => 0,
    };
    let y = match group(groups, b"220") {
        Some(v) => nano(v)?,
        None => 0,
    };
    let z = match group(groups, b"230") {
        Some(v) => nano(v)?,
        None => 1000000000,
    };
    Some(if x != 0 || y != 0 || z == 0 {
        Facing::Tilted
    } else if z > 0 {
        Facing::Up
    } else {
        Facing::Down
    })
}

/// A point of a polyline in the coordinates of the drawing.
fn placed(p: Point, facing: Facing) -> Option<Point> {
    match facing {
        Facing::Down => Point::new(p.x.checked_neg()?, p.y),
        _ => Some(p),
    }
}

fn is_arc(bulge: &[u8]) -> bool {
    match nano(bulge) {
        Some(b) => b != 0,
        None => false,
    }
}

/// A POLYLINE entity whose VERTEX entities are being read.
struct OpenPolyline {
    closed: bool,
    facing: Facing,
    points: Vec<Point>,
}

/// Reads the walls of an ASCII DXF drawing: LINE, LWPOLYLINE, and POLYLINE with its VERTEX entities,
/// in the ENTITIES section. Other entities are counted, not read (see `Drawing`). None if the text is
/// not well-formed DXF, if the ENTITIES section has no end (the file is cut off), or if a coordinate is
/// not a number in range.
pub fn read_dxf(text: &[u8]) -> Option<Drawing> {
    // Split into lines, then into (code, value) groups.
    let mut lines: Vec<&[u8]> = Vec::new();
    let mut start = 0;
    let mut k = 0;
    while k < text.len() {
        if text[k] == b'\n' {
            lines.push(trim(&text[start..k]));
            start = k + 1;
        }
        k += 1;
    }
    if start < text.len() {
        lines.push(trim(&text[start..]));
    }
    let mut groups: Vec<(&[u8], &[u8])> = Vec::new();
    let mut g = 0;
    while g + 1 < lines.len() {
        groups.push((lines[g], lines[g + 1]));
        g += 2;
    }
    let mut walls: Vec<Wall> = Vec::new();
    let mut other: usize = 0;
    let mut sheet: usize = 0;
    let mut arcs: usize = 0;
    let mut inside = false;
    let mut polyline: Option<OpenPolyline> = None;
    // True while the VERTEX entities belong to a polyline that is not read.
    let mut skipping = false;
    let mut e = 0;
    while e < groups.len() {
        let (code, value) = groups[e];
        if code == b"0" && value == b"SECTION" && e + 1 < groups.len() && groups[e + 1].0 == b"2" {
            inside = groups[e + 1].1 == b"ENTITIES";
            e += 2;
            continue;
        }
        if code == b"0" && value == b"ENDSEC" {
            if let Some(open) = polyline.take() {
                add_path(&mut walls, &open.points, open.closed);
            }
            inside = false;
            e += 1;
            continue;
        }
        if !inside || code != b"0" {
            e += 1;
            continue;
        }
        // An entity: its groups run to the next group with code 0.
        let mut f = e + 1;
        while f < groups.len() && groups[f].0 != b"0" {
            f += 1;
        }
        let body = &groups[e + 1..f];
        if value != b"VERTEX" {
            // A polyline ends at SEQEND, or at the next entity if its SEQEND is not there.
            if let Some(open) = polyline.take() {
                add_path(&mut walls, &open.points, open.closed);
            }
        }
        let drawn = value == b"LINE" || value == b"LWPOLYLINE" || value == b"POLYLINE";
        if value == b"VERTEX" && skipping {
            // Part of a polyline that is counted already.
        } else if value == b"SEQEND" {
            skipping = false;
        } else if drawn && on_sheet(body) {
            sheet = sheet.saturating_add(1);
            skipping = value == b"POLYLINE";
        } else if value == b"LINE" {
            walls.push(Wall {
                a: point_of(body, b"10", b"20")?,
                b: point_of(body, b"11", b"21")?,
            });
        } else if value == b"LWPOLYLINE" {
            let facing = facing_of(body)?;
            if matches!(facing, Facing::Tilted) {
                other = other.saturating_add(1);
                e = f;
                continue;
            }
            let mut points: Vec<Point> = Vec::new();
            let mut x: Option<i64> = None;
            for &(c, v) in body {
                if c == b"10" {
                    x = Some(nano(v)?);
                } else if c == b"20" {
                    points.push(placed(Point::new(x?, nano(v)?)?, facing)?);
                    x = None;
                } else if c == b"42" && is_arc(v) {
                    arcs = arcs.saturating_add(1);
                }
            }
            add_path(&mut walls, &points, flag(body, 1));
        } else if value == b"POLYLINE" {
            let facing = facing_of(body)?;
            // Bits 16 and 64: a mesh, whose vertices are not the points of a path.
            if matches!(facing, Facing::Tilted) || flag(body, 16) || flag(body, 64) {
                other = other.saturating_add(1);
                skipping = true;
            } else {
                skipping = false;
                polyline = Some(OpenPolyline {
                    closed: flag(body, 1),
                    facing,
                    points: Vec::new(),
                });
            }
        } else if value == b"VERTEX" && polyline.is_some() {
            // Bit 16: a control point of a spline, which the path does not go through.
            if !flag(body, 16) {
                let p = point_of(body, b"10", b"20")?;
                if let Some(ref mut open) = polyline {
                    open.points.push(placed(p, open.facing)?);
                }
                if let Some(v) = group(body, b"42") {
                    if is_arc(v) {
                        arcs = arcs.saturating_add(1);
                    }
                }
            }
        } else {
            other = other.saturating_add(1);
        }
        e = f;
    }
    if inside {
        return None;
    }
    Some(Drawing {
        walls,
        other_entities: other,
        sheet_entities: sheet,
        arcs,
    })
}

/// Merge links (Turner 2004, p. 31): each two linked vertices "are considered one point", and
/// "it takes zero visual steps to go between them". Returns the merged graph, with one vertex for
/// each group of linked vertices, and the group of each vertex. The groups follow chains of links.
/// None if a link names a vertex that is not in the graph.
pub fn merge(
    graph: &spacedepth::Graph,
    links: &[(usize, usize)],
) -> Option<(spacedepth::Graph, Vec<usize>)> {
    let n = graph.vertex_count();
    let mut group: Vec<usize> = Vec::new();
    while group.len() < n {
        group.push(group.len());
    }
    for &(a, b) in links {
        if a >= n || b >= n {
            return None;
        }
    }
    // Each round moves the least label one more link along each chain; a chain has fewer links
    // than there are links in all.
    let rounds = links.len().saturating_add(1);
    let mut round = 0;
    while round < rounds {
        for &(a, b) in links {
            if a < group.len() && b < group.len() {
                let least = if group[a] < group[b] {
                    group[a]
                } else {
                    group[b]
                };
                group[a] = least;
                group[b] = least;
            }
        }
        round += 1;
    }
    // Number the groups 0, 1, 2, ... in the order of their least vertex.
    let mut number: Vec<usize> = Vec::new();
    while number.len() < n {
        number.push(usize::MAX);
    }
    let mut count: usize = 0;
    let mut v = 0;
    while v < n {
        let Some(&g) = group.get(v) else { return None };
        if g < number.len() && number[g] == usize::MAX {
            number[g] = count;
            count = count.saturating_add(1);
        }
        v += 1;
    }
    let mut of: Vec<usize> = Vec::new();
    let mut w = 0;
    while w < n {
        let Some(&g) = group.get(w) else { return None };
        if g >= number.len() || number[g] == usize::MAX {
            return None;
        }
        of.push(number[g]);
        w += 1;
    }
    // One edge between two groups for each edge u < x of the graph between them.
    let mut edges: Vec<u32> = Vec::new();
    let mut u = 0;
    while u < n {
        for &x in graph.neighbours(u)? {
            let x = x as usize;
            if u < x && x < of.len() && u < of.len() && of[u] != of[x] {
                if of[u] as u64 >= u32::MAX as u64 || of[x] as u64 >= u32::MAX as u64 {
                    return None;
                }
                edges.push(of[u] as u32);
                edges.push(of[x] as u32);
            }
        }
        u += 1;
    }
    let merged = spacedepth::Graph::from_edges(count, &edges)?;
    Some((merged, of))
}

// ---- Metric analysis (M4): Turner (2004), pp. 13-14 and 18.

/// The square root of n, rounded to the nearest integer (halves cannot occur for integers).
/// Newton's method from a start above the root: about 7 steps for 128 bits.
fn root(n: u128) -> u64 {
    if n == 0 {
        return 0;
    }
    let bits = 128 - n.leading_zeros();
    let shift = (bits + 1) / 2;
    let mut x: u128 = if shift >= 64 {
        18446744073709551615
    } else {
        1u128 << shift
    };
    loop {
        if x == 0 {
            return 0;
        }
        let y = x.saturating_add(n / x) / 2;
        if y >= x {
            break;
        }
        x = y;
    }
    // x is now the largest s with s² ≤ n. (s + ½)² = s² + s + ¼: round up when n − s² > s.
    let s = x;
    let square = s.checked_mul(s).unwrap_or(u128::MAX);
    let up = if n.saturating_sub(square) > s {
        s.saturating_add(1)
    } else {
        s
    };
    if up > 18446744073709551615 {
        18446744073709551615
    } else {
        up as u64
    }
}

/// The squared distance between two points, exactly, in nano-units squared.
pub fn squared_length(p: Point, q: Point) -> u128 {
    let dx = (p.x as i128 - q.x as i128).unsigned_abs();
    let dy = (p.y as i128 - q.y as i128).unsigned_abs();
    (dx * dx).saturating_add(dy * dy)
}

/// The distance between two points in nano-units, rounded to the nearest nano-unit.
pub fn length(p: Point, q: Point) -> u64 {
    root(squared_length(p, q))
}

/// A visibility graph with the length of each edge, computed once (nano-units).
pub struct Weighted {
    start: Vec<usize>,
    to: Vec<u32>,
    weight: Vec<u64>,
}

impl Weighted {
    pub fn new(graph: &spacedepth::Graph, points: &[Point]) -> Option<Weighted> {
        let n = graph.vertex_count();
        if points.len() != n {
            return None;
        }
        let mut start: Vec<usize> = Vec::new();
        let mut to: Vec<u32> = Vec::new();
        let mut weight: Vec<u64> = Vec::new();
        let mut u = 0;
        while u < n {
            start.push(to.len());
            for &w in graph.neighbours(u)? {
                if w as usize >= points.len() || u >= points.len() {
                    return None;
                }
                to.push(w);
                weight.push(length(points[u], points[w as usize]));
            }
            u += 1;
        }
        start.push(to.len());
        Some(Weighted { start, to, weight })
    }
}

/// The metric step depth of Turner (2004, p. 13): the length of the shortest path from `source`
/// through the visibility graph, where each edge costs the distance between its two points.
/// u64::MAX for a vertex that `source` cannot reach. Each edge length is rounded to one nano-unit.
pub fn metric_depths(graph: &Weighted, source: usize) -> Option<Vec<u64>> {
    if graph.start.len() == 0 {
        return None;
    }
    let n = graph.start.len() - 1;
    if source >= n {
        return None;
    }
    let mut dist: Vec<u64> = Vec::new();
    while dist.len() < n {
        dist.push(u64::MAX);
    }
    if source >= dist.len() {
        return None;
    }
    dist[source] = 0;
    // A max-heap of (u64::MAX − distance, vertex) pops the least distance first.
    let mut heap: std::collections::BinaryHeap<(u64, usize)> = std::collections::BinaryHeap::new();
    heap.push((u64::MAX, source));
    while let Some((key, u)) = heap.pop() {
        let du = u64::MAX - key;
        if u >= dist.len() || u + 1 >= graph.start.len() || du > dist[u] {
            continue;
        }
        let mut e = graph.start[u];
        let end = graph.start[u + 1];
        while e < end && e < graph.to.len() && e < graph.weight.len() {
            let w = graph.to[e] as usize;
            if w < dist.len() {
                let nd = du.saturating_add(graph.weight[e]);
                if nd < dist[w] {
                    dist[w] = nd;
                    heap.push((u64::MAX - nd, w));
                }
            }
            e += 1;
        }
    }
    Some(dist)
}

/// The metric measures of one vertex, as exact integers: lengths in nano-units, the second moment
/// in nano-units squared.
#[derive(Clone, Copy)]
pub struct Metric {
    /// The number of vertices that the vertex can reach, itself included.
    pub node_count: u64,
    /// The sum of the shortest metric path lengths to the reached vertices.
    pub total_shortest_path: u128,
    /// The sum of the straight-line distances to the reached vertices.
    pub total_straight_line: u128,
    /// The sum of the distances to the visible vertices (the neighbours).
    pub first_moment: u128,
    /// The sum of the squared distances to the visible vertices.
    pub second_moment: u128,
}

/// The metric measures of vertex v (Turner 2004, pp. 10-11 and 18).
pub fn metric_measures(
    graph: &spacedepth::Graph,
    weighted: &Weighted,
    points: &[Point],
    v: usize,
) -> Option<Metric> {
    let dist = metric_depths(weighted, v)?;
    if v >= points.len() {
        return None;
    }
    let mut k: u64 = 0;
    let mut shortest: u128 = 0;
    let mut straight: u128 = 0;
    let mut u = 0;
    while u < dist.len() && u < points.len() {
        if dist[u] != u64::MAX {
            k = k.saturating_add(1);
            shortest = shortest.saturating_add(dist[u] as u128);
            straight = straight.saturating_add(length(points[v], points[u]) as u128);
        }
        u += 1;
    }
    let mut first: u128 = 0;
    let mut second: u128 = 0;
    for &w in graph.neighbours(v)? {
        let w = w as usize;
        if w >= points.len() {
            return None;
        }
        first = first.saturating_add(length(points[v], points[w]) as u128);
        second = second.saturating_add(squared_length(points[v], points[w]));
    }
    Some(Metric {
        node_count: k,
        total_shortest_path: shortest,
        total_straight_line: straight,
        first_moment: first,
        second_moment: second,
    })
}

// ---- Angular analysis (M4): Turner (2000), CASA Working Paper 23, sections 5.1-5.4.

use std::f64::consts::PI;
const TWO_PI: f64 = 2.0 * PI;
/// A turn of 90° costs 1 (Turner 2004, p. 26; Hillier and Iida 2004).
const QUARTER: f64 = PI / 2.0;

/// A visibility graph with the direction of each directed edge, computed once (radians, −π to π).
pub struct Directed {
    start: Vec<usize>,
    to: Vec<u32>,
    angle: Vec<f64>,
}

impl Directed {
    /// None if two points are 2^53 nano-units or more apart on an axis (a float could not hold it exactly).
    pub fn new(graph: &spacedepth::Graph, points: &[Point]) -> Option<Directed> {
        let n = graph.vertex_count();
        if points.len() != n {
            return None;
        }
        let mut start: Vec<usize> = Vec::new();
        let mut to: Vec<u32> = Vec::new();
        let mut angle: Vec<f64> = Vec::new();
        let mut u = 0;
        while u < n {
            start.push(to.len());
            for &w in graph.neighbours(u)? {
                if w as usize >= points.len() || u >= points.len() {
                    return None;
                }
                let dx = points[w as usize].x as i128 - points[u].x as i128;
                let dy = points[w as usize].y as i128 - points[u].y as i128;
                if dx <= -9007199254740992
                    || dx >= 9007199254740992
                    || dy <= -9007199254740992
                    || dy >= 9007199254740992
                {
                    return None;
                }
                let a = core_math::atan2(dy as i64 as f64, dx as i64 as f64);
                if !a.is_finite() {
                    return None;
                }
                to.push(w);
                angle.push(a);
            }
            u += 1;
        }
        start.push(to.len());
        Some(Directed { start, to, angle })
    }
}

/// The turn from direction a to direction b, from 0 (straight on) to 2 (turning back), 90° = 1.
fn turn(a: f64, b: f64) -> Option<f64> {
    if !a.is_finite() || !b.is_finite() {
        return None;
    }
    let mut d = b - a;
    if !d.is_finite() {
        return None;
    }
    if d < 0.0 {
        d = -d;
    }
    if d > PI {
        d = TWO_PI - d;
    }
    if !d.is_finite() || d < 0.0 {
        return None;
    }
    let t = d / QUARTER;
    if !t.is_finite() {
        return None;
    }
    Some(t)
}

/// A heap key for a non-negative float: its bits sort in the same order as its values.
fn key(d: f64) -> u64 {
    u64::MAX - d.to_bits()
}

/// The angular depth of each vertex from `source`: the least total turn on a path through the
/// visibility graph (Turner 2000, 5.2: "the least change in absolute angle"). The first move is free.
/// With `exact`, the search runs over directed edges (where one stands and which way one faces), so it
/// finds the least total turn. Otherwise each vertex keeps only its best arrival and direction: much
/// faster, never below the exact value. None for a vertex that `source` cannot reach.
pub fn angular_depths(graph: &Directed, source: usize, exact: bool) -> Option<Vec<Option<f64>>> {
    if graph.start.len() == 0 {
        return None;
    }
    let n = graph.start.len() - 1;
    if source >= n || source + 1 >= graph.start.len() {
        return None;
    }
    let mut best: Vec<Option<f64>> = Vec::new();
    while best.len() < n {
        best.push(None);
    }
    if source >= best.len() {
        return None;
    }
    best[source] = Some(0.0);
    let mut heap: std::collections::BinaryHeap<(u64, usize)> = std::collections::BinaryHeap::new();
    if exact {
        // States are directed edges e = (u → to[e]); dist[e] is the least turn to stand at to[e] facing angle[e].
        let m = graph.to.len();
        let mut dist: Vec<f64> = Vec::new();
        while dist.len() < m {
            dist.push(f64::MAX);
        }
        let mut e = graph.start[source];
        while e < graph.start[source + 1] && e < dist.len() {
            dist[e] = 0.0;
            heap.push((key(0.0), e));
            e += 1;
        }
        while let Some((k, e)) = heap.pop() {
            if e >= dist.len() || e >= graph.to.len() || e >= graph.angle.len() {
                continue;
            }
            let d = f64::from_bits(u64::MAX - k);
            if !d.is_finite() || d > dist[e] {
                continue;
            }
            let w = graph.to[e] as usize;
            if w >= best.len() || w + 1 >= graph.start.len() {
                continue;
            }
            match best[w] {
                Some(b) if b <= d => {}
                _ => best[w] = Some(d),
            }
            let mut f = graph.start[w];
            while f < graph.start[w + 1] && f < dist.len() && f < graph.angle.len() {
                let t = turn(graph.angle[e], graph.angle[f])?;
                if !t.is_finite() {
                    return None;
                }
                let nd = d + t;
                if !nd.is_finite() {
                    return None;
                }
                if nd < dist[f] {
                    dist[f] = nd;
                    heap.push((key(nd), f));
                }
                f += 1;
            }
        }
    } else {
        // Each vertex keeps its best arrival and the direction of that arrival.
        let mut facing: Vec<Option<f64>> = Vec::new();
        let mut done: Vec<bool> = Vec::new();
        while facing.len() < n {
            facing.push(None);
            done.push(false);
        }
        heap.push((key(0.0), source));
        while let Some((k, w)) = heap.pop() {
            if w >= n
                || w >= done.len()
                || w >= facing.len()
                || w + 1 >= graph.start.len()
                || done[w]
            {
                continue;
            }
            done[w] = true;
            let d = f64::from_bits(u64::MAX - k);
            if !d.is_finite() {
                continue;
            }
            let here = facing[w];
            let mut f = graph.start[w];
            while f < graph.start[w + 1] && f < graph.to.len() && f < graph.angle.len() {
                let x = graph.to[f] as usize;
                if x < best.len() && x < facing.len() {
                    let cost = match here {
                        Some(a) => turn(a, graph.angle[f])?,
                        None => 0.0,
                    };
                    if !cost.is_finite() {
                        return None;
                    }
                    let nd = d + cost;
                    if !nd.is_finite() {
                        return None;
                    }
                    let better = match best[x] {
                        Some(b) => nd < b,
                        None => true,
                    };
                    if better {
                        best[x] = Some(nd);
                        facing[x] = Some(graph.angle[f]);
                        heap.push((key(nd), x));
                    }
                }
                f += 1;
            }
        }
    }
    Some(best)
}

/// The angular measures of one vertex: the number of reached vertices (itself included) and the
/// total angular separation T_i = Σ_j A(p_ij) (Turner 2000, 5.4).
pub fn angular_totals(graph: &Directed, v: usize, exact: bool) -> Option<(u64, f64)> {
    let depths = angular_depths(graph, v, exact)?;
    let mut k: u64 = 0;
    let mut total: f64 = 0.0;
    for d in &depths {
        if let Some(x) = *d {
            if !x.is_finite() || !total.is_finite() {
                return None;
            }
            k = k.saturating_add(1);
            total = total + x;
            if !total.is_finite() {
                return None;
            }
        }
    }
    Some((k, total))
}
