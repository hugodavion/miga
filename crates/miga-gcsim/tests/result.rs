use miga_gcsim::read_result;
use serde_json::json;
use std::collections::BTreeMap;

fn stat(mean: f64) -> serde_json::Value {
    json!({ "min": mean, "max": mean, "mean": mean, "sd": 0.0 })
}

/// A made-up gcsim result in the shape gcsim v2.50.0 writes.
fn result() -> String {
    let mut snapshot = vec![0.0; 26];
    snapshot[3] = 20000.0; // HP total
    snapshot[9] = 0.6; // CRIT Rate, fraction
    json!({
        "sim_version": "test",
        "character_details": [
            { "name": "ayaka", "snapshot": snapshot,
              "weapon": { "name": "thecatch", "refine": 3, "level": 90, "max_level": 90 },
              "sets": { "deepwoodmemories": 4 } },
            { "name": "bennett", "snapshot": vec![0.0; 26] }
        ],
        "statistics": {
            "iterations": 10,
            "duration": stat(90.0),
            "dps": stat(1000.0),
            "character_dps": [stat(700.0), stat(300.0)],
            "failed_actions": [{ "insufficient_energy": stat(2.5) }, {}]
        }
    })
    .to_string()
}

#[test]
fn reads_the_weapon_and_sets_gcsim_equipped() {
    let r = read_result(&result()).unwrap();
    let g = &r.gear["ayaka"];
    assert_eq!(g.weapon, "thecatch");
    assert_eq!(g.refine, 3);
    assert_eq!(g.level, 90);
    assert_eq!(g.sets["deepwoodmemories"], 4);
    assert!(!r.gear.contains_key("bennett"), "no weapon in the result, no gear");
}

#[test]
fn a_result_names_the_release_that_made_it_not_gcsims_commit() {
    let r = read_result(&result()).unwrap().from_release("v2.52.1");
    assert_eq!(serde_json::to_value(&r).unwrap()["simVersion"], "v2.52.1");
}

#[test]
fn reads_final_stats_in_percent_points() {
    let r = read_result(&result()).unwrap();
    assert_eq!(r.final_stats["ayaka"]["hp"], 20000.0);
    assert!((r.final_stats["ayaka"]["critRate_"] - 60.0).abs() < 1e-9);
    assert_eq!(r.waits["ayaka"]["insufficient_energy"], 2.5);
}

#[test]
fn keys_go_back_to_the_account() {
    let keys: BTreeMap<String, String> =
        [("ayaka".to_string(), "KamisatoAyaka".to_string())].into();
    let r = read_result(&result()).unwrap().keyed_by(&keys);
    assert_eq!(r.character_dps["KamisatoAyaka"].mean, 700.0);
    assert!(r.waits.contains_key("KamisatoAyaka"));
    assert!(r.final_stats.contains_key("KamisatoAyaka"));
    assert!(
        r.character_dps.contains_key("bennett"),
        "keys not in the map are kept"
    );
}

#[test]
fn config_key_follows_the_exact_configuration() {
    use miga_gcsim::analysis::config_key;
    let a = "options iteration=30 duration=90;\nskirk char lvl=90/90;";
    assert_eq!(config_key(a), config_key(a));
    assert_ne!(config_key(a), config_key(&a.replace("lvl=90", "lvl=80")));
}

#[test]
fn one_and_two_target_variants_are_ranked_apart() {
    use miga_gcsim::analysis::candidates;
    use miga_gcsim::kqm::Entry;
    let acc = miga_account::import_good_str(
        r#"{"format":"GOOD","version":2,"source":"synthetic",
        "characters":[{"key":"Bennett","level":90,"constellation":6,"ascension":6,"talent":{"auto":1,"skill":1,"burst":1}}],
        "weapons":[{"key":"SkywardBlade","level":90,"ascension":6,"refinement":1,"location":"Bennett","lock":true}],
        "artifacts":[]}"#,
    )
    .unwrap()
    .account;
    let entry = |id: &str, targets: u32| Entry {
        id: id.into(),
        config: String::new(),
        description: String::new(),
        submitter: String::new(),
        created: 0,
        share_key: String::new(),
        team: vec!["bennett".into()],
        published_dps: 0.0,
        target_count: targets,
        valid: true,
        sim_duration: 0.0,
    };
    let entries = vec![entry("a", 1), entry("b", 1), entry("c", 2)];
    let (groups, _) = candidates(&entries, &acc);
    let mut sizes: Vec<usize> = groups.iter().map(Vec::len).collect();
    sizes.sort();
    assert_eq!(
        sizes,
        vec![1, 2],
        "same team: one group on 1 target, one on 2"
    );
}

#[test]
fn detects_favonius_script_loops_and_deadlocks() {
    use miga_gcsim::analysis::{Measured, is_script_deadlock, script_required_weapons};
    use miga_gcsim::kqm::Entry;
    let entry = Entry {
        id: "e1".into(),
        config: "diona char lvl=90/90;\nwhile ( !.diona.mods.favonius-cd ) { diona attack; }\n".into(),
        description: String::new(),
        submitter: String::new(),
        created: 0,
        share_key: String::new(),
        team: vec!["diona".into()],
        published_dps: 52_700.0,
        target_count: 1,
        valid: true,
        sim_duration: 90.0,
    };
    let by_key = std::collections::BTreeMap::from([("diona".into(), "Diona".into())]);
    assert_eq!(
        script_required_weapons(&entry, &by_key),
        vec![("Diona".into(), "favonius")]
    );
    let mut stalled = Measured::timeout();
    stalled.timed_out = false;
    stalled.dps.mean = 640.5;
    assert!(is_script_deadlock(&entry, &stalled));
    stalled.dps.mean = 40_000.0;
    assert!(!is_script_deadlock(&entry, &stalled));
}

#[test]
fn deadlock_threshold_is_per_target_on_multi_target_entries() {
    use miga_gcsim::analysis::{Measured, is_script_deadlock};
    use miga_gcsim::kqm::Entry;
    // Published 52 700 DPS per target on 2 targets: 5 % is 2 635 per target.
    let entry = Entry {
        id: "e2".into(),
        config: String::new(),
        description: String::new(),
        submitter: String::new(),
        created: 0,
        share_key: String::new(),
        team: vec!["diona".into()],
        published_dps: 52_700.0,
        target_count: 2,
        valid: true,
        sim_duration: 90.0,
    };
    let mut m = Measured::timeout();
    m.timed_out = false;
    // Total 4 000 over 2 targets = 2 000 per target: under the limit.
    m.dps.mean = 4_000.0;
    assert!(is_script_deadlock(&entry, &m));
    // Total 6 000 = 3 000 per target: above the limit.
    m.dps.mean = 6_000.0;
    assert!(!is_script_deadlock(&entry, &m));
}

#[test]
fn constellation_stall_threshold_is_per_target_on_multi_target_entries() {
    use miga_gcsim::analysis::{Measured, is_constellation_stall};
    use miga_gcsim::kqm::Entry;
    let acc = miga_account::import_good_str(
        r#"{"format":"GOOD","version":2,"source":"synthetic",
        "characters":[
            {"key":"Yelan","level":90,"constellation":0,"ascension":6,"talent":{"auto":1,"skill":9,"burst":9}}
        ],"weapons":[],"artifacts":[]}"#,
    )
    .unwrap()
    .account;
    // The script assumes C1 and the player owns C0; published 70 000 per target on 2 targets.
    let entry = Entry {
        id: "y2".into(),
        config: "yelan char lvl=90/90 cons=1 talent=9,9,9;\n".into(),
        description: String::new(),
        submitter: String::new(),
        created: 0,
        share_key: String::new(),
        team: vec!["yelan".into()],
        published_dps: 70_000.0,
        target_count: 2,
        valid: true,
        sim_duration: 90.0,
    };
    let by_key = std::collections::BTreeMap::from([("yelan".into(), "Yelan".into())]);
    let mut m = Measured::timeout();
    m.timed_out = false;
    m.waits.insert(
        "yelan".into(),
        std::collections::BTreeMap::from([("skill_cd".into(), 5.2)]),
    );
    // Total 60 000 = 30 000 per target: under 50 % of 70 000.
    m.dps.mean = 60_000.0;
    assert!(is_constellation_stall(&entry, &acc, &by_key, &m));
    // Total 80 000 = 40 000 per target: above the limit.
    m.dps.mean = 80_000.0;
    assert!(!is_constellation_stall(&entry, &acc, &by_key, &m));
}

#[test]
fn potential_prefers_owned_constellations_and_max_levels() {
    use miga_gcsim::analysis::{candidates_all, entry_constellations, with_max_levels};
    use miga_gcsim::kqm::Entry;

    let acc = miga_account::import_good_str(
        r#"{"format":"GOOD","version":2,"source":"synthetic",
        "characters":[
            {"key":"KaedeharaKazuha","level":50,"constellation":0,"ascension":2,"talent":{"auto":1,"skill":4,"burst":10}}
        ],
        "weapons":[
            {"key":"SkywardBlade","level":90,"ascension":6,"refinement":1,"location":"","lock":true},
            {"key":"IronSting","level":70,"ascension":4,"refinement":3,"location":"KaedeharaKazuha","lock":true}
        ],
        "artifacts":[
            {"setKey":"ViridescentVenerer","slotKey":"flower","level":20,"rarity":5,"mainStatKey":"hp","location":"","substats":[{"key":"eleMas","value":40}]},
            {"setKey":"ViridescentVenerer","slotKey":"plume","level":20,"rarity":5,"mainStatKey":"atk","location":"","substats":[{"key":"eleMas","value":40}]},
            {"setKey":"ViridescentVenerer","slotKey":"sands","level":20,"rarity":5,"mainStatKey":"eleMas","location":"","substats":[]},
            {"setKey":"ViridescentVenerer","slotKey":"goblet","level":20,"rarity":5,"mainStatKey":"eleMas","location":"","substats":[]},
            {"setKey":"GladiatorsFinale","slotKey":"circlet","level":20,"rarity":5,"mainStatKey":"eleMas","location":"","substats":[]},
            {"setKey":"GladiatorsFinale","slotKey":"sands","level":20,"rarity":5,"mainStatKey":"atk_","location":"","substats":[{"key":"critRate_","value":15},{"key":"critDMG_","value":20}]}
        ]}"#,
    )
    .unwrap()
    .account;

    let c0_entry = Entry {
        id: "c0".into(),
        config: "kaedeharakazuha char lvl=90/90 cons=0 talent=9,9,9;\n\
                 kaedeharakazuha add weapon=\"ironsting\" refine=1 lvl=90/90;\n\
                 kaedeharakazuha add set=\"viridescentvenerer\" count=4;\n\
                 kaedeharakazuha add stats em=560 er=0.40;\n"
            .into(),
        description: String::new(),
        submitter: String::new(),
        created: 0,
        share_key: String::new(),
        team: vec!["kaedeharakazuha".into()],
        published_dps: 60_000.0,
        target_count: 1,
        valid: true,
        sim_duration: 90.0,
    };
    let c2_entry = Entry {
        id: "c2".into(),
        config: "kaedeharakazuha char lvl=90/90 cons=2 talent=9,9,9;\n".into(),
        published_dps: 95_000.0,
        ..c0_entry.clone()
    };

    assert_eq!(entry_constellations(&c2_entry).get("kaedeharakazuha"), Some(&2));
    // C0 variant must be ranked ahead of C2 whale variant for a C0 player.
    let entries = [c2_entry, c0_entry.clone()];
    let groups = candidates_all(&entries, &acc);
    assert_eq!(groups[0][0].id, "c0");

    // The account as exported: Kazuha wears his IronSting (level 70, refinement 3).
    let team = vec!["KaedeharaKazuha".into()];
    let equipped = acc.clone();

    // with_max_levels raises char & weapon to 90, talents to >= 9, keeps crowned 10 & refinement 3.
    let maxed = with_max_levels(&equipped, &team);
    let kz = maxed.character("KaedeharaKazuha").unwrap();
    assert_eq!(kz.level, 90);
    assert_eq!(kz.ascension, 6);
    assert_eq!(kz.constellation, 0);
    assert_eq!(
        (kz.talents.auto, kz.talents.skill, kz.talents.burst),
        (9, 9, 10)
    );
    let wp = maxed.weapon_of("KaedeharaKazuha").unwrap().1;
    assert_eq!(wp.level, 90);
    assert_eq!(wp.refinement, 3);
}

#[test]
fn parses_kqm_assumptions_and_flags_constellation_stalls() {
    use miga_gcsim::analysis::{
        Measured, entry_assumptions, is_constellation_stall,
    };
    use miga_gcsim::kqm::Entry;

    let acc = miga_account::import_good_str(
        r#"{"format":"GOOD","version":2,"source":"synthetic",
        "characters":[
            {"key":"Yelan","level":90,"constellation":0,"ascension":6,"talent":{"auto":1,"skill":9,"burst":9}}
        ],
        "weapons":[
            {"key":"HuntersBow","level":1,"ascension":0,"refinement":1,"location":"Yelan","lock":false},
            {"key":"AquaSimulacra","level":20,"ascension":0,"refinement":1,"location":"","lock":true},
            {"key":"FavoniusWarbow","level":90,"ascension":6,"refinement":5,"location":"","lock":true}
        ],
        "artifacts":[
            {"setKey":"Instructors","slotKey":"flower","level":0,"rarity":4,"mainStatKey":"hp","location":"Yelan","substats":[]},
            {"setKey":"EmblemOfSeveredFate","slotKey":"flower","level":20,"rarity":5,"mainStatKey":"hp","location":"","substats":[{"key":"critRate_","value":10}]}
        ]}"#,
    )
    .unwrap()
    .account;

    let entry = Entry {
        id: "y1".into(),
        config: "yelan char lvl=90/90 cons=1 talent=9,9,9;\n\
                 target lvl=100 resist=0.1;\n\
                 energy every interval=480,720 amount=1;\n"
            .into(),
        description: String::new(),
        submitter: String::new(),
        created: 0,
        share_key: String::new(),
        team: vec!["yelan".into()],
        published_dps: 70_000.0,
        target_count: 1,
        valid: true,
        sim_duration: 90.0,
    };
    let by_key = std::collections::BTreeMap::from([("yelan".into(), "Yelan".into())]);
    let assump = entry_assumptions(&entry, &by_key);
    assert_eq!(assump.constellations.get("Yelan"), Some(&1));
    assert_eq!(assump.target_level, Some(100));
    assert_eq!(assump.target_resist, Some(10.0));
    assert_eq!(assump.energy_interval.as_deref(), Some("480–720f · +1"));

    // C1 script with heavy cooldown stall at C0 is flagged as constellation stall.
    let mut stalled = Measured::timeout();
    stalled.timed_out = false;
    stalled.dps.mean = 20_000.0;
    stalled.waits.insert(
        "yelan".into(),
        std::collections::BTreeMap::from([("skill_cd".into(), 5.2)]),
    );
    assert!(is_constellation_stall(&entry, &acc, &by_key, &stalled));
}

#[test]
fn traveler_matches_both_aether_and_lumine_kqm_entries() {
    use miga_gcsim::analysis::{candidates, candidates_all};
    use miga_gcsim::kqm::Entry;
    use miga_gcsim::with_account_builds;

    let acc = miga_account::import_good_str(
        r#"{"format":"GOOD","version":2,"source":"synthetic",
        "characters":[
            {"key":"TravelerDendro","level":90,"constellation":6,"ascension":6,"talent":{"auto":1,"skill":9,"burst":9}},
            {"key":"KukiShinobu","level":90,"constellation":2,"ascension":6,"talent":{"auto":1,"skill":9,"burst":6}}
        ],
        "weapons":[
            {"key":"FavoniusSword","level":90,"ascension":6,"refinement":5,"location":"TravelerDendro","lock":true},
            {"key":"IronSting","level":90,"ascension":6,"refinement":5,"location":"KukiShinobu","lock":true}
        ],
        "artifacts":[]}"#,
    )
    .unwrap()
    .account;

    let make = |id: &str, trav: &str| Entry {
        id: id.into(),
        config: format!(
            "{trav} char lvl=90/90 cons=6 talent=9,9,9;\n\
             {trav} add weapon=\"favoniussword\" refine=1 lvl=90/90;\n\
             kuki char lvl=90/90 cons=2 talent=9,9,9;\n\
             kuki add weapon=\"ironsting\" refine=1 lvl=90/90;\n\
             target lvl=100 resist=0.1;\n"
        ),
        description: String::new(),
        submitter: String::new(),
        created: 0,
        share_key: String::new(),
        team: vec![trav.into(), "kukishinobu".into()],
        published_dps: 50_000.0,
        target_count: 1,
        valid: true,
        sim_duration: 90.0,
    };

    let entries = vec![
        make("a1", "aetherdendro"),
        make("l1", "luminedendro"),
    ];
    let (groups, unequipped) = candidates(&entries, &acc);
    assert!(unequipped.is_empty());
    // Both Aether and Lumine variants match AND merge into one composition group.
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].len(), 2);

    let pot_groups = candidates_all(&entries, &acc);
    assert_eq!(pot_groups.len(), 1);
    assert_eq!(pot_groups[0].len(), 2);

    // Swapping builds into a Lumine config replaces the Lumine block cleanly.
    let gd = miga_gamedata::embedded();
    let cfg = with_account_builds(
        gd,
        &acc,
        &entries[1],
        &["TravelerDendro".into(), "KukiShinobu".into()],
    )
    .unwrap();
    assert!(cfg.contains("luminedendro char lvl=90/90 cons=6 talent=1,9,9;"), "{cfg}");
    assert!(cfg.contains("luminedendro add weapon=\"favoniussword\" refine=5 lvl=90/90;"), "{cfg}");
}

#[test]
fn reports_why_a_variant_is_left_out_of_the_ranking() {
    use miga_gcsim::analysis::{ExclusionReason, Measured, excluded_compositions, exclusion};
    use miga_gcsim::kqm::Entry;
    let acc = miga_account::import_good_str(
        r#"{"format":"GOOD","version":2,"source":"synthetic",
        "characters":[{"key":"Yelan","level":90,"constellation":0,"ascension":6,"talent":{"auto":1,"skill":9,"burst":9}}],
        "weapons":[],"artifacts":[]}"#,
    )
    .unwrap()
    .account;
    let entry = Entry {
        id: "y1".into(),
        config: "yelan char lvl=90/90 cons=1 talent=9,9,9;
".into(),
        description: String::new(),
        submitter: String::new(),
        created: 0,
        share_key: String::new(),
        team: vec!["yelan".into()],
        published_dps: 70_000.0,
        target_count: 1,
        valid: true,
        sim_duration: 90.0,
    };
    let by_key = std::collections::BTreeMap::from([("yelan".into(), "Yelan".into())]);
    let mut m = Measured::timeout();
    m.timed_out = false;
    m.iterations = 30;

    // A healthy measurement stays in the ranking.
    m.dps.mean = 60_000.0;
    assert!(exclusion(&entry, &acc, &by_key, &m).is_none());

    // One constellation short and waiting on cooldown: reported with what was measured.
    m.dps.mean = 20_000.0;
    m.waits.insert(
        "yelan".into(),
        std::collections::BTreeMap::from([("skill_cd".into(), 5.2)]),
    );
    let x = exclusion(&entry, &acc, &by_key, &m).expect("excluded");
    assert_eq!(x.reason, ExclusionReason::MissingConstellation);
    assert_eq!(x.team, vec!["Yelan".to_string()]);
    assert_eq!((x.missing_constellations, x.limit_pct), (1, 50.0));
    assert_eq!((x.dps, x.published_dps, x.cooldown_wait), (20_000.0, 70_000.0, 5.2));

    // Collapsed far below the published value: the script stalled.
    m.dps.mean = 640.0;
    let stalled = exclusion(&entry, &acc, &by_key, &m).expect("excluded");
    assert_eq!(stalled.reason, ExclusionReason::ScriptStalled);
    assert_eq!(stalled.limit_pct, 5.0);

    // One line per composition (its best rejected variant), none for ranked ones.
    let listed = excluded_compositions(
        vec![(0, stalled.clone()), (0, x.clone()), (1, stalled.clone())],
        |g| g == 1,
    );
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].dps, 20_000.0);
}

#[test]
fn a_rotation_waiting_on_a_weapon_the_player_lacks_is_listed_with_that_reason() {
    use miga_gcsim::analysis::{ExclusionReason, MissingWeapon, missing_weapon_exclusion};
    use miga_gcsim::kqm::Entry;
    let account = |weapon: &str| {
        miga_account::import_good_str(&format!(
            r#"{{"format":"GOOD","version":2,"source":"synthetic",
            "characters":[{{"key":"Diona","level":90,"constellation":0,"ascension":6,"talent":{{"auto":1,"skill":9,"burst":9}}}}],
            "weapons":[{{"key":"{weapon}","level":90,"ascension":6,"refinement":1,"location":"Diona","lock":false}}],
            "artifacts":[]}}"#
        ))
        .unwrap()
        .account
    };
    let entry = Entry {
        id: "d1".into(),
        config: "diona char lvl=90/90;\nwhile ( !.diona.mods.favonius-cd ) { diona attack; }\n".into(),
        description: String::new(),
        submitter: String::new(),
        created: 0,
        share_key: String::new(),
        team: vec!["diona".into()],
        published_dps: 52_700.0,
        target_count: 2,
        valid: true,
        sim_duration: 90.0,
    };
    let by_key = std::collections::BTreeMap::from([("diona".into(), "Diona".into())]);

    // Wearing another bow: the rotation is left out and says which weapon it waits on.
    let x = missing_weapon_exclusion(&entry, &account("HuntersBow"), &by_key).expect("excluded");
    assert_eq!(x.reason, ExclusionReason::MissingWeapon);
    assert_eq!(x.team, vec!["Diona".to_string()]);
    assert_eq!(x.targets, 2);
    assert_eq!(
        x.missing_weapons,
        vec![MissingWeapon { character: "Diona".into(), family: "favonius".into() }]
    );

    // Wearing a Favonius weapon: nothing to report.
    assert!(missing_weapon_exclusion(&entry, &account("FavoniusWarbow"), &by_key).is_none());
}

/// Builds a minimal KQM entry around `config` for the assumption tests.
fn assumption_entry(id: &str, config: &str) -> miga_gcsim::kqm::Entry {
    miga_gcsim::kqm::Entry {
        id: id.into(),
        config: config.into(),
        description: String::new(),
        submitter: String::new(),
        created: 0,
        share_key: String::new(),
        team: vec!["furina".into(), "skirk".into()],
        published_dps: 1.0,
        target_count: 1,
        valid: true,
        sim_duration: 90.0,
    }
}

fn furina_skirk_keys() -> std::collections::BTreeMap<String, String> {
    std::collections::BTreeMap::from([
        ("furina".into(), "Furina".into()),
        ("skirk".into(), "Skirk".into()),
    ])
}

#[test]
fn start_energy_read_per_character() {
    let entry = assumption_entry(
        "a",
        "furina char lvl=90/90 cons=0 talent=9,9,9 +params=[start_energy=0];
         skirk char lvl=90/90 cons=0 talent=9,9,9;
",
    );
    let a = miga_gcsim::analysis::entry_assumptions(&entry, &furina_skirk_keys());
    assert_eq!(a.start_energy.get("Furina"), Some(&0));
    assert!(!a.start_energy.contains_key("Skirk"));
}

#[test]
fn start_energy_ignores_comments() {
    let entry = assumption_entry(
        "a",
        "# furina char lvl=90/90 cons=0 talent=9,9,9 +params=[start_energy=0];
         furina char lvl=90/90 cons=0 talent=9,9,9;
",
    );
    let a = miga_gcsim::analysis::entry_assumptions(&entry, &furina_skirk_keys());
    assert!(a.start_energy.is_empty());
}

#[test]
fn start_energy_with_other_params() {
    let entry = assumption_entry(
        "a",
        "furina char lvl=90/90 cons=0 talent=9,9,9 +params=[foo=1,start_energy=20];
",
    );
    let a = miga_gcsim::analysis::entry_assumptions(&entry, &furina_skirk_keys());
    assert_eq!(a.start_energy.get("Furina"), Some(&20));
}

#[test]
fn start_energy_written_with_spaces_is_read() {
    // gcsim's lexer ignores spaces: `start_energy = 0` means the same as `start_energy=0`.
    let entry = assumption_entry(
        "a",
        "furina char lvl=90/90 cons=0 talent=9,9,9 +params = [ foo = 1 , start_energy = 0 ];
         skirk char lvl=90/90 cons=0 talent=9,9,9 +params=[start_energy = 20];
",
    );
    let a = miga_gcsim::analysis::entry_assumptions(&entry, &furina_skirk_keys());
    assert_eq!(a.start_energy.get("Furina"), Some(&0));
    assert_eq!(a.start_energy.get("Skirk"), Some(&20));
}

/// A saved ranking entry written before `startEnergy` existed (no such key in the JSON).
fn old_ranked(entry_id: &str) -> miga_gcsim::analysis::Ranked {
    serde_json::from_value(serde_json::json!({
        "team": ["Furina"], "entryId": entry_id, "description": "", "submitter": "",
        "created": 0, "publishedDps": 1.0, "variants": 1, "dps": 1.0, "sd": 0.0,
        "characterDps": {}, "waits": {}, "iterations": 30,
        "profile": {"reactions": {}, "amplified": {}, "elements": {}, "auras": {}},
        "targets": 1,
        "assumptions": {"targetLevel": 100}
    }))
    .unwrap()
}

#[test]
fn refresh_fills_start_energy_on_old_analysis() {
    // A custom rotation (`custom-…` id) with start_energy=0, as for KQM ones.
    let entry = assumption_entry(
        "custom-1",
        "furina char lvl=90/90 cons=0 talent=9,9,9 +params=[start_energy=0];\n",
    );
    let mut ranked = vec![old_ranked("custom-1")];
    assert!(ranked[0].assumptions.start_energy.is_empty());
    miga_gcsim::analysis::refresh_assumptions(&mut ranked, &[entry], &furina_skirk_keys());
    let a = &ranked[0].assumptions;
    assert_eq!(a.start_energy.get("Furina"), Some(&0));
}

#[test]
fn refresh_leaves_unknown_entries_alone() {
    let mut ranked = vec![old_ranked("gone")];
    miga_gcsim::analysis::refresh_assumptions(&mut ranked, &[], &furina_skirk_keys());
    assert_eq!(ranked[0].assumptions.target_level, Some(100));
}
