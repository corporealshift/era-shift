//! Small building blocks shared by the sound effects and the music: a sine
//! table, filters, a random source and a stereo reverb. Plain Rust.

use std::sync::LazyLock;

pub const RATE: f32 = 44100.0;

const TABLE: usize = 4096;
static SINE: LazyLock<Vec<f32>> = LazyLock::new(|| (0..=TABLE).map(|i| (i as f32 / TABLE as f32 * std::f32::consts::TAU).sin()).collect());

/// sin(2π·p) for a phase `p` in cycles (any value), from a table.
#[inline]
pub fn sin1(p: f32) -> f32 {
    let x = (p - p.floor()) * TABLE as f32;
    let i = x as usize;
    let f = x - i as f32;
    let t = &*SINE;
    t[i] + (t[i + 1] - t[i]) * f
}

/// One-pole low-pass filter.
#[derive(Default, Clone, Copy)]
pub struct Lp(pub f32);
impl Lp {
    #[inline]
    pub fn run(&mut self, x: f32, a: f32) -> f32 {
        self.0 += a * (x - self.0);
        self.0
    }
}

/// State-variable filter (topology-preserving): low, band and high pass at
/// once. `fc` in Hz, `q` the resonance (0.5 gentle, 5 ringing).
#[derive(Default, Clone, Copy)]
pub struct Svf {
    ic1: f32,
    ic2: f32,
}
impl Svf {
    /// (low, band, high)
    #[inline]
    pub fn run(&mut self, x: f32, fc: f32, q: f32) -> (f32, f32, f32) {
        let w = std::f32::consts::PI * (fc / RATE).min(0.45);
        // tan(w), good to a fraction of a percent below about 6 kHz.
        let g = w + w * w * w / 3.0 + 2.0 * w.powi(5) / 15.0;
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        (v2, v1, x - k * v1 - v2)
    }
}

/// xorshift noise.
#[derive(Clone, Copy)]
pub struct Rng(pub u32);
impl Rng {
    #[inline]
    pub fn noise(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
    #[inline]
    pub fn unit(&mut self) -> f32 {
        self.noise() * 0.5 + 0.5
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((self.unit() * n as f32) as usize).min(n.saturating_sub(1))
    }
    pub fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.below(v.len())]
    }
}

struct Comb {
    buf: Vec<f32>,
    i: usize,
    damp: f32,
}
impl Comb {
    #[inline]
    fn run(&mut self, x: f32, fb: f32, damp: f32) -> f32 {
        let y = self.buf[self.i];
        self.damp = y * (1.0 - damp) + self.damp * damp;
        self.buf[self.i] = x + self.damp * fb;
        self.i = (self.i + 1) % self.buf.len();
        y
    }
}

struct Allpass {
    buf: Vec<f32>,
    i: usize,
}
impl Allpass {
    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let b = self.buf[self.i];
        let y = b - x;
        self.buf[self.i] = x + b * 0.5;
        self.i = (self.i + 1) % self.buf.len();
        y
    }
}

/// A small stereo hall (after Freeverb): what goes in comes back as a soft
/// tail, a little different in each ear.
pub struct Reverb {
    combs: [Vec<Comb>; 2],
    alls: [Vec<Allpass>; 2],
    pub size: f32,
    pub damp: f32,
}

impl Default for Reverb {
    fn default() -> Self {
        Self::new()
    }
}

impl Reverb {
    pub fn new() -> Self {
        let comb = |n: usize| Comb { buf: vec![0.0; n], i: 0, damp: 0.0 };
        let all = |n: usize| Allpass { buf: vec![0.0; n], i: 0 };
        let cl = [1116, 1188, 1277, 1356, 1422, 1491];
        let al = [556, 441, 341];
        Reverb {
            combs: [cl.iter().map(|&n| comb(n)).collect(), cl.iter().map(|&n| comb(n + 23)).collect()],
            alls: [al.iter().map(|&n| all(n)).collect(), al.iter().map(|&n| all(n + 23)).collect()],
            size: 0.82,
            damp: 0.35,
        }
    }

    /// Feed a mono send, get the stereo tail.
    #[inline]
    pub fn run(&mut self, x: f32) -> (f32, f32) {
        let x = x * 0.03;
        let mut out = [0.0f32; 2];
        for ch in 0..2 {
            let mut s = 0.0;
            for c in self.combs[ch].iter_mut() {
                s += c.run(x, self.size, self.damp);
            }
            for a in self.alls[ch].iter_mut() {
                s = a.run(s);
            }
            out[ch] = s;
        }
        (out[0], out[1])
    }
}
