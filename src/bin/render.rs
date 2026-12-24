//! Offline ears.
//!
//! `futureadd-render levels`: rewrites src/dsp/levels.rs.
//! `futureadd-render presets [dir]`: a table of what every preset measures,
//! and the wavs, if told where.
//! `futureadd-render full <dir>`: the presets with every control written out, for
//! hosts that would otherwise keep what the last one left behind.
//! `futureadd-render speed`: how many times faster than time each preset runs.

use futureadd::dsp::V;
use futureadd::dsp::amp::{self, Amp};
use futureadd::dsp::engine::Engine;
use futureadd::dsp::stomp::{self, Stomp};
use futureadd::hand;
use futureadd::params::Controls;
use futureadd::presets::{controls, library};
use std::io::Write;

const FS: f64 = 48_000.0;

fn play(c: &Controls, x: &[f64], tail: f64) -> [Vec<f64>; 2] {
    let mut e = Engine::new(FS);
    let n = x.len() + (tail * FS) as usize;
    let mut o = [Vec::with_capacity(n), Vec::with_capacity(n)];
    for i in 0..n {
        let y = e.step(c, 120.0, V::all(x.get(i).copied().unwrap_or(0.0)));
        o[0].push(y.0[0]);
        o[1].push(y.0[1]);
    }
    o
}

fn wav(path: &str, o: &[Vec<f64>; 2]) {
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

fn levels() {
    let x = hand::guitar(FS);
    let want = hand::loudness([&x, &x], FS) + 3.0;
    let table = |name: &str, kinds: usize, f: &dyn Fn(usize, f64) -> Vec<f64>| {
        let rows: Vec<String> = (0..kinds)
            .map(|k| {
                let r: Vec<String> = (0..5).map(|g| f(k, 0.25 * g as f64)).map(|y| format!("{:.1}", want - hand::loudness([&y, &y], FS))).collect();
                format!("    [{}],", r.join(", "))
            })
            .collect();
        format!("pub const {name}: [[f64; 5]; {kinds}] = [\n{}\n];\n", rows.join("\n"))
    };
    let through = |mut f: Box<dyn FnMut(&mut [V])>| -> Vec<f64> {
        let mut b: Vec<V> = x.iter().map(|x| V::all(*x)).collect();
        b.chunks_mut(futureadd::dsp::TICK).for_each(&mut f);
        b.iter().map(|v| v.mid()).collect()
    };
    let old = include_str!("../dsp/levels.rs");
    let (a, s) = (old.contains("STOMP: [[f64; 5]; 8] = [[0.0; 5]; 8]"), old.contains("AMP: [[f64; 5]; 12] = [[0.0; 5]; 12]"));
    assert!(a && s, "set both tables back to zero first, or they would be measured through themselves");
    let stomps = table("STOMP", stomp::KINDS, &|k, g| {
        let mut p = Stomp::new(FS);
        through(Box::new(move |b| p.run(b, k, g, 0.5)))
    });
    let amps = table("AMP", amp::KINDS, &|k, g| {
        let mut p = Amp::new(FS);
        through(Box::new(move |b| p.run(b, k, [g, 0.5, 0.5, 0.5, 0.4])))
    });
    let head = &old[..old.find("pub const").unwrap()];
    std::fs::write("src/dsp/levels.rs", format!("{head}{stomps}\n{amps}")).unwrap();
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("levels") => levels(),
        Some("presets") => {
            println!("name\tcategory\tlufs\tpeak\tcrest\tcentroid");
            for (i, p) in library().iter().enumerate() {
                let x = hand::for_category(&p.category, FS);
                let c = controls(p);
                let o = play(&c, &x, if a.len() > 2 { 2.5 } else { 0.0 });
                let n = x.len();
                let l = hand::loudness([&o[0][..n], &o[1][..n]], FS);
                let peak = o.iter().flatten().fold(0.0f64, |m, x| m.max(x.abs()));
                let rms = (o[0][..n].iter().map(|x| x * x).sum::<f64>() / n as f64).sqrt();
                // Brightness, by the ratio of the slope to the thing itself.
                let slope = (o[0][..n].windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f64>() / n as f64).sqrt();
                println!("{}\t{}\t{l:.2}\t{:.2}\t{:.1}\t{:.0}", p.name, p.category, 20.0 * peak.log10(), 20.0 * (peak / rms).log10(), slope / rms * FS / std::f64::consts::TAU);
                if let Some(d) = a.get(2) {
                    std::fs::create_dir_all(d).unwrap();
                    wav(&format!("{d}/{:02} {}.wav", i + 1, p.name), &o);
                }
            }
        }
        Some("full") => {
            let root = std::path::Path::new(a.get(2).expect("where to"));
            for (i, p) in library().iter().enumerate() {
                // Numbered, so that a host lists them in our order.
                let family = library().iter().take(i + 1).fold((0, ""), |(n, last), q| if q.category == last { (n, last) } else { (n + 1, &q.category) }).0;
                let dir = root.join(format!("{family:02} {}", p.category));
                std::fs::create_dir_all(&dir).unwrap();
                let mut t = format!("uuid = \"{}\"\nname = \"{}\"\ncategory = \"{}\"\nauthor = \"Jardim Sonoro\"\ncomment = \"{}\"\n\n[params]\n", p.uuid, p.name, p.category, p.comment);
                for ((_, id), x) in futureadd::params::KEYS.iter().zip(&p.values) {
                    t += &format!("{} = {x:?}\n", u32::from(*id));
                }
                let name: String = p.name.chars().map(|c| if c == 'ã' { 'a' } else { c }).collect();
                std::fs::write(dir.join(format!("{:02} {name}.preset", i + 1)), t).unwrap();
            }
        }
        Some("speed") => {
            let mut worst = (f64::MAX, "");
            let mut sum = 0.0;
            for p in library() {
                let x = hand::guitar(FS);
                let c = controls(p);
                let t = std::time::Instant::now();
                std::hint::black_box(play(&c, &x, 0.0));
                let k = x.len() as f64 / FS / t.elapsed().as_secs_f64();
                sum += 1.0 / k;
                if k < worst.0 {
                    worst = (k, &p.name);
                }
            }
            println!("mean {:.0}x, slowest {:.0}x ({})", library().len() as f64 / sum, worst.0, worst.1);
        }
        _ => eprintln!("futureadd-render levels | presets [dir] | full <dir> | speed"),
    }
}
