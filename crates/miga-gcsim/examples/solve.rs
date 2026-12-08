//! Coupled global build solver benchmark on one published rotation.
//! cargo run --release -p miga-gcsim --example solve -- <gcsim.exe> <GOOD json> <app kqm_db.json> <workdir> <entry id> [out.json]

use miga_gcsim::optimize::{Options, solve_team};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let acc = miga_account::import_good_str(&std::fs::read_to_string(&a[2]).unwrap())
        .unwrap()
        .account;
    let cache: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&a[3]).unwrap()).unwrap();
    let entries: Vec<miga_gcsim::kqm::Entry> =
        serde_json::from_value(cache["entries"].clone()).unwrap();
    let entry = entries.iter().find(|e| e.id == a[5]).expect("entry");
    let known = Default::default();
    let opts = Options {
        iterations: 30,
        confirm_iterations: 1000,
        workers: 3,
        cancel: None,
        known: &known,
        weapon_lvl90: a.iter().any(|x| x == "--weapon-lvl90"),
        only_character: None,
        min_er_floors: Default::default(),
    };
    let t = std::time::Instant::now();
    let (advice, measured) = solve_team(
        miga_gamedata::embedded(),
        &acc,
        entry,
        std::path::Path::new(&a[1]),
        std::path::Path::new(&a[4]),
        &opts,
        &|_, _| {},
    )
    .expect("not cancelled");
    println!(
        "{}: {} gcsim runs in {:.1} s ({} cached)",
        entry.team.join("/"),
        advice.measured,
        t.elapsed().as_secs_f64(),
        measured.len()
    );
    for m in &advice.members {
        println!(
            "  {} (ER {:.0}% -> target {:.0}%, wait {:.1}s):",
            m.character, m.base_er, m.er_target, m.base_energy_wait
        );
        for b in &m.builds {
            let se = |sd: f64| sd / (b.iterations as f64).sqrt();
            println!(
                "    {} R{} lv{} | sets {:?} ({} fights): {:.0} vs {:.0} ({:+.0} ± {:.0})",
                b.weapon_key,
                b.refinement,
                b.weapon_level,
                b.sets,
                b.iterations,
                b.dps,
                b.base_dps,
                b.dps - b.base_dps,
                1.96 * se(b.sd).hypot(se(b.base_sd))
            );
        }
    }
    if let Some(c) = &advice.combined {
        let se = |sd: f64| sd / (c.iterations as f64).sqrt();
        println!(
            "  COMBINED ({:?}, {} fights): {:.0} -> {:.0} ({:+.0} ± {:.0})",
            c.changed,
            c.iterations,
            c.base_dps,
            c.dps,
            c.dps - c.base_dps,
            1.96 * se(c.sd).hypot(se(c.base_sd))
        );
    }
    if let Some(out) = a.get(6) {
        std::fs::write(out, serde_json::to_string(&advice).unwrap()).unwrap();
    }
}
