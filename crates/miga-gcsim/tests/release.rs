//! gcsim releases as GitHub describes them, and the compatibility check.

use miga_gcsim::compat;
use miga_gcsim::net::parse_release;
use miga_gcsim::run::PINNED;

/// The shape of GitHub's `/releases/latest` answer, cut to what is read.
fn github(tag: &str, asset: &str, url: &str, digest: Option<&str>, prerelease: bool) -> String {
    let digest = digest.map_or("null".to_string(), |d| format!("\"{d}\""));
    format!(
        r#"{{"tag_name":"{tag}","draft":false,"prerelease":{prerelease},
           "assets":[{{"name":"server_windows_amd64.exe","size":1,"digest":"sha256:00","browser_download_url":"x"}},
                     {{"name":"{asset}","size":37637120,"digest":{digest},"browser_download_url":"{url}"}}]}}"#
    )
}

const URL: &str =
    "https://github.com/genshinsim/gcsim/releases/download/v2.50.0/gcsim_windows_amd64.exe";
const DIGEST: &str = "sha256:7E56578AB46799107563399F919DD9758F25F7FBB31B3DE7FED758B5A81C203A";

#[test]
fn reads_the_windows_program_with_its_published_sha256() {
    let r = parse_release(&github(
        "v2.50.0",
        "gcsim_windows_amd64.exe",
        URL,
        Some(DIGEST),
        false,
    ))
    .unwrap();
    assert_eq!(
        r, PINNED,
        "GitHub's description of v2.50.0 is the pinned release"
    );
}

#[test]
fn refuses_what_cannot_be_checked() {
    let no_digest = github("v9", "gcsim_windows_amd64.exe", URL, None, false);
    assert!(parse_release(&no_digest).unwrap_err().contains("SHA-256"));
    let pre = github("v9", "gcsim_windows_amd64.exe", URL, Some(DIGEST), true);
    assert!(parse_release(&pre).is_err());
    let elsewhere = github(
        "v9",
        "gcsim_windows_amd64.exe",
        "https://example.com/gcsim.exe",
        Some(DIGEST),
        false,
    );
    assert!(parse_release(&elsewhere).is_err());
    let no_asset = github("v9", "gcsim_linux_amd64", URL, Some(DIGEST), false);
    assert!(parse_release(&no_asset).is_err());
}

/// The pinned release passes its own check (runs only where it is installed:
/// `MIGA_GCSIM` = path of gcsim_v2.50.0.exe).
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
