//! The ground as drawn (`Ground::look`): the ground's heights with the
//! ways drawn over them, the lots levelled beside them and the graded
//! sites' fronts. Drawn again after every change, but only in the tiles
//! that change can reach (`Kept`).

use crate::game::{Game, BANK, VERGE};
use crate::geom::*;
use crate::ground::Field;
use crate::net::*;
use crate::plots::Fnv;
use crate::water::wet;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

/// How far under a way the ground is drawn where the way bends up, for
/// each unit its grade rises by there: as far as a straight triangle of
/// the ground can cut the corner across such a bend (a quarter of its
/// longest side, and a little more). Where a way runs straight the
/// ground lies right at its surface.
const SAG: f32 = 0.1;
/// How far from a bend a triangle of the ground can reach across it.
const SPAN: f32 = 0.36;
/// A lot is drawn level this far round its building's footprint, and
/// eases back to the ground round it over `LOT_BLEND` beyond that.
const LOT_MARGIN: f32 = 0.06;
const LOT_BLEND: f32 = 0.35;

/// How far toward a way's height the ground is drawn `e` past the edge
/// of its bed: level with it for the first 0.3 or so (wider than the
/// ground's lattice step, so the drawn ground meets the way's edges),
/// then falling away to its own slope by `BANK`. This is the shape that
/// laying a bed in short lengths, each easing the ground over `BANK`,
/// gives (`settle`), so the ground as drawn keeps the banks' shape.
fn bank_pull(e: f32) -> f32 {
    const PULL: [f32; 19] = [1.0, 1.0, 1.0, 0.9999, 0.9995, 0.9982, 0.9948, 0.9865, 0.9689, 0.9354, 0.8785, 0.7913, 0.6713, 0.5239, 0.3633, 0.2114, 0.0912, 0.02, 0.0];
    let x = (e / BANK).clamp(0.0, 1.0) * 18.0;
    let k = (x as usize).min(17);
    PULL[k] + (PULL[k + 1] - PULL[k]) * (x - k as f32)
}

/// With ERA_CHECK_LOOK set, the ground is drawn afresh as well each
/// time, and if the two differ anywhere the game stops and says where.
static CHECK: LazyLock<bool> = LazyLock::new(|| std::env::var_os("ERA_CHECK_LOOK").is_some());

/// What the ground was last drawn from, tile by tile, so that the next
/// drawing redoes only the tiles where any of that has changed. Drawing
/// it all again after every road built took a tenth of a second in a
/// city of 6,000 lots. Kept with the look it was drawn into (`Look`);
/// not saved.
#[derive(Clone, Default)]
pub struct Kept(Option<Arc<Drawn>>);

impl std::fmt::Debug for Kept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Kept")
    }
}

/// See `Kept`.
#[derive(Clone)]
struct Drawn {
    /// The ground with only the ways drawn over it: what the lots are
    /// levelled to.
    ways_look: Field,
    /// Lattice points under a way (where no lot is levelled), a bit each.
    under: Vec<u64>,
    /// Each tile's keys: for what the ways drawn over it are drawn from,
    /// and with the lots too.
    keys: Vec<(u64, u64)>,
    /// Tiles a way or junction comes near enough to draw over.
    near: Vec<bool>,
    /// The ways' beds and the junctions as worked out, by what they're
    /// worked out from.
    segs: HashMap<u64, Arc<SegItem>>,
    nodes: HashMap<u64, Arc<NodeItem>>,
    /// What grading the sites' fronts wrote over, in order: each lattice
    /// point and what it held before.
    graded: Vec<(usize, f32)>,
}

/// A way's bed as drawn: its profile, half width (with the verge), the
/// ends where it stops square for a junction (a point on each and the
/// way out past it), and how sharply it bends up at each sample.
struct SegItem {
    hash: u64,
    pr: Vec<Sample>,
    h: f32,
    cuts: Vec<(P, P)>,
    bend: Vec<f32>,
    /// Where a retaining wall at its verge holds the land beyond at its
    /// own height (`game::walls`): right and left, at each sample.
    walls: Vec<[bool; 2]>,
    /// The lattice points it can draw on (i0, j0, i1, j1): none if it's
    /// all bridge or deck.
    reach: Option<[usize; 4]>,
}

/// A junction as drawn, on its plane (`Net::plane`: level, or tilting with
/// the land; none where another reaches through it, or in the water).
struct NodeItem {
    hash: u64,
    poly: Vec<P>,
    plane: Plane,
    reach: Option<[usize; 4]>,
}

/// A lot as levelled: its pad's outline and height.
struct LotItem {
    hash: u64,
    poly: Vec<P>,
    y: f32,
    reach: [usize; 4],
}

/// The lattice points within r of the box lo..hi.
fn lattice_range(lo: P, hi: P, r: f32, step: f32, nx: usize, ny: usize) -> [usize; 4] {
    let i0 = ((lo[0] - r) / step).floor().max(0.0) as usize;
    let j0 = ((lo[1] - r) / step).floor().max(0.0) as usize;
    let i1 = (((hi[0] + r) / step).ceil() as usize).min(nx - 1);
    let j1 = (((hi[1] + r) / step).ceil() as usize).min(ny - 1);
    [i0, j0, i1, j1]
}

/// Two ranges' overlap (empty where i0 > i1 or j0 > j1).
fn clip(a: [usize; 4], b: [usize; 4]) -> [usize; 4] {
    [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])]
}

/// The box round some points.
fn box_of(pts: &[P]) -> (P, P) {
    pts.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(l, h), q| ([l[0].min(q[0]), l[1].min(q[1])], [h[0].max(q[0]), h[1].max(q[1])]))
}

/// Somewhere to work out lattice points' values: all of the ground in
/// tiles (`Tiles`), or one tile (`Local`).
trait Grid<T> {
    fn get(&self, i: usize, j: usize) -> T;
    fn get_mut(&mut self, i: usize, j: usize) -> &mut T;
}

/// One tile's values (TILE x TILE, from its first point i0, j0).
struct Local<T> {
    i0: usize,
    j0: usize,
    v: Vec<T>,
}

impl<T: Copy> Local<T> {
    fn new(r: [usize; 4], blank: T) -> Self {
        Local { i0: r[0], j0: r[1], v: vec![blank; TILE * TILE] }
    }
}

impl<T: Copy> Grid<T> for Local<T> {
    fn get(&self, i: usize, j: usize) -> T {
        self.v[(j - self.j0) * TILE + (i - self.i0)]
    }
    fn get_mut(&mut self, i: usize, j: usize) -> &mut T {
        &mut self.v[(j - self.j0) * TILE + (i - self.i0)]
    }
}

impl<T: Copy> Grid<T> for Tiles<T> {
    fn get(&self, i: usize, j: usize) -> T {
        self.at(i, j)
    }
    fn get_mut(&mut self, i: usize, j: usize) -> &mut T {
        self.at_mut(i, j)
    }
}

/// Draw a way's bed over the points of r: whether it came near any.
fn raster_seg<G: Grid<Beside>>(it: &SegItem, who: usize, r: [usize; 4], step: f32, nx: usize, ny: usize, work: &mut G) -> bool {
    let (pr, h, cuts, bend, walls) = (&it.pr, it.h, &it.cuts, &it.bend, &it.walls);
    let n = pr.len();
    let mut any = false;
    for (wk, w) in pr.windows(2).enumerate() {
        if w[0].bed != Bed::Ground || w[1].bed != Bed::Ground {
            continue;
        }
        let cut_start = wk > 0 && pr[wk - 1].bed != Bed::Ground;
        let cut_end = wk + 2 < n && pr[wk + 2].bed != Bed::Ground;
        let (a, b, ya, yb) = (w[0].p, w[1].p, w[0].y, w[1].y);
        let [i0, j0, i1, j1] = clip(lattice_range([a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])], h + BANK, step, nx, ny), r);
        let ab = sub(b, a);
        for j in j0..=j1 {
            for i in i0..=i1 {
                let p = [i as f32 * step, j as f32 * step];
                if cuts.iter().any(|&(c, out)| dot(sub(p, c), out) > 0.0) {
                    continue;
                }
                let raw = dot(sub(p, a), ab) / dot(ab, ab).max(1e-12);
                if (cut_start && raw < 0.0) || (cut_end && raw > 1.0) {
                    continue;
                }
                let t = raw.clamp(0.0, 1.0);
                let e = dist(p, lerp(a, b, t)) - h;
                if e >= BANK {
                    continue;
                }
                // (Past a wall, the land keeps its own height.)
                if e >= 0.0 && walls[if t < 0.5 { wk } else { wk + 1 }][(dot(sub(p, a), left(ab)) > 0.0) as usize] {
                    continue;
                }
                let pt = work.get_mut(i, j);
                let y = ya + (yb - ya) * t;
                if e < 0.0 {
                    // (Only beside the window: past its ends its
                    // height is the next window's to say.)
                    if raw == t {
                        pt.under = pt.under.min(y);
                    }
                    // The bends near enough that a triangle of the
                    // ground reaching from here could span them.
                    let at = w[0].s + (w[1].s - w[0].s) * t;
                    let near = (wk.saturating_sub(1)..(wk + 3).min(n)).filter(|&q| (pr[q].s - at).abs() <= SPAN).map(|q| bend[q]).fold(0.0, f32::max);
                    pt.sag = pt.sag.max(near);
                }
                pt.beside(e, y, who);
                if e < pt.best.0 {
                    pt.best = (e, y);
                    any = true;
                }
            }
        }
    }
    any
}

/// Draw a junction over the points of r: whether it came near any.
fn raster_node<G: Grid<Beside>>(it: &NodeItem, who: usize, r: [usize; 4], step: f32, nx: usize, ny: usize, work: &mut G) -> bool {
    let poly = &it.poly;
    let (lo, hi) = box_of(poly);
    let [i0, j0, i1, j1] = clip(lattice_range(lo, hi, VERGE + BANK, step, nx, ny), r);
    let mut any = false;
    for jj in j0..=j1 {
        for ii in i0..=i1 {
            let p = [ii as f32 * step, jj as f32 * step];
            let e = crate::ground::poly_distance(poly, p) - VERGE;
            if e >= BANK {
                continue;
            }
            let y = it.plane.y(p);
            let pt = work.get_mut(ii, jj);
            if e < 0.0 {
                pt.under = pt.under.min(y);
            }
            pt.beside(e, y, who);
            if e < pt.best.0 {
                pt.best = (e, y);
                any = true;
            }
        }
    }
    any
}

/// The ground at a lattice point (`v`, its own height) drawn toward the
/// ways near it.
fn apply(pt: &Beside, v: &mut f32) {
    // Never pull underwater riverbed/seabed vertices out of the water around bridges or shoreline roads.
    if *v < crate::water::WATER_LEVEL {
        return;
    }
    let (e, y) = pt.best;
    if e < BANK {
        let ((e1, y1, _), (e2, y2, _)) = (pt.first, pt.second);
        if e >= 0.0 && e2 < BANK {
            // Between two: straight from one edge to the other, and
            // held to that the more for having both near.
            let y = (y1 * e2 + y2 * e1) / (e1 + e2).max(1e-4);
            let pull = 1.0 - (1.0 - bank_pull(e1)) * (1.0 - bank_pull(e2));
            *v += (y - *v) * pull;
            return;
        }
        // A little under a way where it bends up, so the ground's
        // straight triangles can't cut the corner through it (but
        // not beyond its edges, so its kerbs stay on the ground).
        let y = pt.under.min(y) - if e <= -VERGE { SAG * pt.sag } else { 0.0 };
        *v += (y - *v) * bank_pull(e);
    }
}

/// Level a lot's pad over the points of r not under a way (`under`) nor
/// in the water: where two lots' pads both reach a point, the one it is
/// further inside has it.
fn level_lot<G: Grid<(f32, f32)>>(it: &LotItem, r: [usize; 4], step: f32, ground: &crate::ground::Ground, under: impl Fn(usize, usize) -> bool, pad: &mut G) {
    let [i0, j0, i1, j1] = clip(it.reach, r);
    for j in j0..=j1 {
        for i in i0..=i1 {
            let q = [i as f32 * step, j as f32 * step];
            if under(i, j) || wet(ground, q) {
                continue;
            }
            let d = crate::ground::poly_distance(&it.poly, q);
            let t = if d <= 0.0 { 1.0 } else { (1.0 - d / LOT_BLEND).max(0.0) };
            let t = t * t * (3.0 - 2.0 * t);
            if t > pad.get(i, j).0 {
                *pad.get_mut(i, j) = (t, it.y);
            }
        }
    }
}


/// The points of tile t (i0, j0, i1, j1).
fn tile_range(t: usize, tx: usize, nx: usize, ny: usize) -> [usize; 4] {
    let (i0, j0) = (t % tx * TILE, t / tx * TILE);
    [i0, j0, (i0 + TILE).min(nx) - 1, (j0 + TILE).min(ny) - 1]
}

/// The tiles a range of points lies in, each once.
fn tiles_of(r: [usize; 4], tx: usize) -> impl Iterator<Item = usize> {
    (r[1] / TILE..=r[3] / TILE).flat_map(move |tj| (r[0] / TILE..=r[2] / TILE).map(move |ti| tj * tx + ti))
}

fn mix(a: u64, b: u64) -> u64 {
    let mut h = Fnv(a);
    h.u(b);
    h.0
}

impl Game {
    /// Make the ground as drawn (`Ground::look`): under every way, out to
    /// `VERGE` past its edges, exactly at the way's height along it as
    /// it's drawn (the nearest way's, where two meet), easing back to the
    /// ground beside it over `BANK` (see `bank_pull`). So no way floats
    /// over the ground or has it poking up through it, whatever the order
    /// they were laid in (laying a way used to bank the ground up into,
    /// or cut it from under, the ways beside it, and the rules still see
    /// that), and every way comes down to its junctions. Then the lots
    /// levelled beside them (`level_lot`) and the graded sites' fronts
    /// (`grade_look`). Only the tiles whose sources have changed since
    /// it was last drawn are drawn again (`Kept`).
    pub fn redraw_ground(&mut self) {
        self.draw_ground();
        if *CHECK {
            let afresh = self.ground_afresh();
            let kept = self.map.ground.look.0.as_ref();
            match (kept, afresh.as_ref()) {
                (None, None) => {}
                (Some(a), Some(b)) => {
                    if let Some(k) = (0..a.v.len()).find(|&k| a.v[k].to_bits() != b.v[k].to_bits()) {
                        let n = (0..a.v.len()).filter(|&k| a.v[k].to_bits() != b.v[k].to_bits()).count();
                        panic!("ERA_CHECK_LOOK: the ground drawn again differs from drawn afresh at {n} points, first at ({}, {}): {} not {}", k % a.nx, k / a.nx, a.v[k], b.v[k]);
                    }
                }
                _ => panic!("ERA_CHECK_LOOK: the ground drawn again is {} but drawn afresh {}", kept.is_some(), afresh.is_some()),
            }
        }
    }

    /// A way's bed as it's drawn.
    fn seg_item(&self, s: usize, open: impl Fn(usize) -> bool) -> SegItem {
        let f = &self.map.ground.height;
        let pr = self.net.profile(&self.map, s);
        let h = self.net.segs[s].way.half() + VERGE;
        // A bed stops square where other ways meet it (the junction
        // takes over there), and round at a dead end.
        let sg = self.net.segs[s];
        let n = pr.len();
        // Each cut end: a point on it and the way out past it.
        let cuts: Vec<(P, P)> = [(open(sg.a), 0, 1), (open(sg.b), n - 1, n - 2)]
            .into_iter()
            .filter(|&(cut, _, _)| cut && n >= 2)
            .map(|(_, e, i)| (pr[e].p, norm(sub(pr[e].p, pr[i].p))))
            .collect();
        // How sharply it bends up from falling to rising (or from
        // level to climbing) at each of its samples.
        let grade = |k: usize| (pr[k + 1].y - pr[k].y) / (pr[k + 1].s - pr[k].s).max(1e-4);
        let bend: Vec<f32> = (0..n).map(|k| if k == 0 || k + 1 >= n { 0.0 } else { (grade(k) - grade(k - 1)).max(0.0) }).collect();
        let mut reach: Option<[usize; 4]> = None;
        for w in pr.windows(2) {
            if w[0].bed != Bed::Ground || w[1].bed != Bed::Ground {
                continue;
            }
            let (a, b) = (w[0].p, w[1].p);
            let r = lattice_range([a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])], h + BANK, f.step, f.nx, f.ny);
            if r[0] > r[2] || r[1] > r[3] {
                continue;
            }
            reach = Some(match reach {
                None => r,
                Some(q) => [q[0].min(r[0]), q[1].min(r[1]), q[2].max(r[2]), q[3].max(r[3])],
            });
        }
        let mut hs = Fnv::new();
        hs.u(0x5e6);
        hs.u(h.to_bits() as u64);
        hs.u(cuts.len() as u64);
        for &(c, o) in &cuts {
            hs.p(c);
            hs.p(o);
        }
        hs.u(n as u64);
        let walls = crate::game::walls(&self.map, &self.net, s, &pr, h);
        for (q, w) in pr.iter().zip(&walls) {
            hs.p(q.p);
            hs.u(q.s.to_bits() as u64 | (q.y.to_bits() as u64) << 32);
            hs.u(q.bed as u64 | (w[0] as u64) << 8 | (w[1] as u64) << 9);
        }
        SegItem { hash: hs.0, pr, h, cuts, bend, walls, reach }
    }

    /// A junction as it's drawn.
    fn node_item(&self, n: usize) -> NodeItem {
        let f = &self.map.ground.height;
        let j = self.net.junction(n, false);
        if j.mouths.len() < 2 || wet(&self.map.ground, j.p) {
            return NodeItem { hash: 0x40de, poly: Vec::new(), plane: Plane::default(), reach: None };
        }
        let poly: Vec<P> = (0..j.mouths.len()).flat_map(|k| j.corner(k, 0.0, 7)).collect();
        let plane = self.net.plane(&self.map, n);
        let (lo, hi) = box_of(&poly);
        let r = lattice_range(lo, hi, VERGE + BANK, f.step, f.nx, f.ny);
        let mut hs = Fnv::new();
        hs.u(0x0004_0de1);
        hs.u(plane.y.to_bits() as u64);
        hs.u(plane.tilt[0].to_bits() as u64 | (plane.tilt[1].to_bits() as u64) << 32);
        hs.u(poly.len() as u64);
        poly.iter().for_each(|&q| hs.p(q));
        NodeItem { hash: hs.0, poly, plane, reach: (r[0] <= r[2] && r[1] <= r[3]).then_some(r) }
    }

    /// The lots to level, in order, over the ground with the ways drawn
    /// on it (each at its street's height: the height at the middle of
    /// its front). Not a lot reaching into the water.
    fn lot_items(&self, ways_look: &Field) -> Vec<LotItem> {
        let (step, nx, ny) = (ways_look.step, ways_look.nx, ways_look.ny);
        let mut out = Vec::with_capacity(self.plots.len());
        for p in &self.plots {
            if p.foot.iter().chain([&p.centre]).any(|&q| wet(&self.map.ground, q)) {
                continue;
            }
            let y = ways_look.sample(lerp(p.front[0], p.front[1], 0.5));
            let c = crate::plots::centroid(&p.foot);
            let poly: Vec<P> = p.foot.iter().map(|&q| add(q, mul(norm(sub(q, c)), LOT_MARGIN))).collect();
            let (lo, hi) = box_of(&poly);
            let reach = lattice_range(lo, hi, LOT_BLEND, step, nx, ny);
            let mut hs = Fnv::new();
            hs.u(0x107);
            hs.u(y.to_bits() as u64);
            hs.u(poly.len() as u64);
            poly.iter().for_each(|&q| hs.p(q));
            out.push(LotItem { hash: hs.0, poly, y, reach });
        }
        out
    }

    /// The ground as drawn, all of it worked out afresh (for checking
    /// `draw_ground`).
    fn ground_afresh(&self) -> Option<Field> {
        let f = &self.map.ground.height;
        let (step, nx, ny) = (f.step, f.nx, f.ny);
        let all = [0, 0, nx - 1, ny - 1];
        // Each lattice point near a way (`Beside`), in tiles made where
        // one is.
        let mut work: Tiles<Beside> = Tiles::new(nx, ny, Beside::FAR);
        let mut any = false;
        let open = |n: usize| self.net.ends(n).len() >= 2;
        for s in 0..self.net.segs.len() {
            any |= raster_seg(&self.seg_item(s, open), s, all, step, nx, ny, &mut work);
        }
        // The junctions, drawn flat at their node's height (the streets
        // leaving them are held level with them out to their edges).
        for n in 0..self.net.nodes.len() {
            let it = self.node_item(n);
            if it.reach.is_some() {
                any |= raster_node(&it, self.net.segs.len() + n, all, step, nx, ny, &mut work);
            }
        }
        if !any {
            return None;
        }
        let mut look = f.clone();
        work.each(|i, j, pt| apply(pt, &mut look.v[j * nx + i]));
        let mut pad: Tiles<(f32, f32)> = Tiles::new(nx, ny, (0.0, 0.0));
        for it in &self.lot_items(&look) {
            level_lot(it, all, step, &self.map.ground, |i, j| work.at(i, j).best.0 < 0.0, &mut pad);
        }
        pad.each(|i, j, &(t, y)| {
            let k = j * nx + i;
            if t > 0.0 {
                look.v[k] += (y - look.v[k]) * t;
            }
        });
        self.grade_look(&mut look, None);
        Some(look)
    }

    /// Draw the ground again where it can have changed since it was last
    /// drawn (all of it the first time), into `Ground::look`.
    fn draw_ground(&mut self) {
        // What it was last drawn from, and the look drawn then.
        let kept = std::mem::take(&mut self.map.ground.look.1);
        let look_then = self.map.ground.look.0.take();
        let f = &self.map.ground.height;
        let (step, nx, ny) = (f.step, f.nx, f.ny);
        let (tx, ty) = (nx.div_ceil(TILE), ny.div_ceil(TILE));
        let nt = tx * ty;
        let old: Option<Drawn> = match (kept.0, look_then.as_ref()) {
            (Some(d), Some(l)) if l.nx == nx && l.ny == ny && l.step == step && d.keys.len() == nt => Some(Arc::unwrap_or_clone(d)),
            _ => None,
        };
        let net = &self.net;
        let t0 = std::time::Instant::now();
        // The ends at each node, in `Net::ends`'s order.
        let mut ends_of: Vec<Vec<End>> = vec![Vec::new(); net.nodes.len()];
        for (s, g) in net.segs.iter().enumerate() {
            ends_of[g.a].push(End { seg: s, at_a: true });
            ends_of[g.b].push(End { seg: s, at_a: false });
        }
        // Each way: its curve, its kind and how high its ends stand.
        let gh: Vec<u64> = (0..net.segs.len())
            .map(|s| {
                let g = &net.segs[s];
                let mut h = Fnv::new();
                net.bez(s).iter().for_each(|&q| h.p(q));
                h.u(g.way as u64);
                h.u(net.nodes[g.a].elev.to_bits() as u64 | (net.nodes[g.b].elev.to_bits() as u64) << 32);
                h.0
            })
            .collect();
        // Each node: where it is, how high it stands, the ground's height
        // there, and the ways meeting there.
        let lh: Vec<u64> = (0..net.nodes.len())
            .map(|n| {
                let nd = &net.nodes[n];
                let mut h = Fnv::new();
                h.p(nd.p);
                h.u(nd.elev.to_bits() as u64 | (self.map.height(nd.p).to_bits() as u64) << 32);
                h.u(ends_of[n].len() as u64);
                for e in &ends_of[n] {
                    h.u(gh[e.seg]);
                    h.u(e.at_a as u64);
                }
                h.0
            })
            .collect();
        let roads: Vec<usize> = ends_of.iter().map(|v| v.iter().filter(|e| net.segs[e.seg].way != Way::Rail).count()).collect();
        // What the junction at each node and the ends of the ways there
        // are worked out from: the ways out from it, on through the nodes
        // that only join two pieces of a street (`REACH` pieces and one
        // more), and the same out from each node passed (a junction
        // reaching through it: `Net::within`, `Net::reach`,
        // `Net::edge_out`).
        let walk = |x: usize, h: &mut Fnv, passed: &mut Vec<usize>| {
            h.u(lh[x]);
            for &e in &ends_of[x] {
                let mut cur = e;
                for _ in 0..=REACH {
                    let y = net.other(cur);
                    h.u(lh[y]);
                    passed.push(y);
                    if roads[y] != 2 {
                        break;
                    }
                    match ends_of[y].iter().find(|z| net.segs[z.seg].way != Way::Rail && z.seg != cur.seg) {
                        Some(&z) => cur = z,
                        None => break,
                    }
                }
                h.u(0xe0d);
            }
        };
        let (mut passed, mut further) = (Vec::new(), Vec::new());
        let ch: Vec<u64> = (0..net.nodes.len())
            .map(|n| {
                let mut h = Fnv::new();
                passed.clear();
                walk(n, &mut h, &mut passed);
                for &y in &passed {
                    walk(y, &mut h, &mut further);
                }
                further.clear();
                h.0
            })
            .collect();
        let gt = f.tile_hashes(TILE);
        // The tiles whose heights a way's profile is taken from.
        let tile_of = |x: f32, last: usize| ((x / (step * TILE as f32)).floor().max(0.0) as usize).min(last);
        let seg_key = |s: usize| {
            let g = &net.segs[s];
            let (lo, hi) = crate::net::bbox(&net.bez(s));
            let mut h = Fnv::new();
            h.u(gh[s]);
            h.u(ch[g.a]);
            h.u(ch[g.b]);
            for tj in tile_of(lo[1] - step, ty - 1)..=tile_of(hi[1] + step, ty - 1) {
                for ti in tile_of(lo[0] - step, tx - 1)..=tile_of(hi[0] + step, tx - 1) {
                    h.u(gt[tj * tx + ti]);
                }
            }
            h.0
        };
        let open = |n: usize| ends_of[n].len() >= 2;
        let mut segs_now: HashMap<u64, Arc<SegItem>> = HashMap::with_capacity(net.segs.len());
        let seg_items: Vec<Arc<SegItem>> = (0..net.segs.len())
            .map(|s| {
                let k = seg_key(s);
                let it = segs_now.get(&k).or_else(|| old.as_ref().and_then(|o| o.segs.get(&k))).cloned().unwrap_or_else(|| Arc::new(self.seg_item(s, open)));
                segs_now.insert(k, it.clone());
                it
            })
            .collect();
        let mut nodes_now: HashMap<u64, Arc<NodeItem>> = HashMap::with_capacity(net.nodes.len());
        let node_items: Vec<Arc<NodeItem>> = (0..net.nodes.len())
            .map(|n| {
                let k = mix(0x40de, ch[n]);
                let it = nodes_now.get(&k).or_else(|| old.as_ref().and_then(|o| o.nodes.get(&k))).cloned().unwrap_or_else(|| Arc::new(self.node_item(n)));
                nodes_now.insert(k, it.clone());
                it
            })
            .collect();
        // Each tile's key: its heights, and what's drawn over it in order.
        let mut w = gt;
        let mut listed = vec![false; nt];
        let items = seg_items.iter().map(|it| (it.reach, it.hash)).chain(node_items.iter().map(|it| (it.reach, it.hash)));
        for (reach, hash) in items {
            if let Some(r) = reach {
                for t in tiles_of(r, tx) {
                    w[t] = mix(w[t], hash);
                    listed[t] = true;
                }
            }
        }
        #[cfg(feature = "prof")]
        crate::prof::add("ground: keys", t0.elapsed().as_secs_f64());
        let _ = t0;
        let t0 = std::time::Instant::now();
        let (mut ways_look, mut under, mut near, mut look, graded_then, l_then) = match old {
            Some(o) => (o.ways_look, o.under, o.near, look_then.unwrap_or_else(|| f.clone()), o.graded, Some(o.keys)),
            None => (f.clone(), vec![0u64; (nx * ny).div_ceil(64)], vec![false; nt], f.clone(), Vec::new(), None),
        };
        let fresh = l_then.is_none();
        let dirty_w: Vec<bool> = (0..nt).map(|t| if fresh { listed[t] } else { w[t] != old_w(&l_then, t, &w) }).collect();
        let mut lists: Vec<Vec<(usize, bool)>> = vec![Vec::new(); nt];
        for (s, it) in seg_items.iter().enumerate() {
            if let Some(r) = it.reach {
                tiles_of(r, tx).filter(|&t| dirty_w[t]).for_each(|t| lists[t].push((s, false)));
            }
        }
        for (n, it) in node_items.iter().enumerate() {
            if let Some(r) = it.reach {
                tiles_of(r, tx).filter(|&t| dirty_w[t]).for_each(|t| lists[t].push((n, true)));
            }
        }
        for t in (0..nt).filter(|&t| dirty_w[t]) {
            let r = tile_range(t, tx, nx, ny);
            let mut loc = Local::new(r, Beside::FAR);
            let mut any = false;
            for &(k, node) in &lists[t] {
                any |= if node { raster_node(&node_items[k], net.segs.len() + k, r, step, nx, ny, &mut loc) } else { raster_seg(&seg_items[k], k, r, step, nx, ny, &mut loc) };
            }
            near[t] = any;
            for j in r[1]..=r[3] {
                for i in r[0]..=r[2] {
                    let k = j * nx + i;
                    let pt = loc.get(i, j);
                    let mut v = f.v[k];
                    apply(&pt, &mut v);
                    ways_look.v[k] = v;
                    set_bit(&mut under, k, pt.best.0 < 0.0);
                }
            }
        }
        #[cfg(feature = "prof")]
        crate::prof::add("ground: ways", t0.elapsed().as_secs_f64());
        let _ = t0;
        if !near.iter().any(|&b| b) {
            self.map.ground.look = Default::default();
            return;
        }
        let t0 = std::time::Instant::now();
        // The lots, levelled to the ground with the ways drawn on it.
        let lots = self.lot_items(&ways_look);
        let mut l = w.clone();
        let mut listed_l = listed;
        for it in &lots {
            for t in tiles_of(it.reach, tx) {
                l[t] = mix(l[t], it.hash);
                listed_l[t] = true;
            }
        }
        let dirty_l: Vec<bool> = (0..nt).map(|t| dirty_w[t] || if fresh { listed_l[t] } else { l_then.as_ref().is_some_and(|o| o[t].1 != l[t]) }).collect();
        // Back to the lots as levelled, under where the sites' fronts were
        // graded.
        for &(k, v) in graded_then.iter().rev() {
            look.v[k] = v;
        }
        let mut lists: Vec<Vec<usize>> = vec![Vec::new(); nt];
        for (k, it) in lots.iter().enumerate() {
            tiles_of(it.reach, tx).filter(|&t| dirty_l[t]).for_each(|t| lists[t].push(k));
        }
        for t in (0..nt).filter(|&t| dirty_l[t]) {
            let r = tile_range(t, tx, nx, ny);
            let mut pad = Local::new(r, (0.0f32, 0.0f32));
            for &k in &lists[t] {
                level_lot(&lots[k], r, step, &self.map.ground, |i, j| bit(&under, j * nx + i), &mut pad);
            }
            for j in r[1]..=r[3] {
                for i in r[0]..=r[2] {
                    let k = j * nx + i;
                    let v = ways_look.v[k];
                    let (t, y) = pad.get(i, j);
                    look.v[k] = if t > 0.0 { v + (y - v) * t } else { v };
                }
            }
        }
        #[cfg(feature = "prof")]
        crate::prof::add("ground: lots", t0.elapsed().as_secs_f64());
        let _ = t0;
        let mut graded = Vec::new();
        crate::prof!("ground: grade", self.grade_look(&mut look, Some(&mut graded)));
        let keys: Vec<(u64, u64)> = w.into_iter().zip(l).collect();
        self.map.ground.look = crate::ground::Look(Some(look), Kept(Some(Arc::new(Drawn { ways_look, under, keys, near, segs: segs_now, nodes: nodes_now, graded }))));
    }
}

/// Tile t's key for the ways when it was last drawn.
fn old_w(then: &Option<Vec<(u64, u64)>>, t: usize, now: &[u64]) -> u64 {
    then.as_ref().map_or(!now[t], |o| o[t].0)
}

fn bit(v: &[u64], k: usize) -> bool {
    v[k >> 6] >> (k & 63) & 1 != 0
}

fn set_bit(v: &mut [u64], k: usize, on: bool) {
    if on {
        v[k >> 6] |= 1 << (k & 63);
    } else {
        v[k >> 6] &= !(1 << (k & 63));
    }
}

/// A lattice point near the ways, as `redraw_ground` works it out.
#[derive(Clone, Copy)]
struct Beside {
    /// How far past the nearest bed's edge it lies (`BANK` or more: too
    /// far to matter), and that way's height there.
    best: (f32, f32),
    /// How sharply the way over it bends up (under a way only).
    sag: f32,
    /// Under ways where they overlap (where they meet, cross or end at
    /// each other), the lowest of them, so none comes up through another.
    under: f32,
    /// Beside the ways, the nearest of another way (or junction) too,
    /// where it is near enough to bank the ground as well: between two
    /// ways close together the ground runs straight from one's edge to
    /// the other's, where taking only the nearest one's left a pit or a
    /// cliff where their banks met (two streets close together on a hill
    /// left a pit between the rows). Each with what it is (a way's
    /// segment, or past them a junction).
    first: (f32, f32, usize),
    second: (f32, f32, usize),
}

impl Beside {
    const FAR: Beside = Beside { best: (BANK, 0.0), sag: 0.0, under: f32::INFINITY, first: (BANK, 0.0, usize::MAX), second: (BANK, 0.0, usize::MAX) };

    /// `who`'s edge lies `e` off, its height there y.
    fn beside(&mut self, e: f32, y: f32, who: usize) {
        if e < 0.0 || e >= BANK {
            return;
        }
        let (first, second) = (&mut self.first, &mut self.second);
        if who == first.2 {
            *first = (first.0.min(e), if e < first.0 { y } else { first.1 }, who);
        } else if e < first.0 {
            *second = *first;
            *first = (e, y, who);
        } else if who == second.2 {
            if e < second.0 {
                *second = (e, y, who);
            }
        } else if e < second.0 {
            *second = (e, y, who);
        }
    }
}

/// Lattice points across in a tile of `Tiles`, and of the tiles the
/// ground is drawn again in.
const TILE: usize = 32;

/// Values over the ground's lattice in square tiles, each made when
/// something is first put in it (the rest read as `blank`): over a
/// region's 2049² points `redraw_ground` made and went over a quarter of
/// a gigabyte of them a redraw, nearly all far from any way.
struct Tiles<T> {
    nx: usize,
    ny: usize,
    tx: usize,
    /// Each tile's index in `tiles`, or u32::MAX if not made.
    slot: Vec<u32>,
    tiles: Vec<Vec<T>>,
    blank: T,
}

impl<T: Copy> Tiles<T> {
    fn new(nx: usize, ny: usize, blank: T) -> Self {
        let tx = nx.div_ceil(TILE);
        Tiles { nx, ny, tx, slot: vec![u32::MAX; tx * ny.div_ceil(TILE)], tiles: Vec::new(), blank }
    }

    fn at(&self, i: usize, j: usize) -> T {
        match self.slot[(j / TILE) * self.tx + i / TILE] {
            u32::MAX => self.blank,
            s => self.tiles[s as usize][(j % TILE) * TILE + i % TILE],
        }
    }

    fn at_mut(&mut self, i: usize, j: usize) -> &mut T {
        let t = (j / TILE) * self.tx + i / TILE;
        if self.slot[t] == u32::MAX {
            self.slot[t] = self.tiles.len() as u32;
            self.tiles.push(vec![self.blank; TILE * TILE]);
        }
        &mut self.tiles[self.slot[t] as usize][(j % TILE) * TILE + i % TILE]
    }

    /// Each point of the tiles made (on the lattice), with its i and j.
    fn each(&self, mut f: impl FnMut(usize, usize, &T)) {
        for (t, &s) in self.slot.iter().enumerate() {
            if s == u32::MAX {
                continue;
            }
            let (i0, j0) = (t % self.tx * TILE, t / self.tx * TILE);
            let tile = &self.tiles[s as usize];
            for j in j0..(j0 + TILE).min(self.ny) {
                for i in i0..(i0 + TILE).min(self.nx) {
                    f(i, j, &tile[(j - j0) * TILE + (i - i0)]);
                }
            }
        }
    }
}
