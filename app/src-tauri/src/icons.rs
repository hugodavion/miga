//! Dynamic icon URL catalog for characters, weapons and artifact sets.
//!
//! No HoYoverse images are bundled or committed in the repository: M.I.G.A. reads
//! the file tree of `frzyc/genshin-optimizer` (`libs/gi/assets/src/gen`, keyed by
//! exact GOOD keys) via GitHub's public API once every 7 days and caches the URL
//! map locally.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

const GH_API_SRC: &str =
    "https://api.github.com/repos/frzyc/genshin-optimizer/contents/libs/gi/assets/src";
const GH_API_TREE: &str = "https://api.github.com/repos/frzyc/genshin-optimizer/git/trees";
const RAW_BASE: &str =
    "https://raw.githubusercontent.com/frzyc/genshin-optimizer/master/libs/gi/assets/src/gen";
const CACHE_TTL_SECS: u64 = 7 * 24 * 3600;

#[derive(Serialize, Deserialize)]
struct CachedCatalog {
    fetched_at: u64,
    urls: BTreeMap<String, String>,
}

/// Maps GitHub tree paths under `libs/gi/assets/src/gen` to GOOD key → raw image URL.
/// - `chars/<Key>/UI_AvatarIcon_<X>.png` (skipping `Side`) → character avatar
/// - `weapons/<Key>/UI_EquipIcon_<X>_Awaken.png` (preferred) or `.png` → weapon icon
/// - `artifacts/<Key>/UI_RelicIcon_<id>_4.png` (flower) or first `.png` → set icon
pub fn build_catalog_from_paths<I, S>(paths: I) -> BTreeMap<String, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut urls: BTreeMap<String, String> = BTreeMap::new();
    let mut weapon_awaken: BTreeMap<String, bool> = BTreeMap::new();
    let mut artifact_flower: BTreeMap<String, bool> = BTreeMap::new();

    for p in paths {
        let p = p.as_ref();
        let parts: Vec<&str> = p.split('/').collect();
        if parts.len() != 3 || !parts[2].ends_with(".png") {
            continue;
        }
        let (kind, key, file) = (parts[0], parts[1], parts[2]);
        let url = format!("{RAW_BASE}/{p}");
        match kind {
            "chars"
                if file.starts_with("UI_AvatarIcon_") && !file.starts_with("UI_AvatarIcon_Side_") =>
            {
                urls.insert(key.to_string(), url);
            }
            "weapons" if file.starts_with("UI_EquipIcon_") => {
                let is_awaken = file.ends_with("_Awaken.png");
                if is_awaken || !weapon_awaken.get(key).copied().unwrap_or(false) {
                    urls.insert(key.to_string(), url);
                    if is_awaken {
                        weapon_awaken.insert(key.to_string(), true);
                    }
                }
            }
            "artifacts" if file.starts_with("UI_RelicIcon_") => {
                let is_flower = file.ends_with("_4.png");
                if is_flower || !artifact_flower.get(key).copied().unwrap_or(false) {
                    urls.insert(key.to_string(), url);
                    if is_flower {
                        artifact_flower.insert(key.to_string(), true);
                    }
                }
            }
            _ => {}
        }
    }

    // Map elemental Traveler keys (TravelerPyro, TravelerCryo, …) to TravelerM's avatar.
    if let Some(traveler_url) = urls
        .get("TravelerM")
        .or_else(|| urls.get("TravelerF"))
        .cloned()
    {
        for ele in ["Anemo", "Geo", "Electro", "Dendro", "Hydro", "Pyro", "Cryo"] {
            urls.entry(format!("Traveler{ele}"))
                .or_insert_with(|| traveler_url.clone());
        }
    }
    urls
}

fn fetch_tree_paths() -> Result<Vec<String>, String> {
    let list_body = ureq::get(GH_API_SRC)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "MIGA-Desktop")
        .call()
        .map_err(|e| format!("github src: {e}"))?
        .body_mut()
        .with_config()
        .limit(2 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| format!("github src read: {e}"))?;
    let list: serde_json::Value = serde_json::from_str(&list_body).map_err(|e| e.to_string())?;
    let sha = list
        .as_array()
        .and_then(|arr| arr.iter().find(|e| e["name"].as_str() == Some("gen")))
        .and_then(|e| e["sha"].as_str())
        .ok_or("gen tree sha not found")?;

    let tree_body = ureq::get(&format!("{GH_API_TREE}/{sha}?recursive=1"))
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "MIGA-Desktop")
        .call()
        .map_err(|e| format!("github tree: {e}"))?
        .body_mut()
        .with_config()
        .limit(10 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| format!("github tree read: {e}"))?;
    let tree: serde_json::Value = serde_json::from_str(&tree_body).map_err(|e| e.to_string())?;
    let items = tree["tree"].as_array().ok_or("no tree array")?;
    Ok(items
        .iter()
        .filter_map(|e| e["path"].as_str().map(str::to_string))
        .collect())
}

fn cache_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    use tauri::Manager;
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("icons-catalog.json"))
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Returns the GOOD key → icon URL map (cached locally for 7 days; returns empty map if offline).
#[tauri::command]
pub async fn icon_catalog(app: tauri::AppHandle) -> Result<BTreeMap<String, String>, String> {
    let path = cache_path(&app)?;
    let ts = now();
    if let Ok(text) = std::fs::read_to_string(&path)
        && let Ok(cached) = serde_json::from_str::<CachedCatalog>(&text)
        && !cached.urls.is_empty()
        && ts.saturating_sub(cached.fetched_at) < CACHE_TTL_SECS
    {
        return Ok(cached.urls);
    }

    let urls = tauri::async_runtime::spawn_blocking(move || match fetch_tree_paths() {
        Ok(paths) => build_catalog_from_paths(paths),
        Err(e) => {
            crate::log::error("icon catalog", &e);
            BTreeMap::new()
        }
    })
    .await
    .map_err(|e| e.to_string())?;

    if !urls.is_empty() {
        let cached = CachedCatalog {
            fetched_at: ts,
            urls: urls.clone(),
        };
        if let Ok(text) = serde_json::to_string(&cached) {
            let _ = std::fs::write(&path, text);
        }
    }
    Ok(urls)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_genshin_optimizer_tree_paths_to_good_keys() {
        let paths = [
            "chars/Skirk/UI_AvatarIcon_Side_SkirkNew.png",
            "chars/Skirk/UI_AvatarIcon_SkirkNew.png",
            "chars/TravelerM/UI_AvatarIcon_PlayerBoy.png",
            "weapons/HuntersBow/UI_EquipIcon_Bow_Hunters.png",
            "weapons/HuntersBow/UI_EquipIcon_Bow_Hunters_Awaken.png",
            "artifacts/NoblesseOblige/UI_RelicIcon_15007_1.png",
            "artifacts/NoblesseOblige/UI_RelicIcon_15007_4.png",
        ];
        let map = build_catalog_from_paths(paths);
        assert!(map["Skirk"].ends_with("chars/Skirk/UI_AvatarIcon_SkirkNew.png"));
        assert!(map["TravelerCryo"].ends_with("chars/TravelerM/UI_AvatarIcon_PlayerBoy.png"));
        assert!(map["HuntersBow"].ends_with("UI_EquipIcon_Bow_Hunters_Awaken.png"));
        assert!(map["NoblesseOblige"].ends_with("UI_RelicIcon_15007_4.png"));
    }
}
