use miga_account::import::ImportWarning as W;
use miga_account::model::Slot;
use miga_account::{ImportError, import_good_str};
use std::path::PathBuf;

fn fixture(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(rel)
}

fn load(rel: &str) -> String {
    std::fs::read_to_string(fixture(rel)).unwrap()
}

#[test]
fn empty_account() {
    let r = import_good_str(&load("synthetic/empty.json")).unwrap();
    assert!(r.account.characters.is_empty());
    assert!(r.warnings.is_empty());
}

#[test]
fn beginner_traveler_alias_resolves() {
    let r = import_good_str(&load("synthetic/beginner.json")).unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    let (_, w) = r
        .account
        .weapon_of("TravelerAnemo")
        .expect("traveler weapon");
    assert_eq!(w.key, "DullBlade");
    let sets: Vec<&str> = r
        .account
        .artifacts_of("TravelerAnemo")
        .map(|(_, a)| a.set_key.as_str())
        .collect();
    assert_eq!(sets, vec!["Adventurer"]);
    // Empty substat entries (padding written by some exporters) are dropped.
    assert_eq!(r.account.artifacts[0].substats.len(), 1);
}

#[test]
fn edge_cases_are_repaired_and_reported() {
    let r = import_good_str(&load("synthetic/edge-cases.json")).unwrap();
    let a = &r.account;
    let has = |pred: &dyn Fn(&W) -> bool| r.warnings.iter().any(pred);

    assert!(has(&|w| matches!(w, W::NewerFormatVersion { version: 9 })));
    assert!(has(
        &|w| matches!(w, W::DuplicateCharacter { key } if key == "Bennett")
    ));
    assert_eq!(
        a.characters.iter().filter(|c| c.key == "Bennett").count(),
        1
    );
    assert_eq!(
        a.character("Bennett").unwrap().constellation,
        6,
        "constellation clamped"
    );
    assert!(has(&|w| matches!(
        w,
        W::OutOfRange {
            field: "constellation",
            value: 9,
            ..
        }
    )));
    assert!(has(&|w| matches!(
        w,
        W::OutOfRange {
            field: "refinement",
            value: 7,
            ..
        }
    )));

    // Two Traveler elements: alias is ambiguous, first one (sorted) is chosen.
    assert!(has(
        &|w| matches!(w, W::AmbiguousTraveler { chosen, .. } if chosen == "TravelerCryo")
    ));

    // Only the first weapon stays equipped on Bennett.
    assert_eq!(a.weapon_of("Bennett").unwrap().1.key, "SkywardBlade");
    assert!(has(
        &|w| matches!(w, W::ExtraWeaponEquipped { weapon, .. } if weapon == "FavoniusSword")
    ));
    assert!(has(
        &|w| matches!(w, W::UnknownLocation { location, .. } if location == "NotOwnedCharacter")
    ));

    // Duplicate slot, unknown slot, unknown main stat, unknown substat.
    assert!(has(&|w| matches!(
        w,
        W::DuplicateArtifactSlot {
            slot: Slot::Flower,
            ..
        }
    )));
    assert!(has(
        &|w| matches!(w, W::UnknownSlot { slot, .. } if slot == "hat")
    ));
    assert!(has(
        &|w| matches!(w, W::UnknownStat { stat, .. } if stat == "luck_")
    ));
    assert_eq!(
        a.artifacts.len(),
        3,
        "unknown slot and unknown main stat are skipped"
    );
    assert_eq!(a.artifacts_of("Bennett").count(), 1);
    assert_eq!(a.artifacts_of("TravelerCryo").count(), 1);

    // Unknown characters are kept: whether they exist is decided against gamedata.
    assert!(a.character("SomeFutureCharacter").is_some());
}

#[test]
fn rejects_non_good() {
    assert!(matches!(
        import_good_str(r#"{"format":"XYZ","version":1}"#),
        Err(ImportError::NotGood(_))
    ));
    assert!(matches!(
        import_good_str("not json"),
        Err(ImportError::Json(_))
    ));
}

/// Real account (local only, git-ignored). Asserts structural invariants, no account specifics.
#[test]
fn private_real_account_if_present() {
    let dir = fixture("private");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        let r = import_good_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        let a = &r.account;
        assert!(!a.characters.is_empty());
        // Every equipped item points to an owned character.
        for w in &a.weapons {
            if let Some(c) = &w.equipped_by {
                assert!(a.character(c).is_some());
            }
        }
        for x in &a.artifacts {
            if let Some(c) = &x.equipped_by {
                assert!(a.character(c).is_some());
            }
        }
        let serious: Vec<_> = r
            .warnings
            .iter()
            .filter(|w| !matches!(w, W::NewerFormatVersion { .. }))
            .collect();
        assert!(serious.is_empty(), "{}: {:?}", p.display(), serious);
    }
}

#[test]
fn leyline_extras_are_read() {
    let json = r#"{"format":"GOOD","version":3,"source":"synthetic","timestamp":1795819138940,
      "gi_tasks":{"resin":{"value":59,"nextAt":1795819266},"abyss":{"start":1,"end":2,"stars":32,"maxStars":36},
                  "welkin":{"days":33},"realm":{"value":600,"limit":600},"transformer":{"usedAt":1,"readyAt":5},
                  "expeditions":[{"character":"Bennett","id":1,"start":0,"hours":20,"doneAt":99}]},
      "gi_endgame":{"theater":{"season":1,"stars":7,"maxStars":10}},
      "characters":[{"key":"TravelerAnemo","level":1,"constellation":0,"ascension":0,"talent":{"auto":1,"skill":1,"burst":1}}],
      "gi_wardrobe":{"teams":{"1":{"name":"A","characters":["Bennett","","Xiangling","Traveler"]},"2":{"name":"","characters":["","","",""]}}}}"#;
    let e = import_good_str(json).unwrap().account.extras;
    assert_eq!(e.exported_at, Some(1795819138));
    assert_eq!(e.resin.unwrap().value, 59);
    assert_eq!(e.abyss.unwrap().stars, 32);
    assert_eq!(e.theater.unwrap().max_stars, 10);
    assert_eq!(e.welkin_days, Some(33));
    assert_eq!(e.expeditions[0].character, "Bennett");
    assert_eq!(e.saved_teams.len(), 1, "empty teams are dropped");
    assert_eq!(
        e.saved_teams[0].characters,
        vec!["Bennett", "Xiangling", "TravelerAnemo"]
    );
}
