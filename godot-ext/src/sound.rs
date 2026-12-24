//! Procedural sound: an ambient bed that follows the town plus short
//! effects for events, and the music (`music.rs`) mixed in through a shared
//! reverb. Plain Rust with no Godot types, so it can be tested; `lib.rs`
//! pushes its frames into an `AudioStreamGenerator`.
//!
//! The bed: birdsong by day and crickets on summer nights (neither in
//! winter, but for a crow); carts and carriages going by in the rail era
//! and cars later, by their years, and the odd horn (a klaxon before
//! 1935); a town clock now and then; a steam whistle from the railway; the
//! roar of a fire. No steady noise beds (wind, murmur, traffic rumble):
//! filtered noise reads as wind.
//!
//! From near the camera (`Near`): a train going by, building work, the
//! docks, bells and sirens on their way. The effects themselves are in
//! `effects.rs`.

use crate::dsp::{Lp, Reverb, Rng, Svf, sin1};
pub use crate::dsp::RATE;
pub use crate::effects::Sfx;
use crate::effects::{Crack, Siren, Voice, bell};
use crate::music::Music;

/// Something heard from somewhere: how loud (0..1, by how near it is) and
/// from which side (-1 left, 1 right).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Near {
    pub gain: f32,
    pub pan: f32,
}

impl Near {
    fn ease(&mut self, to: Near, k: f32) {
        self.gain += k * (to.gain - self.gain);
        self.pan += k * (to.pan - self.pan);
    }
    fn sides(self) -> (f32, f32) {
        (0.5 - 0.4 * self.pan, 0.5 + 0.4 * self.pan)
    }
}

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
    /// A train going by, and how fast (units a second).
    pub train: Near,
    pub train_pace: f32,
    /// Building work, and docks at work.
    pub site: Near,
    pub dock: Near,
    /// On their way: a fire engine, the police, an ambulance.
    pub calls: [Near; 3],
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
            train: Near::default(),
            train_pace: 0.0,
            site: Near::default(),
            dock: Near::default(),
            calls: [Near::default(); 3],
        }
    }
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

/// Something passing by, panning across.
struct Pass {
    t: f32,
    len: f32,
    dir: f32,
    kind: Going,
    /// Its own pitch, a little off the usual.
    tune: f32,
    phase: f32,
    count: u32,
    next: f32,
    lp: Lp,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Going {
    /// A horse at a walk, before a cart: four beats, evenly.
    Cart,
    /// A horse trotting before a carriage: two beats, its legs in pairs.
    Carriage,
    /// A motor of a year.
    Motor(i32),
}

/// How a motor of a year fires: strokes a second, the note its exhaust
/// gives each and how soon that dies, how uneven it runs, how muffled and
/// how loud it is.
fn motor(year: i32) -> (f32, f32, f32, f32, f32, f32) {
    match year {
        ..1920 => (19.0, 132.0, 26.0, 0.45, 0.10, 0.20),
        1920..1948 => (34.0, 118.0, 30.0, 0.28, 0.07, 0.17),
        1948..1975 => (52.0, 96.0, 34.0, 0.34, 0.045, 0.19),
        1975..2000 => (64.0, 128.0, 60.0, 0.12, 0.035, 0.13),
        _ => (58.0, 116.0, 70.0, 0.06, 0.025, 0.085),
    }
}

/// A hoof on the road.
#[derive(Default, Clone, Copy)]
struct Hoof {
    t: f32,
    g: f32,
    f: f32,
    pan: f32,
}

/// One bird's song: a run of syllables.
struct Song {
    t: f32,
    syl: Vec<Note>,
    pan: f32,
    gain: f32,
    /// Harsh, like a crow (0..1).
    harsh: f32,
}

/// A syllable: when, how long, the pitch it starts and ends on, how loud.
#[derive(Clone, Copy, Debug)]
struct Note {
    at: f32,
    len: f32,
    from: f32,
    to: f32,
    loud: f32,
}

pub struct Synth {
    rng: Rng,
    pub amb: Ambience,
    smooth: Ambience,
    voices: Vec<Voice>,
    blaze: Blaze,
    passes: Vec<Pass>,
    hooves: [Hoof; 6],
    hoof_f: Svf,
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
    crack_f: Svf,
    /// What of the thunder's still to come (when, how loud); what's
    /// arriving, and how loud it is now.
    rolls: Vec<(f32, f32)>,
    thunder_to: f32,
    thunder_env: f32,
    thunder_t: f32,
    thunder_pan: f32,
    next_thunder: f32,
    water_f: Svf,
    water_t: f32,
    crossing_t: f32,
    sirens: [Siren; 3],
    chuff: Chuff,
    next_work: f32,
    next_dock: f32,
    next_gull: f32,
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
            hooves: Default::default(),
            hoof_f: Svf::default(),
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
            crack_f: Svf::default(),
            rolls: Vec::new(),
            thunder_to: 0.0,
            thunder_env: 0.0,
            thunder_t: 9.0,
            thunder_pan: 0.0,
            next_thunder: 8.0,
            water_f: Svf::default(),
            water_t: 0.0,
            crossing_t: 0.0,
            sirens: Default::default(),
            chuff: Chuff::default(),
            next_work: 0.4,
            next_dock: 1.0,
            next_gull: 6.0,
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

    /// An effect, from the middle.
    pub fn play(&mut self, sfx: Sfx) {
        self.emit(sfx, Near { gain: 1.0, pan: 0.0 });
    }

    /// An effect from somewhere in the town.
    pub fn emit(&mut self, sfx: Sfx, from: Near) {
        if from.gain < 0.02 {
            return;
        }
        let voice = Voice::new(sfx, from.gain, from.pan, self.rng.0);
        self.noise();
        // Don't stack the same long effect.
        if voice.alone() && self.voices.iter().any(|v| v.sfx == sfx) {
            return;
        }
        if self.voices.len() < 14 {
            self.voices.push(voice);
        }
    }

    fn new_song(&mut self, gain: f32, winter: bool) {
        if self.songs.len() >= 3 {
            return;
        }
        let pan = self.noise() * 0.8;
        // (Kyle: "springy" sounds. No song slides quickly up and down.)
        let (syl, harsh, loud) = song(&mut self.rng, winter);
        self.songs.push(Song { t: 0.0, syl, pan, gain: gain * loud, harsh });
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
        s.train.ease(a.train, k * 4.0);
        s.train_pace += k * 4.0 * (a.train_pace - s.train_pace);
        s.site.ease(a.site, k * 6.0);
        s.dock.ease(a.dock, k * 6.0);
        for (s, a) in s.calls.iter_mut().zip(a.calls) {
            // (Dying away as it stops.)
            let k = if a.gain < s.gain { k * 1.2 } else { k * 6.0 };
            s.ease(Near { pan: if a.gain > 0.0 { a.pan } else { s.pan }, ..a }, k);
        }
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
                let kind = if self.rand01() < s.cars / (s.cars + s.horses + 0.001) {
                    // (A car lasts ten years or so.)
                    Going::Motor(a.year - (9.0 * self.rand01()) as i32)
                } else if self.rand01() < 0.55 {
                    Going::Cart
                } else {
                    Going::Carriage
                };
                let dir = if self.rand01() < 0.5 { 1.0 } else { -1.0 };
                let len = match kind {
                    Going::Motor(_) => 2.8 + 1.8 * self.rand01(),
                    Going::Cart => 6.5 + 2.0 * self.rand01(),
                    Going::Carriage => 4.5 + 1.5 * self.rand01(),
                };
                let tune = 0.9 + 0.2 * self.rand01();
                self.passes.push(Pass { t: 0.0, len, dir, kind, tune, phase: 0.0, count: 0, next: 0.0, lp: Lp::default() });
            }
        }
        for p in self.passes.iter_mut() {
            p.t += dt;
            let x = p.t / p.len;
            let env = (x * std::f32::consts::PI).sin().max(0.0).powi(2);
            let pan = p.dir * (2.0 * x - 1.0);
            match p.kind {
                Going::Motor(year) => {
                    // Its engine firing, dropping a little in pitch as it
                    // goes by. (No tyre or traffic noise: filtered noise
                    // reads as wind.)
                    let (rate, note, die, uneven, soft, loud) = motor(year);
                    let rate = rate * p.tune * (1.0 + 0.05 * (1.0 - 2.0 * x).clamp(-1.0, 1.0));
                    p.phase += rate / RATE;
                    if p.phase >= 1.0 {
                        p.phase -= 1.0;
                        p.count = p.count.wrapping_add(1);
                    }
                    // (One stroke's still dying away as the next comes.)
                    let mut v = 0.0;
                    for back in 0..3 {
                        let u = (p.phase + back as f32) / rate;
                        // Four or eight cylinders, each its own strength.
                        let c = p.count.wrapping_sub(back) % 4;
                        let g = 1.0 - uneven * [0.0, 0.55, 0.2, 1.0][c as usize];
                        v += g * (sin1(u * note * p.tune) + 0.35 * sin1(u * note * 2.3)) * (-u * die).exp() * (u / 0.002).min(1.0);
                    }
                    let v = p.lp.run(v, soft) * loud * env;
                    l += v * (0.5 - 0.4 * pan) * detail;
                    r += v * (0.5 + 0.4 * pan) * detail;
                }
                Going::Cart | Going::Carriage => {
                    p.next -= dt;
                    if p.next <= 0.0 {
                        let k = p.count;
                        p.count += 1;
                        let u = self.rng.unit();
                        // Legs in pairs land all but together.
                        p.next = match p.kind {
                            Going::Cart => 0.27 / p.tune * (0.97 + 0.06 * u),
                            _ if k % 2 == 0 => 0.016 + 0.014 * u,
                            _ => 0.35 / p.tune * (0.98 + 0.04 * u),
                        };
                        let f = [610.0, 742.0, 668.0, 815.0][k as usize % 4] * (0.96 + 0.08 * self.rng.unit());
                        let g = env.max(0.05) * [1.0, 0.75, 0.9, 0.7][k as usize % 4];
                        if let Some(h) = self.hooves.iter_mut().find(|h| h.t > 0.12 || h.g == 0.0) {
                            *h = Hoof { t: 0.0, g, f, pan };
                        }
                    }
                }
            }
        }
        self.passes.retain(|p| p.t < p.len);
        // A hoof: a hollow clop over a dull thud, and a scrape of grit.
        let mut grit = 0.0;
        for h in self.hooves.iter_mut().filter(|h| h.g > 0.0 && h.t < 0.12) {
            h.t += dt;
            let u = h.t;
            let on = (u / 0.0012).min(1.0) * ((0.12 - u) / 0.02).clamp(0.0, 1.0);
            let v = (0.8 * sin1(u * h.f) * (-u * 85.0).exp() + 0.35 * sin1(u * h.f * 1.93) * (-u * 130.0).exp() + 0.7 * sin1(u * 128.0) * (-u * 60.0).exp()) * h.g * on * 0.27 * detail;
            grit += (-u * 300.0).exp() * h.g;
            l += v * (0.5 - 0.4 * h.pan);
            r += v * (0.5 + 0.4 * h.pan);
            send += v * 0.35;
        }
        if grit > 1e-3 {
            let v = self.hoof_f.run(self.rng.noise() * grit, 1500.0, 0.8).1 * 0.05 * detail;
            l += v;
            r += v;
        }

        // A train going by.
        if s.train.gain > 0.004 {
            let v = self.chuff.run(&mut self.rng, a.year < 1950, s.train_pace) * s.train.gain * 0.42;
            let (gl, gr) = s.train.sides();
            l += v * gl;
            r += v * gr;
            send += v * 0.3;
        }

        // Bells and sirens on their way.
        for k in 0..3 {
            let v = self.sirens[k].run(k, a.year, s.calls[k].gain > 0.004) * s.calls[k].gain * 0.085;
            let (gl, gr) = s.calls[k].sides();
            l += v * gl;
            r += v * gr;
            send += v * 0.8;
        }

        // Building work, and the docks, a sound at a time.
        if s.site.gain > 0.02 && !a.paused {
            self.next_work -= dt;
            if self.next_work <= 0.0 {
                self.next_work = 0.7 + 2.0 * self.rand01();
                let r = self.rand01();
                let sfx = match a.year {
                    ..1955 if r < 0.55 => Sfx::Hammer,
                    ..1955 if r < 0.80 => Sfx::Saw,
                    ..1955 => Sfx::Trowel,
                    _ if r < 0.40 => Sfx::NailGun,
                    _ if r < 0.70 => Sfx::Hammer,
                    _ if r < 0.85 => Sfx::Saw,
                    _ => Sfx::Trowel,
                };
                let from = Near { gain: s.site.gain * (0.6 + 0.4 * self.rand01()), pan: s.site.pan };
                self.emit(sfx, from);
            }
        }
        if s.dock.gain > 0.02 && !a.paused {
            self.next_dock -= dt;
            if self.next_dock <= 0.0 {
                self.next_dock = 3.5 + 5.0 * self.rand01();
                let sfx = match self.rand01() {
                    r if r < 0.45 => Sfx::Chain,
                    r if r < 0.95 => if a.year < 1935 { Sfx::Winch } else { Sfx::Hoist },
                    _ => Sfx::ShipHorn,
                };
                self.emit(sfx, s.dock);
            }
        }
        let gulls = (s.dock.gain + 0.35 * (s.water - 0.55).max(0.0)) * day * detail;
        if gulls > 0.03 && !a.paused {
            self.next_gull -= dt;
            if self.next_gull <= 0.0 {
                self.next_gull = 5.0 + 14.0 * self.rand01();
                let pan = 0.9 * self.noise();
                let gain = (0.5 + 0.5 * self.rand01()) * gulls.min(1.0).sqrt();
                self.emit(Sfx::Gull, Near { gain, pan });
            }
        }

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
                let g = 0.035 + 0.035 * self.rand01();
                self.new_song(g, false);
            } else if self.rand01() < 0.25 * day * s.winter {
                self.new_song(0.03, true);
            }
        }
        for song in self.songs.iter_mut() {
            song.t += dt;
            let mut v = 0.0;
            for n in &song.syl {
                let u = song.t - n.at;
                if (0.0..n.len).contains(&u) {
                    let x = u / n.len;
                    // Quick to come, slower to go.
                    let env = (x / 0.18).min(1.0) * ((1.0 - x) / 0.5).min(1.0);
                    let env = env * env * (3.0 - 2.0 * env) * n.loud;
                    // Integrate the slide for the phase.
                    let ph = u * (n.from + (n.to - n.from) * x * 0.5);
                    v += if song.harsh > 0.0 {
                        let rough = 1.0 - 0.6 * sin1(u * 74.0).max(0.0);
                        (0.4 * sin1(ph) + 0.7 * sin1(2.0 * ph) + sin1(3.0 * ph) + 0.7 * sin1(4.0 * ph) + 0.35 * sin1(5.0 * ph)) * 0.6 * rough * env
                    } else {
                        (sin1(ph) + 0.08 * sin1(2.0 * ph)) * env
                    };
                }
            }
            let v = v * song.gain * detail;
            l += v * (0.5 - 0.4 * song.pan);
            r += v * (0.5 + 0.4 * song.pan);
            send += v * 0.6;
        }
        self.songs.retain(|s| s.syl.last().is_some_and(|n| s.t < n.at + n.len));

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
                self.thunder_pan = 1.4 * self.rand01() - 0.7;
                // It breaks, and rolls away in three or four more.
                let near = 0.4 + 0.6 * self.rand01();
                self.thunder_t = if near > 0.65 { 0.0 } else { 9.0 };
                let mut at = 0.0;
                self.rolls = (0..4 + self.rng.below(2))
                    .map(|k| {
                        let roll = (at, 0.24 * s.storm * near * [1.0, 0.6, 0.8, 0.45, 0.3][k]);
                        at += 0.35 + 0.7 * self.rng.unit();
                        roll
                    })
                    .collect();
            }
        }
        if !self.rolls.is_empty() || self.thunder_env > 0.0008 {
            for (at, g) in self.rolls.iter_mut() {
                *at -= dt;
                if *at <= 0.0 {
                    self.thunder_to += *g;
                }
            }
            self.rolls.retain(|r| r.0 > 0.0);
            self.thunder_to *= 1.0 - dt / 0.75;
            self.thunder_env += (self.thunder_to - self.thunder_env) * dt / 0.07;
            self.thunder_t += dt;
            // (Duller as it dies away; a crack at the start if it's near.)
            let rumble = self.thunder_f.run(self.rng.noise(), 55.0 + 190.0 * self.thunder_env, 0.7).0 * self.thunder_env * 3.0;
            let u = self.thunder_t;
            let tear = if u < 0.8 { self.crack_f.run(self.rng.noise(), 750.0 - 500.0 * u, 0.7).1 * (-u * 6.0).exp() * (u / 0.01).min(1.0) * self.thunder_env * 1.1 } else { 0.0 };
            let v = rumble + tear;
            l += v * (0.5 - 0.35 * self.thunder_pan);
            r += v * (0.5 + 0.35 * self.thunder_pan);
            send += v * 1.2;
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
        // (Each stroke ringing on under the next, and the last let ring.)
        const STROKE: f32 = 0.43;
        if s.crossing > 0.12 && !a.paused {
            self.crossing_t += dt;
        } else if self.crossing_t > 0.0 {
            self.crossing_t = 0.0;
        }
        if self.crossing_t > 0.0 {
            let n = (self.crossing_t / STROKE) as i32;
            let ring: f32 = (0..3.min(n + 1)).map(|b| crate::effects::gong(self.crossing_t - (n - b) as f32 * STROKE, 1046.0)).sum();
            let cg = ring * 0.03 * ((s.crossing - 0.12) / 0.1).clamp(0.0, 1.0) * s.crossing * detail;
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
        let (mut fl, mut fr, mut fx_send) = (0.0, 0.0, 0.0);
        for v in self.voices.iter_mut() {
            let (x, echo) = v.run(a.year);
            let k = 0.8 * v.pan;
            fl += x * (1.0 - k).min(1.0);
            fr += x * (1.0 + k).min(1.0);
            fx_send += echo;
        }
        self.voices.retain(|v| !v.over());
        let sfx_g = self.master * quiet;
        l += fl * sfx_g;
        r += fr * sfx_g;
        send += fx_send * sfx_g;

        let (ml, mr, msend) = self.music.frame();
        let (rl, rr) = self.reverb.run(send + msend);
        let wet = 0.5;
        (soft_clip(l + ml + rl * wet), soft_clip(r + mr + rr * wet))
    }

}

/// A train going by: a steam engine's beats, four to a turn of its wheels,
/// or a diesel's throb; and its wheels over the joints in the rails.
#[derive(Default)]
struct Chuff {
    beat: f32,
    n: u32,
    /// Since the last beat, and the last joint.
    since: f32,
    joint: f32,
    knock: f32,
    f: Svf,
    lp: Lp,
}

impl Chuff {
    fn run(&mut self, rng: &mut Rng, steam: bool, pace: f32) -> f32 {
        let dt = 1.0 / RATE;
        let mut out = 0.0;
        self.since += dt;
        if steam {
            self.beat += (2.6 * pace).min(7.0) * dt;
            if self.beat >= 1.0 && pace > 0.05 {
                self.beat -= 1.0;
                self.n = self.n.wrapping_add(1);
                self.since = 0.0;
            }
            let u = self.since;
            let g = [1.0, 0.7, 0.85, 0.65][self.n as usize % 4];
            let puff = rng.noise() * (u / 0.010).min(1.0) * (-u * (16.0 + 3.0 * pace)).exp() * g;
            let (low, band, _) = self.f.run(puff, 430.0 + 45.0 * (self.n % 4) as f32, 0.8);
            out += low * 2.0 + band * 1.1;
        } else {
            // (Always turning over, quicker under way.)
            let rate = 17.0 + 4.0 * pace.min(3.0);
            self.beat = (self.beat + rate * dt).fract();
            let mut v = 0.0;
            for back in 0..2 {
                let u = (self.beat + back as f32) / rate;
                v += (sin1(u * 72.0) + 0.4 * sin1(u * 151.0)) * (-u * 30.0).exp() * (u / 0.003).min(1.0);
            }
            out += self.lp.run(v, 0.06) * 0.17;
        }
        // Two wheels of a truck over a joint, close together.
        self.joint += pace * 1.1 * dt;
        self.knock += dt;
        if self.joint >= 1.0 {
            self.joint -= 1.0;
            self.knock = 0.0;
        }
        for (at, g) in [(0.0, 1.0), (0.085, 0.8)] {
            let u = self.knock - at;
            if (0.0..0.3).contains(&u) {
                out += g * 0.22 * (sin1(u * 128.0) * (-u * 34.0).exp() + 0.35 * sin1(u * 417.0) * (-u * 55.0).exp() + 0.12 * sin1(u * 1630.0) * (-u * 70.0).exp()) * (u / 0.002).min(1.0) * (pace * 2.0).min(1.0);
            }
        }
        out
    }
}

/// A bird's song: its notes, how harsh it is and how loud beside the rest.
/// In winter there's only a crow.
fn song(rng: &mut Rng, winter: bool) -> (Vec<Note>, f32, f32) {
    let mut syl: Vec<Note> = Vec::new();
    let mut t = 0.0;
    let mut add = |t: &mut f32, len: f32, from: f32, to: f32, loud: f32, gap: f32| {
        syl.push(Note { at: *t, len, from, to, loud });
        *t += len + gap;
    };
    match if winter { 4 } else { rng.below(9) } {
        // A robin: a few round notes, a rest, a few more.
        0..=2 => {
            let base = 2150.0 + 350.0 * rng.unit();
            for _ in 0..2 + rng.below(2) {
                for _ in 0..3 + rng.below(3) {
                    let f = base * [1.0, 1.12, 1.26, 0.89, 1.05][rng.below(5)];
                    let slide = 0.95 + 0.10 * rng.unit();
                    let len = 0.13 + 0.07 * rng.unit();
                    add(&mut t, len, f, f * slide, 0.7 + 0.3 * rng.unit(), 0.05 + 0.04 * rng.unit());
                }
                t += 0.45 + 0.3 * rng.unit();
            }
            (syl, 0.0, 1.0)
        }
        // A chickadee: "fee-bee".
        3 | 5 => {
            let f = 3650.0 + 350.0 * rng.unit();
            add(&mut t, 0.38, f, f * 0.99, 0.8, 0.07);
            add(&mut t, 0.42, f * 0.86, f * 0.85, 0.7, 0.0);
            (syl, 0.0, 0.8)
        }
        // A crow, a way off.
        4 => {
            let f = 390.0 + 60.0 * rng.unit();
            for _ in 0..2 + rng.below(2) {
                add(&mut t, 0.27, f * 1.04, f * 0.93, 1.0, 0.24);
            }
            (syl, 1.0, 0.55)
        }
        // A dove: low and slow.
        6 => {
            let f = 470.0 + 50.0 * rng.unit();
            add(&mut t, 0.34, f, f * 1.05, 0.6, 0.03);
            add(&mut t, 0.40, f * 1.14, f * 1.08, 1.0, 0.16);
            for _ in 0..2 + rng.below(2) {
                add(&mut t, 0.46, f, f * 0.97, 0.75, 0.20);
            }
            (syl, 0.0, 1.5)
        }
        // A field sparrow: single notes, closer and closer together.
        _ => {
            let f = 3500.0 + 500.0 * rng.unit();
            let mut gap = 0.24;
            for k in 0..10 + rng.below(5) {
                add(&mut t, 0.055 + 0.25 * gap, f * 1.02, f * 0.96, 0.6 + 0.04 * k as f32, gap);
                gap = (gap * 0.80).max(0.035);
            }
            (syl, 0.0, 0.7)
        }
    }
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

fn soft_clip(x: f32) -> f32 {
    x.tanh()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::held;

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

    /// Every effect there is.
    const ALL: [Sfx; 32] = [
        Sfx::Click, Sfx::Build, Sfx::Pave, Sfx::Rail, Sfx::Plant, Sfx::Bulldoze, Sfx::Denied, Sfx::FireBell,
        Sfx::Whistle, Sfx::EraChime, Sfx::Offer, Sfx::Cash, Sfx::Done, Sfx::Milestone, Sfx::BusBell, Sfx::Hammer,
        Sfx::Saw, Sfx::Trowel, Sfx::NailGun, Sfx::Crate, Sfx::Container, Sfx::Chain, Sfx::Winch, Sfx::Hoist,
        Sfx::Gull, Sfx::ShipHorn, Sfx::Bat, Sfx::Mitt, Sfx::Racket, Sfx::Kick, Sfx::Bounce, Sfx::Splash,
    ];

    /// An effect by itself, from start to end.
    fn alone(sfx: Sfx, seed: u32, year: i32) -> Vec<f32> {
        let mut v = Voice::new(sfx, 1.0, 0.0, seed);
        let mut out = Vec::new();
        while !v.over() {
            out.push(v.run(year).0);
        }
        out
    }
    fn rms(v: &[f32]) -> f32 {
        (v.iter().map(|x| x * x).sum::<f32>() / v.len().max(1) as f32).sqrt()
    }
    /// How loud the loudest twentieth of a second of it is.
    fn loudest(v: &[f32]) -> f32 {
        v.chunks((RATE * 0.05) as usize).map(rms).fold(0.0, f32::max)
    }

    #[test]
    fn effects_ring_out_and_sit_together() {
        // (Bells used to be cut off still ringing, with a click.)
        for sfx in ALL {
            for (seed, year) in [(7, 1890), (91_234, 1930), (5_550_123, 1990)] {
                let v = alone(sfx, seed, year);
                assert!(v.iter().all(|x| x.is_finite()));
                let top = v.iter().fold(0.0f32, |a, x| a.max(x.abs()));
                let end = v[v.len() - 200..].iter().fold(0.0f32, |a, x| a.max(x.abs()));
                assert!(end < 0.01 * top, "{sfx:?}: cut off at {end} of {top}");
                assert!((0.008..0.75).contains(&top) && (0.004..0.3).contains(&loudest(&v)), "{sfx:?}: peak {top}, {}", loudest(&v));
            }
        }
    }

    /// The share of a sound above a pitch.
    fn above(v: &[f32], hz: f32) -> f32 {
        let (mut a, mut b) = (Svf::default(), Svf::default());
        let high: Vec<f32> = v.iter().map(|&x| b.run(a.run(x, hz, 0.7).2, hz, 0.7).2).collect();
        (rms(&high) / rms(v)).powi(2)
    }

    #[test]
    fn rubble_and_gravel_are_neither_static_nor_a_buzz() {
        for sfx in [Sfx::Pave, Sfx::Plant, Sfx::Bulldoze, Sfx::Splash, Sfx::Saw] {
            let v = alone(sfx, 4242, 1890);
            assert!(above(&v, 5000.0) < 0.12, "{sfx:?}: {} of it is hiss", above(&v, 5000.0));
        }
        // (The rubble used to come ninety times a second to the dot.)
        // How alike its loudness is a ninetieth of a second on.
        let v = alone(Sfx::Bulldoze, 4242, 1890);
        let step = (RATE * 0.001) as usize;
        let loud: Vec<f32> = v.chunks(step).map(rms).collect();
        let mean = loud.iter().sum::<f32>() / loud.len() as f32;
        let like = |lag: usize| loud.iter().zip(&loud[lag..]).map(|(a, b)| (a - mean) * (b - mean)).sum::<f32>();
        let (at, off) = (like(11), 0.5 * (like(6) + like(17)));
        assert!(at < off + 0.12 * like(0), "it buzzes: {at} against {off}");
    }

    #[test]
    fn sirens_glide_and_early_ones_are_bells() {
        use crate::effects::{Alarm, alarm};
        assert!((0..3).all(|k| alarm(k, 1900) == Alarm::Gong && alarm(k, 1955) == Alarm::Growler && alarm(k, 2005) == Alarm::Wail));
        for kind in 0..3 {
            for year in [1900, 1955, 2005] {
                let mut s = Siren::default();
                let (mut was, mut top) = (0.0f32, 0.0f32);
                for k in 0..(RATE * 12.0) as usize {
                    let v = s.run(kind, year, true);
                    top = top.max(v.abs());
                    if was > 0.0 && k > 100 {
                        // At most a few octaves a second, and never a jump.
                        assert!((s.f / was - 1.0).abs() < 4e-4, "{kind} in {year}: {was} to {}", s.f);
                    }
                    was = s.f;
                    assert!(s.f < 1500.0);
                }
                assert!((0.2..1.8).contains(&top), "{kind} in {year}: {top}");
                assert_eq!(s.run(kind, year, false), 0.0);
            }
        }
    }

    #[test]
    fn no_bird_springs_up_and_down() {
        // (One used to slide up a third and down again, five times over.)
        let mut rng = Rng(99);
        for k in 0..400 {
            let (syl, _, _) = song(&mut rng, k % 10 == 0);
            assert!(!syl.is_empty());
            for n in &syl {
                assert!((n.to / n.from - 1.0).abs() < 0.12 && n.len > 0.02, "{n:?}");
            }
            assert!(syl.windows(2).all(|w| w[1].at >= w[0].at + w[0].len - 1e-4));
        }
    }

    #[test]
    fn horses_walk_and_trot_and_the_town_is_heard_near_by() {
        // Hooves come one after the other, no faster than a horse goes.
        let mut s = quiet();
        s.amb = Ambience { town: 1.0, horses: 1.0, winter: 1.0, night: 1.0, ..Default::default() };
        s.smooth = s.amb;
        for (kind, most) in [(Going::Cart, 4.3), (Going::Carriage, 6.3)] {
            s.passes = vec![Pass { t: 0.0, len: 6.0, dir: 1.0, kind, tune: 1.0, phase: 0.0, count: 0, next: 0.0, lp: Lp::default() }];
            s.next_pass = 99.0;
            let mut n = 0;
            for _ in 0..(5.9 * RATE) as usize {
                s.frame();
                n = n.max(s.passes.first().map_or(0, |p| p.count));
            }
            let rate = n as f32 / 5.9;
            assert!((3.0..most).contains(&rate), "{kind:?}: {rate} hooves a second");
        }
        // Each of the things near by adds to a quiet town, and pans.
        let still = Ambience { winter: 1.0, night: 1.0, ..Default::default() };
        let from = Near { gain: 1.0, pan: 0.8 };
        let level = |amb: Ambience| {
            let mut s = quiet();
            (s.amb, s.smooth) = (amb, amb);
            let (mut l, mut r, mut peak) = (0.0f32, 0.0f32, 0.0f32);
            for _ in 0..(9.0 * RATE) as usize {
                let (a, b) = s.frame();
                l += a * a;
                r += b * b;
                peak = peak.max(a.abs()).max(b.abs());
            }
            ((l / (9.0 * RATE)).sqrt(), (r / (9.0 * RATE)).sqrt(), peak)
        };
        let base = level(still).1;
        for year in [1890, 1955, 2005] {
            let still = Ambience { year, ..still };
            let mut calls = [Near::default(); 3];
            calls[2] = from;
            for (what, amb) in [
                ("train", Ambience { train: from, train_pace: 1.6, ..still }),
                ("site", Ambience { site: from, ..still }),
                ("dock", Ambience { dock: from, ..still }),
                ("call", Ambience { calls, ..still }),
            ] {
                let (l, r, peak) = level(amb);
                println!("{what} {year}: left {l:.4} right {r:.4} peak {peak:.3}");
                assert!(r > base + 0.002 && r > 1.15 * l && r < 0.12 && peak < 0.6, "{what} in {year}: left {l}, right {r}, peak {peak}");
            }
        }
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

/// Each effect on its own, one WAV each in `PREVIEW_DIR` (and, in the
/// ambience's own time, a minute of an early town's streets):
/// `PREVIEW_DIR=/tmp/x cargo test --release -p era-shift-godot effects_preview -- --ignored`
#[cfg(test)]
#[test]
#[ignore]
fn effects_preview() {
    let dir = std::path::PathBuf::from(std::env::var("PREVIEW_DIR").unwrap_or_else(|_| ".".into()));
    let wav = |name: &str, pcm: &[i16]| {
        let data = pcm.len() as u32 * 2;
        let mut out = Vec::new();
        out.extend(b"RIFF");
        out.extend((36 + data).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend([1u8, 0, 2, 0]);
        out.extend((RATE as u32).to_le_bytes());
        out.extend((RATE as u32 * 4).to_le_bytes());
        out.extend([4u8, 0, 16, 0]);
        out.extend(b"data");
        out.extend(data.to_le_bytes());
        out.extend(pcm.iter().flat_map(|v| v.to_le_bytes()));
        std::fs::write(dir.join(format!("{name}.wav")), out).unwrap();
    };
    let run = |s: &mut Synth, secs: f32| -> Vec<i16> {
        (0..(secs * RATE) as usize)
            .flat_map(|_| {
                let (l, r) = s.frame();
                [(l * 32000.0) as i16, (r * 32000.0) as i16]
            })
            .collect()
    };
    for sfx in [Sfx::Build, Sfx::Pave, Sfx::Rail, Sfx::Plant, Sfx::Bulldoze, Sfx::FireBell, Sfx::EraChime, Sfx::Done, Sfx::Milestone, Sfx::BusBell, Sfx::Cash, Sfx::Denied, Sfx::Offer] {
        let mut s = Synth::new();
        s.music.on = false;
        // (An empty night in winter: nothing else to hear.)
        s.amb = Ambience { night: 1.0, winter: 1.0, ..Default::default() };
        s.smooth = s.amb;
        let mut pcm = Vec::new();
        for _ in 0..2 {
            s.play(sfx);
            pcm.extend(run(&mut s, 2.6));
        }
        wav(&format!("{sfx:?}"), &pcm);
    }
    const HERE: Near = Near { gain: 0.8, pan: 0.0 };
    for (name, amb, secs) in [
        ("street1890", Ambience { town: 0.5, horses: 1.0, year: 1890, ..Default::default() }, 40.0),
        ("street1915", Ambience { town: 0.8, cars: 1.0, winter: 1.0, year: 1915, ..Default::default() }, 30.0),
        ("street1965", Ambience { town: 0.8, cars: 1.0, winter: 1.0, year: 1965, ..Default::default() }, 30.0),
        ("birds", Ambience { town: 0.0, ..Default::default() }, 40.0),
        ("crossing", Ambience { town: 0.0, winter: 1.0, crossing: 1.0, ..Default::default() }, 6.0),
        ("thunder", Ambience { winter: 1.0, night: 1.0, storm: 1.0, ..Default::default() }, 30.0),
        ("train1890", Ambience { winter: 1.0, night: 1.0, train: HERE, train_pace: 1.6, year: 1890, ..Default::default() }, 10.0),
        ("train1990", Ambience { winter: 1.0, night: 1.0, train: HERE, train_pace: 1.6, year: 1990, ..Default::default() }, 10.0),
        ("site1890", Ambience { winter: 1.0, night: 1.0, site: HERE, year: 1890, ..Default::default() }, 14.0),
        ("site1990", Ambience { winter: 1.0, night: 1.0, site: HERE, year: 1990, ..Default::default() }, 14.0),
        ("dock1905", Ambience { winter: 1.0, dock: HERE, year: 1905, ..Default::default() }, 24.0),
        ("dock1990", Ambience { winter: 1.0, dock: HERE, year: 1990, ..Default::default() }, 24.0),
        ("ambulance1905", Ambience { winter: 1.0, night: 1.0, calls: [Near { gain: 0.0, pan: 0.0 }, Near { gain: 0.0, pan: 0.0 }, HERE], year: 1905, ..Default::default() }, 12.0),
        ("ambulance1960", Ambience { winter: 1.0, night: 1.0, calls: [Near { gain: 0.0, pan: 0.0 }, Near { gain: 0.0, pan: 0.0 }, HERE], year: 1960, ..Default::default() }, 12.0),
        ("ambulance2005", Ambience { winter: 1.0, night: 1.0, calls: [Near { gain: 0.0, pan: 0.0 }, Near { gain: 0.0, pan: 0.0 }, HERE], year: 2005, ..Default::default() }, 12.0),
    ] {
        let mut s = Synth::new();
        s.music.on = false;
        s.amb = amb;
        s.smooth = amb;
        let pcm = run(&mut s, secs);
        wav(name, &pcm);
    }
}
