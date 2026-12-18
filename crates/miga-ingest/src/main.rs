//! Development tool: regenerates `gamedata/gamedata.json` from a pinned Genshin
//! Optimizer commit (MIT).
//!
//! Usage (from the repository root):
//!   cargo run -p miga-ingest -- --commit <sha> --game-version 7.2 [--bootstrap-released] [--only-if-changed]
//!
//! With `--only-if-changed`, nothing is written when the data read at `<sha>` equals
//! the data already in `gamedata/gamedata.json` (only the upstream commit and the date
//! differ): the scheduled update uses it to open a pull request only for real changes.
//!
//! Without `--bootstrap-released`, only keys listed in `gamedata/released.json` are
//! kept; anything new upstream is held back and printed for manual review.

use miga_gamedata::ingest::{self, GoSource, NameTables};
use miga_gamedata::{Meta, SCHEMA_VERSION, SourceInfo};
use serde_json::Value;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const REPO: &str = "frzyc/genshin-optimizer";

fn fetch(commit: &str, path: &str) -> Value {
    let url = format!("https://raw.githubusercontent.com/{REPO}/{commit}/{path}");
    eprintln!("fetch {path}");
    let body = ureq::get(&url)
        .call()
        .unwrap_or_else(|e| panic!("GET {url}: {e}"))
        .body_mut()
        .read_to_string()
        .unwrap_or_else(|e| panic!("read {url}: {e}"));
    serde_json::from_str(&body).unwrap_or_else(|e| panic!("parse {url}: {e}"))
}

fn commit_date(commit: &str) -> String {
    let url = format!("https://api.github.com/repos/{REPO}/commits/{commit}");
    let body = ureq::get(&url)
        .header("User-Agent", "miga-ingest")
        .call()
        .and_then(|mut r| r.body_mut().read_to_string())
        .unwrap_or_default();
    serde_json::from_str::<Value>(&body)
        .ok()
        .and_then(|v| {
            v.pointer("/commit/committer/date")?
                .as_str()
                .map(str::to_string)
        })
        .unwrap_or_else(|| "UNKNOWN".into())
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let commit =
        arg(&args, "--commit").expect("--commit <sha> is required (pin the upstream version)");
    let game_version = arg(&args, "--game-version").expect("--game-version is required");
    let bootstrap = args.iter().any(|a| a == "--bootstrap-released");
    let only_if_changed = args.iter().any(|a| a == "--only-if-changed");

    let out_dir = Path::new("gamedata");
    let released_path = out_dir.join("released.json");
    let data_path = out_dir.join("gamedata.json");

    let loc = "libs/gi/dm-localization/assets/locales";
    let all_stat = fetch(&commit, "libs/gi/stats/src/allStat_gen.json");
    let tables: Vec<Value> = ["en", "fr"]
        .iter()
        .flat_map(|l| {
            ["charNames", "weaponNames", "artifactNames"]
                .map(|t| fetch(&commit, &format!("{loc}/{l}/{t}_gen.json")))
        })
        .collect();
    let src = GoSource {
        all_stat: &all_stat,
        names_en: NameTables {
            characters: &tables[0],
            weapons: &tables[1],
            artifacts: &tables[2],
        },
        names_fr: NameTables {
            characters: &tables[3],
            weapons: &tables[4],
            artifacts: &tables[5],
        },
    };

    let released = if bootstrap {
        None
    } else {
        let text = std::fs::read_to_string(&released_path).expect(
            "gamedata/released.json missing (use --bootstrap-released once, then review it)",
        );
        Some(serde_json::from_str(&text).expect("released.json is valid"))
    };

    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let meta = Meta {
        schema_version: SCHEMA_VERSION,
        game_version,
        source: SourceInfo {
            name: "Genshin Optimizer".into(),
            repository: format!("https://github.com/{REPO}"),
            commit: commit.clone(),
            commit_date: commit_date(&commit),
            license: "MIT".into(),
        },
        ingested_at: format!("unix:{secs}"),
    };

    let (data, report) =
        ingest::from_genshin_optimizer(&src, released.as_ref(), meta).expect("transform");

    if let Ok(old) = std::fs::read_to_string(&data_path).map(|t| miga_gamedata::parse(&t)) {
        match old {
            Ok(old) => {
                if only_if_changed && !bootstrap && ingest::same_content(&old, &data) {
                    println!("unchanged: nothing written");
                    println!("report: {}", serde_json::to_string_pretty(&report).unwrap());
                    return;
                }
                let d = ingest::diff(&old, &data);
                println!(
                    "diff vs previous: {}",
                    serde_json::to_string_pretty(&d).unwrap()
                );
            }
            Err(e) => println!("previous data unreadable ({e}), no diff"),
        }
    }

    if bootstrap {
        let seed = ingest::released_seed(
            &data,
            "Seeded from upstream; every key must be confirmed as released in the live game before shipping.",
        );
        std::fs::write(
            &released_path,
            serde_json::to_string_pretty(&seed).unwrap() + "\n",
        )
        .unwrap();
        println!("wrote {}", released_path.display());
    }
    std::fs::write(&data_path, serde_json::to_string(&data).unwrap()).unwrap();
    println!("report: {}", serde_json::to_string_pretty(&report).unwrap());
    println!(
        "wrote {} ({} characters, {} weapons, {} sets)",
        data_path.display(),
        data.characters.len(),
        data.weapons.len(),
        data.artifact_sets.len()
    );
}
