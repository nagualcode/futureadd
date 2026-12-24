//! What the picture is drawn from: written by the audio thread, read by the
//! editor, no locks.

use crate::dsp::V;
use crate::dsp::engine::Shown;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

pub const POINTS: usize = 512;

pub struct Scope {
    pub shown: [AtomicU32; 10],
    /// The last sixth of a second, going in and coming out.
    dry: Vec<AtomicU32>,
    wet: Vec<AtomicU32>,
    head: AtomicU32,
    /// Bumped to silence everything at once.
    pub hush: AtomicU32,
    pub muted: AtomicBool,
}

impl Default for Scope {
    fn default() -> Self {
        let z = |n: usize| (0..n).map(|_| AtomicU32::new(0)).collect::<Vec<_>>();
        Self { shown: Default::default(), dry: z(POINTS), wet: z(POINTS), head: AtomicU32::new(0), hush: AtomicU32::new(0), muted: AtomicBool::new(false) }
    }
}

impl Scope {
    pub fn put(&self, s: &Shown) {
        for (a, x) in self.shown.iter().zip([s.input, s.output, s.gate, s.look, s.squeeze, s.load, s.turn, s.echo, s.room, s.tide]) {
            a.store((x as f32).to_bits(), Relaxed);
        }
    }
    pub fn get(&self) -> Shown {
        let g = |i: usize| f64::from(f32::from_bits(self.shown[i].load(Relaxed)));
        Shown { input: g(0), output: g(1), gate: g(2), look: g(3), squeeze: g(4), load: g(5), turn: g(6), echo: g(7), room: g(8), tide: g(9) }
    }
    #[inline]
    pub fn draw(&self, dry: V, wet: V) {
        let h = self.head.load(Relaxed);
        let i = h as usize % POINTS;
        self.dry[i].store((dry.mid() as f32).to_bits(), Relaxed);
        self.wet[i].store((wet.mid() as f32).to_bits(), Relaxed);
        self.head.store(h.wrapping_add(1), Relaxed);
    }
    /// Going in and coming out, `i` points from the oldest.
    pub fn wave(&self, i: usize) -> (f32, f32) {
        let k = (self.head.load(Relaxed) as usize + i) % POINTS;
        (f32::from_bits(self.dry[k].load(Relaxed)), f32::from_bits(self.wet[k].load(Relaxed)))
    }
}
