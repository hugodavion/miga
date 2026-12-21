//! Potential mode keeps the best gcsim measurement between the published build and
//! the gear the player wears now, so it never ranks a team under "Current".
//! gcsim is not run: every configuration the analysis needs is given as already
//! measured, under the exact key the analysis computes.

use miga_account::Account;
use miga_gamedata::embedded;
use miga_gcsim::analysis::{Analysis, Measured, Options, analyze, config_key, overlay_current};
use miga_gcsim::kqm::Entry;
use miga_gcsim::potential::published_config;
use miga_gcsim::{with_account_builds, with_duration, with_iterations};
use std::collections::BTreeMap;
use std::path::Path;

const SCREEN: u32 = 15;
const OWN: u32 = 30;
const PRECISE: u32 = 1000;

fn account() -> Account {
    miga_account::import_good_str(
        r#"{"format":"GOOD","version":2,"source":"synthetic",
        "characters":[{"key":"Bennett","level":90,"constellation":0,"ascension":6,"talent":{"auto":1,"skill":9,"burst":9}}],
        "weapons":[{"key":"SkywardBlade","level":90,"ascension":6,"refinement":1,"location":"Bennett","lock":false}],
        "artifacts":[{"setKey":"NoblesseOblige","slotKey":"flower","level":20,"rarity":5,"mainStatKey":"hp","location":"Bennett","substats":[]}]}"#,
    )
    .unwrap()
    .account
}

fn entry() -> Entry {
    Entry {
        id: "e".into(),
        config: "bennett char lvl=90/90 cons=0 talent=9,9,9;\n\
                 bennett add weapon=\"sapwoodblade\" refine=1 lvl=90/90;\n\
                 bennett add stats hp=4780;\n\
                 options iteration=1000 duration=90;\n\
                 target lvl=100 resist=0.1;\n"
            .into(),
        description: String::new(),
        submitter: String::new(),
        created: 0,
        share_key: String::new(),
        team: vec!["bennett".into()],
        published_dps: 9_000.0,
        target_count: 1,
        valid: true,
        sim_duration: 90.0,
    }
}

/// The configuration "Current" simulates for this entry.
fn own_config(iterations: u32) -> String {
    let cfg = with_account_builds(embedded(), &account(), &entry(), &["Bennett".into()]).unwrap();
    with_iterations(&with_duration(&cfg, 90.0), iterations)
}

fn measure(dps: f64) -> Measured {
    let mut m = Measured::timeout();
    m.timed_out = false;
    m.dps.mean = dps;
    m.iterations = 1000;
    m.character_dps.insert("bennett".into(), dps);
    m
}

fn run(potential: bool, published: f64, own: f64) -> Analysis {
    let acc = account();
    let e = entry();
    let known: BTreeMap<String, Measured> = [
        (config_key(&published_config(&e, &acc, SCREEN)), measure(published)),
        (config_key(&published_config(&e, &acc, PRECISE)), measure(published)),
        (config_key(&own_config(OWN)), measure(own)),
        (config_key(&own_config(PRECISE)), measure(own)),
    ]
    .into();
    let opts = Options {
        iterations: if potential { SCREEN } else { OWN },
        own_iterations: OWN,
        workers: 1,
        cancel: None,
        known: &known,
        confirm: 10,
        confirm_multi: 3,
        confirm_iterations: PRECISE,
        potential,
        owned_weapons_only: false,
    };
    let dir = std::env::temp_dir().join("miga-potential-best");
    analyze(embedded(), &acc, &[e], Path::new("no-gcsim-here"), &dir, &opts, &|_, _| {})
        .unwrap()
        .0
}

#[test]
fn potential_shows_the_current_gear_when_it_does_better_than_the_published_build() {
    let a = run(true, 1_000.0, 2_000.0);
    assert_eq!(a.ranked[0].dps, 2_000.0);
    assert!(a.ranked[0].own_gear);
    assert_eq!(a.ranked[0].own.map(|o| o.dps), Some(2_000.0));
}

#[test]
fn potential_keeps_the_published_build_when_it_does_better() {
    let a = run(true, 3_000.0, 2_000.0);
    assert_eq!(a.ranked[0].dps, 3_000.0);
    assert!(!a.ranked[0].own_gear);
    // The current gear's measure is still carried, to compare an optimised build with.
    assert_eq!(a.ranked[0].own.map(|o| o.dps), Some(2_000.0));
}

#[test]
fn a_current_ranking_measured_later_lifts_the_potential_one() {
    let mut potential = run(true, 3_000.0, 2_000.0);
    let current = run(false, 3_000.0, 3_500.0);
    overlay_current(&mut potential, &current);
    assert_eq!(potential.ranked.len(), 1);
    assert_eq!(potential.ranked[0].dps, 3_500.0);
    assert!(potential.ranked[0].own_gear);
    assert_eq!(potential.ranked[0].own.map(|o| o.dps), Some(3_500.0));
}

#[test]
fn the_same_gear_is_shown_with_the_measure_that_has_the_most_fights() {
    // Both rankings measured the current gear: a short run that came out higher by
    // chance must not replace the long one "Current" displays.
    let mut potential = run(true, 1_000.0, 2_000.0);
    potential.ranked[0].iterations = u64::from(OWN);
    let current = run(false, 1_000.0, 1_900.0);
    overlay_current(&mut potential, &current);
    assert_eq!(potential.ranked[0].dps, 1_900.0);
    assert_eq!(potential.ranked[0].iterations, u64::from(PRECISE));
    assert!(potential.ranked[0].own_gear);
    // With fewer fights than what is shown, it does not take its place.
    let mut longer = run(true, 1_000.0, 2_000.0);
    let mut short = run(false, 1_000.0, 1_900.0);
    short.ranked[0].iterations = u64::from(OWN);
    overlay_current(&mut longer, &short);
    assert_eq!(longer.ranked[0].dps, 2_000.0);
    assert_eq!(longer.ranked[0].own.map(|o| o.dps), Some(2_000.0));
}

#[test]
fn potential_tries_every_variant_current_would_rank_with_the_current_gear() {
    // Potential only simulates the two best published variants of a team, but Current
    // tries them all: the player's best one may be the third.
    let acc = account();
    let variants: Vec<Entry> = [(0.1, 9_000.0), (0.2, 8_000.0), (0.3, 7_000.0)]
        .iter()
        .enumerate()
        .map(|(i, (resist, published))| {
            let mut e = entry();
            e.id = format!("v{i}");
            e.published_dps = *published;
            e.config = e.config.replace("resist=0.1", &format!("resist={resist}"));
            e
        })
        .collect();
    let own_key = |e: &Entry, iterations: u32| {
        let cfg = with_account_builds(embedded(), &acc, e, &["Bennett".into()]).unwrap();
        config_key(&with_iterations(&with_duration(&cfg, 90.0), iterations))
    };
    let mut known = BTreeMap::new();
    for (i, e) in variants.iter().enumerate() {
        let own = if i == 2 { 5_000.0 } else { 1_000.0 };
        known.insert(own_key(e, OWN), measure(own));
        known.insert(own_key(e, PRECISE), measure(own));
        known.insert(config_key(&published_config(e, &acc, SCREEN)), measure(2_000.0));
        known.insert(config_key(&published_config(e, &acc, PRECISE)), measure(2_000.0));
    }
    let opts = Options {
        iterations: SCREEN,
        own_iterations: OWN,
        workers: 1,
        cancel: None,
        known: &known,
        confirm: 10,
        confirm_multi: 3,
        confirm_iterations: PRECISE,
        potential: true,
        owned_weapons_only: false,
    };
    let dir = std::env::temp_dir().join("miga-potential-best-variants");
    let (a, _) = analyze(embedded(), &acc, &variants, Path::new("no-gcsim-here"), &dir, &opts, &|_, _| {}).unwrap();
    assert_eq!(a.ranked[0].dps, 5_000.0);
    assert_eq!(a.ranked[0].entry_id, "v2");
    assert!(a.ranked[0].own_gear);
}
