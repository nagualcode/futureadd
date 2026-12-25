//! Editor. Ten signs at the side, one picture in the middle, a few controls
//! that are drawings of what they do.
//!
//! The picture is only a picture: nothing on it is to be touched, and nothing
//! in it moves unless something is being heard. The window is painted when
//! there is something new to see, and not otherwise: see [`Watch`].

mod art;
mod plan;
mod shapes;
mod sheet;

use crate::dsp::engine::{BENDS, Kind, View};
use crate::live::Live;
use crate::params::{self, FutureParams, FutureParamsParamId as P, KEYS};
use crate::presets::{self, Preset};
use art::{Look, Past, Sound};
use egui::{Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Sense, Shape, Stroke, pos2, vec2};
use plan::Plan;
use shapes::{How, Paint};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};
use truce::prelude::*;
use truce_core::editor::{PluginContext, PluginContextReadF32};
use truce_egui::EguiEditor;

pub const MIN: (u32, u32) = (480, 380);
const SIZE: (u32, u32) = (1080, 680);
const MIN_TEXT: f32 = 10.5;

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
// Colour: three lights to hang it in
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub(crate) struct Page {
    pub wall: Color32,
    pub ink: Color32,
    pub panel: Color32,
    pub tile: Color32,
    pub well: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub red: Color32,
}

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

#[rustfmt::skip]
pub(crate) const PAGES: [Page; 3] = [
    // Paper.
    Page { wall: rgb(0xF2EDE1), ink: rgb(0x17161C), panel: rgb(0x17161C), tile: rgb(0x24232B), well: rgb(0x3D3B47), text: rgb(0xF2EDE1), dim: rgb(0xACA69B), red: rgb(0xD8392A) },
    // Blue.
    Page { wall: rgb(0x2A5FBD), ink: rgb(0xF6F0E2), panel: rgb(0xE4DDCB), tile: rgb(0xF6F0E2), well: rgb(0xD7CFBB), text: rgb(0x162142), dim: rgb(0x5B6071), red: rgb(0xFFC23C) },
    // Night.
    Page { wall: rgb(0x121217), ink: rgb(0xEDE7D8), panel: rgb(0x0B0B0F), tile: rgb(0x1A1A21), well: rgb(0x34343F), text: rgb(0xEDE7D8), dim: rgb(0x9C978D), red: rgb(0xF0604E) },
];

/// The colours of a picture.
#[derive(Clone, Copy)]
pub(crate) struct Scheme {
    pub ground: Color32,
    /// Hardly seen on it.
    pub shade: Color32,
    pub a: Color32,
    pub b: Color32,
    /// What one should look at.
    pub c: Color32,
    pub line: Color32,
}

/// One for each effect: its colour, and the one that goes with it.
#[rustfmt::skip]
const HUES: [(Color32, Color32); 10] = [
    (rgb(0xEE5440), rgb(0xF6BC2F)), (rgb(0x5A8DF2), rgb(0xF6BC2F)), (rgb(0xF6BC2F), rgb(0xEE5440)), (rgb(0x47B884), rgb(0xF6BC2F)), (rgb(0xF29C92), rgb(0xF6BC2F)),
    (rgb(0x9C83F0), rgb(0xF6BC2F)), (rgb(0xF58A3C), rgb(0x9CC9EA)), (rgb(0xF9DE86), rgb(0xF58A3C)), (rgb(0x8FD3B8), rgb(0xEE5440)), (rgb(0x9CC9EA), rgb(0xEE5440)),
];

/// The same ten on a light tile, where bright colours drown.
#[rustfmt::skip]
const DEEP: [u32; 10] = [0xE2452F, 0x2559C4, 0xC98A00, 0x26805A, 0xD85F50, 0x6244B8, 0xDB6A14, 0x2F3873, 0x177A66, 0x2A72A5];

const fn scheme(c: [u32; 6]) -> Scheme {
    Scheme { ground: rgb(c[0]), shade: rgb(c[1]), a: rgb(c[2]), b: rgb(c[3]), c: rgb(c[4]), line: rgb(c[5]) }
}

#[rustfmt::skip]
const PAPER: [Scheme; 10] = [
    scheme([0xE2452F, 0xD03A26, 0xF2EDE1, 0x17161C, 0xF6BC2F, 0xF2EDE1]),
    scheme([0x2559C4, 0x1F4DAE, 0x7FAEE8, 0xDCE9F5, 0xF6BC2F, 0xF2EDE1]),
    scheme([0xF6BC2F, 0xEAAE1E, 0x17161C, 0xDB3B27, 0xF2EDE1, 0x17161C]),
    scheme([0x26805A, 0x1F6E4C, 0xF2EDE1, 0x8CCBAE, 0xF6BC2F, 0xF2EDE1]),
    scheme([0xF3B0A7, 0xEBA096, 0xD63A29, 0x231A24, 0xF6BC2F, 0x231A24]),
    scheme([0x6244B8, 0x563AA6, 0xF2EDE1, 0x17161C, 0xF6BC2F, 0xF2EDE1]),
    scheme([0xF07F2E, 0xE27120, 0x17161C, 0xF2EDE1, 0x2454BC, 0x17161C]),
    scheme([0x171C3A, 0x262C52, 0xFADF8B, 0xF07F2E, 0x9CC9EA, 0xF2EDE1]),
    scheme([0xA5D8C1, 0x93CBB2, 0x17161C, 0x26805A, 0xDB3B27, 0x17161C]),
    scheme([0xA6CEEA, 0x93BFDF, 0x17161C, 0x2454BC, 0xDB3B27, 0x17161C]),
];

impl Page {
    fn scheme(&self, page: usize, k: usize) -> Scheme {
        let (hue, second) = HUES[k];
        match page {
            0 => PAPER[k],
            // A blueprint: all of them on the same blue.
            1 => {
                let (light, yellow) = (rgb(0x8DB4EC), HUES[2].0);
                let mut s = Scheme { ground: rgb(0x1B4796), shade: rgb(0x2453A6), a: self.ink, b: light, c: hue, line: self.ink };
                match k {
                    1 | 9 => s.c = second,
                    2 => (s.b, s.c) = (yellow, light),
                    4 => (s.b, s.c) = (rgb(0x0E2A62), yellow),
                    7 => (s.a, s.c) = (hue, second),
                    _ => {}
                }
                s
            }
            _ => {
                let ground = mix(rgb(0x101015), hue, 0.13);
                let b = match k {
                    // Something quiet between their two colours.
                    0 | 6 => self.ink,
                    2 => mix(second, ground, 0.22),
                    4 => mix(ground, Color32::BLACK, 0.55),
                    _ => mix(hue, ground, 0.45),
                };
                Scheme { ground, shade: mix(ground, hue, 0.10), a: hue, b, c: second, line: self.ink }
            }
        }
    }

    /// The colour of an effect, where it has to be seen on a tile.
    pub fn hue(&self, k: usize) -> Color32 {
        if luminance(self.tile) > 0.5 { rgb(DEEP[k]) } else { HUES[k].0 }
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
pub(crate) fn over(c: Color32) -> Color32 {
    let (k, w) = (rgb(0x141318), rgb(0xFBF7EC));
    if contrast(c, k) > contrast(c, w) { k } else { w }
}

// ---------------------------------------------------------------------------
// The ten
// ---------------------------------------------------------------------------

pub(crate) struct Control {
    id: P,
    name: &'static str,
    how: How,
    /// Width and height it would like, in units.
    want: (f32, f32),
    /// One sentence, exact.
    tip: &'static str,
}

/// The widest thing that a control of this unit will ever say.
const fn widest(how: How) -> &'static str {
    match how {
        How::Treadle | How::Mix | How::Disc | How::Rings | How::Depth | How::Sense | How::Cross => "100%",
        How::Size | How::Reach => "1.05 kHz",
        How::Orbit => "0.00 Hz",
        How::Rise | How::Fall => "0.00 s",
        How::Beats => "10.00 Hz",
        How::Ruler(_) => "+24.0 ct",
        How::Ladder => "7th down",
        How::Keys => "Gb",
        How::Chips(_) => "",
        How::Ways => "Unison > octave down",
        How::Loud => "–24.0 dB",
    }
}

const fn control(id: P, name: &'static str, how: How, want: (f32, f32), tip: &'static str) -> Control {
    Control { id, name, how, want, tip }
}

pub(crate) struct Effect {
    pub name: &'static str,
    words: &'static str,
    controls: &'static [Control],
}

#[rustfmt::skip]
pub(crate) const EFFECTS: [Effect; 10] = [
    Effect { name: "Bend", words: "The pitch goes where the foot goes.", controls: &[
        control(P::BendPedal, "Treadle", How::Treadle, (204.0, 140.0), "Heel at the left, toe at the right. Made to be automated."),
        control(P::BendWay, "Heel to toe", How::Ways, (300.0, 140.0), "Semitones with the heel down, and with the toe down."),
        control(P::BendMix, "Mix", How::Mix, (112.0, 140.0), "The square is what you play, the disc what comes of it. In the middle both are full."),
    ] },
    Effect { name: "Shift", words: "Another you, so many semitones away.", controls: &[
        control(P::ShiftBy, "Interval", How::Ruler(24), (440.0, 130.0), "Semitones, two octaves either way."),
        control(P::ShiftMix, "Mix", How::Mix, (150.0, 130.0), "The square is what you play, the disc the other you. In the middle both are full."),
    ] },
    Effect { name: "Detune", words: "Another you, a few cents away.", controls: &[
        control(P::DetuneBy, "Cents", How::Ruler(24), (440.0, 130.0), "Hundredths of a semitone, up to 24 either way."),
        control(P::DetuneLevel, "Level", How::Disc, (150.0, 130.0), "How loud the other you is. At its loudest it is 6 dB under what you play, which stays as it is."),
    ] },
    Effect { name: "Harmony", words: "Another you, who knows the scale.", controls: &[
        control(P::HarmonyBy, "Interval", How::Ladder, (194.0, 140.0), "Counted along the scale: a third is two notes up or down it."),
        control(P::HarmonyKey, "Key", How::Keys, (150.0, 140.0), "The note the scale starts from."),
        control(P::HarmonyScale, "Scale", How::Chips(&params::SCALES), (196.0, 140.0), "Which notes the second voice may choose from."),
        control(P::HarmonyMix, "Mix", How::Mix, (104.0, 140.0), "The square is what you play, the disc the second voice. In the middle both are full."),
    ] },
    Effect { name: "Yawn", words: "Two resonances part and meet under a foot.", controls: &[
        control(P::YawnPedal, "Treadle", How::Treadle, (260.0, 130.0), "At half way the two resonances are one. Made to be automated."),
        control(P::YawnRing, "Ring", How::Rings, (150.0, 130.0), "How long it rings: what is left after a turn of the loop."),
        control(P::YawnSize, "Size", How::Size, (190.0, 130.0), "Of the mouth: the pitch at which the two resonances meet."),
    ] },
    Effect { name: "Spiral", words: "The same two, turned by a clock that never turns back.", controls: &[
        control(P::SpiralRate, "Turns", How::Orbit, (190.0, 130.0), "How many times a second it goes round."),
        control(P::SpiralRing, "Ring", How::Rings, (190.0, 130.0), "How long it rings: what is left after a turn of the loop."),
        control(P::SpiralSize, "Size", How::Size, (210.0, 130.0), "Of the mouth: the pitch at which the two resonances meet."),
    ] },
    Effect { name: "Talk", words: "Every note you hit says a word.", controls: &[
        control(P::TalkWord, "Word", How::Chips(&params::WORDS), (92.0, 130.0), "Which way the mouth moves."),
        control(P::TalkSize, "Size", How::Size, (142.0, 130.0), "Of the mouth: the pitch at which the two resonances meet."),
        control(P::TalkSense, "Sense", How::Sense, (142.0, 130.0), "How hard you have to hit. A peak over the line says the word."),
        control(P::TalkRise, "Say", How::Rise, (126.0, 130.0), "Seconds from the beginning of the word to its end."),
        control(P::TalkFall, "Unsay", How::Fall, (126.0, 130.0), "Seconds back to the beginning."),
    ] },
    Effect { name: "Lamp", words: "Four filters around a light bulb.", controls: &[
        control(P::LampRate, "Rate", How::Orbit, (150.0, 130.0), "How many times a second the lamp breathes."),
        control(P::LampDepth, "Depth", How::Depth, (180.0, 130.0), "How far it goes between dark and bright."),
        control(P::LampWay, "Voice", How::Chips(&params::LAMPS), (96.0, 130.0), "Chorus has the dry sound beside it, Vibrato has not."),
        control(P::LampLevel, "Level", How::Disc, (150.0, 130.0), "Of what has been through the four filters."),
    ] },
    Effect { name: "Steps", words: "A narrow filter, thrown by dice.", controls: &[
        control(P::StepsRate, "In a second", How::Beats, (350.0, 130.0), "How many times a second the dice are thrown."),
        control(P::StepsReach, "Reach", How::Reach, (240.0, 130.0), "The highest place the dice can throw it to. Most throws land low."),
    ] },
    Effect { name: "Chance", words: "The same dice, a sharper filter, and it slides.", controls: &[
        control(P::ChanceRate, "In a second", How::Beats, (350.0, 130.0), "How many times a second the dice are thrown."),
        control(P::ChanceReach, "Reach", How::Reach, (240.0, 130.0), "The highest place the dice can throw it to. Most throws land low."),
    ] },
];

const HOUSE: [Control; 2] =
    [control(P::Blend, "Blend", How::Cross, (1.0, 1.0), "From the bare input at the left to the effect as a whole at the right."), control(P::Output, "Out", How::Loud, (1.0, 1.0), "Decibels, after everything. The line below it is what comes out.")];

// ---------------------------------------------------------------------------
// Type
// ---------------------------------------------------------------------------

pub(crate) fn text(pt: &egui::Painter, at: Pos2, align: Align2, s: &str, font: FontId, col: Color32, max_w: f32) -> Rect {
    let mut job = egui::text::LayoutJob::simple_singleline(s.to_owned(), font, col);
    job.wrap = egui::text::TextWrapping { max_width: max_w.max(MIN_TEXT), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    let galley = pt.layout_job(job);
    let r = align.anchor_size(at, galley.size());
    pt.galley(r.min, galley, col);
    r
}

pub(crate) fn width(pt: &egui::Painter, s: &str, font: &FontId) -> f32 {
    pt.layout_no_wrap(s.to_owned(), font.clone(), Color32::WHITE).size().x
}

// ---------------------------------------------------------------------------
// When to paint
// ---------------------------------------------------------------------------

/// Looks sixty times a second whether there is something new to see, and
/// only then has the window painted.
///
/// egui can be asked for a new picture in so many milliseconds, but the
/// framework takes any such request for "now" and paints sixty times a
/// second, sound or no sound. This thread asks instead, and it costs nothing
/// that can be measured. Every two seconds it asks for nothing: a window that
/// does not paint then is closed, and the thread ends.
#[derive(Default)]
struct Watch {
    /// The window it watches for.
    whose: u64,
    alive: Arc<AtomicBool>,
    painted: Arc<AtomicU32>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Watch {
    /// Nobody may be left running in a plug-in that a host takes away.
    fn drop(&mut self) {
        self.alive.store(false, Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Watch {
    const EVERY: Duration = Duration::from_millis(16);
    /// Looks after which it asks for nothing, and blocks missed after which
    /// the host has stopped.
    const KNOCK: u32 = 125;
    const MISSED: u32 = 20;
    const CLOSED: Duration = Duration::from_secs(7);

    fn see(&mut self, ctx: &egui::Context, live: &Arc<Live>) {
        self.painted.fetch_add(1, Relaxed);
        // A window that is opened again is another window.
        let id = egui::Id::new("window");
        let whose = ctx.data_mut(|d| {
            *d.get_temp_mut_or_insert_with(id, || {
                static NEXT: AtomicU64 = AtomicU64::new(1);
                NEXT.fetch_add(1, Relaxed)
            })
        });
        if whose != self.whose {
            self.whose = whose;
            self.alive.store(false, Relaxed);
            self.alive = Arc::default();
        }
        if self.alive.swap(true, Relaxed) {
            return;
        }
        let (alive, painted, live, ctx) = (self.alive.clone(), self.painted.clone(), live.clone(), ctx.clone());
        let started = std::thread::Builder::new().name("futureadd-watch".into()).stack_size(128 * 1024).spawn(move || Self::watch(&alive, &painted, &live, &ctx));
        if started.is_err() {
            self.alive.store(false, Relaxed);
        }
        self.thread = started.ok();
    }

    fn watch(alive: &Arc<AtomicBool>, painted: &AtomicU32, live: &Live, ctx: &egui::Context) {
        let mut seen = (live.mark(), live.beat(), painted.load(Relaxed));
        let (mut answered, mut still, mut silent) = (Instant::now(), 0, 0);
        // The other one that holds `alive` is the window.
        while alive.load(Relaxed) && Arc::strong_count(alive) > 1 {
            std::thread::sleep(Self::EVERY);
            let now = (live.mark(), live.beat(), painted.load(Relaxed));
            if now.2 != seen.2 {
                answered = Instant::now();
            }
            silent = if now.1 == seen.1 { silent + 1 } else { 0 };
            if silent == Self::MISSED {
                live.stopped();
            }
            still += 1;
            if now.0 != seen.0 || still >= Self::KNOCK {
                still = 0;
                if answered.elapsed() > Self::CLOSED {
                    break;
                }
                ctx.request_repaint();
            }
            seen = now;
        }
        alive.store(false, Relaxed);
    }
}

// ---------------------------------------------------------------------------
// The window
// ---------------------------------------------------------------------------

#[derive(Default)]
pub(crate) struct Wall {
    dressed: bool,
    open: bool,
    /// The preset it came from.
    came: Option<usize>,
    infos: Vec<ParamInfo>,
    past: Past,
    watch: Watch,
}

/// For pictures: 1 opens the sheet of presets.
#[cfg(test)]
pub(crate) static TEST_CARD: AtomicU32 = AtomicU32::new(0);

impl truce_egui::EditorUi<FutureParams> for Wall {
    fn ui(&mut self, ui: &mut egui::Ui, ctx: &Ctx) {
        let page = ctx.params().page.load().min(2) as usize;
        let pg = PAGES[page];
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
        if TEST_CARD.load(Relaxed) == 1 {
            self.open = true;
        }
        let top = f32::from_bits(crate::shell::TOP.load(Relaxed));
        let plan = Plan::new(Rect::from_min_max(pos2(all.left(), all.top() + top), all.max));
        let live = &ctx.params().live;
        let view = live.get();
        self.past.see(&view, ui.input(|i| i.time));
        let k = self.pick(ctx);
        let s = pg.scheme(page, k);
        self.stage(ui, ctx, &plan, &pg, &s, &view);
        self.rail(ui, ctx, &plan, &pg, page);
        self.panel(ui, ctx, &plan, &pg, &view);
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
        self.watch.see(ui.ctx(), live);
    }

    fn state_changed(&mut self, _ctx: &Ctx) {
        self.open = false;
    }
}

impl Wall {
    fn pick(&self, ctx: &Ctx) -> usize {
        (ctx.get_param(P::Effect) * 9.0).round() as usize
    }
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

    /// A drag that changes `id`, however it is drawn. True while it is held.
    fn pull(ui: &egui::Ui, ctx: &Ctx, resp: &egui::Response, id: P, reach: f32) -> bool {
        let raw = resp.id.with("raw");
        let now = ctx.get_param(id);
        if resp.drag_started() {
            ctx.begin_edit(id);
            ui.ctx().data_mut(|d| d.insert_temp(raw, now));
        }
        if resp.dragged() {
            let fine = if ui.input(|i| i.modifiers.shift) { 0.12 } else { 1.0 };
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

    /// Goes to where it is touched, and follows. True while it is held.
    fn point(ui: &egui::Ui, ctx: &Ctx, resp: &egui::Response, id: P, to: impl Fn(Pos2) -> Option<f64>) -> bool {
        let held = resp.id.with("held");
        let down = resp.is_pointer_button_down_on();
        let was = ui.ctx().data(|d| d.get_temp::<bool>(held)).unwrap_or(false);
        if down && !was {
            ctx.begin_edit(id);
        }
        if down
            && let Some(x) = resp.interact_pointer_pos().and_then(to)
            && (x - f64::from(ctx.get_param(id))).abs() > 1e-4
        {
            ctx.set_param(id, x);
        }
        if was && !down {
            ctx.end_edit(id);
        }
        if was != down {
            ui.ctx().data_mut(|d| d.insert_temp(held, down));
        }
        down
    }

    fn stage(&mut self, ui: &egui::Ui, ctx: &Ctx, plan: &Plan, pg: &Page, s: &Scheme, v: &View) {
        let r = plan.stage;
        let c = ctx.params().controls();
        let live = v.kind == c.kind && c.on && !v.asleep && v.shown > 0.02;
        let mut s = *s;
        if !c.on {
            // Taken down: a pencil sketch of itself.
            let grey = |c: Color32| mix(c, pg.wall, 0.72);
            s = Scheme { ground: pg.wall, shade: mix(pg.wall, pg.ink, 0.05), a: grey(s.a), b: grey(s.b), c: grey(s.c), line: mix(pg.wall, pg.ink, 0.45) };
            for c in [&mut s.a, &mut s.b, &mut s.c] {
                if contrast(*c, s.ground) < 1.15 {
                    *c = mix(pg.wall, pg.ink, 0.14);
                }
            }
        }
        let pt = ui.painter().with_clip_rect(r);
        pt.rect_filled(r, CornerRadius::ZERO, s.ground);
        let sound = Sound::new(&ctx.params().live, v);
        art::picture(&pt, r, &Look { c: &c, v, sound: &sound, past: &self.past, s, live, time: ui.input(|i| i.time), u: plan.u, font: plan.font(14.0) });
    }

    fn rail(&mut self, ui: &egui::Ui, ctx: &Ctx, plan: &Plan, pg: &Page, page: usize) {
        let now = self.pick(ctx);
        let on = ctx.get_param(P::On) > 0.5;
        let whole = plan.rail.iter().fold(Rect::NOTHING, |a, b| a.union(*b));
        let resp = ui.interact(whole, ui.id().with("rail"), Sense::click_and_drag());
        // One finger can go down the whole of it.
        Self::point(ui, ctx, &resp, P::Effect, |p| plan.rail.iter().position(|r| r.contains(p)).map(|i| i as f64 / 9.0));
        let hover = resp.hover_pos();
        let v = plan.v;
        for (i, r) in plan.rail.iter().enumerate() {
            let s = pg.scheme(page, i);
            let chosen = i == now;
            let hot = hover.is_some_and(|p| r.contains(p));
            let pt = ui.painter();
            // The one that is chosen belongs to the picture.
            let (back, ink, dot) = if chosen && on {
                (s.ground, if page == 0 { s.line } else { s.a }, if contrast(s.c, s.ground) < 1.4 { s.a } else { s.c })
            } else if chosen {
                (mix(pg.wall, pg.ink, 0.12), pg.ink, pg.ink)
            } else if hot {
                (mix(pg.wall, s.ground, if page == 0 { 0.35 } else { 0.8 }), pg.ink, pg.ink)
            } else {
                (pg.wall, pg.ink, pg.ink)
            };
            pt.rect_filled(*r, CornerRadius::ZERO, back);
            let quiet = if chosen || hot { 1.0 } else { 0.82 };
            let (ink, dot) = (art::fade(ink, quiet), art::fade(dot, quiet));
            let kind = Kind::of(i);
            if plan.beside {
                let side = (0.74 * r.height()).min(0.31 * r.width());
                let sign = Rect::from_center_size(pos2(r.left() + 10.0 * v + 0.5 * side, r.center().y), vec2(side, side));
                art::sign(pt, sign, kind, ink, dot);
                text(pt, pos2(sign.right() + 10.0 * v, r.center().y), Align2::LEFT_CENTER, EFFECTS[i].name, plan.bold(16.0), ink, r.right() - sign.right() - 11.0 * v);
            } else {
                let side = (0.54 * r.height()).min(0.70 * r.width());
                let sign = Rect::from_center_size(pos2(r.center().x, r.top() + 0.40 * r.height()), vec2(side, side));
                art::sign(pt, sign, kind, ink, dot);
                text(pt, pos2(r.center().x, r.bottom() - 0.15 * r.height()), Align2::CENTER_CENTER, EFFECTS[i].name, plan.font(13.0), ink, r.width());
            }
        }
    }

    fn panel(&mut self, ui: &mut egui::Ui, ctx: &Ctx, plan: &Plan, pg: &Page, view: &View) {
        let k = self.pick(ctx);
        let effect = &EFFECTS[k];
        let on = ctx.get_param(P::On) > 0.5;
        let hue = if on { pg.hue(k) } else { mix(pg.well, pg.dim, 0.75) };
        let v = plan.v;
        ui.painter().rect_filled(plan.panel, CornerRadius::ZERO, pg.panel);
        // Whose controls these are.
        {
            let r = plan.who;
            let pt = ui.painter();
            let (w, h) = (46.0 * v, 23.0 * v);
            let sw = if plan.line { Rect::from_min_size(pos2(r.right() - w - 4.0 * v, r.center().y - 0.5 * h), vec2(w, h)) } else { Rect::from_min_size(pos2(r.left() + 10.0 * v, r.bottom() - h - 9.0 * v), vec2(w, h)) };
            if plan.line {
                let t = text(pt, pos2(r.left() + 5.0 * v, r.center().y), Align2::LEFT_CENTER, effect.name, plan.bold(24.0), pg.text, 0.5 * r.width());
                let label = plan.font(13.5);
                let from = t.right() + 12.0 * v;
                let room = sw.left() - 34.0 * v - from;
                if room > width(pt, effect.words, &label) {
                    text(pt, pos2(from, r.center().y + 1.0 * v), Align2::LEFT_CENTER, effect.words, label, pg.dim, room);
                }
                text(pt, pos2(sw.left() - 7.0 * v, sw.center().y), Align2::RIGHT_CENTER, if on { "On" } else { "Off" }, plan.font(14.0), pg.dim, 40.0 * v);
            } else {
                let t = text(pt, pos2(r.left() + 10.0 * v, r.top() + 4.0 * v), Align2::LEFT_TOP, effect.name, plan.bold(33.0), pg.text, r.width() - 12.0 * v);
                let g = pt.layout(effect.words.to_owned(), plan.font(14.5), pg.dim, r.width() - 22.0 * v);
                if t.bottom() + g.size().y < sw.top() {
                    pt.galley(pos2(r.left() + 10.0 * v, t.bottom() + 3.0 * v), g, pg.dim);
                }
                text(pt, pos2(sw.right() + 9.0 * v, sw.center().y), Align2::LEFT_CENTER, if on { "On" } else { "Off" }, plan.font(14.5), pg.dim, 40.0 * v);
            }
            let hit = Rect::from_min_max(pos2(sw.left() - if plan.line { 34.0 * v } else { 6.0 * v }, sw.top()), pos2(sw.right() + if plan.line { 4.0 } else { 44.0 * v }, sw.bottom())).expand2(vec2(0.0, 6.0));
            let resp = ui.interact(hit, ui.id().with("switch"), Sense::click()).on_hover_text("Off lets the bare input through");
            if resp.clicked() {
                ctx.automate(P::On, if on { 0.0 } else { 1.0 });
            }
            let pt = ui.painter();
            pt.rect_filled(sw, CornerRadius::ZERO, if on { hue } else { pg.well });
            let d = 0.5 * h - 3.0 * v;
            pt.circle_filled(pos2(if on { sw.right() - 0.5 * h } else { sw.left() + 0.5 * h }, sw.center().y), d, if on { over(hue) } else { pg.dim });
        }
        let gap = 5.0 * v;
        let want: Vec<(f32, f32)> = effect.controls.iter().map(|c| (c.want.0 * v, c.want.1 * v)).collect();
        for (c, r) in effect.controls.iter().zip(plan::rows(plan.tiles, gap, &want)) {
            self.control(ui, ctx, plan, pg, r, c, hue, view);
        }
        let quiet = mix(pg.text, pg.tile, 0.12);
        for (c, r) in HOUSE.iter().zip(plan.house) {
            self.control(ui, ctx, plan, pg, r, c, quiet, view);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn control(&mut self, ui: &mut egui::Ui, ctx: &Ctx, plan: &Plan, pg: &Page, r: Rect, c: &Control, hue: Color32, view: &View) {
        let v = plan.v;
        let resp = ui.interact(r, ui.id().with(("control", u32::from(c.id))), Sense::click_and_drag());
        let pt = ui.painter().with_clip_rect(r.expand(1.0));
        let (label, bold, small) = (plan.font(14.0), plan.bold(16.0), plan.font(13.0));
        let pad = 9.0 * v;
        let value = match c.how {
            How::Chips(_) => String::new(),
            How::Ways => BENDS[(ctx.get_param(c.id) * 15.0).round() as usize].0.to_owned(),
            _ => ctx.format_param(c.id),
        };
        let line = 1.32 * bold.size.max(label.size);
        let inner = r.shrink2(vec2(pad, 0.0));
        let value = value.replace('-', "–");
        // Name and value on one line, if there is always room for both.
        let both = width(&pt, c.name, &label) + width(&pt, widest(c.how), &bold) + 7.0 * v <= inner.width();
        let top = r.top() + 5.0 * v;
        let low = if both || value.is_empty() { r.bottom() - 9.0 * v } else { r.bottom() - 4.0 * v - line };
        let area = Rect::from_min_max(pos2(inner.left(), top + line + 5.0 * v), pos2(inner.right(), low));
        // Room for the line under the wedge.
        let area = if c.how == How::Loud { Rect::from_min_max(area.min, area.max - vec2(0.0, 7.0 * v)) } else { area };
        let held = if c.how.pointed() {
            let u = v;
            Self::point(ui, ctx, &resp, c.id, |p| shapes::pointed(c.how, area, p, u))
        } else {
            Self::pull(ui, ctx, &resp, c.id, 190.0)
        };
        if resp.double_clicked() && !matches!(c.how, How::Chips(_) | How::Ways | How::Keys | How::Ladder) {
            ctx.automate(c.id, self.default_of(c.id));
        }
        let hot = held || resp.hovered();
        pt.rect_filled(r, CornerRadius::ZERO, if hot { mix(pg.tile, pg.text, 0.05) } else { pg.tile });
        text(&pt, pos2(inner.left(), top + 0.5 * line), Align2::LEFT_CENTER, c.name, label, pg.dim, inner.width());
        if !value.is_empty() {
            let (at, align) = if both { (pos2(inner.right(), top + 0.5 * line), Align2::RIGHT_CENTER) } else { (pos2(inner.left(), low + 0.5 * line), Align2::LEFT_CENTER) };
            text(&pt, at, align, &value, bold.clone(), pg.text, inner.width());
        }
        let x = ctx.get_param(c.id);
        let ends = (c.id == P::BendPedal).then(|| {
            let (_, heel, toe) = BENDS[(ctx.get_param(P::BendWay) * 15.0).round() as usize];
            [shapes::signed(heel), shapes::signed(toe)]
        });
        // A clock stands at twelve while nothing is heard.
        let clock = -0.25
            + match c.id {
                P::SpiralRate if view.kind == Kind::Spiral && !view.asleep => view.angle,
                P::LampRate if view.kind == Kind::Lamp && !view.asleep => view.clock,
                _ => 0.0,
            };
        let loud = if c.how == How::Loud { ((20.0 * view.output.max(1e-6).log10() + 54.0) / 54.0).clamp(0.0, 1.0) } else { 0.0 };
        shapes::draw(&pt, c.how, area, x, &Paint { hue, tile: pg.tile, well: pg.well, text: pg.text, dim: pg.dim, u: v, font: small, clock, loud, ends });
        if !held {
            resp.on_hover_text_at_pointer(c.tip);
        }
    }

    fn bar(&mut self, ui: &mut egui::Ui, ctx: &Ctx, plan: &Plan, pg: &Page) {
        let v = plan.v;
        // The mark: a square, a disc, and a plus where they meet.
        {
            let pt = ui.painter();
            let r = plan.logo;
            let d = 10.0 * v;
            let c = pos2(r.left() + 1.8 * d, r.center().y);
            pt.rect_filled(Rect::from_center_size(c + vec2(-0.55, 0.35) * d, vec2(1.7, 1.7) * d), CornerRadius::ZERO, HUES[2].0);
            pt.circle_filled(c + vec2(0.55, -0.35) * d, 0.95 * d, HUES[0].0);
            pt.line_segment([c - vec2(1.75, 0.0) * d, c + vec2(1.95, 0.0) * d], Stroke::new(2.6 * v, pg.ink));
            pt.line_segment([c - vec2(0.0, 1.6) * d, c + vec2(0.0, 1.6) * d], Stroke::new(2.6 * v, pg.ink));
            text(pt, pos2(c.x + 2.9 * d, c.y), Align2::LEFT_CENTER, "FutureAdd", plan.bold(22.0), pg.ink, r.right() - c.x - 2.9 * d);
        }
        let lib = presets::library();
        let r = plan.preset;
        let side = r.height().min(40.0 * v);
        for (left, by) in [(true, lib.len() - 1), (false, 1)] {
            let b = if left { Rect::from_min_size(r.min, vec2(side, r.height())) } else { Rect::from_min_size(pos2(r.right() - side, r.top()), vec2(side, r.height())) };
            let resp = ui.interact(b, ui.id().with(("step", left)), Sense::click());
            if resp.clicked() {
                let to = self.came.map_or(0, |c| (c + by) % lib.len());
                self.load(ctx, to);
            }
            let (c, h, d) = (b.center(), 7.5 * v, if left { -1.0 } else { 1.0 });
            ui.painter().add(Shape::convex_polygon(vec![c + vec2(-0.6 * d * h, -h), c + vec2(0.8 * d * h, 0.0), c + vec2(-0.6 * d * h, h)], if resp.hovered() { pg.red } else { pg.ink }, Stroke::NONE));
        }
        let mid = r.shrink2(vec2(side, 0.0));
        let resp = ui.interact(mid, ui.id().with("preset"), Sense::click());
        if resp.clicked() {
            self.open = !self.open;
        }
        let cur = self.current(ctx);
        self.came = cur.or(self.came);
        let name = match (cur, self.came) {
            (Some(i), _) => lib[i].name.clone(),
            (None, Some(i)) => format!("{} *", lib[i].name),
            (None, None) => "Presets".into(),
        };
        let hot = resp.hovered() || self.open;
        let t = text(ui.painter(), mid.center(), Align2::CENTER_CENTER, &name, plan.bold(21.0), if hot { pg.red } else { pg.ink }, mid.width() - 4.0);
        ui.painter().line_segment([pos2(t.left(), t.bottom() + 0.5), pos2(t.right(), t.bottom() + 0.5)], Stroke::new(1.6 * v, if hot { pg.red } else { pg.ink }));

        // Another light, and silence.
        let [light, mute] = plan.tools;
        let resp = ui.interact(light, ui.id().with("light"), Sense::click()).on_hover_text("Paper, blue or night");
        if resp.clicked() {
            let p = &ctx.params().page;
            p.store((p.load() + 1) % 3);
        }
        let (c, d) = (light.center(), 9.5 * v);
        let ink = if resp.hovered() { pg.red } else { pg.ink };
        ui.painter().circle_stroke(c, d - 1.0 * v, Stroke::new(2.0 * v, ink));
        let mut half = art::arc_points(c, d - 0.4, -0.25, 0.25);
        half.push(half[0]);
        art::poly(ui.painter(), half, ink);
        let muted = ctx.params().live.muted.load(Relaxed);
        let resp = ui.interact(mute, ui.id().with("mute"), Sense::click()).on_hover_text(if muted { "Muted. Touch to be heard" } else { "Mute" });
        if resp.clicked() {
            ctx.params().live.muted.store(!muted, Relaxed);
        }
        // A loudspeaker, crossed out when it is.
        let c = mute.center();
        let ink = if muted || resp.hovered() { pg.red } else { pg.ink };
        let p = |x: f32, y: f32| c + vec2(x, y) * d;
        let pt = ui.painter();
        pt.rect_filled(Rect::from_min_max(p(-0.95, -0.38), p(-0.30, 0.38)), CornerRadius::ZERO, ink);
        art::poly(pt, vec![p(-0.45, -0.38), p(0.15, -0.92), p(0.15, 0.92), p(-0.45, 0.38)], ink);
        if muted {
            for k in [-1.0, 1.0] {
                pt.line_segment([p(0.42, -0.34 * k), p(1.10, 0.34 * k)], Stroke::new(2.0 * v, ink));
            }
            text(pt, pos2(plan.tools[0].left() - 4.0, c.y), Align2::RIGHT_CENTER, "Muted", plan.font(13.0), pg.red, 80.0);
        } else {
            for k in [0.62, 1.05] {
                art::arc(pt, p(0.05, 0.0), k * d, -0.12, 0.12, 1.8 * v, ink);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::engine::Engine;
    use egui::{Event, Modifiers, PointerButton};
    use std::sync::Mutex;
    use truce_core::editor::ClosureBridge;
    use truce_egui::EditorUi;

    /// The window, without a screen, and somebody with a mouse in front of it.
    struct Room {
        egui: egui::Context,
        wall: Wall,
        ctx: Ctx,
        params: Arc<FutureParams>,
        size: (f32, f32),
        time: f64,
        /// Edits that were begun and not ended, and all of them.
        open: Arc<Mutex<(Vec<u32>, usize)>>,
        shapes: usize,
    }

    impl Room {
        fn new(w: f32, h: f32) -> Self {
            let params = Arc::new(FutureParams::new());
            let open = Arc::new(Mutex::new((Vec::new(), 0)));
            let (a, b, c, d) = (params.clone(), params.clone(), params.clone(), params.clone());
            let (o1, o2, o3) = (open.clone(), open.clone(), open.clone());
            let bridge = ClosureBridge {
                begin_edit: Box::new(move |id| {
                    let mut o = o1.lock().unwrap();
                    assert!(!o.0.contains(&id), "begun twice");
                    o.0.push(id);
                    o.1 += 1;
                }),
                set_param: Box::new(move |id, x| {
                    assert!(o2.lock().unwrap().0.contains(&id), "changed without being touched");
                    a.set_normalized(id, x);
                }),
                end_edit: Box::new(move |id| {
                    let mut o = o3.lock().unwrap();
                    let i = o.0.iter().position(|x| *x == id).expect("ended without having begun");
                    o.0.remove(i);
                }),
                request_resize: Box::new(|_, _| false),
                get_param: Box::new(move |id| b.get_normalized(id).unwrap()),
                get_param_plain: Box::new(move |id| c.get_plain(id).unwrap()),
                format_param: Box::new(move |id| d.format_value(id, d.get_plain(id).unwrap()).unwrap()),
                get_meter: Box::new(|_| 0.0),
                get_state: Box::new(Vec::new),
                set_state: Box::new(|_| {}),
                transport: Box::new(|| None),
            };
            let ctx = PluginContext::from_closures(bridge, params.clone()).with_params(params.clone());
            let mut r = Self { egui: egui::Context::default(), wall: Wall::default(), ctx, params, size: (w, h), time: 0.0, open, shapes: 0 };
            r.frame(vec![]);
            r.frame(vec![]);
            r
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.time += 1.0 / 60.0;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(self.size.0, self.size.1))), time: Some(self.time), events, focused: true, ..Default::default() };
            let (wall, ctx) = (&mut self.wall, &self.ctx);
            let out = self.egui.run_ui(input, |ui| wall.ui(ui, ctx));
            self.shapes = self.egui.tessellate(out.shapes, 2.0).iter().map(|p| if let egui::epaint::Primitive::Mesh(m) = &p.primitive { m.vertices.len() } else { 0 }).sum();
        }
        fn button(&mut self, at: Pos2, pressed: bool) {
            self.frame(vec![Event::PointerMoved(at), Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
        }
        fn click(&mut self, at: Pos2) {
            self.button(at, true);
            self.button(at, false);
            self.frame(vec![]);
        }
        fn drag(&mut self, from: Pos2, to: Pos2) {
            self.button(from, true);
            for i in 1..=8 {
                self.frame(vec![Event::PointerMoved(from.lerp(to, i as f32 / 8.0))]);
            }
            self.button(to, false);
            self.frame(vec![]);
        }
        fn plan(&self) -> Plan {
            Plan::new(Rect::from_min_size(Pos2::ZERO, vec2(self.size.0, self.size.1)))
        }
        fn get(&self, id: P) -> f64 {
            self.params.get_normalized(id.into()).unwrap()
        }
        fn put_down(&self) {
            assert!(self.open.lock().unwrap().0.is_empty(), "something is still held");
        }
    }

    const ROOMS: [(f32, f32); 4] = [(1080.0, 680.0), (480.0, 380.0), (640.0, 1080.0), (1400.0, 420.0)];

    #[test]
    fn an_effect_is_chosen_by_touching_its_sign() {
        for (w, h) in ROOMS {
            let mut r = Room::new(w, h);
            let rail = r.plan().rail;
            for i in [3, 0, 9, 5, 1] {
                r.click(rail[i].center());
                assert_eq!((r.get(P::Effect) * 9.0).round() as usize, i, "{w}x{h}");
            }
            // One finger down the whole of it.
            r.drag(rail[1].center(), rail[4].center());
            assert_eq!((r.get(P::Effect) * 9.0).round() as usize, 4, "{w}x{h}");
            r.put_down();
        }
    }

    #[test]
    fn every_control_does_what_the_mouse_says() {
        for (w, h) in ROOMS {
            let mut r = Room::new(w, h);
            let plan = r.plan();
            for (k, e) in EFFECTS.iter().enumerate() {
                r.click(plan.rail[k].center());
                let want: Vec<(f32, f32)> = e.controls.iter().map(|c| (c.want.0 * plan.v, c.want.1 * plan.v)).collect();
                let tiles = plan::rows(plan.tiles, 5.0 * plan.v, &want);
                for (c, t) in e.controls.iter().chain(&HOUSE).zip(tiles.into_iter().chain(plan.house)) {
                    let (before, edits) = (r.get(c.id), r.open.lock().unwrap().1);
                    if c.how.pointed() {
                        // Somewhere else in it there is something else.
                        let mut seen = vec![before];
                        for p in [(0.2, 0.45), (0.8, 0.45), (0.3, 0.8), (0.7, 0.8), (0.5, 0.35)] {
                            r.click(t.min + t.size() * vec2(p.0, p.1));
                            seen.push(r.get(c.id));
                        }
                        assert!(seen.iter().any(|x| (x - before).abs() > 0.05), "{w}x{h}: {} of {} stays at {before}", c.name, e.name);
                    } else {
                        let by = if before > 0.5 { -40.0 } else { 40.0 };
                        r.drag(t.center(), t.center() + vec2(0.0, -by));
                        let moved = r.get(c.id) - before;
                        assert!(moved * f64::from(by) > 0.0 && (0.1..0.3).contains(&moved.abs()), "{w}x{h}: {} of {} went from {before} by {moved}", c.name, e.name);
                    }
                    assert!(r.open.lock().unwrap().1 > edits);
                    r.put_down();
                }
            }
        }
    }

    #[test]
    fn a_double_click_puts_a_control_back() {
        let mut r = Room::new(1080.0, 680.0);
        let c = r.plan().house[1].center();
        r.drag(c, c - vec2(0.0, 30.0));
        assert!((r.get(P::Output) - 24.0 / 36.0).abs() > 0.05);
        r.time += 1.0;
        r.click(c);
        r.click(c);
        assert!((r.get(P::Output) - 24.0 / 36.0).abs() < 1e-6, "{}", r.get(P::Output));
        r.put_down();
    }

    #[test]
    fn every_preset_can_be_reached_and_the_arrows_go_round() {
        for (w, h) in [(1080.0, 680.0), (640.0, 1080.0), (480.0, 380.0)] {
            let mut r = Room::new(w, h);
            let plan = r.plan();
            let mut seen = std::collections::BTreeSet::new();
            let families = if h < 400.0 { 10 } else { 1 };
            for f in 0..families {
                let mut y = plan.preset.bottom() + 20.0;
                while y < h - 12.0 {
                    for x in [0.55, 0.85, 0.05, 0.25, 0.45, 0.65].map(|x| 20.0 * plan.v + x * (w - 40.0 * plan.v)) {
                        r.click(plan.preset.center());
                        assert!(r.wall.open);
                        if families > 1 {
                            // Its family first.
                            let list = Rect::from_min_max(pos2(28.0 * plan.v, plan.preset.bottom() + 18.0 * plan.v), pos2(w, h - 18.0 * plan.v));
                            r.click(pos2(60.0, list.top() + list.height() * (f as f32 + 0.5) / 10.0));
                        }
                        r.click(pos2(x, y));
                        if r.wall.open {
                            r.wall.open = false;
                        } else {
                            seen.extend(r.wall.current(&r.ctx));
                        }
                    }
                    y += 14.0;
                }
            }
            assert_eq!(seen.len(), presets::library().len(), "{w}x{h}");
            r.put_down();
        }
        let mut r = Room::new(1080.0, 680.0);
        let p = r.plan().preset;
        for i in 0..3 {
            r.click(pos2(p.right() - 12.0, p.center().y));
            assert_eq!(r.wall.current(&r.ctx), Some(i));
        }
        for i in [1, 0, presets::library().len() - 1] {
            r.click(pos2(p.left() + 12.0, p.center().y));
            assert_eq!(r.wall.current(&r.ctx), Some(i));
        }
    }

    #[test]
    fn the_switch_the_light_and_the_mute() {
        for (w, h) in ROOMS {
            let mut r = Room::new(w, h);
            let p = r.plan();
            let sw = if p.line { pos2(p.who.right() - 26.0 * p.v, p.who.center().y) } else { pos2(p.who.left() + 30.0, p.who.bottom() - 20.0) };
            r.click(sw);
            assert!(r.get(P::On) < 0.5, "{w}x{h}");
            r.click(sw);
            assert!(r.get(P::On) > 0.5);
            r.click(p.tools[0].center());
            assert_eq!(r.params.page.load(), 1);
            r.click(p.tools[1].center());
            assert!(r.params.live.muted.load(Relaxed));
            r.put_down();
        }
    }

    /// The point of [`Watch`]: nothing is painted while nothing happens.
    #[test]
    fn it_is_painted_when_there_is_something_new_and_not_otherwise() {
        let mut r = Room::new(1080.0, 680.0);
        for _ in 0..4 {
            r.frame(vec![]);
        }
        let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
        wait(700);
        assert!(!r.egui.has_requested_repaint(), "it wants to be painted in silence: {:?}", r.egui.repaint_causes());
        let v = View { input: 0.1, ..View::default() };
        r.params.live.put(&v);
        wait(120);
        assert!(r.egui.has_requested_repaint(), "it did not see the sound");
        for _ in 0..3 {
            r.frame(vec![]);
        }
        // The host stops asking: once more, for the line that lies down.
        wait(700);
        assert!(r.params.live.get().asleep);
        assert!(r.egui.has_requested_repaint());
        for _ in 0..3 {
            r.frame(vec![]);
        }
        wait(300);
        assert!(!r.egui.has_requested_repaint());
        // Closed, and forgotten: its thread goes too.
        let alive = Arc::downgrade(&r.wall.watch.alive);
        assert!(alive.upgrade().is_some_and(|a| a.load(Relaxed)));
        let t = Instant::now();
        drop(r);
        assert!(alive.upgrade().is_none() && t.elapsed() < Duration::from_millis(60));
    }

    #[test]
    fn the_picture_remembers_the_last_steps_and_notes() {
        let mut p = Past::default();
        let mut e = Engine::new(48_000.0);
        let mut c = FutureParams::new().controls();
        c.kind = Kind::Steps;
        let x: Vec<f32> = (0..48_000).map(|i| 0.2 * (i as f32 * 0.03).sin()).collect();
        let mut heard = Vec::new();
        for (i, x) in x.chunks(256).enumerate() {
            let (mut l, mut r) = (x.to_vec(), x.to_vec());
            let before = e.view.steps;
            e.process(&c, &mut l, &mut r);
            if e.view.steps != before {
                heard.push(e.view.place / crate::dsp::steps::highest(false));
            }
            p.see(&e.view, i as f64 * 0.0053);
        }
        assert!(heard.len() >= 7);
        let seen: Vec<f32> = (0..heard.len()).rev().map(|i| p.place(i, 0.0).unwrap()).collect();
        assert_eq!(seen, heard);
    }

    /// `cargo test --release --lib what_a_picture_costs -- --ignored --nocapture`
    #[test]
    #[ignore = "a measurement"]
    fn what_a_picture_costs() {
        let x = crate::hand::guitar(48_000.0);
        let mut r = Room::new(1080.0, 680.0);
        for (k, name) in EFFECTS.iter().enumerate() {
            r.params.set_normalized(P::Effect.into(), k as f64 / 9.0);
            let (mut e, c) = (Engine::new(48_000.0), r.params.controls());
            let mut spent = Duration::ZERO;
            let mut n = 0;
            for b in x[..96_000].chunks(800) {
                let (mut left, mut right) = (b.to_vec(), b.to_vec());
                e.process(&c, &mut left, &mut right);
                for (x, y) in b.iter().zip(&left).step_by(16) {
                    r.params.live.draw(*x, *y);
                }
                r.params.live.put(&e.view);
                let t = Instant::now();
                r.frame(vec![]);
                spent += t.elapsed();
                n += 1;
            }
            println!("{:8} {:.2} ms a picture, {} vertices", name.name, 1e3 * spent.as_secs_f64() / f64::from(n), r.shapes);
        }
    }

    #[test]
    fn type_and_shapes_can_be_told_from_what_is_behind_them() {
        for (i, p) in PAGES.iter().enumerate() {
            for (n, a, b, least) in [("ink", p.ink, p.wall, 5.0), ("text", p.text, p.tile, 10.0), ("dim", p.dim, p.tile, 4.9), ("dim on the panel", p.dim, p.panel, 4.5), ("choice", p.text, p.well, 7.0), ("alarm", p.red, p.wall, 3.4)] {
                assert!(contrast(a, b) >= least, "page {i}, {n}: {:.1}", contrast(a, b));
            }
            for (k, e) in EFFECTS.iter().enumerate() {
                let h = p.hue(k);
                assert!(contrast(over(h), h) >= 4.5, "page {i}, on the colour of {}: {:.1}", e.name, contrast(over(h), h));
                assert!(contrast(h, p.tile) >= 2.4 && contrast(h, p.well) >= 1.6, "page {i}, {} on a tile: {:.1} {:.1}", e.name, contrast(h, p.tile), contrast(h, p.well));
                let s = p.scheme(i, k);
                // The eyes of Yawn are in its mouth, and that is behind its
                // lips; all else is on the ground.
                let (b, c) = if k == 4 { (s.a, s.b) } else { (s.ground, s.ground) };
                for (n, x, y) in [("a", s.a, s.ground), ("b", s.b, b), ("c", s.c, c), ("line", s.line, s.ground)] {
                    assert!(contrast(x, y) >= 1.45, "page {i}, {} {n}: {:.2}", e.name, contrast(x, y));
                }
            }
        }
    }

    #[test]
    fn every_control_is_on_exactly_one_panel() {
        let mut all: Vec<u32> = EFFECTS.iter().flat_map(|e| e.controls).chain(&HOUSE).map(|c| c.id.into()).collect();
        all.extend([P::Effect, P::On].map(u32::from));
        all.sort_unstable();
        let mut want: Vec<u32> = KEYS.iter().map(|(_, id)| (*id).into()).collect();
        want.sort_unstable();
        assert_eq!(all, want);
    }
}
