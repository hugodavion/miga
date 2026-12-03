//! Dynamic icon URL catalog for characters, weapons and artifact sets.
//!
//! No HoYoverse images are bundled or committed in the repository: M.I.G.A. fetches
//! only the public filename index from the community Yatta API once every 7 days,
//! maps it to GOOD keys via `miga_gamedata`, and caches the URL map locally.

use miga_gamedata::{GameData, Lang, embedded};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

const BASE_API: &str = "https://gi.yatta.moe/api/v2/en";
const BASE_UI: &str = "https://gi.yatta.moe/assets/UI";
const CACHE_TTL_SECS: u64 = 7 * 24 * 3600;

#[derive(Serialize, Deserialize)]
struct CachedCatalog {
    fetched_at: u64,
    urls: BTreeMap<String, String>,
}

fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Parses a Yatta v2 list response (`data.items.*.{name, icon}`) into
/// `normalized_english_name → icon_filename`.
pub fn parse_yatta_items(json: &str) -> BTreeMap<String, String> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return BTreeMap::new();
    };
    let Some(items) = v["data"]["items"].as_object() else {
        return BTreeMap::new();
    };
    let mut out = BTreeMap::new();
    for item in items.values() {
        let (Some(name), Some(icon)) = (item["name"].as_str(), item["icon"].as_str()) else {
            continue;
        };
        if icon.is_empty() {
            continue;
        }
        out.entry(norm(name)).or_insert_with(|| icon.to_string());
    }
    out
}

/// Maps GOOD keys (characters, weapons, artifact sets) to `https://gi.yatta.moe/assets/UI/<icon>.png`.
pub fn build_catalog(
    gd: &GameData,
    avatars: &BTreeMap<String, String>,
    weapons: &BTreeMap<String, String>,
    relics: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let mut urls = BTreeMap::new();
    let url = |icon: &str| format!("{BASE_UI}/{icon}.png");

    for (key, c) in &gd.characters {
        let lookup = if key.starts_with("Traveler") {
            "traveler".to_string()
        } else {
            norm(c.names.get(Lang::En))
        };
        if let Some(icon) = avatars.get(&lookup).or_else(|| avatars.get(&norm(key))) {
            urls.insert(key.clone(), url(icon));
        }
    }
    for (key, w) in &gd.weapons {
        if let Some(icon) = weapons
            .get(&norm(w.names.get(Lang::En)))
            .or_else(|| weapons.get(&norm(key)))
        {
            urls.insert(key.clone(), url(icon));
        }
    }
    for (key, s) in &gd.artifact_sets {
        if let Some(icon) = relics
            .get(&norm(s.names.get(Lang::En)))
            .or_else(|| relics.get(&norm(key)))
        {
            urls.insert(key.clone(), url(icon));
        }
    }
    urls
}

fn fetch_json(endpoint: &str) -> Result<String, String> {
    ureq::get(&format!("{BASE_API}/{endpoint}"))
        .call()
        .map_err(|e| format!("{endpoint}: {e}"))?
        .body_mut()
        .with_config()
        .limit(5 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| format!("{endpoint}: {e}"))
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

    let urls = tauri::async_runtime::spawn_blocking(move || -> BTreeMap<String, String> {
        let av = fetch_json("avatar")
            .map(|j| parse_yatta_items(&j))
            .unwrap_or_default();
        let wp = fetch_json("weapon")
            .map(|j| parse_yatta_items(&j))
            .unwrap_or_default();
        let rq = fetch_json("reliquary")
            .map(|j| parse_yatta_items(&j))
            .unwrap_or_default();
        build_catalog(embedded(), &av, &wp, &rq)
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
    fn maps_yatta_items_to_good_keys() {
        let av = parse_yatta_items(
            r#"{"data":{"items":{"1":{"name":"Amber","icon":"UI_AvatarIcon_Ambor"}}}}"#,
        );
        let wp = parse_yatta_items(
            r#"{"data":{"items":{"2":{"name":"Hunter's Bow","icon":"UI_EquipIcon_Bow_Hunters"}}}}"#,
        );
        let rq = parse_yatta_items(
            r#"{"data":{"items":{"3":{"name":"Noblesse Oblige","icon":"UI_RelicIcon_15007_4"}}}}"#,
        );
        let map = build_catalog(embedded(), &av, &wp, &rq);
        assert_eq!(
            map.get("Amber").map(String::as_str),
            Some("https://gi.yatta.moe/assets/UI/UI_AvatarIcon_Ambor.png")
        );
        assert_eq!(
            map.get("HuntersBow").map(String::as_str),
            Some("https://gi.yatta.moe/assets/UI/UI_EquipIcon_Bow_Hunters.png")
        );
        assert_eq!(
            map.get("NoblesseOblige").map(String::as_str),
            Some("https://gi.yatta.moe/assets/UI/UI_RelicIcon_15007_4.png")
        );
    }
}
