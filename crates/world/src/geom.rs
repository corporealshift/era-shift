//! 2D geometry on the map plane: points, directions and cubic curves.
//! x runs east, y runs south (the 3D z axis), in world units (an old
//! tile was one unit).

/// A point or direction on the map plane.
pub type P = [f32; 2];

/// Spacing of the points `samples` lays along a curve.
pub const STEP: f32 = 0.05;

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

/// `param_at` for distances that only grow (from the start): it samples
/// the curve once and walks on from where the last one stopped, with the
/// same arithmetic, so each answer is `param_at(b, d, false)`'s.
pub struct ParamWalk {
    s: Vec<(f32, P)>,
    i: usize,
    acc: f32,
}

impl ParamWalk {
    pub fn new(b: &Bez) -> ParamWalk {
        ParamWalk { s: samples(b), i: 0, acc: 0.0 }
    }

    /// The parameter `d` along (d no less than the last asked).
    pub fn at(&mut self, d: f32) -> f32 {
        while self.i + 1 < self.s.len() {
            let (p, q) = (self.s[self.i], self.s[self.i + 1]);
            let l = dist(p.1, q.1);
            if self.acc + l >= d {
                let f = if l > 0.0 { (d - self.acc) / l } else { 0.0 };
                return p.0 + (q.0 - p.0) * f;
            }
            self.acc += l;
            self.i += 1;
        }
        1.0
    }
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

