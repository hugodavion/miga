import type { FinalStats } from "./api";
import { fmtStat, tr, type Strings } from "./i18n";

// Display order modelled on the in-game character screen.
const ORDER = [
  "hp", "atk", "def", "eleMas", "critRate_", "critDMG_", "enerRech_", "heal_", "incHeal_", "shield_",
  "pyro_dmg_", "hydro_dmg_", "dendro_dmg_", "electro_dmg_", "anemo_dmg_", "cryo_dmg_", "geo_dmg_", "physical_dmg_",
  "normal_dmg_", "charged_dmg_", "plunging_dmg_", "skill_dmg_", "burst_dmg_",
];
const BASE: Record<string, keyof FinalStats> = { hp: "baseHp", atk: "baseAtk", def: "baseDef" };

export function StatSheet({ t, s }: { t: Strings; s: FinalStats }) {
  const keys = [
    ...ORDER.filter((k) => k in s.totals),
    ...Object.keys(s.totals).filter((k) => !ORDER.includes(k)).sort(),
  ];
  return (
    <div className="statsheet">
      <h3>{t.finalStats}</h3>
      <table className="kv">
        <tbody>
          {keys.map((k) => {
            const base = BASE[k] ? (s[BASE[k]] as number) : null;
            const v = s.totals[k];
            return (
              <tr key={k}>
                <td>{tr(t, `stat_${k}`)}</td>
                <td className="num">{fmtStat(k, v)}</td>
                <td className="muted small">
                  {base !== null && (
                    <>
                      {fmtStat(k, base)} <span className="green">+{fmtStat(k, v - base)}</span>
                    </>
                  )}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      <p className="muted small">{t.finalStatsNote}</p>
      {s.gaps.length > 0 && <p className="error small">{s.gaps.join(" · ")}</p>}
    </div>
  );
}
