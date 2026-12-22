//! gcsim releases as GitHub describes them, and the compatibility check.

use miga_gcsim::compat;
use miga_gcsim::net::{ASSET, parse_release};
use miga_gcsim::run::{PINNED, Release, binary_filename, obsolete_programs, release_in_use};

/// The shape of GitHub's `/releases/latest` answer, cut to what is read.
fn github(tag: &str, asset: &str, size: u64, url: &str, digest: Option<&str>, prerelease: bool) -> String {
    let digest = digest.map_or("null".to_string(), |d| format!("\"{d}\""));
    format!(
        r#"{{"tag_name":"{tag}","draft":false,"prerelease":{prerelease},
           "assets":[{{"name":"server_windows_amd64.exe","size":1,"digest":"sha256:00","browser_download_url":"x"}},
                     {{"name":"{asset}","size":{size},"digest":{digest},"browser_download_url":"{url}"}}]}}"#
    )
}

#[test]
fn reads_the_platform_program_with_its_published_sha256() {
    let digest = format!("sha256:{}", PINNED.sha256.to_ascii_uppercase());
    let r = parse_release(&github(
        &PINNED.tag,
        ASSET,
        PINNED.size,
        &PINNED.url,
        Some(&digest),
        false,
    ))
    .unwrap();
    assert_eq!(
        r, PINNED,
        "GitHub's description of the pinned release is the pinned release"
    );
}

#[test]
fn an_adopted_release_is_used_only_when_newer_than_the_shipped_one() {
    let adopted = |tag: &str| {
        Some(Release {
            tag: tag.to_string().into(),
            ..PINNED
        })
    };
    assert_eq!(release_in_use(None), PINNED);
    // Adopted before M.I.G.A. shipped a newer one.
    assert_eq!(release_in_use(adopted("v2.51.0")), PINNED);
    assert_eq!(release_in_use(adopted("v2.9.0")), PINNED, "compared as numbers");
    assert_eq!(release_in_use(adopted("v99.0.0")).tag, "v99.0.0");
    assert_eq!(release_in_use(adopted("nightly")).tag, "nightly");
}

#[test]
fn only_programs_that_can_no_longer_run_are_obsolete() {
    let names: Vec<String> = [
        binary_filename("v2.49.1"),
        binary_filename("v2.50.0"),
        binary_filename(&PINNED.tag),
        binary_filename("v99.0.0"),
        binary_filename("v100.0.0"),
        // Not a program M.I.G.A. installed, or not one it can compare.
        binary_filename("nightly"),
        "gcsim_v2.50.0.download".into(),
        "gcsim_v2.50.0 - copy.exe".into(),
        "measured-v2.50.0.json".into(),
        "potential-builds.json".into(),
    ]
    .into();
    let old = [binary_filename("v2.49.1"), binary_filename("v2.50.0")];
    // On the shipped release, a newer program may be the one being checked for an update.
    assert_eq!(obsolete_programs(&names, &PINNED.tag), old);
    // On an adopted one, the shipped program stays: "back to the shipped release" runs it.
    assert_eq!(
        obsolete_programs(&names, "v100.0.0"),
        [old[0].clone(), old[1].clone(), binary_filename("v99.0.0")]
    );
    // A release that cannot be compared says nothing about the others.
    assert!(obsolete_programs(&names, "nightly").is_empty());
}

#[test]
fn refuses_what_cannot_be_checked() {
    let digest = format!("sha256:{}", PINNED.sha256.to_ascii_uppercase());
    let no_digest = github("v9", ASSET, PINNED.size, &PINNED.url, None, false);
    assert!(parse_release(&no_digest).unwrap_err().contains("SHA-256"));
    let pre = github("v9", ASSET, PINNED.size, &PINNED.url, Some(&digest), true);
    assert!(parse_release(&pre).is_err());
    let elsewhere = github(
        "v9",
        ASSET,
        PINNED.size,
        "https://example.com/gcsim",
        Some(&digest),
        false,
    );
    assert!(parse_release(&elsewhere).is_err());
    let no_asset = github("v9", "gcsim_other_arch", PINNED.size, &PINNED.url, Some(&digest), false);
    assert!(parse_release(&no_asset).is_err());
}

/// The pinned release passes its own check (runs only where it is installed:
/// `MIGA_GCSIM` = path of the pinned gcsim program).
#[test]
fn pinned_release_passes_the_compatibility_check() {
    let Ok(gcsim) = std::env::var("MIGA_GCSIM") else {
        return;
    };
    let dir = std::env::temp_dir().join("miga-compat-test");
    let found = compat::check(std::path::Path::new(&gcsim), &dir).unwrap();
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn extracts_catalog_keys_from_go_definitions() {
    let sample = r#"
        var CharMap = map[keys.Char]*Character{
            keys.Amber: { Key: "amber", Rarity: 4 },
            keys.Skirk: { Key:"skirk", Rarity: 5 },
            keys.Bad:   { Key: "not valid!", Rarity: 5 },
        }
    "#;
    let found = miga_gcsim::net::parse_catalog_keys(sample);
    assert_eq!(
        found.into_iter().collect::<Vec<_>>(),
        vec!["amber", "skirk"]
    );
}

#[test]
fn active_keys_can_be_overridden_and_reset() {
    let mut custom = (*miga_gcsim::embedded_keys()).clone();
    custom.characters.insert("future_char".into());
    miga_gcsim::set_keys(custom);
    assert!(miga_gcsim::keys().characters.contains("future_char"));
    miga_gcsim::reset_keys();
    assert!(!miga_gcsim::keys().characters.contains("future_char"));
}

#[test]
fn refuses_a_release_tag_that_could_not_be_a_file_name() {
    // The tag becomes part of file names on disk: a path separator or `..` is refused.
    for tag in ["../evil", "v1/2", "v2.50.0\\\\x", "", "v 1"] {
        let json = github(tag, ASSET, PINNED.size, &PINNED.url, Some(&format!("sha256:{}", PINNED.sha256)), false);
        assert!(parse_release(&json).unwrap_err().contains("tag"), "{tag:?}");
    }
}

#[test]
fn reads_the_names_gcsim_accepts_from_its_shortcut_table() {
    use std::collections::BTreeSet;
    let go = r#"var WeaponNameToKey = map[string]keys.Weapon{
	"staffofhoma":                    keys.StaffOfHoma,
	"homa":                           keys.StaffOfHoma,
	"homa2":                          keys.NotInTheCatalogue,
}
"#;
    let known: BTreeSet<String> = ["staffofhoma".to_string()].into();
    let aliases = miga_gcsim::net::parse_shortcut_names(go, &known);
    assert_eq!(aliases.get("homa").map(String::as_str), Some("staffofhoma"));
    assert_eq!(aliases.get("staffofhoma").map(String::as_str), Some("staffofhoma"));
    // A target the catalogue does not list is not trusted.
    assert!(!aliases.contains_key("homa2"));
}
