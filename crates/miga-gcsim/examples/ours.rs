//! Our timeline engine on the same account, team and notation (for comparison with gcsim).
//! cargo run -p miga-gcsim --example ours -- <GOOD json> <Team,Keys> "<notation>"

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
    let c = miga_engine::compile::compile(
        &team,
        &plan,
        miga_engine::compile::Options {
            gauge: true,
            ..Default::default()
        },
    )
    .expect("compile");
    let ms: Vec<miga_engine::team::Member> = team
        .iter()
        .filter_map(|k| acc.character(k))
        .map(|ch| miga_engine::team::Member {
            ch,
            weapon: acc.weapon_of(&ch.key).map(|(_, w)| w),
            artifacts: acc.artifacts_of(&ch.key).map(|(_, x)| x).collect(),
            reaction: None,
        })
        .collect();
    let m = miga_engine::timeline::evaluate(
        miga_gamedata::embedded(),
        &ms,
        miga_engine::damage::Enemy::default(),
        Default::default(),
        &c.timeline,
    );
    println!(
        "cycle {:.2} s, DPS {:.0}",
        c.timeline.duration_frames / 60.0,
        m.dps
    );
    for (k, v) in &m.per_character {
        println!("  {k} {:.0}", v / (c.timeline.duration_frames / 60.0));
    }
    println!(
        "assumed {} | gauge notes {:?}",
        m.assumed.len(),
        m.gauge_notes
    );
}
