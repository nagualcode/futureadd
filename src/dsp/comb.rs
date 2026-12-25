//! Yawn, Spiral and Talk: the voice they have in common.
//!
//! Not a wah, not a bank of filters. Two short delay lines of the same length,
//! taken together as one complex number, go round a loop, and every time round
//! the pair is turned by an angle:
//!
//! ```text
//! z[n] = in[n] + g · e^(jφ) · z[n - M]        out = the real part
//! ```
//!
//! A loop of M samples rings at the multiples of 44100/M. Turning it moves all
//! of them at once: those of the positive side up, those of the negative side
//! down. One hears resonances that part and meet, F1 = φ/2π · 44100/M and
//! F2 = 44100/M - F1, which is what a tongue does between "ah" and "ee", and
//! above them their mirror images.
//!
//! The three effects differ only in who turns it: a foot (Yawn), a clock that
//! never turns back (Spiral), or a note that was hit (Talk, [`super::mover`]).

use super::{RATE, TICK, Warp, q};

// [DUMP] the block of coefficients and the block of data of the three.
/// Gain of the loop, and of the way in, for Talk.
pub const LOOP: f32 = q(0x0d47_ae14) as f32; //  0.83
pub const IN: f32 = q(0x095c_28f5) as f32; //    0.585
/// The way out, half of it to either side.
const OUT: f32 = q(0x2a14_7ae1) as f32; //       2.63
const EACH: f32 = q(0x0800_0000) as f32; //      0.5
/// A high-pass of the first order at 140 Hz comes first. b0 b1 a1.
const LOW_CUT: [u32; 3] = [0x0fd7_8d27, 0xf028_72d9, 0x0faf_1a4f];
/// Where the program's registers are full, 18 dB over full scale.
const FULL: f32 = super::FULL;
/// Seconds from one length to the next. Ours: the original just jumps, and
/// clicks.
const SLIDE: f64 = 0.002;
/// Longest loop, at 384 kHz.
const LINE: usize = 512;

/// Sizes of the mouth, small to large.
pub const SIZES: usize = 50;

/// Samples of delay the program asks for: 2 … 51. `[DUMP]` For Yawn and Spiral
/// this is the original's range knob; its knob for Talk goes 51 … 2, and then
/// for the other word 2 … 51.
pub fn delay_of(size: usize) -> usize {
    2 + size.min(SIZES - 1)
}

/// Length of the loop for that delay: the way into the memory and out again
/// takes two samples more. `[DUMP]`
pub fn length(delay: usize) -> f64 {
    (delay + 2) as f64
}

/// The pitch at which the two resonances of a size meet.
pub fn meeting_hz(size: usize) -> f64 {
    0.5 * RATE / length(delay_of(size))
}

/// Gains of the loop and of the way in at a setting of their intensity knob:
/// the more it rings, the less goes in. `[DUMP]` 0.25 + 0.58 v, 1 - loop / 2
pub fn gains(intensity: f32) -> [f32; 2] {
    let ring = 0.25 + 0.58 * intensity.clamp(0.0, 1.0);
    [ring, 1.0 - 0.5 * ring]
}

/// Cosine and sine, or what the program takes for them: a triangle and a
/// cubic. 16 is once round, and `at` is within -8 … 8.
#[inline]
pub fn turn(at: f32) -> (f32, f32) {
    let bend = |x: f32| x * (1.5 - 0.5 * x * x);
    let b = at + 4.0;
    let b = if b >= 8.0 { b - 16.0 } else { b };
    (bend(b.abs() * 0.25 - 1.0), bend(at.abs() * 0.25 - 1.0))
}

/// The first two resonances in Hz: they part and meet.
pub fn resonances((c, s): (f32, f32), delay: usize) -> [f32; 2] {
    let room = RATE as f32 / length(delay) as f32;
    let f = s.atan2(c).abs() / std::f32::consts::TAU * room;
    [f, room - f]
}

/// A length that need not be whole: whole samples, then an all-pass of the
/// second order (Thiran, 1971), flat in level at every frequency. At 44.1 kHz
/// there is nothing left for it to do, and it is not asked.
#[derive(Clone, Copy, Default, PartialEq)]
struct Reach {
    whole: usize,
    a1: f32,
    a2: f32,
    exact: bool,
}

impl Reach {
    fn new(samples: f64) -> Self {
        let m = samples.clamp(2.5, (LINE - 8) as f64);
        if m.fract() == 0.0 {
            return Self { whole: m as usize, a1: 0.0, a2: 0.0, exact: true };
        }
        let whole = ((m - 1.5).floor() as usize).max(1);
        let d = m - whole as f64;
        let a1 = -2.0 * (d - 2.0) / (d + 1.0);
        let a2 = (d - 1.0) * (d - 2.0) / ((d + 1.0) * (d + 2.0));
        Self { whole, a1: a1 as f32, a2: a2 as f32, exact: false }
    }
}

type Pair = [f32; 2];

#[derive(Clone, Copy, Default)]
struct Pass {
    x: [Pair; 2],
    y: [Pair; 2],
}

pub struct Comb {
    fs: f64,
    cut: [f32; 3],
    before: Pair,
    /// Real and imaginary part.
    past: [Pair; LINE],
    now: usize,
    reach: [Reach; 2],
    pass: [Pass; 2],
    /// How far from the first length to the second.
    slide: f32,
    delay: usize,
    next: usize,
    /// Cosine and sine of the last sample's angle.
    pub way: (f32, f32),
}

impl Comb {
    pub fn new(fs: f64) -> Self {
        let mut c = Self { fs, cut: Warp::new(fs).first(LOW_CUT.map(q)).map(|x| x as f32), before: [0.0; 2], past: [[0.0; 2]; LINE], now: 0, reach: [Reach::default(); 2], pass: [Pass::default(); 2], slide: 0.0, delay: 2, next: 2, way: (0.0, 0.0) };
        c.reset(2);
        c
    }

    /// Nothing rings, and this is the length.
    pub fn reset(&mut self, delay: usize) {
        self.before = [0.0; 2];
        self.past.fill([0.0; 2]);
        self.pass = [Pass::default(); 2];
        self.slide = 0.0;
        self.way = (0.0, 0.0);
        (self.delay, self.next) = (delay, delay);
        self.reach[0] = self.reach_of(delay);
    }

    pub fn ask(&mut self, delay: usize) {
        self.next = delay;
    }

    fn reach_of(&self, delay: usize) -> Reach {
        Reach::new(length(delay) * self.fs / RATE)
    }

    #[inline]
    fn read(&mut self, which: usize) -> Pair {
        let r = self.reach[which];
        let x = self.past[self.now.wrapping_sub(r.whole) & (LINE - 1)];
        if r.exact {
            return x;
        }
        let p = &mut self.pass[which];
        let y = std::array::from_fn(|i| r.a2 * x[i] + r.a1 * p.x[0][i] + p.x[1][i] - r.a1 * p.y[0][i] - r.a2 * p.y[1][i]);
        p.x = [x, p.x[0]];
        p.y = [y, p.y[0]];
        y
    }

    /// Starts on the way to another length.
    fn leave(&mut self) {
        self.reach[1] = self.reach_of(self.next);
        // As if this length had always been there.
        let s = |n: usize| self.past[self.now.wrapping_sub(self.reach[1].whole + n) & (LINE - 1)];
        self.pass[1] = Pass { x: [s(1), s(2)], y: [s(3), s(4)] };
        self.slide = f32::MIN_POSITIVE;
    }

    /// `at`: where the angle is after every sample, -8 … 8. `ring` and `into`:
    /// the gains, now and their steps.
    pub fn run(&mut self, x: &mut [f32], at: &[f32; TICK], [ring, into]: [f32; 2], [dring, dinto]: [f32; 2]) {
        let step = (1.0 / (SLIDE * self.fs)) as f32;
        let (mut ring, mut into) = (ring, into);
        for (x, at) in x.iter_mut().zip(at) {
            if self.slide == 0.0 && self.delay != self.next {
                self.leave();
            }
            ring += dring;
            into += dinto;
            let mut z = self.read(0);
            if self.slide > 0.0 {
                self.slide += step;
                let t = self.slide.min(1.0);
                let other = self.read(1);
                z = [z[0] + (other[0] - z[0]) * t, z[1] + (other[1] - z[1]) * t];
            }
            let [b0, b1, a1] = self.cut;
            let y = b0 * *x + b1 * self.before[0] + a1 * self.before[1];
            self.before = [*x, y];
            let (c, s) = (ring * self.way.0, ring * self.way.1);
            let re = (into * y + c * z[0] - s * z[1]).clamp(-FULL, FULL);
            let im = (s * z[0] + c * z[1]).clamp(-FULL, FULL);
            self.past[self.now & (LINE - 1)] = [re, im];
            self.now = self.now.wrapping_add(1);
            *x = EACH * (OUT * re).clamp(-FULL, FULL);
            if self.slide >= 1.0 {
                self.reach[0] = self.reach[1];
                self.pass[0] = self.pass[1];
                self.delay = self.next;
                self.slide = 0.0;
            }
            // The angle for the next one.
            self.way = turn(*at);
        }
    }
}
