//! Ten pictures, one for each effect, and ten small signs of them.
//!
//! What moves in them comes from the machine as it runs: how loud, how far the
//! word has got, how bright the lamp is, where the dice put the filter. What
//! stands still comes from the controls. Nothing moves by itself.

use super::{Scheme, mix};
use crate::dsp::comb;
use crate::dsp::engine::{BENDS, Controls, Kind, View, balance};
use crate::dsp::harmony;
use crate::dsp::steps::highest;
use crate::live::Live;
use egui::epaint::{Mesh, PathShape};
use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

/// Points of the sound that are drawn.
const LINE: usize = 128;
/// Steps that are remembered.
const PAST: usize = 26;

/// What the picture has seen so far.
pub struct Past {
    steps: u32,
    kind: Kind,
    /// Where the filter was put; the first ones are made up.
    places: VecDeque<f32>,
    made_up: usize,
    /// When the last step was, by the window's clock.
    since: f64,
    /// Notes heard, and the second voice of each.
    pub notes: VecDeque<(u8, u8)>,
}

impl Default for Past {
    fn default() -> Self {
        // Before anything is heard: some throws of the machine's own dice.
        let first = [0.02, 0.51, 0.0, 0.12, 0.03, 0.74, 0.01, 0.3, 0.0, 0.05, 0.92, 0.02, 0.17, 0.0, 0.41, 0.01, 0.08, 0.63, 0.0, 0.22, 0.03, 0.35, 0.0, 0.83, 0.06, 0.14];
        Self { steps: 0, kind: Kind::Steps, places: first.into(), made_up: PAST, since: 0.0, notes: VecDeque::new() }
    }
}

impl Past {
    pub fn see(&mut self, v: &View, time: f64) {
        if v.asleep {
            return;
        }
        if v.kind == Kind::Harmony {
            let now = (v.note as u8 % 12, (v.note as i32 + v.semitones.round() as i32).rem_euclid(12) as u8);
            if v.input > 1e-3 && self.notes.back() != Some(&now) {
                self.notes.push_back(now);
                if self.notes.len() > 7 {
                    self.notes.pop_front();
                }
            }
        }
        if matches!(v.kind, Kind::Steps | Kind::Chance) {
            if v.steps != self.steps || v.kind != self.kind {
                (self.steps, self.kind, self.since) = (v.steps, v.kind, time);
                self.places.push_back(v.place);
                if self.places.len() > PAST {
                    self.places.pop_front();
                    self.made_up = self.made_up.saturating_sub(1);
                }
            } else if self.made_up < PAST
                && let Some(last) = self.places.back_mut()
            {
                *last = v.place;
            }
        }
    }

    /// The `back`th place from the last: 1 is as high as they get.
    pub fn place(&self, back: usize, reach: f32) -> Option<f32> {
        let i = self.places.len().checked_sub(back + 1)?;
        let p = if i < self.made_up { self.places[i] * reach } else { self.places[i] / highest(self.kind == Kind::Chance) };
        Some(p.clamp(0.0, 1.0))
    }
}

/// The last moments of the sound, standing still: always begun where it goes
/// up through the middle. Going in, and coming out; -1 … 1, loud or not.
pub struct Sound {
    dry: [f32; LINE],
    wet: [f32; LINE],
}

impl Sound {
    pub fn new(live: &Live, v: &View) -> Self {
        let mut s = Self { dry: [0.0; LINE], wet: [0.0; LINE] };
        if v.asleep || v.input.max(v.output) < 1e-4 {
            return s;
        }
        let mut from = 0;
        let mut steep = 0.0;
        for i in 1..LINE {
            let (a, b) = (live.wave(i - 1)[0], live.wave(i)[0]);
            if a < 0.0 && b >= 0.0 && b - a > steep {
                (from, steep) = (i, b - a);
            }
        }
        let loud = |x: f32| (3.4 * x).tanh();
        for i in 0..LINE {
            // A little off the top: it is a picture and not a measurement.
            let [a, b, c] = [0, 1, 2].map(|k| live.wave((from + i + k).saturating_sub(1)));
            let soft = |k: usize| loud(0.25 * a[k] + 0.5 * b[k] + 0.25 * c[k]);
            (s.dry[i], s.wet[i]) = (soft(0), soft(1));
        }
        s
    }

    /// Between the points a curve.
    fn at(line: &[f32; LINE], t: f32) -> f32 {
        let x = t.clamp(0.0, 1.0) * (LINE - 1) as f32;
        let i = (x as usize).min(LINE - 2);
        let t = x - i as f32;
        let (a, b, c, d) = (line[i.saturating_sub(1)], line[i], line[i + 1], line[(i + 2).min(LINE - 1)]);
        b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
    }
    fn dry(&self, t: f32) -> f32 {
        Self::at(&self.dry, t)
    }
    fn wet(&self, t: f32) -> f32 {
        Self::at(&self.wet, t)
    }
}

pub struct Look<'a> {
    pub c: &'a Controls,
    pub v: &'a View,
    pub sound: &'a Sound,
    pub past: &'a Past,
    pub s: Scheme,
    /// The effect that is drawn is the one that is heard.
    pub live: bool,
    pub time: f64,
    pub u: f32,
    pub font: FontId,
}

// ---------------------------------------------------------------------------
// Small tools
// ---------------------------------------------------------------------------

pub fn fade(c: Color32, a: f32) -> Color32 {
    c.gamma_multiply(a.clamp(0.0, 1.0))
}

pub fn stroke(pt: &Painter, p: Vec<Pos2>, w: f32, c: Color32) {
    pt.add(Shape::line(p, Stroke::new(w, c)));
}

/// A line whose ends are round.
pub fn bar(pt: &Painter, a: Pos2, b: Pos2, w: f32, c: Color32) {
    pt.line_segment([a, b], Stroke::new(w, c));
    pt.circle_filled(a, 0.5 * w, c);
    pt.circle_filled(b, 0.5 * w, c);
}

/// Angles in turns, clockwise from the right.
pub fn arc_points(c: Pos2, r: f32, from: f32, to: f32) -> Vec<Pos2> {
    let n = ((to - from).abs() * (20.0 + 0.9 * r)).ceil().clamp(2.0, 220.0) as usize;
    (0..=n)
        .map(|i| {
            let a = TAU * (from + (to - from) * i as f32 / n as f32);
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect()
}

pub fn arc(pt: &Painter, c: Pos2, r: f32, from: f32, to: f32, w: f32, col: Color32) {
    stroke(pt, arc_points(c, r, from, to), w, col);
}

pub fn poly(pt: &Painter, p: Vec<Pos2>, c: Color32) {
    pt.add(Shape::convex_polygon(p, c, Stroke::NONE));
}

/// A leaf lying on its side: from corner to corner, so high above the middle
/// and so low under it.
pub fn leaf(c: Pos2, half: f32, up: f32, down: f32) -> Vec<Pos2> {
    let n = 40;
    let edge = |i: usize, h: f32| {
        let t = 2.0 * i as f32 / n as f32 - 1.0;
        c + vec2(half * t, h * (1.0 - t * t))
    };
    let mut p: Vec<Pos2> = (0..=n).map(|i| edge(i, -up)).collect();
    p.extend((1..n).rev().map(|i| edge(i, down)));
    p
}

/// What lies between two lines, its edges smooth.
fn ribbon(pt: &Painter, a: Vec<Pos2>, b: Vec<Pos2>, c: Color32) {
    let mut m = Mesh::default();
    for (i, (p, q)) in a.iter().zip(&b).enumerate() {
        m.colored_vertex(*p, c);
        m.colored_vertex(*q, c);
        if i > 0 {
            let k = 2 * i as u32;
            m.add_triangle(k - 2, k - 1, k);
            m.add_triangle(k - 1, k, k + 1);
        }
    }
    pt.add(Shape::mesh(m));
    for edge in [a, b] {
        pt.add(Shape::Path(PathShape::line(edge, Stroke::new(1.0_f32, c))));
    }
}

fn soft(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn rect(pt: &Painter, r: Rect, c: Color32) {
    pt.rect_filled(r, CornerRadius::ZERO, c);
}

/// Points of a smooth line through `p`.
fn spline(p: &[Pos2], each: usize) -> Vec<Pos2> {
    let k = p.len() - 1;
    let n = k * each;
    (0..=n)
        .map(|i| {
            let x = i as f32 / each as f32;
            let s = (x as usize).min(k - 1);
            let t = x - s as f32;
            let g = |j: isize| p[(s as isize + j).clamp(0, k as isize) as usize].to_vec2();
            let (a, b, c, d) = (g(-1), g(0), g(1), g(2));
            let v = b + (c - a) * (0.5 * t) + (a * 2.0 - b * 5.0 + c * 4.0 - d) * (0.5 * t * t) + (b * 3.0 - a - c * 3.0 + d) * (0.5 * t * t * t);
            v.to_pos2()
        })
        .collect()
}

/// A curve, moved to its side by so much: `by` is asked at even distances
/// along it, 0 … 1.
fn along(base: &[Pos2], by: impl Fn(f32) -> f32) -> Vec<Pos2> {
    let whole: f32 = base.windows(2).map(|w| w[0].distance(w[1])).sum();
    let n = base.len();
    let mut went = 0.0;
    (0..n)
        .map(|i| {
            if i > 0 {
                went += base[i].distance(base[i - 1]);
            }
            let d = (base[(i + 1).min(n - 1)] - base[i.saturating_sub(1)]).normalized();
            base[i] + vec2(-d.y, d.x) * by(went / whole)
        })
        .collect()
}

// ---------------------------------------------------------------------------
// The pictures
// ---------------------------------------------------------------------------

/// Semitones that the first three add, where their controls are.
pub fn semitones(c: &Controls) -> f32 {
    match c.kind {
        Kind::Bend => {
            let (_, a, b) = BENDS[c.bend_way.min(15)];
            let r = |s: f64| 2f64.powf(s / 12.0);
            (12.0 * (r(a) + (r(b) - r(a)) * f64::from(c.bend_pedal)).log2()) as f32
        }
        Kind::Shift => c.shift_by,
        Kind::Detune => c.detune_by / 100.0,
        _ => 0.0,
    }
}

pub fn picture(pt: &Painter, r: Rect, l: &Look) {
    match l.c.kind {
        Kind::Bend => bend(pt, r, l),
        Kind::Shift => shift(pt, r, l),
        Kind::Detune => detune(pt, r, l),
        Kind::Harmony => circle(pt, r, l),
        Kind::Yawn => yawn(pt, r, l),
        Kind::Spiral => spiral(pt, r, l),
        Kind::Talk => talk(pt, r, l),
        Kind::Lamp => lamp(pt, r, l),
        Kind::Steps => steps(pt, r, l),
        Kind::Chance => chance(pt, r, l),
    }
}

/// How loud, 0 … 1, for things that swell.
fn swell(x: f32) -> f32 {
    ((20.0 * x.max(1e-5).log10() + 48.0) / 48.0).clamp(0.0, 1.0)
}

/// A bundle of lines that is bent: up and closer, or down and further apart.
fn bend(pt: &Painter, r: Rect, l: &Look) {
    let (w, h, s) = (r.width(), r.height(), &l.s);
    let st = semitones(l.c);
    let a = 1.1 * (st / 13.0).tanh();
    let apart = 2f32.powf(-st / 22.0);
    let d = 0.092 * h;
    let (dry, wet) = (balance(l.c.bend_mix)[0], balance(l.c.bend_mix)[1]);
    let x0 = r.left() + (0.40 - 0.10 * a.abs()) * w;
    let y0 = r.center().y + 0.21 * h * a;
    let len = 0.30 * w;
    // What is left of the dry sound goes straight on.
    if dry > 0.02 {
        for i in -3..=3 {
            let y = y0 + i as f32 * d;
            let line = (0..=140)
                .map(|k| {
                    let t = k as f32 / 140.0;
                    pos2(x0 + t * (r.right() - x0), y - 0.55 * d * l.sound.dry(0.3 + 0.7 * t) * dry)
                })
                .collect();
            stroke(pt, line, (1.8 * l.u).max(1.2), fade(s.line, 0.75 * dry));
        }
    }
    // The middle of the bundle, walked from the left edge to wherever it leaves.
    let ds = (5.0 * l.u).max(3.0);
    let (mut at, mut went) = (pos2(r.left() - 0.02 * w, y0), 0.0f32);
    let mut way: Vec<(Pos2, Vec2, f32)> = Vec::new();
    let out = r.expand(0.9 * h);
    while out.contains(at) && way.len() < 900 {
        let t = soft((at.x.min(x0) - x0) / len + (went - (x0 - r.left())).max(0.0) / len);
        let angle = -a * t;
        let dir = vec2(angle.cos(), angle.sin());
        let k = (went / (1.15 * w)).min(1.0);
        let x = l.sound.dry(k) + (l.sound.wet(k) - l.sound.dry(k)) * t;
        let wide = 1.0 + (apart - 1.0) * t;
        let n = vec2(-dir.y, dir.x);
        way.push((at - n * (0.8 * d * wide * x), n * (d * wide), t));
        at += dir * ds;
        went += ds;
    }
    let thick = 0.29 * (0.35 + 0.65 * wet);
    for i in -3i32..=3 {
        let col = match i {
            0 => s.c,
            -2 | 2 => s.b,
            _ => s.a,
        };
        let side = |k: f32| {
            way.iter()
                .map(|(p, n, t)| {
                    let half = 0.29 + (thick - 0.29) * t;
                    *p + *n * (i as f32 + k * half)
                })
                .collect::<Vec<_>>()
        };
        ribbon(pt, side(-1.0), side(1.0), col);
    }
}

/// So many stairs, up or down, with one of you on either floor.
fn shift(pt: &Painter, r: Rect, l: &Look) {
    let (w, h, s) = (r.width(), r.height(), &l.s);
    let st = l.c.shift_by.round() as i32;
    let n = st.unsigned_abs() as usize;
    let rise = st.signum() as f32 * h * (0.10 + 0.44 * n as f32 / 24.0) * f32::from(n > 0);
    let floor = r.center().y + 0.19 * h;
    let (yl, yr) = (floor + 0.5 * rise, floor - 0.5 * rise);
    let (xa, xb) = (r.left() + 0.31 * w, r.right() - 0.31 * w);
    let tone = |t: f32| mix(s.a, s.b, t);
    // Floors and stairs, each to the bottom.
    let mut from = r.left();
    for i in 0..=n + 1 {
        let (to, t) = if i == 0 {
            (xa, 0.0)
        } else if i == n + 1 {
            (r.right(), 1.0)
        } else {
            (xa + (xb - xa) * i as f32 / n as f32, i as f32 / (n + 1) as f32)
        };
        let y = yl + (yr - yl) * t;
        rect(pt, Rect::from_min_max(pos2(from, y), pos2(to, r.bottom())), tone(t));
        from = to;
    }
    let [dry, wet] = balance(l.c.shift_mix);
    let big = (0.17 * h).min(0.12 * w);
    let size = |gain: f32, x: f32| big * gain.max(0.03).sqrt() * (0.9 + 0.2 * swell(x));
    let (ra, rb) = (size(dry, l.v.input * f32::from(l.live)), size(wet, l.v.output * f32::from(l.live)));
    let (ca, cb) = (pos2(r.left() + 0.155 * w, yl - ra), pos2(r.right() - 0.155 * w, yr - rb));
    // The way from one to the other, over the stairs.
    let top = ca.y.min(cb.y) - 0.24 * h;
    let line = (0..=200)
        .map(|i| {
            let t = i as f32 / 200.0;
            let x = ca.x + (cb.x - ca.x) * t;
            let y = (1.0 - t).powi(2) * ca.y + 2.0 * t * (1.0 - t) * (2.0 * top - 0.5 * (ca.y + cb.y)) + t * t * cb.y;
            pos2(x, y - 0.075 * h * (l.sound.dry(t) * (1.0 - soft(t)) + l.sound.wet(t) * soft(t)) * (PI * t).sin())
        })
        .collect();
    stroke(pt, line, (2.2 * l.u).max(1.3), s.line);
    pt.circle_filled(ca, ra, s.line);
    pt.circle_filled(cb, rb, s.c);
}

/// Two sets of rings that are not quite the same.
fn detune(pt: &Painter, r: Rect, l: &Look) {
    let (w, h, s) = (r.width(), r.height(), &l.s);
    let k = l.c.detune_by / 24.0;
    let g = 0.046 * h.min(0.7 * w);
    let off = vec2(0.17 * h * k, 0.0);
    let n = (0.62 * w.hypot(h) / g) as usize;
    let level = l.c.detune_level;
    for (c, scale, col, wave, thick) in [(r.center() - off, 1.0, s.a, &l.sound.dry, 0.40), (r.center() + off, 1.0 + 0.05 * k, s.b, &l.sound.wet, 0.08 + 0.32 * level)] {
        for i in 1..=n {
            // The sound runs outwards.
            let x = Sound::at(wave, i as f32 / n as f32);
            pt.circle_stroke(c, g * scale * (i as f32 - 0.5) + 0.42 * g * x, Stroke::new((g * thick).max(0.7), col));
        }
        pt.circle_filled(c, 0.12 * g, col);
    }
}

/// Twelve notes, and which goes with which.
fn circle(pt: &Painter, r: Rect, l: &Look) {
    let (w, h, s) = (r.width(), r.height(), &l.s);
    let big = (0.355 * h).min(0.27 * w);
    let c = r.center();
    let place = |note: usize, k: f32| {
        let a = TAU * (note as f32 / 12.0 - 0.25);
        c + vec2(a.cos(), a.sin()) * (big * k)
    };
    let voices = harmony::voices(l.c.harmony_by, l.c.harmony_key, l.c.harmony_scale);
    let other = |note: usize| (note as i32 + i32::from(voices[note])).rem_euclid(12) as usize;
    let scale = SCALE[l.c.harmony_scale.min(5)];
    let inside = |note: usize| scale >> ((note + 12 - l.c.harmony_key % 12) % 12) & 1 == 1;
    pt.circle_filled(c, 1.32 * big, s.shade);
    for n in 0..12 {
        if inside(n) && other(n) != n {
            pt.line_segment([place(n, 1.0), place(other(n), 1.0)], Stroke::new((1.4 * l.u).max(1.0), fade(s.b, 0.8)));
        }
    }
    let heard = l.live && !l.v.asleep && l.v.input > 1e-3;
    let last = l.past.notes.len();
    for (i, (a, b)) in l.past.notes.iter().enumerate() {
        if l.live && a != b {
            let age = (last - 1 - i) as f32;
            let k = if age == 0.0 && heard { 1.0 } else { 0.5 * 0.7f32.powf(age) };
            pt.line_segment([place(*a as usize, 1.0), place(*b as usize, 1.0)], Stroke::new((9.0 * l.u).max(4.0) * k, fade(s.c, k)));
        }
    }
    let now = l.past.notes.back().filter(|_| l.live).map(|(a, b)| (*a as usize, *b as usize));
    // In from the left, out to the right.
    if let Some((a, b)) = now.filter(|_| heard) {
        for (edge, note, dry) in [(r.left(), a, true), (r.right(), b, false)] {
            // Straight out of the circle first, then to the side.
            let (p0, p1, p2, p3) = (place(note, 1.0), place(note, 1.75), pos2(0.45 * edge + 0.55 * c.x, c.y), pos2(edge, c.y));
            let n = 160;
            let base: Vec<Pos2> = (0..=n)
                .map(|i| {
                    let t = i as f32 / n as f32;
                    let q = 1.0 - t;
                    (p0.to_vec2() * (q * q * q) + p1.to_vec2() * (3.0 * q * q * t) + p2.to_vec2() * (3.0 * q * t * t) + p3.to_vec2() * (t * t * t)).to_pos2()
                })
                .collect();
            let line = along(&base, |t| {
                let x = if dry { l.sound.dry(1.0 - t) } else { l.sound.wet(t) };
                0.045 * h * x * (PI * t.min(0.5)).sin()
            });
            stroke(pt, line, (2.0 * l.u).max(1.2), if dry { s.line } else { s.c });
        }
    }
    for n in 0..12 {
        let (is_a, is_b) = (heard && now.is_some_and(|(a, _)| a == n), heard && now.is_some_and(|(_, b)| b == n));
        let p = place(n, 1.0);
        let size = big
            * if is_a || is_b {
                0.115 + 0.04 * swell(l.v.input)
            } else if inside(n) {
                0.066
            } else {
                0.026
            };
        let size = if is_a || is_b { size.max(0.95 * l.font.size) } else { size };
        let col = if is_b {
            s.c
        } else if is_a || inside(n) {
            s.a
        } else {
            s.b
        };
        pt.circle_filled(p, size, col);
        if is_a || is_b {
            super::text(pt, p, Align2::CENTER_CENTER, harmony::KEYS[n], FontId::new(1.12 * l.font.size, l.font.family.clone()), super::over(col), 40.0 * l.u.max(0.7));
            continue;
        }
        let far = 1.0 + (0.17 * big + 0.62 * l.font.size) / big;
        super::text(pt, place(n, far), Align2::CENTER_CENTER, harmony::KEYS[n], l.font.clone(), if inside(n) { s.a } else { fade(s.a, 0.55) }, 40.0 * l.u.max(0.7));
    }
}

/// Which of the twelve from the key note up belong to a scale, the key note
/// being the lowest bit.
const SCALE: [u16; 6] = [0b1010_1011_0101, 0b0101_1010_1101, 0b0110_1010_1101, 0b0110_1011_0101, 0b1010_1101_0101, 0b1001_1010_1101];

/// A mouth, or an eye. Inside, the two resonances.
fn yawn(pt: &Painter, r: Rect, l: &Look) {
    let (w, h, s) = (r.width(), r.height(), &l.s);
    let c = r.center();
    let p = l.c.yawn_pedal;
    let half = (0.435 * w).min(1.02 * h);
    let open = h * (0.07 + 0.36 * p);
    let lip = 0.055 * h + 0.02 * h * l.c.yawn_ring;
    poly(pt, leaf(c, half + 1.6 * lip, open + lip, open + lip), s.a);
    poly(pt, leaf(c, half, open, open), s.b);
    // Lines from corner to corner, as many as it rings.
    let n = 1 + (6.0 * l.c.yawn_ring).round() as i32;
    for i in -n..=n {
        let t = i as f32 / (n + 1) as f32;
        let bulge = open * t;
        let line = (0..=128)
            .map(|k| {
                let x = 2.0 * k as f32 / 128.0 - 1.0;
                let sway = l.sound.wet(0.5 + 0.5 * x) * 0.55 * open / (n + 1) as f32 * (1.0 - x * x);
                c + vec2(half * x, bulge * (1.0 - x * x) - sway)
            })
            .collect();
        stroke(pt, line, (1.5 * l.u).max(1.0), fade(s.a, 0.85));
    }
    // Apart, together, apart: as they are under the foot now.
    let at = 8.0 * (p - 0.5);
    let (co, si) = comb::turn(at);
    let delay = comb::delay_of(l.c.yawn_size);
    let [f, g] = comb::resonances((-co, -si), delay);
    let part = (g - f).abs() / (f + g);
    let size = (0.030 + 0.075 * (l.c.yawn_size as f32 / 49.0)) * h * (0.92 + 0.16 * swell(l.v.output * f32::from(l.live)));
    for side in [-1.0, 1.0] {
        let x = side * part * 0.62 * half;
        // They stay inside the lips.
        let room = open * (1.0 - (x / half).powi(2));
        pt.circle_filled(c + vec2(x, 0.0), size.min(0.86 * room), if side < 0.0 { s.c } else { mix(s.c, s.ground, 0.25) });
    }
}

/// It turns, and never turns back.
fn spiral(pt: &Painter, r: Rect, l: &Look) {
    let (w, h, s) = (r.width(), r.height(), &l.s);
    let c = r.center();
    let pitch = h * (0.13 + 0.15 * l.c.spiral_size as f32 / 49.0);
    let turns = (0.56 * w.hypot(h) / pitch).min(9.0);
    let n = (turns * 84.0) as usize;
    let now = if l.live { l.v.angle } else { 0.0 };
    for (arm, col, thick) in [(0.0, s.a, 0.10 + 0.13 * l.c.spiral_ring), (0.5, s.c, 0.03 + 0.10 * l.c.spiral_ring)] {
        let side = |k: f32| {
            (0..=n)
                .map(|i| {
                    let t = i as f32 / n as f32 * turns;
                    let x = l.sound.wet(t / turns);
                    let a = TAU * (t + arm + now);
                    let rad = pitch * (t + 0.22 * x + k * thick * (t / 0.8).min(1.0));
                    c + vec2(a.cos(), a.sin()) * rad.max(0.0)
                })
                .collect::<Vec<_>>()
        };
        ribbon(pt, side(-1.0), side(1.0), col);
    }
}

/// The word, and how far it has got.
fn talk(pt: &Painter, r: Rect, l: &Look) {
    let (w, h, s) = (r.width(), r.height(), &l.s);
    let word: &[u8] = if l.c.talk_yeah { b"yeah" } else { b"aye" };
    let n = word.len() as f32;
    let (gap, side) = (0.95, 0.16);
    // Small mouth, small letters.
    let size = (0.62 + 0.38 * l.c.talk_size as f32 / 49.0) * (0.18 * h).min((1.0 - 2.0 * side) * w / (2.0 * n + gap * (n - 1.0)));
    let wide = size * (2.0 * n + gap * (n - 1.0));
    let y = r.center().y;
    let x = |i: f32| r.center().x - 0.5 * wide + size * (1.0 + i * (2.0 + gap));
    let along = if l.live { l.v.along } else { 0.0 } * (n - 1.0);
    let loud = if l.live { swell(l.v.output) } else { 0.0 };
    // The voice, behind the letter that is being said.
    pt.circle_filled(pos2(x(along), y), size * (1.75 + 0.35 * loud), s.c);
    let line = |from: f32, to: f32, dry: bool| {
        let line = (0..=160)
            .map(|i| {
                let t = i as f32 / 160.0;
                let k = if dry { l.sound.dry(t) } else { l.sound.wet(t) };
                pos2(from + (to - from) * t, y - 0.10 * h * k * (PI * t).sin())
            })
            .collect();
        stroke(pt, line, (2.2 * l.u).max(1.3), s.line);
    };
    line(r.left(), x(0.0) - 1.9 * size, true);
    line(x(n - 1.0) + 1.9 * size, r.right(), false);
    for (i, ch) in word.iter().enumerate() {
        let near = (-(i as f32 - along).powi(2) / 0.3).exp();
        letter(pt, *ch, pos2(x(i as f32), y), size, size * (0.20 + 0.30 * near), mix(s.a, s.b, near));
    }
}

/// Letters of circles and straight lines. `r`: half their height.
fn letter(pt: &Painter, ch: u8, c: Pos2, r: f32, w: f32, col: Color32) {
    let p = |x: f32, y: f32| c + vec2(x, y) * r;
    match ch {
        b'a' => {
            pt.circle_stroke(c, r, Stroke::new(w, col));
            bar(pt, p(1.0, -1.0), p(1.0, 1.0), w, col);
        }
        b'e' => {
            bar(pt, p(-1.0, 0.0), p(1.0, 0.0), w, col);
            let a = arc_points(c, r, 0.115, 1.0);
            for end in [a[0], a[a.len() - 1]] {
                pt.circle_filled(end, 0.5 * w, col);
            }
            stroke(pt, a, w, col);
        }
        b'y' => {
            bar(pt, p(-0.95, -1.0), p(0.0, 0.95), w, col);
            bar(pt, p(0.95, -1.0), p(-0.52, 2.05), w, col);
        }
        b'h' => {
            bar(pt, p(-1.0, -2.05), p(-1.0, 1.0), w, col);
            stroke(pt, arc_points(c, r, 0.5, 1.0), w, col);
            bar(pt, p(1.0, 0.0), p(1.0, 1.0), w, col);
        }
        _ => {}
    }
}

/// A bulb, and four cells that look at it.
fn lamp(pt: &Painter, r: Rect, l: &Look) {
    let (w, h, s) = (r.width(), r.height(), &l.s);
    let glow = if l.live { l.v.glow } else { 0.5 };
    let c = r.center() + vec2(0.0, 0.02 * h);
    let unit = h.min(0.62 * w);
    for i in (1..=6).rev() {
        pt.circle_filled(c, unit * (0.13 + 0.068 * i as f32 * (0.25 + 0.75 * glow)), fade(s.a, 0.13 * glow));
    }
    // The nearer the cells, the more they see of it.
    let far = unit * (0.43 - 0.13 * crate::dsp::lamp::depth(l.c.lamp_depth));
    let spots: [Pos2; 4] = std::array::from_fn(|i| {
        let a = TAU * [0.40, 0.58, 0.92, 0.10][i];
        c + vec2(1.35 * a.cos(), a.sin()) * far
    });
    let mut path = vec![pos2(r.left(), c.y + 0.10 * h)];
    path.extend(spots);
    path.push(pos2(r.right(), c.y + 0.10 * h));
    let line = along(&spline(&path, 40), |t| 0.055 * h * (l.sound.dry(t) * (1.0 - t) + l.sound.wet(t) * t));
    stroke(pt, line, (2.2 * l.u).max(1.3), s.line);
    for (i, p) in spots.iter().enumerate() {
        // Four different ones, as in the box.
        let k = unit * [0.050, 0.072, 0.060, 0.086][i];
        rect(pt, Rect::from_center_size(*p, vec2(2.0 * k, 2.0 * k)), mix(s.shade, s.b, 0.25 + 0.75 * glow));
        rect(pt, Rect::from_center_size(*p, vec2(0.9 * k, 0.9 * k)), mix(s.ground, s.a, glow));
    }
    let bulb = unit * 0.13;
    pt.circle_filled(c, bulb, mix(s.shade, s.a, 0.25 + 0.75 * glow));
    if !l.c.lamp_vibrato {
        // The dry sound beside it.
        pt.circle_stroke(c, 1.32 * bulb, Stroke::new((2.0 * l.u).max(1.2), s.c));
    }
}

/// The last two dozen places, newest at the right.
fn steps(pt: &Painter, r: Rect, l: &Look) {
    let (w, h, s) = (r.width(), r.height(), &l.s);
    let n = PAST - 2;
    let each = w / n as f32;
    let reach = crate::dsp::steps::reach(l.c.steps_reach);
    for i in 0..n {
        let Some(p) = l.past.place(n - 1 - i, reach) else { continue };
        let last = i == n - 1;
        let tall = h * (0.05 + 0.86 * p);
        let x = r.left() + each * (i as f32 + 0.5);
        let half = each * if last { 0.42 + 0.08 * swell(l.v.output * f32::from(l.live)) } else { 0.36 };
        let col = if last {
            s.c
        } else if p > 0.42 * reach {
            s.b
        } else {
            s.a
        };
        let b = Rect::from_min_max(pos2(x - half, r.bottom() - tall), pos2(x + half, r.bottom()));
        rect(pt, b, col);
        // Seen from above, a little of the roof.
        rect(pt, Rect::from_min_size(b.min - vec2(0.0, 0.022 * h), vec2(b.width(), 0.010 * h)), fade(col, 0.6));
    }
    // It never goes higher than this.
    let top = r.bottom() - h * (0.05 + 0.86 * reach) - 0.034 * h;
    pt.add(Shape::dashed_line(&[pos2(r.left(), top), pos2(r.right(), top)], Stroke::new((1.4 * l.u).max(1.0), fade(s.line, 0.6)), 7.0 * l.u.max(0.7), 6.0 * l.u.max(0.7)));
}

/// The same dice; the filter slides.
fn chance(pt: &Painter, r: Rect, l: &Look) {
    let (w, h, s) = (r.width(), r.height(), &l.s);
    let n = 15usize;
    let each = 0.80 * w / (n - 2) as f32;
    let reach = crate::dsp::steps::reach(l.c.chance_reach);
    // It walks to the left as the time goes, one place a step.
    let step = f64::from(l.c.chance_rate);
    let gone = if l.live && !l.v.asleep { ((l.time - l.past.since) * step).clamp(0.0, 1.0) as f32 } else { 0.0 };
    let x_now = r.left() + 0.80 * w;
    let points: Vec<Pos2> = (0..n)
        .filter_map(|i| {
            let p = l.past.place(n - 1 - i, reach)?;
            let back = (n - 1 - i) as f32;
            let x = x_now - each * if back == 0.0 { 0.0 } else { back - 1.0 + gone.max(0.12) };
            Some(pos2(x, r.bottom() - h * (0.12 + 0.72 * p)))
        })
        .collect();
    let Some(&now) = points.last() else { return };
    let ground = pos2(r.left(), r.bottom() - 0.12 * h);
    pt.line_segment([ground, pos2(r.right(), ground.y)], Stroke::new((1.4 * l.u).max(1.0), fade(s.line, 0.5)));
    for (i, p) in points.iter().enumerate() {
        pt.line_segment([*p, pos2(p.x, ground.y)], Stroke::new((1.4 * l.u).max(1.0), fade(s.line, 0.5)));
        if i + 1 < points.len() {
            let up = (ground.y - p.y) / h;
            pt.circle_filled(*p, (0.016 + 0.055 * up) * h, if i % 3 == 0 { s.b } else { s.a });
        }
    }
    let loud = swell(l.v.output * f32::from(l.live));
    // What is heard, from the ball on.
    let line = (0..=160)
        .map(|i| {
            let t = i as f32 / 160.0;
            pos2(now.x + (r.right() - now.x) * t, now.y - 0.09 * h * l.sound.wet(t) * (3.0 * t).min(1.0))
        })
        .collect();
    stroke(pt, line, (2.2 * l.u).max(1.3), s.c);
    pt.circle_filled(now, h * (0.055 + 0.03 * loud), s.c);
}

// ---------------------------------------------------------------------------
// The signs
// ---------------------------------------------------------------------------

/// A small one of each, in a square.
pub fn sign(pt: &Painter, r: Rect, k: Kind, col: Color32, dot: Color32) {
    let u = r.width().min(r.height()) / 40.0;
    let c = r.center();
    let p = |x: f32, y: f32| c + vec2(x, y) * u;
    let w = (3.0 * u).max(1.6);
    match k {
        Kind::Bend => {
            for i in -1..=1 {
                let y = i as f32;
                let line = spline(&[p(-17.0, 9.0 + 7.5 * y), p(-6.0, 9.0 + 7.5 * y), p(4.0 + 2.2 * y, 3.0 + 6.4 * y), p(15.0 + 2.6 * y, -11.0 + 4.0 * y)], 8);
                stroke(pt, line, w, if i == 0 { dot } else { col });
            }
        }
        Kind::Shift => {
            for i in 0..4 {
                let x = -16.0 + 8.0 * i as f32;
                rect(pt, Rect::from_min_max(p(x, 8.0 - 7.0 * i as f32), p(x + 8.2, 15.0)), if i == 3 { dot } else { col });
            }
        }
        Kind::Detune => {
            for (x, col) in [(-5.0, col), (5.0, dot)] {
                pt.circle_stroke(p(x, 0.0), 10.5 * u, Stroke::new(w, col));
            }
        }
        Kind::Harmony => {
            let at = |i: f32| {
                let a = TAU * (i / 12.0 - 0.25);
                p(14.0 * a.cos(), 14.0 * a.sin())
            };
            pt.line_segment([at(11.0), at(3.0)], Stroke::new(w, dot));
            for i in [0.0, 2.0, 4.0, 5.0, 7.0, 9.0] {
                pt.circle_filled(at(i), 1.9 * u.max(0.7), col);
            }
            pt.circle_filled(at(11.0), 3.6 * u, col);
            pt.circle_filled(at(3.0), 3.6 * u, dot);
        }
        Kind::Yawn => {
            let mut edge = leaf(c, 17.0 * u, 10.5 * u, 10.5 * u);
            edge.push(edge[0]);
            stroke(pt, edge, w, col);
            for x in [-4.6, 4.6] {
                pt.circle_filled(p(x, 0.0), 3.6 * u, dot);
            }
        }
        Kind::Spiral => {
            let line = (0..=72)
                .map(|i| {
                    let t = i as f32 / 72.0;
                    let a = TAU * 2.4 * t;
                    p(16.0 * t * a.cos(), 16.0 * t * a.sin())
                })
                .collect();
            stroke(pt, line, w, col);
            pt.circle_filled(c, 3.0 * u, dot);
        }
        Kind::Talk => {
            // Of one colour it would be a stain.
            pt.circle_filled(p(-3.0, 2.0), 12.5 * u, if dot == col { fade(dot, 0.28) } else { dot });
            pt.circle_stroke(p(-1.0, 2.0), 8.5 * u, Stroke::new(1.1 * w, col));
            pt.line_segment([p(7.5, -6.5), p(7.5, 11.5)], Stroke::new(1.1 * w, col));
        }
        Kind::Lamp => {
            pt.circle_filled(c, 6.0 * u, dot);
            for (x, y, k) in [(-11.5, 8.0, 3.0), (-11.5, -8.0, 3.8), (11.5, -8.0, 3.3), (11.5, 8.0, 4.4)] {
                rect(pt, Rect::from_center_size(p(x, y), vec2(2.0, 2.0) * (k * u)), col);
            }
        }
        Kind::Steps => {
            for (i, k) in [9.0, 24.0, 5.0, 15.0, 29.0].into_iter().enumerate() {
                let x = -17.0 + 7.0 * i as f32;
                rect(pt, Rect::from_min_max(p(x, 15.0 - k), p(x + 5.4, 15.0)), if i == 4 { dot } else { col });
            }
        }
        Kind::Chance => {
            pt.line_segment([p(-17.0, 14.0), p(17.0, 14.0)], Stroke::new(0.55 * w, col));
            for (x, y, k) in [(-13.0, 9.0, 2.4), (-4.5, -2.0, 3.6), (4.0, 6.0, 2.8), (12.5, -9.0, 4.8)] {
                pt.line_segment([p(x, y), p(x, 14.0)], Stroke::new(0.55 * w, col));
                pt.circle_filled(p(x, y), k * u, if x > 12.0 { dot } else { col });
            }
        }
    }
}
