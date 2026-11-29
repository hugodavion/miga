//! Rewrites a configuration as a fixed-length fight with N fights (timing check).
//! cargo run -p miga-gcsim --example fixed -- <in.txt> <out.txt> <seconds> <iterations>

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let cfg = std::fs::read_to_string(&a[1]).unwrap();
    let secs: f64 = a[3].parse().unwrap();
    let it: u32 = a[4].parse().unwrap();
    std::fs::write(
        &a[2],
        miga_gcsim::with_iterations(&miga_gcsim::with_duration(&cfg, secs), it),
    )
    .unwrap();
}
