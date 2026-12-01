//! Whether a gcsim release still gives M.I.G.A. what it reads, checked before a
//! release other than [`crate::run::PINNED`] is used.
//!
//! A reference fight is run and read the way every other result is. Bennett gets
//! one distinct added value for each stat, so each final stat is known exactly
//! from gcsim's own base values: a stat moved to another place in gcsim's result,
//! renamed or missing shows as a mismatch. The fight also needs DPS per character,
//! a wait (Xingqiu's skill cooldown), a reaction (Vaporize) and an aura (Hydro).
//! Nothing here depends on gcsim's balance numbers.

use crate::SimResult;
use crate::run::{RunError, run};
use std::path::Path;

/// The reference fight.
pub const REFERENCE: &str = "\
bennett char lvl=90/90 cons=0 talent=1,1,1;
bennett add weapon=\"dullblade\" refine=1 lvl=1/20;
bennett add stats hp=101 hp%=0.0102 atk=103 atk%=0.0104 def=105 def%=0.0106 er=0.0107 em=108 cr=0.0109 cd=0.0110 heal=0.0111;
bennett add stats pyro%=0.0112 hydro%=0.0113 cryo%=0.0114 electro%=0.0115 anemo%=0.0116 geo%=0.0117 dendro%=0.0118 phys%=0.0119 atkspd%=0.0120 dmg%=0.0121;
xingqiu char lvl=90/90 cons=0 talent=1,1,1;
xingqiu add weapon=\"dullblade\" refine=1 lvl=1/20;
options iteration=2 duration=20;
target lvl=100 resist=0.1;
active xingqiu;
while 1 { xingqiu skill; bennett skill; bennett burst; }
";

/// Bennett's final stats that equal the added value exactly (percent points):
/// neither his ascension stat (Energy Recharge) nor a Dull Blade adds to them.
/// Crit adds to the base 5 % / 50 %.
const EXACT: [(&str, f64); 14] = [
    ("eleMas", 108.0),
    ("critRate_", 5.0 + 1.09),
    ("critDMG_", 50.0 + 1.10),
    ("heal_", 1.11),
    ("pyro_dmg_", 1.12),
    ("hydro_dmg_", 1.13),
    ("cryo_dmg_", 1.14),
    ("electro_dmg_", 1.15),
    ("anemo_dmg_", 1.16),
    ("geo_dmg_", 1.17),
    ("dendro_dmg_", 1.18),
    ("physical_dmg_", 1.19),
    ("atkSPD_", 1.20),
    ("dmg_", 1.21),
];

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * b.abs().max(1.0)
}

/// What differs from what M.I.G.A. expects in the reference fight's result; empty
/// when everything it reads is there and in place.
pub fn mismatches(r: &SimResult) -> Vec<String> {
    let mut out = Vec::new();
    if r.iterations != 2 {
        out.push(format!("iterations: {}", r.iterations));
    }
    if r.dps.mean <= 0.0 {
        out.push("no team DPS".into());
    }
    for c in ["bennett", "xingqiu"] {
        if !r.character_dps.get(c).is_some_and(|s| s.mean > 0.0) {
            out.push(format!("no DPS for {c}"));
        }
    }
    let empty = Default::default();
    let s = r.final_stats.get("bennett").unwrap_or(&empty);
    let get = |k: &str| s.get(k).copied();
    for (k, want) in EXACT {
        match get(k) {
            Some(v) if close(v, want) => {}
            v => out.push(format!("{k}: {v:?}, expected {want}")),
        }
    }
    // Totals: base × (1 + %) + flat, from gcsim's own base values.
    for (total, base, pct, flat) in [
        ("hp", "base_hp", 1.02, 101.0),
        ("atk", "base_atk", 1.04, 103.0),
        ("def", "base_def", 1.06, 105.0),
    ] {
        match (get(total), get(base)) {
            (Some(t), Some(b)) if b > 0.0 && close(t, b * (1.0 + pct / 100.0) + flat) => {}
            (t, b) => out.push(format!("{total}: {t:?} from base {b:?}")),
        }
    }
    // Energy Recharge: 100 % + the added 1.07 % + an ascension bonus gcsim knows.
    if !get("enerRech_").is_some_and(|v| v > 101.07 - 1e-6) {
        out.push(format!("enerRech_: {:?}", get("enerRech_")));
    }
    if !r
        .waits
        .get("xingqiu")
        .and_then(|w| w.get("skill_cd"))
        .is_some_and(|v| *v > 0.0)
    {
        out.push("no skill cooldown wait for xingqiu".into());
    }
    if !r
        .profile
        .reactions
        .get("vaporize")
        .is_some_and(|v| *v > 0.0)
    {
        out.push("no vaporize reaction".into());
    }
    if !r.profile.auras.get("hydro").is_some_and(|v| *v > 0.0) {
        out.push("no hydro aura".into());
    }
    out
}

/// Runs the reference fight with `gcsim` in `workdir`; `Ok(mismatches)`.
pub fn check(gcsim: &Path, workdir: &Path) -> Result<Vec<String>, RunError> {
    run(gcsim, REFERENCE, workdir).map(|r| mismatches(&r))
}
