//! The short sounds: what the player does (building, paving, planting),
//! what's heard from the town near the camera (hammering, a crane setting
//! down its load, a bat on a ball), the bells, and the sirens. Things
//! struck are sums of the partials they ring with, each dying away at its
//! own rate; things that scrape or fall are grains, each its own pitch and
//! at its own moment. No plain noise (it sounds like static), nothing at
//! an even fast rate (it buzzes), nothing cut off while it still rings.

use crate::dsp::{Lp, RATE, Rng, Svf, sin1};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sfx {
    Click,
    Build,
    Pave,
    Rail,
    Plant,
    Bulldoze,
    Denied,
    FireBell,
    Whistle,
    EraChime,
    Offer,
    Cash,
    /// A building near the view has finished going up.
    Done,
    /// Town milestone achieved.
    Milestone,
    /// Bus or streetcar route toggled.
    BusBell,
    // ---- From the town (`Synth::emit`).
    /// Building work: a nail driven home, a hand saw, a trowel on brick, a
    /// nail gun.
    Hammer,
    Saw,
    Trowel,
    NailGun,
    /// The docks: a load set down (a crate, or a container), a chain, a
    /// steam winch, an electric one; gulls; a ship's horn.
    Crate,
    Container,
    Chain,
    Winch,
    Hoist,
    Gull,
    ShipHorn,
    /// Games: a baseball hit and caught, a racket, a kick, a bounce; into
    /// the water.
    Bat,
    Mitt,
    Racket,
    Kick,
    Bounce,
    Splash,
}

impl Sfx {
    /// How long it lasts, how loud it is, and how much of it echoes.
    fn cast(self) -> (f32, f32, f32) {
        match self {
            Sfx::Click => (0.06, 0.22, 0.05),
            Sfx::Build => (0.6, 0.4, 0.3),
            Sfx::Pave => (0.75, 0.42, 0.25),
            Sfx::Rail => (1.1, 0.26, 0.45),
            Sfx::Plant => (0.6, 0.42, 0.2),
            Sfx::Bulldoze => (1.5, 0.5, 0.35),
            Sfx::Denied => (0.35, 0.3, 0.3),
            Sfx::FireBell => (3.0, 0.2, 0.75),
            Sfx::Whistle => (1.8, 0.2, 1.2),
            Sfx::EraChime => (4.6, 0.26, 0.75),
            Sfx::Offer => (1.0, 0.26, 0.3),
            Sfx::Cash => (0.45, 0.2, 0.3),
            Sfx::Done => (2.6, 0.11, 0.75),
            Sfx::Milestone => (4.0, 0.26, 0.75),
            Sfx::BusBell => (2.0, 0.2, 0.5),
            Sfx::Hammer => (1.7, 0.16, 0.45),
            Sfx::Saw => (2.3, 0.10, 0.25),
            Sfx::Trowel => (0.8, 0.07, 0.35),
            Sfx::NailGun => (0.9, 0.13, 0.45),
            Sfx::Crate => (0.6, 0.26, 0.4),
            Sfx::Container => (1.6, 0.22, 0.8),
            Sfx::Chain => (1.0, 0.09, 0.4),
            Sfx::Winch => (3.0, 0.14, 0.4),
            Sfx::Hoist => (2.6, 0.07, 0.3),
            Sfx::Gull => (2.2, 0.05, 1.0),
            Sfx::ShipHorn => (3.4, 0.12, 1.4),
            Sfx::Bat => (0.25, 0.20, 0.9),
            Sfx::Mitt => (0.2, 0.16, 0.4),
            Sfx::Racket => (0.2, 0.15, 0.6),
            Sfx::Kick => (0.25, 0.20, 0.4),
            Sfx::Bounce => (0.3, 0.15, 0.5),
            Sfx::Splash => (1.0, 0.16, 0.5),
        }
    }
    /// Those that never play over themselves.
    fn alone(self) -> bool {
        matches!(self, Sfx::FireBell | Sfx::Whistle | Sfx::EraChime | Sfx::Done | Sfx::Milestone | Sfx::ShipHorn | Sfx::Winch | Sfx::Hoist)
    }
}

/// One grain: a tick of noise ringing at its own pitch.
#[derive(Default, Clone, Copy)]
pub(crate) struct Crack {
    pub env: f32,
    pub fall: f32,
    pub fc: f32,
    pub pan: f32,
    pub f: Svf,
}

impl Crack {
    /// Start one, dying away over `tau` seconds.
    pub fn set(&mut self, env: f32, tau: f32, fc: f32) {
        (self.env, self.fall, self.fc) = (env, (-1.0 / (RATE * tau)).exp(), fc);
    }
    pub fn run(&mut self, rng: &mut Rng, q: f32) -> f32 {
        if self.env < 0.002 {
            return 0.0;
        }
        let v = self.f.run(rng.noise() * self.env, self.fc, q).1;
        self.env *= self.fall;
        v
    }
}

pub(crate) struct Voice {
    pub sfx: Sfx,
    t: f32,
    len: f32,
    gain: f32,
    pub pan: f32,
    send: f32,
    seed: u32,
    /// A little higher or lower each time, so no two are quite the same.
    tune: f32,
    rng: Rng,
    grains: [Crack; 6],
    f: Svf,
    lp: Lp,
}

/// What rings when it's struck: partials (Hz, how loud, how fast they die
/// away) `u` seconds after.
fn struck(u: f32, tune: f32, partials: &[(f32, f32, f32)]) -> f32 {
    if u < 0.0 {
        return 0.0;
    }
    partials.iter().map(|&(f, g, d)| g * sin1(u * f * tune) * (-u * d).exp()).sum()
}

/// A number 0..1 for the k-th of something in a sound.
fn pick(seed: u32, k: u32) -> f32 {
    let mut r = Rng((seed ^ k.wrapping_mul(0x9e37_79b9)) | 1);
    r.noise();
    r.noise();
    r.unit()
}

impl Voice {
    /// `gain`: 1 for what the player does; less for what's far off.
    pub fn new(sfx: Sfx, gain: f32, pan: f32, seed: u32) -> Voice {
        let (len, loud, send) = sfx.cast();
        // (The tuned ones keep their notes.)
        let fixed = matches!(sfx, Sfx::EraChime | Sfx::Milestone | Sfx::Offer | Sfx::Cash | Sfx::BusBell | Sfx::Denied | Sfx::Done | Sfx::FireBell | Sfx::Whistle);
        let tune = if fixed { 1.0 } else { 0.94 + 0.12 * pick(seed, 1) };
        Voice { sfx, t: 0.0, len, gain: gain * loud, pan, send, seed, tune, rng: Rng(seed | 1), grains: Default::default(), f: Svf::default(), lp: Lp::default() }
    }
    pub fn alone(&self) -> bool {
        self.sfx.alone()
    }
    pub fn over(&self) -> bool {
        self.t >= self.len
    }

    /// The next sample, and how much of it echoes.
    pub fn run(&mut self, year: i32) -> (f32, f32) {
        // (Let ring, then drawn down to nothing: never cut off.)
        let out = ((self.len - self.t) / (0.18 * self.len).min(0.5)).clamp(0.0, 1.0);
        let v = self.sound(year) * self.gain * out * out;
        self.t += 1.0 / RATE;
        (v, v * self.send)
    }

    /// Grains of what's falling or being thrown: `rate` a second, each
    /// `env` loud at most, dying away over up to `tau`, pitched `lo..hi`.
    fn grains(&mut self, rate: f32, env: f32, tau: f32, (lo, hi): (f32, f32), q: f32) -> f32 {
        if self.rng.unit() < rate / RATE {
            let (a, b, c) = (self.rng.unit(), self.rng.unit(), self.rng.unit());
            if let Some(g) = self.grains.iter_mut().find(|g| g.env < 0.002) {
                g.set(env * (0.15 + 0.85 * a * a), tau * (0.3 + 0.7 * b), lo * (hi / lo).powf(c));
            }
        }
        let rng = &mut self.rng;
        self.grains.iter_mut().map(|g| g.run(rng, q)).sum()
    }
    /// The dull contact of a blow `u` seconds ago: noise round `fc`.
    fn contact(&mut self, u: f32, fc: f32, d: f32) -> f32 {
        let n = if u >= 0.0 { self.rng.noise() * (-u * d).exp() * (u / 0.0008).min(1.0) } else { 0.0 };
        self.f.run(n, fc, 0.8).1
    }

    fn sound(&mut self, year: i32) -> f32 {
        let (t, len, seed, tune) = (self.t, self.len, self.seed, self.tune);
        match self.sfx {
            Sfx::Click => {
                // A small wooden tick.
                struck(t, 1.0, &[(1900.0, 0.8, 110.0), (3050.0, 0.35, 170.0)]) * (t / 0.0006).min(1.0)
            }
            Sfx::Build => {
                // A mallet on timber, three blows, the last softest.
                let mut out = 0.0;
                let mut last = -1.0;
                for (k, (at, g)) in [(0.0, 1.0), (0.15, 0.75), (0.29, 0.5)].into_iter().enumerate() {
                    let u = t - at - 0.012 * pick(seed, 3 + k as u32);
                    if u >= 0.0 {
                        last = u;
                    }
                    out += g * struck(u, tune * (1.0 + 0.03 * k as f32), &[(178.0, 1.0, 26.0), (412.0, 0.55, 40.0), (735.0, 0.3, 62.0), (1180.0, 0.14, 95.0)]);
                }
                (out + 0.9 * self.contact(last, 1300.0, 260.0)) * 0.8
            }
            Sfx::Pave => {
                // A shovelful of gravel, tamped down twice.
                let pour = (1.0 - t / 0.42).max(0.0);
                let tamp = |at: f32| {
                    let u = t - at;
                    if u >= 0.0 { sin1(u * (88.0 - 30.0 * u.min(0.6)) * tune) * (-u * 20.0).exp() } else { 0.0 }
                };
                let press = (-(t - 0.3).max(0.0) * 26.0).exp() * f32::from(t > 0.3);
                let grit = self.grains(260.0 * pour + 420.0 * press, 1.0, 0.005, (900.0, 3400.0), 1.6);
                (0.75 * tamp(0.3) + 0.55 * tamp(0.48)) + grit * 0.55
            }
            Sfx::Rail => {
                // A spike driven: a hammer on steel, the rail ringing on.
                let mut out = 0.0;
                for (at, g) in [(0.0, 1.0), (0.30, 0.7)] {
                    out += g * struck(t - at, tune, &[(118.0, 0.7, 32.0), (563.0, 0.45, 9.0), (1552.0, 0.40, 7.5), (3040.0, 0.20, 12.0), (5030.0, 0.07, 22.0)]);
                }
                let last = if t >= 0.30 { t - 0.30 } else { t };
                out * 0.8 + 0.5 * self.contact(last, 2400.0, 420.0)
            }
            Sfx::Plant => {
                // A spade into the soil, the earth patted down, leaves.
                let dig = (-(t - 0.05).max(0.0) * 16.0).exp() * (t / 0.05).min(1.0);
                let pat = |at: f32| {
                    let u = t - at;
                    if u >= 0.0 { sin1(u * (120.0 - 60.0 * u.min(0.5)) * tune) * (-u * 30.0).exp() } else { 0.0 }
                };
                let leaves = ((t - 0.22) / 0.08).clamp(0.0, 1.0) * (-(t - 0.3).max(0.0) * 11.0).exp();
                let fine = if self.rng.unit() < 0.5 { (1900.0, 4200.0) } else { (350.0, 1100.0) };
                let soil = self.grains(520.0 * dig + 180.0 * leaves, 0.8, 0.007, if t < 0.22 { (350.0, 1300.0) } else { fine }, 1.2);
                0.7 * pat(0.17) + 0.45 * pat(0.30) + 0.6 * soil
            }
            Sfx::Bulldoze => {
                // It gives way, and the rubble comes down: bricks and
                // boards, big ones first, thinning out.
                let u = t / len;
                let thump = sin1(t * (58.0 - 14.0 * t.min(1.0))) * (-t * 7.0).exp() * (t / 0.006).min(1.0);
                let mut knocks = 0.0;
                for k in 0..11u32 {
                    let at = 1.05 * pick(seed, 20 + k).powf(1.5);
                    let f = 150.0 + 420.0 * pick(seed, 40 + k);
                    knocks += (1.0 - 0.6 * at) * (0.25 + 0.5 * pick(seed, 60 + k)) * struck(t - at, 1.0, &[(f, 1.0, 38.0), (f * 2.31, 0.5, 60.0), (f * 3.87, 0.25, 90.0)]);
                }
                let dust = self.grains(420.0 * (1.0 - u).powi(2) * (t / 0.05).min(1.0), 0.9, 0.010, (260.0, 2400.0), 1.3);
                thump * 0.8 + knocks * 0.5 + dust * 0.55
            }
            Sfx::Milestone => {
                // Warm celebratory major-9th arpeggio chime.
                let mut out = 0.0;
                for (k, f) in [523.25, 659.25, 783.99, 987.77, 1174.66].into_iter().enumerate() {
                    out += bell(t - k as f32 * 0.14, f) * (0.75 + 0.06 * k as f32);
                }
                out * 0.42
            }
            Sfx::BusBell => {
                // Friendly two-tone transit ding-dong.
                (bell(t, 880.0) * 0.7 + bell(t - 0.22, 659.25) * 0.75) * 0.55
            }
            Sfx::Denied => {
                // Two soft low knocks, falling: "no".
                let mut out = 0.0;
                for (at, f) in [(0.0, 233.0), (0.13, 196.0)] {
                    let u = t - at;
                    if u >= 0.0 {
                        out += sin1(u * f * (1.0 - 0.15 * u)) * (-u * 22.0).exp() * (u / 0.004).min(1.0);
                    }
                }
                out * 0.8
            }
            Sfx::FireBell => {
                // The station's bell, rung hard: each stroke ringing on
                // under the next, the clapper to and fro.
                const EVERY: f32 = 0.27;
                let n = (t / EVERY) as i32;
                let mut out = 0.0;
                for k in (n - 5).max(0)..=n.min(6) {
                    out += if k % 2 == 0 { 1.0 } else { 0.78 } * gong(t - k as f32 * EVERY, 784.0);
                }
                out * 0.55
            }
            Sfx::Whistle => {
                // Far off: a steam engine's whistle, or a diesel's air horn.
                if year < 1950 { self.steam_whistle(t, len) } else { air_horn(t, len) }
            }
            Sfx::EraChime => {
                // Tubular bells, rising, like a town clock.
                let mut out = 0.0;
                for (k, f) in [523.25, 659.25, 783.99, 1046.5].into_iter().enumerate() {
                    out += bell(t - k as f32 * 0.32, f);
                }
                out * 0.45
            }
            Sfx::Offer => {
                // Two marimba notes, up a fourth.
                let mut out = 0.0;
                for (at, f) in [(0.0, 392.0), (0.18, 523.25)] {
                    let u = t - at;
                    if u >= 0.0 {
                        out += (sin1(u * f) + 0.25 * sin1(u * f * 4.0) * (-u * 18.0).exp()) * (-u * 5.0).exp() * (u / 0.003).min(1.0);
                    }
                }
                out * 0.7
            }
            Sfx::Done => {
                // Two small bells, a fifth apart, the second answering
                // softly: done.
                let f = if seed % 2 == 0 { 1046.5 } else { 1174.7 };
                (bell(t, f) + 0.6 * bell(t - 0.16, f * 1.5)) * 0.5
            }
            Sfx::Cash => {
                // Coins: a few small bright pings.
                let mut out = 0.0;
                for (k, f) in [(0, 2637.0), (1, 3520.0), (2, 3136.0)] {
                    out += struck(t - k as f32 * 0.06, 1.0, &[(f, 1.0, 18.0), (f * 2.71, 0.4, 30.0)]);
                }
                out * 0.45
            }

            Sfx::Hammer => {
                // A nail going in, higher as there's less of it left.
                let n = 3 + (3.0 * pick(seed, 2)) as u32;
                let every = 0.25 + 0.07 * pick(seed, 3);
                let (mut out, mut last) = (0.0, -1.0);
                for k in 0..n {
                    let u = t - k as f32 * every - 0.02 * pick(seed, 5 + k);
                    if u >= 0.0 {
                        last = u;
                    }
                    let up = 1.0 + 0.05 * k as f32;
                    out += (0.75 + 0.25 * pick(seed, 12 + k)) * struck(u, tune * up, &[(225.0, 0.8, 42.0), (610.0, 0.5, 60.0), (1420.0, 0.3, 80.0), (2750.0, 0.22, 60.0)]);
                }
                out + 0.7 * self.contact(last, 2000.0, 380.0)
            }
            Sfx::Saw => {
                // A hand saw, to and fro, its teeth catching.
                let every = 0.36 + 0.06 * pick(seed, 2);
                let n = (t / every) as u32;
                let x = (t / every).fract();
                if n >= 5 {
                    return self.f.run(0.0, 1500.0, 1.4).1;
                }
                let push = n % 2 == 0;
                let stroke = (x * std::f32::consts::PI).sin().powi(2) * if push { 1.0 } else { 0.55 };
                let teeth = self.rng.noise() * (0.35 + 0.65 * sin1(t * (130.0 + 50.0 * stroke)).max(0.0));
                self.f.run(teeth * stroke, (if push { 1350.0 } else { 1750.0 }) * tune, 1.4).1 * 0.9
            }
            Sfx::Trowel => {
                // A brick tapped down into its bed.
                let mut out = 0.0;
                for (at, g) in [(0.0, 0.6), (0.19, 1.0), (0.36, 0.8)] {
                    out += g * struck(t - at - 0.02 * pick(seed, 4), tune, &[(980.0, 0.6, 75.0), (1730.0, 0.7, 60.0), (2960.0, 0.35, 85.0)]);
                }
                out
            }
            Sfx::NailGun => {
                let n = 1 + (2.6 * pick(seed, 2)) as u32;
                let (mut out, mut last) = (0.0, -1.0);
                for k in 0..n {
                    let u = t - k as f32 * (0.24 + 0.07 * pick(seed, 3));
                    if u >= 0.0 {
                        last = u;
                    }
                    out += struck(u, tune, &[(165.0, 1.0, 48.0), (480.0, 0.5, 70.0)]);
                }
                out * 0.9 + 1.2 * self.contact(last, 1700.0, 95.0)
            }
            Sfx::Crate => {
                // A crate or a sling of sacks on planks.
                let settle = 0.10 + 0.05 * pick(seed, 2);
                let boards = [(82.0, 1.0, 17.0), (196.0, 0.6, 28.0), (347.0, 0.35, 40.0), (690.0, 0.15, 60.0)];
                struck(t, tune, &boards) * (t / 0.003).min(1.0) + 0.4 * struck(t - settle, tune * 1.12, &boards) + 0.5 * self.contact(t, 700.0, 70.0)
            }
            Sfx::Container => {
                // A steel box set down: a boom, and its walls ringing.
                let steel = [(58.0, 1.0, 6.5), (113.0, 0.8, 8.0), (171.0, 0.5, 8.5), (263.0, 0.35, 10.0), (418.0, 0.22, 11.0), (655.0, 0.12, 14.0)];
                struck(t, tune, &steel) * (t / 0.004).min(1.0) + 0.45 * struck(t - 0.13, tune * 1.04, &steel) + 0.4 * self.contact(t, 900.0, 60.0)
            }
            Sfx::Chain => {
                // Links running over an edge, slowing.
                let mut out = 0.0;
                for k in 0..15u32 {
                    let at = 0.8 * (k as f32 / 15.0).powf(1.25) + 0.022 * pick(seed, 20 + k);
                    let f = 1650.0 + 1500.0 * pick(seed, 40 + k);
                    out += (0.35 + 0.65 * pick(seed, 60 + k)) * struck(t - at, 1.0, &[(f, 1.0, 85.0), (f * 1.52, 0.5, 100.0), (f * 0.41, 0.3, 90.0)]);
                }
                out
            }
            Sfx::Winch => {
                // A donkey engine taking up the slack: puffs, quickening.
                let beat = |t: f32| 3.2 * t + 0.55 * t * t;
                let u = beat(t).fract() / (3.2 + 1.1 * t);
                let k = beat(t) as u32;
                let puff = self.rng.noise() * (u / 0.006).min(1.0) * (-u * 21.0).exp() * if k % 2 == 0 { 1.0 } else { 0.75 };
                let puff = self.f.run(puff, 520.0 + 60.0 * (k % 3) as f32, 0.9);
                (puff.0 + 0.4 * puff.1) * 1.3 + 0.25 * struck(u, tune, &[(142.0, 1.0, 40.0), (890.0, 0.2, 70.0)])
            }
            Sfx::Hoist => {
                // An electric winch: a hum that runs up, holds, runs down.
                let up = (t / 0.5).min(1.0);
                // (The cycles so far, the speed added up as it changes.)
                let ph = if t < 0.5 { 96.0 * t + 44.0 * t * t / 0.5 } else { 70.0 + 184.0 * (t - 0.5) };
                let v = sin1(ph) + 0.4 * sin1(2.0 * ph) + 0.25 * sin1(3.0 * ph) + 0.12 * sin1(5.0 * ph);
                self.lp.run(v, 0.12) * up * ((len - t) / 0.7).clamp(0.0, 1.0) * 0.7
            }
            Sfx::Gull => {
                // "Kyow, kyow", falling, a little hoarse.
                let n = 2 + (2.9 * pick(seed, 2)) as u32;
                let mut out = 0.0;
                for k in 0..n {
                    let at = k as f32 * (0.36 + 0.10 * pick(seed, 3));
                    let l = if k == 0 { 0.32 } else { 0.24 };
                    let u = t - at;
                    if (0.0..l).contains(&u) {
                        let x = u / l;
                        let (f0, f1) = (1320.0 * tune, 900.0 * tune);
                        let ph = u * (f0 + (f1 - f0) * x * 0.5);
                        let env = (x / 0.12).min(1.0) * (1.0 - x).sqrt();
                        let hoarse = 1.0 - 0.3 * sin1(u * 63.0).max(0.0);
                        out += (0.6 * sin1(ph) + sin1(2.0 * ph) * 0.55 + 0.35 * sin1(3.0 * ph) + 0.12 * sin1(4.0 * ph)) * env * hoarse;
                    }
                }
                self.lp.run(out, 0.35)
            }
            Sfx::ShipHorn => {
                // Out on the water: a long low note.
                let env = (t / 0.25).min(1.0) * ((2.6 - t) / 0.4).clamp(0.0, 1.0);
                let notes: &[f32] = if year < 1950 { &[110.0] } else { &[87.3, 130.8] };
                let mut out = 0.0;
                for f in notes {
                    let p = t * f;
                    out += sin1(p) + 0.7 * sin1(2.0 * p) + 0.45 * sin1(3.0 * p) + 0.25 * sin1(4.0 * p) + 0.12 * sin1(5.0 * p);
                }
                self.lp.run(out, 0.10) * env * 0.7 / notes.len() as f32
            }
            Sfx::Bat => {
                // Ash (the crack comes back off the stands).
                struck(t, tune, &[(520.0, 0.5, 70.0), (1240.0, 1.0, 95.0), (2180.0, 0.6, 130.0)]) + 0.9 * self.contact(t, 2300.0, 500.0)
            }
            Sfx::Mitt => struck(t, tune, &[(175.0, 1.0, 55.0), (390.0, 0.4, 80.0)]) + 0.8 * self.contact(t, 800.0, 180.0),
            Sfx::Racket => struck(t, tune, &[(430.0, 1.0, 60.0), (905.0, 0.5, 80.0), (1510.0, 0.2, 120.0)]) + 0.3 * self.contact(t, 1500.0, 400.0),
            Sfx::Kick => sin1(t * (135.0 - 160.0 * t.min(0.2)) * tune) * (-t * 26.0).exp() + 0.5 * self.contact(t, 650.0, 130.0),
            Sfx::Bounce => struck(t, tune, &[(104.0, 1.0, 24.0), (238.0, 0.35, 38.0), (610.0, 0.15, 30.0)]) * (t / 0.002).min(1.0) + 0.25 * self.contact(t, 900.0, 220.0),
            Sfx::Splash => {
                let body = (t / 0.03).min(1.0) * (-t * 6.5).exp();
                let drops = self.grains(300.0 * body + 60.0 * (1.0 - t).max(0.0), 0.7, 0.010, (500.0, 2100.0), 3.0);
                let n = self.rng.noise();
                0.6 * drops + 0.7 * self.f.run(n * body, 620.0 - 200.0 * t.min(1.0), 0.8).1
            }
        }
    }

    /// A steam whistle: three notes that come up to pitch as the steam
    /// does and sag as it's shut off, held steady between, with steam
    /// hissing round them.
    fn steam_whistle(&mut self, t: f32, len: f32) -> f32 {
        let env = (t / 0.14).min(1.0) * ((len - t) / 0.35).clamp(0.0, 1.0);
        // How many cycles behind the scoop up at the start leaves a note
        // of 1 Hz, and the sag at the end.
        let (scoop, sag) = (0.06, 0.08);
        let up = scoop * 0.09 * (1.0 - (-t / 0.09).exp());
        let end = (t - (len - 0.35)).max(0.0);
        let down = sag * end * end / (2.0 * 0.35);
        let mut chord = 0.0;
        for (f, g) in [(466.2, 1.0), (587.3, 0.8), (698.5, 0.6)] {
            let p = held(t, f, 5.2, 0.0025) - f * (up + down);
            chord += g * (sin1(p) + 0.22 * sin1(2.0 * p) + 0.07 * sin1(3.0 * p));
        }
        let steam = self.f.run(self.rng.noise(), 2600.0, 0.8).1;
        (chord * 0.3 + steam * (0.10 + 0.25 * (-t * 9.0).exp())) * env * 0.45
    }
}

/// Cycles of a note at `f` so far, `t` seconds in, with a vibrato `rate`
/// times a second and `depth` of its pitch deep. (Worked out by adding up
/// the pitch: `t * f * vibrato(t)` instead swings further and further the
/// longer it's held, and sounds like a spring let go.)
pub(crate) fn held(t: f32, f: f32, rate: f32, depth: f32) -> f32 {
    use std::f32::consts::TAU;
    f * (t + depth * (1.0 - (TAU * rate * t).cos()) / (TAU * rate))
}

/// A diesel's five-note air horn, far off.
fn air_horn(t: f32, len: f32) -> f32 {
    let env = (t / 0.06).min(1.0) * ((len - t) / 0.22).clamp(0.0, 1.0);
    let mut out = 0.0;
    for (k, f) in [311.1, 370.0, 415.3, 493.9, 622.3].into_iter().enumerate() {
        // (Each trumpet comes up to its note a little after the last.)
        let p = held(t, f * (1.0 + 0.0008 * k as f32), 0.7, 0.0008);
        out += sin1(p) + 0.5 * sin1(2.0 * p) + 0.28 * sin1(3.0 * p) + 0.12 * sin1(4.0 * p);
    }
    out * env * 0.13
}

/// A struck bell: a hum, the strike note and inharmonic partials.
pub(crate) fn bell(t: f32, f: f32) -> f32 {
    if t < 0.0 {
        return 0.0;
    }
    let att = (t / 0.003).min(1.0);
    (0.5 * sin1(t * f * 0.5) * (-t * 0.8).exp() + sin1(t * f) * (-t * 1.2).exp() + 0.5 * sin1(t * f * 2.76) * (-t * 2.5).exp() + 0.25 * sin1(t * f * 5.4) * (-t * 4.0).exp()) * att
}

/// A flat gong or a hand bell, hit hard: brighter than a church bell, and
/// sooner gone.
pub(crate) fn gong(t: f32, f: f32) -> f32 {
    if t < 0.0 {
        return 0.0;
    }
    struck(t, 1.0, &[(f * 0.503, 0.25, 3.0), (f, 1.0, 3.6), (f * 1.51, 0.4, 5.0), (f * 2.13, 0.5, 6.0), (f * 3.02, 0.25, 10.0), (f * 4.37, 0.12, 18.0)]) * (t / 0.0015).min(1.0)
}

/// How a fire engine (0), a police car (1) or an ambulance (2) of a year
/// makes itself heard.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Alarm {
    /// A gong or a bell, struck over and over.
    Gong,
    /// A siren wound up by hand or by the engine, that rises and dies.
    Growler,
    /// An electric one: up and down, and now and then quicker.
    Wail,
}

pub fn alarm(kind: usize, year: i32) -> Alarm {
    let (growler, wail) = [(1922, 1968), (1932, 1966), (1948, 1970)][kind.min(2)];
    if year < growler {
        Alarm::Gong
    } else if year < wail {
        Alarm::Growler
    } else {
        Alarm::Wail
    }
}

/// A siren or a bell on the move, heard for as long as it's near.
#[derive(Default)]
pub(crate) struct Siren {
    /// How long it's been going; its pitch, and the cycles so far.
    t: f32,
    pub f: f32,
    ph: f32,
    lp: Lp,
}

impl Siren {
    pub fn run(&mut self, kind: usize, year: i32, on: bool) -> f32 {
        if !on {
            self.t = 0.0;
            self.f = 0.0;
            return 0.0;
        }
        let dt = 1.0 / RATE;
        self.t += dt;
        let t = self.t;
        // (Told once, it draws back rather than going on and on.)
        let ease = 0.4 + 0.6 * (-(t - 5.0).max(0.0) / 3.0).exp();
        match alarm(kind, year) {
            Alarm::Gong => {
                // Trodden on: strokes not quite even.
                let (f, every) = [(698.0, 0.30), (932.0, 0.34), (830.0, 0.42)][kind.min(2)];
                let n = (t / every) as i32;
                let mut out = 0.0;
                for k in (n - 4).max(0)..=n {
                    out += if k % 2 == 0 { 1.0 } else { 0.8 } * gong(t - (k as f32 + 0.10 * (k % 2) as f32) * every, f);
                }
                out * 0.85 * ease
            }
            Alarm::Growler => {
                // Wound up for as long, then let run down.
                let (low, high) = [(260.0, 760.0), (300.0, 880.0), (280.0, 820.0)][kind.min(2)];
                let winding = t % 6.4 < 3.0;
                if self.f == 0.0 {
                    self.f = low * 0.6;
                }
                self.f += (if winding { high } else { low } - self.f) * dt / if winding { 0.9 } else { 1.7 };
                self.voice(0.10, (self.f / low).min(1.0)) * ease
            }
            Alarm::Wail => {
                let (low, high) = [(560.0, 1180.0), (640.0, 1380.0), (600.0, 1260.0)][kind.min(2)];
                // Two slow ones, then a run of quick ones.
                let u = t % 11.0;
                let every = if u < 8.0 { 4.0 } else { 0.5 };
                let x = (u % every) / every;
                let to = low + (high - low) * (0.5 - 0.5 * (x * std::f32::consts::TAU).cos());
                self.f = if self.f == 0.0 { to } else { self.f + (to - self.f) * dt / 0.03 };
                self.voice(0.09, 1.0) * ease
            }
        }
    }
    /// The siren's note: rich, then softened as if from down the street.
    fn voice(&mut self, soft: f32, level: f32) -> f32 {
        self.ph = (self.ph + self.f / RATE).fract();
        let p = self.ph;
        let v = sin1(p) + 0.45 * sin1(2.0 * p) + 0.30 * sin1(3.0 * p) + 0.12 * sin1(4.0 * p);
        self.lp.run(v, soft) * level
    }
}
