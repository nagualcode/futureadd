//! Offline ears.
//!
//! `futureadd-render presets [dir]`: a table of what every preset measures,
//! and the wavs, if told where.
//! `futureadd-render full <dir>`: the presets with every control written out,
//! for hosts that would otherwise keep what the last one left behind.
//! `futureadd-render speed`: how many times faster than time each preset runs.
//! `futureadd-render raw <in> <out> <rate> <block> [control=value …]`: stereo
//! 64-bit floats through the engine, for the bench in `tools/bench`.

use futureadd::dsp::engine::{Controls, Engine};
use futureadd::hand;
use futureadd::params::{self, FutureParams, KEYS};
use futureadd::presets::{controls, library};
use std::io::Write;
use truce::prelude::*;

const FS: f64 = 48_000.0;

fn play(c: &Controls, x: &[f32], tail: f64, fs: f64) -> [Vec<f32>; 2] {
    let mut e = Engine::new(fs);
    let mut l = x.to_vec();
    l.resize(x.len() + (tail * fs) as usize, 0.0);
    let mut r = l.clone();
    for (l, r) in l.chunks_mut(256).zip(r.chunks_mut(256)) {
        e.process(c, l, r);
    }
    [l, r]
}

fn wav(path: &str, o: &[Vec<f32>; 2]) {
    let mut d = Vec::new();
    let n = o[0].len() * 4;
    d.extend(b"RIFF");
    d.extend((36 + n as u32).to_le_bytes());
    d.extend(b"WAVEfmt ");
    d.extend(16u32.to_le_bytes());
    d.extend([1, 0, 2, 0]);
    d.extend((FS as u32).to_le_bytes());
    d.extend((FS as u32 * 4).to_le_bytes());
    d.extend([4, 0, 16, 0]);
    d.extend(b"data");
    d.extend((n as u32).to_le_bytes());
    for (l, r) in o[0].iter().zip(&o[1]) {
        for x in [l, r] {
            d.extend(((x.clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes());
        }
    }
    std::fs::File::create(path).and_then(|mut f| f.write_all(&d)).expect(path);
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("presets") => {
            println!("name\tcategory\tlufs\tpeak");
            let x = hand::guitar(FS);
            let peak = |o: &[Vec<f32>; 2]| db(o.iter().flatten().fold(0.0f32, |m, x| m.max(x.abs())));
            let dry = [x.clone(), x.clone()];
            println!("(the guitar itself)\t-\t{:.2}\t{:.2}", hand::loudness([&dry[0], &dry[1]], FS), peak(&dry));
            for (i, p) in library().iter().enumerate() {
                let o = play(&controls(p), &x, if a.len() > 2 { 0.5 } else { 0.0 }, FS);
                let n = x.len();
                println!("{}\t{}\t{:.2}\t{:.2}", p.name, p.category, hand::loudness([&o[0][..n], &o[1][..n]], FS), peak(&o));
                if let Some(d) = a.get(2) {
                    std::fs::create_dir_all(d).unwrap();
                    wav(&format!("{d}/{:02} {} - {}.wav", i + 1, p.category, p.name), &o);
                }
            }
        }
        Some("full") => {
            let root = std::path::Path::new(a.get(2).expect("where to"));
            for (i, p) in library().iter().enumerate() {
                // Numbered, so that a host lists them in our order.
                let family = params::EFFECTS.iter().position(|e| *e == p.category).unwrap() + 1;
                let dir = root.join(format!("{family:02} {}", p.category));
                std::fs::create_dir_all(&dir).unwrap();
                let mut t = format!("uuid = \"{}\"\nname = \"{}\"\ncategory = \"{}\"\nauthor = \"Jardim Sonoro\"\ncomment = \"{}\"\n\n[params]\n", p.uuid, p.name, p.category, p.comment);
                for ((_, id), x) in KEYS.iter().zip(&p.values) {
                    t += &format!("{} = {x:?}\n", u32::from(*id));
                }
                std::fs::write(dir.join(format!("{:02} {}.preset", i + 1, p.name.replace('\'', ""))), t).unwrap();
            }
        }
        Some("speed") => {
            let mut worst = (f64::MAX, "");
            let mut sum = 0.0;
            let x = hand::guitar(FS);
            for p in library() {
                let c = controls(p);
                let t = std::time::Instant::now();
                std::hint::black_box(play(&c, &x, 0.0, FS));
                let k = x.len() as f64 / FS / t.elapsed().as_secs_f64();
                println!("{k:6.0}x  {} / {}", p.category, p.name);
                sum += 1.0 / k;
                if k < worst.0 {
                    worst = (k, &p.name);
                }
            }
            println!("mean {:.0}x, slowest {:.0}x ({})", library().len() as f64 / sum, worst.0, worst.1);
        }
        Some("raw") => {
            let fs: f64 = a[4].parse().unwrap();
            let block: usize = a[5].parse().unwrap();
            let params = FutureParams::new();
            for kv in &a[6..] {
                let (k, v) = kv.split_once('=').expect("control=value");
                let id = params::key_id(k).unwrap_or_else(|| panic!("no control is called {k}"));
                params.set_plain(id.into(), v.parse().unwrap());
            }
            let c = params.controls();
            let x: Vec<f64> = std::fs::read(&a[2]).unwrap().as_chunks::<8>().0.iter().map(|b| f64::from_le_bytes(*b)).collect();
            let mut l: Vec<f32> = x.iter().step_by(2).map(|x| *x as f32).collect();
            let mut r: Vec<f32> = x.iter().skip(1).step_by(2).map(|x| *x as f32).collect();
            let mut e = Engine::new(fs);
            for (l, r) in l.chunks_mut(block).zip(r.chunks_mut(block)) {
                e.process(&c, l, r);
            }
            let o: Vec<u8> = l.iter().zip(&r).flat_map(|(l, r)| [f64::from(*l), f64::from(*r)]).flat_map(f64::to_le_bytes).collect();
            std::fs::write(&a[3], o).unwrap();
        }
        _ => eprintln!("futureadd-render presets [dir] | full <dir> | speed | raw <in> <out> <rate> <block> [control=value …]"),
    }
}
