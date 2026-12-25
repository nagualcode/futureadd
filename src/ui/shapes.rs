//! The controls. None of them is a knob: each is a drawing of what it does.
//! A plank for a foot, a ramp for a time, a line that is or is not reached.

use super::art::{arc, arc_points, bar, fade, leaf, poly, stroke};
use super::{mix, over, text};
use crate::dsp::engine::BENDS;
use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, pos2, vec2};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How {
    /// A foot goes on it.
    Treadle,
    /// Dry and wet.
    Mix,
    /// More of it, more of a disc.
    Disc,
    Rings,
    /// Of a mouth.
    Size,
    /// Times a second, round and round.
    Orbit,
    /// Times a second, in a row.
    Beats,
    Reach,
    Depth,
    Sense,
    Rise,
    Fall,
    /// From minus so much to plus so much.
    Ruler(i32),
    Ladder,
    Keys,
    Chips(&'static [&'static str]),
    Ways,
    /// From one thing to another.
    Cross,
    Loud,
}

impl How {
    /// One goes to where it is touched; the others are pulled.
    pub fn pointed(self) -> bool {
        matches!(self, Self::Ruler(_) | Self::Ladder | Self::Keys | Self::Chips(_) | Self::Ways)
    }
}

pub struct Paint {
    pub hue: Color32,
    pub tile: Color32,
    pub well: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub u: f32,
    pub font: FontId,
    /// Where the clock is, of a thing that turns.
    pub clock: f32,
    /// How loud it is there, 0 … 1.
    pub loud: f32,
    /// Heel and toe of the treadle.
    pub ends: Option<[String; 2]>,
}

fn rect(pt: &Painter, r: Rect, c: Color32) {
    pt.rect_filled(r, CornerRadius::ZERO, c);
}

/// Columns and rows of a choice, never with a hole in the last row: those in
/// which a cell comes nearest to the size it would like.
fn grid(n: usize, r: Rect, (w, h): (f32, f32)) -> (usize, usize) {
    let good = |c: usize| (r.width() / c as f32 / w).min(r.height() / (n / c) as f32 / h);
    let cols = (1..=n).filter(|c| n.is_multiple_of(*c)).max_by(|a, b| good(*a).total_cmp(&good(*b))).unwrap_or(1);
    (cols, n / cols)
}

fn cell_of(n: usize, r: Rect, cell: (f32, f32), i: usize, gap: f32) -> Rect {
    let (cols, rows) = grid(n, r, cell);
    let (w, h) = (r.width() / cols as f32, r.height() / rows as f32);
    Rect::from_min_size(pos2(r.left() + w * (i % cols) as f32, r.top() + h * (i / cols) as f32), vec2(w, h)).shrink(0.5 * gap)
}

/// The size a cell would like to have.
fn cell(how: How) -> (f32, f32) {
    match how {
        How::Ways => (66.0, 30.0),
        How::Chips(c) if c.len() > 2 => (98.0, 23.0),
        _ => (60.0, 40.0),
    }
}

/// What is under the pointer: 0 … 1.
pub fn pointed(how: How, a: Rect, p: Pos2, u: f32) -> Option<f64> {
    let across = f64::from(((p.x - a.left()) / a.width()).clamp(0.0, 1.0));
    match how {
        How::Ruler(n) => {
            let n = f64::from(2 * n);
            let (l, r) = (f64::from(ruler(a, u).0), f64::from(ruler(a, u).1));
            Some((((f64::from(p.x) - l) / (r - l)).clamp(0.0, 1.0) * n).round() / n)
        }
        How::Ladder => Some((across * 14.0).floor().min(13.0) / 13.0),
        How::Keys => {
            let d = p - a.center();
            if d.length() < 0.2 * a.height() {
                return None;
            }
            let turn = (d.y.atan2(d.x) / TAU + 0.25 + 0.5 / 12.0).rem_euclid(1.0);
            Some(f64::from((turn * 12.0).floor().min(11.0)) / 11.0)
        }
        How::Chips(_) | How::Ways => {
            let n = if let How::Chips(c) = how { c.len() } else { BENDS.len() };
            let i = (0..n).find(|i| cell_of(n, a, cell(how), *i, 0.0).contains(p))?;
            Some(i as f64 / (n - 1) as f64)
        }
        _ => None,
    }
}

/// Left and right end of a ruler: its numbers have to fit too.
fn ruler(a: Rect, u: f32) -> (f32, f32) {
    let m = 14.0 * u;
    (a.left() + m, a.right() - m)
}

/// Draws it in `a`, set to `x`.
#[allow(clippy::too_many_lines)]
pub fn draw(pt: &Painter, how: How, a: Rect, x: f32, p: &Paint) {
    let u = p.u;
    let (w, h, c) = (a.width(), a.height(), a.center());
    let thin = (1.6 * u).max(1.0);
    match how {
        How::Treadle => {
            let foot = if p.ends.is_some() { p.font.size + 4.0 * u } else { 0.0 };
            let base = a.bottom() - foot;
            let room = base - a.top();
            let len = 0.5 * w - 0.06 * w;
            let thick = (0.20 * room).min(16.0 * u);
            let steep = ((0.40 * room - 0.5 * thick) / len).atan();
            let c = pos2(c.x, a.top() + 0.52 * room);
            rect(pt, Rect::from_min_max(pos2(a.left(), base - 2.0 * u), pos2(a.right(), base)), p.well);
            // Where it can go.
            for k in [-1.0f32, 1.0] {
                let d = vec2((steep * k).cos(), (steep * k).sin()) * len;
                pt.line_segment([c - d, c + d], Stroke::new(thin, p.well));
            }
            let t = steep * (2.0 * x - 1.0);
            let d = vec2(t.cos(), t.sin()) * len;
            poly(pt, vec![c + vec2(0.0, 0.2 * thick), pos2(c.x + 0.17 * room + 6.0 * u, base), pos2(c.x - 0.17 * room - 6.0 * u, base)], p.dim);
            bar(pt, c - d, c + d, thick, p.hue);
            pt.circle_filled(c, 0.24 * thick, over(p.hue));
            if let Some([heel, toe]) = &p.ends {
                text(pt, pos2(a.left(), a.bottom()), Align2::LEFT_BOTTOM, heel, p.font.clone(), p.dim, 0.5 * w);
                text(pt, pos2(a.right(), a.bottom()), Align2::RIGHT_BOTTOM, toe, p.font.clone(), p.dim, 0.5 * w);
            }
        }
        How::Mix => {
            // Both are full in the middle.
            let (dry, wet) = ((2.0 - 2.0 * x).clamp(0.0, 1.0), (2.0 * x).clamp(0.0, 1.0));
            let s = h.min(0.62 * w) * 0.92;
            let (l, r) = (c - vec2(0.27 * s, 0.0), c + vec2(0.27 * s, 0.0));
            let square = |k: f32| Rect::from_center_size(l, vec2(s, s) * k);
            pt.rect_stroke(square(0.84), CornerRadius::ZERO, Stroke::new(thin, p.well), egui::StrokeKind::Inside);
            pt.circle_stroke(r, 0.48 * s, Stroke::new(thin, p.well));
            if dry > 0.004 {
                rect(pt, square(0.84 * dry.sqrt()), p.text);
            }
            if wet > 0.004 {
                pt.circle_filled(r, 0.48 * s * wet.sqrt(), fade(p.hue, 0.90));
            }
        }
        How::Disc => {
            let r = 0.5 * h.min(w) * 0.96;
            pt.circle_filled(c, r, p.well);
            if x > 0.001 {
                pt.circle_filled(c, r * x.sqrt(), p.hue);
            }
        }
        How::Rings => {
            let r = 0.5 * h.min(w) * 0.96;
            let n = 7;
            let g = r / n as f32;
            for i in 0..n {
                let k = (x * n as f32 - i as f32).clamp(0.0, 1.0);
                let col = mix(p.well, p.hue, k);
                if i == 0 {
                    pt.circle_filled(c, 0.62 * g, col);
                } else {
                    pt.circle_stroke(c, g * (i as f32 + 0.3), Stroke::new(0.52 * g, col));
                }
            }
        }
        How::Size => {
            let half = (0.5 * w).min(1.15 * h) * 0.98;
            let k = 0.24 + 0.76 * x;
            poly(pt, leaf(c, half, 0.48 * h, 0.48 * h), p.well);
            poly(pt, leaf(c, half * k, 0.48 * h * k, 0.48 * h * k), p.hue);
            pt.circle_filled(c, 0.12 * h * k, over(p.hue));
        }
        How::Orbit => {
            let r = 0.5 * h.min(w) * 0.90;
            let tail = 0.04 + 0.86 * x;
            pt.circle_stroke(c, r, Stroke::new(thin, p.well));
            arc(pt, c, r, p.clock - tail, p.clock, 6.0 * u.max(0.7), p.hue);
            pt.circle_filled(arc_points(c, r, p.clock, p.clock)[0], 9.5 * u.max(0.7), p.hue);
            pt.circle_filled(c, 3.0 * u.max(0.7), p.dim);
        }
        How::Beats => {
            // One second, from edge to edge.
            let hz = 1.0 + 9.0 * x;
            rect(pt, Rect::from_min_max(pos2(a.left(), a.bottom() - 2.0 * u), a.max), p.well);
            let each = w / hz;
            for i in 0..10 {
                let x = a.left() + each * i as f32;
                if x < a.right() - 2.0 {
                    let wide = (0.62 * each).min(a.right() - x);
                    rect(pt, Rect::from_min_max(pos2(x, a.top() + 0.10 * h), pos2(x + wide, a.bottom() - 2.0 * u)), if i == 0 { p.hue } else { mix(p.well, p.hue, 0.62) });
                }
            }
        }
        How::Reach => {
            let k = 0.3 + 0.7 * x;
            let n = 9;
            let each = w / n as f32;
            for (i, tall) in [0.10, 0.34, 0.06, 1.0, 0.18, 0.62, 0.08, 0.86, 0.26].into_iter().enumerate() {
                let x0 = a.left() + each * i as f32;
                let col = |y: f32| Rect::from_min_max(pos2(x0 + 0.09 * each, a.bottom() - y * h), pos2(x0 + 0.91 * each, a.bottom()));
                rect(pt, col(tall), p.well);
                rect(pt, col(tall * k), p.hue);
            }
            let y = a.bottom() - k * h;
            pt.line_segment([pos2(a.left(), y), pos2(a.right(), y)], Stroke::new(thin, p.text));
        }
        How::Depth => {
            pt.line_segment([pos2(a.left(), c.y), pos2(a.right(), c.y)], Stroke::new(thin, p.well));
            let half = (0.46 * h - 3.0 * u).max(2.0);
            let line = (0..=80).map(|i| i as f32 / 80.0).map(|t| pos2(a.left() + w * t, c.y - half * x * (TAU * 1.5 * t).sin())).collect();
            stroke(pt, line, 7.0 * u.max(0.7), p.hue);
        }
        How::Sense => {
            // Peaks. Those over the line say the word.
            let line = 1.0 - x;
            let each = w / 5.0;
            for (i, tall) in [0.42, 0.96, 0.22, 0.70, 0.12].into_iter().enumerate() {
                let x0 = a.left() + each * i as f32;
                let said = tall > line;
                poly(pt, vec![pos2(x0 + 0.5 * each, a.bottom() - tall * h), pos2(x0 + 0.97 * each, a.bottom()), pos2(x0 + 0.03 * each, a.bottom())], if said { p.hue } else { p.well });
            }
            let y = a.bottom() - line * h;
            pt.line_segment([pos2(a.left(), y), pos2(a.right(), y)], Stroke::new(thin, p.text));
        }
        How::Rise | How::Fall => {
            let k = 0.05 + 0.95 * x;
            let up = how == How::Rise;
            let tri = |k: f32| {
                let x1 = if up { a.right() - k * w } else { a.left() + k * w };
                let edge = if up { a.right() } else { a.left() };
                vec![pos2(edge, a.top()), pos2(x1, a.bottom()), pos2(edge, a.bottom())]
            };
            poly(pt, tri(1.0), p.well);
            poly(pt, tri(k), p.hue);
        }
        How::Ruler(n) => {
            let (l, r) = ruler(a, u);
            let at = |i: f32| l + (r - l) * (i / (2 * n) as f32);
            let foot = p.font.size + 5.0 * u;
            let base = a.bottom() - foot;
            let room = base - a.top();
            let now = x * (2 * n) as f32;
            let zero = at(n as f32);
            // What it adds, from nothing on.
            let to = at(now);
            rect(pt, Rect::from_min_max(pos2(zero.min(to), base - 0.30 * room), pos2(zero.max(to), base)), p.hue);
            let small = at(1.0) - at(0.0);
            for i in 0..=2 * n {
                let big = (i - n) % 12 == 0;
                if !big && small < 3.6 && i % 2 == 1 {
                    continue;
                }
                let tall = if big { 0.52 } else { 0.24 } * room;
                pt.line_segment([pos2(at(i as f32), base), pos2(at(i as f32), base - tall)], Stroke::new(if big { 2.0 * thin } else { thin }, if big { p.dim } else { mix(p.well, p.dim, 0.6) }));
                if big {
                    text(pt, pos2(at(i as f32), a.bottom()), Align2::CENTER_BOTTOM, &(i - n).to_string().replace('-', "–"), p.font.clone(), p.dim, 40.0 * u);
                }
            }
            let k = (0.24 * room).min(17.0 * u);
            pt.line_segment([pos2(to, base), pos2(to, a.top() + k)], Stroke::new(2.0 * thin, p.text));
            pt.circle_filled(pos2(to, a.top() + k), k, p.hue);
        }
        How::Ladder => {
            let now = (x * 13.0).round() as usize;
            let each = w / 14.0;
            let foot = p.font.size + 4.0 * u;
            let mid = a.top() + 0.5 * (h - foot);
            let room = 0.5 * (h - foot);
            pt.line_segment([pos2(a.left(), mid), pos2(a.right(), mid)], Stroke::new(thin, p.well));
            for i in 0..14 {
                // An octave down … a second down, a second up … an octave up.
                let steps = if i < 7 { i as i32 - 8 } else { i as i32 - 5 };
                let tall = room * (steps.abs() - 1) as f32 / 7.0;
                let x0 = a.left() + each * i as f32;
                let y = if steps < 0 { mid + tall } else { mid - tall };
                let r = Rect::from_two_pos(pos2(x0 + 0.10 * each, mid), pos2(x0 + 0.90 * each, y));
                rect(pt, r, if i == now { p.hue } else { p.well });
                let label = steps.abs().to_string();
                if each >= 0.62 * p.font.size {
                    text(pt, pos2(x0 + 0.5 * each, a.bottom()), Align2::CENTER_BOTTOM, &label, p.font.clone(), if i == now { p.text } else { p.dim }, each + 2.0);
                }
            }
        }
        How::Keys => {
            let now = (x * 11.0).round() as usize;
            let r = 0.5 * h.min(w);
            let deep = 0.40 * r;
            for i in 0..12 {
                let m = i as f32 / 12.0 - 0.25;
                let half = 0.5 / 12.0 - 0.004;
                arc(pt, c, r - 0.5 * deep, m - half, m + half, deep, if i == now { p.hue } else { p.well });
                let at = c + vec2((TAU * m).cos(), (TAU * m).sin()) * (r - 0.5 * deep);
                text(pt, at, Align2::CENTER_CENTER, crate::dsp::harmony::KEYS[i], p.font.clone(), if i == now { over(p.hue) } else { p.text }, 30.0 * u);
            }
        }
        How::Chips(names) => {
            let now = (x * (names.len() - 1) as f32).round() as usize;
            for (i, name) in names.iter().enumerate() {
                let r = cell_of(names.len(), a, cell(how), i, 4.0 * u);
                rect(pt, r, if i == now { p.hue } else { p.well });
                let room = r.width() - 6.0 * u;
                let mut font = FontId::new((0.34 * r.height()).clamp(p.font.size, 1.25 * p.font.size), p.font.family.clone());
                if super::width(pt, name, &font) > room {
                    font.size = p.font.size;
                }
                let name = if super::width(pt, name, &font) > room { name.replace("Harmonic", "Harm.") } else { (*name).to_owned() };
                text(pt, r.center(), Align2::CENTER_CENTER, &name, font, if i == now { over(p.hue) } else { p.text }, r.width() - 2.0);
            }
        }
        How::Ways => {
            let now = (x * 15.0).round() as usize;
            let gap = (4.0 * u).min(0.03 * w);
            let plain = |s: f64| signed(s).replace('+', "");
            let tight = cell_of(16, a, cell(how), 0, gap).width() - 4.0 < super::width(pt, "–12 › 12", &p.font);
            for (i, (_, heel, toe)) in BENDS.iter().enumerate() {
                let r = cell_of(16, a, cell(how), i, gap);
                let on = i == now;
                rect(pt, r, if on { p.hue } else { p.well });
                let ink = if on { over(p.hue) } else { p.text };
                // Behind the numbers, the way from heel to toe.
                let k = |s: f64| r.center().y - (0.38 * r.height()) * (s as f32 / 12.0).clamp(-1.0, 1.0);
                let line = if on { mix(p.hue, ink, 0.30) } else { mix(p.well, p.dim, 0.34) };
                pt.with_clip_rect(r).line_segment([pos2(r.left(), k(*heel)), pos2(r.right(), k(*toe))], Stroke::new(3.0 * u.max(0.7), line));
                let label = if *heel == 0.0 {
                    signed(*toe)
                } else if *heel == -*toe && tight {
                    format!("±{toe}")
                } else {
                    format!("{} › {}", plain(*heel), plain(*toe))
                };
                text(pt, r.center(), Align2::CENTER_CENTER, &label, p.font.clone(), ink, r.width());
            }
        }
        How::Cross => {
            // One goes as the other comes.
            poly(pt, vec![a.left_top(), a.right_top(), a.left_bottom()], p.well);
            poly(pt, vec![a.right_top(), a.right_bottom(), a.left_bottom()], p.hue);
            let at = a.left() + x * w;
            let k = 5.5 * u.max(0.7);
            let split = a.bottom() - x * h;
            let y = (a.top() + a.bottom()) * 0.5;
            let _ = split;
            pt.line_segment([pos2(at, a.top()), pos2(at, a.bottom())], Stroke::new(2.0 * thin, p.tile));
            pt.circle_filled(pos2(at, y), k + 2.0 * u, p.tile);
            pt.circle_filled(pos2(at, y), k, p.text);
        }
        How::Loud => {
            let tri = |k: f32| vec![pos2(a.left(), a.bottom()), pos2(a.left() + k * w, a.bottom()), pos2(a.left() + k * w, a.bottom() - k * h)];
            poly(pt, tri(1.0), p.well);
            if x > 0.004 {
                poly(pt, tri(x), p.hue);
            }
            // What comes out, along the bottom.
            if p.loud > 0.0 {
                let y = a.bottom() + 4.0 * u;
                rect(pt, Rect::from_min_max(pos2(a.left(), y - 1.5 * u.max(0.8)), pos2(a.left() + p.loud.min(1.0) * w, y + 1.5 * u.max(0.8))), p.text);
            }
        }
    }
}

/// With a real minus and a plus.
pub fn signed(s: f64) -> String {
    if s < 0.0 {
        format!("–{:.0}", -s)
    } else if s > 0.0 {
        format!("+{s:.0}")
    } else {
        "0".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_gets_what_one_points_at() {
        let a = Rect::from_min_size(pos2(10.0, 20.0), vec2(280.0, 120.0));
        for i in 0..16 {
            let p = cell_of(16, a, cell(How::Ways), i, 4.0).center();
            assert_eq!(pointed(How::Ways, a, p, 1.0).map(|x| (x * 15.0).round() as usize), Some(i));
        }
        for i in 0..14 {
            let p = pos2(a.left() + 20.0 * (i as f32 + 0.5), 60.0);
            assert_eq!(pointed(How::Ladder, a, p, 1.0).map(|x| (x * 13.0).round() as usize), Some(i));
        }
        for i in 0..12 {
            let t = TAU * (i as f32 / 12.0 - 0.25);
            let p = a.center() + vec2(t.cos(), t.sin()) * 45.0;
            assert_eq!(pointed(How::Keys, a, p, 1.0).map(|x| (x * 11.0).round() as usize), Some(i));
        }
        assert_eq!(pointed(How::Keys, a, a.center(), 1.0), None);
        let (l, r) = ruler(a, 1.0);
        for i in 0..=48 {
            let p = pos2(l + (r - l) * i as f32 / 48.0 + 0.8, 60.0);
            assert_eq!(pointed(How::Ruler(24), a, p, 1.0).map(|x| (x * 48.0).round() as usize), Some(i));
        }
        assert_eq!(grid(16, a, cell(How::Ways)), (4, 4));
        assert_eq!(grid(6, a, cell(How::Chips(&["a", "b", "c"]))), (2, 3));
    }
}
