//! Where everything is, for whatever window there is.

use super::MIN_TEXT;
use egui::{FontFamily, FontId, Rect, pos2, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    Wide,
    Tall,
    /// Along the bottom of a host.
    Strip,
}

#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub all: Rect,
    pub form: Form,
    /// Points to a unit of the drawing.
    pub u: f32,
    /// The same for things people touch and read: they do not shrink as fast
    /// as pictures.
    pub v: f32,
    pub logo: Rect,
    pub preset: Rect,
    pub tools: [Rect; 2],
    /// The ten effects. `beside`: their names stand beside their signs.
    pub rail: [Rect; 10],
    pub beside: bool,
    pub stage: Rect,
    pub panel: Rect,
    pub who: Rect,
    /// `who` is a line and not a column.
    pub line: bool,
    pub tiles: Rect,
    pub house: [Rect; 2],
}

fn at(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w.max(1.0), h.max(1.0)))
}

/// `r` cut into `cols` × `rows`, the edges on whole points.
fn cut(r: Rect, cols: usize, rows: usize, i: usize) -> Rect {
    let x = |i: usize| (r.left() + r.width() * i as f32 / cols as f32).round();
    let y = |i: usize| (r.top() + r.height() * i as f32 / rows as f32).round();
    let (c, l) = (i % cols, i / cols);
    Rect::from_min_max(pos2(x(c), y(l)), pos2(x(c + 1), y(l + 1)))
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
            Form::Wide => (w / 1080.0).min(h / 680.0),
            Form::Tall => (w / 640.0).min(h / 1080.0),
            Form::Strip => (w / 1400.0).min(h / 420.0),
        }
        .clamp(0.35, 2.6);
        let v = u.max(0.74);
        let (l, t) = (all.left(), all.top());
        let m = 16.0 * u;
        let tool = 36.0 * v;
        let bar = (50.0 * v).round();
        let gap = 5.0 * v;
        let tools = |y: f32, right: f32| [at(right - 2.0 * tool, y, tool, bar), at(right - tool, y, tool, bar)];
        let mid = (0.34 * w).clamp(170.0, 420.0 * v);
        let logo = at(l + m, t, 0.5 * (w - mid) - m, bar);
        let preset = at(all.center().x - 0.5 * mid, t, mid, bar);
        match form {
            Form::Wide => {
                let rail_w = (146.0 * v).round();
                let rail = at(l, t + bar, rail_w, h - bar);
                let left = rail.right();
                let line = w - rail_w < 760.0 * v;
                let panel_h = ((if line { 214.0 } else { 198.0 } * v).min(0.47 * h)).round();
                let panel = Rect::from_min_max(pos2(left, all.bottom() - panel_h), all.max);
                let stage = Rect::from_min_max(pos2(left, t + bar), pos2(all.right(), panel.top()));
                let p = panel.shrink(gap);
                let house_w = (if line { 84.0 } else { 134.0 } * v).max(0.1 * p.width());
                let house = at(p.right() - house_w, p.top(), house_w, p.height());
                let (who, tiles) = if line {
                    let who = at(p.left(), p.top(), house.left() - gap - p.left(), 32.0 * v);
                    (who, Rect::from_min_max(pos2(p.left(), who.bottom() + gap), pos2(house.left() - gap, p.bottom())))
                } else {
                    let who = at(p.left(), p.top(), 164.0 * v, p.height());
                    (who, Rect::from_min_max(pos2(who.right() + gap, p.top()), pos2(house.left() - gap, p.bottom())))
                };
                Self { all, form, u, v, logo, preset, tools: tools(t, all.right() - 0.5 * m), rail: std::array::from_fn(|i| cut(rail, 1, 10, i)), beside: true, stage, panel, who, line, tiles, house: Self::pile(house, gap) }
            }
            Form::Tall => {
                let logo = at(l + m, t, w - 2.0 * m - 2.2 * tool, bar);
                let preset = at(l + m, t + bar - 4.0 * v, w - 2.0 * m, 42.0 * v);
                let rail = at(l, preset.bottom() + 4.0 * v, w, (78.0 * v).round());
                let panel_h = (414.0 * v).min(0.50 * h).round();
                let panel = Rect::from_min_max(pos2(l, all.bottom() - panel_h), all.max);
                let stage = Rect::from_min_max(pos2(l, rail.bottom().round()), pos2(all.right(), panel.top()));
                let p = panel.shrink(gap + 0.3 * m);
                let who = at(p.left(), p.top(), p.width(), 36.0 * v);
                let foot = at(p.left(), p.bottom() - 82.0 * v, p.width(), 82.0 * v);
                let half = 0.5 * (foot.width() - gap);
                let house = [at(foot.left(), foot.top(), half, foot.height()), at(foot.left() + half + gap, foot.top(), half, foot.height())];
                let tiles = Rect::from_min_max(pos2(p.left(), who.bottom() + gap), pos2(p.right(), foot.top() - gap));
                Self { all, form, u, v, logo, preset, tools: tools(t, all.right() - 0.5 * m), rail: std::array::from_fn(|i| cut(rail, 10, 1, i)), beside: false, stage, panel, who, line: true, tiles, house }
            }
            Form::Strip => {
                let rail = at(l, t + bar, (276.0 * v).min(0.27 * w).round(), h - bar);
                let split = (rail.right() + 0.40 * w).round();
                let stage = Rect::from_min_max(pos2(rail.right(), t + bar), pos2(split, all.bottom()));
                let panel = Rect::from_min_max(pos2(split, t + bar), all.max);
                let p = panel.shrink(gap);
                let house = at(p.right() - 96.0 * v, p.top(), 96.0 * v, p.height());
                let who = at(p.left(), p.top(), house.left() - gap - p.left(), 34.0 * v);
                let tiles = Rect::from_min_max(pos2(p.left(), who.bottom() + gap), pos2(house.left() - gap, p.bottom()));
                // Two columns, read downwards.
                let rail: [Rect; 10] = std::array::from_fn(|i| cut(rail, 2, 5, (i % 5) * 2 + i / 5));
                Self { all, form, u, v, logo, preset, tools: tools(t, all.right() - 0.5 * m), rail, beside: true, stage, panel, who, line: true, tiles, house: Self::pile(house, gap) }
            }
        }
    }

    fn pile(r: Rect, gap: f32) -> [Rect; 2] {
        let h = 0.5 * (r.height() - gap);
        [at(r.left(), r.top(), r.width(), h), at(r.left(), r.top() + h + gap, r.width(), h)]
    }

    pub fn font(&self, size: f32) -> FontId {
        FontId::new((size * self.u).max(MIN_TEXT), FontFamily::Proportional)
    }
    /// Type for things that are touched: it shrinks as slowly as they do.
    pub fn font_v(&self, size: f32) -> FontId {
        FontId::new((size * self.v).max(MIN_TEXT), FontFamily::Proportional)
    }
    pub fn bold(&self, size: f32) -> FontId {
        FontId::new((size * self.u).max(12.0), FontFamily::Name("name".into()))
    }
}

/// Lays controls side by side, in one row or more: each wants so much width
/// and so much height (points). The split that squeezes the worst off of them
/// least.
pub fn rows(area: Rect, gap: f32, want: &[(f32, f32)]) -> Vec<Rect> {
    let n = want.len();
    let mut best: (f32, Vec<Rect>) = (-1.0, Vec::new());
    // Every way of breaking n controls into rows, kept in their order.
    for breaks in 0..1u32 << (n - 1) {
        let mut lines: Vec<Vec<usize>> = vec![vec![0]];
        for i in 1..n {
            if breaks >> (i - 1) & 1 == 1 {
                lines.push(vec![i]);
            } else if let Some(l) = lines.last_mut() {
                l.push(i);
            }
        }
        if lines.len() > 3 {
            continue;
        }
        let tall: Vec<f32> = lines.iter().map(|l| l.iter().map(|i| want[*i].1).fold(0.0, f32::max)).collect();
        let room = area.height() - gap * (lines.len() - 1) as f32;
        let k = room / tall.iter().sum::<f32>();
        let (mut out, mut y, mut worst) = (Vec::new(), area.top(), k);
        for (line, tall) in lines.iter().zip(&tall) {
            let h = k * tall;
            let wide: f32 = line.iter().map(|i| want[*i].0).sum();
            let s = (area.width() - gap * (line.len() - 1) as f32) / wide;
            worst = worst.min(s);
            let mut x = area.left();
            for i in line {
                let w = s * want[*i].0;
                out.push(Rect::from_min_size(pos2(x, y), vec2(w, h)));
                x += w + gap;
            }
            y += h + gap;
        }
        // Fewer rows, unless more are clearly better.
        let score = worst.min(1.6) - 0.06 * lines.len() as f32;
        if score > best.0 {
            best = (score, out);
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Pos2;

    pub const SIZES: [(f32, f32); 13] = [(1080.0, 680.0), (480.0, 380.0), (600.0, 1000.0), (900.0, 900.0), (1400.0, 420.0), (640.0, 1080.0), (820.0, 1180.0), (640.0, 480.0), (800.0, 600.0), (1920.0, 1080.0), (480.0, 900.0), (1024.0, 640.0), (1100.0, 380.0)];

    #[test]
    fn everything_is_inside_and_nothing_overlaps() {
        for (w, h) in SIZES {
            let p = Plan::new(Rect::from_min_size(Pos2::ZERO, vec2(w, h)));
            let mut parts = vec![("logo", p.logo), ("preset", p.preset), ("light", p.tools[0]), ("mute", p.tools[1]), ("stage", p.stage), ("who", p.who), ("tiles", p.tiles), ("blend", p.house[0]), ("output", p.house[1])];
            parts.extend(p.rail.iter().map(|r| ("rail", *r)));
            for (i, (n, a)) in parts.iter().enumerate() {
                assert!(p.all.expand(0.5).contains_rect(*a), "{w}x{h}: {n} {a:?}");
                for (m, b) in &parts[i + 1..] {
                    let o = a.intersect(*b);
                    assert!(o.width() <= 0.6 || o.height() <= 4.5, "{w}x{h}: {n} {a:?} on {m} {b:?}");
                }
            }
            for r in p.rail {
                assert!(r.width() >= 46.0 && r.height() >= 27.0, "{w}x{h}: hard to hit {r:?}");
            }
            assert!(p.stage.width() * p.stage.height() > 0.17 * w * h, "{w}x{h}: hardly a stage {:?}", p.stage);
        }
    }

    #[test]
    fn rows_fill_their_area() {
        let area = Rect::from_min_size(pos2(3.0, 5.0), vec2(600.0, 180.0));
        for want in [vec![(100.0, 100.0)], vec![(200.0, 90.0), (80.0, 90.0), (80.0, 90.0), (80.0, 90.0)], vec![(300.0, 90.0); 5]] {
            let r = rows(area, 6.0, &want);
            assert_eq!(r.len(), want.len());
            let all = r.iter().fold(Rect::NOTHING, |a, b| a.union(*b));
            assert!((all.min - area.min).length() < 0.1 && (all.max - area.max).length() < 0.1, "{all:?}");
        }
        assert!(rows(area, 6.0, &[(300.0, 60.0); 4]).iter().any(|r| r.top() > area.top()), "too wide for one row");
    }
}
