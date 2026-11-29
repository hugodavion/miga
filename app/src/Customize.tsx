import { useEffect, useRef, useState } from "react";
import { api } from "./api";
import type { Strings } from "./i18n";

/** Loads the player's own logo/cursor images (local only) and applies them. */
export function useCustomLook() {
  const [custom, setCustom] = useState<Record<string, string>>({});
  useEffect(() => { api.loadCustom().then(setCustom).catch(() => {}); }, []);
  useEffect(() => {
    const root = document.documentElement;
    if (custom.cursor) {
      root.style.setProperty("--cursor", `url("${custom.cursor}") 2 2, auto`);
      root.style.setProperty("--cursor-hot", `url("${custom.cursor}") 2 2, pointer`);
    } else {
      root.style.removeProperty("--cursor");
      root.style.removeProperty("--cursor-hot");
    }
  }, [custom.cursor]);
  return [custom, setCustom] as const;
}

export function Customize({ t, custom, setCustom }: { t: Strings; custom: Record<string, string>; setCustom: (c: Record<string, string>) => void }) {
  const [open, setOpen] = useState(false);
  const logoRef = useRef<HTMLInputElement>(null);
  const cursorRef = useRef<HTMLInputElement>(null);

  const pick = (kind: "logo" | "cursor", file: File | undefined) => {
    if (!file) return;
    const r = new FileReader();
    r.onload = () => {
      const url = String(r.result);
      api.saveCustom(kind, url).then(() => setCustom({ ...custom, [kind]: url })).catch((e) => alert(String(e)));
    };
    r.readAsDataURL(file);
  };
  const reset = (kind: "logo" | "cursor") => {
    api.saveCustom(kind, null).then(() => {
      const next = { ...custom };
      delete next[kind];
      setCustom(next);
    });
  };

  return (
    <div className="customize">
      <button className="gear" onClick={() => setOpen(!open)} aria-label={t.st_title}>
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
          <circle cx="12" cy="12" r="3.2" />
          <path d="M12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M4.9 19.1L7 17M17 7l2.1-2.1" />
        </svg>
      </button>
      {open && (
        <div className="popover">
          <h3>{t.st_title}</h3>
          {(["logo", "cursor"] as const).map((kind) => (
            <div key={kind} className="custom-row">
              <span className="custom-label">{kind === "logo" ? t.st_logo : t.st_cursor}</span>
              {custom[kind] ? <img src={custom[kind]} alt="" className="custom-preview" /> : <span className="muted small">—</span>}
              <button className="btn small" onClick={() => (kind === "logo" ? logoRef : cursorRef).current?.click()}>{t.st_pick}</button>
              {custom[kind] && <button className="btn ghost small" onClick={() => reset(kind)}>{t.st_reset}</button>}
            </div>
          ))}
          <input ref={logoRef} type="file" accept="image/*" hidden onChange={(e) => pick("logo", e.target.files?.[0])} />
          <input ref={cursorRef} type="file" accept="image/png,image/svg+xml,image/x-icon,image/vnd.microsoft.icon" hidden onChange={(e) => pick("cursor", e.target.files?.[0])} />
          <p className="muted small">{t.st_note}</p>
        </div>
      )}
    </div>
  );
}
