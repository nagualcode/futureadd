//! Talk: when to speak, and how far the word has got.
//!
//! This is the original's own logic, in its order. There is no gate and no
//! follower:
//!
//! * the loudest sample of every 84 ms is kept. One that is louder than the
//!   last one kept, by more than SENS allows, starts a word;
//! * a word is a straight line: up at the speed of ATTACK, and as soon as it
//!   is there, down at the speed of RELEASE. The note's end means nothing;
//! * a new word goes back to the start first, all the way in 5 ms.
//!
//! One thing is not kept. The original clips the level at full scale and then
//! turns a negative half round; the one number that has no opposite, -8,
//! stays -8, so for one sample its meter reads less than nothing. Peaks over
//! -6 dBFS that point downwards are not seen there: a word in eighty begins up
//! to 2 ms later, and with SENS at its end a held note says it more often.
//! Here they are seen. (To have it: `if LEVEL * x <= -FULL`, the level is
//! -FULL and not FULL.)

use super::{RATE, q};

/// What the input is multiplied by before it is looked at: full scale of the
/// converter (8.0) down by 18 dB, times 8, times 2 … `[DUMP]`
pub const LEVEL: f32 = 8.0 * 0.125_893 * 8.0 * 2.0;
/// … and here the register is full.
const FULL: f32 = super::FULL;
/// The threshold with the knob at zero. `[DUMP]` a table of 100 words
const DEAF: f32 = 4.799_94;
/// Length of the way ATTACK and RELEASE are the time of.
const WAY: f64 = 8.0;
/// Samples that a peak is kept: 84 ms. `[DUMP]` 0xe78
const KEEP: f64 = 3704.0;
/// Back to the start, a sample: the whole way in 5 ms. `[DUMP]`
const BACK: f64 = q(0x0094_9b92);

/// From where to where the angle goes (-4 … 4), for a delay of so many samples.
/// `[DUMP]` two tables of 100: a short loop does not go all the way to where
/// the two resonances are furthest apart, or the lower one would be gone. The
/// four words of -1 are in the tables of every model.
pub fn ends(delay: usize, yeah: bool) -> (f32, f32) {
    let near = (2.0 + 0.25 * (delay.saturating_sub(4) / 2) as f32).min(4.0);
    match (yeah, delay) {
        (true, 47..=50) => (-1.0, 4.0),
        (true, _) => (-near, 4.0),
        (false, _) => (-4.0, near),
    }
}

/// Seconds for the whole way up. `[DUMP]` 100 rates: 0.1 … 2 s, evenly.
pub fn attack_seconds(knob: f32) -> f32 {
    0.1 + 1.9 * knob.clamp(0.0, 1.0)
}

/// Seconds for the whole way down. `[DUMP]` 100 rates: 0.1 … 5 s, evenly.
pub fn release_seconds(knob: f32) -> f32 {
    0.1 + 4.9 * knob.clamp(0.0, 1.0)
}

/// The whole way in so many seconds, a sample of the original's. `[DUMP]` All
/// 200 words of its two tables are this, cut to 28 bits.
fn a_sample(seconds: f32) -> f64 {
    const ONE: f64 = 268_435_456.0;
    (WAY * ONE / (f64::from(seconds) * RATE)).floor() / ONE
}

/// How much louder than the last peak a note has to be, 1 being full scale.
pub fn threshold(sens: f32) -> f32 {
    DEAF * (1.0 - sens.clamp(0.0, 1.0)) / LEVEL
}

pub struct Mover {
    fs: f64,
    // from the knobs
    threshold: f32,
    attack: f64,
    release: f64,
    ends: (f64, f64),
    // where it is
    at: f64,
    speed: f64,
    back: bool,
    peak: f32,
    kept: f32,
    left: i32,
}

impl Mover {
    pub fn new(fs: f64) -> Self {
        let mut m = Self { fs, threshold: 1.0, attack: 0.0, release: 0.0, ends: (-4.0, 4.0), at: -4.0, speed: 0.0, back: false, peak: 0.0, kept: 0.0, left: 0 };
        m.set(0.5, 0.3, 0.99, (-4.0, 4.0));
        m.reset();
        m
    }

    pub fn set(&mut self, sens: f32, attack: f32, release: f32, ends: (f32, f32)) {
        self.threshold = LEVEL * threshold(sens);
        let k = RATE / self.fs;
        self.attack = k * a_sample(attack_seconds(attack));
        self.release = -k * a_sample(release_seconds(release));
        let ends = (f64::from(ends.0), f64::from(ends.1));
        if ends != self.ends {
            // At rest it rests at the new start.
            if self.at == self.ends.0 && self.speed == 0.0 {
                self.at = ends.0;
            }
            self.ends = ends;
        }
    }

    /// At the start of a word, and nobody remembers a peak.
    pub fn reset(&mut self) {
        (self.at, self.speed, self.back) = (self.ends.0, 0.0, false);
        (self.peak, self.kept, self.left) = (0.0, 0.0, self.keep());
    }

    fn keep(&self) -> i32 {
        (KEEP * self.fs / RATE) as i32
    }

    /// How much of the word has been said, 0 … 1.
    pub fn along(&self) -> f32 {
        ((self.at - self.ends.0) / (self.ends.1 - self.ends.0)).clamp(0.0, 1.0) as f32
    }

    pub fn moving(&self) -> bool {
        self.back || self.speed != 0.0 && !(self.speed < 0.0 && self.at <= self.ends.0)
    }

    /// One sample. Returns where the word is, -4 … 4 (0 for a word that has
    /// neither begun nor ended), and whether one began. (A note that is still
    /// getting louder starts the same word over a few times in its first
    /// milliseconds: that counts as one.)
    #[inline]
    pub fn run(&mut self, x: f32) -> (f32, bool) {
        let (from, to) = self.ends;
        if self.at <= from {
            self.at = from;
            self.speed = 0.0;
        }
        if self.at >= to {
            self.at = to;
            self.speed = self.release;
        }
        self.peak = self.peak.max((LEVEL * x.abs()).min(FULL));
        self.left -= 1;
        if self.left < 0 {
            self.left = self.keep();
            self.kept = self.peak;
            self.peak = 0.0;
        }
        let go = self.kept - self.peak + self.threshold < 0.0;
        let new = go && !self.back && (self.speed <= 0.0 || self.along() > 0.05);
        if go {
            self.kept = self.peak;
            self.back = true;
            self.speed = self.attack;
        }
        let step = BACK * RATE / self.fs;
        if self.at <= from + 2.0 * step {
            self.back = false;
        }
        self.at += self.speed - if self.back { step } else { 0.0 };
        (self.at as f32, new)
    }
}
