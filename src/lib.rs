//! FutureAdd: a colour machine for guitars, keys and voices.
//!
//! The sound is in [`dsp`], one file per thing that happens; the picture is
//! in [`ui`]; this file introduces them to the host.

#![allow(clippy::needless_range_loop)]

pub mod denormals;
pub mod dsp;
pub mod hand;
pub mod params;
pub mod presets;
pub mod scope;
pub mod shell;
pub mod ui;

use dsp::V;
use dsp::engine::Engine;
use params::FutureParams;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use truce::prelude::*;
use truce_core::bus::{BusLayout, ChannelConfig};

#[derive(Default)]
pub struct FutureState {
    engine: Option<Engine>,
    hush: u32,
    mute_seen: u32,
    mute: f64,
    every: f64,
}

pub struct FutureAdd;

impl PluginLogic for FutureAdd {
    type Params = FutureParams;
    type DspState = FutureState;

    fn bus_layouts() -> Vec<BusLayout> {
        vec![BusLayout::stereo(), BusLayout::new().with_input("Main", ChannelConfig::Mono).with_output("Main", ChannelConfig::Stereo), BusLayout::mono()]
    }

    fn reset(state: &mut Self::DspState, params: &Self::Params, config: &AudioConfig) {
        match &mut state.engine {
            Some(e) if (e.rate() - config.sample_rate).abs() < 0.5 => e.clear(),
            e => *e = Some(Engine::new(config.sample_rate)),
        }
        state.hush = params.scope.hush.load(Relaxed);
        state.mute = if params.scope.muted.load(Relaxed) { 0.0 } else { 1.0 };
    }

    fn latency(_: &Self::DspState) -> u32 {
        Engine::latency()
    }

    fn tail(state: &Self::DspState) -> u32 {
        // A self-singing echo has no end; hosts are told a long minute.
        state.engine.as_ref().map_or(0, |e| (60.0 * e.rate()) as u32)
    }

    fn process(state: &mut Self::DspState, params: &Self::Params, buffer: &mut AudioBuffer, _events: &EventList, context: &mut ProcessContext) -> ProcessStatus {
        let _ftz = denormals::NoDenormals::new();
        let Some(engine) = state.engine.as_mut() else { return ProcessStatus::Normal };
        let scope = &params.scope;
        let c = params.controls();
        let hush = scope.hush.load(Relaxed);
        if hush != state.hush {
            state.hush = hush;
            engine.clear();
        }
        shell::apply_mute(&mut state.mute_seen, scope);
        let open = if scope.muted.load(Relaxed) { 0.0 } else { 1.0 };
        let bpm = if context.transport.tempo > 1.0 { context.transport.tempo } else { 120.0 };
        let mono_in = buffer.num_input_channels() == 1;
        let mono_out = buffer.num_output_channels() == 1;
        let slope = 1.0 / (0.008 * engine.rate());
        // Some three thousand points a second for the line on the wall.
        let look = 3_000.0 / engine.rate();
        let (mute, every) = (&mut state.mute, &mut state.every);
        buffer.for_each_frame_io::<2, 2, _>(|i, o| {
            // One NaN would live in the echo for ever: it enters as silence.
            let clean = |x: f32| if x.is_finite() { f64::from(x.clamp(-8.0, 8.0)) } else { 0.0 };
            let l = clean(i[0]);
            let x = V([l, if mono_in { l } else { clean(i[1]) }]);
            let y = engine.step(&c, bpm, x);
            *mute = if *mute < open { (*mute + slope).min(open) } else { (*mute - slope).max(open) };
            let y = y * *mute;
            *every += look;
            if *every >= 1.0 {
                *every -= 1.0;
                scope.draw(x, y);
            }
            if mono_out {
                o[0] = y.mid() as f32;
            } else {
                o[0] = y.0[0] as f32;
                o[1] = y.0[1] as f32;
            }
        });
        scope.put(&engine.shown);
        ProcessStatus::Normal
    }

    fn editor(params: Arc<Self::Params>) -> Box<dyn Editor> {
        ui::editor(params)
    }
}

truce::plugin! {
    logic: FutureAdd,
    params: FutureParams,
}

truce::enable_rt_paranoid!();

#[cfg(test)]
mod tests;
