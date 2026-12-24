//! The figures: points, lines and planes. Each is made of what its machine
//! does, and moves by as much as it is doing it.

use super::{ALL, Page, contrast, mix, sector};
use crate::dsp::engine::Shown;
use crate::params::FutureParamsParamId as P;
use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use std::f32::consts::{PI, TAU};

pub struct Look<'a> {
    pub on: bool,
    pub hot: bool,
    pub shown: &'a Shown,
    pub get: &'a dyn Fn(P) -> f32,
}

/// `c`, unless it would be lost on `back`.
pub fn seen(c: Color32, back: Color32, or: Color32) -> Color32 {
    if contrast(c, back) < 1.7 { or } else { c }
}

/// Fills when the machine is on, draws round the edge when it is not.
struct Pen<'a> {
    pt: &'a Painter,
    on: bool,
    line: Stroke,
    wall: Color32,
}

impl Pen<'_> {
    fn disc(&self, c: Pos2, r: f32, col: Color32) {
        if self.on {
            self.pt.circle_filled(c, r, col);
        } else {
            self.pt.circle(c, r, self.wall, self.line);
        }
    }
    fn poly(&self, v: Vec<Pos2>, col: Color32) {
        self.pt.add(if self.on { Shape::convex_polygon(v, col, Stroke::NONE) } else { Shape::convex_polygon(v, self.wall, self.line) });
    }
    fn block(&self, r: Rect, col: Color32) {
        self.poly(vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()], col);
    }
    /// A stroke with weight; thin when off.
    fn stroke(&self, v: Vec<Pos2>, w: f32, col: Color32) {
        self.pt.add(Shape::line(v, if self.on { Stroke::new(w, col) } else { self.line }));
    }
    /// Between two curves of as many points.
    fn band(&self, a: &[Pos2], b: &[Pos2], col: Color32) {
        if self.on {
            let mut m = Mesh::default();
            for (p, q) in a.iter().zip(b) {
                m.colored_vertex(*p, col);
                m.colored_vertex(*q, col);
            }
            for i in 0..a.len() as u32 - 1 {
                m.add_triangle(2 * i, 2 * i + 1, 2 * i + 2);
                m.add_triangle(2 * i + 1, 2 * i + 2, 2 * i + 3);
            }
            self.pt.add(Shape::mesh(m));
        }
        let mut round = a.to_vec();
        round.extend(b.iter().rev());
        self.pt.add(Shape::closed_line(round, if self.on { Stroke::new(1.0_f32, col) } else { self.line }));
    }
}

fn arc(c: Pos2, r: Vec2, from: f32, to: f32, n: usize) -> Vec<Pos2> {
    (0..=n)
        .map(|i| {
            let a = TAU * (from + (to - from) * i as f32 / n as f32);
            c + vec2(a.cos() * r.x, a.sin() * r.y)
        })
        .collect()
}

/// Behind everything: a few large planes and a few long lines.
pub fn far(pt: &Painter, w: Rect, pg: &Page, u: f32) {
    let (x, y) = (w.width(), w.height());
    let p = |a: f32, b: f32| w.min + vec2(a * x, b * y);
    let s = x.min(1.6 * y);
    pt.circle_filled(p(0.42, 0.62), 0.36 * s, pg.far[0]);
    pt.add(Shape::convex_polygon(vec![p(0.60, -0.02), p(1.02, 0.30), p(0.66, 1.05)], pg.far[1], Stroke::NONE));
    sector(pt, p(0.0, 1.0), 0.42 * s, 0.0, 0.25, pg.far[2]);
    pt.circle_filled(p(0.93, 0.88), 0.11 * s, pg.far[2]);
    let thin = Stroke::new((1.0 * u).max(0.8), mix(pg.wall, pg.ink, 0.30));
    pt.line_segment([p(0.10, 1.0), p(0.36, 0.16)], thin);
    pt.line_segment([p(0.13, 1.0), p(0.38, 0.20)], thin);
    pt.line_segment([p(0.55, 1.0), p(0.86, 0.12)], thin);
    // A short ladder of marks, growing.
    for i in 0..6 {
        let k = i as f32;
        let a = p(0.865, 0.94) + vec2(9.0 * k, 0.0) * u;
        pt.line_segment([a, a - vec2(0.0, 5.0 + 4.0 * k) * u], thin);
    }
}

#[allow(clippy::too_many_lines)]
pub fn draw(pt: &Painter, f: usize, c: Pos2, r: f32, pg: &Page, u: f32, k: &Look) {
    let ink = pg.ink;
    let s = k.shown;
    let pen = Pen { pt, on: k.on, line: Stroke::new((1.6 * u).max(1.1), pg.soft), wall: pg.wall };
    let g = |id: P| (k.get)(id);
    let main = g(ALL[f].main);
    if k.hot {
        pt.circle_filled(c, 1.12 * r, mix(pg.wall, ink, 0.10));
    }
    let hot = |x: f64| (x as f32).clamp(0.0, 1.0);
    match f {
        0 => {
            // Two posts and what waits between them.
            let gap = r * (0.16 + 0.42 * if k.on { hot(s.gate) } else { 1.0 });
            for d in [-1.0, 1.0] {
                pen.block(Rect::from_center_size(c + vec2(d * (gap + 0.2 * r), 0.0), vec2(0.34 * r, 1.9 * r)), ink);
            }
            let y = c.y + 0.8 * r - 1.5 * r * main;
            pen.disc(pos2(c.x, y), 0.2 * r, pg.red);
        }
        1 => {
            // An eye that looks where the filter is.
            let lid = 0.62 + 0.25 * main;
            let mut v = arc(pos2(c.x, c.y + 0.42 * r), vec2(1.08 * r, (0.42 + lid) * r), 0.565, 0.935, 24);
            v.extend(arc(pos2(c.x, c.y - 0.42 * r), vec2(1.08 * r, (0.42 + lid) * r), 0.065, 0.435, 24));
            pen.poly(v, if k.on { mix(pg.wall, Color32::WHITE, 0.7) } else { pg.wall });
            let look = if k.on { s.look as f32 } else { main };
            let e = c + vec2((look.clamp(0.0, 1.0) - 0.5) * 0.9 * r, 0.0);
            pen.disc(e, 0.46 * r, if contrast(pg.blue, pg.wall) < 1.5 { pg.red } else { pg.blue });
            pen.disc(e, 0.2 * r, Color32::from_rgb(20, 19, 24));
            for i in 0..5 {
                let a = TAU * (0.63 + 0.06 * i as f32);
                let d = vec2(a.cos(), a.sin());
                pen.stroke(vec![c + d * (1.02 * r), c + d * (1.28 * r)], 2.4 * u, ink);
            }
        }
        2 => {
            // Something round between two things that are not.
            let p = if k.on { hot(s.squeeze / 24.0) } else { 0.0 }.max(0.35 * main);
            let h = 0.66 * r * (1.0 - 0.55 * p);
            pen.poly(arc(c, vec2(0.66 * r * (1.0 + 0.5 * p), h), 0.0, 1.0, 40), pg.yellow);
            for d in [-1.0, 1.0] {
                let y = c.y + d * h;
                pen.poly(vec![pos2(c.x - 0.5 * r, y), pos2(c.x + 0.5 * r, y), pos2(c.x + 0.95 * r, y + d * 0.3 * r), pos2(c.x - 0.95 * r, y + d * 0.3 * r)], ink);
            }
        }
        3 => {
            // A star with as many points as the box has temper.
            let kind = (g(P::StompType) * 7.0).round() as usize;
            let n = [6, 8, 9, 10, 12, 14, 7, 4][kind];
            let far = r * (0.62 + 0.42 * main) * (1.0 + 0.08 * hot(4.0 * s.input));
            for i in 0..n {
                let a = TAU * (i as f32 / n as f32 + 0.02);
                let d = vec2(a.cos(), a.sin());
                let l = far * if i % 2 == 0 { 1.0 } else { 0.78 };
                pen.stroke(vec![c, c + d * l], 3.2 * u.max(0.6), ink);
                if i % 2 == 0 {
                    pen.disc(c + d * l, 0.085 * r, [ink, pg.blue, pg.yellow][i / 2 % 3]);
                }
            }
            pen.disc(c, 0.3 * r, pg.red);
        }
        4 => {
            // The sun of the thing.
            let beat = 1.0 + 0.05 * hot(s.load * 0.5);
            let q = 0.96 * r * beat;
            pen.disc(c, q, pg.red);
            // How far it is turned up, as a black quarter that grows.
            if k.on {
                super::pie(pt, c, 0.72 * q, 0.02 + 0.96 * main, Color32::from_rgb(20, 19, 24));
            }
            pen.disc(c, 0.42 * q, pg.yellow);
            let kind = (g(P::AmpType) * 11.0).round() as usize;
            // And which one it is, in a mark of its own: rows by columns.
            let (cols, rows) = (kind % 4 + 1, kind / 4 + 1);
            let step = 0.17 * q;
            for i in 0..cols * rows {
                let p = c + vec2(((i % cols) as f32 - 0.5 * (cols - 1) as f32) * step, ((i / cols) as f32 - 0.5 * (rows - 1) as f32) * step);
                pt.circle_filled(p, 0.052 * q, if k.on { Color32::from_rgb(20, 19, 24) } else { pg.soft });
            }
        }
        5 => {
            // Discs in squares: as many as there are speakers.
            let kind = (g(P::CabType) * 11.0).round() as usize;
            let n = [1, 1, 1, 2, 2, 2, 4, 4, 4, 4, 1, 0][kind];
            let (cols, rows) = [(1, 1), (1, 1), (2, 1), (1, 1), (2, 2)][n];
            let side = if n == 0 { 1.5 * r } else { [0.0, 1.5, 0.94, 0.0, 0.86][n] * r };
            let push = 0.06 * hot(2.0 * s.output);
            for i in 0..cols * rows {
                let p = c + vec2(((i % cols) as f32 - 0.5 * (cols - 1) as f32) * side, ((i / cols) as f32 - 0.5 * (rows - 1) as f32) * side);
                let odd = (i + i / cols) % 2 == 1;
                let (box_, cone) = if odd { (ink, pg.yellow) } else { (pg.yellow, ink) };
                pen.block(Rect::from_center_size(p, vec2(side, side)), box_);
                if n == 0 {
                    pen.stroke(vec![p - vec2(0.75 * side, 0.0), p + vec2(0.75 * side, 0.0)], 2.0, ink);
                } else {
                    pen.disc(p, (0.38 + push) * side, cone);
                    // Where the microphone stands.
                    pen.disc(p + vec2(0.28 * side * main, -0.10 * side * main), 0.085 * side, pg.red);
                }
            }
        }
        6 => {
            // Three columns on a line, up for more and down for less.
            for (i, (id, col)) in [(P::EqBass, pg.blue), (P::EqMid, pg.green), (P::EqTreble, pg.yellow)].into_iter().enumerate() {
                let x = c.x + (i as f32 - 1.0) * 0.62 * r;
                let h = (g(id) - 0.5) * 1.7 * r;
                let h = if h.abs() < 0.10 * r { 0.10 * r * if h < 0.0 { -1.0 } else { 1.0 } } else { h };
                pen.block(Rect::from_two_pos(pos2(x - 0.24 * r, c.y), pos2(x + 0.24 * r, c.y - h)), seen(col, pg.wall, pg.red));
                pen.disc(pos2(x, c.y - h), 0.24 * r, seen(col, pg.wall, pg.red));
            }
            pen.stroke(vec![pos2(c.x - 1.05 * r, c.y), pos2(c.x + 1.05 * r, c.y)], 2.6 * u, ink);
        }
        7 => {
            // Three waves, moved along by what moves the sound.
            let turn = s.turn as f32;
            for (i, col) in [ink, seen(pg.blue, pg.wall, pg.yellow), pg.red].into_iter().enumerate() {
                let y = c.y + (i as f32 - 1.0) * 0.55 * r;
                let v = (0..=36).map(|j| {
                    let x = j as f32 / 36.0;
                    pos2(c.x + (x - 0.5) * 2.0 * r, y + (TAU * (1.5 * x - turn + 0.12 * i as f32)).sin() * r * (0.05 + 0.26 * main))
                });
                pen.stroke(v.collect(), 7.0 * u, col);
            }
        }
        8 => {
            // The same thing again, and again, less.
            let fb = g(P::DelayFeedback);
            let ring = 1.0 + 0.10 * hot(3.0 * s.echo);
            let mut x = c.x - 0.52 * r;
            let mut q = 0.5 * r;
            for i in 0..5 {
                let col = [pg.yellow, pg.red, ink, seen(pg.blue, pg.wall, pg.green), pg.yellow][i];
                pen.disc(pos2(x, c.y + 0.10 * r * i as f32), q * if i > 0 { ring } else { 1.0 }, col);
                let next = q * (0.45 + 0.42 * fb);
                x += q + next * 0.55;
                q = next;
                if x > c.x + 1.05 * r || q < 0.03 * r {
                    break;
                }
            }
        }
        9 => {
            // Arches, one inside the other, as deep as the room.
            let depth = g(P::ReverbDecay);
            let n = 2 + (3.99 * depth) as usize;
            let glow = 1.0 + 0.05 * hot(6.0 * s.room);
            let foot = c.y + 0.62 * r;
            let cols = [pg.green, pg.wall, ink, pg.yellow, pg.wall, pg.red, ink];
            for i in 0..n {
                let q = r * glow * (1.06 - i as f32 * 0.88 / n as f32);
                let mut v = arc(pos2(c.x, foot), vec2(0.96 * q, 1.42 * q), 0.5, 1.0, 40);
                v.push(pos2(c.x - 0.96 * q, foot));
                pen.poly(v, cols[i % cols.len()]);
            }
            pen.stroke(vec![pos2(c.x - 1.1 * r, foot), pos2(c.x + 1.1 * r, foot)], 3.0 * u, ink);
        }
        _ => {
            // A moon, and what it does to the water.
            let up = if k.on { s.tide as f32 } else { 0.0 };
            let m = c + vec2(0.0, -0.18 * r - 0.16 * r * up);
            let tilt = 0.09;
            let outer = arc(m, vec2(0.74 * r, 0.74 * r), 0.17 + tilt, 0.83 + tilt, 40);
            let (a, b) = (outer[0], outer[40]);
            // The inner edge: a flatter curve between the same two horns.
            let mid = a.lerp(b, 0.5);
            let half = (a - b).length() * 0.5;
            let across = (a - b) / (2.0 * half);
            let bulge = vec2(across.y, -across.x);
            let inner: Vec<Pos2> = (0..=40)
                .map(|i| {
                    let t = PI * i as f32 / 40.0;
                    mid + across * (half * t.cos()) + bulge * (-0.62 * half * t.sin())
                })
                .collect();
            pen.band(&outer, &inner, seen(pg.blue, pg.wall, pg.yellow));
            let y = c.y + 0.82 * r;
            let v = (0..=24).map(|j| {
                let x = j as f32 / 24.0;
                pos2(c.x + (x - 0.5) * 2.0 * r, y + (TAU * 2.0 * x).sin() * 0.09 * r * (1.0 + up))
            });
            pen.stroke(v.collect(), 3.0 * u, ink);
        }
    }
}
