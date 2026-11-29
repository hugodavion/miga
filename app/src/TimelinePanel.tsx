import { useState } from "react";
import { api, type Assumptions, type HitDamage, type TimelineView } from "./api";
import { hitLabel } from "./DamageList";
import { Estimate } from "./Estimate";
import { fill, tr, type Strings } from "./i18n";

interface Props {
  t: Strings;
  team: string[];
  assume: Assumptions;
  hitsOf: Record<string, HitDamage[]>;
  name: (k: string) => string;
}

const RX: Record<string, string> = {
  vaporize: "rx_vaporize", melt: "rx_melt", overloaded: "rx_overloaded", superconduct: "rx_superconduct",
  swirl: "rx_swirl", crystallize: "rx_crystallize", electroCharged: "rx_electrocharged",
};

/** Frame-by-frame simulation of a notation typed by the player (engine layer 7). */
export function TimelinePanel({ t, team, assume, hitsOf, name }: Props) {
  const lang = t.dmg_title.startsWith("Dégâts") ? "fr" : "en";
  const [notation, setNotation] = useState("");
  const [duration, setDuration] = useState<number>(0);
  const [gauge, setGauge] = useState(true);
  const [view, setView] = useState<TimelineView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const run = () => {
    setBusy(true);
    setError(null);
    api.timelineEval(team, notation, duration > 0 ? duration : null, gauge, assume)
      .then((v) => setView(v))
      .catch((e) => { setView(null); setError(describe(e)); })
      .finally(() => setBusy(false));
  };

  const describe = (e: unknown): string => {
    const x = e as { kind?: string; error?: Record<string, unknown> | string };
    if (x?.kind === "noAccount") return t.tl_errNoAccount;
    const err = x?.error;
    if (typeof err === "object" && err) {
      const [k, v] = Object.entries(err)[0] ?? [];
      if (k === "unknownCharacter") return fill(t.tl_errName, { name: String(v) });
      if (k === "notInTeam") return fill(t.tl_errTeam, { name: name(String(v)) });
      if (k === "unknownToken") return fill(t.tl_errToken, { token: String(v) });
      if (k === "alternative") return fill(t.tl_errAlt, { part: String(v) });
      if (k === "noFrames") {
        const nf = v as { character: string; token: string };
        return fill(t.tl_errFrames, { name: name(nf.character), token: nf.token });
      }
    }
    return String(e);
  };

  const label = (character: string, hit: string) => {
    if (hit.startsWith("reaction:")) return tr(t, RX[hit.slice(9)] ?? hit);
    const all = hitsOf[character] ?? [];
    const h = all.find((x) => x.id === hit);
    if (!h) return hit;
    return `${tr(t, `move_${h.move}`)} ${hitLabel(h.id, h.move, t, all.filter((x) => x.move === h.move).indexOf(h))}`;
  };
  const total = Math.max(1, view?.total ?? 1);

  return (
    <section className="rotation timeline">
      <h2 className="section-title">{t.tl_title}</h2>
      <p className="small muted">{t.tl_intro}</p>
      <textarea className="notation-input" rows={2} value={notation} placeholder={t.tl_placeholder}
        onChange={(e) => setNotation(e.target.value)} />
      <div className="row">
        <label className="field inline">
          <span className="muted small">{t.tl_duration}</span>
          <input type="number" min={0} step={0.1} value={duration || ""} placeholder={t.tl_durationAuto}
            onChange={(e) => setDuration(Math.max(0, Number(e.target.value)))} />
        </label>
        <label className="field inline">
          <input type="checkbox" checked={gauge} onChange={(e) => setGauge(e.target.checked)} />
          <span className="small">{t.tl_gauge}</span>
        </label>
        <button className="btn" disabled={busy || !notation.trim()} onClick={run}>{t.tl_run}</button>
      </div>
      {error && <p className="small warn">{error}</p>}

      {view && (
        <>
          <div className="rot-head">
            <span className="muted small">{fill(t.tl_length, { s: view.duration.toLocaleString(lang, { maximumFractionDigits: 2 }) })}</span>
            <div className="rot-dps">
              <span className="rot-dps-label">{t.ro_teamDps}</span>
              <span className="rot-dps-value">{Math.round(view.dps).toLocaleString(lang)}</span>
            </div>
          </div>
          <Estimate t={t} />
          <div className="rot-shares">
            {team.map((k) => {
              const v = view.perCharacter[k] ?? 0;
              return (
                <div key={k} className="rot-share">
                  <span className="rot-name">{name(k)}</span>
                  <div className="bar-track"><div className="bar-fill r5" style={{ width: `${(v / total) * 100}%` }} /></div>
                  <span className="num">{Math.round(v / Math.max(view.duration, 1e-9)).toLocaleString(lang)} · {Math.round((v / total) * 100)} %</span>
                </div>
              );
            })}
          </div>

          {view.reactions.length > 0 && (
            <p className="small">
              <strong>{t.tl_reactions}</strong>{" "}
              {view.reactions.filter((r) => r.reaction !== "unsupported").map((r) => `${tr(t, RX[r.reaction] ?? r.reaction)} ×${r.count}`).join(" · ")}
            </p>
          )}

          {(view.assumptions.length > 0 || view.assumed.length > 0 || view.gaugeNotes.length > 0 || view.missing > 0 || view.unresolvedRules.length > 0) && (
            <div className="partial">
              <strong>{t.tl_limits}</strong>
              <ul>
                {view.assumptions.map((a, i) => <li key={`a${i}`}>{a[lang]}</li>)}
                {view.assumed.length > 0 && <li>{fill(t.tl_assumed, { n: view.assumed.length })}</li>}
                {view.gaugeNotes.length > 0 && <li>{fill(t.tl_gaugeNotes, { n: view.gaugeNotes.length })}<span className="muted"> — {view.gaugeNotes.slice(0, 4).join(" ; ")}</span></li>}
                {view.missing > 0 && <li>{fill(t.tl_missing, { n: view.missing })}</li>}
                {view.unresolvedRules.length > 0 && <li>{fill(t.tl_unresolved, { n: view.unresolvedRules.length })}</li>}
              </ul>
            </div>
          )}

          <details className="rot-edit">
            <summary>{fill(t.tl_matrix, { n: view.hits.reduce((s, h) => s + h.count, 0) })}</summary>
            <table className="kv compact">
              <thead><tr><th>{t.tl_who}</th><th>{t.tl_hit}</th><th className="num">{t.tl_count}</th><th className="num">{t.tl_share}</th></tr></thead>
              <tbody>
                {view.hits.map((h) => (
                  <tr key={h.character + h.hit}>
                    <td>{name(h.character)}</td>
                    <td>{label(h.character, h.hit)}</td>
                    <td className="num">{h.count}</td>
                    <td className="num">{Math.round((h.total / total) * 1000) / 10} %</td>
                  </tr>
                ))}
              </tbody>
            </table>
            <p className="muted small">{view.placed.map((p) => `${p.at.toFixed(2)} s ${p.token === "swap" ? "→ " + name(p.character) : p.token}`).join(" · ")}</p>
          </details>
          <p className="muted small">{t.tl_method}</p>
        </>
      )}
    </section>
  );
}
