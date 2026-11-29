//! The gauge on the timeline: each hit triggers the reaction it really causes.
use miga_engine::combat::Assumptions;
use miga_engine::compile::{Options, compile, parse};
use miga_engine::damage::Enemy;
use miga_engine::gauge::Reaction;
use miga_engine::team::Member;
use miga_engine::timeline::{Matrix, evaluate};
use std::collections::BTreeMap;

fn run(keys: &[&str], notation: &str, gauge: bool) -> Matrix {
    let cs: Vec<String> = keys
        .iter()
        .map(|k| {
            format!(
                r#"{{"key":"{k}","level":90,"constellation":0,"ascension":6,"talent":{{"auto":9,"skill":9,"burst":9}}}}"#
            )
        })
        .collect();
    let json = format!(
        r#"{{"format":"GOOD","version":2,"source":"synthetic","characters":[{}],"weapons":[],"artifacts":[]}}"#,
        cs.join(",")
    );
    let acc = miga_account::import_good_str(&json).unwrap().account;
    let ms: Vec<Member> = acc
        .characters
        .iter()
        .map(|c| Member {
            ch: c,
            weapon: None,
            artifacts: vec![],
            reaction: None,
        })
        .collect();
    let names: BTreeMap<String, String> = keys
        .iter()
        .map(|k| (k.to_lowercase(), k.to_string()))
        .collect();
    let team: Vec<String> = keys.iter().map(|k| k.to_string()).collect();
    let p = parse(notation, &names).unwrap();
    let c = compile(
        &team,
        &p,
        Options {
            duration: Some(1200.0),
            gauge,
            ..Options::default()
        },
    )
    .unwrap();
    evaluate(
        miga_gamedata::embedded(),
        &ms,
        Enemy::default(),
        Assumptions::default(),
        &c.timeline,
    )
}

/// Pyro on a Hydro aura: weak Vaporize (×1.5 before EM) on Xiangling's hits.
#[test]
fn vaporize_found_on_the_right_hits() {
    let m = run(&["Furina", "Xiangling"], "Furina E Q > Xiangling Q", true);
    assert!(
        m.reactions
            .iter()
            .any(|r| r.character == "Xiangling"
                && r.reaction == Reaction::Vaporize { forward: false }),
        "{:?}",
        m.reactions
    );
    // Without the gauge, nothing reacts: gauge damage is higher for Xiangling.
    let plain = run(&["Furina", "Xiangling"], "Furina E Q > Xiangling Q", false);
    assert!(m.per_character["Xiangling"] > plain.per_character["Xiangling"]);
}

/// Electro on a Pyro aura: Overloaded, a separate damage instance for the trigger.
#[test]
fn overloaded_is_a_separate_instance() {
    let m = run(
        &["Bennett", "RaidenShogun"],
        "Bennett E > RaidenShogun E",
        true,
    );
    let ol: Vec<_> = m
        .reactions
        .iter()
        .filter(|r| r.reaction == Reaction::Overloaded)
        .collect();
    assert!(!ol.is_empty(), "{:?}", m.reactions);
    assert!(ol.iter().any(|r| r.damage > 0.0));
    assert!(m.rows.iter().any(|r| r.hit == "reaction:overloaded"));
}

/// Hydro and Electro coexist: Electro-Charged ticks.
#[test]
fn electro_charged_ticks() {
    let m = run(
        &["Furina", "RaidenShogun"],
        "Furina E Q > RaidenShogun E",
        true,
    );
    let ec = m
        .reactions
        .iter()
        .filter(|r| r.reaction == Reaction::ElectroCharged)
        .count();
    assert!(ec >= 1, "{:?}", m.reactions);
}

/// What the gauge cannot decide is reported (Cryo onto Hydro: Frozen, not modelled).
#[test]
fn unsupported_reactions_are_reported() {
    let m = run(&["Furina", "Escoffier"], "Furina E Q > Escoffier E", true);
    assert!(
        m.gauge_notes
            .iter()
            .any(|n| n.starts_with("reaction not modelled")),
        "{:?}",
        m.gauge_notes
    );
}
