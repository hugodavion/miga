use miga_account::import_good_str;
use miga_engine::combat::Assumptions;
use miga_engine::damage::Enemy;
use miga_engine::team::{Member, char_buffs, evaluate};
use miga_gamedata::embedded;

fn account(chars: &[(&str, u32, &str)], noblesse_on: &str) -> miga_account::Account {
    let c: Vec<String> = chars
        .iter()
        .map(|(k, cons, _)| format!(r#"{{"key":"{k}","level":90,"constellation":{cons},"ascension":6,"talent":{{"auto":1,"skill":1,"burst":1}}}}"#))
        .collect();
    let w: Vec<String> = chars
        .iter()
        .map(|(k, _, w)| format!(r#"{{"key":"{w}","level":90,"ascension":6,"refinement":1,"location":"{k}","lock":true}}"#))
        .collect();
    let arts: Vec<String> = ["flower", "plume", "sands", "goblet"]
        .iter()
        .map(|slot| format!(r#"{{"setKey":"NoblesseOblige","slotKey":"{slot}","level":20,"rarity":5,"mainStatKey":"hp","location":"{noblesse_on}","lock":false,"substats":[]}}"#))
        .collect();
    let json = format!(
        r#"{{"format":"GOOD","version":2,"source":"synthetic","characters":[{}],"weapons":[{}],"artifacts":[{}]}}"#,
        c.join(","),
        w.join(","),
        arts.join(",")
    );
    import_good_str(&json).unwrap().account
}

fn members(acc: &miga_account::Account) -> Vec<Member<'_>> {
    acc.characters
        .iter()
        .map(|c| Member {
            ch: c,
            weapon: acc.weapon_of(&c.key).map(|(_, w)| w),
            artifacts: acc.artifacts_of(&c.key).map(|(_, a)| a).collect(),
            reaction: None,
        })
        .collect()
}

#[test]
fn character_buff_file_parses() {
    assert!(char_buffs("Bennett").is_some_and(|b| !b.buffs.is_empty()));
}

/// Bennett's burst: teammates gain ATK = Bennett base ATK × ratio (56 % at level 1).
/// Noblesse Oblige 4pc on Bennett: teammates gain 20 % ATK (once).
/// Two Pyro members: Fervent Flames +25 % ATK.
#[test]
fn bennett_buff_noblesse_and_pyro_resonance() {
    let acc = account(
        &[
            ("Bennett", 0, "SkywardBlade"),
            ("Xiangling", 0, "TheCatch"),
            ("Xingqiu", 0, "SacrificialSword"),
            ("Sucrose", 0, "SacrificialFragments"),
        ],
        "Bennett",
    );
    let m = members(&acc);
    let r = evaluate(embedded(), &m, Enemy::default(), Assumptions::default());
    assert!(r.resonances.contains(&"FerventFlames".to_string()));
    let bennett = &r.members[0];
    let xl = &r.members[1];
    let got = |from: &str, stat: &str| {
        xl.received
            .iter()
            .filter(|x| x.from == from && x.stat == stat)
            .map(|x| x.value)
            .sum::<f64>()
    };
    let expected_flat = bennett.stats.base_atk * 0.56;
    assert!(
        (got("Bennett", "atk") - expected_flat).abs() < 1e-6,
        "{} vs {expected_flat}",
        got("Bennett", "atk")
    );
    assert!((got("NoblesseOblige", "atk_") - 0.2).abs() < 1e-9);
    assert!((got("FerventFlames", "atk_") - 0.25).abs() < 1e-9);
    // Xingqiu is not Pyro: no Bennett C6 Pyro bonus at C0 either way.
    assert!(r.members[2].received.iter().all(|x| x.stat != "pyro_dmg_"));
}

/// Kazuha A4: +0.04 % elemental DMG per point of EM for the swirled element.
#[test]
fn kazuha_em_share() {
    let acc = account(
        &[
            ("KaedeharaKazuha", 0, "FreedomSworn"),
            ("Bennett", 0, "SkywardBlade"),
        ],
        "Bennett",
    );
    let m = members(&acc);
    let r = evaluate(embedded(), &m, Enemy::default(), Assumptions::default());
    let kz = &r.members[0];
    let em = kz.stats.totals["eleMas"];
    let to_bennett: f64 = r.members[1]
        .received
        .iter()
        .filter(|x| x.from == "KaedeharaKazuha" && x.stat == "pyro_dmg_")
        .map(|x| x.value)
        .sum();
    assert!(em > 0.0);
    assert!(
        (to_bennett - 0.0004 * em).abs() < 1e-9,
        "{to_bennett} vs {}",
        0.0004 * em
    );
}

#[test]
fn no_conditions_means_no_conditional_buffs() {
    let acc = account(
        &[("Bennett", 0, "SkywardBlade"), ("Xiangling", 0, "TheCatch")],
        "Bennett",
    );
    let m = members(&acc);
    let r = evaluate(
        embedded(),
        &m,
        Enemy::default(),
        Assumptions {
            conditions_on: false,
            max_stacks: false,
        },
    );
    assert!(
        r.members[1]
            .received
            .iter()
            .all(|x| x.from != "NoblesseOblige")
    );
}

/// Furina's Fanfare: DMG bonus per point, capped at the burst's max Fanfare (C0).
/// At max Fanfare the team bonus is a two-digit percentage, not a fraction of one.
#[test]
fn furina_fanfare_is_capped_not_one_stack() {
    let acc = account(
        &[
            ("Furina", 0, "FavoniusSword"),
            ("Bennett", 0, "SkywardBlade"),
        ],
        "Bennett",
    );
    let m = members(&acc);
    let r = evaluate(embedded(), &m, Enemy::default(), Assumptions::default());
    let bonus: f64 = r.members[1]
        .received
        .iter()
        .filter(|x| x.from == "Furina" && x.stat == "all_dmg_")
        .map(|x| x.value)
        .sum();
    let cd = embedded().character("Furina").unwrap();
    let max_fanfare = cd.skill_params["burst"][3]
        .as_array()
        .map(|a| a[0].as_f64().unwrap())
        .or_else(|| cd.skill_params["burst"][3].as_f64())
        .unwrap();
    let per_point_lv1 = cd.skill_params["burst"][4].as_array().unwrap()[0]
        .as_f64()
        .unwrap();
    assert!(
        (bonus - max_fanfare * per_point_lv1).abs() < 1e-9,
        "{bonus} vs {}",
        max_fanfare * per_point_lv1
    );
    assert!(bonus > 0.1, "{bonus}");
}
