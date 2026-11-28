use miga_account::import_good_str;
use miga_audit::{Flag, Issue, audit};
use miga_gamedata::{Lang, embedded};
use std::path::PathBuf;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

#[test]
fn beginner_audit() {
    let json = std::fs::read_to_string(fixtures().join("synthetic/beginner.json")).unwrap();
    let acc = import_good_str(&json).unwrap().account;
    let a = audit(&acc, embedded(), Lang::Fr);
    assert!(a.issues.is_empty(), "{:?}", a.issues);
    let t = a
        .characters
        .iter()
        .find(|c| c.key == "TravelerAnemo")
        .unwrap();
    assert_eq!(t.name, "Voyageur (Anemo)");
    assert_eq!(t.flags, vec![Flag::IncompleteArtifacts]);
    let amber = a.characters.iter().find(|c| c.key == "Amber").unwrap();
    assert_eq!(amber.weapon.as_ref().unwrap().key, "HuntersBow");
    assert_eq!(amber.flags, vec![Flag::NoArtifacts]);
}

#[test]
fn unknown_and_mismatched_content_is_reported() {
    let json = r#"{"format":"GOOD","version":2,"source":"synthetic",
      "characters":[{"key":"Bennett","level":90,"constellation":6,"ascension":6,"talent":{"auto":1,"skill":1,"burst":1}},
                    {"key":"NotARealCharacter","level":1,"constellation":0,"ascension":0,"talent":{"auto":1,"skill":1,"burst":1}}],
      "weapons":[{"key":"SkywardHarp","level":90,"ascension":6,"refinement":1,"location":"Bennett","lock":true},
                 {"key":"NotARealWeapon","level":1,"ascension":0,"refinement":1,"location":"","lock":false}],
      "artifacts":[{"setKey":"NotARealSet","slotKey":"flower","level":0,"rarity":5,"mainStatKey":"hp","location":"","lock":false,"substats":[]},
                   {"setKey":"NoblesseOblige","slotKey":"flower","level":20,"rarity":5,"mainStatKey":"hp","location":"Bennett","lock":false,"substats":[]},
                   {"setKey":"NoblesseOblige","slotKey":"plume","level":20,"rarity":5,"mainStatKey":"atk","location":"Bennett","lock":false,"substats":[]}]}"#;
    let acc = import_good_str(json).unwrap().account;
    let a = audit(&acc, embedded(), Lang::En);
    assert!(a.issues.contains(&Issue::UnknownCharacter {
        key: "NotARealCharacter".into()
    }));
    assert!(a.issues.contains(&Issue::UnknownWeapon {
        key: "NotARealWeapon".into()
    }));
    assert!(a.issues.contains(&Issue::UnknownArtifactSet {
        key: "NotARealSet".into()
    }));
    assert!(a.issues.contains(&Issue::WeaponTypeMismatch {
        character: "Bennett".into(),
        weapon: "SkywardHarp".into()
    }));
    let b = a.characters.iter().find(|c| c.key == "Bennett").unwrap();
    assert_eq!(b.active_bonuses, vec![("Noblesse Oblige".to_string(), 2)]);
    assert!(
        a.spare_weapons
            .iter()
            .any(|w| w.key == "NotARealWeapon" && w.rarity.is_none())
    );
}

/// Real account (local only): only Manekin/Manekina may be unknown at this data version.
#[test]
fn private_real_account_if_present() {
    let Ok(entries) = std::fs::read_dir(fixtures().join("private")) else {
        return;
    };
    for e in entries.flatten() {
        if e.path().extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        let acc = import_good_str(&std::fs::read_to_string(e.path()).unwrap())
            .unwrap()
            .account;
        let a = audit(&acc, embedded(), Lang::Fr);
        for i in &a.issues {
            match i {
                Issue::UnknownCharacter { key } if key.starts_with("Manekin") => {}
                other => panic!("unexpected issue {other:?}"),
            }
        }
    }
}

#[test]
fn insights_rank_active_characters_first() {
    use miga_audit::insights::{Action, actions};
    let json = r#"{"format":"GOOD","version":3,"source":"synthetic","timestamp":100,
      "characters":[{"key":"Bennett","level":90,"constellation":6,"ascension":6,"talent":{"auto":1,"skill":1,"burst":1}},
                    {"key":"Xiangling","level":90,"constellation":6,"ascension":6,"talent":{"auto":1,"skill":1,"burst":1}}],
      "weapons":[{"key":"SkywardBlade","level":90,"ascension":6,"refinement":1,"location":"Bennett","lock":true},
                 {"key":"AquilaFavonia","level":1,"ascension":0,"refinement":1,"location":"","lock":true}],
      "artifacts":[
        {"setKey":"NoblesseOblige","slotKey":"flower","level":20,"rarity":5,"mainStatKey":"hp","location":"Bennett","lock":false,"substats":[{"key":"critRate_","value":3.9}]},
        {"setKey":"NoblesseOblige","slotKey":"plume","level":20,"rarity":5,"mainStatKey":"atk","location":"Bennett","lock":false,"substats":[]},
        {"setKey":"NoblesseOblige","slotKey":"sands","level":8,"rarity":5,"mainStatKey":"enerRech_","location":"Bennett","lock":false,"substats":[{"key":"critDMG_","value":7.8}]},
        {"setKey":"GladiatorsFinale","slotKey":"goblet","level":20,"rarity":5,"mainStatKey":"hp_","location":"Bennett","lock":false,"substats":[]},
        {"setKey":"NoblesseOblige","slotKey":"circlet","level":20,"rarity":5,"mainStatKey":"heal_","location":"Bennett","lock":false,"substats":[]}],
      "gi_tasks":{"abyss":{"start":0,"end":200,"stars":32,"maxStars":36}},
      "gi_wardrobe":{"teams":{"1":{"name":"","characters":["Xiangling","Bennett"]}}}}"#;
    let acc = import_good_str(json).unwrap().account;
    let a = actions(&acc, embedded());
    assert!(matches!(a[0].action, Action::AbyssStars { missing: 4, .. }));
    assert!(a.iter().any(|x| x.active && matches!(&x.action, Action::BuildCharacter { character, no_weapon: true, artifacts: 0 } if character == "Xiangling")));
    assert!(a.iter().any(|x| matches!(&x.action, Action::LevelArtifacts { character, count: 1 } if character == "Bennett")));
    assert!(a.iter().any(|x| matches!(&x.action, Action::UnusedWeapons { keys } if keys == &vec!["AquilaFavonia".to_string()])));
    let q = miga_audit::insights::build_quality(&acc, "Bennett");
    assert_eq!(q.crit_value, 15.6);
}
