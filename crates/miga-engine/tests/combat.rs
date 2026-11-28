use miga_account::import_good_str;
use miga_engine::combat::{Assumptions, Metric, combat_stats, compare_sets, compare_weapons};
use miga_engine::damage::Enemy;
use miga_gamedata::embedded;
use std::collections::BTreeMap;

fn account(weapon: &str, set: &str) -> miga_account::Account {
    let arts: Vec<String> = ["flower", "plume", "sands", "goblet", "circlet"]
        .iter()
        .zip(["hp", "atk", "atk_", "pyro_dmg_", "critRate_"])
        .map(|(slot, main)| format!(r#"{{"setKey":"{set}","slotKey":"{slot}","level":20,"rarity":5,"mainStatKey":"{main}","location":"Bennett","lock":false,"substats":[]}}"#))
        .collect();
    let json = format!(
        r#"{{"format":"GOOD","version":2,"source":"synthetic",
      "characters":[{{"key":"Bennett","level":90,"constellation":0,"ascension":6,"talent":{{"auto":1,"skill":1,"burst":1}}}}],
      "weapons":[{{"key":"{weapon}","level":90,"ascension":6,"refinement":1,"location":"Bennett","lock":true}}],
      "artifacts":[{}]}}"#,
        arts.join(",")
    );
    import_good_str(&json).unwrap().account
}

fn stats_of(acc: &miga_account::Account, a: Assumptions) -> miga_engine::combat::CombatStats {
    let ch = acc.character("Bennett").unwrap();
    let arts: Vec<_> = acc.artifacts_of("Bennett").map(|(_, x)| x).collect();
    combat_stats(
        embedded(),
        ch,
        acc.weapon_of("Bennett").map(|(_, w)| w),
        &arts,
        a,
    )
}

/// Noblesse Oblige: 2pc Burst DMG +20 % always; 4pc team ATK +20 % after a burst.
#[test]
fn set_effects_with_and_without_conditions() {
    let acc = account("SkywardBlade", "NoblesseOblige");
    let on = stats_of(&acc, Assumptions::default());
    let off = stats_of(
        &acc,
        Assumptions {
            conditions_on: false,
            max_stacks: false,
        },
    );
    assert!((on.stats.totals["burst_dmg_"] - 0.2).abs() < 1e-9);
    assert!(
        (off.stats.totals["burst_dmg_"] - 0.2).abs() < 1e-9,
        "2pc is unconditional"
    );
    let atk_pct = |s: &miga_engine::combat::CombatStats| {
        (s.stats.totals["atk"] - s.stats.base_atk - 311.0) / s.stats.base_atk
    };
    assert!(
        (atk_pct(&on) - atk_pct(&off) - 0.2).abs() < 1e-9,
        "4pc adds 20 % ATK when on"
    );
}

/// Marechaussee Hunter 4pc: CRIT Rate +12 % per stack, 3 stacks.
#[test]
fn stacking_set_effect() {
    let acc = account("SkywardBlade", "MarechausseeHunter");
    let on = stats_of(&acc, Assumptions::default());
    let off = stats_of(
        &acc,
        Assumptions {
            conditions_on: false,
            max_stacks: false,
        },
    );
    assert!((on.stats.totals["critRate_"] - off.stats.totals["critRate_"] - 0.36).abs() < 1e-9);
}

/// Mistsplitter Reforged R1: +12 % elemental DMG for every element (unconditional).
#[test]
fn weapon_passive_applies() {
    let acc = account("MistsplitterReforged", "NoblesseOblige");
    let s = stats_of(
        &acc,
        Assumptions {
            conditions_on: false,
            max_stacks: false,
        },
    );
    assert!(
        (s.stats.totals["pyro_dmg_"] - (0.466 + 0.12)).abs() < 1e-9,
        "{}",
        s.stats.totals["pyro_dmg_"]
    );
}

#[test]
fn comparisons_are_relative_to_current() {
    let acc = account("SkywardBlade", "NoblesseOblige");
    let ch = acc.character("Bennett").unwrap();
    let arts: Vec<_> = acc.artifacts_of("Bennett").map(|(_, x)| x).collect();
    let w = acc.weapon_of("Bennett").map(|(_, w)| w);
    let metric = Metric {
        hits: vec!["skill_press".into()],
    };
    let rows = compare_weapons(
        embedded(),
        ch,
        w,
        &BTreeMap::new(),
        &arts,
        &metric,
        Enemy::default(),
        Assumptions::default(),
    );
    let cur = rows.iter().find(|r| r.current).unwrap();
    assert_eq!(cur.key, "SkywardBlade");
    assert!((cur.relative - 1.0).abs() < 1e-12);
    assert!(rows.len() > 20 && rows.iter().all(|r| r.value > 0.0));
    let sets = compare_sets(
        embedded(),
        ch,
        w,
        &arts,
        &metric,
        Enemy::default(),
        Assumptions::default(),
    );
    assert!(
        sets.iter()
            .any(|r| r.current && r.set == "NoblesseOblige" && (r.relative - 1.0).abs() < 1e-12)
    );
}

/// Royal weapons lose stacks on CRIT: "max stacks" must not apply to them.
#[test]
fn royal_stacks_are_not_assumed() {
    let acc = account("RoyalLongsword", "NoblesseOblige");
    let s = stats_of(&acc, Assumptions::default());
    // 5 % base + 0 stacks; circlet main stat CRIT Rate 31.1 %.
    assert!(
        (s.stats.totals["critRate_"] - (0.05 + 0.311)).abs() < 1e-9,
        "{}",
        s.stats.totals["critRate_"]
    );
}

/// Every stack override quotes the passive text that justifies it.
#[test]
fn stack_overrides_are_sourced() {
    let v: serde_json::Value = serde_json::from_str(include_str!(
        "../../../gamedata/manual/stack_overrides.json"
    ))
    .unwrap();
    let texts = miga_gamedata::embedded_texts(miga_gamedata::Lang::En);
    for (k, o) in v["weapons"].as_object().unwrap() {
        let passive = texts.weapons[k].passive_by_refinement[0].clone();
        let plain: String = passive
            .split('<')
            .map(|p| p.split_once('>').map(|x| x.1).unwrap_or(p))
            .collect();
        assert!(plain.contains(o["evidenceEn"].as_str().unwrap()), "{k}");
    }
}
