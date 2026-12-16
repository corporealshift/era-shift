//! The tile game's overlays on the free world: a value per plot (and per
//! way, for traffic, wear and the sewers), drawn as a tinted layer over
//! the plots and ways and as a tint on the buildings.

use crate::mesh::{Mesh, Rgba, mix};
use crate::overlay::{Overlay, heat};
use era_world::game::Game;
use era_world::geom::*;
use era_world::services::Service;

/// The value (0 bad .. 1 good) the overlay gives plot k, if it shows it.
pub fn plot_value(g: &Game, k: usize, o: Overlay) -> Option<f32> {
    let p = &g.plots[k];
    let t = &p.st;
    let b = p.building;
    let zoned = p.zone.is_some() || b.is_some();
    let z = |v: f32| zoned.then_some(v);
    match o {
        Overlay::None | Overlay::Traffic | Overlay::Wear => None,
        Overlay::Access => z(t.access),
        Overlay::Desirability => z(t.desir),
        Overlay::Condition => b.map(|b| if b.abandoned { 0.0 } else { b.condition }),
        Overlay::Occupancy => b.map(|b| b.occ as f32 / b.cap.max(1) as f32),
        Overlay::Crime => z(1.0 - (t.crime * 2.0).min(1.0)),
        Overlay::Pollution => Some(1.0 - (t.pollution * 1.5).min(1.0)),
        Overlay::Police => z(t.police),
        Overlay::School => z(t.school),
        Overlay::FireCover => z(t.fire),
        Overlay::Health => z(t.health),
        Overlay::Parks => z(t.park.min(1.0)),
        Overlay::Sewage => b.map(|_| if t.sewered { 1.0 } else { 0.0 }),
        Overlay::Power => z(t.power.min(1.0)),
        Overlay::Needs => b.filter(|b| !b.ruin && !b.abandoned).map(|_| if g.plot_need(k).is_some() { 0.0 } else { 1.0 }),
        Overlay::Height => t.served.height,
        Overlay::LandValue => z(t.land_value.clamp(0.0, 1.0)),
        Overlay::Water => z(0.2 + 0.8 * t.water.min(1.0) * t.water_q - if t.fouled > 0 { 0.2 } else { 0.0 }),
        Overlay::FireDanger => b.map(|_| 1.0 - (g.fire_risk(k) * (1.0 - 0.9 * t.fire) * 25.0).min(1.0)),
        Overlay::Coverage => z({
            let have = |s: Service| g.service_locked(s).is_none();
            let mut v = vec![t.police];
            if have(Service::Fire) {
                v.push(t.fire);
            }
            if have(Service::School) {
                v.push(t.school);
            }
            if have(Service::Hospital) {
                v.push(t.health);
            }
            v.iter().sum::<f32>() / v.len() as f32
        }),
    }
}

/// The value the overlay gives way segment s, if it shows it.
pub fn seg_value(g: &Game, s: usize, o: Overlay) -> Option<f32> {
    let sg = &g.net.segs[s];
    if !sg.way.is_road() {
        return None;
    }
    match o {
        Overlay::Traffic => Some(1.0 - ((era_world::route::congestion_factor(sg.vol, era_world::route::capacity(sg.way)) - 1.0) / 2.0).clamp(0.0, 1.0)),
        Overlay::Wear => (!sg.county).then_some(1.0 - sg.wear.clamp(0.0, 1.0)),
        Overlay::Sewage => sg.sewer.then_some(0.8),
        _ => None,
    }
}

/// The tint a building on plot k takes under the overlay.
pub fn tint(g: &Game, k: usize, o: Overlay, base: Rgba) -> Rgba {
    match plot_value(g, k, o) {
        Some(v) => mix(base, heat(v), 0.65),
        None if o != Overlay::None => crate::mesh::darken(base, 0.6),
        None => base,
    }
}

/// The overlay's layer: each plot it shows filled with its colour, each
/// way it shows drawn along its middle, just above the ground.
pub fn mesh(g: &Game, o: Overlay) -> Mesh {
    let mut m = Mesh::new();
    if o == Overlay::None {
        return m;
    }
    let y = |p: P| crate::freeworld::ground_y(&g.map, p[0], p[1]) + 0.07;
    for k in 0..g.plots.len() {
        let Some(v) = plot_value(g, k, o) else { continue };
        let mut c = heat(v);
        c[3] = 0.55;
        let poly = &g.plots[k].poly;
        let mid = crate::freetown::poly_centre(poly);
        let ym = y(mid);
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            m.tri_out([mid[0], ym, mid[1]], [a[0], y(a), a[1]], [b[0], y(b), b[1]], c, [mid[0], ym - 1.0, mid[1]]);
        }
    }
    for s in 0..g.net.segs.len() {
        let Some(v) = seg_value(g, s, o) else { continue };
        let mut c = heat(v);
        c[3] = 0.7;
        let bz = g.net.bez(s);
        let half = 0.5 * g.net.segs[s].way.half();
        let n = (length(&bz) / 0.5).ceil().max(1.0) as usize;
        for i in 0..n {
            let (t0, t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
            let (p0, p1) = (eval(&bz, t0), eval(&bz, t1));
            let (n0, n1) = (mul(left(norm(tangent(&bz, t0))), half), mul(left(norm(tangent(&bz, t1))), half));
            let q = [sub(p0, n0), add(p0, n0), add(p1, n1), sub(p1, n1)];
            let lift = 0.05;
            let v3 = |p: P| [p[0], y(p) + lift, p[1]];
            let mid = lerp(p0, p1, 0.5);
            m.quad_out(v3(q[0]), v3(q[1]), v3(q[2]), v3(q[3]), c, [mid[0], y(mid) - 1.0, mid[1]]);
        }
    }
    m
}
