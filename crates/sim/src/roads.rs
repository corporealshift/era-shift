//! The road graph (stage 3 of DESIGN-free-roads.md).
//!
//! Roads are nodes joined by segments, each segment a cubic curve. Where
//! roads meet, the node is a junction: `junction` works out how far each
//! road is cut back and the shape of the junction surface between them,
//! with rounded kerbs, and `links` says which way traffic may turn there.
//!
//! For now the rest of the sim still runs on tiles. `World::roads_sync`
//! keeps the two in step: every tile a curve passes through is a road
//! tile, a curve is cut where its tiles stop being road, and road tiles no
//! curve covers (old saves, the map generator, tile drags) are turned
//! into straight segments.

use crate::*;

/// A point on the map, in tile units (tile (x, y) spans x..x+1, y..y+1).
pub type P = [f32; 2];

/// Half a road's width, sidewalks included.
pub const HALF: f32 = 0.5;
/// A sidewalk's width.
pub const SIDEWALK: f32 = 0.1;
/// Radius of the rounding at a junction's kerbs.
pub const CORNER_R: f32 = 0.18;
/// Points closer than this are the same node.
pub const EPS: f32 = 0.05;
/// Sampling step along a curve.
const STEP: f32 = 0.05;
/// Shortest segment kept.
const MIN_SEG: f32 = 0.2;

pub fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}
pub fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
pub fn mul(a: P, k: f32) -> P {
    [a[0] * k, a[1] * k]
}
pub fn dot(a: P, b: P) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
/// Positive when b turns clockwise from a, seen from above (x east, y
/// south): a right turn.
pub fn cross(a: P, b: P) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}
pub fn len(a: P) -> f32 {
    dot(a, a).sqrt()
}
pub fn dist(a: P, b: P) -> f32 {
    len(sub(a, b))
}
pub fn norm(a: P) -> P {
    let l = len(a);
    if l < 1e-9 { [1.0, 0.0] } else { mul(a, 1.0 / l) }
}
pub fn lerp(a: P, b: P, t: f32) -> P {
    add(a, mul(sub(b, a), t))
}
/// A quarter turn anticlockwise (to the left of a direction).
pub fn left(d: P) -> P {
    [d[1], -d[0]]
}
pub fn right(d: P) -> P {
    [-d[1], d[0]]
}

/// A cubic Bezier: end, control, control, end.
pub type Bez = [P; 4];

pub fn straight(a: P, b: P) -> Bez {
    [a, lerp(a, b, 1.0 / 3.0), lerp(a, b, 2.0 / 3.0), b]
}

/// A curve from a to b bent toward `via` (a quadratic through-handle, as
/// a cubic).
pub fn bent(a: P, via: P, b: P) -> Bez {
    [a, lerp(a, via, 2.0 / 3.0), lerp(b, via, 2.0 / 3.0), b]
}

pub fn eval(b: &Bez, t: f32) -> P {
    let u = 1.0 - t;
    let (k0, k1, k2, k3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    [
        k0 * b[0][0] + k1 * b[1][0] + k2 * b[2][0] + k3 * b[3][0],
        k0 * b[0][1] + k1 * b[1][1] + k2 * b[2][1] + k3 * b[3][1],
    ]
}

/// Direction of travel along the curve at t (unit).
pub fn tangent(b: &Bez, t: f32) -> P {
    let u = 1.0 - t;
    let d = add(
        add(mul(sub(b[1], b[0]), 3.0 * u * u), mul(sub(b[2], b[1]), 6.0 * u * t)),
        mul(sub(b[3], b[2]), 3.0 * t * t),
    );
    if len(d) < 1e-6 { norm(sub(b[3], b[0])) } else { norm(d) }
}

/// The two halves of a curve split at t (de Casteljau).
pub fn split(b: &Bez, t: f32) -> (Bez, Bez) {
    let ab = lerp(b[0], b[1], t);
    let bc = lerp(b[1], b[2], t);
    let cd = lerp(b[2], b[3], t);
    let abc = lerp(ab, bc, t);
    let bcd = lerp(bc, cd, t);
    let m = lerp(abc, bcd, t);
    ([b[0], ab, abc, m], [m, bcd, cd, b[3]])
}

/// The piece of a curve between t0 and t1.
pub fn piece(b: &Bez, t0: f32, t1: f32) -> Bez {
    let (_, r) = split(b, t0);
    if t0 >= 1.0 - 1e-6 {
        return [r[3]; 4];
    }
    let (l, _) = split(&r, ((t1 - t0) / (1.0 - t0)).clamp(0.0, 1.0));
    l
}

/// Points along a curve about `STEP` apart, with their parameters.
pub fn samples(b: &Bez) -> Vec<(f32, P)> {
    let rough = dist(b[0], b[1]) + dist(b[1], b[2]) + dist(b[2], b[3]);
    let n = ((rough / STEP).ceil() as usize).clamp(2, 4000);
    (0..=n).map(|k| {
        let t = k as f32 / n as f32;
        (t, eval(b, t))
    }).collect()
}

pub fn length(b: &Bez) -> f32 {
    samples(b).windows(2).map(|w| dist(w[0].1, w[1].1)).sum()
}

/// The parameter a distance `d` along the curve from its start (or, if
/// `from_end`, back from its end).
pub fn param_at(b: &Bez, d: f32, from_end: bool) -> f32 {
    let s = samples(b);
    let mut acc = 0.0;
    let it: Box<dyn Iterator<Item = (&(f32, P), &(f32, P))>> = if from_end {
        Box::new(s.iter().rev().zip(s.iter().rev().skip(1)))
    } else {
        Box::new(s.iter().zip(s.iter().skip(1)))
    };
    for (p, q) in it {
        let l = dist(p.1, q.1);
        if acc + l >= d {
            let f = if l > 0.0 { (d - acc) / l } else { 0.0 };
            return p.0 + (q.0 - p.0) * f;
        }
        acc += l;
    }
    if from_end { 0.0 } else { 1.0 }
}

pub fn tile_of(p: P) -> usize {
    let x = (p[0].floor() as i32).clamp(0, W as i32 - 1) as usize;
    let y = (p[1].floor() as i32).clamp(0, H as i32 - 1) as usize;
    idx(x, y)
}

pub fn tile_centre(i: usize) -> P {
    [(i % W) as f32 + 0.5, (i / W) as f32 + 0.5]
}

/// The tiles a curve passes through, in order, each joined to the next by
/// a side (where the curve cuts a tile's corner, the nearer of the two
/// tiles beside it is taken too).
pub fn curve_cells(b: &Bez) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    let s = samples(b);
    for w in s.windows(2) {
        // Finer steps so no tile is jumped.
        for k in 0..4 {
            let p = lerp(w[0].1, w[1].1, k as f32 / 4.0);
            let i = tile_of(p);
            let Some(&last) = out.last() else {
                out.push(i);
                continue;
            };
            if last == i {
                continue;
            }
            let (lx, ly, x, y) = ((last % W) as i32, (last / W) as i32, (i % W) as i32, (i / W) as i32);
            if (lx - x).abs() == 1 && (ly - y).abs() == 1 {
                let a = idx(x as usize, ly as usize);
                let c = idx(lx as usize, y as usize);
                out.push(if dist(tile_centre(a), p) <= dist(tile_centre(c), p) { a } else { c });
            }
            out.push(i);
        }
    }
    out.dedup();
    out
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Node {
    pub p: P,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Seg {
    pub a: usize,
    pub b: usize,
    /// The curve's two inner control points.
    pub c: [P; 2],
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RoadNet {
    pub nodes: Vec<Node>,
    pub segs: Vec<Seg>,
}

/// One end of a segment, at a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct End {
    pub seg: usize,
    /// The segment's start (node `a`) rather than its end.
    pub at_a: bool,
}

/// Where a road leaves a junction.
#[derive(Clone, Copy, Debug)]
pub struct Mouth {
    pub end: End,
    /// Direction the road leaves the node in (unit).
    pub dir: P,
    /// How far along the road the junction reaches.
    pub trim: f32,
    /// The parameter on the segment where the junction ends.
    pub t: f32,
    /// The centre of the road there, and its direction away from the node.
    pub at: P,
    pub along: P,
}

impl Mouth {
    /// The road's edge at the mouth, `h` from the centre: on its left (as
    /// it leaves the node) or its right.
    pub fn edge(&self, h: f32, on_left: bool) -> P {
        add(self.at, mul(if on_left { left(self.along) } else { right(self.along) }, h))
    }
}

#[derive(Clone, Debug)]
pub struct Junction {
    pub node: usize,
    pub p: P,
    /// The roads meeting here, anticlockwise.
    pub mouths: Vec<Mouth>,
}

/// Which way a car turns going through a junction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Straight,
    Left,
    Right,
    /// Back the way it came (only at a dead end).
    Back,
}

/// A way through a junction: in along one road, out along another, lane
/// to lane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    pub node: usize,
    pub from: End,
    pub to: End,
    pub turn: Turn,
}

impl RoadNet {
    pub fn bez(&self, s: usize) -> Bez {
        let g = &self.segs[s];
        [self.nodes[g.a].p, g.c[0], g.c[1], self.nodes[g.b].p]
    }

    pub fn ends(&self, n: usize) -> Vec<End> {
        let mut v = Vec::new();
        for (s, g) in self.segs.iter().enumerate() {
            if g.a == n {
                v.push(End { seg: s, at_a: true });
            }
            if g.b == n {
                v.push(End { seg: s, at_a: false });
            }
        }
        v
    }

    pub fn degree(&self, n: usize) -> usize {
        self.ends(n).len()
    }

    /// The direction a segment leaves its node in, at that end.
    pub fn dir_from(&self, e: End) -> P {
        let b = self.bez(e.seg);
        if e.at_a { tangent(&b, 0.0) } else { mul(tangent(&b, 1.0), -1.0) }
    }

    pub fn nearest_node(&self, p: P, r: f32) -> Option<usize> {
        self.nodes
            .iter()
            .enumerate()
            .filter(|(n, q)| dist(q.p, p) <= r && self.segs.iter().any(|g| g.a == *n || g.b == *n))
            .min_by(|a, b| dist(a.1.p, p).total_cmp(&dist(b.1.p, p)))
            .map(|(n, _)| n)
    }

    /// The nearest point on any road within r: (segment, parameter,
    /// point, distance).
    pub fn nearest_on_road(&self, p: P, r: f32) -> Option<(usize, f32, P, f32)> {
        let mut best: Option<(usize, f32, P, f32)> = None;
        for s in 0..self.segs.len() {
            let b = self.bez(s);
            if !near_box(&b, p, r) {
                continue;
            }
            let sm = samples(&b);
            for w in sm.windows(2) {
                let (q, f) = closest_on(w[0].1, w[1].1, p);
                let d = dist(q, p);
                if d <= r && best.is_none_or(|bb| d < bb.3) {
                    best = Some((s, w[0].0 + (w[1].0 - w[0].0) * f, q, d));
                }
            }
        }
        best
    }

    fn node_at(&mut self, p: P) -> usize {
        if let Some(n) = self.nodes.iter().position(|q| dist(q.p, p) < 1e-3) {
            return n;
        }
        self.nodes.push(Node { p });
        self.nodes.len() - 1
    }

    /// Split a segment at t; returns the new node between the halves.
    pub fn split_seg(&mut self, s: usize, t: f32) -> usize {
        let b = self.bez(s);
        let (l, r) = split(&b, t);
        self.nodes.push(Node { p: l[3] });
        let n = self.nodes.len() - 1;
        let old_b = self.segs[s].b;
        self.segs[s] = Seg { a: self.segs[s].a, b: n, c: [l[1], l[2]] };
        self.segs.push(Seg { a: n, b: old_b, c: [r[1], r[2]] });
        n
    }

    /// The node at p: an existing node within `EPS`, a split in a road
    /// passing within `EPS`, or a new node.
    pub fn attach(&mut self, p: P) -> usize {
        if let Some(n) = self.nearest_node(p, EPS) {
            return n;
        }
        if let Some((s, t, _, _)) = self.nearest_on_road(p, EPS) {
            let b = self.bez(s);
            let len_s = length(&b);
            // Near a segment's end: that end's node.
            if t * len_s < EPS {
                return self.segs[s].a;
            }
            if (1.0 - t) * len_s < EPS {
                return self.segs[s].b;
            }
            return self.split_seg(s, t);
        }
        self.node_at(p)
    }

    /// Add one segment between two nodes along a curve whose ends are
    /// moved onto the nodes. No crossings are looked for.
    fn push_seg(&mut self, a: usize, b: usize, mut c: Bez) -> Option<usize> {
        if a == b {
            return None;
        }
        let (pa, pb) = (self.nodes[a].p, self.nodes[b].p);
        let (da, db) = (sub(pa, c[0]), sub(pb, c[3]));
        c[0] = pa;
        c[1] = add(c[1], da);
        c[2] = add(c[2], db);
        c[3] = pb;
        if length(&c) < MIN_SEG * 0.5 {
            return None;
        }
        // The same road twice.
        if self.segs.iter().any(|g| {
            (g.a == a && g.b == b && dist(g.c[0], c[1]) < 0.1 && dist(g.c[1], c[2]) < 0.1)
                || (g.a == b && g.b == a && dist(g.c[0], c[2]) < 0.1 && dist(g.c[1], c[1]) < 0.1)
        }) {
            return None;
        }
        self.segs.push(Seg { a, b, c: [c[1], c[2]] });
        Some(self.segs.len() - 1)
    }

    /// Add a road along a curve. Its ends join roads they touch, and where
    /// it crosses a road a junction is made. Returns the new segments.
    pub fn add_road(&mut self, b: Bez) -> Vec<usize> {
        let mut out = Vec::new();
        if length(&b) < MIN_SEG {
            return out;
        }
        let mut start = self.attach(b[0]);
        let mut rest = b;
        rest[1] = add(rest[1], sub(self.nodes[start].p, rest[0]));
        rest[0] = self.nodes[start].p;
        let end_p = b[3];
        loop {
            // The first crossing along what's left, away from its ends.
            let mut first: Option<(f32, usize, f32)> = None;
            let rest_len = length(&rest);
            for s in 0..self.segs.len() {
                let sb = self.bez(s);
                for (tn, to) in crossings(&rest, &sb) {
                    let along = tn * rest_len;
                    if along < EPS * 2.0 || (1.0 - tn) * rest_len < EPS * 2.0 {
                        continue;
                    }
                    if first.is_none_or(|f| tn < f.0) {
                        first = Some((tn, s, to));
                    }
                }
            }
            let Some((tn, s, to)) = first else { break };
            let sb = self.bez(s);
            let sl = length(&sb);
            let n = if to * sl < EPS * 3.0 {
                self.segs[s].a
            } else if (1.0 - to) * sl < EPS * 3.0 {
                self.segs[s].b
            } else {
                self.split_seg(s, to)
            };
            let (l, r) = split(&rest, tn);
            if let Some(k) = self.push_seg(start, n, l) {
                out.push(k);
            }
            start = n;
            rest = r;
            rest[1] = add(rest[1], sub(self.nodes[n].p, rest[0]));
            rest[0] = self.nodes[n].p;
        }
        let end = self.attach(end_p);
        if let Some(k) = self.push_seg(start, end, rest) {
            out.push(k);
        }
        out
    }

    /// Take a segment away, and any node left with no road.
    pub fn remove_seg(&mut self, s: usize) {
        self.segs.remove(s);
        self.compact();
    }

    /// Drop nodes no segment uses, renumbering the rest.
    pub fn compact(&mut self) {
        let mut used = vec![false; self.nodes.len()];
        for g in &self.segs {
            used[g.a] = true;
            used[g.b] = true;
        }
        let mut map = vec![usize::MAX; self.nodes.len()];
        let mut nodes = Vec::new();
        for (n, node) in self.nodes.iter().enumerate() {
            if used[n] {
                map[n] = nodes.len();
                nodes.push(*node);
            }
        }
        for g in self.segs.iter_mut() {
            g.a = map[g.a];
            g.b = map[g.b];
        }
        self.nodes = nodes;
    }

    /// The junction at a node: the roads that meet there and how far
    /// each is cut back so the junction's kerbs can round off between
    /// them.
    pub fn junction(&self, n: usize) -> Junction {
        let p = self.nodes[n].p;
        let mut ends: Vec<(f32, End, P)> = self
            .ends(n)
            .into_iter()
            .map(|e| {
                let d = self.dir_from(e);
                (d[1].atan2(d[0]), e, d)
            })
            .collect();
        // Anticlockwise as drawn: x east, y south, so by falling angle.
        ends.sort_by(|a, b| b.0.total_cmp(&a.0));
        let k = ends.len();
        let mut trim = vec![0.0f32; k];
        if k >= 2 {
            for i in 0..k {
                let j = (i + 1) % k;
                if let Some((s, u)) = gap_corner(p, ends[i].2, ends[j].2, HALF) {
                    if s > 0.0 && u > 0.0 {
                        trim[i] = trim[i].max(s + CORNER_R);
                        trim[j] = trim[j].max(u + CORNER_R);
                    }
                }
            }
        }
        let mouths = ends
            .iter()
            .zip(trim)
            .map(|(&(_, e, d), tr)| {
                let b = self.bez(e.seg);
                let l = length(&b);
                // The other end's junction gets its share too.
                let tr = tr.min(l * 0.45);
                let t = param_at(&b, tr, !e.at_a);
                let tan = tangent(&b, t);
                Mouth { end: e, dir: d, trim: tr, t, at: eval(&b, t), along: if e.at_a { tan } else { mul(tan, -1.0) } }
            })
            .collect();
        Junction { node: n, p, mouths }
    }

    /// Every segment's span between the junctions at its ends: (t at a, t
    /// at b).
    pub fn spans(&self) -> (Vec<Junction>, Vec<(f32, f32)>) {
        let js: Vec<Junction> = (0..self.nodes.len()).map(|n| self.junction(n)).collect();
        let mut sp = vec![(0.0, 1.0); self.segs.len()];
        for j in &js {
            for m in &j.mouths {
                if m.end.at_a {
                    sp[m.end.seg].0 = m.t;
                } else {
                    sp[m.end.seg].1 = m.t;
                }
            }
        }
        (js, sp)
    }

    /// Ways through every junction.
    pub fn links(&self) -> Vec<Link> {
        let mut v = Vec::new();
        for n in 0..self.nodes.len() {
            let ends = self.ends(n);
            for &from in &ends {
                // Arriving: heading into the node.
                let heading = mul(self.dir_from(from), -1.0);
                for &to in &ends {
                    if from == to && ends.len() > 1 {
                        continue;
                    }
                    let out = self.dir_from(to);
                    let turn = if from == to {
                        Turn::Back
                    } else {
                        let c = cross(heading, out);
                        let d = dot(heading, out);
                        if d > 0.5f32.sqrt() {
                            Turn::Straight
                        } else if c > 0.0 {
                            Turn::Right
                        } else {
                            Turn::Left
                        }
                    };
                    v.push(Link { node: n, from, to, turn });
                }
            }
        }
        v
    }

    /// Whether a node just joins two pieces of one street running on
    /// smoothly (no junction, no corner).
    pub fn through(&self, n: usize) -> bool {
        let e = self.ends(n);
        e.len() == 2 && dot(self.dir_from(e[0]), self.dir_from(e[1])) < -0.85
    }

    /// Streets: runs of segments joined end to end through `through`
    /// nodes. Each is its segments, its points in order (sampled), and
    /// its end nodes.
    pub fn streets(&self) -> Vec<(Vec<usize>, Vec<P>, usize, usize)> {
        let mut done = vec![false; self.segs.len()];
        let mut out = Vec::new();
        for s0 in 0..self.segs.len() {
            if done[s0] {
                continue;
            }
            done[s0] = true;
            // Walk back from a to the street's start, then forward.
            let mut start = (s0, true); // (segment, entered at its a end)
            let mut node = self.segs[s0].a;
            let mut guard = 0;
            while self.through(node) && guard < self.segs.len() {
                guard += 1;
                let e = self.ends(node).into_iter().find(|e| e.seg != start.0).unwrap();
                if e.seg == s0 || done[e.seg] && e.seg != s0 {
                    break;
                }
                done[e.seg] = true;
                // Coming back along e: it's entered at its far end.
                start = (e.seg, !e.at_a);
                node = if e.at_a { self.segs[e.seg].b } else { self.segs[e.seg].a };
            }
            let first_node = node;
            let mut segs = Vec::new();
            let mut pts: Vec<P> = Vec::new();
            let (mut cur, mut fwd) = start;
            let mut guard = 0;
            loop {
                guard += 1;
                done[cur] = true;
                segs.push(cur);
                let mut sm: Vec<P> = samples(&self.bez(cur)).into_iter().map(|(_, p)| p).collect();
                if !fwd {
                    sm.reverse();
                }
                if !pts.is_empty() {
                    sm.remove(0);
                }
                pts.extend(sm);
                let end = if fwd { self.segs[cur].b } else { self.segs[cur].a };
                if !self.through(end) || guard > self.segs.len() {
                    out.push((segs, pts, first_node, end));
                    break;
                }
                let Some(e) = self.ends(end).into_iter().find(|e| e.seg != cur) else {
                    out.push((segs, pts, first_node, end));
                    break;
                };
                if segs.contains(&e.seg) {
                    out.push((segs, pts, first_node, end));
                    break;
                }
                cur = e.seg;
                fwd = e.at_a;
            }
        }
        out
    }

    /// Join the two halves of a straight street wherever a node does
    /// nothing but split it.
    pub fn merge_straight(&mut self) {
        loop {
            let mut merged = false;
            for n in 0..self.nodes.len() {
                if !self.through(n) {
                    continue;
                }
                let e = self.ends(n);
                let (b1, b2) = (self.bez(e[0].seg), self.bez(e[1].seg));
                let is_straight = |b: &Bez| {
                    let d = norm(sub(b[3], b[0]));
                    [b[1], b[2]].iter().all(|c| cross(sub(*c, b[0]), d).abs() < 1e-3)
                };
                if !is_straight(&b1) || !is_straight(&b2) {
                    continue;
                }
                let far = |e: End| if e.at_a { self.segs[e.seg].b } else { self.segs[e.seg].a };
                let (x, y) = (far(e[0]), far(e[1]));
                if x == y {
                    continue;
                }
                // Collinear: the far ends and the node on one line.
                let (px, py, pn) = (self.nodes[x].p, self.nodes[y].p, self.nodes[n].p);
                if cross(sub(pn, px), norm(sub(py, px))).abs() > 1e-3 {
                    continue;
                }
                let (s1, s2) = (e[0].seg.max(e[1].seg), e[0].seg.min(e[1].seg));
                self.segs.remove(s1);
                self.segs.remove(s2);
                self.segs.push(Seg { a: x, b: y, c: [lerp(px, py, 1.0 / 3.0), lerp(px, py, 2.0 / 3.0)] });
                merged = true;
                break;
            }
            if !merged {
                break;
            }
        }
        self.compact();
    }

    /// The tiles a segment passes through.
    pub fn cells(&self, s: usize) -> Vec<usize> {
        curve_cells(&self.bez(s))
    }
}

/// The corner between two roads leaving p in directions d1 then d2
/// (anticlockwise): where d1's left edge meets d2's right edge, as
/// distances along each road. None if they run parallel.
pub fn gap_corner(p: P, d1: P, d2: P, h: f32) -> Option<(f32, f32)> {
    let a = add(p, mul(left(d1), h));
    let b = add(p, mul(right(d2), h));
    let c = cross(d1, d2);
    if c.abs() < 0.03 {
        return None;
    }
    let ba = sub(b, a);
    Some((cross(ba, d2) / c, cross(ba, d1) / c))
}

/// The point where d1's left edge meets d2's right edge, `h` out.
pub fn corner_point(p: P, d1: P, d2: P, h: f32) -> Option<P> {
    gap_corner(p, d1, d2, h).map(|(s, _)| add(add(p, mul(left(d1), h)), mul(d1, s)))
}

impl Junction {
    /// The kerb line from road k's left edge round to the next road's
    /// right edge, `h` from the road centres: a rounded corner (a
    /// quadratic curve about where the two edges would meet), or straight
    /// across where they don't. `n` points, ends included.
    pub fn corner(&self, k: usize, h: f32, n: usize) -> Vec<P> {
        let m = &self.mouths[k];
        let q = &self.mouths[(k + 1) % self.mouths.len()];
        let a = m.edge(h, true);
        let b = q.edge(h, false);
        let x = corner_point(self.p, m.dir, q.dir, h).filter(|x| dist(*x, self.p) < 3.0 * HALF + m.trim.max(q.trim));
        (0..n)
            .map(|i| {
                let t = i as f32 / (n - 1) as f32;
                match x {
                    Some(x) => lerp(lerp(a, x, t), lerp(x, b, t), t),
                    None => lerp(a, b, t),
                }
            })
            .collect()
    }

    /// The outline of the junction's surface `h` out from the road
    /// centres, anticlockwise.
    pub fn outline(&self, h: f32, n: usize) -> Vec<P> {
        let mut v = Vec::new();
        if self.mouths.len() < 2 {
            return v;
        }
        for k in 0..self.mouths.len() {
            v.push(self.mouths[k].edge(h, false));
            v.extend(self.corner(k, h, n));
        }
        v
    }
}

/// The point on segment ab nearest p, and how far along it is.
fn closest_on(a: P, b: P, p: P) -> (P, f32) {
    let ab = sub(b, a);
    let l2 = dot(ab, ab);
    let f = if l2 < 1e-12 { 0.0 } else { (dot(sub(p, a), ab) / l2).clamp(0.0, 1.0) };
    (lerp(a, b, f), f)
}

fn bbox(b: &Bez) -> (P, P) {
    let mut lo = b[0];
    let mut hi = b[0];
    for q in b {
        lo = [lo[0].min(q[0]), lo[1].min(q[1])];
        hi = [hi[0].max(q[0]), hi[1].max(q[1])];
    }
    (lo, hi)
}

fn near_box(b: &Bez, p: P, r: f32) -> bool {
    let (lo, hi) = bbox(b);
    p[0] >= lo[0] - r && p[0] <= hi[0] + r && p[1] >= lo[1] - r && p[1] <= hi[1] + r
}

/// Where two curves cross: (t on the first, t on the second).
pub fn crossings(b1: &Bez, b2: &Bez) -> Vec<(f32, f32)> {
    let (l1, h1) = bbox(b1);
    let (l2, h2) = bbox(b2);
    if l1[0] > h2[0] || l2[0] > h1[0] || l1[1] > h2[1] || l2[1] > h1[1] {
        return Vec::new();
    }
    let s1 = samples(b1);
    let s2 = samples(b2);
    let mut out = Vec::new();
    for w1 in s1.windows(2) {
        let (a, b) = (w1[0].1, w1[1].1);
        for w2 in s2.windows(2) {
            let (c, d) = (w2[0].1, w2[1].1);
            let r = sub(b, a);
            let s = sub(d, c);
            let den = cross(r, s);
            if den.abs() < 1e-9 {
                continue;
            }
            let ca = sub(c, a);
            let t = cross(ca, s) / den;
            let u = cross(ca, r) / den;
            if (0.0..1.0).contains(&t) && (0.0..1.0).contains(&u) {
                out.push((w1[0].0 + (w1[1].0 - w1[0].0) * t, w2[0].0 + (w2[1].0 - w2[0].0) * u));
            }
        }
    }
    out
}

/// A road tile the graph draws: on the ground (not a deck or expressway).
pub fn graph_tile(t: &Tile) -> bool {
    matches!(t.kind, Kind::Road | Kind::Crossing) && t.deck.is_none() && t.freeway == 0
}

impl World {
    /// Keep the road graph and the road tiles in step (see the module
    /// notes). Cheap enough to run whenever the map changes.
    pub fn roads_sync(&mut self) {
        self.cut_roads();
        let mut cover = self.road_cover();
        self.convert_tile_roads(&mut cover);
        self.roads.merge_straight();
        self.road_cover = self.road_cover();
        let mut near: Vec<Option<(P, P, f32)>> = vec![None; N];
        for s in 0..self.roads.segs.len() {
            let sm = samples(&self.roads.bez(s));
            for w in sm.windows(2) {
                let (a, b) = (w[0].1, w[1].1);
                let i = tile_of(lerp(a, b, 0.5));
                let (q, _) = closest_on(a, b, tile_centre(i));
                let d = dist(q, tile_centre(i));
                if near[i].is_none_or(|n| d < n.2) {
                    near[i] = Some((q, norm(sub(b, a)), d));
                }
            }
        }
        self.road_near = near.into_iter().map(|n| n.map(|(q, d, _)| (q, d))).collect();
        self.refresh_parcels();
    }

    /// Tiles the graph's roads pass through.
    pub fn road_cover(&self) -> Vec<bool> {
        let mut cover = vec![false; N];
        for s in 0..self.roads.segs.len() {
            for i in self.roads.cells(s) {
                cover[i] = true;
            }
        }
        cover
    }

    /// Cut every road where its tiles are no longer road.
    fn cut_roads(&mut self) {
        let net = &self.roads;
        let mut keep: Vec<Seg> = Vec::new();
        let mut cut: Vec<(usize, Vec<(f32, f32)>)> = Vec::new();
        for (s, g) in net.segs.iter().enumerate() {
            let b = net.bez(s);
            let sm = samples(&b);
            let good: Vec<bool> = sm.iter().map(|(_, p)| graph_tile(&self.tiles[tile_of(*p)])).collect();
            if good.iter().all(|&g| g) {
                keep.push(*g);
                continue;
            }
            let mut runs = Vec::new();
            let mut start: Option<usize> = None;
            for k in 0..=sm.len() {
                let ok = k < sm.len() && good[k];
                match (ok, start) {
                    (true, None) => start = Some(k),
                    (false, Some(a)) => {
                        runs.push((sm[a].0, sm[k - 1].0));
                        start = None;
                    }
                    _ => {}
                }
            }
            cut.push((s, runs));
        }
        if cut.is_empty() {
            return;
        }
        let old = self.roads.clone();
        self.roads.segs = keep;
        for (s, runs) in cut {
            let g = old.segs[s];
            let b = old.bez(s);
            for (t0, t1) in runs {
                let pb = piece(&b, t0, t1);
                if length(&pb) < MIN_SEG {
                    continue;
                }
                let a = if t0 <= 0.0 { g.a } else { self.roads.node_at(pb[0]) };
                let e = if t1 >= 1.0 { g.b } else { self.roads.node_at(pb[3]) };
                self.roads.push_seg(a, e, pb);
            }
        }
        self.roads.compact();
    }

    /// Road tiles the graph doesn't cover yet become straight segments
    /// between tile centres, joined to the roads beside them.
    fn convert_tile_roads(&mut self, cover: &mut [bool]) {
        let todo = |w: &World, c: &[bool], i: usize| graph_tile(&w.tiles[i]) && !c[i];
        if !(0..N).any(|i| todo(self, cover, i)) {
            return;
        }
        let road_dirs = |w: &World, i: usize| -> Vec<(i32, i32)> {
            let (x, y) = ((i % W) as i32, (i / W) as i32);
            [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .into_iter()
                .filter(|(dx, dy)| {
                    let (nx, ny) = (x + dx, y + dy);
                    nx >= 0 && ny >= 0 && nx < W as i32 && ny < H as i32 && w.tiles[idx(nx as usize, ny as usize)].kind.is_road()
                })
                .collect()
        };
        let next = |i: usize, d: (i32, i32)| idx(((i % W) as i32 + d.0) as usize, ((i / W) as i32 + d.1) as usize);
        let is_node = |w: &World, c: &[bool], i: usize| {
            let ds = road_dirs(w, i);
            ds.len() != 2 || ds[0].0 != -ds[1].0 || ds[0].1 != -ds[1].1 || ds.iter().any(|&d| !todo(w, c, next(i, d)))
        };
        let todo_tiles: Vec<usize> = (0..N).filter(|&i| todo(self, cover, i)).collect();
        let mut nodes: std::collections::HashSet<usize> = todo_tiles.iter().copied().filter(|&i| is_node(self, cover, i)).collect();
        let mut done_edges: std::collections::HashSet<(usize, (i32, i32))> = Default::default();
        let mut visited = vec![false; N];
        let mut processed: std::collections::HashSet<usize> = Default::default();
        let mut new_segs: Vec<(P, P)> = Vec::new();
        let mut joins: Vec<(P, usize)> = Vec::new();
        loop {
            let mut fresh: Vec<usize> = nodes.iter().copied().filter(|n| !processed.contains(n)).collect();
            fresh.sort();
            for u in fresh {
                processed.insert(u);
                visited[u] = true;
                for d in road_dirs(self, u) {
                    let v = next(u, d);
                    if !todo(self, cover, v) {
                        // A road the graph has, or a deck or depot.
                        joins.push((tile_centre(u), v));
                        continue;
                    }
                    if !done_edges.insert((u, d)) {
                        continue;
                    }
                    let mut e = v;
                    while !nodes.contains(&e) {
                        visited[e] = true;
                        e = next(e, d);
                    }
                    done_edges.insert((e, (-d.0, -d.1)));
                    new_segs.push((tile_centre(u), tile_centre(e)));
                }
            }
            // A ring of road with no junction: start it anywhere.
            match todo_tiles.iter().find(|&&i| !visited[i]) {
                Some(&i) => {
                    nodes.insert(i);
                }
                None => break,
            }
        }
        for (a, b) in new_segs {
            let na = self.roads.node_at(a);
            let nb = self.roads.node_at(b);
            self.roads.push_seg(na, nb, straight(a, b));
        }
        for (p, v) in joins {
            let np = self.roads.node_at(p);
            let edge = lerp(p, tile_centre(v), 0.5);
            let target = if graph_tile(&self.tiles[v]) {
                // Meet the graph's road through the next tile.
                let c = tile_centre(v);
                match self.roads.nearest_on_road(c, 0.75) {
                    Some((s, t, q, _)) => Some(match self.roads.nearest_node(q, 0.1) {
                        Some(n) => n,
                        None => {
                            let l = length(&self.roads.bez(s));
                            if t * l < 0.1 {
                                self.roads.segs[s].a
                            } else if (1.0 - t) * l < 0.1 {
                                self.roads.segs[s].b
                            } else {
                                self.roads.split_seg(s, t)
                            }
                        }
                    }),
                    None => self.roads.nearest_node(c, 0.75),
                }
            } else {
                None
            };
            match target {
                Some(n) if n != np => {
                    let q = self.roads.nodes[n].p;
                    self.roads.push_seg(np, n, straight(p, q));
                }
                Some(_) => {}
                // A deck, depot or expressway: up to the tile's edge.
                None => {
                    let ne = self.roads.node_at(edge);
                    self.roads.push_seg(np, ne, straight(p, edge));
                }
            }
        }
        self.roads.compact();
        for c in cover.iter_mut() {
            *c = false;
        }
        cover.copy_from_slice(&self.road_cover());
    }

    /// The tiles a road along this curve would take, and what building it
    /// would cost (as a road dragged over those tiles).
    pub fn plan_road_curve(&self, b: &Bez) -> (Plan, Vec<usize>) {
        let cells = self.curve_new_cells(b);
        (self.plan(Tool::Road, &cells), cells)
    }

    /// The tiles under a curve that aren't road yet (crossing a street
    /// leaves it as it is, unlike dragging the road tool along it).
    fn curve_new_cells(&self, b: &Bez) -> Vec<usize> {
        curve_cells(b).into_iter().filter(|&i| !self.tiles[i].kind.is_road()).collect()
    }

    /// Build a road along a curve: the tiles it crosses become road (as
    /// with a dragged road), and the curve joins the graph, with
    /// junctions where it meets other roads.
    pub fn build_road_curve(&mut self, b: &Bez) -> Plan {
        let before = self.roads.clone();
        let all_road = curve_cells(b).iter().all(|&i| graph_tile(&self.tiles[i]));
        let cells = self.curve_new_cells(b);
        let plan = self.plan(Tool::Road, &cells);
        if plan.ops.is_empty() && !all_road {
            return plan;
        }
        self.roads.add_road(*b);
        let p = self.apply_undoable_roads(Tool::Road, &cells, before.clone());
        if p.ops.is_empty() && !all_road {
            self.roads = before;
        }
        self.roads_sync();
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn net_of(roads: &[Bez]) -> RoadNet {
        let mut n = RoadNet::default();
        for b in roads {
            n.add_road(*b);
        }
        n
    }

    #[test]
    fn crossing_roads_make_a_junction() {
        let n = net_of(&[straight([10.0, 20.0], [30.0, 20.0]), straight([20.0, 10.0], [20.0, 30.0])]);
        assert_eq!(n.segs.len(), 4);
        assert_eq!(n.nodes.len(), 5);
        let mid = n.nearest_node([20.0, 20.0], 0.1).expect("a junction at the crossing");
        assert_eq!(n.degree(mid), 4);
    }

    #[test]
    fn a_road_ending_on_another_makes_a_tee() {
        let n = net_of(&[straight([10.0, 20.0], [30.0, 20.0]), straight([20.0, 10.0], [20.0, 20.0])]);
        let mid = n.nearest_node([20.0, 20.0], 0.1).unwrap();
        assert_eq!(n.degree(mid), 3);
        assert_eq!(n.segs.len(), 3);
    }

    #[test]
    fn a_curve_crossing_two_roads_splits_both() {
        let mut n = net_of(&[straight([10.0, 15.0], [30.0, 15.0]), straight([10.0, 25.0], [30.0, 25.0])]);
        let made = n.add_road(bent([12.0, 10.0], [20.0, 20.0], [28.0, 30.0]));
        assert_eq!(made.len(), 3);
        assert_eq!(n.segs.len(), 7);
        assert_eq!((0..n.nodes.len()).filter(|&k| n.degree(k) == 4).count(), 2);
    }

    #[test]
    fn junction_cuts_roads_back_and_rounds_corners() {
        let n = net_of(&[straight([10.0, 20.0], [30.0, 20.0]), straight([20.0, 10.0], [20.0, 30.0])]);
        let mid = n.nearest_node([20.0, 20.0], 0.1).unwrap();
        let j = n.junction(mid);
        assert_eq!(j.mouths.len(), 4);
        for m in &j.mouths {
            assert!((m.trim - (HALF + CORNER_R)).abs() < 0.02, "trim {}", m.trim);
        }
        // Each rounded corner bulges into the corner between the roads,
        // inside the square corner where the kerbs would meet.
        for k in 0..4 {
            let c = j.corner(k, HALF, 5);
            let mid_pt = c[2];
            let d = dist(mid_pt, [20.0, 20.0]);
            assert!(d > HALF * 2f32.sqrt() && d < HALF * 2f32.sqrt() + CORNER_R, "corner point at {d}");
        }
        // A straight road through a degree-2 node isn't cut back.
        let s = net_of(&[straight([10.0, 20.0], [20.0, 20.0]), straight([20.0, 20.0], [30.0, 20.0])]);
        let k = s.nearest_node([20.0, 20.0], 0.1).unwrap();
        assert!(s.junction(k).mouths.iter().all(|m| m.trim < 1e-3));
    }

    #[test]
    fn turns_through_a_crossroads() {
        let n = net_of(&[straight([10.0, 20.0], [30.0, 20.0]), straight([20.0, 10.0], [20.0, 30.0])]);
        let mid = n.nearest_node([20.0, 20.0], 0.1).unwrap();
        let links: Vec<Link> = n.links().into_iter().filter(|l| l.node == mid).collect();
        assert_eq!(links.len(), 12);
        // Heading east (in from the west arm), south is a right turn.
        let west = n.ends(mid).into_iter().find(|&e| n.dir_from(e)[0] < -0.9).unwrap();
        let south = n.ends(mid).into_iter().find(|&e| n.dir_from(e)[1] > 0.9).unwrap();
        let l = links.iter().find(|l| l.from == west && l.to == south).unwrap();
        assert_eq!(l.turn, Turn::Right);
        assert_eq!(links.iter().filter(|l| l.turn == Turn::Straight).count(), 4);
    }

    #[test]
    fn curve_cells_join_by_sides() {
        let c = curve_cells(&bent([10.2, 10.3], [20.0, 10.0], [24.7, 21.6]));
        for w in c.windows(2) {
            let (a, b) = (w[0], w[1]);
            let d = ((a % W) as i32 - (b % W) as i32).abs() + ((a / W) as i32 - (b / W) as i32).abs();
            assert_eq!(d, 1, "tiles {a} and {b} only touch at a corner");
        }
        assert_eq!(c[0], idx(10, 10));
        assert_eq!(*c.last().unwrap(), idx(24, 21));
    }

    #[test]
    fn tile_roads_become_the_graph_and_bulldozing_cuts_it() {
        let mut w = World::new(1);
        w.money = 1e6;
        w.apply(Tool::Road, &drag_cells(Tool::Road, (OX + 10, OY + 20), (OX + 30, OY + 20)));
        w.apply(Tool::Road, &drag_cells(Tool::Road, (OX + 20, OY + 10), (OX + 20, OY + 20)));
        let net = &w.roads;
        let tee = net.nearest_node([OX as f32 + 20.5, OY as f32 + 20.5], 0.1).expect("a junction");
        assert_eq!(net.degree(tee), 3);
        assert!((0..N).all(|i| !graph_tile(&w.tiles[i]) || w.road_cover[i]));
        // Take out a tile in the middle of the east arm: it splits there.
        let segs = w.roads.segs.len();
        w.apply(Tool::Bulldoze, &[at(25, 20)]);
        assert_eq!(w.roads.segs.len(), segs + 1);
        assert!(!w.road_cover[at(25, 20)]);
        assert!(w.road_cover[at(24, 20)] && w.road_cover[at(26, 20)]);
    }

    #[test]
    fn a_drawn_curve_lays_road_tiles_and_joins_the_street() {
        let mut w = World::new(1);
        w.money = 1e6;
        w.apply(Tool::Road, &drag_cells(Tool::Road, (OX + 10, OY + 20), (OX + 40, OY + 20)));
        let y = OY as f32 + 20.5;
        let b = bent([OX as f32 + 15.5, y], [OX as f32 + 25.0, OY as f32 + 32.0], [OX as f32 + 35.5, y]);
        let p = w.build_road_curve(&b);
        assert!(!p.ops.is_empty(), "{:?}", p.note);
        for i in curve_cells(&b) {
            assert!(w.tiles[i].kind.is_road(), "tile {i} not road");
        }
        let a = w.roads.nearest_node([OX as f32 + 15.5, y], 0.1).unwrap();
        let e = w.roads.nearest_node([OX as f32 + 35.5, y], 0.1).unwrap();
        assert_eq!(w.roads.degree(a), 3);
        assert_eq!(w.roads.degree(e), 3);
        // Undo takes the curve away again.
        w.undo().unwrap();
        assert!(w.roads.nearest_node([OX as f32 + 15.5, y], 0.1).is_none_or(|n| w.roads.degree(n) == 2));
    }

    #[test]
    fn saves_keep_the_curves() {
        let mut w = World::new(1);
        w.money = 1e6;
        let b = bent([OX as f32 + 10.5, OY as f32 + 10.5], [OX as f32 + 20.0, OY as f32 + 10.0], [OX as f32 + 20.5, OY as f32 + 20.5]);
        w.build_road_curve(&b);
        let v = World::from_json(&w.to_json()).unwrap();
        assert_eq!(v.roads, w.roads);
    }
}
