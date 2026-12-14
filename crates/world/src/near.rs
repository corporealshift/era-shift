//! What is near a point, without looking at everything: square cells over
//! the town holding the points (plot centres, buildings) or the ways that
//! fall in each. Built afresh when needed (a tick builds its own); they
//! are indexes, not state.
//!
//! A query gives the candidates whose cells the search square touches, in
//! ascending order, and callers keep their own exact distance tests. So a
//! loop over the candidates finds what a loop over everything would, in
//! the same order: sums come out the same to the last bit.

use crate::geom::*;
use crate::net::{bbox, Net, Seg};

/// Cells over a box, each listing the items in it.
struct Cells {
    lo: P,
    size: f32,
    nx: usize,
    ny: usize,
    items: Vec<Vec<u32>>,
}

impl Cells {
    fn new(lo: P, hi: P, size: f32) -> Cells {
        let nx = (((hi[0] - lo[0]) / size).floor() as usize + 1).max(1);
        let ny = (((hi[1] - lo[1]) / size).floor() as usize + 1).max(1);
        Cells { lo, size, nx, ny, items: vec![Vec::new(); nx * ny] }
    }

    /// The cells' range (inclusive) a box touches, clamped to the grid.
    fn range(&self, lo: P, hi: P) -> Option<(usize, usize, usize, usize)> {
        let f = |v: f32, o: f32, n: usize| ((v - o) / self.size).floor().clamp(-1.0, n as f32) as i64;
        let (x0, x1) = (f(lo[0], self.lo[0], self.nx), f(hi[0], self.lo[0], self.nx));
        let (y0, y1) = (f(lo[1], self.lo[1], self.ny), f(hi[1], self.lo[1], self.ny));
        if x1 < 0 || y1 < 0 || x0 >= self.nx as i64 || y0 >= self.ny as i64 {
            return None;
        }
        let c = |v: i64, n: usize| v.clamp(0, n as i64 - 1) as usize;
        Some((c(x0, self.nx), c(x1, self.nx), c(y0, self.ny), c(y1, self.ny)))
    }

    fn insert(&mut self, lo: P, hi: P, k: usize) {
        if let Some((x0, x1, y0, y1)) = self.range(lo, hi) {
            for y in y0..=y1 {
                for x in x0..=x1 {
                    self.items[y * self.nx + x].push(k as u32);
                }
            }
        }
    }

    /// Items in the cells the box touches, ascending, each once.
    fn touching(&self, lo: P, hi: P, out: &mut Vec<usize>) {
        out.clear();
        if let Some((x0, x1, y0, y1)) = self.range(lo, hi) {
            for y in y0..=y1 {
                for x in x0..=x1 {
                    out.extend(self.items[y * self.nx + x].iter().map(|&k| k as usize));
                }
            }
        }
        out.sort_unstable();
        out.dedup();
    }
}

/// Points (plot centres, buildings, sites), by index.
pub struct Points {
    cells: Cells,
}

impl Points {
    /// Index `pts` (any order; `None` for the ones to leave out) in cells
    /// `size` across: about the radius it will be asked about.
    pub fn new(pts: &[Option<P>], size: f32) -> Points {
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in pts.iter().flatten() {
            lo = [lo[0].min(p[0]), lo[1].min(p[1])];
            hi = [hi[0].max(p[0]), hi[1].max(p[1])];
        }
        if lo[0] > hi[0] {
            (lo, hi) = ([0.0; 2], [0.0; 2]);
        }
        let mut cells = Cells::new(lo, hi, size.max(0.25));
        for (k, p) in pts.iter().enumerate() {
            if let Some(p) = p {
                cells.insert(*p, *p, k);
            }
        }
        Points { cells }
    }

    /// Every point within `r` of `p` and some beyond, ascending.
    pub fn around(&self, p: P, r: f32, out: &mut Vec<usize>) {
        self.cells.touching([p[0] - r, p[1] - r], [p[0] + r, p[1] + r], out);
    }
}

/// The ways (segments of the net), by the box round each curve.
pub struct Ways {
    cells: Cells,
    /// Each segment's `samples`, made once.
    samples: Vec<Vec<(f32, P)>>,
}

/// Cell size for the ways: about a short street's length.
const WAY_CELL: f32 = 4.0;

impl Ways {
    pub fn new(net: &Net) -> Ways {
        let boxes: Vec<(P, P)> = (0..net.segs.len()).map(|s| bbox(&net.bez(s))).collect();
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for (l, h) in &boxes {
            lo = [lo[0].min(l[0]), lo[1].min(l[1])];
            hi = [hi[0].max(h[0]), hi[1].max(h[1])];
        }
        if lo[0] > hi[0] {
            (lo, hi) = ([0.0; 2], [0.0; 2]);
        }
        let mut cells = Cells::new(lo, hi, WAY_CELL);
        for (s, (l, h)) in boxes.into_iter().enumerate() {
            cells.insert(l, h, s);
        }
        Ways { cells, samples: (0..net.segs.len()).map(|s| samples(&net.bez(s))).collect() }
    }

    /// Every segment whose box comes within `r` of `p`, and some others,
    /// ascending.
    pub fn around(&self, p: P, r: f32, out: &mut Vec<usize>) {
        self.cells.touching([p[0] - r, p[1] - r], [p[0] + r, p[1] + r], out);
    }

    /// `Net::nearest_on`, looking only at the segments near `p`: the same
    /// answer.
    pub fn nearest_on(&self, net: &Net, p: P, r: f32, ok: impl Fn(&Seg) -> bool) -> Option<(usize, f32, P, f32)> {
        let mut cand = Vec::new();
        self.around(p, r, &mut cand);
        net.nearest_sampled(&cand, p, r, ok, |s, _| std::borrow::Cow::Borrowed(&self.samples[s]))
    }

    /// `route::spot_near` by this index: the same answer.
    pub fn spot_near(&self, net: &Net, p: P, r: f32) -> Option<crate::route::Spot> {
        let (s, t, _, _) = self.nearest_on(net, p, r, |g| g.way.is_road() && g.way != crate::net::Way::Expressway)?;
        crate::route::spot_at(net, s, t)
    }
}

/// What a tick looks things up in, built at its start. It holds while
/// the plots and the ways stand as they did: up to the tick's migration,
/// growth and merging, which add, merge and pull down buildings.
pub struct Tick {
    pub ways: Ways,
    /// Plots with a parking lot.
    pub parking: Points,
    /// Plots with a building standing (abandoned or not).
    pub built: Points,
    /// The farthest any plot's corner lies from its centre: a plot that
    /// overlaps a shape has its centre within this of the shape.
    pub plot_reach: f32,
}

impl Tick {
    pub fn new(g: &crate::game::Game) -> Tick {
        let parking: Vec<Option<P>> = g.plots.iter().map(|p| p.parking.then_some(p.centre)).collect();
        let built: Vec<Option<P>> = g.plots.iter().map(|p| p.building.is_some().then_some(p.centre)).collect();
        let plot_reach = g.plots.iter().flat_map(|p| p.poly.iter().map(|&q| dist(q, p.centre))).fold(0.0f32, f32::max);
        Tick { ways: Ways::new(&g.net), parking: Points::new(&parking, crate::plots::PARKING_REACH), built: Points::new(&built, 4.0), plot_reach }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    use crate::net::Way;

    #[test]
    fn the_index_finds_what_a_full_search_finds() {
        let mut g = Game::open(9);
        g.money = 1e9;
        g.year_set(1950);
        for k in 0..6 {
            let y = 40.0 + 3.0 * k as f32;
            g.build_way(&straight([30.0, y], [70.0, y + 4.0]), Way::Street, false);
        }
        g.build_way(&bent([35.0, 30.0], [50.0, 70.0], [60.0, 35.0]), Way::Avenue, false);
        let w = Ways::new(&g.net);
        let mut n = 0;
        for i in 0..120 {
            for j in 0..120 {
                let p = [20.0 + i as f32 * 0.5, 25.0 + j as f32 * 0.5];
                for r in [0.5, 1.6, 3.0] {
                    let all = g.net.nearest_on(p, r, |s| s.way.is_road());
                    let fast = w.nearest_on(&g.net, p, r, |s| s.way.is_road());
                    assert_eq!(all.map(|x| (x.0, x.1.to_bits())), fast.map(|x| (x.0, x.1.to_bits())), "{p:?} {r}");
                    n += all.is_some() as usize;
                    assert_eq!(crate::route::spot_near(&g.net, p, r), w.spot_near(&g.net, p, r));
                }
            }
        }
        assert!(n > 1000, "{n}");
        // Points: everything within r is among the candidates.
        let pts: Vec<Option<P>> = g.plots.iter().map(|p| Some(p.centre)).collect();
        let idx = Points::new(&pts, 3.5);
        let mut out = Vec::new();
        for (k, p) in g.plots.iter().enumerate().step_by(7) {
            idx.around(p.centre, 3.5, &mut out);
            let want: Vec<usize> = (0..pts.len()).filter(|&j| dist(g.plots[j].centre, p.centre) <= 3.5).collect();
            assert!(want.iter().all(|j| out.binary_search(j).is_ok()), "{k}");
            assert!(out.windows(2).all(|w| w[0] < w[1]));
        }
    }
}
