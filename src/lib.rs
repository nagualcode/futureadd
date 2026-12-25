//! FutureAdd: ten effects of a guitar processor, one at a time.
//!
//! The sound is in [`dsp`], one file per machine; the picture is in [`ui`];
//! this file introduces them to the host.

pub mod denormals;
pub mod dsp;
pub mod hand;
pub mod live;
pub mod params;
pub mod presets;
pub mod shell;
pub mod ui;

use dsp::engine::Engine;
use params::FutureParams;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use truce::prelude::*;
use truce_core::bus::{BusLayout, ChannelConfig};

/// Samples handed to the engine at a time.
const BLOCK: usize = 256;

pub struct FutureState {
    engine: Option<Box<Engine>>,
    left: [f32; BLOCK],
    right: [f32; BLOCK],
    /// 1 open, 0 muted.
    open: f32,
    mute_seen: u32,
    /// Samples to the next point of the picture's line.
    every: usize,
    next: usize,
}

impl Default for FutureState {
    fn default() -> Self {
        Self { engine: None, left: [0.0; BLOCK], right: [0.0; BLOCK], open: 1.0, mute_seen: 0, every: 16, next: 0 }
    }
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
            Some(e) if (e.rate() - config.sample_rate).abs() < 0.5 => e.reset(),
            e => *e = Some(Box::new(Engine::new(config.sample_rate))),
        }
        state.open = if params.live.muted.load(Relaxed) { 0.0 } else { 1.0 };
        state.every = (config.sample_rate / 3_000.0).round().max(1.0) as usize;
        state.next = 0;
    }

    fn tail(state: &Self::DspState) -> u32 {
        // The longest that anything rings once the input has stopped.
        state.engine.as_ref().map_or(0, |e| (0.25 * e.rate()) as u32)
    }

    fn process(state: &mut Self::DspState, params: &Self::Params, buffer: &mut AudioBuffer, _events: &EventList, _context: &mut ProcessContext) -> ProcessStatus {
        let Some(engine) = state.engine.as_mut() else { return ProcessStatus::Normal };
        let live = &params.live;
        let c = params.controls();
        shell::apply_mute(&mut state.mute_seen, live);
        let to = if live.muted.load(Relaxed) { 0.0 } else { 1.0 };
        let slope = 1.0 / (0.008 * engine.rate() as f32);
        let (inputs, outputs, n) = (buffer.num_input_channels(), buffer.num_output_channels(), buffer.num_samples());
        let mut at = 0;
        while at < n {
            let len = (n - at).min(BLOCK);
            let (l, r) = (&mut state.left[..len], &mut state.right[..len]);
            if inputs == 0 {
                l.fill(0.0);
                r.fill(0.0);
            } else {
                l.copy_from_slice(&buffer.input(0)[at..at + len]);
                r.copy_from_slice(&buffer.input(inputs.min(2) - 1)[at..at + len]);
            }
            // The points of the picture's line, before and after.
            let mut dry = [0.0; BLOCK];
            let points = (state.next..len).step_by(state.every);
            for (d, i) in dry.iter_mut().zip(points.clone()) {
                *d = 0.5 * (l[i] + r[i]);
            }
            engine.process(&c, l, r);
            if state.open != to || to == 0.0 {
                for (l, r) in l.iter_mut().zip(r.iter_mut()) {
                    state.open = if state.open < to { (state.open + slope).min(to) } else { (state.open - slope).max(to) };
                    *l *= state.open;
                    *r *= state.open;
                }
            }
            for (d, i) in dry.iter().zip(points.clone()) {
                live.draw(*d, 0.5 * (l[i] + r[i]));
            }
            state.next = (state.next + points.len() * state.every).saturating_sub(len);
            match outputs {
                0 => {}
                1 => {
                    for (o, (l, r)) in buffer.output(0)[at..at + len].iter_mut().zip(l.iter().zip(r.iter())) {
                        *o = 0.5 * (l + r);
                    }
                }
                _ => {
                    buffer.output(0)[at..at + len].copy_from_slice(l);
                    buffer.output(1)[at..at + len].copy_from_slice(r);
                }
            }
            at += len;
        }
        live.put(&engine.view);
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
