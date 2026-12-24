//! Five rooms. Four are eight delays that feed one another through a matrix
//! that loses nothing; the fifth is two springs.

use super::delay::{Line, Shift};
use super::filter::{Biquad, Glide, Walk};
use super::{TICK, V};
use std::f64::consts::TAU;

const N: usize = 8;
const COILS: usize = 56;

struct Space {
    /// Longest and shortest delay, s.
    span: (f64, f64),
    smear: f64,
    /// How far the lines wander, s.
    drift: f64,
    /// First reflections, and the band that gets in.
    early: f64,
    floor: f64,
    top: f64,
    level: f64,
}

const SPACES: [Space; 5] = [
    Space { span: (0.0113, 0.0311), smear: 0.55, drift: 0.00008, early: 0.55, floor: 120.0, top: 9_000.0, level: 1.0 },
    Space { span: (0.0371, 0.0897), smear: 0.62, drift: 0.00030, early: 0.30, floor: 90.0, top: 11_000.0, level: 1.1 },
    Space { span: (0.0173, 0.0457), smear: 0.72, drift: 0.00016, early: 0.0, floor: 160.0, top: 15_000.0, level: 1.0 },
    Space { span: (0.0373, 0.0457), smear: 0.0, drift: 0.0, early: 0.0, floor: 180.0, top: 4_200.0, level: 2.4 },
    Space { span: (0.0431, 0.1093), smear: 0.66, drift: 0.00055, early: 0.0, floor: 140.0, top: 9_000.0, level: 1.1 },
];

struct Pass {
    buf: Vec<V>,
    at: usize,
}

impl Pass {
    fn new(n: usize) -> Self {
        Self { buf: vec![V::ZERO; n.max(1)], at: 0 }
    }
    #[inline(always)]
    fn run(&mut self, x: V, g: f64) -> V {
        let d = self.buf[self.at];
        let v = x - d * g;
        self.buf[self.at] = v;
        self.at += 1;
        if self.at == self.buf.len() {
            self.at = 0;
        }
        d + v * g
    }
}

/// The loop, one lane a line.
struct Tank {
    buf: Vec<[f32; N]>,
    at: usize,
}

impl Tank {
    #[inline(always)]
    fn read(&self, k: usize, d: f64) -> f64 {
        let i = d as usize;
        let t = d - i as f64;
        let m = self.buf.len() - 1;
        let a = f64::from(self.buf[self.at.wrapping_sub(i) & m][k]);
        let b = f64::from(self.buf[self.at.wrapping_sub(i + 1) & m][k]);
        a + (b - a) * t
    }
}

pub struct Reverb {
    fs: f64,
    pre: Line,
    band: [Biquad; 2],
    smear: [Pass; 4],
    tank: Tank,
    len: [f64; N],
    keep: [f64; N],
    lp: [f64; N],
    damp: f64,
    phase: f64,
    norm: f64,
    /// Springs: chains of stretched all-passes and the wire back.
    coil: Vec<[V; 8]>,
    turn: usize,
    stretch: usize,
    wire: Line,
    bounce: V,
    shift: Shift,
    halo: V,
    at: Walk<2>,
    kind: usize,
    gap: Glide,
    wet: Glide,
    pub level: f64,
}

impl Reverb {
    pub fn new(fs: f64) -> Self {
        let smear = [0.00477, 0.00359, 0.01273, 0.0093].map(|t: f64| Pass::new((t * fs) as usize | 1));
        Self {
            fs,
            pre: Line::new(0.25 * fs),
            band: Default::default(),
            smear,
            tank: Tank { buf: vec![[0.0; N]; ((0.12 * fs) as usize).next_power_of_two()], at: 0 },
            len: [100.0; N],
            keep: [0.0; N],
            lp: [0.0; N],
            damp: 0.0,
            phase: 0.0,
            norm: 1.0,
            coil: vec![[V::ZERO; 8]; COILS],
            turn: 0,
            stretch: ((fs / 2.0 / 4_600.0).round() as usize).clamp(1, 7),
            wire: Line::new(0.07 * fs),
            bounce: V::ZERO,
            shift: Shift::new(fs, 0.08),
            halo: V::ZERO,
            at: Walk::new(),
            kind: 99,
            gap: Glide::default(),
            wet: Glide::default(),
            level: 0.0,
        }
    }

    fn tune(&mut self, kind: usize, decay: f64, damp: f64) {
        let s = &SPACES[kind];
        let fs = self.fs;
        let (a, b) = s.span;
        let mut sum = 0.0;
        for i in 0..N {
            // Spread by equal ratios, then knocked off the grid.
            let t = i as f64 / (N - 1) as f64;
            let l = a * (b / a).powf(t) * (1.0 + 0.021 * ((i * i * 7 + 3) % 5) as f64);
            self.len[i] = (l * fs).round();
            self.keep[i] = 10f64.powf(-3.0 * self.len[i] / fs / decay);
            sum += self.keep[i] * self.keep[i];
        }
        // Long rooms are not louder rooms.
        self.norm = (1.0 - sum / N as f64).max(0.002).sqrt() * s.level;
        self.damp = (-TAU * (14_000.0 * 0.07f64.powf(damp)).min(0.45 * fs) / fs).exp();
        self.band[0].high(s.floor, 0.7, fs);
        self.band[1].low(s.top * (1.0 - 0.45 * damp), 0.7, fs);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn run(&mut self, buf: &mut [V], send: &mut Glide, kind: usize, decay: f64, predelay: f64, damp: f64, mix: f64) {
        if self.at.to([decay, damp]) || self.kind != kind {
            self.kind = kind;
            self.tune(kind, self.at.x[0], self.at.x[1]);
        }
        let s = &SPACES[kind];
        let fs = self.fs;
        self.gap.to(0.001 * predelay * fs + 1.0, TICK as u32);
        self.wet.to(mix, TICK as u32);
        // Once a tick is often enough for something that takes seconds.
        self.phase = (self.phase + 0.31 * buf.len() as f64 / fs).fract();
        let mut len = self.len;
        for (i, l) in len.iter_mut().enumerate() {
            *l += s.drift * fs * (1.0 + (TAU * (self.phase * [1.0, 2.0, 1.0, 3.0][i % 4] + 0.125 * i as f64)).sin());
        }
        let mut most: f64 = 0.0;
        for x in buf {
            let dry = *x;
            let [hp, lp] = &mut self.band;
            self.pre.write(lp.run(hp.run(dry * send.next())));
            let mut y = self.pre.read(self.gap.next());
            let wet = if kind == 3 { self.springs(y) } else { self.room(&mut y, s, &len, kind == 4) };
            most = most.max(wet.peak());
            *x = dry * (1.0 - 0.35 * self.wet.now()) + wet * (self.wet.next() * 1.5);
        }
        self.level = most.max(self.level * 0.99);
    }

    #[inline(always)]
    fn room(&mut self, y: &mut V, s: &Space, len: &[f64; N], bloom: bool) -> V {
        let early = if s.early > 0.0 {
            let ms = 0.001 * self.fs;
            let g = self.gap.now();
            (self.pre.read2(g + 7.9 * ms, g + 11.3 * ms) + self.pre.read2(g + 19.1 * ms, g + 15.7 * ms).swap() * 0.7 + self.pre.read2(g + 26.3 * ms, g + 31.9 * ms) * 0.5) * s.early
        } else {
            V::ZERO
        };
        for (i, p) in self.smear.iter_mut().enumerate() {
            *y = p.run(*y, if i % 2 == 0 { s.smear } else { -s.smear });
        }
        if bloom {
            *y += self.halo * 0.5;
        }
        let mut t = [0.0; N];
        for k in 0..N {
            let x = self.tank.read(k, len[k]);
            self.lp[k] = x + (self.lp[k] - x) * self.damp;
            t[k] = self.lp[k] * self.keep[k];
        }
        let out = V([t[0] - t[3] + t[4] - t[7], t[1] - t[2] + t[5] - t[6]]);
        // Hadamard: everybody hears everybody, nobody gets louder.
        for h in [4, 2, 1] {
            let mut i = 0;
            while i < N {
                for j in i..i + h {
                    (t[j], t[j + h]) = (t[j] + t[j + h], t[j] - t[j + h]);
                }
                i += 2 * h;
            }
        }
        const EVEN: f64 = 0.353_553_390_593_273_8;
        let m = self.tank.buf.len() - 1;
        self.tank.at = (self.tank.at + 1) & m;
        let mut w = [0.0f32; N];
        for k in 0..N {
            w[k] = (t[k] * EVEN + y.0[k & 1] * if k & 2 == 0 { 0.5 } else { -0.5 }) as f32;
        }
        self.tank.buf[self.tank.at] = w;
        let out = out * self.norm;
        if bloom {
            // The octave above goes round again, and up again.
            self.shift.write(out);
            self.halo = self.shift.read(2.0);
        }
        out + early * 0.4
    }

    #[inline(always)]
    fn springs(&mut self, x: V) -> V {
        const A: f64 = 0.62;
        let mut y = x + self.bounce;
        let k = self.stretch;
        let (now, old) = (self.turn & 7, self.turn.wrapping_sub(k) & 7);
        self.turn = self.turn.wrapping_add(1);
        // High notes run ahead along the coil, low ones arrive last.
        for c in &mut self.coil {
            let v = y - c[old] * A;
            y = c[old] + v * A;
            c[now] = v;
        }
        self.wire.write(y);
        let back = self.wire.read2(self.len[0] + 3.0, self.len[4] + 5.0);
        self.lp[0] = back.0[0] + (self.lp[0] - back.0[0]) * self.damp;
        self.lp[1] = back.0[1] + (self.lp[1] - back.0[1]) * self.damp;
        let b = V([self.lp[0], self.lp[1]]);
        self.bounce = -b * self.keep[2];
        (b + b.swap() * 0.35) * self.norm
    }

    pub fn clear(&mut self) {
        self.pre.clear();
        self.band.iter_mut().for_each(Biquad::clear);
        self.smear.iter_mut().for_each(|p| p.buf.fill(V::ZERO));
        self.tank.buf.fill([0.0; N]);
        self.lp = [0.0; N];
        self.coil.fill([V::ZERO; 8]);
        self.wire.clear();
        self.shift.clear();
        (self.bounce, self.halo) = (V::ZERO, V::ZERO);
        self.at.land();
        self.gap.land();
        self.wet.land();
        self.level = 0.0;
    }
}
