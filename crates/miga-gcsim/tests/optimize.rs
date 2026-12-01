use miga_account::import_good_str;
use miga_gamedata::embedded;
use miga_gcsim::optimize::{candidates, with_weapon};

/// Bennett (sword) holds Skyward Blade; owns two Aquila Favonia (R1 lv 90, R3 lv 80),
/// a bow, and Kaeya (sword) holds Primordial Jade Cutter.
fn account() -> miga_account::Account {
    let json = r#"{"format":"GOOD","version":2,"source":"synthetic",
      "characters":[{"key":"Bennett","level":90,"constellation":6,"ascension":6,"talent":{"auto":1,"skill":1,"burst":1}},
                    {"key":"Kaeya","level":90,"constellation":6,"ascension":6,"talent":{"auto":1,"skill":1,"burst":1}}],
      "weapons":[{"key":"SkywardBlade","level":90,"ascension":6,"refinement":1,"location":"Bennett","lock":true},
                 {"key":"AquilaFavonia","level":90,"ascension":6,"refinement":1,"location":"","lock":false},
                 {"key":"AquilaFavonia","level":80,"ascension":6,"refinement":3,"location":"","lock":false},
                 {"key":"SkywardHarp","level":90,"ascension":6,"refinement":1,"location":"","lock":false},
                 {"key":"PrimordialJadeCutter","level":90,"ascension":6,"refinement":1,"location":"Kaeya","lock":false}],
      "artifacts":[]}"#;
    import_good_str(json).unwrap().account
}

#[test]
fn candidates_are_owned_wieldable_and_not_a_teammates() {
    let acc = account();
    let team = vec!["Bennett".to_string(), "Kaeya".to_string()];
    let c = candidates(embedded(), &acc, "Bennett", &team);
    let keys: Vec<(&str, u32)> = c
        .iter()
        .map(|&i| (acc.weapons[i].key.as_str(), acc.weapons[i].refinement))
        .collect();
    assert_eq!(
        keys[0],
        ("SkywardBlade", 1),
        "the current weapon comes first"
    );
    assert!(
        keys.contains(&("AquilaFavonia", 3)),
        "best copy: highest refinement"
    );
    assert!(!keys.contains(&("AquilaFavonia", 1)));
    assert!(
        !keys.iter().any(|(k, _)| *k == "SkywardHarp"),
        "a bow is not a sword"
    );
    assert!(
        !keys.iter().any(|(k, _)| *k == "PrimordialJadeCutter"),
        "held by a teammate"
    );
    // Outside that team, Kaeya's weapon can be tried.
    let alone = candidates(embedded(), &acc, "Bennett", &["Bennett".to_string()]);
    assert!(
        alone
            .iter()
            .any(|&i| acc.weapons[i].key == "PrimordialJadeCutter")
    );
}

#[test]
fn trying_a_weapon_changes_only_that_holder() {
    let acc = account();
    let aquila = acc
        .weapons
        .iter()
        .position(|w| w.key == "AquilaFavonia" && w.refinement == 3)
        .unwrap();
    let a = with_weapon(&acc, "Bennett", aquila);
    assert_eq!(a.weapon_of("Bennett").unwrap().0, aquila);
    assert_eq!(a.weapon_of("Kaeya").unwrap().1.key, "PrimordialJadeCutter");
    assert!(
        a.weapons[0].equipped_by.is_none(),
        "Skyward Blade is free again"
    );
}
