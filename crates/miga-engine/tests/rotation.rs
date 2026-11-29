use miga_account::import_good_str;
use miga_engine::combat::Assumptions;
use miga_engine::damage::Enemy;
use miga_engine::rotation::{
    Rotation, RotationKind, Step, evaluate, sourced_rotations, summon_count, summons,
};
use miga_engine::team::{Member, evaluate as team_eval};
use miga_gamedata::embedded;

fn team() -> miga_account::Account {
    let json = r#"{"format":"GOOD","version":2,"source":"synthetic",
      "characters":[{"key":"Bennett","level":90,"constellation":0,"ascension":6,"talent":{"auto":1,"skill":1,"burst":1}},
                    {"key":"Xiangling","level":90,"constellation":0,"ascension":6,"talent":{"auto":1,"skill":1,"burst":1}}],
      "weapons":[{"key":"SkywardBlade","level":90,"ascension":6,"refinement":1,"location":"Bennett","lock":true},
                 {"key":"TheCatch","level":90,"ascension":6,"refinement":5,"location":"Xiangling","lock":true}],
      "artifacts":[]}"#;
    import_good_str(json).unwrap().account
}

#[test]
fn rotation_damage_is_the_weighted_sum_of_hits() {
    let acc = team();
    let m: Vec<Member> = acc
        .characters
        .iter()
        .map(|c| Member {
            ch: c,
            weapon: acc.weapon_of(&c.key).map(|(_, w)| w),
            artifacts: vec![],
            reaction: None,
        })
        .collect();
    let r = team_eval(embedded(), &m, Enemy::default(), Assumptions::default());
    let rot = Rotation {
        kind: RotationKind::Custom,
        duration: 10.0,
        steps: vec![
            Step {
                limited: false,
                factor: None,
                from: None,
                casts: None,
                character: "Bennett".into(),
                hit: "skill_press".into(),
                count: 2.0,
                note: None,
            },
            Step {
                limited: false,
                factor: None,
                from: None,
                casts: None,
                character: "Bennett".into(),
                hit: "does_not_exist".into(),
                count: 1.0,
                note: None,
            },
        ],
        source: None,
        not_counted: vec![],
    };
    let out = evaluate(&r, &rot);
    let press = r.members[0]
        .hits
        .iter()
        .find(|h| h.id == "skill_press")
        .unwrap()
        .average;
    assert!((out.total - 2.0 * press).abs() < 1e-9);
    assert!((out.dps - 0.2 * press).abs() < 1e-9);
    assert_eq!(out.missing.len(), 1);
}

/// Every shipped rotation names its source (title, link, date).
#[test]
fn shipped_rotations_are_sourced() {
    for s in sourced_rotations() {
        assert_eq!(s.rotation.kind, RotationKind::Sourced);
        let src = s.rotation.source.as_ref().expect("source");
        assert!(
            !src.title.is_empty()
                && src
                    .url
                    .as_deref()
                    .is_some_and(|u| u.starts_with("https://"))
                && src.date.is_some()
        );
        assert!(s.rotation.duration > 0.0);
        assert!(!src.notation.is_empty(), "published notation is kept");
        // Every step points to an existing hit of a team member.
        for st in &s.rotation.steps {
            assert!(s.team.contains(&st.character), "{}", st.character);
            let kit = miga_engine::damage::kits().get(&st.character).unwrap();
            assert!(
                kit.hits.iter().any(|h| h.id == st.hit),
                "{} {}",
                st.character,
                st.hit
            );
        }
    }
}

/// Every trigger-limited buff quotes the game text that sets its limit.
#[test]
fn limited_buffs_are_sourced() {
    let v: serde_json::Value =
        serde_json::from_str(include_str!("../../../gamedata/manual/limited_buffs.json")).unwrap();
    let texts = miga_gamedata::embedded_texts(miga_gamedata::Lang::En);
    for b in v["buffs"].as_array().unwrap() {
        let c = &texts.characters[b["character"].as_str().unwrap()];
        let all: String = c
            .talents
            .values()
            .flat_map(|t| t.lines.clone())
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            all.contains(b["evidenceEn"].as_str().unwrap()),
            "{}",
            b["character"]
        );
    }
}

fn mechanics() -> serde_json::Value {
    serde_json::from_str(include_str!("../../../gamedata/manual/mechanics.json")).unwrap()
}

/// Summon steps of shipped rotations count exactly what the engine computes from the
/// sourced timings, and explain themselves.
#[test]
fn off_field_counts_follow_sourced_mechanics() {
    let m = mechanics();
    let rots: serde_json::Value =
        serde_json::from_str(include_str!("../../../gamedata/rotations.json")).unwrap();
    let mut checked = 0;
    for r in rots["rotations"].as_array().unwrap() {
        let dur = r["rotation"]["duration"].as_f64().unwrap();
        for s in r["rotation"]["steps"].as_array().unwrap() {
            let Some(from) = s["from"].as_str() else {
                continue;
            };
            let hit = s["hit"].as_str().unwrap();
            let casts = s["casts"].as_f64().unwrap_or(1.0);
            // Shipped rotations assume C0 unless the source says otherwise.
            let want = summon_count(from, hit, dur, casts, 0).expect(from);
            assert_eq!(s["count"].as_f64().unwrap(), want, "{from} {hit}");
            assert!(
                s["note"].is_object(),
                "{from}: a counted step explains itself"
            );
            if let Some(f) = s["factor"].as_f64() {
                // Only the game's own multipliers (Salon Members: 110–140 %).
                let table = m["rules"]["Furina.salonHpConsumption"]["multipliers"]
                    .as_array()
                    .unwrap();
                assert!(table.iter().any(|x| x.as_f64() == Some(f)), "{from}: {f}");
            }
            checked += 1;
        }
    }
    assert!(checked >= 5);
}

/// Hand-checked counts from the cited gcsim timings (one full cast, no recast).
#[test]
fn summon_hit_counts() {
    let full = |k: &str, h: &str, c: u32| summon_count(k, h, 60.0, 1.0, c).unwrap();
    assert_eq!(full("Xiangling.guoba", "skill", 0), 4.0);
    assert_eq!(full("Xiangling.pyronado", "burst_dmgNado", 0), 9.0);
    assert_eq!(full("Xiangling.pyronado", "burst_dmgNado", 4), 12.0);
    assert_eq!(full("Fischl.ozSkill", "skill_oz", 0), 10.0);
    assert_eq!(full("Fischl.ozSkill", "skill_oz", 6), 12.0);
    assert_eq!(full("SangonomiyaKokomi.kurage", "skill", 0), 7.0);
    assert_eq!(full("KukiShinobu.ring", "ringDmg", 0), 8.0);
    assert_eq!(full("KukiShinobu.ring", "ringDmg", 2), 10.0);
    assert_eq!(full("Lynette.bogglecat", "burst_box", 0), 11.0);
    assert_eq!(full("Lauma.frostgrove", "skill_frostgroveDmg", 0), 8.0);
    assert_eq!(full("Ineffa.birgitta", "skill_birgittaDmg", 0), 10.0);
    assert_eq!(full("Chiori.tamoto", "turretDmg", 0), 5.0);
    assert_eq!(full("Escoffier.coldStorage", "parfaitDmg", 0), 21.0);
    // A recast cuts a replaced summon: Escoffier recast every 21 s → 19 parfaits.
    assert_eq!(
        summon_count("Escoffier.coldStorage", "parfaitDmg", 21.0, 1.0, 0),
        Some(19.0)
    );
    // Two casts in a 10 s rotation: each Oz lives 5 s (first tick 82, every 59 → 4).
    assert_eq!(
        summon_count("Fischl.ozSkill", "skill_oz", 10.0, 2.0, 0),
        Some(8.0)
    );
    // A summon not replaced keeps all its hits even in a short rotation.
    assert_eq!(
        summon_count("Xiangling.pyronado", "burst_dmgNado", 5.0, 1.0, 0),
        Some(9.0)
    );
}

/// Every summon points to existing hits of its character, names a known source and
/// has official names in both languages.
#[test]
fn summons_are_sourced_and_exist() {
    let m = mechanics();
    for (key, s) in summons() {
        assert!(key.starts_with(&format!("{}.", s.character)), "{key}");
        assert!(m["sources"][&s.source].is_object(), "{key}");
        assert!(!s.file.is_empty() && !s.name.fr.is_empty() && !s.name.en.is_empty());
        assert!(s.cast == "skill" || s.cast == "burst", "{key}");
        let kit = miga_engine::damage::kits().get(&s.character).expect(key);
        for h in s.hits.keys() {
            assert!(kit.hits.iter().any(|x| &x.id == h), "{key}: {h}");
        }
    }
}

/// Steps marked `limited` add up to the number of triggers the game allows.
#[test]
fn limited_steps_use_exactly_the_allowed_triggers() {
    let m = mechanics();
    let triggers = m["rules"]["Skirk.havocExtinction"]["triggers"]
        .as_f64()
        .unwrap();
    for s in sourced_rotations() {
        let lim: f64 = s
            .rotation
            .steps
            .iter()
            .filter(|st| st.limited)
            .map(|st| {
                let kit = miga_engine::damage::kits().get(&st.character).unwrap();
                let h = kit.hits.iter().find(|h| h.id == st.hit).unwrap();
                st.count * h.multi as f64
            })
            .sum();
        if lim > 0.0 {
            assert_eq!(lim, triggers);
        }
    }
}

/// Game-text evidence quoted in mechanics.json exists in the game text.
#[test]
fn mechanics_evidence_is_game_text() {
    let m = mechanics();
    let texts = miga_gamedata::embedded_texts(miga_gamedata::Lang::En);
    let all = m["summons"]
        .as_object()
        .unwrap()
        .iter()
        .chain(m["rules"].as_object().unwrap().iter());
    for (key, mech) in all {
        for field in ["evidenceEn", "triggersEvidenceEn", "triggerIcdEvidenceEn"] {
            let Some(q) = mech[field].as_str() else {
                continue;
            };
            let ch = key.split('.').next().unwrap();
            let all: String = texts.characters[ch]
                .talents
                .values()
                .flat_map(|t| t.lines.clone())
                .collect::<Vec<_>>()
                .join(" ");
            assert!(all.contains(q), "{key}.{field}");
        }
    }
}

/// Skirk's Havoc: Extinction bonus is applied only through `limited_hits`, with a
/// single Void Rift state (3 absorbed), not the sum of all states.
#[test]
fn skirk_extinction_is_one_state_and_only_on_limited_hits() {
    let json = r#"{"format":"GOOD","version":2,"source":"synthetic",
      "characters":[{"key":"Skirk","level":90,"constellation":0,"ascension":6,"talent":{"auto":1,"skill":1,"burst":1}}],
      "weapons":[],"artifacts":[]}"#;
    let acc = import_good_str(json).unwrap().account;
    let m = vec![Member {
        ch: &acc.characters[0],
        weapon: None,
        artifacts: vec![],
        reaction: None,
    }];
    let r = team_eval(embedded(), &m, Enemy::default(), Assumptions::default());
    let me = &r.members[0];
    let base = me.hits.iter().find(|h| h.id == "skill_0").unwrap().average;
    let lim = me
        .limited_hits
        .iter()
        .find(|h| h.id == "skill_0")
        .unwrap()
        .average;
    let gd = embedded();
    let sk = &gd.character("Skirk").unwrap().skill_params["burst"];
    let three = sk[6][0].as_f64().unwrap();
    let st = |k: &str| me.stats.totals.get(k).copied().unwrap_or(0.0);
    let own_dmg = st("normal_dmg_") + st("all_dmg_") + st("cryo_dmg_");
    let want = (1.0 + own_dmg + three) / (1.0 + own_dmg);
    assert!((lim / base - want).abs() < 1e-9, "{} vs {want}", lim / base);
}
