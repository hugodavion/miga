//! Proof of concept: account + team + notation → gcsim configuration on stdout.
//!
//! cargo run -p miga-gcsim --example poc -- <GOOD json> <gcsim repo> <Team,Keys> "<notation>"
//! The gcsim repository is only read for its key lists (catalog), as data.

use std::collections::{BTreeMap, BTreeSet};

fn keys(repo: &str, file: &str) -> BTreeSet<String> {
    let t = std::fs::read_to_string(format!("{repo}/pkg/catalog/{file}")).expect("catalog");
    t.split("Key:")
        .skip(1)
        .filter_map(|s| s.split('"').nth(1).map(str::to_string))
        .collect()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let acc = miga_account::import_good_str(&std::fs::read_to_string(&a[1]).unwrap())
        .unwrap()
        .account;
    let (chars, weapons, sets) = (
        keys(&a[2], "character.dm.go"),
        keys(&a[2], "weapon.dm.go"),
        keys(&a[2], "artifact.dm.go"),
    );
    let team: Vec<String> = a[3].split(',').map(str::to_string).collect();
    let names: BTreeMap<String, String> =
        team.iter().map(|k| (k.to_lowercase(), k.clone())).collect();
    let plan = miga_engine::compile::parse(&a[4], &names).expect("notation");
    let script = miga_gcsim::script(&plan).expect("script");
    match miga_gcsim::config(
        miga_gamedata::embedded(),
        &acc,
        &team,
        &script,
        &miga_gcsim::Settings::default(),
        &|k| chars.contains(k),
        &|k| weapons.contains(k),
        &|k| sets.contains(k),
    ) {
        Ok(c) => print!("{c}"),
        Err(p) => eprintln!("{p:?}"),
    }
}
