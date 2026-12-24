//! People at play and at rest in the parks (`Model::Player`), and what
//! they play with, their dogs, the ducks and the pigeons (`Model::Toy`).
//! `crate::play` puts them where they go.

use super::*;

/// Sitting: on a bench or a swing (its seat `SEAT` up), or on the ground.
pub const SIT: u8 = 0;
pub const GROUND: u8 = 1;
/// Knees bent, hands out: to catch, to field, at a horn or a flower bed.
pub const READY: u8 = 2;
/// The right arm back to throw, or up: to hold a kite, to shoot.
pub const THROW: u8 = 3;
pub const REACH: u8 = 6;
/// The bat over the shoulder, and swung round (the pitcher off to -X).
pub const BAT: u8 = 4;
pub const SWUNG: u8 = 5;
/// Rowing, forward and back; swimming, one arm and the other.
pub const ROW: u8 = 7;
pub const SWIM: u8 = 9;
pub const RACKET: u8 = 11;
/// Arms out: on skates or a skateboard.
pub const BALANCE: u8 = 12;
pub const STAND: u8 = 13;
pub const POSES: u8 = 14;
/// How high a bench's seat is over the feet of who sits on it.
pub const SEAT: f32 = 0.028;

/// A pose for its hips, knees and ankles, shoulders, elbows and wrists.
fn posed(pose: u8) -> Pose {
    let [_, _, u1, u2] = LIMBS;
    let both = |a: V3, b: V3| [([-a[0], a[1], a[2]], [-b[0], b[1], b[2]]), (a, b)];
    let standing = both([0.0055, 0.026, 0.0], [0.0055, 0.003, 0.0]);
    let hanging = both([0.0137, SHOULDER - 0.0025 - u1, 0.0], [0.0145, SHOULDER - 0.0025 - u1 - u2, 0.002]);
    let up = [0.0, HIP, 0.0];
    let shoulders = [0.0, SHOULDER, 0.0];
    match pose {
        SIT => Pose {
            hip: [0.0, SEAT + 0.004, 0.0],
            legs: both([0.0062, SEAT + 0.003, 0.0235], [0.0062, 0.008, 0.026]),
            shoulders: [0.0, SEAT + 0.036, -0.003],
            arms: both([0.0145, SEAT + 0.018, 0.003], [0.009, SEAT + 0.010, 0.016]),
            stands: false,
        },
        GROUND => Pose {
            hip: [0.0, 0.006, 0.0],
            legs: both([0.0075, 0.017, 0.020], [0.0075, 0.004, 0.038]),
            shoulders: [0.0, 0.038, -0.007],
            arms: both([0.0155, 0.021, -0.012], [0.0165, 0.005, -0.018]),
            stands: false,
        },
        READY => Pose {
            hip: [0.0, 0.042, -0.006],
            legs: both([0.0095, 0.024, 0.010], [0.0105, 0.003, -0.001]),
            shoulders: [0.0, 0.071, 0.009],
            arms: both([0.0150, 0.057, 0.018], [0.0070, 0.055, 0.031]),
            stands: true,
        },
        THROW => Pose {
            hip: [0.0, 0.047, 0.0],
            legs: [([-0.0060, 0.026, 0.011], [-0.0060, 0.003, 0.018]), ([0.0070, 0.024, -0.004], [0.0080, 0.004, -0.018])],
            shoulders: [0.0, 0.080, -0.003],
            arms: [([-0.0150, 0.078, 0.013], [-0.0120, 0.085, 0.027]), ([0.0200, 0.086, -0.013], [0.0210, 0.100, -0.018])],
            stands: true,
        },
        BAT => Pose {
            hip: [0.0, 0.045, 0.0],
            legs: both([0.0120, 0.024, 0.006], [0.0150, 0.003, 0.0]),
            shoulders: [0.002, 0.078, 0.003],
            arms: [([-0.0050, 0.070, 0.015], [0.0110, 0.076, 0.012]), ([0.0210, 0.068, 0.002], [0.0130, 0.080, 0.012])],
            stands: true,
        },
        SWUNG => Pose {
            hip: [0.0, 0.044, 0.0],
            legs: both([0.0125, 0.023, 0.006], [0.0170, 0.003, 0.0]),
            shoulders: [-0.002, 0.077, 0.004],
            arms: [([-0.0180, 0.066, 0.010], [-0.0140, 0.062, 0.024]), ([0.0070, 0.066, 0.017], [-0.0090, 0.062, 0.026])],
            stands: true,
        },
        STAND => Pose { hip: up, legs: standing, shoulders, arms: hanging, stands: true },
        REACH => Pose { hip: up, legs: standing, shoulders, arms: [hanging[0], ([0.0150, 0.096, 0.003], [0.0130, 0.110, 0.008])], stands: true },
        ROW | 8 => {
            let back = pose == 8;
            let (z, w) = if back { (-0.013, 0.010) } else { (0.012, 0.036) };
            Pose {
                hip: [0.0, SEAT + 0.004, 0.0],
                legs: both([0.0062, SEAT + 0.010, 0.019], [0.0062, SEAT - 0.010, 0.030]),
                shoulders: [0.0, SEAT + 0.034, z],
                arms: both([0.0170, SEAT + 0.022, 0.5 * (z + w) - 0.002], [0.0130, SEAT + 0.018, w]),
                stands: false,
            }
        }
        SWIM | 10 => {
            // Along the water, the head and an arm out of it.
            let over = if pose == SWIM { 1 } else { 0 };
            let mut arms = both([0.0150, 0.002, 0.030], [0.0140, -0.004, 0.018]);
            let side = if over == 1 { 1.0 } else { -1.0 };
            arms[over] = ([side * 0.0160, 0.014, 0.042], [side * 0.0110, 0.006, 0.055]);
            Pose { hip: [0.0, 0.001, 0.0], legs: both([0.0055, 0.001, -0.023], [0.0060, 0.002, -0.044]), shoulders: [0.0, 0.004, 0.030], arms, stands: false }
        }
        RACKET => Pose {
            hip: [0.0, 0.045, 0.0],
            legs: both([0.0095, 0.025, 0.007], [0.0120, 0.003, 0.0]),
            shoulders: [0.0, 0.078, 0.004],
            arms: [([-0.0160, 0.066, 0.008], [-0.0130, 0.062, 0.021]), ([0.0220, 0.069, 0.006], [0.0300, 0.066, 0.018])],
            stands: true,
        },
        _ => Pose {
            hip: [0.0, 0.045, 0.0],
            legs: both([0.0080, 0.025, 0.008], [0.0085, 0.003, 0.0]),
            shoulders: [0.0, 0.077, 0.005],
            arms: both([0.0250, 0.070, 0.004], [0.0380, 0.067, 0.006]),
            stands: true,
        },
    }
}

pub(super) fn player(m: &mut Mesh, look: u8, pose: u8) {
    person(m, look, &posed(pose));
    // What's in their hands.
    let k = if ped_small(look) { 0.74 } else { 1.0 };
    let v = |x: f32, y: f32, z: f32| [k * x, k * y, k * z];
    let ash = with([0.74, 0.56, 0.34, 1.0], mat::PLANKS);
    match pose {
        BAT => {
            m.beam(v(0.012, 0.076, 0.012), v(0.017, 0.094, 0.004), 0.0014 * k, ash);
            m.beam(v(0.017, 0.094, 0.004), v(0.024, 0.120, -0.008), 0.0026 * k, ash);
        }
        SWUNG => {
            m.beam(v(-0.011, 0.062, 0.025), v(-0.026, 0.062, 0.036), 0.0014 * k, ash);
            m.beam(v(-0.026, 0.062, 0.036), v(-0.050, 0.063, 0.048), 0.0026 * k, ash);
        }
        RACKET => {
            m.beam(v(0.030, 0.066, 0.018), v(0.036, 0.072, 0.030), 0.0012 * k, ash);
            m.block(v(0.030, 0.071, 0.029), v(0.048, 0.092, 0.031), with([0.88, 0.86, 0.78, 1.0], mat::PAINT));
        }
        _ => {}
    }
}

/// Things: a ball, a big one (tinted), a flying disc, a kite, a rowing
/// boat (its oars at four points of the stroke), a duck, a pigeon (and
/// pecking), a dog (four strides), a snowman, a picnic, a skateboard, and
/// a swing's seat on its chains (hung from y = 0).
pub const BALL: u8 = 0;
pub const BIG_BALL: u8 = 1;
pub const DISC: u8 = 2;
pub const KITE: u8 = 3;
pub const BOAT: u8 = 4;
pub const DUCK: u8 = 8;
pub const PIGEON: u8 = 9;
pub const PECKING: u8 = 10;
pub const DOG: u8 = 11;
pub const SNOWMAN: u8 = 15;
pub const PICNIC: u8 = 16;
pub const BOARD: u8 = 17;
pub const SWING: u8 = 18;
pub const TOYS: u8 = 19;
/// How long a swing's chains are.
pub const CHAINS: f32 = 0.09;

pub(super) fn toy(m: &mut Mesh, k: u8) {
    let white = with([0.95, 0.95, 0.92, 1.0], mat::PAINT);
    let red = with([0.82, 0.18, 0.15, 1.0], mat::PAINT);
    match k {
        BALL => ball(m, [0.0; 3], [0.0042; 3], white),
        BIG_BALL => ball(m, [0.0; 3], [0.0075; 3], white),
        DISC => m.cylinder(0.0, 0.0, -0.001, 0.0015, 0.0085, 10, with([0.95, 0.35, 0.15, 1.0], mat::PAINT), with([0.98, 0.55, 0.25, 1.0], mat::PAINT)),
        KITE => {
            // A diamond of paper, its tail in bows.
            let (t, r, b, l) = ([0.0, 0.045, 0.0], [0.030, 0.012, 0.0], [0.0, -0.040, 0.0], [-0.030, 0.012, 0.0]);
            let mid = [0.0, 0.012, 0.0];
            let yellow = with([0.97, 0.78, 0.15, 1.0], mat::PAINT);
            for z in [0.02f32, -0.02] {
                let from = [0.0, 0.0, z];
                m.tri_out(mid, t, r, red, from);
                m.tri_out(mid, r, b, yellow, from);
                m.tri_out(mid, b, l, red, from);
                m.tri_out(mid, l, t, yellow, from);
            }
            let mut p = b;
            for j in 0..5 {
                let q = [0.012 * if j % 2 == 0 { 1.0 } else { -1.0 }, p[1] - 0.018, 0.0];
                m.beam(p, q, 0.0012, white);
                m.block(add(q, [-0.006, -0.002, -0.001]), add(q, [0.006, 0.002, 0.001]), if j % 2 == 0 { red } else { yellow });
                p = q;
            }
        }
        BOAT..=7 => {
            let (wood, inside) = (with([0.90, 0.90, 0.86, 1.0], mat::PAINT), with([0.55, 0.38, 0.22, 1.0], mat::PLANKS));
            // The hull: ribs from stern to bow, half width and depth.
            let ribs = [(-0.085f32, 0.024f32), (-0.045, 0.033), (0.0, 0.036), (0.045, 0.029), (0.075, 0.015), (0.095, 0.001)];
            let (lo, hi) = (-0.008, 0.018);
            for w in ribs.windows(2) {
                let ((z0, r0), (z1, r1)) = (w[0], w[1]);
                let c = [0.0, 0.0, 0.5 * (z0 + z1)];
                for s in [-1.0f32, 1.0] {
                    m.quad_out([s * 0.7 * r0, lo, z0], [s * 0.7 * r1, lo, z1], [s * r1, hi, z1], [s * r0, hi, z0], wood, c);
                    // Its inside faces in.
                    m.quad_out([s * 0.68 * r0, lo + 0.003, z0], [s * 0.68 * r1, lo + 0.003, z1], [s * 0.96 * r1, hi, z1], [s * 0.96 * r0, hi, z0], inside, [s * 0.2, 0.01, c[2]]);
                }
                m.quad_out([-0.7 * r0, 0.004, z0], [0.7 * r0, 0.004, z0], [0.7 * r1, 0.004, z1], [-0.7 * r1, 0.004, z1], inside, [0.0, -0.1, c[2]]);
            }
            m.quad_out([-0.017, lo, -0.085], [0.017, lo, -0.085], [0.024, hi, -0.085], [-0.024, hi, -0.085], wood, [0.0, 0.0, 0.0]);
            for z in [-0.058f32, 0.0, 0.05] {
                m.block([-0.030, 0.011, z - 0.007], [0.030, 0.014, z + 0.007], inside);
            }
            // The rower faces the stern: the blades go forward out of the
            // water and back through it.
            let a = (k - BOAT) as f32 / 4.0 * std::f32::consts::TAU;
            let (sweep, dip) = (0.035 * a.cos(), if a.sin() > 0.3 { -0.004 } else { 0.012 });
            for s in [-1.0f32, 1.0] {
                let (grip, lock, blade) = ([s * 0.011, 0.028, -0.025 - 0.4 * sweep], [s * 0.034, 0.021, -0.012], [s * 0.088, dip, -0.012 + sweep]);
                m.beam(grip, lock, 0.0014, inside);
                m.beam(lock, blade, 0.0014, inside);
                m.block(add(blade, [-0.008, -0.002, -0.0035]), add(blade, [0.008, 0.002, 0.0035]), wood);
            }
        }
        DUCK => {
            let (body, head) = (with([0.52, 0.44, 0.34, 1.0], mat::PLAIN), with([0.10, 0.34, 0.20, 1.0], mat::PLAIN));
            ball(m, [0.0, 0.004, 0.0], [0.0060, 0.0052, 0.0100], body);
            ball(m, [0.0, 0.007, -0.009], [0.0030, 0.0022, 0.0040], darken(body, 0.7));
            m.beam([0.0, 0.006, 0.007], [0.0, 0.012, 0.0085], 0.0018, white);
            ball(m, [0.0, 0.0140, 0.0092], [0.0030, 0.0032, 0.0034], head);
            m.block([-0.0013, 0.0128, 0.0118], [0.0013, 0.0140, 0.0160], with([0.90, 0.66, 0.16, 1.0], mat::PLAIN));
        }
        PIGEON | PECKING => {
            let (body, neck) = (with([0.56, 0.58, 0.63, 1.0], mat::PLAIN), with([0.26, 0.38, 0.38, 1.0], mat::PLAIN));
            ball(m, [0.0, 0.0075, 0.0], [0.0040, 0.0040, 0.0068], body);
            m.block([-0.0022, 0.0066, -0.0120], [0.0022, 0.0080, -0.0050], darken(body, 0.6));
            for x in [-0.0015f32, 0.0015] {
                m.beam([x, 0.0, 0.0008], [x, 0.0045, 0.0], 0.0005, red);
            }
            let head = if k == PIGEON { [0.0, 0.0145, 0.0065] } else { [0.0, 0.0030, 0.0100] };
            m.beam([0.0, 0.0085, 0.0045], head, 0.0016, neck);
            ball(m, head, [0.0021, 0.0021, 0.0024], body);
        }
        DOG..=14 => {
            use std::f32::consts::{PI, TAU};
            let (coat, dark) = (with([0.72, 0.52, 0.30, 1.0], mat::PLAIN), with([0.22, 0.16, 0.12, 1.0], mat::PLAIN));
            let p = (k - DOG) as f32 / 4.0 * TAU;
            m.block([-0.0062, 0.0170, -0.0170], [0.0062, 0.0275, 0.0150], coat);
            for (x, z, o) in [(-0.0042, 0.0115, 0.0), (0.0042, 0.0115, PI), (-0.0042, -0.0135, PI), (0.0042, -0.0135, 0.0)] {
                let s = 0.007 * (p + o).sin();
                let lift = 0.003 * (p + o).cos().max(0.0);
                m.beam([x, 0.0185, z], [x, 0.0015 + lift, z + s], 0.0021, coat);
            }
            m.beam([0.0, 0.0250, 0.0130], [0.0, 0.0325, 0.0190], 0.0040, coat);
            m.block([-0.0048, 0.0300, 0.0165], [0.0048, 0.0390, 0.0255], coat);
            m.block([-0.0028, 0.0305, 0.0255], [0.0028, 0.0350, 0.0325], dark);
            for x in [-0.0052f32, 0.0052] {
                m.block([x - 0.0012, 0.0320, 0.0170], [x + 0.0012, 0.0390, 0.0215], dark);
            }
            m.beam([0.0, 0.0265, -0.0165], [0.0025 * p.sin(), 0.0370, -0.0250], 0.0016, coat);
        }
        SNOWMAN => {
            let snow = with([0.90, 0.93, 0.98, 1.0], mat::PLAIN);
            for (y, r) in [(0.018, 0.022), (0.047, 0.016), (0.071, 0.011)] {
                ball(m, [0.0, y, 0.0], [r, r * 0.95, r], snow);
            }
            let coal = with([0.06, 0.06, 0.07, 1.0], mat::PLAIN);
            for (x, y, z) in [(-0.004, 0.074, 0.0100), (0.004, 0.074, 0.0100), (0.0, 0.052, 0.0155), (0.0, 0.045, 0.0158)] {
                ball(m, [x, y, z], [0.0014; 3], coal);
            }
            m.beam([0.0, 0.0705, 0.0095], [0.0, 0.0700, 0.0200], 0.0014, with([0.92, 0.46, 0.12, 1.0], mat::PLAIN));
            m.beam([0.0145, 0.049, 0.0], [0.036, 0.062, 0.004], 0.0012, dark_twig());
            m.beam([-0.0145, 0.049, 0.0], [-0.036, 0.058, 0.004], 0.0012, dark_twig());
            m.cylinder(0.0, 0.0, 0.0800, 0.0812, 0.0145, 10, coal, coal);
            m.cylinder(0.0, 0.0, 0.0812, 0.0950, 0.0090, 10, coal, coal);
            m.cylinder(0.0, 0.0, 0.0590, 0.0635, 0.0118, 10, red, red);
        }
        PICNIC => {
            // A checked cloth, a hamper and what's come out of it.
            let (n, w) = (6, 0.10 / 6.0);
            for i in 0..n {
                for j in 0..n {
                    let (x, z) = (-0.05 + i as f32 * w, -0.05 + j as f32 * w);
                    m.pad(x, z, x + w, z + w, 0.003, if (i + j) % 2 == 0 { red } else { white });
                }
            }
            m.block([-0.016, 0.003, -0.012], [0.010, 0.018, 0.006], with([0.62, 0.46, 0.26, 1.0], mat::PLANKS));
            m.beam([-0.016, 0.017, -0.003], [0.010, 0.017, -0.003], 0.0016, dark_twig());
            for (x, z) in [(0.022, 0.018), (-0.022, 0.024), (0.026, -0.022)] {
                m.cylinder(x, z, 0.003, 0.0045, 0.0060, 8, white, white);
            }
            m.cylinder(0.003, 0.020, 0.003, 0.0160, 0.0026, 6, with([0.16, 0.38, 0.22, 1.0], mat::PAINT), white);
        }
        BOARD => {
            m.block([-0.0052, 0.0040, -0.0190], [0.0052, 0.0060, 0.0190], with([0.86, 0.38, 0.16, 1.0], mat::PAINT));
            for z in [-0.0130f32, 0.0130] {
                for x in [-0.0040f32, 0.0040] {
                    ball(m, [x, 0.0022, z], [0.0014, 0.0022, 0.0022], with([0.88, 0.88, 0.84, 1.0], mat::PLAIN));
                }
            }
        }
        _ => {
            let iron = with([0.42, 0.43, 0.45, 1.0], mat::METAL);
            for x in [-0.0125f32, 0.0125] {
                m.beam([x, 0.0, 0.0], [x, -CHAINS, 0.0], 0.0010, iron);
            }
            m.block([-0.0150, -CHAINS - 0.003, -0.0080], [0.0150, -CHAINS, 0.0080], with([0.62, 0.40, 0.22, 1.0], mat::PLANKS));
        }
    }
}

fn dark_twig() -> Rgba {
    with([0.26, 0.18, 0.12, 1.0], mat::BARK)
}
