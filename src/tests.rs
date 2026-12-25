use super::*;
use crate::dsp::engine::{Controls, Kind};
use crate::dsp::golden;
use crate::params::{FutureParamsParamId as P, KEYS, key_id};
use crate::presets::{self, controls, library};
use std::f64::consts::TAU;
use std::time::Duration;
use truce_test::{InputSource, assert_no_audio_alloc, assertions, driver};

const FS: f64 = 48_000.0;

fn open() -> Controls {
    FutureParams::new().controls()
}

/// Every effect as the original opens it.
fn all() -> [Controls; 10] {
    Kind::ALL.map(|kind| Controls { kind, ..open() })
}

/// Plays a mono sound to both ears.
fn hear(e: &mut Engine, c: &Controls, x: &[f32], block: usize) -> [Vec<f32>; 2] {
    let (mut l, mut r) = (x.to_vec(), x.to_vec());
    for (l, r) in l.chunks_mut(block).zip(r.chunks_mut(block)) {
        e.process(c, l, r);
    }
    [l, r]
}

fn sine(hz: f64, level: f64, secs: f64, fs: f64) -> Vec<f32> {
    (0..(secs * fs) as usize).map(|i| (level * (i as f64 * TAU * hz / fs).sin()) as f32).collect()
}

fn dice(mut seed: u32) -> impl FnMut() -> f32 {
    move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (f64::from(seed) / f64::from(u32::MAX)) as f32
    }
}

fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |m, v| m.max(v.abs()))
}

fn rms(x: impl Iterator<Item = f64>) -> f64 {
    let (s, n) = x.fold((0.0, 0), |(s, n), x| (s + x * x, n + 1));
    (s / f64::from(n.max(1))).sqrt()
}

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-15).log10()
}

/// The plug-in as a host sees it, one block after another.
struct Host {
    params: FutureParams,
    state: FutureState,
}

impl Host {
    fn new(kind: usize) -> Self {
        let params = FutureParams::new();
        params.set_plain(P::Effect.into(), kind as f64);
        let mut state = FutureState::default();
        FutureAdd::reset(&mut state, &params, &AudioConfig::new(FS, 512));
        Self { params, state }
    }
    fn play(&mut self, x: &[f32]) -> [Vec<f32>; 2] {
        let (events, mut out_events, transport) = (EventList::with_capacity(0), EventList::with_capacity(0), TransportInfo::default());
        let mut o = [vec![0.0; x.len()], vec![0.0; x.len()]];
        let [l, r] = &mut o;
        for ((x, l), r) in x.chunks(512).zip(l.chunks_mut(512)).zip(r.chunks_mut(512)) {
            let n = x.len();
            let inputs: [&[f32]; 2] = [x, x];
            let mut outputs: [&mut [f32]; 2] = [l, r];
            let mut buf = AudioBuffer::from_slices_checked(&inputs, &mut outputs, n);
            let mut ctx = ProcessContext::new(&transport, FS, n, &mut out_events);
            FutureAdd::process(&mut self.state, &self.params, &mut buf, &events, &mut ctx);
        }
        o
    }
}

#[test]
fn info_and_buses_are_valid() {
    truce_test::assert_valid_info::<Plugin>();
    truce_test::assert_no_duplicate_param_ids::<Plugin>();
    truce_test::assert_param_defaults_match::<Plugin>();
    truce_test::assert_au_type_codes_ascii::<Plugin>();
    truce_test::assert_fourcc_roundtrip::<Plugin>();
}

#[test]
fn state_round_trips_and_survives_garbage() {
    truce_test::assert_state_round_trip::<Plugin>();
    truce_test::assert_corrupt_state_no_crash::<Plugin>();
    truce_test::assert_empty_state_no_crash::<Plugin>();
}

// ---------------------------------------------------------------------------
// The sound
// ---------------------------------------------------------------------------

/// The one that matters. See `dsp/golden.rs`.
#[test]
fn it_answers_as_the_original_programs_did() {
    // A click, 3000 samples of nothing, two saw-tooths of whole-number steps.
    let saw = |n: i64, step: i64| ((n * step) % 65_536) as f64 / 32_768.0 - 1.0;
    let x: Vec<f32> = (0..44_100i64)
        .map(|i| match i - 3_000 {
            -3_000 => 1.0 / 4_096.0,
            n if n < 0 => 0.0,
            n => ((1.0 - (n % 11_025) as f64 / 11_025.0) * (0.25 * saw(n, 327) + 0.15 * saw(n, 411))) as f32,
        })
        .collect();
    for (name, c, windows) in golden::cases(open()) {
        let y = &hear(&mut Engine::new(44_100.0), &c, &x, 64)[0];
        // What the original adds by rounding is not in ours: see the README.
        let least = match c.kind {
            Kind::Bend | Kind::Shift | Kind::Detune | Kind::Harmony => -125.0,
            Kind::Yawn | Kind::Talk => -105.0,
            Kind::Spiral | Kind::Lamp => -78.0,
            Kind::Steps => -88.0,
            Kind::Chance => -52.0,
        };
        for (from, want) in windows {
            let e = rms(want.iter().zip(&y[from..]).map(|(a, b)| f64::from(a - b)));
            let off = db(e / rms(want.iter().map(|x| f64::from(*x))));
            assert!(off < least, "{name}, sample {from}: {off:.1} dB off");
        }
    }
}

/// However the host cuts the time up, the same samples come out.
#[test]
fn block_size_changes_nothing() {
    let x = &hand::guitar(FS)[..60_000];
    for c in all() {
        let a = hear(&mut Engine::new(FS), &c, x, 512);
        for block in [1, 16, 32, 37, 256, 1_024, 2_048] {
            assert!(a == hear(&mut Engine::new(FS), &c, x, block), "{:?} in blocks of {block}", c.kind);
        }
    }
}

#[test]
fn untouched_it_is_quiet() {
    for k in 0..10 {
        let r = driver!(Plugin).sample_rate(FS).channels(2).block_size(256).duration(Duration::from_millis(300)).input(InputSource::Silence).script(move |s| s.set_param(P::Effect, f64::from(k) / 9.0)).run();
        assert!(r.output.iter().flatten().all(|x| *x == 0.0), "effect {k}");
    }
}

#[test]
fn off_or_blended_out_it_is_a_wire() {
    let x = hand::guitar(FS);
    for c in all() {
        let y = hear(&mut Engine::new(FS), &Controls { on: false, ..c }, &x, 256);
        assert!(y[0] == x && y[1] == x, "{:?} off", c.kind);
        let y = hear(&mut Engine::new(FS), &Controls { blend: 0.0, ..c }, &x, 256);
        let e = x.iter().zip(&y[0]).fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
        assert!(e < 1e-6, "{:?} blended out: {e}", c.kind);
    }
}

/// The dry half of the mix stays where it was, left and right.
#[test]
fn the_dry_sound_keeps_its_place() {
    let x = &hand::guitar(FS)[..48_000];
    let c = Controls { kind: Kind::Shift, shift_mix: 0.0, ..open() };
    let (mut l, mut r) = (x.to_vec(), vec![0.0; x.len()]);
    Engine::new(FS).process(&c, &mut l, &mut r);
    assert!(l == x && r.iter().all(|x| *x == 0.0));
}

/// The same sound at another rate: 24 crossings of a sinc either side.
fn again(x: &[f32], from: f64, to: f64) -> Vec<f32> {
    let k = (to / from).min(1.0);
    (0..(x.len() as f64 * to / from) as usize)
        .map(|i| {
            let t = i as f64 * from / to;
            let near = t as isize;
            let half = (24.0 / k) as isize;
            (near - half + 1..=near + half)
                .filter_map(|j| Some((j, *x.get(usize::try_from(j).ok()?)?)))
                .map(|(j, x)| {
                    let d = (t - j as f64) * k * std::f64::consts::PI;
                    let w = (d / 48.0).cos().powi(2);
                    f64::from(x) * k * w * if d.abs() < 1e-9 { 1.0 } else { d.sin() / d }
                })
                .sum::<f64>() as f32
        })
        .collect()
}

/// A higher rate is the same sound: as loud, within a decibel, in every
/// octave from 60 Hz to 8 kHz.
#[test]
fn the_rate_does_not_change_the_sound() {
    let octaves = |y: &[f32], fs: f64| -> Vec<f64> {
        [90.0, 180.0, 360.0, 720.0, 1_440.0, 2_880.0, 5_760.0]
            .map(|f| {
                // Two band-passes in a row, an octave wide.
                let (s, c) = (TAU * f / fs).sin_cos();
                let al = s / (2.0 * 1.41);
                let (b, a1, a2) = (al / (1.0 + al), -2.0 * c / (1.0 + al), (1.0 - al) / (1.0 + al));
                let mut z = [[0.0f64; 4]; 2];
                db(rms(y.iter().map(|x| {
                    let mut x = f64::from(*x);
                    for z in &mut z {
                        let y = b * (x - z[1]) - a1 * z[2] - a2 * z[3];
                        *z = [x, z[0], y, z[2]];
                        x = y;
                    }
                    x
                })))
            })
            .to_vec()
    };
    let x = hand::guitar(44_100.0);
    // Steps and Chance throw their dice once a sample, so at another rate they
    // fall otherwise: their filters are compared in `dsp/steps.rs`.
    for c in all().into_iter().filter(|c| !matches!(c.kind, Kind::Steps | Kind::Chance)) {
        let a = octaves(&hear(&mut Engine::new(44_100.0), &c, &x, 256)[0], 44_100.0);
        let top = a.iter().copied().fold(f64::MIN, f64::max);
        for fs in [48_000.0, 96_000.0] {
            // Both are measured at the same rate, with the same filters.
            let y = again(&hear(&mut Engine::new(fs), &c, &again(&x, 44_100.0, fs), 256)[0], fs, 44_100.0);
            let b = octaves(&y, 44_100.0);
            println!("{:8} at {fs}: {}", format!("{:?}", c.kind), a.iter().zip(&b).map(|(a, b)| format!("{:+.2}", b - a)).collect::<Vec<_>>().join("  "));
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                if *a > top - 45.0 {
                    assert!((a - b).abs() < 0.8, "{:?}, octave {i}: {a:.1} dB at 44100, {b:.1} at {fs}", c.kind);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Hosts
// ---------------------------------------------------------------------------

#[test]
fn the_rt_checker_catches_an_allocation() {
    assert!(truce_core::rt::is_active(), "run with --features rt-paranoid");
    let (_, n) = truce_core::rt::audit(|| {
        let _rt = truce_core::rt::RtSection::enter();
        std::hint::black_box(vec![1u8; 64]);
    });
    assert!(n > 0);
}

#[test]
fn process_is_allocation_free() {
    assert!(truce_core::rt::is_active(), "run with --features rt-paranoid");
    assert_no_audio_alloc(|| {
        let _ = driver!(Plugin)
            .sample_rate(FS)
            .channels(2)
            .block_size(128)
            .duration(Duration::from_millis(1_400))
            .input(InputSource::Generator(Box::new(|i, _| 0.3 * (i as f32 * 0.05).sin())))
            .script(|s| {
                for k in 0..10 {
                    s.set_param(P::Effect, f64::from(k) / 9.0);
                    s.wait_ms(60);
                    for id in [P::BendPedal, P::ShiftBy, P::DetuneBy, P::HarmonyKey, P::YawnSize, P::SpiralSize, P::TalkSize, P::LampDepth, P::StepsRate, P::ChanceReach] {
                        s.set_param(id, f64::from(k) / 9.0);
                    }
                    s.wait_ms(60);
                }
            })
            .run();
    });
}

#[test]
fn mono_in_and_out_works() {
    let r = driver!(Plugin).sample_rate(FS).channels(1).block_size(256).duration(Duration::from_millis(300)).input(InputSource::Constant(0.2)).run();
    assertions::assert_no_nans(&r);
}

#[test]
fn a_bad_sample_does_not_silence_it() {
    let good = sine(380.0, 0.2, 0.8, FS);
    let mut bad = good.clone();
    (bad[1_600], bad[1_610], bad[1_620]) = (f32::NAN, f32::INFINITY, -1e30);
    for k in 0..10 {
        let y = Host::new(k).play(&bad);
        assert!(y.iter().flatten().all(|x| x.is_finite() && x.abs() <= 17.0), "effect {k}");
        // Half a second later nobody can tell.
        let (y, want) = (&y[0][28_000..], &Host::new(k).play(&good)[0][28_000..]);
        assert!((peak(y) / peak(want) - 1.0).abs() < 0.25 && peak(y) > 0.001, "effect {k} afterwards: {} for {}", peak(y), peak(want));
    }
}

/// Every control at either end or anywhere, loud noise in, at every rate.
#[test]
fn extreme_settings_stay_finite_and_bounded() {
    let infos = FutureParams::new().param_infos();
    let mut rnd = dice(7);
    for fs in [8_000.0, 44_100.0, 48_000.0, 96_000.0, 192_000.0, 384_000.0] {
        let mut e = Engine::new(fs);
        for turn in 0..60 {
            let params = FutureParams::new();
            for i in &infos {
                let x = if turn % 2 == 0 { rnd().round() } else { rnd() };
                params.set_plain(i.id, i.range.denormalize(f64::from(x)));
            }
            params.set_plain(P::Effect.into(), f64::from(turn % 10));
            params.set_plain(P::Output.into(), 0.0);
            let c = params.controls();
            let x: Vec<f32> = (0..3_000).map(|_| 4.0 * rnd() - 2.0).collect();
            let y = hear(&mut e, &c, &x, 256);
            // The original's registers are full at 8.
            assert!(y.iter().flatten().all(|y| y.is_finite() && y.abs() <= 10.1), "{fs} Hz, turn {turn}: {} {c:?}", peak(&y[0]));
        }
    }
}

#[test]
fn every_preset_sounds_and_is_as_loud_as_the_next() {
    let x = hand::guitar(FS);
    let dry = hand::loudness([&x, &x], FS);
    for p in library() {
        let o = hear(&mut Engine::new(FS), &controls(p), &x, 256);
        let l = hand::loudness([&o[0], &o[1]], FS);
        assert!((l - dry).abs() < 1.0 && peak(&o[0]) < 1.0, "{}: {l:.1} LUFS for {dry:.1}, peak {:.2}", p.name, peak(&o[0]));
        let m = o.iter().flatten().map(|x| f64::from(*x)).sum::<f64>() / (2 * x.len()) as f64;
        assert!(m.abs() < 0.003, "{}: leans by {m}", p.name);
    }
}

#[test]
fn it_sleeps_and_wakes() {
    let x = &hand::guitar(FS)[..24_000];
    for c in all() {
        let mut e = Engine::new(FS);
        assert!(e.is_asleep());
        hear(&mut e, &c, x, 256);
        assert!(!e.is_asleep());
        // A word may take five seconds to be unsaid.
        let tail = hear(&mut e, &c, &vec![0.0; (7.0 * FS) as usize], 256);
        assert!(e.is_asleep(), "{:?} is still awake", c.kind);
        assert!(tail[0][(6.5 * FS) as usize..].iter().all(|x| *x == 0.0));
        let again = hear(&mut e, &c, x, 256);
        assert!(peak(&again[0]) > 0.02, "{:?} did not wake", c.kind);
    }
}

/// `tail` is what a host waits for after the last sample.
#[test]
fn nothing_rings_longer_than_it_says() {
    let x = &hand::guitar(FS)[..24_000];
    let n = (0.25 * FS) as usize;
    for c in all() {
        let c = Controls { yawn_ring: 1.0, spiral_ring: 1.0, talk_size: 49, yawn_size: 49, spiral_size: 49, ..c };
        let mut e = Engine::new(FS);
        hear(&mut e, &c, x, 256);
        let y = hear(&mut e, &c, &vec![0.0; n + 4_800], 256);
        assert!(peak(&y[0][n..]) < 1e-3, "{:?}: {:.1} dB left", c.kind, db(peak(&y[0][n..]).into()));
    }
}

#[test]
fn mute_is_soon_and_soft() {
    let mut h = Host::new(0);
    h.params.set_plain(P::On.into(), 0.0);
    let x = vec![0.2; 4_096];
    assert!(h.play(&x)[0] == x);
    h.params.live.muted.store(true, Relaxed);
    let y = &h.play(&x)[0];
    let step = y.windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()));
    assert!(y[480..].iter().all(|x| *x == 0.0) && step < 0.002, "{step}");
    h.params.live.muted.store(false, Relaxed);
    assert!(h.play(&x)[0][480..] == x[480..]);
}

/// Everything that can be turned, turned while it plays: no steps in the wave.
#[test]
fn nothing_clicks_when_it_is_changed() {
    // How far a sample is from the line through its neighbours: a low note
    // hardly bends in so short a time, a click does.
    let kink = |y: &[f32]| y.windows(3).fold(0.0f32, |m, w| m.max((w[0] - 2.0 * w[1] + w[2]).abs()));
    // Whole turns, so that one end fits the other.
    let x = sine(80.0, 0.25, 0.30, FS);
    let base = open();
    let mut changes: Vec<(String, Controls, Controls)> = Vec::new();
    for a in all() {
        for b in all() {
            changes.push((format!("{:?} to {:?}", a.kind, b.kind), a, b));
        }
        changes.push((format!("{:?} off", a.kind), a, Controls { on: false, ..a }));
        changes.push((format!("{:?} on", a.kind), Controls { on: false, ..a }, a));
        changes.push((format!("{:?} blend", a.kind), a, Controls { blend: 0.0, ..a }));
        changes.push((format!("{:?} output", a.kind), a, Controls { output: -12.0, ..a }));
    }
    let of = |kind| Controls { kind, ..base };
    let (bend, yawn, spiral, talk, lamp, steps) = (of(Kind::Bend), of(Kind::Yawn), of(Kind::Spiral), of(Kind::Talk), of(Kind::Lamp), of(Kind::Steps));
    changes.extend([
        ("bend mix".into(), bend, Controls { bend_mix: 0.0, ..bend }),
        ("yawn treadle".into(), yawn, Controls { yawn_pedal: 0.1, ..yawn }),
        ("yawn ring".into(), yawn, Controls { yawn_ring: 0.0, ..yawn }),
        ("yawn size".into(), yawn, Controls { yawn_size: 3, ..yawn }),
        ("spiral rate".into(), spiral, Controls { spiral_rate: 0.2, ..spiral }),
        ("spiral ring".into(), spiral, Controls { spiral_ring: 0.0, ..spiral }),
        ("spiral size".into(), spiral, Controls { spiral_size: 49, ..spiral }),
        ("talk size".into(), talk, Controls { talk_size: 49, ..talk }),
        ("talk word".into(), talk, Controls { talk_yeah: true, ..talk }),
        ("lamp depth".into(), lamp, Controls { lamp_depth: 0.0, ..lamp }),
        ("lamp voice".into(), lamp, Controls { lamp_vibrato: true, ..lamp }),
        ("lamp level".into(), lamp, Controls { lamp_level: 0.0, ..lamp }),
        ("steps reach".into(), steps, Controls { steps_reach: 1.0, ..steps }),
    ]);
    let mut worst = Vec::new();
    for (name, a, b) in changes {
        let mut e = Engine::new(FS);
        // Awake and settled, then the change, then settled again.
        hear(&mut e, &a, &x, 64);
        let still = kink(&hear(&mut e, &a, &x, 64)[0]);
        let turned = kink(&hear(&mut e, &b, &x, 64)[0]);
        let after = kink(&hear(&mut e, &b, &x, 64)[0]);
        worst.push((turned - still.max(after), name));
    }
    worst.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("{:.4?}", &worst[..12]);
    // 0.01 is 28 dB under the note, and as short as it gets.
    assert!(worst[0].0 < 0.01, "{:.4?}", &worst[..6]);
}

#[test]
fn the_shell_can_read_the_presets() {
    assert_eq!(shell::futureadd_preset_count() as usize, library().len());
    let (mut id, mut v) = (0u32, 0f64);
    let mut n = 0;
    while unsafe { shell::futureadd_preset_value(3, n, &mut id, &mut v) } {
        assert_eq!(v, library()[3].values[n as usize]);
        n += 1;
    }
    assert_eq!(n as usize, KEYS.len());
    assert!(key_id("bend_pedal").is_some());
    let name = unsafe { std::ffi::CStr::from_ptr(shell::futureadd_preset_name(0)) };
    assert_eq!(name.to_str().unwrap(), "Bend/Toe Down");
}

/// `cargo test --release --lib the_speed -- --ignored --nocapture`
#[test]
#[ignore = "a measurement"]
fn the_speed() {
    println!("effect      44.1 kHz    48 kHz    96 kHz    asleep (times faster than time, one core)");
    for c in all() {
        let run = |fs: f64, x: &[f32]| {
            let mut e = Engine::new(fs);
            let mut best = 0.0f64;
            for _ in 0..5 {
                let t = std::time::Instant::now();
                std::hint::black_box(hear(&mut e, &c, x, 256));
                best = best.max(x.len() as f64 / fs / t.elapsed().as_secs_f64());
            }
            best
        };
        let [a, b, d] = [44_100.0, FS, 96_000.0].map(|fs| run(fs, &hand::guitar(fs)));
        println!("{:8} {a:10.0} {b:9.0} {d:9.0} {:9.0}", format!("{:?}", c.kind), run(FS, &vec![0.0; 384_000]));
    }
}

// ---------------------------------------------------------------------------
// Pictures
// ---------------------------------------------------------------------------

/// The picture shows what is being heard, so something has to be.
fn stage(preset: &str, page: u32, x: &[f32], secs: f64) -> Arc<FutureParams> {
    let params = Arc::new(FutureParams::new());
    let p = library().iter().find(|p| p.name == preset).unwrap_or_else(|| panic!("{preset}"));
    presets::apply(p, &params);
    params.page.store(page);
    let (mut e, c) = (Engine::new(FS), params.controls());
    let x = &x[..(secs * FS) as usize];
    let y = hear(&mut e, &c, x, 256);
    for (x, y) in x.iter().zip(&y[0]).step_by(16) {
        params.live.draw(*x, *y);
    }
    params.live.put(&e.view);
    params
}

fn shoot(params: &Arc<FutureParams>, size: Option<(u32, u32)>, path: &str) {
    let mut editor = FutureAdd::editor(params.clone());
    if let Some((w, h)) = size {
        editor.set_size(w, h);
    }
    if let Some((px, w, h)) = editor.screenshot(params.clone()) {
        let path = std::path::Path::new(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        truce_test::save_png(path, &px, w, h);
    }
}

/// `cargo test --release --lib pictures -- --ignored`
#[test]
#[ignore = "writes docs/*.png and target/sizes/*.png, to be looked at"]
fn pictures() {
    use crate::ui::TEST_CARD;
    let x = hand::guitar(FS);
    let of = |k: usize| library().iter().find(|p| p.category == params::EFFECTS[k]).unwrap().name.as_str();
    for (k, name) in params::EFFECTS.iter().enumerate() {
        for (page, light) in ["paper", "blue", "night"].iter().enumerate() {
            shoot(&stage(of(k), page as u32, &x, 0.72), None, &format!("target/sizes/{:02}-{name}-{light}.png", k + 1));
        }
    }
    for (page, name, k) in [(0, "screenshot", 6), (1, "screenshot-blue", 3), (2, "screenshot-night", 0)] {
        shoot(&stage(of(k), page, &x, 0.72), None, &format!("docs/{name}.png"));
    }
    let sizes = [(480, 380), (600, 1000), (900, 900), (1400, 420), (820, 1180), (640, 480), (800, 600), (1920, 1080), (480, 900), (1100, 380)];
    for (i, (w, h)) in sizes.into_iter().enumerate() {
        shoot(&stage(of(i % 10), i as u32 % 3, &x, 0.72), Some((w, h)), &format!("target/sizes/at-{w}x{h}.png"));
        // The most crowded two.
        for k in [3, 6] {
            shoot(&stage(of(k), (i as u32 + 1) % 3, &x, 0.72), Some((w, h)), &format!("target/sizes/at-{w}x{h}-{}.png", params::EFFECTS[k]));
        }
    }
    let off = stage("Toe Down", 0, &x, 0.72);
    off.set_plain(P::On.into(), 0.0);
    shoot(&off, None, "target/sizes/off.png");
    TEST_CARD.store(1, Relaxed);
    for (i, (w, h)) in [(1080, 680), (640, 1080), (480, 380), (1400, 420)].into_iter().enumerate() {
        shoot(&stage("Corkscrew", i as u32 % 3, &x, 0.72), Some((w, h)), &format!("target/sizes/sheet-{w}x{h}.png"));
    }
    TEST_CARD.store(0, Relaxed);
}
