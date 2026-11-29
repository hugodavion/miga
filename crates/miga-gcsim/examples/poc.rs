//! Proof of concept: account + team + notation → gcsim configuration on stdout.
//!
//! cargo run -p miga-gcsim --example poc -- <GOOD json> <Team,Keys> "<notation>"

use std::collections::BTreeMap;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let acc = miga_account::import_good_str(&std::fs::read_to_string(&a[1]).unwrap())
        .unwrap()
        .account;
    let team: Vec<String> = a[2].split(',').map(str::to_string).collect();
    let names: BTreeMap<String, String> =
        team.iter().map(|k| (k.to_lowercase(), k.clone())).collect();
    let plan = miga_engine::compile::parse(&a[3], &names).expect("notation");
    let script = miga_gcsim::script(&plan).expect("script");
    match miga_gcsim::config(
        miga_gamedata::embedded(),
        &acc,
        &team,
        &script,
        &miga_gcsim::Settings::default(),
    ) {
        Ok(c) => print!("{c}"),
        Err(p) => eprintln!("{p:?}"),
    }
}
