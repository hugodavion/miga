import { useEffect, useState } from "react";
import { api, type AboutInfo, type AppUpdate, type CacheInfo, type GcsimRelease, type GcsimStatus } from "./api";
import { errorText } from "./ui";
import { buildDiagnostic } from "./diagnostic";
import { fill, type Lang, type Strings } from "./i18n";
import { IconClose } from "./Icons";
import { WatchFolderCard } from "./WatchFolderCard";

/** Versions of everything the app relies on, and the licences. */
export function About({ t, lang, onClose, onChanged, onImportJson }: {
  t: Strings; lang: Lang; onClose: () => void; onChanged?: () => void;
  onImportJson?: (json: string, fileName?: string) => void;
}) {
  const [info, setInfo] = useState<AboutInfo | null>(null);
  const [status, setStatus] = useState<GcsimStatus | null>(null);
  const [cache, setCache] = useState<CacheInfo | null>(null);
  const [clearing, setClearing] = useState(false);
  const [cleared, setCleared] = useState(false);
  const [copiedDiag, setCopiedDiag] = useState(false);
  const [diag, setDiag] = useState<Pick<Parameters<typeof buildDiagnostic>[0], "extra" | "current" | "potential" | "potentialOwned">>({ extra: null, current: null, potential: null, potentialOwned: null });
  const refresh = () => {
    api.gcsimStatus().then(setStatus).catch(() => {});
    api.gcsimCacheInfo?.().then(setCache).catch(() => {});
  };
  useEffect(() => {
    api.about().then(setInfo).catch(() => {});
    refresh();
    // Read when the box opens, not on the click: WebKit (macOS, Linux) only lets a page
    // write to the clipboard during the click itself. A piece that fails stays empty.
    const safe = <T,>(p?: Promise<T>) => (p ?? Promise.resolve(null)).catch(() => null);
    Promise.all([safe(api.diagnosticExtra?.()), safe(api.gcsimAnalysis?.(false)), safe(api.gcsimAnalysis?.(true)), safe(api.gcsimAnalysis?.(true, true))])
      .then(([extra, current, potential, potentialOwned]) => setDiag({ extra, current, potential, potentialOwned }));
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") onClose(); };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  const date = (s: number) => new Date(s * 1000).toLocaleDateString(lang);
  return (
    <div className="modal-back" onClick={onClose}>
      <div className="modal" role="dialog" aria-modal="true" aria-label={t.ab_title} onClick={(e) => e.stopPropagation()}>
        <header className="drawer-head" style={{ flexDirection: "row", justifyContent: "space-between", alignItems: "center" }}>
          <h2>{t.ab_title}</h2>
          <button className="close" onClick={onClose} aria-label={t.close}><IconClose /></button>
        </header>
        {info && (
          <dl className="ab-list">
            <dt>M.I.G.A.</dt><dd>{info.app}</dd>
            <dt>gcsim</dt><dd>{status && status.tag !== info.gcsimTag ? status.tag : `${info.gcsimTag} (${info.gcsimCommit.slice(0, 7)})`} · {status?.installed ? t.ab_installed : t.ab_notInstalled}</dd>
            <dt>{t.ab_rotations}</dt><dd>{status?.cached ? fill(t.ab_rotationsValue, { n: status.cached.toLocaleString(lang), date: date(status.fetchedAt ?? 0) }) : t.ab_none}</dd>
            <dt>{t.ab_data}</dt><dd>{fill(t.ab_dataValue, { v: info.data.gameVersion, name: info.data.source.name, commit: info.data.source.commit.slice(0, 7) })}</dd>
            {cache && (
              <>
                <dt>{t.ab_cache}</dt>
                <dd style={{ display: "flex", alignItems: "center", gap: 10 }}>
                  <span>{cache.files > 0 ? fill(t.ab_cacheValue, { mb: (cache.bytes / 1048576).toFixed(1), n: cache.files }) : t.ab_cacheEmpty}</span>
                  {cache.files > 0 && (
                    <button className="btn ghost small" disabled={clearing} onClick={() => {
                      setClearing(true);
                      api.gcsimCacheClear()
                        .then((c) => { setCache(c); setCleared(true); onChanged?.(); setTimeout(() => setCleared(false), 2000); })
                        .catch(() => {})
                        .finally(() => setClearing(false));
                    }}>
                      {cleared ? t.ab_cacheCleared : t.ab_cacheClear}
                    </button>
                  )}
                </dd>
              </>
            )}
          </dl>
        )}
        {status && info && <Updates t={t} lang={lang} app={info.app} status={status} onChanged={() => { refresh(); onChanged?.(); }} />}
        {onImportJson && <WatchFolderCard t={t} onImportJson={onImportJson} />}
        <h3>{t.ab_licences}</h3>
        <ul className="small ab-licences">
          <li>{t.ab_licGo}</li>
          <li>{t.ab_licGcsim}</li>
          <li>{t.ab_licKqm}</li>
          <li>{t.ab_licFonts}</li>
        </ul>
        <div className="row">
          <button className="btn ghost small" onClick={() => api.openLogFolder()}>{t.ab_openFolder}</button>
          {info && (
            <button className="btn ghost small" onClick={() => {
              navigator.clipboard?.writeText(buildDiagnostic({ info, status, cache, lang, ...diag })).then(() => {
                setCopiedDiag(true);
                setTimeout(() => setCopiedDiag(false), 2000);
              }).catch(() => {});
            }}>
              {copiedDiag ? t.ab_copiedDiag : t.ab_copyDiag}
            </button>
          )}
          <span className="small muted">{t.ab_logNote}</span>
        </div>
        <p className="small muted">{t.disclaimer}</p>
      </div>
    </div>
  );
}

/** gcsim's newer releases (checked before use) and the published rotations. */
function Updates({ t, lang, app, status, onChanged }: { t: Strings; lang: Lang; app: string; status: GcsimStatus; onChanged: () => void }) {
  const [busy, setBusy] = useState<"check" | "install" | "back" | "sync" | "appCheck" | "appInstall" | null>(null);
  const [appUpdate, setAppUpdate] = useState<AppUpdate | null | undefined>(undefined);
  const [latest, setLatest] = useState<GcsimRelease | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [syncFetched, setSyncFetched] = useState(0);
  useEffect(() => {
    if (busy !== "sync") { setSyncFetched(0); return; }
    let unlisten: (() => void) | undefined;
    api.onKqmSyncProgress?.((n) => setSyncFetched(n)).then((fn) => { unlisten = fn; }).catch(() => {});
    return () => { unlisten?.(); };
  }, [busy]);
  const run = <T,>(what: NonNullable<typeof busy>, f: () => Promise<T>, then: (x: T) => void) => {
    setBusy(what);
    setError(null);
    setNote(null);
    f().then(then).then(() => { if (what !== "check" && what !== "appCheck") onChanged(); }).catch((e) => setError(errorText(t, e))).finally(() => setBusy(null));
  };
  const pinned = status.tag === status.pinnedTag;
  const newer = latest && latest.tag !== status.tag ? latest : null;
  return (
    <section className="ab-updates">
      <h3>{t.up_title}</h3>
      <div className="ab-update">
        <p>
          <strong>{fill(t.up_app, { v: app })}</strong>
          <span className="small muted"> · {t.up_appNote}</span>
        </p>
        {appUpdate === null && <p className="small muted">{t.up_appCurrent}</p>}
        {appUpdate && <p className="small">{fill(t.up_appAvailable, { v: appUpdate.version, date: appUpdate.date ? ` (${appUpdate.date.slice(0, 10)})` : "" })}</p>}
        {appUpdate && <p className="small muted">{t.up_appHow}</p>}
        <div className="row">
          {appUpdate ? (
            <button className="btn small" disabled={!!busy} onClick={() => run("appInstall", api.appUpdateInstall, () => {})}>
              {busy === "appInstall" ? t.up_appInstalling : t.up_appInstall}
            </button>
          ) : (
            <button className="btn ghost small" disabled={!!busy} onClick={() => run("appCheck", api.appUpdateCheck, setAppUpdate)}>
              {busy === "appCheck" ? t.up_checking : t.up_appCheck}
            </button>
          )}
        </div>
      </div>
      <div className="ab-update">
        <p>
          <strong>{fill(t.up_gcsimInUse, { tag: status.tag })}</strong>
          <span className="small muted"> · {pinned ? t.up_gcsimPinned : t.up_gcsimAdopted}</span>
        </p>
        {latest && !newer && <p className="small muted">{t.up_current}</p>}
        {newer && <p className="small">{fill(t.up_available, { tag: newer.tag, mb: (newer.size / 1048576).toFixed(1), sha: newer.sha256.slice(0, 16) })}</p>}
        {newer && <p className="small muted">{t.up_how}</p>}
        <div className="row">
          {newer ? (
            <button className="btn small" disabled={!!busy} onClick={() => run("install", api.gcsimUpdate, (tag) => { setLatest(null); setNote(fill(t.up_done, { tag })); })}>
              {busy === "install" ? t.up_installing : t.up_install}
            </button>
          ) : (
            <button className="btn ghost small" disabled={!!busy} onClick={() => run("check", api.gcsimLatest, setLatest)}>
              {busy === "check" ? t.up_checking : t.up_check}
            </button>
          )}
          {!pinned && (
            <button className="btn ghost small" disabled={!!busy} onClick={() => run("back", api.gcsimUsePinned, () => setNote(fill(t.up_done, { tag: status.pinnedTag })))}>
              {fill(t.up_backTo, { tag: status.pinnedTag })}
            </button>
          )}
        </div>
      </div>
      <div className="ab-update">
        <p>
          <strong>{t.ab_rotations}</strong>
          <span className="small muted"> · {status.cached ? fill(t.ab_rotationsValue, { n: status.cached.toLocaleString(lang), date: new Date((status.fetchedAt ?? 0) * 1000).toLocaleDateString(lang) }) : t.ab_none}</span>
        </p>
        <div className="row">
          <button className="btn ghost small" disabled={!!busy} onClick={() => run("sync", api.kqmSync, () => {})}>
            {busy === "sync" ? (syncFetched > 0 ? `${t.gc_syncing} (${syncFetched.toLocaleString(lang)})` : t.gc_syncing) : t.up_rotationsSync}
          </button>
        </div>
      </div>
      {note && <p className="small" role="status">{note}</p>}
      {error && <p className="small error" role="alert">{error}</p>}
    </section>
  );
}
