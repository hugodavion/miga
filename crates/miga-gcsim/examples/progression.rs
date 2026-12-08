//! Progression test on one published rotation with the account's builds (check of the
//! progression advice).
//! cargo run --release -p miga-gcsim --example progression -- <gcsim.exe> <GOOD json> <app kqm_db.json> <workdir> <entry id> [out.json]

use miga_gcsim::optimize::{Options, progression};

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
        weapon_lvl90: false,
        only_character: None,
        min_er_floors: Default::default(),
    };
    let t = std::time::Instant::now();
    let (members, measured) = progression(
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
        "{} in {:.0} s, {} measurements",
        entry.team.join("/"),
        t.elapsed().as_secs_f64(),
        measured.len()
    );
    if let Some(out) = a.get(6) {
        std::fs::write(out, serde_json::to_string(&members).unwrap()).unwrap();
    }
    for g in &members {
        println!(
            "  {} {:?} {}->{}: {:+.0} DPS",
            g.character,
            g.step,
            g.from,
            g.to,
            g.dps - g.base_dps
        );
    }
}
