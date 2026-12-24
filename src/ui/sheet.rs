//! The presets, on one sheet laid over the wall; on a small window, a family
//! at a time.

use super::{Ctx, Page, Wall, mix, over, text};
use crate::presets::library;
use crate::ui::plan::{Form, Plan};
use egui::{Align2, Color32, CornerRadius, Rect, Sense, pos2, vec2};

/// Families, in order, with the presets of each.
pub fn families() -> Vec<(&'static str, Vec<usize>)> {
    let mut v: Vec<(&str, Vec<usize>)> = Vec::new();
    for (i, p) in library().iter().enumerate() {
        match v.iter_mut().find(|(c, _)| *c == p.category) {
            Some((_, l)) => l.push(i),
            None => v.push((&p.category, vec![i])),
        }
    }
    v
}

pub fn sheet(ui: &mut egui::Ui, ctx: &Ctx, me: &mut Wall, plan: &Plan, pg: &Page) {
    let u = plan.u;
    let v = u.max(0.72);
    let under = Rect::from_min_max(pos2(plan.all.left(), plan.preset.bottom()), plan.all.max);
    // The veil first, so that whatever lies on it takes the touch.
    let veil = ui.interact(under, ui.id().with("veil"), Sense::click_and_drag());
    if veil.clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        me.open = false;
    }
    ui.painter().rect_filled(under, CornerRadius::ZERO, Color32::from_black_alpha(120));
    let r = under.shrink2(vec2(18.0 * v, 8.0 * v));
    let _swallow = ui.interact(r, ui.id().with("sheet"), Sense::click_and_drag());
    ui.painter().rect_filled(r, CornerRadius::ZERO, pg.panel);
    let r = r.shrink(14.0 * v);
    let all = families();
    let cur = me.current(ctx);
    let hues = [pg.dial(4), pg.dial(2), pg.dial(1), pg.dial(6)];

    let mut item = |ui: &mut egui::Ui, c: Rect, i: usize, hue: Color32| {
        let resp = ui.interact(c, ui.id().with(("item", i)), Sense::click());
        if resp.clicked() {
            me.load(ctx, i);
            me.open = false;
        }
        let on = cur == Some(i);
        let back = if on { hue } else if resp.hovered() { mix(pg.panel, hue, 0.4) } else { pg.panel };
        ui.painter().rect_filled(c, CornerRadius::ZERO, back);
        text(ui.painter(), pos2(c.left() + 6.0 * v, c.center().y), Align2::LEFT_CENTER, &library()[i].name, plan.font(15.0), if on { over(hue) } else { pg.text }, c.width() - 8.0 * v);
    };

    // How many families abreast, and in how many columns each.
    let (cols, inner) = match plan.form {
        Form::Strip => (9, 1),
        Form::Tall => (2, 2),
        Form::Wide => (3, 2),
    };
    let rows = all.len().div_ceil(cols);
    let (cw, ch) = (r.width() / cols as f32, r.height() / rows as f32);
    let head = 30.0 * v;
    let line = (ch - head - 10.0 * v) / (8 / inner) as f32;
    if cw / inner as f32 >= 118.0 && line >= 17.0 {
        for (k, (name, list)) in all.iter().enumerate() {
            let c = Rect::from_min_size(pos2(r.left() + cw * (k % cols) as f32, r.top() + ch * (k / cols) as f32), vec2(cw, ch));
            let hue = hues[k % 4];
            let t = text(ui.painter(), pos2(c.left() + 6.0 * v, c.top() + 0.45 * head), Align2::LEFT_CENTER, name, plan.bold(16.0), pg.text, cw - 14.0 * v);
            ui.painter().rect_filled(Rect::from_min_size(pos2(c.left() + 6.0 * v, t.bottom() + 1.0), vec2(26.0 * v, 3.5 * v)), CornerRadius::ZERO, hue);
            let (w, per) = ((cw - 12.0 * v) / inner as f32, 8 / inner);
            for (j, i) in list.iter().enumerate() {
                item(ui, Rect::from_min_size(pos2(c.left() + w * (j / per) as f32, c.top() + head + line * (j % per) as f32), vec2(w, line)).shrink(1.0), *i, hue);
            }
        }
        return;
    }
    // One at a time.
    let fam = me_family(ui);
    let mut now = fam.unwrap_or_else(|| cur.and_then(|i| all.iter().position(|(_, l)| l.contains(&i))).unwrap_or(0));
    let left = 0.44 * r.width();
    let h = r.height() / all.len() as f32;
    for (k, (name, _)) in all.iter().enumerate() {
        let c = Rect::from_min_size(pos2(r.left(), r.top() + h * k as f32), vec2(left, h)).shrink(1.0);
        let resp = ui.interact(c, ui.id().with(("family", k)), Sense::click());
        if resp.clicked() {
            now = k;
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("family"), k));
        }
        let hue = hues[k % 4];
        ui.painter().rect_filled(c, CornerRadius::ZERO, if k == now { hue } else { pg.panel });
        text(ui.painter(), pos2(c.left() + 6.0, c.center().y), Align2::LEFT_CENTER, name, plan.bold(15.0), if k == now { over(hue) } else { pg.text }, c.width() - 10.0);
    }
    let list = &all[now].1;
    let h = r.height() / 8.0;
    for (j, i) in list.iter().enumerate() {
        item(ui, Rect::from_min_size(pos2(r.left() + left + 8.0, r.top() + h * j as f32), vec2(r.width() - left - 8.0, h)).shrink(1.0), *i, hues[now % 4]);
    }
}

fn me_family(ui: &egui::Ui) -> Option<usize> {
    ui.ctx().data(|d| d.get_temp(egui::Id::new("family")))
}
