use super::*;
use crate::dsp::TICK;
use crate::params::{Controls, FutureParamsParamId as P, key_id};
use crate::presets::{controls, library};
use std::time::Duration;
use truce_test::{InputSource, assert_no_audio_alloc, assertions, driver};

const FS: f64 = 48_000.0;

fn open() -> Controls {
    FutureParams::new().controls()
}

/// Everything out of the way: a wire.
fn wire() -> Controls {
    Controls { amp_on: false, cab_type: 11, reverb_on: false, ..open() }
}

fn hear(e: &mut Engine, c: &Controls, x: &[f64]) -> [Vec<f64>; 2] {
    let mut o = [Vec::with_capacity(x.len()), Vec::with_capacity(x.len())];
    for x in x {
        let y = e.step(c, 120.0, V::all(*x));
        o[0].push(y.0[0]);
        o[1].push(y.0[1]);
    }
    o
}

fn peak(x: &[f64]) -> f64 {
    x.iter().fold(0.0, |m, v| m.max(v.abs()))
}

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-15).log10()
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

#[test]
fn untouched_it_is_exactly_silent() {
    let r = driver!(Plugin).sample_rate(FS).channels(2).block_size(256).duration(Duration::from_millis(500)).input(InputSource::Silence).run();
    assert!(r.output.iter().flatten().all(|x| *x == 0.0));
}

#[test]
fn with_everything_off_it_is_a_wire() {
    let x = hand::guitar(FS);
    let o = hear(&mut Engine::new(FS), &wire(), &x);
    let late = Engine::latency() as usize;
    let e = x.iter().zip(&o[0][late..]).fold(0.0f64, |m, (a, b)| m.max((a - b).abs()));
    assert!(db(e) < -140.0, "{:.1} dB off", db(e));
}

/// However the host cuts the time up, the same samples come out.
#[test]
fn block_size_changes_nothing() {
    let run = |block: usize| driver!(Plugin).sample_rate(FS).channels(2).block_size(block).duration(Duration::from_millis(400)).input(InputSource::Constant(0.1)).run().output;
    let a = run(512);
    for b in [32, 37, 256, 1024] {
        let b_out = run(b);
        let d = a.iter().flatten().zip(b_out.iter().flatten()).fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
        assert!(d == 0.0, "blocks of {b}: {d}");
    }
}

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
            .duration(Duration::from_millis(900))
            .input(InputSource::Constant(0.2))
            .script(|s| {
                for (id, x) in [(P::DelayOn, 1.0), (P::MotionOn, 1.0), (P::StompOn, 1.0), (P::WahOn, 1.0), (P::CompOn, 1.0), (P::EqOn, 1.0), (P::GateOn, 1.0), (P::AmpType, 0.7), (P::ReverbType, 1.0), (P::MotionType, 0.6), (P::DelayTime, 0.2), (P::TideTarget, 0.5)] {
                    s.wait_ms(50);
                    s.set_param(id, x);
                }
            })
            .run();
    });
}

#[test]
fn a_bad_sample_does_not_silence_it() {
    let params = FutureParams::new();
    params.set_plain(P::DelayOn.into(), 1.0);
    params.set_plain(P::DelayFeedback.into(), 0.9);
    let mut state = FutureState::default();
    FutureAdd::reset(&mut state, &params, &AudioConfig::new(FS, 512));
    let (events, mut out_events, transport) = (EventList::with_capacity(0), EventList::with_capacity(0), TransportInfo::default());
    let mut top = 0.0f32;
    for block in 0..60 {
        let mut x: Vec<f32> = (0..512).map(|i| 0.2 * ((block * 512 + i) as f32 * 0.05).sin()).collect();
        if block == 3 {
            x[10] = f32::NAN;
            x[20] = f32::INFINITY;
            x[30] = -1e30;
        }
        let (mut l, mut r) = (vec![0.0f32; 512], vec![0.0f32; 512]);
        {
            let inputs: [&[f32]; 2] = [&x, &x];
            let mut outputs: [&mut [f32]; 2] = [&mut l, &mut r];
            let mut buf = AudioBuffer::from_slices_checked(&inputs, &mut outputs, 512);
            let mut ctx = ProcessContext::new(&transport, FS, 512, &mut out_events);
            FutureAdd::process(&mut state, &params, &mut buf, &events, &mut ctx);
        }
        assert!(l.iter().chain(&r).all(|x| x.is_finite() && x.abs() < 1.2), "block {block}");
        top = l.iter().fold(0.0, |m, x| m.max(x.abs()));
    }
    assert!(top > 0.02, "it went quiet: {top}");
}

/// Every parameter at either end, every machine of every kind, loud noise in.
#[test]
fn extreme_settings_stay_finite_and_bounded() {
    let infos = FutureParams::new().param_infos();
    let mut seed = 7u32;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        f64::from(seed) / f64::from(u32::MAX)
    };
    for fs in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        let mut e = Engine::new(fs);
        for turn in 0..60 {
            let params = FutureParams::new();
            for i in &infos {
                let x = match turn % 3 {
                    0 => rnd().round(),
                    1 => rnd(),
                    _ => 1.0,
                };
                let x = if i.name.ends_with("Type") || i.name == "Cabinet" { rnd() } else { x };
                params.set_plain(i.id, i.range.denormalize(x));
            }
            let c = params.controls();
            for _ in 0..6_000 {
                let y = e.step(&c, 30.0 + 200.0 * rnd(), V([rnd() * 4.0 - 2.0, rnd() * 4.0 - 2.0]));
                assert!(y.peak() < 1.2, "{fs} Hz, turn {turn}: {y:?} {c:?}");
            }
        }
    }
}

#[test]
fn every_preset_sounds_and_is_as_loud_as_the_next() {
    for p in library() {
        let x = hand::for_category(&p.category, FS);
        let o = hear(&mut Engine::new(FS), &controls(p), &x);
        let l = hand::loudness([&o[0], &o[1]], FS);
        assert!((-23.0..-17.0).contains(&l), "{}: {l:.1} LUFS", p.name);
        let m = o.iter().flatten().sum::<f64>() / (2 * x.len()) as f64;
        assert!(m.abs() < 0.003, "{}: leans by {m}", p.name);
    }
}

/// From any preset to any other, while playing: nothing above what either of
/// them does by itself, and no step in the wave.
#[test]
fn changing_presets_does_not_click() {
    let x: Vec<f64> = (0..(0.5 * FS) as usize).map(|i| 0.15 * (i as f64 * std::f64::consts::TAU * 110.0 / FS).sin()).collect();
    let lib = library();
    let mut e = Engine::new(FS);
    let step = |o: &[Vec<f64>; 2]| o[0].windows(2).fold(0.0f64, |m, w| m.max((w[1] - w[0]).abs()));
    let mut before = step(&hear(&mut e, &controls(&lib[0]), &x));
    for k in 0..lib.len() {
        let c = controls(&lib[(k * 5 + 1) % lib.len()]);
        let o = hear(&mut e, &c, &x);
        let n = (0.05 * FS) as usize;
        let at_the_change = step(&[o[0][..n].to_vec(), vec![]]);
        let after = step(&[o[0][n..].to_vec(), vec![]]);
        assert!(at_the_change < 1.6 * before.max(after) + 0.05, "to {}: {at_the_change:.3} against {before:.3} and {after:.3}", lib[(k * 5 + 1) % lib.len()].name);
        before = after;
    }
}

/// Echoes land where they are told to, free or in time.
#[test]
fn the_echo_is_on_time() {
    for (sync, ms, want) in [(0, 380.0, 0.380), (5, 380.0, 0.25), (6, 380.0, 1.0 / 6.0)] {
        for kind in 0..4 {
            let c = Controls { delay_on: true, delay_type: kind, delay_sync: sync, delay_time: ms, delay_feedback: 0.0, delay_mix: 1.0, delay_tone: 1.0, ..wire() };
            let mut e = Engine::new(FS);
            hear(&mut e, &c, &vec![0.0; TICK * 4]);
            // Awake first, so the switches have settled.
            hear(&mut e, &c, &vec![1e-5; 9_600]);
            let mut x = vec![1e-5; 24_000];
            x[0] = 0.5;
            let o = hear(&mut e, &c, &x);
            let from = Engine::latency() as usize + 200;
            let sum: Vec<f64> = o[0].iter().zip(&o[1]).map(|(a, b)| a.abs() + b.abs()).collect();
            let at = (from..x.len()).max_by(|a, b| sum[*a].total_cmp(&sum[*b])).unwrap() - Engine::latency() as usize;
            let off = (at as f64 / FS - want) * 1000.0;
            assert!(off.abs() < 1.6, "kind {kind}, sync {sync}: {off:.2} ms off");
        }
    }
}

/// The time it takes to lose sixty decibels is the time on the dial.
#[test]
fn rooms_last_as_long_as_they_say() {
    for kind in [0, 1, 2] {
        for t in [0.8, 3.0] {
            let c = Controls { reverb_on: true, reverb_type: kind, reverb_decay: t, reverb_damp: 0.0, reverb_mix: 1.0, reverb_predelay: 0.0, ..wire() };
            let mut e = Engine::new(FS);
            hear(&mut e, &c, &vec![1e-6; 9_600]);
            let mut s = 5u32;
            let burst: Vec<f64> = (0..4_800)
                .map(|_| {
                    s ^= s << 13;
                    s ^= s >> 17;
                    s ^= s << 5;
                    f64::from(s) / f64::from(u32::MAX) - 0.5
                })
                .collect();
            hear(&mut e, &c, &burst);
            let o = hear(&mut e, &c, &vec![0.0; (t * FS) as usize]);
            let at = |a: f64| {
                let (i, n) = ((a * t * FS) as usize, (0.1 * t * FS) as usize);
                10.0 * (o[0][i..i + n].iter().map(|x| x * x).sum::<f64>() / n as f64).log10()
            };
            let got = 60.0 * 0.5 / (at(0.2) - at(0.7)) * t;
            assert!((got / t - 1.0).abs() < 0.2, "kind {kind}: {got:.2} s for {t}");
        }
    }
}

#[test]
fn the_gate_shuts_and_the_squeeze_squeezes() {
    let tone = |a: f64| (0..24_000).map(|i| a * (i as f64 * 0.06).sin()).collect::<Vec<_>>();
    let c = Controls { gate_on: true, gate_threshold: -40.0, ..wire() };
    let quiet = hear(&mut Engine::new(FS), &c, &tone(0.002));
    assert!(peak(&quiet[0][12_000..]) < 1e-4);
    let loud = hear(&mut Engine::new(FS), &c, &tone(0.1));
    assert!((peak(&loud[0][12_000..]) - 0.1).abs() < 0.002);
    let c = Controls { comp_on: true, comp_sustain: 0.8, ..wire() };
    let [a, b] = [0.02, 0.2].map(|a| peak(&hear(&mut Engine::new(FS), &c, &tone(a))[0][16_000..]));
    let range = db(b / a);
    assert!(range > 0.5 && range < 6.0, "twenty decibels became {range:.1}");
}

#[test]
fn it_sleeps_and_wakes() {
    let mut e = Engine::new(FS);
    let c = open();
    hear(&mut e, &c, &hand::guitar(FS)[..24_000]);
    let tail = hear(&mut e, &c, &vec![0.0; (12.0 * FS) as usize]);
    assert!(tail[0][(11.0 * FS) as usize..].iter().all(|x| *x == 0.0), "still murmuring");
    let again = hear(&mut e, &c, &hand::guitar(FS)[..24_000]);
    assert!(peak(&again[0]) > 0.02);
}

/// Higher rates sound the same: loudness within a decibel and a half.
#[test]
fn the_rate_does_not_change_the_sound() {
    for name in ["Beach Towel", "Quiet Loud Quiet", "Chorus Drop", "Neon Rain", "Cathedral of Fog"] {
        let c = controls(library().iter().find(|p| p.name == name).unwrap());
        let l = |fs: f64| {
            // The same playing, read at another rate.
            let x = hand::guitar(48_000.0);
            let x: Vec<f64> = (0..(x.len() as f64 * fs / 48_000.0) as usize)
                .map(|i| {
                    let t = i as f64 * 48_000.0 / fs;
                    let near = t as isize;
                    (near - 23..=near + 24)
                        .filter(|k| (0..x.len() as isize).contains(k))
                        .map(|k| {
                            let d = (t - k as f64) * std::f64::consts::PI;
                            let w = (d / 48.0).cos().powi(2);
                            x[k as usize] * w * if d.abs() < 1e-9 { 1.0 } else { d.sin() / d }
                        })
                        .sum()
                })
                .collect();
            let o = hear(&mut Engine::new(fs), &c, &x);
            hand::loudness([&o[0], &o[1]], fs)
        };
        let a = l(48_000.0);
        for fs in [44_100.0, 96_000.0] {
            assert!((l(fs) - a).abs() < 1.5, "{name}: {:.1} at {fs}, {a:.1} at 48000", l(fs));
        }
    }
}

#[test]
fn mono_in_and_out_works() {
    let r = driver!(Plugin).sample_rate(FS).channels(1).block_size(256).duration(Duration::from_millis(300)).input(InputSource::Constant(0.2)).run();
    assertions::assert_no_nans(&r);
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
    assert_eq!(n as usize, params::KEYS.len());
    assert!(key_id("amp_gain").is_some());
    let name = unsafe { std::ffi::CStr::from_ptr(shell::futureadd_preset_name(0)) };
    assert_eq!(name.to_str().unwrap(), "Sixties and Seventies/Beach Towel");
}

/// The picture shows what is being heard, so something has to be.
fn stage(preset: &str, page: u32, secs: f64) -> Arc<FutureParams> {
    let params = Arc::new(FutureParams::new());
    let p = library().iter().find(|p| p.name == preset).unwrap_or_else(|| panic!("{preset}"));
    presets::apply(p, &params);
    params.page.store(page);
    let (mut e, c) = (Engine::new(FS), params.controls());
    let mut every = 0.0;
    for x in hand::for_category(&p.category, FS).into_iter().take((secs * FS) as usize) {
        let y = e.step(&c, 120.0, V::all(x));
        every += 3_000.0 / FS;
        if every >= 1.0 {
            every -= 1.0;
            params.scope.draw(V::all(x), y);
        }
    }
    params.scope.put(&e.shown);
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
    for (page, name, preset) in [(0, "screenshot", "Neon Rain"), (1, "screenshot-blue", "Paisley Shirt"), (2, "screenshot-night", "Cathedral of Fog")] {
        shoot(&stage(preset, page, 0.35), None, &format!("docs/{name}.png"));
    }
    let p = stage("Two Minutes Forty", 0, 0.3);
    for (i, (w, h)) in [(480, 380), (600, 1000), (900, 900), (1400, 420), (820, 1180), (640, 480), (800, 600), (1920, 1080), (480, 900)].into_iter().enumerate() {
        p.page.store(i as u32 % 3);
        shoot(&p, Some((w, h)), &format!("target/sizes/{w}x{h}.png"));
    }
    TEST_CARD.store(1, Relaxed);
    for (i, (w, h)) in [(1180, 740), (640, 1080), (480, 380), (1400, 420)].into_iter().enumerate() {
        p.page.store(i as u32 % 3);
        shoot(&p, Some((w, h)), &format!("target/sizes/sheet-{w}x{h}.png"));
    }
    for f in 0..11 {
        TEST_CARD.store(10 + f, Relaxed);
        p.page.store(f % 3);
        shoot(&p, Some(if f % 3 == 2 { (640, 1080) } else { (1180, 740) }), &format!("target/sizes/of-{f}.png"));
    }
    TEST_CARD.store(0, Relaxed);
}
