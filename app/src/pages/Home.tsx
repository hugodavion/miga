import { useEffect, useMemo, useRef, useState } from "react";
import type { Nav } from "../App";
import { runAnalysisAction, setPotentialMode, useAnalysisStore } from "../analysis_store";
import { WatchFolderCard } from "../WatchFolderCard";
import { api, type GcsimStatus, type ImportView, type ImportWarning, type RankedAction, type SavedAnalysis } from "../api";
import { fill, tr, type Lang, type Strings } from "../i18n";
import { errorText, Loading, Margin, Step, margin, num, onArrows, problemText } from "../ui";
import { GameIcon, iconUrl, useIcons } from "../icons_media";
import { consSigLabel } from "../signatures";

interface Props {
  t: Strings;
  lang: Lang;
  view: ImportView | null;
  busy: boolean;
  error: string | null;
  onFile: (text: string, fileName?: string) => void;
  onForget: () => void;
  nav: Nav;
}

const fmt = num;

/** Home: the account as exported (JSON) and its best teams as gcsim ranks them. */
export function Home(p: Props) {
  const icons = useIcons();
  const { potential, epoch } = useAnalysisStore();
  // undefined while it is read, null when there is none.
  const [curSaved, setCurSaved] = useState<SavedAnalysis | null | undefined>(undefined);
  const [potSaved, setPotSaved] = useState<SavedAnalysis | null | undefined>(undefined);
  const [confirmForget, setConfirmForget] = useState(false);
  const [favIds, setFavIds] = useState<Set<string>>(() => {
    try {
      const raw = localStorage.getItem("miga-fav-teams");
      return new Set(raw ? (JSON.parse(raw) as string[]) : []);
    } catch { return new Set<string>(); }
  });
  const removeFav = (id: string) => {
    setFavIds((prev) => {
      const next = new Set(prev);
      next.delete(id);
      try { localStorage.setItem("miga-fav-teams", JSON.stringify([...next])); } catch { /* ignore */ }
      return next;
    });
  };
  useEffect(() => {
    if (!p.view) return;
    let live = true;
    Promise.all([
      api.gcsimAnalysis(false, false).catch(() => null),
      api.gcsimAnalysis(true, true).catch(() => null),
    ]).then(([cur, pot]) => {
      if (!live) return;
      setCurSaved(cur);
      setPotSaved(pot);
    });
    return () => { live = false; };
  }, [p.view, epoch]);
  if (!p.view) return <Hero {...p} />;
  const { t, view, lang } = p;
  const names = view.names;
  const name = (k: string) => names[k] ?? k;
  const element = new Map(view.audit.characters.map((c) => [c.key, c.element]));
  const saved = potential ? potSaved : curSaved;
  const otherHasRanking = potential ? !!(curSaved?.analysis.ranked.length) : !!(potSaved?.analysis.ranked.length);
  // Home speaks of single-target fights only; multi-target ones are in "My teams".
  const ranked = (saved?.analysis.ranked ?? []).filter((r) => (r.targets ?? 1) === 1);
  const showingPotential = potential;
  const best = ranked[0];

  const favRanked = ranked
    .map((r, i) => ({ r, rank: i + 1 }))
    .filter(({ r }) => favIds.has(r.entryId));

  const fallbackImportedAt = (() => {
    try { return Number(localStorage.getItem("miga-imported-at") || 0) || null; } catch { return null; }
  })();
  const effectiveExportedAt = view.extras.exportedAt ?? fallbackImportedAt;
  const exportAgeDays = effectiveExportedAt
    ? Math.floor((Date.now() / 1000 - effectiveExportedAt) / 86400)
    : 0;
  const openTeyvat = () => {
    api.openTeyvatMe?.().catch(() => window.open("https://teyvat.me", "_blank", "noopener,noreferrer"));
  };

  return (
    <div className="home">
      <div className="hm-notice small muted">
        <span>{t.hm_gcsimNotice}</span>
        {exportAgeDays >= 14 && (
          <span className="warn" style={{ marginLeft: 8 }}>
            · {fill(t.hm_exportOld, { days: exportAgeDays })}{" "}
            <button className="btn ghost small" style={{ padding: "1px 7px", marginLeft: 4 }} onClick={openTeyvat}>
              {t.hm_openTeyvat}
            </button>
          </span>
        )}
      </div>
      <Status t={t} lang={lang} view={view} exportedAt={effectiveExportedAt} />

      {best ? (
        <section className="hm-showcase">
          <div className="hm-best-card">
            <div className="hm-best-top">
              <span className="tm-pill">{t.hm_bestTitle}</span>
              <div className="hm-best-dps">
                <span className="tm-big">{fmt(best.dps, lang)}</span>
                <span className="small muted">DPS</span>
              </div>
            </div>
            <h2 className="hm-best-team">{best.team.map(name).join(" · ")}</h2>
            <div className="hm-best-roster">
              {best.team.map((k) => {
                const b = view.builds[k];
                return (
                  <button key={k} className="hm-best-char" style={{ borderTopColor: `var(--${element.get(k) ?? "ash"}, var(--ash))` }}
                    onClick={() => p.nav.openCharacter(k, { entryId: best.entryId, potential: showingPotential })}>
                    <GameIcon src={iconUrl(icons, k)} className="hm-best-avatar" />
                    <span className="hm-best-char-name">{name(k)}</span>
                    {b && (() => {
                      const cs = consSigLabel(k, b.constellation, b.weapon?.key, b.weapon?.refinement);
                      return (
                        <span className="hm-best-char-sub muted" title={cs.sigKey ? fill(t.sig_tooltip, { weapon: name(cs.sigKey) }) : undefined}>
                          {fill(t.ro_level, { n: b.level })} · {cs.text}
                        </span>
                      );
                    })()}
                  </button>
                );
              })}
            </div>
            <div className="hm-best-foot">
              <div className="hm-best-meta">
                <span className="small muted"><Margin t={t} lang={lang} pm={margin(best.sd, best.iterations)} it={best.iterations} /> · {fill(t.gc_metaRank, { it: best.iterations })}</span>
                <span className="tm-track"><span className="tm-fill" style={{ width: `${Math.min(1, best.dps / Math.max(best.publishedDps, 1)) * 100}%` }} /></span>
                <span className="small">{fill(t.hm_vsAuthor, { pct: `${Math.round((best.dps / Math.max(best.publishedDps, 1)) * 100)} %`, dps: fmt(best.publishedDps, lang) })}</span>
                {saved && !saved.current && (
                  <div className="row" style={{ marginTop: 4, gap: 8 }}>
                    <span className="small warn">{t.gc_analysisStale}</span>
                    <button className="btn ghost small" onClick={() => {
                      runAnalysisAction("analyze", () => api.gcsimAnalyze(showingPotential, showingPotential), (e) => errorText(t, e, name), showingPotential);
                      p.nav.openTeams(null, null, showingPotential);
                    }}>{t.gc_reanalyze}</button>
                  </div>
                )}
              </div>
              <button className="btn" onClick={() => p.nav.openTeams(null, best.entryId, showingPotential)}>{t.hm_openTeams}</button>
            </div>
          </div>

          {ranked.length > 1 && (
            <div className="hm-runners">
              <div className="hm-runners-head">
                <h2 className="section-title" style={{ margin: 0 }}>{t.hm_top}</h2>
                <div className="segmented small-seg" role="group">
                  <button className={!showingPotential ? "on" : ""} onClick={() => setPotentialMode(false)}>{t.gc_modeCurrent}</button>
                  <button className={showingPotential ? "on" : ""} onClick={() => setPotentialMode(true)}>{t.gc_modePotential}</button>
                </div>
              </div>
              <ol className="hm-top" onKeyDown={(e) => onArrows(e, ".hm-top-row")}>
                {ranked.slice(1, 5).map((r, i) => (
                  <li key={r.entryId}>
                    <button className="hm-top-row" onClick={() => p.nav.openTeams(null, r.entryId, showingPotential)}>
                      <span className={`tm-medal m${i + 2}`}>{i + 2}</span>
                      <span className="tm-names">
                        {r.team.map((k) => (
                          <span key={k} className="tm-name" style={{ borderColor: `var(--${element.get(k) ?? "ash"}, var(--ash))` }}>
                            <GameIcon src={iconUrl(icons, k)} className="gm-avatar" /> {name(k)}
                          </span>
                        ))}
                      </span>
                      <span className="hm-runner-dps">
                        <span className="tm-dps">{fmt(r.dps, lang)}</span>
                        <span className="tm-track thin"><span className="tm-fill" style={{ width: `${(r.dps / Math.max(best.dps, 1)) * 100}%` }} /></span>
                      </span>
                    </button>
                  </li>
                ))}
              </ol>
            </div>
          )}
        </section>
      ) : (
        <section className="hm-best">
          {saved === undefined ? (
            <Loading text={t.loading} />
          ) : otherHasRanking ? (
            <div style={{ width: "100%", display: "flex", flexWrap: "wrap", alignItems: "center", justifyContent: "space-between", gap: 12 }}>
              <div>
                <p style={{ margin: 0, fontWeight: 700 }}>{fill(t.hm_modeMissing, { mode: showingPotential ? t.gc_modePotential : t.gc_modeCurrent })}</p>
              </div>
              <div className="row" style={{ marginTop: 0, gap: 10, flexWrap: "wrap" }}>
                <div className="segmented small-seg" role="group">
                  <button className={!showingPotential ? "on" : ""} onClick={() => setPotentialMode(false)}>{t.gc_modeCurrent}</button>
                  <button className={showingPotential ? "on" : ""} onClick={() => setPotentialMode(true)}>{t.gc_modePotential}</button>
                </div>
                <button className="btn" onClick={() => {
                  runAnalysisAction("analyze", () => api.gcsimAnalyze(showingPotential, showingPotential), (e) => errorText(t, e, name), showingPotential);
                  p.nav.openTeams(null, null, showingPotential);
                }}>
                  {fill(t.hm_modeRun, { mode: (showingPotential ? t.gc_modePotential : t.gc_modeCurrent).toLowerCase() })}
                </button>
              </div>
            </div>
          ) : (
            <Setup t={t} saved={saved} nav={p.nav} />
          )}
        </section>
      )}

      {favRanked.length > 0 && (
        <section className="hm-saved-section">
          <h2 className="section-title">{t.hm_favorites} · {showingPotential ? t.gc_modePotential : t.gc_modeCurrent}</h2>
          <ol className="hm-top" style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(320px, 1fr))", gap: 10 }}>
            {favRanked.slice(0, 6).map(({ r, rank }) => (
              <li key={r.entryId} className="tm-li">
                <button className="hm-top-row" style={{ flex: 1, minWidth: 0 }} onClick={() => p.nav.openTeams(null, r.entryId, showingPotential)}>
                  <span className={`tm-medal m${rank}`}>{rank}</span>
                  <span className="tm-names">
                    {r.team.map((k) => (
                      <span key={k} className="tm-name" style={{ borderColor: `var(--${element.get(k) ?? "ash"}, var(--ash))` }}>
                        <GameIcon src={iconUrl(icons, k)} className="gm-avatar" /> {name(k)}
                      </span>
                    ))}
                  </span>
                  <span className="hm-runner-dps">
                    <span className="tm-dps">{fmt(r.dps, lang)}</span>
                    <span className="tm-track thin"><span className="tm-fill" style={{ width: `${(r.dps / Math.max(best?.dps ?? 1, 1)) * 100}%` }} /></span>
                  </span>
                </button>
                <button className="tm-fav on" title={t.hm_unfav} aria-label={t.hm_unfav} onClick={() => removeFav(r.entryId)}>★</button>
              </li>
            ))}
          </ol>
        </section>
      )}

      {view.extras.savedTeams.length > 0 && <SavedTeams t={t} lang={lang} view={view} ranked={ranked} nav={p.nav} potential={showingPotential} />}

      {(() => {
        const actions = view.actions.filter((a) => a.code !== "abyssStars");
        const hasUnlock = !!saved && Object.keys(saved.analysis.unequipped).length > 0;
        if (actions.length === 0 && !hasUnlock) return null;
        return (
          <section className="hm-todo-section">
            <h2 className="section-title">{t.todo}</h2>
            {actions.length > 0 && (
              <ul className="todo">
                {actions.slice(0, 10).map((a, i) => (
                  <li key={i} onClick={() => "character" in a && p.nav.openCharacter(a.character)} className={`prio-p${Math.min(a.priority, 5)} ${"character" in a ? "link" : ""}`}>
                    <span className="todo-text">{actionText(a, t, name)}</span>
                    {a.active && <span className="tag">{t.activeTag}</span>}
                  </li>
                ))}
              </ul>
            )}
            {hasUnlock && saved && (() => {
              const entries = Object.entries(saved.analysis.unequipped).sort((a, b) => b[1] - a[1]);
              const maxUnlock = entries[0]?.[1] ?? 1;
              const charByKey = new Map(view.audit.characters.map((c) => [c.key, c]));
              return (
                <div className="hm-unlock-panel">
                  <div className="hm-unlock-head">
                    <div>
                      <strong>{t.gc_unlockTitle}</strong>
                      <p className="muted small" style={{ margin: "2px 0 0" }}>{t.hm_unlockSub}</p>
                    </div>
                    <button className="btn ghost small" onClick={() => p.nav.openTeams(null, null, true)}>
                      {t.hm_unlockViewPotential}
                    </button>
                  </div>
                  <div className="hm-unlock-grid">
                    {entries.slice(0, 8).map(([k, n]) => {
                      const c = charByKey.get(k);
                      const b = view.builds[k];
                      const el = element.get(k) ?? "ash";
                      return (
                        <button key={k} className="hm-unlock-card" style={{ borderLeftColor: `var(--${el}, var(--ash))` }} onClick={() => p.nav.openCharacter(k)}>
                          <div className="hm-unlock-card-top">
                            <GameIcon src={iconUrl(icons, k)} className="gm-avatar" />
                            <div className="hm-unlock-card-info">
                              <span className="hm-unlock-card-name">{name(k)}</span>
                              <span className="small muted">
                                {b ? `${fill(t.ro_level, { n: b.level })} · C${b.constellation} · ${fill(t.ro_artifacts, { n: b.artifacts.length })}` : ""}
                              </span>
                            </div>
                            <span className="tm-plus">{fill(t.gc_unlockCount, { n })}</span>
                          </div>
                          <div className="hm-unlock-card-foot">
                            <span className="small warn">
                              {c?.weaponType ? fill(t.hm_unlockMissingWeapon, { wt: tr(t, `wt_${c.weaponType}`) }) : t.flag_noWeapon}
                            </span>
                            <span className="tm-track thin"><span className="tm-fill" style={{ width: `${(n / Math.max(maxUnlock, 1)) * 100}%` }} /></span>
                          </div>
                        </button>
                      );
                    })}
                  </div>
                </div>
              );
            })()}
          </section>
        );
      })()}

      {view.gcsimGaps.length > 0 && (
        <section className="tm-unlock">
          <strong>{fill(t.gap_title, { v: view.gcsimVersion })}</strong>
          <p className="muted small">{t.gap_text}</p>
          <ul>{view.gcsimGaps.map((g, i) => <li key={i} className="link" onClick={() => p.nav.openCharacter(g.character)}>{problemText(t, g, name)}</li>)}</ul>
        </section>
      )}

      {view.warnings.length > 0 && <p className="small warn">{fill(t.wn_summary, { n: view.warnings.length })}</p>}

      <WatchFolderCard t={t} onImportJson={p.onFile} />

      <details className="fineprint">
        <summary>{t.dataDetails}{view.warnings.length > 0 && ` · ${fill(t.wn_count, { n: view.warnings.length })}`}</summary>
        {view.warnings.length > 0 && (
          <ul className="small warn wn-list">
            {view.warnings.map((w, i) => <li key={i}>{warningText(t, w, name)}</li>)}
          </ul>
        )}
        <p className="small muted">
          {t.source} : {view.source || "—"} · {view.summary.characters} {t.characters.toLowerCase()} · {view.summary.weapons}{" "}
          {t.weapons.toLowerCase()} · {view.summary.artifacts} {t.artifacts.toLowerCase()}
        </p>
        {view.audit.issues.map((i, n) => (
          <p key={n} className="small warn">{tr(t, `issue_${i.code}`)} : {String(i.key ?? `${i.character} / ${i.weapon}`)}</p>
        ))}
        <p className="small muted">
          {t.dataSource} : {view.data.source.name} ({view.data.source.license}), {view.data.source.commit.slice(0, 7)}, v{view.data.gameVersion}
        </p>
        <div className="row">
          <FilePick label={t.reimport} onFile={p.onFile} />
          <button
            className={`btn ghost ${confirmForget ? "warn" : ""}`}
            onClick={() => {
              if (!confirmForget) {
                setConfirmForget(true);
                setTimeout(() => setConfirmForget(false), 4000);
              } else {
                setConfirmForget(false);
                p.onForget();
              }
            }}
          >
            {confirmForget ? t.forgetConfirm : t.forget}
          </button>
        </div>
      </details>
    </div>
  );
}

/** Teams saved in the in-game party setup, with their gcsim DPS when the ranking has
 *  a published rotation of exactly these characters. */
function SavedTeams({ t, lang, view, ranked, nav, potential = false }: { t: Strings; lang: Lang; view: ImportView; ranked: SavedAnalysis["analysis"]["ranked"]; nav: Nav; potential?: boolean }) {
  const icons = useIcons();
  const byComposition = useMemo(() => {
    const m = new Map<string, { dps: number; rank: number; entryId: string }>();
    ranked.forEach((r, i) => {
      const k = [...r.team].sort().join("|");
      if (!m.has(k)) m.set(k, { dps: r.dps, rank: i + 1, entryId: r.entryId });
    });
    return m;
  }, [ranked]);
  const bestDps = ranked[0]?.dps ?? 1;
  const element = new Map(view.audit.characters.map((c) => [c.key, c.element]));
  const gapChars = useMemo(() => new Set(view.gcsimGaps.map((g) => g.character)), [view.gcsimGaps]);
  const name = (k: string) => view.names[k] ?? k;
  return (
    <section className="hm-saved-section">
      <h2 className="section-title">{t.savedTeams}</h2>
      <p className="muted small" style={{ marginTop: -8, marginBottom: 14 }}>{t.hm_savedHint}</p>
      <div className="hm-saved">
        {view.extras.savedTeams.map((team, i) => {
          const hit = byComposition.get([...team.characters].sort().join("|"));
          return (
            <div key={i} className={`hm-saved-team ${hit ? "ranked" : ""}`}>
              <div className="hm-saved-head">
                <span className="hm-saved-name">{team.name || `#${i + 1}`}</span>
                {hit && (
                  <button className="hm-saved-badge" onClick={() => nav.openTeams(null, hit.entryId, potential)}>
                    <span className="hm-saved-rank">#{hit.rank}</span>
                    <span>{fmt(hit.dps, lang)} DPS</span>
                  </button>
                )}
              </div>
              <div className="hm-saved-grid">
                {team.characters.map((k) => {
                  const b = view.builds[k];
                  return (
                    <button key={k} className="hm-saved-char" style={{ borderLeftColor: `var(--${element.get(k) ?? "ash"}, var(--ash))` }} onClick={() => nav.openCharacter(k, hit ? { entryId: hit.entryId, potential } : undefined)}>
                      <GameIcon src={iconUrl(icons, k)} className="gm-avatar" />
                      <span className="hm-saved-char-info">
                        <span className="hm-saved-char-name">{name(k)}</span>
                        {b && (() => {
                          const cs = consSigLabel(k, b.constellation, b.weapon?.key, b.weapon?.refinement);
                          return (
                            <span className="hm-saved-char-meta muted" title={cs.sigKey ? fill(t.sig_tooltip, { weapon: name(cs.sigKey) }) : undefined}>
                              {fill(t.ro_level, { n: b.level })} · {cs.text}
                            </span>
                          );
                        })()}
                      </span>
                    </button>
                  );
                })}
              </div>
              {hit ? (
                <span className="tm-track thin"><span className="tm-fill" style={{ width: `${Math.min(1, hit.dps / Math.max(bestDps, 1)) * 100}%` }} /></span>
              ) : (() => {
                const noWeapon = team.characters.filter((k) => !view.builds[k]?.weapon);
                if (noWeapon.length > 0) {
                  return <span className="small warn">{fill(t.hm_savedNoWeapon, { who: noWeapon.map(name).join(", ") })}</span>;
                }
                const gapped = team.characters.filter((k) => gapChars.has(k));
                if (gapped.length > 0) {
                  return <span className="small warn">{fill(t.hm_savedGcsimGap, { who: gapped.map(name).join(", ") })}</span>;
                }
                return ranked.length > 0 ? <span className="small muted">{t.hm_savedNotRanked}</span> : null;
              })()}
            </div>
          );
        })}
      </div>
    </section>
  );
}

/** Account status exactly as the export gives it (values at export time). */
function Status({ t, lang, view, exportedAt }: { t: Strings; lang: Lang; view: ImportView; exportedAt: number | null }) {
  const e = view.extras;
  const locale = lang === "fr" ? "fr-FR" : "en-GB";
  const fmtDate = (s: number) => new Date(s * 1000).toLocaleDateString(locale, { day: "numeric", month: "long" });
  const fmtTime = (s: number) => new Date(s * 1000).toLocaleString(locale, { weekday: "short", day: "numeric", hour: "2-digit", minute: "2-digit" });
  const now = Date.now() / 1000;
  const expDone = e.expeditions.filter((x) => x.doneAt && x.doneAt <= now).length;
  const builds = Object.values(view.builds);
  const lv90 = builds.filter((b) => b.level >= 90).length;
  const w90 = builds.filter((b) => (b.weapon?.level ?? 0) >= 90).length;
  const a20 = builds.reduce((sum, b) => sum + b.artifacts.filter((a) => a.level >= 20).length, 0);
  const resinTile = (() => {
    if (!e.resin) return null;
    if (e.exportedAt && now > e.exportedAt + 480) {
      const gained = Math.floor((now - e.exportedAt) / 480);
      const est = Math.min(200, e.resin.value + gained);
      const sub = est >= 200 ? t.hm_resinFull : fill(t.hm_resinEst, { n: e.resin.value });
      return <Tile label={t.resin} value={`${est}/200`} meter={est / 200} sub={sub} />;
    }
    return <Tile label={t.resin} value={String(e.resin.value)} sub={e.resin.nextAt ? fill(t.hm_nextPoint, { time: fmtTime(e.resin.nextAt) }) : t.hm_atExport} />;
  })();
  return (
    <section className="hud">
      <Tile label={t.hm_inventory} value={String(view.summary.characters)} sub={fill(t.hm_inventoryRich, { lv90, w90, a20 })} />
      {resinTile}
      {e.abyss && <Tile label={t.abyss} value={`${e.abyss.stars}/${e.abyss.maxStars}`} meter={e.abyss.stars / e.abyss.maxStars} sub={e.abyss.end ? `${t.endsOn} ${fmtDate(e.abyss.end)}` : t.stars} />}
      {e.theater && <Tile label={t.theater} value={`${e.theater.stars}/${e.theater.maxStars}`} meter={e.theater.stars / e.theater.maxStars} sub={t.stars} />}
      {e.welkinDays !== null && <Tile label={t.welkin} value={String(e.welkinDays)} sub={t.days} />}
      {e.expeditions.length > 0 && <Tile label={t.expeditions} value={`${expDone}/${e.expeditions.length}`} sub={t.hm_doneNow} />}
      {e.realmCurrency && <Tile label={t.realm} value={`${e.realmCurrency.value}/${e.realmCurrency.limit}`} meter={e.realmCurrency.value / e.realmCurrency.limit} sub={t.hm_atExport} />}
      {e.transformerReadyAt !== null && <Tile label={t.hm_transformer} value={e.transformerReadyAt <= now ? t.hm_ready : fmtDate(e.transformerReadyAt)} sub={e.transformerReadyAt <= now ? t.hm_transformerReady : t.hm_readyOn} />}
      {exportedAt && <p className="status-note muted small">{t.lastImport} {fmtTime(exportedAt)}</p>}
    </section>
  );
}

function Tile({ label, value, sub, meter }: { label: string; value: string; sub: string; meter?: number }) {
  return (
    <div className="hud-item">
      <div className="muted small">{label}</div>
      <div className="big">{value}</div>
      {meter !== undefined && <div className="meter"><span style={{ width: `${Math.min(100, meter * 100)}%` }} /></div>}
      <div className="muted small">{sub}</div>
    </div>
  );
}

/** What the import repaired in the export, in the player's language. */
function warningText(t: Strings, w: ImportWarning, name: (k: string) => string): string {
  const field = (f: string) => tr(t, `fld_${f.replace(".", "_")}`).replace(/^fld_/, "");
  switch (w.code) {
    case "newerFormatVersion": return fill(t.wn_newerFormatVersion, { version: w.version });
    case "duplicateCharacter": return fill(t.wn_duplicateCharacter, { name: name(w.key) });
    case "outOfRange": return fill(t.wn_outOfRange, { name: name(w.key), field: field(w.field), value: w.value });
    case "unknownSlot": return fill(t.wn_unknownSlot, { i: w.artifact_index + 1, slot: w.slot });
    case "unknownStat": return fill(t.wn_unknownStat, { i: w.artifact_index + 1, stat: w.stat });
    case "unknownLocation": return fill(t.wn_unknownLocation, { name: name(w.key), location: w.location });
    case "ambiguousTraveler": return fill(t.wn_ambiguousTraveler, { list: w.candidates.map(name).join(", "), chosen: name(w.chosen) });
    case "extraWeaponEquipped": return fill(t.wn_extraWeaponEquipped, { name: name(w.character), weapon: name(w.weapon) });
    case "duplicateArtifactSlot": return fill(t.wn_duplicateArtifactSlot, { name: name(w.character), slot: tr(t, `slot_${w.slot}`) });
  }
}

function actionText(a: RankedAction, t: Strings, name: (k: string) => string): string {
  switch (a.code) {
    case "abyssStars": return fill(t.act_abyssStars, { missing: a.missing });
    case "theaterStars": return fill(t.act_theaterStars, { missing: a.missing });
    case "buildCharacter": {
      const parts = [a.noWeapon ? t.act_buildCharacter_weapon : "", a.artifacts < 5 ? fill(t.act_buildCharacter_arts, { n: a.artifacts }) : ""].filter(Boolean);
      return `${fill(t.act_buildCharacter, { character: name(a.character) })} (${parts.join(", ")})`;
    }
  }
}

function Hero({ t, busy, error, onFile }: Props) {
  const openTeyvat = () => {
    api.openTeyvatMe?.().catch(() => window.open("https://teyvat.me", "_blank", "noopener,noreferrer"));
  };
  return (
    <section className="hero">
      <h2>{t.hero_title}</h2>
      <p className="muted">{t.hero_text}</p>
      <ol className="hero-steps">
        <li><strong>1</strong><span>{t.hero_step1.replace(/^1\.\s*/, "")}</span></li>
        <li><strong>2</strong><span>{t.hero_step2.replace(/^2\.\s*/, "")}</span></li>
        <li><strong>3</strong><span>{t.hero_step3.replace(/^3\.\s*/, "")}</span></li>
      </ol>
      <div className="row" style={{ marginTop: 4, gap: 10 }}>
        <FilePick label={busy ? t.importing : t.hero_button} onFile={onFile} primary />
        <button className="btn ghost" onClick={openTeyvat}>{t.hm_openTeyvat}</button>
      </div>
      {error && <p className="error small">{t.error} : {error}</p>}
      <p className="muted small">{t.privacy}</p>
    </section>
  );
}

function FilePick({ label, onFile, primary }: { label: string; onFile: (s: string) => void; primary?: boolean }) {
  const ref = useRef<HTMLInputElement>(null);
  return (
    <>
      <button className={`btn ${primary ? "" : "ghost"}`} onClick={() => ref.current?.click()}>{label}</button>
      <input ref={ref} type="file" accept=".json,application/json" hidden onChange={async (e) => {
        const f = e.target.files?.[0];
        if (f) onFile(await f.text());
        e.target.value = "";
      }} />
    </>
  );
}

/** First run: import, gcsim, rotations, analysis; the step to do next is put forward. */
function Setup({ t, saved, nav }: { t: Strings; saved: SavedAnalysis | null; nav: Nav }) {
  // undefined while it is read, null when it could not be.
  const [status, setStatus] = useState<GcsimStatus | null | undefined>(undefined);
  useEffect(() => { api.gcsimStatus().then(setStatus).catch(() => setStatus(null)); }, []);
  if (status === undefined) return <Loading text={t.loading} />;
  const done = [true, !!status?.installed, !!status?.cached, !!saved?.current];
  const next = done.indexOf(false);
  const go = <button className="btn small" onClick={() => nav.openTeams()}>{t.hm_continue}</button>;
  return (
    <div className="hm-best-main hm-setup">
      <span className="tm-pill">{t.hm_setupTitle}</span>
      <p>{t.hm_bestNone}</p>
      <div className="gc-steps">
        <Step n={1} done title={t.hm_step0} text={t.hm_step0Done} />
        <Step n={2} done={done[1]} now={next === 1} title={t.gc_step1} text={t.hm_step1} action={next === 1 ? go : null} />
        <Step n={3} done={done[2]} now={next === 2} title={t.gc_step2} text={t.hm_step2} action={next === 2 ? go : null} />
        <Step n={4} done={done[3]} now={next === 3} title={t.gc_step3} text={saved && !saved.current ? t.gc_analysisStale : t.hm_step3} action={next === 3 ? go : null} />
      </div>
    </div>
  );
}
