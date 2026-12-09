use miga_account::import_good_str;
use miga_account::model::Slot;
use miga_gamedata::embedded;
use miga_gcsim::optimize::{
    Step, artifact_candidates, candidates, interval, with_artifact, with_step, with_weapon,
};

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

/// Bennett wears a 5★ flower; a free 5★ flower, a 4★ flower and Kaeya's 5★ flower exist.
fn artifact_account() -> miga_account::Account {
    let json = r#"{"format":"GOOD","version":2,"source":"synthetic",
      "characters":[{"key":"Bennett","level":90,"constellation":6,"ascension":6,"talent":{"auto":1,"skill":1,"burst":1}},
                    {"key":"Kaeya","level":90,"constellation":6,"ascension":6,"talent":{"auto":1,"skill":1,"burst":1}}],
      "weapons":[],
      "artifacts":[
        {"setKey":"NoblesseOblige","slotKey":"flower","level":20,"rarity":5,"mainStatKey":"hp","location":"Bennett","lock":false,"substats":[]},
        {"setKey":"NoblesseOblige","slotKey":"flower","level":16,"rarity":5,"mainStatKey":"hp","location":"","lock":false,"substats":[]},
        {"setKey":"NoblesseOblige","slotKey":"flower","level":16,"rarity":4,"mainStatKey":"hp","location":"","lock":false,"substats":[]},
        {"setKey":"NoblesseOblige","slotKey":"flower","level":20,"rarity":5,"mainStatKey":"hp","location":"Kaeya","lock":false,"substats":[]},
        {"setKey":"NoblesseOblige","slotKey":"plume","level":20,"rarity":5,"mainStatKey":"atk","location":"","lock":false,"substats":[]}]}"#;
    import_good_str(json).unwrap().account
}

#[test]
fn artifact_candidates_are_5_star_same_slot_not_a_teammates() {
    let acc = artifact_account();
    let team = vec!["Bennett".to_string(), "Kaeya".to_string()];
    assert_eq!(
        artifact_candidates(&acc, "Bennett", Slot::Flower, &team),
        vec![1]
    );
    assert_eq!(
        artifact_candidates(&acc, "Bennett", Slot::Flower, &["Bennett".to_string()]),
        vec![1, 3],
        "outside that team, Kaeya's flower can be tried"
    );
}

#[test]
fn trying_an_artifact_changes_only_that_slot() {
    let acc = artifact_account();
    let a = with_artifact(&acc, "Bennett", 3);
    assert_eq!(a.artifacts[3].equipped_by.as_deref(), Some("Bennett"));
    assert!(
        a.artifacts[0].equipped_by.is_none(),
        "the old flower is free"
    );
    let b = with_artifact(&acc, "Bennett", 4);
    assert_eq!(
        b.artifacts[0].equipped_by.as_deref(),
        Some("Bennett"),
        "other slots untouched"
    );
}

#[test]
fn interval_shrinks_with_fights() {
    assert!(interval(3000.0, 1000, 3000.0, 1000) < interval(3000.0, 30, 3000.0, 30));
    assert!((interval(1000.0, 100, 0.0, 100) - 196.0).abs() < 1e-9);
}

#[test]
fn progression_steps_raise_one_thing_and_stop_at_the_top() {
    let acc = account();
    let (a, from, to) = with_step(&acc, "Bennett", Step::Skill).unwrap();
    assert_eq!((from, to), (1, 2));
    assert_eq!(a.character("Bennett").unwrap().talents.skill, 2);
    assert_eq!(
        a.character("Bennett").unwrap().talents.burst,
        1,
        "other talents untouched"
    );
    assert!(
        with_step(&acc, "Bennett", Step::Level90).is_none(),
        "already level 90"
    );
    assert!(
        with_step(&acc, "Bennett", Step::WeaponLevel90).is_none(),
        "weapon already 90"
    );
    let mut maxed = acc.clone();
    maxed.characters[0].talents.auto = 10;
    assert!(
        with_step(&maxed, "Bennett", Step::Attack).is_none(),
        "talent 10 is the top"
    );
}

/// Bennett wears 3 Noblesse pieces; 2 more Noblesse pieces are free, one is on a
/// teammate, and a 4★ Noblesse piece and a 5★ set gcsim does not know are ignored.
fn set_account() -> miga_account::Account {
    let a = |set: &str, slot: &str, rarity: u32, loc: &str| {
        format!(
            r#"{{"setKey":"{set}","slotKey":"{slot}","level":20,"rarity":{rarity},"mainStatKey":"hp","location":"{loc}","substats":[]}}"#
        )
    };
    let arts = [
        a("NoblesseOblige", "flower", 5, "Bennett"),
        a("NoblesseOblige", "plume", 5, "Bennett"),
        a("NoblesseOblige", "sands", 5, "Bennett"),
        a("NoblesseOblige", "goblet", 5, ""),
        a("NoblesseOblige", "goblet", 5, ""),
        a("NoblesseOblige", "circlet", 5, "Xiangling"),
        a("NoblesseOblige", "circlet", 4, ""),
        a("EmblemOfSeveredFate", "flower", 5, ""),
        a("EmblemOfSeveredFate", "plume", 5, ""),
        a("EmblemOfSeveredFate", "sands", 5, ""),
        a("NotARealSet", "flower", 5, ""),
        a("NotARealSet", "plume", 5, ""),
        a("NotARealSet", "sands", 5, ""),
        a("NotARealSet", "goblet", 5, ""),
    ]
    .join(",");
    let json = format!(
        r#"{{"format":"GOOD","version":2,"source":"synthetic",
        "characters":[{{"key":"Bennett","level":90,"constellation":6,"ascension":6,"talent":{{"auto":1,"skill":1,"burst":1}}}},
                      {{"key":"Xiangling","level":90,"constellation":6,"ascension":6,"talent":{{"auto":1,"skill":1,"burst":1}}}}],
        "artifacts":[{arts}]}}"#
    );
    import_good_str(&json).unwrap().account
}

#[test]
fn wearable_sets_need_four_slots_of_owned_5_star_pieces() {
    use miga_gcsim::optimize::wearable_sets;
    let acc = set_account();
    let team = ["Bennett".to_string(), "Xiangling".to_string()];
    let sets = wearable_sets(&acc, "Bennett", &team);
    // Noblesse: flower, plume, sands worn + 2 free goblets; the circlet is on a
    // teammate and the other one is 4★. Emblem covers 3 slots; the unknown set is out.
    assert_eq!(sets.keys().collect::<Vec<_>>(), ["NoblesseOblige"]);
    let no = &sets["NoblesseOblige"];
    assert_eq!(no.len(), 4);
    assert_eq!(no[&Slot::Goblet], vec![3, 4]);
    assert!(!no.contains_key(&Slot::Circlet));
    // Outside the team, Xiangling's circlet may be taken.
    let alone = wearable_sets(&acc, "Bennett", &["Bennett".to_string()]);
    assert_eq!(alone["NoblesseOblige"][&Slot::Circlet], vec![5]);
}

#[test]
fn slot_splits_fill_four_slots_from_what_each_set_covers() {
    use miga_gcsim::optimize::slot_splits;
    let all = Slot::ALL;
    // One set in all five slots: each slot left out once.
    assert_eq!(slot_splits(&[&all], &[4]).len(), 5);
    // Two sets in all five slots: 5 slots left out × 6 ways to split the rest.
    let two = slot_splits(&[&all, &all], &[2, 2]);
    assert_eq!(two.len(), 30);
    assert!(
        two.iter()
            .all(|s| s.len() == 4 && s.iter().filter(|(k, _)| *k == 0).count() == 2)
    );
    // A set missing the circlet never gets it.
    let no_circlet = [Slot::Flower, Slot::Plume, Slot::Sands, Slot::Goblet];
    let split = slot_splits(&[&no_circlet, &all], &[2, 2]);
    assert!(split.iter().all(|s| !s.contains(&(0, Slot::Circlet))));
    // Not enough slots: nothing.
    assert!(slot_splits(&[&no_circlet[..3]], &[4]).is_empty());
}

#[test]
fn set_bonuses_are_replaced_for_one_character_only() {
    use miga_gcsim::optimize::with_set_bonuses;
    let cfg = "skirk char lvl=90/90 cons=0 talent=9,9,9;\nskirk add set=\"marechausseehunter\" count=4;\nfurina char lvl=90/90 cons=0 talent=9,9,9;\nfurina add set=\"goldentroupe\" count=4;\nactive skirk;\n";
    let out = with_set_bonuses(cfg, "skirk", &[("gladiatorsfinale", 2)]);
    assert!(!out.contains("marechausseehunter"));
    assert!(out.contains("skirk add set=\"gladiatorsfinale\" count=2;"));
    assert!(out.contains("furina add set=\"goldentroupe\" count=4;"));
    assert!(out.find("gladiators").unwrap() < out.find("furina char").unwrap());
    let none = with_set_bonuses(cfg, "skirk", &[]);
    assert!(!none.contains("skirk add set="));
}

#[test]
fn solver_resolves_aliases_and_appends_extra_stats() {
    use miga_gcsim::optimize::{alias_in_config, with_extra_stats};
    let cfg = "kazuha char lvl=90/90 cons=0 talent=9,9,9;\nkazuha add weapon=\"favoniussword\" refine=5 lvl=90/90;\n";
    let team = vec!["kaedeharakazuha".to_string()];
    let alias = alias_in_config(cfg, &team, "kaedeharakazuha");
    assert_eq!(alias, "kazuha");
    let bumped = with_extra_stats(cfg, &alias, "er", 0.25);
    assert!(bumped.contains("kazuha add stats er=0.250000;"));
    assert!(bumped.find("er=0.250000").unwrap() < bumped.find("add weapon").unwrap());
}

#[test]
fn solver_finds_globally_optimal_er_constrained_four_piece_build() {
    use miga_gcsim::optimize::{SetTarget, StatWeights, solve_artifacts};
    // 5 slots of Emblem: sands #2 has high Crit (0% ER), sands #3 has ER mainstat (51.8% ER).
    // Without ER constraint, solver picks high-crit sands #2.
    // With 50% ER constraint, solver switches to ER sands #3 while keeping 4pc Emblem + best off-piece goblet!
    let json = r#"{"format":"GOOD","version":2,"source":"synthetic",
        "characters":[{"key":"Xiangling","level":90,"constellation":6,"ascension":6,"talent":{"auto":1,"skill":9,"burst":9}}],
        "weapons":[{"key":"TheCatch","level":90,"ascension":6,"refinement":5,"location":"Xiangling"}],
        "artifacts":[
            {"setKey":"EmblemOfSeveredFate","slotKey":"flower","level":20,"rarity":5,"mainStatKey":"hp","location":"Xiangling","substats":[{"key":"critRate_","value":10.0}]},
            {"setKey":"EmblemOfSeveredFate","slotKey":"plume","level":20,"rarity":5,"mainStatKey":"atk","location":"Xiangling","substats":[{"key":"critRate_","value":10.0}]},
            {"setKey":"EmblemOfSeveredFate","slotKey":"sands","level":20,"rarity":5,"mainStatKey":"atk_","location":"Xiangling","substats":[{"key":"critRate_","value":15.0}]},
            {"setKey":"EmblemOfSeveredFate","slotKey":"sands","level":20,"rarity":5,"mainStatKey":"enerRech_","location":"","substats":[{"key":"critRate_","value":5.0}]},
            {"setKey":"EmblemOfSeveredFate","slotKey":"goblet","level":20,"rarity":5,"mainStatKey":"pyro_dmg_","location":"","substats":[{"key":"critRate_","value":3.0}]},
            {"setKey":"CrimsonWitchOfFlames","slotKey":"goblet","level":20,"rarity":5,"mainStatKey":"pyro_dmg_","location":"","substats":[{"key":"critRate_","value":18.0}]},
            {"setKey":"EmblemOfSeveredFate","slotKey":"circlet","level":20,"rarity":5,"mainStatKey":"critDMG_","location":"Xiangling","substats":[{"key":"critRate_","value":10.0}]}
        ]}"#;
    let acc = import_good_str(json).unwrap().account;
    let gd = miga_gamedata::embedded();
    let team = vec!["Xiangling".to_string()];
    let mut w = StatWeights::new();
    w.insert("critRate_".into(), 100_000.0);
    w.insert("critDMG_".into(), 50_000.0);
    w.insert("atk_".into(), 20_000.0);
    w.insert("pyro_dmg_".into(), 30_000.0);

    let target = SetTarget::FourPiece("EmblemOfSeveredFate".into());
    // Unconstrained: picks ATK/high-crit sands (#2) and off-piece CW goblet (#5).
    let (p_no_er, _, er0) = solve_artifacts(gd, &acc, "Xiangling", &team, &w, &target, 0.0).unwrap();
    assert_eq!(p_no_er[2], 2);
    assert_eq!(p_no_er[3], 5);
    assert!(er0 < 0.01);

    // Constrained to >= 50% artifact ER: switches to ER sands (#3), keeps off-piece CW goblet (#5)!
    let (p_er, _, er1) = solve_artifacts(gd, &acc, "Xiangling", &team, &w, &target, 0.50).unwrap();
    assert_eq!(p_er[2], 3);
    assert_eq!(p_er[3], 5);
    assert!(er1 >= 0.50);

    // Joint / Abyss lock check: once Xiangling equips her build, a second character
    // whose exclusion list includes Xiangling cannot take any of Xiangling's 5 pieces.
    let updated = miga_gcsim::optimize::with_full_build(&acc, "Xiangling", 0, &p_er);
    let locked_team = vec!["Xiangling".to_string(), "Bennett".to_string()];
    let bennett_cands = artifact_candidates(&updated, "Bennett", Slot::Goblet, &locked_team);
    assert!(!bennett_cands.contains(&5));
}

#[test]
fn solver_respects_crit_rate_cap_for_marechaussee_hunter() {
    use miga_gcsim::optimize::{SetTarget, StatWeights, solve_artifacts_capped};
    // Circlet #4 is CRIT Rate (31.1% CR), circlet #5 is CRIT DMG (62.2% CD).
    // With high CR weight (w_cr = 120k, w_cd = 50k), uncapped linear search picks CR circlet #4.
    // With a 25% artifact CR cap (e.g. 4pc Marechaussee +36% + Cryo resonance +15% + CR weapon),
    // the 4 other pieces already give 24% CR, so solver MUST pick CRIT DMG circlet #5 instead of overcapping!
    let json = r#"{"format":"GOOD","version":2,"source":"synthetic",
        "characters":[{"key":"Skirk","level":90,"constellation":0,"ascension":6,"talent":{"auto":9,"skill":9,"burst":9}}],
        "weapons":[{"key":"MistsplitterReforged","level":90,"ascension":6,"refinement":1,"location":"Skirk"}],
        "artifacts":[
            {"setKey":"MarechausseeHunter","slotKey":"flower","level":20,"rarity":5,"mainStatKey":"hp","location":"Skirk","substats":[{"key":"critRate_","value":6.0},{"key":"critDMG_","value":14.0}]},
            {"setKey":"MarechausseeHunter","slotKey":"plume","level":20,"rarity":5,"mainStatKey":"atk","location":"Skirk","substats":[{"key":"critRate_","value":6.0},{"key":"critDMG_","value":14.0}]},
            {"setKey":"MarechausseeHunter","slotKey":"sands","level":20,"rarity":5,"mainStatKey":"atk_","location":"Skirk","substats":[{"key":"critRate_","value":6.0},{"key":"critDMG_","value":14.0}]},
            {"setKey":"MarechausseeHunter","slotKey":"goblet","level":20,"rarity":5,"mainStatKey":"cryo_dmg_","location":"Skirk","substats":[{"key":"critRate_","value":6.0},{"key":"critDMG_","value":14.0}]},
            {"setKey":"MarechausseeHunter","slotKey":"circlet","level":20,"rarity":5,"mainStatKey":"critRate_","location":"","substats":[{"key":"atk_","value":5.0}]},
            {"setKey":"MarechausseeHunter","slotKey":"circlet","level":20,"rarity":5,"mainStatKey":"critDMG_","location":"","substats":[{"key":"atk_","value":5.0}]}
        ]}"#;
    let acc = import_good_str(json).unwrap().account;
    let gd = miga_gamedata::embedded();
    let team = vec!["Skirk".to_string()];
    let mut w = StatWeights::new();
    w.insert("critRate_".into(), 120_000.0);
    w.insert("critDMG_".into(), 50_000.0);
    w.insert("atk_".into(), 20_000.0);
    w.insert("cryo_dmg_".into(), 30_000.0);

    let target = SetTarget::FourPiece("MarechausseeHunter".into());
    // Uncapped: CR circlet wins linearly (0.311 * 120k > 0.622 * 50k).
    let (p_uncapped, _, _) =
        solve_artifacts_capped(gd, &acc, "Skirk", &team, &w, &target, 0.0, f64::INFINITY).unwrap();
    assert_eq!(p_uncapped[4], 4);

    // Capped at 25% artifact CR (Marechaussee + Cryo res + weapon): CRIT DMG circlet #5 wins!
    let (p_capped, _, _) =
        solve_artifacts_capped(gd, &acc, "Skirk", &team, &w, &target, 0.0, 0.25).unwrap();
    assert_eq!(p_capped[4], 5);
}

// --- Solver starting from the published build (Potential mode) ---------------------

const PUBLISHED: &str = "bennett char lvl=90/90 cons=6 talent=1,1,1;\n\
bennett add weapon=\"skywardblade\" refine=1 lvl=90/90;\n\
bennett add set=\"noblesseoblige\" count=4;\n\
bennett add stats hp=4780 er=0.2;\n\
bennett add stats er=0.1;\n\
kaeya char lvl=90/90 cons=6 talent=1,1,1;\n\
kaeya add weapon=\"primordialjadecutter\" refine=1 lvl=90/90;\n\
kaeya add stats hp=4780;\n\
options iteration=100 duration=60;\n\
target lvl=100 resist=0.1;\n\
active bennett;\n\
bennett skill;\n";

/// Two members, a free Aquila Favonia (R1 90 and R3 80), and one 5★ piece per slot.
fn published_account() -> miga_account::Account {
    let slot = |s: &str, main: &str| {
        format!(
            r#"{{"setKey":"NoblesseOblige","slotKey":"{s}","level":20,"rarity":5,"mainStatKey":"{main}","location":"","lock":false,"substats":[]}}"#
        )
    };
    let arts = [
        slot("flower", "hp"),
        slot("plume", "atk"),
        slot("sands", "atk_"),
        slot("goblet", "atk_"),
        slot("circlet", "critRate_"),
    ]
    .join(",");
    let json = format!(
        r#"{{"format":"GOOD","version":2,"source":"synthetic",
      "characters":[{{"key":"Bennett","level":90,"constellation":2,"ascension":6,"talent":{{"auto":1,"skill":1,"burst":1}}}},
                    {{"key":"Kaeya","level":90,"constellation":6,"ascension":6,"talent":{{"auto":1,"skill":1,"burst":1}}}}],
      "weapons":[{{"key":"SkywardBlade","level":90,"ascension":6,"refinement":1,"location":"Bennett","lock":true}},
                 {{"key":"AquilaFavonia","level":90,"ascension":6,"refinement":1,"location":"","lock":false}},
                 {{"key":"AquilaFavonia","level":80,"ascension":6,"refinement":3,"location":"","lock":false}},
                 {{"key":"FavoniusSword","level":80,"ascension":5,"refinement":2,"location":"","lock":false}}],
      "artifacts":[{arts}]}}"#
    );
    import_good_str(&json).unwrap().account
}

fn published_entry(config: &str) -> miga_gcsim::kqm::Entry {
    miga_gcsim::kqm::parse_custom_entry("t".into(), String::new(), config).unwrap()
}

#[test]
fn published_art_stat_sums_stats_lines_in_percent_points() {
    use miga_gcsim::optimize::published_art_stat;
    let er = published_art_stat(PUBLISHED, "bennett", "er");
    assert!((er - 30.0).abs() < 1e-9, "0.2 + 0.1 is 30 points, got {er}");
    // Other stats are not scaled, and another member's lines are not counted.
    assert_eq!(published_art_stat(PUBLISHED, "bennett", "hp"), 4780.0);
    assert_eq!(published_art_stat(PUBLISHED, "kaeya", "er"), 0.0);
}

#[test]
fn draft_renders_published_lines_for_members_not_yet_built() {
    use miga_gcsim::optimize::Draft;
    let acc = published_account();
    let team = vec!["Bennett".to_string(), "Kaeya".to_string()];
    let entry = published_entry(PUBLISHED);
    let draft = Draft::published(acc.clone(), &team, true);
    // Nothing built yet: the published gear, with the player's constellation.
    let cfg = draft.config(embedded(), &entry, 50).unwrap();
    assert!(cfg.contains("bennett add weapon=\"skywardblade\""));
    assert!(cfg.contains("cons=2"), "Bennett's own constellation");
    assert!(cfg.contains("iteration=50"));
    // Bennett built from the export; Kaeya keeps the published lines untouched.
    let own = draft.with_build("Bennett", 2, &[0, 1, 2, 3, 4]);
    let cfg = own.config(embedded(), &entry, 50).unwrap();
    assert!(!cfg.contains("skywardblade"), "Bennett's published weapon is gone");
    assert!(cfg.contains("bennett add weapon=\"aquilafavonia\""));
    assert!(cfg.contains("kaeya add weapon=\"primordialjadecutter\" refine=1 lvl=90/90;"));
    assert!(cfg.contains("kaeya add stats hp=4780;"));
}

#[test]
fn draft_with_weapon_changes_only_the_weapon_line() {
    use miga_gcsim::optimize::Draft;
    let acc = published_account();
    let team = vec!["Bennett".to_string(), "Kaeya".to_string()];
    let entry = published_entry(PUBLISHED);
    let base = Draft::published(acc, &team, true)
        .config(embedded(), &entry, 50)
        .unwrap();
    // Index 2: the R3 copy, owned at level 80, simulated at 90.
    let cfg = Draft::published(published_account(), &team, true)
        .with_weapon("Bennett", 2)
        .config(embedded(), &entry, 50)
        .unwrap();
    let changed: Vec<(&str, &str)> = base
        .lines()
        .zip(cfg.lines())
        .filter(|(a, b)| a != b)
        .collect();
    assert_eq!(changed.len(), 1, "only one line differs: {changed:?}");
    assert!(changed[0].1.contains("aquilafavonia"));
    assert!(changed[0].1.contains("refine=3") && changed[0].1.contains("lvl=90/90"));
}

#[test]
fn required_weapon_filter_keeps_only_favonius_when_the_script_waits_on_it() {
    use miga_gcsim::analysis::script_required_weapons;
    use miga_gcsim::optimize::weapon_pool;
    let acc = published_account();
    let team = vec!["Bennett".to_string(), "Kaeya".to_string()];
    let entry = published_entry(&format!(
        "{PUBLISHED}wait_for .bennett.mods.favonius-cd == 0;\n"
    ));
    let by_key = miga_gcsim::owned_key_map(&acc);
    assert_eq!(
        script_required_weapons(&entry, &by_key),
        vec![("Bennett".to_string(), "favonius")]
    );
    let pool = weapon_pool(embedded(), &acc, "Bennett", &team, &["favonius"]).unwrap();
    let keys: Vec<&str> = pool.iter().map(|&i| acc.weapons[i].key.as_str()).collect();
    assert_eq!(keys, ["FavoniusSword"]);
    // Without a requirement every wieldable owned weapon is a candidate.
    let all = weapon_pool(embedded(), &acc, "Bennett", &team, &[]).unwrap();
    assert!(all.len() >= 3);
}

#[test]
fn solve_member_cannot_start_without_an_owned_required_weapon() {
    use miga_gcsim::optimize::{NotOptimizable, weapon_pool};
    let acc = published_account();
    let team = vec!["Bennett".to_string(), "Kaeya".to_string()];
    // No Sacrificial weapon is owned: no pick is invented.
    match weapon_pool(embedded(), &acc, "Bennett", &team, &["sacrificial"]) {
        Err(NotOptimizable::NoRequiredWeapon { character, needle }) => {
            assert_eq!(character, "Bennett");
            assert_eq!(needle, "sacrificial");
        }
        other => panic!("expected NoRequiredWeapon, got {other:?}"),
    }
}

#[test]
fn a_member_needs_a_five_star_piece_in_every_slot() {
    use miga_gcsim::optimize::{NotOptimizable, artifact_shortage};
    let team = vec!["Bennett".to_string(), "Kaeya".to_string()];
    assert_eq!(artifact_shortage(&published_account(), "Bennett", &team), None);
    // Only a flower and a plume owned.
    assert_eq!(
        artifact_shortage(&artifact_account(), "Bennett", &team),
        Some(NotOptimizable::NotEnoughArtifacts {
            character: "Bennett".into()
        })
    );
}

#[test]
fn a_member_built_from_the_published_start_always_wears_its_best_owned_build() {
    use miga_gcsim::optimize::applies_best_build;
    // From the player's own gear a build is kept only when it clearly wins (gain above
    // its 95 % margin), unless an energy floor demands it.
    assert!(!applies_best_build(false, false, -500.0, 150.0));
    assert!(!applies_best_build(false, false, 100.0, 150.0));
    assert!(applies_best_build(false, false, 400.0, 150.0));
    assert!(applies_best_build(false, true, -500.0, 150.0));
    // From the published build nothing the player owns is being compared with: the
    // member wears the best owned build even when it does less than the published one.
    assert!(applies_best_build(true, false, -4000.0, 150.0));
}
