//! Checks against the worked examples of the KQM "Elemental Gauge Theory" page.
use miga_engine::gauge::{Ele, Gauge, Icd, Reaction, seconds_per_unit};

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn decay_rates_match_the_published_table() {
    // "1U 11.875 s, 1.5U 8.9583 s, 2U 7.5 s, 4U 5.3125 s, 8U 4.21875 s" per unit.
    for (u, d) in [(1.0, 11.875), (2.0, 7.5), (4.0, 5.3125), (8.0, 4.21875)] {
        assert!(close(seconds_per_unit(u), d), "{u}U");
    }
    assert!((seconds_per_unit(1.5) - 8.9583).abs() < 1e-4);
}

#[test]
fn aura_tax_and_duration() {
    // "Kaeya's E applies 2U * 0.8 = 1.6U Cryo aura and the decay rate is 7.5s per unit."
    let mut g = Gauge::default();
    assert_eq!(g.apply(Ele::Cryo, 2.0, 0.0), None);
    assert!(close(g.aura(Ele::Cryo), 1.6));
    // Lasts 2.5U + 7 = 12 s.
    g.advance(11.99);
    assert!(g.aura(Ele::Cryo) > 0.0);
    g.advance(12.0);
    assert!(close(g.aura(Ele::Cryo), 0.0));
}

#[test]
fn same_element_takes_the_new_gauge() {
    // "apply a 1U gauge, then apply a 2U ... of the same Element to get 1.6U".
    let mut g = Gauge::default();
    g.apply(Ele::Electro, 1.0, 0.0);
    g.apply(Ele::Electro, 2.0, 0.0);
    assert!(close(g.aura(Ele::Electro), 1.6));
}

#[test]
fn reaction_unit_modifiers() {
    // Strong Vaporize: 2x; weak: 0.5x; Swirl 0.5x; Overloaded 1x; triggers leave no aura.
    let mut g = Gauge::default();
    g.apply(Ele::Pyro, 2.0, 0.0); // 1.6U Pyro
    assert_eq!(
        g.apply(Ele::Hydro, 0.5, 0.0),
        Some(Reaction::Vaporize { forward: true })
    );
    assert!(close(g.aura(Ele::Pyro), 0.6));
    assert_eq!(g.aura(Ele::Hydro), 0.0);
    let mut g = Gauge::default();
    g.apply(Ele::Hydro, 2.0, 0.0);
    assert_eq!(
        g.apply(Ele::Pyro, 1.0, 0.0),
        Some(Reaction::Vaporize { forward: false })
    );
    assert!(close(g.aura(Ele::Hydro), 1.1));
    assert_eq!(
        g.apply(Ele::Anemo, 1.0, 0.0),
        Some(Reaction::Swirl { aura: Ele::Hydro })
    );
    assert!(close(g.aura(Ele::Hydro), 0.6));
    let mut g = Gauge::default();
    g.apply(Ele::Electro, 1.0, 0.0);
    assert_eq!(g.apply(Ele::Pyro, 2.0, 0.0), Some(Reaction::Overloaded));
    assert_eq!((g.aura(Ele::Electro), g.aura(Ele::Pyro)), (0.0, 0.0));
}

#[test]
fn electro_charged_ticks_consume_both() {
    // "Each tick of Electro-Charged consumes 0.4U from both gauges", once per second.
    let mut g = Gauge::default();
    g.apply(Ele::Hydro, 2.0, 0.0);
    assert_eq!(
        g.apply(Ele::Electro, 2.0, 0.0),
        Some(Reaction::ElectroCharged)
    );
    // First tick at once (reported by advance): both 1.6 - 0.4 = 1.2.
    assert_eq!(g.advance(0.0).len(), 1);
    assert!(close(g.aura(Ele::Hydro), 1.2) && close(g.aura(Ele::Electro), 1.2));
    let ticks = g.advance(1.0);
    assert_eq!(ticks.len(), 1);
}

#[test]
fn dendro_and_frozen_are_reported_not_guessed() {
    let mut g = Gauge::default();
    g.apply(Ele::Hydro, 1.0, 0.0);
    assert_eq!(g.apply(Ele::Cryo, 1.0, 0.0), Some(Reaction::Unsupported));
    assert_eq!(g.apply(Ele::Dendro, 1.0, 0.0), Some(Reaction::Unsupported));
}

#[test]
fn standard_icd_three_hits_or_two_and_a_half_seconds() {
    let v: serde_json::Value =
        serde_json::from_str(include_str!("../../../gamedata/icd.json")).unwrap();
    let d = &v["groups"]["Default"];
    let reset = d["resetFrames"].as_f64().unwrap() / 60.0;
    let seq: Vec<f64> = d["application"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect();
    assert_eq!(reset, 2.5);
    let mut icd = Icd::default();
    // Hits every 0.3 s: 1st, 4th, 7th apply; the 2.5 s timer then restarts the count.
    // Eight hits: 0.0 … 2.1 s, then one at 2.6 s (after the 2.5 s timer).
    let applied: Vec<bool> = (0..8)
        .map(|i| icd.hit(i as f64 * 0.3, reset, &seq))
        .collect();
    assert_eq!(
        &applied[..7],
        &[true, false, false, true, false, false, true]
    );
    assert!(icd.hit(2.6, reset, &seq), "timer reset at 2.5 s");
}
