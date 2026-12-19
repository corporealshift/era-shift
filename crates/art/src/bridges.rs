//! Procedural 3D bridge architectures (all 8 structural `BridgeKind` types)
//! and era-styled tunnel portals (stone masonry and architectural concrete).

use crate::mesh::{darken, mat, mix, with, Mesh, Rgba, V3};
use crate::ways::Sec;
use era_world::geom::*;
use era_world::net::{Bed, BridgeKind, Way};

const TIMBER: Rgba = with([0.46, 0.34, 0.23, 1.0], mat::PLANKS);
const TIMBER_DARK: Rgba = with([0.34, 0.25, 0.17, 1.0], mat::PLANKS);
const STONE: Rgba = with([0.62, 0.59, 0.53, 1.0], mat::STONE);
const STONE_LIGHT: Rgba = with([0.74, 0.71, 0.65, 1.0], mat::STONE);
const STONE_DARK: Rgba = with([0.46, 0.44, 0.40, 1.0], mat::STONE);
const STEEL: Rgba = with([0.30, 0.33, 0.36, 1.0], mat::METAL);
const STEEL_DARK: Rgba = with([0.21, 0.23, 0.26, 1.0], mat::METAL);
const STEEL_LIGHT: Rgba = with([0.52, 0.55, 0.58, 1.0], mat::METAL);
const STEEL_ARCH_COL: Rgba = with([0.34, 0.39, 0.43, 1.0], mat::METAL);
const SUSP_TOWER: Rgba = with([0.58, 0.24, 0.20, 1.0], mat::METAL);
const SUSP_CABLE: Rgba = with([0.70, 0.72, 0.74, 1.0], mat::METAL);
const CONCRETE: Rgba = with([0.70, 0.69, 0.66, 1.0], mat::CONCRETE);
const CONCRETE_DARK: Rgba = with([0.54, 0.53, 0.50, 1.0], mat::CONCRETE);
const STAY_PYLON: Rgba = with([0.82, 0.81, 0.78, 1.0], mat::CONCRETE);
const STAY_CABLE: Rgba = with([0.88, 0.88, 0.90, 1.0], mat::METAL);
const TUNNEL_VOID: Rgba = with([0.03, 0.03, 0.04, 1.0], mat::PLAIN);

#[inline]
fn at(p: P, y: f32) -> V3 {
    [p[0], y, p[1]]
}

#[inline]
fn off(p: P, d: P, o: f32) -> P {
    add(p, mul(left(d), o))
}

/// Draw a vertical face between two sections at lateral offset `o`.
fn side_face(m: &mut Mesh, a: Sec, b: Sec, o: f32, dy0: f32, dy1: f32, col: Rgba, toward: f32) {
    let (p0, p1) = (off(a.p, a.d, o), off(b.p, b.d, o));
    let inside = off(lerp(a.p, b.p, 0.5), lerp(a.d, b.d, 0.5), o - toward * 0.5);
    let ym = 0.5 * (a.y + b.y) + 0.5 * (dy0 + dy1);
    m.quad_out(at(p0, a.y + dy0), at(p1, b.y + dy0), at(p1, b.y + dy1), at(p0, a.y + dy1), darken(col, 0.90), at(inside, ym));
}

/// Draw a horizontal top or bottom strip between two sections at `[o0, o1]`.
fn flat_strip(m: &mut Mesh, a: Sec, b: Sec, o0: f32, o1: f32, dy: f32, col: Rgba, face_up: bool) {
    let (p0, p1, p2, p3) = (off(a.p, a.d, o0), off(a.p, a.d, o1), off(b.p, b.d, o1), off(b.p, b.d, o0));
    let (ya, yb) = (a.y + dy, b.y + dy);
    let ref_y = if face_up { ya.min(yb) - 1.0 } else { ya.max(yb) + 1.0 };
    m.quad_out(at(p0, ya), at(p1, ya), at(p2, yb), at(p3, yb), col, [p0[0], ref_y, p0[1]]);
}

/// Draw an oriented rectangular prism along `(dir, left(dir))` centered at `p` from `y0` to `y1`.
fn oriented_box(m: &mut Mesh, p: P, dir: P, half_along: f32, half_across: f32, y0: f32, y1: f32, col: Rgba) {
    if y1 <= y0 + 1e-4 {
        return;
    }
    let d = norm(dir);
    let l = left(d);
    let c0 = add(add(p, mul(d, -half_along)), mul(l, -half_across));
    let c1 = add(add(p, mul(d, half_along)), mul(l, -half_across));
    let c2 = add(add(p, mul(d, half_along)), mul(l, half_across));
    let c3 = add(add(p, mul(d, -half_along)), mul(l, half_across));
    let mid = at(p, 0.5 * (y0 + y1));
    let side_col = darken(col, 0.88);
    let bot_col = darken(col, 0.72);
    // Top & bottom
    m.quad_out(at(c0, y1), at(c1, y1), at(c2, y1), at(c3, y1), col, mid);
    m.quad_out(at(c0, y0), at(c1, y0), at(c2, y0), at(c3, y0), bot_col, mid);
    // 4 sides
    for (a, b) in [(c0, c1), (c1, c2), (c2, c3), (c3, c0)] {
        m.quad_out(at(a, y0), at(b, y0), at(b, y1), at(a, y1), side_col, mid);
    }
}

/// Sample a bridge run smoothly at distance `x` along `cum` (`0..=span_len`).
fn sample_run(secs: &[Sec], cum: &[f32], x: f32) -> Sec {
    let n = secs.len();
    if n == 0 {
        return Sec { p: [0.0, 0.0], d: [1.0, 0.0], y: 0.0, bed: Bed::Bridge, ground: 0.0 };
    }
    let x = x.clamp(0.0, cum[n - 1]);
    let k = cum.partition_point(|&c| c < x);
    if k == 0 {
        return secs[0];
    }
    if k >= n {
        return secs[n - 1];
    }
    let (c0, c1) = (cum[k - 1], cum[k]);
    let f = if c1 > c0 + 1e-6 { ((x - c0) / (c1 - c0)).clamp(0.0, 1.0) } else { 0.0 };
    let (a, b) = (secs[k - 1], secs[k]);
    Sec {
        p: lerp(a.p, b.p, f),
        d: norm(lerp(a.d, b.d, f)),
        y: a.y + (b.y - a.y) * f,
        bed: a.bed,
        ground: a.ground + (b.ground - a.ground) * f,
    }
}

/// Draw standard bridge deck underside, side fascia, and parapet/railing.
fn base_deck(m: &mut Mesh, run: &[Sec], half: f32, depth: f32, deck_col: Rgba, rail_col: Rgba, solid_parapet: bool) {
    let mut post_acc = 0.0f32;
    for w in run.windows(2) {
        let (a, c) = (w[0], w[1]);
        flat_strip(m, a, c, -half, half, -depth, darken(deck_col, 0.78), false);
        side_face(m, a, c, half, -depth, 0.02, deck_col, 1.0);
        side_face(m, a, c, -half, -depth, 0.02, deck_col, -1.0);
        let step = dist(a.p, c.p);
        if solid_parapet {
            let pw = 0.045;
            let ph = 0.11;
            for sign in [1.0f32, -1.0] {
                let o_out = sign * (half + 0.01);
                let o_in = sign * (half - pw);
                let (o0, o1) = if o_out < o_in { (o_out, o_in) } else { (o_in, o_out) };
                flat_strip(m, a, c, o0, o1, ph, darken(rail_col, 1.05), true);
                side_face(m, a, c, o_out, 0.01, ph, rail_col, sign);
                side_face(m, a, c, o_in, 0.01, ph, darken(rail_col, 0.92), -sign);
            }
        } else {
            for sign in [1.0f32, -1.0] {
                let o = sign * (half - 0.02);
                let (q0, q1) = (off(a.p, a.d, o), off(c.p, c.d, o));
                m.beam(at(q0, a.y + 0.095), at(q1, c.y + 0.095), 0.009, rail_col);
                m.beam(at(q0, a.y + 0.052), at(q1, c.y + 0.052), 0.006, darken(rail_col, 0.92));
            }
            post_acc += step;
            if post_acc >= 0.45 {
                post_acc = 0.0;
                for sign in [1.0f32, -1.0] {
                    let q = off(c.p, c.d, sign * (half - 0.02));
                    m.beam(at(q, c.y + 0.01), at(q, c.y + 0.10), 0.008, darken(rail_col, 0.88));
                }
            }
        }
    }
}

/// Entry point: draw all bridge runs and tunnel portals along a segment's sections.
pub(crate) fn draw_all(m: &mut Mesh, secs: &[Sec], half: f32, way: Way, built: i32, kind: BridgeKind) {
    if secs.len() < 2 {
        return;
    }
    let n = secs.len();
    // 1. Contiguous Bridge / Deck runs.
    let mut i = 0;
    while i < n {
        if matches!(secs[i].bed, Bed::Bridge | Bed::Deck) {
            let r0 = i.saturating_sub(1);
            while i < n && matches!(secs[i].bed, Bed::Bridge | Bed::Deck) {
                i += 1;
            }
            let r1 = i.min(n - 1);
            if r1 > r0 {
                draw_bridge_run(m, &secs[r0..=r1], half, way, kind);
            }
        } else {
            i += 1;
        }
    }
    // 2. Tunnel portals at every Ground <-> Tunnel transition.
    for k in 0..n - 1 {
        let (a, b) = (secs[k], secs[k + 1]);
        if a.bed != Bed::Tunnel && b.bed == Bed::Tunnel {
            // Entering tunnel along +dir
            tunnel_portal(m, b.p, b.d, b.y, half, way, built);
        } else if a.bed == Bed::Tunnel && b.bed != Bed::Tunnel {
            // Exiting tunnel: portal faces outward (+dir), bore goes backward (-dir)
            tunnel_portal(m, a.p, mul(a.d, -1.0), a.y, half, way, built);
        }
    }
}

/// Render a single contiguous bridge run using its resolved `BridgeKind`.
fn draw_bridge_run(m: &mut Mesh, run: &[Sec], half: f32, way: Way, kind: BridgeKind) {
    let mut cum = vec![0.0f32; run.len()];
    for k in 1..run.len() {
        cum[k] = cum[k - 1] + dist(run[k - 1].p, run[k].p);
    }
    let span = *cum.last().unwrap_or(&0.0);
    if span < 0.1 {
        return;
    }
    match kind {
        BridgeKind::TimberTrestle => draw_timber_trestle(m, run, &cum, span, half),
        BridgeKind::StoneArch => draw_stone_arch(m, run, &cum, span, half),
        BridgeKind::SteelGirder => draw_steel_girder(m, run, &cum, span, half),
        BridgeKind::SteelTruss => draw_steel_truss(m, run, &cum, span, half, way),
        BridgeKind::SteelArch => draw_steel_arch(m, run, &cum, span, half),
        BridgeKind::ConcreteViaduct => draw_concrete_viaduct(m, run, &cum, span, half),
        BridgeKind::CableStayed => draw_cable_stayed(m, run, &cum, span, half),
        BridgeKind::Suspension => draw_suspension(m, run, &cum, span, half),
        BridgeKind::Auto => draw_steel_girder(m, run, &cum, span, half),
    }
}

/// 1. Timber Trestle: battered wood bents, horizontal ledgers, X-bracing.
fn draw_timber_trestle(m: &mut Mesh, run: &[Sec], cum: &[f32], span: f32, half: f32) {
    let depth = 0.10;
    base_deck(m, run, half, depth, TIMBER, TIMBER, false);
    // Longitudinal timber stringers beneath the deck.
    for w in run.windows(2) {
        let (a, c) = (w[0], w[1]);
        for o in [-half * 0.65, 0.0, half * 0.65] {
            m.beam(at(off(a.p, a.d, o), a.y - depth - 0.02), at(off(c.p, c.d, o), c.y - depth - 0.02), 0.022, TIMBER_DARK);
        }
    }
    let bays = (span / 1.25).round().max(1.0) as usize;
    for b in 1..bays {
        let x = span * b as f32 / bays as f32;
        let s = sample_run(run, cum, x);
        let top = s.y - depth;
        let foot = s.ground.min(top - 0.15) - 0.08;
        let h = (top - foot).max(0.15);
        // Cap beam across the top of the bent.
        let cap_l = off(s.p, s.d, half + 0.04);
        let cap_r = off(s.p, s.d, -(half + 0.04));
        m.beam(at(cap_l, top - 0.02), at(cap_r, top - 0.02), 0.032, TIMBER_DARK);
        // Four posts: outer two battered outward by 12% of height.
        let batter = (h * 0.12).min(0.32);
        let top_offs = [-(half * 0.80), -(half * 0.30), half * 0.30, half * 0.80];
        let bot_offs = [-(half * 0.80 + batter), -(half * 0.30 + batter * 0.35), half * 0.30 + batter * 0.35, half * 0.80 + batter];
        for (ot, ob) in top_offs.into_iter().zip(bot_offs) {
            m.beam(at(off(s.p, s.d, ob), foot), at(off(s.p, s.d, ot), top), 0.026, TIMBER);
        }
        // Horizontal ledger girts & X-bracing per 0.65u story.
        let stories = ((h / 0.65).ceil() as usize).max(1);
        for st in 0..stories {
            let f0 = st as f32 / stories as f32;
            let f1 = (st + 1) as f32 / stories as f32;
            let y0 = foot + h * f0;
            let y1 = foot + h * f1;
            let w0 = half * 0.80 + batter * (1.0 - f0);
            let w1 = half * 0.80 + batter * (1.0 - f1);
            let l0 = at(off(s.p, s.d, w0), y0);
            let r0 = at(off(s.p, s.d, -w0), y0);
            let l1 = at(off(s.p, s.d, w1), y1);
            let r1 = at(off(s.p, s.d, -w1), y1);
            if st > 0 {
                m.beam(l0, r0, 0.018, TIMBER_DARK);
            }
            m.beam(l0, r1, 0.014, TIMBER_DARK);
            m.beam(r0, l1, 0.014, TIMBER_DARK);
        }
    }
}

/// 2. Stone Arch: multi-span semicircular stone arches, spandrel walls, cutwater piers, stone parapets.
fn draw_stone_arch(m: &mut Mesh, run: &[Sec], cum: &[f32], span: f32, half: f32) {
    let depth = 0.11;
    base_deck(m, run, half, depth, STONE, STONE_LIGHT, true);
    // Stone stringcourse cornice just below parapet.
    for w in run.windows(2) {
        let (a, c) = (w[0], w[1]);
        for sign in [1.0f32, -1.0] {
            let o = sign * (half + 0.02);
            m.beam(at(off(a.p, a.d, o), a.y + 0.01), at(off(c.p, c.d, o), c.y + 0.01), 0.018, STONE_LIGHT);
        }
    }
    let arches = (span / 2.6).round().max(1.0) as usize;
    let bay_len = span / arches as f32;
    let pier_half = (bay_len * 0.12).clamp(0.11, 0.22);

    // Cutwater piers between arches & end abutments.
    for p_idx in 0..=arches {
        let x = span * p_idx as f32 / arches as f32;
        let s = sample_run(run, cum, x);
        let top = s.y - depth * 0.5;
        let foot = s.ground.min(top - 0.15) - 0.10;
        let ph = if p_idx == 0 || p_idx == arches { pier_half * 1.25 } else { pier_half };
        oriented_box(m, s.p, s.d, ph, half + 0.04, foot, top, STONE);
        // Pointed cutwater noses on interior piers.
        if p_idx > 0 && p_idx < arches {
            let cut_top = (foot + (top - foot) * 0.55).min(top - 0.10);
            if cut_top > foot + 0.08 {
                let l = left(s.d);
                for sign in [1.0f32, -1.0] {
                    let base_a = add(add(s.p, mul(s.d, -ph * 0.85)), mul(l, sign * (half + 0.04)));
                    let base_b = add(add(s.p, mul(s.d, ph * 0.85)), mul(l, sign * (half + 0.04)));
                    let tip = add(s.p, mul(l, sign * (half + 0.22)));
                    let mid = at(add(s.p, mul(l, sign * (half + 0.08))), 0.5 * (foot + cut_top));
                    m.quad_out(at(base_a, foot), at(tip, foot), at(tip, cut_top), at(base_a, cut_top), STONE_DARK, mid);
                    m.quad_out(at(tip, foot), at(base_b, foot), at(base_b, cut_top), at(tip, cut_top), STONE_DARK, mid);
                    m.tri_out(at(base_a, cut_top), at(tip, cut_top), at(base_b, cut_top), STONE_LIGHT, at(s.p, foot - 1.0));
                }
            }
        }
    }

    // Arch barrel & spandrel walls for each bay.
    const SEGS: usize = 10;
    for b in 0..arches {
        let x0 = b as f32 * bay_len + pier_half * 0.85;
        let x1 = (b + 1) as f32 * bay_len - pier_half * 0.85;
        if x1 <= x0 + 0.2 {
            continue;
        }
        let s_mid = sample_run(run, cum, 0.5 * (x0 + x1));
        let clear = (s_mid.y - depth - s_mid.ground).max(0.25);
        let rise = (clear * 0.68).min((x1 - x0) * 0.44).clamp(0.18, 1.45);
        let pts: Vec<(Sec, f32)> = (0..=SEGS)
            .map(|k| {
                let u = k as f32 / SEGS as f32;
                let s = sample_run(run, cum, x0 + (x1 - x0) * u);
                // Semicircular/elliptical arch intrados curve: 0 at crown, -rise at springings.
                let ang = (2.0 * u - 1.0).clamp(-1.0, 1.0);
                let arch_drop = rise * (1.0 - (1.0 - ang * ang).max(0.0).sqrt());
                let intrados = s.y - depth - 0.04 - arch_drop;
                (s, intrados)
            })
            .collect();
        for w in pts.windows(2) {
            let ((sa, ya), (sb, yb)) = (w[0], w[1]);
            let (da, db) = (sa.y - depth, sb.y - depth);
            // Underside arch barrel soffit.
            let (p0, p1, p2, p3) = (off(sa.p, sa.d, -half), off(sa.p, sa.d, half), off(sb.p, sb.d, half), off(sb.p, sb.d, -half));
            m.quad_out(at(p0, ya), at(p1, ya), at(p2, yb), at(p3, yb), STONE_DARK, at(lerp(sa.p, sb.p, 0.5), da + 1.0));
            // Filled spandrel walls & contrasting voussoir arch ring on both faces.
            for sign in [1.0f32, -1.0] {
                let q0 = off(sa.p, sa.d, sign * half);
                let q1 = off(sb.p, sb.d, sign * half);
                let inside = at(off(lerp(sa.p, sb.p, 0.5), lerp(sa.d, sb.d, 0.5), sign * (half - 0.4)), 0.5 * (da + ya));
                m.quad_out(at(q0, ya), at(q1, yb), at(q1, db), at(q0, da), STONE, inside);
                // Projecting stone arch ring.
                let r0 = off(sa.p, sa.d, sign * (half + 0.015));
                let r1 = off(sb.p, sb.d, sign * (half + 0.015));
                m.beam(at(r0, ya + 0.01), at(r1, yb + 0.01), 0.022, STONE_LIGHT);
            }
        }
    }
}

/// 3. Steel Girder: deep riveted plate girders with stiffener ribs & braced steel/concrete piers.
fn draw_steel_girder(m: &mut Mesh, run: &[Sec], cum: &[f32], span: f32, half: f32) {
    let depth = 0.22;
    base_deck(m, run, half, depth, STEEL, STEEL_LIGHT, false);
    // Top & bottom plate girder flanges + vertical web stiffener ribs.
    let mut rib_acc = 0.0f32;
    for w in run.windows(2) {
        let (a, c) = (w[0], w[1]);
        for sign in [1.0f32, -1.0] {
            let o = sign * (half + 0.015);
            m.beam(at(off(a.p, a.d, o), a.y + 0.015), at(off(c.p, c.d, o), c.y + 0.015), 0.018, STEEL_DARK);
            m.beam(at(off(a.p, a.d, o), a.y - depth + 0.01), at(off(c.p, c.d, o), c.y - depth + 0.01), 0.020, STEEL_DARK);
        }
        rib_acc += dist(a.p, c.p);
        if rib_acc >= 0.48 {
            rib_acc = 0.0;
            for sign in [1.0f32, -1.0] {
                let q = off(c.p, c.d, sign * (half + 0.016));
                m.beam(at(q, c.y - depth + 0.01), at(q, c.y + 0.01), 0.011, STEEL_DARK);
            }
        }
    }
    let bays = (span / 2.6).round().max(1.0) as usize;
    for b in 1..bays {
        let x = span * b as f32 / bays as f32;
        let s = sample_run(run, cum, x);
        let top = s.y - depth;
        let foot = s.ground.min(top - 0.15) - 0.10;
        let h = (top - foot).max(0.15);
        if h > 1.3 {
            // Tall cross-braced steel pier bent on concrete plinths.
            let plinth_top = foot + 0.28;
            oriented_box(m, s.p, s.d, 0.16, half * 0.90, foot, plinth_top, CONCRETE_DARK);
            let l0 = off(s.p, s.d, half * 0.72);
            let r0 = off(s.p, s.d, -half * 0.72);
            let l1 = off(s.p, s.d, half * 0.84);
            let r1 = off(s.p, s.d, -half * 0.84);
            m.beam(at(l1, plinth_top), at(l0, top), 0.042, STEEL);
            m.beam(at(r1, plinth_top), at(r0, top), 0.042, STEEL);
            m.beam(at(l0, top - 0.02), at(r0, top - 0.02), 0.040, STEEL_DARK);
            let tiers = ((h / 0.95).ceil() as usize).max(1);
            for t in 0..tiers {
                let f0 = t as f32 / tiers as f32;
                let f1 = (t + 1) as f32 / tiers as f32;
                let y0 = plinth_top + (top - plinth_top) * f0;
                let y1 = plinth_top + (top - plinth_top) * f1;
                let pl0 = at(lerp(l1, l0, f0), y0);
                let pr0 = at(lerp(r1, r0, f0), y0);
                let pl1 = at(lerp(l1, l0, f1), y1);
                let pr1 = at(lerp(r1, r0, f1), y1);
                m.beam(pl0, pr1, 0.016, STEEL_DARK);
                m.beam(pr0, pl1, 0.016, STEEL_DARK);
                if t > 0 {
                    m.beam(pl0, pr0, 0.020, STEEL);
                }
            }
        } else {
            // Solid masonry/concrete pier with steel cap beam.
            oriented_box(m, s.p, s.d, 0.14, half * 0.85, foot, top - 0.04, CONCRETE);
            oriented_box(m, s.p, s.d, 0.16, half * 0.92, top - 0.04, top, STEEL_DARK);
        }
    }
}

/// 4. Steel Truss: overhead Warren/Pratt through-truss with portals, diagonals & top bracing.
fn draw_steel_truss(m: &mut Mesh, run: &[Sec], cum: &[f32], span: f32, half: f32, way: Way) {
    let depth = 0.14;
    base_deck(m, run, half, depth, STEEL_DARK, STEEL, false);
    let truss_h = if way == Way::Rail { 0.54 } else { 0.44 };
    let truss_o = half + 0.04;
    // Subdivide long crossings into truss spans of ~4.5..7.5 units each.
    let n_spans = (span / 6.0).round().max(1.0) as usize;
    let sub_len = span / n_spans as f32;

    for sp in 0..=n_spans {
        let x = sp as f32 * sub_len;
        let s = sample_run(run, cum, x);
        let top = s.y - depth;
        let foot = s.ground.min(top - 0.15) - 0.12;
        oriented_box(m, s.p, s.d, 0.18, half + 0.08, foot, top, STONE);
        oriented_box(m, s.p, s.d, 0.21, half + 0.11, top - 0.05, top, STONE_LIGHT);
    }

    for sp in 0..n_spans {
        let x0 = sp as f32 * sub_len;
        let x1 = (sp + 1) as f32 * sub_len;
        let len = x1 - x0;
        let panels = (len / 0.72).round().max(3.0) as usize;
        let mut pts = Vec::with_capacity(panels + 1);
        for p in 0..=panels {
            pts.push(sample_run(run, cum, x0 + len * p as f32 / panels as f32));
        }
        // Bottom chord along both sides & floor beams underneath.
        for k in 0..panels {
            let (a, b) = (pts[k], pts[k + 1]);
            for sign in [1.0f32, -1.0] {
                let o = sign * truss_o;
                m.beam(at(off(a.p, a.d, o), a.y - 0.01), at(off(b.p, b.d, o), b.y - 0.01), 0.022, STEEL);
            }
            // Floor beam under deck at every panel point.
            m.beam(at(off(a.p, a.d, -truss_o), a.y - depth), at(off(a.p, a.d, truss_o), a.y - depth), 0.020, STEEL_DARK);
        }
        // Sloped portal end-posts (panel 0 and last panel), flat top chord across 1..panels-1.
        for sign in [1.0f32, -1.0] {
            let o = sign * truss_o;
            // End diagonals rising from deck ends to top chord shoulders.
            let p_start = at(off(pts[0].p, pts[0].d, o), pts[0].y);
            let p_top0 = at(off(pts[1].p, pts[1].d, o), pts[1].y + truss_h);
            m.beam(p_start, p_top0, 0.028, STEEL);

            let p_end = at(off(pts[panels].p, pts[panels].d, o), pts[panels].y);
            let p_top1 = at(off(pts[panels - 1].p, pts[panels - 1].d, o), pts[panels - 1].y + truss_h);
            m.beam(p_end, p_top1, 0.028, STEEL);

            // Top chord & vertical posts + Warren/Pratt web diagonals.
            for k in 1..panels - 1 {
                let (a, b) = (pts[k], pts[k + 1]);
                let ta = at(off(a.p, a.d, o), a.y + truss_h);
                let tb = at(off(b.p, b.d, o), b.y + truss_h);
                let ba = at(off(a.p, a.d, o), a.y);
                let bb = at(off(b.p, b.d, o), b.y);
                m.beam(ta, tb, 0.026, STEEL);
                m.beam(ba, ta, 0.017, STEEL_DARK);
                if k % 2 == 1 {
                    m.beam(ba, tb, 0.016, STEEL);
                } else {
                    m.beam(ta, bb, 0.016, STEEL);
                }
            }
            // Last interior vertical post.
            let last = pts[panels - 1];
            m.beam(at(off(last.p, last.d, o), last.y), at(off(last.p, last.d, o), last.y + truss_h), 0.017, STEEL_DARK);
        }
        // Overhead portal beams & top wind X-bracing tying left and right trusses together.
        for k in 1..panels {
            let a = pts[k];
            let la = at(off(a.p, a.d, truss_o), a.y + truss_h);
            let ra = at(off(a.p, a.d, -truss_o), a.y + truss_h);
            let portal = k == 1 || k == panels - 1;
            m.beam(la, ra, if portal { 0.026 } else { 0.016 }, if portal { STEEL } else { STEEL_DARK });
            if portal {
                // Knee braces at portals.
                let lk = at(off(a.p, a.d, truss_o), a.y + truss_h * 0.72);
                let rk = at(off(a.p, a.d, -truss_o), a.y + truss_h * 0.72);
                let lm = at(off(a.p, a.d, truss_o * 0.55), a.y + truss_h);
                let rm = at(off(a.p, a.d, -truss_o * 0.55), a.y + truss_h);
                m.beam(lk, lm, 0.014, STEEL_DARK);
                m.beam(rk, rm, 0.014, STEEL_DARK);
            }
            if k + 1 < panels {
                let b = pts[k + 1];
                let lb = at(off(b.p, b.d, truss_o), b.y + truss_h);
                let rb = at(off(b.p, b.d, -truss_o), b.y + truss_h);
                m.beam(la, rb, 0.011, STEEL_DARK);
                m.beam(ra, lb, 0.011, STEEL_DARK);
            }
        }
    }
}

/// 5. Steel Arch: sweeping parabolic twin steel arch ribs springing from canyon abutments beneath the deck.
fn draw_steel_arch(m: &mut Mesh, run: &[Sec], cum: &[f32], span: f32, half: f32) {
    let depth = 0.14;
    base_deck(m, run, half, depth, STEEL_ARCH_COL, STEEL_LIGHT, false);
    // Split very long crossings (> 18u) into 2 twin arches with a central pier.
    let n_arches = if span > 18.0 { 2 } else { 1 };
    let sub_len = span / n_arches as f32;
    let rib_o = half * 0.82;

    for a_idx in 0..=n_arches {
        let x = a_idx as f32 * sub_len;
        let s = sample_run(run, cum, x);
        let top = s.y - depth;
        let foot = s.ground.min(top - 0.25) - 0.15;
        oriented_box(m, s.p, s.d, 0.28, half + 0.12, foot, top, CONCRETE);
    }

    const STEPS: usize = 16;
    for a_idx in 0..n_arches {
        let x0 = a_idx as f32 * sub_len + 0.20;
        let x1 = (a_idx + 1) as f32 * sub_len - 0.20;
        if x1 <= x0 + 0.4 {
            continue;
        }
        let s_mid = sample_run(run, cum, 0.5 * (x0 + x1));
        let max_clear = (s_mid.y - depth - s_mid.ground).max(0.5);
        // Dramatic parabolic rise from deep down on the valley slopes up to kiss the crown.
        let max_rise = ((x1 - x0) * 0.34).max(0.12);
        let rise = (max_clear * 0.80).clamp(0.12, max_rise).min(3.4);
        let pts: Vec<(Sec, f32)> = (0..=STEPS)
            .map(|k| {
                let u = k as f32 / STEPS as f32;
                let s = sample_run(run, cum, x0 + (x1 - x0) * u);
                let t = 2.0 * u - 1.0; // -1..+1
                let y_arch = s.y - depth - 0.05 - rise * (t * t);
                (s, y_arch)
            })
            .collect();
        // Thrust blocks at arch springings.
        for &(s, ya) in [pts[0], pts[STEPS]].iter() {
            let foot = s.ground.min(ya - 0.15) - 0.15;
            oriented_box(m, s.p, s.d, 0.24, half + 0.10, foot, ya + 0.12, CONCRETE_DARK);
        }
        for k in 0..STEPS {
            let ((sa, ya), (sb, yb)) = (pts[k], pts[k + 1]);
            // Twin heavy steel arch ribs + inner chord flange.
            for sign in [1.0f32, -1.0] {
                let o = sign * rib_o;
                m.beam(at(off(sa.p, sa.d, o), ya), at(off(sb.p, sb.d, o), yb), 0.044, STEEL_ARCH_COL);
                m.beam(at(off(sa.p, sa.d, o), ya - 0.09), at(off(sb.p, sb.d, o), yb - 0.09), 0.024, STEEL_DARK);
                m.beam(at(off(sa.p, sa.d, o), ya - 0.09), at(off(sa.p, sa.d, o), ya), 0.016, STEEL_DARK);
            }
            // Lateral X-bracing between the two arch ribs.
            let la = at(off(sa.p, sa.d, rib_o), ya);
            let ra = at(off(sa.p, sa.d, -rib_o), ya);
            let lb = at(off(sb.p, sb.d, rib_o), yb);
            let rb = at(off(sb.p, sb.d, -rib_o), yb);
            m.beam(la, ra, 0.016, STEEL_DARK);
            if k % 2 == 0 {
                m.beam(la, rb, 0.012, STEEL_DARK);
                m.beam(ra, lb, 0.012, STEEL_DARK);
            }
            // Vertical spandrel columns carrying the deck onto the arch.
            if k > 0 && k < STEPS && (k % 2 == 0 || STEPS <= 12) {
                let top = sa.y - depth;
                if top - ya > 0.10 {
                    for sign in [1.0f32, -1.0] {
                        let q = off(sa.p, sa.d, sign * rib_o);
                        m.beam(at(q, ya), at(q, top), 0.022, STEEL_ARCH_COL);
                    }
                    if top - ya > 0.55 {
                        let y_mid = 0.5 * (ya + top);
                        m.beam(at(off(sa.p, sa.d, rib_o), y_mid), at(off(sa.p, sa.d, -rib_o), y_mid), 0.013, STEEL_DARK);
                    }
                }
            }
        }
    }
}

/// 6. Concrete Viaduct: tapered box-girder soffit, sculpted hammerhead T-piers, concrete parapets.
fn draw_concrete_viaduct(m: &mut Mesh, run: &[Sec], cum: &[f32], span: f32, half: f32) {
    let deck_t = 0.06;
    let box_d = 0.24;
    let bot_w = half * 0.62;
    // Tapered box-girder hull + solid concrete parapet barriers.
    for w in run.windows(2) {
        let (a, c) = (w[0], w[1]);
        // Cantilevered deck lip.
        side_face(m, a, c, half, -deck_t, 0.02, CONCRETE, 1.0);
        side_face(m, a, c, -half, -deck_t, 0.02, CONCRETE, -1.0);
        // Sloped box-girder webs tapering inward from deck lip to bottom soffit.
        for sign in [1.0f32, -1.0] {
            let p0 = off(a.p, a.d, sign * half);
            let p1 = off(c.p, c.d, sign * half);
            let b0 = off(a.p, a.d, sign * bot_w);
            let b1 = off(c.p, c.d, sign * bot_w);
            let inside = at(lerp(a.p, c.p, 0.5), a.y - 0.12);
            m.quad_out(at(b0, a.y - box_d), at(b1, c.y - box_d), at(p1, c.y - deck_t), at(p0, a.y - deck_t), darken(CONCRETE, 0.86), inside);
        }
        // Flat bottom of the box girder.
        flat_strip(m, a, c, -bot_w, bot_w, -box_d, CONCRETE_DARK, false);
        // Concrete jersey parapet barriers with top rail.
        for sign in [1.0f32, -1.0] {
            let o_out = sign * (half + 0.005);
            let o_in = sign * (half - 0.045);
            let (o0, o1) = if o_out < o_in { (o_out, o_in) } else { (o_in, o_out) };
            flat_strip(m, a, c, o0, o1, 0.10, CONCRETE, true);
            side_face(m, a, c, o_out, 0.01, 0.10, CONCRETE, sign);
            side_face(m, a, c, o_in, 0.01, 0.10, darken(CONCRETE, 0.90), -sign);
            m.beam(at(off(a.p, a.d, sign * (half - 0.02)), a.y + 0.135), at(off(c.p, c.d, sign * (half - 0.02)), c.y + 0.135), 0.008, STEEL_LIGHT);
        }
    }
    // Sculpted hammerhead (T-shaped) concrete piers.
    let bays = (span / 3.2).round().max(1.0) as usize;
    for b in 1..bays {
        let x = span * b as f32 / bays as f32;
        let s = sample_run(run, cum, x);
        let top = s.y - box_d;
        let foot = s.ground.min(top - 0.15) - 0.12;
        let cap_h = 0.16f32.min((top - foot) * 0.35);
        // Hammerhead cap beam.
        oriented_box(m, s.p, s.d, 0.18, half * 0.85, top - cap_h, top, CONCRETE);
        // Sleek central concrete column shaft.
        oriented_box(m, s.p, s.d, 0.16, (half * 0.34).max(0.14), foot, top - cap_h, darken(CONCRETE, 0.93));
        // Footing plinth.
        oriented_box(m, s.p, s.d, 0.24, (half * 0.48).max(0.20), foot, (foot + 0.16).min(top - cap_h), CONCRETE_DARK);
    }
}

/// 7. Cable-Stayed: sleek modern box deck, tall twin concrete H/A-pylons, radiating fan of white stay cables.
fn draw_cable_stayed(m: &mut Mesh, run: &[Sec], cum: &[f32], span: f32, half: f32) {
    let depth = 0.16;
    base_deck(m, run, half, depth, STAY_PYLON, STEEL_LIGHT, false);
    // Twin pylons for spans >= 11u, single dramatic central pylon for shorter stayed spans.
    let tower_fracs: &[f32] = if span >= 11.0 { &[0.26, 0.74] } else { &[0.50] };
    let tower_h = (span * if tower_fracs.len() == 2 { 0.21 } else { 0.28 }).clamp(1.25, 4.2);
    let leg_o = half + 0.11;
    let cables_per_side = if span >= 14.0 { 7usize } else { 5usize };
    let fan_reach = if tower_fracs.len() == 2 { span * 0.24 } else { span * 0.44 };

    // End abutments.
    for x in [0.05, span - 0.05] {
        let s = sample_run(run, cum, x);
        let top = s.y - depth;
        let foot = s.ground.min(top - 0.15) - 0.12;
        oriented_box(m, s.p, s.d, 0.22, half + 0.08, foot, top, CONCRETE_DARK);
    }

    for &tf in tower_fracs {
        let tx = span * tf;
        let ts = sample_run(run, cum, tx);
        let deck_y = ts.y;
        let foot = ts.ground.min(deck_y - depth - 0.2) - 0.15;
        let peak_y = deck_y + tower_h;
        let top_o = leg_o * 0.62; // Slight graceful A-frame inward taper above deck.

        // Massive pier footing.
        oriented_box(m, ts.p, ts.d, 0.28, leg_o + 0.16, foot, (foot + 0.30).min(deck_y - depth), CONCRETE_DARK);
        // Cross-beam under deck supporting the box girder.
        oriented_box(m, ts.p, ts.d, 0.18, leg_o + 0.08, deck_y - depth - 0.18, deck_y - depth, STAY_PYLON);

        // Twin pylon legs from footing through deck to peak.
        for sign in [1.0f32, -1.0] {
            let bot_p = off(ts.p, ts.d, sign * leg_o);
            let deck_p = off(ts.p, ts.d, sign * leg_o);
            let top_p = off(ts.p, ts.d, sign * top_o);
            m.beam(at(bot_p, foot), at(deck_p, deck_y), 0.085, CONCRETE);
            m.beam(at(deck_p, deck_y), at(top_p, peak_y), 0.072, STAY_PYLON);
        }
        // Upper cross-struts tying the pylon legs together.
        for frac in [0.58f32, 0.94] {
            let y_bar = deck_y + tower_h * frac;
            let o_bar = leg_o + (top_o - leg_o) * frac;
            m.beam(at(off(ts.p, ts.d, -o_bar), y_bar), at(off(ts.p, ts.d, o_bar), y_bar), 0.052, STAY_PYLON);
        }

        // Fan of stay cables radiating symmetrically forward and backward on both sides.
        for dir_sign in [-1.0f32, 1.0] {
            for c_idx in 1..=cables_per_side {
                let f = c_idx as f32 / cables_per_side as f32;
                let anchor_x = (tx + dir_sign * fan_reach * f).clamp(0.15, (span - 0.15).max(0.15));
                let ds = sample_run(run, cum, anchor_x);
                let pylon_frac = 0.42 + 0.50 * f;
                let py = deck_y + tower_h * pylon_frac;
                let po = leg_o + (top_o - leg_o) * pylon_frac;
                for side in [1.0f32, -1.0] {
                    let top_pt = at(off(ts.p, ts.d, side * po), py);
                    let deck_pt = at(off(ds.p, ds.d, side * (half + 0.02)), ds.y + 0.02);
                    m.beam(top_pt, deck_pt, 0.011, STAY_CABLE);
                }
            }
        }
    }
}

/// 8. Suspension: monumental twin towers, concrete anchorages, sweeping parabolic catenary cables, vertical suspenders.
fn draw_suspension(m: &mut Mesh, run: &[Sec], cum: &[f32], span: f32, half: f32) {
    let depth = 0.18;
    base_deck(m, run, half, depth, STEEL_DARK, STEEL_LIGHT, false);
    // Deck stiffening truss chords along edges.
    for w in run.windows(2) {
        let (a, c) = (w[0], w[1]);
        for sign in [1.0f32, -1.0] {
            let o = sign * (half + 0.02);
            m.beam(at(off(a.p, a.d, o), a.y - depth), at(off(c.p, c.d, o), c.y - depth), 0.016, SUSP_TOWER);
        }
    }
    let tx0 = span * 0.25;
    let tx1 = span * 0.75;
    let ts0 = sample_run(run, cum, tx0);
    let ts1 = sample_run(run, cum, tx1);
    let tower_h = (span * 0.19).clamp(1.45, 4.5);
    let leg_o = half + 0.13;

    // Massive concrete cable anchorages at both ends.
    for x in [0.10, span - 0.10] {
        let s = sample_run(run, cum, x);
        let foot = s.ground.min(s.y - depth - 0.15) - 0.15;
        oriented_box(m, s.p, s.d, 0.34, half + 0.22, foot, s.y + 0.16, CONCRETE);
        oriented_box(m, s.p, s.d, 0.38, half + 0.25, s.y + 0.14, s.y + 0.22, STONE_LIGHT);
    }

    // Twin Art-Deco stepped suspension towers with portal cross-bracing.
    for ts in [ts0, ts1] {
        let deck_y = ts.y;
        let foot = ts.ground.min(deck_y - depth - 0.2) - 0.15;
        let peak_y = deck_y + tower_h;
        let caisson_top = (foot + 0.38).min(deck_y - depth);
        oriented_box(m, ts.p, ts.d, 0.32, leg_o + 0.20, foot, caisson_top, CONCRETE);
        for sign in [1.0f32, -1.0] {
            let p_leg = off(ts.p, ts.d, sign * leg_o);
            m.beam(at(p_leg, caisson_top), at(p_leg, peak_y), 0.088, SUSP_TOWER);
            // Saddle cap at top of each tower leg.
            oriented_box(m, p_leg, ts.d, 0.12, 0.11, peak_y - 0.04, peak_y + 0.07, mix(SUSP_TOWER, STEEL_LIGHT, 0.25));
        }
        // Below-deck & above-deck horizontal portal struts + X-bracing.
        let deck_strut = deck_y - depth - 0.10;
        m.beam(at(off(ts.p, ts.d, -leg_o), deck_strut), at(off(ts.p, ts.d, leg_o), deck_strut), 0.060, SUSP_TOWER);
        let levels = [0.45f32, 0.72, 0.96];
        for &lf in &levels {
            let yl = deck_y + tower_h * lf;
            m.beam(at(off(ts.p, ts.d, -leg_o), yl), at(off(ts.p, ts.d, leg_o), yl), 0.056, SUSP_TOWER);
        }
        // X-bracing between upper tower tiers.
        for pair in levels.windows(2) {
            let y0 = deck_y + tower_h * pair[0];
            let y1 = deck_y + tower_h * pair[1];
            m.beam(at(off(ts.p, ts.d, -leg_o), y0), at(off(ts.p, ts.d, leg_o), y1), 0.022, darken(SUSP_TOWER, 0.85));
            m.beam(at(off(ts.p, ts.d, leg_o), y0), at(off(ts.p, ts.d, -leg_o), y1), 0.022, darken(SUSP_TOWER, 0.85));
        }
    }

    // Sweeping parabolic main catenary cables + vertical suspender ropes!
    let cable_y_at = |x: f32, s_deck_y: f32| -> f32 {
        let s0_top = ts0.y + tower_h;
        let s1_top = ts1.y + tower_h;
        let s_start = sample_run(run, cum, 0.10).y + 0.16;
        let s_end = sample_run(run, cum, span - 0.10).y + 0.16;
        if x <= tx0 {
            let u = ((x - 0.10) / (tx0 - 0.10).max(0.1)).clamp(0.0, 1.0);
            // Graceful concave droop from anchorage up to first tower saddle.
            s_start + (s0_top - s_start) * (u * u * 0.65 + u * 0.35)
        } else if x >= tx1 {
            let u = ((span - 0.10 - x) / (span - 0.10 - tx1).max(0.1)).clamp(0.0, 1.0);
            s_end + (s1_top - s_end) * (u * u * 0.65 + u * 0.35)
        } else {
            // Classic parabolic main-span catenary dipping close to deck at midspan.
            let u = ((x - tx0) / (tx1 - tx0).max(0.1)).clamp(0.0, 1.0);
            let t = 2.0 * u - 1.0; // -1..+1
            let top_lerp = s0_top + (s1_top - s0_top) * u;
            let low_y = s_deck_y + 0.24;
            low_y + (top_lerp - low_y) * (t * t)
        }
    };

    let segs = ((span / 0.55).ceil() as usize).max(16);
    let mut prev: Option<(Sec, f32)> = None;
    for k in 0..=segs {
        let x = 0.10 + (span - 0.20) * k as f32 / segs as f32;
        let s = sample_run(run, cum, x);
        let cy = cable_y_at(x, s.y);
        if let Some((ps, pcy)) = prev {
            for sign in [1.0f32, -1.0] {
                let o = sign * leg_o;
                m.beam(at(off(ps.p, ps.d, o), pcy), at(off(s.p, s.d, o), cy), 0.028, SUSP_CABLE);
            }
        }
        // Vertical suspender hangers every step clear of the towers & ends.
        let near_tower = (x - tx0).abs() < 0.28 || (x - tx1).abs() < 0.28;
        if k > 0 && k < segs && !near_tower && cy > s.y + 0.12 {
            for sign in [1.0f32, -1.0] {
                let top_p = off(s.p, s.d, sign * leg_o);
                let bot_p = off(s.p, s.d, sign * (half + 0.02));
                m.beam(at(bot_p, s.y + 0.02), at(top_p, cy), 0.008, SUSP_CABLE);
            }
        }
        prev = Some((s, cy));
    }
}

/// Era-styled tunnel portal at `(p, into_hill, y)`: dressed stone masonry arch
/// before 1930, architectural reinforced concrete from 1930+, with flared wing
/// retaining walls, keystone cornice, and pitch-black recessed interior bore.
fn tunnel_portal(m: &mut Mesh, p: P, into_hill: P, y: f32, half: f32, way: Way, built: i32) {
    let dir = norm(into_hill);
    let l = left(dir);
    let modern = built >= 1930;
    let wall_col = if modern { CONCRETE } else { STONE };
    let trim_col = if modern { darken(CONCRETE, 1.06) } else { STONE_LIGHT };
    let dark_col = if modern { CONCRETE_DARK } else { STONE_DARK };

    let bore_w = half + 0.08;
    let bore_h = if way == Way::Rail { 0.48 } else { 0.38 };
    let outer_w = bore_w + 0.32;
    let top_y = y + bore_h + 0.24;
    let foot = y - 0.10;
    let face_front = add(p, mul(dir, -0.18));
    let face_back = add(p, mul(dir, 0.34));
    let mid_p = lerp(face_front, face_back, 0.5);

    // Left and right portal piers flanking the opening.
    for sign in [1.0f32, -1.0] {
        let pier_c = add(mid_p, mul(l, sign * 0.5 * (bore_w + outer_w)));
        let pier_hw = 0.5 * (outer_w - bore_w);
        oriented_box(m, pier_c, dir, 0.26, pier_hw, foot, top_y, wall_col);
    }
    // Overhead headwall lintel block above the arch crown.
    oriented_box(m, mid_p, dir, 0.26, outer_w, y + bore_h - 0.02, top_y, wall_col);
    // Projecting cornice cap across the top of the portal.
    oriented_box(m, add(mid_p, mul(dir, -0.02)), dir, 0.30, outer_w + 0.06, top_y, top_y + 0.07, trim_col);

    // Arched portal corners (spandrel haunches) & keystone at crown.
    let arch_r = (bore_w * 0.42).min(bore_h * 0.42);
    for sign in [1.0f32, -1.0] {
        let haunch_c = add(mid_p, mul(l, sign * (bore_w - arch_r * 0.35)));
        oriented_box(m, haunch_c, dir, 0.26, arch_r * 0.42, y + bore_h - arch_r * 0.55, y + bore_h, dark_col);
    }
    // Keystone block centered above the bore.
    oriented_box(m, add(face_front, mul(dir, 0.02)), dir, 0.08, 0.11, y + bore_h - 0.05, y + bore_h + 0.12, trim_col);

    // Flared angled wing retaining walls jutting outward to hold back the hillside.
    for sign in [1.0f32, -1.0] {
        let w0 = add(face_front, mul(l, sign * (outer_w - 0.04)));
        let w1 = add(add(face_front, mul(dir, -0.55)), mul(l, sign * (outer_w + 0.28)));
        let w_dir = norm(sub(w1, w0));
        let w_out = mul(left(w_dir), sign);
        let thick = 0.08;
        let t0 = top_y - 0.08;
        let t1 = y + 0.12;
        let b0 = add(w0, mul(w_out, thick));
        let b1 = add(w1, mul(w_out, thick));
        let mid = at(lerp(lerp(w0, w1, 0.5), lerp(b0, b1, 0.5), 0.5), 0.5 * (foot + t1));
        m.quad_out(at(w0, foot), at(w1, foot), at(w1, t1), at(w0, t0), wall_col, mid);
        m.quad_out(at(b0, foot), at(b1, foot), at(b1, t1), at(b0, t0), dark_col, mid);
        m.quad_out(at(w0, t0), at(w1, t1), at(b1, t1), at(b0, t0), trim_col, at(mid_p, foot - 1.0));
        m.quad_out(at(w1, foot), at(b1, foot), at(b1, t1), at(w1, t1), dark_col, mid);
    }

    // Recessed pitch-black interior tunnel tube so the mouth reads as a deep dark bore.
    let bore_start = add(face_front, mul(dir, 0.04));
    let bore_end = add(face_front, mul(dir, 0.58));
    let ceiling_y = y + bore_h - 0.02;
    let floor_y = y + 0.004;
    let bl0 = add(bore_start, mul(l, bore_w));
    let br0 = add(bore_start, mul(l, -bore_w));
    let bl1 = add(bore_end, mul(l, bore_w));
    let br1 = add(bore_end, mul(l, -bore_w));
    // Dark backplate facing out of the tunnel toward `-dir`.
    let out_ref = at(add(bore_start, mul(dir, -1.0)), 0.5 * (floor_y + ceiling_y));
    m.quad_out(at(bl1, floor_y), at(br1, floor_y), at(br1, ceiling_y), at(bl1, ceiling_y), TUNNEL_VOID, at(add(bore_end, mul(dir, 1.0)), 0.5 * (floor_y + ceiling_y)));
    // Dark inner walls & ceiling facing inward toward tunnel center.
    let in_ref = at(lerp(bore_start, bore_end, 0.5), 0.5 * (floor_y + ceiling_y));
    m.quad_out(at(bl0, floor_y), at(bl1, floor_y), at(bl1, ceiling_y), at(bl0, ceiling_y), TUNNEL_VOID, at(add(bl0, mul(l, 0.5)), 0.5 * (floor_y + ceiling_y)));
    m.quad_out(at(br0, floor_y), at(br1, floor_y), at(br1, ceiling_y), at(br0, ceiling_y), TUNNEL_VOID, at(add(br0, mul(l, -0.5)), 0.5 * (floor_y + ceiling_y)));
    m.quad_out(at(bl0, ceiling_y), at(br0, ceiling_y), at(br1, ceiling_y), at(bl1, ceiling_y), TUNNEL_VOID, at(lerp(bore_start, bore_end, 0.5), ceiling_y + 1.0));
    let _ = (out_ref, in_ref);
}
