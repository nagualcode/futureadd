//! Oversampling round the stages that bend the signal: polyphase half-bands
//! made of all-passes. No latency to report, a little phase at the very top.

use super::V;
use std::f64::consts::PI;

/// Elliptic half-band all-pass coefficients (Valenzuela and Constantinides):
/// `n` of them, `tb` the transition band as a share of the rate.
pub fn design<const N: usize>(tb: f64) -> [f64; N] {
    let k = ((1.0 - 2.0 * tb) * PI / 4.0).tan().powi(2);
    let kk = (1.0 - k * k).powf(0.25);
    let e = 0.5 * (1.0 - kk) / (1.0 + kk);
    let e4 = e.powi(4);
    let q = e * (1.0 + e4 * (2.0 + e4 * (15.0 + 150.0 * e4)));
    let order = (2 * N + 1) as f64;
    std::array::from_fn(|i| {
        let c = (i + 1) as f64;
        let (mut num, mut den) = (0.0, 0.5);
        for j in 0..12 {
            let s = if j % 2 == 0 { 1.0 } else { -1.0 };
            num += s * q.powi(j * (j + 1)) * ((2 * j + 1) as f64 * c * PI / order).sin();
            if j > 0 {
                den += s * q.powi(j * j) * ((2 * j) as f64 * c * PI / order).cos();
            }
        }
        let w = num * q.powf(0.25) / den;
        let w2 = w * w;
        let x = ((1.0 - w2 * k) * (1.0 - w2 / k)).sqrt() / (1.0 + w2);
        (1.0 - x) / (1.0 + x)
    })
}

#[derive(Clone, Copy)]
struct Half<const N: usize> {
    c: [f64; N],
    x: [V; N],
    y: [V; N],
}

impl<const N: usize> Half<N> {
    fn new(tb: f64) -> Self {
        Self { c: design(tb), x: [V::ZERO; N], y: [V::ZERO; N] }
    }
    /// Both branches at once, each through its half of the all-passes.
    #[inline(always)]
    fn run(&mut self, a: V, b: V) -> (V, V) {
        let mut p = [a, b];
        for i in 0..N {
            let s = &mut p[i & 1];
            let out = (*s - self.y[i]) * self.c[i] + self.x[i];
            self.x[i] = *s;
            self.y[i] = out;
            *s = out;
        }
        (p[0], p[1])
    }
    fn clear(&mut self) {
        self.x = [V::ZERO; N];
        self.y = [V::ZERO; N];
    }
}

/// Up, bend, down, by 1, 2 or 4 depending on the rate of the host.
#[derive(Clone, Copy)]
pub struct Over {
    up: Half<8>,
    up2: Half<4>,
    dn2: Half<4>,
    dn: Half<8>,
    by: usize,
}

impl Over {
    pub fn new(fs: f64) -> Self {
        Self { up: Half::new(0.02), up2: Half::new(0.13), dn2: Half::new(0.13), dn: Half::new(0.02), by: Self::factor(fs) }
    }
    pub fn factor(fs: f64) -> usize {
        if fs < 60_000.0 {
            4
        } else if fs < 120_000.0 {
            2
        } else {
            1
        }
    }
    #[inline(always)]
    pub fn run(&mut self, x: V, mut f: impl FnMut(V) -> V) -> V {
        if self.by == 1 {
            return f(x);
        }
        let (a, b) = self.up.run(x, x);
        let (a, b) = if self.by == 2 {
            (f(a), f(b))
        } else {
            let mut two = |x: V| {
                let (a, b) = self.up2.run(x, x);
                let (a, b) = (f(a), f(b));
                let (a, b) = self.dn2.run(b, a);
                (a + b) * 0.5
            };
            (two(a), two(b))
        };
        let (a, b) = self.dn.run(b, a);
        (a + b) * 0.5
    }
    pub fn clear(&mut self) {
        self.up.clear();
        self.up2.clear();
        self.dn2.clear();
        self.dn.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(x: &[f64], f: f64, fs: f64) -> f64 {
        let n = x.len() as f64;
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in x.iter().enumerate() {
            let w = 0.5 - 0.5 * (2.0 * PI * i as f64 / n).cos();
            let p = 2.0 * PI * f * i as f64 / fs;
            re += w * v * p.cos();
            im += w * v * p.sin();
        }
        20.0 * (4.0 * re.hypot(im) / n).max(1e-15).log10()
    }

    #[test]
    fn it_is_transparent_and_folds_nothing_back() {
        let fs = 48_000.0;
        let run = |f0: f64, bend: fn(V) -> V| -> Vec<f64> {
            let mut o = Over::new(fs);
            (0..24_000).map(|i| o.run(V::all(0.5 * (2.0 * PI * f0 * i as f64 / fs).sin()), bend).0[0]).skip(4_000).collect()
        };
        for f in [100.0, 1_000.0, 10_000.0, 18_000.0] {
            let got = level(&run(f, |x| x), f, fs) + 6.02;
            assert!(got.abs() < 0.05, "{f} Hz passes at {got:.3} dB");
        }
        // The square of 13 kHz sits at 26 kHz, which would come back at 22;
        // its fourth power at 52, back at 4.
        let sq = run(13_000.0, |x| x.map(|v| v * v));
        assert!(level(&sq, 22_000.0, fs) < -45.0, "{:.1}", level(&sq, 22_000.0, fs));
        let four = run(13_000.0, |x| x.map(|v| v * v * v * v));
        assert!(level(&four, 4_000.0, fs) < -75.0, "{:.1}", level(&four, 4_000.0, fs));
    }
}
