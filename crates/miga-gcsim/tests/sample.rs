use miga_gcsim::sample::read_sample;
use std::collections::BTreeMap;

/// A made-up gcsim `-sample` file in the shape gcsim v2.50.0 writes (only what is read).
const JSON: &str = r#"{
  "seed": "42",
  "character_details": [{"name": "skirk"}, {"name": "furina"}],
  "logs": [
    {"char_index": 1, "event": "action", "frame": 0,   "msg": "executed skill[hold=1]"},
    {"char_index": 0, "event": "action", "frame": 30,  "msg": "executed swap"},
    {"char_index": 0, "event": "action", "frame": 31,  "msg": "swapping furina to skirk"},
    {"char_index": 0, "event": "action", "frame": 60,  "msg": "executed attack"},
    {"char_index": 0, "event": "energy", "frame": 70,  "msg": "adding energy"},
    {"char_index": 0, "event": "action", "frame": 90,  "msg": "executed waveride"},
    {"char_index": 0, "event": "action", "frame": 120, "msg": "executed high_plunge[collision=0,foo=2]"}
  ]
}"#;

fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

#[test]
fn keeps_executed_actions_in_seconds() {
    let s = read_sample(JSON, "v2.50.0", &map(&[("skirk", "Skirk"), ("furina", "Furina")])).unwrap();
    let got: Vec<_> = s
        .actions
        .iter()
        .map(|a| (a.character.as_str(), a.action.as_str(), a.at))
        .collect();
    assert_eq!(
        got,
        vec![
            ("Furina", "skill", 0.0),
            ("Skirk", "attack", 1.0),
            ("Skirk", "waveride", 1.5),
            ("Skirk", "high_plunge", 2.0)
        ]
    );
    assert_eq!((s.seed.as_str(), s.duration), ("42", 2.0));
    assert_eq!(s.sim_version, "v2.50.0");
}

#[test]
fn keeps_action_params_verbatim() {
    let s = read_sample(JSON, "v2.50.0", &BTreeMap::new()).unwrap();
    assert_eq!(s.actions[0].params, vec!["hold=1"]);
    assert!(s.actions[1].params.is_empty());
    assert_eq!(s.actions[3].params, vec!["collision=0", "foo=2"]);
}

#[test]
fn unknown_name_kept_verbatim() {
    let s = read_sample(JSON, "v2.50.0", &BTreeMap::new()).unwrap();
    assert_eq!(s.actions[0].character, "furina");
    assert_eq!(s.actions[1].character, "skirk");
}

#[test]
fn bad_json_is_an_error() {
    assert!(read_sample("{", "v", &BTreeMap::new()).is_err());
}

#[test]
fn empty_brackets_give_no_params() {
    let json = r#"{"seed": "1", "character_details": [{"name": "skirk"}],
      "logs": [{"char_index": 0, "event": "action", "frame": 0, "msg": "executed skill[]"}]}"#;
    let s = read_sample(json, "v", &BTreeMap::new()).unwrap();
    assert!(s.actions[0].params.is_empty());
}

#[test]
fn an_action_without_character_or_frame_is_left_out_not_guessed() {
    let json = r#"{"seed": "1", "character_details": [{"name": "skirk"}, {"name": "furina"}],
      "logs": [
        {"event": "action", "frame": 0, "msg": "executed burst"},
        {"char_index": 1, "event": "action", "msg": "executed skill"},
        {"char_index": 1, "event": "action", "frame": 60, "msg": "executed attack"}
      ]}"#;
    let s = read_sample(json, "v", &BTreeMap::new()).unwrap();
    let got: Vec<_> = s.actions.iter().map(|a| (a.character.as_str(), a.action.as_str())).collect();
    assert_eq!(got, vec![("furina", "attack")]);
}
