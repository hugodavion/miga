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

/// Every window rule quotes the game text it comes from, and a typed duration
/// appears in that quote ("12s", "12.5s").
#[test]
fn window_rules_are_quoted_from_the_game() {
    let v: serde_json::Value =
        serde_json::from_str(include_str!("../../../gamedata/windows.json")).unwrap();
    let texts = miga_gamedata::embedded_texts(miga_gamedata::Lang::En);
    let all_of = |ch: &str| -> String {
        texts.characters[ch]
            .talents
            .values()
            .flat_map(|t| t.lines.clone())
            .collect::<Vec<_>>()
            .join(" ")
            .replace('\n', " ")
    };
    let clean = |s: &str| {
        let mut out = String::new();
        let mut tag = false;
        for c in s.chars() {
            match c {
                '<' => tag = true,
                '>' => tag = false,
                _ if !tag => out.push(c),
                _ => {}
            }
        }
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    for (key, r) in v["rules"].as_object().unwrap() {
        let q = r["evidenceEn"].as_str().expect(key);
        let text = clean(&all_of(r["owner"].as_str().unwrap()));
        assert!(text.contains(q), "{key}: quote not in game text");
        let d = r["durationS"].as_f64().expect(key);
        // A duration is either quoted ("12s" in the sentence) or read from a named
        // talent table, which the builder records.
        if r["durationSource"].is_null() {
            assert!(q.contains(&format!("{d}s")), "{key}: {d}s not in quote");
        }
        if r["delayS"].is_number() {
            assert!(r["delaySource"].is_string(), "{key}: delay source");
        }
    }
    for (key, t) in v["triggerBuffs"].as_object().unwrap() {
        let text = clean(&all_of(t["owner"].as_str().unwrap()));
        for f in ["durationEvidenceEn", "triggersEvidenceEn", "icdEvidenceEn"] {
            assert!(text.contains(t[f].as_str().unwrap()), "{key}.{f}");
        }
        let d = t["durationS"].as_f64().unwrap();
        assert!(
            t["durationEvidenceEn"]
                .as_str()
                .unwrap()
                .contains(&format!("{d}s"))
        );
    }
}

/// Windows come from casts and hits of any team: Escoffier's RES shred follows her
/// Skill/Burst hits (Frosty Parfaits included); Skirk's 10-hit bonus starts with
/// Havoc: Extinction in Seven-Phase Flash; Fanfare only lasts Furina's Burst.
#[test]
fn rules_produce_windows_from_the_timeline() {
    let t = team(&["Skirk", "Furina", "Escoffier"]);
    let p = parse(
        "Escoffier E N1 > Furina E D Q > Escoffier Q > Skirk tE N5Q N5D N5C N5",
        &names(),
    )
    .unwrap();
    let c = compile(
        &t,
        &p,
        Options {
            duration: Some(1260.0),
            ..Options::default()
        },
    )
    .unwrap();
    let w = |cond: &str| c.timeline.windows.iter().filter(|x| x.cond == cond).count();
    assert!(w("a4SkillBurstHit") > 15, "one per Skill/Burst hit");
    assert_eq!(w("burstFanfare"), 1);
    assert_eq!(c.timeline.trigger_buffs.len(), 1);
    let tb = &c.timeline.trigger_buffs[0];
    assert_eq!((tb.triggers, tb.end - tb.start), (10, 750.0));
    // Fanfare window = Burst duration from the talent table (18 s).
    let fan = c
        .timeline
        .windows
        .iter()
        .find(|x| x.cond == "burstFanfare")
        .unwrap();
    assert_eq!(fan.end - fan.start, 18.0 * 60.0);
    assert!(c.unresolved_rules.is_empty(), "{:?}", c.unresolved_rules);
}

/// Bennett's field buffs only the character standing in it (the active one), and a
/// ruled condition whose trigger never happens is off (Shenhe's Hold bonus).
#[test]
fn active_only_and_declared_conditions() {
    let t = team(&["Bennett", "Xiangling", "Shenhe"]);
    let mut n = names();
    n.insert("shenhe".into(), "Shenhe".into());
    let p = parse("Bennett Q > Xiangling N1 > Shenhe E", &n).unwrap();
    let c = compile(
        &t,
        &p,
        Options {
            duration: Some(600.0),
            ..Options::default()
        },
    )
    .unwrap();
    let field = c
        .timeline
        .windows
        .iter()
        .find(|w| w.cond == "activeInArea")
        .unwrap();
    assert!(field.active_only);
    assert!(
        c.timeline
            .declared
            .contains(&("Shenhe".to_string(), "asc4Hold".to_string()))
    );
    assert!(!c.timeline.windows.iter().any(|w| w.cond == "asc4Hold"));
    // Spans: Bennett, then Xiangling, then Shenhe, contiguous.
    let a = &c.timeline.active;
    assert_eq!(
        a.iter().map(|x| x.character.as_str()).collect::<Vec<_>>(),
        ["Bennett", "Xiangling", "Shenhe"]
    );
    assert!(a.windows(2).all(|w| w[0].end == w[1].start));
}

/// Yelan's A4 grows by one stack per second during Exquisite Throw (15 s), up to 14.
#[test]
fn ramp_rule_grows_every_second() {
    let t = team(&["Yelan", "Bennett"]);
    let mut n = names();
    n.insert("yelan".into(), "Yelan".into());
    let p = parse("Yelan Q > Bennett E", &n).unwrap();
    let c = compile(
        &t,
        &p,
        Options {
            duration: Some(1200.0),
            ..Options::default()
        },
    )
    .unwrap();
    let w: Vec<_> = c
        .timeline
        .windows
        .iter()
        .filter(|w| w.cond == "a4Stacks")
        .collect();
    assert_eq!(w.len(), 15);
    assert!(
        w.iter()
            .enumerate()
            .all(|(k, x)| x.value == k as f64 && x.active_only)
    );
    assert_eq!(w[14].end - w[0].start, 15.0 * 60.0);
}

/// Paramita Papilio ends when Hu Tao leaves the field, and her A1 starts at that
/// moment (not 9 s after the cast); her Charged Attack uses the Paramita frames.
#[test]
fn state_ends_on_swap_and_chained_window() {
    let t = team(&["HuTao", "Bennett"]);
    let mut n = names();
    n.insert("hutao".into(), "HuTao".into());
    let p = parse("HuTao E C > Bennett E", &n).unwrap();
    let c = compile(
        &t,
        &p,
        Options {
            duration: Some(1200.0),
            ..Options::default()
        },
    )
    .unwrap();
    let pp = c
        .timeline
        .windows
        .iter()
        .find(|w| w.cond == "GuideToAfterlifeVoyage")
        .unwrap();
    let swap = c.placed.iter().find(|p| p.token == "swap").unwrap().start;
    assert!(pp.end < pp.start + 9.0 * 60.0, "clipped by the swap");
    let a1 = c
        .timeline
        .windows
        .iter()
        .find(|w| w.cond == "FlutterBy")
        .unwrap();
    assert_eq!(a1.start, pp.end);
    assert_eq!(a1.end - a1.start, 8.0 * 60.0);
    assert!(pp.end <= swap + 1.0);
    // Paramita charged attack: one instance at ppChargeHitmark after the C start.
    let cstart = c.placed.iter().find(|p| p.token == "C").unwrap().start;
    assert!(
        c.timeline
            .hits
            .iter()
            .any(|h| h.character == "HuTao" && h.hit == "charged" && h.frame == cstart + 3.0)
    );
}
