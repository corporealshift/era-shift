//! Drawing the free world's roads and railways from the network: each
//! segment a band along its curve at its profile's height (surfaced by
//! its type and the year it was built), junctions with rounded kerbs,
//! track on ballast, and bridges and decks on piers. Worn streets show it
//! (`wear`, a layer of its own): faded, rutted, potholed and patched.

use crate::freeworld::draw_y;
use crate::mesh::{darken, mat, mix, with, Mesh, Rgba, V3};
use crate::terrain::{hash01, ASPHALT, BALLAST, BOARDWALK, COBBLE, DIRT, MACADAM, RUT, SETTS, SIDEWALK, STEEL, TIE};
use era_world::game::Game;
use era_world::geom::*;
use era_world::net::{Bed, Junction, Net, Sample, Way};

const ROAD_Y: f32 = 0.006;
const TRAM_RAIL: Rgba = [0.30, 0.30, 0.33, 1.0];
const MANHOLE: Rgba = [0.22, 0.21, 0.2, 1.0];
const LEVEE: Rgba = [0.42, 0.5, 0.28, 1.0];
const MARK_Y: f32 = 0.0085;
const LINE: Rgba = with([0.92, 0.90, 0.84, 1.0], mat::PAINT);
const DASH: Rgba = with([0.95, 0.85, 0.35, 1.0], mat::PAINT);
const VERGE: Rgba = with([0.40, 0.55, 0.28, 1.0], mat::GRASS);
const BARRIER: Rgba = with([0.72, 0.71, 0.68, 1.0], mat::CONCRETE);
const TIMBER: Rgba = with([0.45, 0.34, 0.24, 1.0], mat::PLANKS);
const IRON: Rgba = with([0.30, 0.32, 0.34, 1.0], mat::METAL);
const CONCRETE: Rgba = with([0.66, 0.65, 0.62, 1.0], mat::CONCRETE);

/// How a way is surfaced.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Surface {
    Dirt,
    Setts,
    Macadam,
    Asphalt,
}

/// What a segment is laid with now (built with, or paved since).
pub fn seg_surface(g: &era_world::net::Seg) -> Surface {
    match g.surface() {
        0 => Surface::Dirt,
        1 if g.way == Way::Lane || (g.paved == 0 && g.built >= 1915) => Surface::Macadam,
        1 => Surface::Setts,
        _ => Surface::Asphalt,
    }
}

fn road_colour(s: Surface, k: usize) -> Rgba {
    match s {
        Surface::Dirt => mix(DIRT, [0.50, 0.44, 0.30, 1.0], hash01(k, 5) * 0.4),
        Surface::Setts => SETTS,
        Surface::Macadam => mix(MACADAM, COBBLE, 0.2),
        Surface::Asphalt => ASPHALT,
    }
}

/// What a bridge or deck built in `year` is made of.
fn structure(year: i32) -> Rgba {
    if year < 1900 {
        TIMBER
    } else if year < 1930 {
        IRON
    } else {
        CONCRETE
    }
}

fn at(p: P, y: f32) -> V3 {
    [p[0], y, p[1]]
}

fn off(p: P, d: P, o: f32) -> P {
    add(p, mul(left(d), o))
}

/// A cross-section of a way: centre, direction, drawn height of its bed.
#[derive(Clone, Copy)]
struct Sec {
    p: P,
    d: P,
    y: f32,
    bed: Bed,
    ground: f32,
}

/// A strip between offsets o0 and o1, `dy` above the bed.
fn strip(m: &mut Mesh, a: Sec, b: Sec, o0: f32, o1: f32, dy: f32, col: Rgba) {
    let (p0, p1, p2, p3) = (off(a.p, a.d, o0), off(a.p, a.d, o1), off(b.p, b.d, o1), off(b.p, b.d, o0));
    let (ya, yb) = (a.y + dy, b.y + dy);
    m.quad_out(at(p0, ya), at(p1, ya), at(p2, yb), at(p3, yb), col, [p0[0], ya.min(yb) - 1.0, p0[1]]);
}

/// A vertical face at offset o from dy0 to dy1 above the bed, facing
/// `toward` (+1 left of the way, -1 right).
fn face(m: &mut Mesh, a: Sec, b: Sec, o: f32, dy0: f32, dy1: f32, col: Rgba, toward: f32) {
    let (p0, p1) = (off(a.p, a.d, o), off(b.p, b.d, o));
    let inside = off(lerp(a.p, b.p, 0.5), lerp(a.d, b.d, 0.5), o - toward * 0.5);
    let ym = 0.5 * (a.y + b.y) + 0.5 * (dy0 + dy1);
    m.quad_out(at(p0, a.y + dy0), at(p1, b.y + dy0), at(p1, b.y + dy1), at(p0, a.y + dy1), darken(col, 0.85), at(inside, ym));
}

/// Interpolate a profile at parameter t.
fn prof_at(pr: &[Sample], t: f32) -> (f32, f32, Bed) {
    let k = pr.partition_point(|q| q.t < t);
    if k == 0 {
        return (pr[0].y, pr[0].ground, pr[0].bed);
    }
    if k >= pr.len() {
        let q = pr[pr.len() - 1];
        return (q.y, q.ground, q.bed);
    }
    let (a, b) = (pr[k - 1], pr[k]);
    let f = if b.t > a.t { (t - a.t) / (b.t - a.t) } else { 0.0 };
    let bed = if a.bed == Bed::Ground { b.bed } else { a.bed };
    (a.y + (b.y - a.y) * f, a.ground + (b.ground - a.ground) * f, bed)
}

/// Every way in the game.
pub fn ways(g: &Game) -> Mesh {
    let mut m = Mesh::new();
    let net = &g.net;
    if net.segs.is_empty() {
        return m;
    }
    let (js, spans) = net.spans();
    let profiles: Vec<Vec<Sample>> = (0..net.segs.len()).map(|s| net.profile(&g.map, s)).collect();
    for s in 0..net.segs.len() {
        let way = net.segs[s].way;
        if way == Way::Rail {
            rail(&mut m, g, s, &profiles[s]);
        } else {
            road(&mut m, net, s, spans[s], &profiles[s]);
        }
        structures(&mut m, net, s, &profiles[s]);
    }
    for l in &g.utilities.levees {
        levee(&mut m, g, l[0], l[1]);
    }
    for j in &js {
        let y = draw_y(net.node_y(&g.map, j.node));
        match j.mouths.len() {
            0 => {}
            1 => dead_end(&mut m, net, j, y),
            _ => junction(&mut m, net, j, y),
        }
    }
    m
}

/// An earthen levee: a grassed bank, flat on top, from a to b.
fn levee(m: &mut Mesh, g: &Game, a: P, b: P) {
    let l = dist(a, b);
    let d = norm(sub(b, a));
    let n = ((l / 0.25).ceil() as usize).max(1);
    let secs: Vec<Sec> = (0..=n)
        .map(|k| {
            let p = lerp(a, b, k as f32 / n as f32);
            let y = draw_y(g.map.height(p));
            Sec { p, d, y, bed: Bed::Ground, ground: y }
        })
        .collect();
    let top = darken(LEVEE, 1.05);
    for w in secs.windows(2) {
        let (s0, s1) = (w[0], w[1]);
        strip(m, s0, s1, -0.08, 0.08, 0.14, top);
        // Sloping sides down to the ground.
        let side = |o0: f32, o1: f32, y0: f32, y1: f32| {
            let (p0, p1, p2, p3) = (off(s0.p, s0.d, o0), off(s0.p, s0.d, o1), off(s1.p, s1.d, o1), off(s1.p, s1.d, o0));
            [at(p0, s0.y + y0), at(p1, s0.y + y1), at(p2, s1.y + y1), at(p3, s1.y + y0)]
        };
        let q = side(0.08, 0.32, 0.14, -0.02);
        m.quad_out(q[0], q[1], q[2], q[3], LEVEE, at(s0.p, s0.y - 1.0));
        let q = side(-0.32, -0.08, -0.02, 0.14);
        m.quad_out(q[0], q[1], q[2], q[3], LEVEE, at(s0.p, s0.y - 1.0));
    }
}

fn sections(net: &Net, s: usize, t0: f32, t1: f32, pr: &[Sample], step: f32) -> Vec<Sec> {
    let b = net.bez(s);
    let piece = piece(&b, t0, t1);
    let l = length(&piece);
    let n = ((l / step).ceil() as usize).max(1);
    (0..=n)
        .map(|k| {
            let u = k as f32 / n as f32;
            let t = t0 + (t1 - t0) * u;
            let (y, ground, bed) = prof_at(pr, t);
            Sec { p: eval(&piece, u), d: norm(tangent(&piece, u)), y: draw_y(y), bed, ground: draw_y(ground) }
        })
        .collect()
}

fn road(m: &mut Mesh, net: &Net, s: usize, (t0, t1): (f32, f32), pr: &[Sample]) {
    let g = net.segs[s];
    let way = g.way;
    let secs = sections(net, s, t0, t1, pr, 0.125);
    if secs.len() < 2 {
        return;
    }
    let surf = seg_surface(&g);
    let col = road_colour(surf, s);
    let half = way.half();
    let walk_w = way.sidewalk();
    let hin = half - walk_w;
    let walk = if surf == Surface::Dirt { BOARDWALK } else { SIDEWALK };
    let kh = if surf == Surface::Dirt { 0.012 } else { 0.02 };
    let med = way.median() * 0.5;
    let mut along = 0.0f32;
    for k in 0..secs.len() - 1 {
        let (a, c) = (secs[k], secs[k + 1]);
        let step = dist(a.p, c.p);
        let raised = a.bed != Bed::Ground || c.bed != Bed::Ground;
        if med > 0.0 {
            strip(m, a, c, med, hin, ROAD_Y, col);
            strip(m, a, c, -hin, -med, ROAD_Y, col);
            if way == Way::Boulevard {
                strip(m, a, c, -med, med, kh, if raised { CONCRETE } else { VERGE });
                face(m, a, c, med, ROAD_Y, kh, CONCRETE, -1.0);
                face(m, a, c, -med, ROAD_Y, kh, CONCRETE, 1.0);
            } else {
                strip(m, a, c, -med, med, ROAD_Y, col);
                strip(m, a, c, -0.025, 0.025, 0.07, BARRIER);
                face(m, a, c, 0.025, ROAD_Y, 0.07, BARRIER, 1.0);
                face(m, a, c, -0.025, ROAD_Y, 0.07, BARRIER, -1.0);
            }
        } else {
            strip(m, a, c, -hin, hin, ROAD_Y, col);
        }
        if walk_w > 0.0 {
            strip(m, a, c, hin, half, kh, walk);
            strip(m, a, c, -half, -hin, kh, walk);
            face(m, a, c, hin, ROAD_Y, kh, walk, -1.0);
            face(m, a, c, -hin, ROAD_Y, kh, walk, 1.0);
            face(m, a, c, half, 0.0, kh, walk, 1.0);
            face(m, a, c, -half, 0.0, kh, walk, -1.0);
        } else {
            face(m, a, c, half, -0.02, ROAD_Y, col, 1.0);
            face(m, a, c, -half, -0.02, ROAD_Y, col, -1.0);
        }
        // Streetcar track: a pair of rails down the middle (by the median
        // on a divided way).
        if g.tram {
            let o = if med > 0.0 { med + 0.12 } else { 0.0 };
            for r in [-0.06, 0.06] {
                strip(m, a, c, o + r - 0.011, o + r + 0.011, MARK_Y + 0.001, TRAM_RAIL);
            }
        }
        // Sewers: a manhole cover every so often down the middle.
        if g.sewer && !raised {
            let mut x = (along / 1.6).ceil() * 1.6 + 0.8;
            while x < along + step {
                let f = (x - along) / step.max(1e-4);
                let q = Sec { p: lerp(a.p, c.p, f), d: a.d, y: a.y + (c.y - a.y) * f, ..a };
                let e = Sec { p: add(q.p, mul(q.d, 0.09)), ..q };
                let o = if g.tram && med == 0.0 { 0.2 } else { 0.0 };
                strip(m, q, e, o - 0.045, o + 0.045, MARK_Y + 0.0015, MANHOLE);
                x += 1.6;
            }
        }
        // Markings.
        match surf {
            Surface::Dirt if !raised && !g.tram => {
                for o in [-0.11, 0.11] {
                    strip(m, a, c, o - 0.022, o + 0.022, ROAD_Y + 0.0015, RUT);
                }
            }
            Surface::Setts => {
                let c2 = darken(SETTS, 0.82);
                let mut x = (along / 0.17).ceil() * 0.17;
                while x < along + step {
                    let f = (x - along) / step.max(1e-4);
                    let q = Sec { p: lerp(a.p, c.p, f), d: a.d, y: a.y + (c.y - a.y) * f, ..a };
                    let e = Sec { p: add(q.p, mul(q.d, 0.012)), ..q };
                    strip(m, q, e, -hin, hin, ROAD_Y + 0.0015, c2);
                    x += 0.17;
                }
            }
            _ => {}
        }
        if surf == Surface::Asphalt || surf == Surface::Macadam {
            let dashed = (along + 0.5 * step) / 0.5 % 1.0 < 0.5;
            if way.lanes() == 1 && dashed && surf == Surface::Asphalt {
                strip(m, a, c, -0.01, 0.01, MARK_Y, DASH);
            }
            if way.lanes() == 2 {
                // Between the lanes each way, and edge lines.
                let lane_gap = 0.5 * (way.lane_offset(0) + way.lane_offset(1));
                if dashed {
                    for o in [lane_gap, -lane_gap] {
                        strip(m, a, c, o - 0.008, o + 0.008, MARK_Y, LINE);
                    }
                }
                if way == Way::Avenue {
                    for o in [-0.014, 0.014] {
                        strip(m, a, c, o - 0.006, o + 0.006, MARK_Y, DASH);
                    }
                }
                if way == Way::Expressway {
                    for o in [hin - 0.04, -(hin - 0.04)] {
                        strip(m, a, c, o - 0.008, o + 0.008, MARK_Y, LINE);
                    }
                }
            }
        }
        along += step;
    }
}

fn rail(m: &mut Mesh, g: &Game, s: usize, pr: &[Sample]) {
    let net = &g.net;
    let secs = sections(net, s, 0.0, 1.0, pr, 0.12);
    // Where a road crosses the line, its planks cover the rails.
    let crossing_roads: Vec<(P, f32)> = [net.segs[s].a, net.segs[s].b]
        .into_iter()
        .filter_map(|n| net.ends(n).iter().filter(|e| net.segs[e.seg].way.is_road()).map(|e| net.segs[e.seg].way.half()).reduce(f32::max).map(|h| (net.nodes[n].p, h)))
        .collect();
    let half = Way::Rail.half();
    for k in 0..secs.len() - 1 {
        let (a, c) = (secs[k], secs[k + 1]);
        let mid = lerp(a.p, c.p, 0.5);
        let level = crossing_roads.iter().find(|(p, h)| dist(*p, mid) < h + 0.02);
        if a.bed == Bed::Ground {
            strip(m, a, c, -half, half, 0.012, BALLAST);
            face(m, a, c, half, -0.02, 0.012, BALLAST, 1.0);
            face(m, a, c, -half, -0.02, 0.012, BALLAST, -1.0);
        } else {
            strip(m, a, c, -half * 0.8, half * 0.8, 0.012, TIE);
        }
        if level.is_some() {
            strip(m, a, c, -0.2, 0.2, ROAD_Y + 0.02, TIMBER);
            continue;
        }
        // Sleepers across, rails along.
        let e = Sec { p: add(a.p, mul(a.d, 0.035)), ..a };
        strip(m, a, e, -0.17, 0.17, 0.02, TIE);
        for o in [-0.075, 0.075] {
            strip(m, a, c, o - 0.009, o + 0.009, 0.034, STEEL);
            face(m, a, c, o + 0.009, 0.02, 0.034, STEEL, 1.0);
            face(m, a, c, o - 0.009, 0.02, 0.034, STEEL, -1.0);
        }
    }
    let _ = g;
}

/// Bridges and decks: the slab's sides and underside, railings, and piers
/// down to the ground or the riverbed.
fn structures(m: &mut Mesh, net: &Net, s: usize, pr: &[Sample]) {
    let g = net.segs[s];
    let mat = structure(g.built);
    let secs = sections(net, s, 0.0, 1.0, pr, 0.125);
    let half = g.way.half();
    let mut since_pier = 0.0f32;
    for k in 0..secs.len().saturating_sub(1) {
        let (a, c) = (secs[k], secs[k + 1]);
        if a.bed == Bed::Ground && c.bed == Bed::Ground {
            since_pier = 0.0;
            continue;
        }
        let depth = 0.09;
        // Underside and sides.
        let (p0, p1, p2, p3) = (off(a.p, a.d, -half), off(a.p, a.d, half), off(c.p, c.d, half), off(c.p, c.d, -half));
        m.quad_out(at(p0, a.y - depth), at(p1, a.y - depth), at(p2, c.y - depth), at(p3, c.y - depth), darken(mat, 0.8), at(lerp(a.p, c.p, 0.5), a.y + 1.0));
        face(m, a, c, half, -depth, 0.02, mat, 1.0);
        face(m, a, c, -half, -depth, 0.02, mat, -1.0);
        // Railings.
        for o in [half - 0.02, -(half - 0.02)] {
            let (q0, q1) = (off(a.p, a.d, o), off(c.p, c.d, o));
            m.beam(at(q0, a.y + 0.09), at(q1, c.y + 0.09), 0.008, mat);
        }
        since_pier += dist(a.p, c.p);
        if since_pier >= 1.4 {
            since_pier = 0.0;
            // A pier down to the ground, or the bed under the water.
            let foot = a.ground.min(a.y - depth) - 0.05;
            for o in [-half * 0.6, half * 0.6] {
                let q = off(a.p, a.d, o);
                let w = if g.built < 1900 { 0.035 } else { 0.05 };
                m.block([q[0] - w, foot, q[1] - w], [q[0] + w, a.y - depth, q[1] + w], darken(mat, 0.9));
            }
            if g.built < 1900 {
                // Timber trestles are braced.
                let (q0, q1) = (off(a.p, a.d, -half * 0.6), off(a.p, a.d, half * 0.6));
                m.beam(at(q0, foot + 0.05), at(q1, a.y - depth), 0.01, mat);
            }
        }
    }
}

fn junction(m: &mut Mesh, net: &Net, j: &Junction, y: f32) {
    // The surface and kerbs follow the oldest, widest street meeting here.
    let main = j.mouths.iter().max_by(|a, b| a.half().total_cmp(&b.half())).unwrap();
    let g = net.segs[main.end.seg];
    let surf = seg_surface(&g);
    let col = road_colour(surf, j.node);
    let walk = if surf == Surface::Dirt { BOARDWALK } else { SIDEWALK };
    let kh = if surf == Surface::Dirt { 0.012 } else { 0.02 };
    const N: usize = 7;
    let has_walk = |k: usize| j.mouths[k].way.sidewalk() > 0.0 && j.mouths[(k + 1) % j.mouths.len()].way.sidewalk() > 0.0;
    let inset_of = |k: usize| if has_walk(k) { j.mouths[k].way.sidewalk().min(j.mouths[(k + 1) % j.mouths.len()].way.sidewalk()) } else { 0.0 };
    // The surface: a fan from the node round the kerb line.
    let mut ring = Vec::new();
    for k in 0..j.mouths.len() {
        let mo = &j.mouths[k];
        let ins = inset_of(k);
        ring.push(mo.edge(mo.half() - mo.way.sidewalk(), false));
        ring.extend(j.corner(k, ins, N));
    }
    for k in 0..ring.len() {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        if dist(a, b) < 1e-4 {
            continue;
        }
        m.tri_out(at(j.p, y + ROAD_Y), at(a, y + ROAD_Y), at(b, y + ROAD_Y), col, at(j.p, y - 1.0));
    }
    // Sidewalks round the corners between streets that have them.
    for k in 0..j.mouths.len() {
        if !has_walk(k) {
            continue;
        }
        let inner = j.corner(k, inset_of(k), N);
        let outer = j.corner(k, 0.0, N);
        for q in 0..N - 1 {
            let (a, b, c, d) = (inner[q], inner[q + 1], outer[q + 1], outer[q]);
            m.quad_out(at(a, y + kh), at(b, y + kh), at(c, y + kh), at(d, y + kh), walk, at(a, y + kh - 1.0));
            m.quad_out(at(a, y + ROAD_Y), at(b, y + ROAD_Y), at(b, y + kh), at(a, y + kh), darken(walk, 0.85), at(lerp(c, d, 0.5), y));
            m.quad_out(at(d, y), at(c, y), at(c, y + kh), at(d, y + kh), darken(walk, 0.85), at(lerp(a, b, 0.5), y));
        }
    }
    // Zebra crossings over each paved street into a busy junction.
    if j.mouths.len() >= 3 && surf == Surface::Asphalt {
        for mo in j.mouths.iter().filter(|mo| mo.way.sidewalk() > 0.0) {
            let hin = mo.half() - mo.way.sidewalk();
            let base = add(mo.at, mul(mo.along, 0.03));
            let n = 6;
            for st in 0..n {
                let o = -hin + 0.05 + (2.0 * hin - 0.1) * (st as f32 + 0.25) / n as f32;
                let a = Sec { p: base, d: mo.along, y, bed: Bed::Ground, ground: y };
                let b = Sec { p: add(base, mul(mo.along, 0.12)), ..a };
                strip(m, a, b, o, o + 0.045, MARK_Y, LINE);
            }
        }
    }
}

/// A sidewalk across the end of a street that stops.
fn dead_end(m: &mut Mesh, net: &Net, j: &Junction, y: f32) {
    let mo = &j.mouths[0];
    let g = net.segs[mo.end.seg];
    if g.way.sidewalk() == 0.0 {
        return;
    }
    let surf = seg_surface(&g);
    let walk = if surf == Surface::Dirt { BOARDWALK } else { SIDEWALK };
    let kh = if surf == Surface::Dirt { 0.012 } else { 0.02 };
    let a = Sec { p: mo.at, d: mo.along, y, bed: Bed::Ground, ground: y };
    let b = Sec { p: add(mo.at, mul(mo.along, g.way.sidewalk())), ..a };
    let h = g.way.half();
    strip(m, a, b, -h, h, kh, walk);
    face(m, a, b, h, 0.0, kh, walk, 1.0);
    face(m, a, b, -h, 0.0, kh, walk, -1.0);
    let hin = h - g.way.sidewalk();
    let (p0, p1) = (off(b.p, b.d, -hin), off(b.p, b.d, hin));
    m.quad_out(at(p0, y + ROAD_Y), at(p1, y + ROAD_Y), at(p1, y + kh), at(p0, y + kh), darken(walk, 0.85), at(mo.at, y));
    let (q0, q1) = (off(a.p, a.d, -h), off(a.p, a.d, h));
    m.quad_out(at(q0, y), at(q1, y), at(q1, y + kh), at(q0, y + kh), darken(walk, 0.85), at(b.p, y));
}

/// A key that changes whenever the network does (to know when to redraw).
/// How worn each street looks, in tenths, for redrawing `wear` (it
/// changes a little every month; the streets themselves by `key`).
pub fn wear_key(g: &Game) -> u64 {
    let mut h: u64 = key(g);
    for s in &g.net.segs {
        h ^= (s.wear.clamp(0.0, 1.0) * 10.0) as u64;
        h = h.wrapping_mul(1099511628211);
    }
    h
}

/// The look of wear on the streets, drawn over them: a street a fifth
/// worn starts to fade (asphalt greys, macadam pales, dirt churns up), and
/// from a quarter worn the damage comes, more the worse it is: hollows and
/// puddles in dirt, setts missing, and on macadam and asphalt potholes,
/// cracks and darker patches where it has been mended. Repairs take it
/// away again.
pub fn wear(g: &Game) -> Mesh {
    let mut m = Mesh::new();
    let net = &g.net;
    if net.segs.iter().all(|x| x.wear < 0.2) {
        return m;
    }
    let (_, spans) = net.spans();
    for s in 0..net.segs.len() {
        let g0 = net.segs[s];
        let w = g0.wear.clamp(0.0, 1.0);
        if !g0.way.is_road() || w < 0.2 {
            continue;
        }
        let pr = net.profile(&g.map, s);
        let (t0, t1) = spans[s];
        let secs = sections(net, s, t0, t1, &pr, 0.125);
        if secs.len() < 2 {
            continue;
        }
        let way = g0.way;
        let surf = seg_surface(&g0);
        let hin = way.half() - way.sidewalk();
        let med = way.median() * 0.5;
        let base = road_colour(surf, s);
        let f = ((w - 0.2) / 0.8).clamp(0.0, 1.0);
        let faded = match surf {
            Surface::Dirt => mix(base, with([0.47, 0.39, 0.28, 1.0], mat::DIRT), 0.6 * f),
            Surface::Setts => mix(base, with([0.44, 0.40, 0.37, 1.0], mat::SETTS), 0.6 * f),
            Surface::Macadam => mix(base, with([0.55, 0.53, 0.49, 1.0], mat::MACADAM), 0.7 * f),
            Surface::Asphalt => mix(base, with([0.52, 0.51, 0.49, 1.0], mat::ASPHALT), 0.75 * f),
        };
        // Damage, by surface: (colour, length, width) of one mark.
        let hole = |r: f32| -> (Rgba, f32, f32) {
            match surf {
                // Puddles in the hollows.
                Surface::Dirt if r < 0.5 => (with([0.40, 0.43, 0.46, 1.0], mat::PLAIN), 0.08 + 0.10 * r, 0.05 + 0.05 * r),
                Surface::Dirt => (with([0.36, 0.29, 0.20, 1.0], mat::DIRT), 0.14 + 0.10 * r, 0.06 + 0.04 * r),
                Surface::Setts => (with([0.40, 0.33, 0.24, 1.0], mat::DIRT), 0.07 + 0.06 * r, 0.05 + 0.04 * r),
                _ if r < 0.45 => (with([0.12, 0.12, 0.13, 1.0], mat::ASPHALT), 0.05 + 0.06 * r, 0.045 + 0.04 * r),
                _ => (with([0.20, 0.20, 0.22, 1.0], mat::ASPHALT), 0.12 + 0.14 * r, 0.08 + 0.07 * r),
            }
        };
        let crack = with([0.12, 0.12, 0.13, 1.0], mat::ASPHALT);
        let rut = with([0.38, 0.30, 0.21, 1.0], mat::DIRT);
        // Lanes either side of any median.
        let band = |r: f32| -> f32 {
            let room = (hin - med - 0.06).max(0.02);
            let o = med + 0.03 + room * r;
            if r * 1000.0 % 2.0 < 1.0 { o } else { -o }
        };
        let mut along = 0.0f32;
        for k in 0..secs.len() - 1 {
            let (a, c) = (secs[k], secs[k + 1]);
            let step = dist(a.p, c.p);
            if med > 0.0 {
                strip(&mut m, a, c, med, hin, ROAD_Y + 0.0008, faded);
                strip(&mut m, a, c, -hin, -med, ROAD_Y + 0.0008, faded);
            } else {
                strip(&mut m, a, c, -hin, hin, ROAD_Y + 0.0008, faded);
            }
            let id = s * 7919 + k;
            // Deep ruts in a worn dirt road.
            if surf == Surface::Dirt && w > 0.4 {
                let wob = |x: f32| 0.13 + 0.012 * (x * 2.3 + s as f32).sin();
                let (oa, oc) = (wob(along), wob(along + step));
                for side in [-1.0f32, 1.0] {
                    let (p0, p1, p2, p3) = (off(a.p, a.d, side * oa - 0.028), off(a.p, a.d, side * oa + 0.028), off(c.p, c.d, side * oc + 0.028), off(c.p, c.d, side * oc - 0.028));
                    let (ya, yc) = (a.y + ROAD_Y + 0.0022, c.y + ROAD_Y + 0.0022);
                    m.quad_out(at(p0, ya), at(p1, ya), at(p2, yc), at(p3, yc), rut, [p0[0], ya.min(yc) - 1.0, p0[1]]);
                }
            }
            if hash01(id, 21) < (w - 0.25) * 1.4 {
                let (col, len, wid) = hole(hash01(id, 22));
                let o = band(hash01(id, 23));
                let fpos = hash01(id, 24) * 0.6;
                let q = Sec { p: lerp(a.p, c.p, fpos), d: a.d, y: a.y + (c.y - a.y) * fpos, ..a };
                let e = Sec { p: add(q.p, mul(q.d, len)), ..q };
                strip(&mut m, q, e, o - wid * 0.5, o + wid * 0.5, MARK_Y + 0.0006, col);
            }
            // Cracks down macadam and asphalt.
            if matches!(surf, Surface::Macadam | Surface::Asphalt) && hash01(id, 25) < (w - 0.25) * 1.3 {
                let o = band(hash01(id, 26));
                let q = Sec { p: a.p, d: a.d, y: a.y, ..a };
                let e = Sec { p: add(q.p, mul(q.d, (0.6 + 0.8 * hash01(id, 27)) * step)), ..q };
                strip(&mut m, q, e, o - 0.006, o + 0.006, MARK_Y + 0.0006, crack);
            }
            along += step;
        }
    }
    m
}

pub fn key(g: &Game) -> u64 {
    let mut h: u64 = 1469598103934665603;
    let mut mixk = |v: u64| {
        h ^= v;
        h = h.wrapping_mul(1099511628211);
    };
    mixk(g.net.segs.len() as u64);
    for n in &g.net.nodes {
        mixk(n.p[0].to_bits() as u64);
        mixk(n.p[1].to_bits() as u64);
        mixk(n.elev.to_bits() as u64);
    }
    for l in &g.utilities.levees {
        mixk(l[0][0].to_bits() as u64 ^ ((l[1][1].to_bits() as u64) << 32));
    }
    for s in &g.net.segs {
        mixk(s.a as u64 ^ ((s.b as u64) << 20) ^ ((s.way as u64) << 40) ^ ((s.tram as u64) << 48) ^ ((s.sewer as u64) << 49) ^ ((s.paved as u64) << 50));
        mixk(s.c[0][0].to_bits() as u64 ^ ((s.c[1][1].to_bits() as u64) << 32));
    }
    h
}
