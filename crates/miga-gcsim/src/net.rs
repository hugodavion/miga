//! Network access of the gcsim bridge: the pinned gcsim release and the public KQM
//! Sim Database. Nothing about the player is ever sent (no account data, no UID).

use crate::kqm::{self, Entry};
use crate::run::PINNED;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;

/// SHA-256 of a file, in lowercase hex.
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    h.update(&bytes);
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Whether `path` is the pinned gcsim release (size and SHA-256).
pub fn verify(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.len() == PINNED.size)
        && sha256_file(path).is_ok_and(|h| h == PINNED.sha256)
}

/// Downloads the pinned gcsim release to `dest`, checking size and SHA-256 before
/// it is kept. A file that does not match is deleted and never run.
pub fn install(dest: &Path) -> Result<(), String> {
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = dest.with_extension("download");
    let mut resp = ureq::get(PINNED.url).call().map_err(|e| e.to_string())?;
    let mut bytes = Vec::with_capacity(PINNED.size as usize);
    resp.body_mut()
        .with_config()
        .limit(PINNED.size + 1)
        .reader()
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
    if !verify(&tmp) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!(
            "downloaded file does not match gcsim {} (size or SHA-256): removed",
            PINNED.tag
        ));
    }
    std::fs::rename(&tmp, dest).map_err(|e| e.to_string())
}

/// All entries of the KQM Sim Database, page by page.
pub fn fetch_all(page: u32, max_pages: u32) -> Result<Vec<Entry>, String> {
    let mut all = Vec::new();
    for p in 0..max_pages {
        let url = kqm::query_url(None, page, p * page);
        let body = ureq::get(&url)
            .call()
            .map_err(|e| e.to_string())?
            .body_mut()
            .with_config()
            .limit(50 * 1024 * 1024)
            .read_to_string()
            .map_err(|e| e.to_string())?;
        let entries = kqm::parse_entries(&body)?;
        let n = entries.len();
        all.extend(entries);
        if n < page as usize {
            break;
        }
    }
    Ok(all)
}
