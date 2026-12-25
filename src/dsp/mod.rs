//! Ten effects, one at a time, in one file per machine:
//!
//! ```text
//! shifter + harmony   Bend, Shift, Detune, Harmony
//! comb + mover        Yawn, Spiral, Talk
//! lamp                Lamp
//! steps               Steps, Chance
//! engine              which one, how much of it, and when to sleep
//! ```
//!
//! Each is the original's own program, read and written again. Where every
//! number comes from, and how sure of it we are, is in `docs/CIRCUIT.md`.

pub mod comb;
pub mod engine;
#[cfg(test)]
pub mod golden;
pub mod harmony;
pub mod lamp;
pub mod mover;
pub mod shifter;
pub mod steps;

/// The original's sample rate. Lengths in these files are counted in it.
pub const RATE: f64 = 44_100.0;
/// Samples between two looks at the controls.
pub const TICK: usize = 16;
/// Where the original's registers are full: 18 dB over full scale.
pub const FULL: f32 = 8.0;

/// The original's numbers are fixed point, 1.0 = 2^28.
pub const fn q(w: u32) -> f64 {
    w as i32 as f64 / 268_435_456.0
}

/// Moves a filter from the original's rate to another. Both ends of the
/// bilinear transform: a shape stays the shape it was. At the original's rate
/// nothing changes.
#[derive(Clone, Copy, Debug)]
pub struct Warp(f64);

impl Warp {
    pub fn new(fs: f64) -> Self {
        Self((fs - RATE) / (fs + RATE))
    }

    /// y = b0·x + b1·x' + a1·y'
    pub fn first(self, [b0, b1, a1]: [f64; 3]) -> [f64; 3] {
        let g = self.0;
        let n = 1.0 + g * a1;
        [(b0 - g * b1) / n, (b1 - g * b0) / n, (g + a1) / n]
    }

    /// y = b0·x + b1·x' + b2·x'' + a1·y' + a2·y''
    pub fn second(self, [b0, b1, b2, a1, a2]: [f64; 5]) -> [f64; 5] {
        let g = self.0;
        let turn = |p: [f64; 3]| [p[0] - g * p[1] + g * g * p[2], (1.0 + g * g) * p[1] - 2.0 * g * (p[0] + p[2]), g * g * p[0] - g * p[1] + p[2]];
        let (b, a) = (turn([b0, b1, b2]), turn([1.0, -a1, -a2]));
        [b[0] / a[0], b[1] / a[0], b[2] / a[0], -a[1] / a[0], -a[2] / a[0]]
    }
}

/// One-pole coefficient that covers 63 % of the way in `seconds`.
pub fn pole(seconds: f64, fs: f64) -> f64 {
    if seconds <= 0.0 { 0.0 } else { (-1.0 / (seconds * fs)).exp() }
}

/// A control on its way to where it was put. It arrives exactly, and then
/// costs nothing.
#[derive(Clone, Copy, Debug)]
pub struct Smooth {
    pub now: f32,
    pub target: f32,
    k: f32,
    eps: f32,
}

impl Smooth {
    /// `seconds` is the time constant, `ticks` how often [`Self::step`] is
    /// called in a second.
    pub fn new(v: f32, seconds: f64, ticks: f64, eps: f32) -> Self {
        Self { now: v, target: v, k: (1.0 - pole(seconds, ticks)) as f32, eps }
    }
    pub fn jump(&mut self, v: f32) {
        self.now = v;
        self.target = v;
    }
    pub fn settled(&self) -> bool {
        self.now == self.target
    }
    /// One step nearer. Returns whether anything moved.
    pub fn step(&mut self) -> bool {
        if self.settled() {
            return false;
        }
        self.now += (self.target - self.now) * self.k;
        if (self.target - self.now).abs() < self.eps {
            self.now = self.target;
        }
        true
    }
}
