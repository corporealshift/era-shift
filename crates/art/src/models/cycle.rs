//! People on bicycles, two looks an era (`Model::Cyclist(look *
//! CYCLE_FRAMES + frame)`, `look / 2` the era as for walkers): the safety
//! bicycle's gentleman in a cap and a lady in a long skirt on a
//! step-through; a delivery boy with a basket and a worker in overalls; a
//! child and a woman in a cardigan; a racer on drop bars and a woman on a
//! town bike; a commuter in a high-visibility jacket and helmet, and a
//! road cyclist in lycra. Each faces +Z with its wheels on y = 0, a
//! little over a walker's height, the cranks at one of `CYCLE_FRAMES`
//! turns and the legs reaching the pedals.

use super::*;

pub const CYCLE_LOOKS: u8 = 10;
pub const CYCLE_FRAMES: u8 = 4;
/// How far a bicycle goes in one turn of the cranks.
pub const CYCLE_STEP: f32 = 0.11;

/// (jersey or coat, legs, bike frame, hat: 0 none, 1 flat cap, 2 boater,
/// 3 helmet; hat colour, step-through frame, long skirt, leaning over drop
/// bars, small, basket or backpack: 0, 1 basket, 2 backpack).
type Look = (Rgba, Rgba, Rgba, u8, Rgba, bool, bool, bool, bool, u8);

fn look_of(look: u8) -> Look {
    let c = |r: f32, g: f32, b: f32| rgb(r, g, b);
    let black = with([0.08, 0.08, 0.09, 1.0], mat::PAINT);
    match look {
        0 => (c(0.42, 0.32, 0.22), c(0.30, 0.30, 0.32), black, 1, c(0.30, 0.27, 0.24), false, false, false, false, 0),
        1 => (c(0.90, 0.88, 0.84), c(0.18, 0.20, 0.32), with([0.16, 0.26, 0.20, 1.0], mat::PAINT), 2, c(0.86, 0.76, 0.50), true, true, false, false, 0),
        2 => (c(0.20, 0.25, 0.45), c(0.40, 0.40, 0.42), black, 1, c(0.28, 0.27, 0.26), false, false, false, false, 1),
        3 => (c(0.25, 0.35, 0.55), c(0.25, 0.35, 0.55), black, 1, c(0.36, 0.30, 0.24), false, false, false, false, 0),
        4 => (c(0.82, 0.18, 0.16), c(0.22, 0.30, 0.48), with([0.72, 0.14, 0.12, 1.0], mat::PAINT), 0, c(0.0, 0.0, 0.0), false, false, false, true, 0),
        5 => (c(0.86, 0.56, 0.62), c(0.45, 0.45, 0.47), with([0.56, 0.72, 0.84, 1.0], mat::PAINT), 0, c(0.0, 0.0, 0.0), true, false, false, false, 1),
        6 => (c(0.90, 0.50, 0.12), c(0.10, 0.10, 0.11), with([0.92, 0.80, 0.16, 1.0], mat::PAINT), 0, c(0.0, 0.0, 0.0), false, false, true, false, 0),
        7 => (c(0.50, 0.30, 0.60), c(0.86, 0.80, 0.68), with([0.40, 0.26, 0.16, 1.0], mat::PAINT), 0, c(0.0, 0.0, 0.0), true, false, false, false, 1),
        8 => (c(0.86, 0.92, 0.18), c(0.16, 0.17, 0.20), with([0.50, 0.52, 0.55, 1.0], mat::METAL), 3, c(0.94, 0.94, 0.92), false, false, false, false, 2),
        _ => (c(0.20, 0.40, 0.78), c(0.08, 0.08, 0.09), black, 3, c(0.82, 0.16, 0.14), false, false, true, false, 0),
    }
}

/// A wheel at z: a thin rim, a hub and a few spokes, axle across x.
fn bike_wheel(m: &mut Mesh, z: f32, r: f32) {
    let tyre = with([0.07, 0.07, 0.07, 1.0], mat::PAINT);
    let spoke = with([0.70, 0.70, 0.70, 1.0], mat::METAL);
    let at = |a: f32, rr: f32| [0.0, r + rr * a.sin(), z + rr * a.cos()];
    let n = 12;
    for k in 0..n {
        let (a0, a1) = (k as f32 / n as f32 * std::f32::consts::TAU, (k + 1) as f32 / n as f32 * std::f32::consts::TAU);
        m.beam(at(a0, r * 0.94), at(a1, r * 0.94), 0.0016, tyre);
    }
    for k in 0..4 {
        let a = k as f32 / 4.0 * std::f32::consts::PI;
        m.beam(at(a, -r * 0.85), at(a, r * 0.85), 0.0004, spoke);
    }
}

/// The knee for a leg from hip to foot (thigh l1, shin l2), bent forward.
fn knee(hip: V3, foot: V3, l1: f32, l2: f32) -> V3 {
    let (dz, dy) = (foot[2] - hip[2], foot[1] - hip[1]);
    let d = (dz * dz + dy * dy).sqrt().clamp(1e-4, l1 + l2 - 1e-4);
    let a = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
    let h = (l1 * l1 - a * a).max(0.0).sqrt();
    let (uz, uy) = (dz / d, dy / d);
    // The perpendicular that points forward (+z).
    let (pz, py) = if -uy >= 0.0 { (-uy, uz) } else { (uy, -uz) };
    [0.5 * (hip[0] + foot[0]), hip[1] + uy * a + py * h, hip[2] + uz * a + pz * h]
}

pub(super) fn cyclist(m: &mut Mesh, look: u8, frame: u8) {
    use std::f32::consts::{PI, TAU};
    let start = m.positions.len();
    let (top, legs_c, frame_c, hat, hat_c, step, skirt, drops, small, carry) = look_of(look);
    const SKINS: [Rgba; 4] = [[0.87, 0.70, 0.58, 1.0], [0.74, 0.55, 0.41, 1.0], [0.54, 0.37, 0.26, 1.0], [0.36, 0.25, 0.18, 1.0]];
    let skin = SKINS[(look as usize * 3 + 2) % 4];
    let hair = [[0.24, 0.16, 0.10, 1.0], [0.08, 0.07, 0.07, 1.0], [0.72, 0.58, 0.32, 1.0], [0.45, 0.20, 0.10, 1.0]][(look as usize * 5 + 1) % 4];
    let shoes = rgb(0.10, 0.09, 0.09);
    let chrome = with([0.75, 0.75, 0.74, 1.0], mat::METAL);
    let r = 0.019;
    let (rear, front) = (-0.033, 0.035);
    let bb = [0.0, 0.02, -0.002];
    let seat = [0.0, 0.049, -0.012];
    let head_top = [0.0, 0.052, 0.026];
    let head_low = [0.0, 0.043, 0.029];
    bike_wheel(m, rear, r);
    bike_wheel(m, front, r);
    let t = 0.0014;
    let hub_r = [0.0, r, rear];
    m.beam(seat, bb, t, frame_c);
    m.beam(bb, hub_r, t, frame_c);
    m.beam(seat, hub_r, t * 0.8, frame_c);
    if step {
        m.beam([0.0, 0.047, 0.027], bb, t, frame_c);
        m.beam([0.0, 0.035, 0.012], [0.0, 0.026, 0.004], t, frame_c);
    } else {
        m.beam(seat, head_top, t, frame_c);
        m.beam(head_low, bb, t, frame_c);
    }
    m.beam(head_top, head_low, t * 1.2, frame_c);
    m.beam(head_low, [0.0, r, front], t, frame_c); // fork
    m.beam(seat, [0.0, 0.054, -0.014], 0.001, chrome); // seat post
    m.block([-0.003, 0.054, -0.021], [0.003, 0.0565, -0.008], rgb(0.12, 0.10, 0.09)); // saddle
    // Bars: drops low and forward, the rest up and back to the rider.
    let (bar_y, bar_z) = if drops { (0.053, 0.03) } else { (0.06, 0.022) };
    m.beam(head_top, [0.0, bar_y, bar_z], 0.0011, chrome);
    m.beam([-0.011, bar_y, bar_z], [0.011, bar_y, bar_z], 0.0011, chrome);
    if carry == 1 {
        // A wicker basket on the front, a parcel in it.
        m.block([-0.008, 0.044, 0.031], [0.008, 0.056, 0.046], with([0.62, 0.48, 0.28, 1.0], mat::PLANKS));
        m.block([-0.005, 0.054, 0.034], [0.005, 0.06, 0.043], rgb(0.70, 0.62, 0.48));
    }
    // Cranks and pedals at this frame's turn.
    let th = frame as f32 / CYCLE_FRAMES as f32 * TAU;
    let crank = 0.0085;
    let mut feet = [[0.0; 3]; 2];
    for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let a = th + if side > 0.0 { PI } else { 0.0 };
        let p = [side * 0.006, bb[1] - crank * a.cos(), bb[2] + crank * a.sin()];
        m.beam([side * 0.004, bb[1], bb[2]], p, 0.0009, chrome);
        m.block([p[0] - 0.003, p[1] - 0.001, p[2] - 0.003], [p[0] + 0.003, p[1] + 0.001, p[2] + 0.003], rgb(0.10, 0.10, 0.10));
        feet[i] = p;
    }
    // The rider: legs to the pedals, a body leaning to the bars.
    let hip_y = 0.054;
    let (l1, l2) = (0.024, 0.023);
    for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let hip = [side * 0.0055, hip_y, -0.013];
        let foot = [feet[i][0], feet[i][1] + 0.003, feet[i][2]];
        let k = knee(hip, foot, l1, l2);
        let (thigh, shin) = if skirt { (legs_c, legs_c) } else if matches!(look, 6 | 9) { (legs_c, skin) } else { (legs_c, legs_c) };
        m.beam(hip, k, 0.0042, thigh);
        m.beam(k, foot, 0.0035, shin);
        m.block([foot[0] - 0.0033, foot[1] - 0.002, foot[2] - 0.004], [foot[0] + 0.0033, foot[1] + 0.0025, foot[2] + 0.006], shoes);
    }
    if skirt {
        // The skirt draped over the saddle and knees.
        m.block([-0.012, hip_y - 0.012, -0.022], [0.012, hip_y + 0.004, 0.006], legs_c);
    } else {
        m.block([-0.0098, hip_y - 0.004, -0.019], [0.0098, hip_y + 0.004, -0.007], legs_c);
    }
    let shoulder = if drops { [0.0, 0.079, 0.012] } else { [0.0, 0.085, -0.002] };
    let (sw, ww) = (0.0112, 0.0088);
    taper(m, [0.0, hip_y, -0.013], [ww, 0.0064], shoulder, [sw, 0.0068], top);
    if carry == 2 {
        let b = add(shoulder, [0.0, -0.012, -0.008]);
        m.block([b[0] - 0.0085, b[1] - 0.011, b[2] - 0.004], [b[0] + 0.0085, b[1] + 0.008, b[2] + 0.003], rgb(0.10, 0.10, 0.12));
    }
    for side in [-1.0f32, 1.0] {
        let s0 = [side * (sw + 0.0008), shoulder[1] - 0.0025, shoulder[2]];
        let grip = [side * 0.0105, bar_y + 0.002, bar_z - 0.002];
        let mid = scale(add(s0, grip), 0.5);
        let elbow = [mid[0] + side * 0.003, mid[1] - 0.003, mid[2] - 0.002];
        m.beam(s0, elbow, 0.0032, top);
        m.beam(elbow, grip, 0.0028, if matches!(look, 4 | 6 | 9) { skin } else { top });
        ball(m, grip, [0.0026, 0.0028, 0.0026], skin);
        ball(m, s0, [0.0035, 0.0035, 0.0035], top);
    }
    let neck_top = add(shoulder, [0.0, 0.006, if drops { 0.004 } else { 0.001 }]);
    m.beam(shoulder, neck_top, 0.0027, skin);
    let head = add(neck_top, [0.0, 0.0055, 0.0008]);
    ball(m, head, [0.0066, 0.0077, 0.0071], skin);
    ball(m, add(head, [0.0, 0.0022, -0.0024]), [0.0071, 0.0070, 0.0066], hair);
    if look == 1 || look == 5 || look == 7 {
        // Long hair, or up in a bun before the twenties.
        if look == 1 {
            ball(m, add(head, [0.0, 0.004, -0.007]), [0.0038, 0.0038, 0.0038], hair);
        } else {
            m.block(add(head, [-0.0068, -0.010, -0.0072]), add(head, [0.0068, 0.003, -0.0015]), hair);
        }
    }
    let crown = head[1] + 0.0066;
    match hat {
        1 => {
            ball(m, [head[0], crown - 0.001, head[2] + 0.001], [0.0075, 0.0028, 0.0081], hat_c);
            m.block([head[0] - 0.0055, crown - 0.0022, head[2] + 0.005], [head[0] + 0.0055, crown - 0.001, head[2] + 0.0102], hat_c);
        }
        2 => {
            m.cylinder(head[0], head[2], crown - 0.0005, crown + 0.0004, 0.0108, 8, hat_c, hat_c);
            m.cylinder(head[0], head[2], crown, crown + 0.0032, 0.0068, 8, darken(hat_c, 0.7), hat_c);
        }
        3 => {
            ball(m, add(head, [0.0, 0.0034, -0.0008]), [0.0079, 0.0062, 0.0088], hat_c);
        }
        _ => {}
    }
    if small {
        for v in &mut m.positions[start..] {
            *v = scale(*v, 0.8);
        }
    }
}
