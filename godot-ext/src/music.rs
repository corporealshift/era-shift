//! Ambient music, composed as it plays: a short piece in the style of the
//! town's era, then a while of quiet, then another. Every note is
//! synthesized here; nothing is sampled or borrowed.
//!
//! - to 1914: a parlour waltz, piano with a music box on the tune;
//! - 1915-44: a swung dance-band tune, walking bass, piano and clarinet;
//! - 1945-69: a slow lounge piece, electric piano and vibraphone;
//! - 1970-99: synth pads with a pulsing arpeggio;
//! - from 2000: an airy pad, soft piano and bells.
//!
//! Each piece: four bars of accompaniment, a tune (A A' B B' A A') over a
//! chord progression, and a held tonic chord to end.

use crate::dsp::{Rng, sin1, RATE};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Inst {
    Piano,
    MusicBox,
    Bass,
    Clarinet,
    EPiano,
    Vibes,
    Pad,
    Arp,
    Bell,
}

impl Inst {
    /// How long the note rings on after it's let go (seconds, 1/e).
    fn release(self) -> f32 {
        match self {
            Inst::Piano => 0.25,
            Inst::MusicBox => 0.8,
            Inst::Bass => 0.12,
            Inst::Clarinet => 0.08,
            Inst::EPiano => 0.3,
            Inst::Vibes => 0.7,
            Inst::Pad => 1.4,
            Inst::Arp => 0.1,
            Inst::Bell => 1.0,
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

const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

/// MIDI note of scale degree `d` (0 the tonic, 7 an octave up) above `root`.
fn deg(root: i32, d: i32) -> i32 {
    root + 12 * d.div_euclid(7) + MAJOR[d.rem_euclid(7) as usize]
}

fn hz(midi: i32) -> f32 {
    440.0 * 2f32.powf((midi - 69) as f32 / 12.0)
}

struct Style {
    bpm: f32,
    beats: usize,
    /// Off-beat quavers land this far late (0 straight, 0.33 a full swing).
    swing: f32,
    progs: &'static [[i32; 4]],
    tune: Inst,
    /// Where the tune sits, in scale degrees above the key's root.
    tune_reg: i32,
    tune_vel: f32,
    /// Rhythms for two bars of tune: (beat, length in beats).
    rhythms: &'static [&'static [(f32, f32)]],
    roots: (i32, i32),
}

const STYLES: [Style; 5] = [
    Style {
        bpm: 92.0,
        beats: 3,
        swing: 0.0,
        progs: &[[0, 3, 0, 4], [0, 5, 1, 4], [0, 3, 4, 0], [3, 0, 1, 4]],
        tune: Inst::MusicBox,
        tune_reg: 14,
        tune_vel: 0.32,
        rhythms: &[
            &[(0.0, 2.0), (2.0, 1.0), (3.0, 3.0)],
            &[(0.0, 1.0), (1.0, 1.0), (2.0, 1.0), (3.0, 3.0)],
            &[(0.0, 1.5), (1.5, 0.5), (2.0, 1.0), (3.0, 2.0), (5.0, 1.0)],
            &[(0.0, 3.0), (3.0, 1.0), (4.0, 1.0), (5.0, 1.0)],
        ],
        roots: (53, 60),
    },
    Style {
        bpm: 104.0,
        beats: 4,
        swing: 0.33,
        progs: &[[0, 5, 1, 4], [1, 4, 0, 5], [0, 3, 1, 4], [2, 5, 1, 4]],
        tune: Inst::Clarinet,
        tune_reg: 7,
        tune_vel: 0.26,
        rhythms: &[
            &[(0.0, 1.5), (1.5, 0.5), (2.0, 2.0), (4.0, 3.0)],
            &[(0.0, 1.0), (1.0, 0.5), (1.5, 0.5), (2.0, 1.0), (3.0, 1.0), (4.0, 4.0)],
            &[(0.5, 0.5), (1.0, 1.0), (2.0, 0.5), (2.5, 1.5), (4.0, 2.0), (6.0, 1.0)],
            &[(0.0, 0.5), (0.5, 0.5), (1.0, 0.5), (1.5, 2.5), (4.5, 0.5), (5.0, 3.0)],
        ],
        roots: (53, 58),
    },
    Style {
        bpm: 74.0,
        beats: 4,
        swing: 0.15,
        progs: &[[0, 5, 1, 4], [0, 2, 3, 4], [3, 4, 2, 5], [0, 3, 1, 4]],
        tune: Inst::Vibes,
        tune_reg: 7,
        tune_vel: 0.3,
        rhythms: &[
            &[(0.0, 1.5), (1.5, 0.5), (2.0, 2.0), (4.0, 4.0)],
            &[(0.0, 1.0), (1.0, 1.0), (2.0, 1.0), (3.0, 1.0), (4.0, 4.0)],
            &[(1.0, 1.0), (2.0, 1.0), (3.0, 1.5), (4.5, 0.5), (5.0, 3.0)],
        ],
        roots: (55, 62),
    },
    Style {
        bpm: 86.0,
        beats: 4,
        swing: 0.0,
        progs: &[[0, 3, 0, 3], [5, 3, 0, 4], [0, 4, 5, 3], [3, 4, 2, 5]],
        tune: Inst::EPiano,
        tune_reg: 7,
        tune_vel: 0.24,
        rhythms: &[
            &[(0.0, 3.0), (3.0, 1.0), (4.0, 4.0)],
            &[(0.0, 1.0), (1.0, 1.0), (2.0, 2.0), (4.0, 2.0), (6.0, 2.0)],
            &[(0.5, 1.5), (2.0, 2.0), (4.5, 3.5)],
        ],
        roots: (52, 59),
    },
    Style {
        bpm: 66.0,
        beats: 4,
        swing: 0.0,
        progs: &[[5, 3, 0, 4], [0, 4, 5, 3], [3, 0, 4, 5], [0, 5, 3, 4]],
        tune: Inst::Bell,
        tune_reg: 14,
        tune_vel: 0.2,
        rhythms: &[
            &[(0.0, 2.0), (3.0, 1.0), (4.0, 4.0)],
            &[(0.0, 4.0), (4.0, 2.0), (6.0, 2.0)],
            &[(1.0, 1.0), (2.0, 2.0), (5.0, 3.0)],
        ],
        roots: (52, 60),
    },
];

pub struct Music {
    rng: Rng,
    /// The town's year, which picks the style of the next piece.
    pub year: i32,
    pub on: bool,
    /// 0..1
    pub volume: f32,
    gain: f32,
    t: f64,
    /// Notes still to start, latest first.
    queue: Vec<Note>,
    active: Vec<Note>,
    next_piece: f64,
    /// The style of the piece playing or last played.
    pub style: usize,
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
            on: true,
            volume: 0.6,
            gain: 0.0,
            t: 0.0,
            queue: Vec::new(),
            active: Vec::new(),
            next_piece: 3.0,
            style: 0,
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
        self.gain += (target - self.gain) * 0.0002;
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
            self.next_piece = end + 20.0 + 30.0 * self.rng.unit() as f64;
        }
        while self.queue.last().is_some_and(|n| n.start <= self.t) {
            let n = self.queue.pop().unwrap();
            self.active.push(n);
        }
        let (mut l, mut r) = (0.0f32, 0.0f32);
        let t = self.t;
        self.active.retain(|n| {
            let age = (t - n.start) as f32;
            let rel = n.inst.release();
            if age > n.dur + 6.0 * rel {
                return false;
            }
            let mut s = voice(n.inst, n.freq, age) * n.vel;
            if age > n.dur {
                s *= (-(age - n.dur) / rel).exp();
            }
            l += s * (0.5 - 0.35 * n.pan);
            r += s * (0.5 + 0.35 * n.pan);
            true
        });
        // Styles differ in how busy they are: even them out.
        let g = self.gain * 0.7 * [1.45, 0.95, 1.05, 1.25, 1.55][self.style];
        (l * g, r * g, (l + r) * 0.5 * g)
    }

    /// Write a piece starting at `start`; returns when it ends.
    fn compose(&mut self, start: f64) -> f64 {
        let si = style_for_year(self.year);
        self.style = si;
        let st = &STYLES[si];
        let rng = &mut self.rng;
        let root = st.roots.0 + rng.below((st.roots.1 - st.roots.0 + 1) as usize) as i32;
        let beat = 60.0 / st.bpm;
        let bar = beat * st.beats as f32;
        let a = *rng.pick(st.progs);
        let mut b = *rng.pick(st.progs);
        if b == a {
            b = st.progs[(st.progs.iter().position(|p| *p == a).unwrap() + 1) % st.progs.len()];
        }
        // Chords bar by bar: intro A, then A A B A under the tune.
        let mut chords: Vec<i32> = Vec::new();
        for p in [a, a, b, a] {
            chords.extend(p);
        }
        let bars = chords.len();
        let mut notes: Vec<Note> = Vec::new();
        let at = |bar_i: usize, beat_pos: f32| -> f64 {
            // Swing: the off-beat quaver lands late.
            let whole = beat_pos.floor();
            let frac = beat_pos - whole;
            let frac = if (frac - 0.5).abs() < 0.01 { 0.5 + st.swing * 0.5 } else { frac };
            start + (bar_i as f32 * bar + (whole + frac) * beat) as f64
        };
        let push = |notes: &mut Vec<Note>, t: f64, dur_beats: f32, midi: i32, vel: f32, inst: Inst, pan: f32| {
            notes.push(Note { start: t, dur: dur_beats * beat, freq: hz(midi), vel, inst, pan });
        };

        // Accompaniment.
        for (i, &c) in chords.iter().enumerate() {
            let tri = [c, c + 2, c + 4];
            match si {
                0 => {
                    // Oom-pah-pah: the bass note, then the chord twice.
                    let bass = if i % 2 == 0 { deg(root, c) - 12 } else { deg(root, c + 4) - 12 };
                    push(&mut notes, at(i, 0.0), 1.0, bass, 0.5, Inst::Piano, -0.2);
                    for b in [1.0, 2.0] {
                        for (k, d) in tri.iter().enumerate() {
                            push(&mut notes, at(i, b), 0.7, deg(root, *d), 0.17, Inst::Piano, -0.1 + 0.1 * k as f32);
                        }
                    }
                }
                1 => {
                    // Walking bass and a rootless chord on two and four.
                    let next = chords.get(i + 1).copied().unwrap_or(0);
                    let walk = [deg(root, c), deg(root, c + 2), deg(root, c + 4), deg(root, next) + if rng.unit() < 0.5 { 1 } else { -1 }];
                    for (k, m) in walk.iter().enumerate() {
                        push(&mut notes, at(i, k as f32), 0.9, m - 12, 0.42, Inst::Bass, -0.15);
                    }
                    for b in [1.0, 3.0] {
                        for d in [c + 2, c + 4, c + 6] {
                            push(&mut notes, at(i, b), 0.35, deg(root, d), 0.14, Inst::Piano, 0.25);
                        }
                    }
                }
                2 => {
                    for d in [c, c + 2, c + 4, c + 6] {
                        push(&mut notes, at(i, 0.0), 3.8, deg(root, d), 0.12, Inst::EPiano, -0.25);
                    }
                    push(&mut notes, at(i, 0.0), 1.6, deg(root, c) - 12, 0.4, Inst::Bass, 0.0);
                    push(&mut notes, at(i, 2.0), 1.6, deg(root, c + 4) - 12, 0.36, Inst::Bass, 0.0);
                }
                3 => {
                    for d in [c, c + 2, c + 4, c + 6] {
                        push(&mut notes, at(i, 0.0), 4.2, deg(root, d), 0.075, Inst::Pad, -0.3 + 0.2 * (d - c) as f32 / 2.0);
                    }
                    let arp = [c, c + 2, c + 4, c + 7, c + 4, c + 2, c + 4, c + 7];
                    for (k, d) in arp.iter().enumerate() {
                        push(&mut notes, at(i, k as f32 * 0.5), 0.4, deg(root, *d), 0.09, Inst::Arp, if k % 2 == 0 { 0.4 } else { -0.4 });
                    }
                    push(&mut notes, at(i, 0.0), 1.9, deg(root, c) - 12, 0.36, Inst::Bass, 0.0);
                    push(&mut notes, at(i, 2.0), 1.9, deg(root, c) - 12, 0.3, Inst::Bass, 0.0);
                }
                _ => {
                    for d in [c, c + 2, c + 4, c + 8] {
                        push(&mut notes, at(i, 0.0), 4.4, deg(root, d), 0.07, Inst::Pad, -0.4 + 0.25 * (d - c) as f32 / 2.0);
                    }
                    for (k, d) in [c, c + 4, c + 7, c + 9].iter().enumerate() {
                        push(&mut notes, at(i, k as f32), 1.5, deg(root, *d), 0.1, Inst::Piano, 0.3);
                    }
                    push(&mut notes, at(i, 0.0), 3.8, deg(root, c) - 12, 0.3, Inst::Bass, 0.0);
                }
            }
        }

        // The tune: two-bar phrases over bars 4..16, A A' B B' A A'.
        let motif = |rng: &mut Rng| -> Vec<(f32, f32, i32)> {
            let rh = *rng.pick(st.rhythms);
            rh.iter().map(|&(p, l)| (p, l, *rng.pick(&[-2, -1, -1, 1, 1, 2, 0, 3, -3]))).collect()
        };
        let ma = motif(rng);
        let mb = motif(rng);
        let mut d = st.tune_reg + chords[4] + 2;
        for (phrase, m) in [&ma, &ma, &mb, &mb, &ma, &ma].iter().enumerate() {
            let bar0 = 4 + phrase * 2;
            for (k, &(p, l, step)) in m.iter().enumerate() {
                let bi = bar0 + (p as usize) / st.beats;
                let pos = p % st.beats as f32;
                d += step;
                // Keep the tune in its register.
                if d > st.tune_reg + 9 {
                    d -= 3;
                }
                if d < st.tune_reg - 2 {
                    d += 3;
                }
                // On the downbeat, and at the end of a phrase, land on the chord.
                let c = chords[bi.min(bars - 1)];
                if pos == 0.0 || k + 1 == m.len() {
                    let tones = [c, c + 2, c + 4];
                    d = (d - 3..=d + 3).filter(|x| tones.iter().any(|t| (x - t).rem_euclid(7) == 0)).min_by_key(|x| (x - d).abs()).unwrap_or(d);
                }
                if k > 0 && rng.unit() < 0.12 {
                    continue;
                }
                push(&mut notes, at(bi, pos), l * 0.92, deg(root, d), st.tune_vel * (0.85 + 0.3 * rng.unit()), st.tune, 0.15);
            }
        }

        // End on the tonic, held.
        let inst = match si {
            0 | 1 => Inst::Piano,
            2 => Inst::EPiano,
            _ => Inst::Pad,
        };
        let vel = if inst == Inst::Pad { 0.08 } else { 0.16 };
        for dd in [0, 2, 4, 7] {
            push(&mut notes, at(bars, 0.0), st.beats as f32 * 1.5, deg(root, dd), vel, inst, 0.0);
        }
        push(&mut notes, at(bars, 0.0), st.beats as f32 * 1.5, deg(root, 0) - 12, 0.4, if si == 0 { Inst::Piano } else { Inst::Bass }, 0.0);
        push(&mut notes, at(bars, 0.0), st.beats as f32 * 1.5, deg(root, st.tune_reg), st.tune_vel, st.tune, 0.15);

        let end = at(bars, 0.0) + (st.beats as f32 * 1.5 * beat) as f64 + 3.0;
        notes.sort_by(|x, y| y.start.total_cmp(&x.start));
        self.queue = notes;
        end
    }
}

/// One note of an instrument, `age` seconds after it starts (unit level).
fn voice(inst: Inst, f: f32, a: f32) -> f32 {
    let att = |s: f32| (a / s).min(1.0);
    let p = a * f;
    match inst {
        Inst::Piano => {
            // Four partials, slightly stretched, the higher ones dying first;
            // low notes ring longer.
            let k = (f / 260.0).powf(0.4);
            let mut s = 0.0;
            for (i, (amp, dec)) in [(1.0, 1.1), (0.45, 1.9), (0.22, 2.8), (0.1, 3.8)].iter().enumerate() {
                let h = (i + 1) as f32;
                s += amp * (-a * dec * k).exp() * sin1(p * h * (1.0 + 0.0005 * h * h));
            }
            s * 0.55 * att(0.004)
        }
        Inst::MusicBox => (sin1(p) * (-a * 2.2).exp() + 0.35 * sin1(p * 4.0) * (-a * 7.0).exp() + 0.12 * sin1(p * 6.9) * (-a * 11.0).exp()) * att(0.002),
        Inst::Bass => (sin1(p) + 0.3 * sin1(p * 2.0) * (-a * 4.0).exp()) * (-a * 1.2).exp() * att(0.008),
        Inst::Clarinet => {
            // Odd harmonics, a breathy start and a late vibrato.
            let vib = 0.004 * sin1(a * 5.0) * ((a - 0.15).max(0.0) / 0.3).min(1.0);
            let q = p * (1.0 + vib);
            (sin1(q) + 0.35 * sin1(3.0 * q) + 0.12 * sin1(5.0 * q)) * 0.45 * att(0.05)
        }
        Inst::EPiano => {
            // A tine: FM with a bright strike that mellows.
            let idx = 0.25 * (-a * 3.0).exp() + 0.04;
            (sin1(p + idx * sin1(p)) + 0.1 * sin1(p * 7.0) * (-a * 14.0).exp()) * (-a * 0.7).exp() * 0.6 * att(0.003)
        }
        Inst::Vibes => (sin1(p) + 0.22 * sin1(p * 4.0) * (-a * 5.0).exp()) * (-a * 0.8).exp() * (1.0 + 0.3 * sin1(a * 5.5)) / 1.3 * att(0.002),
        Inst::Pad => {
            // Two detuned voices of a soft saw, swelling in.
            let mut s = 0.0;
            for det in [0.997, 1.003] {
                let q = p * det;
                s += sin1(q) + 0.45 * sin1(2.0 * q) + 0.25 * sin1(3.0 * q) + 0.12 * sin1(4.0 * q);
            }
            s * 0.4 * att(1.2)
        }
        Inst::Arp => (sin1(p) + 0.3 * sin1(3.0 * p) + 0.15 * sin1(5.0 * p)) * (-a * 6.0).exp() * att(0.003),
        Inst::Bell => (sin1(p + 0.5 * (-a * 2.5).exp() * sin1(p * 3.5))) * (-a * 1.3).exp() * att(0.002),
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
            assert!(peak < 0.9, "{year}: too loud, peak {peak}");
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
            let last = m.queue.iter().chain(&m.active).map(|n| n.start + (n.dur + 6.0 * n.inst.release()) as f64).fold(0.0, f64::max);
            let len = last - m.t;
            assert!((25.0..80.0).contains(&len), "{year}: a piece of {len:.0}s");
            assert!(m.next_piece >= last + 15.0, "{year}: no quiet after the piece");
        }
    }
}
