import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { strings, type Lang, type Strings } from "./i18n";

// Mirrors the Rust types in crates/miga-audit and app/src-tauri/src/lib.rs.
interface WeaponRef { key: string; name: string; rarity: number | null; refinement: number }
interface CharacterRow {
  key: string; name: string; known: boolean; element: string | null; rarity: number | null;
  weaponType: string | null; constellation: number; weapon: WeaponRef | null;
  sets: [string, number][]; activeBonuses: [string, number][]; artifactCount: number;
  flags: ("noWeapon" | "noArtifacts" | "incompleteArtifacts")[];
}
interface SpareWeapon { key: string; name: string; rarity: number | null; weaponType: string | null; bestRefinement: number; copies: number }
interface Issue { code: "unknownCharacter" | "unknownWeapon" | "unknownArtifactSet" | "weaponTypeMismatch"; [k: string]: unknown }
interface ImportView {
  source: string;
  summary: Record<string, number>;
  warnings: unknown[];
  audit: { characters: CharacterRow[]; spareWeapons: SpareWeapon[]; issues: Issue[] };
  data: { gameVersion: string; source: { name: string; commit: string; license: string } };
}

const stars = (n: number | null) => (n ? "★".repeat(n) : "?");

export function App() {
  const [lang, setLang] = useState<Lang>("fr");
  const [json, setJson] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [view, setView] = useState<ImportView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const t = strings[lang];

  // Re-run import when the file or the language changes (names are localized in Rust).
  useEffect(() => {
    if (json === null) return;
    setBusy(true);
    setError(null);
    invoke<ImportView>("import_good", { json, lang })
      .then(setView)
      .catch((e) => {
        setView(null);
        setError(String(e));
      })
      .finally(() => setBusy(false));
  }, [json, lang]);

  const s = view?.summary;
  return (
    <main>
      <header>
        <div>
          <h1>{t.title}</h1>
          <p className="muted">{t.subtitle}</p>
        </div>
        <select value={lang} onChange={(e) => setLang(e.target.value as Lang)} aria-label="Language">
          <option value="fr">Français</option>
          <option value="en">English</option>
        </select>
      </header>

      <label className="button">
        {busy ? t.importing : t.importButton}
        <input type="file" accept=".json,application/json" hidden onChange={async (e) => {
          const f = e.target.files?.[0];
          if (f) setJson(await f.text());
        }} />
      </label>
      <p className="muted small">{t.privacy}</p>

      {error && <p className="error">{t.error} : {error}</p>}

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
            <>
              <h2>{t.issues}</h2>
              <ul>{view.audit.issues.map((i, n) => <li key={n}>{issueText(i, t)}</li>)}</ul>
            </>
          )}
          {view.warnings.length > 0 && (
            <>
              <h2>{t.warnings}</h2>
              <pre className="warnings">{view.warnings.map((w) => JSON.stringify(w)).join("\n")}</pre>
            </>
          )}

          <h2>{t.characters}</h2>
          <table>
            <thead>
              <tr>
                <th>{t.colCharacter}</th><th>{t.colConstellation}</th><th>{t.colWeapon}</th>
                <th>{t.colSets}</th><th>{t.colBonuses}</th><th>{t.colFlags}</th>
              </tr>
            </thead>
            <tbody>
              {view.audit.characters.map((r) => (
                <tr key={r.key} className={r.known ? "" : "unknown"}>
                  <td>
                    <span className={`ele ele-${r.element ?? "none"}`} /> {r.name}{" "}
                    <span className="muted small">{stars(r.rarity)}</span>
                  </td>
                  <td>C{r.constellation}</td>
                  <td>{r.weapon ? `${r.weapon.name} R${r.weapon.refinement}` : <span className="muted">{t.none}</span>}</td>
                  <td>{r.sets.length ? r.sets.map(([k, n]) => `${k} ×${n}`).join(", ") : <span className="muted">{t.none}</span>}</td>
                  <td>{r.activeBonuses.map(([k, n]) => `${n}p ${k}`).join(", ")}</td>
                  <td className="muted">{r.flags.map((f) => t[`flag_${f}`]).join(", ")}</td>
                </tr>
              ))}
            </tbody>
          </table>

          <h2>{t.spareWeapons}</h2>
          <table>
            <thead>
              <tr><th>{t.colWeapon}</th><th>{t.colType}</th><th>{t.colBestR}</th><th>{t.colCopies}</th></tr>
            </thead>
            <tbody>
              {view.audit.spareWeapons.map((w) => (
                <tr key={w.key}>
                  <td>{w.name} <span className="muted small">{stars(w.rarity)}</span></td>
                  <td>{w.weaponType ?? "?"}</td>
                  <td>R{w.bestRefinement}</td>
                  <td>{w.copies}</td>
                </tr>
              ))}
            </tbody>
          </table>

          <p className="muted small">
            {t.dataSource} : {view.data.source.name} ({view.data.source.license}), commit{" "}
            {view.data.source.commit.slice(0, 7)}, version {view.data.gameVersion}
          </p>
        </>
      )}

      <footer className="muted small">{t.disclaimer}</footer>
    </main>
  );
}

function issueText(i: Issue, t: Strings): string {
  const label = t[`issue_${i.code}`];
  const detail = i.code === "weaponTypeMismatch" ? `${i.character} / ${i.weapon}` : String(i.key);
  return `${label} : ${detail}`;
}

function Card({ label, value }: { label: string; value: string | number }) {
  return (
    <div className="card">
      <div className="muted small">{label}</div>
      <div className="value">{value}</div>
    </div>
  );
}
