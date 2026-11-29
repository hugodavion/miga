use miga_account::import_good_str;
use miga_engine::combat::Assumptions;
use miga_engine::damage::Enemy;
use miga_engine::team::{Member, evaluate as team_eval};
use miga_engine::timeline::{TimedHit, Timeline, TriggerBuff, Window, evaluate};
use miga_gamedata::embedded;

fn account(chars: &[&str]) -> miga_account::Account {
    let cs: Vec<String> = chars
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
    import_good_str(&json).unwrap().account
}

fn members(acc: &miga_account::Account) -> Vec<Member<'_>> {
    acc.characters
        .iter()
        .map(|c| Member {
            ch: c,
            weapon: None,
            artifacts: vec![],
            reaction: None,
        })
        .collect()
}

fn hit(frame: f64, c: &str, h: &str) -> TimedHit {
    TimedHit {
        frame,
        character: c.into(),
        hit: h.into(),
        factor: None,
        app: None,
    }
}

/// Without windows, each instance is the plain team hit (same formulas).
#[test]
fn no_window_equals_team_hits() {
    let acc = account(&["Bennett", "Xiangling"]);
    let ms = members(&acc);
    let a = Assumptions::default();
    let r = team_eval(embedded(), &ms, Enemy::default(), a);
    let tl = Timeline {
        duration_frames: 600.0,
        hits: vec![
            hit(10.0, "Bennett", "skill_press"),
            hit(20.0, "Xiangling", "skill"),
        ],
        ..Default::default()
    };
    let m = evaluate(embedded(), &ms, Enemy::default(), a, &tl);
    let want: f64 = [("Bennett", "skill_press"), ("Xiangling", "skill")]
        .iter()
        .map(|(c, h)| {
            r.members
                .iter()
                .find(|m| m.key == *c)
                .unwrap()
                .hits
                .iter()
                .find(|x| x.id == *h)
                .unwrap()
                .average
        })
        .sum();
    assert!((m.total - want).abs() < 1e-9);
    assert!((m.dps - want / 10.0).abs() < 1e-9);
    assert_eq!(m.rows.len(), 2);
}

/// A declared condition applies inside its window and is off outside it.
#[test]
fn window_covers_only_its_hits() {
    let acc = account(&["Furina", "Bennett"]);
    let ms = members(&acc);
    let a = Assumptions::default();
    let tl = Timeline {
        duration_frames: 1200.0,
        hits: vec![
            hit(100.0, "Bennett", "skill_press"),
            hit(900.0, "Bennett", "skill_press"),
        ],
        windows: vec![Window {
            owner: "Furina".into(),
            cond: "burstFanfare".into(),
            start: 0.0,
            end: 600.0,
            value: 300.0,
            assumed: false,
            active_only: false,
        }],
        ..Default::default()
    };
    let m = evaluate(embedded(), &ms, Enemy::default(), a, &tl);
    let (inside, outside) = (m.rows[0].damage, m.rows[1].damage);
    assert!(inside > outside * 1.2, "{inside} vs {outside}");
    // Outside the window: Fanfare off, i.e. Bennett without Furina's bonus.
    let off = Timeline {
        windows: vec![Window {
            value: 0.0,
            ..tl.windows[0].clone()
        }],
        ..tl.clone()
    };
    let m0 = evaluate(embedded(), &ms, Enemy::default(), a, &off);
    assert!((m0.rows[0].damage - outside).abs() < 1e-9);
    assert_eq!(m.states, 2);
}

/// Trigger-limited buff: 10 Normal Attack instances, at most one per 6 frames.
#[test]
fn trigger_buff_counts_and_icd() {
    let acc = account(&["Skirk"]);
    let ms = members(&acc);
    let a = Assumptions::default();
    // 12 instances 12 frames apart, plus two 3 frames apart (the second is under ICD).
    let mut hits: Vec<TimedHit> = (0..12)
        .map(|i| hit(100.0 + 12.0 * i as f64, "Skirk", "skill_0"))
        .collect();
    hits.insert(1, hit(103.0, "Skirk", "skill_0"));
    let tl = Timeline {
        duration_frames: 600.0,
        hits,
        trigger_buffs: vec![TriggerBuff {
            owner: "Skirk".into(),
            stat: "normal_dmg_".into(),
            start: 0.0,
            end: 750.0,
            triggers: 10,
            icd_frames: 6.0,
            moves: vec!["normal".into()],
        }],
        ..Default::default()
    };
    let m = evaluate(embedded(), &ms, Enemy::default(), a, &tl);
    let base = m
        .rows
        .iter()
        .map(|r| r.damage)
        .fold(f64::INFINITY, f64::min);
    let buffed: Vec<bool> = m.rows.iter().map(|r| r.damage > base * 1.0001).collect();
    assert_eq!(buffed.iter().filter(|b| **b).count(), 10);
    assert!(!buffed[1], "frame 103 is within the 0.1 s ICD");
    assert!(!buffed[12], "after 10 triggers the buff is gone");
}
