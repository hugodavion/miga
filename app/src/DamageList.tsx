import { useState } from "react";
import type { Enemy, HitDamage } from "./api";
import { fill, tr, type Strings } from "./i18n";
import { Dot } from "./ui";

const MOVES = ["normal", "charged", "plunging", "skill", "burst"] as const;

// Common words of upstream hit ids, translated for the French UI.
const FR_WORDS: Record<string, string> = {
  skill: "compétence", burst: "déchaînement", charged: "chargée", plunging: "plongeante", plunge: "plongeante",
  low: "basse", high: "haute", press: "appui", hold: "maintenu", tap: "appui", explosion: "explosion",
  final: "final", spirit: "esprit", sword: "épée", aimed: "visée", full: "pleine", charge: "charge",
  shield: "bouclier", heal: "soin", dot: "continu", summon: "invocation", stack: "cumul", cyclic: "cyclique",
  sprint: "sprint", radiance: "rayonnement", normal: "attaque", hit: "coup", wave: "vague", blade: "lame",
};

/** Readable label from an upstream hit id: `normal_2` → "hit 3", `skill_holdDmg` → "hold". */
export function hitLabel(id: string, move: string, t: Strings): string {
  let rest = id.replace(new RegExp(`^${move}_?`), "").replace(/Dmg$/, "").replace(/_?dmg$/i, "");
  const n = /^(\d+)$/.exec(rest);
  if (n) return fill(t.hit_n, { n: Number(n[1]) + 1 });
  rest = rest.replace(/_(\d+)/g, (_, d) => ` ${Number(d) + 1}`).replace(/_/g, " ").replace(/([a-z])([A-Z])/g, "$1 $2").toLowerCase();
  rest = rest.trim();
  return t.dmg_title.startsWith("Dégâts") ? rest.split(" ").map((w) => FR_WORDS[w] ?? w).join(" ") : rest;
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
                      <Dot element={h.element === "physical" ? null : h.element} /> {hitLabel(h.id, m, t) || tr(t, `move_${m}`)}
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
