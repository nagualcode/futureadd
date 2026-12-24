//! Where everything is, for whatever window there is.

use super::{FIGURES, MIN_TEXT};
use egui::{FontFamily, FontId, Pos2, Rect, pos2, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    Wide,
    Tall,
    /// Along the bottom of a host.
    Strip,
}

/// Centre and radius of each figure, on a wall of the size given.
type Hang = ((f32, f32), [(f32, f32, f32); FIGURES], (f32, f32), (f32, f32));

#[rustfmt::skip]
const WIDE: Hang = ((1180.0, 480.0), [
    (78.0, 262.0, 36.0), (182.0, 158.0, 50.0), (270.0, 336.0, 46.0), (386.0, 172.0, 58.0), (560.0, 244.0, 106.0),
    (744.0, 146.0, 66.0), (790.0, 356.0, 48.0), (896.0, 236.0, 56.0), (1010.0, 124.0, 54.0), (1082.0, 312.0, 74.0), (420.0, 378.0, 42.0),
], (6.0, 318.0), (1174.0, 180.0));
#[rustfmt::skip]
const TALL: Hang = ((640.0, 600.0), [
    (64.0, 150.0, 30.0), (170.0, 98.0, 42.0), (286.0, 158.0, 38.0), (412.0, 106.0, 48.0), (424.0, 306.0, 92.0),
    (214.0, 290.0, 56.0), (78.0, 372.0, 38.0), (166.0, 486.0, 46.0), (328.0, 508.0, 48.0), (532.0, 500.0, 66.0), (566.0, 150.0, 38.0),
], (6.0, 200.0), (634.0, 590.0));
#[rustfmt::skip]
const STRIP: Hang = ((700.0, 374.0), [
    (46.0, 124.0, 24.0), (128.0, 74.0, 34.0), (214.0, 140.0, 30.0), (312.0, 74.0, 38.0), (446.0, 132.0, 72.0),
    (606.0, 78.0, 44.0), (636.0, 216.0, 32.0), (540.0, 292.0, 36.0), (398.0, 292.0, 36.0), (238.0, 280.0, 50.0), (92.0, 268.0, 32.0),
], (5.0, 160.0), (150.0, 366.0));

#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub all: Rect,
    pub form: Form,
    /// Points to a unit of the drawing.
    pub u: f32,
    pub logo: Rect,
    pub preset: Rect,
    pub tools: [Rect; 2],
    pub wall: Rect,
    /// Where the preset says what it is.
    pub words: Rect,
    pub figures: [(Pos2, f32); FIGURES],
    pub enter: Pos2,
    pub leave: Pos2,
    pub panel: Rect,
    pub who: Rect,
    pub picks: Rect,
    pub dials: Rect,
    /// The same, when there is nothing to choose beside them.
    pub wide_dials: Rect,
    pub house: Rect,
    pub rule: bool,
    /// Largest a dial gets, across.
    pub disc: f32,
}

fn at(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w.max(1.0), h.max(1.0)))
}

impl Plan {
    pub fn new(all: Rect) -> Self {
        let (w, h) = (all.width(), all.height());
        let form = if h > 1.12 * w {
            Form::Tall
        } else if w > 2.3 * h {
            Form::Strip
        } else {
            Form::Wide
        };
        let u = match form {
            Form::Wide => (w / 1180.0).min(h / 740.0),
            Form::Tall => (w / 640.0).min(h / 1080.0),
            Form::Strip => (w / 1400.0).min(h / 420.0),
        }
        .clamp(0.35, 2.6);
        // Things people touch and read do not shrink as fast as pictures.
        let v = u.max(0.72);
        let (l, t) = (all.left(), all.top());
        let m = 20.0 * u;
        let tool = 34.0 * v;
        let bar_h = 54.0 * v;
        let tools = |y: f32, right: f32| [at(right - 2.0 * tool, y, tool, bar_h), at(right - tool, y, tool, bar_h)];
        let (logo, preset, tools, wall, hang, panel) = match form {
            Form::Wide => {
                let panel_h = (190.0 * v).min(0.46 * h);
                let mid = (0.34 * w).max(170.0);
                let logo_w = 0.5 * (w - mid) - m;
                (at(l + m, t, logo_w, bar_h), at(all.center().x - 0.5 * mid, t, mid, bar_h), tools(t, all.right() - m), Rect::from_min_max(pos2(l, t), pos2(all.right(), all.bottom() - panel_h)), &WIDE, at(l, all.bottom() - panel_h, w, panel_h))
            }
            Form::Tall => {
                let panel_h = (400.0 * v).min(0.52 * h);
                (at(l + m, t, w - 2.0 * m - 2.2 * tool, bar_h), at(l + m, t + bar_h - 5.0 * v.min(1.0), w - 2.0 * m, 44.0 * v), tools(t, all.right() - m), Rect::from_min_max(pos2(l, t), pos2(all.right(), all.bottom() - panel_h)), &TALL, at(l, all.bottom() - panel_h, w, panel_h))
            }
            Form::Strip => {
                let split = l + 0.5 * w;
                (at(l + m, t, 170.0 * v, bar_h), at(l + m + 176.0 * v, t, (split - l - m - 176.0 * v - 2.4 * tool).max(120.0), bar_h), tools(t, split - 0.5 * m), Rect::from_min_max(all.min, pos2(split, all.bottom())), &STRIP, Rect::from_min_max(pos2(split, t), all.max))
            }
        };
        // The picture keeps its distances sideways and up and down apart,
        // its shapes never: a disc is a disc in any window.
        let ((gw, gh), spots, enter, leave) = *hang;
        let head = match form {
            Form::Wide => 0.0,
            Form::Tall => bar_h + 20.0 * v,
            Form::Strip => 34.0 * v,
        };
        let air = if form == Form::Wide { 26.0 * (v - u) / 0.37 } else { 0.0 };
        let area = Rect::from_min_max(pos2(wall.left(), wall.top() + head + air), wall.max);
        let (sx, sy) = (area.width() / gw, area.height() / gh);
        let s = sx.min(sy).min(1.25 * sx.min(sy));
        let put = |x: f32, y: f32| pos2(area.left() + sx * x, area.top() + sy * y);
        let figures = spots.map(|(x, y, r)| (put(x, y), r * s));
        let words = match form {
            Form::Wide => at(l + m, t + bar_h + 4.0 * u, 215.0 * u, if u > 0.8 { 60.0 * u } else { 1.0 }),
            _ => at(l, t, 1.0, 1.0),
        };
        let pad = 18.0 * u;
        let p = panel.shrink2(vec2(m, pad.min(0.07 * panel.height())));
        let (who, picks, dials, wide_dials, house) = match form {
            Form::Wide => {
                let who = at(p.left(), p.top(), (0.115 * w).max(92.0 * v), p.height());
                let house_w = (0.185 * w).max(118.0);
                let house = at(p.right() - house_w, p.top(), house_w, p.height());
                let left = who.right() + 6.0 * u;
                let room = house.left() - 22.0 * u - left;
                let picks = at(left, p.top(), 0.46 * room, p.height());
                let dials = at(picks.right() + 14.0 * u, p.top(), room - 0.46 * room - 14.0 * u, p.height());
                (who, picks, dials, at(left, p.top(), room, p.height()), house)
            }
            Form::Tall => {
                let who = at(p.left(), p.top(), p.width(), 38.0 * v);
                let rest = p.bottom() - who.bottom() - 8.0 * v;
                let house_w = (0.17 * p.width()).max(64.0);
                let house = at(p.right() - house_w, p.top(), house_w, p.height());
                let left = p.width() - house_w - 18.0 * u;
                let picks = at(p.left(), who.bottom() + 8.0 * v, left, 0.48 * rest);
                let dials = at(p.left(), picks.bottom() + 8.0 * v, left, 0.52 * rest - 8.0 * v);
                (at(who.left(), who.top(), left, who.height()), picks, dials, at(p.left(), who.bottom() + 8.0 * v, left, 0.72 * rest), house)
            }
            Form::Strip => {
                let house_w = (0.13 * p.width()).max(56.0);
                let house = at(p.right() - house_w, p.top(), house_w, p.height());
                let left = p.width() - house_w - 20.0 * u;
                let who = at(p.left(), p.top(), left, 38.0 * v);
                let rest = p.bottom() - who.bottom() - 6.0 * v;
                let picks = at(p.left(), who.bottom() + 6.0 * v, left, 0.5 * rest);
                let dials = at(p.left(), picks.bottom() + 6.0 * v, left, 0.5 * rest - 6.0 * v);
                (who, picks, dials, at(p.left(), who.bottom() + 6.0 * v, left, rest), house)
            }
        };
        Self { all, form, u, logo, preset, tools, wall, words, figures, enter: put(enter.0, enter.1), leave: put(leave.0, leave.1), panel, who, picks, dials, wide_dials, house, rule: true, disc: 78.0 * v }
    }

    pub fn font(&self, size: f32) -> FontId {
        FontId::new((size * self.u).max(MIN_TEXT), FontFamily::Proportional)
    }
    pub fn bold(&self, size: f32) -> FontId {
        FontId::new((size * self.u).max(13.0), FontFamily::Name("name".into()))
    }

    /// Height of a dial's name, and the air over it.
    pub fn label(&self) -> f32 {
        1.4 * (14.0 * self.u).max(MIN_TEXT) + 5.0 * self.u.max(0.7)
    }

    /// As many abreast as makes them largest.
    pub fn dial_cols(&self, area: Rect, n: usize) -> usize {
        let size = |cols: usize| {
            let rows = n.div_ceil(cols) as f32;
            (0.8 * area.width() / cols as f32).min(area.height() / rows - self.label()).min(self.disc)
        };
        (1..=n).rev().max_by(|a, b| size(*a).total_cmp(&(size(*b) + 0.5))).unwrap_or(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub const SIZES: [(f32, f32); 12] = [(1180.0, 740.0), (480.0, 380.0), (600.0, 1000.0), (900.0, 900.0), (1400.0, 420.0), (640.0, 1080.0), (820.0, 1180.0), (640.0, 480.0), (800.0, 600.0), (1920.0, 1080.0), (480.0, 900.0), (1024.0, 640.0)];

    #[test]
    fn everything_is_inside_and_nothing_overlaps() {
        for (w, h) in SIZES {
            let p = Plan::new(Rect::from_min_size(Pos2::ZERO, vec2(w, h)));
            for (n, r) in [("logo", p.logo), ("preset", p.preset), ("light", p.tools[0]), ("hush", p.tools[1]), ("who", p.who), ("picks", p.picks), ("dials", p.dials), ("wide", p.wide_dials), ("house", p.house)] {
                assert!(p.all.expand(0.5).contains_rect(r), "{w}x{h}: {n} {r:?}");
            }
            for (a, b) in [(p.logo, p.preset), (p.preset, p.tools[0]), (p.picks, p.dials), (p.dials, p.house), (p.who, p.picks), (p.wide_dials, p.house)] {
                let o = a.intersect(b);
                assert!(o.width() <= 0.5 || o.height() <= 6.5, "{w}x{h}: {a:?} {b:?}");
            }
            for (i, (c, r)) in p.figures.iter().enumerate() {
                assert!(p.wall.expand(1.0).contains_rect(Rect::from_center_size(*c, vec2(2.0 * r, 2.0 * r))), "{w}x{h}: figure {i} leaves the wall");
                for (d, s) in &p.figures[i + 1..] {
                    assert!(c.distance(*d) > r + s, "{w}x{h}: figure {i} meets another");
                }
            }
        }
    }
}
