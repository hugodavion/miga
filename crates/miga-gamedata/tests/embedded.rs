use miga_gamedata::{Element, Lang, WeaponType, embedded};

#[test]
fn embedded_data_loads_with_provenance() {
    let d = embedded();
    assert_eq!(d.meta.source.license, "MIT");
    assert_eq!(
        d.meta.source.commit.len(),
        40,
        "upstream commit must be pinned"
    );
    assert!(d.characters.len() > 100);
    assert!(d.weapons.len() > 200);
    assert!(d.artifact_sets.len() > 50);
}

#[test]
fn every_entry_has_both_names() {
    let d = embedded();
    for (k, c) in &d.characters {
        assert!(!c.names.en.is_empty() && !c.names.fr.is_empty(), "{k}");
    }
    for (k, w) in &d.weapons {
        assert!(!w.names.en.is_empty() && !w.names.fr.is_empty(), "{k}");
    }
    for (k, s) in &d.artifact_sets {
        assert!(!s.names.en.is_empty() && !s.names.fr.is_empty(), "{k}");
    }
}

#[test]
fn artifact_main_stats_cover_every_level() {
    let d = embedded();
    let five = &d.artifact_main["5"];
    assert_eq!(five["atk_"].len(), 21, "levels 0..=20");
    assert!((five["atk_"][20] - 0.466).abs() < 1e-9, "5★ ATK% at +20");
    assert!(
        (five["critRate_"][20] - 0.311).abs() < 1e-9,
        "5★ CRIT Rate at +20"
    );
}

#[test]
fn artifact_main_value_reads_the_game_table() {
    let d = embedded();
    // 5★ CRIT DMG circlet at +20 is 62.2 %; the table stores it as a fraction.
    assert!((d.artifact_main_value(5, "critDMG_", 20).unwrap() - 0.622).abs() < 1e-9);
    assert!((d.artifact_main_value(5, "hp", 0).unwrap() - 717.0).abs() < 1e-9);
    // No such stat, level or rarity: nothing is invented.
    assert_eq!(d.artifact_main_value(5, "critRate_", 21), None);
    assert_eq!(d.artifact_main_value(5, "nope", 0), None);
    assert_eq!(d.artifact_main_value(9, "hp", 0), None);
}

#[test]
fn traveler_elements_are_split() {
    let d = embedded();
    for (key, ele) in miga_gamedata::ingest::TRAVELER_ELEMENTS {
        let c = d.character(key).unwrap_or_else(|| panic!("{key}"));
        assert_eq!(c.element, Some(ele));
        assert_eq!(c.weapon_type, WeaponType::Sword);
    }
    assert!(d.character("Traveler").is_none());
    assert_eq!(
        d.character("TravelerCryo").unwrap().names.get(Lang::Fr),
        "Voyageur (Cryo)"
    );
}

#[test]
fn non_traveler_characters_have_an_element() {
    let d = embedded();
    for (k, c) in &d.characters {
        assert!(c.element.is_some(), "{k}");
        assert!((4..=5).contains(&c.rarity), "{k}: rarity {}", c.rarity);
    }
    assert_eq!(d.character("Bennett").unwrap().element, Some(Element::Pyro));
}

#[test]
fn held_back_content_is_not_shipped() {
    let d = embedded();
    let released: miga_gamedata::Released =
        serde_json::from_str(include_str!("../../../gamedata/released.json")).unwrap();
    for k in released.held_back.keys() {
        assert!(
            d.character(k).is_none() && d.weapon(k).is_none() && d.artifact_set(k).is_none(),
            "{k}"
        );
    }
    for k in d.characters.keys() {
        assert!(
            released.characters.contains(k),
            "{k} shipped but not in released.json"
        );
    }
}
