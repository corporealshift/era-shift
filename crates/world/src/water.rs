//! Water: the sea, rivers and lakes as shapes. Their beds are carved into
//! the ground below the water line (height 0), so "is this point wet" is
//! read off the ground; the shapes say what kind of water it is (a port
//! wants the sea, a mill a river) and give the shoreline its outline.

use crate::geom::*;
use crate::ground::{line_distance, poly_distance, Ground};

/// The water surface's height. Dry land stands above it.
pub const WATER_LEVEL: f32 = 0.0;
/// Height of the bed of open water.
pub const BED: f32 = -0.6;
/// Height of the land just back from a shore.
pub const SHORE: f32 = 0.12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WaterKind {
    Sea,
    River,
    Lake,
}

/// A river: a line it follows and its width.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct River {
    pub line: Vec<P>,
    pub width: f32,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Water {
    /// The sea's shore as a polygon of the open water (empty: no sea).
    pub sea: Vec<P>,
    pub rivers: Vec<River>,
    pub lakes: Vec<Vec<P>>,
    /// Landmass islands carved out of `sea` (dry land inside the sea polygon).
    #[serde(default, deserialize_with = "crate::save::since_14", serialize_with = "crate::save::write_since_14")]
    pub islands: Vec<Vec<P>>,
    /// Its edges filed by where they are, for `edge_distance` (made when
    /// first asked; not saved).
    #[serde(skip)]
    index: Index,
}

/// How far from the water's edge `Water::edge_distance` measures: farther
/// off it says this much (or this much in, inside the water). Nothing asks
/// about water farther off than a few units.
pub const WATER_REACH: f32 = 16.0;

/// The side of a cell of `Index`: this, or for water spread wider than a
/// region (the land beyond one: `mapgen::Beyond`), its extent over
/// `CELLS_ACROSS`.
const CELL: f32 = 4.0;
const CELLS_ACROSS: f32 = 512.0;

/// The water's edges filed by cell (`CELL` square): for each cell, every
/// edge that comes within `WATER_REACH` of any point in it (a river's
/// edges by its centre line, that much farther); and for each row of
/// cells, the sea's and lakes' edges that cross it (for whether a point is
/// inside them). So a point's distance to the water is worked out from
/// the edges near it, the same as from all of them.
#[derive(Clone, Default)]
struct Index(std::sync::OnceLock<std::sync::Arc<Filed>>);

impl std::fmt::Debug for Index {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Index")
    }
}

/// Not part of what makes two waters the same.
impl PartialEq for Index {
    fn eq(&self, _: &Index) -> bool {
        true
    }
}

/// An edge of the water: which shape (0 the sea, 1 + k lake k,
/// `ISLAND + k` island k, or `RIVER + k` river k) and the edge's start.
type Edge = (u32, u32);
const ISLAND: u32 = 1 << 29;
const RIVER: u32 = 1 << 30;

struct Filed {
    /// What it was made from (counts of the shapes and their points), so
    /// water changed since is measured the slow way.
    made_from: (usize, usize, usize, usize, usize),
    lo: P,
    cell: f32,
    nx: usize,
    ny: usize,
    cells: Vec<Vec<Edge>>,
    rows: Vec<Vec<Edge>>,
}

impl Water {
    pub fn new(sea: Vec<P>, rivers: Vec<River>, lakes: Vec<Vec<P>>) -> Water {
        Water { sea, rivers, lakes, islands: Vec::new(), index: Index::default() }
    }

    pub fn with_islands(sea: Vec<P>, islands: Vec<Vec<P>>, rivers: Vec<River>, lakes: Vec<Vec<P>>) -> Water {
        Water { sea, rivers, lakes, islands, index: Index::default() }
    }

    fn shape_counts(&self) -> (usize, usize, usize, usize, usize) {
        let pts = self.sea.len()
            + self.rivers.iter().map(|r| r.line.len()).sum::<usize>()
            + self.lakes.iter().map(|l| l.len()).sum::<usize>()
            + self.islands.iter().map(|l| l.len()).sum::<usize>();
        (self.sea.len(), self.rivers.len(), self.lakes.len(), self.islands.len(), pts)
    }

    /// The ends of an edge.
    fn edge(&self, (shape, k): Edge) -> (P, P) {
        let k = k as usize;
        if shape >= RIVER {
            let l = &self.rivers[(shape - RIVER) as usize].line;
            return (l[k], l[k + 1]);
        }
        if shape >= ISLAND {
            let poly = &self.islands[(shape - ISLAND) as usize];
            return (poly[k], poly[(k + 1) % poly.len()]);
        }
        let poly = if shape == 0 { &self.sea } else { &self.lakes[shape as usize - 1] };
        (poly[k], poly[(k + 1) % poly.len()])
    }

    fn filed(&self) -> Option<&Filed> {
        let f = self.index.0.get_or_init(|| {
            let mut edges: Vec<(Edge, f32)> = Vec::new();
            if self.sea.len() >= 3 {
                edges.extend((0..self.sea.len()).map(|k| ((0, k as u32), 0.0)));
            }
            for (i, l) in self.lakes.iter().enumerate() {
                if l.len() >= 3 {
                    edges.extend((0..l.len()).map(|k| ((1 + i as u32, k as u32), 0.0)));
                }
            }
            for (i, isl) in self.islands.iter().enumerate() {
                if isl.len() >= 3 {
                    edges.extend((0..isl.len()).map(|k| ((ISLAND + i as u32, k as u32), 0.0)));
                }
            }
            for (i, r) in self.rivers.iter().enumerate() {
                edges.extend((0..r.line.len().saturating_sub(1)).map(|k| ((RIVER + i as u32, k as u32), r.width * 0.5)));
            }
            let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
            for &(e, half) in &edges {
                let (a, b) = self.edge(e);
                for q in [a, b] {
                    lo = [lo[0].min(q[0] - half), lo[1].min(q[1] - half)];
                    hi = [hi[0].max(q[0] + half), hi[1].max(q[1] + half)];
                }
            }
            if edges.is_empty() {
                return std::sync::Arc::new(Filed { made_from: self.shape_counts(), lo: [0.0; 2], cell: CELL, nx: 0, ny: 0, cells: Vec::new(), rows: Vec::new() });
            }
            let cell = CELL.max((hi[0] - lo[0]).max(hi[1] - lo[1]) / CELLS_ACROSS);
            let lo = [lo[0] - WATER_REACH - cell, lo[1] - WATER_REACH - cell];
            let (nx, ny) = (((hi[0] + WATER_REACH + cell - lo[0]) / cell).ceil() as usize + 1, ((hi[1] + WATER_REACH + cell - lo[1]) / cell).ceil() as usize + 1);
            let mut cells: Vec<Vec<Edge>> = vec![Vec::new(); nx * ny];
            let mut rows: Vec<Vec<Edge>> = vec![Vec::new(); ny];
            // A point in a cell is within this of its middle.
            let corner = cell * std::f32::consts::FRAC_1_SQRT_2 + 1e-3;
            for &(e, half) in &edges {
                let (a, b) = self.edge(e);
                let r = WATER_REACH + half + corner;
                let i0 = ((a[0].min(b[0]) - r - lo[0]) / cell).floor().max(0.0) as usize;
                let i1 = (((a[0].max(b[0]) + r - lo[0]) / cell).ceil() as usize).min(nx - 1);
                let j0 = ((a[1].min(b[1]) - r - lo[1]) / cell).floor().max(0.0) as usize;
                let j1 = (((a[1].max(b[1]) + r - lo[1]) / cell).ceil() as usize).min(ny - 1);
                for j in j0..=j1 {
                    for i in i0..=i1 {
                        let c = [lo[0] + (i as f32 + 0.5) * cell, lo[1] + (j as f32 + 0.5) * cell];
                        if seg_distance(a, b, c) <= r {
                            cells[j * nx + i].push(e);
                        }
                    }
                }
                if e.0 < RIVER {
                    let r0 = ((a[1].min(b[1]) - lo[1]) / cell).floor().max(0.0) as usize;
                    let r1 = (((a[1].max(b[1]) - lo[1]) / cell).floor() as usize).min(ny - 1);
                    for row in rows.iter_mut().take(r1 + 1).skip(r0) {
                        row.push(e);
                    }
                }
            }
            std::sync::Arc::new(Filed { made_from: self.shape_counts(), lo, cell, nx, ny, cells, rows })
        });
        (f.made_from == self.shape_counts()).then_some(&**f)
    }

    /// Distance from p to the nearest water's edge, negative in the water;
    /// but no more than `WATER_REACH` either way.
    pub fn edge_distance(&self, p: P) -> f32 {
        let (open, river) = self.edge_distances(p);
        open.min(river)
    }

    /// `edge_distance` to the sea and lakes, and to the rivers.
    pub fn edge_distances(&self, p: P) -> (f32, f32) {
        let Some(f) = self.filed() else { return self.edge_distances_slowly(p) };
        let (i, j) = (((p[0] - f.lo[0]) / f.cell).floor(), ((p[1] - f.lo[1]) / f.cell).floor());
        if i < 0.0 || j < 0.0 || i as usize >= f.nx || j as usize >= f.ny {
            // Farther than that from every edge, and outside every shape.
            return (WATER_REACH, WATER_REACH);
        }
        let (i, j) = (i as usize, j as usize);
        // The nearest edge of each shape near p.
        let mut sea = f32::MAX;
        let mut lakes: Vec<(u32, f32)> = Vec::new();
        let mut islands: Vec<(u32, f32)> = Vec::new();
        let mut river = f32::MAX;
        for &e in &f.cells[j * f.nx + i] {
            let (a, b) = self.edge(e);
            let d = seg_distance(a, b, p);
            if e.0 >= RIVER {
                river = river.min(d - self.rivers[(e.0 - RIVER) as usize].width * 0.5);
            } else if e.0 >= ISLAND {
                match islands.iter_mut().find(|l| l.0 == e.0) {
                    Some(l) => l.1 = l.1.min(d),
                    None => islands.push((e.0, d)),
                }
            } else if e.0 == 0 {
                sea = sea.min(d);
            } else {
                match lakes.iter_mut().find(|l| l.0 == e.0) {
                    Some(l) => l.1 = l.1.min(d),
                    None => lakes.push((e.0, d)),
                }
            }
        }
        // Inside the sea, an island, or a lake, by the edges crossing p's row.
        let mut inside: Vec<u32> = Vec::new();
        for &e in &f.rows[j] {
            let (a, b) = self.edge(e);
            if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                match inside.iter().position(|&s| s == e.0) {
                    Some(k) => {
                        inside.swap_remove(k);
                    }
                    None => inside.push(e.0),
                }
            }
        }
        let signed = |shape: u32, d: f32| if inside.contains(&shape) { -d } else { d };
        let mut d = WATER_REACH;
        if self.sea.len() >= 3 {
            let sea_d = signed(0, sea.min(WATER_REACH));
            if sea_d >= 0.0 || self.islands.is_empty() {
                d = d.min(sea_d);
            } else {
                // Inside the sea polygon: check whether p sits on an island cutout.
                let mut on_island: Option<f32> = None;
                let mut to_island = WATER_REACH;
                for k in 0..self.islands.len() as u32 {
                    let sh = ISLAND + k;
                    let near = islands.iter().find(|l| l.0 == sh).map_or(WATER_REACH, |l| l.1.min(WATER_REACH));
                    if inside.contains(&sh) {
                        on_island = Some(on_island.map_or(near, |m| m.max(near)));
                    } else {
                        to_island = to_island.min(near);
                    }
                }
                let eff_sea = if let Some(isl_d) = on_island {
                    isl_d
                } else {
                    -((-sea_d).min(to_island))
                };
                d = d.min(eff_sea);
            }
        }
        for k in 0..self.lakes.len() as u32 {
            let near = lakes.iter().find(|l| l.0 == k + 1).map_or(WATER_REACH, |l| l.1.min(WATER_REACH));
            d = d.min(signed(k + 1, near));
        }
        (d.max(-WATER_REACH), WATER_REACH.min(river).max(-WATER_REACH))
    }

    /// `edge_distances` from every edge (the water changed since it was
    /// filed).
    pub(crate) fn edge_distances_slowly(&self, p: P) -> (f32, f32) {
        let (mut d, mut r) = (f32::MAX, f32::MAX);
        if self.sea.len() >= 3 {
            let sea_d = poly_distance(&self.sea, p).clamp(-WATER_REACH, WATER_REACH);
            if sea_d >= 0.0 || self.islands.is_empty() {
                d = d.min(sea_d);
            } else {
                let mut on_island: Option<f32> = None;
                let mut to_island = WATER_REACH;
                for isl in &self.islands {
                    if isl.len() < 3 {
                        continue;
                    }
                    let id = poly_distance(isl, p).clamp(-WATER_REACH, WATER_REACH);
                    if id < 0.0 {
                        on_island = Some(on_island.map_or(-id, |m| m.max(-id)));
                    } else {
                        to_island = to_island.min(id);
                    }
                }
                let eff_sea = if let Some(isl_d) = on_island {
                    isl_d
                } else {
                    -((-sea_d).min(to_island))
                };
                d = d.min(eff_sea);
            }
        }
        for rv in &self.rivers {
            r = r.min(line_distance(&rv.line, p) - rv.width * 0.5);
        }
        for l in &self.lakes {
            d = d.min(poly_distance(l, p));
        }
        (d.clamp(-WATER_REACH, WATER_REACH), r.clamp(-WATER_REACH, WATER_REACH))
    }

    /// Signed distance from `p` to the open sea (accounting for island cutouts):
    /// negative in open sea, positive on dry land (including islands).
    pub fn sea_distance(&self, p: P) -> f32 {
        if self.sea.len() < 3 {
            return f32::MAX;
        }
        let sea_d = poly_distance(&self.sea, p);
        if sea_d >= 0.0 || self.islands.is_empty() {
            return sea_d;
        }
        let mut on_island: Option<f32> = None;
        let mut to_island = f32::MAX;
        for isl in &self.islands {
            if isl.len() < 3 {
                continue;
            }
            let id = poly_distance(isl, p);
            if id < 0.0 {
                on_island = Some(on_island.map_or(-id, |m| m.max(-id)));
            } else {
                to_island = to_island.min(id);
            }
        }
        if let Some(isl_d) = on_island {
            isl_d
        } else {
            -((-sea_d).min(to_island))
        }
    }

    /// What water p is in, if any.
    pub fn kind_at(&self, p: P) -> Option<WaterKind> {
        if self.sea.len() >= 3 && poly_distance(&self.sea, p) < 0.0 {
            let on_island = self.islands.iter().any(|isl| isl.len() >= 3 && poly_distance(isl, p) < 0.0);
            if !on_island {
                return Some(WaterKind::Sea);
            }
        }
        if self.rivers.iter().any(|r| line_distance(&r.line, p) < r.width * 0.5) {
            return Some(WaterKind::River);
        }
        if self.lakes.iter().any(|l| poly_distance(l, p) < 0.0) {
            return Some(WaterKind::Lake);
        }
        None
    }

    /// Carve every bed into the ground: below the water line inside, rising
    /// to the shore over `bank` units outside.
    pub fn carve(&self, g: &mut Ground, bank: f32) {
        let size = g.size;
        g.height.each_near([0.0, 0.0], size, 0.0, |p, h| {
            let d = self.edge_distance(p);
            // The height crosses the water line exactly at the edge (so the
            // shore follows the shape, not the samples): shelving down to
            // the bed inside, rising to the natural ground over the bank.
            if d < 0.0 {
                *h = (WATER_LEVEL + d * SHELF).max(BED);
            } else if d < bank {
                let t = d / bank;
                let t = t * t * (3.0 - 2.0 * t);
                *h = WATER_LEVEL + d * SHELF + (*h - WATER_LEVEL - d * SHELF) * t;
            }
        });
    }

    /// Natural regional water carving: deep concave riverbeds beneath rivers,
    /// smoothly shelving ocean/lake seabeds, distinct natural riverbanks, and
    /// terrain that slopes gently upward away from every river, lake, and shore.
    pub fn carve_regional(&self, g: &mut Ground) {
        let _ = self.edge_distance([0.0, 0.0]); // warm spatial index once before parallel reads
        let (nx, ny, step) = (g.height.nx, g.height.ny, g.height.step);
        let smooth = |e0: f32, e1: f32, x: f32| {
            let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let src = g.height.v.clone();
        let rows = crate::par::map(ny, 8, |j| {
            let y = j as f32 * step;
            let mut row = Vec::with_capacity(nx);
            for i in 0..nx {
                let p = [i as f32 * step, y];
                let h0 = src[j * nx + i];
                let (open_d, riv_d) = self.edge_distances(p);
                let h = if open_d < 0.0 && open_d <= riv_d {
                    // Sea or lake bed: smooth exponential coastal shelf down to -1.25u.
                    (-1.25 * (1.0 - (open_d * 0.45).exp())).max(-1.25)
                } else if riv_d < 0.0 {
                    // Concave recessed riverbed: deeper channel floor down to -0.95u.
                    let depth = ((-riv_d / 1.35).min(1.0)).powf(0.65);
                    -0.95 * depth
                } else {
                    // Dry land: natural riverbank crest + gentle continuous upward valley/coastal slope!
                    let riv_rise = 0.34 * smooth(0.0, 2.4, riv_d) + 0.48 * smooth(2.4, 20.0, riv_d);
                    let open_rise = 0.28 * smooth(0.0, 3.2, open_d) + 0.42 * smooth(3.2, 20.0, open_d);
                    let shore_rise = riv_rise.min(open_rise);
                    let d_min = open_d.min(riv_d);
                    let bt = smooth(0.0, 3.5, d_min);
                    shore_rise + (h0 - shore_rise).max(0.0) * bt
                };
                row.push(h);
            }
            row
        });
        for (j, row) in rows.into_iter().enumerate() {
            g.height.v[j * nx..(j + 1) * nx].copy_from_slice(&row);
        }
    }
}

/// Distance from p to the segment a..b (as `line_distance` and
/// `poly_distance` measure it, to the same last bit).
pub fn seg_distance(a: P, b: P, p: P) -> f32 {
    let ab = sub(b, a);
    let f = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-12)).clamp(0.0, 1.0);
    dist(p, lerp(a, b, f))
}

/// How steeply a shore shelves, height per unit from the edge.
const SHELF: f32 = 0.6;

/// Is the ground at p under water?
pub fn wet(g: &Ground, p: P) -> bool {
    g.height(p) < WATER_LEVEL
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_river_is_wet_and_its_banks_are_dry() {
        let mut g = Ground::flat([20.0, 20.0]);
        g.height.v.iter_mut().for_each(|h| *h = 1.0);
        let w = Water { rivers: vec![River { line: vec![[0.0, 10.0], [20.0, 10.0]], width: 2.0 }], ..Default::default() };
        w.carve(&mut g, 2.0);
        assert!(wet(&g, [5.0, 10.0]));
        assert!(wet(&g, [5.0, 10.8]));
        assert!(!wet(&g, [5.0, 11.3]));
        assert!(g.height([5.0, 12.0]) < 1.0, "the bank slopes down");
        assert!((g.height([5.0, 15.0]) - 1.0).abs() < 1e-4);
        assert_eq!(w.kind_at([5.0, 10.2]), Some(WaterKind::River));
        assert_eq!(w.kind_at([5.0, 14.0]), None);
    }

    #[test]
    fn the_water_beyond_a_region_filed_coarsely_measures_as_all_its_edges_do() {
        for seed in [1, 47] {
            let m = crate::Map::region(seed);
            let w = &m.beyond.as_ref().expect("a region has land beyond").water;
            let filed = w.filed().expect("filed");
            assert!(filed.cell > CELL, "seed {seed}: cells of {}", filed.cell);
            let (mut n, mut near) = (0, 0);
            let mut y = -900.13;
            while y < 1400.0 {
                let mut x = -900.37;
                while x < 1400.0 {
                    let (fast, slow) = (w.edge_distances([x, y]), w.edge_distances_slowly([x, y]));
                    assert_eq!((fast.0.to_bits(), fast.1.to_bits()), (slow.0.to_bits(), slow.1.to_bits()), "seed {seed} at {x},{y}: {fast:?} filed, {slow:?} from every edge");
                    n += 1;
                    near += (slow.0.min(slow.1).abs() < WATER_REACH) as usize;
                    x += 7.3;
                }
                y += 7.1;
            }
            assert!(near > n / 60, "seed {seed}: only {near} of {n} points near water");
        }
    }

    #[test]
    fn the_water_filed_measures_as_all_its_edges_do() {
        for seed in [1, 9, 23, 47] {
            let m = crate::Map::new(seed);
            let [w, h] = m.size();
            let (mut n, mut near) = (0, 0);
            let mut y = -20.13;
            while y < h + 20.0 {
                let mut x = -20.37;
                while x < w + 20.0 {
                    let (fast, slow) = (m.water.edge_distances([x, y]), m.water.edge_distances_slowly([x, y]));
                    assert_eq!((fast.0.to_bits(), fast.1.to_bits()), (slow.0.to_bits(), slow.1.to_bits()), "seed {seed} at {x},{y}: {fast:?} filed, {slow:?} from every edge");
                    n += 1;
                    near += (slow.0.min(slow.1).abs() < WATER_REACH) as usize;
                    x += 0.61;
                }
                y += 0.59;
            }
            assert!(near > n / 20, "seed {seed}: only {near} of {n} points near water");
        }
        // Water added after it was filed is measured from every edge.
        let mut m = crate::Map::new(1);
        let p = [40.0, 40.0];
        let before = m.water.edge_distance(p);
        m.water.lakes.push(vec![[39.0, 39.0], [41.0, 39.0], [41.0, 41.0], [39.0, 41.0]]);
        assert!(m.water.edge_distance(p) < 0.0 && before > 0.0);
    }
}
