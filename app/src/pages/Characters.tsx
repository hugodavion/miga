import { useEffect, useMemo, useState } from "react";
import { api, type CharacterDetail, type CharacterSummary, type Element } from "../api";
import { fmtStat, tr, type Lang, type Strings } from "../i18n";
import { RichText } from "../RichText";
import { Dot, Stars } from "../ui";

const ELEMENTS: Element[] = ["pyro", "hydro", "anemo", "electro", "dendro", "cryo", "geo"];

interface Props { t: Strings; lang: Lang; owned: Map<string, number> }

export function Characters({ t, lang, owned }: Props) {
  const [list, setList] = useState<CharacterSummary[]>([]);
  const [query, setQuery] = useState("");
  const [element, setElement] = useState<Element | null>(null);
  const [onlyOwned, setOnlyOwned] = useState(false);
  const [selected, setSelected] = useState<string | null>(null);
  const [detail, setDetail] = useState<CharacterDetail | null>(null);

  useEffect(() => { api.listCharacters(lang).then(setList); }, [lang]);
  useEffect(() => {
    if (selected) api.characterDetail(selected, lang).then(setDetail);
  }, [selected, lang]);

  const shown = useMemo(() => list.filter((c) =>
    (!element || c.element === element) &&
    (!onlyOwned || owned.has(c.key)) &&
    c.name.toLowerCase().includes(query.toLowerCase())), [list, element, onlyOwned, owned, query]);

  return (
    <div className="split">
      <section className="panel list">
        <input className="search" placeholder={t.search} value={query} onChange={(e) => setQuery(e.target.value)} />
        <div className="chips">
          <button className={!element ? "chip on" : "chip"} onClick={() => setElement(null)}>{t.all}</button>
          {ELEMENTS.map((e) => (
            <button key={e} className={element === e ? "chip on" : "chip"} onClick={() => setElement(e)} title={tr(t, `ele_${e}`)}>
              <Dot element={e} />
            </button>
          ))}
          {owned.size > 0 && (
            <label className="chip"><input type="checkbox" checked={onlyOwned} onChange={(e) => setOnlyOwned(e.target.checked)} /> {t.owned}</label>
          )}
        </div>
        <div className="grid">
          {shown.map((c) => (
            <button key={c.key} className={`tile r${c.rarity} ${selected === c.key ? "sel" : ""}`} onClick={() => setSelected(c.key)}>
              <span className="tile-name"><Dot element={c.element} /> {c.name}</span>
              <span className="tile-sub">
                <Stars n={c.rarity} />
                {owned.has(c.key) && <span className="cons">C{owned.get(c.key)}</span>}
              </span>
            </button>
          ))}
        </div>
      </section>

      <section className="panel detail">
        {!detail ? <p className="muted">{t.selectHint}</p> : <Detail t={t} d={detail} />}
      </section>
    </div>
  );
}

function Detail({ t, d }: { t: Strings; d: CharacterDetail }) {
  const main = ["auto", "skill", "burst"];
  const passives = d.talents.filter((x) => x.key.startsWith("passive"));
  const cons = d.talents.filter((x) => x.key.startsWith("constellation"));
  return (
    <>
      <header className="detail-head">
        <h2><Dot element={d.element} /> {d.name}</h2>
        <Stars n={d.rarity} />
        <p className="muted">{d.title} · {d.element ? tr(t, `ele_${d.element}`) : "—"} · {tr(t, `wt_${d.weaponType}`)}</p>
      </header>
      <RichText text={d.description} />

      <h3>{t.baseStats90}</h3>
      <table className="kv">
        <tbody>
          {Object.entries(d.baseStats90).map(([k, v]) => (
            <tr key={k}><td>{tr(t, `stat_${k}`)}</td><td>{fmtStat(k, v)}</td></tr>
          ))}
        </tbody>
      </table>
      <p className="muted small">{t.baseStatsNote}</p>

      <h3>{t.talents}</h3>
      {d.talents.filter((x) => main.includes(x.key)).map((x) => (
        <details key={x.key} className="talent">
          <summary><span className="muted small">{tr(t, `talent_${x.key}`)}</span> {x.name}</summary>
          {x.lines.map((l, i) => <RichText key={i} text={l} />)}
          {x.params.some((p) => p) && (
            <>
              <h4>{t.scalingRows}</h4>
              <ul className="params">{x.params.filter((p) => p).map((p, i) => <li key={i}>{p}</li>)}</ul>
            </>
          )}
        </details>
      ))}

      <h3>{t.passives}</h3>
      {passives.map((x) => (
        <details key={x.key} className="talent">
          <summary>{x.name}</summary>
          {x.lines.map((l, i) => <RichText key={i} text={l} />)}
        </details>
      ))}

      <h3>{t.constellations} — {d.constellationName}</h3>
      {cons.map((x, i) => (
        <details key={x.key} className="talent">
          <summary><span className="cons">C{i + 1}</span> {x.name}</summary>
          {x.lines.map((l, j) => <RichText key={j} text={l} />)}
        </details>
      ))}
    </>
  );
}
