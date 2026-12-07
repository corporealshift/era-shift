//! Procedural sound: an ambient bed that follows the town (wind and birds in
//! the rail era, the bustle of a growing town, the hum and horns of the motor
//! age, the roar of a fire) plus short effects for events. Plain Rust with no
//! Godot types, so it can be tested; `lib.rs` pushes its frames into an
//! `AudioStreamGenerator`.

use std::f32::consts::TAU;

pub const RATE: f32 = 44100.0;

/// What the town sounds like right now. Values 0..1 unless noted.
#[derive(Clone, Copy, Default, Debug)]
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
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sfx {
    Click,
    Build,
    Bulldoze,
    Denied,
    FireBell,
    Whistle,
    EraChime,
    Offer,
    Cash,
}

struct Voice {
    sfx: Sfx,
    t: f32,
    len: f32,
    gain: f32,
}

/// One-pole low-pass filter.
#[derive(Default, Clone, Copy)]
struct Lp(f32);
impl Lp {
    fn run(&mut self, x: f32, a: f32) -> f32 {
        self.0 += a * (x - self.0);
        self.0
    }
}

pub struct Synth {
    rng: u32,
    pub amb: Ambience,
    smooth: Ambience,
    voices: Vec<Voice>,
    wind: [Lp; 2],
    wind_lfo: f32,
    bustle: [Lp; 2],
    hum: f32,
    hum_lp: Lp,
    roar: Lp,
    crackle: Lp,
    // Scheduled ambient events (seconds until next)
    next_bird: f32,
    bird: Option<(f32, f32, f32)>, // (t, len, base freq)
    next_horn: f32,
    horn: Option<(f32, f32)>,
    next_clop: f32,
    clops: Vec<f32>,
    next_whistle: f32,
    pub master: f32,
}

impl Default for Synth {
    fn default() -> Self {
        Self::new()
    }
}

impl Synth {
    pub fn new() -> Self {
        Synth {
            rng: 0x1234_5678,
            amb: Ambience::default(),
            smooth: Ambience::default(),
            voices: Vec::new(),
            wind: [Lp::default(); 2],
            wind_lfo: 0.0,
            bustle: [Lp::default(); 2],
            hum: 0.0,
            hum_lp: Lp::default(),
            roar: Lp::default(),
            crackle: Lp::default(),
            next_bird: 2.0,
            bird: None,
            next_horn: 6.0,
            horn: None,
            next_clop: 1.0,
            clops: Vec::new(),
            next_whistle: 25.0,
            master: 0.8,
        }
    }

    fn noise(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    fn rand01(&mut self) -> f32 {
        self.noise() * 0.5 + 0.5
    }

    pub fn play(&mut self, sfx: Sfx) {
        let (len, gain) = match sfx {
            Sfx::Click => (0.05, 0.25),
            Sfx::Build => (0.25, 0.4),
            Sfx::Bulldoze => (0.45, 0.45),
            Sfx::Denied => (0.22, 0.25),
            Sfx::FireBell => (1.6, 0.35),
            Sfx::Whistle => (1.6, 0.22),
            Sfx::EraChime => (2.2, 0.3),
            Sfx::Offer => (1.0, 0.28),
            Sfx::Cash => (0.35, 0.25),
        };
        // Don't stack the same long effect.
        if matches!(sfx, Sfx::FireBell | Sfx::Whistle | Sfx::EraChime) && self.voices.iter().any(|v| v.sfx == sfx) {
            return;
        }
        if self.voices.len() < 12 {
            self.voices.push(Voice { sfx, t: 0.0, len, gain });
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
        let quiet = if a.paused { 0.45 } else { 1.0 };
        let s = *s;
        let detail = 1.0 - 0.6 * s.height;

        let (mut l, mut r) = (0.0f32, 0.0f32);

        // Wind: slow-swelling low-passed noise, louder over an empty valley.
        self.wind_lfo += dt * 0.11;
        let swell = 0.6 + 0.4 * (self.wind_lfo * TAU).sin() * (self.wind_lfo * 0.37 * TAU).sin();
        let (n0, n1) = (self.noise(), self.noise());
        let wl = self.wind[0].run(n0, 0.008);
        let wr = self.wind[1].run(n1, 0.008);
        let wind_gain = (0.9 - 0.5 * s.town).max(0.25) * swell * (0.6 + 0.4 * s.height);
        l += wl * wind_gain * 1.6;
        r += wr * wind_gain * 1.6;

        // Town bustle: a soft band of noise, more people, more murmur.
        let (n2, n3) = (self.noise(), self.noise());
        let bl = self.bustle[0].run(n2, 0.06);
        let br = self.bustle[1].run(n3, 0.06);
        let bustle = 0.35 * s.town * detail;
        l += bl * bustle;
        r += br * bustle;

        // Motor hum: a low growl that rises with car traffic.
        self.hum += dt * (48.0 + 6.0 * (self.wind_lfo * 3.0).sin());
        let saw = 2.0 * self.hum.fract() - 1.0;
        let hn = self.noise();
        let hum = self.hum_lp.run(saw + 0.3 * hn, 0.02) * 0.10 * s.cars * s.town.max(0.3) * detail;
        l += hum;
        r += hum;

        // Fire: roar and crackle.
        if s.fires > 0.01 {
            let n = self.noise();
            let roar = self.roar.run(n, 0.03) * 0.25 * s.fires.min(2.0);
            let pop = if self.rand01() < 0.0015 * s.fires.min(2.0) { self.noise() * 1.5 } else { 0.0 };
            let c = self.crackle.run(pop, 0.6);
            l += roar + c * 0.5;
            r += roar * 0.9 + c * 0.35;
        }

        // Birds over a quiet rail-era town.
        self.next_bird -= dt;
        if self.next_bird <= 0.0 {
            let calm = (1.0 - s.cars) * (1.0 - 0.6 * s.town);
            self.next_bird = 1.5 + 6.0 * self.rand01() / (0.2 + calm);
            if a.paused || self.rand01() < calm {
                let f = 2600.0 + 1800.0 * self.rand01();
                self.bird = Some((0.0, 0.08 + 0.12 * self.rand01(), f));
            }
        }
        if let Some((t, len, f)) = self.bird.as_mut() {
            *t += dt;
            let p = *t / *len;
            let env = (p * (1.0 - p) * 4.0).max(0.0);
            let fr = *f * (1.0 + 0.25 * (p * 18.0).sin());
            let b = (*t * fr * TAU).sin() * env * 0.05 * detail;
            l += b * 0.7;
            r += b;
            if *t >= *len {
                self.bird = None;
            }
        }

        // Horse clops on the setts.
        self.next_clop -= dt;
        if self.next_clop <= 0.0 {
            self.next_clop = 0.7 + 2.5 * self.rand01() / (0.1 + s.horses);
            if self.rand01() < s.horses {
                self.clops = vec![0.0, -0.12, -0.31, -0.43];
            }
        }
        for c in self.clops.iter_mut() {
            *c += dt;
        }
        let mut clop = 0.0;
        for c in self.clops.clone() {
            if (0.0..0.03).contains(&c) {
                let env = 1.0 - c / 0.03;
                clop += ((c * 900.0 * TAU).sin() * 0.6 + self.noise() * 0.4) * env * env;
            }
        }
        self.clops.retain(|&c| c < 0.03);
        l += clop * 0.09 * detail;
        r += clop * 0.07 * detail;

        // Car horns, now and then.
        self.next_horn -= dt;
        if self.next_horn <= 0.0 {
            self.next_horn = 4.0 + 14.0 * self.rand01();
            if self.rand01() < s.cars * s.town * 1.3 {
                self.horn = Some((0.0, 0.18 + 0.25 * self.rand01()));
            }
        }
        if let Some((t, len)) = self.horn.as_mut() {
            *t += dt;
            let env = ((*t / 0.01).min(1.0)) * ((*len - *t) / 0.03).clamp(0.0, 1.0);
            let sq = |f: f32, t: f32| if (t * f).fract() < 0.5 { 1.0 } else { -1.0 };
            let h = (sq(392.0, *t) + sq(494.0, *t)) * 0.5 * env * 0.035 * detail;
            l += h * 0.5;
            r += h;
            if *t >= *len {
                self.horn = None;
            }
        }

        // A distant whistle from the railway.
        self.next_whistle -= dt;
        if self.next_whistle <= 0.0 {
            self.next_whistle = 30.0 + 40.0 * self.rand01();
            if self.rand01() < s.trains && !a.paused {
                self.play(Sfx::Whistle);
            }
        }

        // Effects
        let mut fx = 0.0;
        let mut i = 0;
        while i < self.voices.len() {
            let v = &self.voices[i];
            let (sfx, t, len, gain) = (v.sfx, v.t, v.len, v.gain);
            let x = self.voice(sfx, t, len) * gain;
            fx += x;
            self.voices[i].t += dt;
            if self.voices[i].t >= len {
                self.voices.swap_remove(i);
            } else {
                i += 1;
            }
        }
        l += fx;
        r += fx;

        let g = self.master * quiet;
        (soft_clip(l * g), soft_clip(r * g))
    }

    fn voice(&mut self, sfx: Sfx, t: f32, len: f32) -> f32 {
        let sin = |f: f32| (t * f * TAU).sin();
        let decay = |k: f32| (-t * k).exp();
        match sfx {
            Sfx::Click => sin(1400.0) * decay(80.0),
            Sfx::Build => {
                // Two knocks of a mallet on timber.
                let t2 = (t - 0.11).max(0.0);
                let knock = |tt: f32, f: f32| (tt * f * TAU).sin() * (-tt * 35.0).exp();
                knock(t, 180.0) + 0.7 * knock(t2, 210.0) * if t > 0.11 { 1.0 } else { 0.0 } + self.noise() * 0.3 * decay(60.0)
            }
            Sfx::Bulldoze => {
                let n = self.noise();
                (n * 0.7 + sin(55.0 + 20.0 * t) * 0.5) * decay(6.0) * (1.0 - t / len)
            }
            Sfx::Denied => (sin(150.0) + 0.5 * sin(157.0)) * if t < 0.09 || (0.12..0.21).contains(&t) { 0.6 } else { 0.0 },
            Sfx::FireBell => {
                // A hand-rung bell: strike every 0.4s, inharmonic partials.
                let tt = t % 0.4;
                let p = |f: f32, d: f32| (tt * f * TAU).sin() * (-tt * d).exp();
                (p(830.0, 6.0) + 0.6 * p(1390.0, 9.0) + 0.35 * p(2210.0, 14.0)) * 0.6
            }
            Sfx::Whistle => {
                // Steam whistle chord with a breathy onset.
                let env = (t / 0.12).min(1.0) * ((len - t) / 0.3).clamp(0.0, 1.0);
                let vib = 1.0 + 0.004 * (t * 6.0 * TAU).sin();
                let chord = sin(466.0 * vib) + 0.8 * sin(587.0 * vib) + 0.6 * sin(698.0 * vib);
                (chord * 0.4 + self.noise() * 0.15) * env * 0.6
            }
            Sfx::EraChime => {
                // A rising arpeggio, like a town clock.
                let notes = [523.25, 659.25, 783.99, 1046.5];
                let mut out = 0.0;
                for (k, f) in notes.iter().enumerate() {
                    let tt = t - k as f32 * 0.28;
                    if tt > 0.0 {
                        out += ((tt * f * TAU).sin() + 0.3 * (tt * f * 2.0 * TAU).sin()) * (-tt * 2.2).exp();
                    }
                }
                out * 0.5
            }
            Sfx::Offer => {
                // Two-note fanfare.
                let f = if t < 0.25 { 392.0 } else { 523.25 };
                let tt = if t < 0.25 { t } else { t - 0.25 };
                let sq = if (tt * f).fract() < 0.5 { 1.0 } else { -1.0 };
                (sq * 0.3 + (tt * f * TAU).sin() * 0.7) * (-tt * 3.0).exp() * 0.7
            }
            Sfx::Cash => {
                let tt = t % 0.12;
                ((tt * 2100.0 * TAU).sin() + (tt * 3150.0 * TAU).sin()) * (-tt * 30.0).exp() * 0.5
            }
        }
    }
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

    #[test]
    fn ambience_is_audible_and_never_clips() {
        for amb in [
            Ambience { town: 0.0, ..Default::default() },
            Ambience { town: 1.0, horses: 1.0, trains: 1.0, ..Default::default() },
            Ambience { town: 1.0, cars: 1.0, fires: 3.0, ..Default::default() },
        ] {
            let mut s = Synth::new();
            s.amb = amb;
            s.smooth = amb;
            for sfx in [Sfx::Click, Sfx::Build, Sfx::Bulldoze, Sfx::FireBell, Sfx::EraChime, Sfx::Offer, Sfx::Whistle, Sfx::Cash, Sfx::Denied] {
                s.play(sfx);
            }
            let (rms, peak) = render(&mut s, 3.0);
            assert!(rms > 0.005, "{amb:?}: too quiet, rms {rms}");
            assert!(peak < 0.99, "{amb:?}: clipping, peak {peak}");
        }
    }

    #[test]
    fn fire_is_louder_than_calm() {
        let calm = Ambience { town: 0.5, ..Default::default() };
        let fire = Ambience { fires: 2.0, ..calm };
        let mut a = Synth::new();
        a.amb = calm;
        a.smooth = calm;
        let mut b = Synth::new();
        b.amb = fire;
        b.smooth = fire;
        assert!(render(&mut b, 2.0).0 > render(&mut a, 2.0).0 * 1.2);
    }
}

/// Render a listening preview: `PREVIEW_WAV=out.wav cargo test -p era-shift-godot preview -- --ignored`
#[cfg(test)]
#[test]
#[ignore]
fn preview() {
    let path = std::env::var("PREVIEW_WAV").unwrap_or_else(|_| "preview.wav".into());
    let mut s = Synth::new();
    let mut pcm: Vec<i16> = Vec::new();
    let scenes: [(f32, Ambience, &[(f32, Sfx)]); 5] = [
        (5.0, Ambience { town: 0.0, ..Default::default() }, &[(1.0, Sfx::Click), (2.0, Sfx::Build), (3.0, Sfx::Build)]),
        (7.0, Ambience { town: 0.6, horses: 0.8, trains: 1.0, ..Default::default() }, &[(1.0, Sfx::Whistle), (4.0, Sfx::Offer), (5.5, Sfx::Cash)]),
        (6.0, Ambience { town: 0.7, horses: 0.6, fires: 2.0, ..Default::default() }, &[(0.2, Sfx::FireBell)]),
        (4.0, Ambience { town: 0.8, horses: 0.3, cars: 0.2, ..Default::default() }, &[(0.3, Sfx::EraChime)]),
        (8.0, Ambience { town: 1.0, cars: 0.8, horses: 0.0, trains: 0.3, ..Default::default() }, &[(2.0, Sfx::Bulldoze), (4.0, Sfx::Denied)]),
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
