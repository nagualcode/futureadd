//! What listens before it speaks: the gate and the squeeze.

use super::filter::{Biquad, Glide};
use super::v::db;
use super::{TICK, V};

/// Opens at once, waits, closes slowly. Six decibels between the two, so it
/// does not make up its mind twice.
pub struct Gate {
    env: f64,
    hold: u32,
    pub gain: f64,
}

impl Default for Gate {
    fn default() -> Self {
        Self { env: 0.0, hold: 0, gain: 1.0 }
    }
}

impl Gate {
    pub fn run(&mut self, buf: &mut [V], on: bool, threshold: f64, release_ms: f64, fs: f64) {
        if !on && self.gain >= 1.0 {
            return;
        }
        let (open, shut) = (db(threshold), db(threshold - 6.0));
        let fall = (-1.0 / (0.012 * fs)).exp();
        let up = 1.0 / (0.0015 * fs);
        let down = (-1.0 / (0.001 * release_ms / 3.0 * fs)).exp();
        for x in buf {
            self.env = x.peak().max(self.env * fall);
            if !on || self.env > open {
                self.hold = (0.04 * fs) as u32;
            } else if self.env > shut {
                self.hold = self.hold.max(1);
            }
            if self.hold > 0 {
                self.hold -= 1;
                self.gain = (self.gain + up).min(1.0);
            } else {
                self.gain *= down;
                if self.gain < 1e-5 {
                    self.gain = 0.0;
                }
            }
            *x = *x * self.gain;
        }
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// One detector for both sides, a soft knee, and the level given back.
#[derive(Default)]
pub struct Squeeze {
    env: f64,
    gain: Glide,
    tone: [Biquad; 2],
    tuned: f64,
    pub reduction: f64,
}

impl Squeeze {
    #[allow(clippy::too_many_arguments)]
    pub fn run(&mut self, buf: &mut [V], sustain: f64, attack_ms: f64, tone: f64, level: f64, fs: f64) {
        if self.tuned != tone + 1.0 {
            self.tuned = tone + 1.0;
            self.tone[0].shelf(2_200.0, 14.0 * (tone - 0.5), true, fs);
            self.tone[1].shelf(180.0, -5.0 * (tone - 0.5), false, fs);
        }
        let up = 1.0 - (-1.0 / (0.001 * attack_ms * fs)).exp();
        let down = 1.0 - (-1.0 / (0.16 * fs)).exp();
        for x in buf.iter() {
            let p = x.peak();
            self.env += (p - self.env) * if p > self.env { up } else { down };
        }
        let threshold = -16.0 - 28.0 * sustain;
        let slope = 1.0 - 1.0 / (2.5 + 7.5 * sustain);
        let over = 20.0 * self.env.max(1e-7).log10() - threshold;
        // Ten decibels of knee.
        let over = if over <= -5.0 { 0.0 } else if over < 5.0 { (over + 5.0).powi(2) / 20.0 } else { over };
        self.reduction = over * slope;
        let makeup = 0.55 * slope * (-12.0 - threshold);
        self.gain.to(db(level + makeup - self.reduction), TICK as u32);
        let [a, b] = &mut self.tone;
        for x in buf {
            *x = b.run(a.run(*x)) * self.gain.next();
        }
    }
    /// Not in the line yet: keep an ear on it, so as not to start by being
    /// surprised.
    pub fn listen(&mut self, buf: &[V]) {
        let p = buf.iter().fold(0.0f64, |m, x| m.max(x.peak()));
        self.env = p.max(self.env * 0.995);
        self.gain.land();
        self.reduction = 0.0;
    }
    pub fn land(&mut self) {
        self.gain.land();
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
