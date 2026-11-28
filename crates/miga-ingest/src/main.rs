//! Development tool: regenerates `gamedata/gamedata.json` from a pinned Genshin
//! Optimizer commit (MIT).
//!
//! Usage (from the repository root):
//!   cargo run -p miga-ingest -- --commit <sha> --game-version 7.2 [--bootstrap-released]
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
    ingest_texts(&commit, &data, &out_dir.join("texts"));
    println!(
        "wrote {} ({} characters, {} weapons, {} sets)",
        data_path.display(),
        data.characters.len(),
        data.weapons.len(),
        data.artifact_sets.len()
    );
}

/// Fetches `paths` with a few worker threads; `None` for files missing upstream.
fn fetch_many(commit: &str, paths: Vec<String>) -> Vec<(String, Option<Value>)> {
    let jobs = std::sync::Mutex::new(paths.into_iter().enumerate().collect::<Vec<_>>());
    let results = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                loop {
                    let Some((i, path)) = jobs.lock().unwrap().pop() else {
                        break;
                    };
                    let url = format!("https://raw.githubusercontent.com/{REPO}/{commit}/{path}");
                    let v = ureq::get(&url)
                        .call()
                        .ok()
                        .and_then(|mut r| r.body_mut().read_to_string().ok())
                        .and_then(|b| serde_json::from_str::<Value>(&b).ok());
                    results.lock().unwrap().push((i, path, v));
                }
            });
        }
    });
    let mut r = results.into_inner().unwrap();
    r.sort_by_key(|x| x.0);
    r.into_iter().map(|(_, p, v)| (p, v)).collect()
}

/// Generates `gamedata/texts/{en,fr}.json` for every shipped character, weapon and set.
fn ingest_texts(commit: &str, data: &miga_gamedata::GameData, dir: &Path) {
    use miga_gamedata::texts::{self, Texts};
    std::fs::create_dir_all(dir).unwrap();
    for lang in ["en", "fr"] {
        let base = format!("libs/gi/dm-localization/assets/locales/{lang}");
        // Traveler texts are per element; the female file is used (texts are identical
        // apart from the name).
        let char_file = |k: &str| {
            if k.starts_with("Traveler") {
                format!("{base}/char_{k}F_gen.json")
            } else {
                format!("{base}/char_{k}_gen.json")
            }
        };
        let mut paths = Vec::new();
        paths.extend(data.characters.keys().map(|k| char_file(k)));
        paths.extend(
            data.weapons
                .keys()
                .map(|k| format!("{base}/weapon_{k}_gen.json")),
        );
        paths.extend(
            data.artifact_sets
                .keys()
                .map(|k| format!("{base}/artifact_{k}_gen.json")),
        );
        eprintln!("fetch {} {lang} text files", paths.len());
        let fetched: std::collections::HashMap<String, Option<Value>> =
            fetch_many(commit, paths).into_iter().collect();

        let mut out = Texts {
            lang: lang.into(),
            ..Default::default()
        };
        let mut missing = Vec::new();
        for k in data.characters.keys() {
            match fetched.get(&char_file(k)).cloned().flatten() {
                Some(v) => {
                    out.characters.insert(k.clone(), texts::character_text(&v));
                }
                None => missing.push(format!("character {k}")),
            }
        }
        for k in data.weapons.keys() {
            match fetched
                .get(&format!("{base}/weapon_{k}_gen.json"))
                .cloned()
                .flatten()
            {
                Some(v) => {
                    out.weapons.insert(k.clone(), texts::weapon_text(&v));
                }
                None => missing.push(format!("weapon {k}")),
            }
        }
        for k in data.artifact_sets.keys() {
            match fetched
                .get(&format!("{base}/artifact_{k}_gen.json"))
                .cloned()
                .flatten()
            {
                Some(v) => {
                    out.artifact_sets.insert(k.clone(), texts::set_text(&v));
                }
                None => missing.push(format!("artifact set {k}")),
            }
        }
        let path = dir.join(format!("{lang}.json"));
        std::fs::write(&path, serde_json::to_string(&out).unwrap()).unwrap();
        println!("wrote {} (missing texts: {:?})", path.display(), missing);
    }
}
