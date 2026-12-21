import { absenceText, useAbsences } from "../absences";
import { ownBest } from "../potential";
import { keepStart } from "../energy";
import { SLOTS, activeSetsLabel, artifactCv, fmtCv, fmtValue, statName, totalCv } from "../build";
import { useEffect, useMemo, useRef, useState } from "react";
import { getCachedCharacterStats, loadCharacterStats, useRosterStats } from "../char_stats";
import { api, type BuildView, type CharacterRow, type CharacterStats, type Element, type ImportView, type PotentialBuild, type Problem, type Ranked } from "../api";
import { ArtifactTest, ProgressionTest, SetTest, SolverTest, WeaponTest } from "./gcsim/AdviceTabs";
import { fill, tr, type Lang, type Strings } from "../i18n";
import { Dot, Loading, errorText, onArrows, problemText, teamOptionLabel } from "../ui";
import { IconClose } from "../Icons";
import { GameIcon, iconUrl, useIcons } from "../icons_media";
import { CARD_STATS, CharCard, cardStatName } from "./roster/CharCard";
import type { CharacterContext, Nav } from "../App";

const ELEMENTS: Element[] = ["pyro", "hydro", "anemo", "electro", "dendro", "cryo", "geo"];
const WEAPON_TYPES = ["sword", "claymore", "polearm", "catalyst", "bow"] as const;
/** gcsim final stats shown, in the in-game order; others only when not zero. */
const MAIN_STATS = ["hp", "atk", "def", "eleMas", "critRate_", "critDMG_", "enerRech_", "heal_"];

type SortKey = "default" | "dps" | "name" | "level" | "cons" | "incomplete" | "cv" | (typeof CARD_STATS)[number];

interface Props {
  t: Strings;
  lang: Lang;
  view: ImportView | null;
  selected: string | null;
  setSelected: (k: string | null) => void;
  charCtx?: CharacterContext | null;
  clearCharCtx?: () => void;
  nav: Nav;
}

/** The player's characters, exactly as exported, with gcsim's final stats. */
export function Roster({ t, lang, view, selected, setSelected, charCtx = null, clearCharCtx, nav }: Props) {
  const icons = useIcons();
  const [element, setElement] = useState<Element | null>(null);
  const [rarity, setRarity] = useState<5 | 4 | null>(null);
  const [weaponType, setWeaponType] = useState<string>("");
  const [query, setQuery] = useState("");
  const [sortBy, setSortBy] = useState<SortKey>("default");
  const [showUnarmed, setShowUnarmed] = useState(false);
  const [statusFilter, setStatusFilter] = useState<"all" | "incomplete" | "gaps">("all");
  const [bestByChar, setBestByChar] = useState<Map<string, number>>(new Map());
  useEffect(() => {
    if (!view) return;
    let live = true;
    Promise.all([
      api.gcsimAnalysis(false).catch(() => null),
      api.gcsimAnalysis(true).catch(() => null),
    ]).then(([cur, pot]) => {
      if (!live) return;
      const ranked = keepStart((cur?.analysis.ranked.length ? cur : pot)?.analysis.ranked ?? []).filter((r) => (r.targets ?? 1) === 1);
      const map = new Map<string, number>();
      ranked.forEach((r) => {
        for (const c of r.team) {
          if (!map.has(c)) map.set(c, r.dps);
        }
      });
      setBestByChar(map);
    });
    return () => { live = false; };
  }, [view]);
  const gaps = useMemo(() => {
    const map = new Map<string, Problem[]>();
    for (const g of view?.gcsimGaps ?? []) {
      const arr = map.get(g.character);
      if (arr) arr.push(g);
      else map.set(g.character, [g]);
    }
    return map;
  }, [view]);
  // gcsim computes a build only when it has a weapon and gcsim knows all of it.
  const statKeys = useMemo(
    () => (view?.audit.characters ?? []).filter((c) => c.known && c.weapon && !gaps.has(c.key)).map((c) => c.key),
    [view, gaps],
  );
  const stats = useRosterStats(statKeys, view);
  const unknownChars = useMemo(() => (view?.audit.characters ?? []).filter((c) => !c.known), [view]);
  const rarityCounts = useMemo(() => {
    let r5 = 0;
    let r4 = 0;
    for (const c of view?.audit.characters ?? []) {
      if (!c.known) continue;
      if (c.rarity === 5) r5 += 1;
      else if (c.rarity === 4) r4 += 1;
    }
    return { r5, r4 };
  }, [view]);
  const hasActiveFilters = Boolean(element || rarity || weaponType || query.trim() || statusFilter !== "all");
  const resetFilters = () => {
    setElement(null);
    setRarity(null);
    setWeaponType("");
    setQuery("");
    setStatusFilter("all");
  };
  const list = useMemo(() => {
    const q = query.trim().toLowerCase();
    const builds = view?.builds ?? {};
    const names = view?.names ?? {};
    const base = (view?.audit.characters ?? [])
      .filter((c) => {
        if (!c.known) return false;
        if (element && c.element !== element) return false;
        if (rarity && c.rarity !== rarity) return false;
        if (weaponType && c.weaponType !== weaponType) return false;
        if (q) {
          const b = builds[c.key];
          const matchChar = c.name.toLowerCase().includes(q) || c.key.toLowerCase().includes(q);
          const matchWeapon = !!c.weapon && c.weapon.name.toLowerCase().includes(q);
          const matchSet = !!b && b.artifacts.some((a) => (names[a.set] ?? a.set).toLowerCase().includes(q));
          if (!matchChar && !matchWeapon && !matchSet) return false;
        }
        if (statusFilter === "incomplete" && c.weapon && c.artifactCount >= 5) return false;
        if (statusFilter === "gaps" && !gaps.has(c.key)) return false;
        return true;
      });
    // Rarity, constellation, name: the order the account arrives in (crates/miga-audit).
    if (sortBy === "default") return base;
    /** The number a "highest first" sort compares; none when there is nothing to compare. */
    const valueOf = (c: CharacterRow): number | undefined => {
      if (sortBy === "cv") return builds[c.key]?.artifacts.length ? totalCv(builds[c.key]) : undefined;
      const entry = stats.get(c.key);
      return entry && "stats" in entry ? entry.stats.stats[sortBy] : undefined;
    };
    return [...base].sort((a, b) => {
      const rarDiff = (b.rarity ?? 0) - (a.rarity ?? 0);
      if (sortBy === "dps") {
        return (bestByChar.get(b.key) ?? 0) - (bestByChar.get(a.key) ?? 0) || rarDiff;
      }
      if (sortBy === "name") {
        return a.name.localeCompare(b.name, lang);
      }
      if (sortBy === "level") {
        return (builds[b.key]?.level ?? 0) - (builds[a.key]?.level ?? 0) || rarDiff;
      }
      if (sortBy === "cons") {
        return b.constellation - a.constellation || rarDiff;
      }
      if (sortBy !== "incomplete") {
        // A missing value goes last: it is not a zero.
        return (valueOf(b) ?? -Infinity) - (valueOf(a) ?? -Infinity) || rarDiff;
      }
      // "incomplete": characters missing weapon or < 5 artifacts first
      const incA = (!a.weapon ? 2 : 0) + (a.artifactCount < 5 ? 1 : 0);
      const incB = (!b.weapon ? 2 : 0) + (b.artifactCount < 5 ? 1 : 0);
      return incB - incA || rarDiff || (builds[b.key]?.level ?? 0) - (builds[a.key]?.level ?? 0);
    });
  }, [view, element, rarity, weaponType, query, sortBy, statusFilter, gaps, bestByChar, stats, lang]);
  const armed = list.filter((c) => c.weapon);
  const unarmed = list.filter((c) => !c.weapon);
  // A result must never hide in the folded group: filters, the "needs gear" sort and
  // an account without any weapon open it whatever the button says.
  const unarmedForced = hasActiveFilters || sortBy === "incomplete" || armed.length === 0;
  const unarmedOpen = unarmedForced || showUnarmed;
  const unarmedFirst = sortBy === "incomplete";
  const measured = [...stats.values()].some((e) => "stats" in e);

  if (!view) return <div className="empty-state"><p>{t.gc_noAccount}</p></div>;

  const card = (c: CharacterRow) => (
    <CharCard
      key={c.key} t={t} lang={lang} row={c} build={view.builds[c.key]} entry={stats.get(c.key)} gaps={gaps.get(c.key) ?? []}
      name={(k) => view.names[k] ?? k} icons={icons} selected={selected === c.key}
      onOpen={() => { clearCharCtx?.(); setSelected(c.key); }}
    />
  );

  const armedGroup = armed.length > 0 && (
    <>
      <h3 className="ro-group-h">{fill(t.ro_groupArmed, { n: armed.length })}</h3>
      <div className="cards-grid">{armed.map(card)}</div>
    </>
  );

  return (
    <div className="roster">
      <div className="roster-main">
        <div className="toolbar">
          <div className="segmented">
            <button className={!element ? "on" : ""} onClick={() => setElement(null)}>{t.all}</button>
            {ELEMENTS.map((e) => (
              <button key={e} className={element === e ? "on" : ""} onClick={() => setElement(e)} title={tr(t, `ele_${e}`)} aria-label={tr(t, `ele_${e}`)}><Dot element={e} /></button>
            ))}
          </div>
          <div className="segmented small-seg" role="group">
            <button className={rarity === null ? "on" : ""} onClick={() => setRarity(null)}>{t.all}</button>
            <button className={rarity === 5 ? "on" : ""} onClick={() => setRarity(5)}>5★ ({rarityCounts.r5})</button>
            <button className={rarity === 4 ? "on" : ""} onClick={() => setRarity(4)}>4★ ({rarityCounts.r4})</button>
          </div>
          <span className="search-wrap">
            <input className="search" placeholder={t.ro_searchPlaceholder} value={query} onChange={(e) => setQuery(e.target.value)} aria-label={t.ro_searchPlaceholder} />
            {query && <button className="search-clear" onClick={() => setQuery("")} aria-label={t.clearSearch}>×</button>}
          </span>
          <select className="select narrow" value={weaponType} onChange={(e) => setWeaponType(e.target.value)} aria-label={t.ro_allWeapons}>
            <option value="">{t.ro_allWeapons}</option>
            {WEAPON_TYPES.map((w) => <option key={w} value={w}>{tr(t, `wt_${w}`)}</option>)}
          </select>
          <select className="select narrow" value={sortBy} onChange={(e) => setSortBy(e.target.value as typeof sortBy)} aria-label={t.ro_sortLabel}>
            <option value="default">{t.ro_sortDefault}</option>
            {bestByChar.size > 0 && <option value="dps">{t.ro_sortDps}</option>}
            <option value="name">{t.ro_sortName}</option>
            <option value="level">{t.ro_sortLevel}</option>
            <option value="cons">{t.ro_sortCons}</option>
            <option value="cv">{t.ro_sortCv}</option>
            {CARD_STATS.map((s) => <option key={s} value={s}>{fill(t.ro_sortStat, { stat: cardStatName(t, s) })}</option>)}
            <option value="incomplete">{t.ro_sortIncomplete}</option>
          </select>
          <div className="segmented small-seg" role="group">
            <button className={statusFilter === "all" ? "on" : ""} onClick={() => setStatusFilter("all")}>{t.ro_filterAll}</button>
            <button className={statusFilter === "incomplete" ? "on" : ""} onClick={() => setStatusFilter("incomplete")}>{t.ro_filterIncomplete}</button>
            {gaps.size > 0 && (
              <button className={statusFilter === "gaps" ? "on" : ""} onClick={() => setStatusFilter("gaps")}>{t.ro_filterGaps} ({gaps.size})</button>
            )}
          </div>
          <span className="small muted">{fill(t.ro_count, { n: list.length })}</span>
          {hasActiveFilters && (
            <button className="btn ghost small" onClick={resetFilters}>{t.gc_resetFilters}</button>
          )}
        </div>

        {unknownChars.length > 0 && (
          <p className="hm-notice small warn" style={{ marginBottom: 12 }}>
            {fill(t.ro_unknownChars, { n: unknownChars.length, list: unknownChars.map((c) => c.name).join(", ") })}
          </p>
        )}

        {list.length === 0 && hasActiveFilters && (
          <div className="tm-empty" style={{ marginBottom: 12 }}>
            <p style={{ margin: 0 }}>{t.gc_noMatch}</p>
            <button className="btn ghost small" style={{ marginTop: 8 }} onClick={resetFilters}>{t.gc_resetFilters}</button>
          </div>
        )}

        <p className="small muted ro-note">
          {measured && <span>{fill(t.ro_cardsNote, { v: view.gcsimVersion })}</span>} <span>{t.ro_cardsCv}</span>
        </p>
        <div onKeyDown={(e) => onArrows(e, ".char-card")}>
          {!unarmedFirst && armedGroup}
          {unarmed.length > 0 && (
            <>
              {unarmedForced
                ? <h3 className="ro-group-h">{t.ro_groupUnarmed} · {unarmed.length}</h3>
                : (
                  <button className="ro-group-h ro-group-btn" aria-expanded={showUnarmed} onClick={() => setShowUnarmed((v) => !v)}>
                    <span aria-hidden>{showUnarmed ? "▾" : "▸"}</span> {t.ro_groupUnarmed} · {unarmed.length}
                  </button>
                )}
              {unarmedOpen && <div className="cards-grid">{unarmed.map(card)}</div>}
            </>
          )}
          {unarmedFirst && armedGroup}
        </div>
        {list.length > 20 && (
          <div className="row" style={{ justifyContent: "center", marginTop: 18 }}>
            <button className="btn ghost small" onClick={() => document.querySelector(".viewport")?.scrollTo({ top: 0, behavior: "smooth" })}>
              {t.backToTop}
            </button>
          </div>
        )}
      </div>

      {selected && (() => {
        // The arrows follow the cards shown; a character opened from another page may
        // be in the folded group: everyone is then reachable.
        const others = unarmedOpen || unarmed.some((c) => c.key === selected) ? unarmed : [];
        const shown = unarmedFirst ? [...others, ...armed] : [...armed, ...others];
        const idx = shown.findIndex((c) => c.key === selected);
        const prevKey = idx > 0 ? shown[idx - 1].key : null;
        const nextKey = idx >= 0 && idx + 1 < shown.length ? shown[idx + 1].key : null;
        return (
          <Drawer
            t={t} lang={lang} view={view} k={selected} icons={icons}
            charCtx={charCtx}
            onClose={() => setSelected(null)}
            onPrev={prevKey ? () => { clearCharCtx?.(); setSelected(prevKey); } : undefined}
            onNext={nextKey ? () => { clearCharCtx?.(); setSelected(nextKey); } : undefined}
            nav={nav}
          />
        );
      })()}
    </div>
  );
}

function Drawer({ t, lang, view, k, icons, charCtx, onClose, onPrev, onNext, nav }: {
  t: Strings; lang: Lang; view: ImportView; k: string; icons: Record<string, string>;
  charCtx?: CharacterContext | null;
  onClose: () => void; onPrev?: () => void; onNext?: () => void; nav: Nav;
}) {
  const row = view.audit.characters.find((c) => c.key === k);
  const b = view.builds[k];
  const name = (x: string) => view.names[x] ?? x;
  const sheetRef = useRef<HTMLElement>(null);
  const [copiedBuild, setCopiedBuild] = useState(false);
  const [copiedGcsim, setCopiedGcsim] = useState(false);
  useEffect(() => {
    setCopiedBuild(false);
    setCopiedGcsim(false);
    sheetRef.current?.scrollTo?.(0, 0);
  }, [k]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
      else if (e.altKey && e.key === "ArrowLeft" && onPrev) { e.preventDefault(); onPrev(); }
      else if (e.altKey && e.key === "ArrowRight" && onNext) { e.preventDefault(); onNext(); }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose, onPrev, onNext]);

  const copyGcsim = () => {
    api.gcsimCharacterConfig?.(k)
      .then((cfg) => navigator.clipboard?.writeText(cfg))
      .then(() => {
        setCopiedGcsim(true);
        setTimeout(() => setCopiedGcsim(false), 2000);
      })
      .catch(() => {});
  };

  const copyBuild = () => {
    if (!b) return;
    const sets = activeSetsLabel(b, name, t.ro_noSetBonus);
    const cvSum = totalCv(b);
    const cached = getCachedCharacterStats(k);
    const parts = [
      `**${row?.name ?? k}** ${fill(t.ro_level, { n: b.level })} C${b.constellation} (${b.talents.auto}/${b.talents.skill}/${b.talents.burst})`,
      b.weapon ? `${name(b.weapon.key)} R${b.weapon.refinement} ${fill(t.ro_level, { n: b.weapon.level })}` : t.flag_noWeapon,
      sets,
      cvSum > 0 ? `${fmtCv(cvSum, lang)} CV` : null,
      cached?.stats.critRate_ != null && cached?.stats.critDMG_ != null
        ? `${fmtValue("critRate_", cached.stats.critRate_, lang)} / ${fmtValue("critDMG_", cached.stats.critDMG_, lang)}`
        : null,
      cached?.stats.enerRech_ != null ? `${statName(t, "enerRech_")} ${fmtValue("enerRech_", cached.stats.enerRech_, lang)}` : null,
    ].filter(Boolean);
    navigator.clipboard?.writeText(parts.join(" · ")).then(() => {
      setCopiedBuild(true);
      setTimeout(() => setCopiedBuild(false), 2000);
    }).catch(() => {});
  };

  return (
    <>
      <div className="sheet-backdrop" onClick={onClose} aria-hidden />
      <aside className="sheet" ref={sheetRef}>
        <header className="drawer-head">
          <div className="drawer-head-top">
            <div className="drawer-ident">
              <GameIcon src={iconUrl(icons, k)} className="gm-avatar-lg" />
              <div style={{ minWidth: 0 }}>
                <h2><Dot element={row?.element ?? null} /> {row?.name ?? k}</h2>
                <p className="muted small">{[row?.element ? tr(t, `ele_${row.element}`) : "", row?.weaponType ? tr(t, `wt_${row.weaponType}`) : ""].filter(Boolean).join(" · ")}</p>
              </div>
            </div>
            <div className="drawer-nav">
              {onPrev && <button className="close" onClick={onPrev} aria-label={t.ro_prevChar} title={`${t.ro_prevChar} (Alt+←)`}>‹</button>}
              {onNext && <button className="close" onClick={onNext} aria-label={t.ro_nextChar} title={`${t.ro_nextChar} (Alt+→)`}>›</button>}
              <button className="close" onClick={onClose} aria-label={t.close}><IconClose /></button>
            </div>
          </div>
          {(charCtx?.entryId || b) && (
            <div className="drawer-actions">
              {charCtx?.entryId && (
                <button className="btn ghost small" onClick={() => nav.openTeams(null, charCtx.entryId, !!charCtx.potential)}>
                  {t.ro_backToTeam}
                </button>
              )}
              {b && <button className="btn ghost small" onClick={copyBuild}>{copiedBuild ? t.ro_copiedBuild : t.ro_copyBuild}</button>}
              {b?.weapon && <button className="btn ghost small" onClick={copyGcsim}>{copiedGcsim ? t.ro_copiedGcsim : t.ro_copyGcsim}</button>}
            </div>
          )}
        </header>
      {b && (
        <div className="drawer-body">
          {(() => {
            const charGaps = view.gcsimGaps.filter((g) => g.character === k);
            if (charGaps.length === 0) return null;
            return (
              <div className="tm-box ro-gap-box">
                <strong className="warn">{fill(t.ro_gapTitle, { v: view.gcsimVersion })}</strong>
                <ul className="small" style={{ margin: "2px 0" }}>
                  {charGaps.map((g, i) => <li key={i}>{problemText(t, g, name)}</li>)}
                </ul>
                <p className="small muted">{t.ro_gapNote}</p>
              </div>
            );
          })()}
          <SheetOptimizer t={t} lang={lang} k={k} charName={row?.name ?? k} name={name} icons={icons} charCtx={charCtx} nav={nav} version={view.gcsimVersion} />
          <GcsimStats t={t} lang={lang} k={k} build={b} name={name} version={view.gcsimVersion} />
          <h3>{t.ro_fromExport}</h3>
          <div className="facts">
            <Fact label={t.ro_levelLabel} value={`${b.level} (${fill(t.ro_ascension, { n: b.ascension })})`} />
            <Fact label={t.colConstellation} value={`C${b.constellation}`} />
            <Fact label={t.ro_talents} value={`${b.talents.auto} / ${b.talents.skill} / ${b.talents.burst}`} />
            <Fact label={t.colWeapon} value={b.weapon ? `${name(b.weapon.key)} · ${fill(t.ro_level, { n: b.weapon.level })} · R${b.weapon.refinement}` : t.none} />
            <Fact label={t.ro_activeSets} value={activeSetsLabel(b, name, t.ro_noSetBonus)} />
            {b.artifacts.length > 0 && (
              <Fact label={t.ro_totalCv} value={`${fmtCv(totalCv(b), lang)} CV`} />
            )}
          </div>
          <p className="small muted">{t.ro_conventions}</p>
          <div className="ro-artifacts">
            {SLOTS.map((slot) => {
              const a = b.artifacts.find((x) => x.slot === slot);
              const cv = a ? artifactCv(a) : 0;
              return (
                <div key={slot} className={`ro-artifact ${a ? "" : "empty"}`}>
                  <div className="row" style={{ marginTop: 0, justifyContent: "space-between", gap: 6 }}>
                    <span className="small muted">{tr(t, `slot_${slot}`)}</span>
                    {a && cv > 0 && <span className="small st-gain">{fmtCv(cv, lang)} CV</span>}
                  </div>
                  {a ? (
                    <>
                      <div className="row" style={{ marginTop: 0, gap: 6 }}>
                        <GameIcon src={iconUrl(icons, a.set)} />
                        <strong>{name(a.set)}</strong>
                      </div>
                      <span className="small">{a.rarity}★ · +{a.level} · {statName(t, a.mainStat)}</span>
                      <ul>{a.substats.map(([s, v]) => (
                        <li key={s} className={s === "critRate_" || s === "critDMG_" ? "sub-crit" : undefined}>
                          <span>{statName(t, s)}</span><span>{fmtValue(s, v, lang)}</span>
                        </li>
                      ))}</ul>
                    </>
                  ) : <span className="small warn">{t.ro_noArtifact}</span>}
                </div>
              );
            })}
          </div>
        </div>
      )}

    </aside>
    </>
  );
}

/** Dedicated character optimization hub directly inside the character drawer:
 *  runs Full Build (solver), Weapons, and Sets & Farming for this character in
 *  their best Current or Potential team. */
function SheetOptimizer({ t, lang, k, charName, name, icons, charCtx, nav, version }: {
  t: Strings; lang: Lang; k: string; charName: string; name: (x: string) => string; icons: Record<string, string>;
  charCtx?: CharacterContext | null; nav: Nav; version: string;
}) {
  const absences = useAbsences(k);
  const absence = absences?.characters[k];
  const [curTeams, setCurTeams] = useState<Ranked[] | undefined>(undefined);
  const [potTeams, setPotTeams] = useState<Ranked[] | undefined>(undefined);
  const [curCount, setCurCount] = useState(0);
  const [potCount, setPotCount] = useState(0);
  const [usePot, setUsePot] = useState(!!charCtx?.potential);
  const [pickedEntry, setPickedEntry] = useState<string>(charCtx?.entryId ?? "");
  const [optTab, setOptTab] = useState<"solver" | "weapons" | "artifacts" | "sets" | "progression">("solver");
  const [potBuild, setPotBuild] = useState<BuildView | null>(null);
  const [builds, setBuilds] = useState<Record<string, PotentialBuild>>({});
  const [buildLoaded, setBuildLoaded] = useState(false);

  useEffect(() => {
    let live = true;
    setCurTeams(undefined);
    setPotTeams(undefined);
    setCurCount(0);
    setPotCount(0);
    setPickedEntry(charCtx?.entryId ?? "");
    Promise.all([
      api.gcsimAnalysis(false).catch(() => null),
      api.gcsimAnalysis(true).catch(() => null),
    ]).then(([cur, pot]) => {
      if (!live) return;
      const cAll = keepStart(cur?.analysis.ranked ?? []).filter((r) => (r.targets ?? 1) === 1 && r.team.includes(k));
      const pAll = keepStart(pot?.analysis.ranked ?? []).filter((r) => (r.targets ?? 1) === 1 && r.team.includes(k));
      const withTarget = (all: Ranked[]) => {
        const top = all.slice(0, 8);
        if (charCtx?.entryId && !top.some((r) => r.entryId === charCtx.entryId)) {
          const hit = (cur?.analysis.ranked ?? []).concat(pot?.analysis.ranked ?? []).find((r) => r.entryId === charCtx.entryId && r.team.includes(k));
          if (hit && all.some((r) => r.entryId === hit.entryId)) return [hit, ...top];
        }
        return top;
      };
      setCurCount(cAll.length);
      setPotCount(pAll.length);
      setCurTeams(withTarget(cAll));
      setPotTeams(withTarget(pAll));
      if (charCtx?.potential != null) {
        setUsePot(charCtx.potential ? pAll.length > 0 : cAll.length === 0 && pAll.length > 0);
      } else {
        setUsePot(cAll.length === 0 && pAll.length > 0);
      }
    });
    return () => { live = false; };
  }, [k, charCtx?.entryId, charCtx?.potential]);

  const hasCur = (curTeams?.length ?? 0) > 0;
  const hasPot = (potTeams?.length ?? 0) > 0;
  const isPot = usePot ? hasPot : (!hasCur && hasPot);
  const activeList = (isPot ? potTeams : curTeams) ?? [];
  const active = activeList.find((r) => r.entryId === pickedEntry) ?? activeList[0] ?? null;
  // Potential, and the team's best measure is the gear worn now: the tools work on it,
  // as on the teams page.
  const onCurrentGear = isPot && !!active && !!ownBest(active, builds[active.entryId])?.current;
  const mode = { potential: isPot && !onCurrentGear };
  const shortK = (dps: number) => `${Math.round(dps / 1000)}k`;

  useEffect(() => {
    setPotBuild(null);
    setBuildLoaded(false);
    if (!isPot || !active) return;
    let live = true;
    // The active team if it was optimised, else the first optimised team of the list:
    // no build is invented for a team that was never optimised.
    api.gcsimPotentialBuilds().catch((): Record<string, PotentialBuild> => ({}))
      .then((all) => {
        if (!live) return null;
        setBuilds(all);
        const src = all[active.entryId] && !all[active.entryId].notOptimizable ? active
          : activeList.find((r) => all[r.entryId] && !all[r.entryId].notOptimizable);
        return src ? api.gcsimPotentialBuild(src.entryId, k) : null;
      })
      .then((res) => { if (live) { setPotBuild(res ?? null); setBuildLoaded(true); } })
      .catch(() => { if (live) { setPotBuild(null); setBuildLoaded(true); } });
    return () => { live = false; };
  }, [isPot, active?.entryId, k]); // eslint-disable-line react-hooks/exhaustive-deps

  return (
    <section className="ro-opt-hub">
      <div className="ro-opt-head">
        <h3>{fill(t.ro_optTitle, { name: charName })}</h3>
        <div className="row" style={{ marginTop: 0, gap: 6, flexWrap: "wrap" }}>
          <button className="btn ghost small" onClick={() => nav.openTeams(k, (!isPot ? active?.entryId : curTeams?.[0]?.entryId) ?? null, false)}>
            {t.ro_teamsCurrent}{curCount > 0 ? ` (${curCount})` : ""}
          </button>
          <button className="btn ghost small" onClick={() => nav.openTeams(k, (isPot ? active?.entryId : potTeams?.[0]?.entryId) ?? null, true)}>
            {t.ro_teamsPotential}{potCount > 0 ? ` (${potCount})` : ""}
          </button>
        </div>
      </div>

      {curTeams === undefined || potTeams === undefined ? (
        <Loading text={t.loading} />
      ) : !active ? (
        <div className="row" style={{ marginTop: 0, justifyContent: "space-between", flexWrap: "wrap", gap: 8 }}>
          {/* A character no rotation can field: say why, an analysis would not change it. */}
          <p className="small muted" style={{ margin: 0 }}>{absences && absence
            ? absenceText(t, lang, absence, charName, name, version, absences.fetchedAt)
            : fill(t.ro_optNoTeam, { name: charName })}</p>
          <button className="btn ghost small" onClick={() => nav.go("gcsim")}>{t.ro_goTeams}</button>
        </div>
      ) : (
        <>
          <div className="ro-opt-ctx">
            {activeList.length > 1 ? (
              <label className="ro-opt-picker">
                <span className="small muted">{t.ro_optPickTeam}</span>
                <select className="select" value={active.entryId} onChange={(e) => setPickedEntry(e.target.value)}>
                  {activeList.map((r) => {
                    const topChar = Object.entries(r.characterDps).sort((a, b) => b[1] - a[1])[0]?.[0];
                    return (
                      <option key={r.entryId} value={r.entryId}>
                        {teamOptionLabel(r.team, r.dps, topChar === k ? t.ro_carryTag : null, name, lang)}
                      </option>
                    );
                  })}
                </select>
              </label>
            ) : (
              <span className="small muted">
                {fill(t.ro_optTeamCtx, {
                  mode: isPot ? t.ro_teamsPotential : t.ro_teamsCurrent,
                  team: active.team.map(name).join(" · "),
                })}
              </span>
            )}
            {hasCur && hasPot && (
              <div className="segmented small-seg" role="group">
                <button className={!isPot ? "on" : ""} onClick={() => { setUsePot(false); setPickedEntry(""); }}>
                  {t.gc_modeCurrent} ({shortK(curTeams![0].dps)})
                </button>
                <button className={isPot ? "on" : ""} onClick={() => { setUsePot(true); setPickedEntry(""); }}>
                  {t.gc_modePotential} ({shortK(potTeams![0].dps)})
                </button>
              </div>
            )}
          </div>

          {onCurrentGear && <p className="small muted">{t.gc_potOwnNote}</p>}
          {mode.potential && buildLoaded && !potBuild && <p className="small muted">{t.ro_notOptimised}</p>}
          {mode.potential && potBuild && (
            <div className="tm-box" style={{ borderColor: "rgba(232, 190, 86, 0.4)" }}>
              <h4 style={{ color: "var(--gold)" }}>{t.ro_potBuildTitle}</h4>
              <p className="small muted">{t.ro_potBuildNote}</p>
              <div className="facts">
                <Fact label={t.ro_levelLabel} value={`${potBuild.level} (${fill(t.ro_ascension, { n: potBuild.ascension })})`} />
                <Fact label={t.ro_talents} value={`${potBuild.talents.auto} / ${potBuild.talents.skill} / ${potBuild.talents.burst}`} />
                <Fact label={t.colWeapon} value={potBuild.weapon ? `${name(potBuild.weapon.key)} · ${fill(t.ro_level, { n: potBuild.weapon.level })} · R${potBuild.weapon.refinement}` : t.none} />
                <Fact label={t.ro_activeSets} value={activeSetsLabel(potBuild, name, t.ro_noSetBonus)} />
                {potBuild.artifacts.length > 0 && (
                  <Fact label={t.ro_totalCv} value={`${fmtCv(totalCv(potBuild), lang)} CV`} />
                )}
              </div>
              <p className="small muted">{t.ro_conventions}</p>
              <div className="ro-artifacts">
                {SLOTS.map((slot) => {
                  const a = potBuild.artifacts.find((x) => x.slot === slot);
                  const cv = a ? artifactCv(a) : 0;
                  return (
                    <div key={slot} className={`ro-artifact ${a ? "" : "empty"}`}>
                      <div className="row" style={{ marginTop: 0, justifyContent: "space-between", gap: 6 }}>
                        <span className="small muted">{tr(t, `slot_${slot}`)}</span>
                        {a && cv > 0 && <span className="small st-gain">{fmtCv(cv, lang)} CV</span>}
                      </div>
                      {a ? (
                        <>
                          <div className="row" style={{ marginTop: 0, gap: 6 }}>
                            <GameIcon src={iconUrl(icons, a.set)} />
                            <strong>{name(a.set)}</strong>
                          </div>
                          <span className="small">{a.rarity}★ · +{a.level} · {statName(t, a.mainStat)}</span>
                          <ul>{a.substats.map(([s, v]) => (
                            <li key={s} className={s === "critRate_" || s === "critDMG_" ? "sub-crit" : undefined}>
                              <span>{statName(t, s)}</span><span>{fmtValue(s, v, lang)}</span>
                            </li>
                          ))}</ul>
                        </>
                      ) : <span className="small warn">{t.ro_noArtifact}</span>}
                    </div>
                  );
                })}
              </div>
            </div>
          )}

          <div className="tm-tabs" role="tablist">
            <button role="tab" className={optTab === "solver" ? "on" : ""} aria-selected={optTab === "solver"} onClick={() => setOptTab("solver")}>{t.tab_solver}</button>
            <button role="tab" className={optTab === "weapons" ? "on" : ""} aria-selected={optTab === "weapons"} onClick={() => setOptTab("weapons")}>{t.tab_weapons}</button>
            <button role="tab" className={optTab === "artifacts" ? "on" : ""} aria-selected={optTab === "artifacts"} onClick={() => setOptTab("artifacts")}>{t.tab_artifacts}</button>
            <button role="tab" className={optTab === "sets" ? "on" : ""} aria-selected={optTab === "sets"} onClick={() => setOptTab("sets")}>{t.tab_sets}</button>
            <button role="tab" className={optTab === "progression" ? "on" : ""} aria-selected={optTab === "progression"} onClick={() => setOptTab("progression")}>{t.tab_progression}</button>
          </div>

          {optTab === "solver" && <SolverTest t={t} lang={lang} entryId={active.entryId} team={[k]} name={name} mode={mode} only={k} />}
          {optTab === "weapons" && <WeaponTest t={t} lang={lang} entryId={active.entryId} name={name} mode={mode} only={k} />}
          {optTab === "artifacts" && <ArtifactTest t={t} lang={lang} entryId={active.entryId} name={name} mode={mode} only={k} />}
          {optTab === "sets" && <SetTest t={t} lang={lang} entryId={active.entryId} name={name} mode={mode} only={k} />}
          {optTab === "progression" && <ProgressionTest t={t} lang={lang} entryId={active.entryId} name={name} mode={mode} only={k} />}
        </>
      )}
    </section>
  );
}

/** Final stats as gcsim computes them for this build (one-character fight). */
function GcsimStats({ t, lang, k, build, name, version }: { t: Strings; lang: Lang; k: string; build: BuildView; name: (k: string) => string; version: string }) {
  const [res, setRes] = useState<CharacterStats | null>(null);
  const [err, setErr] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    setErr(null);
    if (!build.weapon) { setRes(null); return; }
    const cached = getCachedCharacterStats(k);
    if (cached) { setRes(cached); setBusy(false); return; }
    setRes(null);
    setBusy(true);
    // Ignore an answer for a sheet that is no longer open.
    let live = true;
    loadCharacterStats(k)
      .then((r) => { if (live) setRes(r); })
      .catch((e) => live && setErr(e ?? "?"))
      .finally(() => live && setBusy(false));
    return () => { live = false; };
  }, [k, build]);

  const shown = res
    ? [...MAIN_STATS, ...Object.keys(res.stats).filter((s) => !MAIN_STATS.includes(s) && !s.startsWith("base_"))]
      .filter((s) => res.stats[s] !== undefined && (MAIN_STATS.includes(s) || res.stats[s] !== 0))
    : [];
  return (
    <section className="tm-box">
      <div className="row" style={{ marginTop: 0, justifyContent: "space-between", gap: 8 }}>
        <h4>{t.ro_gcsimStats}</h4>
        {res?.stats.critRate_ != null && res?.stats.critDMG_ != null && (
          <span className="tag">
            {fmtValue("critRate_", res.stats.critRate_, lang)} / {fmtValue("critDMG_", res.stats.critDMG_, lang)}
          </span>
        )}
      </div>
      {!build.weapon ? <p className="small warn">{t.ro_noWeaponGcsim}</p>
        : busy ? <Loading text={t.gc_running} />
        : err ? <p className="small warn">{(err as { code?: string }).code === "notInstalled" ? t.ro_gcsimMissing : errorText(t, err, name)}</p>
        : res && (
          <>
            <div className="facts">
              {shown.map((s) => <Fact key={s} label={statName(t, s)} value={fmtValue(s, res.stats[s], lang)} />)}
            </div>
            <p className="small muted">{fill(t.ro_gcsimNote, { v: version })}</p>
          </>
        )}
    </section>
  );
}

function Fact({ label, value }: { label: string; value: string }) {
  return (
    <div className="fact">
      <div className="muted small">{label}</div>
      <div className="fact-v">{value}</div>
    </div>
  );
}
