import { useEffect, useState } from "react";
import { api, type ReactionInput, type ReactionView } from "../api";
import { tr, type Strings } from "../i18n";
import { Dot } from "../ui";

const FAMILIES = ["amplifying", "additive", "transformative", "shield", "lunar", "stellar"] as const;
const num = (v: number) => Math.round(v).toLocaleString();
const pct = (v: number) => `${(v * 100).toFixed(1)} %`;

export function Reactions({ t }: { t: Strings }) {
  const [input, setInput] = useState<ReactionInput>({ charLevel: 90, em: 0, reactionBonus: 0, enemyRes: 0.1 });
  const [list, setList] = useState<ReactionView[]>([]);
  useEffect(() => { api.reactions(input).then(setList); }, [input]);

  const field = (label: string, value: number, set: (v: number) => void, min: number, max: number, step = 1) => (
    <label className="field">
      <span className="muted small">{label}</span>
      <input type="number" value={value} min={min} max={max} step={step} onChange={(e) => set(Number(e.target.value))} />
    </label>
  );

  return (
    <>
      <section className="panel">
        <h2>{t.rx_inputs}</h2>
        <div className="fields">
          {field(t.rx_level, input.charLevel, (v) => setInput({ ...input, charLevel: Math.min(100, Math.max(1, v)) }), 1, 100)}
          {field(t.rx_em, input.em, (v) => setInput({ ...input, em: Math.max(0, v) }), 0, 5000, 10)}
          {field(t.rx_bonus, Math.round(input.reactionBonus * 100), (v) => setInput({ ...input, reactionBonus: v / 100 }), 0, 1000, 5)}
          {field(t.rx_res, Math.round(input.enemyRes * 100), (v) => setInput({ ...input, enemyRes: v / 100 }), -200, 300, 5)}
        </div>
        <p className="muted small">{t.rx_sources}</p>
      </section>

      {FAMILIES.map((fam) => {
        const items = list.filter((r) => r.family === fam);
        if (!items.length) return null;
        return (
          <section key={fam} className="panel">
            <h2>{tr(t, `fam_${fam}`)}</h2>
            <p className="muted small">{tr(t, `fam_${fam}_desc`)}</p>
            <div className="set-grid">
              {items.map((r) => (
                <article key={r.key} className={`set ${r.verified ? "r5" : "r3"}`}>
                  <h3>{tr(t, `rx_${r.key}`)}</h3>
                  <p className="small">
                    {r.elements.map((e) => (
                      <span key={e} className="elem-tag"><Dot element={e === "dendro core" ? "dendro" : e} /> {tr(t, `ele_${e}`)}</span>
                    ))}
                  </p>
                  {!r.verified ? (
                    <p className="small warn">{t.rx_unverified}</p>
                  ) : (
                    <table className="kv small">
                      <tbody>
                        {r.result.ampByTrigger.map(([e, m]) => (
                          <tr key={e}><td>{t.rx_ampMulti} ({t.rx_trigger} {tr(t, `ele_${e}`)})</td><td className="num">×{m.toFixed(3)}</td></tr>
                        ))}
                        {r.result.value !== null && (
                          <tr>
                            <td>{r.family === "additive" ? t.rx_added : r.family === "shield" ? t.rx_shield : t.rx_damage}</td>
                            <td className="num">{num(r.result.value)}</td>
                          </tr>
                        )}
                        {r.multiplier !== null && <tr><td>×</td><td className="num">{r.multiplier}</td></tr>}
                        <tr><td>{t.rx_emBonus}</td><td className="num">+{pct(r.result.emBonus)}</td></tr>
                        {r.family !== "amplifying" && <tr><td>{t.rx_levelMulti}</td><td className="num">{r.result.levelMultiplier.toFixed(2)}</td></tr>}
                      </tbody>
                    </table>
                  )}
                  <p className="muted small">{tr(t, `rx_crit_${r.crit}`)}{r.verified ? ` · ${t.rx_verified}` : ""}</p>
                </article>
              ))}
            </div>
          </section>
        );
      })}
    </>
  );
}
