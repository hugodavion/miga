import { useEffect, useMemo, useRef, useState } from "react";
import type { Nav } from "../App";
import { useAnalysisStore } from "../analysis_store";
import { api, type GcsimStatus, type ImportView, type ImportWarning, type RankedAction, type SavedAnalysis } from "../api";
import { fill, tr, type Lang, type Strings } from "../i18n";
import { Loading, Margin, Step, errorText, margin, num, onArrows, problemText } from "../ui";
import { GameIcon, iconUrl, useIcons } from "../icons_media";
import { abyssPairs } from "../pairs";

interface Props {
  t: Strings;
  lang: Lang;
  view: ImportView | null;
  busy: boolean;
  error: string | null;
  onFile: (text: string) => void;
  onForget: () => void;
  nav: Nav;
}

const fmt = num;

/** Home: the account as exported (JSON) and its best teams as gcsim ranks them. */
export function Home(p: Props) {
  const icons = useIcons();
  const { potential, maxLevels } = useAnalysisStore();
  // undefined while it is read, null when there is none.
  const [saved, setSaved] = useState<SavedAnalysis | null | undefined>(undefined);
  useEffect(() => {
    if (!p.view) return;
    api.gcsimAnalysis(potential, potential && maxLevels)
      .then((res) => res ?? (potential ? api.gcsimAnalysis(false, false) : null))
      .then(setSaved)
      .catch(() => setSaved(null));
  }, [p.view, potential, maxLevels]);
  if (!p.view) return <Hero {...p} />;
  const { t, view, lang } = p;
  const names = view.names;
  const name = (k: string) => names[k] ?? k;
  const element = new Map(view.audit.characters.map((c) => [c.key, c.element]));
  // Home speaks of single-target fights only; multi-target ones are in "My teams".
  const ranked = (saved?.analysis.ranked ?? []).filter((r) => (r.targets ?? 1) === 1);
  const showingPotential = !!saved?.analysis.maxLevels;
  const best = ranked[0];

  return (
    <div className="home">
      <Status t={t} lang={lang} view={view} />

      <section className="hm-best">
        {best ? (
          <>
            <div className="hm-best-main">
              <span className="tm-pill">{t.hm_bestTitle}</span>
              <h2 className="hm-best-team">{best.team.map(name).join(" · ")}</h2>
              <div className="hm-best-roster">
                {best.team.map((k) => (
                  <button key={k} className="hm-best-char" style={{ borderTopColor: `var(--${element.get(k) ?? "ash"}, var(--ash))` }}
                    onClick={() => p.nav.openCharacter(k)}>
                    <GameIcon src={iconUrl(icons, k)} className="hm-best-avatar" />
                    <span className="small">{name(k)}</span>
                  </button>
                ))}
              </div>
            </div>
            <div className="hm-best-side">
              <div className="tm-big">{fmt(best.dps, lang)} <span className="small muted">DPS</span></div>
              <span className="small muted"><Margin t={t} lang={lang} pm={margin(best.sd, best.iterations)} it={best.iterations} /> · {fill(t.gc_metaRank, { it: best.iterations })}</span>
              <span className="tm-track"><span className="tm-fill" style={{ width: `${Math.min(1, best.dps / Math.max(best.publishedDps, 1)) * 100}%` }} /></span>
              <span className="small">{fill(t.hm_vsAuthor, { pct: `${Math.round((best.dps / Math.max(best.publishedDps, 1)) * 100)} %`, dps: fmt(best.publishedDps, lang) })}</span>
              {saved && !saved.current && <span className="small warn">{t.gc_analysisStale}</span>}
              <button className="btn" onClick={() => p.nav.openTeams(null, best.entryId, showingPotential)}>{t.hm_openTeams}</button>
            </div>
          </>
        ) : (
          saved === undefined ? <Loading text={t.loading} /> : <Setup t={t} saved={saved} nav={p.nav} />
        )}
      </section>

      <div className="home-grid">
        {ranked.length > 0 && (
          <section className="col">
            <h2 className="section-title">{t.hm_top}</h2>
            <ol className="hm-top" onKeyDown={(e) => onArrows(e, ".hm-top-row")}>
              {ranked.slice(0, 5).map((r, i) => (
                <li key={r.entryId}>
                  <button className="hm-top-row" onClick={() => p.nav.openTeams(null, r.entryId, showingPotential)}>
                    <span className={`tm-medal m${i + 1}`}>{i + 1}</span>
                    <span className="tm-names">{r.team.map((k) => <span key={k} className="tm-name" style={{ borderColor: `var(--${element.get(k) ?? "ash"}, var(--ash))` }}>{name(k)}</span>)}</span>
                    <span className="tm-dps">{fmt(r.dps, lang)}</span>
                  </button>
                </li>
              ))}
            </ol>
          </section>
        )}

        <section className="col">
          <h2 className="section-title">{t.todo}</h2>
          {view.actions.length === 0 ? (
            <p className="muted">{t.todo_empty}</p>
          ) : (
            <ul className="todo">
              {view.actions.slice(0, 10).map((a, i) => (
                <li key={i} onClick={() => "character" in a && p.nav.openCharacter(a.character)} className={`prio-p${Math.min(a.priority, 5)} ${"character" in a ? "link" : ""}`}>
                  <span className="todo-text">{actionText(a, t, name)}</span>
                  {a.active && <span className="tag">{t.activeTag}</span>}
                </li>
              ))}
            </ul>
          )}
          {saved && Object.keys(saved.analysis.unequipped).length > 0 && (
            <div className="tm-unlock">
              <strong>{t.gc_unlockTitle}</strong>
              <p className="muted small">{t.gc_unlockText}</p>
              <ul>
                {Object.entries(saved.analysis.unequipped).sort((a, b) => b[1] - a[1]).slice(0, 5).map(([k, n]) => (
                  <li key={k} className="link" onClick={() => p.nav.openCharacter(k)}>
                    <span className="tm-name" style={{ borderColor: `var(--${element.get(k) ?? "ash"}, var(--ash))` }}>{name(k)}</span> <span className="tm-plus">{fill(t.gc_unlockCount, { n })}</span>
                  </li>
                ))}
              </ul>
            </div>
          )}
        </section>
      </div>

      {ranked.length > 1 && <AbyssPairs t={t} lang={lang} ranked={ranked} name={name} element={element} nav={p.nav} potential={showingPotential} maxLevels={showingPotential} />}

      {view.gcsimGaps.length > 0 && (
        <section className="tm-unlock">
          <strong>{fill(t.gap_title, { v: view.gcsimVersion })}</strong>
          <p className="muted small">{t.gap_text}</p>
          <ul>{view.gcsimGaps.map((g, i) => <li key={i} className="link" onClick={() => p.nav.openCharacter(g.character)}>{problemText(t, g, name)}</li>)}</ul>
        </section>
      )}

      {view.extras.savedTeams.length > 0 && <SavedTeams t={t} lang={lang} view={view} ranked={ranked} nav={p.nav} potential={showingPotential} />}

      {view.warnings.length > 0 && <p className="small warn">{fill(t.wn_summary, { n: view.warnings.length })}</p>}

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
          <button className="btn ghost" onClick={p.onForget}>{t.forget}</button>
        </div>
      </details>
    </div>
  );
}

/** Two teams with no character in common, best weaker half first (gcsim ranking). */
function AbyssPairs({ t, lang, ranked, name, element, nav, potential = false, maxLevels = false }: {
  t: Strings; lang: Lang; ranked: SavedAnalysis["analysis"]["ranked"]; name: (k: string) => string;
  element: Map<string, string | null>; nav: Nav; potential?: boolean; maxLevels?: boolean;
}) {
  const pairs = useMemo(() => abyssPairs(ranked, 5), [ranked]);
  const [running, setRunning] = useState<string | null>(null);
  const [results, setResults] = useState<Record<string, import("../api").AbyssPairAdvice>>({});
  const [pairErr, setPairErr] = useState<string | null>(null);
  if (pairs.length === 0) return null;
  const runPair = (aId: string, bId: string) => {
    const key = `${aId}+${bId}`;
    setRunning(key);
    setPairErr(null);
    api.gcsimSolvePair(aId, bId, potential, maxLevels)
      .then((res) => setResults((r) => ({ ...r, [key]: res })))
      .catch((e) => setPairErr(errorText(t, e, name)))
      .finally(() => setRunning(null));
  };
  const team = (r: (typeof pairs)[number]["a"]) => (
    <button className="hm-top-row" onClick={() => nav.openTeams(null, r.entryId, potential)}>
      <span className="tm-names">{r.team.map((k) => <span key={k} className="tm-name" style={{ borderColor: `var(--${element.get(k) ?? "ash"}, var(--ash))` }}>{name(k)}</span>)}</span>
      <span className="tm-dps">{fmt(r.dps, lang)}</span>
    </button>
  );
  return (
    <section>
      <h2 className="section-title">{t.ab_pairsTitle}</h2>
      <p className="muted small">{t.ab_pairsText}</p>
      {pairErr && <p className="small warn">{pairErr}</p>}
      <ol className="hm-pairs">
        {pairs.map((p, i) => {
          const key = `${p.a.entryId}+${p.b.entryId}`;
          const res = results[key];
          const busy = running === key;
          const gain = res ? res.newMinDps - res.baseMinDps : 0;
          return (
            <li key={i} className="hm-pair">
              <div className="row">
                <span className="small muted">{fill(t.ab_pairWeaker, { dps: fmt(p.weaker, lang) })}</span>
                <button className="btn ghost small" disabled={running !== null} onClick={() => runPair(p.a.entryId, p.b.entryId)}>
                  {busy ? t.ab_pairRunning : t.ab_pairOptimize}
                </button>
              </div>
              {team(p.a)}
              {team(p.b)}
              {res && (
                <p className="small ar-total">
                  {fill(t.ab_pairResult, {
                    from: fmt(res.baseMinDps, lang),
                    to: fmt(res.newMinDps, lang),
                    gain: `${gain >= 0 ? "+" : "−"}${fmt(Math.abs(gain), lang)} DPS`,
                    totFrom: fmt(res.baseTotalDps, lang),
                    totTo: fmt(res.newTotalDps, lang),
                  })}
                </p>
              )}
            </li>
          );
        })}
      </ol>
    </section>
  );
}

/** Teams saved in the in-game party setup, with their gcsim DPS when the ranking has
 *  a published rotation of exactly these characters. */
function SavedTeams({ t, lang, view, ranked, nav, potential = false }: { t: Strings; lang: Lang; view: ImportView; ranked: SavedAnalysis["analysis"]["ranked"]; nav: Nav; potential?: boolean }) {
  const byComposition = useMemo(() => {
    const m = new Map<string, { dps: number; rank: number; entryId: string }>();
    ranked.forEach((r, i) => {
      const k = [...r.team].sort().join("|");
      if (!m.has(k)) m.set(k, { dps: r.dps, rank: i + 1, entryId: r.entryId });
    });
    return m;
  }, [ranked]);
  const element = new Map(view.audit.characters.map((c) => [c.key, c.element]));
  const name = (k: string) => view.names[k] ?? k;
  return (
    <section>
      <h2 className="section-title">{t.savedTeams}</h2>
      <p className="muted small">{t.hm_savedHint}</p>
      <div className="hm-saved">
        {view.extras.savedTeams.map((team, i) => {
          const hit = byComposition.get([...team.characters].sort().join("|"));
          return (
            <div key={i} className="hm-saved-team">
              {team.name && <div className="small muted">{team.name}</div>}
              <div className="tm-names">
                {team.characters.map((k) => (
                  <button key={k} className="tm-name link" style={{ borderColor: `var(--${element.get(k) ?? "ash"}, var(--ash))` }} onClick={() => nav.openCharacter(k)}>{name(k)}</button>
                ))}
              </div>
              {hit
                ? <button className="small link ok" onClick={() => nav.openTeams(null, hit.entryId, potential)}>{fill(t.hm_savedRanked, { dps: fmt(hit.dps, lang), rank: hit.rank })}</button>
                : ranked.length > 0 && <span className="small muted">{t.hm_savedNotRanked}</span>}
            </div>
          );
        })}
      </div>
    </section>
  );
}

/** Account status exactly as the export gives it (values at export time). */
function Status({ t, lang, view }: { t: Strings; lang: Lang; view: ImportView }) {
  const e = view.extras;
  const locale = lang === "fr" ? "fr-FR" : "en-GB";
  const fmtDate = (s: number) => new Date(s * 1000).toLocaleDateString(locale, { day: "numeric", month: "long" });
  const fmtTime = (s: number) => new Date(s * 1000).toLocaleString(locale, { weekday: "short", day: "numeric", hour: "2-digit", minute: "2-digit" });
  const now = Date.now() / 1000;
  const expDone = e.expeditions.filter((x) => x.doneAt && x.doneAt <= now).length;
  return (
    <section className="hud">
      {e.resin && <Tile label={t.resin} value={String(e.resin.value)} sub={e.resin.nextAt ? fill(t.hm_nextPoint, { time: fmtTime(e.resin.nextAt) }) : t.hm_atExport} />}
      {e.abyss && <Tile label={t.abyss} value={`${e.abyss.stars}/${e.abyss.maxStars}`} meter={e.abyss.stars / e.abyss.maxStars} sub={e.abyss.end ? `${t.endsOn} ${fmtDate(e.abyss.end)}` : t.stars} />}
      {e.theater && <Tile label={t.theater} value={`${e.theater.stars}/${e.theater.maxStars}`} meter={e.theater.stars / e.theater.maxStars} sub={t.stars} />}
      {e.welkinDays !== null && <Tile label={t.welkin} value={String(e.welkinDays)} sub={t.days} />}
      {e.expeditions.length > 0 && <Tile label={t.expeditions} value={`${expDone}/${e.expeditions.length}`} sub={t.hm_doneNow} />}
      {e.realmCurrency && <Tile label={t.realm} value={`${e.realmCurrency.value}/${e.realmCurrency.limit}`} meter={e.realmCurrency.value / e.realmCurrency.limit} sub={t.hm_atExport} />}
      {e.transformerReadyAt !== null && <Tile label={t.hm_transformer} value={e.transformerReadyAt <= now ? t.hm_ready : fmtDate(e.transformerReadyAt)} sub={e.transformerReadyAt <= now ? "" : t.hm_readyOn} />}
      {e.exportedAt && <p className="status-note muted small">{t.lastImport} {fmtTime(e.exportedAt)}</p>}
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
  const [over, setOver] = useState(false);
  return (
    <section
      className={`hero ${over ? "over" : ""}`}
      onDragOver={(e) => { e.preventDefault(); setOver(true); }}
      onDragLeave={() => setOver(false)}
      onDrop={async (e) => {
        e.preventDefault();
        setOver(false);
        const f = e.dataTransfer.files[0];
        if (f) onFile(await f.text());
      }}
    >
      <h2>{t.hero_title}</h2>
      <p className="muted">{over ? t.hero_drop : t.hero_text}</p>
      <FilePick label={busy ? t.importing : t.hero_button} onFile={onFile} primary />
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
