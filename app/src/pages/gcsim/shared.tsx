import { runAdvice, type AdviceKind, type AdviceMode, type AdviceState } from "../../advice";
import { useAnalysisStore } from "../../analysis_store";
import { api, type Profile, type Why } from "../../api";
import { fill, tr, type Strings } from "../../i18n";
import { errorText, num } from "../../ui";

export const fmt = num;
export const pct = (x: number) => (x > 0 && x < 0.005 ? "< 1 %" : `${Math.round(x * 100)} %`);
/** Mean count per fight, as gcsim gives it (one decimal under 10). */
export const count = (n: number, lang: string) => (n >= 10 ? num(n, lang) : (Math.round(n * 10) / 10).toLocaleString(lang));

/** Every value gcsim measured, largest first. */
export const sorted = (m: Record<string, number>) => Object.entries(m).filter(([, v]) => v > 0).sort((a, b) => b[1] - a[1]);
export const reactionsOf = (p: Profile) => sorted(p.reactions);

/** Standard error of a mean measured over `n` fights. */
export const se = (sd: number | null, n: number) => (sd ?? 0) / Math.sqrt(Math.max(n, 1));

/** What gcsim measured before and after a change: DPS of each member, waits, and the
 *  final stats of the member changed. Values only, as gcsim gives them. */
export function WhyView({ t, lang, name, before, after }: {
  t: Strings; lang: string; name: (k: string) => string; before?: Why | null; after?: Why | null;
}) {
  if (!before || !after) return null;
  const chars = [...new Set([...Object.keys(before.characterDps), ...Object.keys(after.characterDps)])]
    .sort((a, b) => (after.characterDps[b] ?? 0) - (after.characterDps[a] ?? 0));
  const waits: [string, string, number, number][] = [];
  for (const c of new Set([...Object.keys(before.waits), ...Object.keys(after.waits)])) {
    for (const r of new Set([...Object.keys(before.waits[c] ?? {}), ...Object.keys(after.waits[c] ?? {})])) {
      const a = before.waits[c]?.[r] ?? 0, b = after.waits[c]?.[r] ?? 0;
      if (Math.max(a, b) >= 0.1) waits.push([c, r, a, b]);
    }
  }
  waits.sort((x, y) => Math.abs(y[3] - y[2]) - Math.abs(x[3] - x[2]));
  const stats = Object.keys({ ...before.stats, ...after.stats })
    .filter((k) => !k.startsWith("base_") && Math.abs((after.stats[k] ?? 0) - (before.stats[k] ?? 0)) >= 0.05);
  const val = (k: string, v: number) => (k.endsWith("_") ? `${v.toLocaleString(lang, { maximumFractionDigits: 1 })} %` : num(v, lang));
  const secs = (v: number) => `${v.toLocaleString(lang, { maximumFractionDigits: 1 })} s`;
  const diff = (a: number, b: number, f: (v: number) => string, invert = false) => {
    const d = b - a;
    const good = invert ? d < 0 : d > 0;
    const bad = invert ? d > 0 : d < 0;
    return <span className={good ? "up" : bad ? "down" : "muted"}>{d >= 0 ? "+" : "−"}{f(Math.abs(d))}</span>;
  };
  return (
    <details className="why">
      <summary>{t.why_title}</summary>
      <table className="why-table small">
        <thead><tr><th>{t.why_dps}</th><th>{t.why_before}</th><th>{t.why_after}</th><th /></tr></thead>
        <tbody>
          {chars.map((c) => {
            const a = before.characterDps[c] ?? 0, b = after.characterDps[c] ?? 0;
            return <tr key={c}><td>{name(c)}</td><td>{num(a, lang)}</td><td>{num(b, lang)}</td><td>{diff(a, b, (v) => num(v, lang))}</td></tr>;
          })}
        </tbody>
        {waits.length > 0 && (
          <>
            <thead><tr><th>{t.why_waits}</th><th /><th /><th /></tr></thead>
            <tbody>
              {waits.map(([c, r, a, b]) => (
                <tr key={c + r}><td>{name(c)} · {tr(t, `why_wait_${r}`)}</td><td>{secs(a)}</td><td>{secs(b)}</td><td>{diff(a, b, secs, true)}</td></tr>
              ))}
            </tbody>
          </>
        )}
        {stats.length > 0 && (
          <>
            <thead><tr><th>{t.why_stats}</th><th /><th /><th /></tr></thead>
            <tbody>
              {stats.map((k) => {
                const a = before.stats[k] ?? 0, b = after.stats[k] ?? 0;
                return <tr key={k}><td>{tr(t, `stat_${k}`)}</td><td>{val(k, a)}</td><td>{val(k, b)}</td><td>{diff(a, b, (v) => val(k, v))}</td></tr>;
              })}
            </tbody>
          </>
        )}
      </table>
      <p className="small muted">{t.why_note}</p>
    </details>
  );
}

/** Run button, progress, error and date of an advice test (state kept by `advice.ts`). */
export function AdviceControls({ t, lang, kind, entryId, state, label, name, mode }: {
  t: Strings; lang: string; kind: AdviceKind; entryId: string; state: AdviceState<unknown> & { busy: boolean }; label: string; name: (k: string) => string; mode?: AdviceMode;
}) {
  const { result, running, progress, error, created, busy } = state;
  const { busy: analysisBusy } = useAnalysisStore();
  const locked = busy || !!analysisBusy;
  return (
    <>
      {!result && !running && <button className="btn" disabled={locked} onClick={() => runAdvice(kind, entryId, mode)}>{label}</button>}
      {running && (
        <div className="gc-progress">
          <div className="tm-track"><div className="tm-fill" style={{ width: `${progress ? (progress.done / Math.max(progress.total, 1)) * 100 : 0}%` }} /></div>
          {progress && <span className="small">{Math.round((progress.done / Math.max(progress.total, 1)) * 100)} % · {fill(t.gc_progress, { done: progress.done, total: progress.total })}</span>}
          <button className="btn ghost small" onClick={() => api.gcsimCancel("advice")}>{t.gc_cancel}</button>
        </div>
      )}
      {error != null && <p className="small warn">{errorText(t, error, name)}</p>}
      {result != null && !running && <p className="small muted margin-explain">{t.margin_explain}</p>}
      {result != null && !running && (
        <div className="adv-meta small muted">
          {created && <span>{fill(t.adv_measuredOn, { date: new Date(created * 1000).toLocaleString(lang, { dateStyle: "short", timeStyle: "short" }) })}</span>}
          <button className="btn ghost small" disabled={locked} onClick={() => runAdvice(kind, entryId, mode)}>{t.adv_rerun}</button>
        </div>
      )}
    </>
  );
}
