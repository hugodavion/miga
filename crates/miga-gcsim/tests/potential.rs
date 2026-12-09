//! Potential mode: picking teams per main DPS and checking owned weapons.
use miga_gcsim::analysis::Ranked;
use miga_gcsim::potential::{carry_of, top_per_carry, weapons_owned};
use miga_gcsim::result::Gear;
use serde_json::json;
use std::collections::BTreeMap;

/// A ranked team whose DPS is split as `dps` (character → DPS); `total` is the sum.
fn ranked(id: &str, targets: u32, dps: &[(&str, f64)]) -> Ranked {
    let total: f64 = dps.iter().map(|(_, d)| d).sum();
    serde_json::from_value(json!({
        "team": dps.iter().map(|(k, _)| k).collect::<Vec<_>>(),
        "entryId": id, "description": "", "submitter": "", "created": 0,
        "publishedDps": total, "variants": 1, "dps": total, "sd": 0.0,
        "characterDps": dps.iter().cloned().collect::<BTreeMap<_, _>>(),
        "waits": {}, "iterations": 30, "targets": targets,
    }))
    .unwrap()
}

fn gear(weapon: &str) -> Gear {
    Gear { weapon: weapon.into(), refine: 1, level: 90, sets: BTreeMap::new() }
}

fn account(weapons: &[&str]) -> miga_account::Account {
    let list: Vec<String> = weapons
        .iter()
        .map(|k| format!(r#"{{"key":"{k}","level":1,"ascension":0,"refinement":1,"location":"","lock":false}}"#))
        .collect();
    let json = format!(
        r#"{{"format":"GOOD","version":2,"source":"synthetic","characters":[],"weapons":[{}],"artifacts":[]}}"#,
        list.join(",")
    );
    miga_account::import_good_str(&json).unwrap().account
}

#[test]
fn carry_is_the_member_with_the_most_damage() {
    let d: BTreeMap<String, f64> = [("Bennett", 10.0), ("Hu Tao", 90.0), ("Xingqiu", 40.0)]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
    assert_eq!(carry_of(&d), Some("Hu Tao"));
    assert_eq!(carry_of(&BTreeMap::new()), None);
}

#[test]
fn top_per_carry_gives_three_teams_per_carry_not_ten_of_the_best() {
    let mut all = Vec::new();
    // Six teams of carry A, from 100 down; two of carry B.
    for i in 0..6 {
        all.push(ranked(&format!("a{i}"), 1, &[("A", 100.0 - i as f64), ("S", 10.0)]));
    }
    all.push(ranked("b0", 1, &[("B", 80.0), ("S", 10.0)]));
    all.push(ranked("b1", 1, &[("B", 70.0), ("S", 10.0)]));
    let ids: Vec<&str> = top_per_carry(&all, 1, 3).iter().map(|r| r.entry_id.as_str()).collect();
    assert_eq!(ids, vec!["a0", "a1", "a2", "b0", "b1"]);
}

#[test]
fn top_per_carry_ignores_other_target_counts() {
    let all = vec![ranked("one", 1, &[("A", 50.0)]), ranked("two", 2, &[("A", 90.0)])];
    let ids: Vec<&str> = top_per_carry(&all, 2, 3).iter().map(|r| r.entry_id.as_str()).collect();
    assert_eq!(ids, vec!["two"]);
}

#[test]
fn weapons_owned_counts_copies() {
    let mut g = BTreeMap::new();
    g.insert("xingqiu".to_string(), gear("thecatch"));
    g.insert("furina".to_string(), gear("thecatch"));
    assert!(!weapons_owned(&g, &account(&["TheCatch"])), "two members, one copy");
    assert!(weapons_owned(&g, &account(&["TheCatch", "TheCatch"])));
}

#[test]
fn weapons_owned_is_false_for_a_weapon_not_in_the_export() {
    let mut g = BTreeMap::new();
    g.insert("xingqiu".to_string(), gear("sacrificialsword"));
    assert!(!weapons_owned(&g, &account(&["TheCatch"])));
    assert!(weapons_owned(&BTreeMap::new(), &account(&[])), "no weapons asked, nothing missing");
}

// ---- Task 5: the first sort on the published build.

fn entry(config: &str, team: &[&str]) -> miga_gcsim::kqm::Entry {
    miga_gcsim::kqm::Entry {
        id: "e".into(),
        config: config.into(),
        description: String::new(),
        submitter: String::new(),
        created: 0,
        share_key: String::new(),
        team: team.iter().map(|s| s.to_string()).collect(),
        published_dps: 0.0,
        target_count: 1,
        valid: true,
        sim_duration: 60.0,
    }
}

fn two_character_account(bennett_cons: u32) -> miga_account::Account {
    miga_account::import_good_str(&format!(
        r#"{{"format":"GOOD","version":2,"source":"synthetic",
        "characters":[
          {{"key":"Bennett","level":90,"constellation":{bennett_cons},"ascension":6,"talent":{{"auto":1,"skill":1,"burst":1}}}},
          {{"key":"Kaeya","level":50,"constellation":0,"ascension":3,"talent":{{"auto":1,"skill":1,"burst":1}}}}],
        "weapons":[],"artifacts":[]}}"#
    ))
    .unwrap()
    .account
}

const PUBLISHED: &str = r#"options iteration=1000 swap_delay=12;
bennett char lvl=90/90 cons=0 talent=9,9,9;
bennett add weapon="aquilafavonia" refine=1 lvl=90/90;
bennett add stats hp=4780 atk=311 er=0.518;
kaeya char lvl=90/90 cons=2 talent=9,9,9;
kaeya add weapon="favsword" refine=3 lvl=90/90;
target lvl=100 resist=0.1 hp=100000;
active bennett;
while 1 { bennett skill; kaeya skill; }
"#;

#[test]
fn published_config_uses_the_players_constellations_and_keeps_the_rest() {
    use miga_gcsim::potential::published_config;
    let e = entry(PUBLISHED, &["bennett", "kaeya"]);
    let out = published_config(&e, &two_character_account(6), 30);
    assert!(out.contains("bennett char lvl=90/90 cons=6 talent=9,9,9;"), "{out}");
    assert!(out.contains("kaeya char lvl=90/90 cons=0 talent=9,9,9;"), "own cons, not the published 2:\n{out}");
    assert!(
        out.contains("bennett add stats hp=4780 atk=311 er=0.518;"),
        "published gear untouched:\n{out}"
    );
    assert!(out.contains("kaeya add weapon=\"favsword\" refine=3 lvl=90/90;"), "{out}");
    assert!(out.contains("iteration=30") && out.contains("duration=60"), "{out}");
    assert!(!out.contains("hp=100000"), "fixed-length fight, not a target-HP fight:\n{out}");
}

#[test]
fn a_variant_is_kept_only_when_the_box_is_off_or_weapons_are_owned() {
    use miga_gcsim::potential::keep_variant;
    let mut g = BTreeMap::new();
    g.insert("xingqiu".to_string(), gear("sacrificialsword"));
    assert!(keep_variant(false, &g, &account(&[])), "box unchecked: everything stays");
    assert!(!keep_variant(true, &g, &account(&["TheCatch"])));
    assert!(keep_variant(true, &g, &account(&["SacrificialSword"])));
}

#[test]
fn owned_weapons_go_to_the_members_with_the_most_damage_best_copy_first() {
    use miga_gcsim::potential::with_owned_weapons;
    let cfg = "xingqiu add weapon=\"sacsword\" refine=1 lvl=90/90;\nfurina add weapon=\"sacsword\" refine=1 lvl=90/90;\n";
    // Furina's script reads "xingqiu char", so declare the characters too.
    let cfg = format!("xingqiu char lvl=90/90 cons=0 talent=9,9,9;\nfurina char lvl=90/90 cons=0 talent=9,9,9;\n{cfg}");
    let team = vec!["xingqiu".to_string(), "furina".to_string()];
    let mut g = BTreeMap::new();
    g.insert("xingqiu".to_string(), gear("sacrificialsword"));
    g.insert("furina".to_string(), gear("sacrificialsword"));
    let dps: BTreeMap<String, f64> = [("xingqiu".to_string(), 10.0), ("furina".to_string(), 90.0)].into();
    let mut acc = account(&["SacrificialSword", "SacrificialSword"]);
    acc.weapons[0].refinement = 1;
    acc.weapons[1].refinement = 5;
    let out = with_owned_weapons(&cfg, &team, &dps, &g, &acc);
    assert!(out.contains("furina add weapon=\"sacsword\" refine=5 lvl=90/90;"), "{out}");
    assert!(out.contains("xingqiu add weapon=\"sacsword\" refine=1 lvl=90/90;"), "{out}");
}
