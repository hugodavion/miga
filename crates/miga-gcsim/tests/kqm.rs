//! Reading KQM Sim Database entries and swapping builds (offline, synthetic data).
use miga_gcsim::kqm::{NAME, parse_entries, query_url, swap_builds};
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
