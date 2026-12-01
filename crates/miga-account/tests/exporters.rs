//! Exports as other tools write them: older GOOD versions, extra fields some
//! exporters add, fields others leave out. Each must import without inventing
//! anything and without a repair it does not need.

use miga_account::import_good_str;

#[test]
fn good_version_1_minimal() {
    let json = r#"{"format":"GOOD","version":1,"source":"GO",
      "characters":[{"key":"Bennett","level":80,"constellation":2,"ascension":5,"talent":{"auto":6,"skill":8,"burst":8}}],
      "weapons":[{"key":"SkywardBlade","level":80,"ascension":5,"refinement":1,"location":"Bennett","lock":true}],
      "artifacts":[{"setKey":"NoblesseOblige","slotKey":"flower","level":20,"rarity":5,"mainStatKey":"hp","location":"Bennett","lock":false,
                    "substats":[{"key":"critRate_","value":3.9},{"key":"enerRech_","value":6.5}]}]}"#;
    let r = import_good_str(json).unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    let b = r.account.character("Bennett").unwrap();
    assert_eq!((b.level, b.ascension, b.talents.skill), (80, 5, 8));
    assert_eq!(
        r.account.weapon_of("Bennett").unwrap().1.key,
        "SkywardBlade"
    );
    assert_eq!(r.account.artifacts_of("Bennett").count(), 1);
}

#[test]
fn version_3_with_extra_fields_and_unactivated_substats() {
    // Fields some exporters add (ids, rerolls, astral marks, elixir flags) are
    // ignored; unactivated substats are read apart from the active ones.
    let json = r#"{"format":"GOOD","version":3,"source":"Irminsul",
      "characters":[{"key":"Furina","level":90,"constellation":0,"ascension":6,"talent":{"auto":1,"skill":9,"burst":9},"id":7,"elixirCrafted":false}],
      "weapons":[{"key":"FavoniusSword","level":90,"ascension":6,"refinement":5,"location":"Furina","lock":true,"id":12}],
      "artifacts":[{"setKey":"GoldenTroupe","slotKey":"sands","level":8,"rarity":5,"mainStatKey":"hp_","location":"Furina","lock":true,
                    "id":99,"totalRerolls":0,"astralMark":false,
                    "substats":[{"key":"critDMG_","value":7.8}],
                    "unactivatedSubstats":[{"key":"critRate_","value":3.1}]}]}"#;
    let r = import_good_str(json).unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    let a = &r.account.artifacts[0];
    assert_eq!(a.substats.len(), 1, "active substats only");
    assert_eq!(a.unactivated_substats.len(), 1);
    assert_eq!(r.account.weapon_of("Furina").unwrap().1.refinement, 5);
}

#[test]
fn fields_some_exporters_leave_out() {
    // No "lock", no "source", no "materials", no talent block, no weapons at all.
    let json = r#"{"format":"GOOD","version":2,
      "characters":[{"key":"Amber","level":20,"constellation":0,"ascension":1}],
      "artifacts":[{"setKey":"Adventurer","slotKey":"flower","level":0,"rarity":3,"mainStatKey":"hp","location":"","substats":[]}]}"#;
    let r = import_good_str(json).unwrap();
    let amber = r.account.character("Amber").unwrap();
    assert_eq!(amber.level, 20);
    assert!(r.account.weapon_of("Amber").is_none());
    assert_eq!(r.account.artifacts.len(), 1);
    assert!(r.account.artifacts[0].equipped_by.is_none());
}

#[test]
fn nothing_but_the_header() {
    let r = import_good_str(r#"{"format":"GOOD","version":2}"#).unwrap();
    assert!(r.warnings.is_empty());
    assert!(
        r.account.characters.is_empty()
            && r.account.weapons.is_empty()
            && r.account.artifacts.is_empty()
    );
}
