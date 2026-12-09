//! Full account analysis on real data (timing, ranking and reuse check): runs the
//! analysis, then runs it again with the first run's measurements, which must all be
//! reused and give the same ranking.
//! cargo run --release -p miga-gcsim --example analyze -- <gcsim.exe> <GOOD json> <app kqm_db.json> <workdir> [workers] [iterations] [out.json]

use miga_gcsim::analysis::{Options, analyze};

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
    let run = |known| {
        let t = std::time::Instant::now();
        let opts = Options {
            iterations,
            workers,
            cancel: None,
            known,
            confirm: 10,
            confirm_multi: 3,
            confirm_iterations: 1000,
            potential: a.iter().any(|x| x == "--potential"),
            max_levels: a.iter().any(|x| x == "--max-levels"),
            owned_weapons_only: a.iter().any(|x| x == "--owned-weapons"),
        };
        let r = analyze(
            miga_gamedata::embedded(),
            &acc,
            &entries,
            std::path::Path::new(&a[1]),
            std::path::Path::new(&a[4]),
            &opts,
            &|d, n| {
                if d % 100 == 0 || d == n {
                    eprintln!("{d}/{n}");
                }
            },
        )
        .expect("not cancelled");
        (r, t.elapsed().as_secs_f64())
    };
    let empty = std::collections::BTreeMap::new();
    let ((r, measured), secs) = run(&empty);
    println!(
        "{} variants in {secs:.0} s ({} refused, {} too long, {} reused), {} compositions; unequipped: {:?}",
        r.simulated,
        r.failed,
        r.timed_out,
        r.reused,
        r.ranked.len(),
        r.unequipped
    );
    let ((again, _), secs2) = run(&measured);
    let same = again
        .ranked
        .iter()
        .map(|x| (&x.entry_id, x.dps))
        .eq(r.ranked.iter().map(|x| (&x.entry_id, x.dps)));
    println!(
        "second run: {secs2:.1} s, {} reused, same ranking: {same}",
        again.reused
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
