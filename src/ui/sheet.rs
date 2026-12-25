//! The presets, on one sheet laid over the picture; on a small window, a
//! family at a time.

use super::{Ctx, EFFECTS, Page, Wall, art, mix, over, text};
use crate::dsp::engine::Kind;
use crate::presets::library;
use crate::ui::plan::{Form, Plan};
use egui::{Align2, Color32, CornerRadius, Rect, Sense, pos2, vec2};

/// The presets of each effect.
fn families() -> [Vec<usize>; 10] {
    std::array::from_fn(|k| library().iter().enumerate().filter(|(_, p)| p.category == EFFECTS[k].name).map(|(i, _)| i).collect())
}

pub fn sheet(ui: &mut egui::Ui, ctx: &Ctx, me: &mut Wall, plan: &Plan, pg: &Page) {
    let v = plan.v;
    let under = Rect::from_min_max(pos2(plan.all.left(), plan.preset.bottom()), plan.all.max);
    // The veil first, so that whatever lies on it takes the touch.
    let veil = ui.interact(under, ui.id().with("veil"), Sense::click_and_drag());
    if veil.clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        me.open = false;
    }
    ui.painter().rect_filled(under, CornerRadius::ZERO, Color32::from_black_alpha(130));
    let r = under.shrink2(vec2(20.0 * v, 10.0 * v));
    let _swallow = ui.interact(r, ui.id().with("sheet"), Sense::click_and_drag());
    ui.painter().rect_filled(r, CornerRadius::ZERO, pg.panel);
    let r = r.shrink(8.0 * v);
    let all = families();
    let cur = me.current(ctx);
    let most = all.iter().map(Vec::len).max().unwrap_or(1).max(1) as f32;

    let mut item = |ui: &mut egui::Ui, c: Rect, i: usize, hue: Color32| {
        let resp = ui.interact(c, ui.id().with(("item", i)), Sense::click());
        if resp.clicked() {
            me.load(ctx, i);
            me.open = false;
        }
        let on = cur == Some(i);
        let back = if on {
            hue
        } else if resp.hovered() {
            mix(pg.tile, hue, 0.35)
        } else {
            pg.tile
        };
        ui.painter().rect_filled(c, CornerRadius::ZERO, back);
        text(ui.painter(), pos2(c.left() + 8.0 * v, c.center().y), Align2::LEFT_CENTER, &library()[i].name, plan.font_v(if c.height() > 34.0 * v { 17.0 } else { 14.5 }), if on { over(hue) } else { pg.text }, c.width() - 10.0 * v);
        resp.on_hover_text_at_pointer(&library()[i].comment);
    };

    let (cols, gap) = (if plan.form == Form::Tall { 2 } else { 5 }, 5.0 * v);
    let rows = 10usize.div_ceil(cols);
    let (cw, ch) = ((r.width() + gap) / cols as f32, (r.height() + gap) / rows as f32);
    let head = (0.20 * (ch - gap)).clamp(30.0 * v, 46.0 * v);
    let line = (ch - gap - head) / most;
    if cw >= 140.0 && line >= 17.0 {
        for (k, list) in all.iter().enumerate() {
            let c = Rect::from_min_size(pos2(r.left() + cw * (k % cols) as f32, r.top() + ch * (k / cols) as f32), vec2(cw - gap, ch - gap));
            let hue = pg.hue(k);
            ui.painter().rect_filled(c, CornerRadius::ZERO, pg.tile);
            let top = Rect::from_min_size(c.min, vec2(c.width(), head));
            ui.painter().rect_filled(top, CornerRadius::ZERO, hue);
            let s = 0.78 * head;
            let sign = Rect::from_center_size(pos2(top.left() + 8.0 * v + 0.5 * s, top.center().y), vec2(s, s));
            art::sign(ui.painter(), sign, Kind::of(k), over(hue), over(hue));
            text(ui.painter(), pos2(sign.right() + 8.0 * v, top.center().y), Align2::LEFT_CENTER, EFFECTS[k].name, plan.bold(17.0), over(hue), c.width() - s - 20.0 * v);
            for (j, i) in list.iter().enumerate() {
                item(ui, Rect::from_min_size(pos2(c.left(), c.top() + head + line * j as f32), vec2(c.width(), line)), *i, hue);
            }
        }
        return;
    }
    // One at a time.
    let key = egui::Id::new("family");
    let now: usize = ui.ctx().data(|d| d.get_temp(key)).unwrap_or_else(|| me_kind(ctx));
    let mut now = now.min(9);
    let left = 0.36 * r.width();
    let h = r.height() / 10.0;
    for (k, e) in EFFECTS.iter().enumerate() {
        let c = Rect::from_min_size(pos2(r.left(), r.top() + h * k as f32), vec2(left, h));
        let resp = ui.interact(c, ui.id().with(("family", k)), Sense::click());
        if resp.clicked() {
            now = k;
            ui.ctx().data_mut(|d| d.insert_temp(key, k));
        }
        let hue = pg.hue(k);
        let (back, ink) = if k == now {
            (hue, over(hue))
        } else if resp.hovered() {
            (mix(pg.panel, hue, 0.3), pg.text)
        } else {
            (pg.panel, pg.text)
        };
        ui.painter().rect_filled(c, CornerRadius::ZERO, back);
        let s = 0.8 * h;
        let sign = Rect::from_center_size(pos2(c.left() + 8.0 + 0.5 * s, c.center().y), vec2(s, s));
        art::sign(ui.painter(), sign, Kind::of(k), ink, ink);
        text(ui.painter(), pos2(sign.right() + 8.0, c.center().y), Align2::LEFT_CENTER, e.name, plan.bold(15.0), ink, c.width() - s - 18.0);
    }
    let h = (r.height() / most).min(64.0 * v);
    for (j, i) in all[now].iter().enumerate() {
        item(ui, Rect::from_min_size(pos2(r.left() + left + 5.0, r.top() + h * j as f32), vec2(r.width() - left - 5.0, h)).shrink2(vec2(0.0, 1.0)), *i, pg.hue(now));
    }
}

fn me_kind(ctx: &Ctx) -> usize {
    ctx.params().controls().kind as usize
}
