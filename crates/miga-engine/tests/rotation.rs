use miga_account::import_good_str;
use miga_engine::combat::Assumptions;
use miga_engine::damage::Enemy;
use miga_engine::rotation::{Rotation, RotationKind, Step, evaluate, sourced_rotations};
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
                character: "Bennett".into(),
                hit: "skill_press".into(),
                count: 2.0,
                note: None,
            },
            Step {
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
