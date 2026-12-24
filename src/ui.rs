//! Editor: eleven figures on a wall and one line drawn through ten of them.
//!
//! The figures are the machine, in order. Touch one and its controls come
//! out below; drag it up or down for the thing it does most; touch the dot by
//! its name to take it off the wall. The line is the sound itself: what goes
//! in at the left, what comes out at the right, and in between a little of
//! each. Nothing on the wall moves unless something is being heard.

mod figures;
mod plan;
mod sheet;

use crate::params::FutureParamsParamId as P;
use crate::params::{self, FutureParams, KEYS};
use crate::presets::{self, Preset};
use crate::scope::POINTS;
use egui::{Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Sense, Shape, Stroke, pos2, vec2};
use plan::Plan;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use truce::prelude::*;
use truce_core::editor::{PluginContext, PluginContextReadF32};
use truce_egui::EguiEditor;

pub const MIN: (u32, u32) = (480, 380);
const SIZE: (u32, u32) = (1180, 740);
const MIN_TEXT: f32 = 10.5;
pub(crate) const FIGURES: usize = 11;

type Ctx = PluginContext<FutureParams>;

pub fn editor(params: Arc<FutureParams>) -> Box<dyn Editor> {
    Box::new(EguiEditor::with_ui(params, SIZE, Wall::default()).resizable(true).maximizable(true).min_size(MIN))
}

fn typefaces() -> egui::FontDefinitions {
    let mut f = egui::FontDefinitions::empty();
    f.font_data.insert("text".into(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/font/Jost-Medium.ttf"))));
    f.font_data.insert("name".into(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/font/Jost-Bold.ttf"))));
    for (family, faces) in [(FontFamily::Proportional, ["text", "name"]), (FontFamily::Monospace, ["text", "name"]), (FontFamily::Name("name".into()), ["name", "text"])] {
        f.families.insert(family, faces.map(String::from).to_vec());
    }
    f
}

// ---------------------------------------------------------------------------
// Colour: three walls
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub(crate) struct Page {
    pub wall: Color32,
    /// Large quiet shapes behind everything.
    pub far: [Color32; 3],
    pub ink: Color32,
    pub soft: Color32,
    pub red: Color32,
    pub yellow: Color32,
    pub blue: Color32,
    pub green: Color32,
    pub panel: Color32,
    pub well: Color32,
    pub text: Color32,
    pub dim: Color32,
}

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

#[rustfmt::skip]
pub(crate) const PAGES: [Page; 3] = [
    // Paper.
    Page { wall: rgb(0xEFE9DB), far: [rgb(0xE3DECF), rgb(0xE9DCC0), rgb(0xD9DEDD)], ink: rgb(0x1C1B20), soft: rgb(0x625E58), red: rgb(0xD93A2B), yellow: rgb(0xF2B21D), blue: rgb(0x1F55A8), green: rgb(0x2F7F56), panel: rgb(0x1C1B20), well: rgb(0x36343B), text: rgb(0xEFE9DB), dim: rgb(0xA9A49A) },
    // Blue.
    Page { wall: rgb(0x2458AE), far: [rgb(0x2B62BB), rgb(0x1E4C9A), rgb(0x3268B8)], ink: rgb(0xF4EEDF), soft: rgb(0xC3D2EA), red: rgb(0xF0503A), yellow: rgb(0xFFC83A), blue: rgb(0x0E2A5C), green: rgb(0x6CC79A), panel: rgb(0xF1EBDC), well: rgb(0xD8D1BF), text: rgb(0x18223A), dim: rgb(0x5A5F6C) },
    // Night.
    Page { wall: rgb(0x17171C), far: [rgb(0x1F1F26), rgb(0x25211E), rgb(0x1B222B)], ink: rgb(0xEDE7D8), soft: rgb(0x9C978D), red: rgb(0xE4503F), yellow: rgb(0xEDB63A), blue: rgb(0x4C86DC), green: rgb(0x4FA97B), panel: rgb(0x0E0E12), well: rgb(0x2B2B33), text: rgb(0xEDE7D8), dim: rgb(0x9C978D) },
];

impl Page {
    pub fn hue(&self, f: usize) -> Color32 {
        [self.red, self.blue, self.yellow, self.red, self.red, self.yellow, self.green, self.blue, self.yellow, self.green, self.blue][f]
    }
    /// The same, where it has to be seen on the panel.
    fn dial(&self, f: usize) -> Color32 {
        let c = self.hue(f);
        if contrast(c, self.panel) < 2.6 { mix(c, self.text, 0.38) } else { c }
    }
}

pub(crate) fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

fn luminance(c: Color32) -> f32 {
    let l = |x: u8| {
        let x = f32::from(x) / 255.0;
        if x <= 0.040_45 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * l(c.r()) + 0.7152 * l(c.g()) + 0.0722 * l(c.b())
}

pub(crate) fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Type that can be read on `c`: black or white, whichever is further off.
fn over(c: Color32) -> Color32 {
    let (k, w) = (rgb(0x141318), rgb(0xFBF7EC));
    if contrast(c, k) > contrast(c, w) { k } else { w }
}

// ---------------------------------------------------------------------------
// Who is who
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum Fill {
    Full,
    Middle,
}

pub(crate) struct Figure {
    pub name: &'static str,
    on: Option<P>,
    /// What dragging it up and down does.
    main: P,
    /// Rows of choices: parameter and what there is to choose from.
    pick: &'static [(P, &'static [&'static str])],
    dials: &'static [(P, &'static str, Fill)],
}

use Fill::{Full, Middle};

const PLACE: [&str; 2] = ["After the amp", "Before it"];

#[rustfmt::skip]
pub(crate) const ALL: [Figure; FIGURES] = [
    Figure { name: "Gate", on: Some(P::GateOn), main: P::GateThreshold, pick: &[], dials: &[(P::GateThreshold, "Threshold", Full), (P::GateRelease, "Release", Full)] },
    Figure { name: "Wah", on: Some(P::WahOn), main: P::WahPedal, pick: &[(P::WahType, &params::WAHS)], dials: &[(P::WahPedal, "Pedal", Full), (P::WahTouch, "Touch", Full)] },
    Figure { name: "Squeeze", on: Some(P::CompOn), main: P::CompSustain, pick: &[], dials: &[(P::CompSustain, "Sustain", Full), (P::CompAttack, "Attack", Full), (P::CompTone, "Tone", Middle), (P::CompLevel, "Level", Middle)] },
    Figure { name: "Stomp", on: Some(P::StompOn), main: P::StompGain, pick: &[(P::StompType, &params::STOMPS)], dials: &[(P::StompGain, "Gain", Full), (P::StompTone, "Tone", Middle), (P::StompLevel, "Level", Full)] },
    Figure { name: "Amp", on: Some(P::AmpOn), main: P::AmpGain, pick: &[(P::AmpType, &params::AMPS)], dials: &[(P::AmpGain, "Gain", Full), (P::AmpBass, "Bass", Full), (P::AmpMid, "Middle", Full), (P::AmpTreble, "Treble", Full), (P::AmpPresence, "Presence", Full), (P::AmpLevel, "Level", Full)] },
    Figure { name: "Cabinet", on: None, main: P::CabMic, pick: &[(P::CabType, &params::CABS)], dials: &[(P::CabMic, "Mic", Full)] },
    Figure { name: "EQ", on: Some(P::EqOn), main: P::EqMid, pick: &[], dials: &[(P::EqBass, "Bass", Middle), (P::EqMid, "Middle", Middle), (P::EqMidFreq, "Where", Full), (P::EqTreble, "Treble", Middle)] },
    Figure { name: "Motion", on: Some(P::MotionOn), main: P::MotionDepth, pick: &[(P::MotionType, &params::MOTIONS), (P::MotionPre, &PLACE)], dials: &[(P::MotionRate, "Rate", Full), (P::MotionDepth, "Depth", Full), (P::MotionColour, "Colour", Full), (P::MotionMix, "Mix", Full)] },
    Figure { name: "Delay", on: Some(P::DelayOn), main: P::DelayMix, pick: &[(P::DelayType, &params::DELAYS), (P::DelaySync, &params::SYNCS)], dials: &[(P::DelayTime, "Time", Full), (P::DelayFeedback, "Repeat", Full), (P::DelayTone, "Tone", Full), (P::DelayDuck, "Duck", Full), (P::DelayMix, "Mix", Full)] },
    Figure { name: "Reverb", on: Some(P::ReverbOn), main: P::ReverbMix, pick: &[(P::ReverbType, &params::REVERBS)], dials: &[(P::ReverbDecay, "Decay", Full), (P::ReverbPredelay, "Pre-delay", Full), (P::ReverbDamp, "Damp", Full), (P::ReverbMix, "Mix", Full)] },
    Figure { name: "Tide", on: None, main: P::TideDepth, pick: &[(P::TideTarget, &params::TIDES), (P::TideWave, &params::WAVES)], dials: &[(P::TideRate, "Rate", Full), (P::TideDepth, "Depth", Full)] },
];

/// Where the tide pulls, for each of its targets.
const PULLS: [Option<usize>; 8] = [None, Some(1), Some(4), Some(6), Some(7), Some(8), Some(9), None];

const HOUSE: [(P, &str, Fill); 3] = [(P::Input, "In", Middle), (P::Width, "Width", Middle), (P::Output, "Out", Middle)];

// ---------------------------------------------------------------------------
// Type and small shapes
// ---------------------------------------------------------------------------

pub(crate) fn text(pt: &egui::Painter, at: Pos2, align: Align2, s: &str, font: FontId, col: Color32, max_w: f32) -> Rect {
    let mut job = egui::text::LayoutJob::simple_singleline(s.to_owned(), font, col);
    job.wrap = egui::text::TextWrapping { max_width: max_w.max(MIN_TEXT), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    let galley = pt.layout_job(job);
    let r = align.anchor_size(at, galley.size());
    pt.galley(r.min, galley, col);
    r
}

fn sector(pt: &egui::Painter, c: Pos2, r: f32, from: f32, to: f32, col: Color32) {
    use std::f32::consts::TAU;
    let n = ((to - from).abs() * 48.0).ceil().max(2.0) as usize;
    let mut v = vec![c];
    v.extend((0..=n).map(|i| {
        let a = TAU * (from + (to - from) * i as f32 / n as f32 - 0.25);
        c + vec2(a.cos(), a.sin()) * r
    }));
    pt.add(Shape::convex_polygon(v, col, Stroke::NONE));
}

/// Part of a disc, clockwise from the top; negative goes the other way. A fan
/// of triangles with its edge drawn over, so there are no seams.
fn pie(pt: &egui::Painter, c: Pos2, r: f32, x: f32, col: Color32) {
    let x = x.clamp(-1.0, 1.0);
    if x.abs() > 0.997 {
        pt.circle_filled(c, r, col);
    } else if x.abs() > 0.003 {
        let n = (x.abs() * 64.0).ceil() as u32 + 1;
        let mut m = egui::Mesh::default();
        let mut edge = vec![c];
        m.colored_vertex(c, col);
        for i in 0..=n {
            let a = std::f32::consts::TAU * (x * i as f32 / n as f32 - 0.25);
            let p = c + vec2(a.cos(), a.sin()) * (r - 0.4);
            m.colored_vertex(p, col);
            edge.push(p);
            if i > 0 {
                m.add_triangle(0, i, i + 1);
            }
        }
        pt.add(Shape::mesh(m));
        pt.add(Shape::closed_line(edge, Stroke::new(0.8_f32, col)));
    }
}

/// Points of a smooth line through `p`.
fn spline(p: &[Pos2], n: usize) -> Vec<Pos2> {
    let k = p.len() - 1;
    (0..=n)
        .map(|i| {
            let x = i as f32 / n as f32 * k as f32;
            let s = (x as usize).min(k - 1);
            let t = x - s as f32;
            let g = |j: isize| p[(s as isize + j).clamp(0, k as isize) as usize].to_vec2();
            let (a, b, c, d) = (g(-1), g(0), g(1), g(2));
            let v = b + (c - a) * (0.5 * t) + (a * 2.0 - b * 5.0 + c * 4.0 - d) * (0.5 * t * t) + (b * 3.0 - a - c * 3.0 + d) * (0.5 * t * t * t);
            v.to_pos2()
        })
        .collect()
}

// ---------------------------------------------------------------------------
// The wall
// ---------------------------------------------------------------------------

pub(crate) struct Wall {
    dressed: bool,
    chosen: usize,
    open: bool,
    came: Option<usize>,
    infos: Vec<ParamInfo>,
}

impl Default for Wall {
    fn default() -> Self {
        Self { dressed: false, chosen: 4, open: false, came: None, infos: Vec::new() }
    }
}

/// For pictures: 1 opens the sheet, 10 and up choose a figure.
#[cfg(test)]
pub(crate) static TEST_CARD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

impl truce_egui::EditorUi<FutureParams> for Wall {
    fn ui(&mut self, ui: &mut egui::Ui, ctx: &Ctx) {
        let pg = PAGES[ctx.params().page.load().min(2) as usize];
        let all = ui.available_rect_before_wrap();
        ui.painter().rect_filled(all, CornerRadius::ZERO, pg.wall);
        if !self.dressed {
            self.dressed = true;
            self.infos = ctx.params().param_infos();
            ui.ctx().set_fonts(typefaces());
            ui.ctx().request_discard("typefaces");
            ui.ctx().request_repaint();
            return;
        }
        #[cfg(test)]
        match TEST_CARD.load(Relaxed) {
            0 => {}
            1 => self.open = true,
            s => self.chosen = s as usize - 10,
        }
        let top = f32::from_bits(crate::shell::TOP.load(Relaxed));
        let plan = Plan::new(Rect::from_min_max(pos2(all.left(), all.top() + top), all.max));
        self.wall(ui, ctx, &plan, &pg);
        self.panel(ui, ctx, &plan, &pg);
        self.bar(ui, ctx, &plan, &pg);
        if self.open {
            sheet::sheet(ui, ctx, self, &plan, &pg);
        }
        if crate::shell::GRIP.load(Relaxed) {
            for i in 1..4 {
                let d = 4.5 * i as f32;
                ui.painter().line_segment([all.max - vec2(d + 2.0, 3.0), all.max - vec2(3.0, d + 2.0)], Stroke::new(1.2_f32, pg.dim));
            }
        }
        let s = ctx.params().scope.get();
        let heard = s.output > 1e-4 || s.input > 1e-4;
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(if heard { 16 } else { 60 }));
    }

    fn state_changed(&mut self, _ctx: &Ctx) {
        self.open = false;
    }
}

impl Wall {
    fn info(&self, id: P) -> Option<&ParamInfo> {
        let id: u32 = id.into();
        self.infos.iter().find(|i| i.id == id)
    }
    fn default_of(&self, id: P) -> f64 {
        self.info(id).map_or(0.5, |i| i.range.normalize(i.default_plain))
    }
    fn norm(&self, id: P, plain: f64) -> f64 {
        self.info(id).map_or(plain, |i| i.range.normalize(plain))
    }

    pub(crate) fn load(&mut self, ctx: &Ctx, i: usize) {
        let p: &Preset = &presets::library()[i];
        for ((_, id), x) in KEYS.iter().zip(&p.values) {
            let n = self.norm(*id, *x);
            if (f64::from(ctx.get_param(*id)) - n).abs() > 1e-5 {
                ctx.automate(*id, n);
            }
        }
        self.came = Some(i);
    }

    pub(crate) fn current(&self, ctx: &Ctx) -> Option<usize> {
        presets::library().iter().position(|p| KEYS.iter().zip(&p.values).all(|((_, id), x)| (f64::from(ctx.get_param(*id)) - self.norm(*id, *x)).abs() < 2e-3))
    }

    fn is_on(ctx: &Ctx, f: usize) -> bool {
        match f {
            5 => ctx.get_param(P::CabType) < 0.99,
            10 => ctx.get_param(P::TideTarget) > 0.01,
            _ => ALL[f].on.is_none_or(|p| ctx.get_param(p) > 0.5),
        }
    }

    fn switch(&self, ctx: &Ctx, f: usize) {
        let on = Self::is_on(ctx, f);
        match f {
            5 => ctx.automate(P::CabType, if on { 1.0 } else { 3.0 / 11.0 }),
            10 => ctx.automate(P::TideTarget, if on { 0.0 } else { 1.0 }),
            _ => {
                if let Some(p) = ALL[f].on {
                    ctx.automate(p, if on { 0.0 } else { 1.0 });
                }
            }
        }
    }

    /// A drag that changes `id`, however it is drawn. True while it is held.
    fn drag(&self, ui: &egui::Ui, ctx: &Ctx, resp: &egui::Response, id: P, reach: f32) -> bool {
        let raw = resp.id.with("raw");
        let now = ctx.get_param(id);
        if resp.drag_started() {
            ctx.begin_edit(id);
            ui.ctx().data_mut(|d| d.insert_temp(raw, now));
        }
        if resp.dragged() {
            let fine = if ui.input(|i| i.modifiers.shift) { 0.15 } else { 1.0 };
            let d = resp.drag_delta();
            let x: f32 = ui.ctx().data(|m| m.get_temp(raw)).unwrap_or(now);
            let x = (x + fine * (d.x - d.y) / reach).clamp(0.0, 1.0);
            ui.ctx().data_mut(|m| m.insert_temp(raw, x));
            ctx.set_param(id, f64::from(x));
        }
        if resp.drag_stopped() {
            ctx.end_edit(id);
        }
        resp.dragged()
    }

    fn wall(&mut self, ui: &mut egui::Ui, ctx: &Ctx, plan: &Plan, pg: &Page) {
        let w = plan.wall;
        let u = plan.u;
        let s = ctx.params().scope.get();
        {
            let pt = ui.painter().with_clip_rect(w);
            figures::far(&pt, w, pg, u);
            // The tide holds on to what it pulls.
            if let Some(to) = PULLS[(ctx.get_param(P::TideTarget) * 7.0).round() as usize] {
                let ((a, ra), (b, _)) = (plan.figures[10], plan.figures[to]);
                let sway = s.tide as f32 * 14.0 * u;
                let mid = a.lerp(b, 0.5) + vec2(sway, 22.0 * u);
                pt.add(Shape::line(spline(&[a - vec2(0.0, 0.4 * ra), mid, b], 40), Stroke::new((1.3 * u).max(1.0), pg.soft)));
            }
            // The line.
            let mut path = vec![plan.enter];
            path.extend((0..10).map(|f| plan.figures[f].0));
            path.push(plan.leave);
            let n = 420;
            let base = spline(&path, n);
            let scope = &ctx.params().scope;
            let line: Vec<Pos2> = (0..=n)
                .map(|i| {
                    let (a, b) = (base[i.saturating_sub(1)], base[(i + 1).min(n)]);
                    let d = (b - a).normalized();
                    let j = 1 + i * (POINTS - 3) / n;
                    let near = [(j - 1, 0.25), (j, 0.5), (j + 1, 0.25)].map(|(j, k)| (scope.wave(j), k));
                    let (dry, wet) = near.iter().fold((0.0, 0.0), |a, ((d, w), k)| (a.0 + d * k, a.1 + w * k));
                    let t = i as f32 / n as f32;
                    let x = dry + (wet - dry) * t;
                    base[i] + vec2(-d.y, d.x) * (x * 5.0).tanh() * 40.0 * u
                })
                .collect();
            pt.add(Shape::line(line, Stroke::new((2.4 * u).max(1.4), pg.ink)));
            for (p, x) in [(plan.enter, s.input), (plan.leave, s.output)] {
                pt.circle_filled(p, (5.0 + 9.0 * (x as f32).min(1.0)) * u.max(0.7), if x > 0.97 { pg.red } else { pg.ink });
            }
        }
        for f in 0..FIGURES {
            let (c, r) = plan.figures[f];
            let id = ui.id().with(("figure", f));
            let resp = ui.interact(Rect::from_center_size(c, vec2(2.0 * r, 2.0 * r)), id, Sense::click_and_drag());
            if resp.clicked() || resp.drag_started() {
                self.chosen = f;
            }
            if resp.double_clicked() {
                self.switch(ctx, f);
            }
            let held = self.drag(ui, ctx, &resp, ALL[f].main, 220.0);
            let on = Self::is_on(ctx, f);
            let pt = ui.painter().with_clip_rect(w);
            let look = figures::Look { on, hot: resp.hovered() || held, shown: &s, get: &|p| ctx.get_param(p) };
            figures::draw(&pt, f, c, r, pg, u, &look);
            // Its name, and the dot that takes it off the wall.
            let chosen = self.chosen == f;
            let y = c.y + r + 12.0 * u.max(0.75);
            let label = if held { ctx.format_param(ALL[f].main) } else { ALL[f].name.to_owned() };
            let font = plan.font(14.0);
            let g = ui.painter().layout_no_wrap(label, font, pg.ink);
            let dot = (4.6 * u).max(3.6);
            let gap = dot + 5.0 * u.max(0.7);
            let size = vec2(g.size().x + 2.0 * dot + gap - dot, g.size().y);
            let mut tag = Rect::from_center_size(pos2(c.x, y), size + vec2(16.0, 5.0) * u.max(0.7));
            tag = tag.translate(vec2((w.left() + 2.0 - tag.left()).max(0.0) - (tag.right() - w.right() + 2.0).max(0.0), 0.0));
            let hit = Rect::from_min_max(tag.min, pos2(tag.left() + 2.0 * dot + 14.0 * u.max(0.7), tag.max.y));
            let name = ui.interact(tag, id.with("name"), Sense::click());
            let sw = ui.interact(hit.expand(3.0), id.with("dot"), Sense::click());
            if name.clicked() {
                self.chosen = f;
            }
            if sw.clicked() {
                self.switch(ctx, f);
            }
            let pt = ui.painter();
            let (back, fore) = if chosen { (pg.ink, pg.wall) } else { (pg.wall, if on { pg.ink } else { pg.soft }) };
            pt.rect_filled(tag, CornerRadius::ZERO, back);
            let d = pos2(tag.left() + 8.0 * u.max(0.7) + dot, tag.center().y);
            if on {
                pt.circle_filled(d, dot, if sw.hovered() { pg.yellow } else { figures::seen(pg.hue(f), back, fore) });
            } else {
                pt.circle_stroke(d, dot - 0.5, Stroke::new(1.2_f32, fore));
            }
            pt.galley_with_override_text_color(pos2(d.x + gap, tag.center().y - 0.5 * g.size().y), g, fore);
        }
        // What the preset has to say for itself.
        let cur = self.current(ctx);
        self.came = cur.or(self.came);
        if let Some(i) = self.came
            && plan.words.width() > 60.0
        {
            let f = plan.font(14.0);
            let g = ui.painter().layout(presets::library()[i].comment.clone(), f, pg.soft, plan.words.width());
            if g.size().y <= plan.words.height() {
                ui.painter().galley(plan.words.min, g, pg.soft);
            }
        }
    }

    fn bar(&mut self, ui: &mut egui::Ui, ctx: &Ctx, plan: &Plan, pg: &Page) {
        let u = plan.u;
        // The mark: a square, a disc, a triangle, and a plus where they meet.
        {
            let pt = ui.painter();
            let r = plan.logo;
            let d = 11.0 * u.max(0.7);
            let c = pos2(r.left() + 1.6 * d, r.center().y);
            pt.rect_filled(Rect::from_center_size(c + vec2(-0.55, 0.35) * d, vec2(1.7, 1.7) * d), CornerRadius::ZERO, pg.yellow);
            pt.circle_filled(c + vec2(0.55, -0.35) * d, 0.95 * d, pg.red);
            pt.line_segment([c - vec2(1.75, 0.0) * d, c + vec2(1.95, 0.0) * d], Stroke::new(2.6 * u.max(0.6), pg.ink));
            pt.line_segment([c - vec2(0.0, 1.6) * d, c + vec2(0.0, 1.6) * d], Stroke::new(2.6 * u.max(0.6), pg.ink));
            text(pt, pos2(c.x + 2.9 * d, c.y), Align2::LEFT_CENTER, "FutureAdd", plan.bold(23.0), pg.ink, r.right() - c.x - 2.9 * d);
        }
        let lib = presets::library();
        let r = plan.preset;
        let side = r.height().min(36.0 * u.max(0.7));
        for (left, by) in [(true, lib.len() - 1), (false, 1)] {
            let b = if left { Rect::from_min_size(r.min, vec2(side, r.height())) } else { Rect::from_min_size(pos2(r.right() - side, r.top()), vec2(side, r.height())) };
            let resp = ui.interact(b, ui.id().with(("step", left)), Sense::click());
            if resp.clicked() {
                let to = self.came.map_or(0, |c| (c + by) % lib.len());
                self.load(ctx, to);
            }
            let (c, h, d) = (b.center(), 7.5 * u.max(0.7), if left { -1.0 } else { 1.0 });
            ui.painter().add(Shape::convex_polygon(vec![c + vec2(-0.6 * d * h, -h), c + vec2(0.8 * d * h, 0.0), c + vec2(-0.6 * d * h, h)], if resp.hovered() { pg.red } else { pg.ink }, Stroke::NONE));
        }
        let mid = r.shrink2(vec2(side, 0.0));
        let resp = ui.interact(mid, ui.id().with("preset"), Sense::click());
        if resp.clicked() {
            self.open = !self.open;
        }
        let name = match (self.current(ctx), self.came) {
            (Some(i), _) => lib[i].name.clone(),
            (None, Some(i)) => format!("{} *", lib[i].name),
            (None, None) => "Choose a picture".into(),
        };
        let t = text(ui.painter(), mid.center(), Align2::CENTER_CENTER, &name, plan.bold(23.0), if resp.hovered() || self.open { pg.red } else { pg.ink }, mid.width() - 4.0);
        ui.painter().line_segment([pos2(t.left(), t.bottom() + 1.0), pos2(t.right(), t.bottom() + 1.0)], Stroke::new(1.6 * u.max(0.7), if self.open { pg.red } else { pg.ink }));

        // Another wall, and silence.
        let [light, hush] = plan.tools;
        let resp = ui.interact(light, ui.id().with("light"), Sense::click()).on_hover_text("Paper, blue or night");
        if resp.clicked() {
            let p = &ctx.params().page;
            p.store((p.load() + 1) % 3);
        }
        let (c, d) = (light.center(), 10.0 * u.max(0.7));
        let next = PAGES[(ctx.params().page.load() as usize + 1) % 3];
        ui.painter().circle_filled(c, d, pg.ink);
        ui.painter().circle_filled(c, d - 1.6, next.wall);
        sector(ui.painter(), c, d, 0.0, 0.5, pg.ink);
        let muted = ctx.params().scope.muted.load(Relaxed);
        let resp = ui.interact(hush, ui.id().with("hush"), Sense::click()).on_hover_text(if muted { "Muted. Touch to be heard" } else { "Silence, at once" });
        if resp.clicked() {
            let s = &ctx.params().scope;
            s.muted.store(!muted, Relaxed);
            s.hush.fetch_add(1, Relaxed);
        }
        let q = Rect::from_center_size(hush.center(), vec2(1.7, 1.7) * d);
        if muted {
            ui.painter().rect_filled(q, CornerRadius::ZERO, pg.red);
            text(ui.painter(), pos2(q.left() - 6.0, q.center().y), Align2::RIGHT_CENTER, "Muted", plan.font(13.0), pg.red, 80.0);
        } else {
            ui.painter().rect_filled(q, CornerRadius::ZERO, if resp.hovered() { pg.red } else { pg.ink });
        }
    }

    fn panel(&mut self, ui: &mut egui::Ui, ctx: &Ctx, plan: &Plan, pg: &Page) {
        let u = plan.u;
        let f = self.chosen;
        let fig = &ALL[f];
        let hue = pg.dial(f);
        ui.painter().rect_filled(plan.panel, CornerRadius::ZERO, pg.panel);
        // Whose it is.
        {
            let r = plan.who;
            let on = Self::is_on(ctx, f);
            let t = text(ui.painter(), pos2(r.left(), r.top()), Align2::LEFT_TOP, fig.name, plan.bold(28.0), pg.text, r.width());
            let (w, h) = (44.0 * u.max(0.7), 20.0 * u.max(0.7));
            let sw = if r.height() > 2.6 * h { Rect::from_min_size(pos2(r.left(), t.bottom() + 10.0 * u), vec2(w, h)) } else { Rect::from_min_size(pos2(t.right() + 14.0 * u, t.center().y - 0.5 * h), vec2(w, h)) };
            let resp = ui.interact(sw.expand(5.0), ui.id().with("switch"), Sense::click());
            if resp.clicked() {
                self.switch(ctx, f);
            }
            let pt = ui.painter();
            pt.rect_filled(sw, CornerRadius::ZERO, if on { hue } else { pg.well });
            let k = 0.5 * h - 2.5;
            pt.circle_filled(pos2(if on { sw.right() - 0.5 * h } else { sw.left() + 0.5 * h }, sw.center().y), k, if on { over(hue) } else { pg.dim });
            text(pt, pos2(sw.right() + 8.0 * u, sw.center().y), Align2::LEFT_CENTER, if on { "On" } else { "Off" }, plan.font(14.0), pg.dim, 60.0 * u.max(0.7));
        }
        // What kind.
        let area = plan.picks;
        if !fig.pick.is_empty() {
            let gap = 5.0 * u.max(0.6);
            // Rows of roughly equal cells for each of the choices.
            let fit = ((area.width() / 60.0) as usize).max(2);
            let want = |n: usize| if n > 5 { 4.min(fit) } else { n.min(fit) };
            let rows: usize = fig.pick.iter().map(|(_, k)| k.len().div_ceil(want(k.len()))).sum();
            let breaks = (fig.pick.len() - 1) as f32 * 7.0 * u;
            let h = ((area.height() - breaks) / rows as f32).min(40.0 * u.max(0.7));
            let mut y = area.top() + 0.5 * (area.height() - breaks - h * rows as f32).max(0.0);
            for (id, kinds) in fig.pick {
                let n = kinds.len();
                let cols = want(n);
                let now = (ctx.get_param(*id) * (n - 1) as f32).round() as usize;
                let cw = area.width() / cols as f32;
                for (i, k) in kinds.iter().enumerate() {
                    let r = Rect::from_min_size(pos2(area.left() + cw * (i % cols) as f32, y + h * (i / cols) as f32), vec2(cw, h)).shrink(0.5 * gap);
                    let resp = ui.interact(r, ui.id().with(("pick", u32::from(*id), i)), Sense::click());
                    if resp.clicked() {
                        ctx.automate(*id, i as f64 / (n - 1) as f64);
                    }
                    let back = if i == now { hue } else if resp.hovered() { mix(pg.well, hue, 0.35) } else { pg.well };
                    let pt = ui.painter();
                    pt.rect_filled(r, CornerRadius::ZERO, back);
                    text(pt, r.center(), Align2::CENTER_CENTER, k, plan.font(14.5), if i == now { over(hue) } else { pg.text }, r.width() - 4.0);
                }
                y += h * n.div_ceil(cols) as f32 + 7.0 * u;
            }
        }
        // How much.
        let area = if fig.pick.is_empty() { plan.wide_dials } else { plan.dials };
        let n = fig.dials.len();
        let cols = plan.dial_cols(area, n);
        let rows = n.div_ceil(cols);
        let (cw, ch) = (area.width() / cols as f32, area.height() / rows as f32);
        let cw = cw.min(128.0 * u.max(0.7));
        for (i, (id, name, fill)) in fig.dials.iter().enumerate() {
            let c = Rect::from_min_size(pos2(area.left() + cw * (i % cols) as f32, area.top() + ch * (i / cols) as f32), vec2(cw, ch));
            let r = 0.5 * plan.disc.min(0.8 * cw).min(ch - plan.label());
            // A clock that follows the host has no use for its hand.
            let idle = *id == P::DelayTime && ctx.get_param(P::DelaySync) > 0.01;
            self.dial(ui, ctx, plan, pg, c, r, *id, name, *fill, if idle { pg.dim } else { hue }, None);
        }
        // The house.
        let area = plan.house;
        let tall = area.height() > 1.6 * area.width();
        let s = ctx.params().scope.get();
        for (i, (id, name, fill)) in HOUSE.iter().enumerate() {
            let k = i as f32 / 3.0;
            let c = if tall { Rect::from_min_size(pos2(area.left(), area.top() + k * area.height()), vec2(area.width(), area.height() / 3.0)) } else { Rect::from_min_size(pos2(area.left() + k * area.width(), area.top()), vec2(area.width() / 3.0, area.height())) };
            let r = 0.5 * (0.84 * plan.disc).min(0.72 * c.width()).min(c.height() - plan.label() - 8.0 * u);
            let level = [Some(s.input), None, Some(s.output)][i];
            self.dial(ui, ctx, plan, pg, c, r, *id, name, *fill, pg.text, level);
        }
        if plan.rule {
            let x = area.left() - 7.0 * u;
            ui.painter().line_segment([pos2(x, plan.panel.top() + 16.0 * u), pos2(x, plan.panel.bottom() - 16.0 * u)], Stroke::new(1.0_f32, pg.well));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn dial(&mut self, ui: &mut egui::Ui, ctx: &Ctx, plan: &Plan, pg: &Page, cell: Rect, r: f32, id: P, name: &str, fill: Fill, hue: Color32, level: Option<f64>) {
        let u = plan.u;
        let c = pos2(cell.center().x, cell.center().y - 0.5 * plan.label() + 2.0);
        let resp = ui.interact(cell.shrink(1.0), ui.id().with(("dial", u32::from(id))), Sense::click_and_drag());
        let held = self.drag(ui, ctx, &resp, id, 190.0);
        if resp.double_clicked() {
            ctx.automate(id, self.default_of(id));
        }
        let hot = held || resp.hovered();
        let x = ctx.get_param(id);
        let pt = ui.painter();
        pt.circle_filled(c, r, if hot { mix(pg.well, pg.text, 0.12) } else { pg.well });
        match fill {
            Full => pie(pt, c, r, x, hue),
            Middle => pie(pt, c, r, x - 0.5, hue),
        }
        // A hand, so that it can be read when it is nearly empty.
        let a = std::f32::consts::TAU * (if fill == Middle { x - 0.5 } else { x } - 0.25);
        let d = vec2(a.cos(), a.sin());
        pt.line_segment([c, c + d * r], Stroke::new(2.0 * u.max(0.7), pg.text));
        pt.circle_filled(c, 0.12 * r, pg.text);
        if let Some(l) = level {
            // How loud, round the rim.
            let t = ((20.0 * l.max(1e-6).log10() + 54.0) / 54.0).clamp(0.0, 1.0) as f32;
            if t > 0.0 {
                let n = (48.0 * t).ceil() as usize + 1;
                let v = (0..=n).map(|i| {
                    let a = std::f32::consts::TAU * (t * i as f32 / n as f32 - 0.25);
                    c + vec2(a.cos(), a.sin()) * (r + 3.6 * u.max(0.7))
                });
                pt.add(Shape::line(v.collect(), Stroke::new(2.4 * u.max(0.7), if l > 0.9 { pg.red } else { pg.dial(2) })));
            }
        }
        let value = ctx.format_param(id);
        text(pt, pos2(c.x, c.y + r + 0.14 * plan.label()), Align2::CENTER_TOP, if hot { &value } else { name }, plan.font(14.0), if hot { pg.text } else { pg.dim }, cell.width() + 2.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_can_be_read_on_every_wall() {
        for (i, p) in PAGES.iter().enumerate() {
            for (n, a, b, least) in [("ink", p.ink, p.wall, 5.5), ("soft", p.soft, p.wall, 4.0), ("text", p.text, p.panel, 10.0), ("dim", p.dim, p.panel, 4.5), ("choice", p.text, p.well, 7.0)] {
                assert!(contrast(a, b) >= least, "wall {i}, {n}: {:.1}", contrast(a, b));
            }
            for f in 0..FIGURES {
                let h = p.dial(f);
                assert!(contrast(over(h), h) >= 4.2, "wall {i}, on the colour of {}: {:.1}", ALL[f].name, contrast(over(h), h));
                assert!(contrast(h, p.panel) >= 2.0, "wall {i}, {} on the panel: {:.1}", ALL[f].name, contrast(h, p.panel));
            }
        }
    }
}
