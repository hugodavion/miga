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
    </div>
  );
}
