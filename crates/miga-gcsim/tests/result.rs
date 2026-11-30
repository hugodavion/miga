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
            { "name": "ayaka", "snapshot": snapshot },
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
