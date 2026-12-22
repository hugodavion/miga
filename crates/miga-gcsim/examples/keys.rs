//! Adds the names gcsim accepts for weapons and sets (its shortcut table) to a
//! `gcsim_keys.json`, read at the release tag the file already names.
//!
//! Usage (from the repository root):
//!   cargo run -p miga-gcsim --example keys -- gamedata/gcsim_keys.json
//!   cargo run -p miga-gcsim --example keys -- gamedata/gcsim_keys.json <tag> <commit>
//!
//! The catalogue keys in the file must equal what gcsim publishes at that tag, so
//! the aliases and the keys they point to come from the same release. With a new
//! `<tag>` and its `<commit>`, the file moves to that release: its catalogue is
//! replaced by what gcsim publishes there.

use serde::Serialize;
use serde_json::Value;

fn main() {
    let path = std::env::args().nth(1).expect("path of gcsim_keys.json");
    let mut file: Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("read"))
        .expect("valid json");
    let args: Vec<String> = std::env::args().collect();
    // Moving to another release: the file names it first, then the checks below hold.
    let moving = args.len() == 4;
    if moving {
        let (tag, commit) = (&args[2], &args[3]);
        file["source"]["release"] = Value::String(tag.clone());
        file["source"]["commit"] = Value::String(commit.clone());
        file["source"]["url"] = Value::String(format!(
            "https://github.com/genshinsim/gcsim/tree/{commit}/pkg/catalog"
        ));
    }
    let tag = file["source"]["release"].as_str().expect("source.release").to_string();
    let fetched = miga_gcsim::net::fetch_catalog_keys(&tag).expect("fetch from gcsim");
    if moving {
        for (field, keys) in [
            ("characters", &fetched.characters),
            ("weapons", &fetched.weapons),
            ("sets", &fetched.sets),
        ] {
            file[field] = serde_json::to_value(keys).unwrap();
        }
    }

    for (field, keys) in [
        ("characters", &fetched.characters),
        ("weapons", &fetched.weapons),
        ("sets", &fetched.sets),
    ] {
        let saved: std::collections::BTreeSet<String> = file[field]
            .as_array()
            .expect(field)
            .iter()
            .map(|v| v.as_str().expect("key").to_string())
            .collect();
        assert_eq!(&saved, keys, "{field}: the file and gcsim {tag} disagree");
    }
    file["weapon_aliases"] = serde_json::to_value(&fetched.weapon_aliases).unwrap();
    file["set_aliases"] = serde_json::to_value(&fetched.set_aliases).unwrap();

    // One-space indent, like the rest of the file.
    let mut out = Vec::new();
    let fmt = serde_json::ser::PrettyFormatter::with_indent(b" ");
    file.serialize(&mut serde_json::Serializer::with_formatter(&mut out, fmt)).unwrap();
    std::fs::write(&path, String::from_utf8(out).unwrap() + "\n").expect("write");
    println!(
        "{tag}: {} weapon names, {} set names",
        fetched.weapon_aliases.len(),
        fetched.set_aliases.len()
    );
}
