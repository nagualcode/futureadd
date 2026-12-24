//! What the Swift shell asks of the core, beyond what every Audio Unit does.

use crate::params::KEYS;
use crate::presets::library;
use crate::scope::Scope;
use std::ffi::{CString, c_char};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

/// Requests to mute, counted, the state asked for in bit 0. The app opens
/// muted when the only way in is the microphone next to the loudspeaker.
static MUTE: AtomicU32 = AtomicU32::new(0);
static MUTED: AtomicBool = AtomicBool::new(false);
pub static GRIP: AtomicBool = AtomicBool::new(false);
/// Room for the title bar, points.
pub static TOP: AtomicU32 = AtomicU32::new(0);

pub fn apply_mute(seen: &mut u32, scope: &Scope) {
    let m = MUTE.load(Relaxed);
    if m != *seen {
        *seen = m;
        scope.muted.store(m & 1 == 1, Relaxed);
    }
    MUTED.store(scope.muted.load(Relaxed), Relaxed);
}

#[unsafe(no_mangle)]
pub extern "C" fn futureadd_set_muted(muted: bool) {
    let old = MUTE.load(Relaxed);
    MUTE.store(((old >> 1).wrapping_add(1) << 1) | u32::from(muted), Relaxed);
}

#[unsafe(no_mangle)]
pub extern "C" fn futureadd_is_muted() -> bool {
    MUTED.load(Relaxed)
}

/// In a host the window is not ours: draw a corner to pull it by.
#[unsafe(no_mangle)]
pub extern "C" fn futureadd_show_grip(show: bool) {
    GRIP.store(show, Relaxed);
}

#[unsafe(no_mangle)]
pub extern "C" fn futureadd_set_top_inset(points: f32) {
    TOP.store(points.clamp(0.0, 100.0).to_bits(), Relaxed);
}

fn names() -> &'static [CString] {
    static NAMES: OnceLock<Vec<CString>> = OnceLock::new();
    NAMES.get_or_init(|| library().iter().map(|p| CString::new(format!("{}/{}", p.category, p.name)).unwrap_or_default()).collect())
}

#[unsafe(no_mangle)]
pub extern "C" fn futureadd_preset_count() -> u32 {
    library().len() as u32
}

/// "Category/Name", alive as long as the plug-in is.
#[unsafe(no_mangle)]
pub extern "C" fn futureadd_preset_name(i: u32) -> *const c_char {
    names().get(i as usize).map_or(std::ptr::null(), |n| n.as_ptr())
}

/// Parameter `k` of preset `i`: its id and plain value. False past the end.
///
/// # Safety
/// `id` and `value` must be valid for writing.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn futureadd_preset_value(i: u32, k: u32, id: *mut u32, value: *mut f64) -> bool {
    let (Some(p), Some((_, key))) = (library().get(i as usize), KEYS.get(k as usize)) else { return false };
    if id.is_null() || value.is_null() {
        return false;
    }
    unsafe {
        *id = (*key).into();
        *value = p.values[k as usize];
    }
    true
}
