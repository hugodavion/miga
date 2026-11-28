import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { strings, type Lang } from "./i18n";

// Mirrors the Rust `RosterRow` / `ImportView` types in src-tauri/src/lib.rs.
interface RosterRow {
  key: string;
  constellation: number;
  weapon: string | null;
  refinement: number | null;
  sets: [string, number][];
}
interface ImportView {
  source: string;
  summary: Record<string, number>;
  roster: RosterRow[];
  warnings: unknown[];
}

export function App() {
  const [lang, setLang] = useState<Lang>("fr");
  const [busy, setBusy] = useState(false);
  const [view, setView] = useState<ImportView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const t = strings[lang];

  async function onFile(file: File | undefined) {
    if (!file) return;
    setBusy(true);
    setError(null);
    try {
      const json = await file.text();
      setView(await invoke<ImportView>("import_good", { json }));
    } catch (e) {
      setView(null);
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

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
        <input type="file" accept=".json,application/json" hidden onChange={(e) => onFile(e.target.files?.[0])} />
      </label>
      <p className="muted small">{t.privacy}</p>

      {error && (
        <p className="error">
          {t.error} : {error}
        </p>
      )}

      {view && s && (
        <>
          <section className="cards">
            <Card label={t.source} value={view.source || "—"} />
            <Card label={t.characters} value={s.characters} />
            <Card label={t.weapons} value={`${s.weapons} (${s.weaponsEquipped} ${t.equipped})`} />
            <Card label={t.artifacts} value={`${s.artifacts} (${s.artifactsEquipped} ${t.equipped})`} />
            <Card label={t.materials} value={s.materials} />
          </section>

          <h2>{t.warnings}</h2>
          {view.warnings.length === 0 ? (
            <p className="muted">{t.noWarnings}</p>
          ) : (
            <pre className="warnings">{view.warnings.map((w) => JSON.stringify(w)).join("\n")}</pre>
          )}

          <h2>{t.characters}</h2>
          <table>
            <thead>
              <tr>
                <th>{t.colCharacter}</th>
                <th>{t.colConstellation}</th>
                <th>{t.colWeapon}</th>
                <th>{t.colSets}</th>
              </tr>
            </thead>
            <tbody>
              {view.roster.map((r) => (
                <tr key={r.key}>
                  <td>{r.key}</td>
                  <td>C{r.constellation}</td>
                  <td>{r.weapon ? `${r.weapon} R${r.refinement}` : <span className="muted">{t.none}</span>}</td>
                  <td>
                    {r.sets.length ? (
                      r.sets.map(([k, n]) => `${k} ×${n}`).join(", ")
                    ) : (
                      <span className="muted">{t.none}</span>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}

      <footer className="muted small">{t.disclaimer}</footer>
    </main>
  );
}

function Card({ label, value }: { label: string; value: string | number }) {
  return (
    <div className="card">
      <div className="muted small">{label}</div>
      <div className="value">{value}</div>
    </div>
  );
}
