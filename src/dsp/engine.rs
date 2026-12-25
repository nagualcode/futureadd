//! One effect at a time, as in the original: which one, how much of it, how to
//! get from one to the next without a click, and when to sleep.

use super::comb::{self, Comb};
use super::harmony::Harmony;
use super::lamp::Lamp;
use super::mover::{self, Mover};
use super::shifter::{self, Shifter};
use super::steps::Steps;
use super::{FULL, Smooth, TICK, lamp, q, steps};
use crate::denormals::NoDenormals;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    #[default]
    Bend,
    Shift,
    Detune,
    Harmony,
    Yawn,
    Spiral,
    Talk,
    Lamp,
    Steps,
    Chance,
}

impl Kind {
    pub const ALL: [Self; 10] = [Self::Bend, Self::Shift, Self::Detune, Self::Harmony, Self::Yawn, Self::Spiral, Self::Talk, Self::Lamp, Self::Steps, Self::Chance];

    pub fn of(i: usize) -> Self {
        Self::ALL[i.min(9)]
    }

    /// The four that write on the tape.
    fn shifts(self) -> bool {
        (self as u8) < 4
    }

    fn combs(self) -> bool {
        (4..7).contains(&(self as u8))
    }
}

/// Where the treadle of Bend goes: semitones with the heel down and with the
/// toe down. `[DUMP]` The last eight are meant to be heard with the dry sound.
pub const BENDS: [(&str, f64, f64); 16] = [
    ("Octave up", 0.0, 12.0),
    ("2 octaves up", 0.0, 24.0),
    ("2nd down", 0.0, -2.0),
    ("2nd down, back", -2.0, 0.0),
    ("4th down", 0.0, -5.0),
    ("Octave down", 0.0, -12.0),
    ("2 octaves down", 0.0, -24.0),
    ("Dive", 0.0, -36.0),
    ("Minor 3rd > 3rd", 3.0, 4.0),
    ("2nd > 3rd", 2.0, 4.0),
    ("3rd > 4th", 4.0, 5.0),
    ("4th > 5th", 5.0, 7.0),
    ("5th > octave", 7.0, 12.0),
    ("Unison > octave up", 0.0, 12.0),
    ("Unison > octave down", 0.0, -12.0),
    ("Octave down > up", -12.0, 12.0),
];

/// Where the controls are. Those without a unit go from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    pub kind: Kind,
    pub on: bool,
    pub bend_pedal: f32,
    pub bend_way: usize,
    pub bend_mix: f32,
    /// Semitones.
    pub shift_by: f32,
    pub shift_mix: f32,
    /// Cents.
    pub detune_by: f32,
    pub detune_level: f32,
    pub harmony_by: usize,
    pub harmony_key: usize,
    pub harmony_scale: usize,
    pub harmony_mix: f32,
    pub yawn_pedal: f32,
    pub yawn_ring: f32,
    pub yawn_size: usize,
    /// Turns a second.
    pub spiral_rate: f32,
    pub spiral_ring: f32,
    pub spiral_size: usize,
    /// "Yeah" instead of "aye".
    pub talk_yeah: bool,
    pub talk_size: usize,
    pub talk_sense: f32,
    pub talk_rise: f32,
    pub talk_fall: f32,
    pub lamp_rate: f32,
    pub lamp_depth: f32,
    pub lamp_vibrato: bool,
    pub lamp_level: f32,
    pub steps_rate: f32,
    pub steps_reach: f32,
    pub chance_rate: f32,
    pub chance_reach: f32,
    pub blend: f32,
    /// dB.
    pub output: f32,
}

/// What the editor draws: all of it read from the running machine.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View {
    pub kind: Kind,
    /// How much of the effect is heard: 0 while one goes and the next comes.
    pub shown: f32,
    pub input: f32,
    pub output: f32,
    pub asleep: bool,
    /// Bend … Harmony: semitones now, how much of the first head is heard, how
    /// many splices so far, the length of the splices in seconds (one or more
    /// periods of the note), and for Harmony the note itself, counted from E.
    pub semitones: f32,
    pub head: f32,
    pub splices: u32,
    pub period: f32,
    pub note: u32,
    /// Yawn, Spiral, Talk: the angle, in turns.
    pub angle: f32,
    pub along: f32,
    pub words: u32,
    /// Lamp.
    pub glow: f32,
    pub clock: f32,
    /// Steps, Chance: where, and how many so far.
    pub place: f32,
    pub steps: u32,
}

/// Time constant of a control on its way. The original takes 6 ms, evenly.
const GLIDE: f64 = 0.004;
/// Seconds from an effect to the bare sound, and back up.
const FADE: f32 = 0.008;
/// Input below this is silence …
const SILENCE: f32 = 1e-5;
/// … and after this long of it, with nothing left to hear, the engine sleeps.
const DOZE: f32 = 0.5;
/// Output below this is nothing left to hear: -110 dB.
const HUSH: f32 = 3e-6;
/// Detune at its loudest. `[DUMP]`
const DOUBLE: f32 = 48.0 / 99.0;
/// Chance is never quite alone. `[DUMP]` No knob of the original changes it.
const CHANCE: f32 = q(0x0ced_e624) as f32;

/// Dry and wet at a setting of the original's mix knobs: both are full in the
/// middle. `[DUMP]`
pub fn balance(mix: f32) -> [f32; 2] {
    [(2.0 - 2.0 * mix).clamp(0.0, 1.0), (2.0 * mix).clamp(0.0, 1.0)]
}

pub struct Engine {
    fs: f32,
    kind: Kind,
    shifter: Shifter,
    harmony: Harmony,
    comb: Comb,
    mover: Mover,
    lamp: Lamp,
    steps: Steps,
    /// The effect is at work, though perhaps not heard.
    running: bool,
    /// 1 the effect, 0 the bare sound.
    fade: f32,
    /// How much of the sound an effect gets that has only just begun: a wave
    /// that starts in its middle is a click, and some of them ring.
    entry: f32,
    /// Gains of the dry and the wet sound, now, and what they change by in a
    /// sample.
    gains: Glide<2>,
    dry: Smooth,
    wet: Smooth,
    /// The first and the second thing that can be moved without a jump:
    /// treadle, ring, depth, reach.
    one: Smooth,
    two: Smooth,
    /// The sample before, for Talk.
    late: f32,
    /// The comb's two gains, and its angle.
    loops: Glide<2>,
    at: Glide<1>,
    turned: f64,
    drift: i64,
    ddrift: i64,
    /// Samples to the next tick.
    left: usize,
    fresh: bool,
    asleep: bool,
    /// Samples slept.
    slept: f64,
    quiet: f32,
    peaks: [f32; 2],
    seen: [f32; 2],
    pub view: View,
}

/// Values that go somewhere in a straight line, a tick long.
#[derive(Clone, Copy)]
struct Glide<const N: usize> {
    now: [f32; N],
    step: [f32; N],
}

impl<const N: usize> Glide<N> {
    fn aim(&mut self, to: [f32; N], jump: bool) {
        for ((now, step), to) in self.now.iter_mut().zip(&mut self.step).zip(to) {
            if jump {
                *now = to;
            }
            *step = (to - *now) / TICK as f32;
        }
    }
    fn go(&mut self, n: usize) {
        for (now, step) in self.now.iter_mut().zip(&self.step) {
            *now += step * n as f32;
        }
    }
}

impl Engine {
    pub fn new(fs: f64) -> Self {
        let ticks = fs / TICK as f64;
        let smooth = |eps: f32| Smooth::new(0.0, GLIDE, ticks, eps);
        Self {
            fs: fs as f32,
            kind: Kind::Bend,
            shifter: Shifter::new(fs),
            harmony: Harmony::new(fs),
            comb: Comb::new(fs),
            mover: Mover::new(fs),
            lamp: Lamp::new(fs),
            steps: Steps::new(fs),
            running: false,
            fade: 0.0,
            entry: 1.0,
            gains: Glide { now: [1.0, 0.0], step: [0.0; 2] },
            dry: smooth(1e-5),
            wet: smooth(1e-5),
            one: smooth(1e-5),
            two: smooth(1e-5),
            late: 0.0,
            loops: Glide { now: [0.0; 2], step: [0.0; 2] },
            at: Glide { now: [0.0], step: [0.0] },
            turned: 0.0,
            drift: 0,
            ddrift: 0,
            left: 0,
            fresh: true,
            // Until something comes in.
            asleep: true,
            slept: 0.0,
            quiet: 0.0,
            peaks: [0.0; 2],
            seen: [0.0; 2],
            view: View::default(),
        }
    }

    pub fn rate(&self) -> f64 {
        self.fs.into()
    }

    pub fn is_asleep(&self) -> bool {
        self.asleep
    }

    /// As new. The same input then gives the same output, to the bit.
    pub fn reset(&mut self) {
        *self = Self::new(self.fs.into());
    }

    /// An effect from its beginning.
    fn start(&mut self, c: &Controls) {
        self.kind = c.kind;
        self.running = c.on;
        self.entry = 0.0;
        self.turned = 0.0;
        match c.kind {
            Kind::Bend | Kind::Shift | Kind::Detune | Kind::Harmony => self.shifter.reset(),
            Kind::Yawn => self.comb.reset(comb::delay_of(c.yawn_size)),
            Kind::Spiral => self.comb.reset(comb::delay_of(c.spiral_size)),
            Kind::Talk => {
                self.comb.reset(comb::delay_of(c.talk_size));
                self.set_mover(c);
                self.mover.reset();
                self.late = 0.0;
            }
            Kind::Lamp => self.lamp.reset(lamp::depth(c.lamp_depth)),
            Kind::Steps | Kind::Chance => self.steps.reset(),
        }
    }

    fn set_mover(&mut self, c: &Controls) {
        self.mover.set(c.talk_sense, c.talk_rise, c.talk_fall, mover::ends(comb::delay_of(c.talk_size), c.talk_yeah));
    }

    /// Every TICK samples: where everything has to be when they are over.
    fn tick(&mut self, c: &Controls) {
        let mut jump = self.fresh;
        let secs = TICK as f32 / self.fs;
        if self.fresh {
            self.start(c);
            // Nothing was heard before this: no need to come in slowly.
            (self.fresh, self.entry) = (false, 1.0);
            self.fade = if c.on { 1.0 } else { 0.0 };
        } else if self.running && c.on && c.kind == self.kind {
            self.fade = (self.fade + secs / FADE).min(1.0);
        } else {
            self.fade = (self.fade - secs / FADE).max(0.0);
            // The last tick of the way down is still to be played.
            if self.fade == 0.0 && self.gains.now[1] == 0.0 {
                self.running = false;
                if c.on || c.kind != self.kind {
                    self.start(c);
                    jump = true;
                }
            }
        }

        let [dry, wet] = match self.kind {
            Kind::Bend => balance(c.bend_mix),
            Kind::Shift => balance(c.shift_mix),
            Kind::Detune => [1.0, DOUBLE * c.detune_level],
            Kind::Harmony => balance(c.harmony_mix),
            Kind::Lamp => [if c.lamp_vibrato { 0.0 } else { 1.0 }, c.lamp_level],
            Kind::Chance => [1.0 - CHANCE, CHANCE],
            _ => [0.0, 1.0],
        };
        let level = 10f32.powf(c.output / 20.0);
        glide(&mut self.dry, level * (1.0 - c.blend + c.blend * dry), jump);
        glide(&mut self.wet, level * c.blend * wet, jump);
        let f = self.fade;
        self.gains.aim([1.0 - f + f * self.dry.now, f * self.wet.now], jump && f == 1.0);
        if !self.running {
            return;
        }

        match self.kind {
            Kind::Bend => {
                glide(&mut self.one, c.bend_pedal, jump);
                let (_, heel, toe) = BENDS[c.bend_way.min(15)];
                let ratio = |semitones: f64| 2f64.powf(semitones / 12.0);
                // The treadle mixes the speeds, not the notes. [DUMP]
                self.go_to(ratio(heel) + (ratio(toe) - ratio(heel)) * f64::from(self.one.now), jump || self.one.settled());
            }
            Kind::Shift => self.go_to(2f64.powf(f64::from(c.shift_by) / 12.0), true),
            Kind::Detune => self.go_to(2f64.powf(f64::from(c.detune_by) / 1200.0), true),
            Kind::Harmony => {
                self.drift = self.harmony.drift(self.shifter.period(), (c.harmony_by, c.harmony_key, c.harmony_scale));
                self.ddrift = 0;
            }
            Kind::Yawn => {
                glide(&mut self.one, c.yawn_pedal, jump);
                self.at.aim([8.0 * (self.one.now - 0.5)], jump);
                self.ring(c.yawn_ring, c.yawn_size, jump);
            }
            Kind::Spiral => self.ring(c.spiral_ring, c.spiral_size, jump),
            Kind::Talk => {
                self.set_mover(c);
                self.comb.ask(comb::delay_of(c.talk_size));
                glide(&mut self.two, if c.talk_yeah { -comb::LOOP } else { comb::LOOP }, jump);
                self.loops.aim([self.two.now, comb::IN], jump);
            }
            Kind::Lamp => {
                glide(&mut self.two, lamp::depth(c.lamp_depth), jump);
                self.lamp.aim(c.lamp_rate, self.two.now);
            }
            Kind::Steps => glide(&mut self.two, steps::reach(c.steps_reach), jump),
            Kind::Chance => glide(&mut self.two, steps::reach(c.chance_reach), jump),
        }
    }

    fn go_to(&mut self, ratio: f64, jump: bool) {
        let to = shifter::drift(ratio);
        self.ddrift = if jump { 0 } else { (to - self.drift) / TICK as i64 };
        if self.ddrift == 0 {
            self.drift = to;
        }
    }

    fn ring(&mut self, intensity: f32, size: usize, jump: bool) {
        glide(&mut self.two, intensity, jump);
        let [ring, into] = comb::gains(self.two.now);
        // These two turn the other way round. [DUMP]
        self.loops.aim([-ring, into], jump);
        self.comb.ask(comb::delay_of(size));
    }

    /// The mono sum goes in, the effect comes out, in place. At most to the
    /// next tick.
    fn effect(&mut self, c: &Controls, w: &mut [f32]) {
        let n = w.len();
        match self.kind {
            Kind::Bend | Kind::Shift | Kind::Detune | Kind::Harmony => {
                self.shifter.run(w, self.drift, self.ddrift, self.kind == Kind::Harmony);
                self.drift += self.ddrift * n as i64;
            }
            Kind::Yawn | Kind::Spiral | Kind::Talk => {
                let mut at = [0.0; TICK];
                match self.kind {
                    Kind::Yawn => {
                        for (i, at) in at[..n].iter_mut().enumerate() {
                            *at = self.at.now[0] + self.at.step[0] * (i + 1) as f32;
                        }
                        self.at.go(n);
                    }
                    Kind::Spiral => {
                        let step = 16.0 * f64::from(c.spiral_rate) / f64::from(self.fs);
                        for at in &mut at[..n] {
                            self.turned += step;
                            if self.turned >= 8.0 {
                                self.turned -= 16.0;
                            }
                            *at = self.turned as f32;
                        }
                    }
                    _ => {
                        for (at, x) in at.iter_mut().zip(w.iter()) {
                            // What it listens to comes a sample late. [DUMP]
                            let (where_, new) = self.mover.run(std::mem::replace(&mut self.late, *x));
                            *at = where_;
                            self.view.words = self.view.words.wrapping_add(u32::from(new));
                        }
                    }
                }
                self.comb.run(w, &at, self.loops.now, self.loops.step);
                self.loops.go(n);
            }
            Kind::Lamp => self.lamp.run(w),
            Kind::Steps => self.steps.run(w, c.steps_rate, self.two.now, false),
            Kind::Chance => self.steps.run(w, c.chance_rate, self.two.now, true),
        }
    }

    pub fn process(&mut self, c: &Controls, left: &mut [f32], right: &mut [f32]) {
        // Without this a mouth that closes in silence costs six times more.
        let _ftz = NoDenormals::new();
        let len = left.len().min(right.len());
        let mut from = 0;
        while from < len {
            if self.asleep {
                // Nothing in, nothing out, and only the clocks go on.
                let heard = |x: &f32| x.abs() >= SILENCE || x.is_nan();
                let n = (from..len).find(|i| heard(&left[*i]) || heard(&right[*i])).unwrap_or(len) - from;
                left[from..from + n].fill(0.0);
                right[from..from + n].fill(0.0);
                self.slept += n as f64;
                from += n;
                if n > 0 && from == len {
                    break;
                }
                self.wake(c);
            }
            if self.left == 0 {
                self.tick(c);
                self.left = TICK;
            }
            let n = self.left.min(len - from);
            self.left -= n;
            self.chunk(c, &mut left[from..from + n], &mut right[from..from + n]);
            from += n;
            if self.left == 0 {
                self.listen();
            }
        }
        self.show();
    }

    fn chunk(&mut self, c: &Controls, left: &mut [f32], right: &mut [f32]) {
        let n = left.len();
        let mut w = [0.0f32; TICK];
        let w = &mut w[..n];
        let mut peak = 0.0f32;
        for ((l, r), w) in left.iter_mut().zip(right.iter_mut()).zip(w.iter_mut()) {
            // One bad number would live in a loop for ever: it enters as silence.
            for x in [&mut *l, &mut *r] {
                *x = if x.is_finite() { x.clamp(-FULL, FULL) } else { 0.0 };
            }
            *w = 0.5 * (*l + *r);
            peak = peak.max(l.abs()).max(r.abs());
        }
        self.peaks[0] = self.peaks[0].max(peak);
        if !(self.running && self.kind.shifts()) {
            self.shifter.record(w);
            if self.entry < 1.0 {
                let step = 1.0 / (FADE * self.fs);
                for x in w.iter_mut() {
                    self.entry = (self.entry + step).min(1.0);
                    *x *= self.entry;
                }
            }
        }
        if self.running {
            self.effect(c, w);
        }
        let Glide { now: [dry, wet], step: [ddry, dwet] } = self.gains;
        let mut peak = 0.0f32;
        for (i, ((l, r), w)) in left.iter_mut().zip(right.iter_mut()).zip(w.iter()).enumerate() {
            let t = (i + 1) as f32;
            let (dry, w) = (dry + ddry * t, (wet + dwet * t) * w);
            *l = dry * *l + w;
            *r = dry * *r + w;
            peak = peak.max(l.abs()).max(r.abs());
        }
        self.gains.go(n);
        if self.left == 0 {
            // Straight lines end where they were meant to, to the bit.
            let f = self.fade;
            self.gains.now = [1.0 - f + f * self.dry.now, f * self.wet.now];
        }
        self.peaks[1] = self.peaks[1].max(peak);
    }

    /// Nothing came in, nothing moves, nothing rings: stop.
    fn listen(&mut self) {
        for (seen, peak) in self.seen.iter_mut().zip(self.peaks) {
            *seen = seen.max(peak);
        }
        let talking = self.running && self.kind == Kind::Talk && self.mover.moving();
        if self.peaks[0] < SILENCE && self.peaks[1] < HUSH && !talking {
            self.quiet += TICK as f32 / self.fs;
            if self.quiet > DOZE {
                self.asleep = true;
                self.slept = 0.0;
            }
        } else {
            self.quiet = 0.0;
        }
        self.peaks = [0.0; 2];
    }

    fn wake(&mut self, c: &Controls) {
        self.asleep = false;
        self.quiet = 0.0;
        self.left = 0;
        if !self.running || c.kind != self.kind || !c.on {
            // Knobs moved in its sleep are where they are when it wakes.
            self.fresh = true;
            return;
        }
        match self.kind {
            Kind::Lamp => self.lamp.skip(c.lamp_rate, self.slept),
            Kind::Spiral => {
                let turned = 16.0 * f64::from(c.spiral_rate) * self.slept / f64::from(self.fs);
                self.turned = (self.turned + 8.0 + turned).rem_euclid(16.0) - 8.0;
            }
            _ => {}
        }
    }

    fn show(&mut self) {
        let v = &mut self.view;
        v.kind = self.kind;
        v.asleep = self.asleep;
        v.shown = if self.running { self.fade } else { 0.0 };
        [v.input, v.output] = if self.asleep { [0.0; 2] } else { self.seen };
        self.seen = [0.0; 2];
        if self.kind.shifts() {
            v.semitones = shifter::semitones(self.drift);
            v.head = self.shifter.head();
            v.splices = self.shifter.splices;
            v.period = self.shifter.period() as f32 / self.fs;
            v.note = self.harmony.heard as u32;
        } else if self.kind.combs() {
            let (c, s) = self.comb.way;
            let sign = if self.loops.now[0] < 0.0 { -1.0 } else { 1.0 };
            v.angle = (sign * s).atan2(sign * c) / std::f32::consts::TAU;
            v.along = self.mover.along();
        } else {
            v.glow = self.lamp.glow;
            v.clock = self.lamp.turn();
            v.place = self.steps.at * self.two.now;
            v.steps = self.steps.taken;
        }
    }
}

fn glide(s: &mut Smooth, to: f32, jump: bool) {
    s.target = to;
    if jump {
        s.jump(to);
    } else {
        s.step();
    }
}
