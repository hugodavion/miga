//! Why candidate variants are refused: build swap problems vs gcsim errors.
//! cargo run --release -p miga-gcsim --example refusals -- <gcsim.exe> <GOOD json> <app kqm_db.json> <workdir> [sample]

use std::collections::BTreeMap;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let acc = miga_account::import_good_str(&std::fs::read_to_string(&a[2]).unwrap())
        .unwrap()
        .account;
    let cache: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&a[3]).unwrap()).unwrap();
    let entries: Vec<miga_gcsim::kqm::Entry> =
        serde_json::from_value(cache["entries"].clone()).unwrap();
    let sample: usize = a.get(5).and_then(|x| x.parse().ok()).unwrap_or(40);
    let by_key: BTreeMap<String, String> = acc
        .characters
        .iter()
        .map(|c| (miga_gcsim::char_key(&c.key), c.key.clone()))
        .collect();
    let (groups, _) = miga_gcsim::analysis::candidates(&entries, &acc);
    let mut swap_problems: BTreeMap<String, usize> = BTreeMap::new();
    let mut gcsim_errors: BTreeMap<String, usize> = BTreeMap::new();
    let mut ok = 0;
    let mut tried = 0;
    for e in groups.iter().flatten() {
        let mine: Vec<String> = e
            .team
            .iter()
            .filter_map(|k| by_key.get(k).cloned())
            .collect();
        match miga_gcsim::with_account_builds(miga_gamedata::embedded(), &acc, e, &mine) {
            Err(p) => {
                for x in p {
                    let k = format!("{x:?}");
                    let k = k.split(['{', '(']).next().unwrap_or("").to_string()
                        + &format!(" {:?}", x).chars().take(80).collect::<String>();
                    *swap_problems.entry(k).or_default() += 1;
                }
            }
            Ok(cfg) if tried < sample => {
                tried += 1;
                let cfg = miga_gcsim::with_iterations(&miga_gcsim::with_duration(&cfg, 90.0), 5);
                match miga_gcsim::run::run_with_timeout(
                    std::path::Path::new(&a[1]),
                    &cfg,
                    std::path::Path::new(&a[4]),
                    std::time::Duration::from_secs(60),
                ) {
                    Ok(_) => ok += 1,
                    Err(err) => {
                        let s = format!("{err:?}");
                        let line = s
                            .lines()
                            .find(|l| {
                                l.contains("error") || l.contains("bad") || l.contains("invalid")
                            })
                            .unwrap_or(&s)
                            .chars()
                            .take(140)
                            .collect::<String>();
                        *gcsim_errors.entry(line).or_default() += 1;
                    }
                }
            }
            Ok(_) => {}
        }
    }
    println!("swap problems (variants can have several):");
    for (k, n) in &swap_problems {
        println!("  {n:>5}  {k}");
    }
    println!("gcsim on {tried} swapped configs (5 fights): {ok} ok");
    for (k, n) in &gcsim_errors {
        println!("  {n:>5}  {k}");
    }
}
