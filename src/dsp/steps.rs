//! Steps and Chance: a narrow filter that is put somewhere else a few times a
//! second, by dice.
//!
//! Both throw the same dice. Steps jumps, and mostly low; Chance has another
//! filter, much sharper, and slides to its places in 9 ms.

use super::{FULL, RATE, q};

const ONE: i64 = 1 << 28;

// [DUMP]
/// The dice: x ← 1666681 x + 1013904223, modulo 2^32. The original keeps the
/// sum four bits further down than one expects; so do we, since that is where
/// its numbers come from.
const DICE: [i64; 2] = [0x0019_6e79, 0x3c6e_f35f];
/// ± 3/4 of chance …
const CHANCE: f32 = q(0x0180_0000) as f32; // 3/32, of ±8
/// … and 1/8, once up and once down.
const SWING: f32 = q(0x0200_0000) as f32;
/// So this is as far up as they ever get with the reach at its longest: Steps
/// 0.9375 to the eighth, Chance all the way.
pub const fn highest(chance: bool) -> f32 {
    if chance { 1.0 } else { 0.596_719 }
}
/// The way in, and out.
const IN: f32 = q(0x1f85_1eb8) as f32; // 1.97
const OUT: f32 = 8.0;
/// Chance slides: what is left after a sample.
const SLIDE: f64 = q(0x0ff6_1754);
/// The band-pass at the top and at the bottom: a1, a2, b (b0 = b, b2 = -b).
/// Between the two the program mixes the numbers, not the frequencies. (Those
/// of the top it approaches slowly, and comes to rest 3 millionths short of
/// them. These are the ones it rests at.)
const BANDS: [[[u32; 3]; 2]; 2] = [[[0x0680_b4f1, 0xf762_5129, 0x0117_c3c0], [0x1efe_78a5, 0xf0d4_5dfd, 0x001f_6e2a]], [[0x1add_4e0c, 0xf05a_431c, 0x000d_5b45], [0x1ffc_7d2f, 0xf003_28ec, 0x0000_77b8]]];

/// Steps a second at a setting of the speed knob. `[DUMP]` 100 rates, evenly.
pub fn hz(knob: f32) -> f32 {
    1.0 + 9.0 * knob.clamp(0.0, 1.0)
}

/// How far up it may go. `[DUMP]` 0.3 + 0.7 v
pub fn reach(knob: f32) -> f32 {
    0.3 + 0.7 * knob.clamp(0.0, 1.0)
}

/// The filter at a place between bottom and top (0 … 1), at the original's
/// rate: a1, a2, b.
fn band(chance: bool, at: f64) -> [f64; 3] {
    let [top, low] = BANDS[usize::from(chance)];
    std::array::from_fn(|i| q(low[i]) + (q(top[i]) - q(low[i])) * at)
}

/// Its middle, in Hz.
pub fn middle_hz(chance: bool, at: f32) -> f32 {
    let [a1, a2, _] = band(chance, f64::from(at));
    ((0.5 * a1 / (-a2).sqrt()).clamp(-1.0, 1.0).acos() * RATE / std::f64::consts::TAU) as f32
}

/// The same filter at another rate: the same middle, the same time to ring
/// out, the same level at the middle.
fn moved([a1, a2, b]: [f64; 3], fs: f64) -> [f64; 3] {
    if fs == RATE {
        return [a1, a2, b];
    }
    let k = RATE / fs;
    let r = (-a2).sqrt();
    let w = (0.5 * a1 / r).clamp(-1.0, 1.0).acos();
    let s = r.powf(k);
    [2.0 * s * (w * k).cos(), -s * s, b * (1.0 - s * s) / (1.0 - r * r)]
}

/// Places between bottom and top at which the filter is worked out beforehand.
/// At the original's rate two would do.
const PLACES: usize = 64;
type Bands = [[f64; 3]; PLACES + 1];

pub struct Steps {
    /// A sample, in the units of the ramp.
    sample: f64,
    slide: f64,
    bands: [Bands; 2],
    dice: i32,
    /// From -1 up to 0, and a step. In the original's numbers: whole ones.
    ramp: i64,
    swing: f32,
    /// Where it was put, and where it is.
    put: f32,
    slid: f64,
    pub at: f32,
    /// Steps taken so far.
    pub taken: u32,
    /// a1, a2, b, and the place they are for.
    set: [f64; 3],
    set_for: f32,
    x: [f64; 2],
    y: [f64; 2],
}

impl Steps {
    pub fn new(fs: f64) -> Self {
        let bands = [false, true].map(|chance| std::array::from_fn(|i| moved(band(chance, i as f64 / PLACES as f64), fs)));
        Self { sample: ONE as f64 / fs, slide: SLIDE.powf(RATE / fs), bands, dice: 0, ramp: -ONE, swing: SWING, put: 0.0, slid: 0.0, at: 0.0, taken: 0, set: [0.0; 3], set_for: -1.0, x: [0.0; 2], y: [0.0; 2] }
    }

    /// The first throw of the dice is again the first, the filter is silent
    /// and at the bottom.
    pub fn reset(&mut self) {
        (self.dice, self.ramp, self.swing) = (0, -ONE, SWING);
        (self.put, self.slid, self.at, self.set_for) = (0.0, 0.0, 0.0, -1.0);
        (self.x, self.y) = ([0.0; 2], [0.0; 2]);
    }

    fn look(&mut self, place: f32, chance: bool) {
        if place == self.set_for {
            return;
        }
        self.set_for = place;
        let p = f64::from(place.clamp(0.0, 1.0)) * PLACES as f64;
        let i = (p as usize).min(PLACES - 1);
        let bands = &self.bands[usize::from(chance)];
        let (a, b, t) = (&bands[i], &bands[i + 1], p - i as f64);
        self.set = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t);
    }

    pub fn run(&mut self, x: &mut [f32], hz: f32, reach: f32, chance: bool) {
        let full = f64::from(FULL);
        let step = (f64::from(hz) * self.sample) as i64;
        for x in x {
            // The dice are thrown every sample and looked at now and then.
            let thrown = DICE[1] + i64::from((DICE[0] * i64::from(self.dice)) as i32);
            self.dice = (thrown >> 4) as i32;
            self.ramp += step;
            if self.ramp >= 0 {
                self.ramp = -ONE;
                let c = (CHANCE * (thrown as i32) as f32 / ONE as f32).clamp(-1.0, 1.0);
                let u = 0.5 + 0.5 * (c + self.swing).clamp(-1.0, 1.0);
                self.swing = -self.swing;
                self.put = u.powi(4);
                self.taken = self.taken.wrapping_add(1);
                self.at = self.put * self.put;
            }
            if chance {
                let to = f64::from((2.0 * self.put).min(1.0));
                if self.slid != to {
                    self.slid = to + self.slide * (self.slid - to);
                    if (self.slid - to).abs() < 1e-7 {
                        self.slid = to;
                    }
                }
                self.at = (self.slid * self.slid) as f32;
            }
            self.look(reach * self.at, chance);
            let [a1, a2, b] = self.set;
            let v = f64::from(IN * *x).clamp(-full, full);
            let y = (b * (v - self.x[1]) + a1 * self.y[0] + a2 * self.y[1]).clamp(-full, full);
            self.x = [v, self.x[0]];
            self.y = [y, self.y[0]];
            *x = (OUT * y as f32).clamp(-FULL, FULL);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    /// Gain at `f`, with the filter standing still at a place.
    fn gain(fs: f64, chance: bool, at: f32, f: f64) -> f64 {
        let mut s = Steps::new(fs);
        (s.put, s.slid, s.at) = (0.5 * at.sqrt(), at.sqrt().into(), at);
        let n = (3.0 * fs) as usize;
        let mut x: Vec<f32> = (0..n).map(|i| (0.05 * (TAU * f * i as f64 / fs).sin()) as f32).collect();
        s.run(&mut x, 0.0, 1.0, chance);
        let turns = (f * 1.0).round() / f * fs;
        let from = n - turns as usize;
        let (a, b) = x[from..].iter().enumerate().fold((0.0, 0.0), |(a, b), (i, x)| {
            let (s, c) = (TAU * f * (from + i) as f64 / fs).sin_cos();
            (a + f64::from(*x) * s, b + f64::from(*x) * c)
        });
        20.0 * (2.0 / turns * (a * a + b * b).sqrt() / 0.05).log10()
    }

    #[test]
    fn the_filter_is_where_it_was_at_every_rate() {
        for chance in [false, true] {
            for at in [0.0, 0.04, 0.3, highest(false)] {
                let mid = f64::from(middle_hz(chance, at));
                for k in [0.7, 0.97, 1.0, 1.03, 1.4] {
                    let f = (mid * k).round();
                    let a = gain(RATE, chance, at, f);
                    for fs in [48_000.0, 96_000.0] {
                        let b = gain(fs, chance, at, f);
                        assert!((a - b).abs() < 0.6, "chance {chance}, place {at}, {f} Hz: {a:.2} dB, at {fs} {b:.2}");
                    }
                }
            }
        }
    }

    /// Most throws land low: half of them in the lowest hundredth of the way,
    /// or the lowest two for Chance.
    #[test]
    fn the_dice_are_loaded() {
        for (chance, half) in [(false, 0.01), (true, 0.02)] {
            let mut s = Steps::new(RATE);
            let mut places = Vec::new();
            for _ in 0..4_000 {
                let before = s.taken;
                s.run(&mut [0.0; 512], 100.0, 1.0, chance);
                if s.taken != before {
                    places.push(if chance { (2.0 * s.put).min(1.0).powi(2) } else { s.at });
                }
            }
            places.sort_by(f32::total_cmp);
            let n = places.len();
            assert!(n > 3_900 && places[n / 2] < half, "{n} throws, half of them under {}", places[n / 2]);
            assert!((places[n - 1] - highest(chance)).abs() < 0.002, "highest {}", places[n - 1]);
        }
    }
}
