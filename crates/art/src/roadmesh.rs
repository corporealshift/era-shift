//! Roads drawn from the road graph (`era_sim::roads`): each segment a
//! band along its curve with sidewalks and kerbs, each junction a surface
//! between the roads with rounded kerbs at its corners. The tile mesh
//! leaves the ground bare under them.

use crate::mesh::*;
use crate::overlay::{self, Overlay};
use crate::terrain::{self, ground_y, hash01, surface, Surface, ASPHALT, BOARDWALK, COBBLE, DIRT, MACADAM, RUT, SETTS};
use era_sim::roads::{self, Junction, P, HALF, SIDEWALK};
use era_sim::*;

const ROAD_Y: f32 = 0.004;
const MARK_Y: f32 = 0.0065;
const DASH: Rgba = [0.95, 0.85, 0.35, 1.0];
const ZEBRA: Rgba = with([0.86, 0.86, 0.82, 1.0], mat::PAINT);

/// How the street is surfaced at a point, from the tile under it.
struct Look {
    i: usize,
    kind: Surface,
    road: Rgba,
    walk: Rgba,
    kerb_h: f32,
}

fn look(w: &World, p: P, ov: Overlay) -> Look {
    let i = roads::tile_of(p);
    let t = &w.tiles[i];
    let kind = surface(w, i);
    let col = match kind {
        Surface::Dirt if t.bridge => [0.46, 0.36, 0.26, 1.0],
        Surface::Dirt => mix(DIRT, [0.50, 0.44, 0.30, 1.0], hash01(i, 5) * 0.6),
        Surface::Setts => SETTS,
        Surface::Macadam => mix(MACADAM, COBBLE, hash01(i, 5) * 0.3),
        Surface::Asphalt => ASPHALT,
    };
    let walk = if kind == Surface::Dirt { BOARDWALK } else { terrain::SIDEWALK };
    let tint = |c: Rgba| -> Rgba {
        match (ov, overlay::value(w, i, ov)) {
            (Overlay::None, _) => c,
            (Overlay::Traffic, _) => darken(c, 0.55),
            (_, Some(v)) => mix(c, overlay::heat(v), 0.8),
            (_, None) => darken(c, 0.55),
        }
    };
    let road = if ov == Overlay::Traffic { overlay::heat(overlay::value(w, i, ov).unwrap_or(1.0)) } else { tint(col) };
    Look { i, kind, road, walk: tint(walk), kerb_h: if kind == Surface::Dirt { 0.01 } else { 0.016 } }
}

fn at(p: P, y: f32) -> V3 {
    [p[0], y, p[1]]
}

fn off(p: P, d: P, o: f32) -> P {
    roads::add(p, roads::mul(roads::left(d), o))
}

/// A strip between offsets o0 and o1 from the centre line, between two
/// cross-sections (point and direction), at height y.
fn strip(m: &mut Mesh, a: (P, P), b: (P, P), o0: f32, o1: f32, y: f32, col: Rgba) {
    let (p0, p1, p2, p3) = (off(a.0, a.1, o0), off(a.0, a.1, o1), off(b.0, b.1, o1), off(b.0, b.1, o0));
    m.quad_out(at(p0, y), at(p1, y), at(p2, y), at(p3, y), col, [p0[0], y - 1.0, p0[1]]);
}

/// A kerb's face at offset o, from y0 up to y1, facing toward `face`
/// (+1: the left of the road, -1: the right).
fn face(m: &mut Mesh, a: (P, P), b: (P, P), o: f32, y0: f32, y1: f32, col: Rgba, toward: f32) {
    let (p0, p1) = (off(a.0, a.1, o), off(b.0, b.1, o));
    let inside = off(roads::lerp(a.0, b.0, 0.5), roads::lerp(a.1, b.1, 0.5), o - toward * 0.5);
    m.quad_out(at(p0, y0), at(p1, y0), at(p1, y1), at(p0, y1), darken(col, 0.85), at(inside, 0.5 * (y0 + y1)));
}

/// Draw every road in the graph.
pub fn roads(m: &mut Mesh, w: &World, ov: Overlay) {
    let net = &w.roads;
    if net.segs.is_empty() {
        return;
    }
    let v0 = m.positions.len();
    let i0 = m.indices.len();
    let (js, spans) = net.spans();
    let traffic = ov == Overlay::Traffic;
    for s in 0..net.segs.len() {
        segment(m, w, s, spans[s], ov, traffic);
    }
    for j in &js {
        if j.mouths.len() >= 2 {
            junction(m, w, j, ov, traffic);
        } else if j.mouths.len() == 1 {
            dead_end(m, w, j, ov);
        }
    }
    // Lay it over the hills, as the tiles are.
    for v in v0..m.positions.len() {
        let p = m.positions[v];
        let t = &w.tiles[roads::tile_of([p[0], p[2]])];
        if !t.bridge {
            m.positions[v][1] += ground_y(w, p[0], p[2]);
        }
    }
    m.renormal(i0);
}

fn segment(m: &mut Mesh, w: &World, s: usize, (t0, t1): (f32, f32), ov: Overlay, traffic: bool) {
    let b = w.roads.bez(s);
    let piece = roads::piece(&b, t0, t1);
    let l = roads::length(&piece);
    if l < 0.01 {
        return;
    }
    let n = ((l / 0.125).ceil() as usize).max(1);
    let secs: Vec<(P, P)> = (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            (roads::eval(&piece, t), roads::tangent(&piece, t))
        })
        .collect();
    let hin = HALF - SIDEWALK;
    let mut along = 0.0f32;
    for k in 0..n {
        let (a, c) = (secs[k], secs[k + 1]);
        let step = roads::dist(a.0, c.0);
        let mid = roads::lerp(a.0, c.0, 0.5);
        let lk = look(w, mid, ov);
        let t = &w.tiles[lk.i];
        let kh = lk.kerb_h;
        strip(m, a, c, -hin, hin, ROAD_Y, lk.road);
        strip(m, a, c, hin, HALF, kh, lk.walk);
        strip(m, a, c, -HALF, -hin, kh, lk.walk);
        face(m, a, c, hin, ROAD_Y, kh, lk.walk, -1.0);
        face(m, a, c, -hin, ROAD_Y, kh, lk.walk, 1.0);
        face(m, a, c, HALF, 0.0, kh, lk.walk, 1.0);
        face(m, a, c, -HALF, 0.0, kh, lk.walk, -1.0);
        if !traffic {
            match lk.kind {
                Surface::Dirt if !t.bridge => {
                    for g in [-0.12, 0.12] {
                        strip(m, a, c, g - 0.025, g + 0.025, 0.0055, RUT);
                    }
                }
                Surface::Setts => {
                    // Courses of setts across the street.
                    let c2 = darken(SETTS, 0.82);
                    let mut x = (along / 0.17).ceil() * 0.17;
                    while x < along + step {
                        let f = (x - along) / step.max(1e-4);
                        let q = (roads::lerp(a.0, c.0, f), roads::lerp(a.1, c.1, f));
                        let e = (roads::add(q.0, roads::mul(q.1, 0.012)), q.1);
                        strip(m, q, e, -hin, hin, 0.0055, c2);
                        x += 0.17;
                    }
                }
                _ => {}
            }
            if t.wide {
                // Dashed centre line.
                let dash = |x: f32| (x / 0.5).fract() < 0.5;
                if dash(along + 0.5 * step) {
                    strip(m, a, c, -0.01, 0.01, 0.007, DASH);
                }
            }
            if t.streetcar {
                for g in [-0.06f32, 0.06] {
                    strip(m, a, c, g - 0.007, g + 0.007, 0.014, [0.2, 0.2, 0.22, 1.0]);
                }
            }
        }
        along += step;
    }
}

fn junction(m: &mut Mesh, w: &World, j: &Junction, ov: Overlay, traffic: bool) {
    let lk = look(w, j.p, ov);
    let kh = lk.kerb_h;
    let hin = HALF - SIDEWALK;
    const N: usize = 7;
    // The surface: a fan from the node round the kerb line.
    let ring = j.outline(hin, N);
    for k in 0..ring.len() {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        if roads::dist(a, b) < 1e-4 {
            continue;
        }
        m.tri_out(at(j.p, ROAD_Y), at(a, ROAD_Y), at(b, ROAD_Y), lk.road, at(j.p, ROAD_Y - 1.0));
    }
    // Sidewalks round each corner, kerbs on both sides.
    for k in 0..j.mouths.len() {
        let inner = j.corner(k, hin, N);
        let outer = j.corner(k, HALF, N);
        for q in 0..N - 1 {
            let (a, b, c, d) = (inner[q], inner[q + 1], outer[q + 1], outer[q]);
            m.quad_out(at(a, kh), at(b, kh), at(c, kh), at(d, kh), lk.walk, at(a, kh - 1.0));
            // Kerb toward the road, edge toward the land.
            let wall = |m: &mut Mesh, p: P, q2: P, y0: f32, toward: P| {
                m.quad_out(at(p, y0), at(q2, y0), at(q2, kh), at(p, kh), darken(lk.walk, 0.85), at(toward, 0.5 * (y0 + kh)));
            };
            wall(m, a, b, ROAD_Y, roads::lerp(c, d, 0.5));
            wall(m, d, c, 0.0, roads::lerp(a, b, 0.5));
        }
    }
    // Zebra crossings over each road into a paved junction.
    if !traffic && j.mouths.len() >= 3 && lk.kind == Surface::Asphalt {
        for mo in &j.mouths {
            let base = roads::add(mo.at, roads::mul(mo.along, 0.03));
            let n = 6;
            for s in 0..n {
                let o = -hin + 0.05 + (2.0 * hin - 0.1) * (s as f32 + 0.25) / n as f32;
                let o1 = o + 0.045;
                let a = (base, mo.along);
                let b = (roads::add(base, roads::mul(mo.along, 0.12)), mo.along);
                strip(m, a, b, o, o1, MARK_Y, ZEBRA);
            }
        }
    }
}

/// A sidewalk across the end of a road that stops.
fn dead_end(m: &mut Mesh, w: &World, j: &Junction, ov: Overlay) {
    let mo = &j.mouths[0];
    // A road ending at a deck or a depot carries on into it.
    let beyond = roads::sub(mo.at, roads::mul(mo.along, 0.1));
    if w.tiles[roads::tile_of(beyond)].kind.is_road() && roads::tile_of(beyond) != roads::tile_of(mo.at) {
        return;
    }
    let lk = look(w, mo.at, ov);
    let a = (mo.at, mo.along);
    let b = (roads::add(mo.at, roads::mul(mo.along, SIDEWALK)), mo.along);
    strip(m, a, b, -HALF, HALF, lk.kerb_h, lk.walk);
    let n = (roads::sub(b.0, a.0), a.0);
    let _ = n;
    let p0 = off(b.0, b.1, -HALF + SIDEWALK);
    let p1 = off(b.0, b.1, HALF - SIDEWALK);
    m.quad_out(at(p0, ROAD_Y), at(p1, ROAD_Y), at(p1, lk.kerb_h), at(p0, lk.kerb_h), darken(lk.walk, 0.85), at(mo.at, 0.0));
    let q0 = off(a.0, a.1, -HALF);
    let q1 = off(a.0, a.1, HALF);
    m.quad_out(at(q0, 0.0), at(q1, 0.0), at(q1, lk.kerb_h), at(q0, lk.kerb_h), darken(lk.walk, 0.85), at(b.0, 0.0));
}
