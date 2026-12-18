//! Network access of the gcsim bridge: gcsim's official releases (GitHub) and the
//! public KQM Sim Database. Nothing about the player is ever sent (no account data, no UID).

use crate::kqm::{self, Entry};
use crate::run::Release;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;
use std::time::Duration;

/// Builds a ureq HTTP agent with explicit connect and global timeouts so a
/// stalled TCP socket or hung server can never freeze the UI indefinitely.
fn http_agent(timeout_secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(Duration::from_secs(timeout_secs)))
        .build()
        .into()
}

/// SHA-256 of a file, in lowercase hex.
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    h.update(&bytes);
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Whether `path` is `release` (size and SHA-256).
pub fn verify(path: &Path, release: &Release) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.len() == release.size)
        && sha256_file(path).is_ok_and(|h| h == release.sha256)
}

/// Downloads `release` to `dest`, checking size and SHA-256 before it is kept.
/// A file that does not match is deleted and never run.
pub fn install(dest: &Path, release: &Release) -> Result<(), String> {
    if !release.url.starts_with(RELEASES) {
        return Err(format!("not a gcsim release address: {}", release.url));
    }
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = dest.with_extension("download");
    let mut resp = http_agent(180)
        .get(release.url.as_ref())
        .call()
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::with_capacity(release.size.min(MAX_SIZE) as usize);
    resp.body_mut()
        .with_config()
        .limit(release.size + 1)
        .reader()
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
    if !verify(&tmp, release) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!(
            "downloaded file does not match gcsim {} (size or SHA-256): removed",
            release.tag
        ));
    }
    // Downloaded binaries on macOS and Linux need the executable bit before spawning.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, dest).map_err(|e| e.to_string())
}

/// Where gcsim's official releases are downloaded from.
const RELEASES: &str = "https://github.com/genshinsim/gcsim/releases/download/";
/// Largest program accepted (v2.50.0 is ~36 MB).
const MAX_SIZE: u64 = 200 * 1024 * 1024;

/// Official gcsim GitHub release asset name for the current OS and CPU architecture.
#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
pub const ASSET: &str = "gcsim_windows_amd64.exe";
#[cfg(all(target_os = "windows", target_arch = "aarch64"))]
pub const ASSET: &str = "gcsim_windows_arm64.exe";
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub const ASSET: &str = "gcsim_darwin_arm64";
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
pub const ASSET: &str = "gcsim_darwin_amd64";
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub const ASSET: &str = "gcsim_linux_amd64";
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
pub const ASSET: &str = "gcsim_linux_arm64";

/// A release tag is safe to put in a file name or an address: letters, digits,
/// `.`, `-` and `_` only (no path separator), not empty and not `.` / `..`.
fn valid_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag != "."
        && !tag.contains("..")
        && tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

/// Reads GitHub's description of a gcsim release (`/repos/genshinsim/gcsim/releases/latest`):
/// its tag and this platform's program address, size and SHA-256 as GitHub
/// publishes them. A release without a published SHA-256 is refused.
pub fn parse_release(json: &str) -> Result<Release, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let tag = v["tag_name"].as_str().ok_or("no tag_name")?;
    if !valid_tag(tag) {
        return Err(format!("invalid release tag: {tag}"));
    }
    if v["draft"].as_bool() == Some(true) || v["prerelease"].as_bool() == Some(true) {
        return Err(format!("{tag} is not a final release"));
    }
    let asset = v["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["name"].as_str() == Some(ASSET)))
        .ok_or_else(|| format!("{tag} has no {ASSET}"))?;
    let url = asset["browser_download_url"].as_str().ok_or("no address")?;
    if !url.starts_with(RELEASES) {
        return Err(format!("not a gcsim release address: {url}"));
    }
    let size = asset["size"].as_u64().ok_or("no size")?;
    if size == 0 || size > MAX_SIZE {
        return Err(format!("unexpected size: {size}"));
    }
    let sha256 = asset["digest"]
        .as_str()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| format!("GitHub publishes no SHA-256 for {tag}"))?;
    Ok(Release {
        tag: tag.to_string().into(),
        url: url.to_string().into(),
        size,
        sha256: sha256.to_ascii_lowercase().into(),
    })
}

/// gcsim's latest final release, as GitHub describes it.
pub fn latest_release() -> Result<Release, String> {
    let body = http_agent(30)
        .get("https://api.github.com/repos/genshinsim/gcsim/releases/latest")
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .with_config()
        .limit(5 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| e.to_string())?;
    parse_release(&body)
}

/// All entries of the KQM Sim Database, page by page.
pub fn fetch_all(page: u32, max_pages: u32) -> Result<Vec<Entry>, String> {
    fetch_all_with_progress(page, max_pages, |_| {})
}

/// All entries of the KQM Sim Database, page by page, with per-page timeout,
/// transient retry, and live progress callback (total valid/raw entries fetched).
pub fn fetch_all_with_progress(
    page: u32,
    max_pages: u32,
    mut on_progress: impl FnMut(usize),
) -> Result<Vec<Entry>, String> {
    let agent = http_agent(30);
    let mut all = Vec::new();
    for p in 0..max_pages {
        let url = kqm::query_url(None, page, p * page);
        let mut last_err = String::new();
        let mut body = None;
        for attempt in 0..3 {
            match agent.get(&url).call() {
                Ok(mut resp) => {
                    match resp
                        .body_mut()
                        .with_config()
                        .limit(50 * 1024 * 1024)
                        .read_to_string()
                    {
                        Ok(text) => {
                            body = Some(text);
                            break;
                        }
                        Err(e) => last_err = format!("db.kqm.gg page {}: {e}", p + 1),
                    }
                }
                Err(e) => last_err = format!("db.kqm.gg page {}: {e}", p + 1),
            }
            if attempt < 2 {
                std::thread::sleep(Duration::from_secs(1));
            }
        }
        let body = body.ok_or(last_err)?;
        let entries = kqm::parse_entries(&body)?;
        let n = entries.len();
        all.extend(entries);
        on_progress(all.len());
        if n < page as usize {
            break;
        }
    }
    Ok(all)
}

/// Extracts `Key: "<name>"` identifiers from a gcsim `pkg/catalog/*.dm.go` file.
/// Reads names only (no gcsim code is executed or copied).
pub fn parse_catalog_keys(source: &str) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    let mut rest = source;
    while let Some(pos) = rest.find("Key:") {
        rest = &rest[pos + 4..];
        let trimmed = rest.trim_start();
        if let Some(after_quote) = trimmed.strip_prefix('"')
            && let Some(end) = after_quote.find('"')
        {
            let key = &after_quote[..end];
            if !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                out.insert(key.to_string());
            }
            rest = &after_quote[end + 1..];
        }
    }
    out
}

/// Reads the names gcsim accepts for a weapon or an artifact set from its shortcut
/// table (`pkg/shortcut/*.dm.go`, lines like `"homa": keys.StaffOfHoma,`): name →
/// canonical key. Only names are read (no gcsim code is executed or copied). A target
/// that is not in `known` (the catalogue's keys) is left out rather than guessed.
pub fn parse_shortcut_names(
    source: &str,
    known: &std::collections::BTreeSet<String>,
) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    for line in source.lines() {
        let Some(rest) = line.trim().strip_prefix('"') else { continue };
        let Some((name, after)) = rest.split_once('"') else { continue };
        let Some(target) = after.split_once("keys.").map(|(_, t)| t) else { continue };
        let ident: String = target.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        let canonical = ident.to_ascii_lowercase();
        let valid_name = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric());
        if valid_name && known.contains(&canonical) {
            out.insert(name.to_string(), canonical);
        }
    }
    out
}

/// Fetches the character, weapon and artifact-set keys known to gcsim release `tag`
/// from its public GitHub catalog (`pkg/catalog/*.dm.go`).
pub fn fetch_catalog_keys(tag: &str) -> Result<crate::Keys, String> {
    if !valid_tag(tag) {
        return Err(format!("invalid release tag: {tag}"));
    }
    let agent = http_agent(30);
    let get = |dir: &str, file: &str| -> Result<String, String> {
        let url = format!(
            "https://raw.githubusercontent.com/genshinsim/gcsim/{tag}/pkg/{dir}/{file}"
        );
        agent
            .get(&url)
            .call()
            .map_err(|e| format!("{file}: {e}"))?
            .body_mut()
            .with_config()
            .limit(5 * 1024 * 1024)
            .read_to_string()
            .map_err(|e| format!("{file}: {e}"))
    };
    let fetch = |file: &str| -> Result<std::collections::BTreeSet<String>, String> {
        let body = get("catalog", file)?;
        let keys = parse_catalog_keys(&body);
        if keys.is_empty() {
            return Err(format!("{file}: no catalog keys found"));
        }
        Ok(keys)
    };
    let characters = fetch("character.dm.go")?;
    let weapons = fetch("weapon.dm.go")?;
    let sets = fetch("artifact.dm.go")?;
    let aliases = |file: &str, known: &std::collections::BTreeSet<String>| {
        let names = parse_shortcut_names(&get("shortcut", file)?, known);
        if names.is_empty() {
            return Err(format!("{file}: no shortcut names found"));
        }
        Ok(names)
    };
    let weapon_aliases = aliases("weapon.dm.go", &weapons)?;
    let set_aliases = aliases("artifact.dm.go", &sets)?;
    Ok(crate::Keys {
        characters,
        weapons,
        sets,
        weapon_aliases,
        set_aliases,
        source: serde_json::json!({
            "name": "gcsim",
            "release": tag,
            "url": format!("https://github.com/genshinsim/gcsim/tree/{tag}/pkg/catalog"),
        }),
    })
}
