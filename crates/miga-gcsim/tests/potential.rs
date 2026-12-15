//! Potential mode: picking teams per main DPS and checking owned weapons.
use miga_gcsim::analysis::Ranked;
use miga_gcsim::potential::{SetBonus, carry_of, member_gear, top_per_carry, weapons_owned};
use miga_gcsim::result::Gear;
use serde_json::json;
use std::collections::BTreeMap;

/// A ranked team whose DPS is split as `dps` (character → DPS); `total` is the sum.
fn ranked(id: &str, targets: u32, dps: &[(&str, f64)]) -> Ranked {
    let total: f64 = dps.iter().map(|(_, d)| d).sum();
    serde_json::from_value(json!({
        "team": dps.iter().map(|(k, _)| k).collect::<Vec<_>>(),
        "entryId": id, "description": "", "submitter": "", "created": 0,
        "publishedDps": total, "variants": 1, "dps": total, "sd": 0.0,
        "characterDps": dps.iter().cloned().collect::<BTreeMap<_, _>>(),
        "waits": {}, "iterations": 30, "targets": targets,
    }))
    .unwrap()
}

fn gear(weapon: &str) -> Gear {
    Gear {
        weapon: weapon.into(),
        refine: 1,
        level: 90,
        sets: BTreeMap::new(),
    }
}

fn account(weapons: &[&str]) -> miga_account::Account {
    let list: Vec<String> = weapons
        .iter()
        .map(|k| format!(r#"{{"key":"{k}","level":1,"ascension":0,"refinement":1,"location":"","lock":false}}"#))
        .collect();
    let json = format!(
        r#"{{"format":"GOOD","version":2,"source":"synthetic","characters":[],"weapons":[{}],"artifacts":[]}}"#,
        list.join(",")
    );
    miga_account::import_good_str(&json).unwrap().account
}

#[test]
fn carry_is_the_member_with_the_most_damage() {
    let d: BTreeMap<String, f64> = [("Bennett", 10.0), ("Hu Tao", 90.0), ("Xingqiu", 40.0)]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
    assert_eq!(carry_of(&d), Some("Hu Tao"));
    assert_eq!(carry_of(&BTreeMap::new()), None);
}

#[test]
fn top_per_carry_gives_three_teams_per_carry_not_ten_of_the_best() {
    let mut all = Vec::new();
    // Six teams of carry A, from 100 down; two of carry B.
    for i in 0..6 {
        all.push(ranked(
            &format!("a{i}"),
            1,
            &[("A", 100.0 - i as f64), ("S", 10.0)],
        ));
    }
    all.push(ranked("b0", 1, &[("B", 80.0), ("S", 10.0)]));
    all.push(ranked("b1", 1, &[("B", 70.0), ("S", 10.0)]));
    let ids: Vec<&str> = top_per_carry(&all, 1, 3)
        .iter()
        .map(|r| r.entry_id.as_str())
        .collect();
    assert_eq!(ids, vec!["a0", "a1", "a2", "b0", "b1"]);
}

#[test]
fn top_per_carry_ignores_other_target_counts() {
    let all = vec![
        ranked("one", 1, &[("A", 50.0)]),
        ranked("two", 2, &[("A", 90.0)]),
    ];
    let ids: Vec<&str> = top_per_carry(&all, 2, 3)
        .iter()
        .map(|r| r.entry_id.as_str())
        .collect();
    assert_eq!(ids, vec!["two"]);
}

#[test]
fn weapons_owned_counts_copies() {
    let mut g = BTreeMap::new();
    g.insert("xingqiu".to_string(), gear("thecatch"));
    g.insert("furina".to_string(), gear("thecatch"));
    assert!(
        !weapons_owned(&g, &account(&["TheCatch"])),
        "two members, one copy"
    );
    assert!(weapons_owned(&g, &account(&["TheCatch", "TheCatch"])));
}

#[test]
fn weapons_owned_is_false_for_a_weapon_not_in_the_export() {
    let mut g = BTreeMap::new();
    g.insert("xingqiu".to_string(), gear("sacrificialsword"));
    assert!(!weapons_owned(&g, &account(&["TheCatch"])));
    assert!(
        weapons_owned(&BTreeMap::new(), &account(&[])),
        "no weapons asked, nothing missing"
    );
}

// ---- Task 5: the first sort on the published build.

fn entry(config: &str, team: &[&str]) -> miga_gcsim::kqm::Entry {
    miga_gcsim::kqm::Entry {
        id: "e".into(),
        config: config.into(),
        description: String::new(),
        submitter: String::new(),
        created: 0,
        share_key: String::new(),
        team: team.iter().map(|s| s.to_string()).collect(),
        published_dps: 0.0,
        target_count: 1,
        valid: true,
        sim_duration: 60.0,
    }
}

fn two_character_account(bennett_cons: u32) -> miga_account::Account {
    miga_account::import_good_str(&format!(
        r#"{{"format":"GOOD","version":2,"source":"synthetic",
        "characters":[
          {{"key":"Bennett","level":90,"constellation":{bennett_cons},"ascension":6,"talent":{{"auto":1,"skill":1,"burst":1}}}},
          {{"key":"Kaeya","level":50,"constellation":0,"ascension":3,"talent":{{"auto":1,"skill":1,"burst":1}}}}],
        "weapons":[],"artifacts":[]}}"#
    ))
    .unwrap()
    .account
}

const PUBLISHED: &str = r#"options iteration=1000 swap_delay=12;
bennett char lvl=90/90 cons=0 talent=9,9,9;
bennett add weapon="aquilafavonia" refine=1 lvl=90/90;
bennett add stats hp=4780 atk=311 er=0.518;
kaeya char lvl=90/90 cons=2 talent=9,9,9;
kaeya add weapon="favsword" refine=3 lvl=90/90;
target lvl=100 resist=0.1 hp=100000;
active bennett;
while 1 { bennett skill; kaeya skill; }
"#;

#[test]
fn published_config_uses_the_players_constellations_and_keeps_the_rest() {
    use miga_gcsim::potential::published_config;
    let e = entry(PUBLISHED, &["bennett", "kaeya"]);
    let out = published_config(&e, &two_character_account(6), 30);
    assert!(
        out.contains("bennett char lvl=90/90 cons=6 talent=9,9,9;"),
        "{out}"
    );
    assert!(
        out.contains("kaeya char lvl=90/90 cons=0 talent=9,9,9;"),
        "own cons, not the published 2:\n{out}"
    );
    assert!(
        out.contains("bennett add stats hp=4780 atk=311 er=0.518;"),
        "published gear untouched:\n{out}"
    );
    assert!(
        out.contains("kaeya add weapon=\"favsword\" refine=3 lvl=90/90;"),
        "{out}"
    );
    assert!(
        out.contains("iteration=30") && out.contains("duration=60"),
        "{out}"
    );
    assert!(
        !out.contains("hp=100000"),
        "fixed-length fight, not a target-HP fight:\n{out}"
    );
}

#[test]
fn a_variant_is_kept_only_when_the_box_is_off_or_weapons_are_owned() {
    use miga_gcsim::potential::keep_variant;
    let mut g = BTreeMap::new();
    g.insert("xingqiu".to_string(), gear("sacrificialsword"));
    assert!(
        keep_variant(false, &g, &account(&[])),
        "box unchecked: everything stays"
    );
    assert!(!keep_variant(true, &g, &account(&["TheCatch"])));
    assert!(keep_variant(true, &g, &account(&["SacrificialSword"])));
}

#[test]
fn owned_weapons_go_to_the_members_with_the_most_damage_best_copy_first() {
    use miga_gcsim::potential::with_owned_weapons;
    let cfg = "xingqiu add weapon=\"sacsword\" refine=1 lvl=90/90;\nfurina add weapon=\"sacsword\" refine=1 lvl=90/90;\n";
    // Furina's script reads "xingqiu char", so declare the characters too.
    let cfg = format!(
        "xingqiu char lvl=90/90 cons=0 talent=9,9,9;\nfurina char lvl=90/90 cons=0 talent=9,9,9;\n{cfg}"
    );
    let team = vec!["xingqiu".to_string(), "furina".to_string()];
    let mut g = BTreeMap::new();
    g.insert("xingqiu".to_string(), gear("sacrificialsword"));
    g.insert("furina".to_string(), gear("sacrificialsword"));
    let dps: BTreeMap<String, f64> =
        [("xingqiu".to_string(), 10.0), ("furina".to_string(), 90.0)].into();
    let mut acc = account(&["SacrificialSword", "SacrificialSword"]);
    acc.weapons[0].refinement = 1;
    acc.weapons[1].refinement = 5;
    let out = with_owned_weapons(&cfg, &team, &dps, &g, &acc);
    assert!(
        out.contains("furina add weapon=\"sacsword\" refine=5 lvl=90/90;"),
        "{out}"
    );
    assert!(
        out.contains("xingqiu add weapon=\"sacsword\" refine=1 lvl=90/90;"),
        "{out}"
    );
}

// ---- Task 7: the optimised build kept for each team.

use miga_account::model::Slot;
use miga_gcsim::optimize::{
    CombinedTeam, MemberSolved, NotOptimizable, SolverAdvice, with_full_build,
};
use miga_gcsim::potential::{MemberBuild, PotentialBuild, build_from, potential_account};

/// Bennett (Skyward Blade, level 80) and Kaeya (his own sword and a flower); a free
/// Aquila Favonia (level 70, R2) and one free 5-star piece per slot, listed out of
/// slot order on purpose (indexes 0..5: circlet, flower, goblet, plume, sands).
fn kept_account() -> miga_account::Account {
    let piece = |slot: &str, loc: &str| {
        format!(
            r#"{{"setKey":"NoblesseOblige","slotKey":"{slot}","level":20,"rarity":5,"mainStatKey":"hp","location":"{loc}","lock":false,"substats":[]}}"#
        )
    };
    let arts: Vec<String> = ["circlet", "flower", "goblet", "plume", "sands"]
        .iter()
        .map(|s| piece(s, ""))
        .chain([piece("flower", "Kaeya")])
        .collect();
    miga_account::import_good_str(&format!(
        r#"{{"format":"GOOD","version":2,"source":"synthetic",
        "characters":[
          {{"key":"Bennett","level":60,"constellation":1,"ascension":4,"talent":{{"auto":1,"skill":1,"burst":1}}}},
          {{"key":"Kaeya","level":60,"constellation":0,"ascension":4,"talent":{{"auto":1,"skill":1,"burst":1}}}}],
        "weapons":[
          {{"key":"SkywardBlade","level":80,"ascension":5,"refinement":1,"location":"Bennett","lock":false}},
          {{"key":"AquilaFavonia","level":70,"ascension":4,"refinement":2,"location":"","lock":false}},
          {{"key":"PrimordialJadeCutter","level":80,"ascension":5,"refinement":1,"location":"Kaeya","lock":false}}],
        "artifacts":[{}]}}"#,
        arts.join(",")
    ))
    .unwrap()
    .account
}

fn advice(members: &[&str], combined: Option<CombinedTeam>) -> SolverAdvice {
    SolverAdvice {
        measured: 10,
        members: members
            .iter()
            .map(|c| MemberSolved {
                character: c.to_string(),
                er_target: 100.0,
                base_er: 100.0,
                base_energy_wait: 0.0,
                er_floor_applied: None,
                builds: Vec::new(),
            })
            .collect(),
        combined,
        not_optimizable: None,
    }
}

#[test]
fn potential_account_wears_the_kept_builds_at_level_90() {
    let acc = kept_account();
    let build = PotentialBuild {
        entry_id: "e".into(),
        team: vec!["Bennett".into(), "Kaeya".into()],
        dps: 1.0,
        sd: 0.0,
        iterations: 1,
        members: vec![MemberBuild {
            character: "Bennett".into(),
            weapon: 1,
            pieces: [1, 3, 4, 2, 0],
        }],
        created: 0,
        not_optimizable: None,
    };
    let out = potential_account(&acc, &build);
    let (wi, w) = out
        .weapon_of("Bennett")
        .expect("Bennett wears the kept weapon");
    assert_eq!(wi, 1);
    assert_eq!(
        (w.level, w.ascension, w.refinement),
        (90, 6, 2),
        "level 90, refinement kept"
    );
    assert_eq!(out.artifacts_of("Bennett").count(), 5);
    assert!(
        out.weapons[0].equipped_by.is_none(),
        "the old weapon is free"
    );
    // Kaeya has no kept build: he wears nothing, no gear is invented.
    assert!(out.weapon_of("Kaeya").is_none());
    assert_eq!(out.artifacts_of("Kaeya").count(), 0);
    // The team is raised to level 90 like every Potential simulation.
    assert_eq!(out.character("Bennett").unwrap().level, 90);
    // The export itself is untouched.
    assert_eq!(acc.weapon_of("Bennett").unwrap().0, 0);
    assert_eq!(acc.weapons[1].level, 70);
}

#[test]
fn build_from_keeps_the_combined_dps_and_the_pieces() {
    let acc = kept_account();
    let solved = with_full_build(&acc, "Bennett", 1, &[1, 3, 4, 2, 0]);
    let combined = CombinedTeam {
        base_dps: 100.0,
        base_sd: 5.0,
        dps: 150.0,
        sd: 4.0,
        iterations: 1000,
        changed: vec!["Bennett".into()],
    };
    let b = build_from(
        "e",
        &advice(&["Bennett", "Kaeya"], Some(combined)),
        &solved,
        42,
    );
    assert_eq!(
        (b.dps, b.sd, b.iterations, b.created),
        (150.0, 4.0, 1000, 42)
    );
    assert_eq!(b.team, vec!["Bennett".to_string(), "Kaeya".to_string()]);
    assert_eq!(b.members.len(), 1, "only the member that was rebuilt");
    let m = &b.members[0];
    assert_eq!((m.character.as_str(), m.weapon), ("Bennett", 1));
    // Pieces come in slot order whatever their index in the export.
    let slots: Vec<Slot> = m.pieces.iter().map(|&i| solved.artifacts[i].slot).collect();
    assert_eq!(slots, Slot::ALL.to_vec());
    assert!(b.not_optimizable.is_none());
}

#[test]
fn a_not_optimizable_team_has_no_members_and_a_reason() {
    let acc = kept_account();
    let mut adv = advice(&[], None);
    adv.not_optimizable = Some(NotOptimizable::NoRequiredWeapon {
        character: "Bennett".into(),
        needle: "favonius".into(),
    });
    let b = build_from("e", &adv, &acc, 7);
    assert!(b.members.is_empty());
    assert_eq!(b.not_optimizable, adv.not_optimizable);
    assert_eq!(b.dps, 0.0);
    // Round-trips through the file the app keeps.
    let back: PotentialBuild = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
    assert_eq!(back.not_optimizable, b.not_optimizable);
}

/// Weapons A (R1) and B (R3); artifacts of sets X, X, X, X, Y, Y, Z (indexes 0 to 6).
// Real sets, whose piece counts come from the game data.
const X: &str = "GladiatorsFinale";
const Y: &str = "ViridescentVenerer";
const Z: &str = "NoblesseOblige";

fn geared_account() -> miga_account::Account {
    let w = |k: &str, r: u32| {
        format!(
            r#"{{"key":"{k}","level":90,"ascension":6,"refinement":{r},"location":"","lock":false}}"#
        )
    };
    let slots = [
        "flower", "plume", "sands", "goblet", "circlet", "flower", "plume",
    ];
    let sets = [X, X, X, X, Y, Y, Z];
    let arts: Vec<String> = sets
        .iter()
        .zip(slots)
        .map(|(s, slot)| format!(r#"{{"setKey":"{s}","slotKey":"{slot}","level":20,"rarity":5,"mainStatKey":"hp","location":"","lock":false,"substats":[]}}"#))
        .collect();
    let json = format!(
        r#"{{"format":"GOOD","version":2,"source":"synthetic","characters":[],"weapons":[{},{}],"artifacts":[{}]}}"#,
        w("A", 1),
        w("B", 3),
        arts.join(",")
    );
    miga_account::import_good_str(&json).unwrap().account
}

fn member(weapon: usize, pieces: [usize; 5]) -> MemberBuild {
    MemberBuild {
        character: "Furina".into(),
        weapon,
        pieces,
    }
}

fn bonus(set: &str, pieces: u32) -> SetBonus {
    SetBonus {
        set: set.into(),
        pieces,
    }
}

#[test]
fn member_gear_names_weapon_and_four_piece_set() {
    let g = member_gear(
        miga_gamedata::embedded(),
        &geared_account(),
        &member(1, [0, 1, 2, 3, 4]),
    )
    .unwrap();
    assert_eq!(
        (g.character.as_str(), g.weapon.as_str(), g.refinement),
        ("Furina", "B", 3)
    );
    assert_eq!(g.sets, vec![bonus(X, 4)]);
}

#[test]
fn member_gear_two_plus_two() {
    let g = member_gear(
        miga_gamedata::embedded(),
        &geared_account(),
        &member(0, [0, 1, 4, 5, 6]),
    )
    .unwrap();
    assert_eq!(g.sets, vec![bonus(X, 2), bonus(Y, 2)]);
}

#[test]
fn member_gear_three_pieces_give_the_two_piece_bonus() {
    let g = member_gear(
        miga_gamedata::embedded(),
        &geared_account(),
        &member(0, [0, 1, 2, 4, 6]),
    )
    .unwrap();
    assert_eq!(g.sets, vec![bonus(X, 2)]);
}

#[test]
fn member_gear_skips_empty_or_unknown_pieces() {
    let acc = geared_account();
    assert_eq!(
        member_gear(
            miga_gamedata::embedded(),
            &acc,
            &member(0, [0, 1, 2, 3, usize::MAX])
        )
        .unwrap()
        .sets,
        vec![bonus(X, 4)]
    );
    assert_eq!(
        member_gear(
            miga_gamedata::embedded(),
            &acc,
            &member(0, [0, 1, 2, 3, 99])
        )
        .unwrap()
        .sets,
        vec![bonus(X, 4)]
    );
}

#[test]
fn member_gear_unknown_set_gives_no_bonus() {
    let json = r#"{"format":"GOOD","version":2,"source":"synthetic","characters":[],"weapons":[{"key":"A","level":90,"ascension":6,"refinement":1,"location":"","lock":false}],"artifacts":[{"setKey":"NoSuchSet","slotKey":"flower","level":20,"rarity":5,"mainStatKey":"hp","location":"","lock":false,"substats":[]},{"setKey":"NoSuchSet","slotKey":"plume","level":20,"rarity":5,"mainStatKey":"hp","location":"","lock":false,"substats":[]}]}"#;
    let acc = miga_account::import_good_str(json).unwrap().account;
    let g = member_gear(
        miga_gamedata::embedded(),
        &acc,
        &member(0, [0, 1, usize::MAX, usize::MAX, usize::MAX]),
    )
    .unwrap();
    assert!(g.sets.is_empty());
}

#[test]
fn member_gear_one_piece_set_counts_from_its_first_piece() {
    let json = r#"{"format":"GOOD","version":2,"source":"synthetic","characters":[],"weapons":[{"key":"A","level":90,"ascension":6,"refinement":1,"location":"","lock":false}],"artifacts":[{"setKey":"PrayersForWisdom","slotKey":"circlet","level":20,"rarity":4,"mainStatKey":"hp","location":"","lock":false,"substats":[]}]}"#;
    let acc = miga_account::import_good_str(json).unwrap().account;
    let g = member_gear(
        miga_gamedata::embedded(),
        &acc,
        &member(0, [0, usize::MAX, usize::MAX, usize::MAX, usize::MAX]),
    )
    .unwrap();
    assert_eq!(g.sets, vec![bonus("PrayersForWisdom", 1)]);
}

#[test]
fn member_gear_unknown_weapon_is_none() {
    assert!(
        member_gear(
            miga_gamedata::embedded(),
            &geared_account(),
            &member(99, [0, 1, 2, 3, 4])
        )
        .is_none()
    );
}

#[test]
fn member_gear_five_pieces_of_one_set_give_the_four_piece_bonus() {
    let json_pieces = [0, 1, 2, 3, 3];
    let g = member_gear(
        miga_gamedata::embedded(),
        &geared_account(),
        &member(0, json_pieces),
    )
    .unwrap();
    assert_eq!(g.sets, vec![bonus(X, 4)]);
}
