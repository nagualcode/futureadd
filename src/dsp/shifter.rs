//! The pitch shifter: Bend, Shift, Detune and Harmony are four ways of telling
//! it how far.
//!
//! The sound is written on a short tape, and a head that runs at another speed
//! reads it. A head that is faster arrives at the present, one that is slower
//! falls behind, and either has to jump back or ahead now and then. What makes
//! this one sound as it does is where it jumps: by a whole number of periods
//! of the note, which an ear beside the tape keeps measuring, so that both
//! sides of the splice are the same wave. The splice itself is a straight
//! cross-fade of 8 ms.
//!
//! [`Ear`] is the original's own detector, step by step, thresholds included.
//! It listens to the peaks of (signal x its fall), keeps the last sixteen
//! distances between them for either polarity, and looks for the shortest list
//! of distances that repeats itself.
//!
//! It is written in whole numbers, as the original is, and not for the
//! romance of it: at 44.1 kHz it takes every one of the original's decisions,
//! at the same sample, and a splice that falls where it should is most of the
//! sound. In floating point it was right 99 times in a hundred.

use super::{RATE, Warp, q};

/// 1.0 of the original's numbers, as they stand in its memory.
const ONE: i64 = 1 << 28;
const FULL: i64 = 1 << 31;

/// A number of the original's program.
const fn w(x: u32) -> i64 {
    x as i32 as i64
}

/// Back from a product to a number: the rest is cut off, downwards.
#[inline]
const fn cut(x: i64) -> i64 {
    x >> 28
}

/// The same with the ends at 1.0 or at full scale (8.0).
#[inline]
fn held(x: i64, end: i64) -> i64 {
    cut(x.clamp(-(end << 28), (end << 28) - 1))
}

// [DUMP] the program's constants, in the order in which it needs them.
/// Of the level that comes in, 8 being full scale: 0.07.
const HEAR: i64 = w(0x011e_b851);
/// y = x(1.6 - 0.55x²): loud notes are squeezed a little before they are measured.
const SOFT: [i64; 2] = [w(0x1999_9999), w(0xf733_3334)];
/// A level, a low-pass at 959 Hz, a high-pass at 120 Hz. b0 b1 b2 a1 a2.
const BANDS: [[u32; 5]; 3] = [[0x046e_2356, 0xfee6_d8ad, 0xfcab_069f, 0x0119_2753, 0x0ee6_d60b], [0x0011_690f, 0x0022_d21f, 0x0011_690f, 0x1cea_aa47, 0xf2cf_b17a], [0x0fce_c794, 0xe062_70d7, 0x0fce_c794, 0x1f9c_f7bd, 0xf061_d96b]];
/// The automatic level: how fast (-0.719), what for (0.0017), and the weights
/// of the last level and of the two samples it looks at.
const HASTE: u32 = 0xf47e_f9dc;
const TARGET: i64 = w(0x0006_f694);
const LAG: u32 = 0x0005_14bf;
const SHARE: u32 = 0x03f5_d681;
/// What it is multiplied by afterwards: 0.99, 8 and 4.8, and full scale after
/// each.
const LOUDER: [i64; 3] = [w(0x0fd7_0a3d), w(0x7fff_ffff), w(0x4ccc_cccc)];
/// A peak fades slowly at first and, 298 samples after it was new, quickly.
const FADES: [u32; 2] = [0x0ffe_f49c, 0x0feb_b341];
const HOLD: f64 = 298.0;
/// How near the last peak a peak has to come: 0.9018, and 0.9508.
const NEAR: i64 = w(0x0e6d_b0dd);
const NEARER: i64 = w(0x0f36_7a0f);
/// Lists shorter than SHORT samples are doubled, longer than LONG given up.
const SHORT: f64 = 556.0;
const LONG: f64 = 1113.0;
const USUAL: f64 = 1070.0;
/// Samples that a list pays for not being 1, 2, 4 or 8 distances long, and
/// the grain in which lists are compared.
const FINE: f64 = 8.0;
/// Lists that differ by more than this are no lists of a note.
const DOUBT: f64 = 11.0;
/// Below this gain (1/16) the note is still too loud, and too new, to be
/// measured.
const ATTACK: i64 = w(0x0100_0000);
/// One over the length of the cross-fade: 367 samples.
const SPLICE: u32 = 0x000b_26a6;
/// How near the present the head may come.
const GAP: f64 = 10.0;
/// Two samples more: the original's memory needs them.
const WAY: usize = 2;
/// Harmony waits, so that it knows the note before it plays it.
const AHEAD: f64 = 749.0;
/// With nothing to shift the head wanders back to between these two, by 0.007
/// samples a sample.
const HOME: [f64; 2] = [396.0, 441.0];
const WANDER: [i64; 2] = [w(0x001c_4b0b), w(0xffe3_8294)];

/// A list that must not win.
const NEVER: i32 = 1 << 28;
/// Counters stop here instead of running over.
const AGES: i32 = 1 << 20;
const LIST: usize = 16;

/// Lengths in samples, at the rate the host runs at.
#[derive(Clone, Copy)]
struct Times {
    hold: i32,
    short: i32,
    long: i32,
    usual: i32,
    fine: i32,
    doubt: i32,
}

/// One polarity.
#[derive(Clone, Copy, Default)]
struct Side {
    peak: i64,
    hold: i32,
    armed: bool,
    since: i32,
    list: [i32; LIST],
    at: usize,
}

/// The program's numbers, for the rate the host runs at.
#[derive(Clone, Copy)]
struct Set {
    t: Times,
    bands: [[i64; 5]; 3],
    haste: i64,
    lag: i64,
    share: i64,
    fades: [i64; 2],
}

impl Set {
    fn new(fs: f64) -> Self {
        let k = RATE / fs;
        let n = |x: f64| (x / k).round() as i32;
        let whole = |x: f64| (x * ONE as f64).round() as i64;
        let warp = Warp::new(fs);
        let lag = q(LAG).powf(k);
        Self {
            t: Times { hold: n(HOLD), short: n(SHORT), long: n(LONG), usual: n(USUAL), fine: n(FINE).max(1), doubt: n(DOUBT) },
            bands: BANDS.map(|b| warp.second(b.map(q)).map(whole)),
            haste: whole(q(HASTE) * k),
            lag: whole(lag),
            share: whole(q(SHARE) * (1.0 - lag) / (1.0 - q(LAG))),
            fades: FADES.map(|f| whole(q(f).powf(k))),
        }
    }
}

struct Ear {
    set: Set,
    past: [[i64; 4]; 3],
    gain: i64,
    level: i64,
    before: i64,
    last: i64,
    /// Peaks, troughs. (The troughs' peak is below zero.)
    sides: [Side; 2],
    // the second opinion: how long 1, 2, 4 … peaks took together
    ready: bool,
    count: i32,
    pack: i32,
    since: i32,
    second: i32,
    // the comparison under way
    which: usize,
    newest: usize,
    step: i32,
    sums: [i32; 2],
    power: i32,
    best: i32,
    best_sum: i32,
    found: [(i32, i32); 2],
    /// The period, and what is made of it.
    period: i32,
    want: i32,
}

impl Ear {
    fn new(set: Set) -> Self {
        // It starts as if it had heard half of the usual length once.
        let mut side = Side::default();
        side.list[0] = set.t.usual / 2;
        Self {
            set,
            past: [[0; 4]; 3],
            // Where the automatic level comes to rest when it hears nothing.
            gain: FULL - 1,
            level: 0,
            before: 0,
            last: 0,
            sides: [side; 2],
            ready: false,
            count: 0,
            pack: 1,
            since: 1,
            second: 0,
            // The original's first comparison is over at once: this is its second.
            which: 1,
            newest: 0,
            step: 0,
            sums: [0; 2],
            power: 1,
            best: 0,
            best_sum: 0,
            found: [(NEVER, 0), (0, 0)],
            period: set.t.usual,
            want: set.t.usual,
        }
    }

    /// One sample, 8 being full scale: large where the wave falls from a peak,
    /// and below zero where it falls to a trough.
    #[inline]
    fn fall(&mut self, b: i64) -> i64 {
        // The band in which a period can be told …
        let a = held(b * HEAR, ONE);
        let c = held((SOFT[0] << 28) + a * held(SOFT[1] * a, FULL), FULL);
        let mut a = 2 * held(a * c, ONE);
        for (c, z) in self.set.bands.iter().zip(&mut self.past) {
            let y = cut(c[0] * a + c[1] * z[0] + c[2] * z[1] + c[3] * z[2] + c[4] * z[3]);
            *z = [a, z[0], y, z[2]];
            a = y;
        }
        // … at an even level.
        let a = (a * self.gain).clamp(-(FULL << 28), (FULL << 28) - 1);
        let r = cut(a.abs());
        let end = |x: i64| x.clamp(-(FULL << 28), (FULL << 28) - 1);
        let level = end(end(end(self.set.lag * self.level) + self.set.share * r) + self.set.share * self.before);
        self.before = r;
        self.level = cut(level);
        let y = LOUDER.iter().fold(cut(a), |y, l| held(y * l, FULL));
        self.gain = held((self.gain << 28) + self.set.haste * held(level - (TARGET << 28), FULL), FULL);
        let falls = (self.last - y).clamp(-FULL, FULL - 1).max(0);
        self.last = y;
        held(y * falls, FULL)
    }

    /// `never`: lists of other lengths than 1, 2, 4 and 8 are not even
    /// considered (Harmony).
    #[inline]
    fn judge(&mut self, d: i64, never: bool) {
        let t = self.set.t;
        for (i, s) in self.sides.iter_mut().enumerate() {
            if if i == 0 { d > s.peak } else { d < s.peak } {
                s.peak = d;
                s.hold = t.hold;
            }
            s.hold = (s.hold - 1).max(-1);
            s.peak = cut(s.peak * self.set.fades[usize::from(s.hold <= 0)]);
            s.since = (s.since + 1).min(AGES);
        }
        self.since = (self.since + 1).min(AGES);

        let i = usize::from(d < 0);
        let peak = self.sides[i].peak;
        let mut over = cut((d << 28) - NEAR * peak);
        if i == 0 {
            self.count_peaks(cut((d << 28) - NEARER * peak));
        } else {
            over = -over;
            self.ready = true;
            self.want = self.wanted();
        }
        let s = &mut self.sides[i];
        let now = if s.armed { over } else { 0 };
        s.armed = over <= 0;
        if now > 0 {
            s.at = (s.at + 1) & (LIST - 1);
            s.list[s.at] = s.since;
            s.since = 0;
        }
        if now >= 0 {
            // A new distance, or still on the peak: compare from the start.
            (self.sums, self.step, self.best) = ([0; 2], 0, NEVER);
        }
        if i == 0 || now >= 0 {
            self.sides[1 - i].armed = true;
        }
        self.compare(never);
    }

    /// The period, as a length for the tape: between SHORT and LONG.
    fn wanted(&self) -> i32 {
        let mut w = self.period;
        for _ in 0..4 {
            if w < self.set.t.short {
                w *= 2;
            }
        }
        if w < self.set.t.short || w > self.set.t.long { self.set.t.usual } else { w }
    }

    /// The second opinion: after how long 1, 2, 4 … peaks have come, as soon as
    /// that is longer than SHORT.
    fn count_peaks(&mut self, over: i64) {
        let new = self.ready && over > 0;
        self.ready = over <= 0;
        if !new {
            return;
        }
        self.count += 1;
        if self.count > self.pack {
            self.pack *= 2;
        }
        if self.since >= self.set.t.short && self.count == self.pack {
            self.second = self.since;
            (self.pack, self.since, self.count) = (1, 0, 0);
        }
    }

    /// One step of the comparison: the list one distance longer, against the
    /// same list one distance earlier.
    fn compare(&mut self, never: bool) {
        let t = self.set.t;
        let list = &self.sides[self.which].list;
        let i = self.newest.wrapping_sub(self.step as usize) & (LIST - 1);
        self.step += 1;
        self.sums[0] += list[i];
        self.sums[1] += list[i.wrapping_sub(1) & (LIST - 1)];
        if self.sums[0] <= t.long {
            if self.power < self.step {
                self.power *= 2;
            }
            let mut off = (self.sums[0] - self.sums[1]).abs();
            if self.power != self.step {
                off += if never { NEVER } else { t.fine };
            }
            if off <= self.best {
                self.best = off - off % t.fine + t.fine - 1;
                self.best_sum = self.sums[0];
            }
            if self.step < LIST as i32 - 1 {
                return;
            }
        }
        (self.sums, self.step, self.power) = ([0; 2], 0, 1);

        // This polarity is done.
        self.found[self.which] = (self.best, self.best_sum);
        if self.which == 1 {
            self.best = NEVER;
        }
        let ([(high, high_sum), (low, low_sum)], attack) = (self.found, self.gain.abs() < ATTACK);
        let mut period = match low.cmp(&high) {
            std::cmp::Ordering::Less => low_sum,
            std::cmp::Ordering::Greater => high_sum,
            std::cmp::Ordering::Equal => low_sum.max(high_sum),
        };
        if low.min(high) > t.doubt || attack {
            period = self.second;
        }
        if self.which == 1 {
            self.period = period;
        }
        self.which ^= 1;
        self.newest = self.sides[self.which].at;
    }
}

/// What the head has to gain on the tape, in samples a sample, 28 bits behind
/// the point: 0 is as it was, -1 an octave up, 0.5 an octave down. The original
/// has a quarter of it in its memory. `ratio`: 2 is an octave up.
pub fn drift(ratio: f64) -> i64 {
    4 * ((1.0 - ratio) / 4.0 * ONE as f64).floor() as i64
}

/// And back, in semitones.
pub fn semitones(drift: i64) -> f32 {
    12.0 * (1.0 - drift as f64 / ONE as f64).max(1e-6).log2() as f32
}

pub struct Shifter {
    ear: Ear,
    tape: Box<[f32]>,
    now: usize,
    splice: i64,
    gap: i64,
    ahead: i64,
    home: [i64; 2],
    /// Samples between the head and the present, with 28 bits behind the
    /// point, and from there to its other side.
    at: i64,
    second: i64,
    /// The length asked for last, the one in use, and the one of this splice.
    asked: i32,
    length: i32,
    latched: i32,
    /// How much of the first head is heard.
    fade: i64,
    /// Splices so far.
    pub splices: u32,
}

impl Shifter {
    pub fn new(fs: f64) -> Self {
        let k = fs / RATE;
        let n = |x: f64| (x * k).round() as i64;
        let set = Set::new(fs);
        let t = set.t;
        let most = 2 * i64::from(t.long) + n(GAP) + n(AHEAD) + 8;
        Self {
            tape: vec![0.0; (most as usize).next_power_of_two()].into(),
            now: 0,
            splice: (q(SPLICE) / k * ONE as f64).round() as i64,
            gap: n(GAP),
            ahead: n(AHEAD),
            home: HOME.map(|h| n(h) << 28),
            at: i64::from(t.usual / 2) << 28,
            second: t.usual.into(),
            asked: t.usual,
            length: t.usual,
            latched: t.usual,
            fade: ONE,
            splices: 0,
            ear: Ear::new(set),
        }
    }

    /// Nothing heard yet, and the heads where they start. What is on the tape
    /// stays: see [`Self::record`].
    pub fn reset(&mut self) {
        self.ear = Ear::new(self.ear.set);
        let u = self.ear.set.t.usual;
        (self.at, self.second, self.fade) = (i64::from(u / 2) << 28, u.into(), ONE);
        (self.asked, self.length, self.latched) = (u, u, u);
    }

    /// Writes, and does not play. While another effect is heard the tape goes
    /// on, so that the heads find something on it when it is their turn.
    pub fn record(&mut self, x: &[f32]) {
        let mask = self.tape.len() - 1;
        for x in x {
            self.tape[self.now & mask] = *x;
            self.now = self.now.wrapping_add(1);
        }
    }

    /// The period it goes by, in samples: between SHORT and LONG, so not the
    /// note's own but one, two, four or eight of them.
    pub fn period(&self) -> i32 {
        self.length
    }

    /// How much of the first of the two heads is heard, 0 … 1.
    pub fn head(&self) -> f32 {
        self.fade as f32 / ONE as f32
    }

    /// `drift` as [`drift`] says, and what it changes by in a sample. `ahead`:
    /// listen first, play 17 ms later (Harmony).
    pub fn run(&mut self, x: &mut [f32], mut drift: i64, step: i64, ahead: bool) {
        const PART: f32 = 1.0 / ONE as f32;
        let mask = self.tape.len() - 1;
        let gap = (self.gap + if ahead { self.ahead } else { 0 }) as usize + WAY;
        for x in x {
            drift += step;
            let now = self.now;
            self.now = now.wrapping_add(1);
            self.tape[now & mask] = *x;
            // The original hears the sample before, and says what to do with
            // it two samples later.
            let heard = (self.tape[now.wrapping_sub(WAY + 1) & mask] * ONE as f32) as i64;
            let d = self.ear.fall(held(LOUDER[1] * heard, FULL));
            self.ear.judge(d, ahead);

            // Going down, the length can only be what the head has not passed yet.
            if drift < 0 || i64::from(self.ear.want) << 28 >= self.at {
                self.asked = self.ear.want;
            }
            if self.ear.sides[0].peak > 0 {
                self.length = self.asked;
            }
            self.at += drift;
            self.fade = cut(self.at * self.splice).clamp(0, ONE);
            if self.fade == ONE {
                self.latched = self.length;
            }
            let latched = i64::from(self.latched);
            if drift < 0 {
                self.second = latched;
                if self.at < ONE {
                    self.at += latched << 28;
                    self.fade = ONE;
                    self.splices = self.splices.wrapping_add(1);
                }
            } else {
                if self.at >= latched << 28 {
                    self.second = cut(self.at);
                    self.at -= self.second << 28;
                    self.fade = 0;
                    self.splices = self.splices.wrapping_add(1);
                }
                if drift == 0 {
                    if self.at > self.home[1] {
                        self.at += WANDER[1];
                    }
                    if self.at < self.home[0] {
                        self.at += WANDER[0];
                    }
                }
            }

            let i = now.wrapping_sub(cut(self.at) as usize + gap);
            let f = (self.at & (ONE - 1)) as f32 * PART;
            let head = |i: usize| (1.0 - f) * self.tape[i & mask] + f * self.tape[i.wrapping_sub(1) & mask];
            let g = self.fade as f32 * PART;
            // Most of the time only one of the two is heard.
            *x = if self.fade == ONE { head(i) } else { g * head(i) + (1.0 - g) * head(i.wrapping_sub(self.second as usize)) };
        }
    }
}
