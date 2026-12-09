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
