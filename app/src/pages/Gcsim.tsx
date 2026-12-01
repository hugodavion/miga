import { listen } from "@tauri-apps/api/event";
import { useEffect, useMemo, useState } from "react";
import { api, type GcsimStatus, type ImportView, type ArtifactAdvice, type SetAdvice, type SetTrial, type MemberWeapons, type StepGain, type Profile, type Ranked, type SavedAnalysis, type SimView, type WeaponTrial } from "../api";
import { fill, tr, type Strings } from "../i18n";
import { errorText, num, problemText } from "../ui";
import { auraName, elementName, reactionName } from "../names";

interface Props {
  t: Strings;
  lang: "fr" | "en";
  view: ImportView | null;
  /** Show only teams with this character (from a character sheet). */
  withCharacter?: string | null;
  /** Team to show first (from the home page). */
  entryId?: string | null;
}

const fmt = num;
const pct = (x: number) => (x > 0 && x < 0.005 ? "< 1 %" : `${Math.round(x * 100)} %`);
/** Mean count per fight, as gcsim gives it (one decimal under 10). */
const count = (n: number, lang: string) => (n >= 10 ? num(n, lang) : (Math.round(n * 10) / 10).toLocaleString(lang));
const PAGE = 25;
const WAIT_LABEL: Record<string, string> = {
  insufficient_energy: "gc_waitEnergy", skill_cd: "gc_waitSkill", burst_cd: "gc_waitBurst",
  swap_cd: "gc_waitSwap", dash_cd: "gc_waitDash", insufficient_stamina: "gc_waitStamina",
};

/** Every value gcsim measured, largest first. */
const sorted = (m: Record<string, number>) => Object.entries(m).filter(([, v]) => v > 0).sort((a, b) => b[1] - a[1]);
const reactionsOf = (p: Profile) => sorted(p.reactions);

/** Your best teams: every published community rotation you can field, replayed by
 *  gcsim with your own builds, ranked by your DPS (docs/PLAN.md, phase 1). */
export function Gcsim({ t, lang, view, withCharacter = null, entryId = null }: Props) {
  const [status, setStatus] = useState<GcsimStatus | null>(null);
  const [saved, setSaved] = useState<SavedAnalysis | null>(null);
  const [busy, setBusy] = useState<"install" | "sync" | "analyze" | null>(null);
  const [progress, setProgress] = useState<{ done: number; total: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [withChar, setWithChar] = useState<string>(withCharacter ?? "");
  useEffect(() => { setWithChar(withCharacter ?? ""); }, [withCharacter]);
  const [shownCount, setShownCount] = useState(PAGE);
  const [selected, setSelected] = useState<string | null>(entryId);
  useEffect(() => { setSelected(entryId); }, [entryId]);
  const [precise, setPrecise] = useState<Record<string, SimView>>({});
  const [running, setRunning] = useState<string | null>(null);

  const refresh = () => Promise.all([
    api.gcsimStatus().then(setStatus),
    api.gcsimAnalysis().then(setSaved),
  ]).catch((e) => setError(errorText(t, e)));
  useEffect(() => { refresh(); }, [view]);
  useEffect(() => {
    const un = listen<{ done: number; total: number }>("gcsim-progress", (e) => setProgress(e.payload));
    return () => { un.then((f) => f()); };
  }, []);

  const name = (k: string) => view?.names[k] ?? k;
  const element = useMemo(() => Object.fromEntries((view?.audit.characters ?? []).map((c) => [c.key, c.element ?? ""])), [view]);
  const act = (what: "install" | "sync" | "analyze", f: () => Promise<unknown>) => {
    setBusy(what);
    // A new analysis replaces the precise runs of the old one.
    if (what === "analyze") setPrecise({});
    setError(null);
    setProgress(null);
    f().then(refresh).catch((e) => setError(errorText(t, e, name))).finally(() => { setBusy(null); setProgress(null); });
  };
  const runPrecise = (id: string) => {
    setRunning(id);
    api.gcsimSimulate(id).then((r) => setPrecise((x) => ({ ...x, [id]: r }))).catch((e) => setError(errorText(t, e, name))).finally(() => setRunning(null));
  };

  const ranked = saved?.analysis.ranked ?? [];
  const [targets, setTargets] = useState(1);
  // Ranks within each number of targets (the ranking lists 1 target first, then 2…).
  const rankOf = useMemo(() => {
    const seen = new Map<number, number>();
    return new Map(ranked.map((r) => {
      const n = (seen.get(r.targets ?? 1) ?? 0) + 1;
      seen.set(r.targets ?? 1, n);
      return [r.entryId, n];
    }));
  }, [ranked]);
  const targetCounts = useMemo(() => {
    const m = new Map<number, number>();
    for (const r of ranked) m.set(r.targets ?? 1, (m.get(r.targets ?? 1) ?? 0) + 1);
    return [...m.entries()].sort((a, b) => a[0] - b[0]);
  }, [ranked]);
  const chars = useMemo(() => [...new Set(ranked.flatMap((r) => r.team))].sort((a, b) => name(a).localeCompare(name(b), lang)),
    [ranked, view]); // eslint-disable-line react-hooks/exhaustive-deps
  const filtered = ranked.filter((r) => (r.targets ?? 1) === targets && (!withChar || r.team.includes(withChar)));
  const list = filtered.slice(0, shownCount);
  const best = filtered[0]?.dps ?? 1;
  const current = filtered.find((r) => r.entryId === selected) ?? filtered[0] ?? null;

  if (!view) return <div className="empty-state"><p>{t.gc_noAccount}</p></div>;
  if (!status) return null;

  const ready = status.installed && status.cached > 0;
  const setupDone = ready && !!saved?.current;
  const analyzeButton = ready && (
    <button className={setupDone ? "btn ghost small" : "btn"} disabled={!!busy} onClick={() => act("analyze", api.gcsimAnalyze)}>
      {busy === "analyze" ? t.gc_analyzing : saved ? t.gc_reanalyze : t.gc_analyze}
    </button>
  );

  return (
    <div className="tm-page">
      <header className="tm-head">
        <div>
          <p className="muted">{ranked.length ? fill(t.gc_heroCount, { n: ranked.length }) : t.gc_heroText}</p>
        </div>
        {setupDone && (
          <div className="tm-head-side">
            <span className="small muted">{fill(t.gc_analysisDone, { n: ranked.length, date: new Date(saved!.created * 1000).toLocaleDateString(lang) })} {fill(t.gc_metaRanking, { it: saved!.iterations, n: ranked.filter((r) => (r.targets ?? 1) === targets && r.iterations > saved!.iterations).length })}{saved!.analysis.reused ? " " + fill(t.gc_reused, { n: saved!.analysis.reused, total: saved!.analysis.simulated }) : ""}</span>
            {analyzeButton}
          </div>
        )}
      </header>

      {!setupDone && (
        <section className="gc-steps">
          <Step n={1} done={status.installed} title={t.gc_step1}
            text={status.installed ? fill(t.gc_installed, { tag: status.tag }) : fill(t.gc_installAsk, { tag: status.tag, mb: (status.size / 1048576).toFixed(1) })}
            action={!status.installed ? <button className="btn" disabled={!!busy} onClick={() => act("install", api.gcsimInstall)}>{busy === "install" ? t.gc_installing : t.gc_install}</button> : null} />
          <Step n={2} done={status.cached > 0} title={t.gc_step2}
            text={status.cached ? fill(t.gc_cached, { n: status.cached.toLocaleString(lang), date: new Date((status.fetchedAt ?? 0) * 1000).toLocaleDateString(lang) }) : t.gc_syncAsk}
            action={<button className={status.cached ? "btn ghost small" : "btn"} disabled={!!busy} onClick={() => act("sync", api.kqmSync)}>{busy === "sync" ? t.gc_syncing : status.cached ? t.gc_resync : t.gc_sync}</button>} />
          <Step n={3} done={!!saved?.current} title={t.gc_step3}
            text={saved ? (saved.current ? fill(t.gc_analysisDone, { n: saved.analysis.ranked.length, date: new Date(saved.created * 1000).toLocaleDateString(lang) }) : t.gc_analysisStale) : t.gc_analysisAsk}
            action={analyzeButton || null} />
        </section>
      )}

      {status.cached > 0 && !status.durationsKnown && (
        <div className="tm-unlock">
          <strong>{t.gc_durationsTitle}</strong>
          <p className="small muted">{t.gc_durationsText}</p>
          <button className="btn small" disabled={!!busy} onClick={() => act("sync", api.kqmSync)}>{busy === "sync" ? t.gc_syncing : t.gc_resync}</button>
        </div>
      )}

      {busy === "analyze" && progress && (
        <div className="gc-progress">
          <div className="tm-track"><div className="tm-fill" style={{ width: `${(progress.done / Math.max(progress.total, 1)) * 100}%` }} /></div>
          <span className="small">{fill(t.gc_progress, { done: progress.done, total: progress.total })}</span>
          <button className="btn ghost small" onClick={() => api.gcsimCancel()}>{t.gc_cancel}</button>
        </div>
      )}
      {error && <p className="small warn">{error}</p>}

      {ranked.length > 0 && (
        <>
          <div className="tm-filters">
            {targetCounts.length > 1 && (
              <div className="segmented" role="group" aria-label={t.gc_targets}>
                {targetCounts.map(([n, c]) => (
                  <button key={n} className={targets === n ? "on" : ""} aria-pressed={targets === n}
                    onClick={() => { setTargets(n); setSelected(null); setShownCount(PAGE); }}>
                    {fill(n === 1 ? t.gc_oneTarget : t.gc_nTargets, { n })} ({c})
                  </button>
                ))}
              </div>
            )}
            <label className="tm-with">
              <strong>{t.gc_with}</strong>
              <select className="select narrow" value={withChar} onChange={(e) => { setWithChar(e.target.value); setShownCount(PAGE); }}>
                <option value="">{t.gc_anyone}</option>
                {chars.map((k) => <option key={k} value={k}>{name(k)}</option>)}
              </select>
            </label>
            <span className="small muted">{fill(t.gc_count, { n: filtered.length })}</span>
          </div>
          {saved && !saved.current && <p className="small warn">{t.gc_analysisStale}</p>}

          <div className="tm-layout">
            <section className="tm-list" aria-label={t.gc_ranking}>
              {filtered.length === 0 && <p className="tm-empty">{t.gc_noMatch}</p>}
              <ol>
                {list.map((r) => (
                  <li key={r.entryId}>
                    <TeamRow r={r} rank={rankOf.get(r.entryId) ?? 0} best={best} t={t} lang={lang} name={name} element={element}
                      on={current?.entryId === r.entryId} onPick={() => setSelected(r.entryId)} />
                  </li>
                ))}
              </ol>
              {filtered.length > list.length && (
                <button className="btn ghost small" onClick={() => setShownCount(shownCount + PAGE)}>{fill(t.gc_more, { n: Math.min(PAGE, filtered.length - list.length) })}</button>
              )}
              <p className="small muted">{t.gc_listLegend}</p>

              {saved && Object.keys(saved.analysis.unequipped).length > 0 && (
                <div className="tm-unlock">
                  <strong>{t.gc_unlockTitle}</strong>
                  <p className="muted small">{t.gc_unlockText}</p>
                  <ul>
                    {Object.entries(saved.analysis.unequipped).sort((a, b) => b[1] - a[1]).slice(0, 8).map(([k, n]) => (
                      <li key={k}><span className="tm-name" style={{ borderColor: `var(--${element[k] || "ash"}, var(--ash))` }}>{name(k)}</span> <span className="tm-plus">+{n}</span></li>
                    ))}
                  </ul>
                </div>
              )}
              {saved && saved.analysis.failed + saved.analysis.timedOut > 0 && <p className="muted small">{fill(t.gc_failed, { n: saved.analysis.failed + saved.analysis.timedOut })}</p>}
            </section>

            {current && (
              <TeamDetail r={current} rank={rankOf.get(current.entryId) ?? 0} t={t} lang={lang} name={name} element={element}
                precise={precise[current.entryId]} running={running === current.entryId} onPrecise={() => runPrecise(current.entryId)}
                others={filtered.filter((x) => x.entryId !== current.entryId)} rankOf={rankOf} />
            )}
          </div>
        </>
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

const carryOf = (r: Ranked) => Object.entries(r.characterDps).sort((a, b) => b[1] - a[1])[0]?.[0];
/** Reactions shown on a list row (the detail shows them all). */
const ROW_REACTIONS = 3;

interface RowProps {
  r: Ranked; rank: number; best: number; t: Strings; lang: string; name: (k: string) => string;
  element: Record<string, string>; on: boolean; onPick: () => void;
}

function TeamRow({ r, rank, best, t, lang, name, element, on, onPick }: RowProps) {
  const carry = carryOf(r);
  const reactions = reactionsOf(r.profile);
  const known = Object.keys(r.profile.elements).length > 0;
  return (
    <button className={`tm-row ${on ? "on" : ""}`} aria-current={on} onClick={onPick}>
      <span className={`tm-medal m${rank}`}>{rank}</span>
      <span className="tm-names">
        {r.team.map((k) => (
          <span key={k} className={`tm-name ${k === carry ? "carry" : ""}`} style={{ borderColor: `var(--${element[k] || "ash"}, var(--ash))` }}>{name(k)}</span>
        ))}
      </span>
      <span className="tm-dps">{fmt(r.dps / (r.targets ?? 1), lang)}</span>
      <span className="tm-measures small">
        {!known ? <span className="muted">{t.gc_noMeasures}</span>
          : reactions.length === 0 ? <span className="muted">{t.gc_noReaction}</span>
          : <>
            {reactions.slice(0, ROW_REACTIONS).map(([k, n]) => (
              <span key={k} className="tm-measure">{reactionName(t, k)} <strong>{count(n, lang)}</strong></span>
            ))}
            <span className="muted">{t.gc_perFight}{reactions.length > ROW_REACTIONS ? ` · +${reactions.length - ROW_REACTIONS}` : ""}</span>
          </>}
      </span>
      <span className="small muted tm-dps-unit">DPS</span>
      <span className="tm-track thin"><span className="tm-fill" style={{ width: `${(r.dps / Math.max(best, 1)) * 100}%` }} /></span>
    </button>
  );
}

/** Standard error of a mean measured over `n` fights. */
const se = (sd: number | null, n: number) => (sd ?? 0) / Math.sqrt(Math.max(n, 1));

/** Every owned weapon tried on each member with the team's rotation (gcsim). */
/** `only`: show this member alone (the character sheet); `caption`: which team it is measured in. */
export function WeaponTest({ t, lang, entryId, name, only, caption }: { t: Strings; lang: string; entryId: string; name: (k: string) => string; only?: string; caption?: string }) {
  const [result, setResult] = useState<Record<string, MemberWeapons[]>>({});
  const [running, setRunning] = useState<string | null>(null);
  const [progress, setProgress] = useState<{ done: number; total: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  useEffect(() => {
    const un = listen<{ kind: string; entryId: string; done: number; total: number }>("gcsim-advice-progress", (e) => e.payload.kind === "weapons" && setProgress(e.payload));
    return () => { un.then((f) => f()); };
  }, []);
  useEffect(() => { setError(null); setOpen(null); }, [entryId]);
  const run = () => {
    setRunning(entryId);
    setError(null);
    setProgress(null);
    api.gcsimWeapons(entryId)
      .then((m) => setResult((x) => ({ ...x, [entryId]: m })))
      .catch((e) => setError(errorText(t, e, name)))
      .finally(() => { setRunning(null); setProgress(null); });
  };
  const members = result[entryId]?.filter((m) => !only || m.character === only);
  const label = (w: WeaponTrial) => `${name(w.weapon)} R${w.refinement} · ${fill(t.ro_level, { n: w.level })}`;
  return (
    <section className="tm-box">
      <h4>{t.wp_title}</h4>
      <p className="small muted">{t.wp_text}</p>
      {caption && <p className="small">{caption}</p>}
      {!members && running !== entryId && <button className="btn" disabled={running !== null} onClick={run}>{t.wp_run}</button>}
      {running === entryId && (
        <div className="gc-progress">
          <div className="tm-track"><div className="tm-fill" style={{ width: `${progress ? (progress.done / Math.max(progress.total, 1)) * 100 : 0}%` }} /></div>
          {progress && <span className="small">{fill(t.gc_progress, { done: progress.done, total: progress.total })}</span>}
          <button className="btn ghost small" onClick={() => api.gcsimCancel()}>{t.gc_cancel}</button>
        </div>
      )}
      {error && <p className="small warn">{error}</p>}
      {members && (
        <div className="wp-members">
          {members.map((m) => {
            const cur = m.trials.find((w) => w.current);
            const best = m.trials.find((w) => !w.current && w.dps !== null);
            const tried = m.trials.filter((w) => w.dps !== null).length;
            return (
              <div key={m.character} className="wp-member">
                <strong>{name(m.character)}</strong>
                {m.gain !== null && best && cur && m.gain <= 1.96 * Math.hypot(se(best.sd, best.iterations), se(cur.sd, cur.iterations)) ? (
                  <p className="small muted">{fill(t.wp_tie, { weapon: label(best), current: label(cur), gain: num(m.gain, lang), pm: num(1.96 * Math.hypot(se(best.sd, best.iterations), se(cur.sd, cur.iterations)), lang), it: num(best.iterations, lang) })}</p>
                ) : m.gain !== null && best && cur ? (
                  <p className="small">
                    {fill(t.wp_gain, { weapon: label(best), gain: num(m.gain, lang), pm: num(1.96 * Math.hypot(se(best.sd, best.iterations), se(cur.sd, cur.iterations)), lang), it: num(best.iterations, lang), current: label(cur) })}
                    {best.heldBy && <> {fill(t.wp_heldBy, { name: name(best.heldBy) })}</>}
                  </p>
                ) : (
                  <p className="small muted">{cur ? fill(t.wp_keep, { weapon: label(cur), n: tried }) : t.wp_noCurrent}</p>
                )}
                <button className="btn ghost small" onClick={() => setOpen(open === m.character ? null : m.character)} aria-expanded={open === m.character}>
                  {open === m.character ? t.wp_hideAll : fill(t.wp_showAll, { n: m.trials.length })}
                </button>
                {open === m.character && (
                  <ol className="wp-list small">
                    {m.trials.map((w, i) => (
                      <li key={i} className={w.current ? "current" : ""}>
                        <span>{label(w)}{w.current && ` · ${t.wp_current}`}{w.heldBy && ` · ${fill(t.wp_heldShort, { name: name(w.heldBy) })}`}</span>
                        <span>{w.dps !== null
                          ? `${num(w.dps, lang)} ± ${num(1.96 * se(w.sd, w.iterations), lang)} · ${fill(t.wp_fights, { n: num(w.iterations, lang) })}`
                          : w.problems.length ? w.problems.map((p) => problemText(t, p, name)).join(" ; ") : t.wp_notSimulated}</span>
                      </li>
                    ))}
                  </ol>
                )}
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}

/** Owned 5★ artifacts tried slot by slot; changes kept one at a time (gcsim). */
function ArtifactTest({ t, lang, entryId, name }: { t: Strings; lang: string; entryId: string; name: (k: string) => string }) {
  const [result, setResult] = useState<Record<string, ArtifactAdvice>>({});
  const [running, setRunning] = useState<string | null>(null);
  const [progress, setProgress] = useState<{ done: number; total: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    const un = listen<{ kind: string; entryId: string; done: number; total: number }>("gcsim-advice-progress", (e) => e.payload.kind === "artifacts" && setProgress(e.payload));
    return () => { un.then((f) => f()); };
  }, []);
  useEffect(() => { setError(null); }, [entryId]);
  const run = () => {
    setRunning(entryId);
    setError(null);
    setProgress(null);
    api.gcsimArtifacts(entryId)
      .then((a) => setResult((x) => ({ ...x, [entryId]: a })))
      .catch((e) => setError(errorText(t, e, name)))
      .finally(() => { setRunning(null); setProgress(null); });
  };
  const advice = result[entryId];
  const stat = (k: string) => tr(t, `stat_${k}`);
  const value = (k: string, v: number) => (k.endsWith("_") ? `${v.toLocaleString(lang, { maximumFractionDigits: 1 })} %` : num(v, lang));
  return (
    <section className="tm-box">
      <h4>{t.ar_title}</h4>
      <p className="small muted">{t.ar_text}</p>
      {!advice && running !== entryId && <button className="btn" disabled={running !== null} onClick={run}>{t.ar_run}</button>}
      {running === entryId && (
        <div className="gc-progress">
          <div className="tm-track"><div className="tm-fill" style={{ width: `${progress ? (progress.done / Math.max(progress.total, 1)) * 100 : 0}%` }} /></div>
          {progress && <span className="small">{fill(t.gc_progress, { done: progress.done, total: progress.total })}</span>}
          <button className="btn ghost small" onClick={() => api.gcsimCancel()}>{t.gc_cancel}</button>
        </div>
      )}
      {error && <p className="small warn">{error}</p>}
      {advice && (advice.swaps.length === 0 ? (
        <p className="small muted">{fill(t.ar_none, { n: num(advice.tried, lang) })}</p>
      ) : (
        <>
          <ol className="ar-list">
            {advice.swaps.map((s, i) => (
              <li key={i}>
                <div>
                  <strong>{name(s.character)}</strong> · {tr(t, `slot_${s.slot}`)} : {name(s.set)}, {stat(s.mainStat)}, {s.rarity}★ +{s.level}
                  {s.heldBy && <span className="muted"> · {fill(t.wp_heldShort, { name: name(s.heldBy) })}</span>}
                </div>
                <div className="small muted">{s.substats.map(([k, v]) => `${stat(k)} ${value(k, v)}`).join(" · ")}</div>
                <div className="small">{fill(t.ar_step, { gain: num(s.dps - s.baseDps, lang), pm: num(1.96 * Math.hypot(se(s.sd, s.iterations), se(s.baseSd, s.iterations)), lang) })}</div>
              </li>
            ))}
          </ol>
          {advice.combined && (
            <p className="ar-total">{fill(t.ar_total, {
              gain: num(advice.combined.dps - advice.combined.baseDps, lang),
              from: num(advice.combined.baseDps, lang), to: num(advice.combined.dps, lang),
              pm: num(1.96 * Math.hypot(se(advice.combined.sd, advice.combined.iterations), se(advice.combined.baseSd, advice.combined.iterations)), lang),
              it: num(advice.combined.iterations, lang), n: num(advice.tried, lang),
            })}</p>
          )}
        </>
      ))}
    </section>
  );
}

/** Every 4-piece set each member can wear, measured with the set worn (gcsim). */
function SetTest({ t, lang, entryId, name }: { t: Strings; lang: string; entryId: string; name: (k: string) => string }) {
  const [result, setResult] = useState<Record<string, SetAdvice>>({});
  const [running, setRunning] = useState<string | null>(null);
  const [progress, setProgress] = useState<{ done: number; total: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [open, setOpen] = useState<Record<string, boolean>>({});
  useEffect(() => {
    const un = listen<{ kind: string; entryId: string; done: number; total: number }>("gcsim-advice-progress", (e) => e.payload.kind === "sets" && setProgress(e.payload));
    return () => { un.then((f) => f()); };
  }, []);
  useEffect(() => { setError(null); }, [entryId]);
  const run = () => {
    setRunning(entryId);
    setError(null);
    setProgress(null);
    api.gcsimSets(entryId)
      .then((a) => setResult((x) => ({ ...x, [entryId]: a })))
      .catch((e) => setError(errorText(t, e, name)))
      .finally(() => { setRunning(null); setProgress(null); });
  };
  const advice = result[entryId];
  const line = (s: SetTrial) => {
    const gain = s.dps - s.baseDps;
    const pm = 1.96 * Math.hypot(se(s.sd, s.iterations), se(s.baseSd, s.iterations));
    const sign = (gain >= 0 ? "+" : "−") + num(Math.abs(gain), lang);
    return fill(Math.abs(gain) <= pm ? t.st_tie : t.st_gain, { gain: sign, pm: num(pm, lang), it: num(s.iterations, lang) });
  };
  const row = (s: SetTrial) => (
    <li key={s.set + (s.second ?? "")}>
      <div><strong>{s.second ? fill(t.st_pair, { a: name(s.set), b: name(s.second) }) : name(s.set)}</strong> · <span className={s.dps - s.baseDps > 1.96 * Math.hypot(se(s.sd, s.iterations), se(s.baseSd, s.iterations)) ? "st-gain" : "muted"}>{line(s)}</span></div>
      <div className="small muted">{s.pieces.map((p) => `${tr(t, `slot_${p.slot}`)} : ${s.second && p.set ? `${name(p.set)}, ` : ""}${tr(t, `stat_${p.mainStat}`)} +${p.level}${p.current ? ` (${t.st_wearing})` : p.heldBy ? ` (${fill(t.wp_heldShort, { name: name(p.heldBy) })})` : ""}`).join(" · ")}</div>
    </li>
  );
  return (
    <section className="tm-box">
      <h4>{t.st_title}</h4>
      <p className="small muted">{t.st_text}</p>
      {!advice && running !== entryId && <button className="btn" disabled={running !== null} onClick={run}>{t.st_run}</button>}
      {running === entryId && (
        <div className="gc-progress">
          <div className="tm-track"><div className="tm-fill" style={{ width: `${progress ? (progress.done / Math.max(progress.total, 1)) * 100 : 0}%` }} /></div>
          {progress && <span className="small">{fill(t.gc_progress, { done: progress.done, total: progress.total })}</span>}
          <button className="btn ghost small" onClick={() => api.gcsimCancel()}>{t.gc_cancel}</button>
        </div>
      )}
      {error && <p className="small warn">{error}</p>}
      {advice && (
        <div className="wp-members">
          {advice.members.map((m) => {
            const confirmed = m.sets.filter((s) => s.iterations > 30);
            const rest = m.sets.filter((s) => s.iterations <= 30);
            return (
              <div className="wp-member" key={m.character}>
                <p><strong>{name(m.character)}</strong></p>
                {m.sets.length === 0 ? <p className="small muted">{t.st_none}</p> : (
                  <ol className="ar-list">{confirmed.map(row)}</ol>
                )}
                {rest.length > 0 && (
                  <>
                    <button className="btn ghost small" onClick={() => setOpen((o) => ({ ...o, [m.character]: !o[m.character] }))}>
                      {open[m.character] ? t.st_less : fill(t.st_more, { n: rest.length })}
                    </button>
                    {open[m.character] && <ol className="ar-list" start={confirmed.length + 1}>{rest.map(row)}</ol>}
                  </>
                )}
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}

/** Each member raised one step at a time, measured alone (gcsim). */
function ProgressionTest({ t, lang, entryId, name }: { t: Strings; lang: string; entryId: string; name: (k: string) => string }) {
  const [result, setResult] = useState<Record<string, StepGain[]>>({});
  const [running, setRunning] = useState<string | null>(null);
  const [progress, setProgress] = useState<{ done: number; total: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    const un = listen<{ kind: string; entryId: string; done: number; total: number }>("gcsim-advice-progress", (e) => e.payload.kind === "progression" && setProgress(e.payload));
    return () => { un.then((f) => f()); };
  }, []);
  useEffect(() => { setError(null); }, [entryId]);
  const run = () => {
    setRunning(entryId);
    setError(null);
    setProgress(null);
    api.gcsimProgression(entryId)
      .then((g) => setResult((x) => ({ ...x, [entryId]: g })))
      .catch((e) => setError(errorText(t, e, name)))
      .finally(() => { setRunning(null); setProgress(null); });
  };
  const gains = result[entryId];
  const label = (g: StepGain) => fill(tr(t, `pg_${g.step}`), { from: g.from, to: g.to });
  return (
    <section className="tm-box">
      <h4>{t.pg_title}</h4>
      <p className="small muted">{t.pg_text}</p>
      {!gains && running !== entryId && <button className="btn" disabled={running !== null} onClick={run}>{t.pg_run}</button>}
      {running === entryId && (
        <div className="gc-progress">
          <div className="tm-track"><div className="tm-fill" style={{ width: `${progress ? (progress.done / Math.max(progress.total, 1)) * 100 : 0}%` }} /></div>
          {progress && <span className="small">{fill(t.gc_progress, { done: progress.done, total: progress.total })}</span>}
          <button className="btn ghost small" onClick={() => api.gcsimCancel()}>{t.gc_cancel}</button>
        </div>
      )}
      {error && <p className="small warn">{error}</p>}
      {gains && (gains.length === 0 ? <p className="small muted">{t.pg_none}</p> : (
        <ol className="wp-list small">
          {gains.map((g, i) => {
            const pm = 1.96 * Math.hypot(se(g.sd, g.iterations), se(g.baseSd, g.iterations));
            const gain = g.dps - g.baseDps;
            return (
              <li key={i}>
                <span><strong>{name(g.character)}</strong> · {label(g)}</span>
                <span className={Math.abs(gain) <= pm ? "muted" : gain > 0 ? "" : "warn"}>
                  {Math.abs(gain) <= pm ? fill(t.pg_tie, { gain: num(gain, lang), pm: num(pm, lang) }) : `${gain > 0 ? "+" : "−"}${num(Math.abs(gain), lang)} DPS (± ${num(pm, lang)})`}
                </span>
              </li>
            );
          })}
        </ol>
      ))}
    </section>
  );
}

/** Two teams of the same ranking side by side (their gcsim measurements). */
function Compare({ t, lang, r, others, rankOf, name, element }: {
  t: Strings; lang: string; r: Ranked; others: Ranked[]; rankOf: Map<string, number>;
  name: (k: string) => string; element: Record<string, string>;
}) {
  const [other, setOther] = useState("");
  useEffect(() => { setOther(""); }, [r.entryId]);
  const o = others.find((x) => x.entryId === other);
  const col = (x: Ranked) => {
    const tg = x.targets ?? 1;
    const shares = Object.entries(x.characterDps).sort((a, b) => b[1] - a[1]);
    const reactions = reactionsOf(x.profile).slice(0, 3);
    const elems = sorted(x.profile.elements).slice(0, 3);
    return (
      <div className="cmp-col">
        <span className="tm-pill">{fill(t.gc_rankOf, { n: rankOf.get(x.entryId) ?? 0 })}</span>
        <strong>{x.team.map(name).join(" · ")}</strong>
        <span className="tm-mid">{fmt(x.dps / tg, lang)} <span className="small muted">DPS ± {fmt(x.sd / tg, lang)} · {fill(t.wp_fights, { n: fmt(x.iterations, lang) })}</span></span>
        <ul className="small">
          {shares.map(([k, v]) => <li key={k}><span className="tm-name" style={{ borderColor: `var(--${element[k] || "ash"}, var(--ash))` }}>{name(k)}</span> {Math.round((v / Math.max(x.dps, 1)) * 100)} %</li>)}
        </ul>
        <span className="small">{reactions.length ? reactions.map(([k, n]) => `${reactionName(t, k)} ${count(n, lang)}`).join(" · ") + " " + t.gc_perFight : t.gc_noReaction}</span>
        <span className="small muted">{elems.map(([e, v]) => `${pct(v)} ${elementName(t, e)}`).join(" · ")}</span>
      </div>
    );
  };
  return (
    <section className="tm-box">
      <h4>{t.cmp_title}</h4>
      <label className="tm-with">
        <span className="small">{t.cmp_with}</span>
        <select className="select narrow" value={other} onChange={(e) => setOther(e.target.value)}>
          <option value="">—</option>
          {others.map((x) => <option key={x.entryId} value={x.entryId}>{`#${rankOf.get(x.entryId) ?? 0} · ${x.team.map(name).join(" · ")}`}</option>)}
        </select>
      </label>
      {o && (
        <>
          <div className="cmp-grid">{col(r)}{col(o)}</div>
          <p className="small">{fill(t.cmp_diff, {
            diff: fmt(Math.abs(r.dps - o.dps) / (r.targets ?? 1), lang),
            pm: fmt(1.96 * Math.hypot(r.sd / Math.sqrt(Math.max(r.iterations, 1)), o.sd / Math.sqrt(Math.max(o.iterations, 1))) / (r.targets ?? 1), lang),
            first: r.dps >= o.dps ? r.team.map(name).join(" · ") : o.team.map(name).join(" · "),
          })}</p>
        </>
      )}
    </section>
  );
}

/** The exact gcsim configuration of a team, to read or copy (shown on request). */
function ConfigView({ t, entryId, name }: { t: Strings; entryId: string; name: (k: string) => string }) {
  const [text, setText] = useState<string | null>(null);
  const [open, setOpen] = useState(false);
  const [copied, setCopied] = useState(false);
  useEffect(() => { setText(null); setOpen(false); setCopied(false); }, [entryId]);
  const show = () => {
    setOpen(!open);
    if (text === null) api.gcsimConfig(entryId).then(setText).catch((e) => setText(errorText(t, e, name)));
  };
  return (
    <section className="tm-config">
      <div className="tm-actions">
        <button className="btn ghost small" onClick={show} aria-expanded={open}>{open ? t.gc_configHide : t.gc_configShow}</button>
        {open && text && (
          <button className="btn ghost small" onClick={() => navigator.clipboard.writeText(text).then(() => setCopied(true))}>
            {copied ? t.gc_configCopied : t.gc_configCopy}
          </button>
        )}
      </div>
      {open && <pre className="tm-config-text">{text ?? "…"}</pre>}
    </section>
  );
}

interface DetailProps {
  r: Ranked; rank: number; t: Strings; lang: string; name: (k: string) => string; element: Record<string, string>;
  precise?: SimView; running: boolean; onPrecise: () => void;
  /** Teams of the same ranking, to compare with. */
  others: Ranked[]; rankOf: Map<string, number>;
}

function TeamDetail({ r, rank, t, lang, name, element, precise, running, onPrecise, others, rankOf }: DetailProps) {
  const dps = precise?.result.dps.mean ?? r.dps;
  const sd = precise?.result.dps.sd ?? r.sd;
  const profile = precise?.result.profile ?? r.profile;
  const fights = precise?.result.iterations ?? r.iterations;
  const perChar: [string, number][] = precise
    ? Object.entries(precise.result.characterDps).map(([k, s]) => [k, s.mean])
    : Object.entries(r.characterDps);
  const waits = Object.entries(precise?.result.waits ?? r.waits).flatMap(([k, w]) =>
    Object.entries(w).filter(([, s]) => s >= 0.5).map(([why, s]) => ({ k, why, s })));
  const tg = r.targets ?? 1;
  // gcsim's DPS is the total over all targets; the published one is per target.
  const reach = dps / tg / Math.max(r.publishedDps, 1);
  const reactions = reactionsOf(profile);
  const amplified = sorted(profile.amplified);
  const elems = sorted(profile.elements);
  const auras = sorted(profile.auras);
  const known = elems.length > 0;
  return (
    <article className="tm-detail">
      <div className="tm-detail-head">
        <div>
          <span className="tm-pill">{fill(t.gc_rankOf, { n: rank })}</span>
          <h3 className="tm-detail-title">{r.team.map(name).join(" · ")}</h3>
        </div>
        <div className="tm-detail-dps">
          <div className="tm-big">{fmt(dps / tg, lang)}</div>
          <div className="small muted">{tg > 1 ? fill(t.gc_perTarget, { n: tg, sd: fmt(sd / tg, lang), total: fmt(dps, lang) }) : `DPS ± ${fmt(sd, lang)}`}</div>
        </div>
      </div>

      <section className="tm-box">
        <h4>{t.gc_measuresTitle}</h4>
        {!known ? <p className="muted">{t.gc_noMeasuresLong}</p> : (
          <>
            <p className="small muted">{fill(t.gc_measuresNote, { it: fights })}</p>
            <div className="tm-facts">
              <div>
                <span className="tm-fact-head">{t.gc_reactionsPerFight}</span>
                {reactions.length === 0 ? <span className="muted">{t.gc_noReaction}</span>
                  : <ul>{reactions.map(([k, n]) => <li key={k}><span>{reactionName(t, k)}</span><strong>{count(n, lang)}</strong></li>)}</ul>}
              </div>
              {amplified.length > 0 && (
                <div>
                  <span className="tm-fact-head">{t.gc_amplifiedShare}</span>
                  <ul>{amplified.map(([k, v]) => <li key={k}><span>{reactionName(t, k)}</span><strong>{pct(v)}</strong></li>)}</ul>
                </div>
              )}
              {auras.length > 0 && (
                <div>
                  <span className="tm-fact-head">{t.gc_auraUptime}</span>
                  <ul>{auras.map(([k, v]) => <li key={k}><span>{auraName(t, k)}</span><strong>{pct(v)}</strong></li>)}</ul>
                </div>
              )}
            </div>
            <span className="tm-fact-head">{t.gc_damageByElement}</span>
            <div className="tm-split" aria-hidden="true">
              {elems.map(([e, v]) => <span key={e} style={{ width: `${v * 100}%`, background: `var(--${e}, var(--ash))` }} />)}
            </div>
            <div className="tm-split-legend small">
              {elems.map(([e, v]) => <span key={e}><strong>{pct(v)}</strong> {elementName(t, e)}</span>)}
            </div>
          </>
        )}
      </section>

      <section>
        <h4 className="tm-h4">{t.gc_whoDamages}</h4>
        <div className="tm-shares">
          {perChar.sort((a, b) => b[1] - a[1]).map(([k, v]) => (
            <div key={k} className="tm-share">
              <span className="tm-name" style={{ borderColor: `var(--${element[k] || "ash"}, var(--ash))` }}>{name(k)}</span>
              <span className="tm-track"><span className="tm-fill" style={{ width: `${(v / Math.max(dps, 1)) * 100}%`, background: `var(--${element[k] || "ash"}, var(--ash))` }} /></span>
              <span className="num">{fmt(v, lang)} · <strong>{Math.round((v / Math.max(dps, 1)) * 100)} %</strong></span>
            </div>
          ))}
        </div>
      </section>

      {waits.length > 0 && (
        <section className="tm-waits">
          <h4>{t.gc_slowsYou}</h4>
          <ul>
            {waits.map((w) => <li key={w.k + w.why}>{fill(tr(t, WAIT_LABEL[w.why] ?? w.why), { name: name(w.k), s: w.s.toFixed(1) })}</li>)}
          </ul>
        </section>
      )}

      <section className="tm-pair">
        <div className="tm-box">
          <span className="small muted">{t.gc_authorBuilds}</span>
          <span className="tm-mid">{fmt(r.publishedDps, lang)} <span className="small muted">DPS</span></span>
          <span className="tm-track"><span className="tm-fill" style={{ width: `${Math.min(1, reach) * 100}%` }} /></span>
          <span className="small">{fill(reach >= 1 ? t.gc_reachMore : t.gc_reach, { pct: pct(reach) })}</span>
        </div>
        <div className="tm-box">
          <span className="small muted">{fill(t.gc_rotationBy, { who: r.submitter, n: r.variants })}</span>
          {r.description && <span className="small">{r.description.slice(0, 260)}</span>}
        </div>
      </section>

      {tg > 1 && <p className="small muted">{fill(t.gc_totalsNote, { n: tg })}</p>}

      <WeaponTest t={t} lang={lang} entryId={r.entryId} name={name} />

      <ArtifactTest t={t} lang={lang} entryId={r.entryId} name={name} />
      <SetTest t={t} lang={lang} entryId={r.entryId} name={name} />

      <ProgressionTest t={t} lang={lang} entryId={r.entryId} name={name} />

      <Compare t={t} lang={lang} r={r} others={others} rankOf={rankOf} name={name} element={element} />

      <ConfigView t={t} entryId={r.entryId} name={name} />

      <div className="tm-actions">
        {precise
          ? <span className="small ok">{fill(t.gc_preciseDone, { it: precise.result.iterations })}</span>
          : <button className="btn" disabled={running} onClick={onPrecise}>{running ? t.gc_running : t.gc_precise}</button>}
        <span className="small muted">{precise
          ? fill(t.gc_meta, { it: precise.result.iterations, s: Math.round(precise.result.duration), v: precise.result.simVersion })
          : fill(t.gc_metaRank, { it: r.iterations })}</span>
      </div>
    </article>
  );
}
