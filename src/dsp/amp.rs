//! Twelve amplifiers: one circuit, twelve sets of parts.
//!
//! Coupling, one to three valves with their bias, the tone stack solved as
//! the network it is, and a power stage that sinks when it is leant on.

use super::filter::{Biquad, Walk};
use super::levels;
use super::over::Over;
use super::v::{db, sat};
use super::V;

pub const KINDS: usize = 12;

/// The parts of a treble-middle-bass network.
#[derive(Clone, Copy)]
pub struct Parts {
    /// Treble, bass and middle pots, and the slope resistor.
    pub r: [f64; 4],
    pub c: [f64; 3],
}

const TWEED: Parts = Parts { r: [250e3, 1e6, 25e3, 56e3], c: [250e-12, 20e-9, 20e-9] };
const BLACK: Parts = Parts { r: [250e3, 250e3, 10e3, 100e3], c: [250e-12, 100e-9, 47e-9] };
const BRITISH: Parts = Parts { r: [220e3, 1e6, 22e3, 33e3], c: [470e-12, 22e-9, 22e-9] };
const HEAVY: Parts = Parts { r: [250e3, 1e6, 25e3, 47e3], c: [500e-12, 20e-9, 20e-9] };
const CHIME: Parts = Parts { r: [1e6, 1e6, 10e3, 100e3], c: [50e-12, 22e-9, 22e-9] };

impl Parts {
    /// Numerator and denominator in s, for treble `t`, middle `m`, bass `l`.
    pub fn poly(&self, t: f64, m: f64, l: f64) -> ([f64; 4], [f64; 4]) {
        let [r1, r2, r3, r4] = self.r;
        let [c1, c2, c3] = self.c;
        let (c12, c13, c23, c123) = (c1 * c2, c1 * c3, c2 * c3, c1 * c2 * c3);
        let b = [
            0.0,
            t * c1 * r1 + m * c3 * r3 + l * (c1 + c2) * r2 + (c1 + c2) * r3,
            t * (c12 + c13) * r1 * r4 - m * m * (c13 + c23) * r3 * r3 + m * (c13 * r1 * r3 + (c13 + c23) * r3 * r3) + l * (c12 * r1 * r2 + (c12 + c13) * r2 * r4) + l * m * (c13 + c23) * r2 * r3 + c12 * r1 * r3 + (c12 + c13) * r3 * r4,
            l * m * c123 * (r1 + r4) * r2 * r3 + (m - m * m) * c123 * (r1 + r4) * r3 * r3 + t * (1.0 - m) * c123 * r1 * r3 * r4 + t * l * c123 * r1 * r2 * r4,
        ];
        let a = [
            1.0,
            c1 * r1 + (c1 + c2) * r3 + (c2 + c3) * r4 + m * c3 * r3 + l * (c1 + c2) * r2,
            m * (c13 * r1 * r3 - c23 * r3 * r4 + (c13 + c23) * r3 * r3) + l * m * (c13 + c23) * r2 * r3 - m * m * (c13 + c23) * r3 * r3
                + l * (c12 * r2 * r4 + c12 * r1 * r2 + c13 * r2 * r4 + c23 * r2 * r4)
                + (c12 + c13) * r1 * r4
                + (c12 + c13 + c23) * r3 * r4
                + c12 * r1 * r3,
            l * m * c123 * (r1 + r4) * r2 * r3 - m * m * c123 * (r1 + r4) * r3 * r3 + m * c123 * (r3 * r3 * r4 + r1 * r3 * r3 - r1 * r3 * r4) + l * c123 * r1 * r2 * r4 + c123 * r1 * r3 * r4,
        ];
        (b, a)
    }
}

/// The stack, as a third-order filter.
#[derive(Clone, Copy, Default)]
struct Stack {
    b: [f64; 4],
    a: [f64; 3],
    s: [V; 3],
}

impl Stack {
    fn set(&mut self, p: &Parts, t: f64, m: f64, l: f64, fs: f64) {
        let (b, a) = p.poly(t, m, l);
        let k = 2.0 * fs;
        let z = |c: [f64; 4]| {
            let [c0, c1, c2, c3] = [c[0], c[1] * k, c[2] * k * k, c[3] * k * k * k];
            [c0 + c1 + c2 + c3, 3.0 * c0 + c1 - c2 - 3.0 * c3, 3.0 * c0 - c1 - c2 + 3.0 * c3, c0 - c1 + c2 - c3]
        };
        let (b, a) = (z(b), z(a));
        self.b = b.map(|x| x / a[0]);
        self.a = [a[1] / a[0], a[2] / a[0], a[3] / a[0]];
    }
    #[inline(always)]
    fn run(&mut self, x: V) -> V {
        let y = x * self.b[0] + self.s[0];
        self.s[0] = x * self.b[1] - y * self.a[0] + self.s[1];
        self.s[1] = x * self.b[2] - y * self.a[1] + self.s[2];
        self.s[2] = x * self.b[3] - y * self.a[2];
        y
    }
}

/// What tells one amplifier from another.
struct Voice {
    /// Input coupling, Hz: how much of the low end meets the first valve.
    hp: f64,
    /// Treble let round a low volume pot, dB.
    bright: f64,
    /// First valve, dB at gain 0 and 1; and the valves that follow.
    gain: (f64, f64),
    then: &'static [f64],
    /// How far off centre the valves sit.
    bias: f64,
    /// Top of the preamp, Hz.
    lp: f64,
    stack: Parts,
    /// Power stage, dB, and how much it sinks.
    power: f64,
    sag: f64,
    /// What the transformer, the box and the years add: Hz, Q, dB.
    body: [(f64, f64, f64); 3],
}

const NONE: (f64, f64, f64) = (1_000.0, 0.7, 0.0);

#[rustfmt::skip]
const VOICES: [Voice; KINDS] = [
    // Velvet: small, round, gives in early.
    Voice { hp: 60.0, bright: 1.0, gain: (6.0, 38.0), then: &[4.0], bias: 0.32, lp: 6_500.0, stack: TWEED, power: 14.0, sag: 0.55, body: [(420.0, 0.8, 3.0), NONE, NONE] },
    // Porcelain: clean and wide, a hollow in the middle.
    Voice { hp: 35.0, bright: 5.0, gain: (0.0, 26.0), then: &[2.0], bias: 0.18, lp: 12_000.0, stack: BLACK, power: 8.0, sag: 0.18, body: [NONE, NONE, NONE] },
    // Chrome: transistors, cold and even.
    Voice { hp: 30.0, bright: 2.0, gain: (-6.0, 16.0), then: &[], bias: 0.0, lp: 15_000.0, stack: BLACK, power: 2.0, sag: 0.0, body: [(300.0, 0.6, -2.0), (4_500.0, 0.7, 2.5), NONE] },
    // Bell: chimes when picked, growls when hit.
    Voice { hp: 90.0, bright: 6.0, gain: (6.0, 36.0), then: &[4.0], bias: 0.26, lp: 11_000.0, stack: CHIME, power: 14.0, sag: 0.4, body: [(2_600.0, 0.8, 3.5), (180.0, 0.8, -2.0), NONE] },
    // Marigold: the big stage of the late sixties.
    Voice { hp: 110.0, bright: 7.0, gain: (8.0, 44.0), then: &[8.0], bias: 0.24, lp: 9_000.0, stack: BRITISH, power: 12.0, sag: 0.3, body: [(700.0, 0.7, 2.0), NONE, NONE] },
    // Brass: the same, ten years on and in a hurry.
    Voice { hp: 170.0, bright: 5.0, gain: (12.0, 46.0), then: &[14.0, 2.0], bias: 0.22, lp: 8_000.0, stack: BRITISH, power: 6.0, sag: 0.18, body: [(850.0, 0.8, 2.5), NONE, NONE] },
    // Ember: tweed, four speakers, on its way up.
    Voice { hp: 75.0, bright: 4.0, gain: (6.0, 40.0), then: &[6.0], bias: 0.30, lp: 8_500.0, stack: TWEED, power: 13.0, sag: 0.45, body: [(520.0, 0.8, 2.0), (2_200.0, 1.0, 1.5), NONE] },
    // Honey: sings for as long as it is held.
    Voice { hp: 150.0, bright: 1.0, gain: (14.0, 48.0), then: &[14.0, 4.0], bias: 0.20, lp: 5_200.0, stack: BLACK, power: 6.0, sag: 0.35, body: [(620.0, 0.7, 5.0), (3_800.0, 0.9, -2.0), NONE] },
    // Magma: three valves and a wide low end.
    Voice { hp: 120.0, bright: 0.0, gain: (18.0, 54.0), then: &[18.0, 10.0], bias: 0.24, lp: 6_800.0, stack: HEAVY, power: 5.0, sag: 0.25, body: [(110.0, 0.9, 3.5), (650.0, 0.7, -2.5), NONE] },
    // Obsidian: the same heat, held tight.
    Voice { hp: 260.0, bright: 0.0, gain: (20.0, 56.0), then: &[20.0, 10.0], bias: 0.14, lp: 7_800.0, stack: HEAVY, power: 3.0, sag: 0.05, body: [(95.0, 1.0, 4.5), (1_700.0, 0.9, 3.0), (450.0, 0.8, -3.0)] },
    // Paper: a transistor radio with ideas.
    Voice { hp: 260.0, bright: 3.0, gain: (10.0, 44.0), then: &[], bias: 0.45, lp: 4_200.0, stack: BRITISH, power: 8.0, sag: 0.0, body: [(1_300.0, 1.4, 6.0), (300.0, 0.8, -4.0), NONE] },
    // Glass: no amplifier at all, a wooden box and air.
    Voice { hp: 45.0, bright: 4.0, gain: (-10.0, 6.0), then: &[], bias: 0.05, lp: 18_000.0, stack: BLACK, power: -4.0, sag: 0.0, body: [(118.0, 1.8, 4.5), (900.0, 0.5, -9.0), (7_500.0, 0.6, 6.0)] },
];

pub struct Amp {
    over: Over,
    hp: Biquad,
    bright: Biquad,
    dc: [Biquad; 3],
    lp: [Biquad; 3],
    stack: Stack,
    body: [Biquad; 3],
    presence: Biquad,
    out: Biquad,
    at: Walk<5>,
    kind: usize,
    fs: f64,
    gain: [f64; 3],
    power: f64,
    makeup: f64,
    /// Current drawn by the power stage.
    pub load: f64,
}

impl Amp {
    pub fn new(fs: f64) -> Self {
        Self {
            over: Over::new(fs),
            hp: Biquad::default(),
            bright: Biquad::default(),
            dc: Default::default(),
            lp: Default::default(),
            stack: Stack::default(),
            body: Default::default(),
            presence: Biquad::default(),
            out: Biquad::default(),
            at: Walk::new(),
            kind: 99,
            fs,
            gain: [1.0; 3],
            power: 1.0,
            makeup: 1.0,
            load: 0.0,
        }
    }

    fn tune(&mut self, kind: usize) {
        let v = &VOICES[kind];
        let [g, bass, mid, treble, presence] = self.at.x;
        let fs = self.fs;
        let hi = fs * Over::factor(fs) as f64;
        self.hp.high1(v.hp, fs);
        self.bright.shelf(1_600.0, v.bright * (1.0 - g), true, fs);
        self.gain = std::array::from_fn(|i| if i == 0 { db(v.gain.0 + (v.gain.1 - v.gain.0) * g) } else { v.then.get(i - 1).map_or(1.0, |x| db(*x)) });
        for i in 0..3 {
            self.dc[i].high1(if i == 0 { 28.0 } else { 0.6 * v.hp }, hi);
            self.lp[i].low1(v.lp * 1.6, hi);
            let (f, q, d) = v.body[i];
            self.body[i].peak(f, q, d, fs);
        }
        // Pots have a law, and the bass one is logarithmic.
        let taper = |x: f64| (10f64.powf(1.6 * x) - 1.0) / (10f64.powf(1.6) - 1.0);
        self.stack.set(&v.stack, treble.clamp(0.0, 1.0), mid.clamp(0.0, 1.0), taper(bass.clamp(0.0, 1.0)).max(0.002), hi);
        self.presence.shelf(3_200.0, 13.0 * presence - 3.0, true, fs);
        self.out.high1(25.0, fs);
        // The stack takes some ten decibels away.
        self.power = db(v.power + 9.0);
        self.makeup = db(levels::at(&levels::AMP[kind], g));
    }

    pub fn run(&mut self, buf: &mut [V], kind: usize, set: [f64; 5]) {
        if self.at.to(set) || self.kind != kind {
            self.kind = kind;
            self.tune(kind);
        }
        let v = &VOICES[kind];
        let bias = v.bias;
        let rest = sat(bias);
        let stages = 1 + v.then.len();
        let sink = 1.0 / (0.045 * self.fs);
        let Self { over, hp, bright, dc, lp, stack, body, presence, out, gain, power, load, makeup, .. } = self;
        for x in buf {
            let y = bright.run(hp.run(*x));
            let p = *power / (1.0 + v.sag * *load);
            let mut drawn = 0.0;
            let y = over.run(y, |x| {
                let mut y = x;
                for i in 0..stages {
                    // Each valve turns the wave over, so the next one leans
                    // on the other side of it.
                    y = -(y * gain[i]).map(|x| sat(x + bias) - rest);
                    y = lp[i].run(dc[i].run(y));
                }
                let y = stack.run(y) * p;
                drawn = y.peak();
                y.map(sat)
            });
            *load += (drawn.min(4.0) - *load) * sink;
            let mut y = out.run(y);
            for b in body.iter_mut() {
                y = b.run(y);
            }
            *x = presence.run(y) * *makeup;
        }
    }

    pub fn clear(&mut self) {
        let fs = self.fs;
        *self = Self::new(fs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Complex numbers, the few that are needed.
    type C = (f64, f64);
    fn mul(a: C, b: C) -> C {
        (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
    }
    fn div(a: C, b: C) -> C {
        let d = b.0 * b.0 + b.1 * b.1;
        ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d)
    }
    fn sub(a: C, b: C) -> C {
        (a.0 - b.0, a.1 - b.1)
    }

    /// The same network by its nodes, Kirchhoff and elimination, against the
    /// polynomial above.
    #[test]
    fn the_stack_is_the_network() {
        for (name, p) in [("tweed", TWEED), ("black", BLACK), ("british", BRITISH), ("heavy", HEAVY), ("chime", CHIME)] {
            for (t, m, l) in [(0.5, 0.5, 0.5), (0.9, 0.1, 0.3), (0.1, 0.9, 0.8), (0.3, 0.4, 0.05)] {
                for f in [60.0, 300.0, 1_000.0, 5_000.0] {
                    let w = std::f64::consts::TAU * f;
                    // Nodes: 0 top of treble, 1 treble/bass joint, 2 slope,
                    // 3 bass/middle joint, 4 middle wiper, 5 output wiper.
                    // Driven from 1 V.
                    let mut a = [[(0.0, 0.0); 7]; 6];
                    let mut link = |i: usize, j: usize, y: C| {
                        a[i][i] = (a[i][i].0 + y.0, a[i][i].1 + y.1);
                        a[j][j] = (a[j][j].0 + y.0, a[j][j].1 + y.1);
                        a[i][j] = sub(a[i][j], y);
                        a[j][i] = sub(a[j][i], y);
                    };
                    let [r1, r2, r3, r4] = p.r;
                    let [c1, c2, c3] = p.c;
                    link(0, 5, (1.0 / ((1.0 - t) * r1), 0.0));
                    link(5, 1, (1.0 / (t * r1), 0.0));
                    link(2, 1, (0.0, w * c2));
                    link(1, 3, (1.0 / (l * r2), 0.0));
                    link(3, 4, (1.0 / ((1.0 - m) * r3), 0.0));
                    link(2, 4, (0.0, w * c3));
                    a[4][4].0 += 1.0 / (m * r3);
                    a[0][0].1 += w * c1;
                    a[0][6].1 += w * c1;
                    a[2][2].0 += 1.0 / r4;
                    a[2][6].0 += 1.0 / r4;
                    for i in 0..6 {
                        for j in 0..6 {
                            if i != j {
                                let k = div(a[j][i], a[i][i]);
                                for c in 0..7 {
                                    a[j][c] = sub(a[j][c], mul(k, a[i][c]));
                                }
                            }
                        }
                    }
                    let net = div(a[5][6], a[5][5]);
                    let (b, d) = p.poly(t, m, l);
                    let at = |c: [f64; 4]| (c[0] - c[2] * w * w, c[1] * w - c[3] * w * w * w);
                    let poly = div(at(b), at(d));
                    let e = sub(net, poly);
                    assert!(e.0.hypot(e.1) < 1e-6, "{name} t{t} m{m} l{l} {f} Hz: {net:?} {poly:?}");
                }
            }
        }
    }
}
