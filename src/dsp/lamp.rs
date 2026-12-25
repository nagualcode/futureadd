//! Lamp: four filters around a bulb.
//!
//! The box this comes from has a small lamp in the middle, breathing, and four
//! light cells around it, one in each of four phase shifters whose capacitors
//! are all different. The original does not simulate any of that. It has the
//! brightness of the lamp as a polynomial of its clock, and the coefficients
//! of the four filters as parabolas of the brightness: somebody measured a
//! box, or solved it, and kept the curves.

use super::{FULL, TICK, Warp, q};

// [DUMP] the block of coefficients, in its order.
/// The clock: a triangle, rounded by x(1.5 - 0.5x²). 16 is once round.
const ROUND: f32 = 16.0;
/// Brightness: 0.5 + 0.325 a + 0.175 a⁷, a being the clock times the depth.
const GLOW: [f32; 3] = [q(0x0800_0000) as f32, q(0x0533_3333) as f32, q(0x02cc_cccc) as f32];
/// Three parabolas for each of the four filters: a1, b1, b0, each from the
/// square down. The first two filters are nearly all-passes; all four lose or
/// add a little, as the real ones do.
const FILTERS: [[[u32; 3]; 3]; 4] = [
    [[0xfe1f_e853, 0xff06_c9d9, 0x1001_1230], [0xffde_78b8, 0xffee_9880, 0x0ffe_be57], [0x01be_9064, 0x00e7_cea6, 0xeffd_ac28]],
    [[0xffd8_2947, 0xfff2_4120, 0x0fff_c746], [0xfffd_3634, 0xffff_09b8, 0x0fff_e4ca], [0x0025_0ced, 0x000c_c898, 0xf000_1d85]],
    [[0xffed_3569, 0xfff9_a22f, 0x0fff_e3da], [0xfffe_af49, 0xffff_8dec, 0x0fff_f327], [0x0011_79e0, 0x0005_ebbd, 0xf000_0f4d]],
    [[0xfc42_053f, 0xfbfa_2ffd, 0x1017_be3f], [0xffbd_7034, 0xffb8_727e, 0x0ffd_66a4], [0x037b_6af4, 0x03be_4281, 0xefe5_a866]],
];

/// Hz at a setting of the speed knob. `[DUMP]` 100 rates, evenly.
pub fn hz(knob: f32) -> f32 {
    0.5 + 6.0 * knob.clamp(0.0, 1.0)
}

/// How far the lamp moves. `[DUMP]` a table of 100: v^0.4
pub fn depth(knob: f32) -> f32 {
    knob.clamp(0.0, 1.0).powf(0.4)
}

type Set = [[f64; 3]; 4];

pub struct Lamp {
    fs: f64,
    warp: Warp,
    clock: f64,
    /// 0 … 1
    pub glow: f32,
    /// b0, b1, a1 of the four, what they change by in a sample, and what that
    /// changes by.
    set: Set,
    step: Set,
    bend: Set,
    /// x', y'
    past: [[f64; 2]; 4],
}

impl Lamp {
    pub fn new(fs: f64) -> Self {
        let mut l = Self { fs, warp: Warp::new(fs), clock: 0.0, glow: 0.5, set: [[0.0; 3]; 4], step: [[0.0; 3]; 4], bend: [[0.0; 3]; 4], past: [[0.0; 2]; 4] };
        l.reset(1.0);
        l
    }

    /// The clock starts, the lamp is off.
    pub fn reset(&mut self, depth: f32) {
        (self.clock, self.past) = (0.0, [[0.0; 2]; 4]);
        self.set = self.filters(depth);
        (self.step, self.bend) = ([[0.0; 3]; 4], [[0.0; 3]; 4]);
    }

    /// Where the clock is, 0 … 1.
    pub fn turn(&self) -> f32 {
        (self.clock / f64::from(ROUND)).rem_euclid(1.0) as f32
    }

    /// Time that passes unheard.
    pub fn skip(&mut self, hz: f32, samples: f64) {
        self.clock = (self.clock + 8.0 + f64::from(ROUND) * f64::from(hz) * samples / self.fs).rem_euclid(f64::from(ROUND)) - 8.0;
    }

    fn filters(&mut self, depth: f32) -> Set {
        let a = (self.clock.abs() * 0.25 - 1.0) as f32;
        let a = a * (1.5 - 0.5 * a * a) * depth;
        self.glow = GLOW[0] + a * (GLOW[1] + GLOW[2] * a.powi(6));
        let c = f64::from(self.glow);
        FILTERS.map(|f| {
            let [a1, b1, b0] = f.map(|p| ((q(p[0]) * c + q(p[1])) * c + q(p[2])).clamp(-1.0, 1.0));
            self.warp.first([b0, b1, a1])
        })
    }

    /// The next TICK samples: the lamp is looked at when half of them and when
    /// all of them are over, and the filters follow the parabola through these
    /// three. It never moves far in that time.
    pub fn aim(&mut self, hz: f32, depth: f32) {
        const N: f64 = TICK as f64;
        self.skip(hz, 0.5 * N);
        let half = self.filters(depth);
        self.skip(hz, 0.5 * N);
        let end = self.filters(depth);
        for f in 0..4 {
            for c in 0..3 {
                let start = self.set[f][c];
                let square = 2.0 * (end[f][c] - 2.0 * half[f][c] + start) / (N * N);
                self.bend[f][c] = 2.0 * square;
                self.step[f][c] = (end[f][c] - start) / N - square * N - square;
            }
        }
    }

    pub fn run(&mut self, x: &mut [f32]) {
        let full = f64::from(FULL);
        for x in x {
            let mut v = f64::from(*x);
            for (((set, step), bend), z) in self.set.iter_mut().zip(&mut self.step).zip(&self.bend).zip(&mut self.past) {
                for ((c, d), dd) in set.iter_mut().zip(step).zip(bend) {
                    *d += dd;
                    *c += *d;
                }
                let y = (set[0] * v + set[1] * z[0] + set[2] * z[1]).clamp(-full, full);
                *z = [v, y];
                v = y;
            }
            *x = v as f32;
        }
    }
}
