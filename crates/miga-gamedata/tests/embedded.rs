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
fn curves_cover_levels_1_to_100() {
    let d = embedded();
    for (k, c) in d.char_curves.iter().chain(d.weapon_curves.iter()) {
        assert!(c.len() >= 101, "{k}: {}", c.len());
        assert!(c[1..].iter().all(|x| x.is_finite() && *x > 0.0), "{k}");
    }
    for c in d.characters.values() {
        for lc in &c.level_curves {
            assert!(d.char_curves.contains_key(&lc.curve), "{}", lc.curve);
        }
    }
    for w in d.weapons.values() {
        assert!(d.weapon_curves.contains_key(&w.main_stat.curve));
    }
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
