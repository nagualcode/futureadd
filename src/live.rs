//! What the picture is drawn from: written by the audio thread, read by the
//! editor, no locks.

use crate::dsp::engine::{Kind, View};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

/// Points of the line the picture draws, some three thousand a second.
pub const POINTS: usize = 256;
const CELLS: usize = 17;

pub struct Live {
    view: [AtomicU32; CELLS],
    /// The last twelfth of a second, going in and coming out.
    dry: [AtomicU32; POINTS],
    wet: [AtomicU32; POINTS],
    head: AtomicU32,
    /// Counts what is new in `view`, and how often anybody wrote to it at all.
    mark: AtomicU32,
    beat: AtomicU32,
    pub muted: AtomicBool,
}

impl Default for Live {
    fn default() -> Self {
        let z = || std::array::from_fn(|_| AtomicU32::new(0));
        // Nobody has played anything yet: asleep.
        Self { view: std::array::from_fn(|i| AtomicU32::new(u32::from(i == 1))), dry: z(), wet: z(), head: AtomicU32::new(0), mark: AtomicU32::new(0), beat: AtomicU32::new(0), muted: AtomicBool::new(false) }
    }
}

impl Live {
    pub fn put(&self, v: &View) {
        let f = f32::to_bits;
        let cells: [u32; CELLS] = [v.kind as u32, u32::from(v.asleep), f(v.shown), f(v.input), f(v.output), f(v.semitones), f(v.head), v.splices, f(v.period), v.note, f(v.angle), f(v.along), v.words, f(v.glow), f(v.clock), f(v.place), v.steps];
        let mut new = false;
        for (a, x) in self.view.iter().zip(cells) {
            new |= a.load(Relaxed) != x;
            a.store(x, Relaxed);
        }
        if new {
            self.mark.fetch_add(1, Relaxed);
        }
        self.beat.fetch_add(1, Relaxed);
    }

    /// Another number whenever there is something new to see.
    pub fn mark(&self) -> u32 {
        self.mark.load(Relaxed)
    }

    /// Another number for every block that was played.
    pub fn beat(&self) -> u32 {
        self.beat.load(Relaxed)
    }

    /// The host has stopped asking for sound: what is still in the picture is
    /// not being heard any more. The next block says otherwise by itself.
    pub fn stopped(&self) {
        if self.view[1].swap(1, Relaxed) != 1 {
            self.mark.fetch_add(1, Relaxed);
        }
    }

    pub fn get(&self) -> View {
        let c = |i: usize| self.view[i].load(Relaxed);
        let f = |i: usize| f32::from_bits(c(i));
        View {
            kind: Kind::of(c(0) as usize),
            asleep: c(1) == 1,
            shown: f(2),
            input: f(3),
            output: f(4),
            semitones: f(5),
            head: f(6),
            splices: c(7),
            period: f(8),
            note: c(9),
            angle: f(10),
            along: f(11),
            words: c(12),
            glow: f(13),
            clock: f(14),
            place: f(15),
            steps: c(16),
        }
    }

    #[inline]
    pub fn draw(&self, dry: f32, wet: f32) {
        let h = self.head.load(Relaxed);
        let i = h as usize % POINTS;
        self.dry[i].store(dry.to_bits(), Relaxed);
        self.wet[i].store(wet.to_bits(), Relaxed);
        self.head.store(h.wrapping_add(1), Relaxed);
    }

    /// Going in and coming out, `i` points from the oldest.
    pub fn wave(&self, i: usize) -> [f32; 2] {
        let k = (self.head.load(Relaxed) as usize + i) % POINTS;
        [&self.dry[k], &self.wet[k]].map(|a| f32::from_bits(a.load(Relaxed)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_in_comes_out() {
        let l = Live::default();
        let v = View { kind: Kind::Lamp, asleep: true, shown: 0.5, input: 0.1, output: 0.2, semitones: -7.0, head: 0.3, splices: 9, period: 0.01, note: 4, angle: 0.4, along: 0.6, words: 3, glow: 0.7, clock: 0.8, place: 0.9, steps: 12 };
        l.put(&v);
        assert_eq!(l.get(), v);
        let m = l.mark();
        l.put(&v);
        assert_eq!((l.mark(), l.beat()), (m, 2), "nothing new, nothing to paint");
        l.put(&View { asleep: false, ..v });
        l.stopped();
        assert_eq!((l.mark(), l.get()), (m + 2, v));
        for i in 0..POINTS + 3 {
            l.draw(i as f32, -(i as f32));
        }
        assert_eq!(l.wave(0), [3.0, -3.0]);
        assert_eq!(l.wave(POINTS - 1), [(POINTS + 2) as f32, -((POINTS + 2) as f32)]);
    }
}
