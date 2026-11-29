import { Estimate } from "../Estimate";
import { useEffect, useMemo, useState } from "react";
import { api, type Assumptions, type CompareRow, type DpsRow, type ImportView, type ReactionMode, type Rotation } from "../api";
import { fill, tr, type Lang, type Strings } from "../i18n";
import { hitLabel } from "../DamageList";
import { Stars } from "../ui";
import type { Nav } from "../App";
import { Suggest, type Suggestion } from "../Suggest";

interface Props {
  t: Strings;
  lang: Lang;
  view: ImportView | null;
  character: string | null;
  setCharacter: (k: string) => void;
  teamContext: { team: string[]; reactions: Record<string, ReactionMode>; rotation?: Rotation | null } | null;
  setTeamContext: (c: { team: string[]; reactions: Record<string, ReactionMode>; rotation?: Rotation | null } | null) => void;
  nav: Nav;
}

type Kind = "weapons" | "sets";
const pct = (v: number, lang: Lang) => (v * 100).toLocaleString(lang === "fr" ? "fr-FR" : "en-GB", { minimumFractionDigits: 2, maximumFractionDigits: 2 });

export function Simulator({ t, lang, view, character, setCharacter, teamContext, setTeamContext, nav }: Props) {
  const [kind, setKind] = useState<Kind>("weapons");
  const [metric, setMetric] = useState<string>("best");
  const [assume, setAssume] = useState<Assumptions>({ conditionsOn: true, maxStacks: true });
  const [onlyOwned, setOnlyOwned] = useState(false);
  const [minRarity, setMinRarity] = useState(4);
  const [rows, setRows] = useState<CompareRow[]>([]);
  const [busy, setBusy] = useState(false);
  const [dpsRows, setDpsRows] = useState<DpsRow[] | null>(null);

  const chars = useMemo(
    () => (view?.audit.characters ?? []).filter((c) => c.known && view?.damage[c.key]?.length),
    [view],
  );
  const key = character && chars.some((c) => c.key === character) ? character : chars[0]?.key ?? null;
  const hits = useMemo(
    () => (key && view?.damage[key]?.filter((h) => !h.conditional && !h.unverifiedMechanic)) || [],
    [key, view],
  );

  const metricHits = useMemo(() => {
    if (metric === "best") return [];
    if (metric === "normal") return hits.filter((h) => h.move === "normal").map((h) => h.id);
    return [metric];
  }, [metric, hits]);

  useEffect(() => { setMetric("best"); }, [key]);
  useEffect(() => {
    if (!key) return;
    setBusy(true);
    const ctx = teamContext && teamContext.team.includes(key) ? teamContext : null;
    if (ctx?.rotation) {
      setDpsRows(null);
      api.compareDps(key, kind, ctx.team, ctx.reactions, assume, ctx.rotation, lang).then(setDpsRows).finally(() => setBusy(false));
      return;
    }
    setDpsRows(null);
    api.compare(key, kind, metricHits, assume, lang, ctx?.team ?? null, ctx?.reactions ?? {}).then(setRows).finally(() => setBusy(false));
  }, [key, kind, JSON.stringify(metricHits), assume, lang, teamContext]); // eslint-disable-line react-hooks/exhaustive-deps

  if (!view) return <div className="empty-state"><p>{t.sim_noAccount}</p></div>;

  const shown = rows.filter((r) => (kind === "sets" || r.rarity >= minRarity) && (!onlyOwned || r.owned || r.current));
  const max = Math.max(1, ...shown.map((r) => r.relative));
  const ref = rows.find((r) => r.current);
  const pctGain = (r: CompareRow) => ((r.relative - 1) * 100).toFixed(1);
  const suggestions: Suggestion[] = [];
  const betterOwned = rows.find((r) => r.owned && !r.current && r.relative > 1.005 && r.unmodelled.length === 0);
  if (kind === "weapons" && betterOwned) {
    suggestions.push({ label: fill(t.sg_betterOwned, { name: `${betterOwned.name}${betterOwned.refinement ? " R" + betterOwned.refinement : ""}`, pct: pctGain(betterOwned) }), hot: true, onClick: () => key && nav.openCharacter(key) });
  }
  suggestions.push({ label: kind === "weapons" ? t.sg_sets : t.sg_weapons, onClick: () => setKind(kind === "weapons" ? "sets" : "weapons") });
  const inTeam = (view.extras.savedTeams ?? []).find((s) => key && s.characters.includes(key));
  if (inTeam && !teamContext) suggestions.push({ label: fill(t.sg_inTeam, { name: inTeam.name || "#" }), onClick: () => setTeamContext({ team: inTeam.characters, reactions: {} }) });
  if (key) suggestions.push({ label: fill(t.sg_sheet, { name: view.names[key] ?? key }), onClick: () => nav.openCharacter(key) });

  return (
    <div className="sim">
      <section className="toolbar sim-controls">
        <label className="field">
          <span className="muted small">{t.sim_pick}</span>
          <select className="select" value={key ?? ""} onChange={(e) => setCharacter(e.target.value)}>
            {chars.map((c) => <option key={c.key} value={c.key}>{c.name} · C{c.constellation}</option>)}
          </select>
        </label>
        <label className="field">
          <span className="muted small">{t.sim_metric}</span>
          <select className="select" value={metric} onChange={(e) => setMetric(e.target.value)}>
            <option value="best">{t.sim_metric_best}</option>
            {hits.some((h) => h.move === "normal") && <option value="normal">{t.sim_metric_normal}</option>}
            {hits.map((h) => <option key={h.id} value={h.id}>{tr(t, `move_${h.move}`)} : {hitLabel(h.id, h.move, t, hits.filter((x) => x.move === h.move).indexOf(h))}</option>)}
          </select>
        </label>
        <label className="field">
          <span className="muted small">{t.sim_context}</span>
          <select className="select" value={teamContext && key && teamContext.team.includes(key) ? JSON.stringify(teamContext.team) : ""}
            onChange={(e) => setTeamContext(e.target.value ? { team: JSON.parse(e.target.value), reactions: teamContext?.reactions ?? {} } : null)}>
            <option value="">{t.sim_alone}</option>
            {(view.extras.savedTeams ?? []).filter((s) => key && s.characters.includes(key)).map((s, i) => (
              <option key={i} value={JSON.stringify(s.characters)}>{fill(t.sim_inTeam, { names: s.characters.map((c) => view.names[c] ?? c).join(", ") })}</option>
            ))}
            {teamContext && key && teamContext.team.includes(key) && !(view.extras.savedTeams ?? []).some((s) => JSON.stringify(s.characters) === JSON.stringify(teamContext.team)) && (
              <option value={JSON.stringify(teamContext.team)}>{fill(t.sim_inTeam, { names: teamContext.team.map((c) => view.names[c] ?? c).join(", ") })}</option>
            )}
          </select>
        </label>
        <div className="segmented">
          <button className={kind === "weapons" ? "on" : ""} onClick={() => setKind("weapons")}>{t.sim_weapons}</button>
          <button className={kind === "sets" ? "on" : ""} onClick={() => setKind("sets")}>{t.sim_sets}</button>
        </div>
        <div className="toggles">
          <label className="small"><input type="checkbox" checked={assume.conditionsOn} onChange={(e) => setAssume({ ...assume, conditionsOn: e.target.checked })} /> {t.sim_condOn}</label>
          <label className="small"><input type="checkbox" checked={assume.maxStacks} onChange={(e) => setAssume({ ...assume, maxStacks: e.target.checked })} /> {t.sim_maxStacks}</label>
          {kind === "weapons" && (
            <>
              <label className="small"><input type="checkbox" checked={onlyOwned} onChange={(e) => setOnlyOwned(e.target.checked)} /> {t.sim_onlyOwned}</label>
              <div className="segmented">
                {[5, 4, 3].map((r) => (
                  <button key={r} className={minRarity === r ? "on" : ""} onClick={() => setMinRarity(r)}>{r}★+</button>
                ))}
              </div>
            </>
          )}
        </div>
      </section>

      <Suggest title={t.sg_title} items={suggestions} />
      {dpsRows && (
        <section className="chart">
          <div className="chart-head"><h2>{t.sim_metric_rotation}</h2></div>
          <Estimate t={t} />
          <p className="muted small">{fill(t.sim_rotationExplain, { name: view.names[key ?? ""] ?? key ?? "" })}</p>
          <table className="dps-table">
            <thead>
              <tr><th>{kind === "weapons" ? t.colWeapon : t.lib_sets}</th><th className="num">{t.sim_teamDps}</th><th className="num">{t.sim_personalDps}</th><th>{t.sim_notes}</th></tr>
            </thead>
            <tbody>
              {dpsRows.filter((r) => (kind === "sets" || r.rarity >= minRarity) && (!onlyOwned || r.owned || r.current)).map((r) => (
                <tr key={r.key} className={r.current ? "current" : ""}>
                  <td>{r.name}{r.refinement ? ` R${r.refinement}` : ""} {kind === "weapons" && <Stars n={r.rarity} />} {r.current ? <span className="tag">{t.sim_current}</span> : r.owned && <span className="tag owned">{t.sim_owned}</span>}</td>
                  <td className="num big-cell">{pct(r.relTeam, lang)}</td>
                  <td className="num">{pct(r.relPersonal, lang)}</td>
                  <td className="muted small">{[r.conditional && assume.conditionsOn ? t.sim_assumesCond : "", r.unmodelled.length ? t.sim_unmodelled : ""].filter(Boolean).join(" · ")}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      )}
      {!dpsRows && <section className="chart">
        <div className="chart-head">
          <h2>{ref ? fill(t.sim_reference, { name: `${ref.name}${ref.refinement ? ` R${ref.refinement}` : ""}` }) : t.sim_noRef}</h2>
          {busy && <span className="muted small">…</span>}
        </div>
        <Estimate t={t} />
        <p className="muted small">{kind === "weapons" ? t.sim_explain : t.sim_explainSets} {fill(t.dmg_assumptions, { level: view.enemy.level, res: Math.round(view.enemy.res * 100) })}</p>
        <div className="bars">
          {shown.map((r) => (
            <div key={r.key} className={`bar-row ${r.current ? "current" : ""}`}>
              <div className="bar-label">
                <span className="bar-name">{r.name}{r.refinement ? ` R${r.refinement}` : ""}</span>
                {kind === "weapons" && <Stars n={r.rarity} />}
                {r.current ? <span className="tag">{t.sim_current}</span> : r.owned && <span className="tag owned">{t.sim_owned}</span>}
              </div>
              <div className="bar-track">
                <div className={`bar-fill r${r.rarity}`} style={{ width: `${(r.relative / max) * 100}%` }} />
                <div className="bar-ref" style={{ left: `${(1 / max) * 100}%` }} />
              </div>
              <div className="bar-value">{pct(r.relative, lang)} %</div>
              {(r.unmodelled.length > 0 || (r.conditional && assume.conditionsOn)) && (
                <div className="bar-note" title={r.unmodelled.join("\n")}>
                  {[r.conditional && assume.conditionsOn ? t.sim_assumesCond : "", r.unmodelled.length ? t.sim_unmodelled : ""]
                    .filter(Boolean)
                    .join(" · ")}
                </div>
              )}
            </div>
          ))}
        </div>
      </section>}
    </div>
  );
}


