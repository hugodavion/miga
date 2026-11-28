use miga_account::import_good_str;
use miga_engine::stats::final_stats;
use miga_gamedata::{Lang, embedded, embedded_texts};

fn approx(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

/// Bennett 90/6 with Skyward Blade 90/6 R1 and two hand-computable artifacts.
#[test]
fn hand_computed_build() {
    let json = r#"{"format":"GOOD","version":2,"source":"synthetic",
      "characters":[{"key":"Bennett","level":90,"constellation":6,"ascension":6,"talent":{"auto":1,"skill":1,"burst":1}}],
      "weapons":[{"key":"SkywardBlade","level":90,"ascension":6,"refinement":1,"location":"Bennett","lock":true}],
      "artifacts":[
        {"setKey":"NoblesseOblige","slotKey":"sands","level":20,"rarity":5,"mainStatKey":"atk_","location":"Bennett","lock":false,
         "substats":[{"key":"critRate_","value":3.9},{"key":"atk","value":19}]},
        {"setKey":"NoblesseOblige","slotKey":"flower","level":20,"rarity":5,"mainStatKey":"hp","location":"Bennett","lock":false,
         "substats":[{"key":"enerRech_","value":6.5}]}]}"#;
    let acc = import_good_str(json).unwrap().account;
    let ch = acc.character("Bennett").unwrap();
    let w = acc.weapon_of("Bennett").map(|(_, w)| w);
    let arts: Vec<_> = acc.artifacts_of("Bennett").map(|(_, a)| a).collect();
    let s = final_stats(embedded(), ch, w, &arts);
    assert!(s.gaps.is_empty(), "{:?}", s.gaps);

    // Base ATK = 191.16 (Bennett) + 608.07 (Skyward Blade).
    assert!(approx(s.base_atk, 799.23, 0.01), "{}", s.base_atk);
    // ATK = base × (1 + 46.6 %) + 311 is not here: flower gives HP; flat ATK = 19.
    assert!(approx(s.totals["atk"], s.base_atk * 1.466 + 19.0, 1e-9));
    // HP = 12397.40 + 4780 (5★ +20 flower).
    assert!(
        approx(s.totals["hp"], 12397.40 + 4780.0, 0.01),
        "{}",
        s.totals["hp"]
    );
    // CRIT Rate = 5 % + 4 % (Skyward Blade R1 passive) + 3.9 %.
    assert!(approx(s.totals["critRate_"], 0.129, 1e-9));
    // ER = 100 % + 26.67 % (ascension) + 55.13 % (weapon sub) + 6.5 %.
    assert!(approx(
        s.totals["enerRech_"],
        1.0 + 0.2667 + 0.55128 + 0.065,
        1e-4
    ));
    // Noblesse Oblige 2pc: Elemental Burst DMG +20 %.
    assert!(approx(s.totals["burst_dmg_"], 0.2, 1e-9));
}

/// Every set bonus value must appear in the localized effect text it was taken from.
#[test]
fn set_bonus_table_matches_game_text() {
    #[derive(serde::Deserialize)]
    struct E {
        set: String,
        pieces: u8,
        value: f64,
        #[serde(rename = "evidenceEn")]
        evidence: String,
    }
    #[derive(serde::Deserialize)]
    struct F {
        entries: Vec<E>,
    }
    let f: F =
        serde_json::from_str(include_str!("../../../gamedata/manual/set_bonuses.json")).unwrap();
    let texts = embedded_texts(Lang::En);
    for e in f.entries {
        let text = texts.artifact_sets[&e.set].effects[&e.pieces.to_string()].clone();
        let plain = text.replace(|c: char| c == '<' || c == '>', " ");
        assert!(
            text.contains(&e.evidence) || plain.contains(&e.evidence) || strip(&text) == e.evidence,
            "{}: {}",
            e.set,
            e.evidence
        );
        let n = if e.value < 1.0 {
            format!("{}%", (e.value * 100.0).round())
        } else {
            format!("{}", e.value)
        };
        let n = n.replace("1000", "1,000");
        assert!(
            strip(&text).contains(&n),
            "{}: value {n} not in text",
            e.set
        );
    }
}

fn strip(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

/// Real account (local only): every equipped character computes without data gaps.
#[test]
fn private_real_account_if_present() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/private");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        if e.path().extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        let acc = import_good_str(&std::fs::read_to_string(e.path()).unwrap())
            .unwrap()
            .account;
        for ch in &acc.characters {
            if embedded().character(&ch.key).is_none() {
                continue;
            }
            let w = acc.weapon_of(&ch.key).map(|(_, w)| w);
            let arts: Vec<_> = acc.artifacts_of(&ch.key).map(|(_, a)| a).collect();
            let s = final_stats(embedded(), ch, w, &arts);
            assert!(s.gaps.is_empty(), "{}: {:?}", ch.key, s.gaps);
            assert!(s.totals["atk"] > 0.0 && s.totals["hp"] > 0.0);
        }
    }
}
