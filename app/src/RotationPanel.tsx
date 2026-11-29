import { Fragment, useEffect, useState } from "react";
import { api, type Assumptions, type HitDamage, type ReactionMode, type Rotation, type RotationView } from "./api";
import { hitLabel } from "./DamageList";
import { fill, tr, type Strings } from "./i18n";

interface Props {
  t: Strings;
  team: string[];
  reactions: Record<string, ReactionMode>;
  assume: Assumptions;
  hitsOf: Record<string, HitDamage[]>;
  name: (k: string) => string;
  onDpsTable: (character: string, rotation: Rotation) => void;
}

/** Team DPS from a sourced rotation or the player's own. The app never invents one. */
export function RotationPanel({ t, team, reactions, assume, hitsOf, name, onDpsTable }: Props) {
  const lang = t.dmg_title.startsWith("Dégâts") ? "fr" : "en";
  const [view, setView] = useState<RotationView | null>(null);
  const [draft, setDraft] = useState<Rotation | null>(null);
  const [main, setMain] = useState<string>(team[0] ?? "");

  const load = (rot: Rotation | null) => api.teamRotation(team, reactions, assume, rot).then((v) => { setView(v); setDraft(v.rotation); });
  useEffect(() => { setMain(team[0] ?? ""); load(null); }, [JSON.stringify(team), JSON.stringify(reactions), assume]); // eslint-disable-line react-hooks/exhaustive-deps

  const videos = (
    <button className="btn ghost" title={t.ro_videosNote}
      onClick={() => api.openUrl(`https://www.youtube.com/results?search_query=${encodeURIComponent(`Genshin Impact ${team.map(name).join(" ")} team`)}`)}>
      {t.ro_videos}
    </button>
  );

  if (!view) return null;
  if (!draft) {
    return (
      <section className="rotation">
        <h2 className="section-title">{t.ro_title}</h2>
        <p className="small">{t.ro_none}</p>
        <div className="row">
          <button className="btn" onClick={() => setDraft({ kind: "custom", duration: 0, steps: [], source: null })}>{t.ro_create}</button>
          {videos}
        </div>
        <p className="muted small">{t.ro_videosNote}</p>
      </section>
    );
  }

  const update = (r: Rotation) => {
    const next: Rotation = { ...r, kind: "custom", source: null, notCounted: [] };
    setDraft(next);
    if (next.duration > 0 && next.steps.length) load(next);
  };
  const result = draft.duration > 0 && draft.steps.length > 0 ? view.result : null;
  const total = Math.max(1, result?.total ?? 1);

  return (
    <section className="rotation">
      <div className="rot-head">
        <h2 className="section-title">{t.ro_title}</h2>
        {result && (
          <div className="rot-dps">
            <span className="rot-dps-label">{t.ro_teamDps}</span>
            <span className="rot-dps-value">{Math.round(result.dps).toLocaleString()}</span>
          </div>
        )}
      </div>
      <p className="small muted">
        {draft.kind === "sourced" && draft.source ? (
          <>
            {fill(t.ro_sourced, { title: draft.source.title })} {draft.source.date ? `(${draft.source.date})` : ""}{" "}
            {draft.source.url && <button className="linkish" onClick={() => api.openUrl(draft.source!.url!)}>{t.ro_openSource}</button>}
          </>
        ) : t.ro_custom}
      </p>
      {draft.kind === "sourced" && draft.source?.notation?.map((n, i) => <p key={i} className="notation">{n}</p>)}
      {draft.notCounted && draft.notCounted.length > 0 && (
        <div className="partial">
          <strong>{t.ro_partial}</strong>
          <ul>{draft.notCounted.map((x, i) => <li key={i}>{x[lang]}</li>)}</ul>
        </div>
      )}

      {result && (
        <div className="rot-shares">
          {team.map((k) => {
            const v = result.perCharacter[k] ?? 0;
            return (
              <div key={k} className="rot-share">
                <span className="rot-name">{name(k)}</span>
                <div className="bar-track"><div className="bar-fill r5" style={{ width: `${(v / total) * 100}%` }} /></div>
                <span className="num">{Math.round(v / Math.max(draft.duration, 1e-9)).toLocaleString()} · {Math.round((v / total) * 100)} %</span>
              </div>
            );
          })}
        </div>
      )}

      <details className="rot-edit" open={!result}>
        <summary>{t.ro_step}s · {draft.steps.length}</summary>
        <p className="muted small">{t.ro_howto}</p>
        <label className="field inline">
          <span className="muted small">{t.ro_duration}</span>
          <input type="number" min={0} step={0.1} value={draft.duration || ""} placeholder="—" onChange={(e) => update({ ...draft, duration: Math.max(0, Number(e.target.value)) })} />
        </label>
        <table className="kv compact">
          <tbody>
            {draft.steps.map((s, i) => (
              <Fragment key={i}><tr>
                <td>
                  <select className="select tiny" value={s.character} onChange={(e) => {
                    const steps = [...draft.steps];
                    steps[i] = { ...s, character: e.target.value, hit: hitsOf[e.target.value]?.[0]?.id ?? "" };
                    update({ ...draft, steps });
                  }}>
                    {team.map((k) => <option key={k} value={k}>{name(k)}</option>)}
                  </select>
                </td>
                <td>
                  <select className="select tiny" value={s.hit} onChange={(e) => {
                    const steps = [...draft.steps];
                    steps[i] = { ...s, hit: e.target.value };
                    update({ ...draft, steps });
                  }}>
                    {(hitsOf[s.character] ?? []).map((h, _j, all) => (
                      <option key={h.id} value={h.id}>{tr(t, `move_${h.move}`)} {hitLabel(h.id, h.move, t, all.filter((x) => x.move === h.move).indexOf(h))}</option>
                    ))}
                  </select>
                </td>
                <td>
                  <input className="count" type="number" min={0} step={0.001} value={s.count} onChange={(e) => {
                    const steps = [...draft.steps];
                    steps[i] = { ...s, count: Math.max(0, Number(e.target.value)) };
                    update({ ...draft, steps });
                  }} />
                  {s.factor ? <span className="step-tag" title={t.ro_factor}>×{s.factor.toLocaleString(lang)}</span> : null}
                  {s.limited ? <span className="step-tag" title={t.ro_limited}>{t.ro_limited}</span> : null}
                </td>
                <td><button className="close mini" onClick={() => update({ ...draft, steps: draft.steps.filter((_, j) => j !== i) })}>×</button></td>
              </tr>
              {s.note && <tr className="step-note"><td colSpan={4}>{s.note[lang]}</td></tr>}
              </Fragment>
            ))}
          </tbody>
        </table>
        <div className="row">
          <button className="btn ghost small" onClick={() => update({ ...draft, steps: [...draft.steps, { character: team[0], hit: hitsOf[team[0]]?.[0]?.id ?? "", count: 1 }] })}>{t.ro_add}</button>
          <button className="btn small" disabled={!result} onClick={() => api.saveRotation(team, draft)}>{t.ro_save}</button>
          <button className="btn ghost small" onClick={() => api.saveRotation(team, null).then(() => load(null))}>{t.ro_delete}</button>
        </div>
        {result && result.missing.length > 0 && <p className="small warn">{fill(t.ro_missing, { n: result.missing.length })}</p>}
      </details>

      <div className="row">
        {result && (
          <>
            <select className="select tiny" value={main} onChange={(e) => setMain(e.target.value)}>
              {team.map((k) => <option key={k} value={k}>{name(k)}</option>)}
            </select>
            <button className="btn" onClick={() => onDpsTable(main, draft)}>{fill(t.ro_dpsTable, { name: name(main) })}</button>
          </>
        )}
        {videos}
      </div>
      <p className="muted small">{t.ro_videosNote}</p>
    </section>
  );
}
