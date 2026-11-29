use miga_account::import_good_str;
use miga_engine::combat::Assumptions;
use miga_engine::damage::Enemy;
use miga_engine::rotation::{Rotation, RotationKind, Step, evaluate as rot_eval};
use miga_engine::team::{Member, Swap, evaluate, evaluate_with_swap};
use miga_gamedata::embedded;

/// Real account (local only): a full weapon DPS table for a 4-member team stays fast.
#[test]
fn weapon_table_speed_if_private_present() {
    let p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/private/real-account-2026-11-27.json");
    let Ok(json) = std::fs::read_to_string(p) else {
        return;
    };
    let acc = import_good_str(&json).unwrap().account;
    let team = ["Skirk", "Escoffier", "Furina", "Vodyanitsa"];
    let ms: Vec<Member> = team
        .iter()
        .filter_map(|k| acc.character(k))
        .map(|c| Member {
            ch: c,
            weapon: acc.weapon_of(&c.key).map(|(_, w)| w),
            artifacts: acc.artifacts_of(&c.key).map(|(_, x)| x).collect(),
            reaction: None,
        })
        .collect();
    let base = evaluate(embedded(), &ms, Enemy::default(), Assumptions::default());
    // Test-only rotation (a player-style entry), not shipped anywhere.
    let hit = base.members[0].hits[0].id.clone();
    let rot = Rotation {
        kind: RotationKind::Custom,
        duration: 10.0,
        steps: vec![Step {
            limited: false,
            factor: None,
            from: None,
            casts: None,
            character: "Skirk".into(),
            hit,
            count: 1.0,
            note: None,
        }],
        source: None,
        not_counted: vec![],
    };
    let t0 = std::time::Instant::now();
    let mut n = 0;
    for (key, w) in &embedded().weapons {
        if w.weapon_type != miga_gamedata::WeaponType::Sword || w.rarity < 3 {
            continue;
        }
        let weapon = miga_account::model::Weapon {
            key: key.clone(),
            level: 90,
            ascension: 6,
            refinement: 1,
            lock: false,
            equipped_by: Some("Skirk".into()),
        };
        let r = evaluate_with_swap(
            embedded(),
            &ms,
            0,
            Swap::Weapon(&weapon),
            Enemy::default(),
            Assumptions::default(),
        );
        assert!(rot_eval(&r, &rot).dps.is_finite());
        n += 1;
    }
    let ms_ = t0.elapsed().as_millis();
    println!("{n} weapons in {ms_} ms");
    assert!(ms_ < 5000);
}
