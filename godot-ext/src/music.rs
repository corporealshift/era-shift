//! Procedural & authored era-spanning soundtrack for Era Shift.
//!
//! Each era has multiple distinct composed themes with voice-led 7th/9th
//! chord progressions, idiomatic basslines, dynamic 32-bar arrangements
//! (intro -> A -> B -> breakdown -> A' climax -> cadence), and stateful DSP
//! instruments:
//!
//! - Karplus-Strong physical plucked strings (acoustic upright bass, electric
//!   guitar, acoustic guitar);
//! - Velocity-sensitive SVF-filtered detuned upright / honky-tonk piano and
//!   warm FM Fender Rhodes electric piano;
//! - Resonant filter-swept brass & woodwind sections with pitch scoop-in and
//!   breath chiff;
//! - Warm detuned analog poly-pads, Moog-style resonant synth bass, and
//!   analog leads/plucks;
//! - Band-pass sculpted acoustic & electronic drums (punchy kick, resonant
//!   snare, silky jazz brushes, 6-partial metallic ride/hats, claps, shaker);
//! - Tempo-synced stereo ping-pong tape delay and warm master bus saturation.
//!
//! Reactive to the town: softens and warms at night or during hard times
//! (Depression / Great Recession) and shifts smoothly across all five eras:
//!   - ..1914:  Ragtime & Parlor Jazz (honky-tonk stride piano, upright bass, woodblock)
//!   - 1915-44: Swing & Café Jazz (brass + clarinet harmonies, walking upright bass, brushes, ride)
//!   - 1945-69: Postwar Rock & Roll / Surf / Motown (Karplus-Strong twang guitar, boogie bass, backbeat)
//!   - 1970-99: Modern Jazz-Funk & Synth-Pop (Fender Rhodes, Moog synth bass, warm pads, syncopated lead)
//!   - 2000+:   Return to Town Nu-Jazz / Warm Chill-House (Rhodes, acoustic guitar, crisp percussion, plucks & bells)

use crate::dsp::{Lp, RATE, Rng, Svf, sin1};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Inst {
    Piano,
    HonkyPiano,
    Rhodes,
    Bass,
    Guitar,
    AcousticGuitar,
    Clarinet,
    Brass,
    Pad,
    Arp,
    Bell,
    Lead,
    Pluck,
    SynthBass,
    Kick,
    Snare,
    Brush,
    Hat,
    OpenHat,
    Ride,
    Clap,
    Shaker,
    Block,
}

impl Inst {
    /// How long the note rings on after release (seconds, 1/e).
    fn release(self) -> f32 {
        match self {
            Inst::Piano | Inst::HonkyPiano => 0.32,
            Inst::Rhodes => 0.45,
            Inst::Bass => 0.16,
            Inst::Guitar | Inst::AcousticGuitar => 0.35,
            Inst::Clarinet => 0.10,
            Inst::Brass => 0.11,
            Inst::Pad => 1.35,
            Inst::Arp => 0.14,
            Inst::Bell => 1.15,
            Inst::Lead => 0.12,
            Inst::Pluck => 0.22,
            Inst::SynthBass => 0.07,
            _ => 0.06,
        }
    }

    fn is_drum(self) -> bool {
        matches!(
            self,
            Inst::Kick | Inst::Snare | Inst::Brush | Inst::Hat | Inst::OpenHat | Inst::Ride | Inst::Clap | Inst::Shaker | Inst::Block
        )
    }

    fn delay_send(self) -> f32 {
        match self {
            Inst::Rhodes | Inst::Pluck | Inst::Bell | Inst::Arp => 0.24,
            Inst::Guitar | Inst::AcousticGuitar | Inst::Lead => 0.18,
            Inst::Brass | Inst::Clarinet => 0.10,
            _ => 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Note {
    start: f64,
    dur: f32,
    freq: f32,
    vel: f32,
    inst: Inst,
    pan: f32,
}

/// A live sounding voice with its own filter / physical-string state.
struct Voice {
    note: Note,
    phase: f32,
    phase2: f32,
    phase3: f32,
    svf: Svf,
    svf2: Svf,
    lp: Lp,
    rng: Rng,
    /// Karplus-Strong delay line for plucked guitar / upright bass.
    ks: Vec<f32>,
    ks_pos: usize,
    ks_prev: f32,
    ks_damp: f32,
}

impl Voice {
    fn new(note: Note, seed: u32) -> Self {
        let mut rng = Rng(seed | 1);
        let (ks, ks_damp) = match note.inst {
            Inst::Guitar | Inst::AcousticGuitar | Inst::Bass => {
                let len = ((RATE / note.freq.max(32.0)).round() as usize).clamp(16, 1500);
                let mut buf = Vec::with_capacity(len);
                let mut lp = Lp(0.0);
                let alpha = match note.inst {
                    Inst::Bass => 0.16,
                    Inst::AcousticGuitar => 0.42,
                    _ => 0.62,
                };
                // Pick-position comb notch gives plucked strings realistic acoustic character.
                let pick = (len / 5).max(2);
                let mut raw = Vec::with_capacity(len);
                for i in 0..len {
                    let env = (1.0 - (i as f32 / len as f32) * 0.35).max(0.1);
                    raw.push(lp.run(rng.noise(), alpha) * env);
                }
                for i in 0..len {
                    let s = if i >= pick { raw[i] - 0.55 * raw[i - pick] } else { raw[i] };
                    buf.push(s * 1.4);
                }
                let mean = buf.iter().sum::<f32>() / len as f32;
                for x in &mut buf {
                    *x -= mean;
                }
                let damp = match note.inst {
                    Inst::Bass => 0.992,
                    Inst::AcousticGuitar => 0.9955,
                    _ => 0.9965,
                };
                (buf, damp)
            }
            _ => (Vec::new(), 0.0),
        };
        Voice {
            note,
            phase: 0.0,
            phase2: rng.unit() * 0.25,
            phase3: rng.unit() * 0.5,
            svf: Svf::default(),
            svf2: Svf::default(),
            lp: Lp::default(),
            rng,
            ks,
            ks_pos: 0,
            ks_prev: 0.0,
            ks_damp,
        }
    }

    #[inline]
    fn step(&mut self, age: f32, warmth: f32) -> f32 {
        let dt = 1.0 / RATE;
        let f = self.note.freq;
        let vel = self.note.vel;
        let att = |s: f32| (age / s).min(1.0);
        let tone_scale = 1.0 - 0.28 * warmth;

        match self.note.inst {
            Inst::Piano | Inst::HonkyPiano => {
                let honky = self.note.inst == Inst::HonkyPiano;
                let det = if honky { 0.0022 } else { 0.00055 };
                self.phase = (self.phase + f * dt).fract();
                self.phase2 = (self.phase2 + f * (1.0 + det) * dt).fract();
                self.phase3 = (self.phase3 + f * (1.0 - det * 0.85) * dt).fract();
                let k = (f / 261.6).powf(0.45);
                let mut s = 0.0;
                for (p, w) in [(self.phase, 0.50), (self.phase2, 0.28), (self.phase3, 0.22)] {
                    s += w
                        * (sin1(p) * (-age * 0.85 * k).exp()
                            + 0.48 * sin1(p * 2.0006) * (-age * 1.55 * k).exp()
                            + 0.24 * sin1(p * 3.0018) * (-age * 2.4 * k).exp()
                            + 0.12 * sin1(p * 4.004) * (-age * 3.4 * k).exp()
                            + 0.06 * sin1(p * 5.008) * (-age * 4.6 * k).exp());
                }
                let hammer = if age < 0.014 {
                    self.svf2.run(self.rng.noise(), (1200.0 + vel * 1800.0) * tone_scale, 0.9).1 * (1.0 - age / 0.014) * 0.35
                } else {
                    0.0
                };
                let fc = ((750.0 + 3600.0 * vel * (-age * 2.6).exp()) * tone_scale).clamp(300.0, 7500.0);
                let out = self.svf.run(s + hammer, fc, 0.72).0;
                out * 0.68 * att(0.003)
            }
            Inst::Rhodes => {
                self.phase = (self.phase + f * dt).fract();
                let tine_mod = (0.45 + 0.95 * vel) * (-age * 7.5).exp();
                let body = sin1(self.phase + tine_mod * sin1(self.phase * 7.0)) * (-age * 0.95).exp();
                let warm2 = 0.24 * sin1(self.phase * 2.0) * (-age * 1.8).exp();
                let bark = 0.10 * sin1(self.phase * 3.0) * (-age * 4.5).exp() * vel;
                let trem = 0.90 + 0.10 * sin1(age * 4.2);
                let fc = ((1100.0 + 2800.0 * (-age * 3.2).exp()) * tone_scale).clamp(400.0, 6500.0);
                self.svf.run(body + warm2 + bark, fc, 0.7).0 * 0.62 * trem * att(0.004)
            }
            Inst::Guitar | Inst::AcousticGuitar | Inst::Bass => {
                let len = self.ks.len();
                let cur = self.ks[self.ks_pos];
                let avg = match self.note.inst {
                    Inst::Bass => 0.38 * cur + 0.62 * self.ks_prev,
                    Inst::AcousticGuitar => 0.50 * cur + 0.50 * self.ks_prev,
                    _ => 0.58 * cur + 0.42 * self.ks_prev,
                };
                self.ks_prev = cur;
                self.ks[self.ks_pos] = avg * self.ks_damp;
                self.ks_pos = (self.ks_pos + 1) % len;

                let out = match self.note.inst {
                    Inst::Bass => {
                        self.phase = (self.phase + f * dt).fract();
                        let sub = sin1(self.phase) * (-age * 2.2).exp() * 0.42;
                        let fc = (520.0 + 900.0 * (-age * 6.0).exp()) * tone_scale;
                        self.svf.run(cur * 0.95 + sub, fc.clamp(180.0, 2400.0), 0.85).0 * 1.25
                    }
                    Inst::AcousticGuitar => {
                        let fc = (1600.0 + 2400.0 * (-age * 3.5).exp()) * tone_scale;
                        self.svf.run(cur, fc.clamp(500.0, 5800.0), 0.78).0 * 0.95
                    }
                    _ => {
                        let fc = (1900.0 + 2600.0 * (-age * 2.8).exp()) * tone_scale;
                        let f_sig = self.svf.run(cur, fc.clamp(600.0, 6200.0), 0.95).0;
                        (f_sig * 1.35).tanh() * 0.80
                    }
                };
                out * att(0.002)
            }
            Inst::Brass => {
                let scoop = 1.0 - 0.020 * (-age * 45.0).exp();
                let vib = 1.0 + 0.0055 * sin1(age * 5.4) * ((age - 0.14).max(0.0) / 0.22).min(1.0);
                let ff = f * scoop * vib;
                self.phase = (self.phase + ff * dt).fract();
                self.phase2 = (self.phase2 + ff * 1.0035 * dt).fract();
                let saw = (self.phase * 2.0 - 1.0) * 0.6 + (self.phase2 * 2.0 - 1.0) * 0.4;
                let breath = self.svf2.run(self.rng.noise(), 1800.0, 1.2).1 * 0.09 * (-age * 14.0).exp();
                let flare = (age / 0.065).min(1.0) * (0.65 + 0.35 * (-age * 1.8).exp());
                let fc = ((420.0 + (1950.0 + 950.0 * vel) * flare) * tone_scale).clamp(280.0, 4800.0);
                let out = self.svf.run(saw + breath, fc, 1.15).0;
                (out * 0.9).tanh() * 0.62 * att(0.018)
            }
            Inst::Clarinet => {
                let vib = 1.0 + 0.0045 * sin1(age * 5.1) * ((age - 0.16).max(0.0) / 0.25).min(1.0);
                self.phase = (self.phase + f * vib * dt).fract();
                let raw = sin1(self.phase) + 0.42 * sin1(self.phase * 3.0) + 0.18 * sin1(self.phase * 5.0) + 0.08 * sin1(self.phase * 7.0);
                let chiff = self.svf2.run(self.rng.noise(), 2400.0, 1.5).1 * 0.12 * (-age * 26.0).exp();
                let fc = ((1100.0 + 1300.0 * (age / 0.08).min(1.0)) * tone_scale).clamp(400.0, 3800.0);
                self.svf.run(raw * 0.55 + chiff, fc, 0.9).0 * 0.58 * att(0.032)
            }
            Inst::Pad => {
                self.phase = (self.phase + f * dt).fract();
                self.phase2 = (self.phase2 + f * 1.0042 * dt).fract();
                self.phase3 = (self.phase3 + f * 0.9958 * dt).fract();
                let s = ((self.phase * 2.0 - 1.0) + (self.phase2 * 2.0 - 1.0) + (self.phase3 * 2.0 - 1.0)) * 0.33;
                let sweep = 0.5 + 0.5 * sin1(age * 0.25);
                let fc = ((520.0 + 680.0 * sweep) * tone_scale).clamp(240.0, 2200.0);
                self.svf.run(s, fc, 0.72).0 * 0.52 * att(0.32)
            }
            Inst::SynthBass => {
                self.phase = (self.phase + f * dt).fract();
                self.phase2 = (self.phase2 + f * 0.5 * dt).fract();
                let saw = self.phase * 2.0 - 1.0;
                let sub = if self.phase2 < 0.5 { 0.55 } else { -0.55 };
                let env = (-age * 11.5).exp();
                let fc = ((180.0 + (2200.0 * vel + 600.0) * env) * tone_scale).clamp(120.0, 4200.0);
                let out = self.svf.run(saw * 0.72 + sub * 0.45, fc, 2.1).0;
                (out * 1.2).tanh() * 0.68 * att(0.003)
            }
            Inst::Lead => {
                let vib = 1.0 + 0.005 * sin1(age * 5.6) * ((age - 0.14).max(0.0) / 0.22).min(1.0);
                self.phase = (self.phase + f * vib * dt).fract();
                self.phase2 = (self.phase2 + f * vib * 1.004 * dt).fract();
                let pw = 0.42 + 0.16 * sin1(age * 2.2);
                let sq = if self.phase < pw { 0.6 } else { -0.6 };
                let saw = (self.phase2 * 2.0 - 1.0) * 0.5;
                let fc = ((650.0 + 2400.0 * (-age * 4.5).exp() + 800.0 * vel) * tone_scale).clamp(320.0, 5200.0);
                self.svf.run(sq + saw, fc, 1.35).0 * 0.52 * att(0.008)
            }
            Inst::Pluck => {
                self.phase = (self.phase + f * dt).fract();
                self.phase2 = (self.phase2 + f * 1.0025 * dt).fract();
                let saw = (self.phase * 2.0 - 1.0) * 0.55 + (self.phase2 * 2.0 - 1.0) * 0.45;
                let env = (-age * 12.0).exp();
                let fc = ((420.0 + 3600.0 * env) * tone_scale).clamp(240.0, 6200.0);
                self.svf.run(saw, fc, 1.2).0 * (-age * 2.8).exp() * 0.75 * att(0.002)
            }
            Inst::Arp => {
                self.phase = (self.phase + f * dt).fract();
                let saw = self.phase * 2.0 - 1.0;
                let fc = ((550.0 + 2600.0 * (-age * 14.0).exp()) * tone_scale).clamp(280.0, 5000.0);
                self.svf.run(saw, fc, 1.4).0 * (-age * 5.2).exp() * 0.55 * att(0.002)
            }
            Inst::Bell => {
                self.phase = (self.phase + f * dt).fract();
                let s = sin1(self.phase + 0.55 * (-age * 3.2).exp() * sin1(self.phase * 3.0))
                    + 0.25 * sin1(self.phase * 2.0) * (-age * 2.4).exp();
                s * (-age * 1.25).exp() * 0.52 * att(0.002)
            }
            Inst::Kick => {
                let freq = 46.0 + 115.0 * (-age * 36.0).exp();
                self.phase = (self.phase + freq * dt).fract();
                let body = sin1(self.phase) * (-age * 7.8).exp();
                let click = self.svf.run(self.rng.noise(), 1600.0, 0.9).0 * (-age * 180.0).exp() * 0.45;
                ((body + click) * 1.25).tanh() * 0.95
            }
            Inst::Snare => {
                let freq = 175.0 + 75.0 * (-age * 42.0).exp();
                self.phase = (self.phase + freq * dt).fract();
                self.phase2 = (self.phase2 + 292.0 * dt).fract();
                let shell = (sin1(self.phase) * 0.55 + sin1(self.phase2) * 0.22) * (-age * 20.0).exp();
                let wires = self.svf.run(self.rng.noise(), 2400.0, 0.75).1 * (-age * 14.5).exp() * 0.95;
                let snap = self.svf2.run(self.rng.noise(), 5200.0, 0.9).2 * (-age * 55.0).exp() * 0.35;
                (shell + wires + snap) * 0.85
            }
            Inst::Brush => {
                let env = att(0.018) * (-age * 8.5).exp();
                let swish = self.svf.run(self.rng.noise(), 3800.0 + 1200.0 * (-age * 12.0).exp(), 0.7).1;
                swish * env * 0.72
            }
            Inst::Hat => {
                let metal = metallic(age, 1.0) * 0.45 + self.svf.run(self.rng.noise(), 7800.0, 0.8).2 * 0.65;
                metal * (-age * 62.0).exp() * 0.62 * att(0.001)
            }
            Inst::OpenHat => {
                let metal = metallic(age, 1.04) * 0.42 + self.svf.run(self.rng.noise(), 7200.0, 0.75).2 * 0.65;
                metal * (-age * 8.2).exp() * 0.52 * att(0.002)
            }
            Inst::Ride => {
                let ping = (sin1(age * 2860.0) * 0.35 + sin1(age * 4320.0) * 0.28 + sin1(age * 6180.0) * 0.16) * (-age * 5.2).exp();
                let wash = (metallic(age, 0.82) * 0.35 + self.svf.run(self.rng.noise(), 6400.0, 0.7).2 * 0.45) * (-age * 3.8).exp();
                (ping * 0.55 + wash * 0.65) * 0.68 * att(0.0015)
            }
            Inst::Clap => {
                let mut env = 0.0;
                for k in 0..4 {
                    let u = age - k as f32 * 0.0095;
                    if u >= 0.0 {
                        env += (-u * 140.0).exp();
                    }
                }
                env += 0.55 * (-age * 16.0).exp();
                self.svf.run(self.rng.noise(), 1350.0, 1.15).1 * env * 0.72
            }
            Inst::Shaker => {
                let env = att(0.012) * (-age * 34.0).exp();
                self.svf.run(self.rng.noise(), 6200.0, 1.1).1 * env * 0.55
            }
            Inst::Block => {
                let s = sin1(age * 790.0) * (-age * 48.0).exp() + 0.45 * sin1(age * 1510.0) * (-age * 78.0).exp();
                let click = self.lp.run(self.rng.noise(), 0.4) * (-age * 240.0).exp() * 0.25;
                (s + click) * 0.82 * att(0.001)
            }
        }
    }
}

/// Six-oscillator inharmonic bronze cymbal cluster.
#[inline]
fn metallic(a: f32, scale: f32) -> f32 {
    let f = [312.0, 456.0, 583.0, 749.0, 932.0, 1185.0];
    let mut s = 0.0;
    for &hz in &f {
        let p = (a * hz * scale).fract();
        s += if p < 0.5 { 1.0 } else { -1.0 };
    }
    s * (1.0 / 6.0)
}

/// Which style of music a year gets.
pub fn style_for_year(y: i32) -> usize {
    match y {
        ..1915 => 0,
        ..1945 => 1,
        ..1970 => 2,
        ..2000 => 3,
        _ => 4,
    }
}

fn hz(midi: i32) -> f32 {
    440.0 * 2f32.powf((midi - 69) as f32 / 12.0)
}

#[derive(Clone, Copy)]
struct Chord {
    root: i32,
    tones: [i32; 4],
}

const fn ch(root: i32, a: i32, b: i32, c: i32, d: i32) -> Chord {
    Chord { root, tones: [a, b, c, d] }
}

const fn maj6(r: i32) -> Chord { ch(r, 0, 4, 7, 9) }
const fn maj7(r: i32) -> Chord { ch(r, 0, 4, 7, 11) }
const fn maj9(r: i32) -> Chord { ch(r, 0, 4, 11, 14) }
const fn dom7(r: i32) -> Chord { ch(r, 0, 4, 7, 10) }
const fn min7(r: i32) -> Chord { ch(r, 0, 3, 7, 10) }
const fn min9(r: i32) -> Chord { ch(r, 0, 3, 10, 14) }
const fn dim7(r: i32) -> Chord { ch(r, 0, 3, 6, 9) }

/// Voice-lead a chord smoothly into `[lo..=hi]`.
fn voice_lead(key_root: i32, chord: Chord, lo: i32, hi: i32) -> [i32; 4] {
    let mut out = [0; 4];
    for (k, &iv) in chord.tones.iter().enumerate() {
        let mut m = key_root + chord.root + iv;
        while m < lo {
            m += 12;
        }
        while m > hi {
            m -= 12;
        }
        out[k] = m;
    }
    out.sort();
    out
}

/// Authored 4-bar melodic phrase: (beat_pos in 0..16, length_beats, semitone_offset_from_key_root).
type Phrase = &'static [(f32, f32, i32)];

struct Theme {
    bpm: f32,
    swing: f32,
    roots: &'static [i32],
    a_chords: [Chord; 4],
    b_chords: [Chord; 4],
    a_melody: Phrase,
    a_answer: Phrase,
    b_melody: Phrase,
}

fn themes_for(style: usize) -> Vec<Theme> {
    match style {
        // 0: Ragtime & Parlor Jazz (1885-1914)
        0 => vec![
            Theme {
                bpm: 112.0,
                swing: 0.08,
                roots: &[58, 60, 62, 65],
                a_chords: [maj6(0), dom7(9), min7(2), dom7(7)],
                b_chords: [maj6(5), dim7(6), maj6(0), dom7(7)],
                a_melody: &[
                    (0.0, 0.5, 4), (0.5, 0.5, 7), (1.0, 0.5, 11), (1.5, 1.0, 12), (2.5, 0.5, 9), (3.0, 1.0, 7),
                    (4.0, 0.5, 6), (4.5, 0.5, 7), (5.0, 1.0, 9), (6.0, 0.5, 7), (6.5, 1.0, 4),
                    (8.0, 0.5, 2), (8.5, 0.5, 5), (9.0, 0.5, 9), (9.5, 1.0, 10), (10.5, 0.5, 9), (11.0, 1.0, 5),
                    (12.0, 0.5, 4), (12.5, 0.5, 5), (13.0, 0.5, 7), (13.5, 1.5, 11),
                ],
                a_answer: &[
                    (0.0, 0.5, 4), (0.5, 0.5, 7), (1.0, 0.5, 11), (1.5, 1.0, 12), (2.5, 0.5, 14), (3.0, 1.0, 16),
                    (4.0, 0.5, 15), (4.5, 0.5, 16), (5.0, 1.0, 13), (6.0, 0.5, 12), (6.5, 1.0, 9),
                    (8.0, 0.5, 5), (8.5, 0.5, 9), (9.0, 0.5, 12), (9.5, 1.0, 14), (10.5, 0.5, 12), (11.0, 1.0, 9),
                    (12.0, 0.5, 7), (12.5, 0.5, 11), (13.0, 0.5, 14), (13.5, 2.0, 12),
                ],
                b_melody: &[
                    (0.0, 0.5, 9), (0.5, 1.0, 12), (1.5, 0.5, 14), (2.0, 0.5, 12), (2.5, 1.0, 9),
                    (4.0, 0.5, 9), (4.5, 1.0, 12), (5.5, 0.5, 15), (6.0, 1.5, 12),
                    (8.0, 0.5, 7), (8.5, 0.5, 12), (9.0, 0.5, 16), (9.5, 1.0, 14), (10.5, 0.5, 12), (11.0, 1.0, 9),
                    (12.0, 0.5, 7), (12.5, 0.5, 6), (13.0, 0.5, 7), (13.5, 1.5, 11),
                ],
            },
            Theme {
                bpm: 118.0,
                swing: 0.05,
                roots: &[55, 58, 60, 62],
                a_chords: [maj6(0), maj6(5), maj6(0), dom7(7)],
                b_chords: [dom7(2), dom7(7), min7(9), dom7(7)],
                a_melody: &[
                    (0.5, 0.5, 7), (1.0, 0.5, 12), (1.5, 1.0, 16), (2.5, 0.5, 14), (3.0, 0.5, 12), (3.5, 0.5, 9),
                    (4.0, 0.5, 8), (4.5, 1.0, 9), (5.5, 0.5, 12), (6.0, 1.5, 14),
                    (8.5, 0.5, 7), (9.0, 0.5, 12), (9.5, 1.0, 16), (10.5, 0.5, 12), (11.0, 1.0, 9),
                    (12.0, 0.5, 7), (12.5, 0.5, 9), (13.0, 0.5, 11), (13.5, 1.5, 14),
                ],
                a_answer: &[
                    (0.5, 0.5, 7), (1.0, 0.5, 12), (1.5, 1.0, 16), (2.5, 0.5, 15), (3.0, 0.5, 16), (3.5, 0.5, 19),
                    (4.0, 0.5, 17), (4.5, 1.0, 14), (5.5, 0.5, 12), (6.0, 1.5, 9),
                    (8.0, 0.5, 7), (8.5, 0.5, 11), (9.0, 0.5, 12), (9.5, 1.0, 16), (10.5, 0.5, 14), (11.0, 0.5, 12),
                    (12.0, 0.5, 11), (12.5, 0.5, 14), (13.0, 1.0, 12),
                ],
                b_melody: &[
                    (0.0, 0.5, 14), (0.5, 0.5, 18), (1.0, 1.0, 21), (2.0, 0.5, 19), (2.5, 1.0, 18),
                    (4.0, 0.5, 14), (4.5, 0.5, 17), (5.0, 1.0, 19), (6.0, 1.5, 17),
                    (8.0, 0.5, 16), (8.5, 0.5, 14), (9.0, 1.0, 12), (10.0, 0.5, 11), (10.5, 1.0, 9),
                    (12.0, 0.5, 11), (12.5, 0.5, 12), (13.0, 0.5, 14), (13.5, 1.5, 11),
                ],
            },
        ],

        // 1: Swing & Café Jazz (1915-1944)
        1 => vec![
            Theme {
                bpm: 138.0,
                swing: 0.34,
                roots: &[53, 55, 58, 60],
                a_chords: [maj7(0), min7(9), min7(2), dom7(7)],
                b_chords: [maj7(5), min7(5), maj7(0), dom7(7)],
                a_melody: &[
                    (0.0, 1.0, 11), (1.0, 0.5, 9), (1.5, 1.0, 7), (2.5, 0.5, 4), (3.0, 1.0, 7),
                    (4.5, 0.5, 9), (5.0, 0.5, 10), (5.5, 1.0, 12), (6.5, 1.0, 9),
                    (8.0, 0.5, 5), (8.5, 0.5, 7), (9.0, 1.0, 9), (10.5, 0.5, 12), (11.0, 1.0, 10),
                    (12.0, 0.5, 9), (12.5, 0.5, 7), (13.0, 1.5, 11),
                ],
                a_answer: &[
                    (0.0, 1.0, 11), (1.0, 0.5, 12), (1.5, 1.0, 14), (2.5, 0.5, 16), (3.0, 1.0, 14),
                    (4.5, 0.5, 12), (5.0, 0.5, 11), (5.5, 1.0, 9), (6.5, 1.0, 7),
                    (8.0, 0.5, 5), (8.5, 0.5, 9), (9.0, 1.0, 12), (10.0, 0.5, 14), (10.5, 1.0, 11),
                    (12.0, 0.5, 9), (12.5, 0.5, 11), (13.0, 2.0, 12),
                ],
                b_melody: &[
                    (0.0, 1.5, 16), (1.5, 0.5, 14), (2.0, 1.0, 12), (3.0, 1.0, 9),
                    (4.0, 1.5, 15), (5.5, 0.5, 14), (6.0, 1.5, 12),
                    (8.0, 0.5, 11), (8.5, 0.5, 12), (9.0, 1.0, 16), (10.5, 0.5, 14), (11.0, 1.0, 12),
                    (12.0, 0.5, 11), (12.5, 0.5, 9), (13.0, 1.5, 14),
                ],
            },
            Theme {
                bpm: 124.0,
                swing: 0.36,
                roots: &[53, 56, 58, 60],
                a_chords: [min7(2), dom7(7), maj7(0), dom7(9)],
                b_chords: [min7(2), dom7(7), min7(4), dom7(9)],
                a_melody: &[
                    (0.5, 0.5, 9), (1.0, 0.5, 12), (1.5, 1.5, 14), (3.0, 0.5, 12), (3.5, 0.5, 9),
                    (4.0, 1.0, 11), (5.0, 0.5, 10), (5.5, 1.5, 7),
                    (8.5, 0.5, 4), (9.0, 0.5, 7), (9.5, 1.5, 11), (11.0, 1.0, 9),
                    (12.5, 0.5, 7), (13.0, 0.5, 10), (13.5, 1.5, 13),
                ],
                a_answer: &[
                    (0.5, 0.5, 14), (1.0, 0.5, 17), (1.5, 1.5, 16), (3.0, 0.5, 14), (3.5, 0.5, 12),
                    (4.0, 1.0, 14), (5.0, 0.5, 11), (5.5, 1.5, 9),
                    (8.0, 0.5, 7), (8.5, 0.5, 11), (9.0, 1.0, 14), (10.5, 0.5, 16), (11.0, 1.0, 12),
                    (12.0, 0.5, 11), (12.5, 0.5, 9), (13.0, 2.0, 12),
                ],
                b_melody: &[
                    (0.0, 1.0, 17), (1.0, 0.5, 16), (1.5, 1.0, 14), (2.5, 1.0, 12),
                    (4.0, 1.0, 14), (5.0, 0.5, 12), (5.5, 1.5, 11),
                    (8.0, 0.5, 11), (8.5, 0.5, 14), (9.0, 1.0, 16), (10.5, 1.0, 14),
                    (12.0, 0.5, 13), (12.5, 0.5, 14), (13.0, 1.5, 16),
                ],
            },
        ],

        // 2: Postwar Rock & Roll / Surf / Motown (1945-1969)
        2 => vec![
            Theme {
                bpm: 146.0,
                swing: 0.18,
                roots: &[52, 55, 57, 60],
                a_chords: [maj6(0), maj6(0), dom7(5), dom7(7)],
                b_chords: [dom7(5), dom7(5), maj6(0), dom7(7)],
                a_melody: &[
                    (0.0, 0.5, 7), (0.5, 0.5, 10), (1.0, 0.5, 11), (1.5, 1.0, 12), (2.5, 0.5, 12), (3.0, 1.0, 9),
                    (4.0, 0.5, 7), (4.5, 0.5, 4), (5.0, 1.0, 7), (6.5, 1.0, 12),
                    (8.0, 0.5, 12), (8.5, 0.5, 14), (9.0, 0.5, 15), (9.5, 1.0, 16), (10.5, 0.5, 14), (11.0, 1.0, 12),
                    (12.0, 0.5, 14), (12.5, 0.5, 12), (13.0, 0.5, 11), (13.5, 1.5, 7),
                ],
                a_answer: &[
                    (0.0, 0.5, 7), (0.5, 0.5, 10), (1.0, 0.5, 11), (1.5, 1.0, 12), (2.5, 0.5, 14), (3.0, 1.0, 16),
                    (4.0, 0.5, 15), (4.5, 0.5, 16), (5.0, 1.0, 19), (6.5, 1.0, 16),
                    (8.0, 0.5, 14), (8.5, 0.5, 12), (9.0, 1.0, 9), (10.5, 0.5, 12), (11.0, 1.0, 14),
                    (12.0, 0.5, 11), (12.5, 0.5, 14), (13.0, 2.0, 12),
                ],
                b_melody: &[
                    (0.0, 1.0, 17), (1.0, 0.5, 16), (1.5, 1.0, 14), (2.5, 0.5, 12), (3.0, 1.0, 9),
                    (4.0, 0.5, 12), (4.5, 0.5, 14), (5.0, 1.0, 15), (6.0, 1.5, 14),
                    (8.0, 0.5, 12), (8.5, 0.5, 14), (9.0, 1.0, 16), (10.5, 0.5, 14), (11.0, 1.0, 12),
                    (12.0, 0.5, 11), (12.5, 0.5, 12), (13.0, 1.5, 14),
                ],
            },
            Theme {
                bpm: 132.0,
                swing: 0.08,
                roots: &[53, 55, 57, 60],
                a_chords: [maj6(0), min7(9), maj6(5), dom7(7)],
                b_chords: [min7(2), dom7(7), maj6(0), dom7(7)],
                a_melody: &[
                    (0.0, 1.0, 12), (1.0, 0.5, 14), (1.5, 1.0, 16), (2.5, 1.0, 12),
                    (4.0, 0.5, 12), (4.5, 0.5, 14), (5.0, 1.0, 16), (6.0, 1.5, 19),
                    (8.0, 0.5, 17), (8.5, 0.5, 16), (9.0, 1.0, 14), (10.5, 1.0, 12),
                    (12.0, 0.5, 14), (12.5, 0.5, 12), (13.0, 1.5, 11),
                ],
                a_answer: &[
                    (0.0, 1.0, 16), (1.0, 0.5, 14), (1.5, 1.0, 12), (2.5, 1.0, 9),
                    (4.0, 0.5, 12), (4.5, 0.5, 14), (5.0, 1.0, 16), (6.0, 1.5, 14),
                    (8.0, 0.5, 12), (8.5, 0.5, 14), (9.0, 1.0, 17), (10.0, 0.5, 16), (10.5, 1.0, 14),
                    (12.0, 0.5, 11), (12.5, 0.5, 14), (13.0, 2.0, 12),
                ],
                b_melody: &[
                    (0.0, 0.5, 14), (0.5, 0.5, 16), (1.0, 1.0, 17), (2.0, 0.5, 16), (2.5, 1.0, 14),
                    (4.0, 0.5, 14), (4.5, 0.5, 16), (5.0, 1.0, 19), (6.0, 1.5, 17),
                    (8.0, 0.5, 16), (8.5, 0.5, 14), (9.0, 1.0, 12), (10.5, 1.0, 16),
                    (12.0, 0.5, 14), (12.5, 0.5, 12), (13.0, 1.5, 14),
                ],
            },
        ],

        // 3: Modern Jazz-Funk & 80s Synth-Pop (1970-1999)
        3 => vec![
            Theme {
                bpm: 114.0,
                swing: 0.04,
                roots: &[50, 52, 55, 57],
                a_chords: [min9(9), maj9(5), maj9(0), dom7(7)],
                b_chords: [min9(2), min9(4), maj9(5), dom7(7)],
                a_melody: &[
                    (0.0, 0.75, 12), (0.75, 0.75, 16), (1.5, 1.0, 14), (2.5, 0.5, 12), (3.0, 1.0, 9),
                    (4.5, 0.5, 12), (5.0, 0.75, 14), (5.75, 0.75, 16), (6.5, 1.0, 12),
                    (8.0, 0.75, 16), (8.75, 0.75, 19), (9.5, 1.0, 16), (10.5, 0.5, 14), (11.0, 1.0, 12),
                    (12.5, 0.5, 11), (13.0, 0.75, 14), (13.75, 1.5, 11),
                ],
                a_answer: &[
                    (0.0, 0.75, 12), (0.75, 0.75, 16), (1.5, 1.0, 19), (2.5, 0.5, 16), (3.0, 1.0, 14),
                    (4.5, 0.5, 12), (5.0, 0.75, 14), (5.75, 0.75, 17), (6.5, 1.0, 16),
                    (8.0, 0.75, 14), (8.75, 0.75, 16), (9.5, 1.0, 19), (10.5, 0.5, 16), (11.0, 1.0, 14),
                    (12.0, 0.5, 12), (12.5, 0.5, 14), (13.0, 2.0, 12),
                ],
                b_melody: &[
                    (0.0, 1.0, 17), (1.0, 0.5, 16), (1.5, 1.0, 14), (2.5, 1.0, 12),
                    (4.0, 1.0, 16), (5.0, 0.5, 14), (5.5, 1.5, 11),
                    (8.0, 0.75, 12), (8.75, 0.75, 14), (9.5, 1.0, 16), (10.5, 1.0, 17),
                    (12.0, 0.5, 16), (12.5, 0.5, 14), (13.0, 1.5, 14),
                ],
            },
            Theme {
                bpm: 120.0,
                swing: 0.0,
                roots: &[52, 55, 57, 59],
                a_chords: [maj9(0), dom7(7), min9(9), maj9(5)],
                b_chords: [min9(2), maj9(5), min9(9), dom7(7)],
                a_melody: &[
                    (0.5, 0.5, 16), (1.0, 0.5, 14), (1.5, 1.0, 12), (2.5, 0.5, 14), (3.0, 1.0, 16),
                    (4.5, 0.5, 14), (5.0, 0.5, 12), (5.5, 1.5, 11),
                    (8.5, 0.5, 12), (9.0, 0.5, 14), (9.5, 1.0, 16), (10.5, 0.5, 19), (11.0, 1.0, 16),
                    (12.5, 0.5, 14), (13.0, 0.5, 12), (13.5, 1.5, 9),
                ],
                a_answer: &[
                    (0.5, 0.5, 16), (1.0, 0.5, 19), (1.5, 1.0, 21), (2.5, 0.5, 19), (3.0, 1.0, 16),
                    (4.5, 0.5, 14), (5.0, 0.5, 16), (5.5, 1.5, 14),
                    (8.0, 0.5, 12), (8.5, 0.5, 14), (9.0, 1.0, 16), (10.5, 0.5, 14), (11.0, 1.0, 12),
                    (12.0, 0.5, 11), (12.5, 0.5, 14), (13.0, 2.0, 12),
                ],
                b_melody: &[
                    (0.0, 0.75, 14), (0.75, 0.75, 17), (1.5, 1.0, 16), (2.5, 1.0, 14),
                    (4.0, 0.75, 12), (4.75, 0.75, 16), (5.5, 1.5, 14),
                    (8.0, 0.75, 12), (8.75, 0.75, 16), (9.5, 1.0, 19), (10.5, 1.0, 16),
                    (12.0, 0.5, 14), (12.5, 0.5, 16), (13.0, 1.5, 14),
                ],
            },
        ],

        // 4: Return to Town — Warm Indie-Electronic / Nu-Jazz (2000+)
        _ => vec![
            Theme {
                bpm: 112.0,
                swing: 0.05,
                roots: &[52, 55, 57, 60],
                a_chords: [maj9(5), maj6(7), min9(9), maj9(0)],
                b_chords: [min9(2), min9(4), maj9(5), maj6(7)],
                a_melody: &[
                    (0.0, 0.75, 16), (0.75, 0.75, 14), (1.5, 1.0, 12), (2.5, 0.5, 9), (3.0, 1.0, 12),
                    (4.0, 0.75, 14), (4.75, 0.75, 16), (5.5, 1.5, 19),
                    (8.0, 0.75, 16), (8.75, 0.75, 14), (9.5, 1.0, 12), (10.5, 0.5, 14), (11.0, 1.0, 16),
                    (12.5, 0.75, 14), (13.25, 0.75, 12), (14.0, 1.5, 11),
                ],
                a_answer: &[
                    (0.0, 0.75, 16), (0.75, 0.75, 19), (1.5, 1.0, 21), (2.5, 0.5, 19), (3.0, 1.0, 16),
                    (4.0, 0.75, 14), (4.75, 0.75, 16), (5.5, 1.5, 14),
                    (8.0, 0.75, 12), (8.75, 0.75, 14), (9.5, 1.0, 16), (10.5, 0.5, 19), (11.0, 1.0, 16),
                    (12.0, 0.75, 14), (12.75, 0.75, 12), (13.5, 2.0, 12),
                ],
                b_melody: &[
                    (0.0, 1.0, 17), (1.0, 0.5, 16), (1.5, 1.0, 14), (2.5, 1.0, 12),
                    (4.0, 1.0, 16), (5.0, 0.5, 14), (5.5, 1.5, 11),
                    (8.0, 0.75, 12), (8.75, 0.75, 14), (9.5, 1.0, 16), (10.5, 1.0, 19),
                    (12.0, 0.75, 16), (12.75, 0.75, 14), (13.5, 1.5, 14),
                ],
            },
            Theme {
                bpm: 118.0,
                swing: 0.0,
                roots: &[53, 55, 57, 60],
                a_chords: [maj9(0), min9(4), min9(9), maj9(5)],
                b_chords: [maj9(5), maj6(7), min9(9), maj6(7)],
                a_melody: &[
                    (0.5, 0.5, 12), (1.0, 0.75, 16), (1.75, 0.75, 14), (2.5, 1.0, 12),
                    (4.5, 0.5, 11), (5.0, 0.75, 14), (5.75, 0.75, 16), (6.5, 1.0, 11),
                    (8.5, 0.5, 12), (9.0, 0.75, 16), (9.75, 0.75, 19), (10.5, 1.0, 16),
                    (12.0, 0.75, 14), (12.75, 0.75, 12), (13.5, 1.5, 9),
                ],
                a_answer: &[
                    (0.5, 0.5, 16), (1.0, 0.75, 19), (1.75, 0.75, 21), (2.5, 1.0, 19),
                    (4.5, 0.5, 16), (5.0, 0.75, 19), (5.75, 0.75, 16), (6.5, 1.0, 14),
                    (8.5, 0.5, 12), (9.0, 0.75, 14), (9.75, 0.75, 16), (10.5, 1.0, 14),
                    (12.0, 0.75, 14), (12.75, 0.75, 16), (13.5, 2.0, 12),
                ],
                b_melody: &[
                    (0.0, 0.75, 17), (0.75, 0.75, 16), (1.5, 1.0, 14), (2.5, 1.0, 12),
                    (4.0, 0.75, 14), (4.75, 0.75, 16), (5.5, 1.5, 19),
                    (8.0, 0.75, 16), (8.75, 0.75, 14), (9.5, 1.0, 12), (10.5, 1.0, 16),
                    (12.0, 0.75, 14), (12.75, 0.75, 16), (13.5, 1.5, 14),
                ],
            },
        ],
    }
}

/// Tempo-synced stereo ping-pong tape echo (warm low-passed repeats).
struct StereoDelay {
    l: Vec<f32>,
    r: Vec<f32>,
    pos: usize,
    tap_l: usize,
    tap_r: usize,
    lp_l: Lp,
    lp_r: Lp,
}

impl StereoDelay {
    fn new() -> Self {
        let cap = (RATE as usize) * 2;
        StereoDelay {
            l: vec![0.0; cap],
            r: vec![0.0; cap],
            pos: 0,
            tap_l: (RATE * 0.375) as usize,
            tap_r: (RATE * 0.500) as usize,
            lp_l: Lp::default(),
            lp_r: Lp::default(),
        }
    }

    fn set_bpm(&mut self, bpm: f32) {
        let beat = 60.0 / bpm.max(60.0);
        let cap = self.l.len() - 1;
        self.tap_l = ((beat * 0.75 * RATE) as usize).clamp(1000, cap);
        self.tap_r = ((beat * 1.0 * RATE) as usize).clamp(1000, cap);
    }

    #[inline]
    fn run(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let cap = self.l.len();
        let rl = self.l[(self.pos + cap - self.tap_l) % cap];
        let rr = self.r[(self.pos + cap - self.tap_r) % cap];
        let fl = self.lp_l.run(rl, 0.32);
        let fr = self.lp_r.run(rr, 0.32);
        self.l[self.pos] = in_l + fr * 0.34;
        self.r[self.pos] = in_r + fl * 0.34;
        self.pos = (self.pos + 1) % cap;
        (fl, fr)
    }
}

pub struct Music {
    rng: Rng,
    /// The town's year: picked up when the next piece starts.
    pub year: i32,
    /// Reactive town mood (0..1): softens percussion and warms filters at night
    /// or during economic hard times.
    pub night: f32,
    pub hard_times: f32,
    pub on: bool,
    pub volume: f32,
    gain: f32,
    t: f64,
    queue: Vec<Note>,
    active: Vec<Voice>,
    next_piece: f64,
    style: usize,
    theme_idx: usize,
    delay: StereoDelay,
    voice_seq: u32,
}

impl Default for Music {
    fn default() -> Self {
        Self::new()
    }
}

impl Music {
    pub fn new() -> Self {
        Music {
            rng: Rng(0x9e37_79b9),
            year: 1885,
            night: 0.0,
            hard_times: 0.0,
            on: true,
            volume: 0.6,
            gain: 0.0,
            t: 0.0,
            queue: Vec::new(),
            active: Vec::new(),
            next_piece: 2.5,
            style: 0,
            theme_idx: 0,
            delay: StereoDelay::new(),
            voice_seq: 1,
        }
    }

    /// Mix in seeds from elsewhere so two games don't play the same tunes.
    pub fn reseed(&mut self, seed: u32) {
        self.rng = Rng(seed | 1);
    }

    /// Whether a piece is playing (or about to).
    pub fn playing(&self) -> bool {
        !self.queue.is_empty() || !self.active.is_empty()
    }

    /// Start the next piece now (tests).
    #[cfg(test)]
    pub fn start_now(&mut self) {
        self.next_piece = self.t;
    }

    /// Next stereo frame and how much of it to send to the reverb.
    pub fn frame(&mut self) -> (f32, f32, f32) {
        self.t += 1.0 / RATE as f64;
        let target = if self.on { self.volume } else { 0.0 };
        self.gain += (target - self.gain) * 0.00025;
        if !self.on {
            if self.gain < 0.002 && self.playing() {
                self.queue.clear();
                self.active.clear();
                self.next_piece = self.t + 2.0;
            }
            if !self.playing() {
                return (0.0, 0.0, 0.0);
            }
        } else if self.t >= self.next_piece && !self.playing() {
            let end = self.compose(self.t + 0.05);
            self.next_piece = end + 10.0 + 14.0 * self.rng.unit() as f64;
        }
        while self.queue.last().is_some_and(|n| n.start <= self.t) {
            let n = self.queue.pop().unwrap();
            self.voice_seq = self.voice_seq.wrapping_add(1);
            self.active.push(Voice::new(n, self.voice_seq.wrapping_mul(0x9E37_79B9) ^ self.rng.0));
        }

        let warmth = (self.night * 0.65 + self.hard_times * 0.75).clamp(0.0, 1.0);
        let drum_mood = 1.0 - 0.30 * warmth;
        let (mut l, mut r, mut dry, mut dl, mut dr) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
        let t = self.t;
        self.active.retain_mut(|v| {
            let age = (t - v.note.start) as f32;
            let rel = v.note.inst.release();
            if age > v.note.dur + 5.5 * rel {
                return false;
            }
            let mut s = v.step(age, warmth) * v.note.vel;
            if v.note.inst.is_drum() {
                s *= drum_mood;
            }
            if age > v.note.dur {
                s *= (-(age - v.note.dur) / rel).exp();
            }
            let pl = 0.5 - 0.38 * v.note.pan;
            let pr = 0.5 + 0.38 * v.note.pan;
            l += s * pl;
            r += s * pr;
            let ds = v.note.inst.delay_send();
            if ds > 0.0 {
                dl += s * ds * pl;
                dr += s * ds * pr;
            }
            if matches!(v.note.inst, Inst::Kick | Inst::Bass | Inst::SynthBass) {
                dry += s;
            }
            true
        });

        let (echo_l, echo_r) = self.delay.run(dl, dr);
        l += echo_l * 0.55;
        r += echo_r * 0.55;

        let style_gain = [0.95, 0.88, 0.84, 0.88, 0.90][self.style];
        let g = self.gain * 0.66 * style_gain;
        let out_l = (l * g * 1.15).tanh() * 0.86;
        let out_r = (r * g * 1.15).tanh() * 0.86;
        let send = ((out_l + out_r) * 0.5 - dry * g * 0.45) * 0.82;
        (out_l, out_r, send)
    }

    /// Compose a full 32-bar arrangement starting at `start`; returns end time.
    fn compose(&mut self, start: f64) -> f64 {
        let si = style_for_year(self.year);
        self.style = si;
        let themes = themes_for(si);
        self.theme_idx = (self.theme_idx + 1 + self.rng.below(themes.len())) % themes.len();
        let th = &themes[self.theme_idx];
        let rng = &mut self.rng;
        let root = *rng.pick(th.roots);
        let mood_slow = 1.0 - 0.06 * (self.night * 0.5 + self.hard_times * 0.8).min(1.0);
        let bpm = th.bpm * mood_slow;
        self.delay.set_bpm(bpm);
        let beat = 60.0 / bpm;
        let bar = beat * 4.0;

        let mut chords: Vec<Chord> = Vec::with_capacity(32);
        for block in [
            th.a_chords,
            th.a_chords,
            th.a_chords,
            th.b_chords,
            th.a_chords,
            th.b_chords,
            th.a_chords,
            th.a_chords,
        ] {
            chords.extend_from_slice(&block);
        }
        let bars = chords.len();
        let mut notes: Vec<Note> = Vec::new();

        let at = |bar_i: usize, beat_pos: f32, jitter_ms: f32| -> f64 {
            let whole = beat_pos.floor();
            let frac = beat_pos - whole;
            let frac = if (frac - 0.5).abs() < 0.02 { 0.5 + th.swing * 0.5 } else { frac };
            start + (bar_i as f32 * bar + (whole + frac) * beat) as f64 + (jitter_ms * 0.001) as f64
        };
        let push = |notes: &mut Vec<Note>, t: f64, dur_beats: f32, midi: i32, vel: f32, inst: Inst, pan: f32| {
            notes.push(Note { start: t, dur: (dur_beats * beat).max(0.03), freq: hz(midi), vel, inst, pan });
        };
        let drum = |notes: &mut Vec<Note>, t: f64, inst: Inst, vel: f32, pan: f32| {
            notes.push(Note { start: t, dur: 0.06, freq: 0.0, vel, inst, pan });
        };

        // 1. Rhythm section & harmony across all 32 bars.
        for (i, &c) in chords.iter().enumerate() {
            let intro = i < 4;
            let breakdown = (20..24).contains(&i);
            let climax = i >= 24;
            let fill = i % 8 == 7 || i == 3 || i == 23;
            let next = chords.get(i + 1).copied().unwrap_or(th.a_chords[0]);
            let voicing = voice_lead(root, c, 57, 71);
            let bass_root = root + c.root - 12;
            let next_bass = root + next.root - 12;
            let h = |rng: &mut Rng| rng.noise() * 4.5;

            match si {
                0 => {
                    let fifth = bass_root + 7;
                    let approach = if next_bass > bass_root { next_bass - 1 } else { next_bass + 1 };
                    push(&mut notes, at(i, 0.0, h(rng)), 0.85, bass_root, 0.42, Inst::HonkyPiano, -0.22);
                    push(&mut notes, at(i, 0.0, h(rng)), 0.90, bass_root, 0.34, Inst::Bass, -0.15);
                    push(&mut notes, at(i, 2.0, h(rng)), 0.85, fifth, 0.38, Inst::HonkyPiano, -0.22);
                    push(&mut notes, at(i, 2.0, h(rng)), 0.85, fifth, 0.30, Inst::Bass, -0.15);
                    if i % 2 == 1 {
                        push(&mut notes, at(i, 3.5, h(rng)), 0.45, approach, 0.30, Inst::Bass, -0.15);
                    }
                    for bt in [1.0, 3.0] {
                        let v_comp = if breakdown { 0.12 } else { 0.17 };
                        for (k, &m) in voicing.iter().enumerate() {
                            push(&mut notes, at(i, bt, h(rng)), 0.55, m, v_comp, Inst::HonkyPiano, -0.18 + 0.12 * k as f32);
                        }
                    }
                    if !breakdown {
                        for bt in [1.0, 3.0] {
                            drum(&mut notes, at(i, bt, h(rng)), Inst::Block, 0.14, 0.35);
                            drum(&mut notes, at(i, bt, h(rng)), Inst::Brush, 0.16, -0.15);
                        }
                        if climax {
                            drum(&mut notes, at(i, 3.5, h(rng)), Inst::Block, 0.10, 0.35);
                        }
                    }
                    if fill {
                        for (k, bt) in [2.5, 3.0, 3.5].iter().enumerate() {
                            drum(&mut notes, at(i, *bt, 0.0), Inst::Block, 0.12 + 0.03 * k as f32, 0.35);
                        }
                    }
                }
                1 => {
                    let walk = [
                        bass_root,
                        bass_root + c.tones[1],
                        bass_root + c.tones[2],
                        next_bass + if rng.unit() < 0.5 { -1 } else { 1 },
                    ];
                    for (k, &m) in walk.iter().enumerate() {
                        push(&mut notes, at(i, k as f32, h(rng)), 0.88, m, 0.52, Inst::Bass, -0.12);
                    }
                    let comp_beats: &[f32] = if i % 2 == 0 { &[0.0, 1.5, 3.5] } else { &[1.0, 2.5] };
                    for &bt in comp_beats {
                        let vel = if breakdown { 0.14 } else { 0.12 };
                        for (k, &m) in voicing.iter().enumerate() {
                            push(&mut notes, at(i, bt, h(rng)), 0.45, m, vel, Inst::Piano, 0.18 + 0.08 * k as f32);
                        }
                    }
                    if !breakdown {
                        for bt in [0.0f32, 1.0, 1.5, 2.0, 3.0, 3.5] {
                            let vel = if bt.fract() > 0.0 { 0.14 } else { 0.21 };
                            drum(&mut notes, at(i, bt, h(rng)), Inst::Ride, vel * if intro { 0.8 } else { 1.0 }, 0.32);
                        }
                        for bt in [1.0, 3.0] {
                            drum(&mut notes, at(i, bt, h(rng)), Inst::Brush, 0.34, -0.15);
                            drum(&mut notes, at(i, bt, h(rng)), Inst::Hat, 0.11, 0.25);
                        }
                        for bt in [0.0, 2.0] {
                            drum(&mut notes, at(i, bt, 0.0), Inst::Kick, 0.18, 0.0);
                        }
                    } else {
                        for bt in [1.0, 3.0] {
                            drum(&mut notes, at(i, bt, h(rng)), Inst::Brush, 0.22, -0.15);
                        }
                    }
                    if fill && !breakdown {
                        for (k, bt) in [2.5, 3.0, 3.5].iter().enumerate() {
                            drum(&mut notes, at(i, *bt, 0.0), Inst::Snare, 0.18 + 0.05 * k as f32, -0.1);
                        }
                    }
                }
                2 => {
                    let boogie = [0, 4, 7, 9, 10, 9, 7, 4];
                    for (k, &o) in boogie.iter().enumerate() {
                        push(&mut notes, at(i, k as f32 * 0.5, h(rng)), 0.44, bass_root + o, 0.46, Inst::Bass, -0.10);
                    }
                    for bt in [0.5, 1.5, 2.5, 3.5] {
                        for (k, &m) in voicing.iter().take(3).enumerate() {
                            push(&mut notes, at(i, bt, h(rng)), 0.32, m, 0.11, Inst::Piano, 0.25 + 0.06 * k as f32);
                        }
                    }
                    if !breakdown {
                        for bt in [0.0, 2.0, 2.5] {
                            drum(&mut notes, at(i, bt, 0.0), Inst::Kick, 0.52, 0.0);
                        }
                        for bt in [1.0, 3.0] {
                            drum(&mut notes, at(i, bt, h(rng)), Inst::Snare, 0.40, -0.05);
                        }
                        for k in 0..8 {
                            let vel = if k % 2 == 0 { 0.17 } else { 0.11 };
                            drum(&mut notes, at(i, k as f32 * 0.5, h(rng)), if climax && k % 2 == 0 { Inst::Ride } else { Inst::Hat }, vel, 0.30);
                        }
                    } else {
                        drum(&mut notes, at(i, 0.0, 0.0), Inst::Kick, 0.34, 0.0);
                        for bt in [1.0, 3.0] {
                            drum(&mut notes, at(i, bt, h(rng)), Inst::Clap, 0.20, 0.1);
                        }
                    }
                    if fill {
                        for (k, bt) in [3.0, 3.25, 3.5, 3.75].iter().enumerate() {
                            drum(&mut notes, at(i, *bt, 0.0), Inst::Snare, 0.22 + 0.06 * k as f32, 0.05);
                        }
                    }
                }
                3 => {
                    let bass_pat: &[(f32, i32)] = if i % 2 == 0 {
                        &[(0.0, 0), (0.75, 0), (1.5, 12), (2.0, 0), (2.5, 7), (3.0, 12), (3.5, 10)]
                    } else {
                        &[(0.0, 0), (0.5, 12), (1.5, 0), (2.0, 7), (2.75, 12), (3.5, next.root - c.root)]
                    };
                    for &(bt, off) in bass_pat {
                        push(&mut notes, at(i, bt, h(rng) * 0.4), 0.38, bass_root + off, 0.44, Inst::SynthBass, 0.0);
                    }
                    let r_beats: &[f32] = if breakdown { &[0.0, 2.0] } else { &[0.0, 1.5, 2.75] };
                    for &bt in r_beats {
                        for (k, &m) in voicing.iter().enumerate() {
                            push(&mut notes, at(i, bt, h(rng)), 0.85, m, 0.14, Inst::Rhodes, -0.25 + 0.16 * k as f32);
                        }
                    }
                    if !intro {
                        for (k, &m) in voicing.iter().take(3).enumerate() {
                            push(&mut notes, at(i, 0.0, 0.0), 3.85, m, if climax { 0.065 } else { 0.045 }, Inst::Pad, -0.3 + 0.3 * k as f32);
                        }
                    }
                    if !breakdown {
                        for bt in 0..4 {
                            drum(&mut notes, at(i, bt as f32, 0.0), Inst::Kick, 0.56, 0.0);
                            drum(&mut notes, at(i, bt as f32 + 0.5, 0.0), Inst::OpenHat, 0.13, 0.28);
                            drum(&mut notes, at(i, bt as f32, 0.0), Inst::Hat, 0.10, 0.25);
                        }
                        for bt in [1.0, 3.0] {
                            drum(&mut notes, at(i, bt, 0.0), Inst::Clap, 0.30, -0.08);
                            drum(&mut notes, at(i, bt, 0.0), Inst::Snare, 0.20, 0.05);
                        }
                        if climax {
                            for k in 0..8 {
                                let m = voicing[k % 4] + 12;
                                push(&mut notes, at(i, k as f32 * 0.5, 0.0), 0.30, m, 0.065, Inst::Arp, if k % 2 == 0 { 0.4 } else { -0.4 });
                            }
                        }
                    } else {
                        for k in 0..8 {
                            drum(&mut notes, at(i, k as f32 * 0.5, 0.0), Inst::Shaker, if k % 2 == 1 { 0.10 } else { 0.06 }, -0.3);
                        }
                    }
                    if fill && !breakdown {
                        for (k, bt) in [3.0, 3.25, 3.5, 3.75].iter().enumerate() {
                            drum(&mut notes, at(i, *bt, 0.0), Inst::Snare, 0.18 + 0.05 * k as f32, 0.1);
                        }
                    }
                }
                _ => {
                    for bt in [0.0, 1.5, 2.5, 3.5] {
                        let off = if bt == 3.5 { 7 } else { 0 };
                        push(&mut notes, at(i, bt, 0.0), 0.55, bass_root + off, 0.42, Inst::SynthBass, 0.0);
                    }
                    for (k, &m) in voicing.iter().enumerate() {
                        push(&mut notes, at(i, 0.0, h(rng)), 2.2, m, 0.13, Inst::Rhodes, -0.28 + 0.18 * k as f32);
                        push(&mut notes, at(i, 2.5, h(rng)), 1.3, m, 0.10, Inst::Rhodes, -0.28 + 0.18 * k as f32);
                    }
                    for k in 0..8 {
                        let m = voicing[[0, 2, 1, 3, 2, 1, 3, 2][k]];
                        push(&mut notes, at(i, k as f32 * 0.5, h(rng)), 0.75, m, if breakdown { 0.14 } else { 0.11 }, Inst::AcousticGuitar, -0.32);
                    }
                    if !intro {
                        for (k, &m) in voicing.iter().take(2).enumerate() {
                            push(&mut notes, at(i, 0.0, 0.0), 3.9, m, 0.05, Inst::Pad, if k == 0 { -0.35 } else { 0.35 });
                        }
                    }
                    if !breakdown {
                        for bt in 0..4 {
                            drum(&mut notes, at(i, bt as f32, 0.0), Inst::Kick, 0.52, 0.0);
                            drum(&mut notes, at(i, bt as f32 + 0.5, 0.0), Inst::OpenHat, 0.09, 0.30);
                        }
                        for bt in [1.0, 3.0] {
                            drum(&mut notes, at(i, bt, 0.0), Inst::Clap, 0.26, 0.0);
                        }
                        for k in 0..16 {
                            drum(&mut notes, at(i, k as f32 * 0.25, 0.0), Inst::Shaker, if k % 2 == 1 { 0.11 } else { 0.05 }, -0.35);
                        }
                    } else {
                        for k in 0..8 {
                            drum(&mut notes, at(i, k as f32 * 0.5, 0.0), Inst::Shaker, 0.08, -0.3);
                        }
                    }
                    if fill {
                        for (k, bt) in [3.0, 3.25, 3.5, 3.75].iter().enumerate() {
                            drum(&mut notes, at(i, *bt, 0.0), Inst::Clap, 0.12 + 0.04 * k as f32, 0.0);
                        }
                    }
                }
            }
        }

        // 2. Melody phrases across bars 4..32 (resting during 0..4 intro and 20..24 breakdown).
        let (lead_inst, lead_vel, lead_oct) = match si {
            0 => (Inst::HonkyPiano, 0.34, 12),
            1 => (Inst::Brass, 0.31, 0),
            2 => (Inst::Guitar, 0.36, 0),
            3 => (Inst::Lead, 0.27, 0),
            _ => (Inst::Pluck, 0.30, 12),
        };
        let sections: &[(usize, Phrase, bool)] = &[
            (4, th.a_melody, false),
            (8, th.a_answer, false),
            (12, th.b_melody, false),
            (16, th.a_answer, false),
            (24, th.a_melody, true),
            (28, th.a_answer, true),
        ];
        for &(bar0, phrase, climax) in sections {
            for &(pos_all, dur, semi) in phrase {
                let bi = bar0 + (pos_all as usize) / 4;
                let pos = pos_all % 4.0;
                let midi = root + semi + lead_oct;
                let vel = lead_vel * (0.88 + 0.22 * rng.unit()) * if climax { 1.08 } else { 1.0 };
                let t = at(bi, pos, rng.noise() * 4.0);
                push(&mut notes, t, dur * 0.88, midi, vel, lead_inst, 0.16);
                match si {
                    0 => {
                        push(&mut notes, t, dur * 0.84, midi - 12, vel * 0.52, Inst::HonkyPiano, 0.04);
                    }
                    1 => {
                        let harm = if climax { midi - 5 } else { midi - 3 };
                        push(&mut notes, t, dur * 0.88, harm, vel * 0.58, Inst::Clarinet, -0.26);
                    }
                    2 if climax => {
                        push(&mut notes, t, dur * 0.82, midi - 12, vel * 0.42, Inst::Guitar, -0.22);
                    }
                    3 if climax => {
                        push(&mut notes, t, dur * 0.85, midi - 12, vel * 0.38, Inst::Rhodes, -0.20);
                    }
                    4 if pos.fract() < 0.05 || climax => {
                        push(&mut notes, t, dur * 1.1, midi + if climax { 0 } else { 12 }, vel * 0.28, Inst::Bell, -0.24);
                    }
                    _ => {}
                }
            }
        }

        // 3. Clean resonant tonic cadence at bar 32.
        let end_ch = voice_lead(root, th.a_chords[0], 57, 72);
        let pad_inst = match si {
            0 => Inst::HonkyPiano,
            1 => Inst::Piano,
            2 => Inst::Guitar,
            _ => Inst::Rhodes,
        };
        let held = 6.0;
        for (k, &m) in end_ch.iter().enumerate() {
            push(&mut notes, at(bars, 0.0, k as f32 * 8.0), held, m, 0.18, pad_inst, -0.25 + 0.16 * k as f32);
        }
        let low = if si >= 3 { Inst::SynthBass } else { Inst::Bass };
        push(&mut notes, at(bars, 0.0, 0.0), held, root + th.a_chords[0].root - 12, 0.46, low, 0.0);
        push(&mut notes, at(bars, 0.0, 0.0), held, root + 12 + lead_oct, lead_vel * 0.9, lead_inst, 0.12);
        if si > 0 {
            drum(&mut notes, at(bars, 0.0, 0.0), Inst::Kick, 0.45, 0.0);
            drum(&mut notes, at(bars, 0.0, 0.0), Inst::Ride, 0.28, 0.32);
        }

        let end = at(bars, 0.0, 0.0) + (held * beat) as f64 + 2.5;
        notes.sort_by(|x, y| y.start.total_cmp(&x.start));
        self.queue = notes;
        end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(m: &mut Music, secs: f32) -> (f32, f32) {
        let n = (secs * RATE) as usize;
        let (mut sum, mut peak) = (0.0f32, 0.0f32);
        for _ in 0..n {
            let (l, r, s) = m.frame();
            assert!(l.is_finite() && r.is_finite() && s.is_finite());
            sum += l * l + r * r;
            peak = peak.max(l.abs()).max(r.abs());
        }
        ((sum / (2 * n) as f32).sqrt(), peak)
    }

    #[test]
    fn every_era_plays_a_tune_in_range_and_can_be_turned_off() {
        for year in [1890, 1930, 1955, 1985, 2015] {
            let mut m = Music::new();
            m.year = year;
            m.volume = 1.0;
            m.start_now();
            let (rms, peak) = render(&mut m, 12.0);
            assert_eq!(m.style, style_for_year(year));
            assert!(rms > 0.005, "{year}: too quiet, rms {rms}");
            assert!(peak < 0.95, "{year}: too loud, peak {peak}");
            m.on = false;
            render(&mut m, 4.0);
            assert!(!m.playing(), "{year}: still playing after turning off");
            assert_eq!(render(&mut m, 0.5).1, 0.0);
        }
    }

    #[test]
    fn pieces_end_and_leave_a_quiet_gap() {
        for year in [1890, 1930, 1955, 1985, 2015] {
            let mut m = Music::new();
            m.year = year;
            m.start_now();
            render(&mut m, 0.01);
            let last = m.queue.iter().map(|n| n.start + (n.dur + 5.5 * n.inst.release()) as f64).fold(0.0, f64::max);
            let len = last - m.t;
            assert!((40.0..100.0).contains(&len), "{year}: a piece of {len:.0}s");
            assert!(m.next_piece >= last + 8.0, "{year}: no quiet after the piece");
        }
    }
}
