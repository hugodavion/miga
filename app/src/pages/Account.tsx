import { Fragment, useState } from "react";
import type { ImportView, Issue } from "../api";
import { StatSheet } from "../StatSheet";
import { tr, type Strings } from "../i18n";
import { Card, Dot, Stars } from "../ui";

interface Props {
  t: Strings;
  view: ImportView | null;
  busy: boolean;
  error: string | null;
  onFile: (text: string) => void;
}

export function Account({ t, view, busy, error, onFile }: Props) {
  const s = view?.summary;
  const [open, setOpen] = useState<string | null>(null);
  return (
    <>
      <section className="panel">
        <label className="button">
          {busy ? t.importing : t.importButton}
          <input type="file" accept=".json,application/json" hidden onChange={async (e) => {
            const f = e.target.files?.[0];
            if (f) onFile(await f.text());
          }} />
        </label>
        <p className="muted small">{t.privacy}</p>
        {error && <p className="error">{t.error} : {error}</p>}
      </section>

      {view && s && (
        <>
          <section className="cards">
            <Card label={t.source} value={view.source || "—"} />
            <Card label={t.characters} value={s.characters} />
            <Card label={t.weapons} value={`${s.weapons} (${s.weaponsEquipped} ${t.equipped})`} />
            <Card label={t.artifacts} value={`${s.artifacts} (${s.artifactsEquipped} ${t.equipped})`} />
            <Card label={t.materials} value={s.materials} />
          </section>

          {view.audit.issues.length > 0 && (
            <section className="panel">
              <h2>{t.issues}</h2>
              <ul>{view.audit.issues.map((i, n) => <li key={n}>{issueText(i, t)}</li>)}</ul>
            </section>
          )}
          {view.warnings.length > 0 && (
            <section className="panel">
              <h2>{t.warnings}</h2>
              <pre className="warnings">{view.warnings.map((w) => JSON.stringify(w)).join("\n")}</pre>
            </section>
          )}

          <section className="panel">
            <h2>{t.characters}</h2>
            <p className="muted small">{t.clickHint}</p>
            <table className="rows">
              <thead>
                <tr>
                  <th>{t.colCharacter}</th><th>{t.colConstellation}</th><th>{t.colWeapon}</th>
                  <th>{t.colSets}</th><th>{t.colBonuses}</th><th>{t.colFlags}</th>
                </tr>
              </thead>
              <tbody>
                {view.audit.characters.map((r) => (
                  <Fragment key={r.key}>
                  <tr className={`${r.known ? "" : "unknown"} ${open === r.key ? "sel" : ""}`} onClick={() => setOpen(open === r.key ? null : r.key)}>
                    <td><Dot element={r.element} /> {r.name} <Stars n={r.rarity} /></td>
                    <td><span className="cons">C{r.constellation}</span></td>
                    <td>{r.weapon ? `${r.weapon.name} R${r.weapon.refinement}` : <span className="muted">{t.none}</span>}</td>
                    <td>{r.sets.length ? r.sets.map(([k, n]) => `${k} ×${n}`).join(", ") : <span className="muted">{t.none}</span>}</td>
                    <td>{r.activeBonuses.map(([k, n]) => `${n}p ${k}`).join(", ")}</td>
                    <td className="muted">{r.flags.map((f) => tr(t, `flag_${f}`)).join(", ")}</td>
                  </tr>
                  {open === r.key && view.stats[r.key] && (
                    <tr className="expand"><td colSpan={6}><StatSheet t={t} s={view.stats[r.key]} /></td></tr>
                  )}
                  </Fragment>
                ))}
              </tbody>
            </table>
          </section>

          <section className="panel">
            <h2>{t.spareWeapons}</h2>
            <table>
              <thead>
                <tr><th>{t.colWeapon}</th><th>{t.colType}</th><th>{t.colBestR}</th><th>{t.colCopies}</th></tr>
              </thead>
              <tbody>
                {view.audit.spareWeapons.map((w) => (
                  <tr key={w.key}>
                    <td>{w.name} <Stars n={w.rarity} /></td>
                    <td>{w.weaponType ? tr(t, `wt_${w.weaponType}`) : "?"}</td>
                    <td>R{w.bestRefinement}</td>
                    <td>{w.copies}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>

          <p className="muted small">
            {t.dataSource} : {view.data.source.name} ({view.data.source.license}), commit{" "}
            {view.data.source.commit.slice(0, 7)}, version {view.data.gameVersion}
          </p>
        </>
      )}
    </>
  );
}

function issueText(i: Issue, t: Strings): string {
  const label = tr(t, `issue_${i.code}`);
  const detail = i.code === "weaponTypeMismatch" ? `${i.character} / ${i.weapon}` : String(i.key);
  return `${label} : ${detail}`;
}
