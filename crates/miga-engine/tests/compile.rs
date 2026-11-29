use miga_engine::compile::{CompileError, Options, SWAP_CD_FRAMES, compile, parse};
use std::collections::BTreeMap;

fn names() -> BTreeMap<String, String> {
    [
        "Skirk",
        "Furina",
        "Escoffier",
        "Vodyanitsa",
        "Bennett",
        "Xiangling",
    ]
    .iter()
    .map(|k| (k.to_lowercase(), k.to_string()))
    .collect()
}

fn team(ks: &[&str]) -> Vec<String> {
    ks.iter().map(|k| k.to_string()).collect()
}

#[test]
fn parses_community_notation() {
    let p = parse("Furina ED Q > Skirk tE N5Q N5D", &names()).unwrap();
    let tokens: Vec<String> = p
        .iter()
        .map(|s| format!("{}:{:?}", s.character, s.act))
        .collect();
    assert_eq!(tokens.len(), 8, "{tokens:?}");
    assert!(matches!(
        parse("Skirk N5(C/CD)", &names()),
        Err(CompileError::Alternative(_))
    ));
    assert!(matches!(
        parse("Nobody E", &names()),
        Err(CompileError::UnknownCharacter(_))
    ));
}

/// Skirk's four Seven-Phase Flash combos: 7 instances per N5 and 3 per charged
/// attack, all from measured frames; swaps respect the 60-frame swap cooldown.
#[test]
fn compiles_any_team_from_character_data() {
    let t = team(&["Skirk", "Furina", "Escoffier"]);
    let p = parse(
        "Escoffier E N1 > Furina E D Q > Escoffier Q > Skirk tE N5Q N5D N5C N5",
        &names(),
    )
    .unwrap();
    let c = compile(&t, &p, Options::default()).unwrap();
    let skirk = |h: &str| {
        c.timeline
            .hits
            .iter()
            .filter(|x| x.character == "Skirk" && x.hit == h)
            .count()
    };
    assert_eq!(skirk("skill_0"), 4);
    assert_eq!(skirk("skill_2"), 8);
    assert_eq!(skirk("skill_3"), 8);
    assert_eq!(skirk("skill_chargedDmg"), 3);
    // Swaps at least 60 frames apart.
    let swaps: Vec<f64> = c
        .placed
        .iter()
        .filter(|p| p.token == "swap")
        .map(|p| p.start)
        .collect();
    assert_eq!(swaps.len(), 3);
    assert!(
        swaps.windows(2).all(|w| w[1] - w[0] >= SWAP_CD_FRAMES),
        "{swaps:?}"
    );
    // Summons follow their casts: Frosty Parfaits and Salon Members appear.
    assert!(c.timeline.hits.iter().any(|h| h.hit == "parfaitDmg"));
    assert!(c.timeline.hits.iter().any(|h| h.hit == "skill_chevalDmg"));
    // Instances are in time order.
    assert!(c.timeline.hits.windows(2).all(|w| w[0].frame <= w[1].frame));
}

/// A character without measured frames is refused, never guessed.
#[test]
fn missing_frames_are_reported() {
    let t = team(&["Skirk", "Vodyanitsa"]);
    let p = parse("Vodyanitsa E > Skirk tE N5", &names()).unwrap();
    assert!(matches!(
        compile(&t, &p, Options::default()),
        Err(CompileError::NoFrames { .. })
    ));
}

/// Notation → timeline → damage matrix, for a synthetic account.
#[test]
fn notation_to_damage_matrix() {
    use miga_engine::combat::Assumptions;
    use miga_engine::damage::Enemy;
    use miga_engine::team::Member;
    let ks = ["Skirk", "Furina", "Escoffier"];
    let cs: Vec<String> = ks
        .iter()
        .map(|k| format!(r#"{{"key":"{k}","level":90,"constellation":0,"ascension":6,"talent":{{"auto":9,"skill":9,"burst":9}}}}"#))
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
    let p = parse(
        "Escoffier E N1 > Furina E D Q > Escoffier Q > Skirk tE N5Q N5D N5C N5",
        &names(),
    )
    .unwrap();
    let c = compile(
        &team(&ks),
        &p,
        Options {
            duration: Some(21.0 * 60.0),
            ..Options::default()
        },
    )
    .unwrap();
    let m = miga_engine::timeline::evaluate(
        miga_gamedata::embedded(),
        &ms,
        Enemy::default(),
        Assumptions::default(),
        &c.timeline,
    );
    assert!(m.missing.is_empty(), "{:?}", m.missing);
    assert_eq!(m.rows.len(), c.timeline.hits.len());
    assert!(m.dps > 0.0);
    assert!(
        m.per_character.values().all(|v| *v > 0.0),
        "{:?}",
        m.per_character
    );
}
