import { useEffect, useMemo, useState } from "react";
import { api, type Assumptions, type ImportView, type ReactionMode, type TeamView } from "../api";
import { fill, fmtStat, statLabel, tr, type Lang, type Strings } from "../i18n";
import { hitLabel } from "../DamageList";
import { Dot } from "../ui";

interface Props {
  t: Strings;
  lang: Lang;
  view: ImportView | null;
  onCompare: (character: string, team: string[], reactions: Record<string, ReactionMode>) => void;
}

const REACTIONS_FOR: Record<string, ReactionMode[]> = {
  pyro: ["vaporize", "melt"], hydro: ["vaporize"], cryo: ["melt"], electro: ["aggravate"], dendro: ["spread"],
};
const KEY_STATS = ["atk", "hp", "def", "eleMas", "critRate_", "critDMG_", "enerRech_"];

export function Teams({ t, lang, view, onCompare }: Props) {
  const saved = view?.extras.savedTeams ?? [];
  const [team, setTeam] = useState<string[]>(() => saved[0]?.characters ?? []);
  const [reactions, setReactions] = useState<Record<string, ReactionMode>>({});
  const [assume, setAssume] = useState<Assumptions>({ conditionsOn: true, maxStacks: true });
  const [res, setRes] = useState<TeamView | null>(null);
  const owned = useMemo(() => (view?.audit.characters ?? []).filter((c) => c.known), [view]);
  const elementOf = useMemo(() => new Map(owned.map((c) => [c.key, c.element])), [owned]);

  useEffect(() => { if (!team.length && saved[0]) setTeam(saved[0].characters); }, [saved, team.length]);
  useEffect(() => {
    if (!team.length) return;
    api.teamEval(team, reactions, assume, lang).then(setRes).catch(() => setRes(null));
  }, [team, reactions, assume, lang]);

  if (!view) return <div className="empty-state"><p>{t.tm_noAccount}</p></div>;
  const name = (k: string) => res?.names[k] ?? view.names[k] ?? k;
  const setMember = (i: number, k: string) => {
    const next = [...team];
    next[i] = k;
    setTeam(next.filter(Boolean).filter((x, j, arr) => arr.indexOf(x) === j));
  };

  return (
    <div className="teams-page">
      <section className="toolbar">
        <div className="segmented">
          {saved.map((s, i) => (
            <button key={i} className={JSON.stringify(s.characters) === JSON.stringify(team) ? "on" : ""} onClick={() => setTeam(s.characters)}>
              {s.name || `#${i + 1}`}
            </button>
          ))}
        </div>
        {[0, 1, 2, 3].map((i) => (
          <select key={i} className="select narrow" value={team[i] ?? ""} onChange={(e) => setMember(i, e.target.value)}>
            <option value="">{fill(t.tm_member, { n: i + 1 })}</option>
            {owned.map((c) => <option key={c.key} value={c.key}>{c.name}</option>)}
          </select>
        ))}
        <div className="toggles">
          <label className="small"><input type="checkbox" checked={assume.conditionsOn} onChange={(e) => setAssume({ ...assume, conditionsOn: e.target.checked })} /> {t.sim_condOn}</label>
          <label className="small"><input type="checkbox" checked={assume.maxStacks} onChange={(e) => setAssume({ ...assume, maxStacks: e.target.checked })} /> {t.sim_maxStacks}</label>
        </div>
      </section>

      {res && (
        <>
          <p className="muted small explain">{t.tm_explain}</p>
          <div className="team-strip">
            <span className="section-title">{t.tm_resonance}</span>
            <span>{res.resonances.length ? res.resonances.map(name).join(" · ") : t.tm_none}</span>
            <span className="section-title">{t.tm_enemy}</span>
            <span>
              {res.resSources.map((s) => `${fill(t.tm_resShred, { ele: tr(t, `ele_${s.stat.replace("_enemyRes_", "")}`), v: Math.round(s.value * 100) })} (${name(s.from)})`).join(" · ") || t.tm_none}
            </span>
          </div>

          <div className="team-grid">
            {res.members.map((m) => {
              const ele = elementOf.get(m.key) ?? null;
              const options = REACTIONS_FOR[ele ?? ""] ?? [];
              const solo = res.solo[m.key] ?? {};
              const top = [...m.hits].filter((h) => !h.conditional && !h.unverifiedMechanic && (h.move === "skill" || h.move === "burst"))
                .sort((a, b) => b.average - a.average).slice(0, 4);
              return (
                <article key={m.key} className={`member-col el-${ele ?? "none"}`}>
                  <header>
                    <h2><Dot element={ele} /> {name(m.key)}</h2>
                    {options.length > 0 && (
                      <select className="select tiny" value={reactions[m.key] ?? ""} onChange={(e) => {
                        const next = { ...reactions };
                        if (e.target.value) next[m.key] = e.target.value as ReactionMode; else delete next[m.key];
                        setReactions(next);
                      }}>
                        <option value="">{t.tm_reaction} : {t.rx_none}</option>
                        {options.map((o) => <option key={o} value={o}>{tr(t, `rx_${o}`)}</option>)}
                      </select>
                    )}
                  </header>

                  <table className="kv compact">
                    <tbody>
                      {KEY_STATS.map((k) => {
                        const v = m.stats.totals[k] ?? 0;
                        const d = v - (solo[k] ?? 0);
                        return (
                          <tr key={k}>
                            <td>{statLabel(t, k)}</td>
                            <td className="num">{fmtStat(k, v)}</td>
                            <td className="num small">{Math.abs(d) > 1e-6 ? <span className="green">+{fmtStat(k, d)}</span> : ""}</td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>

                  <h3>{t.tm_received}</h3>
                  {m.received.length === 0 ? <p className="muted small">{t.tm_receivedNone}</p> : (
                    <ul className="received">
                      {m.received.map((r, i) => (
                        <li key={i}><span className="muted">{name(r.from)}</span> <span>{statLabel(t, r.stat)} +{fmtStat(r.stat, r.value)}</span></li>
                      ))}
                    </ul>
                  )}

                  <h3>{t.tm_topHits}</h3>
                  <table className="kv compact">
                    <tbody>
                      {top.map((h) => (
                        <tr key={h.id}>
                          <td>{tr(t, `move_${h.move}`)} · {hitLabel(h.id, h.move, t)}</td>
                          <td className="num">{Math.round(h.average).toLocaleString()}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                  <button className="btn ghost wide" onClick={() => onCompare(m.key, team, reactions)}>{t.tm_compare}</button>
                </article>
              );
            })}
          </div>
          {res.unmodelled.length > 0 && (
            <details className="fineprint">
              <summary>{fill(t.tm_unmodelled, { n: res.unmodelled.length })}</summary>
              <p className="small">{res.unmodelled.join(" · ")}</p>
            </details>
          )}
        </>
      )}
    </div>
  );
}
