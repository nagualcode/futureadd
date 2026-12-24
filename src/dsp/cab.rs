//! Eleven boxes with a speaker in them and a plug with none. Parametric: a
//! resonance underneath, a cone that breaks up, a top that stops, and a
//! microphone that can be moved off the middle.

use super::filter::{Biquad, Walk};
use super::v::db;
use super::V;

pub const KINDS: usize = 12;
const PEAKS: usize = 6;

struct Box_ {
    /// Low resonance, Hz and Q: closed boxes ring higher and tighter.
    low: (f64, f64),
    /// Where the cone stops, Hz.
    top: f64,
    /// Bumps and holes, Hz, Q, dB. The third is the one the microphone hears
    /// most of in the middle.
    peaks: [(f64, f64, f64); PEAKS],
    trim: f64,
}

#[rustfmt::skip]
const BOXES: [Box_; KINDS] = [
    Box_ { low: (125.0, 0.9), top: 4_600.0, peaks: [(210.0, 1.2, 3.0), (620.0, 1.2, 2.5), (2_300.0, 1.2, 4.5), (1_250.0, 2.0, -3.0), (3_400.0, 3.0, -4.0), (450.0, 2.5, -2.0)], trim: 0.0 },
    Box_ { low: (88.0, 0.9), top: 5_200.0, peaks: [(150.0, 1.2, 2.0), (430.0, 1.0, -3.0), (2_700.0, 1.1, 5.0), (1_400.0, 2.0, -2.0), (3_900.0, 3.5, -5.0), (900.0, 2.0, 1.5)], trim: 0.0 },
    Box_ { low: (95.0, 0.9), top: 6_000.0, peaks: [(180.0, 1.2, 1.5), (520.0, 1.0, -3.5), (3_100.0, 1.0, 6.0), (1_700.0, 2.0, 2.0), (4_500.0, 3.5, -5.0), (2_300.0, 4.0, -2.5)], trim: 0.0 },
    Box_ { low: (78.0, 0.9), top: 5_800.0, peaks: [(130.0, 1.2, 2.0), (400.0, 0.9, -4.5), (2_900.0, 1.0, 5.5), (1_300.0, 1.8, -1.5), (4_200.0, 3.5, -4.0), (780.0, 2.2, 1.0)], trim: 0.0 },
    Box_ { low: (82.0, 0.9), top: 6_200.0, peaks: [(145.0, 1.2, 1.5), (460.0, 0.9, -4.0), (3_300.0, 0.9, 6.5), (1_900.0, 1.8, 2.5), (4_700.0, 3.5, -5.5), (2_500.0, 4.5, -3.0)], trim: 0.0 },
    Box_ { low: (72.0, 0.8), top: 7_200.0, peaks: [(120.0, 1.0, 1.5), (380.0, 0.8, -3.0), (3_600.0, 0.8, 5.0), (1_500.0, 1.5, -1.5), (5_400.0, 3.0, -3.0), (2_200.0, 3.0, 1.5)], trim: 0.0 },
    Box_ { low: (76.0, 1.0), top: 5_600.0, peaks: [(120.0, 1.2, 3.0), (550.0, 1.0, -2.0), (2_500.0, 1.0, 5.0), (1_100.0, 2.0, 1.5), (3_700.0, 3.0, -4.5), (330.0, 2.0, -2.5)], trim: 0.0 },
    Box_ { low: (98.0, 1.2), top: 4_900.0, peaks: [(140.0, 1.3, 3.0), (480.0, 0.9, -3.5), (2_600.0, 1.1, 6.0), (1_500.0, 1.8, 1.5), (3_800.0, 3.5, -5.5), (820.0, 2.5, -1.5)], trim: 0.0 },
    Box_ { low: (92.0, 1.2), top: 5_300.0, peaks: [(125.0, 1.3, 3.5), (420.0, 0.9, -4.0), (3_000.0, 1.2, 7.0), (1_800.0, 1.8, 2.0), (4_300.0, 3.5, -5.5), (1_000.0, 2.5, -1.5)], trim: 0.0 },
    Box_ { low: (74.0, 1.35), top: 4_700.0, peaks: [(105.0, 1.3, 5.0), (400.0, 0.8, -5.5), (2_400.0, 1.1, 5.0), (1_400.0, 2.0, 1.0), (3_500.0, 3.5, -5.0), (720.0, 2.0, -2.0)], trim: 0.0 },
    Box_ { low: (430.0, 1.1), top: 3_000.0, peaks: [(900.0, 1.5, 4.0), (1_500.0, 2.0, 3.0), (2_200.0, 2.0, 5.0), NO, NO, NO], trim: 3.0 },
    Box_ { low: (12.0, 0.7), top: 22_000.0, peaks: [NO; PEAKS], trim: 0.0 },
];
const NO: (f64, f64, f64) = (1_000.0, 1.0, 0.0);

pub struct Cab {
    low: Biquad,
    peaks: [Biquad; PEAKS],
    top: [Biquad; 2],
    trim: f64,
    at: Walk<1>,
    kind: usize,
    fs: f64,
}

impl Cab {
    pub fn new(fs: f64) -> Self {
        Self { low: Biquad::default(), peaks: Default::default(), top: Default::default(), trim: 1.0, at: Walk::new(), kind: 99, fs }
    }

    fn tune(&mut self, kind: usize, mic: f64) {
        let b = &BOXES[kind];
        let fs = self.fs;
        self.low.high(b.low.0, b.low.1, fs);
        for (i, (f, q, d)) in b.peaks.into_iter().enumerate() {
            let d = match i {
                2 => d + 2.0 - 8.0 * mic,
                0 => d + 1.5 * mic,
                _ => d,
            };
            self.peaks[i].peak(f, q, d, fs);
        }
        let top = b.top * (1.2 - 0.55 * mic);
        self.top[0].low(top, 0.55, fs);
        self.top[1].low(top * 1.08, 1.25, fs);
        self.trim = db(b.trim);
    }

    pub fn run(&mut self, buf: &mut [V], kind: usize, mic: f64) {
        if kind == KINDS - 1 {
            self.kind = kind;
            return;
        }
        if self.at.to([mic]) || self.kind != kind {
            self.kind = kind;
            self.tune(kind, self.at.x[0]);
        }
        let Self { low, peaks, top: [t0, t1], trim, .. } = self;
        for x in buf {
            let mut y = low.run(*x);
            for p in peaks.iter_mut() {
                y = p.run(y);
            }
            *x = t1.run(t0.run(y)) * *trim;
        }
    }

    pub fn clear(&mut self) {
        self.low.clear();
        self.peaks.iter_mut().chain(&mut self.top).for_each(Biquad::clear);
        self.at.land();
    }

    /// The response of a box, dB, for the picture.
    pub fn response(kind: usize, mic: f64, f: f64) -> f64 {
        if kind == KINDS - 1 {
            return 0.0;
        }
        let mut c = Self::new(96_000.0);
        c.tune(kind, mic);
        20.0 * std::iter::once(&c.low).chain(&c.peaks).chain(&c.top).map(|b| b.at(f, 96_000.0)).product::<f64>().max(1e-9).log10()
    }
}
