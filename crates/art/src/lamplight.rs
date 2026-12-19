//! Light at night (Kyle, asked what to do about the lights: lamps and
//! headlamps should light walls and cars too, reach farther and work
//! beyond the 48 nearest; windows and shopfronts should spill light onto
//! the sidewalk; cars should have tail lights).
//!
//! Street lamps stand along every street with a sidewalk in the town:
//! gas lamps at first, electric street lights from `ELECTRIC_LAMPS`. They
//! and the lit windows are splatted into one map of light over the whole
//! valley (`glow`), redrawn only when the town changes, which the surface
//! shader reads: there is no limit on how many there are. Moving lights
//! (headlamps, tail lights) are still sent each frame, nearest first.

use crate::freeworld::ground_y;
use crate::models::{PROP_GAS_LAMP, PROP_STREET_LIGHT};
use crate::scene::Instance;
use crate::Model;
use era_world::game::Game;
use era_world::geom::*;
use era_world::plots::Zone;

/// Street lamps this far apart along a street, on its right-hand side
/// (avenues and boulevards on both, staggered).
pub const LAMP_GAP: f32 = 1.5;
/// From this year the town's street lamps are electric.
pub const ELECTRIC_LAMPS: i32 = 1905;
/// The map of light: one texel this far apart, from the map's corner.
pub const GLOW_STEP: f32 = 0.125;
/// How far out from a building's front its windows' light falls most.
const SPILL_OUT: f32 = 0.15;

/// Where a lamp's light is (relative to its post, before its yaw), and
/// how far it reaches (the width of its pool).
pub fn lamp_head(model: Model) -> Option<([f32; 3], f32)> {
    match model {
        Model::Prop(PROP_GAS_LAMP) => Some(([0.0, 0.21, 0.0], 0.36)),
        Model::Prop(PROP_STREET_LIGHT) => Some(([0.0, 0.29, 0.09], 0.45)),
        _ => None,
    }
}

/// The street lamps: along each street with a sidewalk, on the town's
/// land, by the curb, facing the road (not on bridges, near the ends of a
/// stretch, or over water).
pub fn street_lamps(g: &Game) -> Vec<Instance> {
    let mut out = Vec::new();
    let model = Model::Prop(if g.year() >= ELECTRIC_LAMPS { PROP_STREET_LIGHT } else { PROP_GAS_LAMP });
    for (s, sg) in g.net.segs.iter().enumerate() {
        let w = sg.way.sidewalk();
        if w <= 0.0 || g.net.raised(s) {
            continue;
        }
        let bz = g.net.bez(s);
        let pr = g.net.profile(&g.map, s);
        let on_ground = |t: f32| {
            let k = pr.partition_point(|q| q.t < t).min(pr.len().saturating_sub(1));
            pr.get(k).is_none_or(|q| q.bed == era_world::net::Bed::Ground)
        };
        const N: usize = 48;
        let pts: Vec<P> = (0..=N).map(|i| eval(&bz, i as f32 / N as f32)).collect();
        let mut run = vec![0.0f32];
        for p in pts.windows(2) {
            run.push(run.last().unwrap() + dist(p[0], p[1]));
        }
        let len = *run.last().unwrap();
        if len < 0.8 {
            continue;
        }
        let n = (len / LAMP_GAP).round().max(1.0) as usize;
        let both = sg.way.half() >= 0.7;
        for i in 0..n {
            for side in [1.0f32, -1.0] {
                if side < 0.0 && !both {
                    continue;
                }
                // The far side's lamps halfway between the near side's.
                let want = (i as f32 + if side > 0.0 { 0.5 } else { 1.0 }) * len / n as f32;
                if want < 0.35 || want > len - 0.35 {
                    continue;
                }
                let j = run.iter().position(|&r| r >= want).unwrap_or(N).clamp(1, N);
                let t = (j - 1) as f32 / N as f32 + (want - run[j - 1]) / (run[j] - run[j - 1]).max(1e-5) / N as f32;
                if !on_ground(t) {
                    continue;
                }
                let q = eval(&bz, t);
                let dir = norm(tangent(&bz, t));
                let out_dir = mul(right(dir), side);
                let at = add(q, mul(out_dir, sg.way.half() - w + 0.025));
                if !g.owns(at) || era_world::water::wet(&g.map.ground, at) {
                    continue;
                }
                // Its arm (+Z) reaches out over the road.
                let face = mul(out_dir, -1.0);
                out.push(Instance::new(model, [at[0], ground_y(&g.map, at[0], at[1]), at[1]], face[0].atan2(face[1])));
            }
        }
    }
    out
}

/// How brightly a plot's windows spill onto the sidewalk at night (0 to
/// 1): shopfronts most, homes as they're lived in, works least; dimmer by
/// oil and gas light than by electric.
fn spill(g: &Game, p: &era_world::plots::Plot) -> f32 {
    let Some(b) = p.building else { return 0.0 };
    if b.fire > 0 {
        return 1.0;
    }
    if b.ruin || b.abandoned {
        return 0.0;
    }
    let occ = b.occupancy();
    let k = match b.zone() {
        Zone::Com => 0.35 + 0.65 * occ,
        Zone::Res => 0.2 + 0.5 * occ,
        Zone::Ind => 0.25 * occ,
        Zone::Farm => 0.2 * occ,
    };
    let lit = if g.year_f() >= era_world::power::POWER_MATTERS && p.st.power < 0.5 { 0.55 } else { 1.0 };
    k * lit
}

/// The map of night light, `GLOW_STEP` a texel over the whole map: two
/// bytes a texel, the street lamps' light and the windows' spill.
pub fn glow(g: &Game, lamps: &[Instance]) -> (usize, usize, Vec<u8>) {
    let size = g.map.size();
    let (nx, ny) = ((size[0] / GLOW_STEP) as usize, (size[1] / GLOW_STEP) as usize);
    let mut lamp = vec![0.0f32; nx * ny];
    let mut win = vec![0.0f32; nx * ny];
    // Add f(point) over the texels within `reach` of a box.
    let splat = |buf: &mut Vec<f32>, lo: P, hi: P, f: &dyn Fn(P) -> f32| {
        let (i0, j0) = (((lo[0] / GLOW_STEP).floor().max(0.0)) as usize, ((lo[1] / GLOW_STEP).floor().max(0.0)) as usize);
        let (i1, j1) = (((hi[0] / GLOW_STEP).ceil() as usize).min(nx - 1), ((hi[1] / GLOW_STEP).ceil() as usize).min(ny - 1));
        for j in j0..=j1 {
            for i in i0..=i1 {
                let q = [(i as f32 + 0.5) * GLOW_STEP, (j as f32 + 0.5) * GLOW_STEP];
                buf[j * nx + i] += f(q);
            }
        }
    };
    for l in lamps {
        let Some((head, r)) = lamp_head(l.model) else { continue };
        let (s, c) = l.yaw.sin_cos();
        let at = [l.pos[0] + c * head[0] + s * head[2], l.pos[2] - s * head[0] + c * head[2]];
        let e = 2.2 * r;
        splat(&mut lamp, sub(at, [e, e]), add(at, [e, e]), &|q| (-d2(q, at) / (r * r)).exp());
    }
    for p in &g.plots {
        let k = spill(g, p);
        if k <= 0.01 {
            continue;
        }
        // Out from the building's front wall toward the street (onto the
        // sidewalk in front of a shop built up to it; the front yard of a
        // house set back), soft at its ends.
        let (f0, f1) = (p.foot[0], p.foot[1]);
        let len = dist(f0, f1);
        if len < 0.05 {
            continue;
        }
        let along = mul(sub(f1, f0), 1.0 / len);
        let o = mul(p.face, SPILL_OUT);
        let (a, b) = (add(f0, o), add(f1, o));
        const ACROSS: f32 = 0.2;
        const ENDS: f32 = 0.15;
        let e = 2.2 * ACROSS;
        let (lo, hi) = ([a[0].min(b[0]) - e, a[1].min(b[1]) - e], [a[0].max(b[0]) + e, a[1].max(b[1]) + e]);
        splat(&mut win, lo, hi, &|q| {
            let rel = sub(q, a);
            let u = dot(rel, along);
            let v = dot(rel, left(along));
            let out = if u < 0.1 { 0.1 - u } else if u > len - 0.1 { u - (len - 0.1) } else { 0.0 };
            k * (-(v * v) / (ACROSS * ACROSS) - (out * out) / (ENDS * ENDS)).exp()
        });
    }
    let byte = |v: f32| (v.min(1.0) * 255.0).round() as u8;
    let data = lamp.iter().zip(&win).flat_map(|(&l, &w)| [byte(l), byte(w)]).collect();
    (nx, ny, data)
}

fn d2(a: P, b: P) -> f32 {
    let d = sub(a, b);
    d[0] * d[0] + d[1] * d[1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streets_get_lamps_and_their_light_and_lit_windows_reach_the_map() {
        use era_world::plots::{BKind, Building};
        let mut g = Game::open(9);
        g.map.water = Default::default();
        g.map.ground = era_world::ground::Ground::flat(g.map.size());
        g.map.ground.height.v.iter_mut().for_each(|h| *h = era_world::water::SHORE);
        g.net = Default::default();
        g.plots.clear();
        g.money = 1e6;
        g.build_way(&straight([20.0, 20.0], [36.0, 20.0]), era_world::net::Way::Street, false);
        g.year_set(1890);
        let lamps = street_lamps(&g);
        assert!(lamps.len() >= 8, "{}", lamps.len());
        assert!(lamps.iter().all(|l| l.model == Model::Prop(PROP_GAS_LAMP)));
        g.year_set(1920);
        let lamps = street_lamps(&g);
        assert!(lamps.iter().all(|l| l.model == Model::Prop(PROP_STREET_LIGHT)));
        // A shop on the street: its front spills light; the lamps light
        // the road; far off it's dark.
        let k = (0..g.plots.len()).find(|&k| g.plots[k].centre[1] > 20.0).unwrap();
        let mut b = Building::new(BKind::Shop, 0);
        b.occ = 10;
        g.plots[k].building = Some(b);
        let (nx, _, data) = glow(&g, &lamps);
        let at = |p: P| {
            let (i, j) = ((p[0] / GLOW_STEP) as usize, (p[1] / GLOW_STEP) as usize);
            (data[2 * (j * nx + i)], data[2 * (j * nx + i) + 1])
        };
        let front = add(lerp(g.plots[k].foot[0], g.plots[k].foot[1], 0.5), mul(g.plots[k].face, SPILL_OUT));
        assert!(at(front).1 > 60, "{:?}", at(front));
        let l = lamps[2];
        assert!(at([l.pos[0], l.pos[2]]).0 > 100, "{:?}", at([l.pos[0], l.pos[2]]));
        assert_eq!(at([60.0, 60.0]), (0, 0));
    }
}
