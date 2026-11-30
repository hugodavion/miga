import { useEffect, useState } from "react";
import { api, type AboutInfo, type GcsimStatus } from "./api";
import { fill, type Lang, type Strings } from "./i18n";
import { IconClose } from "./Icons";

/** Versions of everything the app relies on, and the licences. */
export function About({ t, lang, onClose }: { t: Strings; lang: Lang; onClose: () => void }) {
  const [info, setInfo] = useState<AboutInfo | null>(null);
  const [status, setStatus] = useState<GcsimStatus | null>(null);
  useEffect(() => {
    api.about().then(setInfo).catch(() => {});
    api.gcsimStatus().then(setStatus).catch(() => {});
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") onClose(); };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  const date = (s: number) => new Date(s * 1000).toLocaleDateString(lang);
  return (
    <div className="modal-back" onClick={onClose}>
      <div className="modal" role="dialog" aria-modal="true" aria-label={t.ab_title} onClick={(e) => e.stopPropagation()}>
        <header className="drawer-head">
          <h2>{t.ab_title}</h2>
          <button className="close" onClick={onClose} aria-label={t.close}><IconClose /></button>
        </header>
        {info && (
          <dl className="ab-list">
            <dt>M.I.G.A.</dt><dd>{info.app}</dd>
            <dt>gcsim</dt><dd>{info.gcsimTag} ({info.gcsimCommit.slice(0, 7)}) · {status?.installed ? t.ab_installed : t.ab_notInstalled}</dd>
            <dt>{t.ab_rotations}</dt><dd>{status?.cached ? fill(t.ab_rotationsValue, { n: status.cached.toLocaleString(lang), date: date(status.fetchedAt ?? 0) }) : t.ab_none}</dd>
            <dt>{t.ab_data}</dt><dd>{fill(t.ab_dataValue, { v: info.data.gameVersion, name: info.data.source.name, commit: info.data.source.commit.slice(0, 7) })}</dd>
          </dl>
        )}
        <h3>{t.ab_licences}</h3>
        <ul className="small ab-licences">
          <li>{t.ab_licGo}</li>
          <li>{t.ab_licGcsim}</li>
          <li>{t.ab_licKqm}</li>
          <li>{t.ab_licFonts}</li>
        </ul>
        <div className="row">
          <button className="btn ghost small" onClick={() => api.openLogFolder()}>{t.ab_openFolder}</button>
          <span className="small muted">{t.ab_logNote}</span>
        </div>
        <p className="small muted">{t.disclaimer}</p>
      </div>
    </div>
  );
}
