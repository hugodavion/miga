use miga_engine::reactions::*;

fn approx(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

fn input(level: u32, em: f64) -> ReactionInput {
    ReactionInput {
        char_level: level,
        em,
        reaction_bonus: 0.0,
        enemy_res: 0.0,
    }
}

/// Level multipliers: well-known values at 80 and 90.
#[test]
fn level_multipliers() {
    assert!(approx(level_multiplier(90), 1446.8535));
    assert!(approx(level_multiplier(80), 1077.4437));
}

#[test]
fn em_bonuses() {
    // 100 EM: +18.5 % amplifying (25/9 × 100/1500).
    assert!((em_bonus_amplifying(100.0) - 0.185185).abs() < 1e-5);
    // 1000 EM: +533 % transformative (16 × 1000/3000).
    assert!((em_bonus_transformative(1000.0) - 5.3333).abs() < 1e-4);
    // 200 EM: +71.4 % additive (5 × 200/1400).
    assert!((em_bonus_additive(200.0) - 0.714286).abs() < 1e-5);
}

#[test]
fn transformative_and_additive_at_90() {
    let o = evaluate(reaction("overloaded").unwrap(), input(90, 0.0));
    assert!(approx(o.value.unwrap(), 2.75 * 1446.8535));
    let h = evaluate(
        reaction("hyperbloom").unwrap(),
        ReactionInput {
            enemy_res: 0.1,
            ..input(90, 0.0)
        },
    );
    assert!(approx(h.value.unwrap(), 3.0 * 1446.8535 * 0.9));
    let a = evaluate(reaction("aggravate").unwrap(), input(90, 0.0));
    assert!(approx(a.value.unwrap(), 1.15 * 1446.8535));
}

#[test]
fn amplifying_multipliers() {
    let v = evaluate(reaction("vaporize").unwrap(), input(90, 0.0));
    assert_eq!(v.amp_by_trigger, vec![("hydro", 2.0), ("pyro", 1.5)]);
    let m = evaluate(reaction("melt").unwrap(), input(90, 100.0));
    assert!((m.amp_by_trigger[0].1 - 2.0 * (1.0 + em_bonus_amplifying(100.0))).abs() < 1e-9);
}

#[test]
fn res_and_def() {
    assert!(approx(res_multiplier(0.1), 0.9));
    assert!(approx(res_multiplier(-0.2), 1.1));
    assert!(approx(res_multiplier(0.8), 1.0 / 4.2));
    // Level 90 vs level 100 enemy: 190 / (190 + 200).
    assert!((def_multiplier(90, 100, 0.0, 0.0) - 190.0 / 390.0).abs() < 1e-12);
}

#[test]
fn unverified_families_give_no_number() {
    for key in [
        "lunarcharged",
        "lunarbloom",
        "lunarcrystallize",
        "stellarconduct",
        "stellarswirl",
    ] {
        let r = evaluate(reaction(key).unwrap(), input(90, 300.0));
        assert!(!r.verified && r.value.is_none(), "{key}");
    }
}
