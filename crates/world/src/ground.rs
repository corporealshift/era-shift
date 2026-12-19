//! The ground: a height field sampled every `STEP` units and read at any
//! point by interpolation, and coarse value fields (woods now; later land
//! value, pollution and the like). These are measurements of the land,
//! not places to build: nothing in the game stands "on a sample".

use crate::geom::{dist, dot, len, lerp, sub, P};

/// Spacing of the height samples.
pub const STEP: f32 = 0.25;

/// Values sampled on a regular lattice over the map, read anywhere by
/// bilinear interpolation.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Field {
    /// Lattice points across and down, and the spacing between them.
    pub nx: usize,
    pub ny: usize,
    pub step: f32,
    pub v: Vec<f32>,
}

impl Field {
    /// A field covering a map `size` units across, `step` apart, all `fill`.
    pub fn new(size: P, step: f32, fill: f32) -> Field {
        let nx = (size[0] / step).ceil() as usize + 1;
        let ny = (size[1] / step).ceil() as usize + 1;
        Field { nx, ny, step, v: vec![fill; nx * ny] }
    }

    pub fn at(&self, i: usize, j: usize) -> f32 {
        self.v[j.min(self.ny - 1) * self.nx + i.min(self.nx - 1)]
    }

    pub fn set(&mut self, i: usize, j: usize, v: f32) {
        let k = j * self.nx + i;
        self.v[k] = v;
    }

    /// A hash of the values in each tile `tile` lattice points across
    /// (by rows of tiles), to tell where they've changed.
    pub(crate) fn tile_hashes(&self, tile: usize) -> Vec<u64> {
        const PRIME: u64 = 0x100_0000_01b3;
        const START: [u64; 4] = [0xcbf2_9ce4_8422_2325, 0x8422_2325_cbf2_9ce4, 0x9ce4_8422_2325_cbf2, 0x2325_cbf2_9ce4_8422];
        let (tx, ty) = (self.nx.div_ceil(tile), self.ny.div_ceil(tile));
        let mut out = vec![0u64; tx * ty];
        // Four running hashes a tile (each value going to one by its
        // place in the row), so they don't wait on each other.
        let mut lanes = vec![START; tx];
        for j in 0..self.ny {
            if j % tile == 0 {
                lanes.iter_mut().for_each(|l| *l = START);
            }
            let row = &self.v[j * self.nx..(j + 1) * self.nx];
            for (l, run) in lanes.iter_mut().zip(row.chunks(tile)) {
                let (quads, rest) = run.as_chunks::<4>();
                for q in quads {
                    for k in 0..4 {
                        l[k] = (l[k] ^ q[k].to_bits() as u64).wrapping_mul(PRIME);
                    }
                }
                for (k, v) in rest.iter().enumerate() {
                    l[k] = (l[k] ^ v.to_bits() as u64 ^ 0xff00_0000_0000).wrapping_mul(PRIME);
                }
            }
            if j % tile == tile - 1 || j + 1 == self.ny {
                for (ti, l) in lanes.iter().enumerate() {
                    out[(j / tile) * tx + ti] = l[1..].iter().fold(l[0], |h, &x| ((h ^ x).wrapping_mul(PRIME)).rotate_left(29));
                }
            }
        }
        out
    }

    /// Where lattice point (i, j) is on the map.
    pub fn pos(&self, i: usize, j: usize) -> P {
        [i as f32 * self.step, j as f32 * self.step]
    }

    /// The value at any point (clamped to the map).
    pub fn sample(&self, p: P) -> f32 {
        let fx = (p[0] / self.step).clamp(0.0, (self.nx - 1) as f32);
        let fy = (p[1] / self.step).clamp(0.0, (self.ny - 1) as f32);
        let (i, j) = (fx.floor() as usize, fy.floor() as usize);
        let (u, v) = (fx - i as f32, fy - j as f32);
        let a = self.at(i, j) * (1.0 - u) + self.at(i + 1, j) * u;
        let b = self.at(i, j + 1) * (1.0 - u) + self.at(i + 1, j + 1) * u;
        a * (1.0 - v) + b * v
    }

    /// The steepest rise at p, units up per unit across.
    pub fn gradient(&self, p: P) -> P {
        let e = self.step * 0.5;
        [
            (self.sample([p[0] + e, p[1]]) - self.sample([p[0] - e, p[1]])) / (2.0 * e),
            (self.sample([p[0], p[1] + e]) - self.sample([p[0], p[1] - e])) / (2.0 * e),
        ]
    }

    /// Apply `f(point, value)` to every lattice point within `r` of a box.
    pub fn each_near(&mut self, lo: P, hi: P, r: f32, mut f: impl FnMut(P, &mut f32)) {
        let i0 = (((lo[0] - r) / self.step).floor().max(0.0)) as usize;
        let j0 = (((lo[1] - r) / self.step).floor().max(0.0)) as usize;
        let i1 = (((hi[0] + r) / self.step).ceil() as usize).min(self.nx - 1);
        let j1 = (((hi[1] + r) / self.step).ceil() as usize).min(self.ny - 1);
        for j in j0..=j1 {
            for i in i0..=i1 {
                let p = self.pos(i, j);
                let k = j * self.nx + i;
                f(p, &mut self.v[k]);
            }
        }
    }
}

/// The land's shape: heights, and how wooded it is.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Ground {
    pub size: P,
    pub height: Field,
    /// Natural woodland, 0 bare to 1 dense (a unit apart).
    pub woods: Field,
    /// The ground as drawn (see `Look`).
    #[serde(skip)]
    pub look: Look,
    /// How many times the player has reshaped it (see `Edits`).
    #[serde(skip)]
    pub edits: Edits,
}

/// A count of the player's reshapings of the ground (the levelling tool,
/// and undoing it), so the front end knows to draw the ground again when
/// nothing else about the town has changed. Not saved, and no part of
/// what makes two grounds the same.
#[derive(Clone, Copy, Debug, Default)]
pub struct Edits(pub u32);

impl PartialEq for Edits {
    fn eq(&self, _: &Edits) -> bool {
        true
    }
}

/// The ground as it's drawn, where that differs from `Ground::height`
/// (what the rules read: the plots, the views, the slopes): under each
/// way exactly at the way's height, as it's drawn, easing back to the
/// ground beside it. Made again whenever the ways or the ground change
/// (`Game::refresh_plots`), so it never goes into a save, and the rules
/// never see it.
/// With it, what it was drawn from (so it's drawn again only where that
/// has changed).
#[derive(Clone, Debug, Default)]
pub struct Look(pub Option<Field>, pub(crate) crate::redraw::Kept);

impl PartialEq for Look {
    /// Made from the rest, so no part of what makes two grounds the same.
    fn eq(&self, _: &Look) -> bool {
        true
    }
}

impl Ground {
    pub fn flat(size: P) -> Ground {
        Ground { size, height: Field::new(size, STEP, 0.0), woods: Field::new(size, 1.0, 0.0), look: Look::default(), edits: Edits::default() }
    }

    pub fn height(&self, p: P) -> f32 {
        self.height.sample(p)
    }

    /// The ground as drawn (see `Look`).
    pub fn drawn(&self) -> &Field {
        self.look.0.as_ref().unwrap_or(&self.height)
    }

    /// How steep the ground is at p (rise over run).
    pub fn slope(&self, p: P) -> f32 {
        len(self.height.gradient(p))
    }

    pub fn inside(&self, p: P) -> bool {
        p[0] >= 0.0 && p[1] >= 0.0 && p[0] <= self.size[0] && p[1] <= self.size[1]
    }

    /// Level the ground to `y` inside a polygon, blending back to the
    /// natural slope over `blend` units outside it (for a building's pad
    /// or a road's bed).
    pub fn level(&mut self, poly: &[P], y: f32, blend: f32) {
        let (mut lo, mut hi) = (poly[0], poly[0]);
        for q in poly {
            lo = [lo[0].min(q[0]), lo[1].min(q[1])];
            hi = [hi[0].max(q[0]), hi[1].max(q[1])];
        }
        self.height.each_near(lo, hi, blend, |p, h| {
            let d = poly_distance(poly, p);
            let t = if d <= 0.0 { 1.0 } else if blend > 0.0 { (1.0 - d / blend).max(0.0) } else { 0.0 };
            let t = t * t * (3.0 - 2.0 * t);
            *h += (y - *h) * t;
        });
    }
}

impl Ground {
    /// Lay a way's bed in the ground: within `half` of `line` (its centre
    /// line, each point with the bed's height there), the ground takes
    /// the bed's height at the nearest point along it, easing back to its
    /// own over `blend` beyond. (All at once, so none of it pulls the
    /// rest off its height, as levelling it a piece at a time would.)
    pub fn lay_bed(&mut self, line: &[(P, f32)], half: f32, blend: f32) {
        self.lay_bed_by(line, half, 0.0, blend, |_, _| true)
    }

    /// As `lay_bed`, but beyond `half` the ground lies level with the bed
    /// out `flat` more before it eases back, and only where `eases(k,
    /// left)`, for the point of `line` it's nearest and its side:
    /// elsewhere it keeps its own height (a wall at the bed's edge holds
    /// it).
    pub fn lay_bed_by(&mut self, line: &[(P, f32)], half: f32, flat: f32, blend: f32, eases: impl Fn(usize, bool) -> bool) {
        self.lay_bed_cut(line, half, flat, blend, [false, false], eases);
    }

    /// As `lay_bed_by`, cutting off cleanly square at `line`'s start/end when
    /// `cut_ends` is set (where a road meets a bridge, deck, or tunnel) and
    /// never lifting already-underwater riverbed vertices out of the water.
    pub fn lay_bed_cut(&mut self, line: &[(P, f32)], half: f32, flat: f32, blend: f32, cut_ends: [bool; 2], eases: impl Fn(usize, bool) -> bool) {
        if line.len() < 2 {
            return;
        }
        let (mut lo, mut hi) = (line[0].0, line[0].0);
        for (q, _) in line {
            lo = [lo[0].min(q[0]), lo[1].min(q[1])];
            hi = [hi[0].max(q[0]), hi[1].max(q[1])];
        }
        let n = line.len();
        let start_out = crate::geom::norm(sub(line[0].0, line[1].0));
        let end_out = crate::geom::norm(sub(line[n - 1].0, line[n - 2].0));
        self.height.each_near(lo, hi, half + flat + blend, |p, h| {
            // Never fill in riverbeds, lakes, or sea along a shoreline or bridge abutment.
            if *h < crate::water::WATER_LEVEL {
                return;
            }
            if cut_ends[0] && dot(sub(p, line[0].0), start_out) > 0.0 {
                return;
            }
            if cut_ends[1] && dot(sub(p, line[n - 1].0), end_out) > 0.0 {
                return;
            }
            let (mut d, mut y, mut at, mut left) = (f32::MAX, 0.0, 0, false);
            for (k, w) in line.windows(2).enumerate() {
                let ((a, ya), (b, yb)) = (w[0], w[1]);
                let ab = sub(b, a);
                let f = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-12)).clamp(0.0, 1.0);
                let e = dist(p, lerp(a, b, f));
                if e < d {
                    (d, y, at, left) = (e, ya + (yb - ya) * f, if f < 0.5 { k } else { k + 1 }, dot(sub(p, a), crate::geom::left(ab)) > 0.0);
                }
            }
            let e = d - half;
            if e > 0.0 && !eases(at, left) {
                return;
            }
            let e = if e > 0.0 { (e - flat).max(0.0) } else { e };
            let t = if e <= 0.0 { 1.0 } else if blend > 0.0 { (1.0 - e / blend).max(0.0) } else { 0.0 };
            let t = t * t * (3.0 - 2.0 * t);
            *h += (y - *h) * t;
        });
    }
}

/// Distance from p to a polygon's outline, negative inside.
pub fn poly_distance(poly: &[P], p: P) -> f32 {
    let n = poly.len();
    let mut best = f32::MAX;
    let mut inside = false;
    for k in 0..n {
        let (a, b) = (poly[k], poly[(k + 1) % n]);
        let ab = sub(b, a);
        let f = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-12)).clamp(0.0, 1.0);
        best = best.min(dist(p, lerp(a, b, f)));
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            inside = !inside;
        }
    }
    if inside { -best } else { best }
}

/// Distance from p to a polyline.
pub fn line_distance(line: &[P], p: P) -> f32 {
    line.windows(2)
        .map(|w| {
            let ab = sub(w[1], w[0]);
            let f = (dot(sub(p, w[0]), ab) / dot(ab, ab).max(1e-12)).clamp(0.0, 1.0);
            dist(p, lerp(w[0], w[1], f))
        })
        .fold(f32::MAX, f32::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_interpolate_between_samples() {
        let mut f = Field::new([4.0, 4.0], 1.0, 0.0);
        f.set(1, 1, 2.0);
        assert!((f.sample([1.0, 1.0]) - 2.0).abs() < 1e-6);
        assert!((f.sample([1.5, 1.0]) - 1.0).abs() < 1e-6);
        assert!((f.sample([0.5, 0.5]) - 0.5).abs() < 1e-6);
        assert_eq!(f.sample([-3.0, 9.0]), 0.0);
    }

    #[test]
    fn levelling_flattens_a_pad_and_blends_out() {
        let mut g = Ground::flat([20.0, 20.0]);
        g.height.v.iter_mut().for_each(|h| *h = 1.0);
        let pad = [[8.0, 8.0], [12.0, 8.0], [12.0, 11.0], [8.0, 11.0]];
        g.level(&pad, 0.2, 2.0);
        assert!((g.height([10.0, 9.5]) - 0.2).abs() < 1e-4);
        let mid = g.height([13.0, 9.5]);
        assert!(mid > 0.2 && mid < 1.0, "{mid}");
        assert!((g.height([15.0, 9.5]) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn polygon_distance_is_signed() {
        let sq = [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]];
        assert!((poly_distance(&sq, [1.0, 1.0]) + 1.0).abs() < 1e-6);
        assert!((poly_distance(&sq, [3.0, 1.0]) - 1.0).abs() < 1e-6);
    }
}
