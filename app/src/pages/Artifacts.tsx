import { useEffect, useMemo, useState } from "react";
import { api, type SetSummary } from "../api";
import type { Lang, Strings } from "../i18n";
import { RichText } from "../RichText";
import { Stars } from "../ui";

export function Artifacts({ t, lang }: { t: Strings; lang: Lang }) {
  const [list, setList] = useState<SetSummary[]>([]);
  const [query, setQuery] = useState("");
  useEffect(() => { api.listSets(lang).then(setList); }, [lang]);
  const shown = useMemo(() => list.filter((s) => s.name.toLowerCase().includes(query.toLowerCase())), [list, query]);

  return (
    <section className="panel">
      <input className="search" placeholder={t.search} value={query} onChange={(e) => setQuery(e.target.value)} />
      <div className="set-grid">
        {shown.map((s) => (
          <article key={s.key} className={`set r${Math.max(...s.rarities)}`}>
            <h3>{s.name} <Stars n={Math.max(...s.rarities)} /></h3>
            {Object.entries(s.effects).map(([n, text]) => (
              <div key={n} className="effect">
                <span className="cons">{n} {t.pieces}</span>
                <RichText text={text} />
              </div>
            ))}
          </article>
        ))}
      </div>
    </section>
  );
}
