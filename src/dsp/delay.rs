//! Memory: the line everybody borrows, and the echo built from it.

use super::filter::{Biquad, Glide, Walk};
use super::v::{db, sat};
use super::{TICK, V};
use std::f64::consts::TAU;

/// A loop of tape, in single precision, read anywhere between two samples.
pub struct Line {
    buf: Vec<[f32; 2]>,
    at: usize,
}

impl Line {
    pub fn new(samples: f64) -> Self {
        Self { buf: vec![[0.0; 2]; (samples as usize + 8).next_power_of_two()], at: 0 }
    }
    #[inline(always)]
    pub fn write(&mut self, x: V) {
        self.at = (self.at + 1) & (self.buf.len() - 1);
        self.buf[self.at] = [x.0[0] as f32, x.0[1] as f32];
    }
    #[inline(always)]
    fn get(&self, back: usize) -> V {
        let [l, r] = self.buf[self.at.wrapping_sub(back) & (self.buf.len() - 1)];
        V([f64::from(l), f64::from(r)])
    }
    /// `d` samples ago; four points, third order.
    #[inline(always)]
    pub fn read(&self, d: f64) -> V {
        let d = d.clamp(1.0, (self.buf.len() - 4) as f64);
        let i = d as usize;
        let t = d - i as f64;
        let (a, b, c, e) = (self.get(i - 1), self.get(i), self.get(i + 1), self.get(i + 2));
        let c1 = (c - a) * 0.5;
        let c2 = a - b * 2.5 + c * 2.0 - e * 0.5;
        let c3 = (e - a) * 0.5 + (b - c) * 1.5;
        ((c3 * t + c2) * t + c1) * t + b
    }
    /// Each side from its own moment.
    #[inline(always)]
    pub fn read2(&self, l: f64, r: f64) -> V {
        V([self.read(l).0[0], self.read(r).0[1]])
    }
    pub fn clear(&mut self) {
        self.buf.fill([0.0; 2]);
    }
}

/// Beats in each of the notes the echo can keep.
const NOTES: [f64; 8] = [0.0, 2.0, 1.5, 1.0, 0.75, 0.5, 1.0 / 3.0, 0.25];
const LONGEST: f64 = 2.5;

pub struct Echo {
    line: Line,
    fs: f64,
    /// Where it reads, where it is going to, and how far between the two.
    now: f64,
    next: f64,
    fade: f64,
    lp: Biquad,
    hp: Biquad,
    at: Walk<2>,
    feed: Glide,
    wet: Glide,
    kind: usize,
    wow: [f64; 2],
    duck: f64,
    held: (V, f64),
    pub level: f64,
}

impl Echo {
    pub fn new(fs: f64) -> Self {
        Self {
            line: Line::new(LONGEST * fs),
            fs,
            now: 0.0,
            next: 0.0,
            fade: 1.0,
            lp: Biquad::default(),
            hp: Biquad::default(),
            at: Walk::new(),
            feed: Glide::default(),
            wet: Glide::default(),
            kind: 99,
            wow: [0.0, 0.3],
            duck: 0.0,
            held: (V::ZERO, 0.0),
            level: 0.0,
        }
    }

    /// `send` fades what goes in, so switching it off leaves the echoes be.
    #[allow(clippy::too_many_arguments)]
    pub fn run(&mut self, buf: &mut [V], send: &mut Glide, kind: usize, sync: usize, ms: f64, bpm: f64, feedback: f64, tone: f64, duck: f64, mix: f64) {
        let fs = self.fs;
        let want = if sync > 0 { NOTES[sync] * 60.0 / bpm.clamp(30.0, 400.0) } else { 0.001 * ms };
        let mut want = want;
        while want > LONGEST {
            want *= 0.5;
        }
        let want = (want * fs).max(TICK as f64);
        if self.now == 0.0 {
            (self.now, self.next) = (want, want);
        }
        if self.at.to([tone, kind as f64]) || self.kind != kind {
            self.kind = kind;
            let t = self.at.x[0];
            let (top, floor) = match kind {
                0 | 3 => (1_800.0 * 11f64.powf(t), 30.0),
                1 => (900.0 * 6f64.powf(t), 90.0),
                2 => (1_500.0 * 6f64.powf(t), 60.0),
                _ => (700.0 * 7f64.powf(t), 220.0),
            };
            self.lp.low(top, 0.65, fs);
            self.hp.high1(floor, fs);
        }
        self.feed.to(feedback * 1.05, TICK as u32);
        self.wet.to(mix, TICK as u32);
        let glides = matches!(kind, 1 | 2 | 4);
        if !glides && self.fade >= 1.0 && (want - self.next).abs() > 1.0 {
            self.now = self.next;
            self.next = want;
            self.fade = 0.0;
        }
        let slide = 1.0 - (-1.0 / (0.12 * fs)).exp();
        let step = 1.0 / (0.03 * fs);
        let (up, down) = (1.0 - (-1.0 / (0.004 * fs)).exp(), 1.0 - (-1.0 / (0.25 * fs)).exp());
        let (wow, flutter) = match kind {
            1 => (0.0002, 0.00002),
            2 => (0.0011, 0.00009),
            4 => (0.0024, 0.0002),
            _ => (0.0, 0.0),
        };
        // Both turned once a tick, a straight line between.
        self.wow[0] = (self.wow[0] + 0.7 * buf.len() as f64 / fs).fract();
        self.wow[1] = (self.wow[1] + 6.3 * buf.len() as f64 / fs).fract();
        let bend = fs * (wow * (TAU * self.wow[0]).sin() + flutter * (TAU * self.wow[1]).sin());
        let ahead = fs * TAU * (wow * 0.7 * (TAU * self.wow[0]).cos() + flutter * 6.3 * (TAU * self.wow[1]).cos()) / fs;
        let mut most: f64 = 0.0;
        let n = buf.len() as f64;
        for (i, x) in buf.iter_mut().enumerate() {
            let dry = *x;
            let p = dry.peak();
            self.duck += (p - self.duck) * if p > self.duck { up } else { down };
            let y = if glides {
                self.next += (want - self.next) * slide;
                if (want - self.next).abs() < 0.01 {
                    self.next = want;
                }
                self.now = self.next;
                self.fade = 1.0;
                self.line.read(self.next + bend + ahead * (i as f64 - n))
            } else if self.fade < 1.0 {
                self.fade = (self.fade + step).min(1.0);
                self.line.read(self.now).to(self.line.read(self.next), self.fade)
            } else {
                self.line.read(self.next)
            };
            let mut y = self.hp.run(self.lp.run(y));
            if kind == 4 {
                // Eleven kilohertz and not quite twelve bits.
                self.held.1 += 11_025.0 / fs;
                if self.held.1 >= 1.0 {
                    self.held.1 -= 1.0;
                    self.held.0 = y.map(|x| (x * 900.0).round() / 900.0);
                }
                y = self.held.0;
            }
            let back = y * self.feed.next();
            let go = dry * send.next();
            let into = if kind == 3 { V([go.mid() * 1.2 + back.0[1], back.0[0]]) } else { go + back };
            // Past full scale the tape gives way, so it can sing but not run off.
            self.line.write(if glides { into.map(|x| 1.6 * sat(x / 1.6)) } else { into.map(|x| 3.0 * sat(x / 3.0)) });
            let quiet = 1.0 / (1.0 + duck * duck * 40.0 * self.duck);
            most = most.max(y.peak());
            *x = dry + y * (self.wet.next() * quiet);
        }
        self.level = most.max(self.level * 0.98);
    }

    pub fn clear(&mut self) {
        self.line.clear();
        self.lp.clear();
        self.hp.clear();
        self.at.land();
        self.feed.land();
        self.wet.land();
        (self.now, self.next, self.fade) = (0.0, 0.0, 1.0);
        self.duck = 0.0;
        self.held = (V::ZERO, 0.0);
        self.level = 0.0;
    }
}

/// Two heads chasing each other round a short loop: another pitch.
pub struct Shift {
    line: Line,
    phase: f64,
    window: f64,
}

impl Shift {
    pub fn new(fs: f64, window: f64) -> Self {
        Self { line: Line::new(window * fs * 1.2), phase: 0.0, window: window * fs }
    }
    /// `ratio` for each side.
    #[inline(always)]
    pub fn write(&mut self, x: V) {
        self.line.write(x);
    }
    #[inline(always)]
    pub fn read(&mut self, ratio: f64) -> V {
        self.phase += (1.0 - ratio) / self.window;
        self.phase -= self.phase.floor();
        let other = if self.phase < 0.5 { self.phase + 0.5 } else { self.phase - 0.5 };
        let w = (std::f64::consts::PI * self.phase).sin();
        let w = w * w;
        self.line.read(2.0 + self.phase * self.window) * w + self.line.read(2.0 + other * self.window) * (1.0 - w)
    }
    pub fn clear(&mut self) {
        self.line.clear();
        self.phase = 0.0;
    }
}

pub fn cents(c: f64) -> f64 {
    db(20.0 * std::f64::consts::LOG10_2 * c / 1200.0)
}
