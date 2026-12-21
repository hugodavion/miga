import { useEffect, useState } from "react";
import type { Nav } from "../../App";
import { api, type Ranked } from "../../api";
import { TwinBars } from "../../charts";
import { fill, type Strings } from "../../i18n";
import { elementName, reactionName } from "../../names";
import { errorText, margin } from "../../ui";
import { count, fmt, pct, reactionsOf, sorted } from "./shared";

/** Two teams of the same ranking side by side (their gcsim measurements). */
export function Compare({ t, lang, r, others, rankOf, name, element, nav, potential = false }: {
  t: Strings; lang: string; r: Ranked; others: Ranked[]; rankOf: Map<string, number>;
  name: (k: string) => string; element: Record<string, string>; nav?: Nav; potential?: boolean;
}) {
  const [other, setOther] = useState("");
  useEffect(() => { setOther(""); }, [r.entryId]);
  const o = others.find((x) => x.entryId === other);
  const col = (x: Ranked) => {
    const tg = x.targets ?? 1;
    const shares = Object.entries(x.characterDps).sort((a, b) => b[1] - a[1]);
    const reactions = reactionsOf(x.profile).slice(0, 3);
    const elems = sorted(x.profile.elements).slice(0, 3);
    return (
      <div className="cmp-col">
        <span className="tm-pill">{fill(t.gc_rankOf, { n: rankOf.get(x.entryId) ?? 0 })}</span>
        <strong>{x.team.map(name).join(" · ")}</strong>
        <span className="tm-mid">{fmt(x.dps / tg, lang)} <span className="small muted">{fill(t.gc_dpsMargin, { pm: fmt(margin(x.sd, x.iterations) / tg, lang), it: fmt(x.iterations, lang) })}</span></span>
        <ul className="small">
          {shares.map(([k, v]) => (
            <li key={k}>
              {nav ? (
                <button className="tm-name link" style={{ borderColor: `var(--${element[k] || "ash"}, var(--ash))` }} onClick={() => nav.openCharacter(k, { entryId: x.entryId, potential })}>
                  {name(k)}
                </button>
              ) : (
                <span className="tm-name" style={{ borderColor: `var(--${element[k] || "ash"}, var(--ash))` }}>{name(k)}</span>
              )}{" "}
              {Math.round((v / Math.max(x.dps, 1)) * 100)} %
            </li>
          ))}
        </ul>
        <span className="small">{reactions.length ? reactions.map(([k, n]) => `${reactionName(t, k)} ${count(n, lang)}`).join(" · ") + " " + t.gc_perFight : t.gc_noReaction}</span>
        <span className="small muted">{elems.map(([e, v]) => `${pct(v)} ${elementName(t, e)}`).join(" · ")}</span>
      </div>
    );
  };
  const top1 = others.find((x) => (rankOf.get(x.entryId) ?? 0) === 1);
  return (
    <section className="tm-box">
      <h4>{t.cmp_title}</h4>
      <div className="row" style={{ marginTop: 0, gap: 10, alignItems: "center" }}>
        <label className="tm-with">
          <span className="small">{t.cmp_with}</span>
          <select className="select narrow" value={other} onChange={(e) => setOther(e.target.value)}>
            <option value="">—</option>
            {others.map((x) => <option key={x.entryId} value={x.entryId}>{`#${rankOf.get(x.entryId) ?? 0} · ${x.team.map(name).join(" · ")}`}</option>)}
          </select>
        </label>
        {top1 && other !== top1.entryId && (
          <button className="btn ghost small" onClick={() => setOther(top1.entryId)}>{t.cmp_vsTop1}</button>
        )}
      </div>
      {o && (
        <>
          <TwinBars names={[fill(t.gc_rankOf, { n: rankOf.get(r.entryId) ?? 0 }), fill(t.gc_rankOf, { n: rankOf.get(o.entryId) ?? 0 })]}
            format={(v) => fmt(v, lang)}
            rows={[{ key: "dps", label: t.cmp_dps, a: r.dps / (r.targets ?? 1), b: o.dps / (o.targets ?? 1) }]} />
          <TwinBars names={[fill(t.gc_rankOf, { n: rankOf.get(r.entryId) ?? 0 }), fill(t.gc_rankOf, { n: rankOf.get(o.entryId) ?? 0 })]}
            format={(v) => count(v, lang)} legend={false}
            rows={[...new Set([...Object.keys(r.profile.reactions), ...Object.keys(o.profile.reactions)])]
              .map((k) => ({ key: k, label: `${reactionName(t, k)} ${t.gc_perFight}`, a: r.profile.reactions[k] ?? 0, b: o.profile.reactions[k] ?? 0 }))
              .filter((x) => x.a > 0 || x.b > 0).sort((x, y) => Math.max(y.a, y.b) - Math.max(x.a, x.b))} />
          <div className="cmp-grid">{col(r)}{col(o)}</div>
          <p className="small">{(() => {
            const diffDps = Math.abs(r.dps - o.dps);
            const lo = Math.min(r.dps, o.dps);
            const rel = lo > 0 ? ` (+${((diffDps / lo) * 100).toLocaleString(lang, { maximumFractionDigits: 1 })} %)` : "";
            return fill(t.cmp_diff, {
              diff: `${fmt(diffDps / (r.targets ?? 1), lang)}${rel}`,
              pm: fmt(1.96 * Math.hypot(r.sd / Math.sqrt(Math.max(r.iterations, 1)), o.sd / Math.sqrt(Math.max(o.iterations, 1))) / (r.targets ?? 1), lang),
              first: r.dps >= o.dps ? r.team.map(name).join(" · ") : o.team.map(name).join(" · "),
            });
          })()}</p>
        </>
      )}
    </section>
  );
}

/** The exact gcsim configuration of a team, loaded immediately when the tab opens. */
export function ConfigView({ t, entryId, name, potential = false }: {
  t: Strings; entryId: string; name: (k: string) => string; potential?: boolean;
}) {
  const [text, setText] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    let live = true;
    setText(null);
    setCopied(false);
    api.gcsimConfig(entryId, potential)
      .then((res) => live && setText(res))
      .catch((e) => live && setText(errorText(t, e, name)));
    return () => { live = false; };
  }, [entryId, potential]); // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <section className="tm-config">
      <div className="tm-actions">
        {text && (
          <button className="btn ghost small" onClick={() => navigator.clipboard.writeText(text).then(() => {
            setCopied(true);
            setTimeout(() => setCopied(false), 2000);
          })}>
            {copied ? t.gc_configCopied : t.gc_configCopy}
          </button>
        )}
      </div>
      <pre className="tm-config-text">{text ?? "…"}</pre>
    </section>
  );
}

/** Where this team's figures come from: gcsim release, fights, the published rotation
 *  (link to its page on the KQM Sim Database) and gcsim's own viewer. */
export function SourceBar({ t, lang, entryId, fights, tag, potential = false, canView = true }: {
  t: Strings; lang: string; entryId: string; fights: number; tag: string; potential?: boolean;
  /** False when the figures come from the published build: the viewer only plays the player's gear. */
  canView?: boolean;
}) {
  const [ask, setAsk] = useState(false);
  const [view, setView] = useState<"idle" | "starting" | "started">("idle");
  const [error, setError] = useState<string | null>(null);
  useEffect(() => { setAsk(false); setView("idle"); setError(null); }, [entryId, potential]);
  const start = () => {
    setView("starting"); setError(null);
    api.gcsimView(entryId, potential).then(() => setView("started"), (e) => { setView("idle"); setError(errorText(t, e)); });
  };
  return (
    <div className="tm-source">
      <span className="tm-source-tag small" title={canView ? fill(t.src_help, { v: tag }) : undefined}>
        {fill(t.src_tag, { v: tag, it: fmt(fights, lang) })}
      </span>
      {entryId.startsWith("custom-") ? (
        <span className="tag">{t.src_custom}</span>
      ) : (
        <button className="btn ghost small" onClick={() => api.kqmOpen(entryId).catch((e) => setError(errorText(t, e)))}>{t.src_kqm} ↗</button>
      )}
      {canView && <button className="btn ghost small" onClick={() => setAsk(!ask)} aria-expanded={ask}>{t.src_view}</button>}
      {canView && ask && (
        <div className="tm-source-ask small">
          <p>{t.src_viewAsk}</p>
          {view === "started"
            ? <p className="ok">{t.src_viewStarted}</p>
            : <button className="btn small" disabled={view === "starting"} onClick={start}>{view === "starting" ? t.gc_running : t.src_viewGo}</button>}
        </div>
      )}
      {error && <p className="small warn">{error}</p>}
    </div>
  );
}
