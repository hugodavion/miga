import { useEffect, useMemo, useState } from "react";
import { api, type WeaponDetail, type WeaponSummary, type WeaponType } from "../api";
import { fmtStat, tr, type Lang, type Strings } from "../i18n";
import { RichText } from "../RichText";
import { Stars } from "../ui";

const TYPES: WeaponType[] = ["sword", "claymore", "polearm", "catalyst", "bow"];

interface Props { t: Strings; lang: Lang; owned: Map<string, number> }

export function Weapons({ t, lang, owned }: Props) {
  const [list, setList] = useState<WeaponSummary[]>([]);
  const [query, setQuery] = useState("");
  const [type, setType] = useState<WeaponType | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [detail, setDetail] = useState<WeaponDetail | null>(null);
  const [refine, setRefine] = useState(1);

  useEffect(() => { api.listWeapons(lang).then(setList); }, [lang]);
  useEffect(() => {
    if (selected) api.weaponDetail(selected, lang).then((d) => { setDetail(d); setRefine(owned.get(d.key) ?? 1); });
  }, [selected, lang, owned]);

  const shown = useMemo(() => list.filter((w) =>
    (!type || w.weaponType === type) && w.name.toLowerCase().includes(query.toLowerCase())), [list, type, query]);

  return (
    <div className="split">
      <section className="panel list">
        <input className="search" placeholder={t.search} value={query} onChange={(e) => setQuery(e.target.value)} />
        <div className="chips">
          <button className={!type ? "chip on" : "chip"} onClick={() => setType(null)}>{t.all}</button>
          {TYPES.map((x) => (
            <button key={x} className={type === x ? "chip on" : "chip"} onClick={() => setType(x)}>{tr(t, `wt_${x}`)}</button>
          ))}
        </div>
        <table className="rows">
          <tbody>
            {shown.map((w) => {
              const [main, sub] = Object.entries(w.stats);
              return (
                <tr key={w.key} className={selected === w.key ? "sel" : ""} onClick={() => setSelected(w.key)}>
                  <td>{w.name} {owned.has(w.key) && <span className="cons">R{owned.get(w.key)}</span>}</td>
                  <td><Stars n={w.rarity} /></td>
                  <td className="muted small">{main && fmtStat(main[0], main[1])}</td>
                  <td className="muted small">{sub && `${tr(t, `stat_${sub[0]}`)} ${fmtStat(sub[0], sub[1])}`}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </section>

      <section className="panel detail">
        {!detail ? <p className="muted">{t.selectHint}</p> : (
          <>
            <header className="detail-head">
              <h2>{detail.name}</h2>
              <Stars n={detail.rarity} />
              <p className="muted">{tr(t, `wt_${detail.weaponType}`)}</p>
            </header>
            <h3>{t.stats} ({t.atLevel} {detail.maxLevel})</h3>
            <table className="kv">
              <tbody>
                {Object.entries(detail.stats).map(([k, v]) => (
                  <tr key={k}><td>{tr(t, `stat_${k}`)}</td><td>{fmtStat(k, v)}</td></tr>
                ))}
              </tbody>
            </table>
            {detail.passiveByRefinement.length > 0 ? (
              <>
                <h3>{t.passive} — {detail.passiveName}</h3>
                <div className="chips">
                  {detail.passiveByRefinement.map((_, i) => (
                    <button key={i} className={refine === i + 1 ? "chip on" : "chip"} onClick={() => setRefine(i + 1)}>R{i + 1}</button>
                  ))}
                </div>
                <RichText text={detail.passiveByRefinement[refine - 1] ?? ""} />
              </>
            ) : <p className="muted">{t.noText}</p>}
            {detail.description && <div className="lore"><RichText text={detail.description} /></div>}
          </>
        )}
      </section>
    </div>
  );
}
