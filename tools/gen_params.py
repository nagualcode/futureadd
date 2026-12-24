#!/usr/bin/env python3
"""The one list of controls. Writes src/params.rs.

Each row: key, name, short name, group, kind, default. The order is the order
of the signal, and of the host's parameter list; ids follow the field names,
so rows may be added but not renamed once projects exist.
"""
from pathlib import Path

ENUMS = {
    "WahP": ["Cry", "Vowel", "Deep"],
    "StompP": ["Boost", "Screamer", "Crunch", "Rodent", "Fuzz", "Big Fuzz", "Octave Up", "Crusher"],
    "AmpP": ["Velvet", "Porcelain", "Chrome", "Bell", "Marigold", "Brass", "Ember", "Honey", "Magma", "Obsidian", "Paper", "Glass"],
    "CabP": ["1x8 Small", "1x12 Open", "1x12 Bell", "2x12 Open", "2x12 Bell", "2x12 Jazz", "4x10 Tweed", "4x12 Green", "4x12 Vintage", "4x12 Deep", "Radio", "Direct"],
    "MotionP": ["Chorus", "Ensemble", "Flanger", "Phaser", "Tremolo", "Vibrato", "Rotary", "Auto-Pan", "Detune", "Octaver"],
    "DelayP": ["Digital", "Analog", "Tape", "Ping-Pong", "Lo-Fi"],
    "SyncP": ["Free", "1/2", "1/4 Dotted", "1/4", "1/8 Dotted", "1/8", "1/8 Triplet", "1/16"],
    "ReverbP": ["Room", "Hall", "Plate", "Spring", "Bloom"],
    "TideP": ["Off", "Wah Pedal", "Amp Gain", "Mid EQ", "Motion", "Delay", "Reverb", "Volume"],
    "WaveP": ["Sine", "Triangle", "Square", "Random"],
}
U = "linear(0, 1)"
P = [
    ("input", "Input", "In", "Main", ("f", "linear(-24, 24)", "dB"), 0),
    ("gate_on", "Gate On", "Gate", "Gate", "b", 0),
    ("gate_threshold", "Gate Threshold", "Gt Thr", "Gate", ("f", "linear(-80, -20)", "dB"), -60),
    ("gate_release", "Gate Release", "Gt Rel", "Gate", ("f", "log(10, 1000)", "ms"), 120),
    ("wah_on", "Wah On", "Wah", "Wah", "b", 0),
    ("wah_type", "Wah Type", "Wah Ty", "Wah", "WahP", 0),
    ("wah_pedal", "Wah Pedal", "Wah Pd", "Wah", ("f", U, "%"), 0.35),
    ("wah_touch", "Wah Touch", "Wah Tc", "Wah", ("f", U, "%"), 0.5),
    ("comp_on", "Squeeze On", "Sqz", "Squeeze", "b", 0),
    ("comp_sustain", "Squeeze Sustain", "Sqz Sus", "Squeeze", ("f", U, "%"), 0.4),
    ("comp_attack", "Squeeze Attack", "Sqz Atk", "Squeeze", ("f", "log(1, 80)", "ms"), 8),
    ("comp_tone", "Squeeze Tone", "Sqz Ton", "Squeeze", ("f", U, "%"), 0.5),
    ("comp_level", "Squeeze Level", "Sqz Lvl", "Squeeze", ("f", "linear(-12, 12)", "dB"), 0),
    ("stomp_on", "Stomp On", "Stomp", "Stomp", "b", 0),
    ("stomp_type", "Stomp Type", "Stm Ty", "Stomp", "StompP", 1),
    ("stomp_gain", "Stomp Gain", "Stm Gn", "Stomp", ("f", U, "%"), 0.4),
    ("stomp_tone", "Stomp Tone", "Stm Ton", "Stomp", ("f", U, "%"), 0.5),
    ("stomp_level", "Stomp Level", "Stm Lvl", "Stomp", ("f", "linear(-24, 12)", "dB"), 0),
    ("amp_on", "Amp On", "Amp", "Amp", "b", 1),
    ("amp_type", "Amp Type", "Amp Ty", "Amp", "AmpP", 1),
    ("amp_gain", "Amp Gain", "Amp Gn", "Amp", ("f", U, "%"), 0.35),
    ("amp_bass", "Amp Bass", "Amp Bs", "Amp", ("f", U, "%"), 0.5),
    ("amp_mid", "Amp Mid", "Amp Md", "Amp", ("f", U, "%"), 0.5),
    ("amp_treble", "Amp Treble", "Amp Tr", "Amp", ("f", U, "%"), 0.5),
    ("amp_presence", "Amp Presence", "Amp Pr", "Amp", ("f", U, "%"), 0.4),
    ("amp_level", "Amp Level", "Amp Lvl", "Amp", ("f", "linear(-24, 12)", "dB"), 0),
    ("cab_type", "Cabinet", "Cab", "Cabinet", "CabP", 3),
    ("cab_mic", "Cabinet Mic", "Mic", "Cabinet", ("f", U, "%"), 0.35),
    ("eq_on", "EQ On", "EQ", "EQ", "b", 0),
    ("eq_bass", "EQ Bass", "EQ Bs", "EQ", ("f", "linear(-12, 12)", "dB"), 0),
    ("eq_mid", "EQ Mid", "EQ Md", "EQ", ("f", "linear(-12, 12)", "dB"), 0),
    ("eq_mid_freq", "EQ Mid Freq", "EQ Frq", "EQ", ("f", "log(200, 5000)", "Hz"), 800),
    ("eq_treble", "EQ Treble", "EQ Tr", "EQ", ("f", "linear(-12, 12)", "dB"), 0),
    ("motion_on", "Motion On", "Motion", "Motion", "b", 0),
    ("motion_type", "Motion Type", "Mot Ty", "Motion", "MotionP", 0),
    ("motion_pre", "Motion Before Amp", "Mot Pre", "Motion", "b", 0),
    ("motion_rate", "Motion Rate", "Mot Rt", "Motion", ("f", "log(0.05, 12)", "Hz"), 0.7),
    ("motion_depth", "Motion Depth", "Mot Dp", "Motion", ("f", U, "%"), 0.5),
    ("motion_colour", "Motion Colour", "Mot Col", "Motion", ("f", U, "%"), 0.3),
    ("motion_mix", "Motion Mix", "Mot Mix", "Motion", ("f", U, "%"), 0.5),
    ("delay_on", "Delay On", "Delay", "Delay", "b", 0),
    ("delay_type", "Delay Type", "Dly Ty", "Delay", "DelayP", 0),
    ("delay_sync", "Delay Sync", "Dly Syn", "Delay", "SyncP", 0),
    ("delay_time", "Delay Time", "Dly Tm", "Delay", ("f", "log(20, 2000)", "ms"), 380),
    ("delay_feedback", "Delay Feedback", "Dly Fb", "Delay", ("f", U, "%"), 0.35),
    ("delay_tone", "Delay Tone", "Dly Ton", "Delay", ("f", U, "%"), 0.6),
    ("delay_duck", "Delay Duck", "Dly Dk", "Delay", ("f", U, "%"), 0),
    ("delay_mix", "Delay Mix", "Dly Mix", "Delay", ("f", U, "%"), 0.3),
    ("reverb_on", "Reverb On", "Reverb", "Reverb", "b", 1),
    ("reverb_type", "Reverb Type", "Rev Ty", "Reverb", "ReverbP", 2),
    ("reverb_decay", "Reverb Decay", "Rev Dc", "Reverb", ("f", "log(0.2, 20)", "s"), 1.8),
    ("reverb_predelay", "Reverb Pre-Delay", "Rev Pre", "Reverb", ("f", "linear(0, 200)", "ms"), 12),
    ("reverb_damp", "Reverb Damp", "Rev Dmp", "Reverb", ("f", U, "%"), 0.45),
    ("reverb_mix", "Reverb Mix", "Rev Mix", "Reverb", ("f", U, "%"), 0.2),
    ("tide_target", "Tide Target", "Td To", "Tide", "TideP", 0),
    ("tide_wave", "Tide Wave", "Td Wav", "Tide", "WaveP", 0),
    ("tide_rate", "Tide Rate", "Td Rt", "Tide", ("f", "log(0.02, 12)", "Hz"), 0.25),
    ("tide_depth", "Tide Depth", "Td Dp", "Tide", ("f", U, "%"), 0.5),
    ("width", "Width", "Width", "Main", ("f", "linear(0, 2)", "x"), 1),
    ("output", "Output", "Out", "Main", ("f", "linear(-24, 24)", "dB"), 0),
]


def camel(k):
    return "".join(w.capitalize() for w in k.split("_"))


def fmt(kind):
    r, unit = kind[1], kind[2]
    if unit in ("dB", "%"):
        return f'range = "{r}", unit = "{unit}"', None
    return f'range = "{r}", format = "fmt_{ {"ms": "ms", "Hz": "hz", "s": "s", "x": "x"}[unit] }"', None


def main():
    o = ["//! The controls (automatable parameters). Generated by tools/gen_params.py.", "",
         "use crate::scope::Scope;", "use std::sync::Arc;", "use truce::prelude::*;", "use truce_core::custom_state::AtomicCell;", ""]
    for name, items in ENUMS.items():
        o += ["#[derive(ParamEnum)]", f"pub enum {name} {{"]
        for i, it in enumerate(items):
            o += [f'    #[name = "{it}"]', f"    V{i},"]
        o += ["}", ""]
    o += ["#[derive(Params)]", "pub struct FutureParams {"]
    for k, n, s, g, kind, d in P:
        a = f'name = "{n}", short_name = "{s}", group = "{g}", default = {d}'
        if kind == "b":
            o += [f"    #[param({a})]", f"    pub {k}: BoolParam,"]
        elif isinstance(kind, str):
            o += [f"    #[param({a})]", f"    pub {k}: EnumParam<{kind}>,"]
        else:
            o += [f"    #[param({a}, {fmt(kind)[0]})]", f"    pub {k}: FloatParam,"]
    o += ["", "    /// The light the picture hangs in: paper, lamp, night. Saved with the project.",
          "    #[persist]", "    pub page: AtomicCell<u32>,",
          "    /// Audio thread to editor, lock-free.", "    #[skip]", "    pub scope: Arc<Scope>,", "}", ""]
    o += ["/// Plain values, as the engine reads them once a block.", "#[derive(Clone, Copy, Debug, PartialEq)]", "pub struct Controls {"]
    for k, *_, kind, _d in P:
        o.append(f"    pub {k}: {'bool' if kind == 'b' else 'usize' if isinstance(kind, str) else 'f64'},")
    o += ["}", "", "impl FutureParams {", "    pub fn controls(&self) -> Controls {", "        Controls {"]
    for k, *_, kind, _d in P:
        v = "value()" if kind == "b" else "value().to_index()" if isinstance(kind, str) else "value()"
        o.append(f"            {k}: {'f64::from(' if not isinstance(kind, str) else ''}self.{k}.{v}{')' if not isinstance(kind, str) else ''},")
    o += ["        }", "    }", "",
          "    fn fmt_ms(&self, v: f64) -> String {", '        if v < 100.0 { format!("{v:.1} ms") } else { format!("{v:.0} ms") }', "    }",
          "    fn fmt_hz(&self, v: f64) -> String {", '        if v < 100.0 { format!("{v:.2} Hz") } else { format!("{v:.0} Hz") }', "    }",
          "    fn fmt_s(&self, v: f64) -> String {", '        format!("{v:.1} s")', "    }",
          "    fn fmt_x(&self, v: f64) -> String {", '        format!("{:.0}%", v * 100.0)', "    }", "}", ""]
    o += ["use FutureParamsParamId as Id;", "", "/// Field name (as presets spell it) and parameter, in order.", f"pub const KEYS: [(&str, Id); {len(P)}] = ["]
    o += [f'    ("{k}", Id::{camel(k)}),' for k, *_ in P]
    o += ["];", "", "pub fn key_id(key: &str) -> Option<Id> {", "    KEYS.iter().find(|(k, _)| *k == key).map(|(_, id)| *id)", "}", ""]
    for name, items in ENUMS.items():
        o.append(f"pub const {name[:-1].upper()}S: [&str; {len(items)}] = {str(items).replace(chr(39), chr(34))};")
    (Path(__file__).parent.parent / "src/params.rs").write_text("\n".join(o) + "\n")
    print(len(P), "parameters")


if __name__ == "__main__":
    main()
