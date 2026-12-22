//! Why an owned character can appear in no ranking: each reason is read from the
//! gcsim release's key catalog and from the rotations themselves.

use miga_gamedata::embedded;
use miga_gcsim::analysis::{Absence, absences};
use miga_gcsim::kqm::Entry;

fn account(keys: &[&str]) -> miga_account::Account {
    let list: Vec<String> = keys
        .iter()
        .map(|k| format!(r#"{{"key":"{k}","level":90,"constellation":0,"ascension":6,"talent":{{"auto":1,"skill":9,"burst":9}}}}"#))
        .collect();
    let json = format!(
        r#"{{"format":"GOOD","version":2,"source":"synthetic","characters":[{}],"weapons":[],"artifacts":[]}}"#,
        list.join(",")
    );
    miga_account::import_good_str(&json).unwrap().account
}

fn entry(team: &[&str], valid: bool) -> Entry {
    Entry {
        id: team.join("-"),
        config: String::new(),
        description: String::new(),
        submitter: String::new(),
        created: 0,
        share_key: String::new(),
        team: team.iter().map(|s| s.to_string()).collect(),
        published_dps: 1.0,
        target_count: 1,
        valid,
        sim_duration: 90.0,
    }
}

#[test]
fn says_why_each_owned_character_is_in_no_team() {
    // Vesna: newer than the bundled gcsim v2.52.1. Zibai: in no rotation.
    // Vodyanitsa: known to gcsim since v2.51.0 but in no published rotation.
    // Bennett: only in a team needing characters the player does not own.
    // Furina and Kaeya: fielded together, nothing to say.
    let acc = account(&["Vesna", "Vodyanitsa", "Zibai", "Bennett", "Furina", "Kaeya"]);
    let entries = [
        entry(&["furina", "kaeya"], true),
        entry(&["bennett", "xiangling", "xingqiu", "zhongli"], true),
        entry(&["bennett", "furina", "xiangling", "kaeya"], true),
        // An entry gcsim's database marks invalid does not count.
        entry(&["zibai"], false),
    ];
    let a = absences(embedded(), &acc, &entries);
    assert_eq!(a.get("Vesna"), Some(&Absence::UnknownToGcsim));
    assert_eq!(a.get("Vodyanitsa"), Some(&Absence::NoRotation));
    assert_eq!(a.get("Zibai"), Some(&Absence::NoRotation));
    // The team missing the fewest characters is the one named.
    assert_eq!(
        a.get("Bennett"),
        Some(&Absence::MissingTeammates {
            missing: vec!["Xiangling".to_string()]
        })
    );
    assert!(!a.contains_key("Furina") && !a.contains_key("Kaeya"), "{a:?}");
}
