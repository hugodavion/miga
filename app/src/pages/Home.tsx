import { useEffect, useRef, useState } from "react";
import type { Nav } from "../App";
import type { ImportView, RankedAction } from "../api";
import { fill, tr, type Lang, type Strings } from "../i18n";
import { Logo } from "../Logo";
import { Suggest, type Suggestion } from "../Suggest";


// Resin rules used for the live estimate: cap 200 since version 4.7 (HoYoverse
// announcement of 2024-05-22, reported by escapistmagazine.com and destructoid.com),
// 1 point every 8 minutes (unchanged). See docs/SOURCES.md.
const RESIN_CAP = 200;
const RESIN_REGEN_SECONDS = 8 * 60;

interface Props {
  t: Strings;
  lang: Lang;
  view: ImportView | null;
  busy: boolean;
  error: string | null;
  onFile: (text: string) => void;
  onForget: () => void;
  nav: Nav;
}

export function Home(p: Props) {
  if (!p.view) return <Hero {...p} />;
  const { t, view } = p;
  const names = view.names;
  const elementOf = new Map(view.audit.characters.map((c) => [c.key, c.element]));
  const consOf = new Map(view.audit.characters.map((c) => [c.key, c.constellation]));
  const teamName = (i: number) => view.extras.savedTeams[i]?.name || `#${i + 1}`;

  // Assistant: the most useful next steps for this account.
  const suggestions: Suggestion[] = [];
  const abyss = view.actions.find((a) => a.code === "abyssStars");
  if (abyss && abyss.code === "abyssStars" && view.extras.savedTeams.length) {
    suggestions.push({ label: fill(t.sg_abyss, { n: abyss.missing }), hot: true, onClick: () => p.nav.openTeam(view.extras.savedTeams[0].characters) });
  }
  const carry = view.extras.savedTeams[0]?.characters[0];
  if (carry) suggestions.push({ label: fill(t.sg_optimize, { name: names[carry] ?? carry }), onClick: () => p.nav.compare(carry, { team: view.extras.savedTeams[0].characters, reactions: {} }) });
  view.extras.savedTeams.slice(0, 2).forEach((s, i) => suggestions.push({ label: fill(t.sg_team, { name: teamName(i) }), onClick: () => p.nav.openTeam(s.characters) }));
  suggestions.push({ label: t.sg_roster, onClick: () => p.nav.go("roster") });

  return (
    <div className="home">
      <Status t={t} lang={p.lang} view={view} />
      <Suggest title={t.sg_title} items={suggestions} />

      <div className="home-grid">
        <section className="col">
          <h2 className="section-title">{t.todo}</h2>
          {view.actions.length === 0 ? (
            <p className="muted">{t.todo_empty}</p>
          ) : (
            <ul className="todo">
              {view.actions.slice(0, 12).map((a, i) => (
                <li key={i} onClick={() => "character" in a && p.nav.openCharacter(a.character)} className={"character" in a ? "link" : ""}>
                  <span className={`prio p${Math.min(a.priority, 5)}`} />
                  <span className="todo-text">{actionText(a, t, names, p.lang)}</span>
                  {a.active && <span className="tag">{t.activeTag}</span>}
                </li>
              ))}
            </ul>
          )}
        </section>

        <section className="col">
          <h2 className="section-title">{t.savedTeams}</h2>
          <p className="muted small">{t.savedTeamsHint}</p>
          <div className="teams">
            {view.extras.savedTeams.map((team, i) => (
              <div key={i} className="team">
                {team.name && <div className="team-name">{team.name}</div>}
                <div className="team-members">
                  {team.characters.map((k) => (
                    <button key={k} className={`member el-${elementOf.get(k) ?? "none"}`} onClick={() => p.nav.openCharacter(k)}>
                      <span className="member-name">{names[k] ?? k}</span>
                      <span className="member-cv">
                        C{consOf.get(k) ?? 0}
                        {view.quality[k] && view.quality[k].artifactCount > 0 && ` · ${t.cv} ${view.quality[k].critValue}`}
                      </span>
                    </button>
                  ))}
                </div>
              </div>
            ))}
          </div>
        </section>
      </div>

      <details className="fineprint">
        <summary>{t.dataDetails}</summary>
        <p className="small muted">
          {t.source} : {view.source || "—"} · {view.summary.characters} {t.characters.toLowerCase()} · {view.summary.weapons}{" "}
          {t.weapons.toLowerCase()} · {view.summary.artifacts} {t.artifacts.toLowerCase()}
        </p>
        {view.audit.issues.map((i, n) => (
          <p key={n} className="small warn">{tr(t, `issue_${i.code}`)} : {String(i.key ?? `${i.character} / ${i.weapon}`)}</p>
        ))}
        <p className="small muted">
          {t.dataSource} : {view.data.source.name} ({view.data.source.license}), {view.data.source.commit.slice(0, 7)}, v{view.data.gameVersion}
        </p>
        <div className="row">
          <FilePick t={t} label={t.reimport} onFile={p.onFile} />
          <button className="btn ghost" onClick={p.onForget}>{t.forget}</button>
        </div>
      </details>
    </div>
  );
}

function Status({ t, lang, view }: { t: Strings; lang: Lang; view: ImportView }) {
  const e = view.extras;
  const locale = lang === "fr" ? "fr-FR" : "en-GB";
  const fmtDate = (s: number) => new Date(s * 1000).toLocaleDateString(locale, { day: "numeric", month: "long" });
  const fmtTime = (s: number) => new Date(s * 1000).toLocaleString(locale, { weekday: "short", hour: "2-digit", minute: "2-digit" });
  const now = Date.now() / 1000;

  let resin: { value: number; fullAt: number | null } | null = null;
  if (e.resin) {
    let v = e.resin.value;
    if (e.resin.nextAt && v < RESIN_CAP && now >= e.resin.nextAt) {
      v += 1 + Math.floor((now - e.resin.nextAt) / RESIN_REGEN_SECONDS);
    }
    v = Math.min(v, RESIN_CAP);
    const fullAt = e.resin.nextAt && e.resin.value < RESIN_CAP
      ? e.resin.nextAt + (RESIN_CAP - e.resin.value - 1) * RESIN_REGEN_SECONDS : null;
    resin = { value: v, fullAt };
  }
  const expDone = e.expeditions.filter((x) => x.doneAt && x.doneAt <= now).length;

  return (
    <section className="hud">
      {resin && (
        <Tile label={t.resin} value={`${resin.value}/${RESIN_CAP}`} meter={resin.value / RESIN_CAP}
          sub={resin.value >= RESIN_CAP ? t.resin_full : resin.fullAt ? `${t.resin_fullAt} ${fmtTime(resin.fullAt)}` : ""} />
      )}
      {e.abyss && (
        <Tile label={t.abyss} value={`${e.abyss.stars}/${e.abyss.maxStars}`} meter={e.abyss.stars / e.abyss.maxStars}
          sub={e.abyss.end ? `${t.endsOn} ${fmtDate(e.abyss.end)}` : ""} />
      )}
      {e.theater && <Tile label={t.theater} value={`${e.theater.stars}/${e.theater.maxStars}`} meter={e.theater.stars / e.theater.maxStars} sub={t.stars} />}
      {e.welkinDays !== null && <Tile label={t.welkin} value={String(e.welkinDays)} sub={t.days} />}
      {e.expeditions.length > 0 && <Tile label={t.expeditions} value={`${expDone}/${e.expeditions.length}`} sub={t.done} />}
      {e.realmCurrency && <Tile label={t.realm} value={`${e.realmCurrency.value}/${e.realmCurrency.limit}`} meter={e.realmCurrency.value / e.realmCurrency.limit} sub="" />}
      {e.exportedAt && <p className="status-note muted small">{t.lastImport} {fmtTime(e.exportedAt)} · {t.resin} : {t.resin_estimate}</p>}
    </section>
  );
}

function Tile({ label, value, sub, meter }: { label: string; value: string; sub: string; meter?: number }) {
  return (
    <div className="hud-item">
      <div className="muted small">{label}</div>
      <div className="big"><CountUp text={value} /></div>
      {meter !== undefined && <div className="meter"><span style={{ width: `${Math.min(100, meter * 100)}%` }} /></div>}
      <div className="muted small">{sub}</div>
    </div>
  );
}

/** Animates the first number of a label ("32/36" counts up to 32). */
function CountUp({ text }: { text: string }) {
  const m = /^(d+)(.*)$/.exec(text);
  const target = m ? Number(m[1]) : 0;
  const [n, setN] = useState(0);
  useEffect(() => {
    if (!m) return;
    let raf = 0;
    const start = performance.now();
    const tick = (now: number) => {
      const k = Math.min(1, (now - start) / 700);
      setN(Math.round(target * (1 - Math.pow(1 - k, 3))));
      if (k < 1) raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [target]); // eslint-disable-line react-hooks/exhaustive-deps
  return <>{m ? `${n}${m[2]}` : text}</>;
}

function actionText(a: RankedAction, t: Strings, names: Record<string, string>, lang: Lang): string {
  const n = (k: string) => names[k] ?? k;
  switch (a.code) {
    case "abyssStars": return fill(t.act_abyssStars, { missing: a.missing });
    case "theaterStars": return fill(t.act_theaterStars, { missing: a.missing });
    case "buildCharacter": {
      const parts = [a.noWeapon ? t.act_buildCharacter_weapon : "", a.artifacts < 5 ? fill(t.act_buildCharacter_arts, { n: a.artifacts }) : ""].filter(Boolean);
      return `${fill(t.act_buildCharacter, { character: n(a.character) })} (${parts.join(", ")})`;
    }
    case "levelArtifacts": return fill(t.act_levelArtifacts, { count: a.count, character: n(a.character) });
    case "completeSet": return fill(t.act_completeSet, { character: n(a.character), set: n(a.set), need: a.need });
    case "unusedWeapons": return fill(t.act_unusedWeapons, { list: a.keys.map(n).join(lang === "fr" ? ", " : ", ") });
  }
}

function Hero({ t, busy, error, onFile }: Props) {
  const [over, setOver] = useState(false);
  return (
    <section
      className={`hero ${over ? "over" : ""}`}
      onDragOver={(e) => { e.preventDefault(); setOver(true); }}
      onDragLeave={() => setOver(false)}
      onDrop={async (e) => {
        e.preventDefault();
        setOver(false);
        const f = e.dataTransfer.files[0];
        if (f) onFile(await f.text());
      }}
    >
      <Logo className="hero-mark" />
      <h2>{t.hero_title}</h2>
      <p className="muted">{over ? t.hero_drop : t.hero_text}</p>
      <FilePick t={t} label={busy ? t.importing : t.hero_button} onFile={onFile} primary />
      {error && <p className="error small">{t.error} : {error}</p>}
      <p className="muted small">{t.privacy}</p>
    </section>
  );
}

function FilePick({ label, onFile, primary }: { t: Strings; label: string; onFile: (s: string) => void; primary?: boolean }) {
  const ref = useRef<HTMLInputElement>(null);
  return (
    <>
      <button className={`btn ${primary ? "" : "ghost"}`} onClick={() => ref.current?.click()}>{label}</button>
      <input ref={ref} type="file" accept=".json,application/json" hidden onChange={async (e) => {
        const f = e.target.files?.[0];
        if (f) onFile(await f.text());
        e.target.value = "";
      }} />
    </>
  );
}


