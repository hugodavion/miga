import { listen } from "@tauri-apps/api/event";
import { runAdvice, useAdvice, type AdviceKind, type AdviceState } from "../advice";
import { useEffect, useMemo, useRef, useState } from "react";
import { api, type GcsimStatus, type ImportView, type ArtifactAdvice, type SetAdvice, type Why, type SetTrial, type MemberWeapons, type StepGain, type Profile, type Ranked, type SavedAnalysis, type SimView, type WeaponTrial } from "../api";
import { fill, tr, type Strings } from "../i18n";
import { errorText, Loading, margin, Margin, num, onArrows, problemText, Step, Verdict } from "../ui";
import { auraName, elementName, reactionName } from "../names";
import { Bars, GainChart, Ring, TwinBars, type GainRow } from "../charts";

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
  const [selected, setSelected] = useState<string | null>(entryId);
  useEffect(() => { setSelected(entryId); }, [entryId]);
  const [precise, setPrecise] = useState<Record<string, SimView>>({});
  const [running, setRunning] = useState<string | null>(null);
  // The open tab is kept for the session, across teams and pages.
  const [tab, setTabState] = useState<Tab>(() => (TABS as readonly string[]).includes(sessionStorage.getItem("teams-tab") ?? "") ? sessionStorage.getItem("teams-tab") as Tab : "overview");
  const setTab = (k: Tab) => { sessionStorage.setItem("teams-tab", k); setTabState(k); };
  const detailRef = useRef<HTMLDivElement>(null);
  const shownId = selected ?? "";
  useEffect(() => { detailRef.current?.scrollTo?.(0, 0); }, [shownId]);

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
  const list = filtered;
  const best = filtered[0]?.dps ?? 1;
  const current = filtered.find((r) => r.entryId === selected) ?? filtered[0] ?? null;

  if (!view) return <div className="empty-state"><p>{t.gc_noAccount}</p></div>;
  if (!status) return <Loading text={t.loading} />;

  const ready = status.installed && status.cached > 0;
  const setupDone = ready && !!saved?.current;
  const analyzeButton = ready && (
    <button className={setupDone ? "btn ghost small" : "btn"} disabled={!!busy} onClick={() => act("analyze", api.gcsimAnalyze)}>
      {busy === "analyze" ? t.gc_analyzing : saved ? t.gc_reanalyze : t.gc_analyze}
    </button>
  );

  return (
    <div className={`tm-page ${ranked.length ? "split" : ""}`}>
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
          <Step n={1} done={status.installed} now={!status.installed} title={t.gc_step1}
            text={status.installed ? fill(t.gc_installed, { tag: status.tag }) : fill(t.gc_installAsk, { tag: status.tag, mb: (status.size / 1048576).toFixed(1) })}
            action={!status.installed ? <button className="btn" disabled={!!busy} onClick={() => act("install", api.gcsimInstall)}>{busy === "install" ? t.gc_installing : t.gc_install}</button> : null} />
          <Step n={2} done={status.cached > 0} now={status.installed && !status.cached} title={t.gc_step2}
            text={status.cached ? fill(t.gc_cached, { n: status.cached.toLocaleString(lang), date: new Date((status.fetchedAt ?? 0) * 1000).toLocaleDateString(lang) }) : t.gc_syncAsk}
            action={<button className={status.cached ? "btn ghost small" : "btn"} disabled={!!busy} onClick={() => act("sync", api.kqmSync)}>{busy === "sync" ? t.gc_syncing : status.cached ? t.gc_resync : t.gc_sync}</button>} />
          <Step n={3} done={!!saved?.current} now={ready && !saved?.current} title={t.gc_step3}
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
                    onClick={() => { setTargets(n); setSelected(null) }}>
                    {fill(n === 1 ? t.gc_oneTarget : t.gc_nTargets, { n })} ({c})
                  </button>
                ))}
              </div>
            )}
            <label className="tm-with">
              <strong>{t.gc_with}</strong>
              <select className="select narrow" value={withChar} onChange={(e) => { setWithChar(e.target.value) }}>
                <option value="">{t.gc_anyone}</option>
                {chars.map((k) => <option key={k} value={k}>{name(k)}</option>)}
              </select>
            </label>
            <span className="small muted">{fill(t.gc_count, { n: filtered.length })}</span>
          </div>
          {saved && !saved.current && <p className="small warn">{t.gc_analysisStale}</p>}

          <div className="tm-layout">
            <section className="tm-list tm-pane" aria-label={t.gc_ranking} onKeyDown={(e) => onArrows(e, ".tm-row")}>
              {filtered.length === 0 && <p className="tm-empty">{t.gc_noMatch}</p>}
              <ol>
                {list.map((r) => (
                  <li key={r.entryId}>
                    <TeamRow r={r} rank={rankOf.get(r.entryId) ?? 0} best={best} t={t} lang={lang} name={name} element={element}
                      on={current?.entryId === r.entryId} onPick={() => setSelected(r.entryId)} />
                  </li>
                ))}
              </ol>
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

            <div className="tm-pane tm-detail-pane" ref={detailRef}>
            {current && (
              <TeamDetail r={current} rank={rankOf.get(current.entryId) ?? 0} t={t} lang={lang} name={name} element={element}
                precise={precise[current.entryId]} running={running === current.entryId} onPrecise={() => runPrecise(current.entryId)}
                others={filtered.filter((x) => x.entryId !== current.entryId)} rankOf={rankOf} tab={tab} setTab={setTab} simTag={status?.tag} />
            )}
            </div>
          </div>
        </>
      )}
    </div>
  );
}


/** Tabs of a team's detail; the one open stays open when another team is picked. */
const TABS = ["overview", "weapons", "artifacts", "sets", "progression", "compare", "config"] as const;
type Tab = (typeof TABS)[number];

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
      <span className="tm-dps">{fmt(r.dps / (r.targets ?? 1), lang)} <span className="tm-dps-unit">DPS</span></span>
      <span className="tm-measures">
        {!known ? <span className="muted">{t.gc_noMeasures}</span>
          : reactions.length === 0 ? <span className="muted">{t.gc_noReaction}</span>
          : <>
            {reactions.slice(0, ROW_REACTIONS).map(([k, n], i) => (
              <span key={k} className="tm-measure">{i > 0 && " · "}{reactionName(t, k)} <strong>{count(n, lang)}</strong></span>
            ))}
            <span className="muted"> {t.gc_perFight}{reactions.length > ROW_REACTIONS ? ` · +${reactions.length - ROW_REACTIONS}` : ""}</span>
          </>}
      </span>
      <span className="tm-track thin"><span className="tm-fill" style={{ width: `${(r.dps / Math.max(best, 1)) * 100}%` }} /></span>
    </button>
  );
}

/** Standard error of a mean measured over `n` fights. */
const se = (sd: number | null, n: number) => (sd ?? 0) / Math.sqrt(Math.max(n, 1));

/** Every owned weapon tried on each member with the team's rotation (gcsim). */
/** `only`: show this member alone (the character sheet); `caption`: which team it is measured in. */
export function WeaponTest({ t, lang, entryId, name, only, caption }: { t: Strings; lang: string; entryId: string; name: (k: string) => string; only?: string; caption?: string }) {
  const a = useAdvice<MemberWeapons[]>("weapons", entryId);
  const [open, setOpen] = useState<string | null>(null);
  useEffect(() => { setOpen(null); }, [entryId]);
  const members = a.result?.filter((m) => !only || m.character === only);
  const label = (w: WeaponTrial) => `${name(w.weapon)} R${w.refinement} · ${fill(w.level < 90 ? t.wp_levelOwned : t.ro_level, { n: w.level })}`;
  const weaponGain = (w: WeaponTrial, cur: WeaponTrial): GainRow => ({
    key: `${w.weapon}${w.refinement}${w.level}`, label: `${name(w.weapon)} R${w.refinement}`, note: label(w),
    gain: (w.dps ?? 0) - (cur.dps ?? 0), pm: 1.96 * Math.hypot(se(w.sd, w.iterations), se(cur.sd, cur.iterations)),
  });
  // The same copy raised to level 90: a separate measurement, said as such.
  const at90 = (w?: WeaponTrial) => w?.at90 && (
    <p className="small wp-at90">{fill(t.wp_at90, { weapon: name(w.weapon), dps: num(w.at90.dps, lang), pm: num(1.96 * se(w.at90.sd, w.at90.iterations), lang), it: num(w.at90.iterations, lang) })}</p>
  );
  return (
    <section className="tm-box">
      <h4>{t.wp_title}</h4>
      <details className="method"><summary>{t.method}</summary><p className="small muted">{t.wp_text}</p></details>
      {caption && <p className="small">{caption}</p>}
      <AdviceControls t={t} lang={lang} kind="weapons" entryId={entryId} state={a} label={t.wp_run} name={name} />
      {members && (
        <div className="wp-members">
          {members.map((m) => {
            const cur = m.trials.find((w) => w.current);
            const best = m.trials.find((w) => !w.current && w.dps !== null);
            const tried = m.trials.filter((w) => w.dps !== null).length;
            return (
              <div key={m.character} className="wp-member">
                <strong>{name(m.character)}</strong>
                {m.gain !== null && best && cur && <Verdict t={t} gain={m.gain} pm={1.96 * Math.hypot(se(best.sd, best.iterations), se(cur.sd, cur.iterations))} />}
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
                {m.gain !== null && best && cur ? at90(best) : at90(cur)}
                {cur?.dps != null && <GainChart rows={m.trials.filter((w) => !w.current && w.dps !== null).slice(0, 6).map((w) => weaponGain(w, cur))} format={(v) => num(v, lang)} zeroLabel={t.ch_zero} marginText={(pm) => fill(t.margin, { pm })} label={t.ch_gains} />}
                <WhyView t={t} lang={lang} name={name} before={m.before} after={m.after} />
                <button className="btn ghost small" onClick={() => setOpen(open === m.character ? null : m.character)} aria-expanded={open === m.character}>
                  {open === m.character ? t.wp_hideAll : fill(t.wp_showAll, { n: m.trials.length })}
                </button>
                {open === m.character && (
                  <ol className="wp-list small">
                    {m.trials.map((w, i) => (
                      <li key={i} className={w.current ? "current" : ""}>
                        <span>{label(w)}{w.current && ` · ${t.wp_current}`}{w.heldBy && ` · ${fill(t.wp_heldShort, { name: name(w.heldBy) })}`}</span>
                        <span>{w.dps !== null
                          ? `${num(w.dps, lang)} · ${fill(t.margin, { pm: num(1.96 * se(w.sd, w.iterations), lang) })} · ${fill(t.wp_fights, { n: num(w.iterations, lang) })}`
                          : w.problems.length ? w.problems.map((p) => problemText(t, p, name)).join(" ; ") : t.wp_notSimulated}</span>
                        {w.at90 && <span className="wp-at90-row muted">{fill(t.wp_at90Short, { dps: num(w.at90.dps, lang), pm: num(1.96 * se(w.at90.sd, w.at90.iterations), lang), it: num(w.at90.iterations, lang) })}</span>}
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
  const a = useAdvice<ArtifactAdvice>("artifacts", entryId);
  const advice = a.result;
  const stat = (k: string) => tr(t, `stat_${k}`);
  const value = (k: string, v: number) => (k.endsWith("_") ? `${v.toLocaleString(lang, { maximumFractionDigits: 1 })} %` : num(v, lang));
  return (
    <section className="tm-box">
      <h4>{t.ar_title}</h4>
      <details className="method"><summary>{t.method}</summary><p className="small muted">{t.ar_text}</p></details>
      <AdviceControls t={t} lang={lang} kind="artifacts" entryId={entryId} state={a} label={t.ar_run} name={name} />
      {advice && (advice.swaps.length === 0 ? (
        <p className="small muted">{fill(t.ar_none, { n: num(advice.tried, lang) })}</p>
      ) : (
        <>
          <GainChart rows={advice.swaps.map((s, i) => ({ key: String(i), label: `${i + 1}. ${name(s.character)} · ${tr(t, `slot_${s.slot}`)}`, gain: s.dps - s.baseDps, pm: 1.96 * Math.hypot(se(s.sd, s.iterations), se(s.baseSd, s.iterations)) }))} format={(v) => num(v, lang)} zeroLabel={t.ch_zero} marginText={(pm) => fill(t.margin, { pm })} label={t.ch_gains} />
          <ol className="ar-list">
            {advice.swaps.map((s, i) => (
              <li key={i}>
                <div>
                  <strong>{name(s.character)}</strong> · {tr(t, `slot_${s.slot}`)} : {name(s.set)}, {stat(s.mainStat)}, {s.rarity}★ +{s.level}
                  {s.heldBy && <span className="muted"> · {fill(t.wp_heldShort, { name: name(s.heldBy) })}</span>}
                </div>
                <div className="small muted">{s.substats.map(([k, v]) => `${stat(k)} ${value(k, v)}`).join(" · ")}</div>
                <div className="small"><Verdict t={t} gain={s.dps - s.baseDps} pm={1.96 * Math.hypot(se(s.sd, s.iterations), se(s.baseSd, s.iterations))} /> {fill(t.ar_step, { gain: num(s.dps - s.baseDps, lang), pm: num(1.96 * Math.hypot(se(s.sd, s.iterations), se(s.baseSd, s.iterations)), lang) })}</div>
                <WhyView t={t} lang={lang} name={name} before={s.before} after={s.after} />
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
  const a = useAdvice<SetAdvice>("sets", entryId);
  const [open, setOpen] = useState<Record<string, boolean>>({});
  const advice = a.result;
  const line = (s: SetTrial) => {
    const gain = s.dps - s.baseDps;
    const pm = 1.96 * Math.hypot(se(s.sd, s.iterations), se(s.baseSd, s.iterations));
    const sign = (gain >= 0 ? "+" : "−") + num(Math.abs(gain), lang);
    return fill(Math.abs(gain) <= pm ? t.st_tie : t.st_gain, { gain: sign, pm: num(pm, lang), it: num(s.iterations, lang) });
  };
  const row = (s: SetTrial) => (
    <li key={s.set + (s.second ?? "")}>
      <div><Verdict t={t} gain={s.dps - s.baseDps} pm={1.96 * Math.hypot(se(s.sd, s.iterations), se(s.baseSd, s.iterations))} /> <strong>{s.second ? fill(t.st_pair, { a: name(s.set), b: name(s.second) }) : name(s.set)}</strong> · <span className={s.dps - s.baseDps > 1.96 * Math.hypot(se(s.sd, s.iterations), se(s.baseSd, s.iterations)) ? "st-gain" : "muted"}>{line(s)}</span></div>
      <div className="small muted">{s.pieces.map((p) => `${tr(t, `slot_${p.slot}`)} : ${s.second && p.set ? `${name(p.set)}, ` : ""}${tr(t, `stat_${p.mainStat}`)} +${p.level}${p.current ? ` (${t.st_wearing})` : p.heldBy ? ` (${fill(t.wp_heldShort, { name: name(p.heldBy) })})` : ""}`).join(" · ")}</div>
      <WhyView t={t} lang={lang} name={name} before={s.before} after={s.after} />
    </li>
  );
  return (
    <section className="tm-box">
      <h4>{t.st_title}</h4>
      <details className="method"><summary>{t.method}</summary><p className="small muted">{t.st_text}</p></details>
      <AdviceControls t={t} lang={lang} kind="sets" entryId={entryId} state={a} label={t.st_run} name={name} />
      {advice && (
        <div className="wp-members">
          {advice.members.map((m) => {
            const confirmed = m.sets.filter((s) => s.iterations > 30);
            const rest = m.sets.filter((s) => s.iterations <= 30);
            return (
              <div className="wp-member" key={m.character}>
                <p><strong>{name(m.character)}</strong></p>
                {m.sets.length === 0 ? <p className="small muted">{t.st_none}</p> : (
                  <>
                    <GainChart rows={confirmed.map((s, i) => ({ key: s.set + (s.second ?? ""), label: `${i + 1}. ` + (s.second ? fill(t.st_pair, { a: name(s.set), b: name(s.second) }) : name(s.set)), gain: s.dps - s.baseDps, pm: 1.96 * Math.hypot(se(s.sd, s.iterations), se(s.baseSd, s.iterations)) }))} format={(v) => num(v, lang)} zeroLabel={t.ch_zero} marginText={(pm) => fill(t.margin, { pm })} label={t.ch_gains} />
                    <ol className="ar-list">{confirmed.map(row)}</ol>
                  </>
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
  const a = useAdvice<StepGain[]>("progression", entryId);
  const gains = a.result;
  const label = (g: StepGain) => fill(tr(t, `pg_${g.step}`), { from: g.from, to: g.to });
  return (
    <section className="tm-box">
      <h4>{t.pg_title}</h4>
      <details className="method"><summary>{t.method}</summary><p className="small muted">{t.pg_text}</p></details>
      <AdviceControls t={t} lang={lang} kind="progression" entryId={entryId} state={a} label={t.pg_run} name={name} />
      {gains && (gains.length === 0 ? <p className="small muted">{t.pg_none}</p> : (<>
        <GainChart rows={gains.map((g, i) => ({ key: String(i), label: `${name(g.character)} · ${label(g)}`, gain: g.dps - g.baseDps, pm: 1.96 * Math.hypot(se(g.sd, g.iterations), se(g.baseSd, g.iterations)) }))} format={(v) => num(v, lang)} zeroLabel={t.ch_zero} marginText={(pm) => fill(t.margin, { pm })} label={t.ch_gains} />
        <ol className="wp-list small">
          {gains.map((g, i) => {
            const pm = 1.96 * Math.hypot(se(g.sd, g.iterations), se(g.baseSd, g.iterations));
            const gain = g.dps - g.baseDps;
            return (
              <li key={i}>
                <span><strong>{name(g.character)}</strong> · {label(g)}</span>
                <span className={Math.abs(gain) <= pm ? "muted" : gain > 0 ? "" : "warn"}>
                  <Verdict t={t} gain={gain} pm={pm} /> {fill(t.pg_tie, { gain: `${gain >= 0 ? "+" : "−"}${num(Math.abs(gain), lang)}`, pm: num(pm, lang) })}
                </span>
                <WhyView t={t} lang={lang} name={name} before={g.before} after={g.after} />
              </li>
            );
          })}
        </ol>
      </>))}
    </section>
  );
}

/** What gcsim measured before and after a change: DPS of each member, waits, and the
 *  final stats of the member changed. Values only, as gcsim gives them. */
function WhyView({ t, lang, name, before, after }: { t: Strings; lang: string; name: (k: string) => string; before?: Why | null; after?: Why | null }) {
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
  const diff = (a: number, b: number, f: (v: number) => string) => {
    const d = b - a;
    return <span className={d > 0 ? "up" : d < 0 ? "down" : "muted"}>{d >= 0 ? "+" : "−"}{f(Math.abs(d))}</span>;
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
                <tr key={c + r}><td>{name(c)} · {tr(t, `why_wait_${r}`)}</td><td>{secs(a)}</td><td>{secs(b)}</td><td>{diff(a, b, secs)}</td></tr>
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
function AdviceControls({ t, lang, kind, entryId, state, label, name }: {
  t: Strings; lang: string; kind: AdviceKind; entryId: string; state: AdviceState<unknown> & { busy: boolean }; label: string; name: (k: string) => string;
}) {
  const { result, running, progress, error, created, busy } = state;
  return (
    <>
      {!result && !running && <button className="btn" disabled={busy} onClick={() => runAdvice(kind, entryId)}>{label}</button>}
      {running && (
        <div className="gc-progress">
          <div className="tm-track"><div className="tm-fill" style={{ width: `${progress ? (progress.done / Math.max(progress.total, 1)) * 100 : 0}%` }} /></div>
          {progress && <span className="small">{fill(t.gc_progress, { done: progress.done, total: progress.total })}</span>}
          <button className="btn ghost small" onClick={() => api.gcsimCancel()}>{t.gc_cancel}</button>
        </div>
      )}
      {error != null && <p className="small warn">{errorText(t, error, name)}</p>}
      {result != null && !running && <p className="small muted margin-explain">{t.margin_explain}</p>}
      {result != null && !running && (
        <div className="adv-meta small muted">
          {created && <span>{fill(t.adv_measuredOn, { date: new Date(created * 1000).toLocaleString(lang, { dateStyle: "short", timeStyle: "short" }) })}</span>}
          <button className="btn ghost small" disabled={busy} onClick={() => runAdvice(kind, entryId)}>{t.adv_rerun}</button>
        </div>
      )}
    </>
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
        <span className="tm-mid">{fmt(x.dps / tg, lang)} <span className="small muted">{fill(t.gc_dpsMargin, { pm: fmt(margin(x.sd, x.iterations) / tg, lang), it: fmt(x.iterations, lang) })}</span></span>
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
          <TwinBars names={[fill(t.gc_rankOf, { n: rankOf.get(r.entryId) ?? 0 }), fill(t.gc_rankOf, { n: rankOf.get(o.entryId) ?? 0 })]}
            format={(v) => fmt(v, lang)}
            rows={[{ key: "dps", label: t.cmp_dps, a: r.dps / (r.targets ?? 1), b: o.dps / (o.targets ?? 1) }]} />
          <TwinBars names={[fill(t.gc_rankOf, { n: rankOf.get(r.entryId) ?? 0 }), fill(t.gc_rankOf, { n: rankOf.get(o.entryId) ?? 0 })]}
            format={(v) => count(v, lang)} legend={false}
            rows={[...new Set([...Object.keys(r.profile.reactions), ...Object.keys(o.profile.reactions)])]
              .map((k) => ({ key: k, label: `${reactionName(t, k)} ${t.gc_perFight}`, a: r.profile.reactions[k] ?? 0, b: o.profile.reactions[k] ?? 0 }))
              .filter((x) => x.a > 0 || x.b > 0).sort((x, y) => Math.max(y.a, y.b) - Math.max(x.a, x.b))} />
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

/** Where this team's figures come from: gcsim release, fights, the published rotation
 *  (link to its page on the KQM Sim Database) and gcsim's own viewer. */
function SourceBar({ t, lang, entryId, fights, tag }: { t: Strings; lang: string; entryId: string; fights: number; tag: string }) {
  const [ask, setAsk] = useState(false);
  const [view, setView] = useState<"idle" | "starting" | "started">("idle");
  const [error, setError] = useState<string | null>(null);
  useEffect(() => { setAsk(false); setView("idle"); setError(null); }, [entryId]);
  const start = () => {
    setView("starting"); setError(null);
    api.gcsimView(entryId).then(() => setView("started"), (e) => { setView("idle"); setError(errorText(t, e)); });
  };
  return (
    <div className="tm-source">
      <span className="tm-source-tag small" title={fill(t.src_help, { v: tag })}>
        {fill(t.src_tag, { v: tag, it: fmt(fights, lang) })}
      </span>
      <button className="btn ghost small" onClick={() => api.kqmOpen(entryId).catch((e) => setError(errorText(t, e)))}>{t.src_kqm} ↗</button>
      <button className="btn ghost small" onClick={() => setAsk(!ask)} aria-expanded={ask}>{t.src_view}</button>
      {ask && (
        <div className="tm-source-ask small">
          <p>{t.src_viewAsk}</p>
          {view === "started"
            ? <p className="ok">{t.src_viewStarted}</p>
            : <button className="btn small" disabled={view === "starting"} onClick={start}>{view === "starting" ? t.gc_running : t.src_viewGo}</button>}
        </div>
      )}
      {error && <p className="small warn">{error}</p>}
    </div>
  );
}

interface DetailProps {
  r: Ranked; rank: number; t: Strings; lang: string; name: (k: string) => string; element: Record<string, string>;
  precise?: SimView; running: boolean; onPrecise: () => void;
  /** Teams of the same ranking, to compare with. */
  others: Ranked[]; rankOf: Map<string, number>;
  tab: Tab;
  setTab: (t: Tab) => void;
  /** gcsim release the ranking was measured with. */
  simTag?: string;
}

function TeamDetail({ r, rank, t, lang, name, element, precise, running, onPrecise, others, rankOf, tab, setTab, simTag }: DetailProps) {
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
          <div className="small muted">{tg > 1 ? fill(t.gc_perTarget, { n: tg, sd: fmt(margin(sd, fights) / tg, lang), total: fmt(dps, lang) }) : <>DPS · <Margin t={t} lang={lang} pm={margin(sd, fights)} it={fights} /> · {fill(t.wp_fights, { n: fmt(fights, lang) })}</>}</div>
        </div>
      </div>

      <SourceBar t={t} lang={lang} entryId={r.entryId} fights={fights}
        tag={precise?.result.simVersion ?? simTag ?? ""} />

      <div className="tm-tabs" role="tablist" aria-label={t.tab_label} onKeyDown={(e) => onArrows(e, "[role=tab]")}>
        {TABS.map((k) => (
          <button key={k} role="tab" id={`tab-${k}`} aria-selected={tab === k} aria-controls="tm-tabpanel"
            className={tab === k ? "on" : ""} tabIndex={tab === k ? 0 : -1} onClick={() => setTab(k)}>
            {tr(t, `tab_${k}`)}
          </button>
        ))}
      </div>

      <div className="tm-tabpanel" id="tm-tabpanel" role="tabpanel" aria-labelledby={`tab-${tab}`}>
      {tab === "overview" && (<>
      <section className="tm-box">
        <h4>{t.gc_measuresTitle}</h4>
        {!known ? <p className="muted">{t.gc_noMeasuresLong}</p> : (
          <>
            <p className="small muted">{fill(t.gc_measuresNote, { it: fights })}</p>
            <div className="tm-facts">
              <div>
                <span className="tm-fact-head">{t.gc_reactionsPerFight}</span>
                {reactions.length === 0 ? <span className="muted">{t.gc_noReaction}</span>
                  : <Bars label={t.gc_reactionsPerFight} format={(n) => count(n, lang)}
                      rows={reactions.map(([k, n]) => ({ key: k, label: reactionName(t, k), value: n, color: "var(--gold)" }))} />}
              </div>
              {amplified.length > 0 && (
                <div>
                  <span className="tm-fact-head">{t.gc_amplifiedShare}</span>
                  <Bars label={t.gc_amplifiedShare} format={pct}
                    rows={amplified.map(([k, v]) => ({ key: k, label: reactionName(t, k), value: v, color: "var(--bronze)" }))} />
                </div>
              )}
              {auras.length > 0 && (
                <div>
                  <span className="tm-fact-head">{t.gc_auraUptime}</span>
                  <Bars label={t.gc_auraUptime} format={pct}
                    rows={auras.map(([k, v]) => ({ key: k, label: auraName(t, k), value: v, color: `var(--${k}, var(--ash))` }))} />
                </div>
              )}
              <div>
                <span className="tm-fact-head">{t.gc_damageByElement}</span>
                <Ring label={t.gc_damageByElement} format={pct}
                  parts={elems.map(([e, v]) => ({ key: e, label: elementName(t, e), value: v, color: `var(--${e}, var(--ash))` }))} />
              </div>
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
          <p className="small muted">{t.gc_waitsNote}</p>
          <Bars label={t.gc_slowsYou} format={(s) => `${s.toLocaleString(lang, { maximumFractionDigits: 1 })} s`}
            rows={[...waits].sort((x, y) => y.s - x.s).map((w) => ({ key: w.k + w.why, label: `${name(w.k)} · ${tr(t, `why_wait_${w.why}`)}`, value: w.s, color: `var(--${element[w.k] || "ash"}, var(--ash))` }))} />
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
          <span className="small muted">{fill(t.gc_rotationBy, { n: r.variants })}</span>
          {r.description && <span className="small">{r.description.slice(0, 260)}</span>}
        </div>
      </section>

      <div className="tm-actions">
        {precise
          ? <span className="small ok">{fill(t.gc_preciseDone, { it: precise.result.iterations })}</span>
          : <button className="btn" disabled={running} onClick={onPrecise}>{running ? t.gc_running : t.gc_precise}</button>}
        <span className="small muted">{precise
          ? fill(t.gc_meta, { it: precise.result.iterations, s: Math.round(precise.result.duration), v: precise.result.simVersion })
          : fill(t.gc_metaRank, { it: r.iterations })}</span>
      </div>
      </>)}

      {tg > 1 && tab !== "config" && <p className="small muted">{fill(t.gc_totalsNote, { n: tg })}</p>}
      {tab === "weapons" && <WeaponTest t={t} lang={lang} entryId={r.entryId} name={name} />}
      {tab === "artifacts" && <ArtifactTest t={t} lang={lang} entryId={r.entryId} name={name} />}
      {tab === "sets" && <SetTest t={t} lang={lang} entryId={r.entryId} name={name} />}
      {tab === "progression" && <ProgressionTest t={t} lang={lang} entryId={r.entryId} name={name} />}
      {tab === "compare" && <Compare t={t} lang={lang} r={r} others={others} rankOf={rankOf} name={name} element={element} />}
      {tab === "config" && <ConfigView t={t} entryId={r.entryId} name={name} />}
      </div>
    </article>
  );
}
