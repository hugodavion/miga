import { useEffect, useMemo, useRef, useState } from "react";
import { absenceText, useAbsences } from "../absences";
import { forgetAdvice, useAnyAdviceRunning, useHasAdviceResult } from "../advice";
import type { Nav } from "../App";
import { runAnalysisAction, runOptimize, setAnalysisError, useAnalysisStore } from "../analysis_store";
import { api, type CustomRotation, type GcsimStatus, type ImportView, type PotentialBuild, type Ranked, type SavedAnalysis, type SimView } from "../api";
import { Bars, Ring } from "../charts";
import { fill, tr, type Strings } from "../i18n";
import { auraName, elementName, reactionName } from "../names";
import { errorText, Loading, margin, Margin, notOptimizableText, onArrows, Step } from "../ui";
import { FULL_ENERGY_KEY, fullEnergyOnly, startsFull } from "../energy";
import { carryOf, groupByCarry, optimizeEta, ownBest, PER_CARRY } from "../potential";
import { GameIcon, iconUrl, useIcons } from "../icons_media";
import { GearLines } from "./gcsim/GearLines";

/** Seconds of waiting per fight from which a team is flagged; always written on screen. */
const WAIT_NOTICE_S = 3;
import { ArtifactTest, ProgressionTest, SetTest, SolverTest, WeaponTest } from "./gcsim/AdviceTabs";
import { Compare, ConfigView, SourceBar } from "./gcsim/CompareTab";
import { RotationTab } from "./gcsim/RotationTab";
import { count, fmt, pct, reactionsOf, sorted } from "./gcsim/shared";

export { WeaponTest };

interface Props {
  t: Strings;
  lang: "fr" | "en";
  view: ImportView | null;
  /** Show only teams with this character (from a character sheet). */
  withCharacter?: string | null;
  /** Team to show first (from the home page). */
  entryId?: string | null;
  /** True for "Équipes potentielles" (lvl 90 / 9-9-9 + smart auto-equip + ER rescue). */
  potential?: boolean;
  /** Shared navigation for jumping to character sheets or the other mode. */
  nav?: Nav;
}

interface StoredFilters {
  withChar: string;
  excludedChars: string[];
  searchQuery: string;
  reactionFilter: string;
  onePerCarry: boolean;
  favOnly: boolean;
  customOnly: boolean;
  noErStall: boolean;
  sortBy: "dps" | "gap";
  targets: number;
}

function readFilters(key: string): Partial<StoredFilters> {
  try {
    const raw = sessionStorage.getItem(key);
    return raw ? (JSON.parse(raw) as Partial<StoredFilters>) : {};
  } catch { return {}; }
}

/** Your best teams: every published community rotation you can field, replayed by
 *  gcsim with your own builds, ranked by your DPS (docs/PLAN.md, phase 1). */
/** How many folded filter settings differ from their default: one each, every excluded
 *  member counting once. The search is not counted: it stays visible above the fold.
 *  A setting whose box is not shown (`shown`) is not counted: the user could not find it. */
export function activeFilterCount(f: {
  withChar: string; excludedChars: string[]; reactionFilter: string; onePerCarry: boolean; favOnly: boolean;
  customOnly: boolean; noErStall: boolean; fullOnly: boolean; sortBy: string;
}, shown: { customShown: boolean; carryShown: boolean } = { customShown: true, carryShown: true }): number {
  return [f.withChar, f.reactionFilter, f.onePerCarry && shown.carryShown, f.favOnly, f.customOnly && shown.customShown,
    f.noErStall, !f.fullOnly, f.sortBy !== "dps"].filter(Boolean).length + f.excludedChars.length;
}

export function Gcsim({ t, lang, view, withCharacter = null, entryId = null, potential = false, nav }: Props) {
  const filterKey = potential ? "miga-filters-pot" : "miga-filters-cur";
  const initialFilters = useMemo(() => readFilters(filterKey), [filterKey]);
  const { busy, busyPotential, startedAt, progress, error, epoch, optimize } = useAnalysisStore();
  const adviceBusy = useAnyAdviceRunning();
  const locked = !!busy || adviceBusy;
  const showProgress = busy === "analyze" && progress && (busyPotential === null || busyPotential === potential);
  const etaText = (() => {
    if (!showProgress || !startedAt || progress.done < 6 || progress.done >= progress.total) return "";
    const elapsedSec = (Date.now() - startedAt) / 1000;
    const rem = Math.max(1, Math.round((elapsedSec / progress.done) * (progress.total - progress.done)));
    return rem >= 60
      ? " · " + fill(t.gc_etaMin, { m: Math.floor(rem / 60), s: rem % 60 })
      : " · " + fill(t.gc_etaSec, { s: rem });
  })();
  const [status, setStatus] = useState<GcsimStatus | null>(null);
  const [syncFetched, setSyncFetched] = useState(0);
  useEffect(() => {
    if (busy !== "sync") { setSyncFetched(0); return; }
    let unlisten: (() => void) | undefined;
    api.onKqmSyncProgress?.((n) => setSyncFetched(n)).then((fn) => { unlisten = fn; }).catch(() => {});
    return () => { unlisten?.(); };
  }, [busy]);
  const syncLabel = syncFetched > 0 ? `${t.gc_syncing} (${syncFetched.toLocaleString(lang)})` : t.gc_syncing;
  const [saved, setSaved] = useState<SavedAnalysis | null>(null);
  // Potential: the builds "Optimiser" kept, by rotation, and the "my weapons only" box
  // (off by default: the published build as it is).
  const [builds, setBuilds] = useState<Record<string, PotentialBuild>>({});
  const [ownedOnly, setOwnedOnlyState] = useState<boolean>(() => potential && sessionStorage.getItem("teams-owned-only") === "1");
  const setOwnedOnly = (v: boolean) => { sessionStorage.setItem("teams-owned-only", v ? "1" : "0"); setAnalysisError(null); setOwnedOnlyState(v); };
  const ownedMode = potential && ownedOnly;
  // Rotations whose author does not start with full energy are hidden unless unchecked.
  const [fullOnly, setFullOnlyState] = useState<boolean>(fullEnergyOnly);
  const setFullOnly = (v: boolean) => { sessionStorage.setItem(FULL_ENERGY_KEY, v ? "1" : "0"); setFullOnlyState(v); };
  const [otherSaved, setOtherSaved] = useState<SavedAnalysis | null>(null);
  const [customs, setCustoms] = useState<CustomRotation[]>([]);
  const [customDesc, setCustomDesc] = useState("");
  const [customCfg, setCustomCfg] = useState("");
  const [customAdded, setCustomAdded] = useState(false);
  const [withChar, setWithChar] = useState<string>(withCharacter ?? initialFilters.withChar ?? "");
  useEffect(() => { if (withCharacter != null) setWithChar(withCharacter); }, [withCharacter]);
  const [excludedChars, setExcludedChars] = useState<string[]>(initialFilters.excludedChars ?? []);
  const [searchQuery, setSearchQuery] = useState<string>(initialFilters.searchQuery ?? "");
  const [reactionFilter, setReactionFilter] = useState<string>(initialFilters.reactionFilter ?? "");
  const [onePerCarry, setOnePerCarry] = useState<boolean>(initialFilters.onePerCarry ?? false);
  const [favOnly, setFavOnly] = useState<boolean>(initialFilters.favOnly ?? false);
  const [customOnly, setCustomOnly] = useState<boolean>(initialFilters.customOnly ?? false);
  const [noErStall, setNoErStall] = useState<boolean>(initialFilters.noErStall ?? false);
  const [sortBy, setSortBy] = useState<"dps" | "gap">(initialFilters.sortBy ?? "dps");
  const [favorites, setFavorites] = useState<Set<string>>(() => {
    try {
      const raw = localStorage.getItem("miga-fav-teams");
      return new Set(raw ? (JSON.parse(raw) as string[]) : []);
    } catch { return new Set(); }
  });
  const toggleFav = (id: string) => {
    setFavorites((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id); else next.add(id);
      try { localStorage.setItem("miga-fav-teams", JSON.stringify([...next])); } catch { /* ignore */ }
      return next;
    });
  };
  const [selected, setSelected] = useState<string | null>(entryId);
  useEffect(() => { setSelected(entryId); }, [entryId]);
  // If an explicit team was requested (from Home, a character sheet, or the cross-mode pill)
  // and is hidden by stale sessionStorage filters, clear the blocking filters so it always opens.
  useEffect(() => {
    if (!entryId || !saved) return;
    const hit = saved.analysis.ranked.find((r) => r.entryId === entryId);
    if (!hit) return;
    const tg = hit.targets ?? 1;
    if (targets !== tg) setTargets(tg);
    if (withChar && !hit.team.includes(withChar)) setWithChar("");
    if (excludedChars.some((ex) => hit.team.includes(ex))) setExcludedChars([]);
    if (searchQuery.trim()) setSearchQuery("");
    if (reactionFilter && !reactionsOf(hit.profile).some(([rk]) => rk === reactionFilter)) setReactionFilter("");
    if (favOnly && !favorites.has(hit.entryId)) setFavOnly(false);
    if (customOnly && !hit.entryId.startsWith("custom-")) setCustomOnly(false);
    if (noErStall) {
      const maxEr = Math.max(0, ...Object.values(hit.waits ?? {}).map((w) => w.insufficient_energy ?? 0));
      if (maxEr >= WAIT_NOTICE_S) setNoErStall(false);
    }
  }, [entryId, saved]); // eslint-disable-line react-hooks/exhaustive-deps
  const [precise, setPrecise] = useState<Record<string, SimView>>({});
  const [running, setRunning] = useState<string | null>(null);
  // The open tab is kept for the session, across teams and pages.
  const [tab, setTabState] = useState<Tab>(() => (TABS as readonly string[]).includes(sessionStorage.getItem("teams-tab") ?? "") ? sessionStorage.getItem("teams-tab") as Tab : "overview");
  const setTab = (k: Tab) => { sessionStorage.setItem("teams-tab", k); setTabState(k); };
  const detailRef = useRef<HTMLDivElement>(null);
  const shownId = selected ?? "";
  useEffect(() => { detailRef.current?.scrollTo?.(0, 0); }, [shownId, tab]);

  const refresh = (pot = potential) => Promise.all([
    api.gcsimStatus().then(setStatus),
    api.gcsimAnalysis(pot, pot && ownedOnly).then(setSaved),
    api.gcsimAnalysis(!pot).then(setOtherSaved).catch(() => setOtherSaved(null)),
    pot ? api.gcsimPotentialBuilds().then(setBuilds).catch(() => setBuilds({})) : Promise.resolve(setBuilds({})),
    api.customRotationsList?.().then(setCustoms).catch(() => {}),
  ]).catch((e) => setAnalysisError(errorText(t, e)));
  useEffect(() => { refresh(potential); }, [view, potential, epoch, ownedOnly]);

  const name = (k: string) => view?.names[k] ?? k;
  const icons = useIcons();
  const element = useMemo(() => Object.fromEntries((view?.audit.characters ?? []).map((c) => [c.key, c.element ?? ""])), [view]);
  const ownedCons = useMemo(() => Object.fromEntries((view?.audit.characters ?? []).map((c) => [c.key, c.constellation])), [view]);
  const savedComps = useMemo(
    () => new Set((view?.extras.savedTeams ?? []).map((st) => [...st.characters].sort().join("|"))),
    [view],
  );
  useEffect(() => { setPrecise({}); }, [potential]);
  const act = (what: "install" | "sync" | "analyze", f: () => Promise<unknown>) => {
    // A new analysis replaces the precise runs of the old one.
    if (what === "analyze") setPrecise({});
    // A rotation may have changed: its test results are read again, and those that no
    // longer hold are not sent back.
    const run = what === "sync" ? () => f().then((n) => { forgetAdvice(); setPrecise({}); return n; }) : f;
    runAnalysisAction(what, run, (e) => errorText(t, e, name), what === "analyze" ? potential : null);
  };
  const runPrecise = (id: string, potentialGear: boolean) => {
    setRunning(id);
    api.gcsimSimulate(id, potentialGear).then((r) => setPrecise((x) => ({ ...x, [id]: r }))).catch((e) => setAnalysisError(errorText(t, e, name))).finally(() => setRunning(null));
  };

  // Read again when the rotations change (a sync, a custom one added or removed).
  const absences = useAbsences(`${status?.fetchedAt}-${status?.cached}-${epoch}-${saved?.created}`);

  const ranked = saved?.analysis.ranked ?? [];
  const otherDpsByEntry = useMemo(
    () => new Map((otherSaved?.analysis.ranked ?? []).map((r) => [r.entryId, r.dps])),
    [otherSaved],
  );
  const [targets, setTargets] = useState<number>(initialFilters.targets ?? 1);
  useEffect(() => {
    try {
      sessionStorage.setItem(filterKey, JSON.stringify({ withChar, excludedChars, searchQuery, reactionFilter, onePerCarry, favOnly, customOnly, noErStall, sortBy, targets }));
    } catch { /* ignore */ }
  }, [filterKey, withChar, excludedChars, searchQuery, reactionFilter, onePerCarry, favOnly, customOnly, noErStall, sortBy, targets]);
  // Filters are folded so the list starts near the top; not kept between visits.
  const [filtersOpen, setFiltersOpen] = useState(false);

  const hasActiveFilters = Boolean(withChar || excludedChars.length > 0 || searchQuery.trim() || reactionFilter || onePerCarry || favOnly || customOnly || noErStall || !fullOnly || sortBy !== "dps");
  const resetFilters = () => {
    setWithChar("");
    setExcludedChars([]);
    setSearchQuery("");
    setReactionFilter("");
    setOnePerCarry(false);
    setFavOnly(false);
    setCustomOnly(false);
    setNoErStall(false);
    setFullOnly(true); // its default is on: the reset button shows whenever it is off
    setSortBy("dps");
  };
  // The teams that count for ranks and comparisons: the energy choice hides rotations on
  // Home and My characters too, so numbers agree across the pages.
  const counted = useMemo(() => (fullOnly ? ranked.filter(startsFull) : ranked), [ranked, fullOnly]);
  // Ranks within each number of targets (the ranking lists 1 target first, then 2…).
  const rankOf = useMemo(() => {
    const seen = new Map<number, number>();
    return new Map(counted.map((r) => {
      const n = (seen.get(r.targets ?? 1) ?? 0) + 1;
      seen.set(r.targets ?? 1, n);
      return [r.entryId, n];
    }));
  }, [counted]);
  const targetCounts = useMemo(() => {
    const m = new Map<number, number>();
    for (const r of ranked) m.set(r.targets ?? 1, (m.get(r.targets ?? 1) ?? 0) + 1);
    return [...m.entries()].sort((a, b) => a[0] - b[0]);
  }, [ranked]);
  const activeTargets = targetCounts.length > 0 && !targetCounts.some(([n]) => n === targets)
    ? targetCounts[0][0]
    : targets;
  const chars = useMemo(() => [...new Set(ranked.flatMap((r) => r.team))].sort((a, b) => name(a).localeCompare(name(b), lang)),
    [ranked, view]); // eslint-disable-line react-hooks/exhaustive-deps
  const allReactions = useMemo(() => {
    const counts = new Map<string, number>();
    for (const r of ranked) {
      for (const [rk] of reactionsOf(r.profile)) counts.set(rk, (counts.get(rk) ?? 0) + 1);
    }
    return [...counts.entries()].sort((a, b) => b[1] - a[1]).map(([rk]) => rk);
  }, [ranked]);
  const filtered = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    const base = ranked.filter((r) => {
      if ((r.targets ?? 1) !== activeTargets) return false;
      if (fullOnly && !startsFull(r)) return false;
      if (withChar && !r.team.includes(withChar)) return false;
      if (excludedChars.length > 0 && excludedChars.some((ex) => r.team.includes(ex))) return false;
      if (reactionFilter && !reactionsOf(r.profile).some(([rk]) => rk === reactionFilter)) return false;
      if (favOnly && !favorites.has(r.entryId)) return false;
      if (customOnly && !r.entryId.startsWith("custom-")) return false;
      if (noErStall) {
        const maxEr = Math.max(0, ...Object.values(r.waits ?? {}).map((w) => w.insufficient_energy ?? 0));
        if (maxEr >= WAIT_NOTICE_S) return false;
      }
      if (q) {
        const matchChar = r.team.some((k) => name(k).toLowerCase().includes(q) || k.toLowerCase().includes(q));
        const matchReact = reactionsOf(r.profile).some(([rk]) => reactionName(t, rk).toLowerCase().includes(q));
        if (!matchChar && !matchReact) return false;
      }
      return true;
    });
    const dedup = !onePerCarry ? base : (() => {
      const seen = new Set<string>();
      return base.filter((r) => {
        const c = carryOf(r) ?? r.team[0] ?? r.entryId;
        if (seen.has(c)) return false;
        seen.add(c);
        return true;
      });
    })();
    if (sortBy === "gap") {
      return [...dedup].sort((a, b) => {
        const gapA = a.publishedDps - a.dps / (a.targets ?? 1);
        const gapB = b.publishedDps - b.dps / (b.targets ?? 1);
        return gapB - gapA;
      });
    }
    return dedup;
  }, [ranked, activeTargets, withChar, excludedChars, reactionFilter, favOnly, favorites, customOnly, noErStall, searchQuery, onePerCarry, sortBy, t, view, fullOnly]); // eslint-disable-line react-hooks/exhaustive-deps
  // Potential: the best teams of each main DPS (never ten of the account's best DPS).
  const groups = useMemo(() => (potential ? groupByCarry(filtered, activeTargets, PER_CARRY) : []), [potential, filtered, activeTargets]);
  const hasCustomRanked = useMemo(() => ranked.some((r) => r.entryId.startsWith("custom-")), [ranked]);
  const activeCount = activeFilterCount({ withChar, excludedChars, reactionFilter, onePerCarry, favOnly, customOnly, noErStall, fullOnly, sortBy },
    { customShown: hasCustomRanked, carryShown: !potential });
  const favCount = useMemo(() => ranked.filter((r) => (r.targets ?? 1) === activeTargets && favorites.has(r.entryId)).length, [ranked, activeTargets, favorites]);
  const list = potential ? groups.flatMap((g) => g.teams) : filtered;
  const best = list[0]?.dps ?? 1;
  const current = list.find((r) => r.entryId === selected) ?? list[0] ?? null;
  // Teams still to optimise: asked one by one, never twice for the same build.
  const pendingOf = (rs: Ranked[]) => rs.filter((r) => !builds[r.entryId]).map((r) => r.entryId);
  const optimise = (ids: string[]) => {
    if (ids.length === 0) return;
    runOptimize(ids, api.gcsimOptimize, (e) => ((e as { code?: string } | null)?.code === "cancelled" ? t.gc_optCancelled : errorText(t, e, name)));
  };

  if (!view) return <div className="empty-state"><p>{t.gc_noAccount}</p></div>;
  if (!status) return <Loading text={t.loading} />;

  const ready = status.installed && status.cached > 0;
  const setupDone = ready && !!saved?.current;
  const analyzeButton = ready && (
    <button className={setupDone ? "btn ghost small" : "btn"} style={setupDone ? undefined : { width: "100%" }} disabled={locked} onClick={() => act("analyze", () => api.gcsimAnalyze(potential, ownedMode))}>
      {busy === "analyze" ? t.gc_analyzing : saved ? t.gc_reanalyze : t.gc_analyze}
    </button>
  );

  const installStep = (
    <Step n={1} done={status.installed} now={!status.installed} title={t.gc_step1}
      text={status.installed ? fill(t.gc_installed, { tag: status.tag }) : fill(t.gc_installAsk, { tag: status.tag, mb: (status.size / 1048576).toFixed(1) })}
      action={!status.installed ? <button className="btn" disabled={!!busy} onClick={() => act("install", api.gcsimInstall)}>{busy === "install" ? t.gc_installing : t.gc_install}</button> : null} />
  );
  const syncStep = (
    <Step n={2} done={status.cached > 0} now={status.installed && !status.cached} title={t.gc_step2}
      text={status.cached ? fill(t.gc_cached, { n: status.cached.toLocaleString(lang), date: new Date((status.fetchedAt ?? 0) * 1000).toLocaleDateString(lang) }) : t.gc_syncAsk}
      action={<button className={status.cached ? "btn ghost small" : "btn"} disabled={!!busy} onClick={() => act("sync", api.kqmSync)}>{busy === "sync" ? syncLabel : status.cached ? t.gc_resync : t.gc_sync}</button>} />
  );

  const ownedBox = potential && ready && (
    <span style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
      <label className="small" style={{ display: "inline-flex", alignItems: "center", gap: 5, cursor: "pointer" }}>
        <input type="checkbox" checked={ownedOnly} disabled={locked} onChange={(e) => setOwnedOnly(e.target.checked)} />
        {t.gc_ownedOnly}
      </label>
      <span className="tm-help muted" role="img" tabIndex={0} title={t.gc_ownedOnlyHelp} aria-label={t.gc_ownedOnlyHelp}>ⓘ</span>
    </span>
  );
  const energyHidden = ranked.filter((r) => (r.targets ?? 1) === activeTargets && !startsFull(r)).length;
  // A filter like the others: lives in the filter block, says how many rotations it hides.
  const fullBox = (
    <label className="small muted" style={{ display: "inline-flex", alignItems: "center", gap: 5, cursor: "pointer" }}>
      <input type="checkbox" checked={fullOnly} disabled={locked} onChange={(e) => setFullOnly(e.target.checked)} />
      {t.gc_fullEnergyOnly}
    </label>
  );
  // Outside the fold: it says why teams are missing even with the filters closed.
  const fullHiddenNote = fullOnly && energyHidden > 0 && <p className="small muted" style={{ margin: 0, flexBasis: "100%" }}>{fill(t.gc_fullEnergyHidden, { n: energyHidden })}</p>;
  const optimizing = busy === "optimize" && optimize;
  const optEta = optimizing ? optimizeEta(optimize.seconds, optimize.teams - optimize.finished) : null;
  const optimizeProgress = optimizing && (
    <div className="gc-progress">
      <div className="tm-track"><div className="tm-fill" style={{ width: `${(optimize.done / Math.max(optimize.total, 1)) * 100}%` }} /></div>
      <span className="small">
        {fill(t.gc_optimising, { i: Math.min(optimize.finished + 1, optimize.teams), n: optimize.teams })}
        {optEta != null && " · " + fill(t.gc_optEta, { eta: optEta >= 60 ? fill(t.gc_etaMin, { m: Math.floor(optEta / 60), s: optEta % 60 }) : fill(t.gc_etaSec, { s: optEta }) })}
      </span>
      <button className="btn ghost small" onClick={() => api.gcsimCancel("potential")}>{t.gc_cancel}</button>
    </div>
  );
  const allPending = pendingOf(list);
  // One team of the Potential list: its row, then which DPS it shows and where the
  // team stands (published build only / optimised / not optimisable).
  const teamItem = (r: Ranked) => {
    const isFav = favorites.has(r.entryId);
    const b = builds[r.entryId];
    const mine = potential ? ownBest(r, b) : null;
    const optimised = !!b && !b.notOptimizable;
    const pub = ownedMode ? t.gc_pubBuildOwned : t.gc_pubBuild;
    return (
      <li key={r.entryId} className="tm-li">
        <TeamRow r={r} rank={rankOf.get(r.entryId) ?? 0} best={best} t={t} lang={lang} name={name} element={element}
          inGame={savedComps.has([...r.team].sort().join("|"))}
          on={current?.entryId === r.entryId} onPick={() => setSelected(r.entryId)} />
        <button className={`tm-fav ${isFav ? "on" : ""}`} aria-pressed={isFav} title={t.gc_favOnly}
          onClick={() => toggleFav(r.entryId)}>
          {isFav ? "★" : "☆"}
        </button>
        {potential && (
          <div className="tm-pot-line small">
            {optimised && mine ? (
              // Optimised: the DPS with the player's own gear first, the published build under it.
              <>
                <span><strong className="tm-pot-gear">{fmt(mine.dps / (r.targets ?? 1), lang)}</strong> <span className="muted">{mine.current ? t.gc_ownGear : t.gc_withGear}</span></span>
                {!r.ownGear && <span className="muted">{fmt(r.dps / (r.targets ?? 1), lang)} {pub}</span>}
              </>
            ) : (
              <span className="muted">{r.ownGear ? t.gc_ownGear : pub}</span>
            )}
            {b?.notOptimizable && <span className="warn">{notOptimizableText(t, b.notOptimizable, name)}</span>}
            {!b && <span className="muted">{t.gc_notOptimised}</span>}
            {!b && <button className="btn ghost small" disabled={locked} onClick={() => optimise([r.entryId])}>{t.gc_optimise}</button>}
          </div>
        )}
        {optimised && mine && !mine.current && <GearLines gear={b.gear ?? []} name={name} title={t.gc_sameGearNote} />}
      </li>
    );
  };

  return (
    <div className={`tm-page ${ranked.length ? "split" : ""}`}>
      {!ranked.length ? (
        <>
          <header className="tm-head">
            <div>
              <p className="muted">{potential ? t.gc_heroPotential : t.gc_heroText}</p>
            </div>
          </header>

          {!setupDone && (
            <section className="gc-steps">
              {installStep}
              {syncStep}
              <Step n={3} done={!!saved?.current} now={ready && !saved?.current} title={t.gc_step3}
                text={saved ? (saved.current ? fill(t.gc_analysisDone, { n: saved.analysis.ranked.length, date: new Date(saved.created * 1000).toLocaleDateString(lang) }) : t.gc_analysisStale) : t.gc_analysisAsk}
                action={analyzeButton || null} />
            </section>
          )}
          {ownedBox}
          {showProgress && (
            <div className="gc-progress">
              <div className="tm-track"><div className="tm-fill" style={{ width: `${(progress.done / Math.max(progress.total, 1)) * 100}%` }} /></div>
              <span className="small">{Math.round((progress.done / Math.max(progress.total, 1)) * 100)} % · {fill(t.gc_progress, { done: progress.done, total: progress.total })}{etaText}</span>
              <button className="btn ghost small" onClick={() => api.gcsimCancel("analysis")}>{t.gc_cancel}</button>
            </div>
          )}
          {error && <p className="small warn">{error}</p>}
        </>
      ) : (
        <div className="tm-layout">
          {/* Left sidebar: compact controls, filters, and scrolling ranking list */}
          <aside className="tm-sidebar">
            <div className="tm-sidebar-controls">
              {/* A saved ranking hides the first-run steps, but gcsim can be missing again (a
                  new M.I.G.A. ships another release, an antivirus removed it): without this
                  the page would ask to run the analysis again with no way to do it. */}
              {!ready && (
                <div className="gc-steps">
                  {!status.installed && installStep}
                  {!status.cached && syncStep}
                </div>
              )}
              {/* One row: recompute, optimise all, owned weapons only (help in a tooltip). */}
              <div className="row" style={{ marginTop: 0, gap: 6, flexWrap: "wrap", alignItems: "center" }}>
                {analyzeButton}
                {potential && allPending.length > 0 && (
                  <button className="btn ghost small" disabled={locked} onClick={() => optimise(allPending)}>{t.gc_optimiseAll}</button>
                )}
                {ownedBox}
              </div>
              {saved && !saved.current && !busy && <p className="small warn" style={{ margin: 0 }}>{t.gc_analysisStale}</p>}
              {status?.fetchedAt && !busy && Math.floor((Date.now() / 1000 - status.fetchedAt) / 86400) >= 30 && (
                <div className="row" style={{ marginTop: 0, justifyContent: "space-between", gap: 6 }}>
                  <span className="small warn">{fill(t.gc_kqmOld, { days: Math.floor((Date.now() / 1000 - status.fetchedAt) / 86400) })}</span>
                  <button className="btn ghost small" onClick={() => act("sync", api.kqmSync)}>{t.gc_resync}</button>
                </div>
              )}

              {showProgress && (
                <div className="gc-progress">
                  <div className="tm-track"><div className="tm-fill" style={{ width: `${(progress.done / Math.max(progress.total, 1)) * 100}%` }} /></div>
                  <span className="small">{Math.round((progress.done / Math.max(progress.total, 1)) * 100)} % · {fill(t.gc_progress, { done: progress.done, total: progress.total })}{etaText}</span>
                  <button className="btn ghost small" onClick={() => api.gcsimCancel("analysis")}>{t.gc_cancel}</button>
                </div>
              )}
              {optimizeProgress}
              {error && <p className="small warn" style={{ margin: 0 }}>{error}</p>}

              <div className={`tm-filters ${hasActiveFilters ? "active" : ""}`}>
                {targetCounts.length > 1 && (
                  <div className="segmented small-seg" role="group" aria-label={t.gc_targets}>
                    {targetCounts.map(([n, c]) => (
                      <button key={n} className={activeTargets === n ? "on" : ""} aria-pressed={activeTargets === n}
                        onClick={() => { setTargets(n); setSelected(null); }}>
                        {fill(n === 1 ? t.gc_oneTarget : t.gc_nTargets, { n })} ({c})
                      </button>
                    ))}
                  </div>
                )}
                <span className="search-wrap tm-search">
                  <input
                    className="search"
                    placeholder={t.gc_searchPlaceholder}
                    value={searchQuery}
                    onChange={(e) => setSearchQuery(e.target.value)}
                    aria-label={t.gc_searchPlaceholder}
                  />
                  {searchQuery && <button className="search-clear" onClick={() => setSearchQuery("")} aria-label={t.clearSearch}>×</button>}
                </span>
                <button className="btn ghost small tm-filters-toggle" aria-expanded={filtersOpen} aria-controls="tm-filters-more" onClick={() => setFiltersOpen((o) => !o)}>
                  {activeCount === 0 ? t.gc_filters : activeCount === 1 ? t.gc_filtersOne : fill(t.gc_filtersN, { n: activeCount })}
                </button>
                {filtersOpen && (<div id="tm-filters-more" className="tm-filters-more">
                  <label className="tm-with">
                    <span className="small muted">{t.gc_with}</span>
                    <select className="select narrow" value={withChar} onChange={(e) => { setWithChar(e.target.value); }}>
                      <option value="">{t.gc_anyone}</option>
                      {chars.map((k) => <option key={k} value={k}>{name(k)}</option>)}
                    </select>
                  </label>
                  <label className="tm-with">
                    <span className="small muted">{t.gc_without}</span>
                    <select className="select narrow" value="" onChange={(e) => {
                      const v = e.target.value;
                      if (v && !excludedChars.includes(v)) setExcludedChars((prev) => [...prev, v]);
                    }}>
                      <option value="">{t.gc_nobody}</option>
                      {chars.filter((k) => !excludedChars.includes(k)).map((k) => <option key={k} value={k}>{name(k)}</option>)}
                    </select>
                  </label>
                  {!potential && (
                    <label className="small muted" style={{ display: "inline-flex", alignItems: "center", gap: 5, cursor: "pointer" }}>
                      <input type="checkbox" checked={onePerCarry} onChange={(e) => setOnePerCarry(e.target.checked)} />
                      {t.gc_onePerCarry}
                    </label>
                  )}
                  <label className="small muted" style={{ display: "inline-flex", alignItems: "center", gap: 5, cursor: "pointer" }}>
                    <input type="checkbox" checked={favOnly} onChange={(e) => setFavOnly(e.target.checked)} />
                    {t.gc_favOnly}{favCount > 0 ? ` (${favCount})` : ""}
                  </label>
                  {hasCustomRanked && (
                    <label className="small muted" style={{ display: "inline-flex", alignItems: "center", gap: 5, cursor: "pointer" }}>
                      <input type="checkbox" checked={customOnly} onChange={(e) => setCustomOnly(e.target.checked)} />
                      {t.gc_customOnly}
                    </label>
                  )}
                  <label className="small muted" style={{ display: "inline-flex", alignItems: "center", gap: 5, cursor: "pointer" }}>
                    <input type="checkbox" checked={noErStall} onChange={(e) => setNoErStall(e.target.checked)} />
                    {fill(t.gc_noErStall, { s: WAIT_NOTICE_S })}
                  </label>
                  {fullBox}
                  <select className="select narrow" value={sortBy} onChange={(e) => setSortBy(e.target.value as "dps" | "gap")} aria-label={t.gc_sortDps}>
                    <option value="dps">{t.gc_sortDps}</option>
                    <option value="gap">{t.gc_sortGap}</option>
                  </select>
                  {allReactions.length > 0 && (
                    <select className="select narrow" value={reactionFilter} onChange={(e) => setReactionFilter(e.target.value)} aria-label={t.gc_allReactions}>
                      <option value="">{t.gc_allReactions}</option>
                      {allReactions.map((rk) => <option key={rk} value={rk}>{reactionName(t, rk)}</option>)}
                    </select>
                  )}
                </div>)}
                {fullHiddenNote}
                <span className="small muted">{fill(t.gc_count, { n: filtered.length })}</span>
                {hasActiveFilters && (
                  <button className="btn ghost small" onClick={resetFilters}>{t.gc_resetFilters}</button>
                )}
                {(withChar || excludedChars.length > 0) && (
                  <div className="tm-chips">
                    {withChar && (
                      <button className="tm-chip with" onClick={() => setWithChar("")}>
                        × {fill(t.gc_withChip, { name: name(withChar) })}
                      </button>
                    )}
                    {excludedChars.map((k) => (
                      <button key={k} className="tm-chip" onClick={() => setExcludedChars((prev) => prev.filter((x) => x !== k))}>
                        × {name(k)}
                      </button>
                    ))}
                  </div>
                )}
              </div>

              <details className="method">
                <summary>{t.gc_moreOptions}</summary>
                <div className="tm-box" style={{ marginTop: 6, display: "flex", flexDirection: "column", gap: 8 }}>
                  <div className="row" style={{ gap: 6, marginTop: 0 }}>
                    <button className="btn ghost small" disabled={locked} onClick={() => act("sync", api.kqmSync)}>
                      {busy === "sync" ? syncLabel : t.gc_resync}
                    </button>
                  </div>
                  <div className="row" style={{ justifyContent: "space-between", marginTop: 0 }}>
                    <span className="small muted">{fill(t.gc_customTitle, { n: customs.length })}</span>
                    {customs.length > 1 && (
                      <button className="btn ghost small" onClick={() => {
                        Promise.all(customs.map((c) => api.customRotationRemove(c.id)))
                          .then(() => refresh(potential))
                          .catch((e) => setAnalysisError(errorText(t, e, name)));
                      }}>{t.gc_customClearAll}</button>
                    )}
                  </div>
                  <div className="row" style={{ gap: 6, marginTop: 0 }}>
                    <input className="select" style={{ flex: 1, minWidth: 0 }} value={customDesc} onChange={(e) => setCustomDesc(e.target.value)} placeholder={t.gc_customDesc} />
                    <button className="btn ghost small" onClick={() => {
                      navigator.clipboard?.readText?.().then((txt) => txt && setCustomCfg(txt)).catch(() => {});
                    }}>{t.gc_paste}</button>
                    <button className="btn small" disabled={!customCfg.trim()} onClick={() => {
                      setAnalysisError(null);
                      setCustomAdded(false);
                      api.customRotationAdd(customDesc, customCfg)
                        .then(() => { setCustomDesc(""); setCustomCfg(""); setCustomAdded(true); refresh(potential); })
                        .catch((e) => setAnalysisError(errorText(t, e, name)));
                    }}>{t.gc_customAdd}</button>
                  </div>
                  <textarea className="tm-config-text" rows={3} style={{ width: "100%", resize: "vertical" }}
                    value={customCfg} onChange={(e) => setCustomCfg(e.target.value)} placeholder={t.gc_customPlaceholder} />
                  {customAdded && <p className="small ok" style={{ margin: 0 }}>{t.gc_customAdded}</p>}
                  {customs.length > 0 && (
                    <ul className="small" style={{ margin: "6px 0 0", paddingLeft: 16 }}>
                      {customs.map((c) => (
                        <li key={c.id} className="row" style={{ justifyContent: "space-between", gap: 6, marginTop: 4 }}>
                          <span><strong>{c.team.join(" · ")}</strong>{c.description ? ` — ${c.description}` : ""}</span>
                          <button className="btn ghost small" onClick={() => api.customRotationRemove(c.id).then(() => refresh(potential)).catch((e) => setAnalysisError(errorText(t, e, name)))}>{t.gc_customRemove}</button>
                        </li>
                      ))}
                    </ul>
                  )}
                </div>
              </details>
            </div>

            <section className="tm-list tm-pane" aria-label={t.gc_ranking} onKeyDown={(e) => onArrows(e, ".tm-row")}>
              {filtered.length === 0 && (
                <div className="tm-empty">
                  <p style={{ margin: 0 }}>{t.gc_noMatch}</p>
                  {hasActiveFilters && (
                    <button className="btn ghost small" style={{ marginTop: 8 }} onClick={resetFilters}>{t.gc_resetFilters}</button>
                  )}
                </div>
              )}
              {potential ? groups.map((g) => {
                const todo = pendingOf(g.teams);
                return (
                  <section key={g.carry} className="tm-group">
                    <div className="row" style={{ marginTop: 6, justifyContent: "space-between", gap: 6 }}>
                      <strong className="tm-group-who"><GameIcon src={iconUrl(icons, g.carry)} className="gm-avatar" />{g.teams.length === 1 ? fill(t.gc_carryGroupOne, { who: name(g.carry) }) : fill(t.gc_carryGroup, { who: name(g.carry), n: g.teams.length })}</strong>
                      {todo.length > 0 && (
                        <button className="btn ghost small" disabled={locked} onClick={() => optimise(todo)}>
                          {/* Once one team of the group is done, the button says how many are left. */}
                          {todo.length === g.teams.length
                            ? (todo.length === 1 ? t.gc_optimiseCarryOne : fill(t.gc_optimiseCarry, { n: todo.length }))
                            : (todo.length === 1 ? t.gc_optimiseRestOne : fill(t.gc_optimiseRest, { n: todo.length }))}
                        </button>
                      )}
                    </div>
                    <ol>{g.teams.map(teamItem)}</ol>
                  </section>
                );
              }) : (
                <ol>
                  {list.map((r) => {
                    const isFav = favorites.has(r.entryId);
                    return (
                      <li key={r.entryId} className="tm-li">
                        <TeamRow r={r} rank={rankOf.get(r.entryId) ?? 0} best={best} t={t} lang={lang} name={name} element={element}
                          inGame={savedComps.has([...r.team].sort().join("|"))}
                          on={current?.entryId === r.entryId} onPick={() => setSelected(r.entryId)} />
                        <button className={`tm-fav ${isFav ? "on" : ""}`} aria-pressed={isFav} title={t.gc_favOnly}
                          onClick={() => toggleFav(r.entryId)}>
                          {isFav ? "★" : "☆"}
                        </button>
                      </li>
                    );
                  })}
                </ol>
              )}
              <p className="small muted">{t.gc_listLegend}</p>

              {saved && Object.keys(saved.analysis.unequipped).length > 0 && (
                <div className="tm-unlock">
                  <strong>{t.gc_unlockTitle}</strong>
                  <p className="muted small">{t.gc_unlockText}</p>
                  <ul>
                    {Object.entries(saved.analysis.unequipped).sort((a, b) => b[1] - a[1]).slice(0, 8).map(([k, n]) => (
                      <li key={k}>
                        {nav ? (
                          <button className="tm-name link" style={{ borderColor: `var(--${element[k] || "ash"}, var(--ash))` }} onClick={() => nav.openCharacter(k)}>
                            {name(k)}
                          </button>
                        ) : (
                          <span className="tm-name" style={{ borderColor: `var(--${element[k] || "ash"}, var(--ash))` }}>{name(k)}</span>
                        )}{" "}
                        <span className="tm-plus">{fill(t.gc_unlockCount, { n })}</span>
                      </li>
                    ))}
                  </ul>
                </div>
              )}
              {saved && (saved.analysis.excluded?.length ?? 0) > 0 && (
                <details className="small muted">
                  <summary>{fill(t.gc_excludedTitle, { n: saved.analysis.excluded!.length })}</summary>
                  <ul>
                    {saved.analysis.excluded!.map((x) => (
                      <li key={x.entryId}>
                        <strong>{x.team.map(name).join(" · ")}</strong>
                        {x.reason === "missingWeapon" ? (
                          // Nothing was measured for this one: say what the rotation waits on.
                          x.missingWeapons?.map((w) => (
                            <div key={`${w.character}-${w.family}`}>{fill(t.gc_excludedWeapon, {
                              weapon: w.family === "favonius" ? t.gc_weaponFavonius : t.gc_weaponSacrificial,
                              who: name(w.character),
                            })}</div>
                          ))
                        ) : (
                        <div>{fill(x.reason === "scriptStalled" ? t.gc_excludedStalled : t.gc_excludedCons, {
                          cons: x.missingConstellations,
                          wait: x.cooldownWait.toLocaleString(lang, { maximumFractionDigits: 1 }),
                          waitLimit: x.waitLimit,
                          // Per target on both sides, so the two figures compare.
                          dps: fmt(x.dps / x.targets, lang),
                          limit: x.limitPct,
                          published: fmt(x.publishedDps, lang),
                        })}</div>
                        )}
                      </li>
                    ))}
                  </ul>
                </details>
              )}
              {absences && Object.keys(absences.characters).length > 0 && (
                <details className="small muted">
                  <summary>{fill(t.abs_title, { n: Object.keys(absences.characters).length })}</summary>
                  <ul>
                    {Object.entries(absences.characters).map(([k, a]) => (
                      <li key={k}>{absenceText(t, lang, a, name(k), name, view.gcsimVersion, absences.fetchedAt)}</li>
                    ))}
                  </ul>
                </details>
              )}
              {saved && saved.analysis.failed + saved.analysis.timedOut > 0 && <p className="muted small">{fill(t.gc_failed, { n: saved.analysis.failed + saved.analysis.timedOut })}</p>}
              {saved && (
                <p className="muted small">
                  {fill(t.gc_footerMeta, {
                    n: saved.analysis.ranked.length,
                    s: Math.max(1, Math.round(saved.analysis.seconds)),
                    date: new Date(saved.created * 1000).toLocaleDateString(lang),
                  })}
                </p>
              )}
            </section>
          </aside>

          {/* Right pane: full-height team detail from topbar to bottom */}
          <div className="tm-pane tm-detail-pane" ref={detailRef}>
            {current && (
              <TeamDetail r={current} rank={rankOf.get(current.entryId) ?? 0} t={t} lang={lang} name={name} element={element} ownedCons={ownedCons} builds={view.builds}
                precise={precise[current.entryId]} running={running === current.entryId} onPrecise={() => runPrecise(current.entryId, potential && !ownBest(current, builds[current.entryId])?.current)}
                others={counted.filter((x) => (x.targets ?? 1) === activeTargets && x.entryId !== current.entryId)} rankOf={rankOf} tab={tab} setTab={setTab} simTag={saved?.gcsimTag ?? undefined}
                potential={potential} ownedMode={ownedMode} build={builds[current.entryId]} locked={locked}
                onOptimise={() => optimise([current.entryId])}
                otherDps={otherDpsByEntry.get(current.entryId)} nav={nav}
                fav={favorites.has(current.entryId)} onToggleFav={() => toggleFav(current.entryId)}
                onExcludeTeam={() => { setExcludedChars(current.team); setWithChar(""); setSelected(null); }} />
            )}
          </div>
        </div>
      )}
    </div>
  );
}

/** Tabs of a team's detail; the one open stays open when another team is picked. */
const TABS = ["overview", "solver", "weapons", "artifacts", "sets", "progression", "compare", "rotation", "config"] as const;
type Tab = (typeof TABS)[number];

/** Reactions shown on a list row (the detail shows them all). */
const ROW_REACTIONS = 3;

interface RowProps {
  r: Ranked; rank: number; best: number; t: Strings; lang: string; name: (k: string) => string;
  element: Record<string, string>; inGame?: boolean; on: boolean; onPick: () => void;
}

function TeamRow({ r, rank, best, t, lang, name, element, inGame = false, on, onPick }: RowProps) {
  const icons = useIcons();
  const carry = carryOf(r);
  const reactions = reactionsOf(r.profile);
  const known = Object.keys(r.profile.elements).length > 0;
  const maxErWait = Math.max(0, ...Object.values(r.waits ?? {}).map((w) => w.insufficient_energy ?? 0));
  return (
    <button className={`tm-row ${on ? "on" : ""}`} aria-current={on} onClick={onPick}>
      <span className={`tm-medal m${rank}`}>{rank}</span>
      <span className="tm-names">
        {r.team.map((k) => (
          <span key={k} title={name(k)} className={`tm-name ${k === carry ? "carry" : ""}`} style={{ borderColor: `var(--${element[k] || "ash"}, var(--ash))` }}>
            <GameIcon src={iconUrl(icons, k)} className="gm-avatar" /> {name(k)}
          </span>
        ))}
      </span>
      <span className="tm-dps">
        <span>{fmt(r.dps / (r.targets ?? 1), lang)} <span className="tm-dps-unit">{(r.targets ?? 1) > 1 ? t.gc_dpsPerTargetUnit : "DPS"}</span></span>
        {inGame && <span className="tag" style={{ fontSize: "0.66rem", padding: "1px 5px" }}>{t.gc_savedInGame}</span>}
        {r.entryId.startsWith("custom-") && <span className="tag" style={{ fontSize: "0.66rem", padding: "1px 5px" }}>{t.gc_customTag}</span>}
        {maxErWait >= WAIT_NOTICE_S && <span className="warn small" title={fill(t.gc_waitNotice, { s: WAIT_NOTICE_S })}>{fill(t.gc_erStall, { s: Math.round(maxErWait) })}</span>}
      </span>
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

interface DetailProps {
  r: Ranked; rank: number; t: Strings; lang: string; name: (k: string) => string; element: Record<string, string>;
  ownedCons: Record<string, number>;
  builds: ImportView["builds"];
  precise?: SimView; running: boolean; onPrecise: () => void;
  /** Teams of the same ranking, to compare with. */
  others: Ranked[]; rankOf: Map<string, number>;
  tab: Tab;
  setTab: (t: Tab) => void;
  /** gcsim release the ranking was measured with. */
  simTag?: string;
  /** Whether potential mode is active. */
  potential?: boolean;
  /** Potential: the "my weapons only" box is checked. */
  ownedMode?: boolean;
  /** Potential: the build "Optimiser" kept for this team, if any. */
  build?: PotentialBuild;
  locked?: boolean;
  onOptimise?: () => void;
  /** This same team's DPS in the opposite mode (Current vs Potential), when computed. */
  otherDps?: number;
  nav?: Nav;
  fav: boolean;
  onToggleFav: () => void;
  onExcludeTeam: () => void;
}

function TeamDetail({ r, rank, t, lang, name, element, ownedCons, builds, precise, running, onPrecise, others, rankOf, tab, setTab, simTag, potential = false, ownedMode = false, build, locked = false, onOptimise, otherDps, nav, fav, onToggleFav, onExcludeTeam }: DetailProps) {
  const icons = useIcons();
  const [copiedSummary, setCopiedSummary] = useState(false);
  const [expandDesc, setExpandDesc] = useState(false);
  useEffect(() => { setCopiedSummary(false); setExpandDesc(false); }, [r.entryId]);
  // Potential: the player's own number to show, if it is not the published build's.
  const mine = potential ? ownBest(r, build) : null;
  // When that number is the current gear's, the tools below work on it, as in "Current".
  const potentialGear = potential && !mine?.current;
  const adviceMode = { potential: potentialGear };
  // Potential: no gear is invented for a team that was not optimised (or cannot be).
  const needsOptimise = potentialGear && (!build || !!build.notOptimizable);
  const cachedTab: Partial<Record<Tab, boolean>> = {
    solver: useHasAdviceResult("solver", r.entryId, adviceMode),
    weapons: useHasAdviceResult("weapons", r.entryId, adviceMode),
    artifacts: useHasAdviceResult("artifacts", r.entryId, adviceMode),
    sets: useHasAdviceResult("sets", r.entryId, adviceMode),
    progression: useHasAdviceResult("progression", r.entryId, adviceMode),
  };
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
  // Potential: the DPS with the player's own gear is the one that matters to them, so
  // it is the big number, and the comparison and fight count follow it.
  const gear = !precise ? mine : null;
  const bigDps = gear?.dps ?? dps, bigSd = gear?.sd ?? sd, bigFights = gear?.iterations ?? fights;
  const pubLabel = ownedMode ? t.gc_pubBuildOwned : t.gc_pubBuild;
  // Potential: which gear the big number was measured with.
  const gearLabel = potential ? (mine?.current ? t.gc_ownGear : gear || precise ? t.gc_withGear : pubLabel) : null;
  // The breakdown under it is the player's own only when measured on their gear: a
  // precise run is, and so is the screening when the current gear won.
  const yourBreakdown = !potential || !!precise || !!r.ownGear;
  // gcsim's DPS is the total over all targets; the published one is per target.
  const reach = dps / tg / Math.max(r.publishedDps, 1);
  const reactions = reactionsOf(profile);
  const amplified = sorted(profile.amplified);
  const elems = sorted(profile.elements);
  const auras = sorted(profile.auras);
  const known = elems.length > 0;
  const copySummary = () => {
    const ver = precise?.result.simVersion ?? simTag ?? "";
    const modeLabel = potential ? t.gc_modePotential : t.gc_modeCurrent;
    // Who deals what is copied only when it was measured on the same gear as the total.
    const samePlay = !gear || (gear.current && !!r.ownGear);
    const lines = [
      `**${r.team.map(name).join(" · ")}** — ${fmt(bigDps / tg, lang)} DPS (#${rank} · ${modeLabel}${gearLabel ? ` · ${gearLabel}` : ""}${ver ? ` · gcsim ${ver}` : ""})`,
      ...(samePlay ? [...perChar].sort((a, b) => b[1] - a[1]).map(([k, v]) => `• ${name(k)}: ${fmt(v, lang)} DPS (${Math.round((v / Math.max(dps, 1)) * 100)}%)`) : []),
      ...(r.entryId.startsWith("custom-") ? [] : [`https://db.kqm.gg/db/${r.entryId}`]),
    ];
    navigator.clipboard?.writeText(lines.join("\n")).then(() => {
      setCopiedSummary(true);
      setTimeout(() => setCopiedSummary(false), 2000);
    }).catch(() => {});
  };
  return (
    <article className="tm-detail">
      <div className="tm-detail-head">
        <div>
          <div className="row" style={{ marginTop: 0, gap: 8 }}>
            <span className="tm-pill">{fill(t.gc_rankOf, { n: rank })}</span>
            <button className={`btn ghost small tm-fav-head ${fav ? "on" : ""}`} aria-pressed={fav} onClick={onToggleFav} title={t.gc_favOnly}>
              {fav ? "★" : "☆"}
            </button>
            <button className="btn ghost small" onClick={onExcludeTeam}>{t.gc_excludeTeam}</button>
            <button className="btn ghost small" onClick={copySummary}>{copiedSummary ? t.gc_copiedSummary : t.gc_copySummary}</button>
          </div>
          <div className="tm-detail-members" aria-label={r.team.map(name).join(" · ")}>
            {r.team.map((k) => {
              const b = builds[k];
              const inner = (
                <>
                  <GameIcon src={iconUrl(icons, k)} className="gm-avatar" />
                  <span>{name(k)}</span>
                  {b && <span className="tm-member-cs">{`C${b.constellation}`}</span>}
                </>
              );
              return nav ? (
                <button key={k} className="tm-member-pill" style={{ borderColor: `var(--${element[k] || "ash"}, var(--ash))` }} onClick={() => nav.openCharacter(k, { entryId: r.entryId, potential })}>
                  {inner}
                </button>
              ) : (
                <span key={k} className="tm-member-pill" style={{ borderColor: `var(--${element[k] || "ash"}, var(--ash))` }}>
                  {inner}
                </span>
              );
            })}
          </div>
          {(() => {
            const counts = new Map<string, number>();
            for (const k of r.team) {
              const el = element[k];
              if (el) counts.set(el, (counts.get(el) ?? 0) + 1);
            }
            const activeRes = [...counts.entries()].filter(([, n]) => n >= 2).map(([el]) => el);
            return activeRes.length > 0 ? (
              <div className="row" style={{ marginTop: 6, gap: 6 }}>
                {activeRes.map((el) => (
                  <span key={el} className="tag" title={tr(t, `resd_${el}`)} style={{ borderColor: `var(--${el}, var(--line))`, color: `var(--${el}, var(--gold))` }}>
                    {tr(t, `res_${el}`)}
                  </span>
                ))}
              </div>
            ) : null;
          })()}
          {otherDps != null && nav && (
            <button
              className="btn ghost small"
              style={{ marginTop: 6 }}
              onClick={() => nav.openTeams(null, r.entryId, !potential)}
            >
              {(() => {
                const diff = otherDps - bigDps;
                const rel = bigDps > 0 ? ` · ${diff >= 0 ? "+" : "−"}${Math.abs((diff / bigDps) * 100).toLocaleString(lang, { maximumFractionDigits: 1 })} %` : "";
                return fill(potential ? t.gc_otherModeCur : t.gc_otherModePot, {
                  dps: fmt(otherDps / tg, lang),
                  delta: `${diff >= 0 ? "+" : "−"}${fmt(Math.abs(diff) / tg, lang)}${rel}`,
                });
              })()}
            </button>
          )}
        </div>
        <div className="tm-detail-dps">
          {gearLabel && <div className="small muted">{gearLabel}</div>}
          <div className="tm-big">{fmt(bigDps / tg, lang)}</div>
          {gear && !r.ownGear && <div className="small"><strong>{fmt(dps / tg, lang)}</strong> <span className="muted">{pubLabel}</span></div>}
          <div className="small muted">{tg > 1 ? fill(t.gc_perTarget, { n: tg, sd: fmt(margin(bigSd, bigFights) / tg, lang), total: fmt(bigDps, lang) }) : <>DPS · <Margin t={t} lang={lang} pm={margin(bigSd, bigFights)} it={bigFights} /> · {fill(t.wp_fights, { n: fmt(bigFights, lang) })}</>}</div>
        </div>
      </div>

      <SourceBar t={t} lang={lang} entryId={r.entryId} fights={bigFights}
        tag={precise?.result.simVersion ?? simTag ?? ""} potential={potentialGear} canView={!needsOptimise} />

      {potential && <p className="small muted">{mine?.current ? t.gc_potOwnNote : mine ? t.gc_potOptimisedNote : t.gc_potNote}</p>}
      {(() => {
        const maxCd = Math.max(0, ...waits.filter((w) => w.why === "skill_cd" || w.why === "burst_cd").map((w) => w.s));
        return maxCd >= WAIT_NOTICE_S ? <p className="small warn">{fill(t.gc_cdWarn, { s: Math.round(maxCd), min: WAIT_NOTICE_S })}</p> : null;
      })()}

      <div className="tm-tabs" role="tablist" aria-label={t.tab_label} onKeyDown={(e) => onArrows(e, "[role=tab]")}>
        {TABS.map((k) => (
          <button key={k} role="tab" id={`tab-${k}`} aria-selected={tab === k} aria-controls="tm-tabpanel"
            className={tab === k ? "on" : ""} tabIndex={tab === k ? 0 : -1} onClick={() => setTab(k)}>
            {tr(t, `tab_${k}`)}
            {cachedTab[k] && <span className="tab-dot" aria-hidden />}
          </button>
        ))}
      </div>

      <div className="tm-tabpanel" id="tm-tabpanel" role="tabpanel" aria-labelledby={`tab-${tab}`}>
        {tab === "overview" && (<>
          <section className="tm-box">
            <h4>{t.gc_measuresTitle}</h4>
            {!known ? <p className="muted">{t.gc_noMeasuresLong}</p> : (
              <>
                <p className="small muted">{fill(yourBreakdown ? t.gc_measuresNote : t.gc_measuresNotePub, { it: fights })}</p>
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
              {[...perChar].sort((a, b) => b[1] - a[1]).map(([k, v]) => (
                <div key={k} className="tm-share">
                  {nav ? (
                    <button className="tm-name link" style={{ borderColor: `var(--${element[k] || "ash"}, var(--ash))` }} onClick={() => nav.openCharacter(k, { entryId: r.entryId, potential })}>
                      {name(k)}
                    </button>
                  ) : (
                    <span className="tm-name" style={{ borderColor: `var(--${element[k] || "ash"}, var(--ash))` }}>{name(k)}</span>
                  )}
                  <span className="tm-track"><span className="tm-fill" style={{ width: `${(v / Math.max(dps, 1)) * 100}%`, background: `var(--${element[k] || "ash"}, var(--ash))` }} /></span>
                  <span className="num">{fmt(v, lang)} · <strong>{Math.round((v / Math.max(dps, 1)) * 100)} %</strong></span>
                </div>
              ))}
            </div>
          </section>

          {waits.length > 0 && (
            <section className="tm-waits">
              <div className="row" style={{ marginTop: 0, justifyContent: "space-between", gap: 8 }}>
                <h4>{t.gc_slowsYou}</h4>
                <button className="btn ghost small" onClick={() => setTab("solver")}>{t.gc_fixInSolver}</button>
              </div>
              <p className="small muted">{t.gc_waitsNote}</p>
              <Bars label={t.gc_slowsYou} format={(s) => `${s.toLocaleString(lang, { maximumFractionDigits: 1 })} s`}
                rows={[...waits].sort((x, y) => y.s - x.s).map((w) => ({ key: w.k + w.why, label: `${name(w.k)} · ${tr(t, `why_wait_${w.why}`)}`, value: w.s, color: `var(--${element[w.k] || "ash"}, var(--ash))` }))} />
            </section>
          )}

          <section className="tm-pair">
            <div className="tm-box">
              <span className="small muted">{t.gc_authorBuilds}</span>
              <span className="tm-mid">{fmt(r.publishedDps, lang)} <span className="small muted">DPS</span></span>
              {/* "You reach x %" only holds for a measure with the player's own gear. */}
              {yourBreakdown && (<>
                <span className="tm-track"><span className="tm-fill" style={{ width: `${Math.min(1, reach) * 100}%` }} /></span>
                <span className="small">{fill(reach >= 1 ? t.gc_reachMore : t.gc_reach, { pct: pct(reach) })}</span>
              </>)}
            </div>
            <div className="tm-box">
              <span className="small muted">
                {fill(t.gc_rotationBy, { n: r.variants })}
                {(r.submitter || r.created > 0) && (
                  <> · {fill(t.gc_byAuthor, {
                    who: r.submitter || "KQM",
                    date: r.created > 0 ? new Date(r.created * 1000).toLocaleDateString(lang) : "—",
                  })}</>
                )}
              </span>
              {r.description && (
                <span className="small">
                  {expandDesc || r.description.length <= 260 ? r.description : `${r.description.slice(0, 260)}…`}
                  {r.description.length > 260 && (
                    <>{" "}
                      <button className="btn ghost small" style={{ padding: "1px 6px", fontSize: "0.75rem" }} onClick={() => setExpandDesc((x) => !x)}>
                        {expandDesc ? t.gc_readLess : t.gc_readMore}
                      </button>
                    </>
                  )}
                </span>
              )}
              {r.assumptions && (r.assumptions.targetLevel != null || r.assumptions.energyInterval || Object.keys(r.assumptions.startEnergy ?? {}).length > 0 || Object.keys(r.assumptions.constellations ?? {}).length > 0) && (
                <div className="small muted" style={{ marginTop: 6 }}>
                  <strong>{t.gc_assumptions} :</strong>{" "}
                  {[
                    Object.keys(r.assumptions.constellations ?? {}).length > 0
                      ? r.team.map((k, idx) => {
                          const pub = r.assumptions?.constellations?.[k];
                          if (pub == null) return null;
                          const own = ownedCons[k] ?? 0;
                          const mismatch = pub > own;
                          return (
                            <span key={k} className={mismatch ? "warn" : undefined}>
                              {idx > 0 ? ", " : ""}{mismatch ? `${name(k)} C${pub} (≠ C${own})` : `${name(k)} C${pub}`}
                            </span>
                          );
                        }).filter(Boolean)
                      : null,
                    r.assumptions.targetLevel != null
                      ? " · " + fill(t.gc_assumpTarget, { lvl: r.assumptions.targetLevel, res: r.assumptions.targetResist ?? 10 })
                      : null,
                    r.assumptions.energyInterval
                      ? " · " + fill(t.gc_assumpEnergy, { iv: r.assumptions.energyInterval })
                      : null,
                    Object.keys(r.assumptions.startEnergy ?? {}).length > 0
                      ? " · " + fill(t.gc_startEnergyZero, { names: Object.entries(r.assumptions.startEnergy ?? {}).map(([k, v]) => `${name(k)} ${v}`).join(", ") })
                      : null,
                  ]}
                </div>
              )}
            </div>
          </section>

          <div className="tm-actions">
            {precise
              ? <span className="small ok">{fill(t.gc_preciseDone, { it: precise.result.iterations })}</span>
              : <button className="btn" disabled={running || needsOptimise} onClick={onPrecise}>{running ? t.gc_running : t.gc_precise}</button>}
            <span className="small muted">{precise
              ? fill(t.gc_meta, { it: precise.result.iterations, s: Math.round(precise.result.duration), v: precise.result.simVersion })
              : fill(t.gc_metaRank, { it: r.iterations })}</span>
          </div>
        </>)}

        {needsOptimise && ["solver", "weapons", "artifacts", "sets", "progression", "config"].includes(tab) && (
          <section className="tm-box">
            <p>{build?.notOptimizable ? notOptimizableText(t, build.notOptimizable, name) : t.gc_optimizeFirst}</p>
            {!build && <button className="btn" disabled={locked} onClick={onOptimise}>{t.gc_optimise}</button>}
          </section>
        )}
        {tg > 1 && tab !== "config" && <p className="small muted">{fill(t.gc_totalsNote, { n: tg })}</p>}
        {!(needsOptimise && ["solver", "weapons", "artifacts", "sets", "progression", "config"].includes(tab)) && (<>
        {tab === "solver" && <SolverTest t={t} lang={lang} entryId={r.entryId} team={r.team} name={name} mode={adviceMode} />}
        {tab === "weapons" && <WeaponTest t={t} lang={lang} entryId={r.entryId} name={name} mode={adviceMode} />}
        {tab === "artifacts" && <ArtifactTest t={t} lang={lang} entryId={r.entryId} name={name} mode={adviceMode} />}
        {tab === "sets" && <SetTest t={t} lang={lang} entryId={r.entryId} name={name} mode={adviceMode} />}
        {tab === "progression" && <ProgressionTest t={t} lang={lang} entryId={r.entryId} name={name} mode={adviceMode} />}
        {tab === "compare" && <Compare t={t} lang={lang} r={r} others={others} rankOf={rankOf} name={name} element={element} nav={nav} potential={potential} />}
        {tab === "rotation" && <RotationTab t={t} lang={lang} entryId={r.entryId} potential={potentialGear} author={needsOptimise}
          startEnergy={r.assumptions?.startEnergy} name={name} description={r.description}
          characterDps={Object.fromEntries(perChar)} fights={fights}
          shareBuild={potentialGear ? pubLabel : t.gc_rotShareYours} element={element}
          builtAt={potentialGear ? build?.created : undefined} />}
        {tab === "config" && <ConfigView t={t} entryId={r.entryId} name={name} potential={potentialGear} />}
        </>)}
      </div>
    </article>
  );
}
