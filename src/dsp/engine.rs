//! The line, from one side of the wall to the other.

use super::amp::Amp;
use super::cab::Cab;
use super::delay::Echo;
use super::dynamics::{Gate, Squeeze};
use super::filter::{Biquad, Glide, Walk};
use super::motion::Motion;
use super::reverb::Reverb;
use super::stomp::Stomp;
use super::tide::Tide;
use super::v::db;
use super::wah::Wah;
use super::{TICK, V};
use crate::params::Controls;

/// What the engine shows the picture.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shown {
    pub input: f64,
    pub output: f64,
    pub gate: f64,
    pub look: f64,
    pub squeeze: f64,
    pub load: f64,
    pub turn: f64,
    pub echo: f64,
    pub room: f64,
    pub tide: f64,
}

/// The switches of the seven figures that fade in and out.
#[derive(Default)]
struct Ons {
    wah: Glide,
    squeeze: Glide,
    stomp: Glide,
    amp: Glide,
    eq: Glide,
    motion: Glide,
    echo: Glide,
    room: Glide,
}

pub struct Engine {
    fs: f64,
    gate: Gate,
    wah: Wah,
    squeeze: Squeeze,
    stomp: Stomp,
    amp: Amp,
    cab: Cab,
    eq: [Biquad; 3],
    eq_at: Walk<4>,
    motion: Motion,
    echo: Echo,
    room: Reverb,
    tide: Tide,
    on: Ons,
    gain: [Glide; 3],
    width: Glide,
    /// What is playing, as opposed to what is asked for: another box or
    /// another room comes in behind a very short silence.
    kinds: [usize; 8],
    /// The controls as they were when what is playing was asked for.
    held: Option<Controls>,
    dip: f64,
    buf: [V; TICK],
    out: [V; TICK],
    fill: usize,
    asleep: bool,
    quiet: usize,
    ready: bool,
    pub shown: Shown,
}

fn kinds(c: &Controls) -> [usize; 8] {
    [c.wah_type, c.stomp_type, c.amp_type, c.cab_type, c.motion_type, usize::from(c.motion_pre), c.delay_type, c.reverb_type]
}

/// Runs `f` where the switch is up, and across it while it moves.
fn through(buf: &mut [V], on: &mut Glide, want: bool, mut f: impl FnMut(&mut [V])) -> bool {
    on.to(if want { 1.0 } else { 0.0 }, TICK as u32);
    if !want && on.now() == 0.0 {
        return false;
    }
    if want && on.now() == 1.0 {
        f(buf);
        return true;
    }
    let mut dry = [V::ZERO; TICK];
    dry[..buf.len()].copy_from_slice(buf);
    f(buf);
    for (x, d) in buf.iter_mut().zip(dry) {
        *x = d.to(*x, on.next());
    }
    true
}

impl Engine {
    pub fn new(fs: f64) -> Self {
        Self {
            fs,
            gate: Gate::default(),
            wah: Wah::default(),
            squeeze: Squeeze::default(),
            stomp: Stomp::new(fs),
            amp: Amp::new(fs),
            cab: Cab::new(fs),
            eq: Default::default(),
            eq_at: Walk::new(),
            motion: Motion::new(fs),
            echo: Echo::new(fs),
            room: Reverb::new(fs),
            tide: Tide::default(),
            on: Ons::default(),
            gain: Default::default(),
            width: Glide::default(),
            kinds: [0; 8],
            held: None,
            dip: 1.0,
            buf: [V::ZERO; TICK],
            out: [V::ZERO; TICK],
            fill: 0,
            asleep: true,
            quiet: 0,
            ready: false,
            shown: Shown::default(),
        }
    }

    pub fn rate(&self) -> f64 {
        self.fs
    }

    /// Samples between in and out: one tick, so that the size of the host's
    /// blocks changes nothing.
    pub const fn latency() -> u32 {
        TICK as u32
    }

    pub fn clear(&mut self) {
        self.gate.clear();
        self.wah.clear();
        self.squeeze.clear();
        self.stomp.clear();
        self.amp.clear();
        self.cab.clear();
        self.eq.iter_mut().for_each(Biquad::clear);
        self.motion.clear();
        self.echo.clear();
        self.room.clear();
        self.on = Ons::default();
        self.gain = Default::default();
        self.width.land();
        self.eq_at.land();
        self.dip = 1.0;
        self.buf = [V::ZERO; TICK];
        self.out = [V::ZERO; TICK];
        self.fill = 0;
        self.ready = false;
        self.asleep = true;
        self.shown = Shown::default();
    }

    #[inline(always)]
    pub fn step(&mut self, c: &Controls, bpm: f64, x: V) -> V {
        let y = self.out[self.fill];
        self.buf[self.fill] = x;
        self.fill += 1;
        if self.fill == TICK {
            self.fill = 0;
            self.tick(c, bpm);
        }
        y
    }

    fn tick(&mut self, c: &Controls, bpm: f64) {
        let fs = self.fs;
        let mut buf = self.buf;
        let peak = buf.iter().fold(0.0f64, |m, x| m.max(x.peak()));
        self.shown.input = peak.max(self.shown.input * 0.995);
        if self.asleep {
            if peak < 1e-7 {
                self.out = [V::ZERO; TICK];
                self.kinds = kinds(c);
                self.shown.output *= 0.995;
                self.shown.echo *= 0.995;
                self.shown.room *= 0.995;
                self.shown.squeeze *= 0.995;
                self.shown.load *= 0.995;
                return;
            }
            self.asleep = false;
            self.quiet = 0;
        }
        if !self.ready {
            self.ready = true;
            self.kinds = kinds(c);
        }

        // Something of another kind: out in four milliseconds, change, back in.
        let want = kinds(c);
        let step = TICK as f64 / (0.004 * fs);
        let from = self.dip;
        if want != self.kinds {
            self.dip = (self.dip - step).max(0.0);
        } else {
            self.dip = (self.dip + step).min(1.0);
        }
        let [wah, stomp, amp, cab, motion, pre, echo, room] = self.kinds;

        // On the way out, everything stays as it was.
        let mut c = match self.held {
            Some(h) if want != self.kinds => h,
            _ => *c,
        };
        self.held = Some(c);
        let tide = self.tide.go(c.tide_wave, c.tide_rate, TICK, fs) * c.tide_depth;
        self.shown.tide = if c.tide_target == 0 { 0.0 } else { tide };
        let mut swell = 0.0;
        let nudge = |x: &mut f64, by: f64| *x = (*x + by).clamp(0.0, 1.0);
        match c.tide_target {
            1 => nudge(&mut c.wah_pedal, 0.5 * tide),
            2 => nudge(&mut c.amp_gain, 0.35 * tide),
            3 => c.eq_mid += 12.0 * tide,
            4 => nudge(&mut c.motion_depth, 0.5 * tide),
            5 => nudge(&mut c.delay_mix, 0.4 * tide),
            6 => nudge(&mut c.reverb_mix, 0.4 * tide),
            7 => swell = -9.0 * (c.tide_depth - tide),
            _ => {}
        }

        let n = TICK as u32;
        let [g_in, g_amp, g_out] = &mut self.gain;
        g_in.to(db(c.input), n);
        // Coming back, the way in opens slowly too: a memory that has just been
        // emptied would otherwise begin with a step.
        let enter = if self.dip > from { from } else { 1.0 };
        for (i, x) in buf.iter_mut().enumerate() {
            let dip = enter + if self.dip > from { (self.dip - from) * (i + 1) as f64 / TICK as f64 } else { 0.0 };
            *x = *x * (g_in.next() * dip);
        }
        self.gate.run(&mut buf, c.gate_on, c.gate_threshold, c.gate_release, fs);
        let on = &mut self.on;
        through(&mut buf, &mut on.wah, c.wah_on, |b| self.wah.run(b, wah, c.wah_pedal, c.wah_touch, fs));
        if !through(&mut buf, &mut on.squeeze, c.comp_on, |b| self.squeeze.run(b, c.comp_sustain, c.comp_attack, c.comp_tone, c.comp_level, fs)) {
            self.squeeze.listen(&buf);
        }
        through(&mut buf, &mut on.stomp, c.stomp_on, |b| {
            self.stomp.run(b, stomp, c.stomp_gain, c.stomp_tone);
            let g = db(c.stomp_level);
            b.iter_mut().for_each(|x| *x = *x * g);
        });
        let (m, m_on) = (&mut self.motion, &mut on.motion);
        if c.motion_on && m_on.now() == 0.0 {
            m.clear();
        }
        let mut moves = |b: &mut [V]| through(b, m_on, c.motion_on, |b| m.run(b, motion, c.motion_rate, c.motion_depth, c.motion_colour, c.motion_mix));
        if pre == 1 {
            moves(&mut buf);
        }
        if !through(&mut buf, &mut on.amp, c.amp_on, |b| self.amp.run(b, amp, [c.amp_gain, c.amp_bass, c.amp_mid, c.amp_treble, c.amp_presence])) {
            self.amp.load = 0.0;
        }
        g_amp.to(if c.amp_on { db(c.amp_level) } else { 1.0 }, n);
        for x in &mut buf {
            *x = *x * g_amp.next();
        }
        self.cab.run(&mut buf, cab, c.cab_mic);
        through(&mut buf, &mut on.eq, c.eq_on, |b| {
            if self.eq_at.to([c.eq_bass, c.eq_mid, c.eq_mid_freq, c.eq_treble]) {
                let [bass, mid, f, treble] = self.eq_at.x;
                self.eq[0].shelf(140.0, bass, false, fs);
                self.eq[1].peak(f, 0.85, mid, fs);
                self.eq[2].shelf(3_800.0, treble, true, fs);
            }
            let [p, q, r] = &mut self.eq;
            b.iter_mut().for_each(|x| *x = r.run(q.run(p.run(*x))));
        });
        if pre == 0 {
            moves(&mut buf);
        }
        // Off means nothing more goes in; what is in there rings out.
        on.echo.to(if c.delay_on { 1.0 } else { 0.0 }, n);
        if c.delay_on || self.echo.level > 1e-5 {
            self.echo.run(&mut buf, &mut on.echo, echo, c.delay_sync, c.delay_time, bpm, c.delay_feedback, c.delay_tone, c.delay_duck, c.delay_mix);
        }
        on.room.to(if c.reverb_on { 1.0 } else { 0.0 }, n);
        if c.reverb_on || self.room.level > 1e-5 {
            self.room.run(&mut buf, &mut on.room, room, c.reverb_decay, c.reverb_predelay, c.reverb_damp, c.reverb_mix);
        }

        g_out.to(db(c.output + swell), n);
        self.width.to(c.width, n);
        let mut most: f64 = 0.0;
        for (i, x) in buf.iter_mut().enumerate() {
            let w = self.width.next();
            let mid = V::all(x.mid());
            let dip = from + (self.dip - from) * (i + 1) as f64 / TICK as f64;
            let y = (mid + (*x - mid) * w) * (g_out.next() * dip);
            // Straight up to -3, then round: never past full scale by much.
            *x = y.map(|x| {
                let a = x.abs();
                if a < 0.7 { x } else { x.signum() * (0.7 + 0.45 * ((a - 0.7) / 0.45).tanh()) }
            });
            most = most.max(x.peak());
        }
        // Whatever went wrong in there, it stops here.
        if !most.is_finite() || buf.iter().any(|x| !(x.0[0].is_finite() && x.0[1].is_finite())) {
            self.clear();
            return;
        }
        self.out = buf;

        if self.dip == 0.0 {
            // Nobody is listening: change what has to be, empty what was.
            if self.kinds[0] != want[0] {
                self.wah.clear();
            }
            if self.kinds[1] != want[1] {
                self.stomp.clear();
            }
            if self.kinds[2] != want[2] {
                self.amp.clear();
            }
            if self.kinds[3] != want[3] {
                self.cab.clear();
            }
            if self.kinds[4..6] != want[4..6] {
                self.motion.clear();
            }
            if self.kinds[6] != want[6] {
                self.echo.clear();
            }
            if self.kinds[7] != want[7] {
                self.room.clear();
            }
            self.kinds = want;
            // And the rest is simply where it should be.
            self.on = Ons::default();
            self.gain = Default::default();
            self.width.land();
            self.eq_at.land();
            self.squeeze.land();
        }

        if peak < 1e-7 && most < 3e-6 && self.echo.level < 1e-5 {
            self.quiet += TICK;
            if self.quiet as f64 > 0.5 * fs {
                self.clear();
                return;
            }
        } else {
            self.quiet = 0;
        }

        let s = &mut self.shown;
        s.output = most.max(s.output * 0.995);
        s.gate = self.gate.gain;
        s.look = self.wah.look;
        s.squeeze = self.squeeze.reduction;
        s.load = self.amp.load;
        s.turn = self.motion.turn;
        s.echo = self.echo.level;
        s.room = self.room.level;
    }
}
