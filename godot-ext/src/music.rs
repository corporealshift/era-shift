//! Music, composed as it plays: an upbeat piece in the style of the town's
//! era, then a short quiet, then another. Every note and drum is
//! synthesized here; nothing is sampled or borrowed.
//!
//! - to 1914: ragtime, stride piano with the tune in octaves, a woodblock;
//! - 1915-44: swing, a brass lead with a clarinet in thirds, walking bass,
//!   ride cymbal and brushes;
//! - 1945-69: rock and roll, a twangy guitar over boogie bass and a
//!   backbeat;
//! - 1970-99: disco and synth-pop, four on the floor, octave bass, a synth
//!   lead and arpeggio;
//! - from 2000: house-flavoured pop, claps and shaker, off-beat piano, a
//!   bright pluck lead with bells.
//!
//! Each piece: four bars of groove, a tune (A A' B B' A A' B B' A A') over
//! a chord progression, and a final chord with a cymbal.

use crate::dsp::{Rng, sin1, RATE};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Inst {
    Piano,
    Bass,
    Clarinet,
    Pad,
    Arp,
    Bell,
    Brass,
    Guitar,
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
    /// How long the note rings on after it's let go (seconds, 1/e).
    fn release(self) -> f32 {
        match self {
            Inst::Piano => 0.25,
            Inst::Bass => 0.12,
            Inst::Clarinet => 0.08,
            Inst::Pad => 1.4,
            Inst::Arp => 0.1,
            Inst::Bell => 1.0,
            Inst::Brass => 0.09,
            Inst::Guitar => 0.25,
            Inst::Lead => 0.08,
            Inst::Pluck => 0.15,
            Inst::SynthBass => 0.06,
            // Drums shape themselves; the note length just has to cover them.
            _ => 0.05,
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
    /// Off-beat quavers land this far late (0 straight, 0.33 a full swing).
    swing: f32,
    progs: &'static [[i32; 4]],
    tune: Inst,
    /// Where the tune sits, in scale degrees above the key's root.
    tune_reg: i32,
    tune_vel: f32,
    /// How much of each written length a tune note is held (short is
    /// punchier).
    legato: f32,
    /// Rhythms for two bars of tune: (beat, length in beats).
    rhythms: &'static [&'static [(f32, f32)]],
    roots: (i32, i32),
}

const BEATS: usize = 4;

const STYLES: [Style; 5] = [
    // Ragtime.
    Style {
        bpm: 116.0,
        swing: 0.06,
        progs: &[[0, 3, 0, 4], [0, 5, 1, 4], [3, 0, 4, 0], [0, 2, 1, 4]],
        tune: Inst::Piano,
        tune_reg: 14,
        tune_vel: 0.36,
        legato: 0.8,
        rhythms: &[
            &[(0.0, 0.5), (0.5, 1.0), (1.5, 0.5), (2.0, 0.5), (2.5, 1.0), (3.5, 0.5), (4.0, 1.5), (6.0, 1.0)],
            &[(0.0, 0.5), (0.5, 0.5), (1.0, 0.5), (1.5, 1.0), (2.5, 0.5), (3.0, 1.0), (4.0, 0.5), (4.5, 1.0), (5.5, 0.5), (6.0, 2.0)],
            &[(0.5, 0.5), (1.0, 0.5), (1.5, 0.5), (2.0, 1.0), (3.0, 0.5), (3.5, 1.0), (4.5, 0.5), (5.0, 1.0), (6.0, 1.0)],
        ],
        roots: (55, 62),
    },
    // Swing.
    Style {
        bpm: 152.0,
        swing: 0.33,
        progs: &[[0, 5, 1, 4], [1, 4, 0, 5], [0, 3, 1, 4], [2, 5, 1, 4]],
        tune: Inst::Brass,
        tune_reg: 7,
        tune_vel: 0.3,
        legato: 0.85,
        rhythms: &[
            &[(0.0, 0.5), (0.5, 0.5), (1.0, 1.0), (2.5, 0.5), (3.0, 1.0), (4.0, 0.5), (4.5, 0.5), (5.0, 1.5)],
            &[(0.0, 1.0), (1.5, 0.5), (2.0, 0.5), (2.5, 1.5), (4.0, 0.5), (4.5, 0.5), (5.0, 0.5), (5.5, 0.5), (6.0, 1.5)],
            &[(0.5, 0.5), (1.0, 0.5), (1.5, 0.5), (2.0, 2.0), (4.5, 0.5), (5.0, 0.5), (5.5, 0.5), (6.0, 1.0), (7.0, 0.5)],
        ],
        roots: (53, 58),
    },
    // Rock and roll.
    Style {
        bpm: 156.0,
        swing: 0.2,
        progs: &[[0, 3, 0, 4], [0, 5, 3, 4], [0, 0, 3, 4], [3, 3, 0, 4]],
        tune: Inst::Guitar,
        tune_reg: 7,
        tune_vel: 0.34,
        legato: 0.8,
        rhythms: &[
            &[(0.0, 0.5), (0.5, 0.5), (1.0, 0.5), (1.5, 0.5), (2.0, 1.0), (3.0, 1.0), (4.0, 2.0), (6.0, 1.0)],
            &[(0.0, 1.0), (1.0, 0.5), (1.5, 1.0), (2.5, 0.5), (3.0, 1.0), (4.0, 0.5), (4.5, 0.5), (5.0, 1.0), (6.0, 2.0)],
            &[(0.5, 0.5), (1.0, 1.0), (2.0, 0.5), (2.5, 0.5), (3.0, 1.0), (4.5, 0.5), (5.0, 0.5), (5.5, 0.5), (6.0, 1.5)],
        ],
        roots: (52, 57),
    },
    // Disco and synth-pop.
    Style {
        bpm: 120.0,
        swing: 0.0,
        progs: &[[5, 3, 0, 4], [0, 4, 5, 3], [1, 4, 0, 5], [0, 5, 3, 4]],
        tune: Inst::Lead,
        tune_reg: 7,
        tune_vel: 0.24,
        legato: 0.75,
        rhythms: &[
            &[(0.0, 0.5), (0.5, 0.5), (1.0, 1.0), (2.0, 0.5), (2.5, 1.5), (4.0, 0.5), (4.5, 0.5), (5.0, 0.5), (5.5, 0.5), (6.0, 2.0)],
            &[(0.0, 1.5), (1.5, 0.5), (2.0, 0.5), (2.5, 0.5), (3.0, 1.0), (4.0, 1.5), (5.5, 0.5), (6.0, 1.0), (7.0, 1.0)],
            &[(0.5, 0.5), (1.0, 0.5), (1.5, 0.5), (2.0, 1.0), (3.5, 0.5), (4.0, 1.0), (5.0, 1.0), (6.0, 1.5)],
        ],
        roots: (52, 59),
    },
    // House-flavoured pop.
    Style {
        bpm: 122.0,
        swing: 0.0,
        progs: &[[5, 3, 0, 4], [0, 4, 5, 3], [3, 0, 4, 5], [0, 5, 3, 4]],
        tune: Inst::Pluck,
        tune_reg: 14,
        tune_vel: 0.3,
        legato: 0.7,
        rhythms: &[
            &[(0.0, 0.75), (0.75, 0.75), (1.5, 1.0), (2.5, 0.5), (3.0, 1.0), (4.0, 0.75), (4.75, 0.75), (5.5, 1.0), (6.5, 1.5)],
            &[(0.0, 0.5), (0.5, 0.5), (1.0, 0.5), (1.5, 1.0), (2.75, 0.75), (3.5, 0.5), (4.0, 1.0), (5.0, 0.5), (5.5, 0.5), (6.0, 2.0)],
            &[(0.5, 0.5), (1.0, 0.75), (1.75, 0.75), (2.5, 1.0), (4.0, 0.5), (4.5, 0.5), (5.0, 1.0), (6.0, 1.0), (7.0, 0.5)],
        ],
        roots: (52, 59),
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
            self.next_piece = end + 10.0 + 15.0 * self.rng.unit() as f64;
        }
        while self.queue.last().is_some_and(|n| n.start <= self.t) {
            let n = self.queue.pop().unwrap();
            self.active.push(n);
        }
        let (mut l, mut r, mut dry) = (0.0f32, 0.0f32, 0.0f32);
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
            // Kick and bass stay out of the reverb (it muddies them).
            if matches!(n.inst, Inst::Kick | Inst::Bass | Inst::SynthBass) {
                dry += s;
            }
            true
        });
        // Styles differ in how busy they are: even them out.
        let g = self.gain * 0.7 * [1.2, 0.77, 0.72, 0.86, 0.92][self.style];
        (l * g, r * g, ((l + r) * 0.5 - dry * 0.5) * g)
    }

    /// Write a piece starting at `start`; returns when it ends.
    fn compose(&mut self, start: f64) -> f64 {
        let si = style_for_year(self.year);
        self.style = si;
        let st = &STYLES[si];
        let rng = &mut self.rng;
        let root = st.roots.0 + rng.below((st.roots.1 - st.roots.0 + 1) as usize) as i32;
        let beat = 60.0 / st.bpm;
        let bar = beat * BEATS as f32;
        let a = *rng.pick(st.progs);
        let mut b = *rng.pick(st.progs);
        if b == a {
            b = st.progs[(st.progs.iter().position(|p| *p == a).unwrap() + 1) % st.progs.len()];
        }
        // Chords bar by bar: a groove on A, then A A B A B A under the tune.
        let mut chords: Vec<i32> = Vec::new();
        for p in [a, a, b, a, b, a] {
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
        let drum = |notes: &mut Vec<Note>, t: f64, inst: Inst, vel: f32, pan: f32| {
            notes.push(Note { start: t, dur: 0.05, freq: 0.0, vel, inst, pan });
        };

        // Groove: bass, chords and drums, bar by bar.
        for (i, &c) in chords.iter().enumerate() {
            let tri = [c, c + 2, c + 4];
            // A fill into each eight-bar section: the last bar's drums busier.
            let fill = i % 8 == 7;
            match si {
                0 => {
                    // Stride: low bass on one and three, the chord on two
                    // and four; a woodblock ticking along.
                    let bass = [deg(root, c) - 12, deg(root, c + 4) - 12];
                    for (k, b) in [0.0, 2.0].iter().enumerate() {
                        push(&mut notes, at(i, *b), 0.9, bass[k], 0.42, Inst::Piano, -0.2);
                        push(&mut notes, at(i, *b), 0.9, bass[k] - 12, 0.2, Inst::Piano, -0.2);
                    }
                    for bt in [1.0, 3.0] {
                        for (k, d) in tri.iter().enumerate() {
                            push(&mut notes, at(i, bt), 0.6, deg(root, *d), 0.15, Inst::Piano, -0.1 + 0.1 * k as f32);
                        }
                    }
                    if fill {
                        for (k, bt) in [2.5, 3.0, 3.5].iter().enumerate() {
                            for d in tri {
                                push(&mut notes, at(i, *bt), 0.4, deg(root, d) + 12 * (k as i32 / 2), 0.13, Inst::Piano, 0.1);
                            }
                        }
                    }
                    for bt in [1.0, 3.0] {
                        drum(&mut notes, at(i, bt), Inst::Block, 0.12, 0.35);
                    }
                    drum(&mut notes, at(i, 3.5), Inst::Block, 0.07, 0.35);
                }
                1 => {
                    // Walking bass, piano comping on the Charleston beat,
                    // ride cymbal, brushes on two and four.
                    let next = chords.get(i + 1).copied().unwrap_or(0);
                    let walk = [deg(root, c), deg(root, c + 2), deg(root, c + 4), deg(root, next) + if rng.unit() < 0.5 { 1 } else { -1 }];
                    for (k, m) in walk.iter().enumerate() {
                        push(&mut notes, at(i, k as f32), 0.85, m - 12, 0.5, Inst::Bass, -0.15);
                    }
                    for bt in [0.0, 1.5] {
                        for d in [c + 2, c + 4, c + 6] {
                            push(&mut notes, at(i, bt), 0.4, deg(root, d), 0.12, Inst::Piano, 0.25);
                        }
                    }
                    for bt in [0.0, 1.0, 1.5, 2.0, 3.0, 3.5] {
                        drum(&mut notes, at(i, bt), Inst::Ride, if bt.fract() > 0.0 { 0.12 } else { 0.18 }, 0.3);
                    }
                    for bt in [1.0, 3.0] {
                        drum(&mut notes, at(i, bt), Inst::Brush, 0.32, -0.1);
                        drum(&mut notes, at(i, bt), Inst::Hat, 0.1, 0.2);
                    }
                    for bt in 0..4 {
                        drum(&mut notes, at(i, bt as f32), Inst::Kick, 0.16, 0.0);
                    }
                    if fill {
                        for bt in [2.5, 3.0, 3.5] {
                            drum(&mut notes, at(i, bt), Inst::Snare, 0.22, -0.1);
                        }
                    }
                }
                2 => {
                    // Boogie bass in quavers, the chord pounded out on the
                    // off-beats, kick and snare backbeat, hats in quavers.
                    let boogie = [0, 4, 7, 9, 10, 9, 7, 4];
                    for (k, o) in boogie.iter().enumerate() {
                        push(&mut notes, at(i, k as f32 * 0.5), 0.45, deg(root, c) - 12 + o, 0.42, Inst::Bass, -0.1);
                    }
                    for k in 0..4 {
                        for d in tri {
                            push(&mut notes, at(i, k as f32 + 0.5), 0.3, deg(root, d), 0.09, Inst::Piano, 0.3);
                        }
                    }
                    for bt in [0.0, 2.0, 2.5] {
                        drum(&mut notes, at(i, bt), Inst::Kick, 0.55, 0.0);
                    }
                    for bt in [1.0, 3.0] {
                        drum(&mut notes, at(i, bt), Inst::Snare, 0.42, -0.05);
                    }
                    for k in 0..8 {
                        drum(&mut notes, at(i, k as f32 * 0.5), Inst::Hat, if k % 2 == 0 { 0.16 } else { 0.1 }, 0.3);
                    }
                    if fill {
                        for bt in [3.25, 3.5, 3.75] {
                            drum(&mut notes, at(i, bt), Inst::Snare, 0.3, 0.1);
                        }
                    }
                }
                3 => {
                    // Four on the floor, open hats on the off-beat, claps on
                    // two and four; octave bass; strings held, an arpeggio.
                    for k in 0..8 {
                        let low = k % 2 == 0;
                        push(&mut notes, at(i, k as f32 * 0.5), 0.4, deg(root, c) - if low { 24 } else { 12 }, 0.4, Inst::SynthBass, 0.0);
                    }
                    for d in [c, c + 2, c + 4] {
                        push(&mut notes, at(i, 0.0), 3.9, deg(root, d), 0.045, Inst::Pad, -0.3 + 0.3 * (d - c) as f32 / 2.0);
                    }
                    let arp = [c, c + 2, c + 4, c + 7, c + 4, c + 2, c + 4, c + 7];
                    for (k, d) in arp.iter().enumerate() {
                        push(&mut notes, at(i, k as f32 * 0.5), 0.35, deg(root, *d) + 12, 0.06, Inst::Arp, if k % 2 == 0 { 0.4 } else { -0.4 });
                    }
                    for bt in 0..4 {
                        drum(&mut notes, at(i, bt as f32), Inst::Kick, 0.6, 0.0);
                        drum(&mut notes, at(i, bt as f32 + 0.5), Inst::OpenHat, 0.14, 0.25);
                        drum(&mut notes, at(i, bt as f32), Inst::Hat, 0.08, 0.25);
                    }
                    for bt in [1.0, 3.0] {
                        drum(&mut notes, at(i, bt), Inst::Clap, 0.35, -0.05);
                    }
                    if fill {
                        for bt in [3.0, 3.25, 3.5, 3.75] {
                            drum(&mut notes, at(i, bt), Inst::Snare, 0.25, 0.1);
                        }
                    }
                }
                _ => {
                    // Four on the floor, claps, a shaker in semiquavers;
                    // off-beat piano chords and off-beat bass.
                    for bt in 0..4 {
                        drum(&mut notes, at(i, bt as f32), Inst::Kick, 0.6, 0.0);
                        let off = bt as f32 + 0.5;
                        push(&mut notes, at(i, off), 0.4, deg(root, c) - 12, 0.42, Inst::SynthBass, 0.0);
                        for (k, d) in [c + 2, c + 4, c + 7].iter().enumerate() {
                            push(&mut notes, at(i, off), 0.3, deg(root, *d), 0.09, Inst::Piano, -0.2 + 0.2 * k as f32);
                        }
                        drum(&mut notes, at(i, off), Inst::OpenHat, 0.08, 0.3);
                    }
                    for bt in [1.0, 3.0] {
                        drum(&mut notes, at(i, bt), Inst::Clap, 0.32, 0.0);
                    }
                    for k in 0..16 {
                        drum(&mut notes, at(i, k as f32 * 0.25), Inst::Shaker, if k % 2 == 1 { 0.1 } else { 0.06 }, -0.35);
                    }
                    for d in [c, c + 4] {
                        push(&mut notes, at(i, 0.0), 3.9, deg(root, d), 0.035, Inst::Pad, 0.0);
                    }
                    if fill {
                        for k in 0..4 {
                            drum(&mut notes, at(i, 3.0 + k as f32 * 0.25), Inst::Clap, 0.15 + 0.05 * k as f32, 0.0);
                        }
                    }
                }
            }
        }

        // The tune: two-bar phrases from bar 4, A A' B B' A A' B B' A A'.
        // Mostly steps and repeated notes, so it's singable.
        let motif = |rng: &mut Rng| -> Vec<(f32, f32, i32)> {
            let rh = *rng.pick(st.rhythms);
            rh.iter().map(|&(p, l)| (p, l, *rng.pick(&[-1, -1, 1, 1, 0, 0, 2, -2, 3]))).collect()
        };
        let ma = motif(rng);
        let mb = motif(rng);
        let mut d = st.tune_reg + chords[4] + 2;
        let phrases = [&ma, &ma, &mb, &mb, &ma, &ma, &mb, &mb, &ma, &ma];
        for (phrase, m) in phrases.iter().enumerate() {
            let bar0 = 4 + phrase * 2;
            // The second of each pair answers the first a step higher at its end.
            let answer = phrase % 2 == 1;
            for (k, &(p, l, step)) in m.iter().enumerate() {
                let bi = bar0 + (p as usize) / BEATS;
                let pos = p % BEATS as f32;
                d += step;
                if answer && k + 2 >= m.len() {
                    d += 1;
                }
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
                let vel = st.tune_vel * (0.85 + 0.3 * rng.unit()) * if pos.fract() == 0.0 { 1.0 } else { 0.88 };
                let t = at(bi, pos);
                push(&mut notes, t, l * st.legato, deg(root, d), vel, st.tune, 0.15);
                // Doublings: ragtime's tune in octaves, a clarinet a third
                // under the swing brass, bells over the modern pluck.
                match si {
                    0 => push(&mut notes, t, l * st.legato, deg(root, d) - 12, vel * 0.55, Inst::Piano, 0.05),
                    1 => push(&mut notes, t, l * st.legato, deg(root, d - 2), vel * 0.55, Inst::Clarinet, -0.25),
                    3 => push(&mut notes, t, l * st.legato, deg(root, d) - 12, vel * 0.4, Inst::Lead, -0.2),
                    4 if pos.fract() == 0.0 => push(&mut notes, t, l, deg(root, d) + 12, vel * 0.3, Inst::Bell, -0.2),
                    _ => {}
                }
            }
        }

        // End on the tonic, with a cymbal.
        let inst = match si {
            0 | 1 => Inst::Piano,
            2 => Inst::Guitar,
            _ => Inst::Pluck,
        };
        let held = 1.5 * BEATS as f32;
        for dd in [0, 2, 4, 7] {
            push(&mut notes, at(bars, 0.0), held, deg(root, dd), 0.16, inst, 0.0);
        }
        let low = if si >= 3 { Inst::SynthBass } else if si == 0 { Inst::Piano } else { Inst::Bass };
        push(&mut notes, at(bars, 0.0), held, deg(root, 0) - 12, 0.45, low, 0.0);
        push(&mut notes, at(bars, 0.0), held, deg(root, st.tune_reg), st.tune_vel, st.tune, 0.15);
        if si > 0 {
            drum(&mut notes, at(bars, 0.0), Inst::Kick, 0.5, 0.0);
            drum(&mut notes, at(bars, 0.0), Inst::Ride, 0.3, 0.3);
            drum(&mut notes, at(bars, 0.0), Inst::OpenHat, 0.25, -0.3);
        }

        let end = at(bars, 0.0) + (held * beat) as f64 + 3.0;
        notes.sort_by(|x, y| y.start.total_cmp(&x.start));
        self.queue = notes;
        end
    }
}

/// White noise from the time since a note started (the same for every
/// hit, which is how a drum machine sounds anyway).
fn wn(a: f32, salt: u32) -> f32 {
    let mut x = ((a * RATE) as u32).wrapping_mul(0x9E37_79B1) ^ salt;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x as f32 / u32::MAX as f32) * 2.0 - 1.0
}

/// Bright noise: white noise with the lows taken out.
fn hiss(a: f32, salt: u32) -> f32 {
    0.5 * (wn(a, salt) - wn(a - 1.0 / RATE, salt))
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
        Inst::Bass => (sin1(p) + 0.3 * sin1(p * 2.0) * (-a * 4.0).exp()) * (-a * 1.2).exp() * att(0.008),
        Inst::Clarinet => {
            // Odd harmonics, a breathy start and a late vibrato.
            let vib = 0.004 * sin1(a * 5.0) * ((a - 0.15).max(0.0) / 0.3).min(1.0);
            let q = p * (1.0 + vib);
            (sin1(q) + 0.35 * sin1(3.0 * q) + 0.12 * sin1(5.0 * q)) * 0.45 * att(0.05)
        }
        Inst::Pad => {
            // Two detuned voices of a soft saw, swelling in.
            let mut s = 0.0;
            for det in [0.997, 1.003] {
                let q = p * det;
                s += sin1(q) + 0.45 * sin1(2.0 * q) + 0.25 * sin1(3.0 * q) + 0.12 * sin1(4.0 * q);
            }
            s * 0.4 * att(0.3)
        }
        Inst::Arp => (sin1(p) + 0.3 * sin1(3.0 * p) + 0.15 * sin1(5.0 * p)) * (-a * 6.0).exp() * att(0.003),
        Inst::Bell => (sin1(p + 0.5 * (-a * 2.5).exp() * sin1(p * 3.5))) * (-a * 1.3).exp() * att(0.002),
        Inst::Brass => {
            // A saw that opens up as it's blown: the upper harmonics come in
            // over the first few hundredths, with a late vibrato.
            let open = (a / 0.05).min(1.0);
            let vib = 0.005 * sin1(a * 5.5) * ((a - 0.2).max(0.0) / 0.3).min(1.0);
            let q = p * (1.0 + vib);
            let mut s = 0.0;
            for h in 1..=7 {
                let hf = h as f32;
                s += sin1(q * hf) / hf * (-(hf - 1.0) * (1.1 - 0.75 * open)).exp();
            }
            s * 0.55 * att(0.02)
        }
        Inst::Guitar => {
            // A plucked, twangy string: bright harmonics dying fast, a
            // touch of tremolo arm.
            let vib = 0.006 * sin1(a * 6.0) * (a / 0.25).min(1.0);
            let q = p * (1.0 + vib);
            let mut s = 0.0;
            for h in 1..=6 {
                let hf = h as f32;
                s += sin1(q * hf) / hf.powf(0.8) * (-a * (1.5 + 1.4 * hf)).exp();
            }
            s * 0.5 * att(0.002)
        }
        Inst::Lead => {
            // A square-ish synth lead with a delayed vibrato.
            let vib = 0.006 * sin1(a * 5.8) * ((a - 0.12).max(0.0) / 0.2).min(1.0);
            let q = p * (1.0 + vib);
            (sin1(q) + sin1(3.0 * q) / 3.0 + sin1(5.0 * q) / 5.0 + sin1(7.0 * q) / 9.0) * 0.5 * att(0.006)
        }
        Inst::Pluck => {
            let bright = (-a * 9.0).exp();
            (sin1(p) + (0.5 * sin1(2.0 * p) + 0.3 * sin1(3.0 * p) + 0.15 * sin1(5.0 * p)) * bright) * (-a * 3.2).exp() * 0.6 * att(0.002)
        }
        Inst::SynthBass => {
            let bright = 0.25 + 0.75 * (-a * 10.0).exp();
            (sin1(p) + (0.5 * sin1(2.0 * p) + 0.33 * sin1(3.0 * p) + 0.2 * sin1(4.0 * p)) * bright) * 0.6 * att(0.004)
        }
        Inst::Kick => {
            // A sine that drops in pitch, with a click on top.
            let ph = 48.0 * a + 120.0 * (1.0 - (-a * 32.0).exp()) / 32.0;
            sin1(ph) * (-a * 8.0).exp() + 0.25 * wn(a, 7) * (-a * 250.0).exp()
        }
        Inst::Snare => 0.5 * sin1(a * 185.0) * (-a * 22.0).exp() + 0.9 * hiss(a, 11) * (-a * 16.0).exp(),
        Inst::Brush => 0.7 * hiss(a, 13) * att(0.015) * (-a * 10.0).exp(),
        Inst::Hat => 0.8 * hiss(a, 17) * (-a * 70.0).exp(),
        Inst::OpenHat => 0.6 * hiss(a, 19) * (-a * 9.0).exp() * att(0.002),
        Inst::Ride => {
            0.35 * hiss(a, 23) * (-a * 7.0).exp() + 0.12 * (sin1(a * 3150.0) + sin1(a * 4730.0) + 0.6 * sin1(a * 6120.0)) * (-a * 3.5).exp()
        }
        Inst::Clap => {
            // Three quick slaps and a short tail.
            let mut env = 0.0;
            for k in 0..3 {
                let u = a - k as f32 * 0.011;
                if u >= 0.0 {
                    env += (-u * 120.0).exp();
                }
            }
            env += 0.5 * (-a * 18.0).exp();
            0.6 * hiss(a, 29) * env
        }
        Inst::Shaker => 0.5 * hiss(a, 31) * att(0.012) * (-a * 30.0).exp(),
        Inst::Block => (sin1(a * 880.0) * (-a * 45.0).exp() + 0.4 * sin1(a * 1630.0) * (-a * 70.0).exp()) * att(0.001),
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
            assert!(m.next_piece >= last + 8.0, "{year}: no quiet after the piece");
        }
    }
}
