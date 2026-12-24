//! Eight boxes on the floor. Each is a filter, something that bends, and a
//! filter: which ones is what makes the box.

use super::filter::{Biquad, Walk};
use super::levels;
use super::over::Over;
use super::v::{db, sat};
use super::V;

pub const KINDS: usize = 8;

pub struct Stomp {
    pub over: Over,
    pre: [Biquad; 2],
    post: [Biquad; 3],
    dc: Biquad,
    at: Walk<2>,
    kind: usize,
    fs: f64,
    gain: f64,
    makeup: f64,
    env: f64,
    held: (V, f64),
}

/// Germanium lets go early on one side.
#[inline(always)]
fn fuzz(x: f64) -> f64 {
    if x > 0.0 { sat(1.4 * x) * 0.72 } else { sat(0.8 * x) }
}

/// Silicon to ground: straight, then a wall.
#[inline(always)]
fn wall(x: f64) -> f64 {
    let x = x.clamp(-1.5, 1.5);
    x - x * x * x * (4.0 / 27.0)
}

impl Stomp {
    pub fn new(fs: f64) -> Self {
        Self { over: Over::new(fs), pre: Default::default(), post: Default::default(), dc: Biquad::default(), at: Walk::new(), kind: 99, fs, gain: 1.0, makeup: 1.0, env: 0.0, held: (V::ZERO, 0.0) }
    }

    fn tune(&mut self, kind: usize, gain: f64, tone: f64) {
        let fs = self.fs;
        let [p0, p1] = &mut self.pre;
        let [q0, q1, q2] = &mut self.post;
        self.dc.high1(18.0, fs);
        p1.peak(1_000.0, 0.7, 0.0, fs);
        q1.peak(1_000.0, 0.7, 0.0, fs);
        q2.low1(0.45 * fs, fs);
        let sweep = |lo: f64, hi: f64| lo * (hi / lo).powf(tone);
        let (lo, hi) = match kind {
            0 => {
                p0.high1(30.0, fs);
                q0.shelf(1_800.0, 14.0 * (tone - 0.5), true, fs);
                (0.0, 24.0)
            }
            1 => {
                // The mid hump: bass kept away from the diodes.
                p0.high1(620.0, fs);
                q0.low1(sweep(900.0, 6_500.0), fs);
                q1.peak(760.0, 0.8, 4.0, fs);
                (12.0, 46.0)
            }
            2 => {
                p0.high1(160.0, fs);
                p1.peak(1_500.0, 0.6, 5.0, fs);
                q0.shelf(2_000.0, 16.0 * (tone - 0.55), true, fs);
                q2.low1(7_500.0, fs);
                (14.0, 50.0)
            }
            3 => {
                p0.high1(110.0, fs);
                p1.peak(1_100.0, 0.5, 8.0, fs);
                q0.low1(sweep(700.0, 11_000.0), fs);
                (12.0, 56.0)
            }
            4 => {
                p0.high1(70.0, fs);
                q0.shelf(1_200.0, 18.0 * (tone - 0.45), true, fs);
                q2.low1(5_500.0, fs);
                (18.0, 52.0)
            }
            5 => {
                p0.high1(90.0, fs);
                // One knob between a low-pass and a high-pass, a hole where
                // they cross.
                q0.shelf(700.0, 11.0 * (0.5 - tone) + 2.0, false, fs);
                q1.peak(820.0, 0.6, -9.0, fs);
                q2.low1(sweep(2_400.0, 9_000.0), fs);
                (20.0, 60.0)
            }
            6 => {
                p0.high1(200.0, fs);
                p1.low1(2_400.0, fs);
                q0.shelf(1_500.0, 16.0 * (tone - 0.4), true, fs);
                q2.low1(6_500.0, fs);
                (20.0, 48.0)
            }
            _ => {
                p0.high1(40.0, fs);
                q0.low1(sweep(900.0, 14_000.0), fs);
                (0.0, 30.0)
            }
        };
        self.gain = db(lo + (hi - lo) * gain);
        self.makeup = db(levels::at(&levels::STOMP[kind], gain));
    }

    pub fn run(&mut self, buf: &mut [V], kind: usize, gain: f64, tone: f64) {
        if self.at.to([gain, tone]) || self.kind != kind {
            self.kind = kind;
            self.tune(kind, self.at.x[0], self.at.x[1]);
        }
        let (g, amount) = (self.gain, self.at.x[0]);
        let [p0, p1] = &mut self.pre;
        let [q0, q1, q2] = &mut self.post;
        let (over, dc, env, held) = (&mut self.over, &mut self.dc, &mut self.env, &mut self.held);
        let fall = (-1.0 / (0.05 * self.fs)).exp();
        let every = 1.0 + 22.0 * amount * self.fs / 48_000.0;
        for x in buf {
            let dry = *x;
            let y = p1.run(p0.run(dry)) * g;
            let y = match kind {
                0 => over.run(y, |x| x.map(|x| sat(0.8 * x) * 1.25)),
                1 => over.run(y, |x| x.map(sat)) * 0.9 + dry * 0.9,
                2 => over.run(y, |x| x.map(|x| wall(x + 0.12))),
                3 => over.run(y, |x| x.map(wall)),
                4 => {
                    // A battery on its way out: what is quiet falls through.
                    *env = y.peak().max(*env * fall);
                    let bias = 0.34 / (1.0 + 0.6 * *env);
                    over.run(y, |x| x.map(|x| fuzz(x + bias) - fuzz(bias)))
                }
                5 => over.run(y, |x| x.map(|x| wall(2.2 * sat(x)))),
                6 => over.run(y, |x| x.map(|x| sat(1.6 * x.abs() - 0.5) + 0.25 * sat(x))),
                _ => {
                    // Fewer samples, fewer bits, on purpose and folded back.
                    held.1 += 1.0;
                    if held.1 >= every {
                        held.1 -= every;
                        let bits = 2f64.powf(9.0 - 5.0 * amount);
                        held.0 = y.map(|x| (sat(x) * bits).round() / bits);
                    }
                    held.0
                }
            };
            *x = q2.run(q1.run(q0.run(dc.run(y)))) * self.makeup;
        }
    }

    pub fn clear(&mut self) {
        let fs = self.fs;
        *self = Self::new(fs);
    }
}
