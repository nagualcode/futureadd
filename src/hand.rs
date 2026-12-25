//! Somebody to play while the machine is being built: plucked strings, a
//! voice of sorts and a drummer, all made here, so that levels and presets can
//! be measured the same way every time. Not used by the plug-in.

use std::f64::consts::TAU;

/// A filter of the second order, in its simplest dress.
#[derive(Default)]
struct Section {
    c: [f64; 5],
    z: [f64; 2],
}

impl Section {
    fn new(b: [f64; 3], a: [f64; 3]) -> Self {
        Self { c: [b[0] / a[0], b[1] / a[0], b[2] / a[0], a[1] / a[0], a[2] / a[0]], z: [0.0; 2] }
    }
    fn low(f: f64, q: f64, fs: f64) -> Self {
        let (s, c) = (TAU * f / fs).sin_cos();
        let al = s / (2.0 * q);
        Self::new([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], [1.0 + al, -2.0 * c, 1.0 - al])
    }
    fn high(f: f64, q: f64, fs: f64) -> Self {
        let (s, c) = (TAU * f / fs).sin_cos();
        let al = s / (2.0 * q);
        Self::new([(1.0 + c) / 2.0, -1.0 - c, (1.0 + c) / 2.0], [1.0 + al, -2.0 * c, 1.0 - al])
    }
    fn shelf(f: f64, db: f64, fs: f64) -> Self {
        let a = 10f64.powf(db / 40.0);
        let (s, c) = (TAU * f / fs).sin_cos();
        let al = s / std::f64::consts::SQRT_2;
        let k = 2.0 * a.sqrt() * al;
        Self::new([a * (a + 1.0 + (a - 1.0) * c + k), -2.0 * a * (a - 1.0 + (a + 1.0) * c), a * (a + 1.0 + (a - 1.0) * c - k)], [a + 1.0 - (a - 1.0) * c + k, 2.0 * (a - 1.0 - (a + 1.0) * c), a + 1.0 - (a - 1.0) * c - k])
    }
    fn run(&mut self, x: f64) -> f64 {
        let [b0, b1, b2, a1, a2] = self.c;
        let y = b0 * x + self.z[0];
        self.z = [b1 * x - a1 * y + self.z[1], b2 * x - a2 * y];
        y
    }
}

/// One string: a pluck going round a delay. What passes the pickup is a
/// pulse as wide as the place it was plucked at, a little rough at the edges.
fn pluck(out: &mut [f64], fs: f64, at: f64, f: f64, level: f64, bright: f64, seed: &mut u32) {
    let n = fs / f - 0.5;
    let len = n as usize;
    let frac = n - len as f64;
    let mut s = vec![0.0; len + 2];
    let (mut a, mut b) = (0.0, 0.0);
    let k = 1.0 - (-TAU * 5_000.0 * bright / fs).exp();
    // Twice round, so that the filter has settled.
    for i in 0..2 * s.len() {
        let i = i % s.len();
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        let w = f64::from(*seed) / f64::from(u32::MAX) * 2.0 - 1.0;
        let x = if (i as f64) < 0.14 * len as f64 { 0.86 } else { -0.14 } + 0.06 * w;
        a += k * (x - a);
        b += k * (a - b);
        s[i] = b;
    }
    let pos = len / 5;
    let copy = s.clone();
    for i in 0..s.len() {
        s[i] = copy[i] - 0.6 * copy[(i + pos) % copy.len()];
    }
    let mean = s.iter().sum::<f64>() / s.len() as f64;
    s.iter_mut().for_each(|x| *x -= mean);
    let top = s.iter().fold(1e-9f64, |m, x| m.max(x.abs()));
    let keep = 10f64.powf(-3.0 / (f * 5.0));
    let (mut p, mut last) = (0usize, 0.0);
    let start = (at * fs) as usize;
    let m = s.len();
    for (i, y) in out.iter_mut().skip(start).enumerate() {
        let a = s[p];
        let v = a + (s[(p + 1) % m] - a) * (1.0 - frac);
        *y += level * a / top * (i as f64 / (0.0008 * fs)).min(1.0);
        s[p] = keep * 0.5 * (v + last);
        last = v;
        p = (p + 1) % m;
    }
}

/// Coil, cable and volume pot: a bump at 3.4 kHz and nothing much above.
fn pickup(o: &mut [f64], fs: f64) {
    let mut b = Section::low(3_400.0, 1.6, fs);
    o.iter_mut().for_each(|x| *x = b.run(*x));
}

fn hz(note: f64) -> f64 {
    440.0 * 2f64.powf((note - 69.0) / 12.0)
}

/// Eight seconds: a line of single notes in A, then two chords.
pub fn guitar(fs: f64) -> Vec<f32> {
    let mut o = vec![0.0; (8.0 * fs) as usize];
    let mut seed = 0x1866_1944;
    let half = o.len() / 2;
    // One string at a time: a note stops the one before.
    let line = [(0.0, 57.0), (0.5, 61.0), (1.0, 64.0), (1.25, 66.0), (1.5, 64.0), (2.0, 61.0), (2.5, 59.0), (3.0, 57.0)];
    for (i, (t, n)) in line.into_iter().enumerate() {
        let end = line.get(i + 1).map_or(4.0, |x| x.0);
        let mut one = vec![0.0; ((end - t) * fs) as usize];
        pluck(&mut one, fs, 0.0, hz(n), 0.30, 0.65, &mut seed);
        let (len, tail) = (one.len(), (0.004 * fs) as usize);
        for (k, x) in one.into_iter().enumerate() {
            o[(t * fs) as usize + k] += x * ((len - k) as f64 / tail as f64).min(1.0);
        }
    }
    for (at, chord) in [(0.0, [45.0, 52.0, 57.0, 61.0, 64.0]), (2.0, [50.0, 57.0, 62.0, 66.0, 69.0])] {
        let from = half + (at * fs) as usize;
        let to = (from + (2.0 * fs) as usize).min(o.len());
        for (i, n) in chord.into_iter().enumerate() {
            pluck(&mut o[from..to], fs, 0.012 * i as f64, hz(n), 0.11, 0.55, &mut seed);
        }
    }
    pickup(&mut o, fs);
    o.into_iter().map(|x| x as f32).collect()
}

/// A sung vowel, gliding, with breath between.
pub fn voice(fs: f64) -> Vec<f32> {
    let mut ph = 0.0;
    let out: Vec<f64> = (0..(4.0 * fs) as usize)
        .map(|i| {
            let t = i as f64 / fs;
            let f = hz(57.0 + [0.0, 4.0, 7.0, 5.0][(t as usize).min(3)]) * (1.0 + 0.006 * (TAU * 5.4 * t).sin());
            ph = (ph + f / fs).fract();
            let e = (8.0 * t.fract()).min(1.0) * (6.0 * (0.92 - t.fract())).clamp(0.0, 1.0);
            let formant = |c: f64, w: f64, h: f64| (-((h * f - c) / w).powi(2)).exp();
            e * (1..24).map(f64::from).filter(|h| h * f < 0.45 * fs).map(|h| (TAU * ph * h).sin() / h * (0.1 + formant(700.0, 220.0, h) + 0.7 * formant(1_200.0, 260.0, h) + 0.4 * formant(2_800.0, 400.0, h))).sum::<f64>()
        })
        .collect();
    let top = out.iter().fold(1e-9f64, |m, x| m.max(x.abs()));
    out.into_iter().map(|x| (x * 0.35 / top) as f32).collect()
}

/// Two bars of bass drum, snare and hats, 120 to the minute.
pub fn drums(fs: f64) -> Vec<f32> {
    let mut o = vec![0.0f64; (4.0 * fs) as usize];
    let mut seed = 0x2024_1225u32;
    let mut noise = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        f64::from(seed) / f64::from(u32::MAX) * 2.0 - 1.0
    };
    for step in 0..32 {
        let from = (f64::from(step) * 0.125 * fs) as usize;
        let mut high = Section::high(7_000.0, 0.7, fs);
        for (i, y) in o[from..].iter_mut().take((0.12 * fs) as usize).enumerate() {
            let t = i as f64 / fs;
            *y += 0.10 * high.run(noise()) * (-45.0 * t).exp();
            if step % 4 == 0 && step % 8 != 4 || step % 16 == 10 {
                *y += 0.55 * (TAU * (52.0 * t + 1.6 * (1.0 - (-38.0 * t).exp()))).sin() * (-14.0 * t).exp();
            }
            if step % 8 == 4 {
                *y += (0.22 * noise() + 0.22 * (TAU * 190.0 * t).sin()) * (-24.0 * t).exp();
            }
        }
    }
    o.into_iter().map(|x| x as f32).collect()
}

/// Loudness by ear: K-weighted, over the whole of it, in LUFS.
pub fn loudness(x: [&[f32]; 2], fs: f64) -> f64 {
    let s: f64 = x
        .iter()
        .map(|x| {
            let (mut a, mut b) = (Section::shelf(1_500.0, 4.0, fs), Section::high(38.0, 0.5, fs));
            x.iter().map(|x| b.run(a.run(f64::from(*x))).powi(2)).sum::<f64>()
        })
        .sum();
    10.0 * (s / x[0].len() as f64 + 1e-15).log10() - 0.691
}
