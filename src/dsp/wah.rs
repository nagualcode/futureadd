//! The eye: a resonance that follows the foot, the hand, or both.

use super::filter::{Svf, Walk};
use super::v::{db, sat};
use super::V;

#[derive(Default)]
pub struct Wah {
    f: [Svf; 2],
    env: f64,
    at: Walk<1>,
    /// Where it looks, 0 to 1.
    pub look: f64,
}

impl Wah {
    pub fn run(&mut self, buf: &mut [V], kind: usize, pedal: f64, touch: f64, fs: f64) {
        let (up, down) = (1.0 - (-1.0 / (0.006 * fs)).exp(), 1.0 - (-1.0 / (0.11 * fs)).exp());
        for x in buf.iter() {
            let p = x.peak();
            self.env += (p - self.env) * if p > self.env { up } else { down };
        }
        // Loud playing opens it all the way: -34 to -8 dBFS of touch.
        let hit = ((20.0 * self.env.max(1e-6).log10() + 34.0) / 26.0).clamp(0.0, 1.0);
        let x = (pedal + touch * hit).clamp(0.0, 1.0);
        self.at.to([x]);
        // Half way at once, the rest as the ear likes.
        let x = 0.5 * (x + self.at.x[0]);
        self.look = x;
        let sweep = |lo: f64, hi: f64| lo * (hi / lo).powf(x);
        match kind {
            0 => {
                self.f[0].tune(sweep(380.0, 2_300.0), 5.0, fs);
                for x in buf {
                    let (l, b, _) = self.f[0].run(*x);
                    *x = (b * 2.6 + l * 0.18).map(sat);
                }
            }
            1 => {
                // Two resonances, a mouth: from "oo" to "ee" by way of "ah".
                let f1 = if x < 0.5 { 320.0 + 860.0 * x } else { 750.0 - 860.0 * (x - 0.5) };
                self.f[0].tune(f1, 6.0, fs);
                self.f[1].tune(sweep(700.0, 2_600.0), 8.0, fs);
                for x in buf {
                    let (a, b) = (self.f[0].run(*x).1, self.f[1].run(*x).1);
                    *x = (a * 2.8 + b * 3.4 + *x * 0.05).map(sat);
                }
            }
            _ => {
                self.f[0].tune(sweep(140.0, 1_500.0), 3.2, fs);
                let g = db(4.0);
                for x in buf {
                    let (l, b, _) = self.f[0].run(*x);
                    *x = ((l * 0.8 + b) * g).map(sat);
                }
            }
        }
    }
    pub fn clear(&mut self) {
        self.f.iter_mut().for_each(Svf::clear);
        self.env = 0.0;
        self.at.land();
    }
}
