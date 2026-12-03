use miga_gcsim::read_result;
use serde_json::json;
use std::collections::BTreeMap;

fn stat(mean: f64) -> serde_json::Value {
    json!({ "min": mean, "max": mean, "mean": mean, "sd": 0.0 })
}

/// A made-up gcsim result in the shape gcsim v2.50.0 writes.
fn result() -> String {
    let mut snapshot = vec![0.0; 26];
    snapshot[3] = 20000.0; // HP total
    snapshot[9] = 0.6; // CRIT Rate, fraction
    json!({
        "sim_version": "test",
        "character_details": [
            { "name": "ayaka", "snapshot": snapshot },
            { "name": "bennett", "snapshot": vec![0.0; 26] }
        ],
        "statistics": {
            "iterations": 10,
            "duration": stat(90.0),
            "dps": stat(1000.0),
            "character_dps": [stat(700.0), stat(300.0)],
            "failed_actions": [{ "insufficient_energy": stat(2.5) }, {}]
        }
    })
    .to_string()
}

#[test]
fn reads_final_stats_in_percent_points() {
    let r = read_result(&result()).unwrap();
    assert_eq!(r.final_stats["ayaka"]["hp"], 20000.0);
    assert!((r.final_stats["ayaka"]["critRate_"] - 60.0).abs() < 1e-9);
    assert_eq!(r.waits["ayaka"]["insufficient_energy"], 2.5);
}

#[test]
fn keys_go_back_to_the_account() {
    let keys: BTreeMap<String, String> =
        [("ayaka".to_string(), "KamisatoAyaka".to_string())].into();
    let r = read_result(&result()).unwrap().keyed_by(&keys);
    assert_eq!(r.character_dps["KamisatoAyaka"].mean, 700.0);
    assert!(r.waits.contains_key("KamisatoAyaka"));
    assert!(r.final_stats.contains_key("KamisatoAyaka"));
    assert!(
        r.character_dps.contains_key("bennett"),
        "keys not in the map are kept"
    );
}

#[test]
fn config_key_follows_the_exact_configuration() {
    use miga_gcsim::analysis::config_key;
    let a = "options iteration=30 duration=90;\nskirk char lvl=90/90;";
    assert_eq!(config_key(a), config_key(a));
    assert_ne!(config_key(a), config_key(&a.replace("lvl=90", "lvl=80")));
}

#[test]
fn one_and_two_target_variants_are_ranked_apart() {
    use miga_gcsim::analysis::candidates;
    use miga_gcsim::kqm::Entry;
    let acc = miga_account::import_good_str(
        r#"{"format":"GOOD","version":2,"source":"synthetic",
        "characters":[{"key":"Bennett","level":90,"constellation":6,"ascension":6,"talent":{"auto":1,"skill":1,"burst":1}}],
        "weapons":[{"key":"SkywardBlade","level":90,"ascension":6,"refinement":1,"location":"Bennett","lock":true}],
        "artifacts":[]}"#,
    )
    .unwrap()
    .account;
    let entry = |id: &str, targets: u32| Entry {
        id: id.into(),
        config: String::new(),
        description: String::new(),
        submitter: String::new(),
        created: 0,
        share_key: String::new(),
        team: vec!["bennett".into()],
        published_dps: 0.0,
        target_count: targets,
        valid: true,
        sim_duration: 0.0,
    };
    let entries = vec![entry("a", 1), entry("b", 1), entry("c", 2)];
    let (groups, _) = candidates(&entries, &acc);
    let mut sizes: Vec<usize> = groups.iter().map(Vec::len).collect();
    sizes.sort();
    assert_eq!(
        sizes,
        vec![1, 2],
        "same team: one group on 1 target, one on 2"
    );
}

#[test]
fn potential_auto_equips_naked_member_without_stealing_from_teammate() {
    use miga_gcsim::analysis::{auto_equip_team, er_rescue_variants};
    let acc = miga_account::import_good_str(
        r#"{"format":"GOOD","version":2,"source":"synthetic",
        "characters":[
            {"key":"Bennett","level":90,"constellation":6,"ascension":6,"talent":{"auto":1,"skill":9,"burst":9}},
            {"key":"Xingqiu","level":90,"constellation":6,"ascension":6,"talent":{"auto":1,"skill":9,"burst":9}}
        ],
        "weapons":[
            {"key":"SkywardBlade","level":90,"ascension":6,"refinement":1,"location":"Bennett","lock":true},
            {"key":"FavoniusSword","level":90,"ascension":6,"refinement":5,"location":"","lock":true}
        ],
        "artifacts":[
            {"setKey":"NoblesseOblige","slotKey":"sands","level":20,"rarity":5,"mainStatKey":"atk_","location":"Bennett","substats":[]},
            {"setKey":"EmblemOfSeveredFate","slotKey":"sands","level":20,"rarity":5,"mainStatKey":"enerRech_","location":"","substats":[]}
        ]}"#,
    )
    .unwrap()
    .account;
    let gd = miga_gamedata::embedded();
    let team = vec!["Bennett".into(), "Xingqiu".into()];
    // Xingqiu is naked: auto_equip gives him FavoniusSword and the free Emblem ER sands,
    // without touching Bennett's SkywardBlade.
    let (equipped, who) = auto_equip_team(gd, &acc, &team);
    assert_eq!(who, vec!["Xingqiu"]);
    assert_eq!(equipped.weapon_of("Bennett").unwrap().1.key, "SkywardBlade");
    assert_eq!(
        equipped.weapon_of("Xingqiu").unwrap().1.key,
        "FavoniusSword"
    );
    assert_eq!(equipped.artifacts_of("Xingqiu").count(), 1);

    // ER rescue builds a concrete variant when Bennett stalls on energy.
    let rescues = er_rescue_variants(gd, &acc, &team, &["Bennett".into()]);
    assert_eq!(rescues.len(), 2);
    assert_eq!(rescues[1].weapon_of("Bennett").unwrap().1.key, "FavoniusSword");
}

#[test]
fn detects_favonius_script_loops_and_deadlocks() {
    use miga_gcsim::analysis::{Measured, is_script_deadlock, script_required_weapons};
    use miga_gcsim::kqm::Entry;
    let entry = Entry {
        id: "e1".into(),
        config: "diona char lvl=90/90;\nwhile ( !.diona.mods.favonius-cd ) { diona attack; }\n".into(),
        description: String::new(),
        submitter: String::new(),
        created: 0,
        share_key: String::new(),
        team: vec!["diona".into()],
        published_dps: 52_700.0,
        target_count: 1,
        valid: true,
        sim_duration: 90.0,
    };
    let by_key = std::collections::BTreeMap::from([("diona".into(), "Diona".into())]);
    assert_eq!(
        script_required_weapons(&entry, &by_key),
        vec![("Diona".into(), "favonius")]
    );
    let mut stalled = Measured::timeout();
    stalled.timed_out = false;
    stalled.dps.mean = 640.5;
    assert!(is_script_deadlock(&entry, &stalled));
    stalled.dps.mean = 40_000.0;
    assert!(!is_script_deadlock(&entry, &stalled));
}
