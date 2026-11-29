import { useState } from "react";
import type { Enemy, HitDamage } from "./api";
import { fill, hitLabels, tr, type Strings } from "./i18n";
import { Dot } from "./ui";

const MOVES = ["normal", "charged", "plunging", "skill", "burst"] as const;

/** Official label of a hit when the game has one ("DGT 1er coup", "DGT appui long"…),
 *  otherwise the official attack type with a number. No free translation. */
export function hitLabel(id: string, _move: string, t: Strings, ordinal?: number): string {
  const L = hitLabels[t.dmg_title.startsWith("Dégâts") ? "fr" : "en"] as Record<string, Record<string, string>>;
  const normal = /^normal_(d+)$/.exec(id);
  if (normal && L.normal[`hit${Number(normal[1]) + 1}`]) return L.normal[`hit${Number(normal[1]) + 1}`];
  if (/^charged(_1)?$/.test(id)) return L.charged.dmg;
  if (/aimed.*full|fullyAimed/i.test(id)) return L.charged.fullyAimed;
  if (/^charged_aimed$|^aimed$/i.test(id)) return L.charged.aimed;
  const plunge = /^plunging_(dmg|low|high)$/.exec(id);
  if (plunge) return L.plunging[plunge[1]];
  if (/^skill_press/.test(id)) return L.press.dmg;
  if (/^skill_hold/.test(id)) return L.hold.dmg;
  return ordinal !== undefined ? `#${ordinal + 1}` : "";
}

export function DamageList({ t, hits, enemy, unmodelled }: { t: Strings; hits: HitDamage[]; enemy: Enemy; unmodelled: string[] }) {
  const [all, setAll] = useState(false);
  const shown = hits.filter((h) => all || (!h.conditional && !h.unverifiedMechanic));
  const fmt = (v: number) => Math.round(v).toLocaleString();
  if (!hits.length) return <p className="muted small">{t.dmg_none}</p>;
  return (
    <div className="dmg">
      <div className="dmg-head">
        <h3>{t.dmg_title}</h3>
        <label className="small muted"><input type="checkbox" checked={all} onChange={(e) => setAll(e.target.checked)} /> {t.dmg_showAll}</label>
      </div>
      <p className="muted small">{fill(t.dmg_assumptions, { level: enemy.level, res: Math.round(enemy.res * 100) })}</p>
      {unmodelled.length > 0 && <p className="small warn">{fill(t.dmg_unmodelled, { list: unmodelled.join(", ") })}</p>}
      {MOVES.map((m) => {
        const list = shown.filter((h) => h.move === m);
        if (!list.length) return null;
        return (
          <div key={m} className="dmg-group">
            <div className="dmg-move">{tr(t, `move_${m}`)}</div>
            <table className="kv">
              <thead>
                <tr><th></th><th className="num">{t.dmg_average}</th><th className="num">{t.dmg_crit}</th></tr>
              </thead>
              <tbody>
                {list.map((h) => (
                  <tr key={h.id} title={h.multipliers.map(([s, v]) => `${(v * 100).toFixed(1)} % ${s}`).join(" + ")}>
                    <td>
                      <Dot element={h.element === "physical" ? null : h.element} /> {hitLabel(h.id, m, t, list.indexOf(h)) || tr(t, `move_${m}`)}
                      {h.multi > 1 && <span className="flag">×{h.multi}</span>}
                      {h.partial && <span className="flag" title={t.dmg_partial}>min</span>}
                      {h.unverifiedMechanic && <span className="flag warn" title={t.dmg_unverified}>?</span>}
                    </td>
                    <td className="num">{fmt(h.average)}</td>
                    <td className="num muted">{fmt(h.crit)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        );
      })}
    </div>
  );
}
