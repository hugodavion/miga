use miga_account::import_good_str;
use miga_engine::damage::{Enemy, character_hits, effective_talents, kits};
use miga_engine::stats::final_stats;
use miga_gamedata::embedded;

fn bennett(c: u32, skill: u32) -> miga_account::Account {
    let json = format!(
        r#"{{"format":"GOOD","version":2,"source":"synthetic",
      "characters":[{{"key":"Bennett","level":90,"constellation":{c},"ascension":6,"talent":{{"auto":1,"skill":{skill},"burst":1}}}}],
      "weapons":[{{"key":"SkywardBlade","level":90,"ascension":6,"refinement":1,"location":"Bennett","lock":true}}],
      "artifacts":[]}}"#
    );
    import_good_str(&json).unwrap().account
}

/// Known in-game level-1 multipliers confirm the kit row mapping.
#[test]
fn kit_rows_match_game_multipliers() {
    let acc = bennett(0, 1);
    let ch = acc.character("Bennett").unwrap();
    let s = final_stats(
        embedded(),
        ch,
        acc.weapon_of("Bennett").map(|(_, w)| w),
        &[],
    );
    let hits = character_hits(embedded(), ch, &s, Enemy::default());
    let m = |id: &str| hits.iter().find(|h| h.id == id).unwrap().multipliers[0].1;
    assert!((m("normal_0") - 0.44548).abs() < 1e-6); // 44.55 %
    assert!((m("skill_press") - 1.376).abs() < 1e-6); // 137.6 %
    assert!((m("burst") - 2.328).abs() < 1e-6); // 232.8 %
}

/// Damage formula on a hand-checkable case.
#[test]
fn skill_press_damage_by_hand() {
    let acc = bennett(0, 1);
    let ch = acc.character("Bennett").unwrap();
    let s = final_stats(
        embedded(),
        ch,
        acc.weapon_of("Bennett").map(|(_, w)| w),
        &[],
    );
    let h = character_hits(embedded(), ch, &s, Enemy::default())
        .into_iter()
        .find(|h| h.id == "skill_press")
        .unwrap();
    assert_eq!(h.element, "pyro");
    let atk = s.totals["atk"];
    let def = 190.0 / (190.0 + 200.0); // level 90 vs level 100
    let expected = 1.376 * atk * 1.0 * def * 0.9;
    assert!(
        (h.non_crit - expected).abs() < 1e-6,
        "{} vs {expected}",
        h.non_crit
    );
    // CRIT: 5 % base + 4 % Skyward Blade passive, 50 % CRIT DMG.
    assert!((h.average - expected * (1.0 + 0.09 * 0.5)).abs() < 1e-6);
    assert!((h.crit - expected * 1.5).abs() < 1e-6);
}

#[test]
fn constellation_boosts_talent_levels() {
    let acc = bennett(3, 9);
    let ch = acc.character("Bennett").unwrap();
    let t = effective_talents(ch, kits().get("Bennett"));
    assert_eq!(t["skill"], 12, "C3 gives +3 to Bennett's skill");
    assert_eq!(t["burst"], 1);
}

#[test]
fn every_kit_reference_is_valid() {
    let gd = embedded();
    for (key, kit) in kits() {
        let cd = gd
            .character(key)
            .unwrap_or_else(|| panic!("kit for unknown character {key}"));
        for h in &kit.hits {
            for p in &h.parts {
                let row = cd
                    .skill_params
                    .get(&p.talent)
                    .and_then(|t| t.get(p.index))
                    .and_then(|r| r.as_array());
                assert!(
                    row.is_some_and(|r| r.first().and_then(|x| x.as_f64()).is_some()),
                    "{key} {} {}[{}]",
                    h.id,
                    p.talent,
                    p.index
                );
            }
        }
    }
}

/// Real account (local only): every owned character yields finite numbers.
#[test]
fn private_real_account_if_present() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/private");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        if e.path().extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        let acc = import_good_str(&std::fs::read_to_string(e.path()).unwrap())
            .unwrap()
            .account;
        let mut n = 0;
        for ch in &acc.characters {
            if embedded().character(&ch.key).is_none() {
                continue;
            }
            let w = acc.weapon_of(&ch.key).map(|(_, w)| w);
            let arts: Vec<_> = acc.artifacts_of(&ch.key).map(|(_, a)| a).collect();
            let s = final_stats(embedded(), ch, w, &arts);
            for h in character_hits(embedded(), ch, &s, Enemy::default()) {
                assert!(
                    h.average.is_finite() && h.average >= 0.0,
                    "{} {}",
                    ch.key,
                    h.id
                );
                n += 1;
            }
        }
        assert!(n > 500, "expected many hits, got {n}");
    }
}
