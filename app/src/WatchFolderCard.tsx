import { useEffect, useState } from "react";
import { api, type WatchStatus } from "./api";
import { fill, type Strings } from "./i18n";

/** Optional folder-watcher control: lets players point M.I.G.A. at a local
 *  teyvat.me / Leyline export folder (or Downloads) for hands-free re-imports. */
export function WatchFolderCard({ t, onImportJson }: {
  t: Strings;
  onImportJson: (json: string, fileName?: string) => void;
}) {
  const [status, setStatus] = useState<WatchStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<string | null>(null);

  useEffect(() => {
    api.watchFolderGet?.().then(setStatus).catch(() => {});
  }, []);

  const pick = () => {
    setBusy(true);
    setNote(null);
    api.watchFolderPick?.()
      .then((s) => s && setStatus(s))
      .catch(() => {})
      .finally(() => setBusy(false));
  };

  const scanNow = () => {
    setBusy(true);
    setNote(null);
    api.watchFolderScanNow?.()
      .then((hit) => {
        if (!hit) {
          setNote(t.wf_noneFound);
          return;
        }
        onImportJson(hit.json, hit.fileName);
        api.watchFolderGet?.().then(setStatus).catch(() => {});
      })
      .catch(() => {})
      .finally(() => setBusy(false));
  };

  const clear = () => {
    setBusy(true);
    setNote(null);
    api.watchFolderClear?.()
      .then(() => setStatus({ folder: null, lastFile: null, lastImportedAt: null }))
      .catch(() => {})
      .finally(() => setBusy(false));
  };

  return (
    <div className="ab-update" style={{ marginTop: 12 }}>
      <p style={{ margin: "0 0 4px" }}><strong>{t.wf_title}</strong></p>
      <p className="small muted" style={{ margin: "0 0 8px" }}>{t.wf_desc}</p>
      {status?.folder && (
        <p className="small" style={{ margin: "0 0 6px", wordBreak: "break-all" }}>
          <span className="muted">{t.wf_watching} </span>
          <code>{status.folder}</code>
        </p>
      )}
      {status?.folder && status.lastFile && (
        <p className="small muted" style={{ margin: "0 0 8px" }}>
          {fill(t.wf_lastFile, { file: status.lastFile })}
        </p>
      )}
      {note && <p className="small warn" style={{ margin: "0 0 8px" }}>{note}</p>}
      <div className="row" style={{ marginTop: 0, flexWrap: "wrap", gap: 8 }}>
        <button className="btn ghost small" disabled={busy} onClick={pick}>
          {status?.folder ? t.wf_change : t.wf_choose}
        </button>
        {status?.folder && (
          <>
            <button className="btn small" disabled={busy} onClick={scanNow}>
              {t.wf_scanNow}
            </button>
            <button className="btn ghost small" disabled={busy} onClick={clear}>
              {t.wf_disable}
            </button>
          </>
        )}
      </div>
      <details className="method" style={{ marginTop: 10 }}>
        <summary>{t.wf_guideSummary}</summary>
        <div className="small muted" style={{ marginTop: 8, display: "flex", flexDirection: "column", gap: 8 }}>
          <div>
            <strong style={{ color: "var(--ink)" }}>{t.wf_guideStep1Title}</strong>
            <ul style={{ margin: "4px 0 0", paddingLeft: 18 }}>
              <li>{t.wf_guideStep1a}</li>
              <li>{t.wf_guideStep1b}</li>
            </ul>
            <button className="btn ghost small" style={{ marginTop: 6 }} onClick={() => api.openTeyvatMe().catch(() => {})}>
              {t.hm_openTeyvat}
            </button>
          </div>
          <div>
            <strong style={{ color: "var(--ink)" }}>{t.wf_guideStep2Title}</strong>
            <ul style={{ margin: "4px 0 0", paddingLeft: 18 }}>
              <li>{t.wf_guideStep2a}</li>
              <li>{t.wf_guideStep2b}</li>
              <li>{t.wf_guideStep2c}</li>
            </ul>
          </div>
          <div>
            <strong style={{ color: "var(--ink)" }}>{t.wf_guideSafetyTitle}</strong>
            <p style={{ margin: "4px 0 0" }}>{t.wf_guideSafety}</p>
          </div>
          <p style={{ margin: 0 }}>{t.wf_guideOptional}</p>
        </div>
      </details>
    </div>
  );
}
