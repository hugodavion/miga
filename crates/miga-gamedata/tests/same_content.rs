//! `same_content`: whether a fresh ingestion changed anything worth a pull request.

use miga_gamedata::{embedded, ingest::same_content};

#[test]
fn a_new_upstream_commit_with_the_same_data_is_not_a_change() {
    let old = embedded().clone();
    let mut new = old.clone();
    new.meta.ingested_at = "unix:1".into();
    new.meta.source.commit = "f".repeat(40);
    new.meta.source.commit_date = "2030-01-01T00:00:00Z".into();
    assert!(same_content(&old, &new));
}

#[test]
fn a_removed_weapon_a_changed_main_stat_or_a_new_game_version_is_a_change() {
    let old = embedded().clone();

    let mut fewer = old.clone();
    let key = fewer.weapons.keys().next().cloned().unwrap();
    fewer.weapons.remove(&key);
    assert!(!same_content(&old, &fewer));

    let mut patch = old.clone();
    patch.meta.game_version = "99.9".into();
    assert!(!same_content(&old, &patch));

    // Not covered by `diff`, which only looks at characters, weapons and sets.
    let mut main = old.clone();
    main.artifact_main.clear();
    assert!(!same_content(&old, &main));
}
