//! Lots along the road graph (stage 3, milestone 2).
//!
//! Along each side of each road the frontage is cut into lots a tile or
//! more wide and a tile deep, each square to the road where it meets it.
//! Lots from different roads that would overlap (at junctions, on the
//! inside of bends) are clipped against each other and against the roads,
//! so every lot is a convex polygon of three to six straight sides. A lot
//! is kept only if a building a tile square, facing the road, fits on it.
//! On a grid every lot comes out as its tile.
//!
//! The sim still keeps its lots on tiles: each parcel stands on the tile
//! under its building's centre (`Parcel::tile`), and the renderer puts
//! that tile's building on the parcel, turned to face its road.

use crate::roads::*;
use crate::*;

/// How deep a lot runs back from the sidewalk.
pub const LOT_DEPTH: f32 = 1.0;
/// The narrowest frontage, and the building that must fit (a square).
pub const MIN_FRONT: f32 = 1.0;
pub const FOOT: f32 = 1.0;
/// The most sides a lot has.
pub const MAX_SIDES: usize = 6;
const FIT_EPS: f32 = 2e-3;

#[derive(Clone, Debug, PartialEq)]
pub struct Parcel {
    /// The lot's outline, anticlockwise as drawn, 3 to 6 corners.
    pub poly: Vec<P>,
    /// The road it fronts, and on which side (its left as it runs a to b).
    pub seg: usize,
    pub left: bool,
    /// Where its building stands: the centre of the footprint, its four
    /// corners, and the way the building faces (toward the road, unit).
    pub centre: P,
    pub foot: [P; 4],
    pub face: P,
    /// The tile the sim keeps this lot on.
    pub tile: usize,
}

impl Parcel {
    /// Yaw that turns a model's +Z front toward the road.
    pub fn yaw(&self) -> f32 {
        self.face[0].atan2(self.face[1])
    }
    pub fn area(&self) -> f32 {
        area(&self.poly).abs()
    }
}

/// Signed area (positive anticlockwise as drawn, x east, y south).
pub fn area(poly: &[P]) -> f32 {
    let n = poly.len();
    let mut a = 0.0;
    for k in 0..n {
        let (p, q) = (poly[k], poly[(k + 1) % n]);
        a += p[1] * q[0] - p[0] * q[1];
    }
    0.5 * a
}

pub fn centroid(poly: &[P]) -> P {
    let n = poly.len().max(1) as f32;
    let s = poly.iter().fold([0.0, 0.0], |acc, p| add(acc, *p));
    mul(s, 1.0 / n)
}

/// Keep the part of a polygon where dot(p - o, n) >= 0.
pub fn clip(poly: &[P], o: P, n: P) -> Vec<P> {
    let mut out = Vec::new();
    let k = poly.len();
    for i in 0..k {
        let (a, b) = (poly[i], poly[(i + 1) % k]);
        let (da, db) = (dot(sub(a, o), n), dot(sub(b, o), n));
        if da >= 0.0 {
            out.push(a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            out.push(lerp(a, b, t));
        }
    }
    out
}

/// Inward normals of a convex polygon's edges: (point on edge, normal).
fn edges_in(poly: &[P]) -> Vec<(P, P)> {
    let s = if area(poly) >= 0.0 { 1.0 } else { -1.0 };
    let n = poly.len();
    (0..n)
        .map(|k| {
            let (a, b) = (poly[k], poly[(k + 1) % n]);
            let d = norm(sub(b, a));
            // Anticlockwise as drawn: the inside is to the edge's left.
            (a, mul(left(d), s))
        })
        .collect()
}

pub fn inside(poly: &[P], p: P) -> bool {
    edges_in(poly).iter().all(|&(o, n)| dot(sub(p, o), n) >= -FIT_EPS)
}

/// Whether two convex polygons overlap by more than a sliver.
pub fn overlap(a: &[P], b: &[P]) -> bool {
    let mut c = a.to_vec();
    for (o, n) in edges_in(b) {
        c = clip(&c, o, n);
        if c.len() < 3 {
            return false;
        }
    }
    area(&c).abs() > 0.02
}

/// Drop repeated corners and ones on a straight side, then the corners
/// that matter least until there are at most `MAX_SIDES`.
pub fn tidy(poly: &[P]) -> Vec<P> {
    let mut v: Vec<P> = Vec::new();
    for &p in poly {
        if v.last().is_none_or(|q| dist(*q, p) > 0.03) {
            v.push(p);
        }
    }
    while v.len() > 1 && dist(v[0], *v.last().unwrap()) <= 0.03 {
        v.pop();
    }
    loop {
        let n = v.len();
        if n <= 3 {
            break;
        }
        // The corner whose removal loses least area.
        let (k, a) = (0..n)
            .map(|k| {
                let (p, q, r) = (v[(k + n - 1) % n], v[k], v[(k + 1) % n]);
                (k, (0.5 * cross(sub(q, p), sub(r, p))).abs())
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        if n > MAX_SIDES || a < 0.004 {
            v.remove(k);
        } else {
            break;
        }
    }
    v
}

/// The point at arc length `s` along a sampled curve, and the direction.
fn along(sm: &[(f32, P)], cum: &[f32], s: f32) -> (P, P) {
    // Past either end: straight on.
    let last = *cum.last().unwrap();
    if s < 0.0 || s > last {
        let (p, d) = along(sm, cum, s.clamp(0.0, last));
        return (add(p, mul(d, s - s.clamp(0.0, last))), d);
    }
    let k = cum.partition_point(|&c| c < s).clamp(1, sm.len() - 1);
    let (a, b) = (sm[k - 1].1, sm[k].1);
    let l = cum[k] - cum[k - 1];
    let f = if l > 0.0 { ((s - cum[k - 1]) / l).clamp(0.0, 1.0) } else { 0.0 };
    (lerp(a, b, f), norm(sub(b, a)))
}

/// Whether a tile can carry a lot's building.
fn land(t: &Tile) -> bool {
    !t.kind.is_road() && !t.kind.is_rail() && t.kind != Kind::Water && !t.bridge
}

/// Every lot along the road graph.
pub fn parcels(w: &World) -> Vec<Parcel> {
    let net = &w.roads;
    let mut out: Vec<Parcel> = Vec::new();
    // Nearby roads, by tile, for clipping.
    let mut near: std::collections::HashMap<usize, Vec<usize>> = Default::default();
    let samples_of: Vec<Vec<(f32, P)>> = (0..net.segs.len()).map(|s| samples(&net.bez(s))).collect();
    for (s, sm) in samples_of.iter().enumerate() {
        for &(_, p) in sm.iter().step_by(4) {
            let (cx, cy) = (p[0].floor() as i32, p[1].floor() as i32);
            for dy in -3..=3 {
                for dx in -3..=3 {
                    let (x, y) = (cx + dx, cy + dy);
                    if x >= 0 && y >= 0 && (x as usize) < W && (y as usize) < H {
                        let v = near.entry(y as usize * W + x as usize).or_default();
                        if v.last() != Some(&s) {
                            v.push(s);
                        }
                    }
                }
            }
        }
    }
    let mut taken: std::collections::HashMap<usize, Vec<usize>> = Default::default();
    let mut tile_used = vec![false; N];
    for (chain, pts, na, nb) in net.streets() {
        let s = chain[0];
        let sm: Vec<(f32, P)> = pts.iter().map(|&p| (0.0, p)).collect();
        let sm = &sm;
        let mut cum = vec![0.0f32; sm.len()];
        for k in 1..sm.len() {
            cum[k] = cum[k - 1] + dist(sm[k - 1].1, sm[k].1);
        }
        let len = *cum.last().unwrap();
        // From the cross road's kerb at a junction; past a dead end by
        // half a road's width (the end of its tile).
        let u0 = if net.degree(na) >= 2 { HALF } else { -HALF };
        let u1 = len - if net.degree(nb) >= 2 { HALF } else { -HALF };
        let n = ((u1 - u0) / MIN_FRONT + 1e-3).floor() as usize;
        if n == 0 {
            continue;
        }
        let width = (u1 - u0) / n as f32;
        for left_side in [true, false] {
            let side = |d: P| if left_side { left(d) } else { right(d) };
            for k in 0..n {
                let (mut s0, mut s1) = (u0 + k as f32 * width, u0 + (k + 1) as f32 * width);
                // The lots at the ends reach to the junction, to be cut
                // back by the cross road: on a grid that's their tile; at
                // an angle they fill the corner.
                if k == 0 {
                    s0 = s0.min(0.0);
                }
                if k + 1 == n {
                    s1 = s1.max(len);
                }
                let (p0, d0) = along(sm, &cum, s0);
                let (p1, d1) = along(sm, &cum, s1);
                let (pm, dm) = along(sm, &cum, 0.5 * (s0 + s1));
                let (n0, n1, nm) = (side(d0), side(d1), side(dm));
                let e0 = add(p0, mul(n0, HALF));
                let e1 = add(p1, mul(n1, HALF));
                let b0 = add(p0, mul(n0, HALF + LOT_DEPTH));
                let b1 = add(p1, mul(n1, HALF + LOT_DEPTH));
                let bm = add(pm, mul(nm, HALF + LOT_DEPTH));
                let mut poly = vec![e0, e1, b1, bm, b0];
                if area(&poly) < 0.0 {
                    poly.reverse();
                }
                // Cut away other roads.
                let c = centroid(&poly);
                let mut others: Vec<usize> = near.get(&tile_of(c)).cloned().unwrap_or_default();
                others.retain(|o| !chain.contains(o));
                for &o in &others {
                    let mut best: Option<(f32, P, P)> = None;
                    for wv in samples_of[o].windows(2) {
                        let (a, b) = (wv[0].1, wv[1].1);
                        let ab = sub(b, a);
                        let f = (dot(sub(c, a), ab) / dot(ab, ab).max(1e-9)).clamp(0.0, 1.0);
                        let q = lerp(a, b, f);
                        let dd = dist(q, c);
                        if best.is_none_or(|bb| dd < bb.0) {
                            best = Some((dd, q, norm(ab)));
                        }
                    }
                    let Some((_, q, d)) = best else { continue };
                    let mut nn = left(d);
                    if dot(sub(c, q), nn) < 0.0 {
                        nn = mul(nn, -1.0);
                    }
                    poly = clip(&poly, add(q, mul(nn, HALF)), nn);
                    if poly.len() < 3 {
                        break;
                    }
                }
                if poly.len() < 3 {
                    continue;
                }
                // Give way to lots already laid out nearby.
                let c = centroid(&poly);
                let mut nearby: Vec<usize> = Vec::new();
                let (cx, cy) = (c[0].floor() as i32, c[1].floor() as i32);
                for dy in -2..=2 {
                    for dx in -2..=2 {
                        let (x, y) = (cx + dx, cy + dy);
                        if x >= 0 && y >= 0 && (x as usize) < W && (y as usize) < H {
                            if let Some(v) = taken.get(&(y as usize * W + x as usize)) {
                                nearby.extend(v);
                            }
                        }
                    }
                }
                nearby.sort();
                nearby.dedup();
                for &q in &nearby {
                    if poly.len() < 3 {
                        break;
                    }
                    if !overlap(&poly, &out[q].poly) {
                        continue;
                    }
                    // Cut along whichever side of the other lot keeps most.
                    let mut best: Option<Vec<P>> = None;
                    for (o, nn) in edges_in(&out[q].poly) {
                        let cut = clip(&poly, o, mul(nn, -1.0));
                        if cut.len() >= 3 && best.as_ref().is_none_or(|b| area(&cut).abs() > area(b).abs()) {
                            best = Some(cut);
                        }
                    }
                    poly = best.unwrap_or_default();
                }
                if poly.len() < 3 {
                    continue;
                }
                let poly = tidy(&poly);
                if poly.len() < 3 || area(&poly).abs() < FOOT * FOOT - 0.01 {
                    continue;
                }
                // The building: a square on the front, slid along it to fit.
                let front = norm(sub(e1, e0));
                let face = mul(nm, -1.0);
                let back = nm;
                let fm = lerp(e0, e1, 0.5);
                // Every side of the lot bounds how far along the front the
                // square can slide: take the place nearest the middle.
                let a0 = add(fm, mul(front, -0.5 * FOOT));
                let a1 = add(fm, mul(front, 0.5 * FOOT));
                let base = [a0, a1, add(a1, mul(back, FOOT)), add(a0, mul(back, FOOT))];
                let (mut lo, mut hi) = (-10.0f32, 10.0f32);
                for (o, nn) in edges_in(&poly) {
                    let k = dot(front, nn);
                    for c in base {
                        // dot(c + front * off - o, nn) >= -FIT_EPS
                        let v = dot(sub(c, o), nn) + FIT_EPS * 0.5;
                        if k.abs() < 1e-6 {
                            if v < 0.0 {
                                lo = 1.0;
                                hi = -1.0;
                            }
                        } else if k > 0.0 {
                            lo = lo.max(-v / k);
                        } else {
                            hi = hi.min(-v / k);
                        }
                    }
                }
                let placed = (lo <= hi).then(|| {
                    let off = 0.0f32.clamp(lo, hi);
                    let sh = mul(front, off);
                    (add(add(fm, sh), mul(back, 0.5 * FOOT)), base.map(|c| add(c, sh)))
                });
                let Some((centre, foot)) = placed else { continue };
                let tile = tile_of(centre);
                if tile_used[tile] || !land(&w.tiles[tile]) || foot.iter().any(|&p| w.tiles[tile_of(p)].kind == Kind::Water) {
                    continue;
                }
                tile_used[tile] = true;
                let mut poly = poly;
                if area(&poly) < 0.0 {
                    poly.reverse();
                }
                let id = out.len();
                for &p in &poly {
                    taken.entry(tile_of(p)).or_default().push(id);
                }
                taken.entry(tile_of(centroid(&poly))).or_default().push(id);
                out.push(Parcel { poly, seg: s, left: left_side, centre, foot, face, tile });
            }
        }
    }
    out
}

/// A fingerprint of what the lots depend on: the roads, and where water
/// and railways are.
pub fn parcels_key(w: &World) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |v: u64| {
        h ^= v;
        h = h.wrapping_mul(0x100_0000_01b3);
    };
    for g in &w.roads.segs {
        eat(g.a as u64);
        eat(g.b as u64);
        for c in g.c {
            eat((c[0] * 256.0) as i64 as u64);
            eat((c[1] * 256.0) as i64 as u64);
        }
    }
    for n in &w.roads.nodes {
        eat((n.p[0] * 256.0) as i64 as u64);
        eat((n.p[1] * 256.0) as i64 as u64);
    }
    for (i, t) in w.tiles.iter().enumerate() {
        if t.kind == Kind::Water || t.kind.is_rail() || t.bridge {
            eat(i as u64);
        }
    }
    h
}

impl World {
    /// The lot whose building stands on tile i, if any.
    pub fn parcel_at(&self, i: usize) -> Option<&Parcel> {
        self.parcel_of.get(i).copied().flatten().and_then(|k| self.parcels.get(k as usize))
    }

    /// Lay out the lots again if the roads (or water, or rail) changed.
    pub fn refresh_parcels(&mut self) {
        let key = parcels_key(self);
        if key == self.parcels_key && !self.parcel_of.is_empty() {
            return;
        }
        self.parcels = parcels(self);
        self.parcel_of = vec![None; N];
        self.parcel_cover = vec![false; N];
        for (k, p) in self.parcels.iter().enumerate() {
            self.parcel_of[p.tile] = Some(k as u32);
        }
        // Tiles another tile's lot spreads over (on curves and corners).
        for p in &self.parcels {
            let (mut lo, mut hi) = (p.poly[0], p.poly[0]);
            for v in &p.poly {
                lo = [lo[0].min(v[0]), lo[1].min(v[1])];
                hi = [hi[0].max(v[0]), hi[1].max(v[1])];
            }
            for y in (lo[1].floor().max(0.0) as usize)..=(hi[1].floor() as usize).min(H - 1) {
                for x in (lo[0].floor().max(0.0) as usize)..=(hi[0].floor() as usize).min(W - 1) {
                    let i = idx(x, y);
                    if i == p.tile {
                        continue;
                    }
                    let (x0, y0) = (x as f32, y as f32);
                    let mut c = p.poly.clone();
                    for (o, n) in [([x0, y0], [1.0, 0.0]), ([x0, y0], [0.0, 1.0]), ([x0 + 1.0, y0 + 1.0], [-1.0, 0.0]), ([x0 + 1.0, y0 + 1.0], [0.0, -1.0])] {
                        c = clip(&c, o, n);
                    }
                    if c.len() >= 3 && area(&c).abs() > 0.15 {
                        self.parcel_cover[i] = true;
                    }
                }
            }
        }
        self.parcels_key = key;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn town(roads: &[Bez]) -> World {
        let mut w = World::new(1);
        w.money = 1e7;
        w.owned.iter_mut().for_each(|o| *o = true);
        for b in roads {
            w.build_road_curve(b);
        }
        w.refresh_parcels();
        w
    }

    fn q(x: f32, y: f32) -> P {
        [x + OX as f32, y + OY as f32]
    }

    fn check_shapes(w: &World) {
        for p in &w.parcels {
            assert!((3..=MAX_SIDES).contains(&p.poly.len()), "{} sides", p.poly.len());
            assert!(p.area() >= FOOT * FOOT - 0.011, "area {}", p.area());
            assert!(p.foot.iter().all(|&c| inside(&p.poly, c)), "building doesn't fit");
            assert!(area(&p.poly) > 0.0);
            // Convex.
            let n = p.poly.len();
            for k in 0..n {
                let (a, b, c) = (p.poly[k], p.poly[(k + 1) % n], p.poly[(k + 2) % n]);
                // Anticlockwise as drawn: every corner turns left.
                assert!(cross(sub(b, a), sub(c, b)) <= 1e-3 * dist(a, b).max(dist(b, c)), "not convex");
            }
        }
        for (i, a) in w.parcels.iter().enumerate() {
            for b in &w.parcels[i + 1..] {
                assert!(!overlap(&a.poly, &b.poly), "lots overlap at {:?} / {:?}", a.poly, b.poly);
            }
        }
    }

    #[test]
    fn a_grid_block_gives_one_lot_per_tile() {
        // A block: two streets and two cross streets, six tiles apart.
        let w = town(&[
            straight(q(10.5, 10.5), q(16.5, 10.5)),
            straight(q(10.5, 16.5), q(16.5, 16.5)),
            straight(q(10.5, 10.5), q(10.5, 16.5)),
            straight(q(16.5, 10.5), q(16.5, 16.5)),
        ]);
        check_shapes(&w);
        // Inside the block (tiles 11..=15 across, 11..=15 down) the ring of
        // tiles along the streets are lots, each exactly its tile.
        for y in 11..=15 {
            for x in 11..=15 {
                let i = at(x, y);
                let ring = x == 11 || x == 15 || y == 11 || y == 15;
                match w.parcel_at(i) {
                    Some(p) => {
                        assert!(ring, "a lot in the middle of the block at {x},{y}");
                        assert!((p.area() - 1.0).abs() < 0.02, "lot at {x},{y} is {:?}", p.poly);
                        assert_eq!(p.poly.len(), 4);
                        let c = crate::roads::tile_centre(i);
                        assert!(dist(p.centre, c) < 0.02);
                    }
                    None => assert!(!ring, "no lot at {x},{y}"),
                }
            }
        }
    }

    #[test]
    fn lots_follow_a_curve() {
        let w = town(&[bent(q(5.5, 20.5), q(20.0, 5.0), q(35.5, 20.5))]);
        check_shapes(&w);
        assert!(w.parcels.len() > 30, "only {} lots", w.parcels.len());
        // Each building faces the road: its centre is about a tile from the
        // road centre, facing it.
        for p in &w.parcels {
            let (_, _, qn, d) = w.roads.nearest_on_road(p.centre, 3.0).unwrap();
            assert!((d - (HALF + 0.5 * FOOT)).abs() < 0.2, "{d}");
            let to = norm(sub(qn, p.centre));
            assert!(dot(to, p.face) > 0.95);
        }
        // Some aren't square: trapezoids on the bend.
        assert!(w.parcels.iter().any(|p| (p.area() - 1.0).abs() > 0.05 || p.poly.len() != 4));
    }

    #[test]
    fn corner_lots_at_an_angled_junction() {
        let w = town(&[straight(q(5.5, 20.5), q(35.5, 20.5)), straight(q(20.5, 20.5), q(32.5, 8.5))]);
        check_shapes(&w);
        // Lots in the acute corner are cut to fit: some have three or
        // five-plus sides.
        assert!(w.parcels.iter().any(|p| p.poly.len() != 4), "every lot is four-sided");
    }
}
