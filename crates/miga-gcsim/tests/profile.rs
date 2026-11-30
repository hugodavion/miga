use miga_gcsim::profile::read;
use serde_json::json;

fn stat(mean: f64) -> serde_json::Value {
    json!({ "min": mean, "max": mean, "mean": mean, "sd": 0.0 })
}

/// A made-up gcsim `statistics` object in the shape gcsim v2.50.0 writes.
fn statistics() -> serde_json::Value {
    json!({
        "dps": stat(1000.0),
        "source_reactions": [
            { "sources": { "vaporize": stat(30.0), "crystallize-hydro": stat(4.0) } },
            { "sources": { "crystallize-pyro": stat(2.0), "swirl-hydro": stat(3.0), "stellar-swirl": stat(5.0) } },
            {}
        ],
        "source_dps": [
            { "sources": { "Slash (vaporize)": stat(300.0), "Slash": stat(200.0) } },
            { "sources": { "Burst (vaporize)": stat(150.0), "Normal 0": stat(350.0) } }
        ],
        "element_dps": { "pyro": stat(800.0), "hydro": stat(200.0), "physical": stat(0.0) },
        "target_aura_uptime": [ { "sources": { "hydro": stat(60.0), "pyro": stat(12.5) } } ]
    })
}

#[test]
fn reads_reactions_amplified_elements_and_auras() {
    let p = read(&statistics());
    assert_eq!(p.reactions["vaporize"], 30.0);
    assert_eq!(
        p.reactions["crystallize"], 6.0,
        "variants by element are merged"
    );
    assert_eq!(p.reactions["swirl"], 3.0);
    assert_eq!(
        p.reactions["stellar-swirl"], 5.0,
        "stellar swirl stays its own reaction"
    );
    assert!((p.amplified["vaporize"] - 0.45).abs() < 1e-9);
    assert!((p.elements["pyro"] - 0.8).abs() < 1e-9);
    assert!(
        !p.elements.contains_key("physical"),
        "zero shares are left out"
    );
    assert!((p.auras["pyro"] - 0.125).abs() < 1e-9);
}

#[test]
fn missing_statistics_give_an_empty_profile() {
    let p = read(&json!({}));
    assert!(
        p.reactions.is_empty()
            && p.amplified.is_empty()
            && p.elements.is_empty()
            && p.auras.is_empty()
    );
}
