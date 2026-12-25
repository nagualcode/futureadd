//! The factory presets, built in. Files in `factory/` and the list of them
//! come from `tools/gen_presets.py`. A file says only what differs from the
//! plug-in as it opens.

use crate::dsp::engine::Controls;
use crate::params::{FutureParams, KEYS};
use truce::prelude::*;

pub struct Preset {
    pub uuid: String,
    pub name: String,
    /// The effect it is a setting of.
    pub category: String,
    pub comment: String,
    /// Plain values, in the order of [`KEYS`].
    pub values: Vec<f64>,
}

include!("preset_files.rs");

fn parse(text: &str, open: &[f64]) -> Preset {
    let mut p = Preset { uuid: String::new(), name: String::new(), category: String::new(), comment: String::new(), values: open.to_vec() };
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[params]";
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        if inside {
            if let (Some(i), Ok(x)) = (KEYS.iter().position(|(n, _)| *n == k), v.parse()) {
                p.values[i] = x;
            }
        } else {
            let s = v.trim_matches('"').to_string();
            match k {
                "uuid" => p.uuid = s,
                "name" => p.name = s,
                "category" => p.category = s,
                "comment" => p.comment = s,
                _ => {}
            }
        }
    }
    p
}

pub fn library() -> &'static [Preset] {
    static LIB: std::sync::OnceLock<Vec<Preset>> = std::sync::OnceLock::new();
    LIB.get_or_init(|| {
        let infos = FutureParams::new().param_infos();
        let open: Vec<f64> = KEYS
            .iter()
            .map(|(_, id)| {
                let id: u32 = (*id).into();
                infos.iter().find(|i| i.id == id).map_or(0.0, |i| i.default_plain)
            })
            .collect();
        FILES.iter().map(|t| parse(t, &open)).collect()
    })
}

pub fn apply(p: &Preset, params: &FutureParams) {
    for ((_, id), x) in KEYS.iter().zip(&p.values) {
        params.set_plain((*id).into(), *x);
    }
}

pub fn controls(p: &Preset) -> Controls {
    let params = FutureParams::new();
    apply(p, &params);
    params.controls()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::{EFFECTS, key_id};

    #[test]
    fn every_file_is_built_in_and_every_key_is_known_and_in_range() {
        let infos = FutureParams::new().param_infos();
        let mut n = 0;
        for cat in std::fs::read_dir("factory").unwrap() {
            for f in std::fs::read_dir(cat.unwrap().path()).unwrap() {
                let text = std::fs::read_to_string(f.unwrap().path()).unwrap();
                n += 1;
                for l in text.lines().skip_while(|l| *l != "[params]").skip(1).filter(|l| l.contains('=')) {
                    let (k, v) = l.split_once('=').unwrap();
                    let id: u32 = key_id(k.trim()).unwrap_or_else(|| panic!("{l}")).into();
                    let (r, v) = (&infos.iter().find(|i| i.id == id).unwrap().range, v.trim().parse::<f64>().unwrap());
                    assert!((r.denormalize(r.normalize(v)) - v).abs() < 1e-3 * (1.0 + v.abs()), "{l}");
                }
            }
        }
        assert_eq!(n, library().len(), "run tools/gen_presets.py");
        for p in library() {
            assert!(!p.name.is_empty() && !p.comment.is_empty());
            assert_eq!(library().iter().filter(|q| q.name == p.name).count(), 1, "{} twice", p.name);
            assert_eq!(p.category, EFFECTS[controls(p).kind as usize], "{} is in the wrong family", p.name);
        }
    }

    /// The first of every family is the effect as the original opens it: only
    /// the level is ours.
    #[test]
    fn the_first_of_every_family_is_the_original_s_own() {
        let open = FutureParams::new().controls();
        for name in EFFECTS {
            let c = controls(library().iter().find(|p| p.category == name).unwrap());
            assert_eq!(Controls { kind: open.kind, output: open.output, ..c }, open, "{name}");
        }
    }
}
