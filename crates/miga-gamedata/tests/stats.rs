use miga_gamedata::embedded;
use miga_gamedata::stats::{character_base, weapon_base};

fn print(label: &str, m: &std::collections::BTreeMap<String, f64>) {
    println!("{label}: {m:?}");
}

/// Prints well-known values for manual cross-check; asserts only structural facts.
#[test]
fn base_stats_shape() {
    let gd = embedded();
    let b = character_base(gd, gd.character("Bennett").unwrap(), 90, 6);
    print("Bennett 90/6", &b);
    assert!(b["atk"] > 100.0 && b["hp"] > 10_000.0);
    assert!(
        b["enerRech_"] > 0.0 && b["enerRech_"] < 1.0,
        "ascension stat is a fraction"
    );
    let lvl1 = character_base(gd, gd.character("Bennett").unwrap(), 1, 0);
    assert!(lvl1["enerRech_"] == 0.0 && lvl1["atk"] < b["atk"]);

    let w = weapon_base(gd, gd.weapon("SkywardBlade").unwrap(), 90, 6);
    print("SkywardBlade 90/6", &w);
    assert!(w["atk"] > 500.0 && w["enerRech_"] > 0.4 && w["enerRech_"] < 0.7);
}

/// Golden values: in-game character/weapon screens at level 90 (well-known published
/// values, rounded as the game displays them).
#[test]
fn golden_level_90_values() {
    let gd = embedded();
    let b = character_base(gd, gd.character("Bennett").unwrap(), 90, 6);
    assert_eq!(b["hp"].round(), 12397.0);
    assert_eq!(b["atk"].round(), 191.0);
    assert_eq!(b["def"].round(), 771.0);
    assert_eq!((b["enerRech_"] * 1000.0).round(), 267.0);
    let w = weapon_base(gd, gd.weapon("SkywardBlade").unwrap(), 90, 6);
    assert_eq!(w["atk"].round(), 608.0);
    assert_eq!((w["enerRech_"] * 1000.0).round(), 551.0);
}
