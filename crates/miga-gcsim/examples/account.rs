//! Published configurations with the account's builds for the characters it owns.
//! cargo run -p miga-gcsim --example account -- <gcsim.exe> <GOOD json> <entries.json> <workdir>

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let gcsim = std::path::Path::new(&a[1]);
    let acc = miga_account::import_good_str(&std::fs::read_to_string(&a[2]).unwrap())
        .unwrap()
        .account;
    let entries = miga_gcsim::kqm::parse_entries(&std::fs::read_to_string(&a[3]).unwrap()).unwrap();
    let owned: std::collections::BTreeMap<String, String> = acc
        .characters
        .iter()
        .map(|c| (miga_gcsim::char_key(&c.key), c.key.clone()))
        .collect();
    for (i, e) in entries.iter().enumerate() {
        let mine: Vec<String> = e
            .team
            .iter()
            .filter_map(|k| owned.get(k).cloned())
            .collect();
        let cfg = match miga_gcsim::with_account_builds(miga_gamedata::embedded(), &acc, e, &mine) {
            Ok(c) => c,
            Err(p) => {
                println!("{} | not simulable: {p:?}", e.team.join("/"));
                continue;
            }
        };
        let dir = std::path::Path::new(&a[4]).join(format!("a{i}"));
        match miga_gcsim::run::run(gcsim, &cfg, &dir) {
            Ok(r) => println!(
                "{} | yours: {} of 4 | published {:.0} | with your builds {:.0} ± {:.0} ({:+.0} %)",
                e.team.join("/"),
                mine.len(),
                e.published_dps,
                r.dps.mean,
                r.dps.sd,
                (r.dps.mean / e.published_dps - 1.0) * 100.0
            ),
            Err(err) => println!("{} | error {err:?}", e.team.join("/")),
        }
    }
}
