//! Ten ways of not standing still.

use super::delay::{Line, Shift, cents};
use super::filter::{Biquad, Glide, Walk};
use super::{TICK, V};
use std::f64::consts::TAU;

pub const KINDS: usize = 10;

pub struct Motion {
    fs: f64,
    line: Line,
    up: Shift,
    down: Shift,
    phase: f64,
    slow: f64,
    all: [(V, V); 6],
    back: V,
    tone: Biquad,
    split: [Biquad; 2],
    at: Walk<1>,
    kind: usize,
    depth: Glide,
    colour: Glide,
    mix: Glide,
    /// Rotor speed, turns a second: heavy, so it takes its time.
    rotor: [f64; 2],
    angle: [f64; 2],
    /// Where the turn is, for the picture.
    pub turn: f64,
}

#[inline(always)]
fn sine(x: f64) -> f64 {
    (TAU * x).sin()
}

impl Motion {
    pub fn new(fs: f64) -> Self {
        Self {
            fs,
            line: Line::new(0.06 * fs),
            up: Shift::new(fs, 0.055),
            down: Shift::new(fs, 0.055),
            phase: 0.0,
            slow: 0.0,
            all: [(V::ZERO, V::ZERO); 6],
            back: V::ZERO,
            tone: Biquad::default(),
            split: Default::default(),
            at: Walk::new(),
            kind: 99,
            depth: Glide::default(),
            colour: Glide::default(),
            mix: Glide::default(),
            rotor: [0.0; 2],
            angle: [0.0, 0.4],
            turn: 0.0,
        }
    }

    pub fn run(&mut self, buf: &mut [V], kind: usize, rate: f64, depth: f64, colour: f64, mix: f64) {
        let fs = self.fs;
        if self.at.to([colour]) || self.kind != kind {
            self.kind = kind;
            let c = self.at.x[0];
            self.tone.low1(match kind { 9 => 900.0 * 10f64.powf(c), _ => 2_500.0 * 5f64.powf(c) }, fs);
            self.split[0].low(800.0, 0.6, fs);
            self.split[1].high(800.0, 0.6, fs);
        }
        self.depth.to(depth, TICK as u32);
        self.colour.to(colour, TICK as u32);
        self.mix.to(mix, TICK as u32);
        let step = rate / fs;
        let ms = 0.001 * fs;
        let (det_up, det_dn) = (cents(4.0 + 36.0 * depth), cents(-4.0 - 36.0 * depth));
        // The horn spins a little faster than the drum, and gets there sooner.
        let near = buf.len() as f64 / fs;
        self.rotor[0] += (rate - self.rotor[0]) * (near / 0.5).min(1.0);
        self.rotor[1] += (0.85 * rate - self.rotor[1]) * (near / 1.8).min(1.0);
        for x in buf {
            self.phase += step;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }
            let (d, c, m) = (self.depth.next(), self.colour.next(), self.mix.next());
            let p = self.phase;
            let dry = *x;
            let wet = match kind {
                0 => {
                    self.line.write(dry);
                    let (a, b) = (sine(p), sine(p + 0.25));
                    let y = self.line.read2(ms * (7.0 + 3.6 * d * a), ms * (7.0 + 3.6 * d * b));
                    let z = self.line.read2(ms * (11.5 - 3.0 * d * b), ms * (11.5 + 3.0 * d * a));
                    self.tone.run(y + z * 0.6) * 0.85
                }
                1 => {
                    self.line.write(dry);
                    self.slow = (self.slow + 6.1 / fs).fract();
                    let mut y = V::ZERO;
                    for k in 0..3 {
                        let o = k as f64 / 3.0;
                        let s = 2.6 * d * sine(p + o) + 0.32 * d * sine(self.slow + o);
                        let t = self.line.read(ms * (9.0 + 1.7 * k as f64 + s));
                        let pan = [0.15, 0.5, 0.85][k];
                        y += t.by(V([1.2 * (1.0 - pan) + 0.2, 1.2 * pan + 0.2]));
                    }
                    self.tone.run(y) * 0.62
                }
                2 => {
                    // Down to a third of a millisecond, by octaves.
                    let s = |p: f64| ms * 0.35 * 20f64.powf(d * (0.5 - 0.5 * (TAU * p).cos()));
                    self.line.write(dry + self.back * (0.93 * c));
                    let y = self.line.read2(s(p), s(p + 0.12));
                    self.back = y;
                    y
                }
                3 => {
                    let g = |p: f64| {
                        let f = 260.0 * 12f64.powf(d * (0.5 + 0.5 * sine(p)) + 0.12);
                        let k = (std::f64::consts::PI * f.min(0.4 * fs) / fs).tan();
                        (k - 1.0) / (k + 1.0)
                    };
                    let a = V([g(p), g(p + 0.15)]);
                    let mut y = dry + self.back * (0.82 * c);
                    for (x1, y1) in &mut self.all {
                        let z = a.by(y - *y1) + *x1;
                        (*x1, *y1) = (y, z);
                        y = z;
                    }
                    self.back = y;
                    y
                }
                4 => {
                    // From a swell to a switch.
                    let s = sine(p);
                    let hard = (s * (1.0 + 14.0 * c * c)).tanh() / (1.0 + 14.0 * c * c).tanh();
                    dry * (1.0 - d * (0.5 - 0.5 * hard))
                }
                5 => {
                    self.line.write(dry);
                    let s = 2.0 * d / (0.4 + rate) * (1.0 - 0.25 * c);
                    let y = self.line.read(ms * (4.0 + (s * sine(p)).clamp(-3.8, 12.0)));
                    self.tone.run(y)
                }
                6 => {
                    for k in 0..2 {
                        self.angle[k] = (self.angle[k] + self.rotor[k] / fs).fract();
                    }
                    let (lo, hi) = (self.split[0].run(dry), -self.split[1].run(dry));
                    let t = sine(self.angle[0]);
                    let q = sine(self.angle[0] + 0.25);
                    self.line.write(hi);
                    let mut y = self.line.read2(ms * (1.6 + 0.55 * d * t), ms * (1.6 + 0.55 * d * q));
                    y = y.by(V([1.0 - 0.42 * d * (0.5 + 0.5 * t), 1.0 - 0.42 * d * (0.5 + 0.5 * q)]));
                    let b = sine(self.angle[1]);
                    let lo = lo.by(V([1.0 - 0.22 * d * (0.5 + 0.5 * b), 1.0 - 0.22 * d * (0.5 - 0.5 * b)]));
                    self.tone.run(y) * (1.0 + 0.5 * c) + lo
                }
                7 => {
                    let s = sine(p);
                    let hard = (s * (1.0 + 9.0 * c * c)).tanh() / (1.0 + 9.0 * c * c).tanh() * d;
                    let a = 0.25 * std::f64::consts::PI * (1.0 + hard);
                    dry.by(V([a.cos(), a.sin()])) * std::f64::consts::SQRT_2
                }
                8 => {
                    self.up.write(dry);
                    self.down.write(dry);
                    let (a, b) = (self.up.read(det_up), self.down.read(det_dn));
                    self.tone.run(V([a.0[0] + 0.25 * b.0[0], b.0[1] + 0.25 * a.0[1]]))
                }
                _ => {
                    let y = self.tone.run(dry);
                    self.up.write(dry);
                    self.down.write(y);
                    self.up.read(2.0) * (d * 0.9) + self.down.read(0.5) * ((1.0 - d) * 1.2)
                }
            };
            *x = match kind {
                // These are the signal, moved; the rest is laid beside it.
                4..=7 => dry.to(wet, m),
                _ => dry * (1.0 - 0.7 * m * m) + wet * (m * (1.6 - 0.6 * m)),
            };
        }
        self.turn = if kind == 6 { self.angle[0] } else { self.phase };
    }

    pub fn clear(&mut self) {
        self.line.clear();
        self.up.clear();
        self.down.clear();
        self.all = [(V::ZERO, V::ZERO); 6];
        self.back = V::ZERO;
        self.tone.clear();
        self.split.iter_mut().for_each(Biquad::clear);
        self.at.land();
        self.depth.land();
        self.colour.land();
        self.mix.land();
        self.rotor = [0.0; 2];
    }
}
