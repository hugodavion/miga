// Dynamic character portrait and weapon/artifact icon helper.
// Fetches the URL map once per session from the Rust backend (`icon_catalog`),
// with clean offline fallback (renders nothing if an image fails to load).
import { useEffect, useState } from "react";
import { api } from "./api";

let cached: Record<string, string> | null = null;
let inflight: Promise<Record<string, string>> | null = null;

export function useIcons(): Record<string, string> {
  const [map, setMap] = useState<Record<string, string>>(() => cached ?? {});
  useEffect(() => {
    if (cached) { setMap(cached); return; }
    if (!api.iconCatalog) return;
    if (!inflight) {
      inflight = api.iconCatalog().then((m) => { cached = m ?? {}; return cached; }).catch(() => ({}));
    }
    let live = true;
    inflight.then((m) => { if (live) setMap(m); });
    return () => { live = false; };
  }, []);
  return map;
}

/** High-res character gacha card art derived from its avatar icon, with avatar fallback. */
export function portraitUrl(icons: Record<string, string>, key: string): string | undefined {
  const base = icons[key];
  if (!base) return undefined;
  return base.replace("UI_AvatarIcon_", "UI_Gacha_AvatarImg_");
}

/** Square icon (character avatar, weapon, or artifact set). */
export function iconUrl(icons: Record<string, string>, key: string): string | undefined {
  return icons[key];
}

/** Small crisp inline icon (weapon, artifact set, or character avatar); hides itself if offline. */
export function GameIcon({ src, fallback, className = "gm-icon" }: { src?: string; fallback?: string; className?: string }) {
  const [url, setUrl] = useState(src);
  useEffect(() => { setUrl(src); }, [src]);
  if (!url) return null;
  return (
    <img
      src={url}
      alt=""
      loading="lazy"
      decoding="async"
      className={className}
      onError={() => {
        if (fallback && url !== fallback) setUrl(fallback);
        else setUrl(undefined);
      }}
    />
  );
}
