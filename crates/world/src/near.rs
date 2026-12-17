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

/// Where each plot meets the roads (`Ways::spot_near` from the middle of
/// its front), kept from one tick to the next with a hash of all it was
/// worked out from: every way's curve, kind and whether plots front it,
/// and every plot's front. Most ticks nothing of that changes, and
/// working it out again for every plot was the dearest part of a tick.
#[derive(Clone, Default)]
pub struct Kept(Option<(u64, std::sync::Arc<Vec<Option<crate::route::Spot>>>)>);

/// Not part of what makes two games the same.
impl PartialEq for Kept {
    fn eq(&self, _: &Kept) -> bool {
        true
    }
}

impl std::fmt::Debug for Kept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Kept")
    }
}

/// FNV-1a, for `fronts_key`.
struct Fnv(u64);

impl std::hash::Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0 ^ v).wrapping_mul(0x100_0000_01b3);
    }
}

/// What the plots' spots are worked out from, hashed (see `Kept`).
fn fronts_key(g: &crate::game::Game) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    let pt = |h: &mut Fnv, q: P| h.write_u64(q[0].to_bits() as u64 | (q[1].to_bits() as u64) << 32);
    h.write_u64(g.net.segs.len() as u64);
    for s in 0..g.net.segs.len() {
        for q in g.net.bez(s) {
            pt(&mut h, q);
        }
        g.net.segs[s].way.hash(&mut h);
        h.write_u64(g.net.fronted(s) as u64);
    }
    h.write_u64(g.plots.len() as u64);
    for p in &g.plots {
        pt(&mut h, p.front[0]);
        pt(&mut h, p.front[1]);
    }
    h.finish()
}

impl crate::game::Game {
    /// Where each plot meets the roads, by the tick's index: as last tick
    /// if nothing it depends on changed (see `Kept`).
    pub(crate) fn plot_fronts(&mut self, idx: &Tick) -> Vec<Option<crate::route::Spot>> {
        let key = fronts_key(self);
        if let Some((k, f)) = &self.fronts_kept.0
            && *k == key
        {
            return f.to_vec();
        }
        let f: Vec<Option<crate::route::Spot>> = crate::par::map(self.plots.len(), 512, |k| idx.ways.spot_near(&self.net, lerp(self.plots[k].front[0], self.plots[k].front[1], 0.5), 1.6));
        self.fronts_kept = Kept(Some((key, std::sync::Arc::new(f.clone()))));
        f
    }
}

/// Cells over a box, each listing the items in it.
pub(crate) struct Cells {
    lo: P,
    size: f32,
    nx: usize,
    ny: usize,
    items: Vec<Vec<u32>>,
}

impl Cells {
    pub(crate) fn new(lo: P, hi: P, size: f32) -> Cells {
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

    pub(crate) fn insert(&mut self, lo: P, hi: P, k: usize) {
        if let Some((x0, x1, y0, y1)) = self.range(lo, hi) {
            for y in y0..=y1 {
                for x in x0..=x1 {
                    self.items[y * self.nx + x].push(k as u32);
                }
            }
        }
    }

    /// Whether any item is in the cells the box touches.
    pub(crate) fn any_in(&self, lo: P, hi: P) -> bool {
        self.range(lo, hi).is_some_and(|(x0, x1, y0, y1)| (y0..=y1).any(|y| (x0..=x1).any(|x| !self.items[y * self.nx + x].is_empty())))
    }

    /// Items in the cells the box touches, ascending, each once.
    pub(crate) fn touching(&self, lo: P, hi: P, out: &mut Vec<usize>) {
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
    /// Each segment's `blocks_of` its samples.
    blocks: Vec<Vec<(P, P)>>,
}

/// Wider than any way's half width (for `Ways::over_way`).
const OVER_REACH: f32 = 1.0;

/// Samples in a block (`blocks_of`).
pub(crate) const BLOCK: usize = 16;

/// The box round each run of `BLOCK` windows of a way's samples (block b:
/// samples b·BLOCK to b·BLOCK + BLOCK), so a search can pass over the runs
/// too far off to matter: a long way (the road in, the railway, an avenue
/// across a city) has thousands of samples.
pub(crate) fn blocks_of(sm: &[(f32, P)]) -> Vec<(P, P)> {
    (0..sm.len().saturating_sub(1))
        .step_by(BLOCK)
        .map(|i| {
            let run = &sm[i..(i + BLOCK + 1).min(sm.len())];
            let lo = run.iter().fold([f32::MAX; 2], |l, q| [l[0].min(q.1[0]), l[1].min(q.1[1])]);
            let hi = run.iter().fold([f32::MIN; 2], |h, q| [h[0].max(q.1[0]), h[1].max(q.1[1])]);
            (lo, hi)
        })
        .collect()
}

/// Block b's samples (its windows and the sample after).
pub(crate) fn block_run(sm: &[(f32, P)], b: usize) -> &[(f32, P)] {
    &sm[b * BLOCK..(b * BLOCK + BLOCK + 1).min(sm.len())]
}

/// How far p lies from a box (0 inside it).
pub(crate) fn box_distance((lo, hi): (P, P), p: P) -> f32 {
    let dx = (lo[0] - p[0]).max(p[0] - hi[0]).max(0.0);
    let dy = (lo[1] - p[1]).max(p[1] - hi[1]).max(0.0);
    (dx * dx + dy * dy).sqrt()
}

/// Slack on a box's distance for the rounding of a point between two
/// samples (lerp can land a hair outside their box).
const BOX_SLACK: f32 = 1e-3;

/// Whether anything in block `bx` could lie within r of p.
pub(crate) fn block_near(bx: (P, P), p: P, r: f32) -> bool {
    box_distance(bx, p) <= r + BOX_SLACK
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
        let samples: Vec<Vec<(f32, P)>> = (0..net.segs.len()).map(|s| samples(&net.bez(s))).collect();
        let blocks = samples.iter().map(|sm| blocks_of(sm)).collect();
        Ways { cells, samples, blocks }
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
        // As `Net::nearest_sampled`, but past the blocks of samples whose
        // box lies farther than r (nothing in them could be the answer).
        let mut best: Option<(usize, f32, P, f32)> = None;
        for s in cand {
            if !ok(&net.segs[s]) {
                continue;
            }
            let (lo, hi) = bbox(&net.bez(s));
            if !(p[0] >= lo[0] - r && p[0] <= hi[0] + r && p[1] >= lo[1] - r && p[1] <= hi[1] + r) {
                continue;
            }
            let sm = &self.samples[s];
            for (b, &bx) in self.blocks[s].iter().enumerate() {
                if !block_near(bx, p, r) {
                    continue;
                }
                for w in block_run(sm, b).windows(2) {
                    let (q, f) = crate::net::closest_on(w[0].1, w[1].1, p);
                    let d = dist(q, p);
                    if d <= r && best.is_none_or(|bb| d < bb.3) {
                        best = Some((s, w[0].0 + (w[1].0 - w[0].0) * f, q, d));
                    }
                }
            }
        }
        best
    }

    /// As `Net::over_way`: whether p lies on a way, within its width
    /// (less `inset`) of its centre line.
    pub fn over_way(&self, net: &Net, p: P, inset: f32) -> bool {
        let mut cand = Vec::new();
        self.around(p, OVER_REACH, &mut cand);
        cand.into_iter().any(|s| {
            let h = net.segs[s].way.half() - inset;
            let (lo, hi) = bbox(&net.bez(s));
            h > 0.0
                && p[0] >= lo[0] - h
                && p[0] <= hi[0] + h
                && p[1] >= lo[1] - h
                && p[1] <= hi[1] + h
                && self.blocks[s]
                    .iter()
                    .enumerate()
                    .filter(|&(_, &bx)| block_near(bx, p, h))
                    .any(|(b, _)| block_run(&self.samples[s], b).windows(2).any(|w| dist(crate::net::closest_on(w[0].1, w[1].1, p).0, p) < h))
        })
    }

    /// `route::spot_near` by this index: the same answer.
    pub fn spot_near(&self, net: &Net, p: P, r: f32) -> Option<crate::route::Spot> {
        let (s, t, _, _) = self.nearest_on(net, p, r, |g| g.way.is_road() && g.way != crate::net::Way::Expressway)?;
        crate::route::spot_at(net, s, t)
    }
}

/// A road network's index (`Net::index`): its ways by where they lie, and
/// the ends of them at each node.
pub struct NetIndex {
    pub ways: Ways,
    pub(crate) ends: Vec<Vec<crate::net::End>>,
}

impl NetIndex {
    pub fn new(net: &Net) -> NetIndex {
        let mut ends = vec![Vec::new(); net.nodes.len()];
        for (s, g) in net.segs.iter().enumerate() {
            ends[g.a].push(crate::net::End { seg: s, at_a: true });
            ends[g.b].push(crate::net::End { seg: s, at_a: false });
        }
        NetIndex { ways: Ways::new(net), ends }
    }
}

impl std::ops::Deref for NetIndex {
    type Target = Ways;
    fn deref(&self) -> &Ways {
        &self.ways
    }
}

/// A network's index, if it has one now (`Net::index`).
#[derive(Clone, Default)]
pub(crate) struct Held(pub(crate) Option<std::sync::Arc<NetIndex>>);

/// Not part of what makes two networks the same.
impl PartialEq for Held {
    fn eq(&self, _: &Held) -> bool {
        true
    }
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Held")
    }
}

/// What a tick looks things up in, built at its start. It holds while
/// the plots and the ways stand as they did: up to the tick's migration,
/// growth and merging, which add, merge and pull down buildings.
pub struct Tick {
    pub ways: std::sync::Arc<NetIndex>,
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
        Tick { ways: g.net.ways(), parking: Points::new(&parking, crate::plots::PARKING_REACH), built: Points::new(&built, 4.0), plot_reach }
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
