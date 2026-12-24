//! Procedural sound: an ambient bed that follows the town plus short
//! effects for events, and the music (`music.rs`) mixed in through a shared
//! reverb. Plain Rust with no Godot types, so it can be tested; `lib.rs`
//! pushes its frames into an `AudioStreamGenerator`.
//!
//! The bed: birdsong by day and crickets on summer nights (neither in
//! winter); carriages trotting past in the rail era and cars passing later,
//! and the odd horn (a klaxon before 1935); a town clock now and then; a
//! steam whistle from the railway; the roar of a fire. No steady noise
//! beds (wind, murmur, traffic rumble): filtered noise reads as wind.

use crate::dsp::{Lp, Reverb, Rng, Svf, sin1};
pub use crate::dsp::RATE;
use crate::music::Music;

/// What the town sounds like right now. Values 0..1 unless noted.
#[derive(Clone, Copy, Debug)]
pub struct Ambience {
    /// Town size: 0 an empty valley, 1 a big town.
    pub town: f32,
    /// Share of commuters driving.
    pub cars: f32,
    /// Horse-drawn traffic (rail era).
    pub horses: f32,
    /// Number of buildings on fire (any positive value means fire).
    pub fires: f32,
    /// Whether the railway is in use near town.
    pub trains: f32,
    /// Camera height factor: 0 at street level, 1 far above (mutes detail).
    pub height: f32,
    /// Paused games keep the ambience but quieter.
    pub paused: bool,
    /// 0 by day, 1 at night.
    pub night: f32,
    /// 0 in summer, 1 under snow.
    pub winter: f32,
    /// Hour of the day, 0..24.
    pub hour: f32,
    /// The town's year (horns change with it).
    pub year: i32,
    /// Rainfall (0..1) and storm intensity (0..1).
    pub rain: f32,
    pub storm: f32,
    /// Proximity to water (0..1) and active level crossing nearby (0..1).
    pub water: f32,
    pub crossing: f32,
}

impl Default for Ambience {
    fn default() -> Self {
        Ambience {
            town: 0.0,
            cars: 0.0,
            horses: 0.0,
            fires: 0.0,
            trains: 0.0,
            height: 0.0,
            paused: false,
            night: 0.0,
            winter: 0.0,
            hour: 12.0,
            year: 1885,
            rain: 0.0,
            storm: 0.0,
            water: 0.0,
            crossing: 0.0,
        }
    }
}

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
}

struct Voice {
    sfx: Sfx,
    t: f32,
    len: f32,
    gain: f32,
    seed: u32,
}

/// One crackle: a short ringing tick of noise at its own pitch.
#[derive(Default, Clone, Copy)]
struct Crack {
    env: f32,
    fall: f32,
    fc: f32,
    pan: f32,
    f: Svf,
}

/// A fire's sound. No plain broadband noise (it reads as static or
/// wind): a rumble low-passed to below 200 Hz whose level surges and
/// dies back, a little airy rush that rises with it, sparse crackles in
/// clusters (each a decaying tick at a random pitch, mostly small, a few
/// loud), and the odd pop: a low thump with a snap on top.
#[derive(Default)]
struct Blaze {
    roar: Svf,
    rush: Svf,
    flicker: f32,
    flicker_to: f32,
    flicker_t: f32,
    cluster: f32,
    cracks: [Crack; 6],
    pop_env: f32,
    pop_phase: f32,
    pop_freq: f32,
    pop_pan: f32,
    pop_snap: Svf,
    next_pop: f32,
}

impl Blaze {
    /// Next frame (left, right, reverb send) for a fire of strength `k`
    /// (0..2).
    fn run(&mut self, rng: &mut Rng, k: f32) -> (f32, f32, f32) {
        let dt = 1.0 / RATE;
        let level = k.min(2.0);
        // The surge: a level wandering between targets a few times a second.
        self.flicker_t -= dt;
        if self.flicker_t <= 0.0 {
            self.flicker_t = 0.12 + 0.5 * rng.unit();
            self.flicker_to = 0.45 + 0.8 * rng.unit();
        }
        self.flicker += (self.flicker_to - self.flicker) * dt / 0.18;
        let surge = self.flicker.max(0.0);
        let n = rng.noise();
        let roar = self.roar.run(n, 140.0, 0.6).0 * 0.8 * surge;
        let rush = self.rush.run(rng.noise(), 520.0, 0.5).1 * 0.05 * surge * surge;
        // Crackles: sparse, in clusters that flare with the surge.
        if rng.unit() < 0.5 * dt {
            self.cluster = 1.0;
        }
        self.cluster *= 1.0 - dt / 0.35;
        let rate = (9.0 + 55.0 * self.cluster) * level * (0.5 + surge);
        if rng.unit() < rate * dt
            && let Some(c) = self.cracks.iter_mut().find(|c| c.env < 0.002)
        {
            let u = rng.unit();
            c.env = 0.12 + 0.88 * u * u * u;
            let tau = 0.0006 + 0.0035 * rng.unit();
            c.fall = (-dt / tau).exp();
            c.fc = 1100.0 + 4200.0 * rng.unit();
            c.pan = 2.0 * rng.unit() - 1.0;
        }
        let (mut cl, mut cr) = (0.0, 0.0);
        for c in self.cracks.iter_mut().filter(|c| c.env >= 0.002) {
            let v = c.f.run(rng.noise() * c.env, c.fc, 2.5).1;
            c.env *= c.fall;
            cl += v * (0.5 - 0.4 * c.pan);
            cr += v * (0.5 + 0.4 * c.pan);
        }
        // A pop: a thump dropping in pitch, with a snap.
        self.next_pop -= dt * level;
        if self.next_pop <= 0.0 {
            self.next_pop = 0.7 + 2.5 * rng.unit();
            self.pop_env = 0.6 + 0.4 * rng.unit();
            self.pop_freq = 120.0 + 120.0 * rng.unit();
            self.pop_pan = 1.2 * rng.unit() - 0.6;
        }
        let mut pop = 0.0;
        if self.pop_env > 0.001 {
            self.pop_phase += self.pop_freq / RATE;
            self.pop_freq *= 1.0 - dt * 6.0;
            let thump = sin1(self.pop_phase) * self.pop_env;
            let snap = self.pop_snap.run(rng.noise() * self.pop_env * self.pop_env, 900.0, 0.9).1;
            pop = 0.5 * thump + 1.6 * snap;
            self.pop_env *= 1.0 - dt / 0.03;
        }
        let g = 0.75 * level;
        let l = (roar + rush) * g + (cl * 0.9 + pop * (0.5 - 0.4 * self.pop_pan)) * g;
        let r = (roar * 0.93 + rush) * g + (cr * 0.9 + pop * (0.5 + 0.4 * self.pop_pan)) * g;
        (l, r, (cl + cr + pop) * 0.12 * g)
    }
}

/// Something passing by: a car or a carriage, panning across.
struct Pass {
    t: f32,
    len: f32,
    dir: f32,
    car: bool,
    next_clop: f32,
    clop_hi: bool,
    phase: f32,
}

/// One bird's song: a run of syllables.
struct Song {
    t: f32,
    syl: Vec<(f32, f32, f32, f32)>, // (start, len, f from, f to)
    pan: f32,
    gain: f32,
}

pub struct Synth {
    rng: Rng,
    pub amb: Ambience,
    smooth: Ambience,
    voices: Vec<Voice>,
    blaze: Blaze,
    passes: Vec<Pass>,
    clop_f: Svf,
    clop_env: f32,
    clop_fc: f32,
    next_pass: f32,
    next_bird: f32,
    songs: Vec<Song>,
    cricket_t: f32,
    next_horn: f32,
    horn: Option<(f32, f32, bool)>, // (t, len, klaxon)
    horn_f: Lp,
    next_whistle: f32,
    last_hour: i32,
    clock: Option<(f32, u32)>, // (t, strokes)
    // Weather, water & level-crossing soundscape state.
    rain_bed: Svf,
    rain_drops: [Crack; 5],
    thunder_f: Svf,
    thunder_env: f32,
    thunder_pan: f32,
    next_thunder: f32,
    water_f: Svf,
    water_t: f32,
    crossing_t: f32,
    steam_f: Svf,
    reverb: Reverb,
    pub music: Music,
    /// Sound effects master (0..1) and ambient bed balance (0..1).
    pub master: f32,
    pub amb_volume: f32,
}

impl Default for Synth {
    fn default() -> Self {
        Self::new()
    }
}

impl Synth {
    pub fn new() -> Self {
        Synth {
            rng: Rng(0x1234_5678),
            amb: Ambience::default(),
            smooth: Ambience::default(),
            voices: Vec::new(),
            blaze: Blaze::default(),
            passes: Vec::new(),
            clop_f: Svf::default(),
            clop_env: 0.0,
            clop_fc: 1000.0,
            next_pass: 3.0,
            next_bird: 2.0,
            songs: Vec::new(),
            cricket_t: 0.0,
            next_horn: 6.0,
            horn: None,
            horn_f: Lp::default(),
            next_whistle: 25.0,
            last_hour: -1,
            clock: None,
            rain_bed: Svf::default(),
            rain_drops: [Crack::default(); 5],
            thunder_f: Svf::default(),
            thunder_env: 0.0,
            thunder_pan: 0.0,
            next_thunder: 8.0,
            water_f: Svf::default(),
            water_t: 0.0,
            crossing_t: 0.0,
            steam_f: Svf::default(),
            reverb: Reverb::new(),
            music: Music::new(),
            master: 0.8,
            amb_volume: 0.85,
        }
    }

    fn noise(&mut self) -> f32 {
        self.rng.noise()
    }

    fn rand01(&mut self) -> f32 {
        self.rng.unit()
    }

    pub fn play(&mut self, sfx: Sfx) {
        let (len, gain) = match sfx {
            Sfx::Click => (0.05, 0.22),
            Sfx::Build => (0.5, 0.4),
            Sfx::Pave => (0.42, 0.34),
            Sfx::Rail => (0.48, 0.32),
            Sfx::Plant => (0.35, 0.28),
            Sfx::Bulldoze => (0.8, 0.42),
            Sfx::Denied => (0.3, 0.3),
            Sfx::FireBell => (1.6, 0.3),
            Sfx::Whistle => (1.8, 0.2),
            Sfx::EraChime => (3.2, 0.26),
            Sfx::Offer => (1.0, 0.26),
            Sfx::Cash => (0.45, 0.2),
            Sfx::Done => (1.4, 0.12),
            Sfx::Milestone => (2.4, 0.28),
            Sfx::BusBell => (0.55, 0.24),
        };
        // Don't stack the same long effect.
        if matches!(sfx, Sfx::FireBell | Sfx::Whistle | Sfx::EraChime | Sfx::Done | Sfx::Milestone) && self.voices.iter().any(|v| v.sfx == sfx) {
            return;
        }
        if self.voices.len() < 12 {
            let seed = self.rng.0;
            self.noise();
            self.voices.push(Voice { sfx, t: 0.0, len, gain, seed });
        }
    }

    fn new_song(&mut self, gain: f32) {
        let pan = self.noise() * 0.8;
        let kind = self.rng.below(4);
        let mut syl = Vec::new();
        let mut t = 0.0;
        match kind {
            0 => {
                // Falling whistles: tee tee tee-oo.
                let f = 3000.0 + 1200.0 * self.rand01();
                let n = 2 + self.rng.below(3);
                for i in 0..n {
                    let len = 0.09 + 0.04 * self.rand01();
                    let last = i + 1 == n;
                    syl.push((t, if last { len * 2.0 } else { len }, f * if last { 1.1 } else { 1.0 }, f * if last { 0.7 } else { 0.92 }));
                    t += len * if last { 2.0 } else { 1.0 } + 0.06;
                }
            }
            1 => {
                // A trill of quick up-chirps.
                let f = 3800.0 + 1500.0 * self.rand01();
                let n = 6 + self.rng.below(8);
                for _ in 0..n {
                    syl.push((t, 0.03, f * 0.8, f * 1.1));
                    t += 0.045;
                }
            }
            2 => {
                // Two notes, the second lower: a call and answer.
                let f = 2400.0 + 900.0 * self.rand01();
                syl.push((t, 0.18, f, f * 1.02));
                syl.push((t + 0.24, 0.22, f * 0.8, f * 0.78));
            }
            _ => {
                // A warble that rises and falls.
                let f = 2800.0 + 1500.0 * self.rand01();
                for i in 0..5 {
                    let up = i % 2 == 0;
                    syl.push((t, 0.07, if up { f * 0.85 } else { f * 1.15 }, if up { f * 1.15 } else { f * 0.85 }));
                    t += 0.08;
                }
            }
        }
        if self.songs.len() < 3 {
            self.songs.push(Song { t: 0.0, syl, pan, gain });
        }
    }

    /// Next stereo frame.
    pub fn frame(&mut self) -> (f32, f32) {
        let dt = 1.0 / RATE;
        // Ease the ambience toward its target so changes never click.
        let k = 0.00005;
        let a = self.amb;
        let s = &mut self.smooth;
        s.town += k * (a.town - s.town);
        s.cars += k * (a.cars - s.cars);
        s.horses += k * (a.horses - s.horses);
        s.fires += k * 4.0 * (a.fires.min(3.0) - s.fires);
        s.trains += k * (a.trains - s.trains);
        s.height += k * (a.height - s.height);
        s.night += k * (a.night - s.night);
        s.winter += k * (a.winter - s.winter);
        s.rain += k * 2.0 * (a.rain - s.rain);
        s.storm += k * 2.0 * (a.storm - s.storm);
        s.water += k * 2.0 * (a.water - s.water);
        s.crossing += k * 8.0 * (a.crossing - s.crossing);
        let quiet = if a.paused { 0.45 } else { 1.0 };
        let s = *s;
        let detail = 1.0 - 0.6 * s.height;
        let day = 1.0 - s.night;

        let (mut l, mut r) = (0.0f32, 0.0f32);
        let mut send = 0.0f32;

        // Things passing: carriages in the rail era, cars later.
        self.next_pass -= dt;
        if self.next_pass <= 0.0 {
            let busy = (s.cars + s.horses).min(1.0) * s.town.max(0.15);
            self.next_pass = 1.5 + 8.0 * self.rand01() / (0.15 + busy);
            if self.passes.len() < 2 && self.rand01() < busy * 1.5 && !a.paused {
                let car = self.rand01() < s.cars / (s.cars + s.horses + 0.001);
                let dir = if self.rand01() < 0.5 { 1.0 } else { -1.0 };
                let len = if car { 2.5 + 2.0 * self.rand01() } else { 4.0 + 2.0 * self.rand01() };
                self.passes.push(Pass { t: 0.0, len, dir, car, next_clop: 0.0, clop_hi: false, phase: 0.0 });
            }
        }
        let mut clop: Option<(f32, f32)> = None;
        let mut pass_out = (0.0f32, 0.0f32);
        for p in self.passes.iter_mut() {
            p.t += dt;
            let x = p.t / p.len;
            let env = (x * std::f32::consts::PI).sin().max(0.0).powi(2);
            let pan = p.dir * (2.0 * x - 1.0);
            let v = if p.car {
                // An engine note dropping in pitch as it goes by. (No
                // tyre or traffic noise: filtered noise reads as wind.)
                let f = 95.0 * (1.0 + 0.06 * (1.0 - 2.0 * x).clamp(-1.0, 1.0));
                p.phase += f / RATE;
                let eng = sin1(p.phase) + 0.5 * sin1(2.0 * p.phase) + 0.25 * sin1(3.0 * p.phase);
                eng * 0.14 * env
            } else {
                // Hooves at a trot, louder as it comes near.
                p.next_clop -= dt;
                if p.next_clop <= 0.0 {
                    p.next_clop = if p.clop_hi { 0.21 } else { 0.11 };
                    p.clop_hi = !p.clop_hi;
                    clop = Some((env.max(0.12), if p.clop_hi { 1250.0 } else { 950.0 }));
                }
                0.0
            };
            pass_out.0 += v * (0.5 - 0.4 * pan);
            pass_out.1 += v * (0.5 + 0.4 * pan);
        }
        if let Some((e, fc)) = clop {
            self.clop_env = e;
            self.clop_fc = fc;
        }
        self.passes.retain(|p| p.t < p.len);
        let n = self.noise();
        let burst = n * self.clop_env;
        self.clop_env *= 1.0 - dt / 0.006;
        let clop = self.clop_f.run(burst, self.clop_fc, 6.0).1;
        l += (pass_out.0 + clop * 0.35) * detail;
        r += (pass_out.1 + clop * 0.3) * detail;
        send += clop * 0.15 * detail;

        // Fire: a low roar that surges and falls back, crackles in bursts,
        // and now and then a pop as something gives way.
        if s.fires > 0.01 {
            let (fl, fr, fs) = self.blaze.run(&mut self.rng, s.fires.min(2.0));
            l += fl;
            r += fr;
            send += fs;
        }

        // Birdsong by day, not in winter, fewer as traffic grows.
        self.next_bird -= dt;
        if self.next_bird <= 0.0 {
            let calm = (1.0 - 0.7 * s.cars) * (1.0 - 0.5 * s.town) * day * (1.0 - s.winter);
            self.next_bird = 0.8 + 5.0 * self.rand01() / (0.15 + calm);
            if self.rand01() < calm {
                let g = 0.04 + 0.04 * self.rand01();
                self.new_song(g);
            }
        }
        for song in self.songs.iter_mut() {
            song.t += dt;
            let mut v = 0.0;
            for &(st, len, f0, f1) in &song.syl {
                let u = song.t - st;
                if (0.0..len).contains(&u) {
                    let x = u / len;
                    let env = (x * std::f32::consts::PI).sin();
                    // Integrate the sweep for the phase.
                    let ph = u * (f0 + (f1 - f0) * x * 0.5);
                    v += (sin1(ph) + 0.15 * sin1(2.0 * ph)) * env;
                }
            }
            let v = v * song.gain * detail;
            l += v * (0.5 - 0.4 * song.pan);
            r += v * (0.5 + 0.4 * song.pan);
            send += v * 0.4;
        }
        self.songs.retain(|s| s.syl.last().is_some_and(|&(st, len, _, _)| s.t < st + len));

        // Crickets on summer nights: pulses of a high tone in threes.
        let crickets = s.night * (1.0 - s.winter) * (1.0 - 0.5 * s.town) * detail;
        if crickets > 0.01 {
            self.cricket_t += dt;
            let mut c = 0.0;
            for (rate, f, ph, pan) in [(1.9, 4400.0, 0.0, -0.6), (2.3, 4700.0, 0.37, 0.5)] {
                let cyc = (self.cricket_t * rate + ph).fract();
                // Three pulses in the first third of each cycle.
                let pulse = if cyc < 0.3 { (cyc / 0.1 * std::f32::consts::PI).sin().abs() } else { 0.0 };
                let v = sin1(self.cricket_t * f) * pulse * pulse;
                c += v;
                l += v * (0.5 - 0.4 * pan) * crickets * 0.025;
                r += v * (0.5 + 0.4 * pan) * crickets * 0.025;
            }
            send += c * crickets * 0.01;
        }

        // Horns now and then: a klaxon's "aoo-ga" before 1935, a two-note
        // horn after.
        self.next_horn -= dt;
        if self.next_horn <= 0.0 {
            self.next_horn = 5.0 + 16.0 * self.rand01();
            if self.rand01() < s.cars * s.town * 1.2 * (0.4 + 0.6 * day) && !a.paused {
                let klaxon = a.year < 1935;
                self.horn = Some((0.0, if klaxon { 0.7 } else { 0.2 + 0.25 * self.rand01() }, klaxon));
            }
        }
        if let Some((t, len, klaxon)) = self.horn.as_mut() {
            *t += dt;
            let env = ((*t / 0.015).min(1.0)) * ((*len - *t) / 0.05).clamp(0.0, 1.0);
            let mut h = 0.0;
            if *klaxon {
                let ph = klaxon_phase(*t, *len);
                for k in 1..6 {
                    h += sin1(ph * k as f32) / k as f32;
                }
                h *= 1.0 + 0.4 * sin1(*t * 32.0);
            } else {
                for (f, g) in [(349.0, 1.0), (440.0, 0.8)] {
                    for k in 1..5 {
                        h += g * sin1(*t * f * k as f32) / k as f32;
                    }
                }
            }
            let h = self.horn_f.run(h, 0.3) * env * 0.03 * detail;
            l += h * 0.4;
            r += h * 0.6;
            send += h * 0.5;
            if *t >= *len {
                self.horn = None;
            }
        }

        // The town clock strikes at nine, noon, three and six by day.
        let hour = a.hour.floor() as i32;
        if hour != self.last_hour {
            if self.last_hour >= 0 && matches!(hour, 9 | 12 | 15 | 18) && s.town > 0.15 && !a.paused {
                self.clock = Some((0.0, if hour == 12 { 4 } else { 2 }));
            }
            self.last_hour = hour;
        }
        if let Some((t, strokes)) = self.clock.as_mut() {
            *t += dt;
            let mut b = 0.0;
            for k in 0..*strokes {
                let u = *t - k as f32 * 2.2;
                if u > 0.0 {
                    b += bell(u, 392.0);
                }
            }
            let b = b * 0.035 * (0.5 + 0.5 * detail);
            l += b * 0.6;
            r += b * 0.5;
            send += b * 1.2;
            if *t > *strokes as f32 * 2.2 + 4.0 {
                self.clock = None;
            }
        }

        // Rain patter + individual roof/puddle droplets + distant storm thunder.
        if s.rain > 0.01 {
            let pat = self.rain_bed.run(self.rng.noise(), 1350.0, 0.55).1 * 0.022 * s.rain * (0.4 + 0.6 * detail);
            let drop_rate = (14.0 + 48.0 * s.rain) * detail;
            if self.rng.unit() < drop_rate * dt
                && let Some(c) = self.rain_drops.iter_mut().find(|c| c.env < 0.002)
            {
                c.env = (0.04 + 0.09 * self.rng.unit()) * s.rain;
                c.fall = (-dt / (0.0015 + 0.003 * self.rng.unit())).exp();
                c.fc = 1400.0 + 3600.0 * self.rng.unit();
                c.pan = 2.0 * self.rng.unit() - 1.0;
            }
            let (mut dl, mut dr) = (0.0f32, 0.0f32);
            for c in self.rain_drops.iter_mut().filter(|c| c.env >= 0.002) {
                let v = c.f.run(self.rng.noise() * c.env, c.fc, 2.8).1;
                c.env *= c.fall;
                dl += v * (0.5 - 0.4 * c.pan);
                dr += v * (0.5 + 0.4 * c.pan);
            }
            l += pat + dl;
            r += pat + dr;
            send += (pat + dl + dr) * 0.35;
        }
        if s.storm > 0.25 && !a.paused {
            self.next_thunder -= dt;
            if self.next_thunder <= 0.0 {
                self.next_thunder = 7.0 + 14.0 * self.rand01();
                self.thunder_env = 0.22 * s.storm;
                self.thunder_pan = 1.4 * self.rand01() - 0.7;
            }
        }
        if self.thunder_env > 0.002 {
            let rumble = self.thunder_f.run(self.rng.noise(), 72.0, 0.85).0 * self.thunder_env * 2.2;
            self.thunder_env *= 1.0 - dt / 1.6;
            l += rumble * (0.5 - 0.35 * self.thunder_pan);
            r += rumble * (0.5 + 0.35 * self.thunder_pan);
            send += rumble * 1.4;
        }

        // Gentle lapping water / river rush when zoomed close to shore or lake.
        if s.water > 0.02 && detail > 0.25 {
            self.water_t += dt;
            let swell = 0.55 + 0.45 * sin1(self.water_t * 0.22);
            let lap = self.water_f.run(self.rng.noise(), 420.0 + 220.0 * swell, 0.65).1;
            let wg = lap * 0.024 * s.water * detail * swell * (1.0 - 0.85 * s.winter);
            l += wg * 0.9;
            r += wg * 1.1;
            send += wg * 0.4;
        }

        // Railway level-crossing warning bell when gates are down near the view.
        if s.crossing > 0.15 && !a.paused {
            self.crossing_t += dt;
            let cyc = (self.crossing_t * 2.2).fract() / 2.2;
            let ring = (0.65 * sin1(cyc * 1480.0) * (-cyc * 12.0).exp() + 0.35 * sin1(cyc * 2980.0) * (-cyc * 18.0).exp()) * (-cyc * 3.0).exp();
            let cg = ring * 0.045 * s.crossing * detail;
            l += cg;
            r += cg;
            send += cg * 0.7;
        }

        // A distant whistle from the railway.
        self.next_whistle -= dt;
        if self.next_whistle <= 0.0 {
            self.next_whistle = 30.0 + 40.0 * self.rand01();
            if self.rand01() < s.trains && !a.paused {
                self.play(Sfx::Whistle);
            }
        }

        let amb_g = self.master * self.amb_volume * quiet;
        l *= amb_g;
        r *= amb_g;
        send *= amb_g;

        // Effects
        let mut fx = 0.0;
        let mut fx_send = 0.0;
        let mut i = 0;
        while i < self.voices.len() {
            let v = &self.voices[i];
            let (sfx, t, len, gain, seed) = (v.sfx, v.t, v.len, v.gain, v.seed);
            let x = self.voice(sfx, t, len, seed) * gain;
            fx += x;
            fx_send += x * match sfx {
                Sfx::Whistle => 1.2,
                Sfx::FireBell | Sfx::EraChime | Sfx::Done | Sfx::Milestone => 0.75,
                Sfx::Click => 0.05,
                _ => 0.3,
            };
            self.voices[i].t += 1.0 / RATE;
            if self.voices[i].t >= len {
                self.voices.swap_remove(i);
            } else {
                i += 1;
            }
        }
        let sfx_g = self.master * quiet;
        l += fx * sfx_g;
        r += fx * sfx_g;
        send += fx_send * sfx_g;

        let (ml, mr, msend) = self.music.frame();
        let (rl, rr) = self.reverb.run(send + msend);
        let wet = 0.5;
        (soft_clip(l + ml + rl * wet), soft_clip(r + mr + rr * wet))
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
        let steam = self.steam_f.run(self.rng.noise(), 2600.0, 0.8).1;
        (chord * 0.3 + steam * (0.10 + 0.25 * (-t * 9.0).exp())) * env * 0.45
    }

    fn voice(&mut self, sfx: Sfx, t: f32, len: f32, seed: u32) -> f32 {
        let sin = |f: f32| sin1(t * f);
        let decay = |k: f32| (-t * k).exp();
        match sfx {
            Sfx::Click => {
                // A small wooden tick.
                (sin(2300.0) * decay(110.0) + 0.5 * sin(3650.0) * decay(170.0) + 0.3 * self.noise() * decay(500.0)) * 0.8
            }
            Sfx::Build => {
                // A mallet on timber, three blows, the last softest.
                let mut out = 0.0;
                for (at, g) in [(0.0, 1.0), (0.14, 0.8), (0.26, 0.55)] {
                    let u = t - at;
                    if u >= 0.0 {
                        let wood = sin1(u * 190.0) * (-u * 28.0).exp() + 0.6 * sin1(u * 517.0) * (-u * 45.0).exp() + 0.3 * sin1(u * 1013.0) * (-u * 70.0).exp();
                        out += g * (wood + 0.35 * self.rng.noise() * (-u * 220.0).exp());
                    }
                }
                out * 0.8
            }
            Sfx::Pave => {
                // Gritty gravel/asphalt tamp: two heavy thuds with crisp aggregate crunch.
                let mut out = 0.0;
                for (at, g) in [(0.0, 1.0), (0.15, 0.75)] {
                    let u = t - at;
                    if u >= 0.0 {
                        let thump = sin1(u * (95.0 - 28.0 * u)) * (-u * 18.0).exp();
                        let grit = self.noise() * (-u * 26.0).exp() * 0.45;
                        out += g * (thump * 0.75 + grit);
                    }
                }
                out * 0.8
            }
            Sfx::Rail => {
                // Crisp steel rail clank: bright metallic ring + tie thud.
                let ring = (sin(1180.0) * decay(14.0) + 0.65 * sin(2190.0) * decay(19.0) + 0.35 * sin(3440.0) * decay(28.0)) * 0.65;
                let thud = sin(110.0) * decay(35.0) * 0.55;
                (ring + thud) * 0.78
            }
            Sfx::Plant => {
                // Soft earthy pat + gentle leafy rustle.
                let pat = sin(140.0 * (1.0 - 0.3 * t)) * decay(24.0) * 0.6;
                let leaf = self.noise() * (t / 0.04).min(1.0) * decay(9.0) * 0.25;
                pat + leaf
            }
            Sfx::Milestone => {
                // Warm celebratory major-9th arpeggio chime.
                let notes = [523.25, 659.25, 783.99, 987.77, 1174.66];
                let mut out = 0.0;
                for (k, &f) in notes.iter().enumerate() {
                    let u = t - k as f32 * 0.14;
                    if u >= 0.0 {
                        out += bell(u, f) * (0.75 + 0.06 * k as f32);
                    }
                }
                out * 0.42
            }
            Sfx::BusBell => {
                // Friendly two-tone transit ding-dong.
                let mut out = bell(t, 880.0) * 0.7;
                if t > 0.14 {
                    out += bell(t - 0.14, 659.25) * 0.75;
                }
                out * 0.55
            }
            Sfx::Bulldoze => {
                // A thump, then rubble falling: grains of noise, thinning out.
                let thump = sin1(t * (55.0 - 15.0 * t)) * decay(9.0);
                let mut rng = Rng(seed ^ ((t * 90.0) as u32).wrapping_mul(2654435761));
                let grain_on = rng.unit() < 0.55 * (1.0 - t / len);
                let gt = (t * 90.0).fract();
                let grain = if grain_on { self.noise() * (-gt * 9.0).exp() } else { 0.0 };
                thump * 0.9 + grain * 0.5 * (1.0 - t / len)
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
                // A hand-rung bell: strike every 0.4s, inharmonic partials.
                let tt = t % 0.4;
                let p = |f: f32, d: f32| sin1(tt * f) * (-tt * d).exp();
                (p(830.0, 6.0) + 0.6 * p(1390.0, 9.0) + 0.35 * p(2210.0, 14.0)) * 0.6
            }
            Sfx::Whistle => {
                // Far off: a steam engine's whistle, or a diesel's air horn.
                if self.amb.year < 1950 { self.steam_whistle(t, len) } else { air_horn(t, len) }
            }
            Sfx::EraChime => {
                // Tubular bells, rising, like a town clock.
                let notes = [523.25, 659.25, 783.99, 1046.5];
                let mut out = 0.0;
                for (k, f) in notes.iter().enumerate() {
                    let tt = t - k as f32 * 0.32;
                    if tt > 0.0 {
                        out += bell(tt, *f);
                    }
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
                let mut out = bell(t, f);
                if t > 0.16 {
                    out += 0.6 * bell(t - 0.16, f * 1.5);
                }
                out * 0.5
            }
            Sfx::Cash => {
                // Coins: a few small bright pings.
                let mut out = 0.0;
                for (k, f) in [(0, 2637.0), (1, 3520.0), (2, 3136.0)] {
                    let u = t - k as f32 * 0.06;
                    if u >= 0.0 {
                        out += (sin1(u * f) + 0.4 * sin1(u * f * 2.71)) * (-u * 18.0).exp();
                    }
                }
                out * 0.45
            }
        }
    }
}

/// Cycles of a note at `f` so far, `t` seconds in, with a vibrato `rate`
/// times a second and `depth` of its pitch deep. (Worked out by adding up
/// the pitch: `t * f * vibrato(t)` instead swings further and further the
/// longer it's held, and sounds like a spring let go.)
fn held(t: f32, f: f32, rate: f32, depth: f32) -> f32 {
    use std::f32::consts::TAU;
    f * (t + depth * (1.0 - (TAU * rate * t).cos()) / (TAU * rate))
}

/// Cycles so far of a klaxon's "aoo-ga" of `len` seconds: up from 260 Hz
/// to 560, then down to 420.
fn klaxon_phase(t: f32, len: f32) -> f32 {
    let (up, down) = (0.55 * len, 0.45 * len);
    if t < up {
        let x = (t / up).max(0.0);
        260.0 * t + 200.0 * up * x * x.sqrt()
    } else {
        let u = (t - up) / down;
        460.0 * up + down * (560.0 * u - 70.0 * u * u)
    }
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
fn bell(t: f32, f: f32) -> f32 {
    let att = (t / 0.003).min(1.0);
    (0.5 * sin1(t * f * 0.5) * (-t * 0.8).exp() + sin1(t * f) * (-t * 1.2).exp() + 0.5 * sin1(t * f * 2.76) * (-t * 2.5).exp() + 0.25 * sin1(t * f * 5.4) * (-t * 4.0).exp()) * att
}

fn soft_clip(x: f32) -> f32 {
    x.tanh()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(s: &mut Synth, secs: f32) -> (f32, f32) {
        let n = (secs * RATE) as usize;
        let (mut sum, mut peak) = (0.0f32, 0.0f32);
        for _ in 0..n {
            let (l, r) = s.frame();
            assert!(l.is_finite() && r.is_finite());
            sum += l * l + r * r;
            peak = peak.max(l.abs()).max(r.abs());
        }
        ((sum / (2 * n) as f32).sqrt(), peak)
    }

    fn quiet() -> Synth {
        let mut s = Synth::new();
        s.music.on = false;
        s
    }

    #[test]
    fn ambience_is_audible_and_never_clips() {
        for amb in [
            Ambience { town: 0.0, ..Default::default() },
            Ambience { town: 1.0, horses: 1.0, trains: 1.0, ..Default::default() },
            Ambience { town: 1.0, cars: 1.0, fires: 3.0, year: 1925, rain: 0.8, storm: 0.9, ..Default::default() },
            Ambience { town: 0.5, night: 1.0, water: 0.9, crossing: 0.8, ..Default::default() },
            Ambience { town: 0.5, winter: 1.0, cars: 0.8, year: 1990, ..Default::default() },
        ] {
            let mut s = quiet();
            s.amb = amb;
            s.smooth = amb;
            for sfx in [
                Sfx::Click,
                Sfx::Build,
                Sfx::Pave,
                Sfx::Rail,
                Sfx::Plant,
                Sfx::Bulldoze,
                Sfx::FireBell,
                Sfx::EraChime,
                Sfx::Offer,
                Sfx::Whistle,
                Sfx::Cash,
                Sfx::Denied,
                Sfx::Done,
                Sfx::Milestone,
                Sfx::BusBell,
            ] {
                s.play(sfx);
            }
            let (rms, peak) = render(&mut s, 3.0);
            assert!(rms > 0.005, "{amb:?}: too quiet, rms {rms}");
            assert!(peak < 0.99, "{amb:?}: clipping, peak {peak}");
        }
    }

    /// The pitch of a note from its phase, over each hundredth of a second.
    fn pitches(phase: impl Fn(f32) -> f32, len: f32) -> Vec<f32> {
        (0..(len * 100.0) as usize).map(|k| (phase((k + 1) as f32 * 0.01) - phase(k as f32 * 0.01)) * 100.0).collect()
    }

    #[test]
    fn whistles_and_horns_hold_their_pitch() {
        // (The whistle's vibrato used to grow until it swung a quarter
        // either way: Kyle's "springy sound" in the early game.)
        let p = pitches(|t| held(t, 466.0, 5.2, 0.0025), 6.0);
        assert!(p.iter().all(|f| (f / 466.0 - 1.0).abs() < 0.004), "wobbles: {p:?}");
        // Up and then down, never a jump.
        let k = pitches(|t| klaxon_phase(t, 0.7), 0.7);
        assert!(k.windows(2).all(|w| (w[1] - w[0]).abs() < 45.0) && k.iter().all(|f| (255.0..565.0).contains(f)), "{k:?}");
    }

    #[test]
    fn fire_is_louder_than_calm() {
        let calm = Ambience { town: 0.5, ..Default::default() };
        let fire = Ambience { fires: 2.0, ..calm };
        let mut a = quiet();
        a.amb = calm;
        a.smooth = calm;
        let mut b = quiet();
        b.amb = fire;
        b.smooth = fire;
        assert!(render(&mut b, 2.0).0 > render(&mut a, 2.0).0 * 1.2);
    }

    #[test]
    fn music_plays_under_the_ambience_and_mutes_apart_from_sound() {
        let mut s = Synth::new();
        s.master = 0.0;
        s.music.start_now();
        let (rms, peak) = render(&mut s, 8.0);
        assert!(rms > 0.005 && peak < 0.95, "music alone: rms {rms} peak {peak}");
        s.music.on = false;
        render(&mut s, 5.0);
        let (rms, _) = render(&mut s, 1.0);
        assert!(rms < 1e-4, "both off but still sounding: {rms}");
    }
}

/// Render a listening preview: `PREVIEW_WAV=out.wav cargo test -p era-shift-godot preview -- --ignored`
#[cfg(test)]
#[test]
#[ignore]
fn preview() {
    let path = std::env::var("PREVIEW_WAV").unwrap_or_else(|_| "preview.wav".into());
    let mut s = Synth::new();
    s.music.on = std::env::var("PREVIEW_MUSIC").is_ok();
    if s.music.on {
        s.music.start_now();
    }
    let mut pcm: Vec<i16> = Vec::new();
    let scenes: [(f32, Ambience, &[(f32, Sfx)]); 6] = [
        (5.0, Ambience { town: 0.0, ..Default::default() }, &[(1.0, Sfx::Click), (2.0, Sfx::Build), (3.0, Sfx::Build)]),
        (7.0, Ambience { town: 0.6, horses: 0.8, trains: 1.0, ..Default::default() }, &[(1.0, Sfx::Whistle), (4.0, Sfx::Offer), (5.5, Sfx::Cash)]),
        (10.0, Ambience { town: 0.7, horses: 0.6, fires: 2.0, ..Default::default() }, &[(0.2, Sfx::FireBell)]),
        (4.0, Ambience { town: 0.8, horses: 0.3, cars: 0.2, ..Default::default() }, &[(0.3, Sfx::EraChime)]),
        (8.0, Ambience { town: 1.0, cars: 0.8, horses: 0.0, trains: 0.3, ..Default::default() }, &[(2.0, Sfx::Bulldoze), (4.0, Sfx::Denied)]),
        (6.0, Ambience { town: 0.6, horses: 0.3, ..Default::default() }, &[(0.5, Sfx::Build), (2.0, Sfx::Done), (3.6, Sfx::Done)]),
    ];
    for (secs, amb, fx) in scenes {
        s.amb = amb;
        let n = (secs * RATE) as usize;
        let mut fx = fx.to_vec();
        for k in 0..n {
            let t = k as f32 / RATE;
            fx.retain(|&(at, sfx)| {
                if t >= at {
                    s.play(sfx);
                    false
                } else {
                    true
                }
            });
            let (l, r) = s.frame();
            pcm.push((l * 32000.0) as i16);
            pcm.push((r * 32000.0) as i16);
        }
    }
    let data = pcm.len() * 2;
    let mut out = Vec::new();
    out.extend(b"RIFF");
    out.extend(((36 + data) as u32).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend((RATE as u32).to_le_bytes());
    out.extend((RATE as u32 * 4).to_le_bytes());
    out.extend(4u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend((data as u32).to_le_bytes());
    for v in pcm {
        out.extend(v.to_le_bytes());
    }
    std::fs::write(path, out).unwrap();
}

/// Render each era's music and town sound to WAVs in `PREVIEW_DIR`, with
/// levels and render speed: `PREVIEW_DIR=/tmp/x cargo test --release -p era-shift-godot era_preview -- --ignored --nocapture`
#[cfg(test)]
#[test]
#[ignore]
fn era_preview() {
    let dir = std::path::PathBuf::from(std::env::var("PREVIEW_DIR").unwrap_or_else(|_| ".".into()));
    for (name, year, amb) in [
        ("1890-day", 1890, Ambience { town: 0.4, horses: 0.8, trains: 1.0, hour: 8.9, year: 1890, ..Default::default() }),
        ("1930-day", 1930, Ambience { town: 0.6, horses: 0.2, cars: 0.5, trains: 0.4, year: 1930, ..Default::default() }),
        ("1958-night", 1958, Ambience { town: 0.7, cars: 0.9, night: 1.0, hour: 22.0, year: 1958, ..Default::default() }),
        ("1985-winter", 1985, Ambience { town: 0.9, cars: 0.95, winter: 1.0, year: 1985, ..Default::default() }),
        ("2015-day", 2015, Ambience { town: 1.0, cars: 0.9, hour: 11.9, year: 2015, ..Default::default() }),
    ] {
        let mut s = Synth::new();
        s.music.year = year;
        s.music.start_now();
        s.amb = amb;
        s.smooth = amb;
        match std::env::var("PREVIEW_PART").as_deref() {
            Ok("music") => s.master = 0.0,
            Ok("amb") => s.music.on = false,
            _ => {}
        }
        let secs = 50.0;
        let n = (secs * RATE) as usize;
        let mut pcm: Vec<i16> = Vec::with_capacity(n * 2);
        let t0 = std::time::Instant::now();
        let (mut sum, mut peak) = (0.0f32, 0.0f32);
        for k in 0..n {
            if k == (RATE * 6.0) as usize {
                s.amb.hour += 0.2;
            }
            let (l, r) = s.frame();
            sum += l * l + r * r;
            peak = peak.max(l.abs()).max(r.abs());
            pcm.push((l * 32000.0) as i16);
            pcm.push((r * 32000.0) as i16);
        }
        let took = t0.elapsed().as_secs_f32();
        println!("{name}: rms {:.3} peak {:.2}, {:.1}% of real time", (sum / (2 * n) as f32).sqrt(), peak, took / secs * 100.0);
        let data = pcm.len() * 2;
        let mut out = Vec::new();
        out.extend(b"RIFF");
        out.extend(((36 + data) as u32).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(2u16.to_le_bytes());
        out.extend((RATE as u32).to_le_bytes());
        out.extend((RATE as u32 * 4).to_le_bytes());
        out.extend(4u16.to_le_bytes());
        out.extend(16u16.to_le_bytes());
        out.extend(b"data");
        out.extend((data as u32).to_le_bytes());
        for v in pcm {
            out.extend(v.to_le_bytes());
        }
        std::fs::write(dir.join(format!("{name}.wav")), out).unwrap();
    }
}
