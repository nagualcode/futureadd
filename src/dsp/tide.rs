//! Slow things that move other things.

use std::f64::consts::TAU;

/// One turn, 0 to 1, as -1 to 1.
pub fn wave(kind: usize, x: f64, rand: (f64, f64)) -> f64 {
    let x = x - x.floor();
    match kind {
        0 => (TAU * x).sin(),
        1 => {
            if x < 0.25 {
                4.0 * x
            } else if x < 0.75 {
                2.0 - 4.0 * x
            } else {
                4.0 * x - 4.0
            }
        }
        // Corners rounded, or every turn would tick.
        2 => ((TAU * x).sin() * 14.0).tanh(),
        _ => {
            let t = (x * 4.0).min(1.0);
            rand.0 + (rand.1 - rand.0) * t * t * (3.0 - 2.0 * t)
        }
    }
}

pub struct Tide {
    phase: f64,
    rand: (f64, f64),
    seed: u32,
    pub now: f64,
}

impl Default for Tide {
    fn default() -> Self {
        Self { phase: 0.0, rand: (0.0, 0.4), seed: 0x5EED_1922, now: 0.0 }
    }
}

impl Tide {
    /// On by `n` samples.
    pub fn go(&mut self, kind: usize, rate: f64, n: usize, fs: f64) -> f64 {
        self.phase += rate * n as f64 / fs;
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 17;
            self.seed ^= self.seed << 5;
            self.rand = (self.rand.1, f64::from(self.seed) / f64::from(u32::MAX) * 2.0 - 1.0);
        }
        self.now = wave(kind, self.phase, self.rand);
        self.now
    }
}
