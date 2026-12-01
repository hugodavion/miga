//! Why a weapon changes a team's DPS: the rotation replayed at 1,000 fights with the
//! member's current weapon and with another owned weapon, side by side (DPS per
//! character, waits, the member's final stats).
//! cargo run --release -p miga-gcsim --example why -- <gcsim.exe> <GOOD json> <app kqm_db.json> <workdir> <entry id> <character> <weapon key>

use miga_gcsim::optimize::with_weapon;
use miga_gcsim::{char_key, with_account_builds, with_duration, with_iterations};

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
    let (who, weapon) = (&a[6], &a[7]);
    let gd = miga_gamedata::embedded();
    let owned: Vec<String> = acc
        .characters
        .iter()
        .filter(|c| entry.team.contains(&char_key(&c.key)))
        .map(|c| c.key.clone())
        .collect();
    let idx = acc
        .weapons
        .iter()
        .enumerate()
        .filter(|(_, w)| &w.key == weapon)
        .max_by_key(|(_, w)| (w.refinement, w.level))
        .map(|(i, _)| i)
        .expect("weapon owned");
    let secs = if entry.sim_duration > 0.0 {
        entry.sim_duration
    } else {
        90.0
    };
    for (label, account) in [
        ("current", acc.clone()),
        ("tried", with_weapon(&acc, who, idx)),
    ] {
        let cfg = with_account_builds(gd, &account, entry, &owned).unwrap();
        let cfg = with_iterations(&with_duration(&cfg, secs), 1000);
        let r = miga_gcsim::run::run(
            std::path::Path::new(&a[1]),
            &cfg,
            &std::path::Path::new(&a[4]).join(label),
        )
        .unwrap();
        println!("== {label}: team {:.0} ± {:.0}", r.dps.mean, r.dps.sd);
        for (k, s) in &r.character_dps {
            println!("   {k}: {:.0}", s.mean);
        }
        for (k, w) in &r.waits {
            println!("   waits {k}: {w:?}");
        }
        if let Some(s) = r.final_stats.get(&char_key(who)) {
            println!(
                "   {who}: ER {:.1} %, ATK {:.0}, CR {:.1} %, CD {:.1} %",
                s.get("enerRech_").unwrap_or(&0.0),
                s.get("atk").unwrap_or(&0.0),
                s.get("critRate_").unwrap_or(&0.0),
                s.get("critDMG_").unwrap_or(&0.0)
            );
        }
    }
}
