//! One file per thing that happens to the signal, in the order of the line.

pub mod amp;
pub mod cab;
pub mod delay;
pub mod dynamics;
pub mod engine;
pub mod filter;
pub mod levels;
pub mod motion;
pub mod over;
pub mod reverb;
pub mod stomp;
pub mod tide;
pub mod v;
pub mod wah;

pub use v::V;

/// Longest run of samples between two looks at the controls.
pub const TICK: usize = 16;
