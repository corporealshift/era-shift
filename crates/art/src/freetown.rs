//! Drawing the free world's plots and the buildings on them: zoned plots
//! staked out on their outlines in their zone's colour, buildings on their
//! plots facing the road (on a plinth where the ground falls away), and,
//! while zoning, every plot's outline.

use crate::freeworld::ground_y;
use crate::mesh::{darken, mat, mix, with, Mesh, Rgba};
use crate::models::{BUILDING_VARIANTS, WIDE_VARIANTS, WORKS_VARIANTS};
use crate::scene::Instance;
use crate::Model;
use era_world::game::Game;
use era_world::geom::*;
use era_world::plots::{centroid, BKind, Plot, Zone};

pub fn zone_colour(z: Zone) -> Rgba {
    match z {
        Zone::Res => [0.30, 0.72, 0.32, 1.0],
        Zone::Com => [0.30, 0.52, 0.90, 1.0],
        Zone::Ind => [0.92, 0.72, 0.22, 1.0],
        Zone::Farm => [0.70, 0.52, 0.28, 1.0],
    }
}

const FORECOURT: Rgba = with([0.58, 0.55, 0.50, 1.0], mat::PAVING);
const STONE: Rgba = with([0.55, 0.52, 0.48, 1.0], mat::CONCRETE);

/// The model for a plot's building.
pub fn model(p: &Plot, year: i32) -> Option<Model> {
    let b = p.building?;
    if b.ruin {
        return Some(Model::Ruin(match b.kind {
            BKind::Tenement => 1,
            BKind::Mill | BKind::Factory => 2,
            _ => 0,
        }));
    }
    let v = b.variant % BUILDING_VARIANTS;
    let l = b.level.clamp(1, 3);
    if b.wide > 1 {
        let k = match b.kind {
            BKind::Shop => 0,
            BKind::Store => 1,
            BKind::Mill => 2,
            BKind::Factory => 3,
            BKind::Rowhouse | BKind::Tenement => 4,
            BKind::Cottage => 6,
            _ => 7,
        };
        return Some(Model::Wide(k, b.variant % WIDE_VARIANTS, l));
    }
    Some(match b.kind {
        BKind::Cottage => Model::Cottage(v, l),
        BKind::Detached => Model::Detached(v, l),
        BKind::Rowhouse => Model::Rowhouse(v, l),
        BKind::Tenement => Model::Tenement(v, l),
        BKind::Shop => Model::Shop(v, l),
        BKind::Store => Model::Store(v, l),
        BKind::Mill => Model::Mill(b.variant % WORKS_VARIANTS, l),
        BKind::Factory => Model::Factory(b.variant % WORKS_VARIANTS, l),
        BKind::Farmstead => Model::Farmstead(crate::scene::farm_era(year), b.variant % 4),
    })
}

/// A model's box: x and z extents and its top (measured once).
fn model_box(m: Model) -> [f32; 5] {
    use std::collections::HashMap;
    use std::sync::{LazyLock, Mutex};
    static BOXES: LazyLock<Mutex<HashMap<Model, [f32; 5]>>> = LazyLock::new(Default::default);
    let mut boxes = BOXES.lock().unwrap();
    *boxes.entry(m).or_insert_with(|| {
        let mut b = [f32::MAX, f32::MIN, f32::MAX, f32::MIN, 0.0];
        for p in &m.build().positions {
            b = [b[0].min(p[0]), b[1].max(p[0]), b[2].min(p[2]), b[3].max(p[2]), b[4].max(p[1])];
        }
        b
    })
}

/// Every building, standing on its plot and facing its road: glowing and
/// smoking while it burns, scorched after, a smouldering shell when it
/// burns out (`time` in seconds, for the flicker and the smoke).
pub fn buildings(g: &Game, time: f32) -> Vec<Instance> {
    let year = g.year();
    let mut out = Vec::new();
    for (k, p) in g.plots.iter().enumerate() {
        if p.st.flooded > 0 {
            // Floodwater over the whole plot.
            let c = crate::freetown::poly_centre(&p.poly);
            let fm = lerp(p.front[0], p.front[1], 0.5);
            let y = ground_y(&g.map, c[0], c[1]);
            let mut w = Instance::new(Model::Grounds(crate::models::GROUNDS_FLOOD), [c[0], y, c[1]], p.yaw());
            w.scale = [dist(p.front[0], p.front[1]) * 1.05, 1.0, 2.0 * dist(c, fm) * 1.05];
            out.push(w);
        }
        if p.parking {
            let y = ground_y(&g.map, p.centre[0], p.centre[1]);
            out.push(Instance::new(Model::Grounds(crate::models::GROUNDS_PARKING), [p.centre[0], y, p.centre[1]], p.yaw()));
            continue;
        }
        let Some(m) = model(p, year) else { continue };
        let b = p.building.unwrap();
        let y = ground_y(&g.map, p.centre[0], p.centre[1]);
        let mut inst = Instance::new(m, [p.centre[0], y, p.centre[1]], p.yaw());
        let burn = p.st.burn;
        if b.fire > 0 {
            let flick = 0.5 + 0.5 * (time * 7.0 + k as f32).sin();
            let char = (b.fire as f32 * 0.25).min(0.7);
            inst.tint = mix(darken(inst.tint, 1.0 - char), [1.0, 0.45, 0.15, 1.0], 0.25 + 0.15 * flick);
        } else if !b.ruin && burn > 0 {
            inst.tint = darken(inst.tint, 1.0 - 0.04 * burn as f32);
        } else if b.abandoned && !b.ruin {
            inst.scale[1] *= 0.92;
        }
        let (sy, inst_yaw) = (inst.scale[1], inst.yaw);
        out.push(inst);
        // A fire: flames from the roof and windows, a column of black
        // smoke (the tile game's).
        let c = [p.centre[0], y, p.centre[1]];
        if b.fire > 0 {
            let h = y + model_box(m)[4] * sy;
            // Out of the windows round the walls, and up through the roof.
            let [x0, x1, z0, z1, _] = model_box(m);
            let (sn, cs) = inst_yaw.sin_cos();
            let world = |lx: f32, lz: f32| [c[0] + cs * lx + sn * lz, c[2] - sn * lx + cs * lz];
            let n = 4 + b.fire.min(3) as usize + if b.wide > 1 { 3 } else { 0 };
            for q in 0..n {
                let a = q as f32 * 2.399 + k as f32;
                let u = (((k * 31 + q * 17) % 11) as f32 + 0.5) / 11.0;
                let (at, fy) = if q % 3 == 2 {
                    (world(x0 + (x1 - x0) * u, z0 + (z1 - z0) * (1.0 - u)), h)
                } else {
                    let (lx, lz) = match q % 4 {
                        0 => (x0 - 0.03, z0 + (z1 - z0) * u),
                        1 => (x1 + 0.03, z0 + (z1 - z0) * u),
                        2 => (x0 + (x1 - x0) * u, z0 - 0.03),
                        _ => (x0 + (x1 - x0) * u, z1 + 0.03),
                    };
                    (world(lx, lz), y + (h - y) * (0.2 + 0.6 * u))
                };
                let f = 0.8 + 0.3 * (time * (8.0 + q as f32) + a).sin();
                let mut fl = Instance::new(Model::Flame, [at[0], fy - 0.08, at[1]], time * 0.9 + a);
                let sz = f * (1.4 + 0.3 * b.fire.min(3) as f32) * if b.wide > 1 { 1.3 } else { 1.0 };
                fl.scale = [sz, sz * 1.3, sz];
                out.push(fl);
            }
            for q in 0..6 {
                let ph = (time * 0.35 + q as f32 / 6.0 + (k % 7) as f32 * 0.13).fract();
                let mut s = Instance::new(Model::Smoke, [c[0] + ph * 0.5, h + 0.1 + ph * 2.2, c[2] + ph * 0.2], 0.0);
                let sz = 1.2 + ph * 3.5;
                s.scale = [sz, sz, sz];
                let gr = 0.12 + 0.2 * ph;
                s.tint = [gr, gr, gr, 0.95 * (1.0 - ph)];
                out.push(s);
            }
        } else if b.ruin && burn > 18 {
            // A smouldering shell for a few months.
            for q in 0..3 {
                let ph = (time * 0.25 + q as f32 / 3.0 + (k % 7) as f32 * 0.13).fract();
                let mut s = Instance::new(Model::Smoke, [c[0] + ph * 0.3, y + 0.2 + ph * 1.2, c[2]], 0.0);
                let sz = 0.6 + ph * 1.6;
                s.scale = [sz, sz, sz];
                let gr = 0.35 + 0.25 * ph;
                s.tint = [gr, gr, gr, 0.7 * (1.0 - ph)];
                out.push(s);
            }
        }
    }
    out
}

/// A thin strip along the edge a to b, `w` wide, inside the plot (toward
/// `c`), draped on the ground.
fn edge(m: &mut Mesh, g: &Game, a: P, b: P, c: P, w: f32, col: Rgba) {
    let d = norm(sub(b, a));
    let mut n = left(d);
    if dot(sub(c, a), n) < 0.0 {
        n = mul(n, -1.0);
    }
    let steps = ((dist(a, b) / 0.25).ceil() as usize).max(1);
    let y = |p: P| ground_y(&g.map, p[0], p[1]) + 0.014;
    for k in 0..steps {
        let (p0, p1) = (lerp(a, b, k as f32 / steps as f32), lerp(a, b, (k + 1) as f32 / steps as f32));
        let (q0, q1) = (add(p0, mul(n, w)), add(p1, mul(n, w)));
        m.quad_out([p0[0], y(p0), p0[1]], [p1[0], y(p1), p1[1]], [q1[0], y(q1), q1[1]], [q0[0], y(q0), q0[1]], col, [p0[0], y(p0) - 1.0, p0[1]]);
    }
}

/// Plots: zoned ones staked out (and paved in front of shops and mills),
/// plinths under buildings on sloping ground, and with `all`, every bare
/// plot's outline (while zoning).
pub fn plots(g: &Game, all: bool) -> Mesh {
    let mut m = Mesh::new();
    for p in &g.plots {
        let c = centroid(&p.poly);
        let n = p.poly.len();
        match (p.zone, p.building) {
            (Some(z), None) => {
                let col = zone_colour(z);
                for k in 0..n {
                    let (a, b) = (p.poly[k], p.poly[(k + 1) % n]);
                    edge(&mut m, g, lerp(a, c, 0.03), lerp(b, c, 0.03), c, 0.03, col);
                    // A stake at each corner.
                    let q = lerp(a, c, 0.05);
                    let y = ground_y(&g.map, q[0], q[1]);
                    m.block([q[0] - 0.012, y, q[1] - 0.012], [q[0] + 0.012, y + 0.08, q[1] + 0.012], darken(col, 0.8));
                }
            }
            (_, Some(b)) => {
                if matches!(b.kind.zone(), Zone::Com | Zone::Ind) {
                    // A paved forecourt between the front and the building.
                    let y = |q: P| ground_y(&g.map, q[0], q[1]) + 0.008;
                    let [f0, f1] = p.front;
                    let (b0, b1) = (p.foot[0], p.foot[1]);
                    if dist(f0, b0) > 0.02 || dist(f1, b1) > 0.02 {
                        m.quad_out([f0[0], y(f0), f0[1]], [f1[0], y(f1), f1[1]], [b1[0], y(b1), b1[1]], [b0[0], y(b0), b0[1]], FORECOURT, [f0[0], y(f0) - 1.0, f0[1]]);
                    }
                }
                // A plinth where the ground falls away under the building.
                let top = ground_y(&g.map, p.centre[0], p.centre[1]);
                let low = p.foot.iter().map(|q| ground_y(&g.map, q[0], q[1])).fold(top, f32::min);
                if top - low > 0.04 {
                    let f = p.foot.map(|q| lerp(q, p.centre, 0.2));
                    for k in 0..4 {
                        let (a, b2) = (f[k], f[(k + 1) % 4]);
                        let (ya, yb) = (ground_y(&g.map, a[0], a[1]) - 0.02, ground_y(&g.map, b2[0], b2[1]) - 0.02);
                        m.quad_out([a[0], ya, a[1]], [b2[0], yb, b2[1]], [b2[0], top, b2[1]], [a[0], top, a[1]], STONE, [p.centre[0], top, p.centre[1]]);
                    }
                    m.quad_out([f[0][0], top, f[0][1]], [f[1][0], top, f[1][1]], [f[2][0], top, f[2][1]], [f[3][0], top, f[3][1]], STONE, [p.centre[0], top - 1.0, p.centre[1]]);
                }
            }
            (None, None) if all => {
                for k in 0..n {
                    let (a, b) = (p.poly[k], p.poly[(k + 1) % n]);
                    edge(&mut m, g, lerp(a, c, 0.03), lerp(b, c, 0.03), c, 0.018, [0.93, 0.93, 0.88, 1.0]);
                }
            }
            _ => {}
        }
    }
    m
}

/// A key that changes whenever what `plots` draws does.
pub fn key(g: &Game, all: bool) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ all as u64;
    let mut eat = |v: u64| {
        h ^= v;
        h = h.wrapping_mul(0x100_0000_01b3);
    };
    eat(g.plots.len() as u64);
    eat(g.services.len() as u64 * 7919);
    for p in &g.plots {
        eat(p.centre[0].to_bits() as u64 ^ ((p.centre[1].to_bits() as u64) << 32));
        eat(p.zone.map(|z| z as u64 + 1).unwrap_or(0));
        eat(p.building.map(|b| b.kind as u64 * 16 + b.wide as u64).unwrap_or(99));
    }
    h
}

/// Where trees mayn't stand: on the ways and on zoned or built plots.
pub fn clear_mask(g: &Game) -> era_world::ground::Field {
    let mut f = g.way_mask(0.12);
    let polys = g.plots.iter().filter(|p| !p.bare()).map(|p| p.poly.as_slice()).chain(g.services.iter().map(|s| s.corners.as_slice()));
    for poly in polys {
        let (mut lo, mut hi) = (poly[0], poly[0]);
        for q in poly {
            lo = [lo[0].min(q[0]), lo[1].min(q[1])];
            hi = [hi[0].max(q[0]), hi[1].max(q[1])];
        }
        f.each_near(lo, hi, 0.5, |q, v| {
            if era_world::ground::poly_distance(poly, q) < 0.3 {
                *v = 1.0;
            }
        });
    }
    f
}

/// The services: the main building on its first unit square, facing its
/// road, and (two wide) its grounds beside it.
pub fn services(g: &Game) -> Vec<Instance> {
    use crate::models::{GROUNDS_FIELD, GROUNDS_GREEN, GROUNDS_PARKING};
    use era_world::services::Service;
    let mut out = Vec::new();
    for s in &g.services {
        let sq = s.squares();
        let m = match s.kind {
            Service::Police => Model::Police,
            Service::Fire => Model::FireStation,
            Service::School => Model::School,
            Service::Park => Model::Park,
            Service::Hospital => Model::Hospital,
            Service::Depot => Model::Depot,
            Service::Waterworks => Model::Waterworks(s.tech.min(2)),
            Service::SewageWorks => Model::SewageWorks,
        };
        let at = |p: P| [p[0], ground_y(&g.map, p[0], p[1]), p[1]];
        out.push(Instance::new(m, at(sq[0]), s.yaw()));
        if let Some(&q) = sq.get(1) {
            let k = match s.kind {
                Service::School => GROUNDS_FIELD,
                Service::Hospital if g.year() >= 1950 => GROUNDS_PARKING,
                _ => GROUNDS_GREEN,
            };
            out.push(Instance::new(Model::Grounds(k), at(q), s.yaw()));
        }
    }
    out
}

/// The middle of a plot's outline.
pub fn poly_centre(poly: &[P]) -> P {
    let n = poly.len().max(1) as f32;
    let s = poly.iter().fold([0.0, 0.0], |a, q| add(a, *q));
    mul(s, 1.0 / n)
}
