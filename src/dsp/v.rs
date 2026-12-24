//! Left and right side by side: the compiler keeps the pair in one register.

use std::ops::{Add, AddAssign, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(align(16))]
pub struct V(pub [f64; 2]);

impl V {
    pub const ZERO: V = V([0.0; 2]);

    #[inline(always)]
    pub fn all(x: f64) -> V {
        V([x, x])
    }
    #[inline(always)]
    pub fn map(self, f: impl Fn(f64) -> f64) -> V {
        V([f(self.0[0]), f(self.0[1])])
    }
    #[inline(always)]
    pub fn mid(self) -> f64 {
        0.5 * (self.0[0] + self.0[1])
    }
    #[inline(always)]
    pub fn swap(self) -> V {
        V([self.0[1], self.0[0]])
    }
    #[inline(always)]
    pub fn peak(self) -> f64 {
        self.0[0].abs().max(self.0[1].abs())
    }
    /// Each side by its own amount.
    #[inline(always)]
    pub fn by(self, o: V) -> V {
        V([self.0[0] * o.0[0], self.0[1] * o.0[1]])
    }
    /// Towards `o` by `t`.
    #[inline(always)]
    pub fn to(self, o: V, t: f64) -> V {
        self + (o - self) * t
    }
}

macro_rules! op {
    ($t:ident, $f:ident, $o:tt) => {
        impl $t for V {
            type Output = V;
            #[inline(always)]
            fn $f(self, b: V) -> V {
                V([self.0[0] $o b.0[0], self.0[1] $o b.0[1]])
            }
        }
    };
}
op!(Add, add, +);
op!(Sub, sub, -);

impl Mul<f64> for V {
    type Output = V;
    #[inline(always)]
    fn mul(self, k: f64) -> V {
        V([self.0[0] * k, self.0[1] * k])
    }
}
impl Neg for V {
    type Output = V;
    #[inline(always)]
    fn neg(self) -> V {
        self * -1.0
    }
}
impl AddAssign for V {
    #[inline(always)]
    fn add_assign(&mut self, b: V) {
        *self = *self + b;
    }
}

/// tanh, within 2.4 % and exact at both ends: Padé, held at ±3 where it
/// arrives at one with no slope left.
#[inline(always)]
pub fn sat(x: f64) -> f64 {
    let x = x.clamp(-3.0, 3.0);
    let y = x * x;
    x * (27.0 + y) / (27.0 + 9.0 * y)
}

pub fn db(x: f64) -> f64 {
    10f64.powf(0.05 * x)
}
