import { listen } from "@tauri-apps/api/event";
import { useEffect, useMemo, useState } from "react";
import { api, type GcsimStatus, type ImportView, type Ranked, type SavedAnalysis, type SimView } from "../api";
import { fill, type Strings } from "../i18n";

interface Props {
  t: Strings;
  lang: "fr" | "en";
  view: ImportView | null;
  /** Show only teams with this character (from a character sheet). */
  withCharacter?: string | null;
}

const fmt = (n: number, lang: string) => Math.round(n).toLocaleString(lang);
const WAIT_LABEL: Record<string, string> = {
  insufficient_energy: "gc_waitEnergy", skill_cd: "gc_waitSkill", burst_cd: "gc_waitBurst",
  swap_cd: "gc_waitSwap", dash_cd: "gc_waitDash", insufficient_stamina: "gc_waitStamina",
};

/** Your best teams: every published community rotation you can field, replayed by
 *  gcsim with your own builds, ranked by your DPS (docs/PLAN.md, phase 1). */
export function Gcsim({ t, lang, view, withCharacter = null }: Props) {
  const [status, setStatus] = useState<GcsimStatus | null>(null);
  const [saved, setSaved] = useState<SavedAnalysis | null>(null);
  const [busy, setBusy] = useState<"install" | "sync" | "analyze" | null>(null);
  const [progress, setProgress] = useState<{ done: number; total: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [withChar, setWithChar] = useState<string>(withCharacter ?? "");
  useEffect(() => { setWithChar(withCharacter ?? ""); }, [withCharacter]);
  const [limit, setLimit] = useState(10);
  const [open, setOpen] = useState<string | null>(null);
  const [precise, setPrecise] = useState<Record<string, SimView>>({});
  const [running, setRunning] = useState<string | null>(null);

  const refresh = () => Promise.all([
    api.gcsimStatus().then(setStatus),
    api.gcsimAnalysis().then(setSaved),
  ]).catch((e) => setError(String(e)));
  useEffect(() => { refresh(); }, [view]);
  useEffect(() => {
    const un = listen<{ done: number; total: number }>("gcsim-progress", (e) => setProgress(e.payload));
    return () => { un.then((f) => f()); };
  }, []);

  const name = (k: string) => view?.names[k] ?? k;
  const act = (what: "install" | "sync" | "analyze", f: () => Promise<unknown>) => {
    setBusy(what);
    setError(null);
    setProgress(null);
    f().then(refresh).catch((e) => setError(String(e))).finally(() => { setBusy(null); setProgress(null); });
  };
  const runPrecise = (id: string) => {
    setRunning(id);
    api.gcsimSimulate(id).then((r) => setPrecise((x) => ({ ...x, [id]: r }))).catch((e) => setError(String(e))).finally(() => setRunning(null));
  };

  const ranked = saved?.analysis.ranked ?? [];
  const chars = useMemo(() => [...new Set(ranked.flatMap((r) => r.team))].sort((a, b) => name(a).localeCompare(name(b), lang)),
    [ranked, view]); // eslint-disable-line react-hooks/exhaustive-deps
  const shown = ranked.filter((r) => !withChar || r.team.includes(withChar));
  const top = shown.slice(0, limit === 0 ? shown.length : limit);
  const best = top[0]?.dps ?? 1;

  if (!view) return <div className="empty-state"><p>{t.gc_noAccount}</p></div>;
  if (!status) return null;

  const ready = status.installed && status.cached > 0;
  const minutes = Math.max(1, Math.round((progress?.total ?? 1100) * 0.5 / 60));

  return (
    <div className="gcsim-page">
      <header className="gc-hero">
        <div>
          <h2 className="section-title">{t.gc_heroTitle}</h2>
          <p className="small">{t.gc_heroText}</p>
        </div>
        <span className="nature-badge">gcsim</span>
      </header>

      {/* Setup: three steps, each with its own consent. */}
      <section className="gc-steps">
        <Step n={1} done={status.installed} title={t.gc_step1}
          text={status.installed ? fill(t.gc_installed, { tag: status.tag }) : fill(t.gc_installAsk, { tag: status.tag, mb: (status.size / 1048576).toFixed(1) })}
          action={!status.installed ? <button className="btn" disabled={!!busy} onClick={() => act("install", api.gcsimInstall)}>{busy === "install" ? t.gc_installing : t.gc_install}</button> : null} />
        <Step n={2} done={status.cached > 0} title={t.gc_step2}
          text={status.cached ? fill(t.gc_cached, { n: status.cached.toLocaleString(lang), date: new Date((status.fetchedAt ?? 0) * 1000).toLocaleDateString(lang) }) : t.gc_syncAsk}
          action={<button className={status.cached ? "btn ghost small" : "btn"} disabled={!!busy} onClick={() => act("sync", api.kqmSync)}>{busy === "sync" ? t.gc_syncing : status.cached ? t.gc_resync : t.gc_sync}</button>} />
        <Step n={3} done={!!saved?.current} title={t.gc_step3}
          text={saved ? (saved.current ? fill(t.gc_analysisDone, { n: saved.analysis.ranked.length, date: new Date(saved.created * 1000).toLocaleDateString(lang) }) : t.gc_analysisStale) : fill(t.gc_analysisAsk, { min: minutes })}
          action={ready ? <button className={saved?.current ? "btn ghost small" : "btn"} disabled={!!busy} onClick={() => act("analyze", api.gcsimAnalyze)}>{busy === "analyze" ? t.gc_analyzing : saved ? t.gc_reanalyze : t.gc_analyze}</button> : null} />
      </section>

      {busy === "analyze" && progress && (
        <div className="gc-progress">
          <div className="bar-track"><div className="bar-fill r5" style={{ width: `${(progress.done / Math.max(progress.total, 1)) * 100}%` }} /></div>
          <span className="small">{fill(t.gc_progress, { done: progress.done, total: progress.total })}</span>
        </div>
      )}
      {error && <p className="small warn">{error}</p>}

      {ranked.length > 0 && (
        <section>
          <div className="gc-filters">
            <label className="field inline">
              <span className="muted small">{t.gc_with}</span>
              <select className="select" value={withChar} onChange={(e) => setWithChar(e.target.value)}>
                <option value="">{t.gc_anyone}</option>
                {chars.map((k) => <option key={k} value={k}>{name(k)}</option>)}
              </select>
            </label>
            <label className="field inline">
              <span className="muted small">{t.gc_show}</span>
              <select className="select" value={limit} onChange={(e) => setLimit(Number(e.target.value))}>
                {[10, 25, 50, 0].map((n) => <option key={n} value={n}>{n ? fill(t.gc_topN, { n }) : t.gc_all}</option>)}
              </select>
            </label>
            <span className="muted small">{fill(t.gc_count, { n: shown.length })}</span>
          </div>
          <p className="muted small">{fill(t.gc_method, { it: saved?.iterations ?? 30 })}</p>

          <ol className="gc-ranking">
            {top.map((r, i) => (
              <TeamCard key={r.entryId} r={r} rank={i + 1} best={best} t={t} lang={lang} name={name}
                open={open === r.entryId} onToggle={() => setOpen(open === r.entryId ? null : r.entryId)}
                precise={precise[r.entryId]} running={running === r.entryId} onPrecise={() => runPrecise(r.entryId)} />
            ))}
          </ol>
          {saved && saved.analysis.failed + saved.analysis.timedOut > 0 && <p className="muted small">{fill(t.gc_failed, { n: saved.analysis.failed + saved.analysis.timedOut })}</p>}
          {saved && Object.keys(saved.analysis.unequipped).length > 0 && (
            <div className="gc-unlock">
              <strong>{t.gc_unlockTitle}</strong>
              <p className="muted small">{t.gc_unlockText}</p>
              <ul>
                {Object.entries(saved.analysis.unequipped).sort((a, b) => b[1] - a[1]).slice(0, 8).map(([k, n]) => (
                  <li key={k}>{fill(t.gc_unlockItem, { name: name(k), n })}</li>
                ))}
              </ul>
            </div>
          )}
        </section>
      )}
    </div>
  );
}

function Step({ n, done, title, text, action }: { n: number; done: boolean; title: string; text: string; action: React.ReactNode }) {
  return (
    <div className={`gc-step ${done ? "done" : ""}`}>
      <span className="gc-step-n">{done ? "✓" : n}</span>
      <div className="gc-step-body">
        <strong>{title}</strong>
        <p className="small muted">{text}</p>
      </div>
      {action}
    </div>
  );
}

interface CardProps {
  r: Ranked; rank: number; best: number; t: Strings; lang: string; name: (k: string) => string;
  open: boolean; onToggle: () => void; precise?: SimView; running: boolean; onPrecise: () => void;
}

function TeamCard({ r, rank, best, t, lang, name, open, onToggle, precise, running, onPrecise }: CardProps) {
  const dps = precise?.result.dps.mean ?? r.dps;
  const sd = precise?.result.dps.sd ?? r.sd;
  const perChar: [string, number][] = precise
    ? Object.entries(precise.result.characterDps).map(([k, s]) => [r.team.find((x) => x.toLowerCase() === k) ?? k, s.mean])
    : Object.entries(r.characterDps);
  const waits = Object.entries(r.waits).flatMap(([k, w]) =>
    Object.entries(w).filter(([, s]) => s >= 0.5).map(([why, s]) => ({ k, why, s })));
  return (
    <li className={`gc-card ${open ? "open" : ""}`}>
      <button className="gc-card-head" onClick={onToggle}>
        <span className={`gc-rank ${rank <= 3 ? "podium" : ""}`}>#{rank}</span>
        <span className="gc-members">{r.team.map((k) => <span key={k} className="gc-member mine">{name(k)}</span>)}</span>
        <span className="gc-dps">
          <span className="gc-dps-value">{fmt(dps, lang)}</span>
          <span className="muted small"> DPS ± {fmt(sd, lang)}</span>
        </span>
      </button>
      <div className="bar-track"><div className="bar-fill r5" style={{ width: `${(dps / Math.max(best, 1)) * 100}%` }} /></div>

      {open && (
        <div className="gc-detail">
          <p className="small">
            {fill(t.gc_rotationBy, { who: r.submitter, n: r.variants })}
            {r.description && <><br /><em className="muted">{r.description.slice(0, 240)}</em></>}
          </p>
          <div className="rot-shares">
            {perChar.sort((a, b) => b[1] - a[1]).map(([k, v]) => (
              <div key={k} className="rot-share">
                <span className="rot-name">{name(k)}</span>
                <div className="bar-track"><div className="bar-fill r5" style={{ width: `${(v / Math.max(dps, 1)) * 100}%` }} /></div>
                <span className="num">{fmt(v, lang)} · {Math.round((v / Math.max(dps, 1)) * 100)} %</span>
              </div>
            ))}
          </div>
          {waits.length > 0 && (
            <ul className="small warn gc-waits">
              {waits.map((w) => <li key={w.k + w.why}>{fill((t as Record<string, string>)[WAIT_LABEL[w.why] ?? ""] ?? w.why, { name: name(w.k), s: w.s.toFixed(1) })}</li>)}
            </ul>
          )}
          <p className="small">{fill(t.gc_vsPublishedBuilds, { dps: fmt(r.publishedDps, lang) })}</p>
          <div className="row">
            {precise
              ? <span className="small ok">{fill(t.gc_preciseDone, { it: precise.result.iterations })}</span>
              : <button className="btn small" disabled={running} onClick={onPrecise}>{running ? t.gc_running : t.gc_precise}</button>}
          </div>
        </div>
      )}
    </li>
  );
}
