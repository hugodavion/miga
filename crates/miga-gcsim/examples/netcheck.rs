//! Checks the network pieces on real data.
//! cargo run -p miga-gcsim --example netcheck -- <gcsim.exe>

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let p = std::path::Path::new(&a[1]);
    println!("verify pinned release: {}", miga_gcsim::net::verify(p));
    let e = miga_gcsim::net::fetch_all(50, 2).expect("fetch");
    println!(
        "fetched {} entries over 2 pages; valid {}; first {}",
        e.len(),
        e.iter().filter(|x| x.valid).count(),
        e.first().map(|x| x.team.join("/")).unwrap_or_default()
    );
}
