//! Somebody to play while the machine is being built: plucked strings, a
//! voice of sorts and an electric piano, all made here, so that levels and
//! presets can be measured the same way every time.

use std::f64::consts::TAU;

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
    use crate::dsp::V;
    use crate::dsp::filter::Biquad;
    let mut b = Biquad::default();
    b.low(3_400.0, 1.6, fs);
    o.iter_mut().for_each(|x| *x = b.run(V::all(*x)).0[0]);
}

fn hz(note: f64) -> f64 {
    440.0 * 2f64.powf((note - 69.0) / 12.0)
}

/// Four seconds: two chords, strummed, and a line over the second.
pub fn guitar(fs: f64) -> Vec<f64> {
    let mut o = vec![0.0; (4.0 * fs) as usize];
    let mut seed = 0x1866_1944;
    let half = o.len() / 2;
    for (i, n) in [40.0, 47.0, 52.0, 56.0, 59.0, 64.0].into_iter().enumerate() {
        pluck(&mut o[..half], fs, 0.012 * i as f64, hz(n), 0.09, 0.55, &mut seed);
    }
    for (i, n) in [45.0, 52.0, 57.0].into_iter().enumerate() {
        pluck(&mut o[half..], fs, 0.012 * i as f64, hz(n), 0.08, 0.5, &mut seed);
    }
    for (i, n) in [69.0, 72.0, 76.0, 74.0].into_iter().enumerate() {
        pluck(&mut o[half..], fs, 0.4 * (i + 1) as f64, hz(n), 0.12, 0.7, &mut seed);
    }
    pickup(&mut o, fs);
    o
}

/// A sung vowel, gliding, with breath between.
pub fn voice(fs: f64) -> Vec<f64> {
    let mut ph = 0.0;
    let mut out: Vec<f64> = (0..(4.0 * fs) as usize)
        .map(|i| {
            let t = i as f64 / fs;
            let f = hz(60.0 + [0.0, 4.0, 7.0, 5.0][(t as usize).min(3)]) * (1.0 + 0.006 * (TAU * 5.4 * t).sin());
            ph = (ph + f / fs).fract();
            let e = (8.0 * t.fract()).min(1.0) * (6.0 * (0.92 - t.fract())).clamp(0.0, 1.0);
            let formant = |c: f64, w: f64, h: f64| (-((h * f - c) / w).powi(2)).exp();
            e * (1..24).map(|h| h as f64).filter(|h| h * f < 0.45 * fs).map(|h| (TAU * ph * h).sin() / h * (0.1 + formant(700.0, 220.0, h) + 0.7 * formant(1_200.0, 260.0, h) + 0.4 * formant(2_800.0, 400.0, h))).sum::<f64>()
        })
        .collect();
    let top = out.iter().fold(1e-9f64, |m, x| m.max(x.abs()));
    out.iter_mut().for_each(|x| *x *= 0.3 / top);
    out
}

/// Soft chords on tines.
pub fn keys(fs: f64) -> Vec<f64> {
    let mut o = vec![0.0; (4.0 * fs) as usize];
    for (k, chord) in [[48.0, 60.0, 64.0, 67.0, 71.0], [53.0, 60.0, 64.0, 69.0, 72.0]].iter().enumerate() {
        for n in chord {
            let f = hz(*n);
            for (i, y) in o.iter_mut().enumerate().skip(k * (2.0 * fs) as usize) {
                let t = i as f64 / fs - 2.0 * k as f64;
                let gate = ((2.0 - t) * 60.0).clamp(0.0, 1.0);
                *y += gate * 0.055 * (-1.1 * t).exp() * (1.0 - (-900.0 * t).exp()) * (TAU * f * t + 0.9 * (-3.0 * t).exp() * (TAU * f * t).sin() + 0.25 * (-14.0 * t).exp() * (TAU * 14.0 * f * t).sin()).sin();
            }
        }
    }
    o
}

/// What a category of presets is meant to be played with.
pub fn for_category(cat: &str, fs: f64) -> Vec<f64> {
    match cat {
        "Voices" => voice(fs),
        "Keys" => keys(fs),
        _ => guitar(fs),
    }
}

/// Loudness by ear: K-weighted, integrated over the whole of it, in LUFS.
pub fn loudness(x: [&[f64]; 2], fs: f64) -> f64 {
    use crate::dsp::V;
    use crate::dsp::filter::Biquad;
    let (mut a, mut b) = (Biquad::default(), Biquad::default());
    a.shelf(1_500.0, 4.0, true, fs);
    b.high(38.0, 0.5, fs);
    let s: f64 = x[0].iter().zip(x[1]).map(|(l, r)| b.run(a.run(V([*l, *r])))).map(|v| v.0[0] * v.0[0] + v.0[1] * v.0[1]).sum();
    10.0 * (s / x[0].len() as f64 + 1e-15).log10() - 0.691
}
