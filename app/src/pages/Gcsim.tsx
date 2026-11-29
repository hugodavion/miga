import { useEffect, useState } from "react";
import { api, type GcsimStatus, type ImportView, type SimView, type TeamOption } from "../api";
import { fill, type Strings } from "../i18n";

interface Props {
  t: Strings;
  lang: "fr" | "en";
  view: ImportView | null;
}

const fmt = (n: number, lang: string) => Math.round(n).toLocaleString(lang);

/** Phase 1 of docs/PLAN.md: community rotations simulated by gcsim with the player's builds. */
export function Gcsim({ t, lang, view }: Props) {
  const [status, setStatus] = useState<GcsimStatus | null>(null);
  const [teams, setTeams] = useState<TeamOption[] | null>(null);
  const [minOwned, setMinOwned] = useState(4);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [results, setResults] = useState<Record<string, SimView>>({});
  const [running, setRunning] = useState<string | null>(null);

  const refresh = () => api.gcsimStatus().then(setStatus).catch((e) => setError(String(e)));
  useEffect(() => { refresh(); }, []);
  useEffect(() => {
    if (!view || !status?.cached) return;
    api.kqmTeams(minOwned).then(setTeams).catch((e) => setError(String(e)));
  }, [view, status?.cached, minOwned]);

  const name = (k: string) => view?.names[k] ?? k.charAt(0).toUpperCase() + k.slice(1);
  const step = (label: string, f: () => Promise<unknown>) => {
    setBusy(label);
    setError(null);
    f().then(refresh).catch((e) => setError(String(e))).finally(() => setBusy(null));
  };
  const simulate = (id: string) => {
    setRunning(id);
    setError(null);
    api.gcsimSimulate(id)
      .then((r) => setResults((x) => ({ ...x, [id]: r })))
      .catch((e) => setError(String(e)))
      .finally(() => setRunning(null));
  };

  if (!view) return <div className="empty-state"><p>{t.gc_noAccount}</p></div>;
  if (!status) return null;

  return (
    <div className="gcsim-page">
      <section className="card">
        <h2 className="section-title">{t.gc_title}</h2>
        <p className="small">{t.gc_intro}</p>

        {!status.installed ? (
          <div className="consent">
            <p className="small">{fill(t.gc_installAsk, { tag: status.tag, mb: (status.size / 1048576).toFixed(1) })}</p>
            <p className="muted small mono">{status.url}<br />SHA-256 {status.sha256}</p>
            <button className="btn" disabled={!!busy} onClick={() => step("install", api.gcsimInstall)}>
              {busy === "install" ? t.gc_installing : t.gc_install}
            </button>
          </div>
        ) : (
          <p className="small ok">{fill(t.gc_installed, { tag: status.tag })}</p>
        )}

        <div className="consent">
          <p className="small">
            {status.cached
              ? fill(t.gc_cached, { n: status.cached, date: new Date((status.fetchedAt ?? 0) * 1000).toLocaleDateString(lang) })
              : t.gc_syncAsk}
          </p>
          <button className="btn ghost" disabled={!!busy} onClick={() => step("sync", api.kqmSync)}>
            {busy === "sync" ? t.gc_syncing : status.cached ? t.gc_resync : t.gc_sync}
          </button>
        </div>
        {error && <p className="small warn">{error}</p>}
      </section>

      {status.cached > 0 && (
        <section className="card">
          <div className="rot-head">
            <h2 className="section-title">{t.gc_teams}</h2>
            <label className="field inline">
              <span className="muted small">{t.gc_minOwned}</span>
              <select className="select tiny" value={minOwned} onChange={(e) => setMinOwned(Number(e.target.value))}>
                {[4, 3, 2].map((n) => <option key={n} value={n}>{fill(t.gc_ofFour, { n })}</option>)}
              </select>
            </label>
          </div>
          <p className="muted small">{t.gc_teamsNote}</p>
          {teams && teams.length === 0 && <p className="small">{t.gc_noTeams}</p>}
          <div className="gc-list">
            {teams?.map((o) => {
              const r = results[o.best.id];
              return (
                <div key={o.best.id} className="gc-team">
                  <div className="gc-members">
                    {o.team.map((k, i) => (
                      <span key={k} className={`gc-member ${o.owned[i] ? "mine" : "not-mine"}`} title={o.owned[i] ? t.gc_yours : t.gc_notYours}>{name(k)}</span>
                    ))}
                  </div>
                  <p className="muted small">
                    {fill(t.gc_published, { dps: fmt(o.best.publishedDps, lang), who: o.best.submitter, n: o.variants })}
                    {o.best.description && <> — <em>{o.best.description.slice(0, 160)}</em></>}
                  </p>
                  {r ? (
                    <div className="gc-result">
                      <span className="rot-dps-label">{t.gc_yourDps}</span>
                      <span className="rot-dps-value">{fmt(r.result.dps.mean, lang)}</span>
                      <span className="muted small"> ± {fmt(r.result.dps.sd, lang)} · {fill(t.gc_vsPublished, { pct: ((r.result.dps.mean / r.entry.publishedDps - 1) * 100).toFixed(0) })}</span>
                      <div className="rot-shares">
                        {Object.entries(r.result.characterDps).map(([k, s]) => (
                          <div key={k} className="rot-share">
                            <span className="rot-name">{name(r.yours.find((y) => y.toLowerCase() === k) ?? k)}</span>
                            <div className="bar-track"><div className="bar-fill r5" style={{ width: `${(s.mean / Math.max(r.result.dps.mean, 1)) * 100}%` }} /></div>
                            <span className="num">{fmt(s.mean, lang)}</span>
                          </div>
                        ))}
                      </div>
                      {r.publishedBuilds.length > 0 && <p className="small warn">{fill(t.gc_keptPublished, { names: r.publishedBuilds.map(name).join(", ") })}</p>}
                      <p className="muted small">{fill(t.gc_meta, { it: r.result.iterations, s: r.result.duration.toFixed(0), v: r.result.simVersion })}</p>
                    </div>
                  ) : (
                    <button className="btn small" disabled={!status.installed || running !== null} onClick={() => simulate(o.best.id)}>
                      {running === o.best.id ? t.gc_running : t.gc_simulate}
                    </button>
                  )}
                </div>
              );
            })}
          </div>
        </section>
      )}
    </div>
  );
}
