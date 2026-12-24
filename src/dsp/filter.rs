//! Filters: biquads for everything that stands still, a state-variable one
//! for what sweeps, and a value that walks to where it is sent.

use super::V;
use std::f64::consts::{PI, TAU};

/// Second order, transposed direct form II.
#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    s: [V; 2],
}

impl Biquad {
    fn set(&mut self, b: [f64; 3], a: [f64; 3]) {
        self.b = b.map(|x| x / a[0]);
        self.a = [a[1] / a[0], a[2] / a[0]];
    }
    fn wa(f: f64, fs: f64, q: f64) -> (f64, f64) {
        let w = TAU * f.min(0.47 * fs) / fs;
        (w.cos(), w.sin() / (2.0 * q))
    }
    pub fn low(&mut self, f: f64, q: f64, fs: f64) {
        let (c, a) = Self::wa(f, fs, q);
        self.set([0.5 * (1.0 - c), 1.0 - c, 0.5 * (1.0 - c)], [1.0 + a, -2.0 * c, 1.0 - a]);
    }
    pub fn high(&mut self, f: f64, q: f64, fs: f64) {
        let (c, a) = Self::wa(f, fs, q);
        self.set([0.5 * (1.0 + c), -1.0 - c, 0.5 * (1.0 + c)], [1.0 + a, -2.0 * c, 1.0 - a]);
    }
    pub fn peak(&mut self, f: f64, q: f64, db: f64, fs: f64) {
        let (c, a) = Self::wa(f, fs, q);
        let g = 10f64.powf(db / 40.0);
        self.set([1.0 + a * g, -2.0 * c, 1.0 - a * g], [1.0 + a / g, -2.0 * c, 1.0 - a / g]);
    }
    pub fn shelf(&mut self, f: f64, db: f64, top: bool, fs: f64) {
        let (c, a) = Self::wa(f, fs, 0.707);
        let g = 10f64.powf(db / 40.0);
        let k = 2.0 * g.sqrt() * a;
        let s = if top { -1.0 } else { 1.0 };
        self.set(
            [g * ((g + 1.0) - s * (g - 1.0) * c + k), s * 2.0 * g * ((g - 1.0) - s * (g + 1.0) * c), g * ((g + 1.0) - s * (g - 1.0) * c - k)],
            [(g + 1.0) + s * (g - 1.0) * c + k, -s * 2.0 * ((g - 1.0) + s * (g + 1.0) * c), (g + 1.0) + s * (g - 1.0) * c - k],
        );
    }
    /// First order, for couplings and gentle tops.
    pub fn low1(&mut self, f: f64, fs: f64) {
        let k = (PI * f.min(0.47 * fs) / fs).tan();
        self.set([k, k, 0.0], [1.0 + k, k - 1.0, 0.0]);
    }
    pub fn high1(&mut self, f: f64, fs: f64) {
        let k = (PI * f.min(0.47 * fs) / fs).tan();
        self.set([1.0, -1.0, 0.0], [1.0 + k, k - 1.0, 0.0]);
    }
    #[inline(always)]
    pub fn run(&mut self, x: V) -> V {
        let y = x * self.b[0] + self.s[0];
        self.s[0] = x * self.b[1] - y * self.a[0] + self.s[1];
        self.s[1] = x * self.b[2] - y * self.a[1];
        y
    }
    pub fn clear(&mut self) {
        self.s = [V::ZERO; 2];
    }
    /// Level at `f`, for the picture and the tests.
    pub fn at(&self, f: f64, fs: f64) -> f64 {
        let w = TAU * f / fs;
        let mag = |c0: f64, c1: f64, c2: f64| (c0 + c1 * w.cos() + c2 * (2.0 * w).cos()).hypot(c1 * w.sin() + c2 * (2.0 * w).sin());
        mag(self.b[0], self.b[1], self.b[2]) / mag(1.0, self.a[0], self.a[1])
    }
}

/// State-variable, trapezoidal: may be swept as fast as anybody likes.
#[derive(Clone, Copy, Debug, Default)]
pub struct Svf {
    g: f64,
    k: f64,
    a1: f64,
    s: [V; 2],
}

impl Svf {
    pub fn tune(&mut self, f: f64, q: f64, fs: f64) {
        self.g = (PI * f.min(0.45 * fs) / fs).tan();
        self.k = 1.0 / q;
        self.a1 = 1.0 / (1.0 + self.g * (self.g + self.k));
    }
    /// Low, band (unity at the top) and high.
    #[inline(always)]
    pub fn run(&mut self, x: V) -> (V, V, V) {
        let v3 = x - self.s[1];
        let v1 = (self.s[0] + v3 * self.g) * self.a1;
        let v2 = self.s[1] + v1 * self.g;
        self.s[0] = v1 * 2.0 - self.s[0];
        self.s[1] = v2 * 2.0 - self.s[1];
        (v2, v1 * self.k, x - v1 * self.k - v2)
    }
    pub fn clear(&mut self) {
        self.s = [V::ZERO; 2];
    }
}

/// A control on its way: set once a tick, read once a sample, and exactly
/// there in the end.
#[derive(Clone, Copy, Debug, Default)]
pub struct Glide {
    now: f64,
    step: f64,
    left: u32,
    set: bool,
}

impl Glide {
    #[inline]
    pub fn to(&mut self, x: f64, n: u32) {
        if !self.set {
            *self = Self { now: x, step: 0.0, left: 0, set: true };
        } else if (x - self.now).abs() < 1e-9 {
            (self.now, self.step, self.left) = (x, 0.0, 0);
        } else {
            // One pole seen from the tick, a straight line from the sample.
            let aim = if (x - self.now).abs() < 1e-5 { x } else { self.now + (x - self.now) * 0.03 };
            self.step = (aim - self.now) / f64::from(n);
            self.left = n;
        }
    }
    #[inline(always)]
    pub fn next(&mut self) -> f64 {
        if self.left > 0 {
            self.left -= 1;
            self.now += self.step;
        }
        self.now
    }
    pub fn now(&self) -> f64 {
        self.now
    }
    pub fn land(&mut self) {
        self.set = false;
    }
}

/// Smooths what is recomputed once a tick. True while still moving.
#[derive(Clone, Copy, Debug)]
pub struct Walk<const N: usize> {
    pub x: [f64; N],
    set: bool,
}

impl<const N: usize> Default for Walk<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> Walk<N> {
    pub fn new() -> Self {
        Self { x: [0.0; N], set: false }
    }
    pub fn to(&mut self, want: [f64; N]) -> bool {
        if self.set && self.x == want {
            return false;
        }
        for (x, w) in self.x.iter_mut().zip(want) {
            *x = if self.set && (w - *x).abs() > 1e-4 * (1.0 + w.abs()) { *x + 0.03 * (w - *x) } else { w };
        }
        self.set = true;
        true
    }
    pub fn land(&mut self) {
        self.set = false;
    }
}
