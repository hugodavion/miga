//! Reading KQM Sim Database entries and swapping builds (offline, synthetic data).
use miga_gcsim::kqm::{
    NAME, parse_entries, query_url, swap_builds, with_constellations, with_member_weapon,
};
use std::collections::BTreeMap;

const CONFIG: &str = r#"options swap_delay=12 iteration=1000;
kazuha char lvl=90/90 cons=0 talent=9,9,9;
kazuha add weapon="freedomsworn" refine=1 lvl=90/90;
kazuha add set="vv" count=4;
kazuha add stats hp=4780 atk=311 em=187 em=187 em=187; #main
kazuha add stats em=19.82*10;
bennett char lvl=90/90 cons=6 talent=9,9,9;
bennett add weapon="aquilafavonia" refine=1 lvl=90/90;
bennett add set="no" count=4;
bennett add stats hp=4780 atk=311 er=0.518 pyro%=0.466 cr=0.311;
target lvl=100 resist=0.1;
energy every interval=480,720 amount=1;
active bennett;
while 1 {
  bennett burst, skill;
  kazuha skill, high_plunge, burst;
}
"#;

#[test]
fn parses_entries_with_published_result() {
    let json = serde_json::json!({ "data": [{
        "_id": "kqm-1", "config": CONFIG, "description": "test", "submitter": "someone",
        "create_date": 1, "share_key": "k",
        "summary": { "char_names": ["kaedeharakazuha", "bennett"], "mean_dps_per_target": 12345.6, "target_count": 1 }
    }]});
    let e = parse_entries(&json.to_string()).unwrap();
    assert_eq!(e.len(), 1);
    assert_eq!(e[0].team, ["kaedeharakazuha", "bennett"]);
    assert_eq!(e[0].published_dps, 12345.6);
}

#[test]
fn swaps_only_the_given_characters_and_keeps_aliases_and_rotation() {
    let team = vec!["kaedeharakazuha".to_string(), "bennett".to_string()];
    let mut replace = BTreeMap::new();
    replace.insert(
        "kaedeharakazuha".to_string(),
        format!("{NAME} char lvl=80/90 cons=2 talent=6,8,8;\n{NAME} add weapon=\"ironsting\" refine=5 lvl=90/90;\n"),
    );
    let out = swap_builds(CONFIG, &team, &replace).unwrap();
    // Kazuha's published build is gone, ours is in, under the config's alias.
    assert!(
        !out.contains("freedomsworn")
            && !out.contains("set=\"vv\"")
            && !out.contains("em=19.82*10")
    );
    assert!(
        out.contains("kazuha char lvl=80/90 cons=2")
            && out.contains("kazuha add weapon=\"ironsting\"")
    );
    // Bennett, target, energy and rotation unchanged.
    for keep in [
        "bennett add weapon=\"aquilafavonia\"",
        "energy every interval=480,720",
        "kazuha skill, high_plunge, burst;",
        "options swap_delay=12",
    ] {
        assert!(out.contains(keep), "{keep}");
    }
}

#[test]
fn query_url_is_encoded() {
    let u = query_url(Some("skirk"), 5, 0);
    assert!(u.starts_with("https://db.kqm.gg/api/db?q=%7B"));
    assert!(u.contains("skirk"));
}

#[test]
fn parses_custom_gcsim_config_into_entry() {
    let e = miga_gcsim::kqm::parse_custom_entry("custom-1".into(), "My team".into(), CONFIG)
        .unwrap();
    assert_eq!(e.id, "custom-1");
    assert_eq!(e.team, ["kazuha", "bennett"]);
    assert_eq!(e.target_count, 1);
    assert_eq!(e.sim_duration, 90.0);
    assert!(e.valid);
    assert!(miga_gcsim::kqm::parse_custom_entry("bad".into(), String::new(), "target lvl=100;").is_err());
}

#[test]
fn swap_builds_preserves_char_and_matching_gear_params() {
    let cfg = r#"options swap_delay=12 iteration=1000;
skirk char lvl=90/90 cons=0 talent=9,9,9 +params=[start_serpents_subtlety=100];
skirk add weapon="serpent" refine=5 lvl=90/90 +params=[stacks=5];
skirk add set="husk" count=4 +params=[stacks=4];
hutao char lvl=90/90 cons=1 talent=10,10,10 +params=[start_hp=1];
hutao add weapon="serpentspine" refine=1 lvl=90/90 +params=[stacks=5];
hutao add set="cw" count=4;
target lvl=100 resist=0.1;
"#;
    let team = vec!["skirk".to_string(), "hutao".to_string()];
    let mut replace = BTreeMap::new();
    // Skirk keeps the same weapon (canonical name) and same set (canonical name): both +params stay.
    replace.insert(
        "skirk".to_string(),
        format!(
            "{NAME} char lvl=90/90 cons=0 talent=10,10,10;\n\
             {NAME} add weapon=\"serpentspine\" refine=2 lvl=90/90;\n\
             {NAME} add set=\"huskofopulentdreams\" count=4;\n"
        ),
    );
    // Hu Tao wears a DIFFERENT weapon: char +params stays, weapon +params is NOT copied.
    replace.insert(
        "hutao".to_string(),
        format!(
            "{NAME} char lvl=90/90 cons=0 talent=9,9,9;\n\
             {NAME} add weapon=\"staffofhoma\" refine=1 lvl=90/90;\n\
             {NAME} add set=\"marechausseehunter\" count=4;\n"
        ),
    );
    let out = swap_builds(cfg, &team, &replace).unwrap();
    assert!(
        out.contains("skirk char lvl=90/90 cons=0 talent=10,10,10 +params=[start_serpents_subtlety=100];"),
        "missing skirk char +params:\n{out}"
    );
    assert!(
        out.contains("skirk add weapon=\"serpentspine\" refine=2 lvl=90/90 +params=[stacks=5];"),
        "missing matching weapon +params:\n{out}"
    );
    assert!(
        out.contains("skirk add set=\"huskofopulentdreams\" count=4 +params=[stacks=4];"),
        "missing matching set +params:\n{out}"
    );
    assert!(
        out.contains("hutao char lvl=90/90 cons=0 talent=9,9,9 +params=[start_hp=1];"),
        "missing hutao char +params:\n{out}"
    );
    assert!(
        out.contains("hutao add weapon=\"staffofhoma\" refine=1 lvl=90/90;\n"),
        "must not copy serpent spine +params onto staff of homa:\n{out}"
    );
}

#[test]
fn swap_builds_and_alias_ignore_commented_char_lines() {
    let cfg = r#"options swap_delay=12;
skirk char lvl=90/90 cons=0 talent=9,9,9;
//skirk char lvl=90/90 cons=2 talent=10,10,10;
#furina char lvl=90/90 cons=2 talent=10,10,10;
furina char lvl=90/90 cons=0 talent=9,9,9;
target lvl=100 resist=0.1;
"#;
    let team = vec!["skirk".to_string(), "furina".to_string()];
    let mut replace = BTreeMap::new();
    replace.insert(
        "furina".to_string(),
        format!("{NAME} char lvl=80/90 cons=1 talent=6,8,8;\n"),
    );
    let out = swap_builds(cfg, &team, &replace).unwrap();
    assert!(out.contains("furina char lvl=80/90 cons=1 talent=6,8,8;"));
    assert_eq!(
        miga_gcsim::optimize::alias_in_config(cfg, &team, "furina"),
        "furina"
    );
}

#[test]
fn with_iterations_and_duration_handle_comments_and_multiple_options() {
    let cfg = r#"options swap_delay=12; # Standard
options iteration=1000 duration=60;
target lvl=100 resist=0.1 hp=1000000; // Boss target
"#;
    let out = miga_gcsim::with_iterations(&miga_gcsim::with_duration(cfg, 90.0), 30);
    let first = out.lines().next().unwrap();
    // Both duration=90 and iteration=30 must appear BEFORE the `# Standard` comment.
    let before_comment = first.split('#').next().unwrap();
    assert!(
        before_comment.contains("duration=90") && before_comment.contains("iteration=30"),
        "options placed inside comment: {first}"
    );
    // Second options line must not override our values or leave an empty `options;`.
    assert!(!out.contains("iteration=1000"), "{out}");
    assert!(!out.contains("duration=60"), "{out}");
    assert!(!out.contains("options;"), "{out}");
    // Target hp= must be stripped even with a `//` trailing comment.
    assert!(!out.contains("hp=1000000"), "{out}");
    assert!(out.contains("target lvl=100 resist=0.1; // Boss target"), "{out}");
}

#[test]
fn entry_build_hints_canonicalizes_short_aliases_and_ignores_comments() {
    let entry = miga_gcsim::kqm::Entry {
        id: "t1".into(),
        config: r#"
skirk char lvl=90/90 cons=0 talent=9,9,9;
//skirk add set="gt" count=4;
skirk add set="mh" count=4;
skirk add weapon="serpent" refine=5 lvl=90/90;
furina char lvl=90/90 cons=0 talent=9,9,9;
furina add set="gt" count=4;
furina add weapon="favsword" refine=5 lvl=90/90;
"#
        .into(),
        description: String::new(),
        submitter: String::new(),
        created: 0,
        share_key: String::new(),
        team: vec!["skirk".into(), "furina".into()],
        published_dps: 100_000.0,
        target_count: 1,
        valid: true,
        sim_duration: 90.0,
    };
    let hints = miga_gcsim::analysis::entry_build_hints(&entry);
    assert_eq!(
        hints["skirk"].set4.as_deref(),
        Some("marechausseehunter")
    );
    assert_eq!(hints["skirk"].weapon.as_deref(), Some("serpentspine"));
    assert_eq!(hints["furina"].set4.as_deref(), Some("goldentroupe"));
    assert_eq!(hints["furina"].weapon.as_deref(), Some("favoniussword"));
}

#[test]
fn with_constellations_changes_only_cons_of_listed_members() {
    let cfg = r#"kazuha char lvl=90/90 cons=0 talent=9,9,9; # keep cons=0 note
#bennett char lvl=90/90 cons=1 talent=9,9,9;
bennett char lvl=90/90 cons=2 talent=9,9,9;
bennett add stats hp=4780 cons=9;
target lvl=100 resist=0.1;
"#;
    let team = vec!["kazuha".to_string(), "bennett".to_string()];
    let mut cons = BTreeMap::new();
    cons.insert("bennett".to_string(), 6u32);
    let out = with_constellations(cfg, &team, &cons);
    assert!(out.contains("bennett char lvl=90/90 cons=6 talent=9,9,9;"), "{out}");
    assert!(out.contains("kazuha char lvl=90/90 cons=0 talent=9,9,9; # keep cons=0 note"), "{out}");
    assert!(out.contains("#bennett char lvl=90/90 cons=1 talent=9,9,9;"), "commented line untouched:\n{out}");
    assert!(out.contains("bennett add stats hp=4780 cons=9;"), "only `char` lines change:\n{out}");
}

#[test]
fn with_member_weapon_keeps_params_and_comments() {
    let cfg = r#"xingqiu char lvl=90/90 cons=0 talent=9,9,9;
xingqiu add weapon="sacsword" refine=5 lvl=90/90 +params=[stacks=3]; # note
bennett add weapon="aquilafavonia" refine=1 lvl=80/90;
"#;
    let team = vec!["xingqiu".to_string(), "bennett".to_string()];
    let out = with_member_weapon(cfg, &team, "xingqiu", Some("favoniussword"), 2);
    assert!(
        out.contains(r#"xingqiu add weapon="favoniussword" refine=2 lvl=90/90 +params=[stacks=3]; # note"#),
        "{out}"
    );
    assert!(
        out.contains(r#"bennett add weapon="aquilafavonia" refine=1 lvl=80/90;"#),
        "other members untouched:\n{out}"
    );
}

#[test]
fn with_member_weapon_none_keeps_the_published_weapon() {
    let cfg = r#"xingqiu char lvl=90/90 cons=0 talent=9,9,9;
xingqiu add weapon = "sacsword" refine=5 lvl=70/80;
"#;
    let team = vec!["xingqiu".to_string()];
    let out = with_member_weapon(cfg, &team, "xingqiu", None, 3);
    assert!(out.contains(r#"weapon = "sacsword" refine=3 lvl=90/90;"#), "{out}");
}
