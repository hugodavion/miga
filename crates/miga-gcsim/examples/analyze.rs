//! Full account analysis on real data (timing and ranking check).
//! cargo run --release -p miga-gcsim --example analyze -- <gcsim.exe> <GOOD json> <app kqm_db.json> <workdir> [workers] [iterations]

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let acc = miga_account::import_good_str(&std::fs::read_to_string(&a[2]).unwrap())
        .unwrap()
        .account;
    let cache: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&a[3]).unwrap()).unwrap();
    let entries: Vec<miga_gcsim::kqm::Entry> =
        serde_json::from_value(cache["entries"].clone()).unwrap();
    let workers: usize = a.get(5).and_then(|x| x.parse().ok()).unwrap_or(4);
    let iterations: u32 = a.get(6).and_then(|x| x.parse().ok()).unwrap_or(100);
    let t = std::time::Instant::now();
    let r = miga_gcsim::analysis::analyze(
        miga_gamedata::embedded(),
        &acc,
        &entries,
        std::path::Path::new(&a[1]),
        std::path::Path::new(&a[4]),
        iterations,
        workers,
        &|d, n| {
            if d % 100 == 0 || d == n {
                eprintln!("{d}/{n}");
            }
        },
    );
    println!(
        "{} variants in {:.0} s ({} refused, {} too long), {} compositions; unequipped: {:?}",
        r.simulated,
        t.elapsed().as_secs_f64(),
        r.failed,
        r.timed_out,
        r.ranked.len(),
        r.unequipped
    );
    if let Some(out) = a.get(7) {
        std::fs::write(out, serde_json::to_string(&r).unwrap()).unwrap();
    }
    for x in r.ranked.iter().take(12) {
        println!(
            "{:>7.0} ± {:>5.0} | {} | published {:.0}",
            x.dps,
            x.sd,
            x.team.join("/"),
            x.published_dps
        );
    }
}
