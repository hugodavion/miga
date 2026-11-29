import { useEffect, useMemo, useState } from "react";
import { api, type CharacterDetail, type CharacterSummary, type Element, type ImportView } from "../api";
import { fmtStat, tr, type Lang, type Strings } from "../i18n";
import { RichText } from "../RichText";
import { StatSheet } from "../StatSheet";
import { DamageList } from "../DamageList";
import { Dot, Stars } from "../ui";
import { IconClose } from "../Icons";
import type { Nav } from "../App";
import { Suggest } from "../Suggest";
import { fill } from "../i18n";

const ELEMENTS: Element[] = ["pyro", "hydro", "anemo", "electro", "dendro", "cryo", "geo"];

interface Props {
  t: Strings;
  lang: Lang;
  view: ImportView | null;
  selected: string | null;
  setSelected: (k: string | null) => void;
  nav: Nav;
}

export function Roster({ t, lang, view, selected, setSelected, nav }: Props) {
  const [all, setAll] = useState<CharacterSummary[]>([]);
  const [scope, setScope] = useState<"mine" | "all">(view ? "mine" : "all");
  const [element, setElement] = useState<Element | null>(null);
  const [query, setQuery] = useState("");
  useEffect(() => { api.listCharacters(lang).then(setAll); }, [lang]);

  const owned = useMemo(() => new Map(view?.audit.characters.map((c) => [c.key, c]) ?? []), [view]);
  const list = useMemo(() => {
    const base = scope === "mine" && view ? all.filter((c) => owned.has(c.key)) : all;
    return base
      .filter((c) => (!element || c.element === element) && c.name.toLowerCase().includes(query.toLowerCase()))
      .sort((a, b) => {
        const qa = view?.quality[a.key]?.critValue ?? -1;
        const qb = view?.quality[b.key]?.critValue ?? -1;
        return scope === "mine" ? qb - qa || b.rarity - a.rarity : a.name.localeCompare(b.name);
      });
  }, [all, scope, element, query, owned, view]);

  return (
    <div className="roster">
      <div className="roster-main">
        <div className="toolbar">
          {view && (
            <div className="segmented">
              <button className={scope === "mine" ? "on" : ""} onClick={() => setScope("mine")}>{t.mine}</button>
              <button className={scope === "all" ? "on" : ""} onClick={() => setScope("all")}>{t.everyone}</button>
            </div>
          )}
          <div className="segmented">
            <button className={!element ? "on" : ""} onClick={() => setElement(null)}>{t.all}</button>
            {ELEMENTS.map((e) => (
              <button key={e} className={element === e ? "on" : ""} onClick={() => setElement(e)} title={tr(t, `ele_${e}`)}><Dot element={e} /></button>
            ))}
          </div>
          <input className="search" placeholder={t.search} value={query} onChange={(e) => setQuery(e.target.value)} />
        </div>

        <div className="cards-grid">
          {list.map((c) => {
            const o = owned.get(c.key);
            const q = view?.quality[c.key];
            return (
              <button key={c.key} className={`char-card el-${c.element ?? "none"} r${c.rarity} ${selected === c.key ? "sel" : ""}`} onClick={() => setSelected(c.key)}>
                <span className="watermark" aria-hidden>{c.name.charAt(0)}</span>
                <div className="char-top">
                  <span className="char-name">{c.name}</span>
                  {o && <span className="cons">C{o.constellation}</span>}
                </div>
                <Stars n={c.rarity} />
                {o ? (
                  <div className="char-meta">
                    <span>{o.weapon ? `${o.weapon.name} R${o.weapon.refinement}` : <span className="muted">{t.flag_noWeapon}</span>}</span>
                    {q && q.artifactCount > 0 && <span>{t.cv} {q.critValue}</span>}
                  </div>
                ) : (
                  <div className="char-meta muted">{tr(t, `wt_${c.weaponType}`)}</div>
                )}
              </button>
            );
          })}
        </div>
      </div>

      {selected && <Drawer t={t} lang={lang} view={view} k={selected} onClose={() => setSelected(null)} nav={nav} />}
    </div>
  );
}

function Drawer({ t, lang, view, k, onClose, nav }: { t: Strings; lang: Lang; view: ImportView | null; k: string; onClose: () => void; nav: Nav }) {
  const [d, setD] = useState<CharacterDetail | null>(null);
  const row = view?.audit.characters.find((c) => c.key === k);
  const [tab, setTab] = useState<"build" | "profile">(row ? "build" : "profile");
  useEffect(() => { api.characterDetail(k, lang).then(setD).catch(() => setD(null)); }, [k, lang]);
  useEffect(() => { setTab(row ? "build" : "profile"); }, [k]); // eslint-disable-line react-hooks/exhaustive-deps

  const q = view?.quality[k];
  return (
    <aside className="sheet">
      <header className="drawer-head">
        <div>
          <h2><Dot element={d?.element ?? row?.element ?? null} /> {d?.name ?? row?.name ?? k}</h2>
          <p className="muted small">{d ? `${d.title} · ${d.element ? tr(t, `ele_${d.element}`) : ""} · ${tr(t, `wt_${d.weaponType}`)}` : ""}</p>
        </div>
        <button className="close" onClick={onClose} aria-label="Close"><IconClose /></button>
      </header>
      {row && (
        <div className="segmented">
          <button className={tab === "build" ? "on" : ""} onClick={() => setTab("build")}>{t.build}</button>
          <button className={tab === "profile" ? "on" : ""} onClick={() => setTab("profile")}>{t.profile}</button>
        </div>
      )}

      {tab === "build" && row && (
        <div className="drawer-body">
          <div className="facts">
            <Fact label={t.colConstellation} value={`C${row.constellation}`} />
            <Fact label={t.colWeapon} value={row.weapon ? `${row.weapon.name} R${row.weapon.refinement}` : t.none} />
            {q && <Fact label={t.cv} value={String(q.critValue)} />}
            {q && <Fact label={t.artifactsLevel} value={`${q.maxLevelCount}/${q.artifactCount}`} />}
          </div>
          {row.activeBonuses.length > 0 && (
            <p className="small">{row.activeBonuses.map(([s, n]) => `${s} (${n})`).join(" + ")}</p>
          )}
          <Suggest
            title={t.sg_title}
            items={[
              ...(view?.damage[k]?.length ? [{ label: t.sg_compare, hot: true, onClick: () => nav.compare(k) }] : []),
              ...(view?.extras.savedTeams ?? [])
                .map((s, i) => ({ s, i }))
                .filter(({ s }) => s.characters.includes(k))
                .slice(0, 2)
                .map(({ s, i }) => ({ label: fill(t.sg_inTeam, { name: s.name || `#${i + 1}` }), onClick: () => nav.openTeam(s.characters) })),
            ]}
          />
          {view?.damage[k] && <DamageList t={t} hits={view.damage[k]} enemy={view.enemy} unmodelled={view.unmodelled[k] ?? []} />}
          {view?.stats[k] && <StatSheet t={t} s={view.stats[k]} />}
        </div>
      )}

      {tab === "profile" && d && (
        <div className="drawer-body">
          <RichText text={d.description} />
          <h3>{t.baseStats90}</h3>
          <div className="facts">
            {Object.entries(d.baseStats90).map(([s, v]) => <Fact key={s} label={tr(t, `stat_${s}`)} value={fmtStat(s, v)} />)}
          </div>
          <h3>{t.talents}</h3>
          {d.talents.map((x, i) => (
            <details key={x.key} className="talent">
              <summary>
                <span className="muted small">
                  {x.key.startsWith("constellation") ? `C${i - 5}` : tr(t, `talent_${x.key}`)}
                </span>{" "}
                {x.name}
              </summary>
              {x.lines.map((l, j) => <RichText key={j} text={l} />)}
            </details>
          ))}
        </div>
      )}
    </aside>
  );
}

function Fact({ label, value }: { label: string; value: string }) {
  return (
    <div className="fact">
      <div className="muted small">{label}</div>
      <div className="fact-v">{value}</div>
    </div>
  );
}
