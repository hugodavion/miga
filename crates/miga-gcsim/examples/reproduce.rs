//! Phase 1 exit criterion: published KQM Sim Database configurations, run unchanged
//! by M.I.G.A. with the pinned gcsim, must give their published DPS.
//!
//! cargo run -p miga-gcsim --example reproduce -- <gcsim.exe> <entries.json> <workdir> [n]
//! (entries.json: an answer of https://db.kqm.gg/api/db?q=…)

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let gcsim = std::path::Path::new(&a[1]);
    let entries = miga_gcsim::kqm::parse_entries(&std::fs::read_to_string(&a[2]).unwrap()).unwrap();
    let n: usize = a.get(4).and_then(|x| x.parse().ok()).unwrap_or(3);
    let mut ok = 0;
    for (i, e) in entries.iter().take(n).enumerate() {
        let dir = std::path::Path::new(&a[3]).join(format!("e{i}"));
        match miga_gcsim::run::run(gcsim, &e.config, &dir) {
            Ok(r) => {
                let per_target = r.dps.mean / e.target_count.max(1) as f64;
                let diff = (per_target - e.published_dps) / e.published_dps * 100.0;
                let within = (per_target - e.published_dps).abs()
                    <= 3.0 * r.dps.sd.max(1.0) / e.target_count.max(1) as f64;
                if within {
                    ok += 1;
                }
                println!(
                    "{} | {} | published {:.0} | ours {:.0} ± {:.0} | {:+.2} % | {}",
                    e.team.join("/"),
                    e.id,
                    e.published_dps,
                    per_target,
                    r.dps.sd,
                    diff,
                    if within {
                        "OK (within 3 sd)"
                    } else {
                        "DIFFERENT"
                    }
                );
            }
            Err(err) => println!("{} | {} | error {err:?}", e.team.join("/"), e.id),
        }
    }
    println!("{ok}/{n} reproduced");
}
